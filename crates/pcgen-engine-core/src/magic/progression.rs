use super::metadata::{class_magic, find_class};
use crate::{CharacterDraft, ClassLevelSummary};
use pcgen_core::{CastingType, ClassDefinition, CompiledRulePack, SpellPowerType};
use std::collections::BTreeMap;

fn matches_advance_kind(raw_kind: &str, target: &ClassDefinition) -> bool {
    let upper = raw_kind.to_ascii_uppercase();
    let kind = upper.strip_prefix("SPELLCASTER|").unwrap_or(&upper);
    let is_arcane =
        target.spell_power == SpellPowerType::Arcane || target.id.eq_ignore_ascii_case("Warlock");
    kind == "ANY"
        || kind == "SPELLCASTER"
        || (kind == "ARCANE" && is_arcane)
        || (kind == "ARCANEPREPARED" && is_arcane && target.casting_type == CastingType::Prepared)
        || (kind == "ARCANESPONTANEOUS"
            && is_arcane
            && target.casting_type == CastingType::Spontaneous)
        || (kind == "DIVINE" && target.spell_power == SpellPowerType::Divine)
}

fn is_spellskill_spellthief(draft: &CharacterDraft, class_id: &str) -> bool {
    class_id.eq_ignore_ascii_case("Spellthief")
        && draft
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spellskill)
}

fn eligible_advance_candidates(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    class_levels: &[ClassLevelSummary],
    acquired_at: Option<u32>,
    kinds: &[String],
) -> Vec<String> {
    class_levels
        .iter()
        .filter_map(|track| {
            if let Some(acquired_at) = acquired_at {
                if !draft
                    .advancement
                    .iter()
                    .filter(|frame| frame.character_level < acquired_at)
                    .flat_map(|frame| &frame.lanes)
                    .any(|lane| lane.class_id.eq_ignore_ascii_case(&track.class_id))
                {
                    return None;
                }
            }
            let target = find_class(pack, &track.class_id)?;
            if is_spellskill_spellthief(draft, &target.id) {
                return None;
            }
            if (target.spellcasting_ability.is_none() && !target.id.eq_ignore_ascii_case("Warlock"))
                || target.is_psionic
                || !target.level_spellcaster_advance.is_empty()
            {
                return None;
            }
            kinds
                .iter()
                .any(|raw_kind| matches_advance_kind(raw_kind, target))
                .then_some(target.id.clone())
        })
        .collect()
}

fn ultimate_magus_auto_target(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    class_levels: &[ClassLevelSummary],
    advanced: &BTreeMap<String, u32>,
    acquired_at: Option<u32>,
    candidates: &[String],
) -> Option<String> {
    let hd = acquired_at.unwrap_or_else(|| draft.total_level());
    candidates
        .iter()
        .min_by_key(|cid| {
            let base = if let Some(acq) = acquired_at {
                draft
                    .advancement
                    .iter()
                    .filter(|f| f.character_level < acq)
                    .flat_map(|f| &f.lanes)
                    .filter(|l| l.class_id.eq_ignore_ascii_case(cid))
                    .count() as u32
            } else {
                class_levels
                    .iter()
                    .find(|cl| cl.class_id.eq_ignore_ascii_case(cid))
                    .map(|cl| cl.level)
                    .unwrap_or(0)
            } + advanced.get(*cid).copied().unwrap_or(0);
            let practiced = draft.abilities.iter().any(|(_, feat)| {
                feat.eq_ignore_ascii_case(&format!("Practiced Spellcaster ({cid})"))
            });
            let eff_cl = if practiced { (base + 4).min(hd) } else { base };
            let is_spontaneous =
                find_class(pack, cid).is_some_and(|c| c.casting_type == CastingType::Spontaneous);
            (eff_cl, is_spontaneous)
        })
        .cloned()
}

