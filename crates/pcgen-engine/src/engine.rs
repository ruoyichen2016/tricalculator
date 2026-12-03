//! Deterministic runtime engine.

use crate::bonuses::{stacked_components, BonusGroup, BonusPolicy};

use crate::draft::{CharacterDraft, ClassLevelSummary};
use crate::effects::{apply_effects_with_index, EffectState, PackEffectIndex};
use crate::progression::{find_progression, ClassProgress, ProgressSource};
use crate::snapshot::CharacterSnapshot;
use pcgen_core::domain::{ClassDefinition, EquipmentDefinition, RaceDefinition};
use pcgen_core::CompiledRulePack;
use pcgen_core::{
    evaluate_faith, plan_gestalt, AdvancementLane, DivineTrack, FaithPolicy, GestaltPolicy, LaneId,
    SaveKind, VariantDefinition,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

type SpellcastingMaps = (
    BTreeMap<String, i32>,
    BTreeMap<String, i32>,
    BTreeMap<String, u32>,
    BTreeMap<String, u32>,
    BTreeMap<String, u32>,
);

type PsionicMaps = (
    BTreeMap<String, i32>,
    BTreeMap<String, i32>,
    BTreeMap<String, Vec<String>>,
);

/// Aggregated creature traits merged from all active owner entities.
#[derive(Debug, Default, PartialEq, Eq)]
struct CreatureTraitAccumulator {
    vision: Vec<String>,
    damage_reduction: Vec<String>,
    spell_resistance: Option<i32>,
    natural_attacks: Vec<pcgen_core::NaturalAttack>,
    reach_feet: Option<i32>,
    reach_mult: Option<i32>,
    unarmed_damage: Vec<String>,
    unarmed_mult: Option<i32>,
    attack_cycle: Vec<String>,
    move_clone: Vec<String>,
}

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

    pub(crate) fn effect_index(&self) -> &Arc<PackEffectIndex> {
        self.effect_index
            .get_or_init(|| Arc::new(PackEffectIndex::build(&self.pack)))
    }

    /// Apply all effects reachable from the draft using this engine's immutable pack index cache.
    pub fn apply_effects(&self, draft: &CharacterDraft) -> EffectState {
        apply_effects_with_index(&self.pack, draft, self.effect_index())
    }

    pub(crate) fn class_magic(&self, id: &str) -> Option<&pcgen_core::magic::ClassMagic> {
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

    pub(crate) fn find_psionic_power(&self, id_or_name: &str) -> Option<(String, String)> {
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

    /// Effective Character Level: class levels + racial HD + race LA + template LA.
    pub fn effective_character_level(&self, draft: &CharacterDraft) -> i32 {
        let has_monster_class = effective_class_levels(&self.pack, draft)
            .iter()
            .any(|entry| self.class(&entry.class_id).is_some_and(|c| c.is_monster));
        let race = self.race(&draft.race_id);
        let racial_hd = if has_monster_class {
            0
        } else {
            race.map_or(0, |r| r.racial_hd as i32)
        };
        let race_la = race.and_then(|r| r.level_adjustment).unwrap_or(0);
        let mut template_la = 0i32;
        let mut seen = std::collections::BTreeSet::new();
        for name in race
            .map(|r| r.templates.as_slice())
            .unwrap_or_default()
            .iter()
            .chain(draft.templates.iter())
        {
            if seen.insert(name.to_ascii_lowercase()) {
                if let Some(t) = find_template(&self.pack, name) {
                    template_la += t.level_adjustment.unwrap_or(0);
                }
            }
        }
        draft.total_level() as i32 + racial_hd + race_la + template_la
    }

    /// Ability-score modifiers for all core stats, honouring typed `STATMOD`
    /// formulas where present.
    fn ability_modifiers(
        &self,
        stats: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> BTreeMap<String, i32> {
        let mut modifiers = BTreeMap::new();
        for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            let score = stats.get(stat).copied().unwrap_or(10);
            modifiers.insert(
                stat.to_string(),
                crate::derived::report(
                    stat_modifier_for_pack(&self.pack, stat, score),
                    diagnostics,
                )
                .unwrap_or_default(),
            );
        }
        modifiers
    }

    /// Apply `DEFINESTAT:MINVALUE` from the active race and templates.
    fn apply_stat_minimums(
        &self,
        stats: &mut BTreeMap<String, i32>,
        draft: &CharacterDraft,
        effect_state: &crate::effects::EffectState,
    ) {
        let mut minimums: BTreeMap<String, i32> = BTreeMap::new();
        if let Some(race) = self.race(&draft.race_id) {
            for (stat, minimum) in &race.stat_minimums {
                minimums
                    .entry(stat.to_ascii_uppercase())
                    .and_modify(|value| *value = (*value).max(*minimum))
                    .or_insert(*minimum);
            }
        }
        for template_name in &effect_state.templates {
            if let Some(template) = find_template(&self.pack, template_name) {
                for (stat, minimum) in &template.stat_minimums {
                    minimums
                        .entry(stat.to_ascii_uppercase())
                        .and_modify(|value| *value = (*value).max(*minimum))
                        .or_insert(*minimum);
                }
            }
        }
        for (stat, minimum) in minimums {
            let entry = stats.entry(stat).or_insert(minimum);
            *entry = (*entry).max(minimum);
        }
    }

    /// Rank the draft race size, using the compiled `SIZE` records'
    /// `SIZENUM` values when available and falling back to the canonical d20
    /// order otherwise.
    fn size_rank(&self, race_id: &str) -> usize {
        let Some(race) = self.race(race_id) else {
            return 4;
        };
        let normalized = pcgen_core::normalize_size(&race.size);
        let abbreviation = normalized
            .chars()
            .next()
            .map(|ch| ch.to_ascii_uppercase().to_string())
            .unwrap_or_default();
        let definition = self.pack.sizes.get(&abbreviation).or_else(|| {
            self.pack.sizes.iter().find_map(|(key, definition)| {
                (key.eq_ignore_ascii_case(&abbreviation)
                    || definition.id.eq_ignore_ascii_case(&abbreviation)
                    || pcgen_core::normalize_size(&definition.name) == normalized)
                    .then_some(definition)
            })
        });
        if let Some(size_number) = definition
            .and_then(|definition| definition.size_number.as_deref())
            .and_then(|raw| raw.trim().parse::<f64>().ok())
        {
            // RSRD uses 010..090 for Fine..Colossal.
            if size_number >= 10.0 {
                return (size_number / 10.0).round().max(1.0) as usize - 1;
            }
        }
        pcgen_core::size_rank(&race.size)
    }

    pub fn evaluate(&self, draft: &CharacterDraft) -> CharacterSnapshot {
        self.evaluate_spellgrace_context(draft, false)
    }
    pub(crate) fn evaluate_spellgrace_context(
        &self,
        draft: &CharacterDraft,
        against_spell: bool,
    ) -> CharacterSnapshot {
        self.evaluate_class_spell_save_context(draft, against_spell, false)
    }
    pub(crate) fn evaluate_class_spell_save_context(
        &self,
        draft: &CharacterDraft,
        against_spell: bool,
        elemental_mastery: bool,
    ) -> CharacterSnapshot {
        if draft.build_history.is_some() {
            return match draft.materialized() {
                Ok(d) => {
                    self.evaluate_class_spell_save_context(&d, against_spell, elemental_mastery)
                }
                Err(error) => CharacterSnapshot {
                    diagnostics: vec![error],
                    ..Default::default()
                },
            };
        }
        let freedom_context = self.scout_freedom_context(draft);
        let draft = freedom_context.as_ref().unwrap_or(draft);
        let pack_index = self.effect_index();
        let mut diagnostics = Vec::new();
        diagnostics.extend(crate::class_features::validate_class_choices(
            &self.pack, pack_index, draft,
        ));
        let effect_state = apply_effects_with_index(&self.pack, draft, pack_index);
        diagnostics.extend(effect_state.diagnostics.clone());
        if let Err(error) =
            crate::class_features::validate_replacements(&self.pack, pack_index, draft)
        {
            diagnostics.push(error);
        }
        if let Err(error) =
            crate::class_features::validate_sudden_feats(&self.pack, pack_index, draft)
        {
            diagnostics.push(error);
        }
        for class in effective_class_levels(&self.pack, draft) {
            if let Err(error) = crate::class_features::learned_spells(
                &self.pack,
                pack_index,
                draft,
                &class.class_id,
            ) {
                diagnostics.push(error);
            }
        }
        let class_levels = effective_class_levels(&self.pack, draft);
        let mut stats = crate::feature_resolution::encounter_base_stats(draft);
        if let Some(race) = self.race(&draft.race_id) {
            for (stat, adjustment) in &race.ability_adjustments {
                if crate::druid_actions::replaces_physical(draft, stat) {
                    continue;
                }
                *stats.entry(stat.clone()).or_insert(10) += adjustment;
            }
        }
        // Template/class STAT modifiers are resolved through the effect
        // pipeline, then folded into the ability scores before derived values
        // (HP, saves, AC, skills) are computed.
        for (target, value) in &effect_state.external_modifiers {
            if let Some(stats_part) = target.strip_prefix("STAT.") {
                for stat in stats_part.split(',') {
                    let stat = stat.trim().to_ascii_uppercase();
                    if matches!(stat.as_str(), "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA") {
                        *stats.entry(stat).or_insert(10) += value;
                    }
                }
            }
        }
        self.apply_stat_minimums(&mut stats, draft, &effect_state);
        for (key, n) in &mut stats {
            *n = crate::combat::modified_score_for_character(draft, "self", key, *n);
        }
        let size_rank = crate::druid_actions::active_shape(draft).map_or_else(
            || self.size_rank(&draft.race_id),
            |shape| match shape.form.size {
                pcgen_core::druid::ShapeSize::Tiny => 2,
                pcgen_core::druid::ShapeSize::Small => 3,
                pcgen_core::druid::ShapeSize::Medium => 4,
                pcgen_core::druid::ShapeSize::Large => 5,
                pcgen_core::druid::ShapeSize::Huge => 6,
            },
        );
        let size_modifier = size_modifier_from_rank(size_rank);
        let total_level = if draft.is_gestalt() {
            draft.total_level()
        } else {
            class_levels.iter().map(|entry| entry.level).sum()
        };
        let mut stat_mods = self.ability_modifiers(&stats, &mut diagnostics);
        if draft.class_play.necromancy.lich {
            stat_mods.insert("CON".into(), 0);
        }
        let con_mod = stat_mods.get("CON").copied().unwrap_or(0);
        // Alternate Form changes Constitution-based checks and saves, but not
        // the hit points derived from the natural form's Constitution.
        let hp_con_mod = if crate::druid_actions::replaces_physical(draft, "CON") {
            let mut natural = draft.clone();
            natural.class_play.wild_shape = None;
            let original = self.evaluate(&natural);
            if !original.is_available() {
                diagnostics.extend(
                    original
                        .diagnostics
                        .iter()
                        .map(|message| format!("Wild Shape natural-form HP: {message}")),
                );
            }
            let score = original.stats.get("CON").copied().unwrap_or(10);
            if draft.class_play.necromancy.lich {
                0
            } else {
                self.ability_modifiers(
                    &std::collections::BTreeMap::from([("CON".into(), score)]),
                    &mut Vec::new(),
                )
                .get("CON")
                .copied()
                .unwrap_or(0)
            }
        } else {
            con_mod
        };
        let dex_mod = stat_mods.get("DEX").copied().unwrap_or(0);
        let equipment = self.resolve_equipment(draft, &mut diagnostics);
        let (armor_bonus, shield_bonus, max_dex, armor_check_penalty) =
            equipment_totals(&equipment);
        let spirit_form = crate::spirit_form::active(&draft.class_play);
        // Ordinary material armor/shields provide no incorporeal defense.
        // Native Shield is a force effect and retains its independent bonus.
        let armor_bonus = if spirit_form { 0 } else { armor_bonus };
        let shield_bonus = (if spirit_form { 0 } else { shield_bonus })
            .max(if crate::shield::active(&draft.class_play, "self") {
                4
            } else {
                0
            })
            .max(crate::native_powers::force_screen_bonus(
                &draft.class_play,
                "self",
            ));
        let dex_bonus = match if spirit_form { None } else { max_dex } {
            Some(cap) => dex_mod.min(cap),
            None => dex_mod,
        };
        let running_denies_dex =
            crate::confusion_movement::running_denies_dex(&draft.class_play, "self");
        let dex_bonus = if running_denies_dex {
            dex_bonus.min(0)
        } else {
            dex_bonus
        };
        let gestalt = if draft.is_gestalt() {
            let mut frames = draft.advancement.clone();
            for lane in frames.iter_mut().flat_map(|frame| &mut frame.lanes) {
                if lane.hit_points_gained.is_none() {
                    lane.hit_points_gained = Some(self.hit_points_for_entry(
                        draft,
                        &ClassLevelSummary {
                            class_id: lane.class_id.clone(),
                            level: 1,
                            hit_points_by_level: vec![None],
                            experience_gained: 0,
                        },
                        0,
                    ));
                }
            }
            let source = ProgressSource {
                draft,
                pack: &self.pack,
                race_id: &draft.race_id,
                variables: &effect_state.variables,
                total_level,
                diagnostics: Default::default(),
            };
            let plan = plan_gestalt(
                &frames,
                &source,
                stat_mods.get("INT").copied().unwrap_or(0),
                &GestaltPolicy::default(),
            );
            diagnostics.extend(source.diagnostics.into_inner());
            Some(plan)
        } else {
            None
        };
        let divine_tracks = collect_divine_tracks(draft);
        let faith_decisions = evaluate_faith(&divine_tracks, FaithPolicy::default());
        for decision in &faith_decisions {
            for error in &decision.errors {
                diagnostics.push(error.clone());
            }
            for warning in &decision.warnings {
                diagnostics.push(warning.clone());
            }
        }
        let domain_spells = {
            let mut spells = BTreeMap::new();
            for track in &divine_tracks {
                for domain in &track.domains {
                    if let Some(definition) = self.domain(domain) {
                        spells.insert(definition.id.clone(), definition.domain_spells.clone());
                    }
                }
            }
            for entry in &class_levels {
                for domain in self.class_added_domains(&entry.class_id, draft, &effect_state) {
                    if let Some(definition) = self.domain(&domain) {
                        spells.insert(definition.id.clone(), definition.domain_spells.clone());
                    }
                }
            }
            spells
        };
        // P5-8: fold numeric prepared/domain spell bonuses into the same
        // derived values the effect pipeline feeds.  The map is computed here
        // because it depends on deity/domain resolution above.
        let spell_bonuses = self.spell_numeric_bonuses(draft, &domain_spells);
        for bonus in &spell_bonuses {
            if let Some(stat) = bonus.target.to_ascii_uppercase().strip_prefix("STAT.") {
                let stat = stat.trim().to_ascii_uppercase();
                if matches!(stat.as_str(), "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA") {
                    *stats.entry(stat).or_insert(10) += bonus.value;
                }
            }
        }
        let all_spell_typed_bonuses: Vec<crate::effects::TypedBonus> = spell_bonuses
            .iter()
            .map(|bonus| crate::effects::TypedBonus {
                target: bonus.target.clone(),
                value: bonus.value,
                bonus_type: Some("spell".to_string()),
                stack_key: None,
            })
            .collect();
        let uncanny_dodge = draft.level_in_class("Barbarian") >= 2
            || draft.level_in_class("Rogue") >= 4
            || draft.level_in_class("Scout") >= 2
            || effect_state.active_abilities.iter().any(|ability| {
                let ability = ability.to_ascii_lowercase();
                ability.contains("retain_dex") || ability.contains("uncanny_dodge")
            });
        let unable_to_retain_dex = draft
            .class_play
            .actors
            .get("self")
            .is_some_and(|actor| actor.dead || actor.unconscious)
            || draft
                .class_play
                .protections
                .get("self")
                .is_some_and(|protection| protection.helpless)
            || ["immobilized", "helpless", "paralyzed", "bound", "stunned"]
                .iter()
                .any(|condition| crate::combat::condition(&draft.class_play, "self", condition));
        let retain_dex_flat_footed = uncanny_dodge && !unable_to_retain_dex;
        let mut all_typed_bonuses = effect_state.typed_bonuses.clone();
        let dragon_level = draft.level_in_class("Dragon Shaman");
        if dragon_level >= 7 && crate::dragon_aura::compatible_totem(&self.pack, draft) {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "AC".into(),
                value: (1 + (dragon_level - 7) / 5).min(3) as i32,
                bonus_type: Some("NaturalArmor".into()),
                stack_key: Some("stack".into()),
            });
        }
        all_typed_bonuses.extend(crate::dragon_aura::skill_bonuses(&self.pack, draft));
        if crate::dragon_aura::compatible_totem(self.pack(), draft) {
            let dragon_slots = crate::bonus_feats::dragon_shaman_skill_focus_levels(self.pack());
            for (level, skill) in &draft.dragon_skill_focus {
                if dragon_slots.contains(level) && draft.level_in_class("Dragon Shaman") >= *level {
                    all_typed_bonuses.push(crate::effects::TypedBonus {
                        target: format!("SKILL.{skill}"),
                        value: 3,
                        bonus_type: None,
                        stack_key: Some(format!("native_dragon_skill_focus_{skill}")),
                    });
                }
            }
        }
        all_typed_bonuses.extend(crate::spellthief::spellskill_bonuses(draft));
        all_typed_bonuses.extend(crate::native_powers::skill_bonuses(&draft.class_play));
        all_typed_bonuses.extend(crate::native_powers::attack_bonuses(&draft.class_play));
        all_typed_bonuses.extend(crate::samurai::skill_bonuses(draft));
        all_typed_bonuses.extend(crate::warlock_skill_invocations::bonuses(
            draft,
            *stats.get("CHA").unwrap_or(&10),
        ));
        let grace = crate::swashbuckler::grace(draft, &equipment);
        if grace > 0 {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "SAVE.Reflex".into(),
                value: grace,
                bonus_type: Some("Competence".into()),
                stack_key: None,
            });
        }
        if against_spell && !draft.class_play.tactics.spellthief_supernatural_suppressed {
            let bonus = match draft.level_in_class("Spellthief") {
                0..=1 => 0,
                2..=10 => 1,
                11..=19 => 2,
                _ => 3,
            };
            if bonus > 0 {
                for save in ["Fortitude", "Reflex", "Will"] {
                    all_typed_bonuses.push(crate::effects::TypedBonus {
                        target: format!("SAVE.{save}"),
                        value: bonus,
                        bonus_type: Some("Competence".into()),
                        stack_key: None,
                    });
                }
            }
        }
        all_typed_bonuses.extend(all_spell_typed_bonuses.iter().cloned());
        if elemental_mastery
            && draft.level_in_class("Wu Jen") >= 6
            && draft.wu_jen_elemental_mastery.is_some()
        {
            for save in ["Fortitude", "Reflex", "Will"] {
                all_typed_bonuses.push(crate::effects::TypedBonus {
                    target: format!("SAVE.{save}"),
                    value: 2,
                    bonus_type: Some("Competence".into()),
                    stack_key: None,
                });
            }
        }
        let acrobatics = crate::ninja::acrobatics(draft);
        let ki_will = crate::ninja_ki::will_bonus(draft, *stats.get("WIS").unwrap_or(&10));
        if ki_will > 0 {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "SAVE.Will".into(),
                value: ki_will,
                bonus_type: None,
                stack_key: Some("native_ninja_ki_will".into()),
            });
        }
        if acrobatics > 0 {
            for skill in ["Climb", "Jump", "Tumble"] {
                all_typed_bonuses.push(crate::effects::TypedBonus {
                    target: format!("SKILL.{skill}"),
                    value: acrobatics,
                    bonus_type: None,
                    stack_key: Some("native_ninja_acrobatics".into()),
                });
            }
        }
        let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(self.pack());
        for (level, record) in &draft.scout_bonus_feats {
            if scout_slots.contains(level)
                && draft.level_in_class("Scout") >= *level
                && record.feat_name.eq_ignore_ascii_case("Skill Focus")
            {
                if let Some(pcgen_core::tactics::ClassFeatChoice::Skill { name }) = &record.choice {
                    all_typed_bonuses.push(crate::effects::TypedBonus {
                        target: format!("SKILL.{name}"),
                        value: 3,
                        bonus_type: None,
                        stack_key: Some(format!("native_scout_skill_focus_{name}")),
                    });
                }
            }
        }
        let favored_soul_slots = crate::bonus_feats::favored_soul_deity_weapon_levels(self.pack());
        for (level, record) in &draft.class_play.favored_soul_alternative_feats {
            if favored_soul_slots.contains(level)
                && draft.level_in_class("Favored Soul") >= *level
                && record
                    .acquisition
                    .feat_name
                    .eq_ignore_ascii_case("Skill Focus")
            {
                if let Some(pcgen_core::tactics::ClassFeatChoice::Skill { name }) =
                    &record.acquisition.choice
                {
                    all_typed_bonuses.push(crate::effects::TypedBonus {
                        target: format!("SKILL.{name}"),
                        value: 3,
                        bonus_type: None,
                        stack_key: Some(format!("native_favored_soul_skill_focus_{name}")),
                    });
                }
            }
        }
        let battle_fortitude = crate::scout::battle_fortitude(draft, &equipment);
        let skirmish_ac = crate::scout::skirmish_ac(draft, &equipment);
        if skirmish_ac > 0 {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "COMBAT.AC".into(),
                value: skirmish_ac,
                bonus_type: Some("Competence".into()),
                stack_key: None,
            });
        }
        if battle_fortitude > 0 {
            for target in ["SAVE.Fortitude", "INITIATIVE"] {
                all_typed_bonuses.push(crate::effects::TypedBonus {
                    target: target.into(),
                    value: battle_fortitude,
                    bonus_type: Some("Competence".into()),
                    stack_key: None,
                });
            }
        }
        if crate::bard_greatness::active(&draft.class_play, "self") {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "SAVE.Fortitude".into(),
                value: 1,
                bonus_type: Some("Competence".into()),
                stack_key: None,
            });
        }
        // CPsi p.16: Initiative Boost is extraordinary and has no focus cost.
        // "Intelligence bonus" supplies no negative contribution for low INT.
        if draft.level_in_class("Lurk") >= 6 {
            let intellect = stats.get("INT").copied().unwrap_or(10);
            let bonus = (intellect - 10).div_euclid(2).max(0);
            if bonus > 0 {
                all_typed_bonuses.push(crate::effects::TypedBonus {
                    target: "INITIATIVE".into(),
                    value: bonus,
                    bonus_type: None,
                    stack_key: Some("native_lurk_initiative_boost".into()),
                });
            }
        }
        all_typed_bonuses.extend(crate::divine_mind::basic_aura_self_bonuses(
            &self.pack, draft,
        ));
        let divine_grace =
            crate::paladin::divine_grace_bonus(draft, *stats.get("CHA").unwrap_or(&10));
        if divine_grace > 0 {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "SAVE.Fortitude,Reflex,Will".into(),
                value: divine_grace,
                bonus_type: None,
                stack_key: Some("native_divine_grace".into()),
            });
        }
        let monk_ac = unarmored_class_armor_class_bonus(
            draft,
            &equipment,
            *stats.get("WIS").unwrap_or(&10),
            *stats.get("CHA").unwrap_or(&10),
            self.selected_class_pair_feat(draft, "Ascetic Mage"),
        );
        if monk_ac > 0 {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "COMBAT.AC".into(),
                value: monk_ac,
                bonus_type: None,
                stack_key: Some("native_monk_ninja_ac".into()),
            });
        }
        let faces_bonus = crate::druid_actions::thousand_faces_disguise_bonus(draft);
        if faces_bonus > 0 {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "SKILL.Disguise".into(),
                value: faces_bonus,
                bonus_type: None,
                stack_key: Some("druid_thousand_faces".into()),
            });
        }
        if let Some(movement) = crate::druid_actions::shape_movement(draft) {
            for (mode, skill) in [("swim", "Swim"), ("climb", "Climb")] {
                if movement.get(mode).is_some_and(|speed| *speed > 0) {
                    all_typed_bonuses.push(crate::effects::TypedBonus {
                        target: format!("SKILL.{skill}"),
                        value: 8,
                        bonus_type: Some("Racial".into()),
                        stack_key: None,
                    });
                }
            }
        }
        if let Some(anatomy) =
            crate::druid_actions::active_shape(draft).and_then(|shape| shape.form.anatomy.as_ref())
        {
            // Replace the intrinsic natural-armor group; retain separately
            // typed enhancement modifiers to natural armor.
            all_typed_bonuses.retain(|bonus| {
                let kind = bonus
                    .bonus_type
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .replace([' ', '_'], "");
                !matches!(kind.as_str(), "natural" | "naturalarmor")
            });
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "AC".into(),
                value: anatomy.natural_armor as i32,
                bonus_type: Some("NaturalArmor".into()),
                stack_key: None,
            });
        }
        if let Some(rage) = &draft.class_play.encounter.rage {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "SAVE.Will".into(),
                value: rage.will_bonus,
                bonus_type: Some("Morale".into()),
                stack_key: None,
            });
        }
        if let Some(c) = draft.class_play.tactics.fighting.as_ref().filter(|c| {
            crate::knight_defense::lawful(draft) && c.expires > draft.class_play.encounter.seconds
        }) {
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "SAVE.Will".into(),
                value: c.bonus,
                bonus_type: Some("Morale".into()),
                stack_key: None,
            });
        }
        if spirit_form {
            // Remove only AC bonuses: unrelated armor-typed skill/save effects
            // must not disappear. Explicit force armor/shields remain separate.
            all_typed_bonuses.retain(|bonus| {
                if !bonus.target.eq_ignore_ascii_case("AC")
                    && !bonus.target.eq_ignore_ascii_case("COMBAT.AC")
                {
                    return true;
                }
                let kind = bonus
                    .bonus_type
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .replace([' ', '_'], "");
                bonus.value <= 0
                    || kind.contains("force")
                    || !(kind.contains("armor")
                        || kind.contains("natural")
                        || kind.contains("shield"))
            });
            let charisma = (*stats.get("CHA").unwrap_or(&10) - 10).div_euclid(2).max(1);
            all_typed_bonuses.push(crate::effects::TypedBonus {
                target: "AC".into(),
                value: charisma,
                bonus_type: Some("Deflection".into()),
                stack_key: None,
            });
        }
        if running_denies_dex {
            all_typed_bonuses.retain(|bonus| {
                !bonus
                    .bonus_type
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase()
                    .contains("dodge")
            });
        }
        let (mut effect_ac, mut effect_touch, mut effect_flat) =
            ac_bonus_components(&all_typed_bonuses);
        let positive_shields = all_typed_bonuses
            .iter()
            .filter(|bonus| {
                bonus.value > 0
                    && bonus
                        .bonus_type
                        .as_deref()
                        .is_some_and(|kind| kind.eq_ignore_ascii_case("shield"))
            })
            .cloned()
            .collect::<Vec<_>>();
        let (typed_shield, _, _) = ac_bonus_components(&positive_shields);
        let overlap = shield_bonus.max(0).min(typed_shield.max(0));
        effect_ac -= overlap;
        effect_flat -= overlap;
        if crate::native_charge::active(&draft.class_play) {
            effect_ac -= 2;
            effect_touch -= 2;
            effect_flat -= 2;
        }
        if draft.class_play.encounter.rage.is_some() {
            effect_ac -= 2;
            effect_touch -= 2;
            effect_flat -= 2;
        }
        let armor_class = 10 + armor_bonus + shield_bonus + dex_bonus + size_modifier + effect_ac;
        let touch_ac =
            10 + if running_denies_dex {
                dex_mod.min(0)
            } else {
                dex_mod
            } + size_modifier
                + effect_touch;
        let flat_footed_dex = if retain_dex_flat_footed {
            dex_bonus
        } else {
            dex_bonus.min(0)
        };
        let flat_footed_ac =
            10 + armor_bonus + shield_bonus + flat_footed_dex + size_modifier + effect_flat;

        let variant_effects = {
            let mut effects = BTreeMap::new();
            for frame in &draft.advancement {
                for lane in &frame.lanes {
                    for variant in self.variants_for(lane, &lane.class_id) {
                        if !variant.bonus_tags.is_empty() {
                            effects.insert(variant.id.clone(), variant.bonus_tags.clone());
                        }
                    }
                }
            }
            effects
        };
        diagnostics.extend(self.validate(draft));

        // Hit points are resolved per class level so PCGen's per-level
        // minimum of 1 HP is preserved.  Classes with zero HD/zero rolls stay
        // at 0, matching PCGen test/monster class records.
        let has_monster_class = class_levels
            .iter()
            .any(|entry| self.class(&entry.class_id).is_some_and(|c| c.is_monster));
        let racial_hp = if has_monster_class {
            0
        } else if let Some(race) = self.race(&draft.race_id).filter(|r| r.racial_hd > 0) {
            let hd = race.racial_hit_die.unwrap_or(8) as i32;
            race.racial_hd as i32 * ((hd / 2 + 1) + hp_con_mod).max(1)
        } else {
            0
        };
        let hit_points = if let Some(plan) = &gestalt {
            (plan
                .frames
                .iter()
                .map(|frame| frame.hit_points)
                .sum::<i32>()
                + hp_con_mod * total_level as i32
                + racial_hp)
                .max(1)
        } else if class_levels.is_empty() {
            if racial_hp > 0 {
                racial_hp
            } else {
                1
            }
        } else {
            class_levels
                .iter()
                .map(|entry| self.hit_points_for_entry(draft, entry, hp_con_mod))
                .sum::<i32>()
                + racial_hp
        };

        let negative_levels = crate::necromancy::negative_levels(&draft.class_play, "self");
        let hit_points = hit_points - negative_levels * 5;
        let mut saves = if let Some(plan) = &gestalt {
            let mut saves = BTreeMap::new();
            for (kind, key) in [
                (SaveKind::Fortitude, "Fortitude"),
                (SaveKind::Reflex, "Reflex"),
                (SaveKind::Will, "Will"),
            ] {
                let total = plan
                    .frames
                    .iter()
                    .map(|frame| match kind {
                        SaveKind::Fortitude => frame.fortitude_increment,
                        SaveKind::Reflex => frame.reflex_increment,
                        SaveKind::Will => frame.will_increment,
                    })
                    .sum::<i32>()
                    + save_ability_modifier(&stat_mods, kind);
                saves.insert(key.to_string(), total);
            }
            saves
        } else {
            let mut fort = save_ability_modifier(&stat_mods, SaveKind::Fortitude);
            let mut reflex = save_ability_modifier(&stat_mods, SaveKind::Reflex);
            let mut will = save_ability_modifier(&stat_mods, SaveKind::Will);
            if let Some(base) = crate::derived::report(
                crate::bab::derive_base_saves(&self.pack, draft, &effect_state.variables),
                &mut diagnostics,
            ) {
                fort += base.get(&SaveKind::Fortitude).copied().unwrap_or_default();
                reflex += base.get(&SaveKind::Reflex).copied().unwrap_or_default();
                will += base.get(&SaveKind::Will).copied().unwrap_or_default();
            }
            let mut saves = BTreeMap::new();
            saves.insert("Fortitude".to_string(), fort);
            saves.insert("Reflex".to_string(), reflex);
            saves.insert("Will".to_string(), will);
            saves
        };
        for (save, total) in stacked_components(&all_typed_bonuses, save_bonus_components) {
            *saves.entry(save).or_insert(0) += total;
        }

        let base_attack_bonus = crate::derived::report(
            crate::bab::compute_bab(
                &self.pack,
                draft,
                &effect_state.variables,
                &effect_state.external_modifiers,
            ),
            &mut diagnostics,
        )
        .unwrap_or_default();

        // Recompute ability modifiers for skill math using post-spell stats:
        // `stat_mods` was computed before spell STAT bonuses were folded.
        let skill_stat_mods = self.ability_modifiers(&stats, &mut diagnostics);
        let mut skills = self.skills(
            draft,
            &skill_stat_mods,
            armor_check_penalty,
            &mut diagnostics,
        );
        for (skill, total) in stacked_components(&all_typed_bonuses, skill_bonus_components) {
            // Apply typed skill bonuses.  Skills already tracked by the draft
            // are updated in place; untrained-but-usable skills that only
            // receive a typed bonus are materialized with their 0-rank base
            // (ability modifier + armor check), unless they are trained-only.
            if let Some(entry) = skills
                .iter_mut()
                .find(|(name, _)| name.eq_ignore_ascii_case(&skill))
            {
                *entry.1 += total;
                continue;
            }
            if let Some(base) =
                self.untrained_skill_base(&skill, &skill_stat_mods, armor_check_penalty)
            {
                skills.insert(skill.clone(), base + total);
            }
        }
        // Nature Sense is a native class rule; its legacy grant carries only
        // descriptive text. Keep ranks unchanged and preserve trained-only
        // skill availability when materializing zero-rank bonuses.
        if effect_state
            .active_abilities
            .iter()
            .any(|id| id == "druid_~_nature_sense")
        {
            for name in ["Knowledge (Nature)", "Survival"] {
                if let Some((_, value)) = skills
                    .iter_mut()
                    .find(|(key, _)| key.eq_ignore_ascii_case(name))
                {
                    *value += 2;
                } else if let Some(base) =
                    self.untrained_skill_base(name, &skill_stat_mods, armor_check_penalty)
                {
                    skills.insert(name.into(), base + 2);
                }
            }
        }
        let condition_penalty = if crate::combat::condition(&draft.class_play, "self", "sickened") {
            2
        } else {
            0
        } + if ["shaken", "frightened", "panicked"]
            .iter()
            .any(|name| crate::combat::condition(&draft.class_play, "self", name))
        {
            2
        } else {
            0
        };
        for n in saves.values_mut() {
            *n -= negative_levels
                + condition_penalty
                + crate::spellthief::cursed_blow_penalty(&draft.class_play, "self")
                + crate::hexblade::curse_penalty(&draft.class_play, "self");
        }
        for n in skills.values_mut() {
            *n -= negative_levels
                + condition_penalty
                + crate::spellthief::cursed_blow_penalty(&draft.class_play, "self")
                + crate::hexblade::curse_penalty(&draft.class_play, "self")
                + crate::painful_strike::penalty(&draft.class_play, "self");
        }
        if crate::combat::condition(&draft.class_play, "self", "dazzled") {
            for (name, total) in skills.iter_mut() {
                let definition = self.pack.skills.values().find(|skill| {
                    skill.name.eq_ignore_ascii_case(name) || skill.id.eq_ignore_ascii_case(name)
                });
                if ["Spot", "Search"]
                    .iter()
                    .any(|skill| name.eq_ignore_ascii_case(skill))
                    || definition.is_some_and(|skill| {
                        ["Spot", "Search"]
                            .iter()
                            .any(|name| skill.name.eq_ignore_ascii_case(name))
                    })
                {
                    *total -= 1;
                }
            }
        }
        if crate::combat::blinded(&draft.class_play, "self") {
            for (name, total) in skills.iter_mut() {
                let definition = self.pack.skills.values().find(|skill| {
                    skill.name.eq_ignore_ascii_case(name) || skill.id.eq_ignore_ascii_case(name)
                });
                if name.eq_ignore_ascii_case("Search")
                    || definition.is_some_and(|skill| {
                        skill.name.eq_ignore_ascii_case("Search")
                            || skill.key_stat.as_deref().is_some_and(|stat| {
                                stat.eq_ignore_ascii_case("STR") || stat.eq_ignore_ascii_case("DEX")
                            })
                    })
                {
                    *total -= 4;
                }
            }
        }
        let mut attack_bonuses = stacked_components(&all_typed_bonuses, attack_bonus_targets);
        let competing_insight = all_typed_bonuses
            .iter()
            .filter(|bonus| {
                let kind = bonus
                    .bonus_type
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                bonus.value > 0
                    && kind
                        .trim_end_matches(".replace")
                        .trim_end_matches(".stack")
                        .trim()
                        == "insight"
                    && matches!(
                        BonusPolicy::of(bonus.stack_key.as_deref(), &kind),
                        BonusPolicy::Standard | BonusPolicy::Replace
                    )
            })
            .cloned()
            .collect::<Vec<_>>();
        let mut insight_bonuses = stacked_components(&competing_insight, attack_bonus_targets);
        insight_bonuses.extend(
            stacked_components(&competing_insight, save_bonus_components)
                .into_iter()
                .map(|(key, value)| (format!("SAVE.{key}"), value)),
        );
        insight_bonuses.extend(
            stacked_components(&competing_insight, skill_bonus_components)
                .into_iter()
                .map(|(key, value)| (format!("SKILL.{key}"), value)),
        );
        insight_bonuses.extend(stacked_components(&competing_insight, |bonus| {
            if ["INIT", "INITIATIVE", "COMBAT.INITIATIVE"]
                .contains(&bonus.target.to_ascii_uppercase().as_str())
            {
                vec!["INITIATIVE".into()]
            } else {
                vec![]
            }
        }));
        if let Some(c) = draft.class_play.tactics.fighting.as_ref().filter(|c| {
            crate::knight_defense::lawful(draft) && c.expires > draft.class_play.encounter.seconds
        }) {
            attack_bonuses.insert(format!("TARGET.{}.TOHIT.MORALE", c.target), c.bonus);
            attack_bonuses.insert(format!("TARGET.{}.DAMAGE.MORALE", c.target), c.bonus);
        }
        if negative_levels > 0 {
            *attack_bonuses.entry("ALL".into()).or_default() -= negative_levels;
        }
        let (mut caster_levels, spell_dcs, mut spell_slots, known_limits, prepared_spells) =
            self.spellcasting(draft, &class_levels, &stat_mods, &mut diagnostics);
        for loss in draft
            .class_play
            .necromancy
            .negative_levels
            .iter()
            .filter(|n| n.target == "self")
        {
            if let Some(key) = &loss.lost_slot {
                if let Some(cap) = spell_slots.get_mut(key) {
                    *cap = cap.saturating_sub(1);
                }
            }
        }
        for loss in draft
            .class_play
            .necromancy
            .timed_negative_levels
            .iter()
            .filter(|loss| {
                loss.target == "self"
                    && loss.slot_loss_after_refresh
                    && loss.expires > draft.class_play.encounter.seconds
            })
        {
            if let Some(key) = &loss.lost_slot {
                if let Some(capacity) = spell_slots.get_mut(key) {
                    *capacity = capacity.saturating_sub(1);
                }
            }
        }
        for n in caster_levels.values_mut() {
            *n = (*n - negative_levels).max(0);
        }
        let (power_points, mut manifester_levels, powers_known) =
            self.psionics(draft, &class_levels, &stat_mods);
        for level in manifester_levels.values_mut() {
            *level = (*level - negative_levels).max(0);
        }
        let mut powers_unavailable = BTreeMap::new();
        if let Some(known) = powers_known.get("Lurk") {
            let blocked = known
                .iter()
                .filter(|power| crate::psionic_drain::blocked(&draft.class_play, "self", power))
                .cloned()
                .collect::<Vec<_>>();
            if !blocked.is_empty() {
                powers_unavailable.insert("Lurk".into(), blocked);
            }
        }
        if let Some(known) = powers_known.get("Ardent") {
            let blocked = known
                .iter()
                .filter(|name| {
                    draft.ardent_powers.values().any(|record| {
                        &record.power_name == *name
                            && crate::psionic_drain::blocked(
                                &draft.class_play,
                                "self",
                                &record.power,
                            )
                    })
                })
                .cloned()
                .collect::<Vec<_>>();
            if !blocked.is_empty() {
                powers_unavailable.insert("Ardent".into(), blocked);
            }
        }
        if let Some(known) = powers_known.get("Divine Mind") {
            let blocked = known
                .iter()
                .filter(|name| {
                    draft.divine_mind_powers.values().any(|record| {
                        self.find_psionic_power(&record.power)
                            .is_some_and(|(_, pname)| &pname == *name)
                            && crate::psionic_drain::blocked(
                                &draft.class_play,
                                "self",
                                &record.power,
                            )
                    })
                })
                .cloned()
                .collect::<Vec<_>>();
            if !blocked.is_empty() {
                powers_unavailable.insert("Divine Mind".into(), blocked);
            }
        }
        let skill_points = if let Some(plan) = &gestalt {
            plan.frames
                .iter()
                .map(|frame| frame.skill_points as i32)
                .sum()
        } else {
            self.total_skill_points(draft, &class_levels, &stat_mods)
        };
        let feat_slots = self.feat_slots(total_level, &class_levels);
        let class_interactions = class_levels
            .iter()
            .filter_map(|entry| {
                let progression = self.progression(&entry.class_id)?;
                if progression.excluded_class.is_none() && progression.exchange_level.is_none() {
                    return None;
                }
                Some(crate::snapshot::ClassInteraction {
                    class_id: entry.class_id.clone(),
                    excluded_class: progression.excluded_class.clone(),
                    exchange_level: progression.exchange_level.clone(),
                })
            })
            .collect();
        let prohibited_costs: BTreeMap<String, i32> = pack_index.prohibited_costs.clone();
        let ability_lists: BTreeMap<String, Vec<String>> = pack_index.ability_lists.clone();
        let ability_pools = crate::pools::ability_pools(
            &self.pack,
            pack_index,
            &effect_state,
            draft,
            feat_slots,
            &mut diagnostics,
        );
        let ability_pool_usage =
            crate::pools::ability_pool_usage(&self.pack, draft, &ability_pools);
        for (category_id, usage) in &ability_pool_usage {
            if usage.spent > usage.pool {
                diagnostics.push(format!(
                    "ability pool `{}` overspent: spent {} of {}",
                    category_id, usage.spent, usage.pool
                ));
            }
            for (ability, count) in &usage.selection_counts {
                if *count > 1 {
                    let multi = self
                        .pack
                        .abilities
                        .get(&normalized_name(ability))
                        .and_then(|definition| definition.multi)
                        .unwrap_or(false);
                    let native_repeatable = category_id == "rogue_special_ability"
                        && matches!(
                            normalized_name(ability).as_str(),
                            "rogue_special_ability_~_skill_mastery" | "skill_mastery"
                        );
                    if !multi && !native_repeatable {
                        diagnostics.push(format!(
                            "ability `{ability}` selected {count} times without MULT"
                        ));
                    }
                }
            }
        }
        let repeatable_abilities: Vec<String> = pack_index.repeatable_abilities.clone();
        let mut languages: Vec<String> = effect_state.languages.iter().cloned().collect();
        languages.sort();
        languages.dedup();
        let class_choices: BTreeMap<String, String> = pack_index.class_choices.clone();
        let CreatureTraitAccumulator {
            vision,
            damage_reduction,
            spell_resistance,
            natural_attacks,
            reach_feet,
            reach_mult,
            unarmed_damage,
            unarmed_mult,
            attack_cycle,
            move_clone,
        } = self.creature_traits(draft, &effect_state, &mut diagnostics);
        let mut movement = resolve_movement(
            &practiced_movement(draft, &effect_state, &equipment),
            &move_clone,
        );
        if crate::divine_mind::focused_mantle_element(draft)
            == Some(pcgen_core::magic::MantleElement::Water)
        {
            if let Some(land) = movement.get("walk").copied() {
                let swim = movement.entry("swim".into()).or_default();
                *swim = (*swim).max(land);
            }
        }
        let freedom_speed = crate::divine_mind::freedom_mantle_speed(draft);
        if freedom_speed > 0 {
            if let Some(speed) = movement.get_mut("walk") {
                *speed = speed.saturating_add(freedom_speed);
            }
        }
        // Hinder changes land speed only. Keep the original map while deriving
        // other modes, including movement clones and Fell Flight, then replace
        // walk with its separately encumbered reduced value.
        let mut hindered_walk = movement
            .get("walk")
            .copied()
            .filter(|_| crate::ambush_hinder::active(&draft.class_play, "self"))
            .map(|speed| crate::ambush_hinder::land_speed(&draft.class_play, "self", speed));
        if let (Some(speed), Some(context)) = (hindered_walk, &draft.class_play.land_movement) {
            match crate::knight_defense::land_movement(
                draft,
                &equipment,
                speed,
                context,
                effect_state
                    .active_abilities
                    .iter()
                    .any(|key| key.eq_ignore_ascii_case("run")),
            ) {
                Ok(result) => hindered_walk = Some(result.speed),
                Err(error) => diagnostics.push(format!("Hinder land movement: {error}")),
            }
        }
        if let Some(context) = &draft.class_play.land_movement {
            let normal = movement.get("walk").copied().unwrap_or(0);
            match crate::knight_defense::land_movement(
                draft,
                &equipment,
                normal,
                context,
                effect_state
                    .active_abilities
                    .iter()
                    .any(|key| key.eq_ignore_ascii_case("run")),
            ) {
                Ok(result) => {
                    if movement.contains_key("walk") {
                        movement.insert("walk".into(), result.speed);
                    }
                }
                Err(error) => diagnostics.push(format!("Land movement: {error}")),
            }
        }
        let mut master_variables = effect_state.variables.clone();
        if draft.level_in_class("Dragon Shaman") >= 19
            && crate::dragon_aura::compatible_totem(&self.pack, draft)
            && draft.class_play.land_movement.is_some()
        {
            match crate::class_features::resolve_feature_values(&self.pack, draft, &stats)
                .and_then(|features| crate::dragon_vitality::flight_from_features(draft, &features))
            {
                Ok(flight) if flight.speed_feet > 0 => {
                    let speed = movement.entry("fly".into()).or_insert(0);
                    *speed = (*speed).max(flight.speed_feet);
                }
                Ok(_) => {}
                Err(error) => diagnostics.push(format!("Draconic Wings movement: {error}")),
            }
        }
        if draft.class_play.land_movement.is_some()
            || draft.class_play.favored_soul_wing_choice.is_some()
        {
            match crate::favored_soul::flight(draft) {
                Ok(Some(flight)) if flight.speed_feet > 0 => {
                    let speed = movement.entry("fly".into()).or_insert(0);
                    *speed = (*speed).max(flight.speed_feet);
                }
                Ok(_) => {}
                Err(error) => diagnostics.push(error),
            }
        }
        if crate::warlock_skill_invocations::active(draft, "Fell Flight") {
            if let Some(speed) = movement.get("walk").copied() {
                let flight = movement.entry("fly".into()).or_insert(0);
                *flight = (*flight).max(speed);
            }
        }
        if crate::warlock_skill_invocations::active(draft, "Spiderwalk") {
            let climb = movement.entry("climb".into()).or_insert(0);
            *climb = (*climb).max(20);
        }
        if crate::dragon_adaptation::active(
            draft,
            pcgen_core::dragon_aura::DraconicAdaptation::SpiderClimb,
        ) {
            let climb = movement.entry("climb".into()).or_insert(0);
            *climb = (*climb).max(20);
        }
        if let Some(speed) = hindered_walk {
            movement.insert("walk".into(), speed);
        }
        if crate::divine_mind::fatigue_severity(draft, "self") == 2 {
            for speed in movement.values_mut() {
                *speed /= 2;
            }
        }
        if crate::combat::blinded(&draft.class_play, "self") {
            for speed in movement.values_mut() {
                *speed /= 2;
            }
        }
        if !effect_state.unresolved_derived.contains("BAB") {
            master_variables.insert("BAB".into(), base_attack_bonus);
        }
        let companions = self.companions(draft, &master_variables, &mut diagnostics);
        let mut spell_effects = Vec::new();
        for (domain, spells) in &domain_spells {
            for spell in spells {
                spell_effects.push(format!(
                    "domain:{}:level {}:{}",
                    domain, spell.level, spell.name
                ));
            }
        }
        for (spell, count) in &prepared_spells {
            spell_effects.push(format!("prepared:{}:x{}", spell, count));
        }
        spell_effects.sort();
        spell_effects.dedup();
        let applied_spell_effects: BTreeMap<String, Vec<crate::snapshot::SpellEffectApplication>> =
            spell_bonuses
                .iter()
                .fold(BTreeMap::new(), |mut acc, bonus| {
                    acc.entry(format!("{}:{}", bonus.target, bonus.spell))
                        .or_default()
                        .push(bonus.clone());
                    acc
                });

        let explanations = BTreeMap::from([
            (
                "base_attack_bonus".to_string(),
                vec![pcgen_core::Contribution::included(
                    "class progression",
                    base_attack_bonus,
                    "class BAB progression + external BASEAB modifiers",
                )],
            ),
            (
                "armor_class".to_string(),
                vec![
                    pcgen_core::Contribution::included("base", 10, "base armor class"),
                    pcgen_core::Contribution::included("armor", armor_bonus, "worn armor"),
                    pcgen_core::Contribution::included("shield", shield_bonus, "worn shield"),
                    pcgen_core::Contribution::included("DEX", dex_bonus, "dexterity modifier"),
                    pcgen_core::Contribution::included("size", size_modifier, "size modifier"),
                ],
            ),
        ]);

        let explicit_prepared_count = draft
            .spells
            .iter()
            .filter(|spell| spell.times_memorized > 0 && is_prepared_book(&spell.book))
            .map(|spell| spell.times_memorized)
            .sum();
        let strength_mod = stat_mods.get("STR").copied().unwrap_or(0);
        let melee_attack = base_attack_bonus + strength_mod + size_modifier;
        let ranged_attack = base_attack_bonus + dex_mod + size_modifier;
        let grapple_attack = base_attack_bonus
            + strength_mod
            + grapple_size_modifier_from_rank(size_rank)
            + crate::divine_mind::basic_aura_bonus(
                draft,
                "self",
                pcgen_core::magic::DivineMindAura::PhysicalPower,
            );
        let caster_level_bonus = self.domain_caster_level_bonus(draft);
        let turning = self.turning(draft, &effect_state.variables, &stat_mods);
        let uncanny_dodge =
            self.uncanny_dodge(&effect_state.active_abilities, &effect_state.variables);
        let mut prohibited_spells = self.prohibited_spells(draft, &effect_state);
        match crate::magic::native_prohibited_schools(&self.pack, draft) {
            Ok(schools) => {
                for school in schools {
                    if prohibited_spells.iter().any(|p|matches!(&p.target,pcgen_core::ProhibitionTarget::School(s) if s.eq_ignore_ascii_case(&school))) { diagnostics.push(format!("Focused Studies must add a new prohibited school: {school}")); }
                else { prohibited_spells.push(pcgen_core::ProhibitedSpell{target:pcgen_core::ProhibitionTarget::School(school),condition:None}); }
                }
            }
            Err(error) => diagnostics.push(error),
        }
        let mut spell_access = BTreeMap::new();
        for track in caster_levels
            .keys()
            .filter(|id| self.class_magic(id).is_some())
        {
            if track.eq_ignore_ascii_case("Cleric") && !crate::cleric_faith::active(draft) {
                continue;
            }
            match self.spell_catalog(draft, track) {
                Ok(catalog) => {
                    spell_access.insert(track.clone(), catalog);
                }
                Err(error) => diagnostics.push(format!("{track} spell access: {error}")),
            }
        }
        let mut rule_gaps: BTreeMap<String, String> = pack_index
            .pending_rule_entities
            .iter()
            .filter_map(|&idx| {
                let entity = &self.pack.entities[idx];
                let pending = entity.facts.get("NativeRulePending")?;
                let selected = match entity.category {
                    pcgen_core::EntityCategory::Class => class_levels
                        .iter()
                        .any(|level| level.class_id.eq_ignore_ascii_case(&entity.name)),
                    pcgen_core::EntityCategory::Feat | pcgen_core::EntityCategory::Ability => {
                        draft.abilities.iter().any(|(_, key)| {
                            key.eq_ignore_ascii_case(&entity.name)
                                || key.eq_ignore_ascii_case(&entity.id.key)
                        })
                    }
                    _ => false,
                };
                selected.then(|| (entity.id.as_string(), pending.clone()))
            })
            .collect();
        if draft.level_in_class("Swashbuckler") >= 2 && draft.class_play.land_movement.is_none() {
            rule_gaps.insert("Swashbuckler equipment eligibility".into(),"Record current armor/load movement facts before native Grace and other equipment-dependent Swashbuckler features apply".into());
        }
        if draft.level_in_class("Dragon Shaman") > 0
            && !crate::dragon_aura::compatible_totem(&self.pack, draft)
        {
            rule_gaps.insert("Dragon Shaman class standing".into(),"Current totem/alignment does not permit Dragon Shaman powers. Class chassis and independent sources remain; use the week-long mentor ritual to change an established totem. Historical loss/restoration and unrecognized compatibility sources remain partial.".into());
        }
        let mut snapshot = CharacterSnapshot {
            creature_type: effect_state.race_creature_type.clone(),
            body_immunities: {
                let mut immunities = if effect_state.race_creature_type.as_deref() == Some("undead")
                {
                    pcgen_core::class_play::TargetBody::Undead
                        .immunities()
                        .to_vec()
                } else {
                    vec![]
                };
                for kind in [
                    pcgen_core::class_play::BodyImmunity::Sleep,
                    pcgen_core::class_play::BodyImmunity::Paralysis,
                ] {
                    if crate::dragon_aura::body_immune(&self.pack, draft, "self", kind)
                        && !immunities.contains(&kind)
                    {
                        immunities.push(kind);
                    }
                }
                immunities
            },
            rule_gaps,
            spell_access,
            draft_id: draft.id.clone(),
            name: draft.name.clone(),
            race_id: draft.race_id.clone(),
            total_level,
            size_rank,
            stats,
            hit_points,
            skill_points,
            feat_slots,
            base_attack_bonus,
            melee_attack,
            ranged_attack,
            grapple_attack,
            class_interactions,
            prohibited_costs,
            ability_lists,
            ability_pools,
            ability_pool_usage,
            repeatable_abilities,
            languages,
            class_choices,
            deity_domains: draft.deity_domains.clone(),
            initiative: dex_mod
                + stacked_components(&all_typed_bonuses, |bonus| {
                    if ["INIT", "INITIATIVE", "COMBAT.INITIATIVE"]
                        .contains(&bonus.target.to_ascii_uppercase().as_str())
                    {
                        vec!["initiative".into()]
                    } else {
                        vec![]
                    }
                })
                .get("initiative")
                .copied()
                .unwrap_or(0)
                - negative_levels
                - condition_penalty
                - crate::painful_strike::penalty(&draft.class_play, "self")
                - if crate::combat::condition(&draft.class_play, "self", "deafened")
                    || crate::combat::condition(&draft.class_play, "self", "deaf")
                {
                    4
                } else {
                    0
                },
            armor_class,
            armor_bonus,
            shield_bonus,
            touch_ac,
            flat_footed_ac,
            saves,
            skills,
            attack_bonuses,
            insight_bonuses,
            caster_levels,
            caster_level_bonus,
            explicit_prepared_count,
            spell_dcs,
            spell_slots,
            known_limits,
            prepared_spells,
            spell_power_types: effect_state.spell_powers.clone(),
            max_spell_level: effect_state.max_spell_level.clone(),
            has_spellbook: effect_state.has_spellbook,
            prohibited_spells: prohibited_spells.clone(),
            power_points,
            manifester_levels,
            powers_known,
            powers_unavailable,
            vision,
            damage_reduction,
            spell_resistance,
            // Rendered here: the sheet shows an attack routine, not PCGen's
            // `Name,Weapon.Natural...,*1,1d6` encoding.
            natural_attacks: natural_attacks
                .iter()
                .map(pcgen_core::NaturalAttack::render)
                .collect(),
            reach_feet,
            reach_mult,
            unarmed_damage,
            unarmed_mult,
            attack_cycle,
            movement,
            equipment,
            companions,
            gestalt,
            faith_decisions,
            domain_spells,
            spell_effects,
            applied_spell_effects,
            variant_effects,
            explanations,
            diagnostics,
            variables: effect_state.variables,
            external_modifiers: effect_state.external_modifiers,
            active_abilities: effect_state.active_abilities.into_iter().collect(),
            choices: effect_state.choices,
            choice_bindings: effect_state.choice_bindings,
            active_states: {
                let mut states = draft.active_states.clone();
                if draft.class_play.encounter.rage.is_some() {
                    states.push("Raging".into());
                }
                if crate::divine_mind::fatigue_severity(draft, "self") == 2 {
                    states.push("Exhausted".into());
                }
                if crate::divine_mind::fatigue_severity(draft, "self") == 1 {
                    states.push("Fatigued".into());
                }
                states.sort();
                states.dedup();
                states
            },
            unresolved_choices: effect_state.unresolved_choices,
            applied_effects: effect_state.applied_effects,
            provenance: pcgen_core::BuildProvenance::new(
                self.pack.header.rules_fingerprint.clone(),
                self.pack.header.data_ref.clone(),
                self.pack.header.game_mode.clone(),
            ),
            turning,
            uncanny_dodge,
        };
        let external_modifiers = snapshot.external_modifiers.clone();
        apply_external_modifiers(&mut snapshot, &external_modifiers);
        snapshot
    }

    fn creature_traits(
        &self,
        draft: &CharacterDraft,
        effect_state: &crate::effects::EffectState,
        diagnostics: &mut Vec<String>,
    ) -> CreatureTraitAccumulator {
        let mut merged = CreatureTraitAccumulator::default();
        let class_levels = effective_class_levels(&self.pack, draft);

        let pack_index = self.effect_index();
        for &idx in &pack_index.trait_bearing_entities {
            let entity = &self.pack.entities[idx];
            if !entity_is_active_for_traits(self.pack(), entity, draft, effect_state, &class_levels)
            {
                continue;
            }
            merge_creature_traits(
                &entity.traits,
                &mut merged,
                draft,
                effect_state,
                &entity.id.key,
                diagnostics,
            );
        }
        for traits in self.equipmod_traits(draft) {
            merge_creature_traits(
                &traits,
                &mut merged,
                draft,
                effect_state,
                "equipment modifier",
                diagnostics,
            );
        }

        if draft.class_play.necromancy.lich {
            merged.vision.push("Darkvision (60 feet)".into());
        }
        merged.vision.sort();
        if draft.level_in_class("Ninja") >= 16 && !draft.class_play.tactics.ninja_ki_suppressed {
            merged
                .vision
                .push("Ghost Sight (invisible and ethereal creatures)".into());
        }
        if draft.level_in_class("Scout") >= 10 {
            merged.vision.push("Blindsense (30 feet)".into());
        }
        if draft.level_in_class("Scout") >= 20 {
            merged.vision.push("Blindsight (30 feet)".into());
        }
        merged
            .vision
            .extend(crate::warlock_skill_invocations::vision_modes(draft));
        if let Err(error) =
            crate::mantle_senses::apply_light_darkness_vision(draft, &mut merged.vision)
        {
            diagnostics.push(error);
        }
        merged.vision.sort();
        merged.vision.dedup();
        // Compatibility sheet projection of independently typed class rules.
        // Runtime physical mitigation consumes the native rules directly.
        for rule in crate::combat::native_class_reductions(draft) {
            let bypass = if rule.bypass.is_empty() {
                "-"
            } else if rule.bypass == vec![vec![pcgen_core::combat::WeaponTrait::ColdIron]] {
                "Cold Iron"
            } else {
                "Magic"
            };
            merged
                .damage_reduction
                .push(format!("{}/{bypass}", rule.amount));
        }
        match crate::favored_soul::damage_reduction(draft) {
            Ok(Some(rule)) => {
                let bypass = if rule.bypass == vec![vec![pcgen_core::combat::WeaponTrait::Silver]] {
                    "Silver"
                } else {
                    "Cold Iron"
                };
                merged
                    .damage_reduction
                    .push(format!("{}/{bypass}", rule.amount));
            }
            Ok(None) => {}
            Err(error) => diagnostics.push(error),
        }
        // Same-type reductions do not stack: keep the highest per bypass type.
        merged.damage_reduction = pcgen_core::collapse_damage_reduction(&merged.damage_reduction);
        merged.natural_attacks.sort();
        merged.natural_attacks.dedup();
        merged.unarmed_damage.sort();
        merged.unarmed_damage.dedup();
        merged.attack_cycle.sort();
        merged.attack_cycle.dedup();
        merged.move_clone.sort();
        merged.move_clone.dedup();
        merged
    }

    /// Creature traits contributed by equipment modifiers (`EQMOD`)
    /// referenced by the character's equipped items.
    fn equipmod_traits(&self, draft: &CharacterDraft) -> Vec<pcgen_core::CreatureTraits> {
        let mut traits = Vec::new();
        for item in &draft.equipment {
            if crate::druid_actions::equipment_is_melded(draft, item) {
                continue;
            }
            let key = item.trim().to_ascii_lowercase();
            let item_mods = self
                .pack
                .equipment
                .get(item.trim())
                .or_else(|| {
                    self.pack
                        .equipment
                        .iter()
                        .find(|(k, def)| {
                            k.eq_ignore_ascii_case(item.trim())
                                || def.name.eq_ignore_ascii_case(item.trim())
                        })
                        .map(|(_, def)| def)
                })
                .map(|def| def.equipment_mods.as_slice())
                .unwrap_or(&[]);
            let draft_mods = draft
                .equipment_modifiers
                .get(&key)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            for modifier in item_mods.iter().chain(draft_mods.iter()) {
                if let Some(definition) = self.equipment_modifier(modifier) {
                    if definition.traits != pcgen_core::CreatureTraits::default() {
                        traits.push(definition.traits.clone());
                    }
                }
            }
        }
        traits
    }

    fn equipment_modifier(&self, key: &str) -> Option<&pcgen_core::EquipmentModifierDefinition> {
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

    /// Validate structural references and Gestalt policy constraints.
    pub fn validate(&self, draft: &CharacterDraft) -> Vec<String> {
        let mut diagnostics = Vec::new();
        if let Some(race) = self.race(&draft.race_id) {
            if draft.character_type.eq_ignore_ascii_case("PC") {
                match race.playability {
                    pcgen_core::RacePlayability::NonPlayable => {
                        diagnostics.push(format!(
                            "race `{}` is non-playable (`LA: —`) for PC characters",
                            race.name
                        ));
                    }
                    pcgen_core::RacePlayability::CohortOnly => {
                        diagnostics.push(format!("race `{}` is cohort-only", race.name));
                    }
                    pcgen_core::RacePlayability::Playable => {}
                }
            }
        }
        for entry in effective_class_levels(&self.pack, draft) {
            if self.class(&entry.class_id).is_none() {
                diagnostics.push(format!("unknown class `{}`", entry.class_id));
            }
        }
        if draft.is_gestalt() {
            let state = self.apply_effects(draft);
            diagnostics.extend(state.diagnostics.clone());
            let source = ProgressSource {
                draft,
                pack: &self.pack,
                race_id: &draft.race_id,
                variables: &state.variables,
                total_level: draft.total_level(),
                diagnostics: Default::default(),
            };
            let plan = plan_gestalt(
                &draft.advancement,
                &source,
                self.ability_modifiers(&draft.stats, &mut diagnostics)
                    .get("INT")
                    .copied()
                    .unwrap_or(0),
                &GestaltPolicy::default(),
            );
            diagnostics.extend(source.diagnostics.into_inner());
            for diagnostic in &plan.diagnostics {
                if diagnostic.code.starts_with("gestalt.prestige_")
                    || diagnostic.code == "gestalt.dual_progression"
                {
                    diagnostics.push(diagnostic.message.clone());
                }
            }
        }
        diagnostics.extend(self.faith_checks(draft));
        diagnostics.extend(self.variant_checks(draft));
        diagnostics
    }

    /// Diagnose variant selections that cannot be applied as written.
    ///
    /// Two lanes can legitimately pick different archetypes, but two variants
    /// that replace the *same* feature on the same class leave the result
    /// undefined (whichever is applied last wins), so it is reported instead of
    /// silently resolved.
    fn variant_checks(&self, draft: &CharacterDraft) -> Vec<String> {
        let mut diagnostics = Vec::new();
        for frame in &draft.advancement {
            for lane in &frame.lanes {
                let variants = self.variants_for(lane, &lane.class_id);
                if variants.len() < 2 {
                    continue;
                }
                for (index, left) in variants.iter().enumerate() {
                    for right in variants.iter().skip(index + 1) {
                        let left_targets = left.replace_targets();
                        let overlap: Vec<&str> = left_targets
                            .iter()
                            .filter(|target| {
                                right.replace_targets().iter().any(|other| other == *target)
                            })
                            .map(|target| match target {
                                pcgen_core::ReplaceTarget::TypeTag(tag) => tag.as_str(),
                                pcgen_core::ReplaceTarget::Name(name) => name.as_str(),
                            })
                            .collect();
                        if !overlap.is_empty() {
                            diagnostics.push(format!(
                                "variants `{}` and `{}` both replace `{}` on class `{}`; \
                                 the result is undefined",
                                left.name,
                                right.name,
                                overlap.join("`, `"),
                                lane.class_id
                            ));
                        }
                    }
                }
            }
        }
        diagnostics
    }

    fn faith_checks(&self, draft: &CharacterDraft) -> Vec<String> {
        let mut diagnostics = self.divine_mind_patron_diagnostics(draft);
        diagnostics.extend(crate::favored_soul::faith_errors(&self.pack, draft));
        for track in &collect_divine_tracks(draft) {
            if let Some(deity) = &track.deity {
                if !draft.deity_domains.is_empty() {
                    for domain in &track.domains {
                        if !draft
                            .deity_domains
                            .iter()
                            .any(|known| known.eq_ignore_ascii_case(domain))
                        {
                            diagnostics.push(format!(
                                "domain `{domain}` is not granted by deity `{deity}`"
                            ));
                        }
                    }
                }
                if deity.eq_ignore_ascii_case("none") {
                    // PCGen / divine-philosophy sentinel: no patron deity.
                } else {
                    match self.deity(deity) {
                        Some(definition) => {
                            if definition.valid_for_deity == Some(false) {
                                diagnostics.push(format!(
                                    "deity `{deity}` is not valid for deity selection"
                                ));
                            }
                            if definition.valid_for_follower == Some(false) {
                                diagnostics
                                    .push(format!("deity `{deity}` is not valid for followers"));
                            }
                            let catalog: Vec<String> = if draft.deity_domains.is_empty() {
                                definition.domains.clone()
                            } else {
                                draft.deity_domains.clone()
                            };
                            for domain in &track.domains {
                                if !catalog.is_empty()
                                    && !catalog.iter().any(|known| {
                                        known.eq_ignore_ascii_case(domain)
                                            || known.eq_ignore_ascii_case("ANY")
                                    })
                                {
                                    diagnostics.push(format!(
                                        "domain `{domain}` is not granted by deity `{deity}`"
                                    ));
                                }
                            }
                            if let Some(alignment) = &definition.alignment {
                                if !track.class_id.eq_ignore_ascii_case("Favored Soul")
                                    && !alignment.eq_ignore_ascii_case(&draft.alignment)
                                {
                                    diagnostics.push(format!(
                                        "deity `{deity}` alignment `{alignment}` does not match character alignment `{}`",
                                        draft.alignment
                                    ));
                                }
                            }
                            if let Some(weapon) =
                                definition.favored_weapon.as_ref().filter(|weapon| {
                                    !track.class_id.eq_ignore_ascii_case("Favored Soul")
                                        && !weapon.eq_ignore_ascii_case("ANY")
                                })
                            {
                                let has_weapon = draft.equipment.iter().any(|item| {
                                    item.eq_ignore_ascii_case(weapon)
                                        || item
                                            .to_ascii_lowercase()
                                            .contains(&weapon.to_ascii_lowercase())
                                });
                                if !has_weapon {
                                    diagnostics.push(format!(
                                        "deity `{deity}` favored weapon `{weapon}` is not equipped"
                                    ));
                                }
                            }
                        }
                        None => diagnostics.push(format!("unknown deity `{deity}`")),
                    }
                }
            }
            for domain in &track.domains {
                if self.domain(domain).is_none() {
                    diagnostics.push(format!("unknown domain `{domain}`"));
                }
            }
        }
        if let Some(alignment) = self.alignment(&draft.alignment) {
            if alignment.valid_for_deity == Some(false) {
                diagnostics.push(format!(
                    "alignment `{}` is not valid for deity selection",
                    draft.alignment
                ));
            }
            if alignment.valid_for_follower == Some(false) {
                diagnostics.push(format!(
                    "alignment `{}` is not valid for followers",
                    draft.alignment
                ));
            }
        }
        diagnostics
    }

    fn alignment(&self, alignment: &str) -> Option<&pcgen_core::AlignmentDefinition> {
        self.pack.alignments.get(alignment).or_else(|| {
            self.pack
                .alignments
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(alignment))
                .map(|(_, definition)| definition)
        })
    }

    fn deity(&self, deity: &str) -> Option<&pcgen_core::DeityDefinition> {
        self.pack.deities.get(deity).or_else(|| {
            self.pack
                .deities
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(deity))
                .map(|(_, deity)| deity)
        })
    }

    /// Schools and alignment descriptors this character may not cast.
    ///
    /// The prohibitions sit on the class and carry their own gate, e.g.
    /// `SCHOOL.Abjuration|PREVARGTEQ:ProhibitAbjuration,1`, where the variable
    /// is set by a `TYPE:WizardProhibitSchool` ability.
    fn prohibited_spells(
        &self,
        draft: &CharacterDraft,
        state: &crate::effects::EffectState,
    ) -> Vec<pcgen_core::ProhibitedSpell> {
        let mut prohibitions = Vec::new();
        for entry in effective_class_levels(&self.pack, draft) {
            let Some(class) = self.class(&entry.class_id) else {
                continue;
            };
            for prohibition in &class.prohibited_spells {
                if !crate::effects::predicate_holds(prohibition.condition.as_ref(), draft, state) {
                    continue;
                }
                if !prohibitions.contains(prohibition) {
                    prohibitions.push(prohibition.clone());
                }
            }
        }
        prohibitions
    }

    fn class_added_domains(
        &self,
        class_id: &str,
        draft: &CharacterDraft,
        state: &crate::effects::EffectState,
    ) -> Vec<String> {
        let entries = self
            .class(class_id)
            .map(|class| class.added_domains.clone())
            .or_else(|| {
                self.pack
                    .entities
                    .iter()
                    .find(|entity| {
                        entity.category == pcgen_core::EntityCategory::Class
                            && (normalized_name(&entity.id.key) == normalized_name(class_id)
                                || normalized_name(&entity.name) == normalized_name(class_id))
                    })
                    .map(|entity| entity.metadata.added_domains.clone())
            })
            .unwrap_or_default();
        // The condition is a `Predicate` now, evaluated by the same code that
        // evaluates every other condition.  This used to parse PCGen's
        // `[PRETEMPLATE:...]` syntax here.
        entries
            .into_iter()
            .filter(|entry| crate::effects::predicate_holds(entry.condition.as_ref(), draft, state))
            .map(|entry| entry.domain)
            .collect()
    }

    fn domain(&self, domain: &str) -> Option<&pcgen_core::DomainDefinition> {
        self.pack.domains.get(domain).or_else(|| {
            self.pack
                .domains
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(domain))
                .map(|(_, domain)| domain)
        })
    }

    fn variants_for(&self, lane: &AdvancementLane, class_id: &str) -> Vec<&VariantDefinition> {
        crate::progression::variants_for(&self.pack, lane, class_id)
    }

    fn race(&self, race_id: &str) -> Option<&RaceDefinition> {
        crate::progression::find_race(&self.pack, race_id)
    }

    pub fn progression(&self, class_id: &str) -> Option<&ClassProgress> {
        crate::progression::find_progression(&self.pack, class_id)
    }

    pub(crate) fn class(&self, class_id: &str) -> Option<&ClassDefinition> {
        crate::progression::find_class(&self.pack, class_id)
    }

    pub(crate) fn resolve_equipment(
        &self,
        draft: &CharacterDraft,
        diagnostics: &mut Vec<String>,
    ) -> Vec<EquipmentDefinition> {
        let mut resolved: Vec<EquipmentDefinition> = draft
            .equipment
            .iter()
            .filter(|item| !crate::druid_actions::equipment_is_melded(draft, item))
            .filter_map(|item| {
                let customised = draft
                    .equipment_base_items
                    .get(&item.to_ascii_lowercase())
                    .cloned();
                let display = draft
                    .equipment_display_names
                    .get(&item.to_ascii_lowercase())
                    .cloned();
                let lookup = display
                    .as_deref()
                    .or(customised.as_deref())
                    .unwrap_or(item.as_str())
                    .trim();
                let found = self
                    .pack
                    .equipment
                    .get(lookup)
                    .or_else(|| {
                        self.pack
                            .equipment
                            .iter()
                            .find(|(key, definition)| {
                                key.eq_ignore_ascii_case(lookup)
                                    || definition.name.eq_ignore_ascii_case(lookup)
                            })
                            .map(|(_, definition)| definition)
                    })
                    .cloned()
                    .map(|mut definition| {
                        // Keep the customised display name so slot/AC output
                        // still identifies the equipped item, but resolve the
                        // mechanical fields from the base item.
                        if let Some(base) = &customised {
                            definition.name = format!("{item} [{base}]");
                        }
                        let item_mods = definition.equipment_mods.clone();
                        let draft_mods = draft
                            .equipment_modifiers
                            .get(&item.to_ascii_lowercase())
                            .map(Vec::as_slice)
                            .unwrap_or(&[]);
                        for modifier in item_mods.iter().chain(draft_mods.iter()) {
                            let upper = modifier.to_ascii_uppercase();
                            let mut handled_shorthand = false;
                            if let Some(rest) = upper.strip_prefix("PLUS") {
                                if let Some(value) = rest
                                    .strip_suffix('A')
                                    .and_then(|digits| digits.parse::<i32>().ok())
                                {
                                    definition.armor_bonus += value;
                                    handled_shorthand = true;
                                } else if let Some(value) = rest
                                    .strip_suffix('S')
                                    .and_then(|digits| digits.parse::<i32>().ok())
                                {
                                    definition.armor_bonus += value;
                                    handled_shorthand = true;
                                }
                            }
                            if !handled_shorthand {
                                if let Some(mod_def) = self.equipment_modifier(modifier) {
                                    definition.armor_bonus +=
                                        mod_def.armor_bonus + mod_def.plus.unwrap_or(0);
                                    if let Some(delta) = mod_def.max_dex_bonus_delta {
                                        if let Some(ref mut max_dex) = definition.max_dex_bonus {
                                            *max_dex += delta;
                                        }
                                    }
                                    if let Some(delta) = mod_def.armor_check_penalty_delta {
                                        definition.armor_check_penalty =
                                            (definition.armor_check_penalty + delta).min(0);
                                    }
                                    if let Some(delta) = mod_def.arcane_failure_delta {
                                        if let Some(ref mut af) = definition.arcane_failure_percent
                                        {
                                            *af = (*af as i32 + delta).clamp(0, 100) as u32;
                                        }
                                    }
                                }
                            }
                        }
                        definition
                    });
                if found.is_none() {
                    diagnostics.push(format!("missing equipment definition for `{item}`"));
                }
                found
            })
            .collect();
        pcgen_core::equipment::sort_equipment_by_slot(&mut resolved, |definition| definition.slot);
        for (slot, first, second) in pcgen_core::equipment::equipment_conflicts(
            resolved
                .iter()
                .map(|definition| (definition.slot, definition.id.as_str())),
        ) {
            diagnostics.push(format!(
                "equipment slot conflict: `{first}` and `{second}` both use {slot:?}"
            ));
        }
        resolved
    }

    fn skills(
        &self,
        draft: &CharacterDraft,
        stat_mods: &BTreeMap<String, i32>,
        armor_check_penalty: i32,
        diagnostics: &mut Vec<String>,
    ) -> BTreeMap<String, i32> {
        let mut skills = BTreeMap::new();
        for (name, ranks) in &draft.skills {
            if !ranks.is_finite() || *ranks < 0.0 || *ranks > i32::MAX as f64 - 10000.0 {
                diagnostics.push(format!("Invalid skill ranks: {name}"));
                continue;
            }
            let definition = self.pack.skills.get(name).or_else(|| {
                self.pack
                    .skills
                    .iter()
                    .find(|(key, skill)| {
                        key.eq_ignore_ascii_case(name) || skill.name.eq_ignore_ascii_case(name)
                    })
                    .map(|(_, skill)| skill)
            });
            let (ability_mod, armor_penalty) = if let Some(definition) = definition {
                let mod_val = definition
                    .key_stat
                    .as_deref()
                    .and_then(|key| stat_mods.get(&key.to_ascii_uppercase()).copied())
                    .unwrap_or_else(|| {
                        diagnostics.push(format!("Skill key ability unavailable: {name}"));
                        0
                    });
                let mod_val = if draft.class_play.necromancy.lich
                    && name.eq_ignore_ascii_case("Concentration")
                {
                    stat_mods.get("CHA").copied().unwrap_or(0)
                } else {
                    mod_val
                };
                let penalty = if definition.armor_check {
                    armor_check_penalty
                } else {
                    0
                };
                (mod_val, penalty)
            } else {
                diagnostics.push(format!("Skill definition unavailable: {name}"));
                (0, 0)
            };
            skills.insert(
                name.clone(),
                (ranks + f64::from(ability_mod) + f64::from(armor_penalty)).floor() as i32,
            );
        }
        skills
    }

    /// 0-rank base total for a skill that can be used untrained, or `None`
    /// when the skill is unknown or trained-only.
    pub(crate) fn untrained_skill_base(
        &self,
        skill: &str,
        stat_mods: &BTreeMap<String, i32>,
        armor_check_penalty: i32,
    ) -> Option<i32> {
        let definition = self.skill(skill)?;
        if definition.trained_only {
            return None;
        }
        let ability_mod = definition
            .key_stat
            .as_deref()
            .and_then(|key_stat| stat_mods.get(&key_stat.to_ascii_uppercase()).copied())?;
        let armor_penalty = if definition.armor_check {
            armor_check_penalty
        } else {
            0
        };
        Some(ability_mod + armor_penalty)
    }

    /// Max caster-level contribution from active domain grants.
    ///
    /// PCGen encodes this as free text in `DOMAINGRANTS`; this first step
    /// only exposes the max contribution needed by the deep-field oracle.
    fn domain_caster_level_bonus(&self, draft: &CharacterDraft) -> i32 {
        for domain in &draft.domains {
            if !crate::cleric_faith::domain_available(&self.pack, draft, domain) {
                continue;
            }
            if let Some(definition) = self.pack.domains.get(domain) {
                if definition
                    .granted_power
                    .as_deref()
                    .is_some_and(|grant| grant.to_ascii_lowercase().contains("caster level"))
                {
                    return 1;
                }
            }
        }
        0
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

    /// True when `class_id` grants divine domain spell slots.
    ///
    /// SRD, Cleric: a cleric "gains one domain spell slot for each spell level
    /// she can cast", which is the `+1` in the class table's Spells per Day
    /// column.  The base `CAST:` progression does not include it, so it is
    /// added on top.  Druids and similar divine casters have no domain slots.
    fn has_domain_slots(&self, draft: &CharacterDraft, class_id: &str) -> bool {
        let has_domains = collect_divine_tracks(draft).iter().any(|track| {
            track.class_id.eq_ignore_ascii_case(class_id) && !track.domains.is_empty()
        });
        if has_domains {
            return true;
        }
        // Domains can also come from the draft directly (deity_domains), which
        // is how the Web wizard writes them.
        !draft.deity_domains.is_empty()
            && self
                .class(class_id)
                .is_some_and(|class| class.spellcasting_ability.is_some())
            && draft
                .class_levels()
                .iter()
                .any(|entry| entry.class_id.eq_ignore_ascii_case(class_id))
    }

    fn spellcasting(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> SpellcastingMaps {
        let mut caster_levels = BTreeMap::new();
        let mut spell_slots = BTreeMap::new();
        let mut known_limits = BTreeMap::new();

        let tracks = crate::magic::casting_levels(&self.pack, draft, diagnostics);

        for entry in class_levels {
            let Some(class) = self.class(&entry.class_id) else {
                continue;
            };
            let projected = match self.spellthief_casting_projection(draft, class) {
                Ok(projected) => projected,
                Err(error) => {
                    diagnostics.push(error);
                    continue;
                }
            };
            let class = projected.as_ref().unwrap_or(class);
            if class.spellcasting_ability.is_none() || class.is_psionic {
                // Psionic classes are handled by `psionics`; keep them out of
                // the arcane/divine caster-level map.
                continue;
            }
            let advances_caster = class
                .level_spellcaster_advance
                .values()
                .flatten()
                .any(|value| {
                    let upper = value.to_ascii_uppercase();
                    !upper.contains("PSIONIC")
                        && (upper.contains("ARCANE")
                            || upper.contains("DIVINE")
                            || upper.contains("SPELLCASTER"))
                });
            if class.is_prestige && advances_caster {
                continue;
            }
            let Some(&effective_level) = tracks.get(&class.id) else {
                continue;
            };
            let mut cl = if class.id.eq_ignore_ascii_case("Spellthief")
                && draft
                    .spellthief_substitutions
                    .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
            {
                effective_level as i32
            } else if let Some(formula) = self
                .class_magic(&class.id)
                .and_then(|m| m.caster_level_formula.as_ref())
            {
                let vars = std::collections::HashMap::from([(
                    "CASTINGLEVEL".into(),
                    effective_level as i32,
                )]);
                match pcgen_formula::Formula::parse(formula).and_then(|f| f.eval_i32(&vars)) {
                    Ok(n) if n >= 0 => n,
                    Ok(_) => {
                        diagnostics.push(format!("{}: negative caster level", class.id));
                        continue;
                    }
                    Err(e) => {
                        diagnostics.push(format!("{} caster level: {e}", class.id));
                        continue;
                    }
                }
            } else {
                effective_level as i32
            };
            let practiced_for_class = draft.abilities.iter().any(|(_, feat)| {
                feat.eq_ignore_ascii_case(&format!("Practiced Spellcaster ({})", class.id))
                    || (feat.eq_ignore_ascii_case("Practiced Spellcaster")
                        && (tracks.len() == 1
                            || draft
                                .choices
                                .get("Practiced Spellcaster")
                                .is_some_and(|c| c.eq_ignore_ascii_case(&class.id))))
            });
            if practiced_for_class && cl > 0 {
                cl = (cl + 4).min(draft.total_level() as i32).max(cl);
            }
            if class.spell_power == pcgen_core::SpellPowerType::Arcane {
                let um_level = draft.level_in_class("Ultimate Magus");
                if um_level > 0 {
                    cl += (1 + (um_level - 1) / 3) as i32;
                }
                let ms_level = draft.level_in_class("Master Specialist");
                if ms_level >= 9 {
                    cl += 2;
                } else if ms_level >= 6 {
                    cl += 1;
                }
            }
            caster_levels.insert(class.id.clone(), cl);
            if let Some(slots) = class.spell_slots.get(&effective_level) {
                for (level, count) in slots.iter().enumerate() {
                    spell_slots.insert(format!("{}|{}", class.id, level), *count);
                }
            }
            // SRD, Cleric: "A cleric [...] gains one domain spell slot for each
            // spell level she can cast" — the `+1` in the Cleric table's
            // "Spells per Day" column.  It is a slot the cleric must fill from
            // one of her domains, and it is absent from the base `CAST:` table,
            // so it has to be added here.
            //
            // https://www.d20srd.org/srd/classes/cleric.htm
            if self.has_domain_slots(draft, &class.id) {
                if let Some(slots) = class.spell_slots.get(&effective_level) {
                    for (level, count) in slots.iter().enumerate() {
                        if level == 0 || *count == 0 {
                            continue;
                        }
                        let key = format!("{}|{}", class.id, level);
                        let entry = spell_slots.entry(key).or_insert(*count);
                        *entry = (*entry).max(*count + 1);
                    }
                }
            }
            if let Some(known) = class.spells_known.get(&effective_level) {
                for (level, count) in known.iter().enumerate() {
                    known_limits.insert(format!("{}|{}", class.id, level), *count);
                }
            }
        }

        let mut spell_dcs = BTreeMap::new();
        let mut prepared_spells = BTreeMap::new();
        for spell in draft.spells.iter().chain(&draft.preparations) {
            let class_id = spell.class_id.clone().or_else(|| {
                class_levels.iter().find_map(|entry| {
                    self.class(&entry.class_id)
                        .filter(|class| class.spellcasting_ability.is_some())
                        .map(|class| class.id.clone())
                })
            });
            let Some(class_id) = class_id else {
                continue;
            };
            let class = self.class(&class_id);
            let stat = crate::magic::policy_dc_ability(&self.pack, &class_id)
                .cloned()
                .or_else(|| class.and_then(|class| class.spellcasting_ability.clone()))
                .unwrap_or_else(|| "CHA".to_string());
            let level = if spell.level > 0 {
                spell.level
            } else {
                self.pack
                    .spells
                    .iter()
                    .find(|(key, candidate)| {
                        key.eq_ignore_ascii_case(&spell.name)
                            || candidate.name.eq_ignore_ascii_case(&spell.name)
                    })
                    .and_then(|(_, candidate)| candidate.class_levels.get(&class_id).copied())
                    .unwrap_or(0)
            };
            let dc = 10 + level as i32 + stat_mods.get(&stat).copied().unwrap_or(0);
            spell_dcs.insert(format!("{}|{}", spell.name, class_id), dc);
            let copies = draft.prepared_copies(&class_id, &spell.name).unwrap_or(0);
            if copies > 0 {
                prepared_spells.insert(format!("{}|{}", class_id, spell.name), copies);
            }
        }
        (
            caster_levels,
            spell_dcs,
            spell_slots,
            known_limits,
            prepared_spells,
        )
    }

    fn psionics(
        &self,
        draft: &CharacterDraft,
        _class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
    ) -> PsionicMaps {
        let base_tracks = crate::magic::psionic_levels(&self.pack, draft);
        let mut power_points = BTreeMap::new();
        let mut manifester_levels = BTreeMap::new();
        let mut powers_known = BTreeMap::new();
        for (class_id, level) in &base_tracks {
            let divine_mind = class_id.eq_ignore_ascii_case("Divine Mind");
            let ardent = class_id.eq_ignore_ascii_case("Ardent");
            if divine_mind && !crate::divine_mind::active(draft) {
                power_points.insert(class_id.clone(), 0);
                manifester_levels.insert(class_id.clone(), 0);
                powers_known.insert(class_id.clone(), Vec::new());
                continue;
            }
            let psionic_meta = self.class_magic(class_id).and_then(|m| m.psionic.as_ref());
            let stat = if divine_mind || ardent {
                "WIS"
            } else {
                psionic_meta
                    .map(|m| m.ability.as_str())
                    .filter(|s| !s.is_empty())
                    .or_else(|| {
                        self.class(class_id)
                            .and_then(|class| class.spellcasting_ability.as_deref())
                    })
                    .unwrap_or("INT")
            };
            let ability_mod = stat_mods.get(stat).copied().unwrap_or(0);
            // Mental Power raises Wisdom by two only for this class's bonus
            // power points: +1 ability modifier, not +2 to the actual score.
            let point_modifier = ability_mod
                + if divine_mind {
                    crate::divine_mind::mental_power_pp_modifier(draft)
                } else if ardent && crate::ardent::mantle_granted(draft, "Mental Power") {
                    1
                } else {
                    0
                };
            let practiced = draft.abilities.iter().any(|(_, feat)| {
                feat.eq_ignore_ascii_case(&format!("Practiced Manifester ({class_id})"))
                    || (feat.eq_ignore_ascii_case("Practiced Manifester") && base_tracks.len() == 1)
            });
            let base_ml = if let Some(meta) = psionic_meta {
                level.saturating_sub(meta.manifester_level_offset) as i32
            } else if divine_mind {
                level.saturating_sub(4) as i32
            } else {
                *level as i32
            };
            let eff_ml = if practiced && base_ml > 0 {
                (base_ml + 4).min(draft.total_level() as i32).max(base_ml)
            } else {
                base_ml
            };
            let base_pp = if let Some(meta) = psionic_meta {
                if let Some(&pp) = meta.power_points_by_level.get(&level.to_string()) {
                    pp as i32
                        + if meta.bonus_pp_wild_talent && *level > 0 {
                            2
                        } else {
                            0
                        }
                } else {
                    pcgen_core::total_power_points(class_id, *level, 0, 0)
                }
            } else {
                pcgen_core::total_power_points(class_id, *level, 0, 0)
            };
            let bonus_pp = pcgen_core::ability_bonus_power_points(point_modifier, eff_ml as u32);
            power_points.insert(class_id.clone(), base_pp + bonus_pp);
            manifester_levels.insert(class_id.clone(), eff_ml);
            let max_power_lvl = psionic_meta
                .and_then(|meta| {
                    meta.max_power_level_by_level
                        .get(&level.to_string())
                        .copied()
                })
                .unwrap_or(*level);
            let mut known: Vec<String> = if !divine_mind && !ardent {
                if !self.pack.powers.is_empty() {
                    self.pack
                        .powers
                        .values()
                        .filter(|power| {
                            power.classes.iter().any(|(name, &power_level)| {
                                name.eq_ignore_ascii_case(class_id) && power_level <= max_power_lvl
                            })
                        })
                        .map(|power| power.name.clone())
                        .collect()
                } else {
                    self.pack
                        .spells
                        .values()
                        .filter(|spell| {
                            spell.is_psionic
                                && spell.class_levels.iter().any(|(name, power_level)| {
                                    name.eq_ignore_ascii_case(class_id) && *power_level <= *level
                                })
                        })
                        .map(|spell| spell.name.clone())
                        .collect()
                }
            } else {
                Vec::new()
            };
            known.sort();
            known.dedup();
            if class_id.eq_ignore_ascii_case("Erudite") {
                // CPsi's repertoire is learned individually. A Psion catalog
                // entry is eligibility evidence, not an automatic acquisition
                // and never authorization to convert an arcane spell.
                let maximum_power_level = ((*level + 1) / 2).min(9);
                known = draft
                    .spells
                    .iter()
                    .filter(|entry| {
                        entry
                            .class_id
                            .as_deref()
                            .is_some_and(|id| id.eq_ignore_ascii_case(class_id))
                    })
                    .filter_map(|entry| {
                        let from_powers = self
                            .pack
                            .powers
                            .values()
                            .find(|power| {
                                (power.id.eq_ignore_ascii_case(&entry.name)
                                    || power.name.eq_ignore_ascii_case(&entry.name))
                                    && power.classes.iter().any(|(name, &power_level)| {
                                        name.eq_ignore_ascii_case("Psion")
                                            && power_level == entry.level
                                            && power_level <= maximum_power_level
                                            && draft.stats.get(stat).copied().unwrap_or(10)
                                                >= 10 + power_level as i32
                                    })
                            })
                            .map(|p| p.name.clone());
                        from_powers.or_else(|| {
                            self.pack
                                .spells
                                .values()
                                .find(|power| {
                                    power.is_psionic
                                        && (power.id.eq_ignore_ascii_case(&entry.name)
                                            || power.name.eq_ignore_ascii_case(&entry.name))
                                        && power.class_levels.iter().any(|(name, power_level)| {
                                            name.eq_ignore_ascii_case("Psion")
                                                && *power_level == entry.level
                                                && *power_level <= maximum_power_level
                                                && draft.stats.get(stat).copied().unwrap_or(10)
                                                    >= 10 + *power_level as i32
                                        })
                                })
                                .map(|power| power.name.clone())
                        })
                    })
                    .collect();
                known.sort();
                known.dedup();
            }
            if divine_mind {
                known = draft
                    .divine_mind_powers
                    .values()
                    .filter(|record| record.acquisition_class_level <= *level)
                    .filter_map(|record| {
                        self.find_psionic_power(&record.power).map(|(_, name)| name)
                    })
                    .collect();
                known.sort();
                known.dedup();
            }
            if ardent {
                known = draft
                    .ardent_powers
                    .values()
                    .filter(|record| {
                        record.acquisition_class_level <= *level
                            && record.character_level <= draft.total_level()
                    })
                    .map(|record| record.power_name.clone())
                    .collect();
                known.sort();
                known.dedup();
            }
            if class_id.eq_ignore_ascii_case("Lurk") {
                known = draft
                    .class_play
                    .lurk_powers
                    .values()
                    .filter(|record| {
                        record.class_level <= *level
                            && record.character_level <= draft.total_level()
                            && pcgen_core::lurk::power_level(&record.power)
                                == Some(record.power_level)
                            && record.power_level
                                <= pcgen_core::lurk::maximum_power_level(record.class_level)
                            && record.intelligence >= 10 + record.power_level as i32
                            && !record.source.trim().is_empty()
                    })
                    .map(|record| record.power.clone())
                    .collect();
                known.sort();
                known.dedup();
            }
            powers_known.insert(class_id.clone(), known);
        }
        (power_points, manifester_levels, powers_known)
    }

    /// Numeric spell effects applied to the character's derived values.
    ///
    /// v1 covers the small but deterministic subset of RSRD spells whose
    /// bonuses are unconditional (`BONUS:*` on the spell record): these are
    /// folded into the snapshot as typed bonuses and reported back so the
    /// Java differential can compare them.
    /// Numeric prepared/domain spell bonuses that should be folded into
    /// derived AC / save / stat / skill values (P5-7/P5-8).
    fn spell_numeric_bonuses(
        &self,
        draft: &CharacterDraft,
        domain_spells: &BTreeMap<String, Vec<pcgen_core::DomainSpell>>,
    ) -> Vec<crate::snapshot::SpellEffectApplication> {
        let mut bonus_values: std::collections::BTreeMap<
            String,
            crate::snapshot::SpellEffectApplication,
        > = std::collections::BTreeMap::new();
        // P5-8: v1 only folds *prepared* spells.  Domain spell lists and
        // spellbook-known lists are catalogs, not active buffs; applying them
        // would inflate AC/saves for ordinary characters.
        // P5-8 v2: numeric spell effects are gated to a small, explicit set
        // of unconditional buff spells.  PCGen test fixtures list many
        // prepared spells whose effects are instantaneous or situational;
        // folding those blindly would break Java agreement.
        const ACTIVE_BUFFS: &[&str] = &[
            "mage armor",
            "shield",
            "shield of faith",
            "bull's strength",
            "bear's endurance",
            "cat's grace",
            "eagle's splendor",
            "fox's cunning",
            "owl's wisdom",
            "bless",
            "bull's strength skill",
        ];
        let prepared: BTreeSet<String> = draft
            .spells
            .iter()
            .filter(|spell| spell.times_memorized > 0)
            .map(|spell| spell.name.to_ascii_lowercase())
            .collect();
        // `.pcg` `CANCASTPERDAY`/known spellbook entries do not mean the buff
        // is active; only an explicit prepared/memorized count does.  When the
        // draft has no prepared spell at all, keep the allowlist disabled so
        // existing characters are not inflated.
        let _ = domain_spells;
        for (spell_id, spell) in &self.pack.spells {
            let name_key = spell.name.to_ascii_lowercase();
            let active = ACTIVE_BUFFS.contains(&name_key.as_str()) && prepared.contains(&name_key);
            if !active {
                continue;
            }
            let effects = self
                .pack
                .entities
                .iter()
                .find(|entity| {
                    entity.category == pcgen_core::EntityCategory::Spell
                        && (normalized_name(&entity.id.key) == normalized_name(spell_id)
                            || normalized_name(&entity.name) == normalized_name(&spell.name))
                })
                .map(|entity| entity.effects.clone())
                .unwrap_or_default();
            for effect in effects {
                let (target, value) = match &effect.action {
                    pcgen_core::EffectAction::Modify { modifier } => {
                        (modifier.target.clone(), modifier.value)
                    }
                    _ => continue,
                };
                let upper = target.to_ascii_uppercase();
                let applies = upper == "AC"
                    || upper == "COMBAT.AC"
                    || upper.starts_with("SAVE")
                    || upper.starts_with("STAT.")
                    || upper.starts_with("SKILL")
                    || upper.contains("TOHIT");
                if !applies {
                    continue;
                }
                let key = format!("{}:{}", upper, spell.name);
                let entry =
                    bonus_values
                        .entry(key)
                        .or_insert(crate::snapshot::SpellEffectApplication {
                            spell: spell.name.clone(),
                            class_id: spell.class_levels.keys().next().cloned(),
                            target: target.clone(),
                            value: 0,
                        });
                entry.value += value.floor() as i32;
            }
        }
        bonus_values.into_values().collect()
    }

    /// Resolve HP for one class-level entry.
    ///
    /// Explicit `.pcg` HP rolls / gains always win.  When a class or template
    /// supplies `HITDIE`, a deterministic average (`die / 2 + 1` plus CON) is
    /// used for synthetic drafts that do not carry per-level HP input.
    fn hit_points_for_entry(
        &self,
        draft: &CharacterDraft,
        entry: &ClassLevelSummary,
        con_mod: i32,
    ) -> i32 {
        let class_die = self
            .class(&entry.class_id)
            .and_then(|class| parse_hit_die(&class.hit_die));
        let template_rule = self.template_hit_die_override(draft);
        let die = match template_rule.or_else(|| self.hit_die_override(draft, &entry.class_id)) {
            Some(rule) => rule.apply(class_die),
            None => self
                .class(&entry.class_id)
                .filter(|class| class.is_monster)
                .and_then(|class| parse_hit_die(&class.hit_die)),
        };
        (0..entry.level as usize)
            .map(|level| {
                let roll = entry.hit_points_by_level.get(level).copied().flatten();
                let level_die = if template_rule.is_none() {
                    crate::progression::variants_for_class_level(
                        &self.pack,
                        draft,
                        &entry.class_id,
                        level as u32 + 1,
                    )
                    .into_iter()
                    .filter_map(|v| v.override_hit_die)
                    .next_back()
                    .map(|hd| hd as i32)
                    .or(die)
                } else {
                    die
                };
                let base =
                    roll.unwrap_or_else(|| level_die.map(|value| value / 2 + 1).unwrap_or(0));
                if base == 0 {
                    con_mod.max(0)
                } else {
                    (base + con_mod).max(1)
                }
            })
            .sum()
    }

    fn template_hit_die_override(&self, draft: &CharacterDraft) -> Option<HitDieRule> {
        for template_name in &draft.templates {
            if let Some(template) = find_template(&self.pack, template_name) {
                if let Some(rule) = template
                    .hit_die_override
                    .as_deref()
                    .and_then(parse_hit_die_rule)
                {
                    return Some(rule);
                }
            }
        }
        None
    }

    fn hit_die_override(&self, draft: &CharacterDraft, class_id: &str) -> Option<HitDieRule> {
        if let Some(rule) = self.template_hit_die_override(draft) {
            return Some(rule);
        }
        if let Some(hd) = crate::progression::active_class_archetypes(&self.pack, draft, class_id)
            .into_iter()
            .filter_map(|v| v.override_hit_die)
            .next_back()
        {
            return Some(HitDieRule::Fixed(hd as i32));
        }
        if let Some(class) = self.class(class_id) {
            if let Some(rule) = class
                .hit_die_override
                .as_deref()
                .and_then(parse_hit_die_rule)
            {
                return Some(rule);
            }
        }
        None
    }

    /// Total skill points from class levels plus race
    /// `XTRASKILLPTSPERLVL`, using `SKILLMULT` for the first character level.
    fn total_skill_points(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
    ) -> i32 {
        let int_mod = stat_mods.get("INT").copied().unwrap_or(0);
        let first_class = draft
            .advancement
            .first()
            .and_then(|frame| frame.lanes.first())
            .map(|lane| normalized_name(&lane.class_id));
        let mut total = 0;
        for entry in class_levels {
            let normal = self
                .skill_points_for_level(draft, &draft.race_id, &entry.class_id, int_mod, false)
                .unwrap_or(0) as i32;
            total += normal * entry.level as i32;
            if entry.level > 0
                && first_class.as_deref() == Some(normalized_name(&entry.class_id).as_str())
            {
                total += self
                    .skill_points_for_level(draft, &draft.race_id, &entry.class_id, int_mod, true)
                    .unwrap_or(0) as i32
                    - normal;
            }
        }
        total
    }

    /// RSRD: apply the minimum before racial points, then multiply the whole
    /// award at character level one (never again on entering another class).
    fn skill_points_for_level(
        &self,
        draft: &CharacterDraft,
        race_id: &str,
        class_id: &str,
        intelligence_modifier: i32,
        first_level: bool,
    ) -> Option<u32> {
        let progression = self.progression(class_id)?;
        let progression = crate::progression::variant_adjusted_progression(
            &self.pack,
            draft,
            class_id,
            progression,
        );
        Some(crate::progression::skill_points_for_level(
            &progression,
            self.race(race_id),
            intelligence_modifier,
            first_level,
        ))
    }

    /// Uncanny dodge and improved uncanny dodge.
    ///
    /// The classes grant the abilities themselves, and the data sums the
    /// granting class levels into `UncannyDodgeFlankingLevel` (the RSRD gives
    /// that variable `TYPE=EachClass.REPLACE` from both the barbarian and the
    /// rogue records, so the values accumulate).  What the data does not state
    /// is the SRD's conversion rule:
    ///
    /// > When a barbarian/rogue would gain uncanny dodge a second time (for her
    /// > second class), she instead gains improved uncanny dodge, if she does
    /// > not already have it.
    fn uncanny_dodge(
        &self,
        active_abilities: &BTreeSet<String>,
        variables: &BTreeMap<String, i32>,
    ) -> Option<crate::snapshot::UncannyDodgeSnapshot> {
        let active: Vec<String> = active_abilities.iter().cloned().collect();
        let (uncanny_classes, improved_classes) = crate::snapshot::uncanny_dodge_classes(&active);
        if uncanny_classes.is_empty() && improved_classes.is_empty() {
            return None;
        }
        let uncanny_dodge = !uncanny_classes.is_empty();
        // A second granting class turns its own uncanny dodge into improved
        // uncanny dodge, unless improved uncanny dodge is already held.
        let improved_from_second_class = improved_classes.is_empty() && uncanny_classes.len() >= 2;
        let improved = !improved_classes.is_empty() || improved_from_second_class;
        let raw_flanking = variables
            .get("UncannyDodgeFlankingLevel")
            .copied()
            .unwrap_or(0)
            .max(0) as u32;
        let flanking_level = if improved {
            raw_flanking.saturating_sub(4)
        } else {
            raw_flanking
        };
        Some(crate::snapshot::UncannyDodgeSnapshot {
            uncanny_dodge,
            improved,
            flanking_level,
            improved_from_second_class,
            uncanny_dodge_classes: uncanny_classes,
            improved_classes,
        })
    }

    /// Turn or rebuke undead state.
    ///
    /// The SRD's paladin and multiclass rules are already encoded in the data:
    /// the Cleric record sets `TurnLevelBase` to `ClericLVL`, and the Paladin
    /// record (granted from 4th level) sets it to `PaladinLVL - 3`.  Because
    /// those bonuses accumulate, a Cleric 3 / Paladin 6 reaches 6, which is
    /// exactly "her cleric level plus her paladin level minus 3".
    ///
    /// What the data cannot express is which energy the character channels.
    /// The SRD ties that to alignment and never to a specific deity, so no
    /// deity data is needed:
    ///
    /// > A good cleric (or a neutral cleric who worships a good deity) can turn
    /// > or destroy undead creatures. An evil cleric (or a neutral cleric who
    /// > worships an evil deity) instead rebukes or commands such creatures. A
    /// > neutral cleric of a neutral deity must choose [...]
    fn turning(
        &self,
        draft: &CharacterDraft,
        variables: &BTreeMap<String, i32>,
        stat_mods: &BTreeMap<String, i32>,
    ) -> Option<crate::snapshot::TurningSnapshot> {
        let paladin_level = draft.level_in_class("Paladin");
        let paladin_turning = if crate::paladin::active(draft) && paladin_level >= 4 {
            paladin_level - 3
        } else {
            0
        };
        let native_level: u32 = effective_class_levels(&self.pack, draft)
            .iter()
            .filter(|l| {
                !l.class_id.eq_ignore_ascii_case("Paladin")
                    && (!l.class_id.eq_ignore_ascii_case("Cleric")
                        || crate::cleric_faith::active(draft))
                    && self
                        .class_magic(&l.class_id)
                        .is_some_and(|m| m.turning_from_level.is_some_and(|n| l.level >= n))
            })
            .map(|l| l.level)
            .sum();
        let native_level = native_level.checked_add(paladin_turning)?;
        let imported_turning = variables.get("TurnLevelBase").copied().unwrap_or(0);
        let base_level = imported_turning.checked_add(i32::try_from(native_level).ok()?)?;
        if base_level <= 0 {
            return None;
        }
        let negative_level_penalty = crate::necromancy::negative_levels(&draft.class_play, "self");
        let level = base_level.saturating_sub(negative_level_penalty).max(0);
        let forced = effective_class_levels(&self.pack, draft)
            .iter()
            .filter(|l| {
                !l.class_id.eq_ignore_ascii_case("Paladin")
                    && (!l.class_id.eq_ignore_ascii_case("Cleric")
                        || crate::cleric_faith::active(draft))
            })
            .filter_map(|l| {
                self.class_magic(&l.class_id)
                    .filter(|m| m.turning_from_level.is_some_and(|n| l.level >= n))
                    .and_then(|m| m.turning_mode)
            })
            .next();
        let (mode, note) = match (forced, imported_turning) {
            (Some(pcgen_core::magic::TurningModeRule::Rebuke), 0) => {
                (crate::snapshot::TurningMode::Rebuke, None)
            }
            (Some(pcgen_core::magic::TurningModeRule::Turn), 0) => {
                (crate::snapshot::TurningMode::Turn, None)
            }
            _ => match crate::snapshot::alignment_morality(&draft.alignment) {
                Some(true) => (crate::snapshot::TurningMode::Turn, None),
                Some(false) => (crate::snapshot::TurningMode::Rebuke, None),
                None => {
                    // Neutral Clerics require deity data or their original
                    // permanent choice; unknown character alignment is not neutral.
                    let note = if draft.alignment.trim().is_empty() {
                        "character alignment is not set, so turn or rebuke cannot be decided"
                            .to_string()
                    } else {
                        "turning mode requires the actual recognized alignment, applicable deity data or a source-recorded permanent neutral choice"
                            .to_string()
                    };
                    (crate::snapshot::TurningMode::Choice, Some(note))
                }
            },
        };
        let neutral_cleric = crate::spontaneous_domain::cleric_alignment_axes(&draft.alignment)
            .is_ok_and(|(_, morality)| morality == 0)
            && draft.level_in_class("Cleric") > 0
            && crate::cleric_faith::active(draft);
        let (mode, note) = if mode == crate::snapshot::TurningMode::Choice && neutral_cleric {
            let deity = draft.deity.as_deref().and_then(|name| {
                self.pack.deities.values().find(|entry| {
                    entry.id.eq_ignore_ascii_case(name) || entry.name.eq_ignore_ascii_case(name)
                })
            });
            match deity.and_then(|entry|entry.alignment.as_deref()).and_then(|alignment|crate::spontaneous_domain::cleric_alignment_axes(alignment).ok()).map(|(_,morality)|morality) {
                Some(1)=>(crate::snapshot::TurningMode::Turn,Some("Neutral Cleric turns undead according to the selected native deity's good alignment.".into())),
                Some(-1)=>(crate::snapshot::TurningMode::Rebuke,Some("Neutral Cleric rebukes undead according to the selected native deity's evil alignment.".into())),
                Some(0)=>(mode,Some("Neutral Cleric of a neutral deity requires the original permanent turn/rebuke and cure/inflict choice.".into())),
                _=>(mode,note),
            }
        } else {
            (mode, note)
        };
        let (mode, note) = if mode == crate::snapshot::TurningMode::Choice && neutral_cleric {
            if let Some(cure) = self.cleric_conversion_cure(draft).ok().flatten() {
                (
                    if cure {
                        crate::snapshot::TurningMode::Turn
                    } else {
                        crate::snapshot::TurningMode::Rebuke
                    },
                    Some(
                        "Cleric mode follows the source-recorded permanent cure/inflict polarity."
                            .into(),
                    ),
                )
            } else {
                (mode, note)
            }
        } else {
            (mode, note)
        };
        let (mode, note) = if mode == crate::snapshot::TurningMode::Choice
            && neutral_cleric
            && draft.class_play.cleric_polarity.is_none()
        {
            if let Some(cure) = draft
                .class_play
                .spontaneous_domain_casting
                .as_ref()
                .filter(|choice| {
                    choice
                        .polarity_source
                        .as_ref()
                        .is_some_and(|source| !source.trim().is_empty())
                })
                .and_then(|choice| choice.original_cure)
            {
                (if cure {crate::snapshot::TurningMode::Turn} else {crate::snapshot::TurningMode::Rebuke},Some("Neutral Cleric mode follows the source-recorded original cure/inflict polarity; Spontaneous Domain Casting does not surrender turning.".into()))
            } else {
                (mode, note)
            }
        } else {
            (mode, note)
        };
        let note = if negative_level_penalty > 0 {
            let explanation=format!("Current negative levels reduce turning level from {base_level} to {level} and its level-dependent damage contribution; the separate Charisma-check penalty is applied by the actual turning operation. Existing commands are not automatically relinquished.");
            Some(match note {
                Some(previous) => format!("{previous} {explanation}"),
                None => explanation,
            })
        } else {
            note
        };
        Some(crate::snapshot::TurningSnapshot {
            level: level as u32,
            mode,
            times_per_day: if native_level > 0 {
                variables
                    .get("TurnTimesBase")
                    .copied()
                    .unwrap_or(3 + stat_mods.get("CHA").copied()?)
            } else {
                variables.get("TurnTimesBase").copied()?
            },
            damage_bonus: if native_level > 0 {
                level + stat_mods.get("CHA").copied()?
            } else {
                variables
                    .get("TurnDamagePlusBase")
                    .copied()?
                    .checked_sub(negative_level_penalty)?
            },
            note,
        })
    }

    /// General feat slots, which the SRD grants by **character** level.
    ///
    /// SRD, Multiclass Characters:
    ///
    /// > A multiclass character gains feats based on character levels,
    /// > regardless of individual class level.
    ///
    /// <https://www.d20srd.org/srd/classes/multiclass.htm>
    ///
    /// Class bonus feats are a separate pool and are not counted here.  Summing
    /// the per-class progressions instead — as this previously did — over-
    /// grants: a Fighter 1 / Wizard 1 has a character level of 2 and therefore
    /// one general feat, not one per class.
    fn feat_slots(&self, character_level: u32, class_levels: &[ClassLevelSummary]) -> u32 {
        if character_level == 0 {
            return 0;
        }
        // `LEVELSPERFEAT` is a per-class tag in PCGen, but the SRD's feat
        // progression belongs to the character, so take the step from the first
        // class that declares one and default to 3.
        let step = class_levels
            .iter()
            .find_map(|entry| {
                self.progression(&entry.class_id)
                    .map(|progression| progression.levels_per_feat)
            })
            .unwrap_or(3)
            .max(1);
        1 + character_level / step
    }

    /// Derive companion states from the master's companions and the typed
    /// `FOLLOWER:` companion modifiers.
    /// The variable that supplies a companion type's effective master level.
    ///
    /// `FOLLOWER:FamiliarLVL=3` means "this row applies once the familiar's
    /// master level reaches 3", so the variable names the level, and the
    /// numbers are thresholds rather than multipliers.
    fn companion_master_variable(&self, companion_type: &str) -> Option<String> {
        self.pack
            .companion_mods
            .values()
            .flatten()
            .find(|definition| {
                definition
                    .companion_type
                    .eq_ignore_ascii_case(companion_type)
                    && !definition.master_variable.is_empty()
            })
            .map(|definition| definition.master_variable.clone())
    }

    fn companions(
        &self,
        draft: &CharacterDraft,
        variables: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> Vec<crate::snapshot::CompanionSnapshot> {
        let mut models = Vec::new();
        if let Some(selection) = draft
            .animal_companion
            .as_ref()
            .filter(|_| !draft.class_play.animal_companion_retired)
        {
            match self.animal_companion_growth(draft, selection) {
                Ok(growth) => {
                    let mut abilities = vec!["Link".into(), "Share Spells".into()];
                    if growth.improved_evasion {
                        abilities.push("Improved Evasion".into());
                    } else if growth.evasion {
                        abilities.push("Evasion".into());
                    }
                    if growth.devotion {
                        abilities.push("Devotion".into());
                    }
                    if growth.multiattack {
                        abilities.push("Multiattack or an extra primary natural attack at -5, depending on the creature profile".into());
                    }
                    models.push(crate::snapshot::CompanionSnapshot {
                        animal_statistics: match self.animal_companion_statistics(draft, selection)
                        {
                            Ok(statistics) => statistics,
                            Err(error) => {
                                diagnostics.push(format!("Animal companion profile: {error}"));
                                None
                            }
                        },
                        companion_type: "Animal Companion".into(),
                        master_level: growth.effective_level,
                        race_id: selection.race_id.clone(),
                        hit_dice_bonus: growth.bonus_hit_dice as i32,
                        armor_class_bonus: growth.natural_armor_bonus as i32,
                        bonus_tricks: growth.bonus_tricks,
                        stat_adjustments: BTreeMap::from([
                            ("STR".into(), growth.strength_dexterity_bonus as i32),
                            ("DEX".into(), growth.strength_dexterity_bonus as i32),
                        ]),
                        abilities,
                        ..crate::snapshot::CompanionSnapshot::default()
                    });
                }
                Err(error) => diagnostics.push(format!("Animal companion: {error}")),
            }
        }
        for companion in &draft.companions {
            if companion.companion_type.eq_ignore_ascii_case("Familiar") {
                if draft
                    .companions
                    .iter()
                    .filter(|entry| entry.companion_type.eq_ignore_ascii_case("Familiar"))
                    .count()
                    > 1
                {
                    diagnostics.push("Only one familiar is permitted across familiar-granting classes; duplicate familiar projections omitted".into());
                    continue;
                }
                // CW p.7: good alignment removes the Hexblade familiar. A
                // multiclass familiar's acquisition owner is not represented
                // by this legacy selection; do not silently retire another
                // class's familiar here.
                if draft.level_in_class("Hexblade") >= 4
                    && (!crate::hexblade::active(draft)
                        || draft.class_play.dark_companion.is_some())
                    && draft.level_in_class("Sorcerer") == 0
                    && draft.level_in_class("Wizard") == 0
                {
                    diagnostics.push("Hexblade familiar grant unavailable after alignment loss or Dark Companion replacement; acquisition ownership requires the familiar lifecycle path".into());
                    continue;
                }
            }
            if (draft.animal_companion.is_some() || draft.class_play.animal_companion_retired)
                && companion
                    .companion_type
                    .eq_ignore_ascii_case("Animal Companion")
            {
                continue;
            }
            // SRD, Multiclass Characters: "A sorcerer/wizard stacks his
            // sorcerer and wizard levels to determine the familiar's natural
            // armor, Intelligence score, and special abilities."
            //
            // The data names that stacked value: the RSRD's familiar rows are
            // `FOLLOWER:FamiliarLVL=<threshold>`, so the companion's effective
            // master level is the variable, not whatever the caller passed.
            // `FamiliarLVL` is set from `SorcererLVL` and `WizardLVL`, and
            // those accumulate, which is what makes the two classes stack.
            let mut effective_master_level = match self
                .companion_master_variable(&companion.companion_type)
            {
                Some(name) => match variables.get(&name).copied() {
                    Some(level) if level >= 0 => level as u32,
                    None if companion.companion_type.eq_ignore_ascii_case("Familiar")
                        && crate::hexblade::active(draft)
                        && draft.class_play.dark_companion.is_none()
                        && draft.level_in_class("Hexblade") >= 4
                        && draft.level_in_class("Sorcerer") == 0
                        && draft.level_in_class("Wizard") == 0 =>
                    {
                        0
                    }
                    None if companion.master_level > 0 => companion.master_level,
                    _ => {
                        diagnostics.push(format!("companion `{}` master-level variable `{name}` unavailable; companion omitted", companion.companion_type));
                        continue;
                    }
                },
                None => companion.master_level,
            };
            if companion.companion_type.eq_ignore_ascii_case("Familiar")
                && crate::hexblade::active(draft)
                && draft.class_play.dark_companion.is_none()
            {
                // CW p.7 treats this contribution as a sorcerer three levels
                // lower. It stacks with the existing Sorcerer/Wizard familiar
                // variable; it is not the half-level spell caster level.
                let contribution = draft.level_in_class("Hexblade").saturating_sub(3);
                if contribution > 0 {
                    // A caller-supplied master level is not proof of another
                    // class's familiar progression when no variable exists.
                    if self.companion_master_variable("Familiar").is_none() {
                        effective_master_level = 0;
                    }
                    effective_master_level = effective_master_level.saturating_add(contribution);
                }
            }
            let mut companion_variables = variables.clone();
            if companion.companion_type.eq_ignore_ascii_case("Familiar") {
                if let Some(name) = self.companion_master_variable("Familiar") {
                    companion_variables.insert(name, effective_master_level as i32);
                }
            }
            let mut model = crate::snapshot::CompanionSnapshot {
                companion_type: companion.companion_type.clone(),
                master_level: effective_master_level,
                race_id: companion.race_id.clone(),
                ..crate::snapshot::CompanionSnapshot::default()
            };
            for rows in self.pack.companion_mods.values() {
                for definition in rows {
                    if !definition
                        .companion_type
                        .eq_ignore_ascii_case(&companion.companion_type)
                    {
                        continue;
                    }
                    if !companion_row_matches(definition, companion) {
                        continue;
                    }
                    if definition.master_level > effective_master_level {
                        continue;
                    }
                    if let Some(raw) = &definition.spell_resistance {
                        if let Some(value) = crate::derived::report(
                            evaluate_companion_formula(
                                raw,
                                effective_master_level,
                                &companion_variables,
                            )
                            .map_err(|error| {
                                crate::derived::context(
                                    error,
                                    &format!(
                                        "companion `{}` row `{}` SR",
                                        companion.companion_type, definition.id
                                    ),
                                    raw,
                                )
                            }),
                            diagnostics,
                        ) {
                            model.spell_resistance = Some(
                                model
                                    .spell_resistance
                                    .map_or(value, |current| current.max(value)),
                            );
                        }
                    }
                    model.hit_dice_bonus += definition.hit_dice_bonus;
                    for ability in &definition.abilities {
                        if !model.abilities.iter().any(|existing| existing == ability) {
                            model.abilities.push(ability.clone());
                        }
                    }
                    merge_companion_traits(&definition.traits, &mut model.traits);
                    for bonus in &definition.bonuses {
                        let Some(value) = crate::derived::report(
                            evaluate_companion_formula(
                                &bonus.formula,
                                effective_master_level,
                                &companion_variables,
                            )
                            .map_err(|error| {
                                crate::derived::context(
                                    error,
                                    &format!(
                                        "companion `{}` row `{}` target `{}`",
                                        companion.companion_type, definition.id, bonus.target
                                    ),
                                    &bonus.formula,
                                )
                            }),
                            diagnostics,
                        ) else {
                            continue;
                        };
                        let target = bonus.target.to_ascii_uppercase();
                        if target == "COMBAT.AC" || target == "AC" {
                            model.armor_class_bonus += value;
                        } else if let Some(stat) = target.strip_prefix("STAT.") {
                            *model.stat_adjustments.entry(stat.to_string()).or_insert(0) += value;
                        }
                    }
                }
            }
            model.abilities.sort();
            model.abilities.dedup();
            model.traits.vision.sort();
            model.traits.vision.dedup();
            // Sort on the value;  is not .
            model
                .traits
                .damage_reduction
                .sort_by(|a, b| a.value.cmp(&b.value));
            model
                .traits
                .damage_reduction
                .dedup_by(|a, b| a.value == b.value);
            model.traits.natural_attacks.sort();
            model.traits.natural_attacks.dedup();
            model.traits.unarmed_damage.sort();
            model.traits.unarmed_damage.dedup();
            models.push(model);
        }
        models
    }
}

fn evaluate_companion_formula(
    formula: &str,
    master_level: u32,
    variables: &BTreeMap<String, i32>,
) -> Result<i32, pcgen_formula::FormulaError> {
    pcgen_formula::evaluate_scoped_floor_i32(
        formula,
        variables,
        &[(
            pcgen_core::formula_vocab::MASTER_LEVEL.to_string(),
            master_level as i32,
        )],
    )
}

fn companion_row_matches(
    definition: &pcgen_core::CompanionModDefinition,
    companion: &crate::draft::DraftCompanion,
) -> bool {
    if !definition.race_names.is_empty() {
        let Some(race_id) = companion.race_id.as_deref() else {
            return false;
        };
        let wanted = normalized_name(race_id);
        let race_ok = definition.race_names.iter().any(|value| {
            let candidate = normalized_name(value);
            candidate == wanted || value.eq_ignore_ascii_case(race_id)
        });
        if !race_ok {
            return false;
        }
    }
    definition
        .requirements
        .iter()
        .all(|requirement| companion_requirement_matches(requirement, companion))
}

fn companion_requirement_matches(
    requirement: &str,
    companion: &crate::draft::DraftCompanion,
) -> bool {
    let Some((tag, body)) = requirement.split_once(':') else {
        return false;
    };
    match tag.trim().to_ascii_uppercase().as_str() {
        "PRERACE" => {
            let Some(race_id) = companion.race_id.as_deref() else {
                return false;
            };
            let wanted = normalized_name(race_id);
            body.split(',')
                .skip(1)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .any(|value| {
                    let candidate = normalized_name(value);
                    candidate == wanted
                        || candidate.contains(&wanted)
                        || wanted.contains(&candidate)
                })
        }
        // Only PRERACE appears on RSRD `FOLLOWER` rows.  Unknown predicate
        // forms must not be applied blindly.
        _ => false,
    }
}

fn merge_companion_traits(
    traits: &pcgen_core::CreatureTraits,
    merged: &mut pcgen_core::CreatureTraits,
) {
    merged.vision.extend(traits.vision.iter().cloned());
    merged
        .damage_reduction
        .extend(traits.damage_reduction.iter().cloned());
    merged
        .natural_attacks
        .extend(traits.natural_attacks.iter().cloned());
    merged
        .unarmed_damage
        .extend(traits.unarmed_damage.iter().cloned());
    merged
        .attack_cycle
        .extend(traits.attack_cycle.iter().cloned());
    merged.move_clone.extend(traits.move_clone.iter().cloned());
    if let Some(value) = traits.reach_feet {
        merged.reach_feet = Some(
            merged
                .reach_feet
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(value) = traits.reach_mult {
        merged.reach_mult = Some(
            merged
                .reach_mult
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(value) = traits.unarmed_mult {
        merged.unarmed_mult = Some(
            merged
                .unarmed_mult
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(raw) = &traits.spell_resistance {
        if merged.spell_resistance.is_none() {
            merged.spell_resistance = Some(raw.clone());
        }
    }
}

fn parse_hit_die(value: &str) -> Option<i32> {
    let raw = value.trim().trim_start_matches(['d', 'D']);
    raw.parse::<i32>().ok().filter(|value| *value > 0)
}

/// A PCGen `HITDIE:` value.
///
/// From PCGen's own tag reference (`docs/listfilepages/datafilestagpages/
/// datafilesclasses.html`):
///
/// ```text
/// HITDIE:x
///   x: Number        Hit Die size
///   x: %+Number      added to the Hit Die
///   x: %-Number      subtracted from the Hit Die
///   x: %*Number      Hit Die is multiplied by
///   x: %/Number      Hit Die is divided by
///   x: %upNumber     stepped up by
///   x: %downNumber   stepped down by
///   x: %HupNumber    stepped up by
///   x: %HdownNumber  stepped down by
/// ```
///
/// The raw data uses three of these and appends a `|CLASS.TYPE=Monster` scope.
/// Neither the scope nor the `%` was handled, so four values silently returned
/// `None` and the override did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HitDieRule {
    /// `HITDIE:8` — the die is this.
    Fixed(i32),
    /// `%+N`, `%-N`, `%*N`, `%/N` — arithmetic on the class's own die.
    Adjust(Adjustment, i32),
    /// `%upN` / `%downN` (and the `%H` spellings) — steps of two: 4, 6, 8, 10, 12.
    Steps(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Adjustment {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl HitDieRule {
    fn apply(self, class_die: Option<i32>) -> Option<i32> {
        match self {
            HitDieRule::Fixed(die) => Some(die),
            HitDieRule::Adjust(how, amount) => class_die.map(|die| match how {
                Adjustment::Add => die + amount,
                Adjustment::Subtract => die - amount,
                Adjustment::Multiply => die * amount,
                // Integer division on purpose: PCGen's fractional Hit Die
                // mechanic is `%/8` on a d8, which is a die of 1.
                Adjustment::Divide => die / amount.max(1),
            }),
            HitDieRule::Steps(steps) => class_die.map(|die| (die + steps * 2).clamp(4, 12)),
        }
        .map(|die| die.max(1))
    }
}

/// Parse a `HITDIE:` value, ignoring its `|CLASS.TYPE=...` scope suffix.
///
/// Order matters: lowering stores these with a `d` in front (`d%/12`,
/// `d%up1`), so the `d` has to come off before the `%` is recognisable.
fn parse_hit_die_rule(value: &str) -> Option<HitDieRule> {
    let head = value
        .split('|')
        .next()?
        .trim()
        .trim_start_matches(['d', 'D']);
    let Some(body) = head.strip_prefix('%') else {
        return parse_hit_die(head).map(HitDieRule::Fixed);
    };
    // `%Hup1` / `%Hdown1` are alternate spellings of `%up1` / `%down1`.
    let body = body.strip_prefix(['H', 'h']).unwrap_or(body);
    for (prefix, adjustment) in [
        ("+", Adjustment::Add),
        ("-", Adjustment::Subtract),
        ("*", Adjustment::Multiply),
        ("/", Adjustment::Divide),
    ] {
        if let Some(amount) = body.strip_prefix(prefix) {
            return amount
                .trim()
                .parse::<i32>()
                .ok()
                .map(|amount| HitDieRule::Adjust(adjustment, amount));
        }
    }
    let lower = body.to_ascii_lowercase();
    if let Some(steps) = lower.strip_prefix("up") {
        return steps.trim().parse::<i32>().ok().map(HitDieRule::Steps);
    }
    if let Some(steps) = lower.strip_prefix("down") {
        return steps
            .trim()
            .parse::<i32>()
            .ok()
            .map(|n| HitDieRule::Steps(-n));
    }
    None
}

pub(crate) fn effective_class_levels(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> Vec<ClassLevelSummary> {
    let mut levels: BTreeMap<String, ClassLevelSummary> = BTreeMap::new();
    for entry in draft.class_levels() {
        levels.insert(normalized_name(&entry.class_id), entry);
    }

    // `ADDLEVEL` grants extra class levels without changing the base draft.
    // Template rows are the documented PCGen source; class rows are also
    // preserved and consumed here for consistency.
    let mut additions: Vec<(String, u32)> = Vec::new();
    for template_name in &draft.templates {
        if let Some(template) = find_template(pack, template_name) {
            for (class_id, count) in &template.add_levels {
                additions.push((class_id.clone(), *count));
            }
        }
    }
    let active_classes: Vec<String> = levels
        .values()
        .map(|entry| entry.class_id.clone())
        .collect();
    for class_id in active_classes {
        if let Some(progression) = find_progression(pack, &class_id) {
            for (target, count) in &progression.add_levels {
                additions.push((target.clone(), *count));
            }
        }
    }
    for (target, count) in additions {
        if count == 0 {
            continue;
        }
        let key = normalized_name(&target);
        let entry = levels.entry(key).or_insert_with(|| ClassLevelSummary {
            class_id: target.clone(),
            level: 0,
            hit_points_by_level: Vec::new(),
            experience_gained: 0,
        });
        entry.level += count;
    }

    levels.into_values().collect()
}

fn find_template<'a>(
    pack: &'a CompiledRulePack,
    name: &str,
) -> Option<&'a pcgen_core::TemplateDefinition> {
    let wanted = normalized_name(name);
    pack.templates.get(name).or_else(|| {
        pack.templates
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name) || normalized_name(key) == wanted)
            .map(|(_, template)| template)
    })
}

pub(crate) fn stat_modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// Resolve one ability-score modifier, honouring a typed `STATMOD` formula
/// when the compiled pack defines one for `stat`.
pub(crate) fn stat_modifier_for_pack(
    pack: &CompiledRulePack,
    stat: &str,
    score: i32,
) -> Result<i32, pcgen_formula::FormulaError> {
    let wanted = stat.trim().to_ascii_uppercase();
    let definition = pack.stats.get(&wanted).or_else(|| {
        pack.stats.iter().find_map(|(key, definition)| {
            (key.eq_ignore_ascii_case(&wanted)
                || definition.id.eq_ignore_ascii_case(&wanted)
                || definition.name.eq_ignore_ascii_case(&wanted))
            .then_some(definition)
        })
    });
    if let Some(formula) = definition.and_then(|definition| definition.modifier_formula.as_deref())
    {
        let variables =
            BTreeMap::from([("SCORE".to_string(), score), ("score".to_string(), score)]);
        return pcgen_formula::evaluate_scoped_floor_i32(formula, &variables, &[]).map_err(
            |error| crate::derived::context(error, &format!("stat `{stat}` STATMOD"), formula),
        );
    }
    Ok(stat_modifier(score))
}

pub(crate) fn save_ability_modifier(stat_mods: &BTreeMap<String, i32>, kind: SaveKind) -> i32 {
    let stat = match kind {
        SaveKind::Fortitude => "CON",
        SaveKind::Reflex => "DEX",
        SaveKind::Will => "WIS",
    };
    stat_mods.get(stat).copied().unwrap_or(0)
}

fn is_prepared_book(book: &Option<String>) -> bool {
    match book.as_deref() {
        // Manual drafts (no BOOK value) keep the previous prepared meaning.
        None => true,
        Some(value) => value.to_ascii_lowercase().contains("prepared"),
    }
}

fn grapple_size_modifier_from_rank(rank: usize) -> i32 {
    // Fine .. Colossal: smaller creatures are worse at grappling.
    const MODIFIERS: [i32; 9] = [-16, -12, -8, -4, 0, 4, 8, 12, 16];
    MODIFIERS.get(rank).copied().unwrap_or(0)
}

fn size_modifier_from_rank(rank: usize) -> i32 {
    const MODIFIERS: [i32; 9] = [8, 4, 2, 1, 0, -1, -2, -4, -8];
    MODIFIERS.get(rank).copied().unwrap_or(-8)
}

fn equipment_totals(equipment: &[EquipmentDefinition]) -> (i32, i32, Option<i32>, i32) {
    let mut armor = 0;
    let mut shield = 0;
    let mut max_dex: Option<i32> = None;
    let mut armor_check_penalty = 0;
    for item in equipment {
        let tags: BTreeSet<String> = item
            .type_tags
            .iter()
            .map(|tag| tag.to_ascii_lowercase())
            .collect();
        let proficiency = item
            .proficiency
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        if tags.contains("shield") || proficiency.starts_with("shield") {
            shield += item.armor_bonus;
        } else if tags.contains("armor") || proficiency.starts_with("armor") {
            armor += item.armor_bonus;
        }
        if let Some(cap) = item.max_dex_bonus {
            max_dex = Some(max_dex.map_or(cap, |existing: i32| existing.min(cap)));
        }
        armor_check_penalty += item.armor_check_penalty;
    }
    (armor, shield, max_dex, armor_check_penalty)
}

/// Human-readable lane summary used by CLI/debug output.
pub fn lane_summary(lane: &pcgen_core::AdvancementLane) -> String {
    format!("{}:{}", lane.lane_id, lane.class_id)
}

fn merge_creature_traits(
    traits: &pcgen_core::CreatureTraits,
    merged: &mut CreatureTraitAccumulator,
    draft: &CharacterDraft,
    state: &crate::effects::EffectState,
    owner: &str,
    diagnostics: &mut Vec<String>,
) {
    merged.vision.extend(traits.vision.iter().cloned());
    // Each entry carries its own gate (`5/Magic|PRELEVEL:MIN=4`).  Passing the
    // raw string through meant the snapshot showed both entries of a Celestial
    // at level 1, conditions and all.
    for entry in &traits.damage_reduction {
        if !crate::effects::predicate_holds(entry.condition.as_ref(), draft, state) {
            continue;
        }
        let Some((raw, bypass)) = entry.value.rsplit_once('/') else {
            diagnostics.push(format!("creature `{owner}`: invalid DR {}", entry.value));
            continue;
        };
        let value = crate::derived::report(
            pcgen_formula::Formula::parse(raw)
                .and_then(|formula| formula.eval_i32(state))
                .map_err(|error| {
                    crate::derived::context(error, &format!("creature `{owner}` DR"), raw)
                }),
            diagnostics,
        );
        if let Some(value) = value {
            if value < 0 {
                diagnostics.push(format!("creature `{owner}`: negative DR {value}"));
            } else {
                merged.damage_reduction.push(format!("{value}/{bypass}"));
            }
        }
    }
    merged
        .natural_attacks
        .extend(traits.natural_attacks.iter().cloned());
    merged
        .unarmed_damage
        .extend(traits.unarmed_damage.iter().cloned());
    merged
        .attack_cycle
        .extend(traits.attack_cycle.iter().cloned());
    merged.move_clone.extend(traits.move_clone.iter().cloned());
    if let Some(value) = traits.reach_feet {
        merged.reach_feet = Some(
            merged
                .reach_feet
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(value) = traits.reach_mult {
        merged.reach_mult = Some(
            merged
                .reach_mult
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(value) = traits.unarmed_mult {
        merged.unarmed_mult = Some(
            merged
                .unarmed_mult
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(raw) = &traits.spell_resistance {
        let value = crate::derived::report(
            pcgen_formula::Formula::parse(raw)
                .and_then(|formula| formula.eval_i32(state))
                .map_err(|error| {
                    crate::derived::context(error, &format!("creature `{owner}` SR"), raw)
                }),
            diagnostics,
        );
        if let Some(value) = value {
            merged.spell_resistance = Some(
                merged
                    .spell_resistance
                    .map_or(value, |current| current.max(value)),
            );
        }
    }
}

fn entity_is_active_for_traits(
    pack: &CompiledRulePack,
    entity: &pcgen_core::CompiledEntity,
    draft: &CharacterDraft,
    effect_state: &crate::effects::EffectState,
    class_levels: &[ClassLevelSummary],
) -> bool {
    match &entity.category {
        pcgen_core::EntityCategory::Race => {
            normalized_name(&entity.id.key) == normalized_name(&draft.race_id)
                || normalized_name(&entity.name) == normalized_name(&draft.race_id)
        }
        pcgen_core::EntityCategory::Template => effect_state.templates.iter().any(|template| {
            normalized_name(template) == normalized_name(&entity.id.key)
                || normalized_name(template) == normalized_name(&entity.name)
        }),
        pcgen_core::EntityCategory::Class => class_levels.iter().any(|class_level| {
            normalized_name(&class_level.class_id) == normalized_name(&entity.id.key)
                || normalized_name(&class_level.class_id) == normalized_name(&entity.name)
        }),
        pcgen_core::EntityCategory::ClassLevel => {
            entity
                .id
                .key
                .split_once('#')
                .is_some_and(|(class_id, level)| {
                    crate::effects::class_level_is_active(
                        class_levels,
                        class_id,
                        level.parse::<u32>().unwrap_or(0),
                    )
                })
        }
        pcgen_core::EntityCategory::Ability | pcgen_core::EntityCategory::Feat => {
            crate::effects::ability_matches_draft(pack, draft, entity)
                || effect_state.active_abilities.iter().any(|ability| {
                    ability.eq_ignore_ascii_case(&entity.id.key)
                        || ability.eq_ignore_ascii_case(&entity.name)
                })
        }
        pcgen_core::EntityCategory::Equipment => {
            crate::effects::equipment_matches_draft(draft, entity)
        }
        _ => false,
    }
}

fn normalized_name(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace(' ', "_")
}

/// Base movement modes for the draft: race movement plus `MOVEADD` modifiers
/// applied by the effect pipeline.
fn unarmored_class_armor_class_bonus(
    draft: &CharacterDraft,
    equipment: &[EquipmentDefinition],
    wisdom: i32,
    charisma: i32,
    ascetic_mage: bool,
) -> i32 {
    // CAd Ninja AC explicitly does not stack with Monk AC. Select the
    // greater complete class contribution rather than adding Wisdom twice.
    let monk = draft.level_in_class("Monk");
    let monk_ac_level = monk.saturating_add(if ascetic_mage && monk > 0 {
        draft.level_in_class("Sorcerer")
    } else {
        0
    });
    let level = monk_ac_level.max(draft.level_in_class("Ninja"));
    if level == 0
        || draft
            .class_play
            .land_movement
            .as_ref()
            .is_some_and(|context| context.load != pcgen_core::movement::LoadCategory::Light)
        || equipment.iter().any(|item| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Armor") || tag.eq_ignore_ascii_case("Shield"))
                && !item.location.as_deref().is_some_and(|location| {
                    location.eq_ignore_ascii_case("Carried")
                        || location.eq_ignore_ascii_case("Not Carried")
                })
        })
        || draft
            .class_play
            .actors
            .get("self")
            .is_some_and(|actor| actor.dead || actor.unconscious)
        || draft
            .class_play
            .protections
            .get("self")
            .is_some_and(|protection| protection.helpless)
        || ["immobilized", "helpless", "paralyzed", "bound"]
            .iter()
            .any(|condition| crate::combat::condition(&draft.class_play, "self", condition))
    {
        return 0;
    }
    let ability = if ascetic_mage { charisma } else { wisdom };
    (ability - 10).div_euclid(2).max(0) + (level.min(20) / 5) as i32
}

fn practiced_movement(
    draft: &CharacterDraft,
    effect_state: &crate::effects::EffectState,
    equipment: &[EquipmentDefinition],
) -> BTreeMap<String, u32> {
    let mut movement: BTreeMap<String, u32> = effect_state.movement.clone();
    let mut bonuses = effect_state.typed_bonuses.clone();
    let scout_speed = crate::scout::fast_movement(draft, equipment);
    let burst_speed = crate::native_powers::burst_speed(&draft.class_play);
    if burst_speed > 0 {
        bonuses.push(crate::effects::TypedBonus {
            target: "MOVEADD.walk".into(),
            value: burst_speed,
            bonus_type: Some("Enhancement".into()),
            stack_key: None,
        });
    }
    if scout_speed > 0 {
        bonuses.push(crate::effects::TypedBonus {
            target: "MOVEADD.walk".into(),
            value: scout_speed,
            bonus_type: Some("Enhancement".into()),
            stack_key: None,
        });
    }
    let light_load = draft
        .class_play
        .land_movement
        .as_ref()
        .is_none_or(|context| context.load == pcgen_core::movement::LoadCategory::Light);
    let armored = equipment.iter().any(|item| {
        item.type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Armor") || tag.eq_ignore_ascii_case("Shield"))
            && !item.location.as_deref().is_some_and(|location| {
                location.eq_ignore_ascii_case("Carried")
                    || location.eq_ignore_ascii_case("Not Carried")
            })
    });
    let monk = draft.level_in_class("Monk");
    if monk >= 3 && light_load && !armored {
        bonuses.push(crate::effects::TypedBonus {
            target: "MOVEADD.walk".into(),
            value: ((monk.min(20) / 3) * 10) as i32,
            bonus_type: Some("Enhancement".into()),
            stack_key: None,
        });
    }
    let heavy_load = draft
        .class_play
        .land_movement
        .as_ref()
        .is_some_and(|context| {
            matches!(
                context.load,
                pcgen_core::movement::LoadCategory::Heavy
                    | pcgen_core::movement::LoadCategory::Overloaded
            )
        });
    let heavy_armor = if let Some(weight) = draft
        .class_play
        .land_movement
        .as_ref()
        .and_then(|context| context.effective_armor_override)
    {
        weight == pcgen_core::movement::ArmorWeight::Heavy
    } else {
        equipment.iter().any(|item| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Armor"))
                && item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Heavy"))
                && !item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Shield"))
                && !item.location.as_deref().is_some_and(|location| {
                    location.eq_ignore_ascii_case("Carried")
                        || location.eq_ignore_ascii_case("Not Carried")
                })
        })
    };
    if draft.level_in_class("Barbarian") > 0 && !heavy_load && !heavy_armor {
        bonuses.push(crate::effects::TypedBonus {
            target: "MOVEADD.walk".into(),
            value: 10,
            bonus_type: None,
            stack_key: Some("native_barbarian_fast_movement".into()),
        });
    }
    let additions = stacked_components(&bonuses, |bonus| {
        let upper = bonus.target.to_ascii_uppercase();
        if upper == "MOVEADD" {
            vec!["walk".into()]
        } else if let Some(mode) = upper.strip_prefix("MOVEADD.") {
            vec![mode
                .trim_start_matches("TYPE=")
                .trim_start_matches("TYPE.")
                .to_ascii_lowercase()]
        } else {
            vec![]
        }
    });
    for (mode, value) in additions {
        let current = movement.get(&mode).copied().unwrap_or(0);
        movement.insert(
            mode,
            (i64::from(current) + i64::from(value)).clamp(0, i64::from(u32::MAX)) as u32,
        );
    }
    for (target, value) in &effect_state.external_modifiers {
        let upper = target.to_ascii_uppercase();
        if let Some(mode) = upper.strip_prefix("MOVEADD.") {
            let mode = mode.to_ascii_lowercase();
            let current = movement.get(&mode).copied().unwrap_or(0) as i32;
            if *value != 0 {
                movement.insert(mode, (current + value).max(0) as u32);
            }
        } else if upper == "MOVEADD" {
            let current = movement.get("walk").copied().unwrap_or(0) as i32;
            movement.insert("walk".to_string(), (current + value).max(0) as u32);
        }
    }
    movement
}

/// Apply PCGen `MOVECLONE:Source,Target,*N` entries.
///
/// Each entry clones the `Source` movement rate into `Target`, multiplied by
/// `N` (default 1).  `*N` scaling is applied to the current source rate; a
/// leading `+`/`-` offset style is not used by the RSRD data.
fn resolve_movement(base: &BTreeMap<String, u32>, move_clone: &[String]) -> BTreeMap<String, u32> {
    let mut movement = base.clone();
    for entry in move_clone {
        for part in entry.split('|') {
            let fields: Vec<&str> = part.split(',').map(str::trim).collect();
            if fields.len() < 2 {
                continue;
            }
            let source = fields[0].to_ascii_lowercase();
            let target = fields[1].to_ascii_lowercase();
            let factor = fields
                .get(2)
                .and_then(|raw| raw.strip_prefix('*'))
                .and_then(|raw| raw.parse::<f64>().ok())
                .unwrap_or(1.0);
            let Some(rate) = movement.get(&source).copied() else {
                continue;
            };
            movement.insert(target, (f64::from(rate) * factor) as u32);
        }
    }
    movement
}

fn save_bonus_components(bonus: &crate::effects::TypedBonus) -> Vec<String> {
    let upper = bonus.target.to_ascii_uppercase();
    if !upper.starts_with("SAVE") {
        return Vec::new();
    }
    let body = bonus
        .target
        .split_once('.')
        .map(|(_, body)| body)
        .unwrap_or("");
    body.split([',', '|'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let name = part.rsplit('.').next().unwrap_or(part).trim();
            let mut chars = name.chars();
            match chars.next() {
                Some(first) => {
                    first.to_ascii_uppercase().to_string() + &chars.as_str().to_ascii_lowercase()
                }
                None => String::new(),
            }
        })
        .filter(|part| !part.is_empty())
        .collect()
}

fn skill_bonus_components(bonus: &crate::effects::TypedBonus) -> Vec<String> {
    let upper = bonus.target.to_ascii_uppercase();
    if !upper.starts_with("SKILL") {
        return Vec::new();
    }
    let body = bonus
        .target
        .split_once('.')
        .map(|(_, body)| body)
        .unwrap_or("");
    body.split([',', '|'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn attack_bonus_targets(bonus: &crate::effects::TypedBonus) -> Vec<String> {
    // Equivalent generic attack aliases must compete in one typed stack.
    let upper = match bonus.target.to_ascii_uppercase().as_str() {
        "COMBAT.TOHIT" => "TOHIT".to_string(),
        "COMBAT.TOHIT.MELEE" => "TOHIT.MELEE".to_string(),
        "COMBAT.TOHIT.RANGED" => "TOHIT.RANGED".to_string(),
        other => other.to_string(),
    };
    if upper.contains("TOHIT")
        || upper.starts_with("WEAPON")
        || upper.starts_with("ATTACK")
        || upper.starts_with("COMBAT.ATTACK")
    {
        vec![upper]
    } else {
        Vec::new()
    }
}

fn ac_bonus_components(bonuses: &[crate::effects::TypedBonus]) -> (i32, i32, i32) {
    let mut groups: BTreeMap<String, (String, BonusGroup)> = BTreeMap::new();
    for bonus in bonuses {
        let upper = bonus.target.to_ascii_uppercase();
        if upper != "AC" && upper != "COMBAT.AC" {
            continue;
        }
        let bonus_type = bonus
            .bonus_type
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        let policy = BonusPolicy::of(bonus.stack_key.as_deref(), &bonus_type);
        let group_key = policy.group(&bonus_type);
        groups
            .entry(group_key)
            .or_insert_with(|| (bonus_type.clone(), BonusGroup::default()))
            .1
            .add(policy, bonus.value);
    }

    let mut armor_class = 0;
    let mut touch_ac = 0;
    let mut flat_footed_ac = 0;
    for (bonus_type, group) in groups.into_values() {
        let value = group.total();
        if bonus_type.contains("armor")
            || bonus_type.contains("shield")
            || bonus_type.contains("natural")
        {
            armor_class += value;
            flat_footed_ac += value;
        } else if bonus_type.contains("dodge") {
            armor_class += value;
            touch_ac += value;
        } else {
            armor_class += value;
            touch_ac += value;
            flat_footed_ac += value;
        }
    }
    (armor_class, touch_ac, flat_footed_ac)
}

fn apply_external_modifiers(snapshot: &mut CharacterSnapshot, modifiers: &BTreeMap<String, i32>) {
    for (target, value) in modifiers {
        if *value == 0 {
            continue;
        }
        let upper = target.to_ascii_uppercase();
        if upper == "HP" || upper.starts_with("HP.") {
            // PCGen class-level `BONUS:HP|CURRENTMAX|N` is a hit-point
            // modifier; normalize it to the snapshot HP field.
            snapshot.hit_points += value;
        } else if upper == "BAB" || upper.contains("BASEAB") {
            // Already included by `bab::compute_bab` before snapshot creation.
        } else if upper.contains("SAVE") {
            for component in target.split([',', '|']) {
                let component = component.trim().to_ascii_lowercase();
                if component.contains("fort") {
                    *snapshot.saves.entry("Fortitude".to_string()).or_insert(0) += value;
                } else if component.contains("ref") {
                    *snapshot.saves.entry("Reflex".to_string()).or_insert(0) += value;
                } else if component.contains("will") {
                    *snapshot.saves.entry("Will".to_string()).or_insert(0) += value;
                }
            }
        } else if upper == "AC" || upper == "COMBAT.AC" {
            snapshot.armor_class += value;
            snapshot.touch_ac += value;
            snapshot.flat_footed_ac += value;
        } else if upper.contains("INIT") {
            snapshot.initiative += value;
        } else if upper.starts_with("SKILL") {
            for skill in target.split(['.', ',']) {
                let skill = skill.trim();
                if skill.is_empty() || skill.eq_ignore_ascii_case("SKILL") {
                    continue;
                }
                if let Some(entry) = snapshot
                    .skills
                    .iter_mut()
                    .find(|(name, _)| name.eq_ignore_ascii_case(skill))
                {
                    *entry.1 += value;
                }
            }
        } else if upper.starts_with("SPELLDC") {
            for dc in snapshot.spell_dcs.values_mut() {
                *dc += value;
            }
        }
    }
}

fn collect_divine_tracks(draft: &CharacterDraft) -> Vec<DivineTrack> {
    let mut tracks = Vec::new();
    for frame in &draft.advancement {
        for lane in &frame.lanes {
            if lane.is_divine() {
                tracks.push(DivineTrack {
                    lane_id: LaneId::new(lane.lane_id.to_string()),
                    class_id: lane.class_id.clone(),
                    class_level: lane.class_level,
                    deity: lane.deity.clone(),
                    domains: lane.domains.clone(),
                });
            }
        }
    }
    if tracks.is_empty() && (draft.deity.is_some() || !draft.domains.is_empty()) {
        let class_id = draft
            .class_levels()
            .first()
            .map(|entry| entry.class_id.clone())
            .unwrap_or_else(|| "Divine".to_string());
        tracks.push(DivineTrack {
            lane_id: LaneId::new("divine"),
            class_id,
            class_level: draft.total_level(),
            deity: draft.deity.clone(),
            domains: draft.domains.clone(),
        });
    }
    tracks
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::magic::ClassMagic;
    use pcgen_core::{CompiledEntity, EntityCategory, EntityId, EntityMetadata};

    fn class_entity_with_magic(key: &str, name: &str, first_spell_level: u32) -> CompiledEntity {
        CompiledEntity {
            id: EntityId::new("35e", "test", "class", key),
            category: EntityCategory::Class,
            name: name.to_string(),
            type_tags: Vec::new(),
            effects: Vec::new(),
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "test".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: pcgen_core::CreatureTraits::default(),
            metadata: EntityMetadata {
                class_magic: Some(ClassMagic {
                    first_spell_level,
                    ..ClassMagic::default()
                }),
                ..EntityMetadata::default()
            },
        }
    }

    #[test]
    fn engine_pack_access_and_once_lock_cache_lifecycle() {
        let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
        pack.classes
            .insert("Fighter".into(), ClassDefinition::new("Fighter", "Fighter"));

        let engine = Engine::new(pack);
        assert!(engine.pack().classes.contains_key("Fighter"));
        assert!(engine.effect_index.get().is_none());
        assert!(format!("{engine:?}").contains("effect_index_initialized: false"));

        // Cloning before warming leaves both unwarmed and independently lazy.
        let unwarmed_clone = engine.clone();
        assert!(unwarmed_clone.effect_index.get().is_none());

        engine.warm_index();
        assert!(engine.effect_index.get().is_some());
        assert!(format!("{engine:?}").contains("effect_index_initialized: true"));

        let first_idx = Arc::clone(engine.effect_index());
        assert!(Arc::ptr_eq(&first_idx, engine.effect_index()));

        // Cloning after warming safely shares the immutable Arc<PackEffectIndex>.
        let warmed_clone = engine.clone();
        assert!(Arc::ptr_eq(&first_idx, warmed_clone.effect_index()));

        // with_progressions consumes self and resets the per-Engine cache cleanly.
        let mut custom_progressions = BTreeMap::new();
        custom_progressions.insert(
            "Fighter".to_string(),
            ClassProgress::from_class(warmed_clone.pack().classes.get("Fighter").unwrap()),
        );
        let with_prog = warmed_clone.with_progressions(custom_progressions);
        assert!(with_prog.effect_index.get().is_none());
        assert!(with_prog.pack().progressions.contains_key("Fighter"));
        assert!(!Arc::ptr_eq(&first_idx, with_prog.effect_index()));

        // into_pack recovers ownership; mutating and constructing a new Engine builds a fresh index.
        let mut mutated_pack = with_prog.into_pack();
        mutated_pack
            .classes
            .get_mut("Fighter")
            .unwrap()
            .type_tags
            .push("EngineProbeTag".into());
        let rebuilt = Engine::new(mutated_pack);
        let rebuilt_idx = rebuilt.effect_index();
        assert!(!Arc::ptr_eq(&first_idx, rebuilt_idx));
        assert!(rebuilt_idx
            .class_traits
            .get("Fighter")
            .is_some_and(|t| t.type_tags.iter().any(|tag| tag == "engineprobetag")));
        assert!(!engine
            .effect_index()
            .class_traits
            .get("Fighter")
            .is_some_and(|t| t.type_tags.iter().any(|tag| tag == "engineprobetag")));
    }

    #[test]
    fn engine_class_magic_matches_standalone_class_magic_precedence() {
        let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
        pack.entities = vec![
            class_entity_with_magic("base_key", "Test Class", 1),
            class_entity_with_magic("override_key", "Test Class", 2),
            class_entity_with_magic("spaced_class", "Spaced Display", 3),
        ];

        let engine = Engine::new(pack);
        for query in [
            "Test Class",
            "test class",
            "base_key",
            "override_key",
            "Spaced Class",
            "spaced_class",
            "Spaced Display",
            "Unknown",
        ] {
            let indexed = engine.class_magic(query).map(|m| m.first_spell_level);
            let standalone =
                crate::magic::class_magic(engine.pack(), query).map(|m| m.first_spell_level);
            let via_entity = engine
                .class_magic_entity(query)
                .and_then(|e| e.metadata.class_magic.as_ref())
                .map(|m| m.first_spell_level);
            assert_eq!(indexed, standalone, "mismatch for query `{query}`");
            assert_eq!(indexed, via_entity, "entity mismatch for query `{query}`");
        }
        assert_eq!(
            engine
                .class_magic("Test Class")
                .map(|m| m.first_spell_level),
            Some(2),
            "later entity with same display name must win"
        );
        assert_eq!(
            engine.class_magic("base_key").map(|m| m.first_spell_level),
            Some(1)
        );
        assert_eq!(
            engine
                .class_magic("Spaced Class")
                .map(|m| m.first_spell_level),
            Some(3)
        );
    }

    #[test]
    fn engine_from_arc_pack_arc_clone_and_into_pack_ownership() {
        let (mut pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
        pack.header.rules_fingerprint = "arc-zero-clone-probe".into();
        pack.classes
            .insert("Fighter".into(), ClassDefinition::new("Fighter", "Fighter"));

        let shared = Arc::new(pack);
        let original_fp_ptr = shared.header.rules_fingerprint.as_ptr();
        let engine = Engine::from_arc(Arc::clone(&shared));
        assert!(Arc::ptr_eq(&shared, &engine.pack_arc()));
        assert_eq!(Arc::strong_count(&shared), 2);

        // Clone shares the underlying Arc<CompiledRulePack> in O(1) without cloning the pack.
        let cloned = engine.clone();
        assert!(Arc::ptr_eq(&engine.pack_arc(), &cloned.pack_arc()));
        assert_eq!(Arc::strong_count(&shared), 3);

        // with_progressions on a shared Engine clones copy-on-write and leaves original untouched.
        let mut custom = BTreeMap::new();
        custom.insert(
            "Fighter".to_string(),
            ClassProgress::from_class(cloned.pack().classes.get("Fighter").unwrap()),
        );
        let with_prog = cloned.with_progressions(custom);
        assert!(!Arc::ptr_eq(&engine.pack_arc(), &with_prog.pack_arc()));
        assert!(with_prog.pack().progressions.contains_key("Fighter"));
        assert!(!engine.pack().progressions.contains_key("Fighter"));
        assert_eq!(Arc::strong_count(&shared), 2);

        // into_pack when shared clones via Arc::unwrap_or_clone and preserves the original Arc.
        let shared_copy = engine.clone();
        let mut mutated = shared_copy.into_pack();
        assert_ne!(mutated.header.rules_fingerprint.as_ptr(), original_fp_ptr);
        mutated.header.rules_fingerprint = "shared-cow-mutation".into();
        assert_eq!(
            engine.pack().header.rules_fingerprint,
            "arc-zero-clone-probe"
        );

        // into_pack when uniquely owned unwraps without cloning any heap buffer.
        drop(shared);
        assert_eq!(Arc::strong_count(&engine.pack), 1);
        let owned = engine.into_pack();
        assert_eq!(owned.header.rules_fingerprint.as_ptr(), original_fp_ptr);
        assert!(owned.classes.contains_key("Fighter"));
    }
}
