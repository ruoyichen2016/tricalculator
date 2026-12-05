//! TEMPORARY P2A/P2B slice-migration bridge — **SCHEDULED FOR DELETION IN W12**.
//!
//! This internal compatibility module (`pub(crate)`) isolates the 5 parallel
//! Phase P2B workers (`W7..W11`) while existing encounter slices still read
//! legacy `CharacterDraft::class_play` fields alongside the canonical v8
//! [`RuleLens`], [`MagicTrackIR`], and 8-table [`EncounterLedger`].
//!
//! Once all slices in `W7..W11` have migrated directly to [`RuleLens`],
//! [`MagicTrackIR`], and [`EncounterLedger`], Worker **W12** deletes this file
//! (`git rm crates/pcgen-engine/src/compat_lens.rs`) along with the temporary
//! `Engine` delegation methods in `crates/pcgen-engine/src/engine/mod.rs`.

use crate::draft::CharacterDraft;
use pcgen_core::encounter_ledger::{ApplyMarkRequest, LedgerError, PoolKey, SECONDS_PER_ROUND};
use pcgen_core::magic_track::MagicTrackIR;
use pcgen_core::mechanisms::{ActorId, ConditionId, PoolId, PoolResetCadence};
use pcgen_core::rule_lens::{
    CombatManeuverKind, ContestLens, FrameLens, ManeuverActionRule, RuleLens,
};
use pcgen_core::CompiledRulePack;

/// Resolve the effective 8-axis [`RuleLens`] for `draft` against `pack`,
/// honoring `draft.active_lens_id` and per-character `draft.horizon_lens`
/// precedence (explicit character override > active campaign profile default).
pub(crate) fn effective_rule_lens(pack: &CompiledRulePack, draft: &CharacterDraft) -> RuleLens {
    let base = draft
        .active_lens_id
        .as_ref()
        .and_then(|id| pack.rule_lenses.get(id).cloned())
        .unwrap_or_else(|| pack.active_rule_lens());
    let horizon = draft.effective_horizon_lens(&base.horizon).clone();
    RuleLens {
        id: base.id,
        frame: base.frame,
        horizon,
    }
}

/// Resolve the active [`FrameLens`] for 1-based advancement `level`, using
/// per-frame `AdvancementFrame::frame_lens` when explicitly recorded and
/// falling back to the character's effective campaign [`FrameLens`].
pub(crate) fn effective_frame_lens(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    level: u32,
) -> FrameLens {
    let campaign_frame = effective_rule_lens(pack, draft).frame;
    draft
        .advancement
        .iter()
        .find(|frame| frame.character_level == level)
        .map(|frame| frame.effective_frame_lens(campaign_frame))
        .unwrap_or(campaign_frame)
}

/// True when `draft` currently evaluates under the Pathfinder 1e CMB/CMD
/// contest horizon (used by W7/W11 slices during incremental migration).
pub(crate) fn is_pf1_horizon(pack: &CompiledRulePack, draft: &CharacterDraft) -> bool {
    matches!(
        effective_rule_lens(pack, draft).horizon.contest,
        ContestLens::Pf1CmbCmd
    )
}

/// Resolve combat maneuver action-slot legality and `!Prone` guard eligibility
/// under `draft`'s effective [`ContestLens`] (`Dnd35Opposed` vs `Pf1CmbCmd`).
pub(crate) fn evaluate_maneuver_legality(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    maneuver: CombatManeuverKind,
    target_is_prone: bool,
) -> (ManeuverActionRule, bool) {
    let rule = effective_rule_lens(pack, draft)
        .horizon
        .contest
        .maneuver_rule(maneuver);
    (rule, rule.is_target_eligible(target_is_prone))
}

/// Look up the lifted [`MagicTrackIR`] for `class_id` from `pack` (used by W8
/// casting slices while bridging prepared/spontaneous/hybrid tracks).
pub(crate) fn resolve_magic_track(pack: &CompiledRulePack, class_id: &str) -> Option<MagicTrackIR> {
    pack.magic_track_for_class(class_id).cloned()
}

