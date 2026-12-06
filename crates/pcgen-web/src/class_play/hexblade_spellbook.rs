//! Hexblade, Spirit Shaman retrieval, Wizard spellbook, core spontaneous learning, and
//! necromancy character-transition commit handlers.

use super::ops::{opt_raw_nonempty, parse_enum, semicolon_list};
use crate::forms::{number, value, FormResult};
use pcgen_engine::{CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Hexblade, Spirit Shaman, Wizard book, core spontaneous, and necromancy character operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum HexbladeSpellbookOp {
    HexbladeBonusFeat,
    HexbladeFamiliarDeparture,
    HexbladeFamiliarLoss,
    HexbladeFamiliarRestore,
    HexbladeFamiliarBegin,
    HexbladeFamiliarInterrupt,
    HexbladeFamiliarComplete,
    SpiritRetrievalCommit,
    WizardSpecialization,
    WizardLevelBook,
    WizardInitialBook,
    CoreSpontaneousLearn,
    HexbladeLearn,
    NecroLich,
    NecroNegativeDay,
}

/// Strongly-typed Hexblade familiar loss cause submitted via the `"loss_kind"` select input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum FamiliarLossKind {
    Death,
    Dismissal,
}

pub(super) fn execute(
    op: HexbladeSpellbookOp,
    engine: &Engine,
    character: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<Vec<String>> {
    use HexbladeSpellbookOp as Op;
    match op {
        Op::HexbladeBonusFeat => {
            *character = engine.select_hexblade_bonus_feat_with_school(
                character,
                number(f, "slot")?,
                value(f, "feat")?,
                opt_raw_nonempty(f, "school"),
            )?;
            Ok(vec!["Hexblade bonus feat acquired in its dedicated class slot; normal prerequisites apply. The grant is retained after loss of spells and supernatural powers.".into()])
        }
        Op::HexbladeFamiliarDeparture => {
            *character = engine.record_hexblade_familiar_departure(
                character,
                value(f, "departure_source")?,
                f.contains_key("actually_departed"),
            )?;
            Ok(vec!["The ex-Hexblade's ordinary animal has actually departed. This is not a familiar death or voluntary dismissal and does not apply their XP loss.".into()])
        }
        Op::HexbladeFamiliarLoss => {
            let kind: FamiliarLossKind = parse_enum(f, "loss_kind", "Choose death or dismissal")?;
            let died = matches!(kind, FamiliarLossKind::Death);
            *character = engine.lose_hexblade_familiar(
                character,
                died,
                number(f, "fortitude_die")?,
                value(f, "event_source")?,
                number(f, "days_per_year")?,
                value(f, "calendar_source")?,
            )?;
            Ok(vec!["Familiar loss resolved against DC 15 Fortitude; native advancement XP reduced with a zero floor. Familiar removed and calendar-specific year-and-day replacement waiting period recorded. Any resulting character-level loss still requires advancement reconciliation.".into()])
        }
        Op::HexbladeFamiliarRestore => {
            *character = engine.restore_hexblade_familiar(
                character,
                value(f, "resurrection_source")?,
                f.contains_key("completed_resurrection"),
            )?;
            Ok(vec!["The same slain familiar returned from a recorded completed resurrection. No familiar level or Constitution penalty and no reimbursement of the master's XP. This does not cast or pay for resurrection.".into()])
        }
        Op::HexbladeFamiliarBegin => {
            *character = engine.begin_hexblade_familiar_ritual(
                character,
                value(f, "species")?,
                value(f, "payment_source")?,
                f.contains_key("materials_paid"),
            )?;
            Ok(vec!["Hexblade familiar ritual begun; external 100 gp material expenditure recorded. Complete 24 uninterrupted hours before acquisition.".into()])
        }
        Op::HexbladeFamiliarInterrupt => {
            *character = engine.interrupt_hexblade_familiar_ritual(character)?;
            Ok(vec!["Familiar ritual interrupted; no familiar acquired or automatic material refund applied.".into()])
        }
        Op::HexbladeFamiliarComplete => {
            *character = engine
                .complete_hexblade_familiar_ritual(character, f.contains_key("uninterrupted"))?;
            Ok(vec!["Hexblade familiar acquired after the timed ritual. Native loss and recorded resurrection are available; actor-body synchronization and resulting character-level loss remain incomplete.".into()])
        }
        Op::SpiritRetrievalCommit => {
            let choices = crate::spirit_shaman_forms::retrieval_choices(f)?;
            *character = engine.commit_spirit_retrieval_variants(character, &choices)?;
            Ok(vec!["Daily Spirit Shaman variants committed once; apply the separate recent-cast-aware recovery at this completion time.".into()])
        }
        Op::WizardSpecialization => {
            let school = opt_raw_nonempty(f, "school");
            let prohibited = semicolon_list(f, "prohibited")?;
            *character = engine.select_wizard_specialization(
                character,
                school,
                &prohibited,
                value(f, "source")?,
                f.contains_key("actual_acquisition"),
            )?;
            Ok(vec![
                "Permanent actual Wizard-1 school choice recorded.".into()
            ])
        }
        Op::WizardLevelBook => {
            let selected = semicolon_list(f, "spells")?;
            *character = engine.acquire_wizard_level_book_spells(
                character,
                value(f, "book")?,
                &selected,
                value(f, "source")?,
                f.contains_key("actual_acquisition"),
            )?;
            Ok(vec![
                "Two actual Wizard-level book spells recorded unprepared; no slots refreshed."
                    .into(),
            ])
        }
        Op::WizardInitialBook => {
            let selected = semicolon_list(f, "spells")?;
            *character = engine.acquire_wizard_initial_book(
                character,
                value(f, "book")?,
                &selected,
                value(f, "source")?,
                f.contains_key("actual_acquisition"),
            )?;
            Ok(vec![
                "Initial Wizard book recorded with unprepared native spells; no slots refreshed."
                    .into(),
            ])
        }
        Op::CoreSpontaneousLearn => {
            let old = opt_raw_nonempty(f, "replace");
            *character = engine.learn_core_spontaneous_spell(
                character,
                value(f, "track")?,
                value(f, "spell")?,
                old,
                value(f, "source")?,
                f.contains_key("at_acquisition"),
            )?;
            Ok(vec![
                "Actual core spontaneous spell acquisition recorded; no daily slots refreshed."
                    .into(),
            ])
        }
        Op::HexbladeLearn => {
            let old = opt_raw_nonempty(f, "replace");
            *character = engine.learn_hexblade_spell(
                character,
                value(f, "spell")?,
                old,
                f.contains_key("at_acquisition"),
            )?;
            Ok(vec!["Hexblade spell acquisition or class-level exchange recorded. Spell-effect execution and historical acquisition remain incomplete.".into()])
        }
        Op::NecroLich | Op::NecroNegativeDay => {
            let (updated, facts) = crate::necromancy_forms::character_change(engine, character, f)?;
            *character = updated;
            Ok(facts)
        }
    }
}
