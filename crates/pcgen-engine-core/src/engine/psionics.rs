//! Psionic power points, manifester levels, and class-specific powers known.

use super::Engine;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use pcgen_core::psionics::PsionicClass;
use std::collections::BTreeMap;

pub(super) type PsionicMaps = (
    BTreeMap<String, i32>,
    BTreeMap<String, i32>,
    BTreeMap<String, Vec<String>>,
);

impl Engine {
    pub(super) fn psionics(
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
            if divine_mind && !crate::play_queries::divine_mind::active(draft) {
                power_points.insert(class_id.clone(), 0);
                manifester_levels.insert(class_id.clone(), 0);
                powers_known.insert(class_id.clone(), Vec::new());
                continue;
            }
            let psionic_meta = self.class_magic(class_id).and_then(|m| m.psionic.as_ref());
            let stat = self.psionic_key_stat(class_id, divine_mind, ardent, psionic_meta);
            let (total_pp, eff_ml) = self.compute_psionic_pp_and_ml(
                draft,
                class_id,
                *level,
                base_tracks.len(),
                divine_mind,
                ardent,
                psionic_meta,
                stat,
                stat_mods,
            );
            power_points.insert(class_id.clone(), total_pp);
            manifester_levels.insert(class_id.clone(), eff_ml);
            let known = self.psionic_class_powers_known(
                draft,
                class_id,
                *level,
                divine_mind,
                ardent,
                psionic_meta,
                stat,
            );
            powers_known.insert(class_id.clone(), known);
        }
        (power_points, manifester_levels, powers_known)
    }

    fn psionic_key_stat<'a>(
        &'a self,
        class_id: &str,
        divine_mind: bool,
        ardent: bool,
        psionic_meta: Option<&'a PsionicClass>,
    ) -> &'a str {
        if divine_mind || ardent {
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
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn compute_psionic_pp_and_ml(
        &self,
        draft: &CharacterDraft,
        class_id: &str,
        level: u32,
        track_count: usize,
        divine_mind: bool,
        ardent: bool,
        psionic_meta: Option<&PsionicClass>,
        stat: &str,
        stat_mods: &BTreeMap<String, i32>,
    ) -> (i32, i32) {
        let ability_mod = stat_mods.get(stat).copied().unwrap_or(0);
        // Mental Power raises Wisdom by two only for this class's bonus
        // power points: +1 ability modifier, not +2 to the actual score.
        let point_modifier = ability_mod
            + if divine_mind {
                crate::play_queries::divine_mind::mental_power_pp_modifier(draft)
            } else if ardent && crate::play_queries::ardent::mantle_granted(draft, "Mental Power") {
                1
            } else {
                0
            };
        let practiced = draft.abilities.iter().any(|(_, feat)| {
            feat.eq_ignore_ascii_case(&format!("Practiced Manifester ({class_id})"))
                || (feat.eq_ignore_ascii_case("Practiced Manifester") && track_count == 1)
        });
        let base_ml = if let Some(meta) = psionic_meta {
            level.saturating_sub(meta.manifester_level_offset) as i32
        } else if divine_mind {
            level.saturating_sub(4) as i32
        } else {
            level as i32
        };
        let eff_ml = if practiced && base_ml > 0 {
            (base_ml + 4).min(draft.total_level() as i32).max(base_ml)
        } else {
            base_ml
        };
        let base_pp = if let Some(meta) = psionic_meta {
            if let Some(&pp) = meta.power_points_by_level.get(&level.to_string()) {
                pp as i32
                    + if meta.bonus_pp_wild_talent && level > 0 {
                        2
                    } else {
                        0
                    }
            } else {
                pcgen_core::total_power_points(class_id, level, 0, 0)
            }
        } else {
            pcgen_core::total_power_points(class_id, level, 0, 0)
        };
        let bonus_pp = pcgen_core::ability_bonus_power_points(point_modifier, eff_ml as u32);
        (base_pp + bonus_pp, eff_ml)
    }

    #[allow(clippy::too_many_arguments)]
    fn psionic_class_powers_known(
        &self,
        draft: &CharacterDraft,
        class_id: &str,
        level: u32,
        divine_mind: bool,
        ardent: bool,
        psionic_meta: Option<&PsionicClass>,
        stat: &str,
    ) -> Vec<String> {
        let max_power_lvl = psionic_meta
            .and_then(|meta| {
                meta.max_power_level_by_level
                    .get(&level.to_string())
                    .copied()
            })
            .unwrap_or(level);
        let mut known = if class_id.eq_ignore_ascii_case("Erudite") {
            self.erudite_powers_known(draft, class_id, level, stat)
        } else if divine_mind {
            draft
                .divine_mind_powers
                .values()
                .filter(|record| record.acquisition_class_level <= level)
                .filter_map(|record| self.find_psionic_power(&record.power).map(|(_, name)| name))
                .collect()
        } else if ardent {
            draft
                .ardent_powers
                .values()
                .filter(|record| {
                    record.acquisition_class_level <= level
                        && record.character_level <= draft.total_level()
                })
                .map(|record| record.power_name.clone())
                .collect()
        } else if class_id.eq_ignore_ascii_case("Lurk") {
            lurk_powers_known(draft, level)
        } else {
            self.psionic_catalog_powers(class_id, level, max_power_lvl)
        };
        known.sort();
        known.dedup();
        known
    }

    fn psionic_catalog_powers(
        &self,
        class_id: &str,
        level: u32,
        max_power_lvl: u32,
    ) -> Vec<String> {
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
                            name.eq_ignore_ascii_case(class_id) && *power_level <= level
                        })
                })
                .map(|spell| spell.name.clone())
                .collect()
        }
    }

    fn erudite_powers_known(
        &self,
        draft: &CharacterDraft,
        class_id: &str,
        level: u32,
        stat: &str,
    ) -> Vec<String> {
        // CPsi's repertoire is learned individually. A Psion catalog entry is
        // eligibility evidence, not an automatic acquisition and never
        // authorization to convert an arcane spell.
        let maximum_power_level = level.div_ceil(2).min(9);
        draft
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
            .collect()
    }
}

fn lurk_powers_known(draft: &CharacterDraft, level: u32) -> Vec<String> {
    draft
        .class_play
        .psionics
        .lurk_powers
        .values()
        .filter(|record| {
            record.class_level <= level
                && record.character_level <= draft.total_level()
                && pcgen_core::lurk::power_level(&record.power) == Some(record.power_level)
                && record.power_level <= pcgen_core::lurk::maximum_power_level(record.class_level)
                && record.intelligence >= 10 + record.power_level as i32
                && !record.source.trim().is_empty()
        })
        .map(|record| record.power.clone())
        .collect()
}
