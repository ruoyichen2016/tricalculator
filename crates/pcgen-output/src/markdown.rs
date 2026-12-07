//! Markdown character snapshot renderer with domain-granular availability.

use crate::helpers::{
    active_lens_badge, creature_body_display, domain_unavailable_reasons,
    extract_display_abilities, extract_display_skills, extract_multi_modal_weapons, fcb_summary,
    format_weapon_mode_summary, is_globally_unavailable, maneuver_summary, mystery_grade_label,
    pact_quality_label, ManeuverSummary,
};
use pcgen_engine_core::{
    CharacterSnapshot, IncarnumSnapshot, MartialAdeptSnapshot, PactBindingSnapshot,
    ShadowMagicSnapshot, SnapshotDomain, TruenamingSnapshot,
};
use std::fmt::Write as _;

/// Render a character snapshot as GitHub-flavored Markdown.
pub fn render_markdown(snapshot: &CharacterSnapshot) -> String {
    if is_globally_unavailable(snapshot) {
        return format!(
            "Derived values: unavailable\n{}\n",
            snapshot.diagnostics.join("\n")
        );
    }

    let mut out = String::new();
    writeln!(out, "# {}\n", snapshot.name).ok();
    writeln!(out, "**Race:** {}  ", snapshot.race_id).ok();
    if let Some(body) = creature_body_display(snapshot) {
        if let Some(family) = &body.species_family {
            writeln!(
                out,
                "**Species Family:** {family} (`{}`)  ",
                body.branch_axis
            )
            .ok();
        }
        if let Some(prog) = &body.progression_summary {
            writeln!(out, "**Progression:** {prog}  ").ok();
        }
        if body.is_advanced_variant {
            writeln!(
                out,
                "**Variant:** Advanced Variant (`{}`)  ",
                body.branch_axis
            )
            .ok();
        }
        writeln!(out, "**Type:** {}  ", body.type_and_subtypes).ok();
        if !body.counts_as.is_empty() {
            writeln!(out, "**Counts As:** {}  ", body.counts_as.join(", ")).ok();
        }
        if !body.templates_timeline.is_empty() {
            writeln!(
                out,
                "**Templates:** {}  ",
                body.templates_timeline.join(" -> ")
            )
            .ok();
        }
        if !body.active_racial_traits.is_empty() {
            writeln!(
                out,
                "**Racial Traits:** {}  ",
                body.active_racial_traits.join(", ")
            )
            .ok();
        }
        if let Some(note) = &body.hp_ability_note {
            writeln!(out, "**Creature Body Note:** {note}  ").ok();
        }
    }
    writeln!(out, "**Level:** {}  ", snapshot.total_level).ok();
    writeln!(out, "**Rule Lens:** {}  ", active_lens_badge(snapshot)).ok();
    if let Some(fcb) = fcb_summary(snapshot) {
        writeln!(out, "**Favored Class Bonus:** {fcb}  ").ok();
    }
    let ability_rows = extract_display_abilities(snapshot);
    if !ability_rows.is_empty() {
        let joined = ability_rows
            .iter()
            .map(|row| format!("{} {}", row.code, row.score_and_mod_text()))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "**Abilities:** {joined}  ").ok();
    }

    render_combat_markdown(&mut out, snapshot);
    render_skills_markdown(&mut out, snapshot);
    render_spellcasting_markdown(&mut out, snapshot);
    render_psionics_markdown(&mut out, snapshot);
    render_companions_markdown(&mut out, snapshot);
    render_non_vancian_markdown(&mut out, snapshot);
    render_general_markdown(&mut out, snapshot);
    out
}

fn write_unavailable_md(out: &mut String, heading: &str, reasons: &[String]) {
    writeln!(out, "\n## {heading} (Unavailable)\n").ok();
    for reason in reasons {
        writeln!(out, "- {reason}").ok();
    }
}

fn render_combat_markdown(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Combat) {
        write_unavailable_md(out, "Combat", &reasons);
        return;
    }
    writeln!(out, "**HP:** {}  ", snapshot.hit_points).ok();
    writeln!(out, "**BAB:** {:+}\n", snapshot.base_attack_bonus).ok();
    for (save, value) in &snapshot.saves {
        writeln!(out, "- **{save}:** {value:+}").ok();
    }
    writeln!(out, "- **Initiative:** {:+}", snapshot.initiative).ok();
    writeln!(
        out,
        "- **AC:** {} (touch {}, flat {})",
        snapshot.armor_class, snapshot.touch_ac, snapshot.flat_footed_ac
    )
    .ok();
    match maneuver_summary(snapshot) {
        ManeuverSummary::Dnd35Grapple { grapple } => {
            writeln!(out, "- **Grapple:** {grapple:+}").ok();
        }
        ManeuverSummary::Pf1CmbCmd {
            cmb,
            cmd,
            flat_footed_cmd,
        } => {
            writeln!(
                out,
                "- **CMB:** {cmb:+} / **CMD:** {cmd} (flat-footed {flat_footed_cmd})"
            )
            .ok();
        }
    }
    let weapons = extract_multi_modal_weapons(snapshot);
    if !weapons.is_empty() {
        writeln!(out, "\n## Attacks\n").ok();
        for weapon in &weapons {
            writeln!(out, "- **{}**", weapon.name).ok();
            for mode in &weapon.modes {
                writeln!(out, "  - {}", format_weapon_mode_summary(mode)).ok();
            }
        }
    }
}

