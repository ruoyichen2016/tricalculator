//! The runtime rule pack: what the engine reads.
//!
//! These types live here rather than in `pcgen-ir` so that the engine depends
//! on the *shape of the data* and not on the PCGen translator.  `pcgen-ir`
//! re-exports them, because lowering produces them.

use crate::domain::{
    BonusFeatTrack, ClassDefinition, ClassProgression, DeityDefinition, DomainDefinition,
    EquipmentDefinition, EquipmentModifierDefinition, RaceDefinition, SkillDefinition,
    SpellDefinition, TemplateDefinition,
};
use crate::{
    AbilityCategoryDefinition, AbilityDefinition, AlignmentDefinition, CompanionModDefinition,
    CompiledEntity, CreatureTraits, KitDefinition, RuleCoverage, SizeDefinition, StatDefinition,
    VariantDefinition,
};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

/// Per-pack opaque runtime cache slot (e.g. `pcgen-engine`'s `PackEffectIndex`).
///
/// Not serialized, ignored by `PartialEq`, and cleared on `Clone` so every
/// freshly compiled, reloaded, or cloned pack starts with an empty cache and
/// can never return a stale index for a previously dropped pack at the same
/// memory address.
#[derive(Default)]
pub struct RuntimeCacheSlot {
    inner: RwLock<Option<(u64, Arc<dyn Any + Send + Sync>)>>,
}

impl std::fmt::Debug for RuntimeCacheSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeCacheSlot").finish_non_exhaustive()
    }
}

impl Clone for RuntimeCacheSlot {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for RuntimeCacheSlot {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl Eq for RuntimeCacheSlot {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledPackHeader {
    #[serde(default)]
    pub game_mode: Option<String>,
    #[serde(default)]
    pub sources: Vec<String>,
    /// Deterministic fingerprint of the pack's runtime semantics.
    #[serde(default)]
    pub rules_fingerprint: String,
    /// Upstream PCGen data revision the pack was built from, when known.
    #[serde(default)]
    pub data_ref: Option<String>,
    /// Every campaign in the pack's `.pcc` graph, for `PRECAMPAIGN`.
    ///
    /// PCGen answers that tag from the *loaded sources*, so a compiled pack has
    /// to remember which campaigns it was built from.  The graph's root is the
    /// "selected" source; the rest arrived through `PCC:` includes.
    #[serde(default)]
    pub campaigns: Vec<CampaignSource>,
    /// Active campaign profile title when loaded from a TOML profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile_title: Option<String>,
    /// Legacy edition handling policy active for this compiled pack.
    #[serde(default)]
    pub legacy_policy: crate::books::LegacyPolicy,
    /// Source tiers active in this compiled pack.
    #[serde(default)]
    pub active_tiers: Vec<crate::books::SourceTier>,
}

/// One campaign in a pack's `.pcc` graph.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignSource {
    /// PCGen `CAMPAIGN:` — the display name.
    #[serde(default)]
    pub name: String,
    /// PCGen `KEY:`, which is what `PRECAMPAIGN` matches by; `PObject.getKeyName`
    /// falls back to the display name.
    #[serde(default)]
    pub key: Option<String>,
    /// PCGen `BOOKTYPE:` values, for `BOOKTYPE=` / `INCLUDESBOOKTYPE=`.
    #[serde(default)]
    pub book_types: Vec<String>,
    /// True for the campaign the pack was compiled from — PCGen's *selected*
    /// source.  A plain `PRECAMPAIGN:x` and `BOOKTYPE=` count only these;
    /// `INCLUDES=` and `INCLUDESBOOKTYPE=` also count the includes.
    #[serde(default)]
    pub is_root: bool,
}

impl CampaignSource {
    /// The identifier `PRECAMPAIGN` matches: the key when there is one.
    ///
    /// PCGen's `Globals.getCampaignKeyedSilently` compares `getKeyName()`, which
    /// is the `KEY:` when set and the display name otherwise.
    pub fn identifier(&self) -> &str {
        self.key.as_deref().unwrap_or(&self.name)
    }

