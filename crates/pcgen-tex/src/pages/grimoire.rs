//! Page 2: Grimoire, `ArcanistHybrid`, Psionics & Non-Vancian Racks.
//!
//! Renders a 3-column 0–9 spellcasting layout with Caster Level, Spell DCs,
//! Concentration, Metamagic notes, and PDF 1.7 vector slot pips, plus dedicated
//! sections for `ArcanistHybrid`, Psionics, and all 5 Non-Vancian subsystems.

use crate::escape::{encode_tex_clamped, encode_tex_text, format_signed};
use crate::pages::appendix::{OverflowCollector, OverflowSpellGroup};
use crate::pages::write_suppressed_notice;
use crate::view_model::{
    ArcanistRackView, DomainSection, NonVancianView, PsionicsView, SheetViewModel, SpellLevelRack,
    SpellcastingView,
};
use std::fmt::Write as _;

const FULL_W: u32 = 550;
const COL3_W: u32 = 176;
const COL2_W: u32 = 268;

pub(crate) fn render_grimoire_body(
    out: &mut String,
    vm: &SheetViewModel,
    overflow: &mut OverflowCollector,
) {
    render_spellcasting_section(out, &vm.spellcasting, overflow);
    out.push_str("\\vspace{6pt}\n");

    out.push_str("\\noindent\n");
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL2_W}pt}}");
    render_psionics_section(out, &vm.psionics);
    out.push_str("\\end{minipage}\\hfill\n");
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL2_W}pt}}");
    render_non_vancian_section(out, &vm.non_vancian);
    out.push_str("\\end{minipage}\n");
}

