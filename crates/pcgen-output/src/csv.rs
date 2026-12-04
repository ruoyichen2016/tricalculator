//! CSV character snapshot renderer with domain-granular availability.

use crate::helpers::{domain_unavailable_reasons, escape_csv, is_globally_unavailable};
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

    for (stat, value) in &snapshot.stats {
        write_row(&mut out, "ability", stat, &value.to_string());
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
        for (save, value) in &snapshot.saves {
            write_row(&mut out, "save", save, &value.to_string());
        }
    }

    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Skills) {
        write_domain_unavailable(&mut out, SnapshotDomain::Skills, &reasons);
    } else {
        for (skill, value) in &snapshot.skills {
            write_row(&mut out, "skill", skill, &value.to_string());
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
