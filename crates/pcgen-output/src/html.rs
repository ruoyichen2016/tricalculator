//! Print-ready HTML character sheet renderer with domain-granular availability.

use crate::helpers::{
    active_lens_badge, creature_body_display, domain_unavailable_reasons, escape_html,
    extract_display_abilities, extract_display_skills, extract_multi_modal_weapons, fcb_summary,
    is_globally_unavailable, maneuver_summary, mystery_grade_label, pact_quality_label,
    ManeuverSummary,
};
use pcgen_engine_core::{
    CharacterSnapshot, IncarnumSnapshot, MartialAdeptSnapshot, PactBindingSnapshot,
    ShadowMagicSnapshot, SnapshotDomain, TruenamingSnapshot,
};
use std::fmt::Write as _;

const SHEET_STYLESHEET: &str = "\
<style>\
body{font-family:system-ui,-apple-system,sans-serif;margin:2rem;color:#222;background:#fff;line-height:1.35}\
h1{margin:0 0 .25rem 0}\
h2{margin:0 0 .45rem 0;padding-bottom:.2rem;border-bottom:1px solid #d4d4d4;font-size:1.1rem}\
.subtitle{color:#555;margin:0 0 1rem 0}\
.lens-badge{display:inline-block;padding:.1rem .45rem;border:1px solid #888;border-radius:3px;font-size:.82rem;background:#f5f5f5;margin-left:.4rem}\
.fcb-summary{color:#444;font-size:.9rem;margin:-.55rem 0 1rem 0}\
.sheet-card{border:1px solid #d8d8d8;border-radius:4px;padding:.75rem 1rem;margin:0 0 1rem 0;background:#fff}\
.stat-card,.spell-card,.non-vancian-card{break-inside:avoid;page-break-inside:avoid}\
.domain-alert{border:1px solid #b42318;border-left:4px solid #b42318;background:#fff7f7}\
.domain-alert h2{color:#7a1c14;border-bottom-color:#f0c4c0}\
.print-page-break{border:0;border-top:1px dashed #ccc;margin:1rem 0}\
table{border-collapse:collapse;width:100%;margin:.2rem 0 .75rem 0}\
th,td{border:1px solid #ccc;padding:.2rem .5rem;text-align:left;vertical-align:top}\
th{background:#f5f5f5}\
ul{margin:.2rem 0 .75rem 1.25rem;padding:0}\
.grid-skills{column-count:2;column-gap:2rem}\
.diagnostics{color:#a00}\
footer{margin-top:2rem;color:#777;font-size:.85rem}\
@page{size:letter;margin:.5in}\
@media print{\
body{margin:0;color:#000;background:#fff;font-size:10.5pt;line-height:1.3}\
.subtitle,footer{color:#222}\
.lens-badge{border-color:#000;background:#fff;color:#000}\
.sheet-card,.stat-card,.spell-card,.non-vancian-card,.domain-alert{\
border:1px solid #000;border-radius:0;background:#fff;box-shadow:none;\
break-inside:avoid;page-break-inside:avoid;padding:.5rem .65rem;margin:0 0 .6rem 0}\
.domain-alert{border-left:3px solid #000}\
.domain-alert h2{color:#000;border-bottom-color:#000}\
h1,h2,h3{break-after:avoid;page-break-after:avoid;border-bottom-color:#000}\
table,ul{break-inside:avoid;page-break-inside:avoid}\
th,td{border:1px solid #333;color:#000}\
th{background:#eee;-webkit-print-color-adjust:exact;print-color-adjust:exact}\
.print-page-break{border:0;margin:0;padding:0;height:0;break-before:page;page-break-before:always}\
.diagnostics{display:none}\
}\
</style>";