fn render_spellcasting_section(
    out: &mut String,
    casting: &DomainSection<SpellcastingView>,
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Spellcasting Grimoire (Levels 0–9)}}"
    );
    match casting {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, FULL_W, *domain, reasons);
        }
        DomainSection::Available(sc) => {
            render_casting_summary_bar(out, sc);
            if sc.tracks.is_empty() && sc.arcanist_racks.is_empty() {
                out.push_str(
                    "{\\gladiusFontCaption\\color{GladiusMuted}No Vancian spellcasting tracks active on this character.}\\\\[3pt]\n",
                );
            } else {
                render_three_column_spell_racks(out, sc, overflow);
            }
            if !sc.arcanist_racks.is_empty() {
                render_arcanist_hybrid_racks(out, &sc.arcanist_racks, overflow);
            }
            if !sc.domain_spells.is_empty() || !sc.metamagic_notes.is_empty() {
                render_domains_and_metamagic(out, sc, overflow);
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_casting_summary_bar(out: &mut String, sc: &SpellcastingView) {
    if sc.tracks.is_empty() && sc.prohibited_spells.is_empty() {
        return;
    }
    out.push_str("\\begin{tabularx}{\\linewidth}{@{} l c l X @{}}\n");
    out.push_str("\\gladiusFontMicro\\bfseries Track & \\gladiusFontMicro\\bfseries CL & \\gladiusFontMicro\\bfseries Concentration & \\gladiusFontMicro\\bfseries Notes \\\\\n\\midrule\n");
    for track in &sc.tracks {
        let mut notes = Vec::new();
        if sc.caster_level_bonus != 0 {
            notes.push(format!("Domain CL {:+}", sc.caster_level_bonus));
        }
        if sc.has_spellbook {
            notes.push("Spellbook".to_string());
        }
        if !sc.prohibited_spells.is_empty() {
            notes.push(format!(
                "Prohibited: {}",
                sc.prohibited_spells
                    .iter()
                    .take(2)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let note_text = if notes.is_empty() {
            "—".to_string()
        } else {
            encode_tex_clamped(&notes.join(" · "), 56)
        };
        let _ = writeln!(
            out,
            "\\textbf{{{}}} & {} & {} & {note_text} \\\\",
            encode_tex_clamped(&track.class_name, 20),
            track.caster_level,
            encode_tex_clamped(&track.concentration, 18)
        );
    }
    out.push_str("\\bottomrule\n\\end{tabularx}\\vspace{4pt}\n");
}

fn render_three_column_spell_racks(
    out: &mut String,
    sc: &SpellcastingView,
    overflow: &mut OverflowCollector,
) {
    let mut flat_racks: Vec<(String, &SpellLevelRack)> = Vec::new();
    for track in &sc.tracks {
        for rack in &track.racks {
            flat_racks.push((track.class_name.clone(), rack));
        }
    }
    if flat_racks.is_empty() {
        return;
    }

    let dense_grimoire = flat_racks.len() > 10 || !sc.arcanist_racks.is_empty();
    let max_racks_per_col = if dense_grimoire { 4usize } else { 5usize };
    let max_spells_inline = if dense_grimoire { 4usize } else { 5usize };

    // Partition levels across 3 balanced visual columns (e.g. L0–L3, L4–L6, L7–L9).
    let mut cols: [Vec<(String, &SpellLevelRack)>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for item in flat_racks {
        let col_idx = match item.1.level {
            0..=3 => 0,
            4..=6 => 1,
            _ => 2,
        };
        cols[col_idx].push(item);
    }

    out.push_str("\\noindent\n");
    for (idx, col) in cols.iter().enumerate() {
        let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL3_W}pt}}");
        if col.is_empty() {
            let range_lbl = match idx {
                0 => "Levels 0–3",
                1 => "Levels 4–6",
                _ => "Levels 7–9",
            };
            let _ = writeln!(
                out,
                "{{\\gladiusFontMicro\\color{{GladiusMuted}}{range_lbl}: —}}"
            );
        } else {
            for (cls, rack) in col.iter().take(max_racks_per_col) {
                let dc_str = rack
                    .save_dc
                    .map_or_else(|| "DC —".to_string(), |dc| format!("DC {dc}"));
                let _ = writeln!(
                    out,
                    "\\gladiusBadge{{L{} {}}} \\hfill {{\\gladiusFontMicro\\bfseries\\color{{GladiusGoldDark}}{dc_str}}}\\\\[1.5pt]",
                    rack.level,
                    encode_tex_clamped(cls, 12)
                );
                let _ = writeln!(
                    out,
                    "\\gladiusSlotPips{{{}}}{{{}}} {{\\gladiusFontMicro\\color{{GladiusMuted}}({}/day)}}\\\\[1.5pt]",
                    rack.slots_total, rack.slots_remaining, rack.slots_total
                );
                if rack.spells.is_empty() {
                    out.push_str(
                        "{\\gladiusFontMicro\\color{GladiusMuted}Slots open for preparation.}\\\\[3pt]\n",
                    );
                } else {
                    let preview = rack
                        .spells
                        .iter()
                        .take(max_spells_inline)
                        .map(|s| encode_tex_clamped(s, 24))
                        .collect::<Vec<_>>()
                        .join(", ");
                    let suffix = if rack.spells.len() > max_spells_inline {
                        let extra_spells: Vec<String> = rack
                            .spells
                            .iter()
                            .skip(max_spells_inline)
                            .cloned()
                            .collect();
                        let count = extra_spells.len();
                        overflow.spells.push(OverflowSpellGroup {
                            class_name: cls.clone(),
                            level: rack.level,
                            save_dc: rack.save_dc,
                            slots_total: rack.slots_total,
                            spells: extra_spells,
                        });
                        format!(" (+{count} more — Appendix)")
                    } else {
                        String::new()
                    };
                    let _ = writeln!(out, "{{\\gladiusFontCaption {preview}{suffix}}}\\\\[3pt]");
                }
            }
            if col.len() > max_racks_per_col {
                let extra = col.len() - max_racks_per_col;
                for (cls, rack) in col.iter().skip(max_racks_per_col) {
                    let spells = if rack.spells.is_empty() {
                        vec!["Slots open for preparation".to_string()]
                    } else {
                        rack.spells.clone()
                    };
                    overflow.spells.push(OverflowSpellGroup {
                        class_name: cls.clone(),
                        level: rack.level,
                        save_dc: rack.save_dc,
                        slots_total: rack.slots_total,
                        spells,
                    });
                }
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more spell levels — see Appendix)}}"
                );
            }
        }
        out.push_str("\\end{minipage}");
        if idx < 2 {
            out.push_str("\\hfill\n");
        } else {
            out.push('\n');
        }
    }
}

