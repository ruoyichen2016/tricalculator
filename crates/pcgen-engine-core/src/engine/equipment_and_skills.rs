//! Equipment resolution, 3-branch `equip.{armor,shield,load}` topology,
//! `FacetMask(u64)` + 2D `(h, c)` lens-projected skills, and legacy 3.5e skill parity.

use super::Engine;
use crate::draft::CharacterDraft;
use crate::lens_eval::{
    lift_rank_for_model, LeafSkillState, LensEvaluator, OpenSubTrackKey, ProjectedSkillTable,
    SkillEvalContext, SkillModifier,
};
use pcgen_core::domain::EquipmentDefinition;
use pcgen_core::facet_mask::{CutSpec, FacetMask, OpenSubTrackKind};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::{resolve_horizon_lens, RuleLens, SkillRankModel};
use pcgen_core::stat_dag::{
    ArmorBranchSpec, ArmorCategory, EquipmentSnapshot, EquipmentTopology, LoadBranchSpec,
    LoadCategory, ShieldBranchSpec, ShieldKind,
};
use std::collections::{BTreeMap, BTreeSet};

impl Engine {
    pub fn resolve_equipment(
        &self,
        draft: &CharacterDraft,
        diagnostics: &mut Vec<String>,
    ) -> Vec<EquipmentDefinition> {
        let mut resolved: Vec<EquipmentDefinition> = draft
            .equipment
            .iter()
            .filter(|item| !crate::play_queries::druid_actions::equipment_is_melded(draft, item))
            .filter_map(|item| {
                let found = self.resolve_single_equipment_item(draft, item);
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

    fn resolve_single_equipment_item(
        &self,
        draft: &CharacterDraft,
        item: &str,
    ) -> Option<EquipmentDefinition> {
        let key_lower = item.to_ascii_lowercase();
        let customised = draft.equipment_base_items.get(&key_lower).cloned();
        let display = draft.equipment_display_names.get(&key_lower).cloned();
        let lookup = display
            .as_deref()
            .or(customised.as_deref())
            .unwrap_or(item)
            .trim();
        let mut definition = self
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
            .cloned()?;
        // Keep the customised display name so slot/AC output still identifies
        // the equipped item, but resolve the mechanical fields from the base item.
        if let Some(base) = &customised {
            definition.name = format!("{item} [{base}]");
        }
        let item_mods = definition.equipment_mods.clone();
        let draft_mods = draft
            .equipment_modifiers
            .get(&key_lower)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        self.apply_equipment_modifiers(&mut definition, item_mods.iter().chain(draft_mods.iter()));
        Some(definition)
    }

    fn apply_equipment_modifiers<'a>(
        &self,
        definition: &mut EquipmentDefinition,
        modifiers: impl Iterator<Item = &'a String>,
    ) {
        for modifier in modifiers {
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
                    definition.armor_bonus += mod_def.armor_bonus + mod_def.plus.unwrap_or(0);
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
                        if let Some(ref mut af) = definition.arcane_failure_percent {
                            *af = (*af as i32 + delta).clamp(0, 100) as u32;
                        }
                    }
                }
            }
        }
    }

    pub(super) fn skills_with_concentration_override(
        &self,
        draft: &CharacterDraft,
        stat_mods: &BTreeMap<String, i32>,
        armor_check_penalty: i32,
        concentration_ability_override: Option<&str>,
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
                let mod_val = if name.eq_ignore_ascii_case("Concentration") {
                    concentration_ability_override
                        .and_then(|stat| stat_mods.get(&stat.to_ascii_uppercase()).copied())
                        .unwrap_or(mod_val)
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

    /// Build the 3-branch [`EquipmentTopology`] (`equip.armor`, `equip.shield`,
    /// `equip.load`) plus active [`pcgen_core::weapon_modes::WieldTopology`] for `draft`,
    /// sourcing `base_land_speed` from `draft.race_id` (falling back to `30`).
    pub fn build_equipment_topology_for_draft(
        &self,
        draft: &CharacterDraft,
        equipment: &[EquipmentDefinition],
    ) -> EquipmentTopology {
        let base_land_speed = self.race_base_walk_speed(&draft.race_id);
        build_equipment_topology_with_speed(equipment, draft, base_land_speed)
    }

    /// Resolve equipped gear and evaluate the complete 3-branch [`EquipmentSnapshot`]
    /// (`equip.armor`, `equip.shield`, `equip.load`, effective ACP, Max-Dex, and speed).
    pub fn evaluate_equipment_topology(&self, draft: &CharacterDraft) -> EquipmentSnapshot {
        let mut diagnostics = Vec::new();
        let equipment = self.resolve_equipment(draft, &mut diagnostics);
        self.build_equipment_topology_for_draft(draft, &equipment)
            .evaluate()
    }

    fn race_base_walk_speed(&self, race_id: &str) -> i32 {
        self.race(race_id).map_or(30, |race| {
            race.movement
                .iter()
                .find(|(mode, _)| mode.eq_ignore_ascii_case("walk"))
                .map(|(_, &ft)| ft as i32)
                .filter(|&ft| ft > 0)
                .or_else(|| (race.speed_feet > 0).then_some(race.speed_feet))
                .unwrap_or(30)
        })
    }

    /// Build an edition-invariant [`LeafSkillState`] (`FacetMask(u64)` class-skill
    /// union + 2D `(h, c)` coordinates) from `draft` and `self.pack`'s lifted class skills.
    pub fn leaf_skill_state_from_draft(
        &self,
        draft: &CharacterDraft,
        rank_model: SkillRankModel,
    ) -> LeafSkillState {
        let mut state = LeafSkillState::new();

        for frame in &draft.advancement {
            for lane in &frame.lanes {
                if let Some(mask) = self.lifted_class_skill_mask(&lane.class_id) {
                    state.grant_class_skills(mask);
                }
                if let Some(class_def) = self.class(&lane.class_id) {
                    for skill_name in &class_def.class_skills {
                        let (mask, sub_track) = skill_name_to_facet_and_subtrack(skill_name);
                        state.grant_class_skills(mask);
                        if let Some(key) = sub_track {
                            state.grant_sub_track_class_skill(key);
                        }
                    }
                }
            }
        }

        for (name, &ranks) in &draft.skills {
            if !ranks.is_finite() || ranks < 0.0 || ranks > i32::MAX as f64 - 10_000.0 {
                continue;
            }
            let Some(rat_ranks) = f64_ranks_to_rational(ranks) else {
                continue;
            };
            let (mask, sub_track) = skill_name_to_facet_and_subtrack(name);
            let coord = lift_rank_for_model(rat_ranks, rank_model);
            if let Some(key) = sub_track {
                state.set_sub_track_coord(key, coord);
                if !mask.is_empty() {
                    merge_max_leaf_coord(&mut state, mask, coord);
                }
            } else if !mask.is_empty() {
                state.set_leaf_coord(mask, coord);
            }
        }

        state
    }

    /// Project `draft`'s leaf `(h, c)` skill state through an explicit [`RuleLens`] and
    /// [`CutSpec`] using the 1-cycle `FacetMask(u64)` evaluator.
    pub fn evaluate_skills_under_lens(
        &self,
        draft: &CharacterDraft,
        lens: &RuleLens,
        cut: &CutSpec,
        ctx: &SkillEvalContext,
        skill_modifiers: &[SkillModifier],
    ) -> ProjectedSkillTable {
        let state = self.leaf_skill_state_from_draft(draft, lens.frame.skill_rank_model);
        LensEvaluator::new(lens.clone()).project_skills(
            cut,
            &state,
            skill_modifiers,
            ctx.ability_mods.clone(),
            ctx.armor_check_penalty,
        )
    }

    /// Project `draft`'s skills under its effective active [`RuleLens`] and the
    /// corresponding [`CutSpec`] loaded on `self.pack`.
    pub fn evaluate_skills_for_active_lens(
        &self,
        draft: &CharacterDraft,
        stat_mods: &BTreeMap<String, i32>,
        armor_check_penalty: i32,
        skill_modifiers: &[SkillModifier],
    ) -> Option<ProjectedSkillTable> {
        let base_lens = draft
            .active_lens_id
            .as_ref()
            .and_then(|id| self.pack.rule_lenses.get(id).cloned())
            .unwrap_or_else(|| self.pack.active_rule_lens());
        let effective_horizon =
            resolve_horizon_lens(&base_lens.horizon, draft.horizon_lens.as_ref()).clone();
        let lens = RuleLens {
            id: base_lens.id,
            frame: base_lens.frame,
            horizon: effective_horizon,
        };
        let cut = self.pack.cut_spec_for_lens(&lens)?;
        let ctx = SkillEvalContext {
            rank_model: lens.frame.skill_rank_model,
            ability_mods: stat_mods.clone(),
            armor_check_penalty,
        };
        Some(self.evaluate_skills_under_lens(draft, &lens, cut, &ctx, skill_modifiers))
    }

    fn lifted_class_skill_mask(&self, class_id: &str) -> Option<FacetMask> {
        self.pack
            .lifted_class_skills
            .get(class_id)
            .copied()
            .or_else(|| {
                self.pack
                    .lifted_class_skills
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(class_id))
                    .map(|(_, &mask)| mask)
            })
    }
}