struct MultiKindAdvance<'a> {
    entry_class_id: &'a str,
    level: u32,
    kinds: &'a [String],
    candidates: &'a [String],
    chosen: &'a [String],
}

fn apply_multi_kind_advances(
    pack: &CompiledRulePack,
    advance: &MultiKindAdvance<'_>,
    advanced: &mut BTreeMap<String, u32>,
    diagnostics: &mut Vec<String>,
) {
    for raw_kind in advance.kinds {
        let upper = raw_kind.to_ascii_uppercase();
        if upper.contains("PSIONIC") {
            continue;
        }
        let kind = upper.strip_prefix("SPELLCASTER|").unwrap_or(&upper);
        let slot_candidates: Vec<_> = advance
            .candidates
            .iter()
            .filter(|cid| {
                find_class(pack, cid).is_some_and(|target| matches_advance_kind(raw_kind, target))
            })
            .cloned()
            .collect();
        let slot_chosen: Vec<_> = advance
            .chosen
            .iter()
            .filter(|c| slot_candidates.iter().any(|id| id.eq_ignore_ascii_case(c)))
            .cloned()
            .collect();
        let target = match slot_chosen.as_slice() {
            [t] => slot_candidates
                .iter()
                .find(|id| id.eq_ignore_ascii_case(t))
                .cloned(),
            [] if slot_candidates.len() == 1 => slot_candidates.first().cloned(),
            _ => None,
        };
        if let Some(target) = target {
            *advanced.entry(target).or_default() += 1;
        } else {
            diagnostics.push(format!(
                "{} level {} ({kind}): casting advancement needs one eligible target; chosen {:?}, eligible {slot_candidates:?}",
                advance.entry_class_id, advance.level, advance.chosen
            ));
        }
    }
}

fn has_spellcaster_advance_variant(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    class_id: &str,
) -> bool {
    draft
        .advancement
        .iter()
        .flat_map(|f| &f.lanes)
        .filter(|l| l.class_id.eq_ignore_ascii_case(class_id))
        .any(|l| {
            l.archetype
                .iter()
                .chain(l.substitution_level.iter())
                .any(|id| {
                    pack.variants.values().any(|v| {
                        v.id.eq_ignore_ascii_case(id)
                            && v.applies_to
                                .as_deref()
                                .is_none_or(|id| id.eq_ignore_ascii_case(class_id))
                            && v.spellcaster_advance
                    })
                })
        })
}