fn render_arcanist_hybrid_racks(
    out: &mut String,
    racks: &[ArcanistRackView],
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(out, "\\gladiusRule{{{FULL_W}}}");
    out.push_str("{\\gladiusFontCaption\\bfseries\\color{GladiusArcane}ARCANIST HYBRID RACKS (PREP DISTINCT / DAILY CAST)}\\vspace{2pt}\\\\\n");
    out.push_str("\\begin{tabularx}{\\linewidth}{@{} l c c l X @{}}\n");
    out.push_str("\\gladiusFontMicro\\bfseries Class / Lvl & \\gladiusFontMicro\\bfseries Prep & \\gladiusFontMicro\\bfseries Cast Pips & \\gladiusFontMicro\\bfseries Exploit & \\gladiusFontMicro\\bfseries Prepared Spells \\\\\n\\midrule\n");
    let max_racks = 6usize;
    for r in racks.iter().take(max_racks) {
        let mut flags = Vec::new();
        if r.quick_study_ready {
            flags.push("Quick Study");
        }
        if r.metamixing_ready {
            flags.push("Metamixing");
        }
        let flag_str = if flags.is_empty() {
            "—".to_string()
        } else {
            flags.join(", ")
        };
        let spells = if r.prepared_spells.is_empty() {
            "—".to_string()
        } else {
            encode_tex_clamped(&r.prepared_spells.join(", "), 48)
        };
        let _ = writeln!(
            out,
            "\\textbf{{{} L{}}} (CL {}) & {} & \\gladiusSlotPips{{{}}}{{{}}} & {} & {spells} \\\\",
            encode_tex_clamped(&r.class_name, 14),
            r.spell_level,
            r.caster_level,
            r.prep_distinct_slots,
            r.cast_slots_total,
            r.cast_slots_remaining,
            encode_tex_text(&flag_str)
        );
    }
    if racks.len() > max_racks {
        let extra = racks.len() - max_racks;
        overflow
            .arcanist_racks
            .extend(racks.iter().skip(max_racks).cloned());
        let _ = writeln!(
            out,
            "\\multicolumn{{5}}{{@{{}}r@{{}}}}{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more Arcanist racks — see Appendix)}} \\\\"
        );
    }
    out.push_str("\\bottomrule\n\\end{tabularx}\\vspace{3pt}\n");
}

fn render_domains_and_metamagic(
    out: &mut String,
    sc: &SpellcastingView,
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(out, "\\gladiusRule{{{FULL_W}}}");
    for (dom, spells) in sc.domain_spells.iter().take(4) {
        let _ = writeln!(
            out,
            "{{\\gladiusFontCaption\\textbf{{Domain ({}):}} {}}}\\\\[1pt]",
            encode_tex_clamped(dom, 20),
            encode_tex_clamped(&spells.join(", "), 96)
        );
    }
    if sc.domain_spells.len() > 4 {
        let extra = sc.domain_spells.len() - 4;
        overflow
            .domains
            .extend(sc.domain_spells.iter().skip(4).cloned());
        let _ = writeln!(
            out,
            "{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more domains — see Appendix)}}\\\\[1pt]"
        );
    }
    if !sc.metamagic_notes.is_empty() {
        let _ = writeln!(
            out,
            "{{\\gladiusFontCaption\\textbf{{Metamagic Notes:}} {}}}\\\\[1pt]",
            encode_tex_clamped(&sc.metamagic_notes.join(" · "), 110)
        );
    }
}