/// Render a character snapshot as a standalone, print-ready HTML character sheet.
pub fn render_html(snapshot: &CharacterSnapshot) -> String {
    if is_globally_unavailable(snapshot) {
        let reasons = snapshot
            .diagnostics
            .iter()
            .map(|reason| format!("<li>{}</li>", escape_html(reason)))
            .collect::<String>();
        return format!(
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>Derived values unavailable</title><body><h1>{}</h1><section role=\"alert\"><h2>Derived values: unavailable</h2><p>Unresolved diagnostics prevent publishing derived values. HP, BAB, saves, resource pools and companion values are unavailable.</p><ul>{reasons}</ul></section></body></html>",
            escape_html(&snapshot.name)
        );
    }

    let mut out = String::new();
    writeln!(
        out,
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title>{SHEET_STYLESHEET}</head><body>",
        escape_html(&snapshot.name)
    )
    .ok();
    writeln!(
        out,
        "<h1>{}</h1><p class=\"subtitle\">{} · Level {} <span class=\"lens-badge\">Rule Lens: {}</span></p>",
        escape_html(&snapshot.name),
        escape_html(&snapshot.race_id),
        snapshot.total_level,
        escape_html(&active_lens_badge(snapshot))
    )
    .ok();
    if let Some(fcb) = fcb_summary(snapshot) {
        writeln!(
            out,
            "<p class=\"fcb-summary\"><strong>Favored Class Bonus:</strong> {}</p>",
            escape_html(&fcb)
        )
        .ok();
    }

    render_rule_gaps_html(&mut out, snapshot);
    render_creature_body_html(&mut out, snapshot);
    render_stats_html(&mut out, snapshot);
    render_combat_and_saves_html(&mut out, snapshot);
    render_skills_html(&mut out, snapshot);
    render_abilities_html(&mut out, snapshot);

    let has_casting_block = has_spellcasting_section(snapshot) || has_psionics_section(snapshot);
    if has_casting_block {
        out.push_str("<hr class=\"print-page-break\">");
    }
    render_spellcasting_html(&mut out, snapshot);
    render_psionics_html(&mut out, snapshot);
    render_non_vancian_html(&mut out, snapshot);
    render_companions_html(&mut out, snapshot);
    render_equipment_html(&mut out, snapshot);
    render_traits_html(&mut out, snapshot);
    render_diagnostics_and_footer_html(&mut out, snapshot);

    out.push_str("</body></html>");
    out
}

fn write_domain_alert_html(out: &mut String, heading: &str, reasons: &[String]) {
    writeln!(
        out,
        "<section class=\"sheet-card domain-alert\" role=\"alert\"><h2>{heading}</h2><p>Derived values are unavailable for this domain:</p><ul>"
    )
    .ok();
    for reason in reasons {
        writeln!(out, "<li>{}</li>", escape_html(reason)).ok();
    }
    out.push_str("</ul></section>");
}

fn render_rule_gaps_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if snapshot.rule_gaps.is_empty() {
        return;
    }
    out.push_str("<section class=\"sheet-card\" role=\"alert\"><h2>Incomplete rule support</h2><p>The following mechanics are not implemented. These numbers do not certify a complete build.</p><ul>");
    for (rule, gap) in &snapshot.rule_gaps {
        write!(
            out,
            "<li><b>{}</b>: {}</li>",
            escape_html(rule),
            escape_html(gap)
        )
        .ok();
    }
    out.push_str("</ul></section>");
}

