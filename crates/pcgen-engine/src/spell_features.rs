//! Personal-spell conversion and temporary-HP riders, independent of forum cases.
use crate::{EngineError, EngineResult};
use pcgen_core::{
    magic::{SpellProfile, SpellRange},
    SpellPowerType,
};
use serde::Serialize;
pub fn spellguard_range(
    level: u32,
    power: SpellPowerType,
    profile: &SpellProfile,
) -> EngineResult<SpellRange> {
    if level < 4 {
        return Err(EngineError::rule_failure(
            "Spellguard requires actual Spellguard of Silverymoon level 4",
        ));
    }
    if power != SpellPowerType::Arcane {
        return Err(EngineError::rule_failure(
            "Spellguard requires an arcane spell; Deity's Favor does not change spell type",
        ));
    }
    if profile.range != SpellRange::Personal || !profile.spellguard_defensive {
        return Err(EngineError::rule_failure(
            "Spellguard requires a verified intrinsically defensive personal-range spell",
        ));
    }
    Ok(SpellRange::Touch)
}
#[derive(Debug, PartialEq, Serialize)]
pub struct FavorBenefit {
    pub temporary_hp: u32,
    pub duration_rounds: u32,
    pub recipients: u32,
}
/// Resolve one use, before overlap with previous uses. Never rewrites a spell profile.
pub fn deity_favor(
    actual_class_level: u32,
    selected: bool,
    spell_class: &str,
    spell_level: u32,
    affected_allies: u32,
    chosen_allies: u32,
    spell_temporary_hp: u32,
    spell_duration_rounds: u32,
) -> EngineResult<FavorBenefit> {
    if !selected || actual_class_level < 3 || spell_class != "Favored Soul" {
        return Err(EngineError::rule_failure(
            "Deity's Favor requires the replacement feature and a Favored Soul spell",
        ));
    }
    if chosen_allies == 0
        || chosen_allies > affected_allies
        || (actual_class_level < 12 && chosen_allies > 1)
    {
        return Err(EngineError::rule_failure(
            "Choose affected allies only; multiple recipients require actual Favored Soul level 12",
        ));
    }
    if spell_level > 9 {
        return Err(EngineError::invalid_input(
            "Spell level must be 0 through 9",
        ));
    }
    let hp = 3 * spell_level;
    if hp == spell_temporary_hp && hp != 0 && spell_duration_rounds != 10 * spell_level {
        return Err(EngineError::needs_ruling(
            "Equal temporary HP with different durations needs an explicit adjudication",
        ));
    }
    Ok(FavorBenefit {
        temporary_hp: hp.max(spell_temporary_hp),
        duration_rounds: if spell_temporary_hp > hp {
            spell_duration_rounds
        } else {
            10 * spell_level
        },
        recipients: chosen_allies,
    })
}
