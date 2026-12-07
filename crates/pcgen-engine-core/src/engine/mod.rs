//! Deterministic runtime engine.

mod casting;
mod companions;
mod creature_traits;
mod equipment_and_skills;
mod evaluate;
mod movement;
pub mod provenance;
mod psionics;
mod stats;
mod turning_and_dodge;
mod validation;

#[cfg(test)]
mod tests;

pub use equipment_and_skills::{
    build_equipment_topology, build_equipment_topology_with_speed, evaluate_equipment_topology,
    skill_name_to_facet_and_subtrack,
};
pub use evaluate::{collect_active_amplifiers, natural_armor_breakdown};
pub use provenance::{ProvenanceTerm, StatProvenance};
pub use stats::lane_summary;
#[allow(unused_imports)]
pub use stats::stat_modifier;
pub use stats::{effective_class_levels, save_ability_modifier, stat_modifier_for_pack};

use crate::draft::CharacterDraft;
use crate::effects::{apply_effects_with_index, EffectState, PackEffectIndex};
use crate::progression::ClassProgress;
use pcgen_core::domain::{ClassDefinition, RaceDefinition};
use pcgen_core::{AdvancementLane, CompiledRulePack, VariantDefinition};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

pub struct Engine {
    pack: Arc<CompiledRulePack>,
    effect_index: OnceLock<Arc<PackEffectIndex>>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("pack", &self.pack)
            .field(
                "effect_index_initialized",
                &self.effect_index.get().is_some(),
            )
            .finish()
    }
}

impl Clone for Engine {
    fn clone(&self) -> Self {
        Self {
            pack: Arc::clone(&self.pack),
            effect_index: self.effect_index.clone(),
        }
    }
}

impl Engine {
    pub fn new(mut pack: CompiledRulePack) -> Self {
        pack.runtime_cache = Default::default();
        Self {
            pack: Arc::new(pack),
            effect_index: OnceLock::new(),
        }
    }

    /// Construct an engine backed by a shared immutable rule pack without
    /// cloning `CompiledRulePack`.
    ///
    /// `Engine` owns an independent `OnceLock<Arc<PackEffectIndex>>` and never
    /// reads `CompiledRulePack::runtime_cache`, so `from_arc` is immune to any
    /// pre-existing `runtime_cache` entries on `pack`.
    pub fn from_arc(pack: Arc<CompiledRulePack>) -> Self {
        Self {
            pack,
            effect_index: OnceLock::new(),
        }
    }

    /// Immutable view of the compiled rule pack owned by this engine.
    pub fn pack(&self) -> &CompiledRulePack {
        &self.pack
    }

    /// Shared handle to this engine's immutable compiled rule pack (O(1) refcount bump).
    pub fn pack_arc(&self) -> Arc<CompiledRulePack> {
        Arc::clone(&self.pack)
    }

    /// Consume this engine and recover an owned copy of its compiled rule pack.
    ///
    /// Unwraps the `Arc` with zero cloning when uniquely owned, or clones the
    /// pack via `Arc::unwrap_or_clone` if another `Engine` or caller shares it.
    pub fn into_pack(self) -> CompiledRulePack {
        Arc::unwrap_or_clone(self.pack)
    }

    pub fn effect_index(&self) -> &Arc<PackEffectIndex> {
        self.effect_index
            .get_or_init(|| Arc::new(PackEffectIndex::build(&self.pack)))
    }

    /// Apply all effects reachable from the draft using this engine's immutable pack index cache.
    pub fn apply_effects(&self, draft: &CharacterDraft) -> EffectState {
        apply_effects_with_index(&self.pack, draft, self.effect_index())
    }

    pub fn class_magic(&self, id: &str) -> Option<&pcgen_core::magic::ClassMagic> {
        crate::magic::class_magic_with_index(&self.pack, self.effect_index(), id)
    }

    /// Look up the compiled class entity carrying `ClassMagic` in O(1) via the cached pack index.
    pub fn class_magic_entity(&self, class_id: &str) -> Option<&pcgen_core::CompiledEntity> {
        let index = self.effect_index();
        index
            .class_magic_by_name
            .get(&class_id.to_ascii_lowercase())
            .or_else(|| {
                index
                    .class_magic_by_name
                    .get(&crate::effects::normalized(class_id))
            })
            .and_then(|&idx| self.pack.entities.get(idx))
    }

