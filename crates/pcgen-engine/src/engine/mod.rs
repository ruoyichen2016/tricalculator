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
}
