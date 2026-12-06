//! Forms for physical trail checks, terrain interactions, and encounter tracking.
mod arcane_attunement;
mod combat_actions;
mod companions;
mod divine_classes;
mod divine_mind;
mod divine_mind_mantles;
mod draconic;
mod field_tracking;
mod magic_and_afflictions;
mod martial_and_stealth;
mod ops;
mod psionics_and_lurk;
mod spellthief;
mod spellthief_variants;
mod terrain;
#[cfg(test)]
mod tests;
mod warlock;

use crate::forms::{FormError, FormResult};
use ops::TrackingOp;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

/// Renders all tracking, tactical encounter, and class-feature forms in encounter-desk order.
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    divine_classes::render_cleric(out, id, d);
    arcane_attunement::render_bard(out, id, d);
    companions::render_dark_companion(out, id, d);
    arcane_attunement::render_duskblade(out, id, d);
    psionics_and_lurk::render_psionic_negative_levels(out, id, d);
    psionics_and_lurk::render_lurk_early(out, id, d);
    divine_classes::render_favored_soul(out, id, d, engine);
    psionics_and_lurk::render_lurk_augments(out, id, d);
    combat_actions::render_initiative(out, id, d);
    martial_and_stealth::render_monk(out, id, d);
    render_sibling_class_sections(out, id, d);
    martial_and_stealth::render_knight_defeats(out, d);
    crate::class_resource_forms::psionic_aura_mantles::render_magic_mantle(out, id, d);
    super::native_powers_forms::render(out, id, d);
    combat_actions::render_grapple_and_feint(out, id, d);
    psionics_and_lurk::render_psionic_reserve(out, id, d);
    divine_mind::render(out, id, d);
    render_sibling_spirit_sections(out, id, d, engine);
    combat_actions::render_incorporeal_melee(out, id, d);
    companions::render_familiar_augment(out, id, d);
    magic_and_afflictions::render_detection_concentration(out, id, d);
    terrain::render(out, id, d, engine);
    draconic::render(out, id, d, engine);
    spellthief_variants::render_variants(out, id, d);
    field_tracking::render_age_and_tracking(out, id, d);
}

fn render_sibling_class_sections(out: &mut String, id: &str, d: &CharacterDraft) {
    super::experience_forms::render(out, id, d);
    crate::class_resource_forms::psionic_aura_mantles::render_corruption_aura(out, id, d);
    crate::class_resource_forms::psionic_aura_mantles::render_consumption_aura(out, id, d);
    crate::class_resource_forms::psionic_aura_mantles::render_fate_aura(out, id, d);
    super::sunder_forms::render(out, id, d);
    super::hinder_forms::render(out, id, d);
    super::sensory_ambush_forms::render(out, id, d);
    super::painful_strike_forms::render(out, id, d);
    super::shuriken_forms::render(out, id, d);
    super::weaken_heart_forms::render(out, id, d);
    super::ordinary_casting_forms::render(out, id, d);
    super::repose_forms::render(out, id, d);
    crate::class_resource_forms::psionic_aura_mantles::render_consumption_mantle(out, id, d);
    crate::class_resource_forms::psionic_aura_mantles::render_pain_mantle(out, id, d);
    super::fate_granted_forms::render(out, id, d);
    super::loyal_death_forms::render(out, id, d);
}

fn render_sibling_spirit_sections(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    super::spellbook_learning_forms::render(out, id, d);
    super::favored_spirits_forms::render(out, id, d);
    super::paladin_detection_forms::render(out, id, d);
    super::samurai_forms::render(out, id, d);
    super::hexblade_forms::render(out, id, d, engine);
    super::spirit_shaman_forms::render(out, id, d);
    super::spirit_detection_forms::render(out, id, d);
    super::spirit_blessing_forms::render(out, id, d);
}

/// Dispatches submitted tracking, hiding, undergrowth, Scout stride, and age-transition forms.
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let mut state = d.class_play.clone();
    state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
    match TrackingOp::from_form(f)? {
        TrackingOp::AgeTransition => {
            field_tracking::execute_age_transition(e, d, f).map_err(FormError::from)
        }
        TrackingOp::HideOpposed => terrain::execute_hide_opposed(e, d, f).map_err(FormError::from),
        TrackingOp::HideEligibility => {
            terrain::execute_hide_eligibility(e, d, f, state).map_err(FormError::from)
        }
        TrackingOp::ScoutFlawlessStride => {
            martial_and_stealth::execute_scout_flawless_stride(e, d, f)
        }
        TrackingOp::WoodlandStrideMove => {
            terrain::execute_woodland_stride_move(e, d, f).map_err(FormError::from)
        }
        TrackingOp::Undergrowth => {
            terrain::execute_undergrowth(e, d, f, state).map_err(FormError::from)
        }
        TrackingOp::TrailPresence => {
            field_tracking::execute_trail_presence(e, d, f, state).map_err(FormError::from)
        }
        TrackingOp::Tracking => {
            field_tracking::execute_tracking(e, d, f, state).map_err(FormError::from)
        }
    }
}
