//! Page 1: Hero Dashboard.
//!
//! Layout (`550pt` total width):
//! - Left (`160pt`): 3-Save rack + `FacetMask`-projected Skills table.
//! - Center (`216pt`): 6-Medallion Orbital Ability Arc + Portrait medallion,
//!   Initiative / Heater-Shield AC / Speed Triptych, Vitality & CMB/CMD bar.
//! - Right (`152pt`): Multi-Modal Attack & Mechanism cards + Defenses/Senses.

use crate::escape::{encode_tex_clamped, encode_tex_text, format_signed};
use crate::pages::appendix::OverflowCollector;
use crate::pages::write_suppressed_notice;
use crate::view_model::{CombatView, CoreStatsView, DomainSection, SheetViewModel, SkillsView};
use std::fmt::Write as _;

const LEFT_W: u32 = 160;
const CENTER_W: u32 = 216;
const RIGHT_W: u32 = 152;
const ROMAN_SLOTS: [&str; 6] = ["i", "ii", "iii", "iv", "v", "vi"];

pub(crate) fn render_hero_body(
    out: &mut String,
    vm: &SheetViewModel,
    overflow: &mut OverflowCollector,
) {
    out.push_str("\\noindent\n");
    // Left column: Saves + Skills
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{LEFT_W}pt}}");
    render_saves_panel(out, &vm.combat);
    out.push_str("\\vspace{5pt}\n");
    render_skills_panel(out, &vm.skills, overflow);
    out.push_str("\\end{minipage}\\hfill\n");

    // Center column: Orbital Ability Arc + Triptych + Vitality & Maneuvers + PF1 FCB
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{CENTER_W}pt}}");
    render_orbital_ability_section(out, vm);
    out.push_str("\\vspace{3pt}\n");
    render_triptych_and_vitality(out, &vm.combat, &vm.core_stats);
    out.push_str("\\end{minipage}\\hfill\n");

    // Right column: Multi-Modal Attacks & Mechanisms + Senses/Defenses/Archetypes
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{RIGHT_W}pt}}");
    render_attacks_and_mechanisms(out, &vm.combat, overflow);
    out.push_str("\\vspace{5pt}\n");
    render_defenses_panel(out, &vm.combat, &vm.core_stats);
    out.push_str("\\end{minipage}\n");
}

