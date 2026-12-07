use super::{active, divine_grace_bonus};
use crate::{
    mechanism_vm::{DamageDefenseContext, DamagePipelineReport, VmEvent},
    primitives::timed::{is_active_at, SECONDS_PER_HOUR},
    CharacterDraft, EngineError, EngineResult,
};
use pcgen_core::{
    abstract_values::DiceTerm,
    encounter_ledger::EncounterLedger,
    mechanisms::{
        ActionEconomyCost, ActorId, ConditionId, DamageKindTag, DamageStageHook,
        DamageTransformSpec, HookTag, HookTrigger, MechanismAtom, MechanismSpec, ParamSpec, PoolId,
        PoolKind, PoolResetCadence, PoolSpec, RiderHookSpec, RiderPayload,
    },
    rule_lens::RuleLens,
};
use std::collections::BTreeSet;

pub(super) const MOUNT_DEATH_WINDOW_SECONDS: u64 = 30 * 24 * SECONDS_PER_HOUR;
pub(super) const LAY_ON_HANDS_POOL_KEY: &str = "Paladin: Lay on Hands";
/// Canonical `EncounterLedger` pool ID for Paladin Lay on Hands (both 3.5e point-pool and PF1 uses).
pub const PF1_LAY_ON_HANDS_POOL_ID: &str = "lay_on_hands";
/// Canonical open `InvokeHook` tag emitted by PF1 Lay on Hands so Mercies attach declaratively.
pub const PF1_LAY_ON_HANDS_HOOK_TAG: &str = "lay_on_hands";

/// Resolved PF1 Lay on Hands pool capacity and healing/damage die progression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pf1LayOnHandsProfile {
    pub paladin_level: u32,
    pub charisma_mod: i32,
    pub extra_lay_on_hands_feats: u32,
    pub daily_uses: u32,
    pub dice_count: u32,
}

/// Optional non-destructive condition suppression mask attached to a PF1 Lay on Hands touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pf1MercySuppressionMask {
    pub mask_id: String,
    pub label: String,
    pub required_feature: String,
    pub suppressed_conditions: BTreeSet<ConditionId>,
    pub duration_rounds: Option<u32>,
}

/// Caller request for PF1 Lay on Hands evaluated via `MechanismIR` / `MechanismVm`.
#[derive(Debug, Clone)]
pub struct Pf1LayOnHandsRequest<'a> {
    pub target: &'a str,
    pub target_is_undead: bool,
    pub dice_rolls: &'a [u32],
    pub open_riders: &'a [RiderHookSpec],
    pub owned_features: &'a BTreeSet<String>,
    pub suppression_masks: &'a [Pf1MercySuppressionMask],
    pub target_defense: Option<DamageDefenseContext>,
}

/// Deterministic outcome of invoking PF1 Lay on Hands through `MechanismVm`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pf1LayOnHandsOutcome {
    pub ledger: EncounterLedger,
    pub action_cost: ActionEconomyCost,
    pub pool_remaining: u32,
    pub pool_capacity: u32,
    pub dice_count: u32,
    pub dice_sum: i64,
    pub healed_hp: i64,
    pub damage_report: Option<DamagePipelineReport>,
    pub triggered_riders: Vec<String>,
    pub applied_suppression_masks: Vec<String>,
    pub events: Vec<VmEvent>,
}

pub(super) fn resolve_paladin_rule_lens(
    pack: &pcgen_core::CompiledRulePack,
    d: &CharacterDraft,
) -> RuleLens {
    let base = d
        .active_lens_id
        .as_ref()
        .and_then(|id| pack.rule_lenses.get(id).cloned())
        .unwrap_or_else(|| pack.active_rule_lens());
    let horizon = d.effective_horizon_lens(&base.horizon).clone();
    RuleLens {
        id: base.id,
        frame: base.frame,
        horizon,
    }
}

/// Count stackable *Extra Lay on Hands* feat instances recorded on `d`.
pub fn extra_lay_on_hands_count(d: &CharacterDraft) -> u32 {
    d.abilities
        .iter()
        .filter(|(_, name)| {
            let trimmed = name.trim();
            trimmed.eq_ignore_ascii_case("Extra Lay on Hands")
                || trimmed.eq_ignore_ascii_case("extra_lay_on_hands")
        })
        .count() as u32
}

