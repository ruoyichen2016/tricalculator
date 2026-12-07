//! Standard D&D 3.5e statblock renderer with domain-granular availability.

use crate::helpers::{
    active_lens_badge, creature_body_display, domain_label, domain_unavailable_reasons,
    extract_class_levels, extract_display_abilities, extract_display_skills,
    extract_multi_modal_weapons, fcb_summary, find_save, format_weapon_mode_summary,
    is_globally_unavailable, maneuver_summary, mystery_grade_label, pact_quality_label,
    size_rank_label, unavailable_domains, ManeuverSummary,
};
use pcgen_engine_core::{CharacterSnapshot, SnapshotDomain, TurningMode};
use std::fmt::Write as _;

/// Render a character snapshot as a standard D&D 3.5e statblock.
pub fn render_statblock(snapshot: &CharacterSnapshot) -> String {
    if is_globally_unavailable(snapshot) {
        return format!(
            "Derived values: unavailable\n{}\n",
            snapshot.diagnostics.join("\n")
        );
    }

    let mut out = String::new();
    render_header(&mut out, snapshot);
    render_defense_and_offense(&mut out, snapshot);
    render_abilities_line(&mut out, snapshot);
    render_skills_line(&mut out, snapshot);
    render_spellcasting_block(&mut out, snapshot);
    render_psionics_block(&mut out, snapshot);
    render_non_vancian_block(&mut out, snapshot);
    render_companions_block(&mut out, snapshot);
    render_features_and_gear(&mut out, snapshot);
    render_partial_warnings(&mut out, snapshot);
    out
}

fn render_header(out: &mut String, snapshot: &CharacterSnapshot) {
    let title = if snapshot.name.is_empty() {
        "Unnamed Character"
    } else {
        snapshot.name.as_str()
    };
    writeln!(out, "{title}").ok();
    writeln!(out, "{}", "-".repeat(title.chars().count().max(16))).ok();

    let classes = extract_class_levels(snapshot);
    let class_summary = if classes.is_empty() {
        format!("Level {}", snapshot.total_level)
    } else {
        let joined = classes
            .iter()
            .map(|(class_id, level)| format!("{class_id} {level}"))
            .collect::<Vec<_>>()
            .join(" / ");
        format!("{joined} (Level {})", snapshot.total_level)
    };
    let race = if snapshot.race_id.is_empty() {
        "Unspecified Race"
    } else {
        snapshot.race_id.as_str()
    };
    writeln!(out, "{race} — {class_summary}").ok();

    if let Some(body) = creature_body_display(snapshot) {
        writeln!(
            out,
            "{} {}",
            size_rank_label(snapshot.size_rank),
            body.type_and_subtypes
        )
        .ok();
        if let Some(family) = &body.species_family {
            writeln!(out, "Species Family: {family} [{}]", body.branch_axis).ok();
        }
        if let Some(prog) = &body.progression_summary {
            writeln!(out, "Progression: {prog}").ok();
        }
        if body.is_advanced_variant {
            writeln!(out, "Variant: Advanced Variant [{}]", body.branch_axis).ok();
        }
        if !body.counts_as.is_empty() {
            writeln!(out, "Counts As: {}", body.counts_as.join(", ")).ok();
        }
        if !body.templates_timeline.is_empty() {
            writeln!(out, "Templates: {}", body.templates_timeline.join(" -> ")).ok();
        }
        if !body.active_racial_traits.is_empty() {
            writeln!(
                out,
                "Racial Traits: {}",
                body.active_racial_traits.join(", ")
            )
            .ok();
        }
    } else if let Some(creature_type) = &snapshot.creature_type {
        writeln!(
            out,
            "{} {creature_type}",
            size_rank_label(snapshot.size_rank)
        )
        .ok();
    }
    writeln!(out, "Rule Lens: {}", active_lens_badge(snapshot)).ok();
    if let Some(fcb) = fcb_summary(snapshot) {
        writeln!(out, "Favored Class Bonus: {fcb}").ok();
    }
}

