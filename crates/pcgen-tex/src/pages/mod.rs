//! 4-page BG3-inspired Neo-Arcane character sheet LaTeX generators.
//!
//! - Page 1 ([`hero`]): Hero Dashboard (Heraldic Header, Saves, Skills, Orbital Ability Arc,
//!   Initiative/Heater-Shield AC/Speed Triptych, Vitality & CMB/CMD, Multi-Modal Attacks).
//! - Page 2 ([`grimoire`]): 3-Column 0–9 Grimoire, `ArcanistHybrid`, Psionics & Non-Vancian racks.
//! - Page 3 ([`equipment_tome`]): Armory, Coin Purse, Charge Slots & 2-Column `SlotTree` Tome.
//! - Page 4 ([`chronicle`]): 3-Stratum `SubordinateEntity` Statblocks & `BuildHistory` Chronicle.

pub mod chronicle;
pub mod equipment_tome;
pub mod grimoire;
pub mod hero;

use crate::escape::{encode_tex_clamped, encode_tex_text};
use crate::view_model::{domain_display_name, SheetViewModel};
use pcgen_engine_core::SnapshotDomain;
use std::fmt::Write as _;

/// Render all 4 pages of the Gladius folio body (between `\begin{document}` and `\end{document}`).
pub fn render_four_pages(vm: &SheetViewModel) -> String {
    let mut out = String::with_capacity(16 * 1024);
    hero::render_hero_page(&mut out, vm);
    out.push_str("\n\\clearpage\n");
    grimoire::render_grimoire_page(&mut out, vm);
    out.push_str("\n\\clearpage\n");
    equipment_tome::render_equipment_tome_page(&mut out, vm);
    out.push_str("\n\\clearpage\n");
    chronicle::render_chronicle_page(&mut out, vm);
    out
}

/// Emit the heraldic page header bar for page `page_num` of 4.
pub(crate) fn write_page_header(
    out: &mut String,
    vm: &SheetViewModel,
    page_num: u8,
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
        "\\gladiusPageHeader{{{title}}}{{{subtitle}}}{{{badge}}}{{PAGE {page_num} / 4}}"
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
