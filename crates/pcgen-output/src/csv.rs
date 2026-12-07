//! CSV character snapshot renderer with domain-granular availability.

use crate::helpers::{
    active_lens_id, creature_body_display, domain_unavailable_reasons, escape_csv,
    extract_display_abilities, extract_display_skills, extract_multi_modal_weapons, fcb_summary,
    format_weapon_mode_summary, is_globally_unavailable, maneuver_summary, ManeuverSummary,
};
use pcgen_engine_core::{CharacterSnapshot, SnapshotDomain};
use std::fmt::Write as _;

/// Render a character snapshot as a `section,key,value` CSV table.
pub fn render_csv(snapshot: &CharacterSnapshot) -> String {
    if is_globally_unavailable(snapshot) {
        return format!(
            "Status,Reason\nUnavailable,\"{}\"\n",
            snapshot.diagnostics.join("; ").replace('"', "\"\"")
        );
    }

    let mut out = String::from("section,key,value\n");
    write_row(&mut out, "identity", "name", &snapshot.name);
    write_row(&mut out, "identity", "race", &snapshot.race_id);
    write_row(
        &mut out,
        "identity",
        "level",
        &snapshot.total_level.to_string(),
    );
    write_row(&mut out, "identity", "rule_lens", active_lens_id(snapshot));
    if snapshot.is_domain_available(SnapshotDomain::Skills) {
        if let Some(table) = &snapshot.projected_skills {
            write_row(&mut out, "identity", "skill_cut", &table.cut_id);
        }
    }
    if let Some(fcb) = fcb_summary(snapshot) {
        write_row(&mut out, "identity", "fcb", &fcb);
    }
    write_ancestry_csv(&mut out, snapshot);

    for row in extract_display_abilities(snapshot) {
        write_row(&mut out, "ability", &row.code, &row.score_text());
    }

    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Combat) {
        write_domain_unavailable(&mut out, SnapshotDomain::Combat, &reasons);
    } else {
        write_row(&mut out, "combat", "hp", &snapshot.hit_points.to_string());
        write_row(
            &mut out,
            "combat",
            "bab",
            &snapshot.base_attack_bonus.to_string(),
        );
        write_row(&mut out, "combat", "ac", &snapshot.armor_class.to_string());
        write_row(
            &mut out,
            "combat",
            "touch_ac",
            &snapshot.touch_ac.to_string(),
        );
        write_row(
            &mut out,
            "combat",
            "flat_footed_ac",
            &snapshot.flat_footed_ac.to_string(),
        );
        match maneuver_summary(snapshot) {
            ManeuverSummary::Dnd35Grapple { grapple } => {
                write_row(&mut out, "combat", "grapple", &grapple.to_string());
            }
            ManeuverSummary::Pf1CmbCmd {
                cmb,
                cmd,
                flat_footed_cmd,
            } => {
                write_row(&mut out, "combat", "cmb", &cmb.to_string());
                write_row(&mut out, "combat", "cmd", &cmd.to_string());
                write_row(
                    &mut out,
                    "combat",
                    "flat_footed_cmd",
                    &flat_footed_cmd.to_string(),
                );
            }
        }
        for (save, value) in &snapshot.saves {
            write_row(&mut out, "save", save, &value.to_string());
        }
        for weapon in extract_multi_modal_weapons(snapshot) {
            for mode in &weapon.modes {
                let key = format!("{}: {}", weapon.name, mode.mode_label);
                let summary = format_weapon_mode_summary(mode);
                write_row(&mut out, "attack", &key, &summary);
            }
        }
    }

    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Skills) {
        write_domain_unavailable(&mut out, SnapshotDomain::Skills, &reasons);
    } else {
        let (_cut_name, rows) = extract_display_skills(snapshot);
        for row in &rows {
            write_row(
                &mut out,
                "skill",
                &row.display_label,
                &row.total.to_string(),
            );
        }
    }

    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Spellcasting) {
        write_domain_unavailable(&mut out, SnapshotDomain::Spellcasting, &reasons);
    } else {
        for (class_id, level) in &snapshot.caster_levels {
            write_row(&mut out, "caster_level", class_id, &level.to_string());
        }
        for (spell, dc) in &snapshot.spell_dcs {
            write_row(&mut out, "spell_dc", spell, &dc.to_string());
        }
    }

    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Psionics) {
        write_domain_unavailable(&mut out, SnapshotDomain::Psionics, &reasons);
    } else {
        for (class_id, points) in &snapshot.power_points {
            write_row(&mut out, "power_points", class_id, &points.to_string());
        }
    }

    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Companions) {
        write_domain_unavailable(&mut out, SnapshotDomain::Companions, &reasons);
    } else {
        for companion in &snapshot.companions {
            let race = companion.race_id.as_deref().unwrap_or("unspecified");
            let summary = format!(
                "{race} (master level {}, HD {:+}, AC {:+})",
                companion.master_level, companion.hit_dice_bonus, companion.armor_class_bonus
            );
            write_row(&mut out, "companion", &companion.companion_type, &summary);
        }
    }

    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::NonVancian) {
        write_domain_unavailable(&mut out, SnapshotDomain::NonVancian, &reasons);
    }
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::General) {
        write_domain_unavailable(&mut out, SnapshotDomain::General, &reasons);
    }

    out
}

fn write_ancestry_csv(out: &mut String, snapshot: &CharacterSnapshot) {
    let Some(body) = creature_body_display(snapshot) else {
        return;
    };
    if let Some(family) = &body.species_family {
        write_row(out, "ancestry", "species_family", family);
    }
    write_row(out, "ancestry", "branch_axis", &body.branch_axis);
    if let Some(prog) = &body.progression_summary {
        write_row(out, "ancestry", "progression", prog);
    }
    if let Some(pref) = &body.progression_ref {
        write_row(
            out,
            "ancestry",
            "progression_chassis",
            pref.chassis.as_str(),
        );
        write_row(out, "ancestry", "progression_species", &pref.species_id);
        write_row(out, "ancestry", "progression_tier", &pref.tier_label);
    }
    if body.is_advanced_variant {
        write_row(out, "ancestry", "variant_badge", "Advanced Variant");
    }
    write_row(out, "ancestry", "creature_type", &body.type_and_subtypes);
    if !body.augmented_subtypes.is_empty() {
        write_row(
            out,
            "ancestry",
            "augmented_subtypes",
            &body.augmented_subtypes.join("; "),
        );
    }
    if !body.counts_as.is_empty() {
        write_row(out, "ancestry", "counts_as", &body.counts_as.join("; "));
    }
    if !body.active_racial_traits.is_empty() {
        write_row(
            out,
            "ancestry",
            "racial_traits",
            &body.active_racial_traits.join("; "),
        );
    }
    if !body.templates_timeline.is_empty() {
        write_row(
            out,
            "ancestry",
            "templates",
            &body.templates_timeline.join(" -> "),
        );
    }
    if let Some(note) = &body.hp_ability_note {
        write_row(out, "ancestry", "hp_ability_note", note);
    }
}

fn write_row(out: &mut String, section: &str, key: &str, value: &str) {
    writeln!(
        out,
        "{},{},{}",
        escape_csv(section),
        escape_csv(key),
        escape_csv(value)
    )
    .ok();
}

fn write_domain_unavailable(out: &mut String, domain: SnapshotDomain, reasons: &[String]) {
    write_row(
        out,
        "domain_unavailable",
        domain.as_str(),
        &reasons.join("; "),
    );
}
