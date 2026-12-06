//! Unified `EngineResult`-native companion/familiar encounter lifecycle core.
//!
//! Centralizes shared validation, geometry, spell sharing, touch-spell delivery,
//! stat/save derivation, and summon/dismiss/death lockout mechanics across all
//! `companions/` modules, backed by [`SubordinateEntity`] and [`EncounterLedger`]
//! (`timed_overlays`, `active_auras`, `relational_marks`, `pools`, `cooldown_lockouts`).

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, EncounterPlane, SceneActor, TargetBody, TargetPath},
    coords::{AuraSourceKey, LeaseId},
    domain::SpellDefinition,
    druid::{AnimalCompanionSelection, CompanionSharedSpell, CompanionSpellMode},
    encounter_ledger::{
        AcquireLeaseRequest, ActiveAuraState, ApplyMarkRequest, CooldownLockout, EncounterLedger,
        LedgerError, LockoutKey, PoolKey, RelationalMarkKey,
    },
    magic::{CastRequest, SpellRange},
    mechanisms::{ActionEconomyCost, ActorId, ChannelDelta, MechanismId, PoolId, PoolResetCadence},
    subordinates::{SubordinateEntity, SubordinateKind},
    tactics::{ChannelState, ChargeMode},
};

/// Seconds in a 24-hour ceremony / creation / dispel reformation window.
pub const SECONDS_PER_DAY: u64 = 86_400;

/// Continuing leash distance for SRD/PF1 Share Spells (`ShareSelf` mode).
pub const SHARE_SPELLS_MAX_FEET: u32 = 5;

/// `EncounterLedger::timed_overlays` kind for active Share Spells links.
pub const SHARE_SPELLS_OVERLAY_KIND: &str = "subordinate_share_spells";

/// `EncounterLedger::relational_marks` kind for active Share Spells bonds.
pub const SHARE_SPELLS_MARK_KIND: &str = "share_spells_link";

/// `EncounterLedger::relational_marks` kind for held Deliver Touch Spells charges.
pub const DELIVER_TOUCH_MARK_KIND: &str = "deliver_touch_charge";

/// `EncounterLedger::pools` pool ID for held Deliver Touch Spells charges.
pub const DELIVER_TOUCH_POOL_ID: &str = "subordinate.deliver_touch_charges";

/// `EncounterLedger::active_auras` key prefix for Hexblade Dark Companion `-2` aura.
pub const DARK_COMPANION_AURA_PREFIX: &str = "subordinate:dark_companion";

/// `EncounterLedger::active_auras` key prefix for proximity-gated Familiar Alertness.
pub const FAMILIAR_ALERTNESS_AURA_PREFIX: &str = "subordinate:familiar_alertness";

/// `EncounterLedger::timed_overlays` kind for active Augment Familiar sessions.
pub const AUGMENT_FAMILIAR_OVERLAY_KIND: &str = "augment_familiar_session";

/// `EncounterLedger::cooldown_lockouts` kind for 24-hour Animal Companion replacement ceremonies.
pub const COMPANION_CEREMONY_LOCKOUT_KIND: &str = "companion_replacement_ceremony";

/// `EncounterLedger::cooldown_lockouts` kind for 24-hour Dark Companion dispel reformation.
pub const DARK_COMPANION_DISPEL_LOCKOUT_KIND: &str = "dark_companion_dispel_reform";

/// `EncounterLedger::cooldown_lockouts` kind for year-and-day familiar death/dismissal lockouts.
pub const FAMILIAR_REPLACEMENT_LOCKOUT_KIND: &str = "familiar_replacement_wait";

/// Ergonomic bridge from unmigrated `Result<T, String>` helpers into [`EngineResult`].
pub(crate) trait LegacyResultExt<T> {
    fn into_engine(self) -> EngineResult<T>;
}

impl<T> LegacyResultExt<T> for Result<T, String> {
    fn into_engine(self) -> EngineResult<T> {
        self.map_err(EngineError::from_legacy)
    }
}

impl<T> LegacyResultExt<T> for EngineResult<T> {
    fn into_engine(self) -> EngineResult<T> {
        self
    }
}

/// Concise typed-error conversions for `Option<T>` inside the `companions` domain.
pub(crate) trait OptionErrExt<T> {
    fn ok_rule(self, msg: &str) -> EngineResult<T>;
    fn ok_input(self, msg: &str) -> EngineResult<T>;
    fn ok_evidence(self, msg: &str) -> EngineResult<T>;
    fn ok_data(self, msg: &str) -> EngineResult<T>;
    fn ok_overflow(self, msg: &str) -> EngineResult<T>;
}

impl<T> OptionErrExt<T> for Option<T> {
    fn ok_rule(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::rule_failure(msg))
    }
    fn ok_input(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::invalid_input(msg))
    }
    fn ok_evidence(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::missing_evidence(msg))
    }
    fn ok_data(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::rule_data(msg))
    }
    fn ok_overflow(self, msg: &str) -> EngineResult<T> {
        self.ok_or_else(|| EngineError::overflow(msg))
    }
}

pub(crate) fn reject_rule(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::rule_failure(msg));
    }
    Ok(())
}

pub(crate) fn reject_input(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::invalid_input(msg));
    }
    Ok(())
}

pub(crate) fn reject_missing(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::missing_evidence(msg));
    }
    Ok(())
}

pub(crate) fn reject_unimpl(bad: bool, msg: &str) -> EngineResult<()> {
    if bad {
        return Err(EngineError::not_implemented(msg));
    }
    Ok(())
}