/// Partition equipped items into the 3-branch [`EquipmentTopology`] (`equip.armor`,
/// `equip.shield`, `equip.load`) alongside `draft.wield_topology` and Armor Training,
/// using a default base land speed of `30` ft.
pub fn build_equipment_topology(
    equipment: &[EquipmentDefinition],
    draft: &CharacterDraft,
) -> EquipmentTopology {
    build_equipment_topology_with_speed(equipment, draft, 30)
}

/// Partition equipped items into the 3-branch [`EquipmentTopology`] using an
/// explicit `base_land_speed` (e.g. `20` ft for Dwarf/Halfling, `30` ft for Human).
pub fn build_equipment_topology_with_speed(
    equipment: &[EquipmentDefinition],
    draft: &CharacterDraft,
    base_land_speed: i32,
) -> EquipmentTopology {
    let mut armor = ArmorBranchSpec::default();
    let mut shield = ShieldBranchSpec::default();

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
        let name_lower = item.name.to_ascii_lowercase();

        if tags.contains("shield") || proficiency.starts_with("shield") {
            let inferred_kind = infer_shield_kind(&tags, &proficiency, &name_lower);
            if inferred_kind > shield.kind {
                shield.kind = inferred_kind;
            }
            shield.base_ac = shield.base_ac.saturating_add(item.armor_bonus);
            shield.base_acp = shield.base_acp.saturating_add(item.armor_check_penalty);
            if let Some(cap) = item.max_dex_bonus {
                shield.base_max_dex = Some(shield.base_max_dex.map_or(cap, |cur| cur.min(cap)));
            }
        } else if tags.contains("armor") || proficiency.starts_with("armor") {
            let inferred_cat = infer_armor_category(&tags, &proficiency, &name_lower);
            if inferred_cat > armor.category {
                armor.category = inferred_cat;
            }
            armor.base_ac = armor.base_ac.saturating_add(item.armor_bonus);
            armor.base_acp = armor.base_acp.saturating_add(item.armor_check_penalty);
            if let Some(cap) = item.max_dex_bonus {
                armor.base_max_dex = Some(armor.base_max_dex.map_or(cap, |cur| cur.min(cap)));
            }
        }
    }

    let armor_training = detect_armor_training_rank(draft);
    if armor_training > 0 {
        armor.acp_reduction = armor_training;
        armor.max_dex_increase = armor_training;
        if (armor.category == ArmorCategory::Medium && armor_training >= 1)
            || (armor.category == ArmorCategory::Heavy && armor_training >= 2)
        {
            armor.ignore_speed_penalty = true;
        }
    }

    let (load_category, ignores_load_slowing, ignores_armor_slowing) = draft
        .class_play
        .combat
        .land_movement
        .as_ref()
        .map(|ctx| {
            let load = match ctx.load {
                pcgen_core::movement::LoadCategory::Light => LoadCategory::Light,
                pcgen_core::movement::LoadCategory::Medium => LoadCategory::Medium,
                pcgen_core::movement::LoadCategory::Heavy => LoadCategory::Heavy,
                pcgen_core::movement::LoadCategory::Overloaded => LoadCategory::Overloaded,
            };
            (load, ctx.ignores_load_slowing, ctx.ignores_armor_slowing)
        })
        .unwrap_or((LoadCategory::Light, false, false));

    if ignores_armor_slowing {
        armor.ignore_speed_penalty = true;
    }

    EquipmentTopology {
        armor,
        shield,
        load: LoadBranchSpec {
            category: load_category,
            ignore_speed_penalty: ignores_load_slowing,
        },
        base_land_speed,
        wield_topology: draft.wield_topology,
    }
}