    /// Return all classes that expose compiled `ClassMagic` progression tables.
    pub fn classes_with_magic(&self) -> Vec<&ClassDefinition> {
        let index = self.effect_index();
        self.pack
            .classes
            .values()
            .filter(|c| {
                index
                    .class_magic_by_name
                    .contains_key(&c.id.to_ascii_lowercase())
                    || index
                        .class_magic_by_name
                        .contains_key(&crate::effects::normalized(&c.id))
            })
            .collect()
    }

    /// Warm the internal entity/effect index ahead of incoming requests.
    pub fn warm_index(&self) {
        let _ = self.effect_index();
    }

    /// Override progression tables.  Useful for tests and small demos.
    pub fn with_progressions(self, progressions: BTreeMap<String, ClassProgress>) -> Self {
        let mut pack = self.into_pack();
        pack.progressions = progressions;
        Self::new(pack)
    }

    pub fn find_psionic_power(&self, id_or_name: &str) -> Option<(String, String)> {
        if let Some(power) = self.pack.powers.values().find(|entry| {
            entry.id.eq_ignore_ascii_case(id_or_name) || entry.name.eq_ignore_ascii_case(id_or_name)
        }) {
            return Some((power.id.clone(), power.name.clone()));
        }
        self.pack
            .spells
            .values()
            .find(|entry| {
                entry.is_psionic
                    && (entry.id.eq_ignore_ascii_case(id_or_name)
                        || entry.name.eq_ignore_ascii_case(id_or_name))
            })
            .map(|entry| (entry.id.clone(), entry.name.clone()))
    }

    pub fn psionic_powers(&self, class_id: Option<&str>) -> Vec<&pcgen_core::PowerDefinition> {
        self.pack
            .powers
            .values()
            .filter(|power| {
                class_id.is_none_or(|cid| power.classes.keys().any(|k| k.eq_ignore_ascii_case(cid)))
            })
            .collect()
    }

    pub fn available_soulmelds(
        &self,
        class_id: Option<&str>,
    ) -> Vec<&pcgen_core::SoulmeldDefinition> {
        self.pack
            .soulmelds
            .values()
            .filter(|meld| {
                class_id.is_none_or(|cid| {
                    meld.classes.is_empty()
                        || meld.classes.iter().any(|c| c.eq_ignore_ascii_case(cid))
                })
            })
            .collect()
    }

    pub fn available_vestiges(
        &self,
        max_level: Option<u32>,
    ) -> Vec<&pcgen_core::VestigeDefinition> {
        self.pack
            .vestiges
            .values()
            .filter(|v| max_level.is_none_or(|m| v.level <= m))
            .collect()
    }

    pub fn available_mysteries(
        &self,
        class_id: Option<&str>,
        max_level: Option<u32>,
    ) -> Vec<&pcgen_core::MysteryDefinition> {
        self.pack
            .mysteries
            .values()
            .filter(|m| {
                max_level.is_none_or(|max_lvl| m.level <= max_lvl)
                    && class_id.is_none_or(|cid| {
                        m.classes.is_empty()
                            || m.classes.iter().any(|c| c.eq_ignore_ascii_case(cid))
                    })
            })
            .collect()
    }

    pub fn available_utterances(
        &self,
        class_id: Option<&str>,
        lexicon: Option<pcgen_core::UtteranceLexicon>,
        max_level: Option<u32>,
    ) -> Vec<&pcgen_core::UtteranceDefinition> {
        self.pack
            .utterances
            .values()
            .filter(|u| {
                lexicon.is_none_or(|lex| u.lexicon == lex)
                    && max_level.is_none_or(|max_lvl| u.level <= max_lvl)
                    && class_id.is_none_or(|cid| {
                        u.classes.is_empty()
                            || u.classes.iter().any(|c| c.eq_ignore_ascii_case(cid))
                    })
            })
            .collect()
    }

    pub(super) fn equipment_modifier(
        &self,
        key: &str,
    ) -> Option<&pcgen_core::EquipmentModifierDefinition> {
        self.pack.equipment_modifiers.get(key).or_else(|| {
            self.pack
                .equipment_modifiers
                .iter()
                .find(|(candidate, def)| {
                    candidate.eq_ignore_ascii_case(key) || def.name.eq_ignore_ascii_case(key)
                })
                .map(|(_, definition)| definition)
        })
    }

