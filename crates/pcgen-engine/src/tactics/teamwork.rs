//! Asymmetric Teamwork Feat evaluation:
//! - Standard **Bilateral Teamwork** (both actor and participating ally must possess the feat);
//! - Unilateral **Inquisitor *Solo Tactics*** (Inquisitor receives the bonus as if allies had
//!   the Inquisitor's teamwork feats, while allies without the feat do NOT receive the bonus);
//! - Ally-Projected **Cavalier *Tactician*** (`ActiveAuraState` + encounter-timed `LeaseId`
//!   overlay granting the shared teamwork feat to all eligible allies within 30 ft so BOTH
//!   the Cavalier and allies receive the teamwork bonus).

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::coords::{AuraSourceKey, LeaseId};
use pcgen_core::encounter_ledger::{AcquireLeaseRequest, ActiveAuraState, LedgerError};
use pcgen_core::mechanisms::{ActionEconomyCost, ActorId, MechanismId, PoolId, PoolResetCadence};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Canonical `overlay_kind` for Cavalier *Tactician* ally-projected teamwork overlays.
pub const TACTICIAN_OVERLAY_KIND: &str = "cavalier_tactician";
/// Canonical pool ID for Cavalier *Tactician* daily uses.
pub const TACTICIAN_POOL_ID: &str = "cavalier_tactician";

/// Canonical PF1 Teamwork Feats supported for asymmetric evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamworkFeatKind {
    /// Flanking attack bonus increases from +2 to +4 (and critical hit provokes AoO).
    Outflank,
    /// +1d6 precision damage while flanking the same target.
    PreciseStrike,
    /// +4 circumstance bonus on AoOs provoked by an adjacent ally with the feat.
    PairedOpportunists,
    /// +2 shield bonus to AC while adjacent to an ally wielding a shield.
    ShieldWall,
    /// +1 bonus on saving throws per adjacent ally (max +4).
    ShakeItOff,
    /// Counts as flanking with animal companion while adjacent to it and threatening same foe.
    PackFlanking,
}

impl TeamworkFeatKind {
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Outflank => "outflank",
            Self::PreciseStrike => "precise_strike",
            Self::PairedOpportunists => "paired_opportunists",
            Self::ShieldWall => "shield_wall",
            Self::ShakeItOff => "shake_it_off",
            Self::PackFlanking => "pack_flanking",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Outflank => "Outflank",
            Self::PreciseStrike => "Precise Strike",
            Self::PairedOpportunists => "Paired Opportunists",
            Self::ShieldWall => "Shield Wall",
            Self::ShakeItOff => "Shake It Off",
            Self::PackFlanking => "Pack Flanking",
        }
    }
}

/// How a teamwork feat was activated for a given actor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamworkActivationMode {
    Inactive,
    /// Both actor and participating ally independently possess the teamwork feat.
    Bilateral,
    /// Unilateral Inquisitor *Solo Tactics* (actor benefits; non-feat ally does not).
    UnilateralSoloTactics,
    /// Ally-projected Cavalier *Tactician* lease (both projector and eligible allies benefit).
    ProjectedTactician,
}

/// Request to project a Cavalier *Tactician* teamwork feat aura to allies within 30 ft.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivateTacticianRequest {
    pub projector: String,
    pub cavalier_level: u32,
    pub feat: TeamworkFeatKind,
    /// `true` for Greater Tactician (L9+, Swift action); `false` for Standard action.
    pub use_swift_greater_tactician: bool,
}

/// Outcome of activating Cavalier *Tactician*.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActivateTacticianOutcome {
    pub draft: CharacterDraft,
    pub lease_id: LeaseId,
    pub source_key: AuraSourceKey,
    pub shared_feat: TeamworkFeatKind,
    pub duration_rounds: u32,
    pub expires_round: u64,
    pub remaining_uses: u32,
}