/// Evaluate the complete 3-branch [`EquipmentSnapshot`] (`equip.armor`, `equip.shield`,
/// `equip.load`) for `equipment` and `draft`.
pub fn evaluate_equipment_topology(
    equipment: &[EquipmentDefinition],
    draft: &CharacterDraft,
) -> EquipmentSnapshot {
    build_equipment_topology(equipment, draft).evaluate()
}

pub(super) fn equipment_totals_with_topology(
    equipment: &[EquipmentDefinition],
    draft: &CharacterDraft,
) -> (i32, i32, Option<i32>, i32) {
    let topology = build_equipment_topology(equipment, draft);
    let armor_snap = topology.armor.resolve();
    let shield_snap = topology.shield.resolve(topology.wield_topology);

    let mut max_dex = min_opt(armor_snap.effective_max_dex, shield_snap.effective_max_dex);
    let mut other_acp = 0i32;

    // Preserve any max_dex_bonus or armor_check_penalty attached to non-armor,
    // non-shield items for strict 3.5e legacy parity.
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
        let is_armor_or_shield = tags.contains("shield")
            || proficiency.starts_with("shield")
            || tags.contains("armor")
            || proficiency.starts_with("armor");
        if !is_armor_or_shield {
            max_dex = min_opt(max_dex, item.max_dex_bonus);
            other_acp = other_acp.saturating_add(item.armor_check_penalty);
        }
    }

    let total_acp = armor_snap
        .effective_acp
        .saturating_add(shield_snap.effective_acp)
        .saturating_add(other_acp);
    (
        armor_snap.ac_total,
        shield_snap.ac_total,
        max_dex,
        total_acp,
    )
}