    pub(super) fn alignment(&self, alignment: &str) -> Option<&pcgen_core::AlignmentDefinition> {
        self.pack.alignments.get(alignment).or_else(|| {
            self.pack
                .alignments
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(alignment))
                .map(|(_, definition)| definition)
        })
    }

    pub(super) fn deity(&self, deity: &str) -> Option<&pcgen_core::DeityDefinition> {
        self.pack.deities.get(deity).or_else(|| {
            self.pack
                .deities
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(deity))
                .map(|(_, deity)| deity)
        })
    }

    pub(super) fn domain(&self, domain: &str) -> Option<&pcgen_core::DomainDefinition> {
        self.pack.domains.get(domain).or_else(|| {
            self.pack
                .domains
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(domain))
                .map(|(_, domain)| domain)
        })
    }

    pub(super) fn variants_for(
        &self,
        lane: &AdvancementLane,
        class_id: &str,
    ) -> Vec<&VariantDefinition> {
        crate::progression::variants_for(&self.pack, lane, class_id)
    }

    pub(super) fn race(&self, race_id: &str) -> Option<&RaceDefinition> {
        crate::progression::find_race(&self.pack, race_id)
    }

    pub fn progression(&self, class_id: &str) -> Option<&ClassProgress> {
        crate::progression::find_progression(&self.pack, class_id)
    }

    pub fn class(&self, class_id: &str) -> Option<&ClassDefinition> {
        crate::progression::find_class(&self.pack, class_id)
    }

    pub(crate) fn skill(&self, name: &str) -> Option<&pcgen_core::SkillDefinition> {
        self.pack.skills.get(name).or_else(|| {
            self.pack
                .skills
                .iter()
                .find(|(key, skill)| {
                    key.eq_ignore_ascii_case(name) || skill.name.eq_ignore_ascii_case(name)
                })
                .map(|(_, skill)| skill)
        })
    }

    /// Resolve the active 8-axis [`pcgen_core::rule_lens::RuleLens`] for `draft`,
    /// honoring `draft.active_lens_id` and per-character `draft.horizon_lens`
    /// precedence (explicit character override > active campaign profile default).
    pub fn effective_rule_lens(&self, draft: &CharacterDraft) -> pcgen_core::rule_lens::RuleLens {
        effective_rule_lens_for_pack(&self.pack, draft)
    }

    /// Resolve the effective per-frame [`pcgen_core::rule_lens::FrameLens`] at 1-based `level`.
    pub fn effective_frame_lens(
        &self,
        draft: &CharacterDraft,
        level: u32,
    ) -> pcgen_core::rule_lens::FrameLens {
        effective_frame_lens_for_pack(&self.pack, draft, level)
    }

    /// Look up the [`pcgen_core::facet_mask::CutSpec`] backing `draft`'s effective rule lens.
    pub fn effective_cut_spec(
        &self,
        draft: &CharacterDraft,
    ) -> Option<&pcgen_core::facet_mask::CutSpec> {
        let lens = self.effective_rule_lens(draft);
        self.pack.cut_spec_for_lens(&lens)
    }

    /// Derive multi-modal [`pcgen_core::weapon_modes::WeaponSpec`] entries from resolved equipment.
    pub fn resolve_multi_modal_weapons(
        &self,
        equipment: &[pcgen_core::EquipmentDefinition],
    ) -> Vec<pcgen_core::weapon_modes::WeaponSpec> {
        equipment
            .iter()
            .filter_map(crate::wield_eval::weapon_spec_from_equipment)
            .collect()
    }
}

pub(crate) fn effective_rule_lens_for_pack(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> pcgen_core::rule_lens::RuleLens {
    let base = draft
        .active_lens_id
        .as_ref()
        .and_then(|id| pack.rule_lenses.get(id).cloned())
        .unwrap_or_else(|| pack.active_rule_lens());
    let horizon = draft.effective_horizon_lens(&base.horizon).clone();
    pcgen_core::rule_lens::RuleLens {
        id: base.id,
        frame: base.frame,
        horizon,
    }
}

pub(crate) fn effective_frame_lens_for_pack(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    level: u32,
) -> pcgen_core::rule_lens::FrameLens {
    let campaign_frame = effective_rule_lens_for_pack(pack, draft).frame;
    draft
        .advancement
        .iter()
        .find(|frame| frame.character_level == level)
        .map(|frame| frame.effective_frame_lens(campaign_frame))
        .unwrap_or(campaign_frame)
}
