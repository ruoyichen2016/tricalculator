use super::metadata::class_magic;
use crate::{CharacterDraft, ClassLevelSummary, EngineError, EngineResult};
use pcgen_core::magic::{ArmorContext, ArmorWeight, ClassMagic, ShieldWeight, SpellRule};
use pcgen_core::{CompiledRulePack, SpellDefinition, SpellPowerType};

pub fn has_battle_caster(pack: &CompiledRulePack, draft: &CharacterDraft) -> bool {
    !draft.abilities.is_empty()
        && pack.entities.iter().rev().any(|entity| {
            entity.name.eq_ignore_ascii_case("Battle Caster")
                && crate::effects::ability_matches_draft(pack, draft, entity)
        })
}

pub fn base_armored_casting_rank(pack: &CompiledRulePack, track: &str, level: u32) -> u32 {
    let feature = class_magic(pack, track).and_then(|magic| magic.armored_casting.as_ref());
    if feature.is_some_and(|feature| level >= feature.medium_from_level) {
        2
    } else if level > 0
        && (track.eq_ignore_ascii_case("Bard")
            || track.eq_ignore_ascii_case("Warlock")
            || feature.is_some_and(|feature| level >= feature.light_from_level))
    {
        1
    } else {
        0
    }
}

/// Derive only fully sourced, unambiguous worn armor/shield contexts.
pub(super) fn equipment_armor_context(
    equipment: &[pcgen_core::EquipmentDefinition],
) -> Option<ArmorContext> {
    let mut context = ArmorContext::default();
    for item in equipment {
        if item.location.as_deref().is_some_and(|location| {
            location.eq_ignore_ascii_case("Carried") || location.eq_ignore_ascii_case("Not Carried")
        }) {
            continue;
        }
        let tag = |name: &str| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case(name))
        };
        let proficiency = item
            .proficiency
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        if tag("Shield") || proficiency.starts_with("shield") {
            if context.shield != ShieldWeight::None {
                return None;
            }
            context.shield = if tag("Buckler") {
                ShieldWeight::Buckler
            } else if tag("Tower") {
                ShieldWeight::Tower
            } else if tag("Heavy") {
                ShieldWeight::Heavy
            } else if tag("Light") {
                ShieldWeight::Light
            } else {
                return None;
            };
            context.shield_failure = item
                .arcane_failure_percent
                .filter(|chance| *chance <= 100)?;
        } else if tag("Armor") || proficiency.starts_with("armor") {
            if context.armor != ArmorWeight::None {
                return None;
            }
            context.armor = if tag("Heavy") {
                ArmorWeight::Heavy
            } else if tag("Medium") {
                ArmorWeight::Medium
            } else if tag("Light") {
                ArmorWeight::Light
            } else {
                return None;
            };
            context.armor_failure = item
                .arcane_failure_percent
                .filter(|chance| *chance <= 100)?;
        }
    }
    Some(context)
}

#[derive(Debug, Clone, Copy)]
pub struct ArcaneFailureInput<'a> {
    pub equipment: &'a [pcgen_core::EquipmentDefinition],
    pub class_id: &'a str,
    pub track_magic: Option<&'a ClassMagic>,
    pub levels: &'a [ClassLevelSummary],
    pub spell: &'a SpellDefinition,
    pub power: SpellPowerType,
    pub applied: &'a [SpellRule],
    pub explicit_armor: Option<&'a ArmorContext>,
}

pub fn resolve_arcane_failure_percent(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    input: ArcaneFailureInput<'_>,
) -> EngineResult<Option<u32>> {
    let ArcaneFailureInput {
        equipment,
        class_id,
        track_magic,
        levels,
        spell,
        power,
        applied,
        explicit_armor,
    } = input;
    let derived_armor = if draft
        .equipment_modifiers
        .values()
        .any(|modifiers| !modifiers.is_empty())
    {
        None
    } else {
        equipment_armor_context(equipment)
    };
    if power == SpellPowerType::Divine
        || applied.contains(&SpellRule::Still)
        || spell.profile.somatic == Some(false)
    {
        return Ok(Some(0));
    }
    explicit_armor
        .or(derived_armor.as_ref())
        .map(|armor| -> EngineResult<u32> {
            if armor.armor_failure > 100 || armor.shield_failure > 100 {
                return Err(EngineError::invalid_input(
                    "Armor failure percentages must be 0 to 100",
                ));
            }
            if spell.profile.somatic.is_none() {
                return Err(EngineError::missing_evidence(
                    "Somatic component data is unavailable for this spell",
                ));
            }
            let level = levels
                .iter()
                .find(|l| l.class_id.eq_ignore_ascii_case(class_id))
                .map(|l| l.level)
                .ok_or_else(|| EngineError::missing_evidence("Casting class level unavailable"))?;
            let feature = track_magic.and_then(|m| m.armored_casting.as_ref());
            let base_rank = base_armored_casting_rank(pack, class_id, level);
            let armor_rank = if base_rank > 0 && has_battle_caster(pack, draft) {
                base_rank + 1
            } else {
                base_rank
            };
            let ignores_armor = match armor.armor {
                ArmorWeight::None => true,
                ArmorWeight::Light => armor_rank >= 1,
                ArmorWeight::Medium => armor_rank >= 2,
                ArmorWeight::Heavy => armor_rank >= 3,
            };
            let ignores_shield = armor.shield == ShieldWeight::None
                || (armor.shield == ShieldWeight::Heavy
                    && feature
                        .is_some_and(|f| f.heavy_shield_from_level.is_some_and(|at| level >= at)))
                || (armor.shield == ShieldWeight::Light
                    && feature.is_some_and(|f| f.light_shield && level >= f.light_from_level));
            Ok((if ignores_armor {
                0
            } else {
                armor.armor_failure
            } + if ignores_shield {
                0
            } else {
                armor.shield_failure
            })
            .min(100))
        })
        .transpose()
}