/// Map a tabletop skill name (including PF1 composite names and parenthesized
/// open sub-tracks such as `Craft (Alchemy)` or `Knowledge (Arcana)`) to its
/// canonical [`FacetMask`] and optional [`OpenSubTrackKey`].
pub fn skill_name_to_facet_and_subtrack(name: &str) -> (FacetMask, Option<OpenSubTrackKey>) {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return (FacetMask::EMPTY, None);
    }

    if let Some((family_raw, specialty_raw)) = split_parenthesized_subtrack(trimmed) {
        let family = normalize_skill_token(family_raw);
        let specialty = specialty_raw.trim();
        match family.as_str() {
            "craft" => {
                return (
                    FacetMask::CRAFT,
                    Some(OpenSubTrackKey::new(OpenSubTrackKind::Craft, specialty)),
                );
            }
            "perform" => {
                return (
                    FacetMask::PERFORM,
                    Some(OpenSubTrackKey::new(OpenSubTrackKind::Perform, specialty)),
                );
            }
            "profession" => {
                return (
                    FacetMask::PROFESSION,
                    Some(OpenSubTrackKey::new(
                        OpenSubTrackKind::Profession,
                        specialty,
                    )),
                );
            }
            "knowledge" => {
                let mask = knowledge_specialty_mask(specialty);
                let sub = if mask == FacetMask::KNOWLEDGE_OTHER {
                    Some(OpenSubTrackKey::new(OpenSubTrackKind::Knowledge, specialty))
                } else {
                    None
                };
                return (mask, sub);
            }
            _ => {}
        }
    }

    let normalized = normalize_skill_token(trimmed);
    if let Some(mask) = FacetMask::from_canonical_name(&normalized) {
        return (mask, None);
    }
    let mask = match normalized.as_str() {
        "acrobatics" => FacetMask::ACROBATICS,
        "perception" => FacetMask::PERCEPTION,
        "stealth" => FacetMask::STEALTH,
        "linguistics" => FacetMask::LINGUISTICS,
        "knowledge_architecture_and_engineering" => FacetMask::KNOWLEDGE_ENGINEERING,
        "knowledge_the_planes" => FacetMask::KNOWLEDGE_PLANES,
        "knowledge_nobility_and_royalty" => FacetMask::KNOWLEDGE_NOBILITY,
        _ => FacetMask::EMPTY,
    };
    (mask, None)
}