/// Finalizes an encounter state transition via `primitives::sla::finish_checked`.
pub(crate) fn finish_checked(
    state: ClassPlay,
    success: bool,
    facts: Vec<String>,
) -> EngineResult<PlayResult> {
    crate::primitives::sla::finish_checked(state, success, facts)
}

/// Increment `state.revision` with checked overflow handling.
pub(crate) fn bump_revision(state: &mut ClassPlay) -> EngineResult<()> {
    state.revision = state
        .revision
        .checked_add(1)
        .ok_overflow("Revision overflow")?;
    Ok(())
}

/// Validate a non-empty bounded evidence or identifier string and return its trimmed slice.
pub(crate) fn require_bounded_text<'a>(
    text: &'a str,
    max_len: usize,
    msg: &str,
) -> EngineResult<&'a str> {
    let trimmed = text.trim();
    if trimmed.is_empty() || text.len() > max_len {
        return Err(EngineError::invalid_input(msg));
    }
    Ok(trimmed)
}

/// Validate a standard d20 roll (`1..=20`).
pub(crate) fn require_d20(die: u32, msg: &str) -> EngineResult<u32> {
    if !(1..=20).contains(&die) {
        return Err(EngineError::invalid_input(msg));
    }
    Ok(die)
}

/// Validate bounded grid coordinates (`|x|, |y| <= 10000`).
pub(crate) fn require_bounded_coord(position: [i32; 2], msg: &str) -> EngineResult<()> {
    reject_input(position.iter().any(|c| c.unsigned_abs() > 10_000), msg)
}

/// Checked encounter timestamp addition.
pub(crate) fn checked_time_add(base: u64, delta: u64, msg: &str) -> EngineResult<u64> {
    base.checked_add(delta).ok_overflow(msg)
}

/// Map an [`EncounterLedger`] mutation error exhaustively into [`EngineError`].
pub fn map_ledger_error(err: LedgerError) -> EngineError {
    match err {
        LedgerError::Overflow(msg) => EngineError::overflow(msg),
        LedgerError::InvalidEvictionTarget { .. } => EngineError::invalid_input(err.to_string()),
        LedgerError::InsufficientPool { .. }
        | LedgerError::ConcurrencyEvictionRequired { .. }
        | LedgerError::LockedOut { .. }
        | LedgerError::DailyChoiceLocked { .. }
        | LedgerError::ConsentOverrideDisallowed { .. }
        | LedgerError::MarkNotFound { .. }
        | LedgerError::MarkTargetCapExceeded { .. } => EngineError::rule_failure(err.to_string()),
    }
}

/// Lookup a spell definition case-insensitively by name or ID.
pub(crate) fn find_spell<'a>(
    engine: &'a Engine,
    spell: &str,
    missing_msg: &str,
) -> EngineResult<&'a SpellDefinition> {
    engine
        .pack()
        .spells
        .values()
        .find(|def| def.name.eq_ignore_ascii_case(spell) || def.id.eq_ignore_ascii_case(spell))
        .ok_data(missing_msg)
}

/// Return the character's active (non-retired) animal companion selection.
pub(crate) fn require_active_animal_companion<'a>(
    d: &'a CharacterDraft,
    msg: &str,
) -> EngineResult<&'a AnimalCompanionSelection> {
    d.animal_companion
        .as_ref()
        .filter(|_| !d.class_play.companions.animal_companion_retired)
        .ok_rule(msg)
}

/// Require an active (non-fallen) Hexblade of at least `min_level`.
pub(crate) fn require_active_hexblade(
    d: &CharacterDraft,
    min_level: u32,
    msg: &str,
) -> EngineResult<()> {
    reject_rule(
        !crate::hexblade::active(d) || d.level_in_class("Hexblade") < min_level,
        msg,
    )
}

// ---------------------------------------------------------------------------
// Scene presence, plane, adjacency, range & line-of-effect validation
// ---------------------------------------------------------------------------

/// True when `path` grants unobstructed line of effect (`Clear` or `Obscured`).
pub const fn path_has_loe(path: TargetPath) -> bool {
    matches!(path, TargetPath::Clear | TargetPath::Obscured)
}

/// Fetch a registered scene actor or fail with [`EngineError::MissingEvidence`].
pub(crate) fn scene_actor<'a>(
    state: &'a ClassPlay,
    id: &str,
    missing_msg: &str,
) -> EngineResult<&'a SceneActor> {
    state.scene.actors.get(id).ok_evidence(missing_msg)
}

/// Verify two actors occupy the same encounter plane.
pub(crate) fn require_same_plane(state: &ClassPlay, a: &str, b: &str) -> EngineResult<()> {
    crate::monk_actions::require_same_plane(state, a, b).into_engine()
}

/// Verify an actor is registered, alive, conscious, and optionally not fascinated.
pub(crate) fn require_capable_actor<'a>(
    d: &'a CharacterDraft,
    id: &str,
    check_fascinated: bool,
    missing_msg: &str,
    incapable_msg: &str,
) -> EngineResult<&'a SceneActor> {
    let actor = scene_actor(&d.class_play, id, missing_msg)?;
    let fascinated = check_fascinated && crate::bard::fascinated(d, id);
    reject_rule(actor.dead || actor.unconscious || fascinated, incapable_msg)?;
    Ok(actor)
}

