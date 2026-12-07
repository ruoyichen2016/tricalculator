//! CPsi p.71: actual free-action focus expenditure for one Concentration check.
use crate::divine_mind::aura_engine::{reject_rule, MantleAuraEngine, MantleGate};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineResult};
use pcgen_core::{class_play::ClassPlay, encounter_ledger::EncounterLedger, repose::*};

pub(crate) fn consume(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    ledger: &mut EncounterLedger,
    check: &str,
    facts: &mut Vec<String>,
) -> EngineResult<i32> {
    let Some(declaration) = ledger.repose_declaration() else {
        return Ok(0);
    };
    reject_rule(
        declaration.seconds != state.scene.encounter.seconds
            || !state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| turn.own_turn_open && turn.turn == declaration.turn),
        "Renew or clear the unused Repose declaration; this supported free action belongs to its actual own turn and immediate check context",
    )?;
    let context = MantleAuraEngine::draft_with_state(d, state);
    crate::divine_mind::require_repose_focus(&context)?;
    let sources = MantleAuraEngine::gate(&context)
        .granted_sources("Repose")
        .into_iter()
        .map(|src| ReposeSource {
            class_id: src.class_id.into(),
            acquisition_source: src.acquisition_source,
        })
        .collect();
    ledger.set_repose_declaration(None);
    state.psionics.psionic_focus = None;
    state.psionics.repose_uses.push(ReposeUse {
        declaration,
        check: check.into(),
        seconds: state.scene.encounter.seconds,
        bonus: 5,
        sources,
    });
    facts.push(format!("Repose: actual focus expended as a free action for +5 to Concentration {check}. Focused passive +2 is absent for this roll; repeated mantle sources do not multiply the bonus. No standard, move or swift action spent."));
    Ok(5)
}

impl Engine {
    pub fn declare_repose_check(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_free_action: bool,
        before_roll: bool,
    ) -> EngineResult<PlayResult> {
        reject_rule(
            d.encounter_ledger.fate_mantle_concentration().is_some(),
            "Clear the unused Fate Concentration choice before declaring Repose; one focus cannot pay both",
        )?;
        crate::divine_mind::require_repose_focus(d)?;
        let req_msg = "Declare the next actual Repose Concentration use before rolling with sourced free-action circumstances and no prior declaration pending";
        let trimmed_source =
            MantleGate::require_source(source, actual_free_action && before_roll, 4000, req_msg)?;
        let turn = MantleAuraEngine::gate(d)
            .require_own_turn("This Repose free-action path requires a tracked actual own turn")?;
        reject_rule(d.encounter_ledger.repose_declaration().is_some(), req_msg)?;
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_repose_declaration(Some(ReposeDeclaration {
            seconds: state.scene.encounter.seconds,
            turn,
            source: trimmed_source.into(),
        }));
        crate::feature_resolution::finish_ledger(state, ledger, true, vec!["Repose declared for the immediately following supported actual Concentration check. The check transaction spends focus and applies +5 once; declaration and previews spend nothing. Clear or renew if time/turn changes.".into()])
    }

    pub fn clear_repose_check(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_repose_declaration(None);
        crate::feature_resolution::finish_ledger(
            d.class_play.clone(),
            ledger,
            true,
            vec![
                "Unused Repose declaration cleared; actual past focus expenditures remain spent."
                    .into(),
            ],
        )
    }
}