    pub fn has_book_type(&self, book_type: &str) -> bool {
        self.book_types
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(book_type.trim()))
    }
}

/// Runtime-facing rule pack.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CompiledRulePack {
    #[serde(default)]
    pub maneuvers: BTreeMap<String, crate::martial::Maneuver>,
    pub header: CompiledPackHeader,
    pub entities: Vec<CompiledEntity>,
    pub coverage: RuleCoverage,
    #[serde(default)]
    pub races: BTreeMap<String, RaceDefinition>,
    #[serde(default)]
    pub classes: BTreeMap<String, ClassDefinition>,
    #[serde(default)]
    pub skills: BTreeMap<String, SkillDefinition>,
    #[serde(default)]
    pub spells: BTreeMap<String, SpellDefinition>,
    #[serde(default)]
    pub equipment: BTreeMap<String, EquipmentDefinition>,
    #[serde(default)]
    pub equipment_modifiers: BTreeMap<String, EquipmentModifierDefinition>,
    #[serde(default)]
    pub deities: BTreeMap<String, DeityDefinition>,
    #[serde(default)]
    pub domains: BTreeMap<String, DomainDefinition>,
    #[serde(default)]
    pub variants: BTreeMap<String, VariantDefinition>,
    #[serde(default)]
    pub kits: BTreeMap<String, KitDefinition>,
    #[serde(default)]
    pub templates: BTreeMap<String, TemplateDefinition>,
    #[serde(default)]
    pub abilities: BTreeMap<String, AbilityDefinition>,
    #[serde(default)]
    pub ability_categories: BTreeMap<String, AbilityCategoryDefinition>,
    #[serde(default)]
    pub creature_trait_records: BTreeMap<String, CreatureTraits>,
    #[serde(default)]
    pub companion_mods: BTreeMap<String, Vec<CompanionModDefinition>>,
    #[serde(default)]
    pub sizes: BTreeMap<String, SizeDefinition>,
    #[serde(default)]
    pub stats: BTreeMap<String, StatDefinition>,
    #[serde(default)]
    pub alignments: BTreeMap<String, AlignmentDefinition>,
    #[serde(default)]
    pub progressions: BTreeMap<String, ClassProgression>,
    /// Sourcebook governance summaries (WotC 3.5e/3.0e, Dragon Magazine, Third-Party, Homebrew).
    #[serde(default)]
    pub books: Vec<crate::books::BookSummary>,
    /// Superseded 3.0e or earlier-printing rules preserved as inspectable/selectable variants.
    #[serde(default)]
    pub edition_variants: Vec<crate::books::EditionVariantRecord>,
    /// Book ID provenance keyed by `<kind>:<id>` (e.g. `class:Fighter` -> `phb`).
    #[serde(default)]
    pub entity_books: BTreeMap<String, String>,
    /// Formatted RAW citation keyed by `<kind>:<id>` (e.g. `class:Fighter` -> `Player's Handbook, p.37`).
    #[serde(default)]
    pub entity_citations: BTreeMap<String, String>,
    /// Psionic power definitions (`[[powers]]` in RAW TOML).
    #[serde(default)]
    pub powers: BTreeMap<String, crate::psionics::PowerDefinition>,
    /// Incarnum soulmeld definitions (`[[soulmelds]]` in RAW TOML).
    #[serde(default)]
    pub soulmelds: BTreeMap<String, crate::incarnum::SoulmeldDefinition>,
    /// Invocation definitions (`[[invocations]]` in RAW TOML).
    #[serde(default)]
    pub invocations: BTreeMap<String, crate::warlock::InvocationDefinition>,
    /// Pact binding vestige definitions (`[[vestiges]]` in RAW TOML).
    #[serde(default)]
    pub vestiges: BTreeMap<String, crate::pact_binding::VestigeDefinition>,
    /// Shadow magic mystery definitions (`[[mysteries]]` in RAW TOML).
    #[serde(default)]
    pub mysteries: BTreeMap<String, crate::shadow_magic::MysteryDefinition>,
    /// Truenaming utterance definitions (`[[utterances]]` in RAW TOML).
    #[serde(default)]
    pub utterances: BTreeMap<String, crate::truenaming::UtteranceDefinition>,
    /// Opaque runtime cache (not persisted) used by engines for derived pack indexes.
    #[serde(skip)]
    pub runtime_cache: RuntimeCacheSlot,
}

