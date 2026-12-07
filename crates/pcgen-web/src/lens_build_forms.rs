//! Zero-JS `FormSpec` UI & HTTP routes for:
//! - Active `RuleLens` switching and optional per-character `HorizonLens` override on `/build`
//! - Opt-in external extension pack mounting / unmounting (`extensions/<pack_id>/`)
//! - Per-level fractional Favored Class Bonus (`FCB`) selection & cumulative progress tables
//! - Multi-archetype `SlotTree ⊗` conflict preview on `/build` and `/editor`
//! - Generic decision-slot & Shaman `DailyRest` rebind forms (`decision_forms`) on `/build` and `/decisions`
//! - Interactive PF1 & hybrid encounter controls (`WieldTopology`, Brawler *Martial Flexibility*,
//!   Skald *Inspired Rage* party `AuraConsent` matrix, and generic mechanism cards) on `/play-cards`

#[path = "lens_build_forms_parts/ancestry_ops.rs"]
mod ancestry_ops;
#[path = "lens_build_forms_parts/ancestry_species.rs"]
mod ancestry_species;
#[path = "lens_build_forms_parts/decisions.rs"]
mod decisions;
#[path = "lens_build_forms_parts/fcb_and_archetypes.rs"]
mod fcb_and_archetypes;
#[path = "lens_build_forms_parts/html_helpers.rs"]
mod html_helpers;
#[path = "lens_build_forms_parts/lens_and_extensions.rs"]
mod lens_and_extensions;
#[path = "lens_build_forms_parts/play_cards_ops.rs"]
mod play_cards_ops;
#[path = "lens_build_forms_parts/play_cards_views.rs"]
mod play_cards_views;

pub(crate) use ancestry_ops::{
    apply_ancestry_op, extract_art_patches_from_form, find_race_ci, find_template_ci,
    render_ancestry_section, run_racial_art_stack_op, template_select_options,
};
pub(crate) use ancestry_species::{
    build_race_family_select_groups, parse_truthy_flag, render_creature_body_card,
    render_racial_art_preview_card, render_species_family_filter_bar,
};
pub(crate) use decisions::{apply_bind_decision_typed, decisions_page, decisions_post};
pub(crate) use fcb_and_archetypes::{
    apply_add_fcb, apply_remove_fcb, parse_fcb_choice_from_form, render_archetype_preview_card,
    render_fcb_progress_table, run_archetype_stack_op,
};
pub(crate) use lens_and_extensions::{
    apply_extension_mount_op, apply_lens_settings, render_lens_and_decisions_sections,
};
pub(crate) use play_cards_ops::play_cards_post;
pub(crate) use play_cards_views::{play_cards_page, render_inline_play_cards};
