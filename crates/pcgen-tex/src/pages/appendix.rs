//! Overflow continuation appendix pages (Page 5+ emitted ONLY when content
//! exceeds the fixed Page 1–4 layout boxes).
//!
//! Standard characters with zero overflow stay strictly 4 pages (`PAGE 1 / 4` .. `PAGE 4 / 4`).
//! Heavy characters (e.g., L20 dual-casting Mystic Theurge, Full-Rack Arcanist,
//! 30+ gear/feature sheets) paginate cleanly with zero clipped text and zero
//! vertical box overflow.

use crate::escape::{encode_tex_clamped, encode_tex_text, format_signed};
use crate::view_model::{
    ArcanistRackView, AttackCardView, ChargeSlotView, FeatureTreeEntry, GearItemView,
    MechanismCardView, SkillRowView, SubordinateStratumView,
};
use std::fmt::Write as _;

const FULL_W: u32 = 550;
const COL2_W: u32 = 268;
/// Conservative vertical line-unit budget per Appendix page (~640pt usable height).
const PAGE_UNIT_BUDGET: usize = 46;

#[derive(Debug, Default)]
pub(crate) struct OverflowCollector {
    pub(crate) skills: Vec<SkillRowView>,
    pub(crate) weapons: Vec<AttackCardView>,
    pub(crate) mechanisms: Vec<MechanismCardView>,
    pub(crate) spells: Vec<OverflowSpellGroup>,
    pub(crate) arcanist_racks: Vec<ArcanistRackView>,
    pub(crate) domains: Vec<(String, Vec<String>)>,
    pub(crate) equipment: Vec<GearItemView>,
    pub(crate) charge_slots: Vec<ChargeSlotView>,
    pub(crate) features: Vec<FeatureTreeEntry>,
    pub(crate) subordinates: Vec<SubordinateStratumView>,
    pub(crate) chronicle_events: Vec<(u32, String)>,
}

#[derive(Debug, Clone)]
pub(crate) struct OverflowSpellGroup {
    pub(crate) class_name: String,
    pub(crate) level: u32,
    pub(crate) save_dc: Option<i32>,
    pub(crate) slots_total: u32,
    pub(crate) spells: Vec<String>,
}

struct AppendixBlock {
    units: usize,
    tex: String,
}

impl OverflowCollector {
    pub(crate) fn is_empty(&self) -> bool {
        self.skills.is_empty()
            && self.weapons.is_empty()
            && self.mechanisms.is_empty()
            && self.spells.is_empty()
            && self.arcanist_racks.is_empty()
            && self.domains.is_empty()
            && self.equipment.is_empty()
            && self.charge_slots.is_empty()
            && self.features.is_empty()
            && self.subordinates.is_empty()
            && self.chronicle_events.is_empty()
    }

    /// Pack all overflow blocks into one or more cleanly bounded Appendix page bodies.
    pub(crate) fn render_appendix_page_bodies(&self) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut blocks = Vec::new();
        self.push_spell_blocks(&mut blocks);
        self.push_arcanist_blocks(&mut blocks);
        self.push_domain_blocks(&mut blocks);
        self.push_combat_and_skill_blocks(&mut blocks);
        self.push_equipment_blocks(&mut blocks);
        self.push_feature_blocks(&mut blocks);
        self.push_subordinate_and_chronicle_blocks(&mut blocks);