/// Synchronize `draft.encounter_ledger.clock` from legacy
/// `draft.class_play.scene.encounter.seconds`, preserving monotonic `LeaseId`s.
pub(crate) fn sync_clock_from_class_play(draft: &mut CharacterDraft) {
    let legacy_secs = draft.class_play.scene.encounter.seconds;
    if legacy_secs > draft.encounter_ledger.clock.elapsed_seconds {
        draft.encounter_ledger.clock.elapsed_seconds = legacy_secs;
    }
    let derived_round = draft
        .encounter_ledger
        .clock
        .elapsed_seconds
        .checked_div(SECONDS_PER_ROUND)
        .unwrap_or(0)
        .saturating_add(1);
    if derived_round > draft.encounter_ledger.clock.round {
        draft.encounter_ledger.clock.round = derived_round;
    }
}

/// Mirror `draft.encounter_ledger.clock.elapsed_seconds` back onto legacy
/// `draft.class_play.scene.encounter.seconds` so unmigrated slices stay in sync.
pub(crate) fn sync_clock_to_class_play(draft: &mut CharacterDraft) {
    let ledger_secs = draft.encounter_ledger.clock.elapsed_seconds;
    if ledger_secs > draft.class_play.scene.encounter.seconds {
        draft.class_play.scene.encounter.seconds = ledger_secs;
    }
}

/// Mirror a legacy resource pool's `(capacity, spent)` state into Table 2 of
/// `draft.encounter_ledger` (`pools`) for `(actor, pool_id)`.
pub(crate) fn sync_pool_usage(
    draft: &mut CharacterDraft,
    actor: &str,
    pool_id: &str,
    capacity: u32,
    spent: u32,
    cadence: PoolResetCadence,
) {
    let actor_id = ActorId::new(actor);
    let pid = PoolId::new(pool_id);
    draft
        .encounter_ledger
        .register_pool(actor_id.clone(), pid.clone(), capacity, cadence);
    if let Some(state) = draft
        .encounter_ledger
        .pools
        .get_mut(&PoolKey::new(actor_id, pid))
    {
        state.spent = spent.min(capacity);
    }
}

/// True if `actor` has an active or lingering Rage clock in `encounter_ledger`,
/// or (for `"self"`) an active legacy `class_play.scene.encounter.rage` state.
pub(crate) fn active_rage_present(draft: &CharacterDraft, actor: &str) -> bool {
    let actor_id = ActorId::new(actor);
    let now_round = draft.encounter_ledger.clock.round;
    let in_ledger = draft
        .encounter_ledger
        .sustained_clocks
        .iter()
        .any(|(key, state)| {
            let is_rage = key.clock_id.to_ascii_lowercase().contains("rage")
                || state
                    .mechanism_id
                    .as_str()
                    .to_ascii_lowercase()
                    .contains("rage");
            let active_or_lingering = state.active
                || state
                    .lingering_until_round
                    .is_some_and(|until| until > now_round);
            key.actor == actor_id && is_rage && active_or_lingering
        });
    if in_ledger {
        return true;
    }
    actor.eq_ignore_ascii_case("self") && draft.class_play.scene.encounter.rage.is_some()
}

/// True if `actor` currently suffers `condition`, checking Table 8 of
/// `encounter_ledger` (including non-destructive suppression masks like
/// *Unbreakable Heart* / *Remove Fear*) before falling back to legacy `class_play`.
pub(crate) fn active_condition_present(
    draft: &CharacterDraft,
    actor: &str,
    condition: &str,
) -> bool {
    let actor_id = ActorId::new(actor);
    let cond_id = ConditionId::new(condition.trim().to_ascii_lowercase());
    if draft
        .encounter_ledger
        .is_condition_suppressed(&actor_id, &cond_id)
    {
        return false;
    }
    if draft
        .encounter_ledger
        .has_effective_condition(&actor_id, &cond_id)
    {
        return true;
    }
    pcgen_engine_core::play_queries::combat::condition(&draft.class_play, actor, condition)
}

