//! Facade around [`pcgen_engine_core::Engine`] exposing encounter actions,
//! cast previews, class-play resolvers, and case replays alongside all core
//! evaluation methods via [`std::ops::Deref`].

pub use pcgen_engine_core::engine::{
    effective_class_levels, lane_summary, save_ability_modifier, stat_modifier,
    stat_modifier_for_pack,
};
pub use pcgen_engine_core::Engine as CoreEngine;

use crate::build::BuildAudit;
use crate::draft::CharacterDraft;
use crate::progression::ClassProgress;
use pcgen_core::encounter_ledger::{ApplyMarkRequest, LedgerError};
use pcgen_core::magic_track::MagicTrackIR;
use pcgen_core::mechanisms::PoolResetCadence;
use pcgen_core::rule_lens::{CombatManeuverKind, FrameLens, ManeuverActionRule, RuleLens};
use pcgen_core::CompiledRulePack;
use std::collections::BTreeMap;
use std::ops::Deref;
use std::sync::Arc;

/// Full runtime engine combining core deterministic evaluation (`pcgen-engine-core`)
/// with encounter/class-action resolvers.
#[derive(Debug, Clone)]
pub struct Engine(pub CoreEngine);

impl Deref for Engine {
    type Target = CoreEngine;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<CoreEngine> for Engine {
    fn as_ref(&self) -> &CoreEngine {
        &self.0
    }
}

impl From<CoreEngine> for Engine {
    fn from(core: CoreEngine) -> Self {
        Self(core)
    }
}

impl Engine {
    pub fn new(pack: CompiledRulePack) -> Self {
        Self(CoreEngine::new(pack))
    }

    /// Construct an engine backed by a shared immutable rule pack without
    /// cloning `CompiledRulePack`.
    pub fn from_arc(pack: Arc<CompiledRulePack>) -> Self {
        Self(CoreEngine::from_arc(pack))
    }

    /// Access the underlying core evaluation engine explicitly.
    pub fn as_core(&self) -> &CoreEngine {
        &self.0
    }

    /// Unwrap into the underlying core evaluation engine.
    pub fn into_core(self) -> CoreEngine {
        self.0
    }

    /// Consume this engine and recover an owned copy of its compiled rule pack.
    pub fn into_pack(self) -> CompiledRulePack {
        self.0.into_pack()
    }

    /// Override progression tables. Useful for tests and small demos.
    pub fn with_progressions(self, progressions: BTreeMap<String, ClassProgress>) -> Self {
        Self(self.0.with_progressions(progressions))
    }

    /// Audit chronological build legality, using full encounter `cast_preview`
    /// for prestige classes with `entry_spells_any` requirements.
    pub fn audit_build(&self, d: &CharacterDraft) -> BuildAudit {
        self.0
            .audit_build_with_entry_spell_check(d, &|before, track, spell| {
                self.cast_preview(
                    before,
                    &pcgen_core::magic::CastRequest {
                        class_id: track.to_string(),
                        spell: spell.to_string(),
                        ..Default::default()
                    },
                )
                .is_ok()
            })
    }

    /// Adapt an incomplete forum chronology without inventing omitted selections.
    pub fn audit_sequence(&self, d: &CharacterDraft, feats: &[(u32, String)]) -> BuildAudit {
        self.0
            .audit_sequence_with_entry_spell_check(d, feats, &|before, track, spell| {
                self.cast_preview(
                    before,
                    &pcgen_core::magic::CastRequest {
                        class_id: track.to_string(),
                        spell: spell.to_string(),
                        ..Default::default()
                    },
                )
                .is_ok()
            })
    }

    /// Resolve the effective 8-axis [`RuleLens`] for `draft` via the temporary
    /// P2A/P2B `compat_lens` bridge (migrates directly onto core in W12).
    pub fn effective_rule_lens(&self, draft: &CharacterDraft) -> RuleLens {
        crate::compat_lens::effective_rule_lens(self.pack(), draft)
    }

    /// Resolve the effective per-frame [`FrameLens`] at 1-based `level`.
    pub fn effective_frame_lens(&self, draft: &CharacterDraft, level: u32) -> FrameLens {
        crate::compat_lens::effective_frame_lens(self.pack(), draft, level)
    }

    /// True if `draft` currently resolves combat maneuvers under the PF1 CMB/CMD horizon.
    pub fn is_pf1_horizon(&self, draft: &CharacterDraft) -> bool {
        crate::compat_lens::is_pf1_horizon(self.pack(), draft)
    }

    /// Resolve combat maneuver action-slot legality and `!Prone` guard eligibility.
    pub fn evaluate_maneuver_legality(
        &self,
        draft: &CharacterDraft,
        maneuver: CombatManeuverKind,
        target_is_prone: bool,
    ) -> (ManeuverActionRule, bool) {
        crate::compat_lens::evaluate_maneuver_legality(
            self.pack(),
            draft,
            maneuver,
            target_is_prone,
        )
    }

    /// Look up the lifted [`MagicTrackIR`] for `class_id`.
    pub fn resolve_class_magic_track(&self, class_id: &str) -> Option<MagicTrackIR> {
        crate::compat_lens::resolve_magic_track(self.pack(), class_id)
    }

    /// Synchronize `draft.encounter_ledger.clock` from legacy `class_play` seconds.
    pub fn prepare_encounter_ledger(&self, draft: &mut CharacterDraft) {
        crate::compat_lens::sync_clock_from_class_play(draft);
    }

    /// Mirror `draft.encounter_ledger.clock` back to legacy `class_play` seconds.
    pub fn commit_encounter_ledger(&self, draft: &mut CharacterDraft) {
        crate::compat_lens::sync_clock_to_class_play(draft);
    }

    /// Sync a resource pool's capacity/spent usage into `draft.encounter_ledger`.
    pub fn sync_encounter_pool(
        &self,
        draft: &mut CharacterDraft,
        actor: &str,
        pool_id: &str,
        capacity: u32,
        spent: u32,
        cadence: PoolResetCadence,
    ) {
        crate::compat_lens::sync_pool_usage(draft, actor, pool_id, capacity, spent, cadence);
    }

    /// True if `actor` has an active/lingering Rage in `encounter_ledger` or legacy `class_play`.
    pub fn is_actor_raging(&self, draft: &CharacterDraft, actor: &str) -> bool {
        crate::compat_lens::active_rage_present(draft, actor)
    }

    /// True if `actor` suffers an unsuppressed `condition` in `encounter_ledger` or legacy `class_play`.
    pub fn is_actor_condition_active(
        &self,
        draft: &CharacterDraft,
        actor: &str,
        condition: &str,
    ) -> bool {
        crate::compat_lens::active_condition_present(draft, actor, condition)
    }

    /// Record a directed `(Source, Kind, Target)` relational mark in `draft.encounter_ledger`.
    pub fn record_relational_mark(
        &self,
        draft: &mut CharacterDraft,
        req: ApplyMarkRequest,
    ) -> Result<(), LedgerError> {
        crate::compat_lens::record_relational_mark_compat(draft, req)
    }
}