/// Verify an actor is registered, living, and matches `expected_type`.
pub(crate) fn require_living_creature_type<'a>(
    state: &'a ClassPlay,
    id: &str,
    expected_type: &str,
    require_living_body: bool,
    missing_msg: &str,
    invalid_msg: &str,
) -> EngineResult<&'a SceneActor> {
    let actor = scene_actor(state, id, missing_msg)?;
    let body_bad = require_living_body && actor.body != TargetBody::Living;
    reject_rule(
        actor.dead || body_bad || !actor.creature_type.eq_ignore_ascii_case(expected_type),
        invalid_msg,
    )?;
    Ok(actor)
}

/// Declarative scene reachability & line-of-effect check between two scene actors.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ReachabilitySpec<'a> {
    pub origin: &'a str,
    pub target: &'a str,
    pub max_feet: u32,
    pub path_override: Option<TargetPath>,
    pub require_willing: bool,
    pub reject_dead_target: bool,
}

/// Validate same-plane presence, distance, LoE, vitality, and willingness between two scene actors.
pub(crate) fn require_reachable<'a>(
    state: &'a ClassPlay,
    spec: ReachabilitySpec<'_>,
    origin_err: &str,
    target_err: &str,
    reach_err: &str,
) -> EngineResult<(&'a SceneActor, &'a SceneActor)> {
    let origin = scene_actor(state, spec.origin, origin_err)?;
    let target = scene_actor(state, spec.target, target_err)?;
    require_same_plane(state, spec.origin, spec.target)?;
    let path = spec.path_override.unwrap_or(target.path);
    let dead_bad = spec.reject_dead_target && target.dead;
    let willing_bad = spec.require_willing && !target.willing();
    if dead_bad
        || willing_bad
        || !path_has_loe(path)
        || crate::targeting::distance(origin, target) > spec.max_feet
    {
        return Err(EngineError::rule_failure(reach_err));
    }
    Ok((origin, target))
}

/// Compute grid distance from a reference scene actor to a 1-square marker at `position`.
pub(crate) fn grid_square_distance(reference: &SceneActor, position: [i32; 2]) -> u32 {
    let mut marker = reference.clone();
    marker.x = position[0];
    marker.y = position[1];
    marker.space = 1;
    crate::targeting::distance(reference, &marker)
}

/// Compute grid displacement between two 1-square positions using `reference`'s coordinate frame.
pub(crate) fn grid_displacement(reference: &SceneActor, from: [i32; 2], to: [i32; 2]) -> u32 {
    let mut start = reference.clone();
    start.x = from[0];
    start.y = from[1];
    start.space = 1;
    let mut end = start.clone();
    end.x = to[0];
    end.y = to[1];
    crate::targeting::distance(&start, &end)
}

/// Return `true` when any scene actor on `plane` occupies grid square `position`.
pub(crate) fn square_occupied(
    state: &ClassPlay,
    position: [i32; 2],
    plane: EncounterPlane,
) -> bool {
    state.scene.actors.iter().any(|(id, actor)| {
        crate::monk_actions::actor_plane(state, id) == plane
            && position[0] >= actor.x
            && i64::from(position[0]) < i64::from(actor.x) + i64::from(actor.space)
            && position[1] >= actor.y
            && i64::from(position[1]) < i64::from(actor.y) + i64::from(actor.space)
    })
}

/// Require that `position` is an adjacent 5-foot square to `"self"`, returning `"self"`'s plane.
pub(crate) fn require_owner_adjacent_square(
    state: &ClassPlay,
    position: [i32; 2],
    missing_owner_msg: &str,
    not_adjacent_msg: &str,
) -> EngineResult<EncounterPlane> {
    let origin = scene_actor(state, "self", missing_owner_msg)?;
    reject_rule(
        grid_square_distance(origin, position) != 5,
        not_adjacent_msg,
    )?;
    Ok(crate::monk_actions::actor_plane(state, "self"))
}

// ---------------------------------------------------------------------------
// Shared stat / save / HP / growth derivation helpers
// ---------------------------------------------------------------------------

/// Standard d20 ability modifier `floor((score - 10) / 2)`.
pub const fn ability_modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// Standard d20 size attack/AC modifier indexed by size rank (`Fine = 0 ..= Colossal = 8`).
pub(crate) fn size_attack_modifier(rank: usize) -> EngineResult<i32> {
    const TABLE: [i32; 9] = [8, 4, 2, 1, 0, -1, -2, -4, -8];
    TABLE
        .get(rank)
        .copied()
        .ok_input("Invalid familiar size category")
}

/// SRD/PF1 ordinary familiar `(intelligence_base, natural_armor_adjustment)` for level `1..=20`.
pub fn derive_familiar_growth_row(effective_level: u32) -> EngineResult<(i32, i32)> {
    if !(1..=20).contains(&effective_level) {
        return Err(EngineError::not_implemented(
            "This operation implements the printed familiar level 1–20 table only; epic/unusual progression requires separate source rules",
        ));
    }
    let adjustment = effective_level.div_ceil(2) as i32;
    let intelligence = 5 + adjustment;
    Ok((intelligence, adjustment))
}

/// SRD/PF1 ordinary familiar Spell Resistance (`level + 5` from level 11+, else `0`).
pub fn derive_familiar_sr(effective_level: u32) -> EngineResult<u32> {
    if effective_level < 11 {
        Ok(0)
    } else {
        effective_level
            .checked_add(5)
            .ok_overflow("Familiar spell resistance overflow")
    }
}