fn render_creature_body_html(out: &mut String, snapshot: &CharacterSnapshot) {
    let Some(body) = creature_body_display(snapshot) else {
        return;
    };
    out.push_str(
        "<section class=\"sheet-card stat-card\"><h2>Ancestry &amp; Creature Body</h2><table>",
    );
    if let Some(family) = &body.species_family {
        writeln!(
            out,
            "<tr><th>Species Family</th><td>{} ({})</td></tr>",
            escape_html(family),
            escape_html(&body.branch_axis)
        )
        .ok();
    }
    if let Some(prog) = &body.progression_summary {
        writeln!(
            out,
            "<tr><th>Progression</th><td>{}</td></tr>",
            escape_html(prog)
        )
        .ok();
    }
    if body.is_advanced_variant {
        writeln!(
            out,
            "<tr><th>Variant</th><td>Advanced Variant ({})</td></tr>",
            escape_html(&body.branch_axis)
        )
        .ok();
    }
    writeln!(
        out,
        "<tr><th>Creature Type</th><td>{}</td></tr>",
        escape_html(&body.type_and_subtypes)
    )
    .ok();
    if !body.counts_as.is_empty() {
        writeln!(
            out,
            "<tr><th>Counts As</th><td>{}</td></tr>",
            escape_html(&body.counts_as.join(", "))
        )
        .ok();
    }
    if !body.templates_timeline.is_empty() {
        writeln!(
            out,
            "<tr><th>Templates</th><td>{}</td></tr>",
            escape_html(&body.templates_timeline.join(" → "))
        )
        .ok();
    }
    if !body.active_racial_traits.is_empty() {
        writeln!(
            out,
            "<tr><th>Racial Traits</th><td>{}</td></tr>",
            escape_html(&body.active_racial_traits.join(", "))
        )
        .ok();
    }
    if let Some(note) = &body.hp_ability_note {
        writeln!(
            out,
            "<tr><th>Vitality / Saves</th><td>{}</td></tr>",
            escape_html(note)
        )
        .ok();
    }
    out.push_str("</table></section>");
}

fn render_stats_html(out: &mut String, snapshot: &CharacterSnapshot) {
    let ability_rows = extract_display_abilities(snapshot);
    if ability_rows.is_empty() {
        return;
    }
    out.push_str("<section class=\"sheet-card stat-card\"><h2>Ability Scores</h2><table>");
    out.push_str("<tr><th>Ability</th><th>Score</th></tr>");
    for row in &ability_rows {
        writeln!(
            out,
            "<tr><td>{}</td><td>{}</td></tr>",
            escape_html(&row.code),
            escape_html(&row.score_text())
        )
        .ok();
    }
    out.push_str("</table></section>");
}

fn render_combat_and_saves_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Combat) {
        write_domain_alert_html(out, "Combat", &reasons);
        return;
    }
    out.push_str("<section class=\"sheet-card stat-card\"><h2>Combat</h2><table>");
    writeln!(
        out,
        "<tr><th>HP</th><td>{}</td><th>BAB</th><td>{:+}</td></tr>",
        snapshot.hit_points, snapshot.base_attack_bonus
    )
    .ok();
    writeln!(
        out,
        "<tr><th>Melee</th><td>{:+}</td><th>Ranged</th><td>{:+}</td></tr>",
        snapshot.melee_attack, snapshot.ranged_attack
    )
    .ok();
    match maneuver_summary(snapshot) {
        ManeuverSummary::Dnd35Grapple { grapple } => {
            writeln!(
                out,
                "<tr><th>Grapple</th><td>{grapple:+}</td><th>Initiative</th><td>{:+}</td></tr>",
                snapshot.initiative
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
                "<tr><th>CMB</th><td>{cmb:+}</td><th>Initiative</th><td>{:+}</td></tr>",
                snapshot.initiative
            )
            .ok();
            writeln!(
                out,
                "<tr><th>CMD</th><td>{cmd}</td><th>Flat-footed CMD</th><td>{flat_footed_cmd}</td></tr>",
            )
            .ok();
        }
    }
    writeln!(
        out,
        "<tr><th>AC</th><td>{}</td><th>Touch</th><td>{}</td></tr>",
        snapshot.armor_class, snapshot.touch_ac
    )
    .ok();
    writeln!(
        out,
        "<tr><th>Flat-footed</th><td>{}</td><th>Armor / Shield</th><td>{} / {}</td></tr>",
        snapshot.flat_footed_ac, snapshot.armor_bonus, snapshot.shield_bonus
    )
    .ok();
    out.push_str("</table></section>");

    if !snapshot.saves.is_empty() {
        out.push_str("<section class=\"sheet-card stat-card\"><h2>Saving Throws</h2><table>");
        for (save, value) in &snapshot.saves {
            writeln!(
                out,
                "<tr><td>{}</td><td>{value:+}</td></tr>",
                escape_html(save)
            )
            .ok();
        }
        out.push_str("</table></section>");
    }

    let weapons = extract_multi_modal_weapons(snapshot);
    if !weapons.is_empty() {
        out.push_str("<section class=\"sheet-card stat-card\"><h2>Attacks</h2><table>");
        out.push_str(
            "<tr><th>Weapon</th><th>Mode</th><th>Attack</th><th>Damage</th><th>Crit</th><th>Notes</th></tr>",
        );
        for weapon in &weapons {
            for mode in &weapon.modes {
                writeln!(
                    out,
                    "<tr><td>{}</td><td>{}</td><td>{:+}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    escape_html(&weapon.name),
                    escape_html(&mode.mode_label),
                    mode.attack_bonus,
                    escape_html(&mode.damage),
                    escape_html(&mode.crit),
                    escape_html(&mode.notes.join(", "))
                )
                .ok();
            }
        }
        out.push_str("</table></section>");
    }
}

