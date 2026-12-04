//! Equipment resolution, armor/shield totals, and base skill calculations.

use super::Engine;
use crate::draft::CharacterDraft;
use pcgen_core::domain::EquipmentDefinition;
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

    pub(super) fn skills(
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
                let mod_val = if draft.class_play.divine.necromancy.lich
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
}

pub(super) fn equipment_totals(equipment: &[EquipmentDefinition]) -> (i32, i32, Option<i32>, i32) {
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