        paginate_blocks(blocks)
    }

    fn push_spell_blocks(&self, blocks: &mut Vec<AppendixBlock>) {
        if self.spells.is_empty() {
            return;
        }
        for chunk in self.spells.chunks(12) {
            let mut buf = String::new();
            let _ = writeln!(
                buf,
                "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Grimoire Continuation (Overflow Spells)}}"
            );
            let mid = chunk.len().div_ceil(2);
            let (left, right) = chunk.split_at(mid);
            buf.push_str("\\noindent\n");
            render_spell_overflow_col(&mut buf, left);
            buf.push_str("\\hfill\n");
            render_spell_overflow_col(&mut buf, right);
            buf.push_str("\n\\end{gladiusPanel}\n");

            let col_max = left.len().max(right.len());
            let units = 4 + col_max * 3;
            blocks.push(AppendixBlock { units, tex: buf });
        }
    }

    fn push_arcanist_blocks(&self, blocks: &mut Vec<AppendixBlock>) {
        if self.arcanist_racks.is_empty() {
            return;
        }
        for chunk in self.arcanist_racks.chunks(10) {
            let mut buf = String::new();
            let _ = writeln!(
                buf,
                "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Arcanist Hybrid Racks Continuation}}"
            );
            buf.push_str("\\begin{tabularx}{\\linewidth}{@{} l c c l X @{}}\n");
            buf.push_str("\\gladiusFontMicro\\bfseries Class / Lvl & \\gladiusFontMicro\\bfseries Prep & \\gladiusFontMicro\\bfseries Cast Pips & \\gladiusFontMicro\\bfseries Exploit & \\gladiusFontMicro\\bfseries Prepared Spells \\\\\n\\midrule\n");
            for r in chunk {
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
                    encode_tex_clamped(&r.prepared_spells.join(", "), 64)
                };
                let _ = writeln!(
                    buf,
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
            buf.push_str("\\bottomrule\n\\end{tabularx}\n\\end{gladiusPanel}\n");
            blocks.push(AppendixBlock {
                units: 4 + chunk.len() * 2,
                tex: buf,
            });
        }
    }

    fn push_domain_blocks(&self, blocks: &mut Vec<AppendixBlock>) {
        if self.domains.is_empty() {
            return;
        }
        let mut buf = String::new();
        let _ = writeln!(
            buf,
            "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Additional Domain Spells}}"
        );
        for (dom, spells) in &self.domains {
            let _ = writeln!(
                buf,
                "{{\\gladiusFontCaption\\textbf{{Domain ({}):}} {}}}\\\\[1.5pt]",
                encode_tex_clamped(dom, 22),
                encode_tex_clamped(&spells.join(", "), 110)
            );
        }
        buf.push_str("\\end{gladiusPanel}\n");
        blocks.push(AppendixBlock {
            units: 3 + self.domains.len() * 2,
            tex: buf,
        });
    }

    fn push_combat_and_skill_blocks(&self, blocks: &mut Vec<AppendixBlock>) {
        if !self.weapons.is_empty() || !self.mechanisms.is_empty() {
            let mut buf = String::new();
            let _ = writeln!(
                buf,
                "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Additional Attacks \\& Mechanisms}}"
            );
            for card in &self.weapons {
                let line_summaries: Vec<String> = card
                    .lines
                    .iter()
                    .map(|l| {
                        format!(
                            "{} {} ({}, {})",
                            l.mode_label, l.attack_bonus, l.damage, l.crit
                        )
                    })
                    .collect();
                let _ = writeln!(
                    buf,
                    "{{\\gladiusFontCaption\\textbf{{{}:}} {}}}\\\\[1.5pt]",
                    encode_tex_clamped(&card.weapon_name, 26),
                    encode_tex_clamped(&line_summaries.join(" · "), 108)
                );
            }
            for mech in &self.mechanisms {
                let _ = writeln!(
                    buf,
                    "{{\\gladiusFontCaption\\textbf{{{}}} \\gladiusBadge{{{}}} — {}}}\\\\[1.5pt]",
                    encode_tex_clamped(&mech.name, 24),
                    encode_tex_clamped(&mech.action_cost, 14),
                    encode_tex_clamped(&mech.summary, 84)
                );
            }
            buf.push_str("\\end{gladiusPanel}\n");
            blocks.push(AppendixBlock {
                units: 4 + (self.weapons.len() + self.mechanisms.len()) * 2,
                tex: buf,
            });
        }

        if !self.skills.is_empty() {
            for chunk in self.skills.chunks(20) {
                let mut buf = String::new();
                let _ = writeln!(
                    buf,
                    "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Additional Projected Skills}}"
                );
                let mid = chunk.len().div_ceil(2);
                let (left, right) = chunk.split_at(mid);
                buf.push_str("\\noindent\n");
                render_skill_overflow_col(&mut buf, left);
                buf.push_str("\\hfill\n");
                render_skill_overflow_col(&mut buf, right);
                buf.push_str("\n\\end{gladiusPanel}\n");
                blocks.push(AppendixBlock {
                    units: 4 + left.len().max(right.len()),
                    tex: buf,
                });
            }
        }
    }

    fn push_equipment_blocks(&self, blocks: &mut Vec<AppendixBlock>) {
        if !self.equipment.is_empty() {
            for chunk in self.equipment.chunks(16) {
                let mut buf = String::new();
                let _ = writeln!(
                    buf,
                    "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Carried Gear Continuation}}"
                );
                buf.push_str("\\begin{tabularx}{\\linewidth}{@{} l l l r r X @{}}\n");
                buf.push_str("\\gladiusFontMicro\\bfseries Item & \\gladiusFontMicro\\bfseries Slot & \\gladiusFontMicro\\bfseries Loc & \\gladiusFontMicro\\bfseries Wt & \\gladiusFontMicro\\bfseries Cost & \\gladiusFontMicro\\bfseries Properties \\\\\n\\midrule\n");
                for item in chunk {
                    let _ = writeln!(
                        buf,
                        "\\gladiusFontCaption\\textbf{{{}}} & \\gladiusFontMicro {} & \\gladiusFontMicro {} & \\gladiusFontMicro {:.1} & \\gladiusFontMicro {:.0}g & \\gladiusFontMicro\\color{{GladiusMuted}}{} \\\\",
                        encode_tex_clamped(&item.name, 26),
                        encode_tex_clamped(&item.slot_label, 10),
                        encode_tex_clamped(&item.location, 10),
                        item.weight_lb,
                        item.cost_gp,
                        encode_tex_clamped(&item.notes, 38)
                    );
                }
                buf.push_str("\\bottomrule\n\\end{tabularx}\n\\end{gladiusPanel}\n");
                blocks.push(AppendixBlock {
                    units: 4 + chunk.len(),
                    tex: buf,
                });
            }
        }

        if !self.charge_slots.is_empty() {
            let mut buf = String::new();
            let _ = writeln!(
                buf,
                "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Additional Charged Implements}}"
            );
            for slot in &self.charge_slots {
                let _ = writeln!(
                    buf,
                    "{{\\gladiusFontCaption\\textbf{{{}}} \\gladiusBadge{{{}}} \\gladiusSlotPips{{{}}}{{{}}} ({}/{})}}\\\\[1.5pt]",
                    encode_tex_clamped(&slot.name, 24),
                    encode_tex_clamped(&slot.category, 12),
                    slot.max_charges,
                    slot.remaining_charges,
                    slot.remaining_charges,
                    slot.max_charges
                );
            }
            buf.push_str("\\end{gladiusPanel}\n");
            blocks.push(AppendixBlock {
                units: 3 + self.charge_slots.len() * 2,
                tex: buf,
            });
        }
    }

    fn push_feature_blocks(&self, blocks: &mut Vec<AppendixBlock>) {
        if self.features.is_empty() {
            return;
        }
        for chunk in self.features.chunks(16) {
            let mut buf = String::new();
            let _ = writeln!(
                buf,
                "\\begin{{gladiusPanel}}{{{FULL_W}}}{{SlotTree Features Continuation}}"
            );
            let mid = chunk.len().div_ceil(2);
            let (left, right) = chunk.split_at(mid);
            buf.push_str("\\noindent\n");
            render_feature_overflow_col(&mut buf, left);
            buf.push_str("\\hfill\n");
            render_feature_overflow_col(&mut buf, right);
            buf.push_str("\n\\end{gladiusPanel}\n");
            blocks.push(AppendixBlock {
                units: 4 + left.len().max(right.len()) * 2,
                tex: buf,
            });
        }
    }

    fn push_subordinate_and_chronicle_blocks(&self, blocks: &mut Vec<AppendixBlock>) {
        if !self.subordinates.is_empty() {
            let mut buf = String::new();
            let _ = writeln!(
                buf,
                "\\begin{{gladiusPanel}}{{{FULL_W}}}{{Additional Subordinate Entities}}"
            );
            for sub in &self.subordinates {
                let hp = sub
                    .hit_points
                    .map_or_else(|| "—".to_string(), |v| v.to_string());
                let ac = sub
                    .armor_class
                    .map_or_else(|| "—".to_string(), |v| v.to_string());
                let _ = writeln!(
                    buf,
                    "{{\\gladiusFontCaption\\textbf{{{}}} \\gladiusBadge{{{}}} ({}) — HD {} (+{}), HP {hp}, AC {ac}, Master Lvl {}}}\\\\[2pt]",
                    encode_tex_clamped(&sub.name, 26),
                    encode_tex_clamped(&sub.kind, 16),
                    encode_tex_clamped(&sub.species, 22),
                    sub.base_hd,
                    sub.bonus_hd,
                    sub.master_level
                );
            }
            buf.push_str("\\end{gladiusPanel}\n");
            blocks.push(AppendixBlock {
                units: 4 + self.subordinates.len() * 2,
                tex: buf,
            });
        }

        if !self.chronicle_events.is_empty() {
            for chunk in self.chronicle_events.chunks(20) {
                let mut buf = String::new();
                let _ = writeln!(
                    buf,
                    "\\begin{{gladiusPanel}}{{{FULL_W}}}{{BuildHistory Chronicle Continuation}}"
                );
                let mid = chunk.len().div_ceil(2);
                let (left, right) = chunk.split_at(mid);
                buf.push_str("\\noindent\n");
                render_chronicle_overflow_col(&mut buf, left);
                buf.push_str("\\hfill\n");
                render_chronicle_overflow_col(&mut buf, right);
                buf.push_str("\n\\end{gladiusPanel}\n");
                blocks.push(AppendixBlock {
                    units: 4 + left.len().max(right.len()),
                    tex: buf,
                });
            }
        }
    }
}

