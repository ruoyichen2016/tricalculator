//! Page 4: 3-Stratum `SubordinateEntity` Statblocks & `BuildHistory` Chronicle.
//!
//! Renders Companion / Familiar / Eidolon statblocks explicitly separated into:
//! - Stratum 1: Base Chassis (species, HD, ability scores, natural armor)
//! - Stratum 2: Master-Derived Scaling (master level, HD/AC bonuses, SR)
//! - Stratum 3: Independent State (HP, AC/Touch, BAB, Saves, Tricks, Abilities)
//!
//! Followed by the chronological `BuildHistory` timeline and build provenance.

use crate::escape::{encode_tex_clamped, encode_tex_text, format_signed};
use crate::pages::{write_page_header, write_suppressed_notice};
use crate::view_model::{
    ChronicleLevelGroup, ChronicleView, DomainSection, SheetViewModel, SubordinateStratumView,
};
use std::fmt::Write as _;

const FULL_W: u32 = 550;
const COL2_W: u32 = 268;

pub fn render_chronicle_page(out: &mut String, vm: &SheetViewModel) {
    write_page_header(out, vm, 4, "Subordinates & Chronicle");
    render_subordinates_section(out, &vm.companions);
    out.push_str("\\vspace{6pt}\n");
    render_chronicle_section(out, &vm.chronicle, vm.include_chronicle);
}

