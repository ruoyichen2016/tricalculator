//! Arcane/divine spellcasting progression, domain slots, prohibitions, buff bonuses,
//! first-class `SlotPayload::MagicTrack` resolution, query-driven prestige class
//! advancement (`DomainQuery::ActiveMagicTracks`, `distinct_from`, `AllowUnboundNoOp`),
//! and `PrepModel::ArcanistHybrid` / edition-lens casting rules.

use super::stats::{effective_class_levels, normalized_name};
use super::validation::collect_divine_tracks;
use super::Engine;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use pcgen_core::coords::{ScalingTrackId, SlotPath};
use pcgen_core::decisions::{
    validate_decision_records, ActiveMagicTrackCandidate, DecisionValidationError,
};
use pcgen_core::domain::ClassDefinition;
use pcgen_core::magic_track::{MagicTrackIR, SlotPoolKind};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::{ConcentrationLens, RuleLens};
use pcgen_core::slot_algebra::{
    apply_patch, compose_all_patches, parent_path, AttrValue, DecisionSlotSpec, DomainQuery,
    PrepModel, SlotConflictError, SlotNode, SlotPatch, SlotPayload, SlotTree,
};
use pcgen_core::stat_dag::scaling::{ScalingTrackSnapshot, ScalingTrackSpec, TrackBoost};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type SpellcastingMaps = (
    BTreeMap<String, i32>,
    BTreeMap<String, i32>,
    BTreeMap<String, u32>,
    BTreeMap<String, u32>,
    BTreeMap<String, u32>,
);