fn paginate_blocks(blocks: Vec<AppendixBlock>) -> Vec<String> {
    let mut pages = Vec::new();
    let mut current = String::new();
    let mut used = 0usize;

    for block in blocks {
        if used > 0 && used.saturating_add(block.units) > PAGE_UNIT_BUDGET {
            pages.push(current);
            current = String::new();
            used = 0;
        }
        if used > 0 {
            current.push_str("\\vspace{6pt}\n");
        }
        current.push_str(&block.tex);
        used = used.saturating_add(block.units);
    }

    if !current.is_empty() {
        pages.push(current);
    }
    pages
}

fn render_spell_overflow_col(out: &mut String, items: &[OverflowSpellGroup]) {
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL2_W}pt}}");
    for grp in items {
        let dc_str = grp
            .save_dc
            .map_or_else(|| "DC —".to_string(), |dc| format!("DC {dc}"));
        let _ = writeln!(
            out,
            "\\gladiusBadge{{L{} {}}} {{\\gladiusFontMicro\\color{{GladiusMuted}}({}/day, {dc_str})}}\\\\[1pt]",
            grp.level,
            encode_tex_clamped(&grp.class_name, 14),
            grp.slots_total
        );
        let joined = grp
            .spells
            .iter()
            .map(|s| encode_tex_clamped(s, 30))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(out, "{{\\gladiusFontCaption {joined}}}\\\\[2.5pt]");
    }
    if items.is_empty() {
        out.push_str("{\\gladiusFontMicro\\color{GladiusMuted}—}\n");
    }
    out.push_str("\\end{minipage}");
}

