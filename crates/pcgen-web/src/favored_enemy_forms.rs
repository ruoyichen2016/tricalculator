//! Native favored-enemy selection and scene subtype forms.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::favored_enemy::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const RANGER_STYLES: &[(&str, &str)] = &[
    ("archery", "Archery"),
    ("two-weapon fighting", "Two-Weapon Fighting"),
];

const FAVORED_ENEMY_SKILLS: [&str; 5] = ["Bluff", "Listen", "Sense Motive", "Spot", "Survival"];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    if d.level_in_class("Ranger") == 2
        || d.level_in_class("Ranger") > 2 && d.build_history.is_some()
    {
        ui.details_form(
            "Core Ranger combat style acquisition",
            "Choose once at actual Ranger level 2. The chosen style cannot later be changed; its feat benefits still obey native armor and tier conditions.",
            FormSpec::new("ranger_style_select", "Acquire Ranger combat style").defs(&[
                F::Sel("Style", "style", RANGER_STYLES),
                F::Check(
                    "This is the actual level-2 style acquisition",
                    "at_acquisition",
                ),
            ]),
        );
    }
    if d.level_in_class("Ranger") > 0 {
        ui.details_intro(
            "Favored enemies",
            "Acquire choices in order at Ranger levels 1, 5, 10, 15 and 20. Humanoid and outsider require a subtype. At each milestone after the first, choose one selected category to increase by +2, including the new category.",
            |ui| {
                ui.status_items(d.favored_enemies.iter().map(|a| {
                    format!(
                        "Level {}: {:?}; increase {:?}",
                        a.ranger_level, a.new_enemy, a.increased_enemy
                    )
                }));
                ui.form_defs(
                    "favored_enemy_select",
                    "Acquire favored enemy",
                    &[
                        F::NumVal("Ranger milestone", "level", "1"),
                        F::Text("New creature type", "enemy_type"),
                        F::Text("New subtype, if required", "enemy_subtype"),
                        F::Text(
                            "Increase creature type (after level 1)",
                            "increase_type",
                        ),
                        F::Text("Increase subtype", "increase_subtype"),
                    ],
                );
            },
        );
    }
    ui.details("Target-specific skill check", |ui| {
        ui.form(
            FormSpec::new("favored_enemy_skill", "Calculate check total")
                .select_values("Target", "target", d.class_play.scene.actors.keys(), None)
                .select_values("Skill", "skill", FAVORED_ENEMY_SKILLS, None)
                .defs(&[F::Num("D20 roll", "roll")]),
        );
        ui.p("Resolve the opposed roll or task DC separately; this does not change the target's attitude.");
    });
    ui.details("Creature subtypes", |ui| {
        for actor in d.class_play.scene.actors.keys() {
            let current = d
                .class_play
                .scene
                .actor_subtypes
                .get(actor)
                .map(|s| s.join(", "))
                .unwrap_or_default();
            ui.form(
                FormSpec::new("actor_subtypes", "Save subtypes")
                    .hidden("target", actor)
                    .note(actor)
                    .text("Subtypes (comma separated)", "subtypes", current),
            );
        }
    });
}

pub(super) fn select(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<CharacterDraft> {
    let category = |kind: &str, subtype: &str| -> FormResult<EnemyCategory> {
        Ok(EnemyCategory {
            creature_type: value(f, kind)?.into(),
            subtype: f.get(subtype).filter(|s| !s.trim().is_empty()).cloned(),
        })
    };
    let level = number(f, "level")?;
    let mut updated = e.select_favored_enemy(
        d,
        FavoredEnemyAcquisition {
            ranger_level: level,
            new_enemy: category("enemy_type", "enemy_subtype")?,
            increased_enemy: if level == 1 {
                None
            } else {
                Some(category("increase_type", "increase_subtype")?)
            },
        },
    )?;
    updated.class_play.revision = updated
        .class_play
        .revision
        .checked_add(1)
        .ok_or_else(|| FormError::rule_data("Revision overflow"))?;
    Ok(updated)
}

pub(super) fn subtypes(d: &CharacterDraft, f: &BTreeMap<String, String>) -> FormResult<PlayResult> {
    let target = value(f, "target")?;
    if !d.class_play.scene.actors.contains_key(target) {
        return Err(FormError::not_found("Unknown actor"));
    }
    let mut subtypes: Vec<String> = f
        .get("subtypes")
        .map(String::as_str)
        .unwrap_or("")
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    if subtypes.iter().any(|s| {
        s.len() > 50
            || !s
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == '_' || c == ' ')
    }) {
        return Err(FormError::invalid_field("Invalid creature subtype"));
    }
    subtypes.sort();
    subtypes.dedup();
    let mut state = d.class_play.clone();
    state.scene.actor_subtypes.insert(target.into(), subtypes);
    state.revision = state
        .revision
        .checked_add(1)
        .ok_or_else(|| FormError::rule_data("Revision overflow"))?;
    Ok(PlayResult {
        state,
        ledger: None,
        success: true,
        facts: vec!["Scene creature subtypes recorded".into()],
    })
}

pub(super) fn skill(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let (total, bonus) = e.favored_enemy_skill_check(
        d,
        value(f, "target")?,
        value(f, "skill")?,
        number(f, "roll")?,
    )?;
    let mut state = d.class_play.clone();
    state.revision = state
        .revision
        .checked_add(1)
        .ok_or_else(|| FormError::rule_data("Revision overflow"))?;
    Ok(PlayResult {
        state,
        ledger: None,
        success: true,
        facts: vec![format!(
            "Skill check total {total}, including favored enemy {bonus:+}. Compare against the task DC or opposing check."
        )],
    })
}