pub(super) fn normalize_feature_token(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

pub(super) fn require_capable_paladin_actor(
    d: &CharacterDraft,
    ledger: &EncounterLedger,
) -> EngineResult<()> {
    if d.class_play
        .scene
        .actors
        .get("self")
        .is_some_and(|a| a.dead || a.unconscious)
    {
        return Err(EngineError::rule_failure(
            "An unconscious or dead Paladin cannot use Lay on Hands",
        ));
    }
    let self_id = ActorId::new("self");
    for cond in ["unconscious", "paralyzed", "dazed", "stunned"] {
        if ledger.has_effective_condition(&self_id, &ConditionId::new(cond)) {
            return Err(EngineError::rule_failure(format!(
                "An incapacitated Paladin ({cond}) cannot use Lay on Hands"
            )));
        }
    }
    Ok(())
}
pub(super) fn has_hands_of_a_healer(d: &CharacterDraft) -> bool {
    d.abilities.iter().any(|(_, name)| {
        let trimmed = name.trim();
        trimmed.eq_ignore_ascii_case("Hands of a Healer")
            || trimmed.eq_ignore_ascii_case("hands_of_a_healer")
    })
}

/// Compact declarative PF1 Lay on Hands base `MechanismSpec`.
///
/// Emits `HookTag("lay_on_hands")` so Mercies subscribe openly via [`RiderHookSpec`] with
/// zero monolithic `If-HasFact` chains inside base Lay on Hands.
pub fn pf1_lay_on_hands_spec(
    max_uses: u32,
    dice_count: u32,
    self_target: bool,
    harm_undead: bool,
) -> MechanismSpec {
    let action = if self_target {
        ActionEconomyCost::Swift
    } else {
        ActionEconomyCost::Standard
    };
    let mut spec = MechanismSpec::new("paladin_lay_on_hands", "Lay on Hands", action);
    spec.emits_invoke_hooks
        .push(HookTag::new(PF1_LAY_ON_HANDS_HOOK_TAG));
    spec.params.push(ParamSpec::TargetActor {
        name: "target".to_string(),
        label: "Target".to_string(),
        required: true,
        allow_self: true,
    });
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(PF1_LAY_ON_HANDS_POOL_ID),
        max_charges: max_uses,
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::DiscreteUses,
        clamp_to_remaining: false,
    }));
    if harm_undead && dice_count > 0 {
        spec.atoms
            .push(MechanismAtom::DamageTransform(DamageTransformSpec {
                transform_id: "lay_on_hands_positive_damage".to_string(),
                stage: DamageStageHook::RawDice {
                    term: DiceTerm::dice_only(dice_count, 6),
                    empowered: false,
                    maximized: false,
                    damage_kind: DamageKindTag::Positive,
                    bypass_traits: BTreeSet::new(),
                    weapon_enhancement: 0,
                },
            }));
    }
    spec
}

/// Declarative 3.5e Point-Pool Lay on Hands `MechanismSpec` (divisible HP point spending).
pub fn dnd35_lay_on_hands_spec(
    capacity: u32,
    spend_points: u32,
    clamp_to_remaining: bool,
) -> MechanismSpec {
    let mut spec = MechanismSpec::new(
        "paladin_lay_on_hands_point_pool",
        "Lay on Hands (Point Pool)",
        ActionEconomyCost::Standard,
    );
    spec.params.push(ParamSpec::TargetActor {
        name: "target".to_string(),
        label: "Target".to_string(),
        required: true,
        allow_self: true,
    });
    spec.params.push(ParamSpec::Integer {
        name: "points".to_string(),
        label: "HP Points to Spend".to_string(),
        min: 1,
        max: i32::try_from(capacity.max(1)).unwrap_or(i32::MAX),
        default_value: i32::try_from(spend_points.max(1)).unwrap_or(1),
    });
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(PF1_LAY_ON_HANDS_POOL_ID),
        max_charges: capacity,
        spend_cost: spend_points,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::PointPool,
        clamp_to_remaining,
    }));
    spec
}

