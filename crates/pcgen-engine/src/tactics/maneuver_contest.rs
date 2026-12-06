//! Edition-projected combat maneuver evaluation (`ManeuverMod { grades, flat }` + `ContestLens`).
//!
//! Wires `pcgen-core::rule_lens::ContestLens` and `pcgen-engine-core::lens_eval::combat`
//! into `Engine` encounter tactics, enforcing:
//! - 3.5e `Grapple = ReplaceMeleeAttack / Sunder = StandardAction` vs
//!   PF1 `Sunder = ReplaceMeleeAttack / Grapple = StandardAction`;
//! - Weapon `attack_delta` inheritance on `Disarm`/`Sunder`/`Trip` vs `BodyOnly`
//!   on `Grapple`/`BullRush`/`Overrun`/`DirtyTrick`/`Drag`/`Reposition`/`Steal`;
//! - PF1 & 3.5e `!target.has_condition(Prone)` Trip guard reading live `EncounterLedger`
//!   effective conditions (respecting non-destructive suppression masks);
//! - Two-component `ManeuverMod(grades, flat)` combining permanent and active flex-leased
//!   maneuver feats (`+4`/grade in 3.5e vs `+2`/grade in PF1).

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::ManeuverMod;
use pcgen_core::mechanisms::{ActorId, ConditionId};
use pcgen_core::rule_lens::{CombatManeuverKind, ContestLens, RuleLens};
use pcgen_core::weapon_modes::CreatureSize;
use pcgen_engine_core::lens_eval::combat::{
    evaluate_maneuver_check, evaluate_maneuver_defense, ActionSlotQuery, ManeuverCheckEvaluation,
    ManeuverCheckInput, ManeuverDefenseEvaluation, ManeuverDefenseInput, ManeuverLegality,
    TargetConditionState,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Request for evaluating a combat maneuver attempt under the character's active [`ContestLens`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManeuverAttemptRequest {
    pub attacker: String,
    pub target: String,
    pub maneuver: CombatManeuverKind,
    pub requested_slot: ActionSlotQuery,
    pub bab: i32,
    pub ability_mod: i32,
    pub size: CreatureSize,
    /// Active melee weapon's `combat.weapon[w].attack_delta` (ignored for `BodyOnly` maneuvers).
    pub weapon_attack_delta: i32,
    /// Additional maneuver modifier (`grades`, `flat`) beyond owned/leased maneuver feats.
    pub extra_maneuver_mod: ManeuverMod,
    pub misc_bonus: i32,
    /// Optional explicit target conditions merged with live `EncounterLedger` conditions.
    pub extra_target_conditions: Vec<String>,
    /// Optional rolled d20 (1..=20) to resolve hit/miss against `target_defense`.
    pub attacker_d20: Option<u32>,
    /// Optional defender d20 (1..=20) used for 3.5e opposed checks (`Dnd35Opposed`).
    pub defender_d20: Option<u32>,
    /// Optional target defense profile (`CMD` in PF1, opposed defense in 3.5e).
    pub target_defense: Option<ManeuverDefenseInput>,
    pub target_flat_footed: bool,
}

/// Complete report for a combat maneuver attempt under [`ContestLens`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManeuverAttemptReport {
    pub contest: ContestLens,
    pub check: ManeuverCheckEvaluation,
    pub defense: Option<ManeuverDefenseEvaluation>,
    pub derived_feat_mod: ManeuverMod,
    pub active_maneuver_feats: Vec<String>,
    pub attacker_total: Option<i32>,
    pub target_dc_or_opposed: Option<i32>,
    pub succeeded: Option<bool>,
}

fn normalize_token(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn maneuver_slug(kind: CombatManeuverKind) -> &'static str {
    match kind {
        CombatManeuverKind::BullRush => "bullrush",
        CombatManeuverKind::DirtyTrick => "dirtytrick",
        CombatManeuverKind::Disarm => "disarm",
        CombatManeuverKind::Drag => "drag",
        CombatManeuverKind::Grapple => "grapple",
        CombatManeuverKind::Overrun => "overrun",
        CombatManeuverKind::Reposition => "reposition",
        CombatManeuverKind::Steal => "steal",
        CombatManeuverKind::Sunder => "sunder",
        CombatManeuverKind::Trip => "trip",
    }
}