fn render_defense_and_offense(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Combat) {
        writeln!(out, "\nCombat: unavailable ({})", reasons.join("; ")).ok();
        return;
    }

    let mut init_line = format!("Init {:+}", snapshot.initiative);
    if !snapshot.vision.is_empty() {
        write!(init_line, "; Senses {}", snapshot.vision.join(", ")).ok();
    }
    writeln!(out, "{init_line}").ok();

    writeln!(out, "\nDEFENSE").ok();
    let mut ac_notes = Vec::new();
    if snapshot.armor_bonus != 0 {
        ac_notes.push(format!("{:+} armor", snapshot.armor_bonus));
    }
    if snapshot.shield_bonus != 0 {
        ac_notes.push(format!("{:+} shield", snapshot.shield_bonus));
    }
    if ac_notes.is_empty() {
        writeln!(
            out,
            "AC {}, touch {}, flat-footed {}",
            snapshot.armor_class, snapshot.touch_ac, snapshot.flat_footed_ac
        )
        .ok();
    } else {
        writeln!(
            out,
            "AC {}, touch {}, flat-footed {} ({})",
            snapshot.armor_class,
            snapshot.touch_ac,
            snapshot.flat_footed_ac,
            ac_notes.join(", ")
        )
        .ok();
    }

    let mut hp_line = format!("hp {} ({} HD)", snapshot.hit_points, snapshot.total_level);
    if let Some(body) = creature_body_display(snapshot) {
        if let Some(note) = &body.hp_ability_note {
            write!(hp_line, " [{note}]").ok();
        }
    }
    if !snapshot.damage_reduction.is_empty() {
        write!(hp_line, "; DR {}", snapshot.damage_reduction.join(", ")).ok();
    }
    if let Some(sr) = snapshot.spell_resistance {
        write!(hp_line, "; SR {sr}").ok();
    }
    writeln!(out, "{hp_line}").ok();

    render_saves_line(out, snapshot);

    if let Some(ud) = &snapshot.uncanny_dodge {
        let label = if ud.improved {
            format!(
                "Improved Uncanny Dodge (flanking level {})",
                ud.flanking_level
            )
        } else {
            "Uncanny Dodge".to_string()
        };
        writeln!(out, "Defensive Abilities {label}").ok();
    }

    writeln!(out, "\nOFFENSE").ok();
    if !snapshot.movement.is_empty() {
        let speeds = snapshot
            .movement
            .iter()
            .map(|(mode, feet)| format!("{mode} {feet} ft."))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "Speed {speeds}").ok();
    }
    match maneuver_summary(snapshot) {
        ManeuverSummary::Dnd35Grapple { grapple } => {
            writeln!(
                out,
                "BAB {:+}; Melee {:+}; Ranged {:+}; Grp {grapple:+}",
                snapshot.base_attack_bonus, snapshot.melee_attack, snapshot.ranged_attack
            )
            .ok();
        }
        ManeuverSummary::Pf1CmbCmd {
            cmb,
            cmd,
            flat_footed_cmd,
        } => {
            writeln!(
                out,
                "BAB {:+}; Melee {:+}; Ranged {:+}; CMB {cmb:+}; CMD {cmd} (flat-footed {flat_footed_cmd})",
                snapshot.base_attack_bonus, snapshot.melee_attack, snapshot.ranged_attack
            )
            .ok();
        }
    }
    for weapon in extract_multi_modal_weapons(snapshot) {
        let modes = weapon
            .modes
            .iter()
            .map(format_weapon_mode_summary)
            .collect::<Vec<_>>()
            .join(" | ");
        writeln!(out, "Attack {}: {modes}", weapon.name).ok();
    }
    if !snapshot.natural_attacks.is_empty() {
        writeln!(
            out,
            "Natural Attacks {}",
            snapshot.natural_attacks.join(", ")
        )
        .ok();
    }
    if let Some(turning) = &snapshot.turning {
        let mode = match turning.mode {
            TurningMode::Turn => "Turn Undead",
            TurningMode::Rebuke => "Rebuke Undead",
            TurningMode::Choice => "Turn/Rebuke Undead (choice)",
        };
        writeln!(
            out,
            "Special Attacks {mode} {}/day (level {}, 2d6{:+} damage)",
            turning.times_per_day, turning.level, turning.damage_bonus
        )
        .ok();
    }
}