fn knowledge_specialty_mask(specialty: &str) -> FacetMask {
    match normalize_skill_token(specialty).as_str() {
        "arcana" => FacetMask::KNOWLEDGE_ARCANA,
        "dungeoneering" => FacetMask::KNOWLEDGE_DUNGEONEERING,
        "engineering" | "architecture_and_engineering" => FacetMask::KNOWLEDGE_ENGINEERING,
        "geography" => FacetMask::KNOWLEDGE_GEOGRAPHY,
        "history" => FacetMask::KNOWLEDGE_HISTORY,
        "local" => FacetMask::KNOWLEDGE_LOCAL,
        "nature" => FacetMask::KNOWLEDGE_NATURE,
        "nobility" | "nobility_and_royalty" => FacetMask::KNOWLEDGE_NOBILITY,
        "planes" | "the_planes" => FacetMask::KNOWLEDGE_PLANES,
        "religion" => FacetMask::KNOWLEDGE_RELIGION,
        "psionics" => FacetMask::KNOWLEDGE_PSIONICS,
        _ => FacetMask::KNOWLEDGE_OTHER,
    }
}

fn split_parenthesized_subtrack(name: &str) -> Option<(&str, &str)> {
    let open = name.find('(')?;
    let close = name.rfind(')')?;
    if close <= open + 1 {
        return None;
    }
    let family = name[..open].trim();
    let specialty = name[open + 1..close].trim();
    if family.is_empty() || specialty.is_empty() {
        return None;
    }
    Some((family, specialty))
}