fn render_skills_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Skills) {
        write_domain_alert_html(out, "Skills", &reasons);
        return;
    }
    let (cut_name, rows) = extract_display_skills(snapshot);
    if rows.is_empty() {
        return;
    }
    out.push_str("<section class=\"sheet-card\"><h2>Skills</h2>");
    if let Some(cut) = cut_name {
        writeln!(
            out,
            "<p class=\"subtitle\">Skill Cut: {}</p>",
            escape_html(&cut)
        )
        .ok();
    }
    out.push_str("<div class=\"grid-skills\"><table>");
    out.push_str("<tr><th>Skill</th><th>Total</th></tr>");
    for row in &rows {
        writeln!(
            out,
            "<tr><td>{}</td><td>{:+}</td></tr>",
            escape_html(&row.display_label),
            row.total
        )
        .ok();
    }
    out.push_str("</table></div></section>");
}

fn render_abilities_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::General) {
        write_domain_alert_html(out, "Feats &amp; Abilities", &reasons);
        return;
    }
    if snapshot.active_abilities.is_empty() {
        return;
    }
    out.push_str("<section class=\"sheet-card\"><h2>Feats &amp; Abilities</h2><ul>");
    for ability in &snapshot.active_abilities {
        writeln!(out, "<li>{}</li>", escape_html(ability)).ok();
    }
    out.push_str("</ul></section>");
}

fn has_spellcasting_section(snapshot: &CharacterSnapshot) -> bool {
    !snapshot.is_domain_available(SnapshotDomain::Spellcasting)
        || !snapshot.caster_levels.is_empty()
        || !snapshot.spell_dcs.is_empty()
        || !snapshot.prepared_spells.is_empty()
        || !snapshot.spell_slots.is_empty()
        || !snapshot.domain_spells.is_empty()
}

fn has_psionics_section(snapshot: &CharacterSnapshot) -> bool {
    !snapshot.is_domain_available(SnapshotDomain::Psionics)
        || !snapshot.power_points.is_empty()
        || !snapshot.powers_known.is_empty()
}