pub fn casting_levels(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    diagnostics: &mut Vec<String>,
) -> BTreeMap<String, u32> {
    let class_levels = crate::engine::effective_class_levels(pack, draft);
    // Each advancing level belongs to one selected casting track. Never
    // broadcast an Arcane advance to every arcane class on the character.
    let mut advanced: BTreeMap<String, u32> = BTreeMap::new();
    let mut ordered_classes = class_levels.clone();
    ordered_classes.sort_by_key(|entry| {
        draft
            .advancement
            .iter()
            .find(|f| {
                f.lanes
                    .iter()
                    .any(|l| l.class_id.eq_ignore_ascii_case(&entry.class_id))
            })
            .map(|f| f.character_level)
            .unwrap_or(u32::MAX)
    });
    for entry in &ordered_classes {
        let Some(class) = find_class(pack, &entry.class_id) else {
            continue;
        };
        for (level, kinds) in &class.level_spellcaster_advance {
            if *level > entry.level {
                continue;
            }
            let acquired_at = draft
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case(&entry.class_id)
                            && lane.class_level == *level
                    })
                })
                .map(|frame| frame.character_level);
            let candidates =
                eligible_advance_candidates(pack, draft, &class_levels, acquired_at, kinds);
            if kinds
                .iter()
                .all(|kind| kind.to_ascii_uppercase().contains("PSIONIC"))
            {
                continue;
            }
            let chosen: Vec<_> = draft
                .advancement
                .iter()
                .flat_map(|frame| &frame.lanes)
                .filter(|lane| {
                    lane.class_id.eq_ignore_ascii_case(&entry.class_id)
                        && lane.class_level == *level
                })
                .flat_map(|lane| lane.advances.iter().cloned())
                .collect();
            if kinds.len() > 1 {
                apply_multi_kind_advances(
                    pack,
                    &MultiKindAdvance {
                        entry_class_id: &entry.class_id,
                        level: *level,
                        kinds,
                        candidates: &candidates,
                        chosen: &chosen,
                    },
                    &mut advanced,
                    diagnostics,
                );
            } else {
                let target = match chosen.as_slice() {
                    [target] if candidates.iter().any(|id| id.eq_ignore_ascii_case(target)) => {
                        candidates
                            .iter()
                            .find(|id| id.eq_ignore_ascii_case(target))
                            .cloned()
                    }
                    [] if candidates.len() == 1 => candidates.first().cloned(),
                    [] if entry.class_id.eq_ignore_ascii_case("Ultimate Magus")
                        && candidates.len() > 1 =>
                    {
                        ultimate_magus_auto_target(
                            pack,
                            draft,
                            &class_levels,
                            &advanced,
                            acquired_at,
                            &candidates,
                        )
                    }
                    _ => None,
                };
                if let Some(target) = target {
                    *advanced.entry(target).or_default() += 1;
                } else {
                    diagnostics.push(format!(
                        "{} level {}: casting advancement needs one eligible target; chosen {:?}, eligible {:?}",
                        entry.class_id, level, chosen, candidates
                    ));
                }
            }
        }
    }

    class_levels
        .iter()
        .filter_map(|entry| {
            let c = find_class(pack, &entry.class_id)?;
            if is_spellskill_spellthief(draft, &c.id) {
                return None;
            }
            if (c.spellcasting_ability.is_none() && !c.id.eq_ignore_ascii_case("Warlock"))
                || c.is_psionic
                || (c.is_prestige && !c.level_spellcaster_advance.is_empty())
            {
                return None;
            }
            let variant = has_spellcaster_advance_variant(pack, draft, &c.id);
            Some((
                c.id.clone(),
                entry.level + advanced.get(&c.id).copied().unwrap_or(0) + u32::from(variant),
            ))
        })
        .collect()
}

/// Preserve the shared manifesting progression independently of Practiced Manifester.
pub fn psionic_levels(pack: &CompiledRulePack, draft: &CharacterDraft) -> BTreeMap<String, u32> {
    let mut base_tracks: BTreeMap<String, u32> = BTreeMap::new();
    let mut advanced_levels = 0u32;
    for entry in crate::engine::effective_class_levels(pack, draft) {
        let Some(class) = find_class(pack, &entry.class_id) else {
            continue;
        };
        let psionic_advances = class
            .level_spellcaster_advance
            .iter()
            .filter(|(&lvl, kinds)| {
                lvl <= entry.level
                    && kinds
                        .iter()
                        .any(|value| value.to_ascii_uppercase().contains("PSIONIC"))
            })
            .count() as u32;
        let is_psionic = class.is_psionic
            || class_magic(pack, &class.id)
                .and_then(|m| m.psionic.as_ref())
                .is_some();
        if is_psionic && !class.is_prestige {
            base_tracks.insert(class.id.clone(), entry.level);
        } else if psionic_advances > 0 {
            advanced_levels += psionic_advances;
        }
    }
    // Preserve the legacy first-track projection for other psionic classes.
    // Ardent acquisition uses actual class levels until advancement has an
    // explicit selected track and acquisition-time provenance.
    if advanced_levels > 0 {
        if let Some(first) = base_tracks
            .keys()
            .find(|name| !name.eq_ignore_ascii_case("Ardent") && !name.eq_ignore_ascii_case("Lurk"))
            .cloned()
        {
            *base_tracks.entry(first).or_insert(0) += advanced_levels;
        }
    }
    base_tracks
}