/// SRD/PF1 `SubordinateHpRule::HalfMasterBaseHp` (`floor(master_max / 2)`, minimum `1`).
pub fn familiar_half_master_hp(master_max_hp: i64) -> EngineResult<i64> {
    let maximum = master_max_hp / 2;
    if maximum < 1 {
        return Err(EngineError::rule_failure(
            "The derived familiar maximum is below one; the current HP model cannot represent this case without a source-specific rule",
        ));
    }
    Ok(maximum)
}

/// Derive a familiar's better base saves (`max(master, familiar)`) and base+ability totals.
pub fn derive_familiar_better_saves(
    master_base: [i32; 3],
    familiar_base: [i32; 3],
    own_ability_modifiers: [i32; 3],
) -> EngineResult<([i32; 3], [i32; 3])> {
    let mut selected_base = [0; 3];
    let mut base_plus_ability = [0; 3];
    for index in 0..3 {
        selected_base[index] = master_base[index].max(familiar_base[index]);
        base_plus_ability[index] = selected_base[index]
            .checked_add(own_ability_modifiers[index])
            .ok_overflow("Familiar save bonus overflow")?;
    }
    Ok((selected_base, base_plus_ability))
}

/// Replace an already-included numeric component with a new derived component safely.
pub(crate) fn replace_included_component(
    current: i32,
    included: i32,
    replacement: i32,
    overflow_msg: &str,
) -> EngineResult<i32> {
    current
        .checked_sub(included)
        .and_then(|value| value.checked_add(replacement))
        .ok_overflow(overflow_msg)
}

/// Non-stacking typed bonus delta above an already-included baseline (`cap.saturating_sub(included)`).
pub const fn typed_bonus_delta(cap: u32, included: u32) -> i32 {
    cap.saturating_sub(included) as i32
}

/// Validate shared baseline recording arguments for Augment Familiar enhancement/resistance baselines.
pub(crate) fn require_augment_baseline_inputs(
    state: &ClassPlay,
    target: &str,
    included: [u32; 3],
    source: &str,
    native_bonus_excluded: bool,
    err_msg: &str,
) -> EngineResult<()> {
    reject_input(
        !state.scene.actors.contains_key(target)
            || included.iter().any(|amount| *amount > 100)
            || source.trim().is_empty()
            || source.len() > 1000
            || !native_bonus_excluded,
        err_msg,
    )
}

// ---------------------------------------------------------------------------
// Shared Share Spells & Deliver Touch Spells helpers (`ClassPlay`)
// ---------------------------------------------------------------------------

/// Validate Share Spells preconditions for a bound companion, mount, or familiar.
///
/// Returns `Ok(range_limited)` where `range_limited` is `true` for non-instantaneous
/// `ShareSelf` spells subject to the continuing 5-foot leash.
pub(crate) fn validate_share_spell_request(
    engine: &Engine,
    d: &CharacterDraft,
    request: &CastRequest,
    mode: CompanionSpellMode,
    target: &str,
) -> EngineResult<bool> {
    reject_rule(
        request.tapestry || request.quiescent,
        "Native companion/mount Share Spells does not combine with tapestry or dormant storage",
    )?;
    let master = scene_actor(&d.class_play, "self", "Register self")?;
    let limit = if mode == CompanionSpellMode::ShareSelf {
        SHARE_SPELLS_MAX_FEET
    } else {
        master.touch_reach_feet
    };
    require_reachable(
        &d.class_play,
        ReachabilitySpec {
            origin: "self",
            target,
            max_feet: limit,
            path_override: None,
            require_willing: true,
            reject_dead_target: true,
        },
        "Register self",
        "Companion actor unavailable",
        "A willing companion must be within sharing/touch range with a clear path of effect",
    )?;
    let definition = find_spell(engine, &request.spell, "Unknown shared spell")?;
    reject_rule(
        definition.profile.damage.as_ref().is_some_and(|dmg| dmg.area),
        "An area-damage spell that merely includes the master is not a spell cast on the master for Share Spells",
    )?;
    reject_rule(
        mode == CompanionSpellMode::PersonalInstead
            && !matches!(&definition.profile.range, SpellRange::Personal),
        "Casting on the companion instead requires a Personal spell targeting the caster",
    )?;
    let duration = definition
        .profile
        .duration
        .as_deref()
        .ok_data("Shared spell duration data is required")?;
    Ok(mode == CompanionSpellMode::ShareSelf && !duration.eq_ignore_ascii_case("Instantaneous"))
}

/// Clone or rebind `original` casting in `ClassPlay` for a shared companion/mount/familiar delivery.
pub(crate) fn attach_shared_delivery(
    state: &mut ClassPlay,
    original: &str,
    target: &str,
    identity_suffix: &str,
    is_familiar: bool,
    range_limited: bool,
    mode: CompanionSpellMode,
) -> EngineResult<String> {
    let companion_casting = if mode == CompanionSpellMode::ShareSelf {
        let key = format!("{original}:{identity_suffix}");
        let mut copy = state
            .scene
            .cast_effects
            .get(original)
            .ok_rule("Casting unavailable")?
            .clone();
        copy.bound_target = Some(target.into());
        copy.requires_touch = false;
        copy.resolved.clear();
        if let Some(targeting) = &mut copy.targeting {
            targeting.creature_types.clear();
        }
        state.scene.cast_effects.insert(key.clone(), copy);
        state
            .scene
            .cast_effects
            .get_mut(original)
            .ok_rule("Casting unavailable")?
            .bound_target = Some("self".into());
        if let Some(plane) = state.scene.casting_planes.get(original).copied() {
            state.scene.casting_planes.insert(key.clone(), plane);
        }
        key
    } else {
        let effect = state
            .scene
            .cast_effects
            .get_mut(original)
            .ok_rule("Casting unavailable")?;
        effect.bound_target = Some(target.into());
        if let Some(targeting) = &mut effect.targeting {
            targeting.creature_types.clear();
        }
        original.to_string()
    };
    state.companions.companion_shared_spells.insert(
        companion_casting.clone(),
        CompanionSharedSpell {
            familiar: is_familiar,
            companion: target.into(),
            master_casting: original.into(),
            range_limited,
            ended: false,
        },
    );
    Ok(companion_casting)
}

