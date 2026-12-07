//! Page 3: Armory, Coinage/Charges & 2-Column `SlotTree` Features Tome.
//!
//! Preserves `ui_series_group` continuity and explicit `ACTIVE` / `SUPPRESSED`
//! standing-guard indicators across class features, feats, and ability pools.

use crate::escape::{encode_tex_clamped, encode_tex_text};
use crate::pages::appendix::OverflowCollector;
use crate::pages::write_suppressed_notice;
use crate::view_model::{
    DomainSection, EquipmentView, FeatureSeriesGroup, FeaturesTomeView, SheetViewModel,
};
use std::fmt::Write as _;

const FULL_W: u32 = 550;
const GEAR_W: u32 = 364;
const PURSE_W: u32 = 172;
const COL2_W: u32 = 268;

pub(crate) fn render_equipment_tome_body(
    out: &mut String,
    vm: &SheetViewModel,
    overflow: &mut OverflowCollector,
) {
    out.push_str("\\noindent\n");
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{GEAR_W}pt}}");
    render_equipment_table(out, &vm.equipment, overflow);
    out.push_str("\\end{minipage}\\hfill\n");
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{PURSE_W}pt}}");
    render_purse_and_charges(out, &vm.equipment, overflow);
    out.push_str("\\end{minipage}\n");

    out.push_str("\\vspace{6pt}\n");
    render_features_tome(out, &vm.features, overflow);
}