/// Record a directed relational mark keyed strictly by `(Source, Kind, Target)`
/// into Table 4 of `draft.encounter_ledger`, syncing the encounter clock first.
pub(crate) fn record_relational_mark_compat(
    draft: &mut CharacterDraft,
    req: ApplyMarkRequest,
) -> Result<(), LedgerError> {
    sync_clock_from_class_play(draft);
    draft.encounter_ledger.apply_relational_mark(req)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::coords::LensId;
    use pcgen_core::mechanisms::MechanismId;
    use pcgen_core::rule_lens::{HorizonLens, ManeuverSlotMode};
    use std::collections::BTreeSet;

    #[test]
    fn compat_lens_resolves_character_horizon_and_per_frame_lenses() {
        let mut pack = CompiledRulePack::default();
        pack.rule_lenses
            .insert(LensId::new("dnd35"), RuleLens::dnd35());
        pack.rule_lenses
            .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
        pack.default_lens_id = Some(LensId::new("dnd35"));

        let mut draft = CharacterDraft::default();
        draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Fighter", 1, 10, 0)],
        ));
        draft.advancement.push(
            AdvancementFrame::new(2, vec![AdvancementLane::primary("Fighter", 2, 6, 0)])
                .with_frame_lens(RuleLens::pf1_core().frame),
        );

        assert!(!is_pf1_horizon(&pack, &draft));
        assert_eq!(
            effective_frame_lens(&pack, &draft, 1),
            RuleLens::dnd35().frame
        );
        assert_eq!(
            effective_frame_lens(&pack, &draft, 2),
            RuleLens::pf1_core().frame
        );

        // Sunder is StandardAction in 3.5e, ReplaceMeleeAttack under PF1 Horizon override
        let (rule_35, ok_35) =
            evaluate_maneuver_legality(&pack, &draft, CombatManeuverKind::Sunder, false);
        assert_eq!(rule_35.slot_mode, ManeuverSlotMode::StandardAction);
        assert!(ok_35);

        draft.horizon_lens = Some(HorizonLens::pf1_core());
        assert!(is_pf1_horizon(&pack, &draft));
        let (rule_pf1, _) =
            evaluate_maneuver_legality(&pack, &draft, CombatManeuverKind::Sunder, false);
        assert_eq!(rule_pf1.slot_mode, ManeuverSlotMode::ReplaceMeleeAttack);

        // Trip blocked against Prone target in both editions
        let (_, trip_prone_ok) =
            evaluate_maneuver_legality(&pack, &draft, CombatManeuverKind::Trip, true);
        assert!(!trip_prone_ok);
    }

    #[test]
    fn compat_lens_bridges_clock_pools_suppression_masks_and_relational_marks() {
        let mut draft = CharacterDraft::default();
        draft.class_play.scene.encounter.seconds = 18;
        sync_clock_from_class_play(&mut draft);
        assert_eq!(draft.encounter_ledger.clock.elapsed_seconds, 18);
        assert_eq!(draft.encounter_ledger.clock.round, 4);

        if let Err(err) = draft.encounter_ledger.advance_rounds(2) {
            panic!("advance_rounds failed: {err}");
        }
        sync_clock_to_class_play(&mut draft);
        assert_eq!(draft.class_play.scene.encounter.seconds, 30);

        sync_pool_usage(
            &mut draft,
            "self",
            "rage_rounds",
            10,
            3,
            PoolResetCadence::Daily,
        );
        let pool_key = PoolKey::new(ActorId::new("self"), PoolId::new("rage_rounds"));
        let pool = match draft.encounter_ledger.pools.get(&pool_key) {
            Some(p) => p,
            None => panic!("expected synced rage_rounds pool"),
        };
        assert_eq!(pool.remaining(), 7);

        // Suppression mask in encounter_ledger suppresses condition non-destructively!
        if let Err(err) = draft.encounter_ledger.apply_condition(
            ActorId::new("self"),
            "cond:conf1".to_string(),
            ConditionId::new("confused"),
            "Confusion".to_string(),
            Some(5),
        ) {
            panic!("apply_condition failed: {err}");
        }
        assert!(active_condition_present(&draft, "self", "confused"));

        if let Err(err) = draft.encounter_ledger.add_suppression_mask(
            ActorId::new("self"),
            "mask:uh".to_string(),
            BTreeSet::from([ConditionId::new("confused")]),
            "Unbreakable Heart".to_string(),
            Some(2),
        ) {
            panic!("add_suppression_mask failed: {err}");
        }
        assert!(!active_condition_present(&draft, "self", "confused"));

        // Relational mark keyed by (Source, Kind, Target)
        let req = ApplyMarkRequest {
            source: ActorId::new("paladin_a"),
            kind: "smite_evil".to_string(),
            target: ActorId::new("dragon"),
            mechanism_id: MechanismId::new("paladin:smite_evil"),
            duration_rounds: None,
            max_targets_per_source: 1,
            replace_oldest_on_exceed: true,
            bypass_dr: true,
            channel_deltas: Vec::new(),
            target_cooldown_hours: None,
        };
        if let Err(err) = record_relational_mark_compat(&mut draft, req) {
            panic!("record_relational_mark_compat failed: {err}");
        }
        assert_eq!(draft.encounter_ledger.relational_marks.len(), 1);
    }
}
