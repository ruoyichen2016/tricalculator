//! Psionics (Magic Mantle UMD, Ardent, Divine Mind) and Wu Jen spellbook writing commit handlers.

use super::ops::opt_scalar;
use crate::forms::{number, value, FormResult};
use pcgen_engine::{CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Psionics acquisition and Wu Jen spellbook writing operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum PsionicsWritingOp {
    MagicMantleUmdReconcile,
    ArdentLearningLevel,
    ArdentMantleSelect,
    ArdentPowerSelect,
    ArdentPriorityDecide,
    DivineMindPatron,
    DivineMindPower,
    DivineMindMantle,
    WritingInscriptionComplete,
    WritingBorrowedPrepare,
    WritingReconstructionComplete,
}

pub(super) fn execute(
    op: PsionicsWritingOp,
    engine: &Engine,
    character: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<Vec<String>> {
    use PsionicsWritingOp as Op;
    match op {
        Op::MagicMantleUmdReconcile => {
            *character = engine.reconcile_magic_mantle_umd(
                character,
                number(f, "prior_points")?,
                value(f, "source")?,
                f.contains_key("complete_actual_purchases"),
            )?;
            Ok(vec!["Original Magic-mantle UMD purchase evidence and one-time additional ranks recorded. No skill points were refunded or created; historical purchases were not reconstructed from current ranks.".into()])
        }
        Op::ArdentLearningLevel
        | Op::ArdentMantleSelect
        | Op::ArdentPowerSelect
        | Op::ArdentPriorityDecide => {
            *character = crate::ardent_forms::execute(engine, character, f)?;
            Ok(vec!["Ardent acquisition recorded with its actual learning context and source. Known powers and mantle priorities retain their original acquisition history; no power was manifested and no power points were recovered.".into()])
        }
        Op::DivineMindPatron => {
            *character = engine.select_divine_mind_patron(
                character,
                value(f, "deity")?,
                value(f, "source")?,
            )?;
            Ok(vec!["Divine Mind patron and alignment qualification recorded; no mantle, power or power points granted by this choice.".into()])
        }
        Op::DivineMindPower => {
            *character = engine.select_divine_mind_power(
                character,
                number(f, "slot")?,
                value(f, "mantle")?,
                value(f, "power")?,
                value(f, "source")?,
            )?;
            Ok(vec!["Divine Mind known power recorded with its native definition, mantle, acquisition slot and source; no manifestation or power-point recovery occurred.".into()])
        }
        Op::DivineMindMantle => {
            *character = engine.select_divine_mind_mantle(
                character,
                number(f, "slot")?,
                value(f, "mantle")?,
                value(f, "source")?,
            )?;
            Ok(vec!["Divine Mind mantle selection recorded against its deity assignment and acquired slot; no aura activated and no power learned.".into()])
        }
        Op::WritingInscriptionComplete => {
            *character = engine.complete_wu_jen_inscription(
                character,
                value(f, "writing_id")?,
                value(f, "source")?,
                f.contains_key("actual_writing_and_access"),
            )?;
            Ok(vec!["Inscription completed: copied spell recorded without prepared copies; reserved materials consumed once; the corresponding source scroll spell consumed when applicable. Source spellbooks remain intact.".into()])
        }
        Op::WritingBorrowedPrepare => {
            let die = if f.contains_key("take_ten") {
                None
            } else {
                Some(number(f, "die")?)
            };
            let school_modifier =
                opt_scalar::<i32>(f, "school_modifier", "Invalid specialist modifier")?
                    .unwrap_or(0);
            *character = engine.prepare_wu_jen_from_borrowed_book_check(
                character,
                pcgen_engine::spellbook_learning::WuJenBorrowedBookCheck {
                    id: value(f, "writing_id")?,
                    die,
                    threatened_or_distracted: !f.contains_key("actual_quiet"),
                    requested_school_modifier: school_modifier,
                    included_school_modifier: f.contains_key("included_school_modifier"),
                    source: value(f, "source")?,
                    actual_preparation: f.contains_key("actual_preparation"),
                },
            )?;
            Ok(vec!["Borrowed-book preparation attempt recorded. Success adds one ordinary prepared copy; failure adds none and prevents another attempt from the same physical source until the next actual day. The book's ownership and access are unchanged.".into()])
        }
        Op::WritingReconstructionComplete => {
            *character = engine.complete_wu_jen_book_reconstruction(
                character,
                value(f, "writing_id")?,
                value(f, "source")?,
                f.contains_key("actual_work_and_access"),
            )?;
            Ok(vec!["Book reconstruction completed: receiving-book entry recorded, actual reserved materials consumed once, and one prepared copy expended without casting.".into()])
        }
    }
}