fn render_spellcasting_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Spellcasting) {
        write_domain_alert_html(out, "Spellcasting", &reasons);
        return;
    }
    if !has_spellcasting_section(snapshot) {
        return;
    }
    out.push_str("<section class=\"sheet-card spell-card\"><h2>Spellcasting</h2>");
    if !snapshot.caster_levels.is_empty() {
        out.push_str("<table><tr><th>Class</th><th>Caster level</th></tr>");
        for (class_id, level) in &snapshot.caster_levels {
            writeln!(
                out,
                "<tr><td>{}</td><td>{level}</td></tr>",
                escape_html(class_id)
            )
            .ok();
        }
        out.push_str("</table>");
    }
    if !snapshot.spell_slots.is_empty() {
        out.push_str("<table><tr><th>Class | level</th><th>Slots</th></tr>");
        for (key, count) in &snapshot.spell_slots {
            writeln!(
                out,
                "<tr><td>{}</td><td>{count}</td></tr>",
                escape_html(key)
            )
            .ok();
        }
        out.push_str("</table>");
    }
    if !snapshot.spell_dcs.is_empty() {
        out.push_str("<table><tr><th>Spell</th><th>DC</th></tr>");
        for (spell, dc) in &snapshot.spell_dcs {
            writeln!(out, "<tr><td>{}</td><td>{dc}</td></tr>", escape_html(spell)).ok();
        }
        out.push_str("</table>");
    }
    if !snapshot.prepared_spells.is_empty() {
        out.push_str("<table><tr><th>Prepared spell</th><th>Count</th></tr>");
        for (spell, count) in &snapshot.prepared_spells {
            writeln!(
                out,
                "<tr><td>{}</td><td>{count}</td></tr>",
                escape_html(spell)
            )
            .ok();
        }
        out.push_str("</table>");
    }
    if !snapshot.domain_spells.is_empty() {
        out.push_str("<table><tr><th>Domain</th><th>Spells</th></tr>");
        for (domain, spells) in &snapshot.domain_spells {
            let names = spells
                .iter()
                .map(|spell| escape_html(&spell.name))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(
                out,
                "<tr><td>{}</td><td>{names}</td></tr>",
                escape_html(domain)
            )
            .ok();
        }
        out.push_str("</table>");
    }
    out.push_str("</section>");
}

fn render_psionics_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Psionics) {
        write_domain_alert_html(out, "Psionics", &reasons);
        return;
    }
    if snapshot.power_points.is_empty() && snapshot.powers_known.is_empty() {
        return;
    }
    out.push_str("<section class=\"sheet-card spell-card\"><h2>Psionics</h2>");
    if !snapshot.power_points.is_empty() {
        out.push_str("<table><tr><th>Manifester</th><th>Power points</th></tr>");
        for (class_id, points) in &snapshot.power_points {
            writeln!(
                out,
                "<tr><td>{}</td><td>{points}</td></tr>",
                escape_html(class_id)
            )
            .ok();
        }
        out.push_str("</table>");
    }
    if !snapshot.powers_known.is_empty() {
        out.push_str("<ul>");
        for (class_id, powers) in &snapshot.powers_known {
            writeln!(
                out,
                "<li><strong>{}</strong>: {}</li>",
                escape_html(class_id),
                powers
                    .iter()
                    .map(|power| escape_html(power))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
            .ok();
        }
        out.push_str("</ul>");
    }
    out.push_str("</section>");
}

fn render_companions_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::Companions) {
        write_domain_alert_html(out, "Companions", &reasons);
        return;
    }
    if snapshot.companions.is_empty() {
        return;
    }
    out.push_str("<section class=\"sheet-card stat-card\"><h2>Companions</h2><table>");
    out.push_str(
        "<tr><th>Type</th><th>Race</th><th>Master Level</th><th>HD Bonus</th><th>AC Bonus</th><th>Abilities</th></tr>",
    );
    for companion in &snapshot.companions {
        writeln!(
            out,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{:+}</td><td>{:+}</td><td>{}</td></tr>",
            escape_html(&companion.companion_type),
            escape_html(companion.race_id.as_deref().unwrap_or("—")),
            companion.master_level,
            companion.hit_dice_bonus,
            companion.armor_class_bonus,
            escape_html(&companion.abilities.join(", "))
        )
        .ok();
    }
    out.push_str("</table></section>");
}

fn render_equipment_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if !snapshot.is_domain_available(SnapshotDomain::Combat) || snapshot.equipment.is_empty() {
        return;
    }
    out.push_str("<section class=\"sheet-card\"><h2>Equipment</h2><table>");
    out.push_str(
        "<tr><th>Item</th><th>Cost</th><th>Armor</th><th>Max Dex</th><th>ACP</th><th>Type</th></tr>",
    );
    for item in &snapshot.equipment {
        writeln!(
            out,
            "<tr><td>{}</td><td>{:.2} gp</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape_html(&item.name),
            item.cost_gp,
            item.armor_bonus,
            item.max_dex_bonus
                .map(|value| value.to_string())
                .unwrap_or_else(|| "—".to_string()),
            item.armor_check_penalty,
            escape_html(&item.type_tags.join(", "))
        )
        .ok();
    }
    out.push_str("</table></section>");
}