fn render_saves_line(out: &mut String, snapshot: &CharacterSnapshot) {
    if snapshot.saves.is_empty() {
        return;
    }
    let fort = find_save(&snapshot.saves, &["Fortitude", "Fort"]);
    let refl = find_save(&snapshot.saves, &["Reflex", "Ref"]);
    let will = find_save(&snapshot.saves, &["Will", "Willpower"]);
    let fmt_opt = |opt: Option<i32>| opt.map_or_else(|| "—".to_string(), |v| format!("{v:+}"));

    let mut parts = vec![
        format!("Fort {}", fmt_opt(fort)),
        format!("Ref {}", fmt_opt(refl)),
        format!("Will {}", fmt_opt(will)),
    ];
    for (name, value) in &snapshot.saves {
        let lower = name.to_ascii_lowercase();
        if !matches!(
            lower.as_str(),
            "fortitude" | "fort" | "reflex" | "ref" | "will" | "willpower"
        ) {
            parts.push(format!("{name} {value:+}"));
        }
    }
    writeln!(out, "{}", parts.join(", ")).ok();
}

fn render_abilities_line(out: &mut String, snapshot: &CharacterSnapshot) {
    let rows = extract_display_abilities(snapshot);
    if rows.is_empty() {
        return;
    }
    writeln!(out, "\nSTATISTICS").ok();
    let parts: Vec<String> = rows
        .iter()
        .map(|row| format!("{} {}", row.code, row.score_and_mod_text()))
        .collect();
    writeln!(out, "Abilities {}", parts.join(", ")).ok();
}

fn render_skills_line(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Skills) {
        writeln!(out, "Skills: unavailable ({})", reasons.join("; ")).ok();
        return;
    }
    let (_cut_name, rows) = extract_display_skills(snapshot);
    if rows.is_empty() {
        return;
    }
    let formatted = rows
        .iter()
        .map(|row| format!("{} {:+}", row.display_label, row.total))
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(out, "Skills {formatted}").ok();
}

