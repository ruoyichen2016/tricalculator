//! Native favored-enemy selection and scene subtype forms.
use super::{
    forms::{begin, input, number, value},
    ui::escape,
};
use pcgen_core::favored_enemy::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Ranger") == 2
        || d.level_in_class("Ranger") > 2 && d.build_history.is_some()
    {
        out.push_str("<details><summary>Core Ranger combat style acquisition</summary><p>Choose once at actual Ranger level 2. The chosen style cannot later be changed; its feat benefits still obey native armor and tier conditions.</p>");
        begin(out, id, d.class_play.revision, "ranger_style_select");
        out.push_str("<label>Style<select name=style><option value=archery>Archery</option><option value=\"two-weapon fighting\">Two-Weapon Fighting</option></select></label>");
        super::forms::checked(
            out,
            "This is the actual level-2 style acquisition",
            "at_acquisition",
            false,
        );
        out.push_str("<button>Acquire Ranger combat style</button></form></details>");
    }
    if d.level_in_class("Ranger") > 0 {
        out.push_str("<details><summary>Favored enemies</summary><p>Acquire choices in order at Ranger levels 1, 5, 10, 15 and 20. Humanoid and outsider require a subtype. At each milestone after the first, choose one selected category to increase by +2, including the new category.</p>");
        for a in &d.favored_enemies {
            out.push_str(&format!(
                "<p>Level {}: {}</p>",
                a.ranger_level,
                escape(&format!(
                    "{:?}; increase {:?}",
                    a.new_enemy, a.increased_enemy
                ))
            ));
        }
        begin(out, id, d.class_play.revision, "favored_enemy_select");
        for (label, name, default, kind) in [
            ("Ranger milestone", "level", "1", "number"),
            ("New creature type", "enemy_type", "", "text"),
            ("New subtype, if required", "enemy_subtype", "", "text"),
            (
                "Increase creature type (after level 1)",
                "increase_type",
                "",
                "text",
            ),
            ("Increase subtype", "increase_subtype", "", "text"),
        ] {
            input(out, label, name, default, kind);
        }
        out.push_str("<button>Acquire favored enemy</button></form></details>");
    }
    out.push_str("<details><summary>Target-specific skill check</summary>");
    begin(out, id, d.class_play.revision, "favored_enemy_skill");
    out.push_str("<select name=target>");
    for target in d.class_play.scene.actors.keys() {
        let escaped = escape(target);
        out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
    }
    out.push_str("</select><select name=skill><option>Bluff</option><option>Listen</option><option>Sense Motive</option><option>Spot</option><option>Survival</option></select>");
    input(out, "D20 roll", "roll", "", "number");
    out.push_str("<button>Calculate check total</button></form><p>Resolve the opposed roll or task DC separately; this does not change the target's attitude.</p></details>");
    out.push_str("<details><summary>Creature subtypes</summary>");
    for actor in d.class_play.scene.actors.keys() {
        begin(out, id, d.class_play.revision, "actor_subtypes");
        out.push_str(&format!(
            "<input type=hidden name=target value=\"{}\"><p>{}</p>",
            escape(actor),
            escape(actor)
        ));
        input(
            out,
            "Subtypes (comma separated)",
            "subtypes",
            &d.class_play
                .scene
                .actor_subtypes
                .get(actor)
                .map(|s| s.join(", "))
                .unwrap_or_default(),
            "text",
        );
        out.push_str("<button>Save subtypes</button></form>");
    }
    out.push_str("</details>");
}

pub(super) fn select(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<CharacterDraft, String> {
    let category = |kind: &str, subtype: &str| -> Result<EnemyCategory, String> {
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
        .ok_or("Revision overflow")?;
    Ok(updated)
}
pub(super) fn subtypes(
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let target = value(f, "target")?;
    if !d.class_play.scene.actors.contains_key(target) {
        return Err("Unknown actor".into());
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
        return Err("Invalid creature subtype".into());
    }
    subtypes.sort();
    subtypes.dedup();
    let mut state = d.class_play.clone();
    state.scene.actor_subtypes.insert(target.into(), subtypes);
    state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
    Ok(PlayResult {
        state,
        success: true,
        facts: vec!["Scene creature subtypes recorded".into()],
    })
}

pub(super) fn skill(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let (total, bonus) = e.favored_enemy_skill_check(
        d,
        value(f, "target")?,
        value(f, "skill")?,
        number(f, "roll")?,
    )?;
    let mut state = d.class_play.clone();
    state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
    Ok(PlayResult {state,success:true,facts:vec![format!("Skill check total {total}, including favored enemy {bonus:+}. Compare against the task DC or opposing check.")]})
}