fn render_equipment_table(
    out: &mut String,
    equipment: &DomainSection<EquipmentView>,
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{GEAR_W}}}{{Carried \\& Equipped Gear}}"
    );
    match equipment {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, GEAR_W, *domain, reasons);
        }
        DomainSection::Available(eq) => {
            if eq.items.is_empty() {
                out.push_str(
                    "{\\gladiusFontCaption\\color{GladiusMuted}No equipment items recorded.}\n",
                );
            } else {
                out.push_str("\\begin{tabularx}{\\linewidth}{@{} l l l r r X @{}}\n");
                out.push_str("\\gladiusFontMicro\\bfseries Item & \\gladiusFontMicro\\bfseries Slot & \\gladiusFontMicro\\bfseries Loc & \\gladiusFontMicro\\bfseries Wt & \\gladiusFontMicro\\bfseries Cost & \\gladiusFontMicro\\bfseries Properties \\\\\n\\midrule\n");
                let max_items = 12usize;
                for item in eq.items.iter().take(max_items) {
                    let _ = writeln!(
                        out,
                        "\\gladiusFontCaption\\textbf{{{}}} & \\gladiusFontMicro {} & \\gladiusFontMicro {} & \\gladiusFontMicro {:.1} & \\gladiusFontMicro {:.0}g & \\gladiusFontMicro\\color{{GladiusMuted}}{} \\\\",
                        encode_tex_clamped(&item.name, 22),
                        encode_tex_clamped(&item.slot_label, 8),
                        encode_tex_clamped(&item.location, 8),
                        item.weight_lb,
                        item.cost_gp,
                        encode_tex_clamped(&item.notes, 28)
                    );
                }
                if eq.items.len() > max_items {
                    let extra = eq.items.len() - max_items;
                    overflow
                        .equipment
                        .extend(eq.items.iter().skip(max_items).cloned());
                    let _ = writeln!(
                        out,
                        "\\multicolumn{{6}}{{@{{}}r@{{}}}}{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} additional items — see Appendix)}} \\\\"
                    );
                }
                out.push_str("\\midrule\n");
                let _ = writeln!(
                    out,
                    "\\multicolumn{{3}}{{@{{}}l@{{}}}}{{\\gladiusFontCaption\\textbf{{Total Encumbrance \\& Value}}}} & \\gladiusFontCaption\\bfseries {:.1} lb & \\gladiusFontCaption\\bfseries {:.0} gp & \\\\",
                    eq.total_weight_lb, eq.total_value_gp
                );
                out.push_str("\\bottomrule\n\\end{tabularx}\n");
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_purse_and_charges(
    out: &mut String,
    equipment: &DomainSection<EquipmentView>,
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{PURSE_W}}}{{Coinage \\& Charged Slots}}"
    );
    match equipment {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, PURSE_W, *domain, reasons);
        }
        DomainSection::Available(eq) => {
            out.push_str("\\begin{tabularx}{\\linewidth}{@{} >{\\centering\\arraybackslash}X >{\\centering\\arraybackslash}X >{\\centering\\arraybackslash}X >{\\centering\\arraybackslash}X @{}}\n");
            out.push_str("\\gladiusFontMicro\\bfseries PP & \\gladiusFontMicro\\bfseries GP & \\gladiusFontMicro\\bfseries SP & \\gladiusFontMicro\\bfseries CP \\\\\n\\midrule\n");
            let _ = writeln!(
                out,
                "\\gladiusFontBody\\bfseries {} & \\gladiusFontBody\\bfseries {} & \\gladiusFontBody\\bfseries {} & \\gladiusFontBody\\bfseries {} \\\\",
                eq.currency.pp, eq.currency.gp, eq.currency.sp, eq.currency.cp
            );
            out.push_str("\\bottomrule\n\\end{tabularx}\\vspace{4pt}\n");

            if eq.charge_slots.is_empty() {
                out.push_str("{\\gladiusFontCaption\\color{GladiusMuted}No active staves, wands, or charged implements.}\n");
            } else {
                let max_slots = 5usize;
                for slot in eq.charge_slots.iter().take(max_slots) {
                    let _ = writeln!(
                        out,
                        "\\textbf{{{}}} \\gladiusBadge{{{}}}\\\\",
                        encode_tex_clamped(&slot.name, 20),
                        encode_tex_clamped(&slot.category, 10)
                    );
                    let _ = writeln!(
                        out,
                        "\\gladiusSlotPips{{{}}}{{{}}} {{\\gladiusFontMicro\\color{{GladiusMuted}}({}/{})}}\\\\[2pt]",
                        slot.max_charges,
                        slot.remaining_charges,
                        slot.remaining_charges,
                        slot.max_charges
                    );
                }
                if eq.charge_slots.len() > max_slots {
                    let extra = eq.charge_slots.len() - max_slots;
                    overflow
                        .charge_slots
                        .extend(eq.charge_slots.iter().skip(max_slots).cloned());
                    let _ = writeln!(
                        out,
                        "{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{extra} more charged slots — see Appendix)}}"
                    );
                }
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_features_tome(
    out: &mut String,
    features: &DomainSection<FeaturesTomeView>,
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(
        out,
        "\\begin{{gladiusPanel}}{{{FULL_W}}}{{SlotTree Features Tome \\& Resource Pools}}"
    );
    match features {
        DomainSection::Suppressed { domain, reasons } => {
            write_suppressed_notice(out, FULL_W, *domain, reasons);
        }
        DomainSection::Available(ft) => {
            let langs = if ft.languages.is_empty() {
                "Common".to_string()
            } else {
                encode_tex_clamped(&ft.languages.join(", "), 64)
            };
            let _ = writeln!(
                out,
                "{{\\gladiusFontCaption\\textbf{{Feat Slots:}} {} \\quad\\textbf{{Languages:}} {langs}}}\\\\[3pt]",
                ft.feat_slots
            );

            if !ft.ability_pools.is_empty() {
                out.push_str("\\begin{tabularx}{\\linewidth}{@{} X r r r @{}}\n");
                out.push_str("\\gladiusFontMicro\\bfseries Ability Pool & \\gladiusFontMicro\\bfseries Total & \\gladiusFontMicro\\bfseries Spent & \\gladiusFontMicro\\bfseries Rem \\\\\n\\midrule\n");
                for (cat, pool, spent, rem) in ft.ability_pools.iter().take(5) {
                    let _ = writeln!(
                        out,
                        "\\gladiusFontCaption {} & {} & {} & \\textbf{{{}}} \\\\",
                        encode_tex_clamped(cat, 32),
                        pool,
                        spent,
                        rem
                    );
                }
                out.push_str("\\bottomrule\n\\end{tabularx}\\vspace{4pt}\n");
            }

            if ft.series_groups.is_empty() {
                out.push_str("{\\gladiusFontCaption\\color{GladiusMuted}No class features or feats bound in SlotTree.}\n");
            } else {
                let mid = ft.series_groups.len().div_ceil(2);
                let (left_groups, right_groups) = ft.series_groups.split_at(mid);
                out.push_str("\\noindent\n");
                render_feature_column(out, left_groups, overflow);
                out.push_str("\\hfill\n");
                render_feature_column(out, right_groups, overflow);
                out.push('\n');
            }

            if !ft.active_states.is_empty() {
                let _ = writeln!(
                    out,
                    "\\par\\vspace{{3pt}}{{\\gladiusFontCaption\\textbf{{Active States:}} {}}}",
                    encode_tex_clamped(&ft.active_states.join(", "), 100)
                );
            }
        }
    }
    out.push_str("\\end{gladiusPanel}\n");
}

fn render_feature_column(
    out: &mut String,
    groups: &[FeatureSeriesGroup],
    overflow: &mut OverflowCollector,
) {
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL2_W}pt}}");
    let max_entries = 12usize;
    let mut emitted = 0usize;
    let mut skipped = 0usize;
    for group in groups {
        let mut group_header_written = false;
        for entry in &group.entries {
            if emitted >= max_entries {
                skipped += 1;
                overflow.features.push(entry.clone());
                continue;
            }
            if !group_header_written {
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontCaption\\bfseries\\color{{GladiusGoldDark}}\\MakeUppercase{{{}}}}}\\\\[1.5pt]",
                    encode_tex_clamped(&group.group_name, 34)
                );
                group_header_written = true;
            }
            emitted += 1;
            let status_badge = if entry.active {
                "\\gladiusBadge{ACTIVE}".to_string()
            } else {
                let reason = entry.suppressed_reason.as_deref().unwrap_or("Guard Unmet");
                format!(
                    "\\colorbox{{GladiusAlertBg}}{{\\gladiusFontMicro\\bfseries\\color{{GladiusAlert}}\\ SUPPRESSED: {}\\ }}",
                    encode_tex_clamped(reason, 22)
                )
            };
            let _ = writeln!(
                out,
                "\\textbf{{{}}} {status_badge}\\\\",
                encode_tex_clamped(&entry.name, 28)
            );
            let mut meta = Vec::new();
            if !entry.slot_path.is_empty() {
                meta.push(encode_tex_clamped(&entry.slot_path, 34));
            }
            if !entry.detail.is_empty() {
                meta.push(encode_tex_clamped(&entry.detail, 44));
            }
            if !meta.is_empty() {
                let _ = writeln!(
                    out,
                    "{{\\gladiusFontMicro\\color{{GladiusMuted}}{}}}\\\\[2pt]",
                    meta.join(" · ")
                );
            }
        }
        if group_header_written {
            out.push_str("\\vspace{2pt}\n");
        }
    }
    if skipped > 0 {
        let _ = writeln!(
            out,
            "{{\\gladiusFontMicro\\color{{GladiusMuted}}(+{skipped} more features — see Appendix)}}"
        );
    }
    if groups.is_empty() {
        let _ = writeln!(
            out,
            "{{\\gladiusFontMicro\\color{{GladiusMuted}}{}}}",
            encode_tex_text("—")
        );
    }
    out.push_str("\\end{minipage}");
}