fn render_traits_html(out: &mut String, snapshot: &CharacterSnapshot) {
    let combat_ok = snapshot.is_domain_available(SnapshotDomain::Combat);
    let general_ok = snapshot.is_domain_available(SnapshotDomain::General);

    let has_combat_traits = combat_ok
        && (!snapshot.vision.is_empty()
            || !snapshot.damage_reduction.is_empty()
            || snapshot.spell_resistance.is_some()
            || !snapshot.movement.is_empty()
            || !snapshot.natural_attacks.is_empty());
    let has_languages = general_ok && !snapshot.languages.is_empty();
    if !has_combat_traits && !has_languages {
        return;
    }

    out.push_str("<section class=\"sheet-card stat-card\"><h2>Traits</h2><ul>");
    if combat_ok && !snapshot.vision.is_empty() {
        writeln!(
            out,
            "<li><strong>Vision:</strong> {}</li>",
            escape_html(&snapshot.vision.join(", "))
        )
        .ok();
    }
    if combat_ok && !snapshot.damage_reduction.is_empty() {
        writeln!(
            out,
            "<li><strong>DR:</strong> {}</li>",
            escape_html(&snapshot.damage_reduction.join(", "))
        )
        .ok();
    }
    if combat_ok {
        if let Some(sr) = snapshot.spell_resistance {
            writeln!(out, "<li><strong>SR:</strong> {sr}</li>").ok();
        }
    }
    if has_languages {
        writeln!(
            out,
            "<li><strong>Languages:</strong> {}</li>",
            escape_html(&snapshot.languages.join(", "))
        )
        .ok();
    }
    if combat_ok && !snapshot.movement.is_empty() {
        let movement = snapshot
            .movement
            .iter()
            .map(|(mode, feet)| format!("{} {} ft", escape_html(mode), feet))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "<li><strong>Movement:</strong> {movement}</li>").ok();
    }
    if combat_ok && !snapshot.natural_attacks.is_empty() {
        writeln!(
            out,
            "<li><strong>Natural attacks:</strong> {}</li>",
            escape_html(&snapshot.natural_attacks.join(", "))
        )
        .ok();
    }
    out.push_str("</ul></section>");
}

fn render_diagnostics_and_footer_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if !snapshot.diagnostics.is_empty() {
        out.push_str("<section class=\"diagnostics\"><h2>Diagnostics</h2><ul>");
        for diagnostic in &snapshot.diagnostics {
            writeln!(out, "<li>{}</li>", escape_html(diagnostic)).ok();
        }
        out.push_str("</ul></section>");
    }

    if snapshot.is_domain_available(SnapshotDomain::General)
        && !snapshot.provenance.rules_fingerprint.is_empty()
    {
        writeln!(
            out,
            "<footer>{}</footer>",
            escape_html(&snapshot.provenance.render())
        )
        .ok();
    }
}

fn render_non_vancian_html(out: &mut String, snapshot: &CharacterSnapshot) {
    if let Some(reasons) = domain_unavailable_reasons(snapshot, SnapshotDomain::NonVancian) {
        write_domain_alert_html(out, "Non-Vancian", &reasons);
        return;
    }
    if let Some(pact) = &snapshot.pact_binding {
        render_pact_binding_html(out, pact);
    }
    if let Some(shadow) = &snapshot.shadow_magic {
        render_shadow_magic_html(out, shadow);
    }
    if let Some(tn) = &snapshot.truenaming {
        render_truenaming_html(out, tn);
    }
    if let Some(martial) = &snapshot.martial_adept {
        render_martial_adept_html(out, martial);
    }
    if let Some(inc) = &snapshot.incarnum {
        render_incarnum_html(out, inc);
    }
}