/// Participant facts for evaluating bilateral, *Solo Tactics*, or *Tactician* teamwork bonuses.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamworkParticipant {
    pub actor_id: String,
    /// Teamwork feats permanently owned by this participant.
    pub owned_teamwork_feats: BTreeSet<TeamworkFeatKind>,
    /// True if this participant has Inquisitor *Solo Tactics* (unilateral self-benefit).
    pub has_solo_tactics: bool,
    /// Distance in feet to the partner (used for 30-ft Tactician projection & adjacency checks).
    pub distance_to_partner_feet: u32,
    /// True if this participant can see and hear a Cavalier projecting *Tactician*.
    pub can_see_and_hear_projector: bool,
    /// True if both participants are actively flanking the shared target (for Outflank/Precise Strike).
    pub flanking_same_target: bool,
    /// True if adjacent to partner (for Shield Wall / Shake It Off / Paired Opportunists / Pack Flanking).
    pub adjacent_to_partner: bool,
}

/// Evaluated teamwork benefit for one side of a pair (`primary` vs `partner`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamworkActorBenefit {
    pub actor_id: String,
    pub feat: TeamworkFeatKind,
    pub mode: TeamworkActivationMode,
    pub active: bool,
    pub attack_bonus_delta: i32,
    pub extra_precision_d6: u32,
    pub shield_ac_bonus: i32,
    pub save_bonus: i32,
    pub aoo_attack_bonus: i32,
}

/// Asymmetric pair evaluation proving unilateral *Solo Tactics* vs mutual *Tactician* / bilateral play.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamworkPairEvaluation {
    pub primary: TeamworkActorBenefit,
    pub partner: TeamworkActorBenefit,
}

/// Canonical Cavalier *Tactician* daily uses (`1 + floor((cavalier_level - 1) / 4)` for L1+, or `0`).
pub const fn cavalier_tactician_daily_uses(cavalier_level: u32) -> u32 {
    if cavalier_level == 0 {
        0
    } else if cavalier_level >= 17 {
        4
    } else if cavalier_level >= 9 {
        3
    } else if cavalier_level >= 5 {
        2
    } else {
        1
    }
}

/// Canonical Cavalier *Tactician* duration in rounds (`3 + floor(cavalier_level / 2)`).
pub const fn cavalier_tactician_duration_rounds(cavalier_level: u32) -> u32 {
    3 + cavalier_level / 2
}

fn actor_has_leased_feat(draft: &CharacterDraft, actor: &str, feat: TeamworkFeatKind) -> bool {
    let actor_id = ActorId::new(actor);
    let now_round = draft.encounter_ledger.clock.round;
    let target_slug = feat.slug();
    draft.encounter_ledger.timed_overlays.values().any(|lease| {
        lease.actor == actor_id
            && lease.expires_round > now_round
            && lease
                .granted_choices
                .iter()
                .any(|c| c.eq_ignore_ascii_case(target_slug))
    })
}

fn actor_receives_tactician_projection(
    draft: &CharacterDraft,
    recipient: &TeamworkParticipant,
    feat: TeamworkFeatKind,
) -> bool {
    if !recipient.can_see_and_hear_projector {
        return false;
    }
    let now_round = draft.encounter_ledger.clock.round;
    let target_slug = feat.slug();
    draft.encounter_ledger.timed_overlays.values().any(|lease| {
        if lease.overlay_kind != TACTICIAN_OVERLAY_KIND || lease.expires_round <= now_round {
            return false;
        }
        if !lease
            .granted_choices
            .iter()
            .any(|c| c.eq_ignore_ascii_case(target_slug))
        {
            return false;
        }
        let source_key = AuraSourceKey::new(format!(
            "{}:tactician:{}",
            lease.actor.as_str(),
            target_slug
        ));
        let Some(aura) = draft.encounter_ledger.active_auras.get(&source_key) else {
            return false;
        };
        aura.active && recipient.distance_to_partner_feet <= aura.radius_feet
    })
}