fn render_spellcasting_block(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Spellcasting) {
        writeln!(out, "\nSpellcasting: unavailable ({})", reasons.join("; ")).ok();
        return;
    }
    if snapshot.caster_levels.is_empty()
        && snapshot.spell_slots.is_empty()
        && snapshot.spell_dcs.is_empty()
        && snapshot.prepared_spells.is_empty()
        && snapshot.domain_spells.is_empty()
    {
        return;
    }
    writeln!(out, "\nSPELLCASTING").ok();
    if !snapshot.caster_levels.is_empty() {
        let cls = snapshot
            .caster_levels
            .iter()
            .map(|(class_id, cl)| format!("{class_id} CL {cl}"))
            .collect::<Vec<_>>()
            .join("; ");
        writeln!(out, "Caster Levels: {cls}").ok();
    }
    if !snapshot.spell_slots.is_empty() {
        let slots = snapshot
            .spell_slots
            .iter()
            .map(|(k, v)| format!("{k}: {v}"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "Spell Slots: {slots}").ok();
    }
    if !snapshot.prepared_spells.is_empty() {
        let prepared = snapshot
            .prepared_spells
            .iter()
            .map(|(spell, count)| format!("{spell} (x{count})"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "Prepared: {prepared}").ok();
    }
    if !snapshot.spell_dcs.is_empty() {
        let dcs = snapshot
            .spell_dcs
            .iter()
            .map(|(spell, dc)| format!("{spell} (DC {dc})"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "Spell DCs: {dcs}").ok();
    }
    if !snapshot.domain_spells.is_empty() {
        for (domain, spells) in &snapshot.domain_spells {
            let names = spells
                .iter()
                .map(|spell| spell.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(out, "Domain ({domain}): {names}").ok();
        }
    }
}

fn render_psionics_block(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Psionics) {
        writeln!(out, "\nPsionics: unavailable ({})", reasons.join("; ")).ok();
        return;
    }
    if snapshot.power_points.is_empty()
        && snapshot.manifester_levels.is_empty()
        && snapshot.powers_known.is_empty()
    {
        return;
    }
    writeln!(out, "\nPSIONICS").ok();
    if !snapshot.manifester_levels.is_empty() {
        let mls = snapshot
            .manifester_levels
            .iter()
            .map(|(class_id, ml)| format!("{class_id} ML {ml}"))
            .collect::<Vec<_>>()
            .join("; ");
        writeln!(out, "Manifester Levels: {mls}").ok();
    }
    if !snapshot.power_points.is_empty() {
        let pps = snapshot
            .power_points
            .iter()
            .map(|(class_id, pp)| format!("{class_id} {pp} PP"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "Power Points: {pps}").ok();
    }
    for (class_id, powers) in &snapshot.powers_known {
        writeln!(out, "Powers Known ({class_id}): {}", powers.join(", ")).ok();
    }
}

fn render_non_vancian_block(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::NonVancian) {
        writeln!(out, "\nNon-Vancian: unavailable ({})", reasons.join("; ")).ok();
        return;
    }
    let has_any = snapshot.pact_binding.is_some()
        || snapshot.shadow_magic.is_some()
        || snapshot.truenaming.is_some()
        || snapshot.martial_adept.is_some()
        || snapshot.incarnum.is_some();
    if !has_any {
        return;
    }
    writeln!(out, "\nNON-VANCIAN SYSTEMS").ok();
    if let Some(pact) = &snapshot.pact_binding {
        let vestiges = pact
            .bound_vestiges
            .iter()
            .map(|v| {
                format!(
                    "{} (L{}, {})",
                    v.name,
                    v.level,
                    pact_quality_label(v.pact_quality)
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(
            out,
            "Pact Binding: EBL {}, check {:+}, max L{} [{}]",
            pact.effective_binder_level, pact.binding_check_bonus, pact.max_vestige_level, vestiges
        )
        .ok();
    }
    if let Some(shadow) = &snapshot.shadow_magic {
        writeln!(
            out,
            "Shadow Magic: ESL {}, max L{} ({}), DC base {} ({})",
            shadow.effective_shadowcaster_level,
            shadow.max_mystery_level,
            mystery_grade_label(shadow.max_mystery_grade),
            shadow.save_dc_base,
            shadow.save_dc_ability
        )
        .ok();
    }
    if let Some(tn) = &snapshot.truenaming {
        writeln!(
            out,
            "Truenaming: ETL {}, Truespeak {:+}, DC base {} ({})",
            tn.effective_truenamer_level, tn.truespeak_bonus, tn.save_dc_base, tn.save_dc_ability
        )
        .ok();
    }
    if let Some(martial) = &snapshot.martial_adept {
        let tracks = martial
            .tracks
            .iter()
            .map(|t| format!("{} IL {}", t.class_id, t.initiator_level))
            .collect::<Vec<_>>()
            .join(", ");
        let stance = martial.active_stance.as_deref().unwrap_or("none");
        writeln!(
            out,
            "Martial Adepts: {tracks}; Stance: {stance}; Readied: {}",
            martial.readied_maneuvers.join(", ")
        )
        .ok();
    }
    if let Some(inc) = &snapshot.incarnum {
        writeln!(
            out,
            "Incarnum: ML {}, Essentia {} ({} invested / {} uninvested); Soulmelds: {}",
            inc.meldshaper_level,
            inc.essentia_pool,
            inc.invested_essentia_total,
            inc.uninvested_essentia,
            inc.shaped_soulmelds.join(", ")
        )
        .ok();
    }
}

fn render_companions_block(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Companions) {
        writeln!(out, "\nCompanions: unavailable ({})", reasons.join("; ")).ok();
        return;
    }
    if snapshot.companions.is_empty() {
        return;
    }
    writeln!(out, "\nCOMPANIONS").ok();
    for companion in &snapshot.companions {
        let race = companion.race_id.as_deref().unwrap_or("unspecified");
        writeln!(
            out,
            "  {} ({race}, master level {}, HD {:+}, AC {:+})",
            companion.companion_type,
            companion.master_level,
            companion.hit_dice_bonus,
            companion.armor_class_bonus
        )
        .ok();
    }
}

fn render_features_and_gear(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::General) {
        writeln!(
            out,
            "\nFeats & Features: unavailable ({})",
            reasons.join("; ")
        )
        .ok();
    } else {
        if !snapshot.active_abilities.is_empty() {
            writeln!(
                out,
                "\nFeats & Features: {}",
                snapshot.active_abilities.join(", ")
            )
            .ok();
        }
        if !snapshot.languages.is_empty() {
            writeln!(out, "Languages: {}", snapshot.languages.join(", ")).ok();
        }
    }

    if snapshot.is_domain_available(SnapshotDomain::Combat) && !snapshot.equipment.is_empty() {
        let gear = snapshot
            .equipment
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "Gear: {gear}").ok();
    }
}

fn render_partial_warnings(out: &mut String, snapshot: &CharacterSnapshot) {
    let warnings = unavailable_domains(snapshot);
    if warnings.is_empty() {
        return;
    }
    writeln!(out, "\nDOMAIN VALIDITY WARNINGS").ok();
    for (domain, reasons) in warnings {
        writeln!(
            out,
            "  - {}: unavailable ({})",
            domain_label(domain),
            reasons.join("; ")
        )
        .ok();
    }
}
