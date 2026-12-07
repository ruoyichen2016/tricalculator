//! Martial class choices (Scout, Knight, Monk, Rogue, Ranger) and Animal Companion commit handlers.

use super::ops::{opt_str, parse_enum};
use crate::forms::{number, value, FormError, FormResult};
use pcgen_core::druid::AnimalCompanionSelection;
use pcgen_engine::{CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Martial feat/style/mastery and Animal Companion progression operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum CompanionsMartialOp {
    ScoutBonusFeat,
    KnightBonusFeat,
    AnimalCompanionFeat,
    AnimalCompanionSkills,
    AnimalCompanionAbilityIncrease,
    AnimalCompanionBaseProfile,
    AnimalCompanionTrick,
    AnimalCompanionCeremonyComplete,
    AnimalCompanionConfigure,
    MonkBonusFeat,
    SkillMasterySelect,
    RangerStyleSelect,
    FavoredEnemySelect,
}

pub(super) fn parse_skill_purchases(raw: &str) -> FormResult<BTreeMap<String, u32>> {
    let mut purchases = BTreeMap::new();
    for line in raw.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let (name, points) = line
            .split_once('=')
            .ok_or_else(|| FormError::invalid_field("Use Skill=points for each purchase"))?;
        let points = points
            .trim()
            .parse()
            .map_err(|_| FormError::invalid_field("Invalid skill point amount"))?;
        if purchases.insert(name.trim().to_string(), points).is_some() {
            return Err(FormError::invalid_field("Duplicate skill purchase"));
        }
    }
    Ok(purchases)
}

pub(super) fn parse_companion_selection(
    f: &BTreeMap<String, String>,
) -> FormResult<AnimalCompanionSelection> {
    Ok(AnimalCompanionSelection {
        base_profile: None,
        bonus_tricks: vec![],
        actor_id: opt_str(f, "companion_actor").map(str::to_string),
        species: value(f, "species")?.into(),
        race_id: opt_str(f, "companion_race").map(str::to_string),
        aquatic_campaign: f.contains_key("aquatic_campaign"),
    })
}

pub(super) fn execute(
    op: CompanionsMartialOp,
    engine: &Engine,
    character: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<Vec<String>> {
    use CompanionsMartialOp as Op;
    match op {
        Op::ScoutBonusFeat => {
            *character = engine.select_scout_bonus_feat_with_target(
                character,
                number(f, "slot")?,
                value(f, "feat")?,
                opt_str(f, "skill_target"),
            )?;
            Ok(vec![
                "Scout class bonus feat and recording-time prerequisites stored".into(),
            ])
        }
        Op::KnightBonusFeat => {
            let feat = parse_enum(f, "feat", "Invalid Knight bonus feat")?;
            *character = engine.select_knight_bonus_feat(character, number(f, "slot")?, feat)?;
            Ok(vec![
                "Knight class bonus feat and recording-time prerequisites stored".into(),
            ])
        }
        Op::AnimalCompanionFeat => {
            *character = engine.select_companion_feat(
                character,
                number(f, "hit_dice")?,
                value(f, "feat")?,
            )?;
            Ok(vec![
                "Companion feat and acquisition prerequisites recorded".into(),
            ])
        }
        Op::AnimalCompanionSkills => {
            let purchases = parse_skill_purchases(value(f, "purchases")?)?;
            *character =
                engine.allocate_companion_skills(character, number(f, "hit_dice")?, purchases)?;
            Ok(vec!["Companion skill-point history recorded".into()])
        }
        Op::AnimalCompanionAbilityIncrease => {
            let ability = parse_enum(f, "ability", "Invalid companion ability")?;
            *character = engine.select_companion_ability_increase(
                character,
                number(f, "hit_dice")?,
                ability,
            )?;
            Ok(vec!["Acquired companion ability increase recorded".into()])
        }
        Op::AnimalCompanionBaseProfile => {
            *character = crate::druid_forms::configure_base(engine, character, f)?;
            Ok(vec![
                "Companion base profile and bonus Hit Dice recorded".into()
            ])
        }
        Op::AnimalCompanionTrick => {
            let trick = parse_enum(f, "trick", "Invalid companion trick")?;
            *character =
                engine.learn_companion_bonus_trick(character, trick, f.contains_key("scent"))?;
            Ok(vec![
                "Permanent animal companion bonus trick selected".into()
            ])
        }
        Op::AnimalCompanionCeremonyComplete => {
            *character =
                engine.complete_companion_ceremony(character, f.contains_key("uninterrupted"))?;
            Ok(vec![
                "Animal companion replacement ceremony completed".into()
            ])
        }
        Op::AnimalCompanionConfigure => {
            let selection = parse_companion_selection(f)?;
            if f.get("companion_mode")
                .is_some_and(|mode| mode == "ceremony")
            {
                let result = engine.begin_companion_ceremony(character, selection)?;
                character.class_play = result.state;
                Ok(result.facts)
            } else {
                *character = engine.configure_animal_companion(character, selection)?;
                Ok(vec!["Animal companion configuration saved".into()])
            }
        }
        Op::MonkBonusFeat => {
            let feat = parse_enum(f, "feat", "Invalid Monk bonus feat")?;
            *character = engine.select_monk_bonus_feat(character, feat)?;
            Ok(vec![
                "Monk bonus feat recorded; ordinary prerequisites waived".into(),
            ])
        }
        Op::SkillMasterySelect => {
            *character = crate::rogue_forms::mastery(engine, character, f)?;
            Ok(vec!["Skill Mastery selection recorded".into()])
        }
        Op::RangerStyleSelect => {
            *character = engine.select_core_ranger_combat_style(
                character,
                value(f, "style")?,
                f.contains_key("at_acquisition"),
            )?;
            Ok(vec!["Core Ranger combat style acquired at level 2. Existing native tier/equipment predicates control its virtual feat benefits; no ordinary feat slot was spent.".into()])
        }
        Op::FavoredEnemySelect => {
            *character = crate::favored_enemy_forms::select(engine, character, f)?;
            Ok(vec!["Favored enemy acquired".into()])
        }
    }
}