fn render_saves_panel(out: &mut String, combat: &DomainSection<CombatView>) {
    let _ = writeln!(out, "\\begin{{gladiusPanel}}{{{LEFT_W}}}{{Saving Throws}}");
    match combat {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, LEFT_W, *domain, reasons);
        }
        DomainSection::Available(c) => {
            out.push_str("\\begin{tabularx}{\\linewidth}{@{} >{\\centering\\arraybackslash}X >{\\centering\\arraybackslash}X >{\\centering\\arraybackslash}X @{}}\n");
            let _ = writeln!(
                out,
                "\\gladiusFontMicro\\bfseries\\color{{GladiusGoldDark}} {} & \\gladiusFontMicro\\bfseries\\color{{GladiusGoldDark}} {} & \\gladiusFontMicro\\bfseries\\color{{GladiusGoldDark}} {} \\\\",
                encode_tex_text(&c.saves[0].label.to_ascii_uppercase()),
                encode_tex_text(&c.saves[1].label.to_ascii_uppercase()),
                encode_tex_text(&c.saves[2].label.to_ascii_uppercase()),
            );
            let _ = writeln!(
                out,
                "\\gladiusFontNum\\bfseries {} & \\gladiusFontNum\\bfseries {} & \\gladiusFontNum\\bfseries {} \\\\",
                format_signed(c.saves[0].total),
                format_signed(c.saves[1].total),
                format_signed(c.saves[2].total),
            );
            out.push_str("\\bottomrule\n\\end{tabularx}\n");
            if let Some(prov) = &c.saves_provenance_line {
                let _ = writeln!(
                    out,
                    "\\vspace{{1.5pt}}{{\\gladiusFontMicro\\color{{GladiusMuted}}{}}}\n",
                    encode_tex_clamped(prov, 56)
                );
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_skills_panel(
    out: &mut String,
    skills: &DomainSection<SkillsView>,
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(out, "\\begin{{gladiusPanel}}{{{LEFT_W}}}{{Skills}}");
    match skills {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, LEFT_W, *domain, reasons);
        }
        DomainSection::Available(sk) => {
            let _ = writeln!(
                out,
                "{{\\gladiusFontCaption\\color{{GladiusMuted}}Cut: {} \\hfill Pts: {}}}\\\\[2pt]",
                encode_tex_clamped(&sk.cut_name, 20),
                sk.skill_points
            );
            if sk.rows.is_empty() {
                out.push_str(
                    "{\\gladiusFontCaption\\color{GladiusMuted}No ranked skills recorded.}\n",
                );
            } else {
                out.push_str("\\begin{tabularx}{\\linewidth}{@{} X c r @{}}\n");
                out.push_str("\\gladiusFontMicro\\bfseries Skill & \\gladiusFontMicro\\bfseries Key & \\gladiusFontMicro\\bfseries Mod \\\\\n\\midrule\n");
                let max_rows = 24usize;
                for row in sk.rows.iter().take(max_rows) {
                    let name_text = if row.notes.is_empty() {
                        encode_tex_clamped(&row.name, 22)
                    } else {
                        let note_str = encode_tex_clamped(&row.notes.join(", "), 18);
                        format!(
                            "{} {{\\gladiusFontMicro\\color{{GladiusMuted}}{{[}}{note_str}{{]}}}}",
                            encode_tex_clamped(&row.name, 15)
                        )
                    };
                    let _ = writeln!(
                        out,
                        "\\gladiusFontCaption {name_text} & \\gladiusFontMicro\\color{{GladiusMuted}}{} & \\gladiusFontCaption\\bfseries {} \\\\",
                        encode_tex_clamped(&row.key_ability, 4),
                        format_signed(row.total)
                    );
                }
                if sk.rows.len() > max_rows {
                    let extra = sk.rows.len() - max_rows;
                    overflow
                        .skills
                        .extend(sk.rows.iter().skip(max_rows).cloned());
                    let _ = writeln!(
                        out,
                        "\\multicolumn{{3}}{{@{{}}r@{{}}}}{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more skills — see Appendix)}} \\\\"
                    );
                }
                out.push_str("\\bottomrule\n\\end{tabularx}\n");
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_orbital_ability_section(out: &mut String, vm: &SheetViewModel) {
    match &vm.core_stats {
        DomainSection::Suppressed { domain, reasons } => {
            let _ = writeln!(
                out,
                "\\begin{{gladiusPanel}}{{{CENTER_W}}}{{Ability Scores \\& Core Chassis}}"
            );
            write_suppressed_notice(out, CENTER_W, *domain, reasons);
            out.push_str("\\end{gladiusPanel}\n");
        }
        DomainSection::Available(core) => {
            for (idx, ab) in core.abilities.iter().enumerate() {
                let (mod_str, score_str) = if ab.is_nonability {
                    (encode_tex_text("—"), encode_tex_text("—"))
                } else {
                    (format_signed(ab.modifier), ab.score.to_string())
                };
                let _ = writeln!(
                    out,
                    "\\gladiusSetAbility{{{}}}{{{}}}{{{}}}{{{}}}",
                    ROMAN_SLOTS[idx],
                    encode_tex_text(&ab.code),
                    mod_str,
                    score_str
                );
            }
            let _ = writeln!(
                out,
                "\\gladiusRenderOrbitalArc{{{}}}{{{}}}",
                encode_tex_clamped(&vm.portrait_monogram, 4),
                encode_tex_clamped(&vm.portrait_caption, 24)
            );
        }
    }
}

fn render_triptych_and_vitality(
    out: &mut String,
    combat: &DomainSection<CombatView>,
    core: &DomainSection<CoreStatsView>,
) {
    match combat {
        DomainSection::Suppressed { domain, reasons } => {
            let _ = writeln!(
                out,
                "\\begin{{gladiusPanel}}{{{CENTER_W}}}{{Defense, Vitality \\& Maneuvers}}"
            );
            write_suppressed_notice(out, CENTER_W, *domain, reasons);
            out.push_str("\\end{gladiusPanel}\n");
        }
        DomainSection::Available(c) => {
            let touch_ff = format!("T {} / FF {}", c.touch_ac, c.flat_footed_ac);
            let _ = writeln!(
                out,
                "\\gladiusRenderTriptych{{{}}}{{{}}}{{{}}}{{{}}}{{{}}}",
                format_signed(c.initiative),
                c.armor_class,
                encode_tex_text(&touch_ff),
                encode_tex_clamped(&c.primary_speed, 10),
                encode_tex_clamped(&c.speed_modes, 18)
            );
            out.push_str("\\vspace{4pt}\n");

            // Vitality & Armor Breakdown panel
            let _ = writeln!(
                out,
                "\\begin{{gladiusPanel}}{{{CENTER_W}}}{{Vitality \\& Maneuvers}}"
            );
            let temp_str = c
                .temp_hp
                .map_or_else(|| "—".to_string(), |v| format!("{v:+}"));
            let dr_str = if c.dr.is_empty() {
                "—".to_string()
            } else {
                encode_tex_clamped(&c.dr.join(", "), 24)
            };
            let sr_str = c.sr.map_or_else(|| "—".to_string(), |v| v.to_string());

            out.push_str("\\begin{tabularx}{\\linewidth}{@{} X r X r @{}}\n");
            let _ = writeln!(
                out,
                "\\textbf{{HP}} & \\gladiusFontSubhead\\bfseries {} & \\textbf{{Temp HP}} & {} \\\\",
                c.hit_points,
                encode_tex_text(&temp_str)
            );
            let _ = writeln!(
                out,
                "\\textbf{{BAB}} & {} & \\textbf{{Armor/Shld}} & {:+} / {:+} \\\\",
                format_signed(c.bab),
                c.armor_bonus,
                c.shield_bonus
            );
            let _ = writeln!(
                out,
                "\\textbf{{Melee}} & {} & \\textbf{{Ranged}} & {} \\\\",
                format_signed(c.melee_attack),
                format_signed(c.ranged_attack)
            );
            let secondary_lbl = c
                .maneuver_secondary_label
                .as_deref()
                .map(encode_tex_text)
                .unwrap_or_else(|| "Reach".to_string());
            let secondary_val = c
                .maneuver_secondary_value
                .as_deref()
                .map(encode_tex_text)
                .unwrap_or_else(|| {
                    c.reach_feet
                        .map_or_else(|| "5 ft".to_string(), |r| format!("{r} ft"))
                });
            let _ = writeln!(
                out,
                "\\textbf{{{}}} & {} & \\textbf{{{secondary_lbl}}} & {secondary_val} \\\\",
                encode_tex_text(&c.maneuver_primary_label),
                encode_tex_text(&c.maneuver_primary_value)
            );
            let _ = writeln!(
                out,
                "\\textbf{{DR}} & {dr_str} & \\textbf{{SR}} & {sr_str} \\\\"
            );
            out.push_str("\\bottomrule\n\\end{tabularx}\n");
            if let Some(prov) = &c.ac_provenance_line {
                let _ = writeln!(
                    out,
                    "\\vspace{{1.5pt}}{{\\gladiusFontMicro\\color{{GladiusMuted}}\\textbf{{AC:}} {}}}\n",
                    encode_tex_clamped(prov, 62)
                );
            }
            let _ = writeln!(
                out,
                "\\vspace{{2pt}}{{\\gladiusFontMicro\\color{{GladiusMuted}}{}}}\n",
                encode_tex_clamped(&c.maneuver_slot_note, 64)
            );
            if let DomainSection::Available(cs) = core {
                if let Some(note) = &cs.hp_ability_annotation {
                    let _ = writeln!(
                        out,
                        "\\par\\vspace{{1pt}}{{\\gladiusFontMicro\\bfseries\\color{{GladiusGoldDark}}{}}}\n",
                        encode_tex_clamped(note, 52)
                    );
                }
                if !cs.fcb_progress.is_empty() {
                    let _ = writeln!(out, "\\gladiusRule{{{CENTER_W}}}");
                    out.push_str("{\\gladiusFontMicro\\bfseries\\color{GladiusArcane}FAVORED CLASS BONUS PROGRESS}\\\\[1pt]\n");
                    for fcb in cs.fcb_progress.iter().take(3) {
                        let _ = writeln!(
                            out,
                            "{{\\gladiusFontMicro\\textbf{{{}:{}}} {}}} \\gladiusSlotPips{{{}}}{{{}}} \\gladiusBadge{{+{}}}\\\\[1pt]",
                            encode_tex_clamped(&fcb.class_family, 12),
                            encode_tex_clamped(&fcb.option_id, 12),
                            encode_tex_text(&fcb.exact_fraction),
                            fcb.progress_den.min(6),
                            fcb.progress_num.min(6),
                            fcb.granted
                        );
                    }
                    if cs.fcb_progress.len() > 3 {
                        let extra = cs.fcb_progress.len() - 3;
                        let _ = writeln!(
                            out,
                            "{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more FCB tracks on Page 4)}}\n"
                        );
                    }
                }
            }
            out.push_str("\\end{gladiusPanel}\n");
        }
    }
}

fn render_attacks_and_mechanisms(
    out: &mut String,
    combat: &DomainSection<CombatView>,
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{RIGHT_W}}}{{Attacks \\& Mechanisms}}"
    );
    match combat {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, RIGHT_W, *domain, reasons);
        }
        DomainSection::Available(c) => {
            if let Some(grip) = &c.wield_topology_summary {
                let _ = writeln!(
                    out,
                    "\\gladiusBadge{{WIELD}} {{\\gladiusFontMicro\\color{{GladiusMuted}}{}}}\\\\[2.5pt]",
                    encode_tex_clamped(grip, 32)
                );
            }

            let max_weapons = if c.mechanism_cards.is_empty() { 4 } else { 3 };
            for card in c.attack_cards.iter().take(max_weapons) {
                let _ = writeln!(
                    out,
                    "\\textbf{{{}}}\\\\[1pt]",
                    encode_tex_clamped(&card.weapon_name, 24)
                );
                out.push_str("\\begin{tabularx}{\\linewidth}{@{} l r X @{}}\n");
                for line in card.lines.iter().take(3) {
                    let _ = writeln!(
                        out,
                        "\\gladiusFontMicro\\color{{GladiusGoldDark}}{} & \\gladiusFontCaption\\bfseries {} & \\gladiusFontCaption {} ({}) \\\\",
                        encode_tex_clamped(&line.mode_label, 14),
                        encode_tex_text(&line.attack_bonus),
                        encode_tex_clamped(&line.damage, 12),
                        encode_tex_clamped(&line.crit, 10)
                    );
                    if !line.tags.is_empty() && line.tags != "—" {
                        let _ = writeln!(
                            out,
                            "\\multicolumn{{3}}{{@{{}}l@{{}}}}{{\\gladiusFontMicro\\color{{GladiusMuted}}{}}} \\\\",
                            encode_tex_clamped(&line.tags, 32)
                        );
                    }
                }
                if card.lines.len() > 3 {
                    let extra = card.lines.len() - 3;
                    let _ = writeln!(
                        out,
                        "\\multicolumn{{3}}{{@{{}}r@{{}}}}{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more modes)}} \\\\"
                    );
                }
                out.push_str("\\bottomrule\n\\end{tabularx}\\vspace{2.5pt}\n");
            }
            if c.attack_cards.len() > max_weapons {
                let extra = c.attack_cards.len() - max_weapons;
                overflow
                    .weapons
                    .extend(c.attack_cards.iter().skip(max_weapons).cloned());
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more weapons — see Appendix)}}\\\\[2pt]"
                );
            }

            if !c.mechanism_cards.is_empty() {
                let _ = writeln!(out, "\\gladiusRule{{{RIGHT_W}}}");
                let max_mechs = if c.attack_cards.len() <= 2 { 5 } else { 4 };
                for mech in c.mechanism_cards.iter().take(max_mechs) {
                    let _ = writeln!(
                        out,
                        "\\textbf{{{}}} \\gladiusBadge{{{}}}\\\\",
                        encode_tex_clamped(&mech.name, 20),
                        encode_tex_clamped(&mech.action_cost, 12)
                    );
                    let _ = writeln!(
                        out,
                        "{{\\gladiusFontMicro\\color{{GladiusMuted}}{}}}\\\\",
                        encode_tex_clamped(&mech.summary, 48)
                    );
                    if mech.uses_max > 0 {
                        let _ = writeln!(
                            out,
                            "\\gladiusSlotPips{{{}}}{{{}}}\\\\[2pt]",
                            mech.uses_max, mech.uses_remaining
                        );
                    }
                }
                if c.mechanism_cards.len() > max_mechs {
                    let extra = c.mechanism_cards.len() - max_mechs;
                    overflow
                        .mechanisms
                        .extend(c.mechanism_cards.iter().skip(max_mechs).cloned());
                    let _ = writeln!(
                        out,
                        "{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more mechanisms — see Appendix)}}"
                    );
                }
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_defenses_panel(
    out: &mut String,
    combat: &DomainSection<CombatView>,
    core: &DomainSection<CoreStatsView>,
) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{RIGHT_W}}}{{Senses \\& Special Defenses}}"
    );
    let mut lines: Vec<String> = Vec::new();
    if let DomainSection::Available(cs) = core {
        let type_display = if cs.subtypes.is_empty() {
            cs.creature_type.clone()
        } else {
            format!("{} ({})", cs.creature_type, cs.subtypes.join(", "))
        };
        lines.push(format!(
            "\\textbf{{Type:}} {} ({})",
            encode_tex_clamped(&type_display, 38),
            encode_tex_text(&cs.size_label)
        ));
        if let Some(species) = &cs.species_branch_label {
            lines.push(format!(
                "\\textbf{{Ancestry:}} {}",
                encode_tex_clamped(species, 36)
            ));
        }
        if let Some(prog) = &cs.progression_badge {
            lines.push(format!(
                "\\textbf{{Progression:}} \\gladiusBadge{{{}}}",
                encode_tex_clamped(prog, 28)
            ));
        } else if cs.is_advanced_variant {
            lines.push("\\textbf{Variant:} \\gladiusBadge{Advanced}".to_string());
        }
        if !cs.active_archetypes.is_empty() {
            let badges: Vec<String> = cs
                .active_archetypes
                .iter()
                .take(3)
                .map(|a| format!("\\gladiusBadge{{{}}}", encode_tex_clamped(a, 24)))
                .collect();
            let suffix = if cs.active_archetypes.len() > 3 {
                format!(" (+{})", cs.active_archetypes.len() - 3)
            } else {
                String::new()
            };
            lines.push(format!(
                "\\textbf{{Archetypes:}} {}{suffix}",
                badges.join(" ")
            ));
        }
        if !cs.active_racial_traits.is_empty() {
            lines.push(format!(
                "\\textbf{{Racial Traits:}} {}",
                encode_tex_clamped(&cs.active_racial_traits.join(", "), 44)
            ));
        }
        if !cs.template_badges.is_empty() {
            let badges: Vec<String> = cs
                .template_badges
                .iter()
                .take(3)
                .map(|b| format!("\\gladiusBadge{{{}}}", encode_tex_clamped(b, 26)))
                .collect();
            lines.push(format!("\\textbf{{Templates:}} {}", badges.join(" ")));
        }
        if !cs.immunities.is_empty() {
            lines.push(format!(
                "\\textbf{{Immunities:}} {}",
                encode_tex_clamped(&cs.immunities.join(", "), 48)
            ));
        }
    }
    if let DomainSection::Available(cb) = combat {
        if !cb.vision.is_empty() {
            lines.push(format!(
                "\\textbf{{Vision:}} {}",
                encode_tex_clamped(&cb.vision.join(", "), 48)
            ));
        }
        if let Some(ud) = &cb.uncanny_dodge {
            lines.push(format!(
                "\\textbf{{Defense:}} {}",
                encode_tex_clamped(ud, 40)
            ));
        }
        if let Some(turn) = &cb.turning {
            lines.push(format!(
                "\\textbf{{Channel/Turn:}} {}",
                encode_tex_clamped(turn, 40)
            ));
        }
    }
    if lines.is_empty() {
        out.push_str(
            "{\\gladiusFontCaption\\color{GladiusMuted}Standard humanoid senses and defenses.}\n",
        );
    } else {
        for line in lines {
            let _ = writeln!(out, "{{\\gladiusFontCaption {line}}}\\\\[1.5pt]");
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}