/// Build an independent declarative PF1 Mercy rider subscribing to `InvokeHook("lay_on_hands")`.
///
/// Any new Mercy attaches purely by constructing a [`RiderHookSpec`] through this helper
/// without modifying base Lay on Hands logic.
pub fn pf1_mercy_rider(
    rider_id: impl Into<String>,
    label: impl Into<String>,
    required_feature: impl Into<String>,
    cured_conditions: &[&str],
) -> RiderHookSpec {
    RiderHookSpec {
        rider_id: rider_id.into(),
        label: label.into(),
        trigger: HookTrigger::InvokeHook {
            hook_tag: HookTag::new(PF1_LAY_ON_HANDS_HOOK_TAG),
        },
        required_features: vec![required_feature.into()],
        payload: RiderPayload::CureConditions {
            conditions: cured_conditions
                .iter()
                .map(|name| ConditionId::new(*name))
                .collect(),
        },
    }
}

/// Wrap an open Mercy [`RiderHookSpec`] into a rider-only [`MechanismSpec`] so
/// `evaluate_mechanism_desk` projects it onto the Lay on Hands play card automatically.
pub fn pf1_mercy_mechanism_spec(rider: RiderHookSpec) -> MechanismSpec {
    let mut spec = MechanismSpec::new(
        rider.rider_id.clone(),
        rider.label.clone(),
        ActionEconomyCost::NonAction,
    );
    spec.atoms.push(MechanismAtom::OpenRider(rider));
    spec
}

/// Core PF1 Paladin Mercies (levels 3, 6, 9, and 12) expressed as open-hook riders.
pub fn standard_pf1_mercy_riders() -> Vec<RiderHookSpec> {
    vec![
        pf1_mercy_rider(
            "mercy_fatigued",
            "Mercy: Fatigued",
            "mercy_fatigued",
            &["fatigued"],
        ),
        pf1_mercy_rider("mercy_shaken", "Mercy: Shaken", "mercy_shaken", &["shaken"]),
        pf1_mercy_rider(
            "mercy_sickened",
            "Mercy: Sickened",
            "mercy_sickened",
            &["sickened"],
        ),
        pf1_mercy_rider("mercy_dazed", "Mercy: Dazed", "mercy_dazed", &["dazed"]),
        pf1_mercy_rider(
            "mercy_diseased",
            "Mercy: Diseased",
            "mercy_diseased",
            &["diseased"],
        ),
        pf1_mercy_rider(
            "mercy_staggered",
            "Mercy: Staggered",
            "mercy_staggered",
            &["staggered"],
        ),
        pf1_mercy_rider("mercy_cursed", "Mercy: Cursed", "mercy_cursed", &["cursed"]),
        pf1_mercy_rider(
            "mercy_exhausted",
            "Mercy: Exhausted",
            "mercy_exhausted",
            &["exhausted", "fatigued"],
        ),
        pf1_mercy_rider(
            "mercy_frightened",
            "Mercy: Frightened",
            "mercy_frightened",
            &["frightened", "shaken"],
        ),
        pf1_mercy_rider(
            "mercy_nauseated",
            "Mercy: Nauseated",
            "mercy_nauseated",
            &["nauseated"],
        ),
        pf1_mercy_rider(
            "mercy_poisoned",
            "Mercy: Poisoned",
            "mercy_poisoned",
            &["poisoned"],
        ),
        pf1_mercy_rider(
            "mercy_blinded",
            "Mercy: Blinded",
            "mercy_blinded",
            &["blinded"],
        ),
        pf1_mercy_rider(
            "mercy_deafened",
            "Mercy: Deafened",
            "mercy_deafened",
            &["deafened"],
        ),
        pf1_mercy_rider(
            "mercy_paralyzed",
            "Mercy: Paralyzed",
            "mercy_paralyzed",
            &["paralyzed"],
        ),
        pf1_mercy_rider(
            "mercy_stunned",
            "Mercy: Stunned",
            "mercy_stunned",
            &["stunned"],
        ),
    ]
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PaladinRemoveDiseaseRequest<'a> {
    pub target: &'a str,
    pub resistance_lowered: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub suppressed: bool,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub sr_die: Option<u32>,
    pub save_waived: bool,
    pub fortitude_die: Option<u32>,
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PaladinLayOnHandsRequest<'a> {
    pub target: &'a str,
    pub points: u32,
    pub touch_roll: Option<u32>,
    pub clamp_to_remaining: bool,
    pub massive_roll: Option<u32>,
}