impl Engine {
    /// Schools and alignment descriptors this character may not cast.
    ///
    /// The prohibitions sit on the class and carry their own gate, e.g.
    /// `SCHOOL.Abjuration|PREVARGTEQ:ProhibitAbjuration,1`, where the variable
    /// is set by a `TYPE:WizardProhibitSchool` ability.
    pub(super) fn prohibited_spells(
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

    pub(crate) fn class_added_domains(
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

    /// Max caster-level contribution from active domain grants.
    ///
    /// PCGen encodes this as free text in `DOMAINGRANTS`; this first step
    /// only exposes the max contribution needed by the deep-field oracle.
    pub(super) fn domain_caster_level_bonus(&self, draft: &CharacterDraft) -> i32 {
        for domain in &draft.domains {
            if !crate::play_queries::cleric_faith::domain_available(&self.pack, draft, domain) {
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

    pub(super) fn spellcasting(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> SpellcastingMaps {
        let mut caster_levels = BTreeMap::new();
        let mut spell_slots = BTreeMap::new();
        let mut known_limits = BTreeMap::new();

        let mut tracks = crate::magic::casting_levels(&self.pack, draft, diagnostics);
        self.apply_slot_tree_prestige_advancements(draft, class_levels, &mut tracks, diagnostics);

        for entry in class_levels {
            let Some(class) = self.class(&entry.class_id) else {
                continue;
            };
            let projected = match self.spellthief_casting_projection(draft, class) {
                Ok(projected) => projected,
                Err(error) => {
                    diagnostics.push(error.to_string());
                    continue;
                }
            };
            let class = projected.as_ref().unwrap_or(class);
            let lifted_track = self.pack.magic_track_for_class(&class.id);
            if (class.spellcasting_ability.is_none() && lifted_track.is_none()) || class.is_psionic
            {
                // Psionic classes are handled by `psionics`; keep them out of
                // the arcane/divine caster-level map.
                continue;
            }
            if class.is_prestige
                && (prestige_advances_spellcaster(class)
                    || self.class_has_magic_track_decision_slots(&class.id))
            {
                continue;
            }
            let Some(&effective_level) = tracks.get(&class.id) else {
                continue;
            };
            let Some(cl) = self.resolve_class_caster_level(
                draft,
                class,
                effective_level,
                tracks.len(),
                diagnostics,
            ) else {
                continue;
            };
            caster_levels.insert(class.id.clone(), cl);
            self.populate_class_spell_tables(
                draft,
                class,
                effective_level,
                &mut spell_slots,
                &mut known_limits,
            );
        }

        let (spell_dcs, prepared_spells) =
            self.resolve_spell_dcs_and_preparations(draft, class_levels, stat_mods);
        (
            caster_levels,
            spell_dcs,
            spell_slots,
            known_limits,
            prepared_spells,
        )
    }

    fn resolve_class_caster_level(
        &self,
        draft: &CharacterDraft,
        class: &ClassDefinition,
        effective_level: u32,
        track_count: usize,
        diagnostics: &mut Vec<String>,
    ) -> Option<i32> {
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
            let vars =
                std::collections::HashMap::from([("CASTINGLEVEL".into(), effective_level as i32)]);
            match pcgen_formula::Formula::parse(formula).and_then(|f| f.eval_i32(&vars)) {
                Ok(n) if n >= 0 => n,
                Ok(_) => {
                    diagnostics.push(format!("{}: negative caster level", class.id));
                    return None;
                }
                Err(e) => {
                    diagnostics.push(format!("{} caster level: {e}", class.id));
                    return None;
                }
            }
        } else {
            effective_level as i32
        };
        let practiced_for_class = draft.abilities.iter().any(|(_, feat)| {
            feat.eq_ignore_ascii_case(&format!("Practiced Spellcaster ({})", class.id))
                || (feat.eq_ignore_ascii_case("Practiced Spellcaster")
                    && (track_count == 1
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
        Some(cl)
    }

    fn populate_class_spell_tables(
        &self,
        draft: &CharacterDraft,
        class: &ClassDefinition,
        effective_level: u32,
        spell_slots: &mut BTreeMap<String, u32>,
        known_limits: &mut BTreeMap<String, u32>,
    ) {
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
        if let Some(track) = self.pack.magic_track_for_class(&class.id) {
            if let PrepModel::ArcanistHybrid {
                prep_distinct_slots,
                cast_slots,
            } = &track.prep_model
            {
                if !class.spell_slots.contains_key(&effective_level) {
                    for (level, count) in cast_slots {
                        spell_slots.insert(format!("{}|{}", class.id, level), *count);
                    }
                }
                if !class.spells_known.contains_key(&effective_level) {
                    for (level, count) in prep_distinct_slots {
                        known_limits.insert(format!("{}|{}", class.id, level), *count);
                    }
                }
            }
        }
    }

    fn resolve_spell_dcs_and_preparations(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
    ) -> (BTreeMap<String, i32>, BTreeMap<String, u32>) {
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
                .or_else(|| {
                    self.pack
                        .magic_track_for_class(&class_id)
                        .filter(|track| !track.casting_ability.trim().is_empty())
                        .map(|track| track.casting_ability.clone())
                })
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
        (spell_dcs, prepared_spells)
    }

    /// Numeric spell effects applied to the character's derived values.
    ///
    /// v1 covers the small but deterministic subset of RSRD spells whose
    /// bonuses are unconditional (`BONUS:*` on the spell record): these are
    /// folded into the snapshot as typed bonuses and reported back so the
    /// Java differential can compare them.
    /// Numeric prepared/domain spell bonuses that should be folded into
    /// derived AC / save / stat / skill values (P5-7/P5-8).
    pub(super) fn spell_numeric_bonuses(
        &self,
        draft: &CharacterDraft,
        domain_spells: &BTreeMap<String, Vec<pcgen_core::DomainSpell>>,
    ) -> Vec<crate::snapshot::SpellEffectApplication> {
        let mut bonus_values: BTreeMap<String, crate::snapshot::SpellEffectApplication> =
            BTreeMap::new();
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
}

fn prestige_advances_spellcaster(class: &ClassDefinition) -> bool {
    class
        .level_spellcaster_advance
        .values()
        .flatten()
        .any(|value| {
            let upper = value.to_ascii_uppercase();
            !upper.contains("PSIONIC")
                && (upper.contains("ARCANE")
                    || upper.contains("DIVINE")
                    || upper.contains("SPELLCASTER"))
        })
}

pub(super) fn is_prepared_book(book: &Option<String>) -> bool {
    match book.as_deref() {
        // Manual drafts (no BOOK value) keep the previous prepared meaning.
        None => true,
        Some(value) => value.to_ascii_lowercase().contains("prepared"),
    }
}

/// Pure tabletop rule-lens resolution for casting rules (zero `compat_lens` dependency).
impl Engine {
    /// Resolve the active 8-axis [`RuleLens`] for `draft`, honoring explicit
    /// `draft.active_lens_id` and per-character `draft.horizon_lens` override.
    pub fn effective_casting_rule_lens(&self, draft: &CharacterDraft) -> RuleLens {
        let base = draft
            .active_lens_id
            .as_ref()
            .and_then(|id| self.pack.rule_lenses.get(id).cloned())
            .unwrap_or_else(|| self.pack.active_rule_lens());
        let horizon = draft.effective_horizon_lens(&base.horizon).clone();
        RuleLens {
            id: base.id,
            frame: base.frame,
            horizon,
        }
    }

    /// True when `draft` evaluates under Pathfinder 1e casting rules
    /// (`ConcentrationLens::CasterCheck`, i.e., `pf1_core` or `pf1_unchained`).
    pub fn is_pf1_casting_rules(&self, draft: &CharacterDraft) -> bool {
        matches!(
            self.effective_casting_rule_lens(draft)
                .horizon
                .concentration,
            ConcentrationLens::CasterCheck
        )
    }

    /// True when 0-level spells (Cantrips / Orisons) are unlimited / at-will
    /// rather than consuming daily 0-level spell slots.
    pub fn cantrips_are_unlimited(&self, draft: &CharacterDraft) -> bool {
        self.is_pf1_casting_rules(draft)
    }

    /// Compose `archetype_patches` via `⊗` and apply them to `class_id`'s lifted
    /// [`SlotTree`] via `▷`, preserving in-place `SlotPayload::MagicTrack`
    /// mutations (e.g. *Eldritch Scion* `SlotPrepared INT -> SpontaneousKnown CHA`)
    /// with zero fake linked spellbooks.
    pub fn effective_class_slot_tree(
        &self,
        class_id: &str,
        archetype_patches: &[SlotPatch],
    ) -> Result<SlotTree, SlotConflictError> {
        let Some(base) = self.pack.slot_tree_for_class(class_id) else {
            return Err(SlotConflictError::single(
                SlotPath::new("chassis.container_kind"),
                pcgen_core::slot_algebra::SlotConflictReason::MissingTarget,
                BTreeSet::from([class_id.to_string()]),
            ));
        };
        if archetype_patches.is_empty() {
            return Ok(base.clone());
        }
        let composed = compose_all_patches(archetype_patches)?;
        apply_patch(base, &composed)
    }

    /// Collect all active [`MagicTrackIR`] nodes across `draft`'s acquired classes,
    /// reading patched [`SlotTree`]s first and falling back to lifted `pack.slot_trees`
    /// / `pack.magic_tracks`. Hydrated `slot_pools` reflect effective track levels
    /// including already-bound prestige class spellcasting advancements.
    pub fn active_magic_tracks(
        &self,
        draft: &CharacterDraft,
        patched_trees: &BTreeMap<String, SlotTree>,
    ) -> BTreeMap<String, MagicTrackIR> {
        self.active_magic_tracks_excluding(draft, patched_trees, None, None)
    }

    fn active_magic_tracks_excluding(
        &self,
        draft: &CharacterDraft,
        patched_trees: &BTreeMap<String, SlotTree>,
        excluded_owner_class: Option<&str>,
        before_char_level: Option<u32>,
    ) -> BTreeMap<String, MagicTrackIR> {
        let mut tracks = BTreeMap::new();
        let mut base_levels: BTreeMap<String, (String, u32)> = BTreeMap::new();
        for entry in effective_class_levels(&self.pack, draft) {
            if entry.level == 0 {
                continue;
            }
            if let Some(tree) = self.lookup_slot_tree(&entry.class_id, patched_trees) {
                for (path, node) in &tree.nodes {
                    if node.unlock_level > entry.level {
                        continue;
                    }
                    if let SlotPayload::MagicTrack(spec) = &node.payload {
                        let ir = MagicTrackIR::from_spec(path.clone(), spec);
                        base_levels
                            .insert(ir.track_key.clone(), (entry.class_id.clone(), entry.level));
                        tracks.insert(ir.track_key.clone(), ir);
                    }
                }
                continue;
            }
            if let Some(track) = self.pack.magic_track_for_class(&entry.class_id) {
                let ir = track.clone();
                base_levels.insert(ir.track_key.clone(), (entry.class_id.clone(), entry.level));
                tracks.insert(ir.track_key.clone(), ir);
            }
        }

        let mut bonus_levels: BTreeMap<String, u32> = BTreeMap::new();
        for frame in &draft.advancement {
            if before_char_level.is_some_and(|cap| frame.character_level >= cap) {
                continue;
            }
            for lane in &frame.lanes {
                if excluded_owner_class.is_some_and(|ex| lane.class_id.eq_ignore_ascii_case(ex)) {
                    continue;
                }
                if self
                    .class(&lane.class_id)
                    .is_some_and(|c| !c.level_spellcaster_advance.is_empty())
                {
                    continue;
                }
                let Some(tree) = self.lookup_slot_tree(&lane.class_id, patched_trees) else {
                    continue;
                };
                for (path, node) in &tree.nodes {
                    if node.unlock_level > lane.class_level {
                        continue;
                    }
                    let SlotPayload::DecisionSlot(slot_spec) = &node.payload else {
                        continue;
                    };
                    if !query_references_magic_tracks(&slot_spec.domain_query)
                        || !slot_advances_at_class_level(tree, path, node, lane.class_level)
                    {
                        continue;
                    }
                    let Some(bound_key) = draft
                        .decisions
                        .iter()
                        .find(|rec| &rec.slot_path == path)
                        .and_then(|rec| rec.binding.primary_value())
                    else {
                        continue;
                    };
                    if tracks.contains_key(bound_key) {
                        let entry = bonus_levels.entry(bound_key.to_string()).or_insert(0);
                        *entry = entry.saturating_add(1);
                    }
                }
            }
        }

        let legacy_levels =
            self.legacy_casting_levels_filtered(draft, excluded_owner_class, before_char_level);

        for (track_key, ir) in &mut tracks {
            if let Some((class_id, base_lvl)) = base_levels.get(track_key) {
                let prc_bonus = bonus_levels.get(track_key).copied().unwrap_or(0);
                let legacy_lvl = legacy_levels
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(class_id))
                    .map(|(_, &v)| v)
                    .unwrap_or(0);
                let legacy_prc_bonus = legacy_lvl.saturating_sub(*base_lvl);
                let effective_lvl = base_lvl
                    .saturating_add(prc_bonus)
                    .saturating_add(legacy_prc_bonus);
                self.hydrate_track_slot_pools(class_id, effective_lvl, ir);
            }
        }
        tracks
    }

    fn legacy_casting_levels_filtered(
        &self,
        draft: &CharacterDraft,
        excluded_owner_class: Option<&str>,
        before_char_level: Option<u32>,
    ) -> BTreeMap<String, u32> {
        let has_legacy_prc = effective_class_levels(&self.pack, draft)
            .iter()
            .any(|entry| {
                self.class(&entry.class_id)
                    .is_some_and(|c| !c.level_spellcaster_advance.is_empty())
            });
        if !has_legacy_prc {
            return BTreeMap::new();
        }
        if excluded_owner_class.is_none() && before_char_level.is_none() {
            return crate::magic::casting_levels(&self.pack, draft, &mut Vec::new());
        }
        let mut filtered = draft.clone();
        for frame in &mut filtered.advancement {
            frame.lanes.retain(|lane| {
                let is_legacy_prc = self
                    .class(&lane.class_id)
                    .is_some_and(|c| !c.level_spellcaster_advance.is_empty());
                if !is_legacy_prc {
                    return true;
                }
                let excluded_by_owner =
                    excluded_owner_class.is_some_and(|ex| lane.class_id.eq_ignore_ascii_case(ex));
                let excluded_by_level =
                    before_char_level.is_some_and(|cap| frame.character_level >= cap);
                !excluded_by_owner && !excluded_by_level
            });
        }
        filtered.advancement.retain(|frame| !frame.lanes.is_empty());
        crate::magic::casting_levels(&self.pack, &filtered, &mut Vec::new())
    }

    /// Build [`ActiveMagicTrackCandidate`] descriptors for evaluating
    /// [`DomainQuery::ActiveMagicTracks`] queries.
    pub fn active_magic_track_candidates(
        &self,
        draft: &CharacterDraft,
        patched_trees: &BTreeMap<String, SlotTree>,
    ) -> Vec<ActiveMagicTrackCandidate> {
        self.active_magic_track_candidates_excluding(draft, patched_trees, None, None)
    }

    fn active_magic_track_candidates_excluding(
        &self,
        draft: &CharacterDraft,
        patched_trees: &BTreeMap<String, SlotTree>,
        excluded_owner_class: Option<&str>,
        before_char_level: Option<u32>,
    ) -> Vec<ActiveMagicTrackCandidate> {
        let active = self.active_magic_tracks_excluding(
            draft,
            patched_trees,
            excluded_owner_class,
            before_char_level,
        );
        let levels = effective_class_levels(&self.pack, draft);
        let mut out = Vec::with_capacity(active.len());
        for (track_key, ir) in active {
            let max_accessible =
                self.compute_track_max_accessible_spell_level(&ir, &levels, &draft.stats);
            out.push(ActiveMagicTrackCandidate::new(
                track_key,
                ir.power_source,
                max_accessible,
            ));
        }
        out
    }

    fn owner_unlock_char_level(
        &self,
        draft: &CharacterDraft,
        owner_class: &str,
        patched_trees: &BTreeMap<String, SlotTree>,
        owner_slots: &BTreeMap<SlotPath, DecisionSlotSpec>,
    ) -> Option<u32> {
        let tree = self.lookup_slot_tree(owner_class, patched_trees)?;
        let min_unlock = owner_slots
            .keys()
            .filter_map(|path| tree.get(path).map(|node| node.unlock_level))
            .min()?;
        draft
            .advancement
            .iter()
            .filter(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case(owner_class)
                        && lane.class_level >= min_unlock
                })
            })
            .map(|frame| frame.character_level)
            .min()
    }

    /// Validate all active `DomainQuery::ActiveMagicTracks` decision slots on
    /// `draft`'s acquired classes against `draft.decisions`, enforcing:
    /// - `DomainQuery::ActiveMagicTracks { power_filter, min_spell_level }`
    /// - `distinct_from` peer disjointness (*Mystic Theurge* blocks dual-slot self-binding)
    /// - `AllowUnboundNoOp` (SLA early entry)
    /// - Optional `required_prep_model` container constraints (*Dragon Disciple* spontaneous check).
    ///
    /// Returns each active decision slot mapped to `Some(track_key)` when bound
    /// or `None` when legally left as `UnboundNoOp`.
    pub fn validate_magic_track_decisions(
        &self,
        draft: &CharacterDraft,
        patched_trees: &BTreeMap<String, SlotTree>,
    ) -> Result<BTreeMap<SlotPath, Option<String>>, Vec<DecisionValidationError>> {
        let active_tracks = self.active_magic_tracks(draft, patched_trees);
        let (slots_by_owner, prep_filters) =
            self.collect_active_magic_decision_slots_by_owner(draft, patched_trees);

        if slots_by_owner.is_empty() {
            return Ok(BTreeMap::new());
        }

        let mut errors = Vec::new();
        let mut resolved = BTreeMap::new();
        for (owner_class, owner_slots) in &slots_by_owner {
            let before_char_level =
                self.owner_unlock_char_level(draft, owner_class, patched_trees, owner_slots);
            let candidates = self.active_magic_track_candidates_excluding(
                draft,
                patched_trees,
                Some(owner_class),
                before_char_level,
            );
            if let Err(errs) = validate_decision_records(owner_slots, &draft.decisions, &candidates)
            {
                errors.extend(errs);
            }
            for slot_path in owner_slots.keys() {
                let binding = draft
                    .decisions
                    .iter()
                    .find(|rec| &rec.slot_path == slot_path)
                    .and_then(|rec| rec.binding.primary_value())
                    .map(ToOwned::to_owned);

                if let (Some(track_key), Some(expected_model)) =
                    (binding.as_deref(), prep_filters.get(slot_path))
                {
                    let matches_model = active_tracks
                        .get(track_key)
                        .is_some_and(|ir| prep_model_matches_tag(&ir.prep_model, expected_model));
                    if !matches_model {
                        errors.push(DecisionValidationError::ValueOutsideDomain {
                            slot_path: slot_path.clone(),
                            value: track_key.to_string(),
                        });
                    }
                }
                resolved.insert(slot_path.clone(), binding);
            }
        }

        if errors.is_empty() {
            Ok(resolved)
        } else {
            Err(errors)
        }
    }

    /// Evaluate semantic [`ScalingTrackId`] progressions across all advancement
    /// frames, splitting:
    /// - `track.magic.<key>.table_level` and `track.magic.<key>.caster_level`
    ///   (strictly scoped to base casting frames + bound prestige advancing frames), and
    /// - independent class/prestige `SlotPayload::ScalingTrackGrant` tracks
    ///   (e.g. *Dragon Disciple*'s `track.bloodline.draconic` scaling at every level
    ///   even when casting skips L1/L5/L9 or binds `AllowUnboundNoOp`!).
    pub fn resolve_magic_track_scaling(
        &self,
        draft: &CharacterDraft,
        patched_trees: &BTreeMap<String, SlotTree>,
        extra_boosts: &BTreeMap<ScalingTrackId, Vec<TrackBoost>>,
    ) -> Result<BTreeMap<ScalingTrackId, ScalingTrackSnapshot>, Vec<DecisionValidationError>> {
        let active_tracks = self.active_magic_tracks(draft, patched_trees);
        let bound_slots = self.validate_magic_track_decisions(draft, patched_trees)?;
        let mut specs: BTreeMap<ScalingTrackId, ScalingTrackSpec> = BTreeMap::new();

        for ir in active_tracks.values() {
            specs
                .entry(ir.table_level_track.clone())
                .or_insert_with(|| ScalingTrackSpec::new(ir.table_level_track.clone()));
            specs
                .entry(ir.caster_level_track.clone())
                .or_insert_with(|| ScalingTrackSpec::new(ir.caster_level_track.clone()));
        }

        let mut startups_applied: BTreeSet<(ScalingTrackId, String)> = BTreeSet::new();
        for frame in &draft.advancement {
            for lane in &frame.lanes {
                let Some(tree) = self.lookup_slot_tree(&lane.class_id, patched_trees) else {
                    continue;
                };
                for (path, node) in &tree.nodes {
                    if node.unlock_level > lane.class_level {
                        continue;
                    }
                    match &node.payload {
                        SlotPayload::MagicTrack(spec) => {
                            let src = format!("class:{}", lane.class_id);
                            specs
                                .entry(spec.table_level_track.clone())
                                .or_insert_with(|| {
                                    ScalingTrackSpec::new(spec.table_level_track.clone())
                                })
                                .add_frame_rate(frame.character_level, src.clone(), Rational::ONE);
                            specs
                                .entry(spec.caster_level_track.clone())
                                .or_insert_with(|| {
                                    ScalingTrackSpec::new(spec.caster_level_track.clone())
                                })
                                .add_frame_rate(frame.character_level, src, Rational::ONE);
                        }
                        SlotPayload::ScalingTrackGrant(grant) => {
                            let entry = specs
                                .entry(grant.track_id.clone())
                                .or_insert_with(|| ScalingTrackSpec::new(grant.track_id.clone()));
                            let startup_key = (grant.track_id.clone(), path.as_str().to_string());
                            if startups_applied.insert(startup_key)
                                && grant.startup != Rational::ZERO
                            {
                                if let Some(sum) = entry.startup.checked_add(grant.startup) {
                                    entry.startup = sum;
                                }
                            }
                            entry.add_frame_rate(
                                frame.character_level,
                                format!("grant:{}:{}", lane.class_id, path),
                                grant.rate,
                            );
                        }
                        SlotPayload::DecisionSlot(slot_spec)
                            if query_references_magic_tracks(&slot_spec.domain_query) =>
                        {
                            if !slot_advances_at_class_level(tree, path, node, lane.class_level) {
                                continue;
                            }
                            let Some(Some(bound_key)) = bound_slots.get(path) else {
                                continue;
                            };
                            if let Some(target_ir) = active_tracks.get(bound_key) {
                                let src = format!("prestige:{}:{}", lane.class_id, path);
                                specs
                                    .entry(target_ir.table_level_track.clone())
                                    .or_insert_with(|| {
                                        ScalingTrackSpec::new(target_ir.table_level_track.clone())
                                    })
                                    .add_frame_rate(
                                        frame.character_level,
                                        src.clone(),
                                        Rational::ONE,
                                    );
                                specs
                                    .entry(target_ir.caster_level_track.clone())
                                    .or_insert_with(|| {
                                        ScalingTrackSpec::new(target_ir.caster_level_track.clone())
                                    })
                                    .add_frame_rate(frame.character_level, src, Rational::ONE);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        let character_hd = Rational::from_integer(i64::from(draft.total_level()));
        let active_nodes = BTreeSet::new();
        let mut snapshots = BTreeMap::new();
        for (track_id, spec) in specs {
            let boosts = extra_boosts
                .get(&track_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            snapshots.insert(track_id, spec.evaluate(boosts, character_hd, &active_nodes));
        }
        Ok(snapshots)
    }

    /// Strict child `magic_track` scoping: Wizard's 2 free level-up spellbook
    /// scribes are earned ONLY on actual `Wizard` class-level frames (`level >= 2`),
    /// never on prestige class frames that advance Wizard's `magic_track`.
    pub fn wizard_free_level_up_scribe_count(&self, draft: &CharacterDraft) -> u32 {
        let mut actual_wizard_levels = BTreeSet::new();
        for frame in &draft.advancement {
            for lane in &frame.lanes {
                if lane.class_id.eq_ignore_ascii_case("Wizard") && lane.class_level >= 2 {
                    actual_wizard_levels.insert(lane.class_level);
                }
            }
        }
        (actual_wizard_levels.len() as u32).saturating_mul(2)
    }

    fn lookup_slot_tree<'a>(
        &'a self,
        class_id: &str,
        patched_trees: &'a BTreeMap<String, SlotTree>,
    ) -> Option<&'a SlotTree> {
        patched_trees
            .get(class_id)
            .or_else(|| {
                patched_trees
                    .iter()
                    .find(|(k, tree)| {
                        k.eq_ignore_ascii_case(class_id)
                            || tree.class_id.eq_ignore_ascii_case(class_id)
                    })
                    .map(|(_, tree)| tree)
            })
            .or_else(|| self.pack.slot_tree_for_class(class_id))
    }

    fn class_has_magic_track_decision_slots(&self, class_id: &str) -> bool {
        self.pack.slot_tree_for_class(class_id).is_some_and(|tree| {
            tree.decision_slots()
                .iter()
                .any(|(_, spec)| query_references_magic_tracks(&spec.domain_query))
        })
    }

    fn hydrate_track_slot_pools(&self, class_id: &str, class_level: u32, ir: &mut MagicTrackIR) {
        if let PrepModel::ArcanistHybrid { cast_slots, .. } = &ir.prep_model {
            if !cast_slots.is_empty() {
                ir.slot_pools
                    .insert(SlotPoolKind::General, cast_slots.clone());
                return;
            }
        }
        if let Some(class_def) = self.class(class_id).or_else(|| self.class(&ir.track_key)) {
            let row = class_def.spell_slots.get(&class_level).or_else(|| {
                class_def
                    .spell_slots
                    .range(..=class_level)
                    .next_back()
                    .map(|(_, r)| r)
            });
            if let Some(row) = row {
                let mut general = BTreeMap::new();
                for (lvl, count) in row.iter().enumerate() {
                    if *count > 0 {
                        general.insert(lvl as u32, *count);
                    }
                }
                if !general.is_empty() {
                    ir.slot_pools.insert(SlotPoolKind::General, general);
                }
            }
        }
    }

    fn compute_track_max_accessible_spell_level(
        &self,
        ir: &MagicTrackIR,
        class_levels: &[ClassLevelSummary],
        stats: &BTreeMap<String, i32>,
    ) -> u32 {
        let ability_cap = stats
            .get(&ir.casting_ability)
            .copied()
            .map(|score| (score - 10).max(0) as u32);

        let table_max = if let Some(general) = ir.slot_pools.get(&SlotPoolKind::General) {
            general
                .iter()
                .filter(|(_, count)| **count > 0)
                .map(|(lvl, _)| *lvl)
                .max()
                .or(Some(0))
        } else {
            let class_def = self
                .class(&ir.track_key)
                .or_else(|| self.class(&ir.spell_list_id));
            if let Some(class_def) = class_def.filter(|c| !c.spell_slots.is_empty()) {
                let owner_level = class_levels
                    .iter()
                    .find(|cl| {
                        cl.class_id.eq_ignore_ascii_case(&ir.track_key)
                            || cl.class_id.eq_ignore_ascii_case(&ir.spell_list_id)
                    })
                    .map(|cl| cl.level)
                    .unwrap_or(0);
                class_def
                    .spell_slots
                    .get(&owner_level)
                    .and_then(|row| {
                        row.iter()
                            .enumerate()
                            .filter(|(_, count)| **count > 0)
                            .map(|(lvl, _)| lvl as u32)
                            .max()
                    })
                    .or(Some(0))
            } else {
                None
            }
        };

        let raw_max = table_max.unwrap_or(ir.max_spell_level);
        match ability_cap {
            Some(cap) => raw_max.min(cap),
            None => raw_max,
        }
    }

    fn collect_active_magic_decision_slots_by_owner(
        &self,
        draft: &CharacterDraft,
        patched_trees: &BTreeMap<String, SlotTree>,
    ) -> (
        BTreeMap<String, BTreeMap<SlotPath, DecisionSlotSpec>>,
        BTreeMap<SlotPath, String>,
    ) {
        let mut by_owner: BTreeMap<String, BTreeMap<SlotPath, DecisionSlotSpec>> = BTreeMap::new();
        let mut prep_filters = BTreeMap::new();
        for entry in effective_class_levels(&self.pack, draft) {
            if entry.level == 0 {
                continue;
            }
            let Some(tree) = self.lookup_slot_tree(&entry.class_id, patched_trees) else {
                continue;
            };
            for (path, node) in &tree.nodes {
                if node.unlock_level > entry.level {
                    continue;
                }
                if let SlotPayload::DecisionSlot(spec) = &node.payload {
                    if query_references_magic_tracks(&spec.domain_query) {
                        by_owner
                            .entry(entry.class_id.clone())
                            .or_default()
                            .insert(path.clone(), spec.clone());
                        if let Some(model_tag) =
                            parent_container_text_attr(tree, path, "required_prep_model")
                        {
                            prep_filters.insert(path.clone(), model_tag);
                        }
                    }
                }
            }
        }
        (by_owner, prep_filters)
    }

    fn apply_slot_tree_prestige_advancements(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        tracks: &mut BTreeMap<String, u32>,
        diagnostics: &mut Vec<String>,
    ) {
        let has_slot_tree_prc = class_levels.iter().any(|entry| {
            self.class(&entry.class_id)
                .is_none_or(|c| c.level_spellcaster_advance.is_empty())
                && self.class_has_magic_track_decision_slots(&entry.class_id)
        });
        if !has_slot_tree_prc {
            return;
        }
        let empty_patches = BTreeMap::new();
        let active_tracks = self.active_magic_tracks(draft, &empty_patches);
        let bound_slots = match self.validate_magic_track_decisions(draft, &empty_patches) {
            Ok(bound) => bound,
            Err(errs) => {
                for err in errs {
                    diagnostics.push(err.to_string());
                }
                return;
            }
        };

        for frame in &draft.advancement {
            for lane in &frame.lanes {
                if self
                    .class(&lane.class_id)
                    .is_some_and(|c| !c.level_spellcaster_advance.is_empty())
                {
                    continue;
                }
                let Some(tree) = self.pack.slot_tree_for_class(&lane.class_id) else {
                    continue;
                };
                for (path, node) in &tree.nodes {
                    if node.unlock_level > lane.class_level {
                        continue;
                    }
                    let SlotPayload::DecisionSlot(spec) = &node.payload else {
                        continue;
                    };
                    if !query_references_magic_tracks(&spec.domain_query)
                        || !slot_advances_at_class_level(tree, path, node, lane.class_level)
                    {
                        continue;
                    }
                    let Some(Some(bound_key)) = bound_slots.get(path) else {
                        continue;
                    };
                    let target_class_id = active_tracks
                        .get(bound_key)
                        .and_then(|ir| {
                            self.class(&ir.track_key)
                                .or_else(|| self.class(&ir.spell_list_id))
                                .map(|c| c.id.clone())
                        })
                        .or_else(|| self.class(bound_key).map(|c| c.id.clone()));
                    if let Some(cid) = target_class_id {
                        *tracks.entry(cid).or_default() += 1;
                    }
                }
            }
        }
    }
}

fn query_references_magic_tracks(query: &DomainQuery) -> bool {
    match query {
        DomainQuery::ActiveMagicTracks { .. } => true,
        DomainQuery::Intersection(items) | DomainQuery::Union(items) => {
            items.iter().any(query_references_magic_tracks)
        }
        DomainQuery::ExplicitSet { .. }
        | DomainQuery::EntityTagQuery { .. }
        | DomainQuery::FeaturePool { .. }
        | DomainQuery::ActiveClasses { .. } => false,
    }
}

fn prep_model_matches_tag(model: &PrepModel, expected_tag: &str) -> bool {
    let tag = expected_tag.trim().to_ascii_lowercase();
    matches!(
        (model, tag.as_str()),
        (PrepModel::SlotPrepared, "slot_prepared" | "prepared")
            | (
                PrepModel::SpontaneousKnown,
                "spontaneous_known" | "spontaneous"
            )
            | (
                PrepModel::ArcanistHybrid { .. },
                "arcanist_hybrid" | "hybrid"
            )
            | (
                PrepModel::PointOrFocusPool { .. },
                "point_or_focus_pool" | "pool"
            )
    )
}

fn parent_container_attrs<'a>(
    tree: &'a SlotTree,
    path: &SlotPath,
) -> Option<&'a BTreeMap<String, AttrValue>> {
    let parent = parent_path(path)?;
    match &tree.get(&parent)?.payload {
        SlotPayload::Container { attrs } => Some(attrs),
        _ => None,
    }
}

fn parent_container_text_attr(tree: &SlotTree, path: &SlotPath, key: &str) -> Option<String> {
    match parent_container_attrs(tree, path)?.get(key) {
        Some(AttrValue::Text(text)) => Some(text.clone()),
        _ => None,
    }
}

fn slot_advances_at_class_level(
    tree: &SlotTree,
    path: &SlotPath,
    node: &SlotNode,
    class_level: u32,
) -> bool {
    if class_level < node.unlock_level {
        return false;
    }
    let Some(attrs) = parent_container_attrs(tree, path) else {
        return true;
    };
    let level_tag = class_level.to_string();
    if let Some(AttrValue::Tags(advance_levels)) = attrs.get("advance_levels") {
        return advance_levels.contains(&level_tag);
    }
    if let Some(AttrValue::Tags(skip_levels)) = attrs.get("skip_levels") {
        return !skip_levels.contains(&level_tag);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::abstract_values::{BabGrade, ContainerKind, SaveGrade};
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::decisions::{DecisionRecord, RebindCadence};
    use pcgen_core::facet_mask::FacetMask;
    use pcgen_core::slot_algebra::{
        AlterDelta, ChassisSpec, MagicPowerSource, MagicTrackAlter, MagicTrackSpec, SaveGrades,
        ScalingTrackGrant,
    };
    use pcgen_core::{CastingType, CompiledRulePack, SpellPowerType};

    fn must_ok<T, E: std::fmt::Debug>(res: Result<T, E>, ctx: &str) -> T {
        match res {
            Ok(v) => v,
            Err(err) => panic!("{ctx}: {err:?}"),
        }
    }

    fn base_chassis(kind: ContainerKind, hd: u32) -> ChassisSpec {
        ChassisSpec::new(
            kind,
            hd,
            BabGrade::Medium,
            SaveGrades::new(SaveGrade::Poor, SaveGrade::Poor, SaveGrade::Good),
            2,
            FacetMask::SPELLCRAFT,
        )
    }

    fn add_base_caster_to_pack(
        pack: &mut CompiledRulePack,
        class_id: &str,
        slug: &str,
        power: MagicPowerSource,
        ability: &str,
        slots: Vec<(u32, Vec<u32>)>,
    ) {
        let mut cls = ClassDefinition::new(class_id, class_id);
        cls.spellcasting_ability = Some(ability.to_string());
        cls.casting_type = CastingType::Prepared;
        cls.spell_power = match power {
            MagicPowerSource::Divine => SpellPowerType::Divine,
            _ => SpellPowerType::Arcane,
        };
        let mut max_spell_level = 0u32;
        for (lvl, row) in slots {
            max_spell_level = max_spell_level.max(row.len().saturating_sub(1) as u32);
            cls.spell_slots.insert(lvl, row);
        }
        pack.classes.insert(class_id.to_string(), cls);

        let mut tree = SlotTree::new(class_id, base_chassis(ContainerKind::BaseClass, 8));
        must_ok(
            tree.insert_node(SlotNode::new(
                format!("features.{slug}"),
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            )),
            "insert caster container",
        );
        must_ok(
            tree.insert_node(SlotNode::new(
                format!("features.{slug}.magic"),
                1,
                SlotPayload::MagicTrack(MagicTrackSpec::new(
                    slug,
                    power,
                    PrepModel::SlotPrepared,
                    ability,
                    class_id,
                    max_spell_level.max(6),
                )),
            )),
            "insert caster magic track",
        );
        pack.slot_trees.insert(class_id.to_string(), tree);
    }

    fn add_dragon_disciple_to_pack(pack: &mut CompiledRulePack) {
        let mut dd_cls = ClassDefinition::new("Dragon Disciple", "Dragon Disciple");
        dd_cls.is_prestige = true;
        pack.classes.insert("Dragon Disciple".to_string(), dd_cls);

        let mut dd_tree = SlotTree::new(
            "Dragon Disciple",
            base_chassis(ContainerKind::PrestigeClass, 12),
        );
        must_ok(
            dd_tree.insert_node(SlotNode::new(
                "features.dragon_disciple",
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            )),
            "insert dd container",
        );
        must_ok(
            dd_tree.insert_node(SlotNode::new(
                "features.dragon_disciple.bloodline",
                1,
                SlotPayload::ScalingTrackGrant(ScalingTrackGrant::new(
                    ScalingTrackId::new("track.bloodline.draconic"),
                    Rational::ONE,
                    Rational::ZERO,
                )),
            )),
            "insert dd bloodline grant",
        );
        let mut dd_cast_attrs = BTreeMap::new();
        dd_cast_attrs.insert(
            "skip_levels".to_string(),
            AttrValue::Tags(BTreeSet::from([
                "1".to_string(),
                "5".to_string(),
                "9".to_string(),
            ])),
        );
        dd_cast_attrs.insert(
            "required_prep_model".to_string(),
            AttrValue::text("spontaneous_known"),
        );
        must_ok(
            dd_tree.insert_node(SlotNode::new(
                "features.dragon_disciple.casting",
                2,
                SlotPayload::Container {
                    attrs: dd_cast_attrs,
                },
            )),
            "insert dd casting container",
        );
        must_ok(
            dd_tree.insert_node(SlotNode::new(
                "features.dragon_disciple.casting.arcane_track",
                2,
                SlotPayload::DecisionSlot(DecisionSlotSpec {
                    rebind: RebindCadence::BuildPermanent,
                    domain_query: DomainQuery::ActiveMagicTracks {
                        power_filter: Some(MagicPowerSource::Arcane),
                        min_spell_level: Some(1),
                    },
                    distinct_from: BTreeSet::new(),
                    allow_unbound_noop: true,
                    daily_choice_lock: false,
                    concurrency_group: None,
                }),
            )),
            "insert dd arcane slot",
        );
        pack.slot_trees
            .insert("Dragon Disciple".to_string(), dd_tree);
    }

    fn add_mystic_theurge_to_pack(pack: &mut CompiledRulePack) {
        let mut mt_cls = ClassDefinition::new("Mystic Theurge", "Mystic Theurge");
        mt_cls.is_prestige = true;
        pack.classes.insert("Mystic Theurge".to_string(), mt_cls);

        let mut mt_tree = SlotTree::new(
            "Mystic Theurge",
            base_chassis(ContainerKind::PrestigeClass, 6),
        );
        must_ok(
            mt_tree.insert_node(SlotNode::new(
                "features.mystic_theurge",
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            )),
            "insert mt container",
        );
        let slot_a = SlotPath::new("features.mystic_theurge.track_a");
        let slot_b = SlotPath::new("features.mystic_theurge.track_b");
        must_ok(
            mt_tree.insert_node(SlotNode::new(
                slot_a.clone(),
                1,
                SlotPayload::DecisionSlot(DecisionSlotSpec {
                    rebind: RebindCadence::BuildPermanent,
                    domain_query: DomainQuery::ActiveMagicTracks {
                        power_filter: None,
                        min_spell_level: Some(2),
                    },
                    distinct_from: BTreeSet::from([slot_b.clone()]),
                    allow_unbound_noop: false,
                    daily_choice_lock: false,
                    concurrency_group: None,
                }),
            )),
            "insert mt slot_a",
        );
        must_ok(
            mt_tree.insert_node(SlotNode::new(
                slot_b,
                1,
                SlotPayload::DecisionSlot(DecisionSlotSpec {
                    rebind: RebindCadence::BuildPermanent,
                    domain_query: DomainQuery::ActiveMagicTracks {
                        power_filter: None,
                        min_spell_level: Some(2),
                    },
                    distinct_from: BTreeSet::from([slot_a]),
                    allow_unbound_noop: true,
                    daily_choice_lock: false,
                    concurrency_group: None,
                }),
            )),
            "insert mt slot_b",
        );
        pack.slot_trees
            .insert("Mystic Theurge".to_string(), mt_tree);
    }

    fn build_magus_and_prestige_pack() -> CompiledRulePack {
        let mut pack = CompiledRulePack::default();
        add_base_caster_to_pack(
            &mut pack,
            "Magus",
            "magus",
            MagicPowerSource::Arcane,
            "INT",
            vec![
                (1, vec![3, 1]),
                (2, vec![4, 2]),
                (3, vec![4, 3]),
                (4, vec![4, 3, 1]),
                (5, vec![4, 4, 2]),
                (6, vec![5, 4, 3]),
                (7, vec![5, 4, 3, 1]),
            ],
        );
        add_base_caster_to_pack(
            &mut pack,
            "Cleric",
            "cleric",
            MagicPowerSource::Divine,
            "WIS",
            vec![
                (1, vec![3, 1]),
                (2, vec![4, 2]),
                (3, vec![4, 2, 1]),
                (4, vec![5, 3, 2]),
            ],
        );
        add_base_caster_to_pack(
            &mut pack,
            "Wizard",
            "wizard",
            MagicPowerSource::Arcane,
            "INT",
            vec![
                (1, vec![3, 1]),
                (2, vec![4, 2]),
                (3, vec![4, 2, 1]),
                (4, vec![4, 3, 2]),
            ],
        );
        add_dragon_disciple_to_pack(&mut pack);
        add_mystic_theurge_to_pack(&mut pack);
        pack
    }

    #[test]
    fn eldritch_scion_alters_magus_and_enters_dragon_disciple_and_mystic_theurge() {
        let pack = build_magus_and_prestige_pack();
        let engine = Engine::new(pack);

        // Eldritch Scion patch mutates features.magus.magic in place: Prepared INT -> Spontaneous CHA.
        let eldritch_scion = SlotPatch::new("eldritch_scion").with_alter(
            "features.magus.magic",
            AlterDelta::magic_track(MagicTrackAlter {
                prep_model: Some(PrepModel::SpontaneousKnown),
                casting_ability: Some("CHA".to_string()),
                ..MagicTrackAlter::default()
            }),
        );
        let patched_magus = must_ok(
            engine.effective_class_slot_tree("Magus", &[eldritch_scion]),
            "apply eldritch scion patch",
        );
        let patched_trees = BTreeMap::from([("Magus".to_string(), patched_magus)]);

        // Build: Eldritch Scion Magus 4 / Cleric 3 / Dragon Disciple 4 / Mystic Theurge 1 (HD 12)
        let mut draft = CharacterDraft::default();
        draft.stats.insert("INT".to_string(), 10);
        draft.stats.insert("CHA".to_string(), 18);
        draft.stats.insert("WIS".to_string(), 16);
        for lvl in 1..=4 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Magus", lvl, 8, 0)],
            ));
        }
        for lvl in 1..=3 {
            draft.advancement.push(AdvancementFrame::new(
                4 + lvl,
                vec![AdvancementLane::primary("Cleric", lvl, 8, 0)],
            ));
        }
        for lvl in 1..=4 {
            draft.advancement.push(AdvancementFrame::new(
                7 + lvl,
                vec![AdvancementLane::primary("Dragon Disciple", lvl, 12, 0)],
            ));
        }
        draft.advancement.push(AdvancementFrame::new(
            12,
            vec![AdvancementLane::primary("Mystic Theurge", 1, 6, 0)],
        ));

        // Unpatched prepared Magus MUST fail Dragon Disciple's spontaneous arcane requirement!
        let mut bad_draft = draft.clone();
        bad_draft.decisions.push(DecisionRecord::permanent(
            "features.dragon_disciple.casting.arcane_track",
            9,
            "magus",
        ));
        bad_draft.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.track_a",
            12,
            "magus",
        ));
        bad_draft.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.track_b",
            12,
            "cleric",
        ));
        let unpatched_err = engine.validate_magic_track_decisions(&bad_draft, &BTreeMap::new());
        assert!(unpatched_err.is_err());

        // With Eldritch Scion patch: SAME decisions succeed with ZERO ReplaceSpellbook glue!
        let bound = must_ok(
            engine.validate_magic_track_decisions(&bad_draft, &patched_trees),
            "eldritch scion should satisfy both Dragon Disciple and Mystic Theurge",
        );
        assert_eq!(
            bound.get(&SlotPath::new(
                "features.dragon_disciple.casting.arcane_track"
            )),
            Some(&Some("magus".to_string()))
        );

        let scaling = must_ok(
            engine.resolve_magic_track_scaling(&bad_draft, &patched_trees, &BTreeMap::new()),
            "resolve split bloodline and magic track scaling",
        );
        // Magus 4 + DD L2,L3,L4 (+3; L1 skipped) + MT L1 (+1) = 8 effective table & caster levels!
        assert_eq!(
            scaling
                .get(&ScalingTrackId::magic_table_level("magus"))
                .map(|s| s.effective_floor),
            Some(8)
        );
        assert_eq!(
            scaling
                .get(&ScalingTrackId::magic_caster_level("magus"))
                .map(|s| s.effective_floor),
            Some(8)
        );
        // Cleric 3 + MT L1 (+1) = 4
        assert_eq!(
            scaling
                .get(&ScalingTrackId::magic_table_level("cleric"))
                .map(|s| s.effective_floor),
            Some(4)
        );
        // Dragon Disciple bloodline advances at ALL 4 levels (L1..=L4 = 4, split from casting's +3)!
        assert_eq!(
            scaling
                .get(&ScalingTrackId::new("track.bloodline.draconic"))
                .map(|s| s.effective_floor),
            Some(4)
        );
    }

    #[test]
    fn mystic_theurge_blocks_self_binding_allows_sla_noop_and_scopes_wizard_scribes() {
        let pack = build_magus_and_prestige_pack();
        let engine = Engine::new(pack);

        // Wizard 3 / Mystic Theurge 2
        let mut draft = CharacterDraft::default();
        draft.stats.insert("INT".to_string(), 18);
        for lvl in 1..=3 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Wizard", lvl, 6, 0)],
            ));
        }
        for lvl in 1..=2 {
            draft.advancement.push(AdvancementFrame::new(
                3 + lvl,
                vec![AdvancementLane::primary("Mystic Theurge", lvl, 6, 0)],
            ));
        }

        // Self-binding both Mystic Theurge slots to "wizard" MUST fail with DuplicateDistinctBinding.
        let mut self_bound = draft.clone();
        self_bound.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.track_a",
            4,
            "wizard",
        ));
        self_bound.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.track_b",
            4,
            "wizard",
        ));
        let errs = match engine.validate_magic_track_decisions(&self_bound, &BTreeMap::new()) {
            Ok(_) => panic!("expected distinct_from failure on dual-slot self-binding"),
            Err(errs) => errs,
        };
        assert!(errs.iter().any(|e| matches!(
            e,
            DecisionValidationError::DuplicateDistinctBinding { value, .. } if value == "wizard"
        )));

        // SLA early entry: track_a binds "wizard", track_b binds UnboundNoOp (allow_unbound_noop=true).
        let mut sla_entry = draft;
        sla_entry.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.track_a",
            4,
            "wizard",
        ));
        sla_entry.decisions.push(DecisionRecord::unbound_noop(
            "features.mystic_theurge.track_b",
            4,
        ));
        let scaling = must_ok(
            engine.resolve_magic_track_scaling(&sla_entry, &BTreeMap::new(), &BTreeMap::new()),
            "SLA early entry with AllowUnboundNoOp should succeed",
        );
        // Wizard 3 + Mystic Theurge 2 = 5 magic_track levels
        assert_eq!(
            scaling
                .get(&ScalingTrackId::magic_table_level("wizard"))
                .map(|s| s.effective_floor),
            Some(5)
        );
        // Strict child magic_track scoping: ONLY Wizard levels 2 and 3 grant free scribes (2 * 2 = 4),
        // NOT Mystic Theurge levels 1 and 2!
        assert_eq!(engine.wizard_free_level_up_scribe_count(&sla_entry), 4);
    }

    #[test]
    fn cantrips_unlimited_flag_follows_rule_lens() {
        let mut pack = CompiledRulePack::default();
        pack.rule_lenses
            .insert(pcgen_core::coords::LensId::new("dnd35"), RuleLens::dnd35());
        pack.rule_lenses.insert(
            pcgen_core::coords::LensId::new("pf1_core"),
            RuleLens::pf1_core(),
        );
        pack.default_lens_id = Some(pcgen_core::coords::LensId::new("dnd35"));
        let engine = Engine::new(pack);

        let mut draft = CharacterDraft::default();
        assert!(!engine.is_pf1_casting_rules(&draft));
        assert!(!engine.cantrips_are_unlimited(&draft));

        draft.active_lens_id = Some(pcgen_core::coords::LensId::new("pf1_core"));
        assert!(engine.is_pf1_casting_rules(&draft));
        assert!(engine.cantrips_are_unlimited(&draft));
    }

    #[test]
    fn prior_prestige_casting_levels_qualify_for_mystic_theurge_min_spell_level() {
        let mut pack = build_magus_and_prestige_pack();
        // Add Spontaneous Sorcerer: L1 -> 1st-level spells only; L4 -> 2nd-level spells!
        let mut sorc = ClassDefinition::new("Sorcerer", "Sorcerer");
        sorc.spellcasting_ability = Some("CHA".to_string());
        sorc.casting_type = CastingType::Spontaneous;
        sorc.spell_power = SpellPowerType::Arcane;
        sorc.spell_slots.insert(1, vec![4, 3]);
        sorc.spell_slots.insert(4, vec![6, 6, 3]);
        sorc.spell_slots.insert(5, vec![6, 6, 4]);
        pack.classes.insert("Sorcerer".to_string(), sorc);
        let mut sorc_tree = SlotTree::new("Sorcerer", base_chassis(ContainerKind::BaseClass, 6));
        must_ok(
            sorc_tree.insert_node(SlotNode::new(
                "features.sorcerer",
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            )),
            "insert sorcerer container",
        );
        must_ok(
            sorc_tree.insert_node(SlotNode::new(
                "features.sorcerer.magic",
                1,
                SlotPayload::MagicTrack(MagicTrackSpec::new(
                    "sorcerer",
                    MagicPowerSource::Arcane,
                    PrepModel::SpontaneousKnown,
                    "CHA",
                    "Sorcerer",
                    9,
                )),
            )),
            "insert sorcerer magic track",
        );
        pack.slot_trees.insert("Sorcerer".to_string(), sorc_tree);

        let engine = Engine::new(pack);

        // Sorcerer 1 / Cleric 3 / Dragon Disciple 4 (DD L2,L3,L4 advance Sorcerer -> eff. L4, 2nd-level spells)
        // entering Mystic Theurge 1 (`min_spell_level: Some(2)` on both tracks):
        let mut draft = CharacterDraft::default();
        draft.stats.insert("CHA".to_string(), 16);
        draft.stats.insert("WIS".to_string(), 16);
        draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Sorcerer", 1, 6, 0)],
        ));
        for lvl in 1..=3 {
            draft.advancement.push(AdvancementFrame::new(
                1 + lvl,
                vec![AdvancementLane::primary("Cleric", lvl, 8, 0)],
            ));
        }
        for lvl in 1..=4 {
            draft.advancement.push(AdvancementFrame::new(
                4 + lvl,
                vec![AdvancementLane::primary("Dragon Disciple", lvl, 12, 0)],
            ));
        }
        draft.advancement.push(AdvancementFrame::new(
            9,
            vec![AdvancementLane::primary("Mystic Theurge", 1, 6, 0)],
        ));
        draft.decisions.push(DecisionRecord::permanent(
            "features.dragon_disciple.casting.arcane_track",
            6,
            "sorcerer",
        ));
        draft.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.track_a",
            9,
            "sorcerer",
        ));
        draft.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.track_b",
            9,
            "cleric",
        ));

        let candidates = engine.active_magic_track_candidates(&draft, &BTreeMap::new());
        let sorc_cand = candidates.iter().find(|c| c.track_key == "sorcerer");
        assert_eq!(sorc_cand.map(|c| c.max_accessible_spell_level), Some(2));

        let bound = must_ok(
            engine.validate_magic_track_decisions(&draft, &BTreeMap::new()),
            "Sorcerer 1 / Dragon Disciple 4 must qualify for Mystic Theurge min_spell_level 2",
        );
        assert_eq!(
            bound.get(&SlotPath::new("features.mystic_theurge.track_a")),
            Some(&Some("sorcerer".to_string()))
        );

        // Negative control 1: Sorcerer 1 / Cleric 3 / Dragon Disciple 3 (only +2 -> effective Sorcerer 3,
        // still 1st-level spells) entering Mystic Theurge 1 MUST fail (MT cannot self-bootstrap).
        let mut dd3_draft = CharacterDraft::default();
        dd3_draft.stats.insert("CHA".to_string(), 16);
        dd3_draft.stats.insert("WIS".to_string(), 16);
        dd3_draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Sorcerer", 1, 6, 0)],
        ));
        for lvl in 1..=3 {
            dd3_draft.advancement.push(AdvancementFrame::new(
                1 + lvl,
                vec![AdvancementLane::primary("Cleric", lvl, 8, 0)],
            ));
        }
        for lvl in 1..=3 {
            dd3_draft.advancement.push(AdvancementFrame::new(
                4 + lvl,
                vec![AdvancementLane::primary("Dragon Disciple", lvl, 12, 0)],
            ));
        }
        dd3_draft.advancement.push(AdvancementFrame::new(
            8,
            vec![AdvancementLane::primary("Mystic Theurge", 1, 6, 0)],
        ));
        dd3_draft.decisions = draft.decisions.clone();
        assert!(engine
            .validate_magic_track_decisions(&dd3_draft, &BTreeMap::new())
            .is_err());

        // Negative control 2: Taking Mystic Theurge BEFORE Dragon Disciple cannot retroactively qualify
        // via future Dragon Disciple frames.
        let mut future_dd = CharacterDraft::default();
        future_dd.stats.insert("CHA".to_string(), 16);
        future_dd.stats.insert("WIS".to_string(), 16);
        future_dd.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Sorcerer", 1, 6, 0)],
        ));
        for lvl in 1..=3 {
            future_dd.advancement.push(AdvancementFrame::new(
                1 + lvl,
                vec![AdvancementLane::primary("Cleric", lvl, 8, 0)],
            ));
        }
        future_dd.advancement.push(AdvancementFrame::new(
            5,
            vec![AdvancementLane::primary("Mystic Theurge", 1, 6, 0)],
        ));
        for lvl in 1..=4 {
            future_dd.advancement.push(AdvancementFrame::new(
                5 + lvl,
                vec![AdvancementLane::primary("Dragon Disciple", lvl, 12, 0)],
            ));
        }
        future_dd.decisions = draft.decisions;
        assert!(engine
            .validate_magic_track_decisions(&future_dd, &BTreeMap::new())
            .is_err());
    }
}