fn render_skills_markdown(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Skills) {
        write_unavailable_md(out, "Skills", &reasons);
        return;
    }
    let (cut_name, rows) = extract_display_skills(snapshot);
    if rows.is_empty() {
        return;
    }
    if let Some(cut) = cut_name {
        writeln!(out, "\n## Skills ({cut})\n").ok();
    } else {
        writeln!(out, "\n## Skills\n").ok();
    }
    for row in &rows {
        writeln!(out, "- {}: {:+}", row.display_label, row.total).ok();
    }
}

fn render_spellcasting_markdown(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Spellcasting) {
        write_unavailable_md(out, "Spellcasting", &reasons);
        return;
    }
    if snapshot.caster_levels.is_empty() && snapshot.spell_dcs.is_empty() {
        return;
    }
    writeln!(out, "\n## Spellcasting\n").ok();
    for (class_id, level) in &snapshot.caster_levels {
        writeln!(out, "- **{class_id}** caster level: {level}").ok();
    }
    for (spell, dc) in &snapshot.spell_dcs {
        writeln!(out, "- {spell}: DC {dc}").ok();
    }
}

fn render_psionics_markdown(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Psionics) {
        write_unavailable_md(out, "Psionics", &reasons);
        return;
    }
    if snapshot.power_points.is_empty() && snapshot.powers_known.is_empty() {
        return;
    }
    writeln!(out, "\n## Psionics\n").ok();
    for (class_id, points) in &snapshot.power_points {
        writeln!(out, "- **{class_id}**: {points} PP").ok();
    }
    for (class_id, powers) in &snapshot.powers_known {
        writeln!(out, "- **{class_id} Known:** {}", powers.join(", ")).ok();
    }
}

fn render_companions_markdown(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Companions) {
        write_unavailable_md(out, "Companions", &reasons);
        return;
    }
    if snapshot.companions.is_empty() {
        return;
    }
    writeln!(out, "\n## Companions\n").ok();
    for companion in &snapshot.companions {
        let race = companion.race_id.as_deref().unwrap_or("unspecified");
        writeln!(
            out,
            "- **{}** ({race}): master level {}, HD {:+}, AC {:+}",
            companion.companion_type,
            companion.master_level,
            companion.hit_dice_bonus,
            companion.armor_class_bonus
        )
        .ok();
        if !companion.abilities.is_empty() {
            writeln!(out, "  - Abilities: {}", companion.abilities.join(", ")).ok();
        }
    }
}

fn render_general_markdown(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::General) {
        write_unavailable_md(out, "General", &reasons);
    }
}

fn render_non_vancian_markdown(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::NonVancian) {
        write_unavailable_md(out, "Non-Vancian", &reasons);
        return;
    }
    if let Some(pact) = &snapshot.pact_binding {
        render_pact_binding_md(out, pact);
    }
    if let Some(shadow) = &snapshot.shadow_magic {
        render_shadow_magic_md(out, shadow);
    }
    if let Some(tn) = &snapshot.truenaming {
        render_truenaming_md(out, tn);
    }
    if let Some(martial) = &snapshot.martial_adept {
        render_martial_adept_md(out, martial);
    }
    if let Some(inc) = &snapshot.incarnum {
        render_incarnum_md(out, inc);
    }
}

fn render_pact_binding_md(out: &mut String, pact: &PactBindingSnapshot) {
    writeln!(out, "\n## Pact Binding\n").ok();
    writeln!(
        out,
        "- **Effective Binder Level:** {} (Binding Check {:+})",
        pact.effective_binder_level, pact.binding_check_bonus
    )
    .ok();
    writeln!(
        out,
        "- **Max Vestige Level:** {} (Max Simultaneous: {})",
        pact.max_vestige_level, pact.max_simultaneous_vestiges
    )
    .ok();
    if pact.pact_augmentations > 0 {
        writeln!(out, "- **Pact Augmentations:** {}", pact.pact_augmentations).ok();
    }
    if !pact.soul_guardian_immunities.is_empty() {
        writeln!(
            out,
            "- **Soul Guardian:** {}",
            pact.soul_guardian_immunities.join(", ")
        )
        .ok();
    }
    for vestige in &pact.bound_vestiges {
        let sign_state = if vestige.sign_shown {
            "sign shown"
        } else {
            "sign suppressed"
        };
        writeln!(
            out,
            "- **{}** (L{}): {} pact (check {} vs DC {}, {sign_state})",
            vestige.name,
            vestige.level,
            pact_quality_label(vestige.pact_quality),
            vestige.binding_check,
            vestige.binding_dc
        )
        .ok();
        if !vestige.granted_abilities.is_empty() {
            writeln!(
                out,
                "  - Granted Abilities: {}",
                vestige.granted_abilities.join(", ")
            )
            .ok();
        }
    }
}