/// Terminate any range-limited shared deliveries that broke their 5-foot or bond leash.
pub(crate) fn refresh_shared_deliveries(state: &mut ClassPlay) {
    let broken = state
        .companions
        .companion_shared_spells
        .iter()
        .filter(|(_, link)| !link.ended && link.range_limited)
        .filter(|(casting, _)| !crate::animal_companion::shared_delivery_active(state, casting))
        .map(|(casting, link)| (casting.clone(), link.companion.clone()))
        .collect::<Vec<_>>();
    for (casting, target) in broken {
        if let Some(link) = state.companions.companion_shared_spells.get_mut(&casting) {
            link.ended = true;
        }
        if let Some(effect) = state.scene.cast_effects.get_mut(&casting) {
            effect.ended = true;
        }
        crate::spellthief_effect::end_source_target_effects(state, &casting, &target);
    }
}

/// Retrieve the active held touch-spell charge for `casting`, or fail with `missing_msg`.
pub(crate) fn held_touch_charge(
    state: &ClassPlay,
    casting: &str,
    missing_msg: &str,
) -> EngineResult<ChannelState> {
    state
        .combat
        .tactics
        .channel
        .clone()
        .filter(|charge| {
            charge.casting == casting && charge.mode == ChargeMode::Touch && charge.remaining > 0
        })
        .ok_rule(missing_msg)
}

/// Spend one charge from a held touch spell and discharge cleanly when `remaining == 0`.
pub(crate) fn consume_held_touch_charge(
    state: &mut ClassPlay,
    charge: &mut ChannelState,
    exhaust_reason: &str,
    facts: &mut Vec<String>,
) -> u32 {
    charge.remaining = charge.remaining.saturating_sub(1);
    let remaining = charge.remaining;
    state.combat.tactics.channel = Some(charge.clone());
    if remaining == 0 {
        if let Some(fact) = crate::touch_charges::discharge(state, exhaust_reason) {
            facts.push(fact);
        }
    }
    remaining
}

// ---------------------------------------------------------------------------
// Shared summon / dismiss / death cooldown & ceremony window helpers
// ---------------------------------------------------------------------------

/// Compute a 24-hour (`86_400` s) deadline from `started`.
pub(crate) fn day_window_deadline(started: u64, overflow_msg: &str) -> EngineResult<u64> {
    checked_time_add(started, SECONDS_PER_DAY, overflow_msg)
}

/// Compute a year-and-day familiar replacement waiting period (`(days_per_year + 1) * 86_400` s).
pub fn year_and_day_lockout_seconds(days_per_year: u32) -> EngineResult<u64> {
    if !(1..=10_000).contains(&days_per_year) {
        return Err(EngineError::invalid_input(
            "Record the campaign calendar's days per year (1–10000)",
        ));
    }
    (u64::from(days_per_year) + 1)
        .checked_mul(SECONDS_PER_DAY)
        .ok_overflow("Waiting period overflow")
}

/// Require that an uninterrupted timed window has elapsed by `now`.
pub(crate) fn require_window_elapsed(
    now: u64,
    ready_at: u64,
    uninterrupted: bool,
    msg: &str,
) -> EngineResult<()> {
    reject_rule(!uninterrupted || now < ready_at, msg)
}

/// Terminate any active burning-link damage-transfer ties on death or release.
pub(crate) fn close_subordinate_burning_links(
    state: &mut ClassPlay,
    target: &str,
    class_ids: &[&str],
    reason: &str,
) {
    for class_id in class_ids {
        crate::ambush::end_native_burning_links(state, "self", target, class_id, reason);
    }
}

// ---------------------------------------------------------------------------
// Unified `SubordinateEntity` + `EncounterLedger` bond lifecycle engine
// ---------------------------------------------------------------------------

/// Parameters for registering a shared spell between a master and [`SubordinateEntity`]
/// inside [`EncounterLedger`] (`timed_overlays` + `relational_marks`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShareSpellLedgerRequest {
    pub master_id: String,
    pub casting_id: String,
    pub spell_name: String,
    pub mode: CompanionSpellMode,
    pub is_personal_spell: bool,
    pub is_area_damage: bool,
    pub duration_rounds: u32,
    pub distance_feet: u32,
    pub master_touch_reach_feet: u32,
    pub same_plane: bool,
    pub path: TargetPath,
    pub willing: bool,
}

/// Parameters for transferring a held touch-spell charge to a familiar [`SubordinateEntity`]
/// inside [`EncounterLedger`] (`pools` + `relational_marks`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TouchChargeTransferRequest {
    pub master_id: String,
    pub casting_id: String,
    pub effective_familiar_level: u32,
    pub charges: u32,
    pub distance_feet: u32,
    pub master_touch_reach_feet: u32,
    pub same_plane: bool,
    pub path: TargetPath,
    pub is_touch_range_spell: bool,
}

