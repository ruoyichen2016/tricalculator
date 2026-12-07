//! Top-level strongly-typed operation enum for `class_resource_forms`.
//!
//! Each domain submodule owns a `#[serde(tag = "op", rename_all = "snake_case")]` unit enum
//! representing its HTML form operations; `ClassResourceOp` composes them so every op string
//! from the wire is validated and routed through serde with zero raw string op matching.

use super::super::forms::{value, FormError, FormResult};
use super::casting_tapestry::CastingTapestryOp;
use super::delegated::{DelegatedOp, TrackingDelegatedOp};
use super::divine_paladin::DivinePaladinOp;
use super::familiars_spells::FamiliarsSpellsOp;
use super::martial_stealth::MartialStealthOp;
use super::psionics_mantles::PsionicsMantlesOp;
use super::serde_form::deserialize_op_tag;
use super::spelltheft_detection::SpelltheftDetectionOp;
use super::warlock_draconic::WarlockDraconicOp;
use super::wu_jen_casting::WuJenCastingOp;
use serde::Deserialize;
use std::collections::BTreeMap;

/// Unified typed operation tag routed by `class_resource_forms::execute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(untagged)]
pub(super) enum ClassResourceOp {
    Tracking(TrackingDelegatedOp),
    Delegated(DelegatedOp),
    WuJenCasting(WuJenCastingOp),
    CastingTapestry(CastingTapestryOp),
    PsionicsMantles(PsionicsMantlesOp),
    SpelltheftDetection(SpelltheftDetectionOp),
    WarlockDraconic(WarlockDraconicOp),
    DivinePaladin(DivinePaladinOp),
    MartialStealth(MartialStealthOp),
    FamiliarsSpells(FamiliarsSpellsOp),
}

/// Parse the `"op"` form field into a strongly-typed `ClassResourceOp`.
///
/// Preserves exact wire error semantics:
/// - absent `"op"` key -> `Err(FormError::InvalidField("Missing op"))`
/// - unknown or empty `"op"` value -> `Err(FormError::InvalidField("Unknown operation"))`
pub(super) fn parse_op(f: &BTreeMap<String, String>) -> FormResult<ClassResourceOp> {
    let op = value(f, "op")?;
    deserialize_op_tag::<ClassResourceOp>(op)
        .map_err(|_| FormError::invalid_field("Unknown operation"))
}