fn normalize_skill_token(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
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

fn f64_ranks_to_rational(ranks: f64) -> Option<Rational> {
    let doubled = (ranks * 2.0).round();
    if !doubled.is_finite() || doubled < 0.0 || doubled > i64::MAX as f64 {
        return None;
    }
    Rational::new(doubled as i64, 2).ok()
}

fn merge_max_leaf_coord(
    state: &mut LeafSkillState,
    mask: FacetMask,
    coord: pcgen_core::coords::SkillCoord,
) {
    let mut bits = mask.bits();
    while bits != 0 {
        let idx = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let existing = state.leaf_coords[idx];
        if coord.project_35() > existing.project_35()
            || (coord.project_35() == existing.project_35() && coord.c > existing.c)
        {
            state.leaf_coords[idx] = coord;
        }
    }
}

fn infer_armor_category(tags: &BTreeSet<String>, proficiency: &str, name: &str) -> ArmorCategory {
    if tags.contains("heavy") || proficiency.contains("heavy") || name.contains("full plate") {
        ArmorCategory::Heavy
    } else if tags.contains("medium") || proficiency.contains("medium") {
        ArmorCategory::Medium
    } else {
        ArmorCategory::Light
    }
}

fn infer_shield_kind(tags: &BTreeSet<String>, proficiency: &str, name: &str) -> ShieldKind {
    if tags.contains("tower") || proficiency.contains("tower") || name.contains("tower") {
        ShieldKind::Tower
    } else if tags.contains("buckler")
        || proficiency.contains("buckler")
        || name.contains("buckler")
    {
        ShieldKind::Buckler
    } else if tags.contains("heavy") || proficiency.contains("heavy") || name.contains("heavy") {
        ShieldKind::Heavy
    } else {
        ShieldKind::Light
    }
}

fn detect_armor_training_rank(draft: &CharacterDraft) -> i32 {
    let mut rank = 0i32;
    for (_, key) in &draft.abilities {
        rank = rank.max(parse_armor_training_label(key));
    }
    for record in &draft.decisions {
        for id in record.binding.values() {
            rank = rank.max(parse_armor_training_label(id));
        }
    }
    rank
}

fn parse_armor_training_label(raw: &str) -> i32 {
    let norm = normalize_skill_token(raw);
    let Some(suffix) = norm
        .strip_prefix("armor_training")
        .or_else(|| norm.rsplit_once("armor_training").map(|(_, rest)| rest))
    else {
        return 0;
    };
    let trimmed = suffix.trim_start_matches('_');
    if trimmed.is_empty() {
        1
    } else {
        trimmed.parse::<i32>().unwrap_or(1).clamp(0, 4)
    }
}

const fn min_opt(a: Option<i32>, b: Option<i32>) -> Option<i32> {
    match (a, b) {
        (Some(x), Some(y)) => {
            if x < y {
                Some(x)
            } else {
                Some(y)
            }
        }
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::coords::CutId;
    use pcgen_core::facet_mask::CutSkillEntry;
    use pcgen_core::weapon_modes::WieldTopology;
    use pcgen_core::CompiledRulePack;

    fn sample_pf1_cut() -> CutSpec {
        CutSpec {
            id: CutId::new("pf1_core"),
            name: "PF1 Core Sample".to_string(),
            skills: vec![
                CutSkillEntry {
                    id: "acrobatics".to_string(),
                    name: "Acrobatics".to_string(),
                    mask: FacetMask::ACROBATICS,
                    key_ability: "DEX".to_string(),
                    armor_check_penalty: true,
                    trained_only: false,
                    sub_track: None,
                },
                CutSkillEntry {
                    id: "perception".to_string(),
                    name: "Perception".to_string(),
                    mask: FacetMask::PERCEPTION,
                    key_ability: "WIS".to_string(),
                    armor_check_penalty: false,
                    trained_only: false,
                    sub_track: None,
                },
            ],
        }
    }

    #[test]
    fn facet_mask_skills_project_pf1_class_bonus_and_situational_ring_of_jumping() {
        let mut pack = CompiledRulePack::default();
        pack.lifted_class_skills.insert(
            "Rogue".to_string(),
            FacetMask::ACROBATICS | FacetMask::PERCEPTION,
        );
        let engine = Engine::new(pack);

        let mut draft = CharacterDraft::default();
        draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Rogue", 1, 6, 0)],
        ));
        draft.skills.insert("Jump".to_string(), 1.0);
        draft.skills.insert("Spot".to_string(), 1.0);

        let cut = sample_pf1_cut();
        let lens = RuleLens::pf1_core();
        let ctx = SkillEvalContext {
            rank_model: SkillRankModel::Pf1ClassBonus,
            ability_mods: BTreeMap::from([("DEX".to_string(), 3), ("WIS".to_string(), 2)]),
            armor_check_penalty: -1,
        };
        let modifiers = vec![
            SkillModifier::new(
                "item:ring_of_jumping",
                FacetMask::JUMP,
                Some("competence".to_string()),
                5,
            ),
            SkillModifier::new(
                "race:elf_keen_senses",
                FacetMask::PERCEPTION,
                Some("racial".to_string()),
                2,
            ),
        ];

        let table = engine.evaluate_skills_under_lens(&draft, &lens, &cut, &ctx, &modifiers);
        let acro = match table.find("acrobatics") {
            Some(s) => s,
            None => panic!("expected acrobatics entry"),
        };
        assert!(acro.is_class_skill);
        // PF1 1 rank + 3 class skill = 4 rank_bonus, +3 DEX, -1 ACP = 6 unconditional
        assert_eq!(acro.rank_bonus, 4);
        assert_eq!(acro.total_check_bonus, 6);
        assert_eq!(acro.display_label(), "Acrobatics [Jump +5]");
        assert_eq!(acro.total_for_facet(FacetMask::JUMP), 11);
        assert_eq!(acro.total_for_facet(FacetMask::TUMBLE), 6);

        let perc = match table.find("perception") {
            Some(s) => s,
            None => panic!("expected perception entry"),
        };
        assert!(perc.is_class_skill);
        // 1 rank + 3 class skill + 2 WIS + 2 Elf Keen Senses (unconditional) = 8
        assert_eq!(perc.total_check_bonus, 8);
        assert!(perc.situational_modifiers.is_empty());
    }

    #[test]
    fn three_branch_equipment_isolates_armor_training_and_respects_wield_topology() {
        let mut full_plate = EquipmentDefinition::new("full_plate", "Full Plate");
        full_plate.armor_bonus = 9;
        full_plate.max_dex_bonus = Some(1);
        full_plate.armor_check_penalty = -6;
        full_plate.type_tags = vec!["Armor".to_string(), "Heavy".to_string()];

        let mut tower_shield = EquipmentDefinition::new("tower_shield", "Tower Shield");
        tower_shield.armor_bonus = 4;
        tower_shield.max_dex_bonus = Some(2);
        tower_shield.armor_check_penalty = -10;
        tower_shield.type_tags = vec!["Shield".to_string(), "Tower".to_string()];

        let mut buckler = EquipmentDefinition::new("buckler", "Buckler");
        buckler.armor_bonus = 1;
        buckler.max_dex_bonus = None;
        buckler.armor_check_penalty = -1;
        buckler.type_tags = vec!["Shield".to_string(), "Buckler".to_string()];

        let mut fighter = CharacterDraft::default();
        fighter
            .abilities
            .push(("Class Feature".to_string(), "Armor Training 2".to_string()));
        fighter.class_play.combat.land_movement = Some(pcgen_core::movement::LandMovementContext {
            load: pcgen_core::movement::LoadCategory::Medium,
            standard_reduced_speed: None,
            effective_armor_override: None,
            ignores_armor_slowing: false,
            ignores_load_slowing: false,
            other_speed_cap: None,
        });

        let snap = evaluate_equipment_topology(&[full_plate, tower_shield], &fighter);
        // Armor Training 2 modifies ONLY equip.armor (-6+2=-4 ACP, max_dex 1+2=3)
        assert_eq!(snap.armor.effective_acp, -4);
        assert_eq!(snap.armor.effective_max_dex, Some(3));
        assert!(!snap.armor.slows_speed);
        // Shield and Load branches remain completely uncontaminated!
        assert_eq!(snap.shield.effective_acp, -10);
        assert_eq!(snap.shield.effective_max_dex, Some(2));
        assert_eq!(snap.shield.tower_attack_penalty, -2);
        assert_eq!(snap.load.effective_acp, -3);
        assert_eq!(snap.effective_max_dex, Some(2));
        assert_eq!(snap.effective_acp, -14);
        assert_eq!(snap.effective_speed, 20);

        // BucklerSharedHand suppresses shield AC while preserving shield ACP
        let mut buckler_draft = CharacterDraft {
            wield_topology: WieldTopology::BucklerSharedHand {
                suppress_shield_ac_until_next_turn: true,
                unhindering: false,
            },
            ..CharacterDraft::default()
        };
        let (armor_ac, shield_ac, _max_dex, acp) =
            equipment_totals_with_topology(std::slice::from_ref(&buckler), &buckler_draft);
        assert_eq!(armor_ac, 0);
        assert_eq!(shield_ac, 0);
        assert_eq!(acp, -1);

        // Unhindering Shield retains buckler AC!
        buckler_draft.wield_topology = WieldTopology::BucklerSharedHand {
            suppress_shield_ac_until_next_turn: false,
            unhindering: true,
        };
        let (_, retained_shield_ac, _, retained_acp) =
            equipment_totals_with_topology(&[buckler], &buckler_draft);
        assert_eq!(retained_shield_ac, 1);
        assert_eq!(retained_acp, -1);
    }

    #[test]
    fn standard_knowledge_skills_project_ranks_across_dnd35_pf1_core_and_pf1_unchained() {
        let mut pack = CompiledRulePack::default();
        pack.lifted_class_skills.insert(
            "Wizard".to_string(),
            FacetMask::KNOWLEDGE_ARCANA | FacetMask::SPELLCRAFT,
        );
        let engine = Engine::new(pack);

        let mut draft = CharacterDraft::default();
        draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Wizard", 1, 4, 0)],
        ));
        draft.skills.insert("Knowledge (Arcana)".to_string(), 4.0);

        // 1. D&D 3.5e cut (dedicated Knowledge (Arcana) entry, sub_track = None)
        let dnd35_cut = CutSpec {
            id: CutId::new("dnd35"),
            name: "D&D 3.5e".to_string(),
            skills: vec![CutSkillEntry {
                id: "knowledge_arcana".to_string(),
                name: "Knowledge (Arcana)".to_string(),
                mask: FacetMask::KNOWLEDGE_ARCANA,
                key_ability: "INT".to_string(),
                armor_check_penalty: false,
                trained_only: true,
                sub_track: None,
            }],
        };
        let ctx_35 = SkillEvalContext {
            rank_model: SkillRankModel::Dnd35QuadFirst,
            ability_mods: BTreeMap::from([("INT".to_string(), 3)]),
            armor_check_penalty: 0,
        };
        let table_35 =
            engine.evaluate_skills_under_lens(&draft, &RuleLens::dnd35(), &dnd35_cut, &ctx_35, &[]);
        let ka_35 = match table_35.find("knowledge_arcana") {
            Some(s) => s,
            None => panic!("expected knowledge_arcana in dnd35 cut"),
        };
        assert!(ka_35.is_trained);
        assert!(ka_35.is_usable);
        assert_eq!(ka_35.rank_bonus, 4);
        assert_eq!(ka_35.total_check_bonus, 7);

        // 2. PF1 Core cut (1 rank + 3 class skill = 4 rank_bonus + 3 INT = 7)
        draft.skills.insert("Knowledge (Arcana)".to_string(), 1.0);
        let ctx_pf1 = SkillEvalContext {
            rank_model: SkillRankModel::Pf1ClassBonus,
            ability_mods: BTreeMap::from([("INT".to_string(), 3)]),
            armor_check_penalty: 0,
        };
        let table_pf1 = engine.evaluate_skills_under_lens(
            &draft,
            &RuleLens::pf1_core(),
            &dnd35_cut,
            &ctx_pf1,
            &[],
        );
        let ka_pf1 = match table_pf1.find("knowledge_arcana") {
            Some(s) => s,
            None => panic!("expected knowledge_arcana in pf1_core cut"),
        };
        assert!(ka_pf1.is_class_skill);
        assert!(ka_pf1.is_trained);
        assert_eq!(ka_pf1.rank_bonus, 4);
        assert_eq!(ka_pf1.total_check_bonus, 7);

        // 3. PF1 Unchained consolidated `spellcraft` (KNOWLEDGE_ARCANA | SPELLCRAFT | UMD)
        let unchained_cut = CutSpec {
            id: CutId::new("pf1_unchained"),
            name: "PF1 Unchained".to_string(),
            skills: vec![CutSkillEntry {
                id: "spellcraft".to_string(),
                name: "Spellcraft".to_string(),
                mask: FacetMask::KNOWLEDGE_ARCANA
                    | FacetMask::SPELLCRAFT
                    | FacetMask::USE_MAGIC_DEVICE,
                key_ability: "INT".to_string(),
                armor_check_penalty: false,
                trained_only: true,
                sub_track: None,
            }],
        };
        let table_unchained = engine.evaluate_skills_under_lens(
            &draft,
            &RuleLens::pf1_unchained(),
            &unchained_cut,
            &ctx_pf1,
            &[],
        );
        let sc_unchained = match table_unchained.find("spellcraft") {
            Some(s) => s,
            None => panic!("expected spellcraft in pf1_unchained cut"),
        };
        assert!(sc_unchained.is_class_skill);
        assert!(sc_unchained.is_trained);
        assert_eq!(sc_unchained.rank_bonus, 4);
        assert_eq!(sc_unchained.total_check_bonus, 7);
    }

    #[test]
    fn equipment_topology_sources_base_land_speed_from_character_race() {
        let mut pack = CompiledRulePack::default();
        let mut halfling = pcgen_core::domain::RaceDefinition::new("Halfling", "Halfling");
        halfling.speed_feet = 20;
        pack.races.insert("Halfling".to_string(), halfling);
        let engine = Engine::new(pack);

        let mut draft = CharacterDraft {
            race_id: "Halfling".to_string(),
            ..CharacterDraft::default()
        };
        draft.class_play.combat.land_movement = Some(pcgen_core::movement::LandMovementContext {
            load: pcgen_core::movement::LoadCategory::Medium,
            standard_reduced_speed: None,
            effective_armor_override: None,
            ignores_armor_slowing: false,
            ignores_load_slowing: false,
            other_speed_cap: None,
        });

        let topo = engine.build_equipment_topology_for_draft(&draft, &[]);
        assert_eq!(topo.base_land_speed, 20);
        // 20 ft base speed under Medium Load reduces to 15 ft (NOT 20 ft from hardcoded 30 ft!)
        let snap = engine.evaluate_equipment_topology(&draft);
        assert_eq!(snap.effective_speed, 15);
    }
}