pub(super) fn require_mount_recall_eligibility_checked(d: &CharacterDraft) -> EngineResult<()> {
    if let Some(death) = d.class_play.companions.paladin_mount_deaths.last() {
        let now = d.class_play.scene.encounter.seconds;
        if is_active_at(
            death.seconds.saturating_add(MOUNT_DEATH_WINDOW_SECONDS),
            now,
            false,
            false,
        ) && d.level_in_class("Paladin") <= death.paladin_level
        {
            return Err(EngineError::rule_failure(
                "Mount death prevents recall or replacement for thirty days or until a new Paladin level, even after resurrection",
            ));
        }
    }
    Ok(())
}

/// Registered baseline saves include the raw-profile Charisma grace amount;
/// encounter Charisma damage/penalties change its native contribution.
pub(crate) fn divine_grace_save_delta(d: &CharacterDraft, target: &str) -> EngineResult<i32> {
    if target == "self" && d.level_in_class("Divine Mind") >= 4 {
        if let Some((included, source)) = &d.class_play.psionics.divine_mind_grace_baseline {
            if !(0..=500).contains(included) || source.trim().is_empty() {
                return Err(EngineError::invalid_input(
                    "Record valid Divine Grace save provenance",
                ));
            }
            let current = crate::necromancy::score(&d.class_play, target, "CHA")?;
            return Ok(divine_grace_bonus(d, current) - included);
        }
        if d.class_play.psionics.divine_mind_fall.is_some() {
            return Err(EngineError::missing_evidence(
                "Record the Divine Grace contribution already included in registered self saves before resolving an ex-Divine Mind save",
            ));
        }
    }
    if target != "self"
        || !(d.level_in_class("Paladin") >= 2 && active(d)
            || d.level_in_class("Divine Mind") >= 4 && crate::divine_mind::active(d))
    {
        return Ok(0);
    }
    let base = *d
        .class_play
        .divine
        .necromancy
        .actors
        .get(target)
        .and_then(|actor| actor.scores.get("CHA"))
        .ok_or_else(|| {
            EngineError::missing_evidence(
                "Record base Charisma before applying native Divine Grace save changes",
            )
        })?;
    let current = crate::necromancy::score(&d.class_play, target, "CHA")?;
    Ok(divine_grace_bonus(d, current) - divine_grace_bonus(d, base))
}

pub(crate) fn courage_active(d: &CharacterDraft) -> bool {
    active(d)
        && d.level_in_class("Paladin") >= 3
        && !d.encounter_ledger.has_paladin_courage_suppression()
        && !crate::combat::condition(&d.class_play, "self", "unconscious")
        && d.class_play
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| !actor.dead && !actor.unconscious)
}

pub(crate) fn mount_present(d: &CharacterDraft, target: &str) -> bool {
    let now = d.class_play.scene.encounter.seconds;
    active(d)
        && d.level_in_class("Paladin") >= 5
        && d.class_play
            .companions
            .paladin_mount
            .as_ref()
            .is_some_and(|mount| {
                mount.actor_id == target
                    && mount.absent_actor.is_none()
                    && mount
                        .called_until
                        .is_some_and(|until| is_active_at(until, now, false, false))
                    && d.class_play
                        .scene
                        .actors
                        .get(target)
                        .is_some_and(|actor| !actor.dead)
            })
}

pub(crate) fn mount_spell_resistance(d: &CharacterDraft, target: &str) -> u32 {
    if !mount_present(d, target) || d.level_in_class("Paladin") < 15 {
        return 0;
    }
    d.level_in_class("Paladin")
        .saturating_sub(crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32)
        + 5
}

pub(crate) fn fear_immune(d: &CharacterDraft, target: &str) -> bool {
    target == "self" && courage_active(d)
}

pub(crate) fn courage_ally_bonus(d: &CharacterDraft, target: &str) -> i32 {
    if target == "self" || !courage_active(d) {
        return 0;
    }
    let Some(origin) = d.class_play.scene.actors.get("self") else {
        return 0;
    };
    let Some(ally) = d.class_play.scene.actors.get(target) else {
        return 0;
    };
    if ally.allied
        && !ally.dead
        && crate::monk_actions::actor_plane(&d.class_play, "self")
            == crate::monk_actions::actor_plane(&d.class_play, target)
        && crate::targeting::distance(origin, ally) <= 10
    {
        4
    } else {
        0
    }
}

pub(super) struct ValidatedRemoveDisease {
    pub(super) snapshot: crate::CharacterSnapshot,
    pub(super) caster_level: i32,
    pub(super) allowance: u32,
}