fn positional_condition_met(
    feat: TeamworkFeatKind,
    actor: &TeamworkParticipant,
    partner: &TeamworkParticipant,
) -> bool {
    match feat {
        TeamworkFeatKind::Outflank | TeamworkFeatKind::PreciseStrike => {
            actor.flanking_same_target && partner.flanking_same_target
        }
        TeamworkFeatKind::PairedOpportunists
        | TeamworkFeatKind::ShieldWall
        | TeamworkFeatKind::ShakeItOff
        | TeamworkFeatKind::PackFlanking => {
            actor.adjacent_to_partner && partner.adjacent_to_partner
        }
    }
}

fn benefit_for_mode(
    actor_id: &str,
    feat: TeamworkFeatKind,
    mode: TeamworkActivationMode,
) -> TeamworkActorBenefit {
    let active = mode != TeamworkActivationMode::Inactive;
    if !active {
        return TeamworkActorBenefit {
            actor_id: actor_id.to_string(),
            feat,
            mode,
            active: false,
            attack_bonus_delta: 0,
            extra_precision_d6: 0,
            shield_ac_bonus: 0,
            save_bonus: 0,
            aoo_attack_bonus: 0,
        };
    }
    match feat {
        TeamworkFeatKind::Outflank => TeamworkActorBenefit {
            actor_id: actor_id.to_string(),
            feat,
            mode,
            active: true,
            // Adds +2 over standard +2 flanking (for +4 total flanking bonus).
            attack_bonus_delta: 2,
            extra_precision_d6: 0,
            shield_ac_bonus: 0,
            save_bonus: 0,
            aoo_attack_bonus: 0,
        },
        TeamworkFeatKind::PreciseStrike => TeamworkActorBenefit {
            actor_id: actor_id.to_string(),
            feat,
            mode,
            active: true,
            attack_bonus_delta: 0,
            extra_precision_d6: 1,
            shield_ac_bonus: 0,
            save_bonus: 0,
            aoo_attack_bonus: 0,
        },
        TeamworkFeatKind::PairedOpportunists => TeamworkActorBenefit {
            actor_id: actor_id.to_string(),
            feat,
            mode,
            active: true,
            attack_bonus_delta: 0,
            extra_precision_d6: 0,
            shield_ac_bonus: 0,
            save_bonus: 0,
            aoo_attack_bonus: 4,
        },
        TeamworkFeatKind::ShieldWall => TeamworkActorBenefit {
            actor_id: actor_id.to_string(),
            feat,
            mode,
            active: true,
            attack_bonus_delta: 0,
            extra_precision_d6: 0,
            shield_ac_bonus: 2,
            save_bonus: 0,
            aoo_attack_bonus: 0,
        },
        TeamworkFeatKind::ShakeItOff => TeamworkActorBenefit {
            actor_id: actor_id.to_string(),
            feat,
            mode,
            active: true,
            attack_bonus_delta: 0,
            extra_precision_d6: 0,
            shield_ac_bonus: 0,
            save_bonus: 1,
            aoo_attack_bonus: 0,
        },
        TeamworkFeatKind::PackFlanking => TeamworkActorBenefit {
            actor_id: actor_id.to_string(),
            feat,
            mode,
            active: true,
            attack_bonus_delta: 2,
            extra_precision_d6: 0,
            shield_ac_bonus: 0,
            save_bonus: 0,
            aoo_attack_bonus: 0,
        },
    }
}

fn evaluate_one_side(
    draft: &CharacterDraft,
    actor: &TeamworkParticipant,
    partner: &TeamworkParticipant,
    feat: TeamworkFeatKind,
) -> TeamworkActorBenefit {
    if !positional_condition_met(feat, actor, partner) {
        return benefit_for_mode(&actor.actor_id, feat, TeamworkActivationMode::Inactive);
    }

    let actor_own = actor.owned_teamwork_feats.contains(&feat)
        || actor_has_leased_feat(draft, &actor.actor_id, feat);
    let actor_projected = actor_receives_tactician_projection(draft, actor, feat);
    let partner_own = partner.owned_teamwork_feats.contains(&feat)
        || actor_has_leased_feat(draft, &partner.actor_id, feat);
    let partner_projected = actor_receives_tactician_projection(draft, partner, feat);

    let mode = if actor_own && partner_own {
        TeamworkActivationMode::Bilateral
    } else if (actor_own || actor_projected) && (partner_own || partner_projected) {
        TeamworkActivationMode::ProjectedTactician
    } else if actor_own && actor.has_solo_tactics {
        TeamworkActivationMode::UnilateralSoloTactics
    } else {
        TeamworkActivationMode::Inactive
    };

    benefit_for_mode(&actor.actor_id, feat, mode)
}