/// Unified `EngineResult`-native coordinator bridging [`SubordinateEntity`] with
/// [`EncounterLedger`] (`timed_overlays`, `active_auras`, `relational_marks`, `pools`,
/// `cooldown_lockouts`).
pub struct SubordinateBondLedger;

impl SubordinateBondLedger {
    /// Synchronize a [`SubordinateEntity`]'s `is_active` and `within_master_reach` flags
    /// from `ClassPlay` scene geometry, plane parity, and unobstructed LoE.
    pub fn sync_scene_presence(
        entity: &mut SubordinateEntity,
        state: &ClassPlay,
        master_id: &str,
        subordinate_actor_id: &str,
        max_feet: u32,
    ) -> EngineResult<bool> {
        let master = scene_actor(state, master_id, "Register master actor")?;
        let subordinate =
            scene_actor(state, subordinate_actor_id, "Subordinate actor unavailable")?;
        if subordinate.dead {
            entity.is_active = false;
            entity.within_master_reach = false;
            return Ok(false);
        }
        let same_plane = crate::monk_actions::actor_plane(state, master_id)
            == crate::monk_actions::actor_plane(state, subordinate_actor_id);
        let reachable = same_plane
            && path_has_loe(subordinate.path)
            && crate::targeting::distance(master, subordinate) <= max_feet;
        entity.within_master_reach = reachable;
        Ok(entity.is_active && reachable)
    }