impl CompiledRulePack {
    /// Fetch or lazily build a derived runtime cache stored on this pack instance.
    pub fn get_or_build_runtime_cache<T, F>(&self, signature: u64, build: F) -> Arc<T>
    where
        T: Send + Sync + 'static,
        F: FnOnce(&Self) -> T,
    {
        {
            let guard = self
                .runtime_cache
                .inner
                .read()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some((cached_sig, cached)) = guard.as_ref() {
                if *cached_sig == signature {
                    if let Ok(typed) = Arc::clone(cached).downcast::<T>() {
                        return typed;
                    }
                }
            }
        }
        let built = Arc::new(build(self));
        let erased: Arc<dyn Any + Send + Sync> = Arc::clone(&built) as Arc<dyn Any + Send + Sync>;
        let mut guard = self
            .runtime_cache
            .inner
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some((signature, erased));
        built
    }

    /// Look up a class definition by ID or display name (case-insensitive).
    pub fn class_definition(&self, class_id: &str) -> Option<&ClassDefinition> {
        self.classes.get(class_id).or_else(|| {
            self.classes.values().find(|class| {
                class.id.eq_ignore_ascii_case(class_id) || class.name.eq_ignore_ascii_case(class_id)
            })
        })
    }

    /// All data-driven bonus feat slot tracks declared on `class_id`.
    pub fn class_bonus_feat_tracks(&self, class_id: &str) -> &[BonusFeatTrack] {
        self.class_definition(class_id)
            .map(|class| class.bonus_feat_tracks.as_slice())
            .unwrap_or(&[])
    }

    /// Look up a specific bonus feat track on `class_id` by track ID or name (case-insensitive).
    pub fn bonus_feat_track(&self, class_id: &str, track_id: &str) -> Option<&BonusFeatTrack> {
        self.class_bonus_feat_tracks(class_id).iter().find(|track| {
            track.id.eq_ignore_ascii_case(track_id) || track.name.eq_ignore_ascii_case(track_id)
        })
    }

    /// Bonus feat slot levels for a specific `(class_id, track_id)` pair.
    ///
    /// Returns an empty slice when the class or track is absent from the rule pack.
    pub fn bonus_feat_track_levels(&self, class_id: &str, track_id: &str) -> &[u32] {
        self.bonus_feat_track(class_id, track_id)
            .map(|track| track.levels.as_slice())
            .unwrap_or(&[])
    }

    /// Sorted, deduplicated union of bonus feat slot levels across the requested tracks of `class_id`.
    pub fn bonus_feat_levels_for_tracks(&self, class_id: &str, track_ids: &[&str]) -> Vec<u32> {
        let mut levels: Vec<u32> = track_ids
            .iter()
            .flat_map(|track_id| {
                self.bonus_feat_track_levels(class_id, track_id)
                    .iter()
                    .copied()
            })
            .collect();
        levels.sort_unstable();
        levels.dedup();
        levels
    }

    /// Sorted, deduplicated union of all bonus feat slot levels across every track on `class_id`.
    pub fn class_bonus_feat_levels(&self, class_id: &str) -> Vec<u32> {
        let mut levels: Vec<u32> = self
            .class_bonus_feat_tracks(class_id)
            .iter()
            .flat_map(|track| track.levels.iter().copied())
            .collect();
        levels.sort_unstable();
        levels.dedup();
        levels
    }

    /// Sorted, deduplicated bonus feat slot levels on `class_id` whose track explicitly lists
    /// `feat_name` in `allowed_feats` (case-insensitive).
    pub fn class_bonus_feat_levels_for_feat(&self, class_id: &str, feat_name: &str) -> Vec<u32> {
        let mut levels: Vec<u32> = self
            .class_bonus_feat_tracks(class_id)
            .iter()
            .filter(|track| {
                track
                    .allowed_feats
                    .iter()
                    .any(|allowed| allowed.eq_ignore_ascii_case(feat_name))
            })
            .flat_map(|track| track.levels.iter().copied())
            .collect();
        levels.sort_unstable();
        levels.dedup();
        levels
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    pub coverage: RuleCoverage,
    pub patch_operations: usize,
    pub diagnostics: usize,
    pub error_diagnostics: usize,
    /// Executable effects attached to `SPELL` / `POWER` / `DOMAIN`
    /// definitions.
    #[serde(default)]
    pub spell_effects: usize,
    /// Executable effects attached to `POWER` definitions.
    #[serde(default)]
    pub psionic_effects: usize,
}