fn map_ledger_error(err: LedgerError) -> EngineError {
    match err {
        LedgerError::Overflow(ctx) => EngineError::overflow(ctx),
        LedgerError::InvalidEvictionTarget { .. } => EngineError::invalid_input(err.to_string()),
        _ => EngineError::rule_failure(err.to_string()),
    }
}

impl Engine {
    /// Activate Cavalier *Tactician*, projecting a teamwork feat as an ally-visible aura +
    /// monotonic `LeaseId` encounter overlay lasting `3 + floor(cavalier_level / 2)` rounds.
    pub fn activate_cavalier_tactician(
        &self,
        draft: &CharacterDraft,
        req: &ActivateTacticianRequest,
    ) -> EngineResult<ActivateTacticianOutcome> {
        if req.cavalier_level == 0 {
            return Err(EngineError::rule_failure(
                "Tactician requires at least 1 Cavalier level",
            ));
        }
        if req.use_swift_greater_tactician && req.cavalier_level < 9 {
            return Err(EngineError::rule_failure(
                "Swift-action Greater Tactician requires Cavalier level 9",
            ));
        }
        let action_cost = if req.use_swift_greater_tactician {
            ActionEconomyCost::Swift
        } else {
            ActionEconomyCost::Standard
        };
        let duration_rounds = cavalier_tactician_duration_rounds(req.cavalier_level);
        let daily_cap = cavalier_tactician_daily_uses(req.cavalier_level);

        let mut next = draft.clone();
        let projector = ActorId::new(req.projector.clone());
        let pool_id = PoolId::new(TACTICIAN_POOL_ID);
        next.encounter_ledger.register_pool(
            projector.clone(),
            pool_id.clone(),
            daily_cap,
            PoolResetCadence::Daily,
        );
        next.encounter_ledger
            .spend_pool(&projector, &pool_id, 1, false)
            .map_err(map_ledger_error)?;

        let source_key =
            AuraSourceKey::new(format!("{}:tactician:{}", req.projector, req.feat.slug()));
        next.encounter_ledger.set_active_aura(ActiveAuraState {
            source_key: source_key.clone(),
            projector: projector.clone(),
            mechanism_id: MechanismId::new("cavalier:tactician"),
            label: format!("Tactician ({})", req.feat.display_name()),
            radius_feet: 30,
            requires_consent: false,
            own_rage_override_allowed: false,
            active: true,
        });

        let (lease_id, _) = next
            .encounter_ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: projector.clone(),
                mechanism_id: MechanismId::new("cavalier:tactician"),
                overlay_kind: TACTICIAN_OVERLAY_KIND.to_string(),
                concurrency: None,
                granted_choices: vec![req.feat.slug().to_string()],
                duration_rounds,
                action_cost,
                daily_lock_key: None,
                evict_ids: Vec::new(),
            })
            .map_err(map_ledger_error)?;

        let expires_round = next
            .encounter_ledger
            .timed_overlays
            .get(&lease_id)
            .map(|lease| lease.expires_round)
            .unwrap_or(
                next.encounter_ledger
                    .clock
                    .round
                    .saturating_add(u64::from(duration_rounds)),
            );

        let remaining_uses = next
            .encounter_ledger
            .pools
            .get(&pcgen_core::encounter_ledger::PoolKey::new(
                projector, pool_id,
            ))
            .map(|p| p.remaining())
            .unwrap_or(0);

        Ok(ActivateTacticianOutcome {
            draft: next,
            lease_id,
            source_key,
            shared_feat: req.feat,
            duration_rounds,
            expires_round,
            remaining_uses,
        })
    }

    /// Evaluate a teamwork feat for `(primary, partner)`, cleanly distinguishing:
    /// - Bilateral possession (both benefit),
    /// - Unilateral Inquisitor *Solo Tactics* (only the Inquisitor benefits), and
    /// - Ally-projected Cavalier *Tactician* (both projector and eligible allies within 30 ft benefit).
    pub fn evaluate_teamwork_pair(
        &self,
        draft: &CharacterDraft,
        primary: &TeamworkParticipant,
        partner: &TeamworkParticipant,
        feat: TeamworkFeatKind,
    ) -> TeamworkPairEvaluation {
        let primary_eval = evaluate_one_side(draft, primary, partner, feat);
        let partner_eval = evaluate_one_side(draft, partner, primary, feat);
        TeamworkPairEvaluation {
            primary: primary_eval,
            partner: partner_eval,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::CompiledRulePack;

    fn test_engine() -> Engine {
        Engine::new(CompiledRulePack::default())
    }

    #[test]
    fn solo_tactics_is_unilateral_while_tactician_projects_to_eligible_allies() {
        let engine = test_engine();
        let draft = CharacterDraft::default();

        // 1. Inquisitor (Outflank + Solo Tactics) flanking with Fighter ally (NO Outflank):
        // Strictly asymmetric: Inquisitor gets +2 Outflank delta (UnilateralSoloTactics),
        // Fighter gets 0 (Inactive)!
        let inquisitor = TeamworkParticipant {
            actor_id: "inquisitor".into(),
            owned_teamwork_feats: BTreeSet::from([TeamworkFeatKind::Outflank]),
            has_solo_tactics: true,
            distance_to_partner_feet: 10,
            can_see_and_hear_projector: true,
            flanking_same_target: true,
            adjacent_to_partner: false,
        };
        let fighter = TeamworkParticipant {
            actor_id: "fighter".into(),
            owned_teamwork_feats: BTreeSet::new(),
            has_solo_tactics: false,
            distance_to_partner_feet: 10,
            can_see_and_hear_projector: true,
            flanking_same_target: true,
            adjacent_to_partner: false,
        };
        let solo_eval = engine.evaluate_teamwork_pair(
            &draft,
            &inquisitor,
            &fighter,
            TeamworkFeatKind::Outflank,
        );
        assert!(solo_eval.primary.active);
        assert_eq!(
            solo_eval.primary.mode,
            TeamworkActivationMode::UnilateralSoloTactics
        );
        assert_eq!(solo_eval.primary.attack_bonus_delta, 2);
        assert!(!solo_eval.partner.active);
        assert_eq!(solo_eval.partner.mode, TeamworkActivationMode::Inactive);
        assert_eq!(solo_eval.partner.attack_bonus_delta, 0);

        // 2. Cavalier 6 activates Tactician (Outflank, 3 + 3 = 6 rounds):
        // BOTH Cavalier AND Fighter within 30 ft receive Outflank via ProjectedTactician!
        let tactician = match engine.activate_cavalier_tactician(
            &draft,
            &ActivateTacticianRequest {
                projector: "cavalier".into(),
                cavalier_level: 6,
                feat: TeamworkFeatKind::Outflank,
                use_swift_greater_tactician: false,
            },
        ) {
            Ok(v) => v,
            Err(err) => panic!("activate_cavalier_tactician failed: {err}"),
        };
        assert_eq!(tactician.duration_rounds, 6);
        assert_eq!(tactician.expires_round, 7);
        assert_eq!(tactician.remaining_uses, 1);

        let cavalier = TeamworkParticipant {
            actor_id: "cavalier".into(),
            owned_teamwork_feats: BTreeSet::from([TeamworkFeatKind::Outflank]),
            has_solo_tactics: false,
            distance_to_partner_feet: 10,
            can_see_and_hear_projector: true,
            flanking_same_target: true,
            adjacent_to_partner: false,
        };
        let projected_eval = engine.evaluate_teamwork_pair(
            &tactician.draft,
            &cavalier,
            &fighter,
            TeamworkFeatKind::Outflank,
        );
        assert!(projected_eval.primary.active);
        assert_eq!(
            projected_eval.primary.mode,
            TeamworkActivationMode::ProjectedTactician
        );
        assert!(projected_eval.partner.active);
        assert_eq!(
            projected_eval.partner.mode,
            TeamworkActivationMode::ProjectedTactician
        );
        assert_eq!(projected_eval.partner.attack_bonus_delta, 2);

        // 3. Ally outside 30-ft Tactician radius (or deafened/blinded) does NOT receive projection!
        let far_fighter = TeamworkParticipant {
            distance_to_partner_feet: 35,
            ..fighter.clone()
        };
        let far_eval = engine.evaluate_teamwork_pair(
            &tactician.draft,
            &cavalier,
            &far_fighter,
            TeamworkFeatKind::Outflank,
        );
        assert!(!far_eval.partner.active);
        assert!(!far_eval.primary.active);

        // 3b. Deactivating the Tactician aura stops projection immediately even within 10 ft!
        let mut deactivated = tactician.draft.clone();
        if let Some(aura) = deactivated
            .encounter_ledger
            .active_auras
            .get_mut(&tactician.source_key)
        {
            aura.active = false;
        }
        let deactivated_eval = engine.evaluate_teamwork_pair(
            &deactivated,
            &cavalier,
            &fighter,
            TeamworkFeatKind::Outflank,
        );
        assert!(!deactivated_eval.primary.active);
        assert!(!deactivated_eval.partner.active);

        // 4. After 6 rounds, Tactician lease expires and both revert to Inactive!
        let expired = match engine.advance_flex_encounter_rounds(&tactician.draft, 6) {
            Ok(d) => d,
            Err(err) => panic!("advance rounds failed: {err}"),
        };
        let post_exp = engine.evaluate_teamwork_pair(
            &expired,
            &cavalier,
            &fighter,
            TeamworkFeatKind::Outflank,
        );
        assert!(!post_exp.primary.active);
        assert!(!post_exp.partner.active);

        // 5. Bilateral teamwork when both own Precise Strike -> both receive +1d6!
        let rogue_a = TeamworkParticipant {
            actor_id: "rogue_a".into(),
            owned_teamwork_feats: BTreeSet::from([TeamworkFeatKind::PreciseStrike]),
            has_solo_tactics: false,
            distance_to_partner_feet: 10,
            can_see_and_hear_projector: true,
            flanking_same_target: true,
            adjacent_to_partner: false,
        };
        let rogue_b = TeamworkParticipant {
            actor_id: "rogue_b".into(),
            ..rogue_a.clone()
        };
        let bilateral = engine.evaluate_teamwork_pair(
            &draft,
            &rogue_a,
            &rogue_b,
            TeamworkFeatKind::PreciseStrike,
        );
        assert_eq!(bilateral.primary.mode, TeamworkActivationMode::Bilateral);
        assert_eq!(bilateral.primary.extra_precision_d6, 1);
        assert_eq!(bilateral.partner.mode, TeamworkActivationMode::Bilateral);
        assert_eq!(bilateral.partner.extra_precision_d6, 1);

        // 6. Level-0 or sub-L9 swift Greater Tactician returns typed EngineError::RuleFailure!
        let bad_level = engine.activate_cavalier_tactician(
            &draft,
            &ActivateTacticianRequest {
                projector: "cavalier".into(),
                cavalier_level: 0,
                feat: TeamworkFeatKind::Outflank,
                use_swift_greater_tactician: false,
            },
        );
        assert!(matches!(bad_level, Err(EngineError::RuleFailure(_))));
    }
}