fn render_pact_binding_html(out: &mut String, pact: &PactBindingSnapshot) {
    out.push_str("<section class=\"sheet-card non-vancian-card\"><h2>Pact Binding</h2><table>");
    writeln!(
        out,
        "<tr><th>Effective Binder Level</th><td>{}</td><th>Binding Check</th><td>{:+}</td></tr>",
        pact.effective_binder_level, pact.binding_check_bonus
    )
    .ok();
    writeln!(
        out,
        "<tr><th>Max Vestige Level</th><td>{}</td><th>Max Simultaneous</th><td>{}</td></tr>",
        pact.max_vestige_level, pact.max_simultaneous_vestiges
    )
    .ok();
    out.push_str("</table>");
    if !pact.bound_vestiges.is_empty() {
        out.push_str("<table><tr><th>Vestige</th><th>Level</th><th>Pact</th><th>Check / DC</th><th>Granted Abilities</th></tr>");
        for vestige in &pact.bound_vestiges {
            writeln!(
                out,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{} / {}</td><td>{}</td></tr>",
                escape_html(&vestige.name),
                vestige.level,
                pact_quality_label(vestige.pact_quality),
                vestige.binding_check,
                vestige.binding_dc,
                escape_html(&vestige.granted_abilities.join(", "))
            )
            .ok();
        }
        out.push_str("</table>");
    }
    out.push_str("</section>");
}

fn render_shadow_magic_html(out: &mut String, shadow: &ShadowMagicSnapshot) {
    out.push_str("<section class=\"sheet-card non-vancian-card\"><h2>Shadow Magic</h2><table>");
    writeln!(
        out,
        "<tr><th>Effective Shadowcaster Level</th><td>{}</td><th>Save DC Base</th><td>{} ({})</td></tr>",
        shadow.effective_shadowcaster_level,
        shadow.save_dc_base,
        escape_html(&shadow.save_dc_ability)
    )
    .ok();
    writeln!(
        out,
        "<tr><th>Max Mystery Level</th><td>{} ({})</td><th>Casting Ability</th><td>{}</td></tr>",
        shadow.max_mystery_level,
        mystery_grade_label(shadow.max_mystery_grade),
        escape_html(&shadow.casting_ability)
    )
    .ok();
    out.push_str("</table>");
    if !shadow.mysteries_cast_today.is_empty() {
        out.push_str("<table><tr><th>Mystery</th><th>Spent</th><th>Remaining</th></tr>");
        for (mystery, spent) in &shadow.mysteries_cast_today {
            let remaining = shadow
                .mystery_uses_remaining
                .get(mystery)
                .copied()
                .unwrap_or(0);
            writeln!(
                out,
                "<tr><td>{}</td><td>{spent}</td><td>{remaining}</td></tr>",
                escape_html(mystery)
            )
            .ok();
        }
        out.push_str("</table>");
    }
    out.push_str("</section>");
}

fn render_truenaming_html(out: &mut String, tn: &TruenamingSnapshot) {
    out.push_str("<section class=\"sheet-card non-vancian-card\"><h2>Truenaming</h2><table>");
    writeln!(
        out,
        "<tr><th>Effective Truenamer Level</th><td>{}</td><th>Truespeak</th><td>{:+}</td></tr>",
        tn.effective_truenamer_level, tn.truespeak_bonus
    )
    .ok();
    writeln!(
        out,
        "<tr><th>Known Limits (EM / CT / PM)</th><td>{} / {} / {}</td><th>Save DC Base</th><td>{} ({})</td></tr>",
        tn.evolving_mind_known_limit,
        tn.crafted_tool_known_limit,
        tn.perfected_map_known_limit,
        tn.save_dc_base,
        escape_html(&tn.save_dc_ability)
    )
    .ok();
    out.push_str("</table>");
    if !tn.utterances_spoken_today.is_empty() {
        out.push_str(
            "<table><tr><th>Utterance</th><th>Spoken Today</th><th>Law of Resistance</th></tr>",
        );
        for (utterance, count) in &tn.utterances_spoken_today {
            let dc_mod = tn
                .law_of_resistance_modifiers
                .get(utterance)
                .copied()
                .unwrap_or(0);
            writeln!(
                out,
                "<tr><td>{}</td><td>{count}</td><td>+{dc_mod} DC</td></tr>",
                escape_html(utterance)
            )
            .ok();
        }
        out.push_str("</table>");
    }
    out.push_str("</section>");
}