fn collect_actor_active_feats(draft: &CharacterDraft, actor: &str) -> BTreeSet<String> {
    let mut feats = BTreeSet::new();
    if actor.eq_ignore_ascii_case("self") {
        for (cat, key) in &draft.abilities {
            if cat.eq_ignore_ascii_case("FEAT") || cat.eq_ignore_ascii_case("ABILITY") {
                feats.insert(normalize_token(key));
            }
        }
        for rec in &draft.decisions {
            for val in rec.binding.values() {
                feats.insert(normalize_token(val));
            }
        }
    }
    let actor_id = ActorId::new(actor);
    let now_round = draft.encounter_ledger.clock.round;
    for lease in draft.encounter_ledger.timed_overlays.values() {
        if lease.actor == actor_id && lease.expires_round > now_round {
            for choice in &lease.granted_choices {
                feats.insert(normalize_token(choice));
            }
        }
    }
    feats
}

fn derive_maneuver_feat_mod(
    feats: &BTreeSet<String>,
    kind: CombatManeuverKind,
) -> (ManeuverMod, Vec<String>) {
    let slug = maneuver_slug(kind);
    let improved = format!("improved{slug}");
    let greater = format!("greater{slug}");
    let mut grades = 0i32;
    let mut matched = Vec::new();

    if feats.contains(&improved) {
        grades = grades.saturating_add(1);
        matched.push(format!("improved_{slug}"));
    }
    if feats.contains(&greater) {
        grades = grades.saturating_add(1);
        matched.push(format!("greater_{slug}"));
    }
    let deft_applies = matches!(
        kind,
        CombatManeuverKind::DirtyTrick
            | CombatManeuverKind::Disarm
            | CombatManeuverKind::Reposition
            | CombatManeuverKind::Steal
            | CombatManeuverKind::Trip
    );
    if deft_applies && feats.contains("deftmaneuvers") && !feats.contains(&improved) {
        grades = grades.saturating_add(1);
        matched.push("deft_maneuvers".into());
    }
    let powerful_applies = matches!(
        kind,
        CombatManeuverKind::BullRush
            | CombatManeuverKind::Drag
            | CombatManeuverKind::Overrun
            | CombatManeuverKind::Sunder
    );
    if powerful_applies && feats.contains("powerfulmaneuvers") && !feats.contains(&improved) {
        grades = grades.saturating_add(1);
        matched.push("powerful_maneuvers".into());
    }

    (ManeuverMod::new(grades, 0), matched)
}

fn collect_target_conditions(
    draft: &CharacterDraft,
    target: &str,
    extra: &[String],
) -> TargetConditionState {
    let mut state = TargetConditionState::new();
    let actor_id = ActorId::new(target);

    for active in draft.encounter_ledger.effective_conditions(&actor_id) {
        state.add_condition(active.condition.as_str());
    }
    for cond in &draft.class_play.scene.encounter.conditions {
        if cond.target == target && cond.remaining_seconds != Some(0) {
            let cond_id = ConditionId::new(cond.name.trim().to_ascii_lowercase());
            if !draft
                .encounter_ledger
                .is_condition_suppressed(&actor_id, &cond_id)
            {
                state.add_condition(&cond.name);
            }
        }
    }
    for raw in extra {
        let cond_id = ConditionId::new(raw.trim().to_ascii_lowercase());
        if !draft
            .encounter_ledger
            .is_condition_suppressed(&actor_id, &cond_id)
        {
            state.add_condition(raw);
        }
    }
    state
}

impl Engine {
    /// Resolve `draft`'s effective 8-axis [`RuleLens`] directly from `pack` and `draft`
    /// (honoring `draft.active_lens_id` and per-character `draft.horizon_lens` precedence).
    pub fn effective_rule_lens_for_draft(&self, draft: &CharacterDraft) -> RuleLens {
        let base = draft
            .active_lens_id
            .as_ref()
            .and_then(|id| self.pack().rule_lenses.get(id).cloned())
            .unwrap_or_else(|| self.pack().active_rule_lens());
        let horizon = draft.effective_horizon_lens(&base.horizon).clone();
        RuleLens {
            id: base.id,
            frame: base.frame,
            horizon,
        }
    }

    /// Resolve `draft`'s active [`ContestLens`] (`Dnd35Opposed` vs `Pf1CmbCmd`).
    pub fn effective_contest_lens(&self, draft: &CharacterDraft) -> ContestLens {
        self.effective_rule_lens_for_draft(draft).horizon.contest
    }