fn render_subordinates_section(
    out: &mut String,
    companions: &DomainSection<Vec<SubordinateStratumView>>,
) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Subordinate Entities (3-Stratum Statblocks)}}"
    );
    match companions {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, FULL_W, *domain, reasons);
        }
        DomainSection::Available(list) => {
            if list.is_empty() {
                out.push_str("{\\gladiusFontCaption\\color{GladiusMuted}No active companions, familiars, or eidolons bound to this character.}\n");
            } else {
                for sub in list.iter().take(3) {
                    render_single_subordinate(out, sub);
                    out.push_str("\\vspace{4pt}\n");
                }
                if list.len() > 3 {
                    let extra = list.len() - 3;
                    let _ = writeln!(
                        out,
                        "{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} additional subordinate entities)}}"
                    );
                }
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_single_subordinate(out: &mut String, sub: &SubordinateStratumView) {
    let _ = writeln!(
        out,
        "\\textbf{{{}}} \\gladiusBadge{{{}}} {{\\gladiusFontCaption\\color{{GladiusMuted}}Species: {}}}\\\\[2pt]",
        encode_tex_clamped(&sub.name, 28),
        encode_tex_clamped(&sub.kind, 18),
        encode_tex_clamped(&sub.species, 24)
    );

    let scores_str = if sub.scores.is_empty() {
        "—".to_string()
    } else {
        sub.scores
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sr_str = sub
        .spell_resistance
        .map_or_else(|| "—".to_string(), |v| v.to_string());
    let hp_str = sub
        .hit_points
        .map_or_else(|| "—".to_string(), |v| v.to_string());
    let ac_str = match (sub.armor_class, sub.touch_ac) {
        (Some(ac), Some(t)) => format!("{ac} (Touch {t})"),
        (Some(ac), None) => ac.to_string(),
        _ => "—".to_string(),
    };
    let bab_str = sub.bab.map_or_else(|| "—".to_string(), format_signed);
    let saves_str = sub.saves.map_or_else(
        || "—".to_string(),
        |(f, r, w)| {
            format!(
                "F{} / R{} / W{}",
                format_signed(f),
                format_signed(r),
                format_signed(w)
            )
        },
    );

    out.push_str("\\begin{tabularx}{\\linewidth}{@{} l X @{}}\n");
    let _ = writeln!(
        out,
        "\\gladiusFontMicro\\bfseries\\color{{GladiusGoldDark}} Stratum 1 (Base Chassis) & \\gladiusFontCaption HD {} · Nat Armor +{} · Stats: {} \\\\",
        sub.base_hd,
        sub.natural_armor,
        encode_tex_clamped(&scores_str, 68)
    );
    let _ = writeln!(
        out,
        "\\gladiusFontMicro\\bfseries\\color{{GladiusGoldDark}} Stratum 2 (Master-Derived) & \\gladiusFontCaption Master Lvl {} · Bonus HD {} · AC Bonus {} · SR {sr_str} \\\\",
        sub.master_level,
        format_signed(sub.bonus_hd),
        format_signed(sub.ac_bonus)
    );
    let _ = writeln!(
        out,
        "\\gladiusFontMicro\\bfseries\\color{{GladiusGoldDark}} Stratum 3 (Independent) & \\gladiusFontCaption HP {hp_str} · AC {ac_str} · BAB {bab_str} · Saves {saves_str} · Bonus Tricks {} \\\\",
        sub.bonus_tricks
    );
    if !sub.abilities.is_empty() || !sub.traits_summary.is_empty() {
        let mut combined = sub.abilities.clone();
        combined.extend(sub.traits_summary.iter().cloned());
        let _ = writeln!(
            out,
            "\\gladiusFontMicro\\bfseries\\color{{GladiusMuted}} Traits \\& Abilities & \\gladiusFontCaption {} \\\\",
            encode_tex_clamped(&combined.join(" · "), 96)
        );
    }
    out.push_str("\\bottomrule\n\\end{tabularx}\n");
}

fn render_chronicle_section(
    out: &mut String,
    chronicle: &DomainSection<ChronicleView>,
    include_chronicle: bool,
) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Chronological BuildHistory Chronicle \\& Provenance}}"
    );
    match chronicle {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, FULL_W, *domain, reasons);
        }
        DomainSection::Available(ch) => {
            let align_str = ch
                .initial_alignment
                .as_deref()
                .map(encode_tex_text)
                .unwrap_or_else(|| "—".to_string());
            let rec_str = ch
                .recorded_through
                .map_or_else(|| "—".to_string(), |l| format!("Level {l}"));
            let cls_str = if ch.class_summary.is_empty() {
                "—".to_string()
            } else {
                encode_tex_clamped(
                    &ch.class_summary
                        .iter()
                        .map(|(c, l)| format!("{c} {l}"))
                        .collect::<Vec<_>>()
                        .join(" / "),
                    44,
                )
            };
            let _ = writeln!(
                out,
                "{{\\gladiusFontCaption\\textbf{{Alignment:}} {align_str} \\quad\\textbf{{Recorded Through:}} {rec_str} \\quad\\textbf{{Classes:}} {cls_str}}}\\\\[2pt]"
            );
            if !ch.initial_stats.is_empty() {
                let init_line = ch
                    .initial_stats
                    .iter()
                    .map(|(k, v)| format!("{k} {v}"))
                    .collect::<Vec<_>>()
                    .join(" · ");
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontMicro\\color{{GladiusMuted}}\\textbf{{Initial Base Stats:}} {}}}\\\\[3pt]",
                    encode_tex_clamped(&init_line, 96)
                );
            }
            if let Some(ancestry) = &ch.ancestry_summary {
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontMicro\\color{{GladiusMuted}}\\textbf{{Creature Body:}} {}}}\\\\[2pt]",
                    encode_tex_clamped(ancestry, 108)
                );
            }
            if !ch.template_badges.is_empty() {
                let badges: Vec<String> = ch
                    .template_badges
                    .iter()
                    .take(6)
                    .map(|b| format!("\\gladiusBadge{{{}}}", encode_tex_clamped(b, 32)))
                    .collect();
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontMicro\\textbf{{Template Timeline:}} {}}}\\\\[2pt]",
                    badges.join(" ")
                );
            }
            if !ch.active_racial_traits.is_empty() {
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontMicro\\color{{GladiusMuted}}\\textbf{{Active Racial Traits:}} {}}}\\\\[3pt]",
                    encode_tex_clamped(&ch.active_racial_traits.join(", "), 108)
                );
            }

            if !include_chronicle {
                out.push_str("{\\gladiusFontCaption\\color{GladiusMuted}Detailed level-by-level chronicle collapsed by export configuration (enable include\\_chronicle to expand).}\\\\[3pt]\n");
            } else if ch.levels.is_empty() {
                out.push_str("{\\gladiusFontCaption\\color{GladiusMuted}No chronological build events recorded.}\\\\[3pt]\n");
            } else {
                let mid = ch.levels.len().div_ceil(2);
                let (left, right) = ch.levels.split_at(mid);
                out.push_str("\\noindent\n");
                render_chronicle_column(out, left);
                out.push_str("\\hfill\n");
                render_chronicle_column(out, right);
                out.push_str("\n\\vspace{4pt}\n");
            }

            let _ = writeln!(out, "\\gladiusRule{{{FULL_W}}}");
            let prov = if ch.provenance_line.trim().is_empty() {
                "Deterministic Gladius Evaluation".to_string()
            } else {
                encode_tex_clamped(&ch.provenance_line, 110)
            };
            let _ = writeln!(
                out,
                "{{\\gladiusFontMicro\\color{{GladiusMuted}}\\textbf{{Build Provenance:}} {prov}}}\\\\"
            );
            if !ch.rule_gaps.is_empty() {
                let gaps = ch
                    .rule_gaps
                    .iter()
                    .take(3)
                    .map(|(k, v)| format!("{k}: {v}"))
                    .collect::<Vec<_>>()
                    .join(" · ");
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontMicro\\color{{GladiusAlert}}\\textbf{{Rule Gaps:}} {}}}",
                    encode_tex_clamped(&gaps, 110)
                );
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_chronicle_column(out: &mut String, levels: &[ChronicleLevelGroup]) {
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL2_W}pt}}");
    let mut emitted = 0usize;
    for grp in levels {
        if emitted >= 12 {
            break;
        }
        let _ = writeln!(out, "\\gladiusBadge{{LEVEL {}}}\\\\[1pt]", grp.level);
        for ev in &grp.events {
            if emitted >= 12 {
                break;
            }
            emitted += 1;
            let _ = writeln!(
                out,
                "{{\\gladiusFontCaption\\textbullet\\ {}}}\\\\[1pt]",
                encode_tex_clamped(ev, 56)
            );
        }
        out.push_str("\\vspace{2pt}\n");
    }
    if levels.is_empty() {
        out.push_str("{\\gladiusFontMicro\\color{GladiusMuted}—}\n");
    }
    out.push_str("\\end{minipage}");
}