fn render_skill_overflow_col(out: &mut String, rows: &[SkillRowView]) {
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL2_W}pt}}");
    if rows.is_empty() {
        out.push_str("{\\gladiusFontMicro\\color{GladiusMuted}—}\n");
    } else {
        out.push_str("\\begin{tabularx}{\\linewidth}{@{} X c r @{}}\n");
        for row in rows {
            let _ = writeln!(
                out,
                "\\gladiusFontCaption {} & \\gladiusFontMicro\\color{{GladiusMuted}}{} & \\gladiusFontCaption\\bfseries {} \\\\",
                encode_tex_clamped(&row.name, 26),
                encode_tex_clamped(&row.key_ability, 4),
                format_signed(row.total)
            );
        }
        out.push_str("\\bottomrule\n\\end{tabularx}\n");
    }
    out.push_str("\\end{minipage}");
}

fn render_feature_overflow_col(out: &mut String, entries: &[FeatureTreeEntry]) {
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL2_W}pt}}");
    for entry in entries {
        let badge = if entry.active {
            "\\gladiusBadge{ACTIVE}".to_string()
        } else {
            let reason = entry.suppressed_reason.as_deref().unwrap_or("Guard Unmet");
            format!(
                "\\colorbox{{GladiusAlertBg}}{{\\gladiusFontMicro\\bfseries\\color{{GladiusAlert}}\\ SUPPRESSED: {}\\ }}",
                encode_tex_clamped(reason, 20)
            )
        };
        let _ = writeln!(
            out,
            "\\textbf{{{}}} {badge} {{\\gladiusFontMicro\\color{{GladiusMuted}}({})}}\\\\[1.5pt]",
            encode_tex_clamped(&entry.name, 28),
            encode_tex_clamped(&entry.ui_series_group, 22)
        );
    }
    if entries.is_empty() {
        out.push_str("{\\gladiusFontMicro\\color{GladiusMuted}—}\n");
    }
    out.push_str("\\end{minipage}");
}

fn render_chronicle_overflow_col(out: &mut String, events: &[(u32, String)]) {
    let _ = writeln!(out, "\\begin{{minipage}}[t]{{{COL2_W}pt}}");
    for (lvl, ev) in events {
        let _ = writeln!(
            out,
            "{{\\gladiusFontCaption\\textbf{{L{lvl}:}} {}}}\\\\[1pt]",
            encode_tex_clamped(ev, 56)
        );
    }
    if events.is_empty() {
        out.push_str("{\\gladiusFontMicro\\color{GladiusMuted}—}\n");
    }
    out.push_str("\\end{minipage}");
}