    /// Evaluate combat maneuver defense (`CMD` / flat-footed `CMD` in PF1, opposed modifier in 3.5e).
    pub fn evaluate_maneuver_defense_for_draft(
        &self,
        draft: &CharacterDraft,
        input: ManeuverDefenseInput,
    ) -> ManeuverDefenseEvaluation {
        let contest = self.effective_contest_lens(draft);
        evaluate_maneuver_defense(contest, input)
    }

    /// Evaluate a combat maneuver attempt under `draft`'s active [`ContestLens`], enforcing
    /// 3.5e vs PF1 action-slot substitution, weapon `attack_delta` inheritance vs `BodyOnly`,
    /// `!target.has_condition(Prone)` Trip guards, and `ManeuverMod(grades, flat)` projection.
    pub fn evaluate_maneuver_attempt(
        &self,
        draft: &CharacterDraft,
        req: &ManeuverAttemptRequest,
    ) -> EngineResult<ManeuverAttemptReport> {
        if let Some(roll) = req.attacker_d20 {
            if !(1..=20).contains(&roll) {
                return Err(EngineError::invalid_input(
                    "Attacker maneuver d20 roll must be between 1 and 20",
                ));
            }
        }
        if let Some(roll) = req.defender_d20 {
            if !(1..=20).contains(&roll) {
                return Err(EngineError::invalid_input(
                    "Defender opposed d20 roll must be between 1 and 20",
                ));
            }
        }

        let contest = self.effective_contest_lens(draft);
        let active_feats = collect_actor_active_feats(draft, &req.attacker);
        let (derived_feat_mod, active_maneuver_feats) =
            derive_maneuver_feat_mod(&active_feats, req.maneuver);
        let combined_mod = derived_feat_mod.combine(req.extra_maneuver_mod);
        let target_conditions =
            collect_target_conditions(draft, &req.target, &req.extra_target_conditions);

        let input = ManeuverCheckInput {
            maneuver: req.maneuver,
            requested_slot: req.requested_slot,
            bab: req.bab,
            ability_mod: req.ability_mod,
            size: req.size,
            maneuver_mod: combined_mod,
            weapon_attack_delta: req.weapon_attack_delta,
            misc_bonus: req.misc_bonus,
            target_conditions,
        };
        let check = evaluate_maneuver_check(contest, &input);
        let defense = req
            .target_defense
            .map(|def| evaluate_maneuver_defense(contest, def));

        let attacker_total = req
            .attacker_d20
            .map(|d20| (d20 as i32).saturating_add(check.total_check_bonus));

        let (target_dc_or_opposed, succeeded) = match (check.legality, attacker_total, defense) {
            (ManeuverLegality::Blocked(_), _, _) => (None, Some(false)),
            (ManeuverLegality::Allowed, Some(atk_total), Some(def_eval)) => match contest {
                ContestLens::Pf1CmbCmd => {
                    let cmd = if req.target_flat_footed {
                        def_eval.flat_footed_defense
                    } else {
                        def_eval.defense
                    };
                    (Some(cmd), Some(atk_total >= cmd))
                }
                ContestLens::Dnd35Opposed => {
                    let def_roll = req.defender_d20.unwrap_or(10) as i32;
                    let def_total = def_roll.saturating_add(def_eval.defense);
                    let won = atk_total > def_total
                        || (atk_total == def_total && check.total_check_bonus > def_eval.defense);
                    (Some(def_total), Some(won))
                }
            },
            _ => (None, None),
        };

        Ok(ManeuverAttemptReport {
            contest,
            check,
            defense,
            derived_feat_mod,
            active_maneuver_feats,
            attacker_total,
            target_dc_or_opposed,
            succeeded,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::coords::LensId;
    use pcgen_core::encounter_ledger::AcquireLeaseRequest;
    use pcgen_core::mechanisms::{ActionEconomyCost, MechanismId};
    use pcgen_core::rule_lens::{HorizonLens, ManeuverSlotMode, ManeuverWeaponUsage};
    use pcgen_core::CompiledRulePack;
    use pcgen_engine_core::lens_eval::combat::ManeuverBlockReason;

    fn lens_engine() -> Engine {
        let mut pack = CompiledRulePack::default();
        pack.rule_lenses
            .insert(LensId::new("dnd35"), RuleLens::dnd35());
        pack.rule_lenses
            .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
        pack.default_lens_id = Some(LensId::new("dnd35"));
        Engine::new(pack)
    }

    #[test]
    fn contest_lens_enforces_grapple_sunder_flip_and_weapon_delta_inheritance() {
        let engine = lens_engine();
        let mut draft_35 = CharacterDraft::default();
        draft_35
            .abilities
            .push(("FEAT".into(), "Improved Sunder".into()));

        // 1. 3.5e: Grapple = ReplaceMeleeAttack (BodyOnly), Sunder = StandardAction (InheritsWeaponDelta)
        let grapple_req = ManeuverAttemptRequest {
            attacker: "self".into(),
            target: "orc".into(),
            maneuver: CombatManeuverKind::Grapple,
            requested_slot: ActionSlotQuery::MeleeAttackReplacement,
            bab: 6,
            ability_mod: 4,
            size: CreatureSize::Medium,
            weapon_attack_delta: 5,
            extra_maneuver_mod: ManeuverMod::new(1, 0),
            misc_bonus: 0,
            extra_target_conditions: Vec::new(),
            attacker_d20: Some(12),
            defender_d20: Some(10),
            target_defense: None,
            target_flat_footed: false,
        };
        let g35 = match engine.evaluate_maneuver_attempt(&draft_35, &grapple_req) {
            Ok(v) => v,
            Err(err) => panic!("3.5e grapple eval failed: {err}"),
        };
        assert_eq!(g35.contest, ContestLens::Dnd35Opposed);
        assert_eq!(g35.check.legality, ManeuverLegality::Allowed);
        assert_eq!(
            g35.check.rule.slot_mode,
            ManeuverSlotMode::ReplaceMeleeAttack
        );
        assert_eq!(g35.check.rule.weapon_usage, ManeuverWeaponUsage::BodyOnly);
        assert_eq!(g35.check.inherited_weapon_delta, 0);
        // 6 BAB + 4 STR + 1*4 (3.5e maneuver grade) = 14
        assert_eq!(g35.check.total_check_bonus, 14);

        let sunder_req = ManeuverAttemptRequest {
            maneuver: CombatManeuverKind::Sunder,
            extra_maneuver_mod: ManeuverMod::ZERO,
            ..grapple_req.clone()
        };
        let s35 = match engine.evaluate_maneuver_attempt(&draft_35, &sunder_req) {
            Ok(v) => v,
            Err(err) => panic!("3.5e sunder eval failed: {err}"),
        };
        assert_eq!(
            s35.check.legality,
            ManeuverLegality::Blocked(ManeuverBlockReason::RequiresStandardAction)
        );
        assert_eq!(s35.check.inherited_weapon_delta, 5);
        assert_eq!(s35.check.resolved_maneuver_mod, 4);

        // 2. PF1: Grapple = StandardAction (BodyOnly), Sunder = ReplaceMeleeAttack (InheritsWeaponDelta)
        let mut draft_pf1 = draft_35;
        draft_pf1.horizon_lens = Some(HorizonLens::pf1_core());

        let gpf1 = match engine.evaluate_maneuver_attempt(&draft_pf1, &grapple_req) {
            Ok(v) => v,
            Err(err) => panic!("PF1 grapple eval failed: {err}"),
        };
        assert_eq!(gpf1.contest, ContestLens::Pf1CmbCmd);
        assert_eq!(
            gpf1.check.legality,
            ManeuverLegality::Blocked(ManeuverBlockReason::RequiresStandardAction)
        );
        assert_eq!(gpf1.check.inherited_weapon_delta, 0);
        assert_eq!(gpf1.check.resolved_maneuver_mod, 2);

        let spf1 = match engine.evaluate_maneuver_attempt(&draft_pf1, &sunder_req) {
            Ok(v) => v,
            Err(err) => panic!("PF1 sunder eval failed: {err}"),
        };
        assert_eq!(spf1.check.legality, ManeuverLegality::Allowed);
        assert_eq!(spf1.check.inherited_weapon_delta, 5);
        assert_eq!(spf1.check.resolved_maneuver_mod, 2);
        // 6 BAB + 4 STR + 2 Improved Sunder + 5 weapon attack_delta = 17
        assert_eq!(spf1.check.total_check_bonus, 17);
    }

    #[test]
    fn pf1_trip_prone_guard_reads_ledger_suppression_and_leased_maneuver_feats() {
        let engine = lens_engine();
        let mut draft = CharacterDraft {
            horizon_lens: Some(HorizonLens::pf1_core()),
            ..CharacterDraft::default()
        };
        draft
            .abilities
            .push(("FEAT".into(), "Improved Trip".into()));

        // Lease Greater Trip via Martial Flexibility in EncounterLedger!
        let lease_res = draft
            .encounter_ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: ActorId::new("self"),
                mechanism_id: MechanismId::new("brawler:martial_flexibility"),
                overlay_kind: "martial_flexibility".into(),
                concurrency: None,
                granted_choices: vec!["Greater Trip".into()],
                duration_rounds: 10,
                action_cost: ActionEconomyCost::Move,
                daily_lock_key: None,
                evict_ids: Vec::new(),
            });
        assert!(lease_res.is_ok());

        // Apply Prone to target in EncounterLedger -> Trip must be BLOCKED!
        let cond_res = draft.encounter_ledger.apply_condition(
            ActorId::new("bandit"),
            "cond:trip1".into(),
            ConditionId::new("prone"),
            "Trip".into(),
            None,
        );
        assert!(cond_res.is_ok());

        let trip_req = ManeuverAttemptRequest {
            attacker: "self".into(),
            target: "bandit".into(),
            maneuver: CombatManeuverKind::Trip,
            requested_slot: ActionSlotQuery::MeleeAttackReplacement,
            bab: 8,
            ability_mod: 4,
            size: CreatureSize::Medium,
            weapon_attack_delta: 3,
            extra_maneuver_mod: ManeuverMod::new(0, 2), // Gauntlets of the Skilled Maneuver
            misc_bonus: 0,
            extra_target_conditions: Vec::new(),
            attacker_d20: Some(10),
            defender_d20: None,
            target_defense: Some(ManeuverDefenseInput {
                bab: 6,
                str_mod: 3,
                dex_mod: 2,
                size: CreatureSize::Medium,
                deflection_bonus: 1,
                dodge_bonus: 1,
                misc_ac_cmd_bonus: 0,
                maneuver_defense_mod: ManeuverMod::ZERO,
            }),
            target_flat_footed: false,
        };

        let blocked = match engine.evaluate_maneuver_attempt(&draft, &trip_req) {
            Ok(v) => v,
            Err(err) => panic!("trip blocked eval failed: {err}"),
        };
        assert_eq!(
            blocked.check.legality,
            ManeuverLegality::Blocked(ManeuverBlockReason::TargetAlreadyProne)
        );
        assert_eq!(blocked.succeeded, Some(false));
        // Owned Improved Trip + Leased Greater Trip -> grades = 2!
        assert_eq!(blocked.derived_feat_mod, ManeuverMod::new(2, 0));
        // PF1: 2*2 + 2 flat = 6; total = 8 BAB + 4 STR + 6 mod + 3 weapon delta = 21
        assert_eq!(blocked.check.resolved_maneuver_mod, 6);
        assert_eq!(blocked.check.total_check_bonus, 21);

        // Remove Prone -> Trip is ALLOWED and hits CMD 23 with 10 + 21 = 31!
        draft
            .encounter_ledger
            .remove_condition(&ActorId::new("bandit"), &ConditionId::new("prone"));
        let allowed = match engine.evaluate_maneuver_attempt(&draft, &trip_req) {
            Ok(v) => v,
            Err(err) => panic!("trip allowed eval failed: {err}"),
        };
        assert_eq!(allowed.check.legality, ManeuverLegality::Allowed);
        assert_eq!(allowed.attacker_total, Some(31));
        assert_eq!(allowed.target_dc_or_opposed, Some(23));
        assert_eq!(allowed.succeeded, Some(true));

        // Same combined ManeuverMod(2, 2) under 3.5e projects to 2*4 + 2 = 10!
        draft.horizon_lens = Some(HorizonLens::dnd35());
        let dnd35_trip = match engine.evaluate_maneuver_attempt(&draft, &trip_req) {
            Ok(v) => v,
            Err(err) => panic!("3.5e trip eval failed: {err}"),
        };
        assert_eq!(dnd35_trip.check.resolved_maneuver_mod, 10);
        assert_eq!(dnd35_trip.check.total_check_bonus, 8 + 4 + 10 + 3);

        // Out-of-range d20 produces typed EngineError::InvalidInput!
        let mut bad_roll = trip_req;
        bad_roll.attacker_d20 = Some(25);
        assert!(matches!(
            engine.evaluate_maneuver_attempt(&draft, &bad_roll),
            Err(EngineError::InvalidInput(_))
        ));
    }
}