fn render_martial_adept_html(out: &mut String, martial: &MartialAdeptSnapshot) {
    out.push_str("<section class=\"sheet-card non-vancian-card\"><h2>Martial Adepts</h2><table>");
    out.push_str("<tr><th>Class</th><th>IL</th><th>Max Level</th><th>Known / Readied / Stances</th><th>Disciplines</th></tr>");
    for track in &martial.tracks {
        writeln!(
            out,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{} / {} / {}</td><td>{}</td></tr>",
            escape_html(&track.class_id),
            track.initiator_level,
            track.max_maneuver_level,
            track.maneuvers_known_limit,
            track.maneuvers_readied_limit,
            track.stances_known_limit,
            escape_html(&track.disciplines.join(", "))
        )
        .ok();
    }
    out.push_str("</table><ul>");
    if let Some(stance) = &martial.active_stance {
        writeln!(
            out,
            "<li><strong>Active Stance:</strong> {}</li>",
            escape_html(stance)
        )
        .ok();
    }
    if !martial.readied_maneuvers.is_empty() {
        writeln!(
            out,
            "<li><strong>Readied Maneuvers:</strong> {}</li>",
            escape_html(&martial.readied_maneuvers.join(", "))
        )
        .ok();
    }
    if !martial.expended_maneuvers.is_empty() {
        writeln!(
            out,
            "<li><strong>Expended Maneuvers:</strong> {}</li>",
            escape_html(&martial.expended_maneuvers.join(", "))
        )
        .ok();
    }
    out.push_str("</ul></section>");
}

fn render_incarnum_html(out: &mut String, inc: &IncarnumSnapshot) {
    out.push_str("<section class=\"sheet-card non-vancian-card\"><h2>Incarnum</h2><table>");
    writeln!(
        out,
        "<tr><th>Meldshaper Level</th><td>{}</td><th>Essentia Pool</th><td>{} ({} invested / {} uninvested)</td></tr>",
        inc.meldshaper_level,
        inc.essentia_pool,
        inc.invested_essentia_total,
        inc.uninvested_essentia
    )
    .ok();
    writeln!(
        out,
        "<tr><th>Max Soulmelds / Binds</th><td>{} / {}</td><th>Base Capacity</th><td>{}</td></tr>",
        inc.max_soulmelds, inc.max_chakra_binds, inc.base_essentia_capacity
    )
    .ok();
    out.push_str("</table><ul>");
    if !inc.unlocked_chakras.is_empty() {
        writeln!(
            out,
            "<li><strong>Unlocked Chakras:</strong> {}</li>",
            escape_html(&inc.unlocked_chakras.join(", "))
        )
        .ok();
    }
    if !inc.shaped_soulmelds.is_empty() {
        writeln!(
            out,
            "<li><strong>Shaped Soulmelds:</strong> {}</li>",
            escape_html(&inc.shaped_soulmelds.join(", "))
        )
        .ok();
    }
    if !inc.chakra_binds.is_empty() {
        let binds = inc
            .chakra_binds
            .iter()
            .map(|(chakra, meld)| format!("{} &rarr; {}", escape_html(chakra), escape_html(meld)))
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "<li><strong>Chakra Binds:</strong> {binds}</li>").ok();
    }
    if !inc.invested_essentia.is_empty() {
        let inv = inc
            .invested_essentia
            .iter()
            .map(|(target, pts)| {
                let cap = inc
                    .receptacle_capacities
                    .get(target)
                    .copied()
                    .unwrap_or(inc.base_essentia_capacity);
                format!("{} ({pts}/{cap})", escape_html(target))
            })
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(out, "<li><strong>Invested Essentia:</strong> {inv}</li>").ok();
    }
    out.push_str("</ul></section>");
}
