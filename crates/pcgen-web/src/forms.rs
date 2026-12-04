//! Shared static form primitives; values are escaped at the HTML boundary.
use super::ui::escape;
use std::{collections::BTreeMap, fmt::Write};
pub(super) fn activation_injury_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (index, (id, hit)) in d
        .class_play
        .combat
        .tactics
        .incoming_weapon_hits
        .iter()
        .enumerate()
    {
        if hit.target != "self"
            || hit.cancelled
            || hit.resolved_at != Some(d.class_play.scene.encounter.seconds)
            || !hit.resolved_damage.is_some_and(|damage| damage > 0)
        {
            continue;
        }
        let _=write!(out,"<label><input type=checkbox name=\"{}use_{index}\" value=\"{}\">Hit {} actually interrupted this activation ({} damage)</label>",escape(prefix),escape(id),escape(id),hit.resolved_damage.unwrap_or(0));
        input(
            out,
            "This injury's Concentration d20",
            &format!("{prefix}die_{index}"),
            "",
            "number",
        );
    }
}
pub(super) fn activation_injuries(
    fields: &BTreeMap<String, String>,
    prefix: &str,
) -> Result<Vec<pcgen_core::spelltheft::SpellLikeActivationInjury>, String> {
    let mut result = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (key, id) in fields {
        let Some(index) = key.strip_prefix(&format!("{prefix}use_")) else {
            continue;
        };
        if index.is_empty() || !index.bytes().all(|byte| byte.is_ascii_digit()) || !seen.insert(id)
        {
            return Err("Invalid or duplicate activation injury selection".into());
        }
        result.push(pcgen_core::spelltheft::SpellLikeActivationInjury {
            hit_id: id.clone(),
            die: number(fields, &format!("{prefix}die_{index}"))?,
        });
        if result.len() > 100 {
            return Err("At most 100 activation injuries may be selected".into());
        }
    }
    Ok(result)
}
pub(super) fn native_activation_injury_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (index, event) in d.class_play.combat.native_damage_events.iter().enumerate() {
        if event.target != "self"
            || event.seconds != d.class_play.scene.encounter.seconds
            || event.damage <= 0
        {
            continue;
        }
        if event.source_hit.as_ref().is_some_and(|id| {
            d.class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(id)
                .is_some_and(|hit| {
                    hit.target == "self"
                        && !hit.cancelled
                        && hit.resolved_at == Some(event.seconds)
                        && hit.resolved_damage.is_some_and(|damage| damage > 0)
                })
        }) {
            continue;
        }
        let identity = format!("damage:{index}");
        let _=write!(out,"<label><input type=checkbox name=\"{}use_{index}\" value=\"{}\">Native injury {} actually interrupted this activation: {} damage, continuous {}. {}</label>",escape(prefix),escape(&identity),escape(&identity),event.damage,event.continuous,escape(&event.source));
        input(
            out,
            "This native injury's Concentration d20",
            &format!("{prefix}die_{index}"),
            "",
            "number",
        );
    }
}
pub(super) fn invocation_dispel_inputs(
    out: &mut String,
    d: &pcgen_engine::CharacterDraft,
    prefix: &str,
) {
    for (key, effect) in &d.class_play.draconic.draconic_adaptation_effects {
        if effect.expires <= d.class_play.scene.encounter.seconds || effect.sharing_rescinded {
            continue;
        }
        if let Some(cast) = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .filter(|cast| !cast.ended)
        {
            if effect.shared_from.is_some()
                && !cast
                    .resolved
                    .values()
                    .any(|outcome| outcome.effect == "full" && !outcome.resisted)
            {
                continue;
            }
            input(
                out,
                &format!(
                    "Dispel {} adaptation on {} (CL {}) d20",
                    cast.spell, effect.target, cast.caster_level
                ),
                &format!("{prefix}{key}"),
                "",
                "number",
            );
        }
    }
    for (key, burn) in &d.class_play.combat.tactics.brimstone_burns {
        if burn.expires >= d.class_play.scene.encounter.seconds {
            if let Some(cast) = d.class_play.scene.cast_effects.get(key) {
                input(
                    out,
                    &format!(
                        "Dispel Brimstone source {key} on {} (CL {}) d20",
                        burn.target, cast.caster_level
                    ),
                    &format!("{prefix}{key}"),
                    "",
                    "number",
                );
            }
        }
    }
    for name in [
        "Beguiling Influence",
        "Leaps and Bounds",
        "Dark One's Own Luck",
        "Devil's Sight",
        "See the Unseen",
        "Voidsense",
        "Fell Flight",
        "Spiderwalk",
        "Walk Unseen",
        "Entropic Warding",
    ] {
        if let Some(effect) = d
            .class_play
            .combat
            .tactics
            .warlock_skill_invocations
            .get(name)
            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
        {
            input(
                out,
                &format!("Dispel {name} on self (CL {}) d20", effect.caster_level),
                &format!("{prefix}warlock-invocation:{name}"),
                "",
                "number",
            );
        }
    }
}
pub(super) fn input(out: &mut String, label: &str, name: &str, value: &str, kind: &str) {
    let _ = write!(
        out,
        "<label>{}<input name=\"{}\" value=\"{}\" type=\"{}\"></label>",
        escape(label),
        escape(name),
        escape(value),
        escape(kind)
    );
}
pub(super) fn input_list(
    out: &mut String,
    label: &str,
    name: &str,
    value: &str,
    kind: &str,
    list_id: &str,
) {
    let _ = write!(
        out,
        "<label>{}<input name=\"{}\" value=\"{}\" type=\"{}\" list=\"{}\"></label>",
        escape(label),
        escape(name),
        escape(value),
        escape(kind),
        escape(list_id)
    );
}
pub(super) fn datalist<'a>(out: &mut String, id: &str, items: impl IntoIterator<Item = &'a str>) {
    let _ = write!(out, "<datalist id=\"{}\">", escape(id));
    for item in items {
        let _ = write!(out, "<option value=\"{}\">", escape(item));
    }
    out.push_str("</datalist>");
}
pub(super) fn check(out: &mut String, label: &str, name: &str) {
    checked(out, label, name, false);
}
pub(super) fn checked(out: &mut String, label: &str, name: &str, selected: bool) {
    let _ = write!(
        out,
        r#"<label class="check"><input name="{}" type="checkbox" {}>{}</label>"#,
        escape(name),
        if selected { "checked" } else { "" },
        escape(label)
    );
}
pub(super) fn begin(out: &mut String, id: &str, rev: u64, op: &str) {
    let _ = write!(
        out,
        "<form method=\"post\" action=\"/class-play\"><input type=\"hidden\" name=\"id\" value=\"{}\"><input type=\"hidden\" name=\"revision\" value=\"{rev}\"><input type=\"hidden\" name=\"op\" value=\"{}\">",
        escape(id),
        escape(op)
    );
}
pub(super) fn value<'a>(f: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    f.get(key)
        .map(|s| s.trim())
        .ok_or_else(|| format!("Missing {key}"))
}
pub(super) fn number(f: &BTreeMap<String, String>, key: &str) -> Result<u32, String> {
    value(f, key)?
        .parse()
        .map_err(|_| format!("{key} requires a nonnegative integer"))
}
