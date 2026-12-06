//! Ordinary HTML forms for single-class resources and tapestry lifecycle.
//!
//! Organized into subsystem-aligned domain modules with strongly-typed serde operation
//! dispatch (`#[serde(tag = "op", rename_all = "snake_case")]`) preserving 100% HTML form
//! wire compatibility.

mod casting_tapestry;
mod delegated;
mod divine_paladin;
mod familiars_spells;
mod martial_stealth;
mod ops;
pub(crate) mod psionic_aura_mantles;
mod psionics_mantles;
mod serde_form;
mod spelltheft_detection;
mod warlock_draconic;
mod wu_jen_casting;

#[cfg(test)]
mod tests;

use super::forms::FormResult;
use ops::{parse_op, ClassResourceOp};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine, view: &str) {
    let show_all = view.is_empty() || view == "all";
    let show_scene = show_all || view == "scene";
    let show_casting = show_all || view == "casting";
    let show_defenses = show_all || view == "defenses";

    if show_scene {
        super::scene_forms::render(out, id, d);
        super::feature_forms::render(out, id, d, engine);
        wu_jen_casting::render_wu_jen(out, id, d, engine);
    }
    if show_casting {
        wu_jen_casting::render_one_round_casting(out, id, d, engine);
        casting_tapestry::render_core_casting(out, id, d, engine, show_all);
        super::item_forms::render(out, id, d, engine);
    }
    if show_defenses {
        super::defense_forms::render(out, id, d);
    }
    if show_casting {
        casting_tapestry::render_tapestry(out, id, d);
    }
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match parse_op(f)? {
        ClassResourceOp::Tracking(op) => delegated::execute_tracking(op, engine, d, f),
        ClassResourceOp::Delegated(op) => delegated::execute_delegated(op, engine, d, f),
        ClassResourceOp::WuJenCasting(op) => wu_jen_casting::execute(op, engine, d, f),
        ClassResourceOp::CastingTapestry(op) => casting_tapestry::execute(op, engine, d, f),
        ClassResourceOp::PsionicsMantles(op) => psionics_mantles::execute(op, engine, d, f),
        ClassResourceOp::SpelltheftDetection(op) => spelltheft_detection::execute(op, engine, d, f),
        ClassResourceOp::WarlockDraconic(op) => warlock_draconic::execute(op, engine, d, f),
        ClassResourceOp::DivinePaladin(op) => divine_paladin::execute(op, engine, d, f),
        ClassResourceOp::MartialStealth(op) => martial_stealth::execute(op, engine, d, f),
        ClassResourceOp::FamiliarsSpells(op) => familiars_spells::execute(op, engine, d, f),
    }
}
