//! 4-page BG3-inspired Neo-Arcane character sheet LaTeX generators with
//! automatic Overflow Continuation Appendix pagination when content exceeds
//! fixed Page 1–4 layout boxes.
//!
//! - Page 1 ([`hero`]): Hero Dashboard (Heraldic Header, Saves, Skills, Orbital Ability Arc,
//!   Initiative/Heater-Shield AC/Speed Triptych, Vitality & CMB/CMD, PF1 FCB Progress,
//!   Multi-Modal `WieldTopology` Attacks & Mechanisms, Senses/Archetypes/ARTs).
//! - Page 2 ([`grimoire`]): 3-Column 0–9 Grimoire, `ArcanistHybrid`, Psionics & Non-Vancian racks.
//! - Page 3 ([`equipment_tome`]): Armory, Coin Purse, Charge Slots & 2-Column `SlotTree` Tome.
//! - Page 4 ([`chronicle`]): 3-Stratum `SubordinateEntity` Statblocks & `BuildHistory` Chronicle.
//! - Page 5+ ([`appendix`]): Emitted ONLY when content overflows the fixed Page 1–4 boxes.

pub mod appendix;
pub mod chronicle;
pub mod equipment_tome;
pub mod grimoire;
pub mod hero;

use crate::escape::{encode_tex_clamped, encode_tex_text};
use crate::pages::appendix::OverflowCollector;
use crate::view_model::{domain_display_name, SheetViewModel};
use pcgen_engine_core::SnapshotDomain;
use std::fmt::Write as _;

/// Render all pages of the Gladius folio body (strictly 4 pages for standard characters,
/// plus clean Overflow Continuation Appendix page(s) when heavy content overflows).
pub fn render_four_pages(vm: &SheetViewModel) -> String {
    let mut overflow = OverflowCollector::default();

    let mut p1 = String::with_capacity(4 * 1024);
    hero::render_hero_body(&mut p1, vm, &mut overflow);

    let mut p2 = String::with_capacity(4 * 1024);
    grimoire::render_grimoire_body(&mut p2, vm, &mut overflow);

    let mut p3 = String::with_capacity(4 * 1024);
    equipment_tome::render_equipment_tome_body(&mut p3, vm, &mut overflow);

    let mut p4 = String::with_capacity(4 * 1024);
    chronicle::render_chronicle_body(&mut p4, vm, &mut overflow);

    let appendix_pages = overflow.render_appendix_page_bodies();
    let total_pages = 4usize.saturating_add(appendix_pages.len()) as u8;

    let mut out = String::with_capacity(20 * 1024);
    write_page_header_of(&mut out, vm, 1, total_pages, "");
    out.push_str(&p1);

    out.push_str("\n\\clearpage\n");
    write_page_header_of(&mut out, vm, 2, total_pages, "Grimoire & Arcane Racks");
    out.push_str(&p2);

    out.push_str("\n\\clearpage\n");
    write_page_header_of(&mut out, vm, 3, total_pages, "Armory & Features Tome");
    out.push_str(&p3);

    out.push_str("\n\\clearpage\n");
    write_page_header_of(&mut out, vm, 4, total_pages, "Subordinates & Chronicle");
    out.push_str(&p4);

    for (idx, body) in appendix_pages.iter().enumerate() {
        let page_num = 5u8.saturating_add(idx as u8);
        out.push_str("\n\\clearpage\n");
        write_page_header_of(
            &mut out,
            vm,
            page_num,
            total_pages,
            "Overflow Continuation Appendix",
        );
        out.push_str(body);
    }

    out
}

/// Emit the heraldic page header bar for page `page_num` of `total_pages`.
pub(crate) fn write_page_header_of(
    out: &mut String,
    vm: &SheetViewModel,
    page_num: u8,
    total_pages: u8,
    title_suffix: &str,
) {
    let title = if title_suffix.is_empty() {
        encode_tex_clamped(&vm.character_name, 48)
    } else {
        format!(
            "{} — {}",
            encode_tex_clamped(&vm.character_name, 34),
            encode_tex_text(title_suffix)
        )
    };
    let subtitle = encode_tex_clamped(&vm.subtitle, 90);
    let badge = encode_tex_clamped(&vm.lens_badge, 28);
    let _ = writeln!(
        out,
        "\\gladiusPageHeader{{{title}}}{{{subtitle}}}{{{badge}}}{{PAGE {page_num} / {total_pages}}}"
    );
}

/// Emit a `[Domain Suppressed]` watermark notice inside a column of width `width_pt`.
pub(crate) fn write_suppressed_notice(
    out: &mut String,
    width_pt: u32,
    domain: SnapshotDomain,
    reasons: &[String],
) {
    let label = encode_tex_text(domain_display_name(domain));
    let joined = if reasons.is_empty() {
        "Domain quarantined due to unresolved evaluation diagnostics.".to_string()
    } else {
        reasons
            .iter()
            .take(2)
            .map(|r| r.trim())
            .collect::<Vec<_>>()
            .join("; ")
    };
    let safe_reasons = encode_tex_clamped(&joined, 130);
    let _ = writeln!(
        out,
        "\\gladiusSuppressedNotice{{{width_pt}}}{{{label}}}{{{safe_reasons}}}"
    );
}