    /// Register a Share Spells lease in `EncounterLedger::timed_overlays` and directed
    /// link in `EncounterLedger::relational_marks`.
    pub fn register_share_spell(
        ledger: &mut EncounterLedger,
        entity: &SubordinateEntity,
        req: &ShareSpellLedgerRequest,
    ) -> EngineResult<LeaseId> {
        reject_rule(
            !entity.is_active,
            "Subordinate is not active for Share Spells",
        )?;
        reject_rule(
            req.is_area_damage,
            "An area-damage spell that merely includes the master is not eligible for Share Spells",
        )?;
        reject_rule(
            req.mode == CompanionSpellMode::PersonalInstead && !req.is_personal_spell,
            "Casting on the subordinate instead requires a Personal spell targeting the caster",
        )?;
        let limit = if req.mode == CompanionSpellMode::ShareSelf {
            SHARE_SPELLS_MAX_FEET
        } else {
            req.master_touch_reach_feet
        };
        reject_rule(
            !req.same_plane || !req.willing || !path_has_loe(req.path) || req.distance_feet > limit,
            "A willing subordinate must be on the same plane within sharing/touch range with clear LoE",
        )?;
        let range_tag = if req.mode == CompanionSpellMode::ShareSelf && req.duration_rounds > 0 {
            "range_limited"
        } else {
            "unleashed"
        };
        let duration_rounds = req.duration_rounds.max(1);
        let (lease_id, _) = ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: ActorId::new(entity.id.clone()),
                mechanism_id: MechanismId::new(format!("share_spells:{}", req.casting_id)),
                overlay_kind: SHARE_SPELLS_OVERLAY_KIND.to_string(),
                concurrency: None,
                granted_choices: vec![
                    req.casting_id.clone(),
                    req.spell_name.clone(),
                    range_tag.to_string(),
                ],
                duration_rounds,
                action_cost: ActionEconomyCost::NonAction,
                daily_lock_key: None,
                evict_ids: Vec::new(),
            })
            .map_err(map_ledger_error)?;
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: ActorId::new(req.master_id.clone()),
                kind: SHARE_SPELLS_MARK_KIND.to_string(),
                target: ActorId::new(entity.id.clone()),
                mechanism_id: MechanismId::new(format!("share_spells:{}", req.casting_id)),
                duration_rounds: Some(duration_rounds),
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .map_err(map_ledger_error)?;
        Ok(lease_id)
    }

    /// Expire range-limited Share Spells overlays and marks when a subordinate moves beyond
    /// 5 feet, loses LoE/plane parity, or becomes inactive.
    ///
    /// Returns the number of expired Share Spells leases removed.
    pub fn sync_share_spells_expiration(
        ledger: &mut EncounterLedger,
        master_id: &str,
        entity: &SubordinateEntity,
        distance_feet: u32,
        same_plane: bool,
        path: TargetPath,
    ) -> usize {
        let leash_intact = entity.is_active
            && same_plane
            && path_has_loe(path)
            && distance_feet <= SHARE_SPELLS_MAX_FEET;
        if leash_intact {
            return 0;
        }
        let target_actor = ActorId::new(entity.id.clone());
        let before = ledger.timed_overlays.len();
        ledger.timed_overlays.retain(|_, lease| {
            let is_this_share = lease.actor == target_actor
                && lease.overlay_kind == SHARE_SPELLS_OVERLAY_KIND
                && lease
                    .granted_choices
                    .get(2)
                    .is_some_and(|tag| tag == "range_limited");
            !is_this_share
        });
        let removed = before.saturating_sub(ledger.timed_overlays.len());
        let has_remaining = ledger
            .timed_overlays
            .values()
            .any(|l| l.actor == target_actor && l.overlay_kind == SHARE_SPELLS_OVERLAY_KIND);
        if !has_remaining {
            let key = RelationalMarkKey::new(
                ActorId::new(master_id),
                SHARE_SPELLS_MARK_KIND,
                target_actor,
            );
            ledger.relational_marks.remove(&key);
        }
        removed
    }

    /// Transfer a held touch-spell charge to a familiar [`SubordinateEntity`] via
    /// `EncounterLedger::pools` and `EncounterLedger::relational_marks`.
    pub fn transfer_touch_charge(
        ledger: &mut EncounterLedger,
        entity: &SubordinateEntity,
        req: &TouchChargeTransferRequest,
    ) -> EngineResult<()> {
        reject_rule(
            entity.kind != SubordinateKind::Familiar || !entity.is_active,
            "Deliver Touch Spells requires an active familiar subordinate",
        )?;
        reject_rule(
            req.effective_familiar_level < 3,
            "Deliver Touch Spells requires effective familiar level 3 or higher",
        )?;
        reject_rule(
            !req.is_touch_range_spell,
            "Deliver Touch Spells requires an actual touch-range spell",
        )?;
        reject_input(
            req.charges == 0,
            "Deliver Touch Spells requires at least one held touch charge",
        )?;
        reject_rule(
            !req.same_plane
                || !path_has_loe(req.path)
                || req.distance_feet > req.master_touch_reach_feet,
            "The living familiar must be on the same plane within master touch reach with clear LoE",
        )?;
        let sub_actor = ActorId::new(entity.id.clone());
        let pool_id = PoolId::new(DELIVER_TOUCH_POOL_ID);
        ledger
            .pools
            .remove(&PoolKey::new(sub_actor.clone(), pool_id.clone()));
        ledger.register_pool(
            sub_actor.clone(),
            pool_id,
            req.charges,
            PoolResetCadence::Encounter,
        );
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: ActorId::new(req.master_id.clone()),
                kind: DELIVER_TOUCH_MARK_KIND.to_string(),
                target: sub_actor,
                mechanism_id: MechanismId::new(format!("deliver_touch:{}", req.casting_id)),
                duration_rounds: None,
                max_targets_per_source: 1,
                replace_oldest_on_exceed: true,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                target_cooldown_hours: None,
            })
            .map_err(map_ledger_error)?;
        Ok(())
    }

    /// Resolve one touch-spell delivery attempt from `entity`, spending one charge from
    /// `EncounterLedger::pools` when `contact_spent` is `true` and clearing the mark at 0.
    pub fn resolve_touch_charge(
        ledger: &mut EncounterLedger,
        master_id: &str,
        entity: &SubordinateEntity,
        contact_spent: bool,
    ) -> EngineResult<u32> {
        reject_rule(
            !entity.is_active,
            "Designated familiar is inactive and cannot deliver the held touch charge",
        )?;
        let sub_actor = ActorId::new(entity.id.clone());
        let mark_key = RelationalMarkKey::new(
            ActorId::new(master_id),
            DELIVER_TOUCH_MARK_KIND,
            sub_actor.clone(),
        );
        if !ledger
            .relational_marks
            .get(&mark_key)
            .is_some_and(|mark| mark.active)
        {
            return Err(EngineError::rule_failure(
                "No active Deliver Touch Spells charge is assigned to this familiar",
            ));
        }
        let pool_id = PoolId::new(DELIVER_TOUCH_POOL_ID);
        let pool_key = PoolKey::new(sub_actor.clone(), pool_id.clone());
        if contact_spent {
            ledger
                .spend_pool(&sub_actor, &pool_id, 1, false)
                .map_err(map_ledger_error)?;
        }
        let remaining = ledger
            .pools
            .get(&pool_key)
            .map_or(0, |pool| pool.remaining());
        if remaining == 0 {
            ledger.pools.remove(&pool_key);
            ledger.relational_marks.remove(&mark_key);
        }
        Ok(remaining)
    }

    /// Dissipate any held Deliver Touch Spells charge for `(master_id, subordinate_id)`.
    pub fn dissipate_touch_charge(
        ledger: &mut EncounterLedger,
        master_id: &str,
        subordinate_id: &str,
    ) {
        let sub_actor = ActorId::new(subordinate_id);
        ledger.pools.remove(&PoolKey::new(
            sub_actor.clone(),
            PoolId::new(DELIVER_TOUCH_POOL_ID),
        ));
        ledger.relational_marks.remove(&RelationalMarkKey::new(
            ActorId::new(master_id),
            DELIVER_TOUCH_MARK_KIND,
            sub_actor,
        ));
    }

    /// Synchronize the Hexblade Dark Companion `-2 AC / -2 saves` aura in `EncounterLedger::active_auras`.
    pub fn sync_dark_companion_aura(ledger: &mut EncounterLedger, owner_id: &str, active: bool) {
        let source_key = AuraSourceKey::new(format!("{DARK_COMPANION_AURA_PREFIX}:{owner_id}"));
        if active {
            ledger.set_active_aura(ActiveAuraState {
                source_key,
                projector: ActorId::new(owner_id),
                mechanism_id: MechanismId::new("hexblade.dark_companion"),
                label: "Dark Companion (-2 AC / -2 Saves)".to_string(),
                radius_feet: 5,
                requires_consent: false,
                own_rage_override_allowed: false,
                active: true,
            });
        } else if let Some(aura) = ledger.active_auras.get_mut(&source_key) {
            aura.active = false;
        }
    }

    /// Synchronize a Familiar's proximity-gated *Alertness* aura in `EncounterLedger::active_auras`.
    pub fn sync_familiar_alertness_aura(ledger: &mut EncounterLedger, entity: &SubordinateEntity) {
        let source_key =
            AuraSourceKey::new(format!("{FAMILIAR_ALERTNESS_AURA_PREFIX}:{}", entity.id));
        let active = entity.kind == SubordinateKind::Familiar
            && entity.is_active
            && entity.within_master_reach;
        if active {
            ledger.set_active_aura(ActiveAuraState {
                source_key,
                projector: ActorId::new(entity.id.clone()),
                mechanism_id: MechanismId::new("familiar.alertness"),
                label: format!("Familiar Alertness ({})", entity.name),
                radius_feet: 5,
                requires_consent: false,
                own_rage_override_allowed: false,
                active: true,
            });
        } else if let Some(aura) = ledger.active_auras.get_mut(&source_key) {
            aura.active = false;
        }
    }

    /// Record an active Augment Familiar enhancement/resistance overlay in `EncounterLedger::timed_overlays`.
    pub fn record_augment_familiar_overlay(
        ledger: &mut EncounterLedger,
        target_id: &str,
        casting_id: &str,
        duration_rounds: u32,
    ) -> EngineResult<LeaseId> {
        let (lease_id, _) = ledger
            .acquire_timed_overlay(AcquireLeaseRequest {
                actor: ActorId::new(target_id),
                mechanism_id: MechanismId::new(format!("augment_familiar:{casting_id}")),
                overlay_kind: AUGMENT_FAMILIAR_OVERLAY_KIND.to_string(),
                concurrency: None,
                granted_choices: vec![
                    casting_id.to_string(),
                    "str_dex_con:+4_enhancement".to_string(),
                    "saves:+2_resistance".to_string(),
                ],
                duration_rounds: duration_rounds.max(1),
                action_cost: ActionEconomyCost::Standard,
                daily_lock_key: None,
                evict_ids: Vec::new(),
            })
            .map_err(map_ledger_error)?;
        Ok(lease_id)
    }

    /// Record a cooldown or replacement lockout in `EncounterLedger::cooldown_lockouts`.
    pub fn record_lockout(
        ledger: &mut EncounterLedger,
        key: LockoutKey,
        duration_seconds: u64,
        reason: impl Into<String>,
    ) -> EngineResult<u64> {
        let started_seconds = ledger.clock.elapsed_seconds;
        let expires_seconds =
            checked_time_add(started_seconds, duration_seconds, "Lockout expiry overflow")?;
        ledger.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds,
                expires_seconds,
                reason: reason.into(),
            },
        );
        Ok(expires_seconds)
    }

    /// Require that no active cooldown or replacement lockout blocks `key`.
    pub fn require_not_locked_out(
        ledger: &EncounterLedger,
        key: &LockoutKey,
        subject: &str,
    ) -> EngineResult<()> {
        if let Some(lockout) = ledger.active_lockout(key) {
            return Err(EngineError::rule_failure(format!(
                "{subject} is locked out until encounter second {} ({})",
                lockout.expires_seconds, lockout.reason
            )));
        }
        Ok(())
    }

    /// Dismiss or record death of a [`SubordinateEntity`], tearing down active Share Spells,
    /// Deliver Touch Spells charges, and proximity auras while recording its replacement lockout
    /// in `EncounterLedger::cooldown_lockouts`.
    pub fn dismiss_or_kill_subordinate(
        ledger: &mut EncounterLedger,
        entity: &mut SubordinateEntity,
        master_id: &str,
        lockout_kind: &str,
        lockout_seconds: u64,
        reason: impl Into<String>,
    ) -> EngineResult<u64> {
        entity.is_active = false;
        entity.within_master_reach = false;
        Self::sync_share_spells_expiration(
            ledger,
            master_id,
            entity,
            u32::MAX,
            false,
            TargetPath::Solid,
        );
        Self::dissipate_touch_charge(ledger, master_id, &entity.id);
        Self::sync_familiar_alertness_aura(ledger, entity);
        let key = LockoutKey::self_only(ActorId::new(master_id), lockout_kind);
        Self::record_lockout(ledger, key, lockout_seconds, reason)
    }

    /// Check that no replacement/summon lockout in `EncounterLedger::cooldown_lockouts`
    /// prevents `master_id` from acquiring or reforming a subordinate of `lockout_kind`.
    pub fn require_summon_allowed(
        ledger: &EncounterLedger,
        master_id: &str,
        lockout_kind: &str,
        subject: &str,
    ) -> EngineResult<()> {
        let key = LockoutKey::self_only(ActorId::new(master_id), lockout_kind);
        Self::require_not_locked_out(ledger, &key, subject)
    }

    /// Apply a directed subordinate bond mark (`subordinate_bond`) with channel deltas.
    pub fn bind_subordinate_mark(
        ledger: &mut EncounterLedger,
        master_id: &str,
        entity: &SubordinateEntity,
        channel_deltas: Vec<ChannelDelta>,
    ) -> EngineResult<()> {
        reject_rule(!entity.is_active, "Cannot bind an inactive subordinate")?;
        ledger
            .apply_relational_mark(ApplyMarkRequest {
                source: ActorId::new(master_id),
                kind: "subordinate_bond".to_string(),
                target: ActorId::new(entity.id.clone()),
                mechanism_id: MechanismId::new(format!("subordinate:{}", entity.id)),
                duration_rounds: None,
                max_targets_per_source: 0,
                replace_oldest_on_exceed: false,
                bypass_dr: false,
                channel_deltas,
                target_cooldown_hours: None,
            })
            .map_err(map_ledger_error)
    }
}