fn render_shadow_magic_md(out: &mut String, shadow: &ShadowMagicSnapshot) {
    writeln!(out, "\n## Shadow Magic\n").ok();
    writeln!(
        out,
        "- **Effective Shadowcaster Level:** {} (Casting: {}, Save DC Base: {} [{}])",
        shadow.effective_shadowcaster_level,
        shadow.casting_ability,
        shadow.save_dc_base,
        shadow.save_dc_ability
    )
    .ok();
    writeln!(
        out,
        "- **Max Mystery Level:** {} ({})",
        shadow.max_mystery_level,
        mystery_grade_label(shadow.max_mystery_grade)
    )
    .ok();
    writeln!(
        out,
        "- **Known Limits:** {} fundamentals, {} mysteries",
        shadow.fundamentals_known_limit, shadow.mysteries_known_limit
    )
    .ok();
    for (mystery, spent) in &shadow.mysteries_cast_today {
        let remaining = shadow
            .mystery_uses_remaining
            .get(mystery)
            .copied()
            .unwrap_or(0);
        writeln!(
            out,
            "- **{mystery}:** {spent} spent ({remaining} remaining)"
        )
        .ok();
    }
}

fn render_truenaming_md(out: &mut String, tn: &TruenamingSnapshot) {
    writeln!(out, "\n## Truenaming\n").ok();
    writeln!(
        out,
        "- **Effective Truenamer Level:** {} (Truespeak {:+}, Save DC Base: {} [{}])",
        tn.effective_truenamer_level, tn.truespeak_bonus, tn.save_dc_base, tn.save_dc_ability
    )
    .ok();
    writeln!(
        out,
        "- **Known Limits:** Evolving Mind {}, Crafted Tool {}, Perfected Map {}",
        tn.evolving_mind_known_limit, tn.crafted_tool_known_limit, tn.perfected_map_known_limit
    )
    .ok();
    for (utterance, count) in &tn.utterances_spoken_today {
        let dc_mod = tn
            .law_of_resistance_modifiers
            .get(utterance)
            .copied()
            .unwrap_or(0);
        writeln!(
            out,
            "- **{utterance}:** {count} spoken today (Law of Resistance +{dc_mod} DC)"
        )
        .ok();
    }
}

fn render_martial_adept_md(out: &mut String, martial: &MartialAdeptSnapshot) {
    writeln!(out, "\n## Martial Adepts\n").ok();
    for track in &martial.tracks {
        writeln!(
            out,
            "- **{}:** IL {} (max L{}), Known {}, Readied {}, Stances {} ({})",
            track.class_id,
            track.initiator_level,
            track.max_maneuver_level,
            track.maneuvers_known_limit,
            track.maneuvers_readied_limit,
            track.stances_known_limit,
            track.disciplines.join(", ")
        )
        .ok();
    }
    if let Some(stance) = &martial.active_stance {
        writeln!(out, "- **Active Stance:** {stance}").ok();
    }
    if !martial.readied_maneuvers.is_empty() {
        writeln!(
            out,
            "- **Readied Maneuvers:** {}",
            martial.readied_maneuvers.join(", ")
        )
        .ok();
    }
    if !martial.expended_maneuvers.is_empty() {
        writeln!(
            out,
            "- **Expended Maneuvers:** {}",
            martial.expended_maneuvers.join(", ")
        )
        .ok();
    }
}

fn render_incarnum_md(out: &mut String, inc: &IncarnumSnapshot) {
    writeln!(out, "\n## Incarnum\n").ok();
    writeln!(
        out,
        "- **Meldshaper Level:** {} (Essentia Pool: {}, {} invested / {} uninvested)",
        inc.meldshaper_level,
        inc.essentia_pool,
        inc.invested_essentia_total,
        inc.uninvested_essentia
    )
    .ok();
    writeln!(
        out,
        "- **Limits:** Max Soulmelds {}, Max Chakra Binds {}, Base Capacity {}",
        inc.max_soulmelds, inc.max_chakra_binds, inc.base_essentia_capacity
    )
    .ok();
    if !inc.unlocked_chakras.is_empty() {
        writeln!(
            out,
            "- **Unlocked Chakras:** {}",
            inc.unlocked_chakras.join(", ")
        )
        .ok();
    }
    if !inc.shaped_soulmelds.is_empty() {
        writeln!(
            out,
            "- **Shaped Soulmelds:** {}",
            inc.shaped_soulmelds.join(", ")
        )
        .ok();
    }
    if !inc.chakra_binds.is_empty() {
        let binds = inc
            .chakra_binds
            .iter()
            .map(|(chakra, meld)| format!("{chakra} -> {meld}"))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "- **Chakra Binds:** {binds}").ok();
    }
    for (target, pts) in &inc.invested_essentia {
        let cap = inc
            .receptacle_capacities
            .get(target)
            .copied()
            .unwrap_or(inc.base_essentia_capacity);
        writeln!(out, "- **Essentia ({target}):** {pts} / {cap}").ok();
    }
}