fn render_psionics_section(out: &mut String, psionics: &DomainSection<PsionicsView>) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{COL2_W}}}{{Psionics \\& Power Points}}"
    );
    match psionics {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, COL2_W, *domain, reasons);
        }
        DomainSection::Available(ps) => {
            if ps.power_points.is_empty()
                && ps.manifester_levels.is_empty()
                && ps.powers_known.is_empty()
            {
                out.push_str("{\\gladiusFontCaption\\color{GladiusMuted}No psionic manifesting tracks active.}\n");
            } else {
                for (cls, ml) in &ps.manifester_levels {
                    let pp = ps
                        .power_points
                        .iter()
                        .find(|(k, _)| k == cls)
                        .map_or(0, |(_, v)| *v);
                    let _ = writeln!(
                        out,
                        "\\textbf{{{}}} — ML {ml}, Power Points: \\textbf{{{pp}}}\\\\[1.5pt]",
                        encode_tex_clamped(cls, 22)
                    );
                }
                for (cls, powers) in ps.powers_known.iter().take(4) {
                    let _ = writeln!(
                        out,
                        "{{\\gladiusFontCaption\\textbf{{{} Powers:}} {}}}\\\\[1.5pt]",
                        encode_tex_clamped(cls, 18),
                        encode_tex_clamped(&powers.join(", "), 88)
                    );
                }
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_non_vancian_section(out: &mut String, nv: &DomainSection<NonVancianView>) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{COL2_W}}}{{Non-Vancian Disciplines}}"
    );
    match nv {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, COL2_W, *domain, reasons);
        }
        DomainSection::Available(v) => {
            let mut count = 0usize;
            if let Some(ma) = &v.martial_adept {
                count += 1;
                let stance = ma.active_stance.as_deref().unwrap_or("None");
                let _ = writeln!(
                    out,
                    "\\textbf{{Martial Adept}} (IL {}, Max L{}, Readied {})\\\\",
                    ma.highest_initiator_level, ma.max_maneuver_level, ma.total_readied_limit
                );
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontCaption Stance: \\textbf{{{}}} · Readied: {}}}\\\\[2.5pt]",
                    encode_tex_clamped(stance, 24),
                    encode_tex_clamped(&ma.readied_maneuvers.join(", "), 64)
                );
            }
            if let Some(pb) = &v.pact_binding {
                count += 1;
                let vestiges = pb
                    .bound_vestiges
                    .iter()
                    .map(|b| format!("{} (L{}, DC {})", b.name, b.level, b.binding_dc))
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = writeln!(
                    out,
                    "\\textbf{{Pact Binding}} (EBL {}, Check {})\\\\",
                    pb.effective_binder_level,
                    format_signed(pb.binding_check_bonus)
                );
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontCaption Bound: {}}}\\\\[2.5pt]",
                    encode_tex_clamped(&vestiges, 76)
                );
            }
            if let Some(sm) = &v.shadow_magic {
                count += 1;
                let _ = writeln!(
                    out,
                    "\\textbf{{Shadow Magic}} (SCL {}, DC Base {}, Max L{})\\\\[2.5pt]",
                    sm.effective_shadowcaster_level, sm.save_dc_base, sm.max_mystery_level
                );
            }
            if let Some(tn) = &v.truenaming {
                count += 1;
                let _ = writeln!(
                    out,
                    "\\textbf{{Truenaming}} (ETL {}, Truespeak {})\\\\[2.5pt]",
                    tn.effective_truenamer_level,
                    format_signed(tn.truespeak_bonus)
                );
            }
            if let Some(inc) = &v.incarnum {
                count += 1;
                let _ = writeln!(
                    out,
                    "\\textbf{{Incarnum}} (ML {}, Essentia {}/{}, Soulmelds: {})\\\\[2.5pt]",
                    inc.meldshaper_level,
                    inc.invested_essentia_total,
                    inc.essentia_pool,
                    encode_tex_clamped(&inc.shaped_soulmelds.join(", "), 48)
                );
            }
            if count == 0 {
                out.push_str("{\\gladiusFontCaption\\color{GladiusMuted}No non-Vancian disciplines active (Martial, Pact, Shadow, Truenaming, Incarnum).}\n");
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}
