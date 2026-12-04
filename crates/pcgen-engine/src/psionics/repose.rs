//! CPsi p.71: actual free-action focus expenditure for one Concentration check.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::ClassPlay, repose::*};
pub(crate) fn consume(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    check: &str,
    facts: &mut Vec<String>,
) -> Result<i32, String> {
    let Some(declaration) = state.psionics.repose_declaration.clone() else {
        return Ok(0);
    };
    if declaration.seconds != state.scene.encounter.seconds
        || !state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open && turn.turn == declaration.turn)
    {
        return Err("Renew or clear the unused Repose declaration; this supported free action belongs to its actual own turn and immediate check context".into());
    }
    let mut context = d.clone();
    context.class_play = state.clone();
    crate::divine_mind::require_repose_focus(&context)?;
    let mut sources = Vec::new();
    if crate::ardent::mantle_granted(&context, "Repose") {
        if let Some(record) = crate::ardent::granted_mantle(&context, "Repose") {
            sources.push(ReposeSource {
                class_id: "Ardent".into(),
                acquisition_source: record.source.clone(),
            });
        }
    }
    if crate::divine_mind::mantle_granted(&context, "Repose") {
        if let Some(record) = crate::divine_mind::granted_mantle(&context, "Repose") {
            sources.push(ReposeSource {
                class_id: "Divine Mind".into(),
                acquisition_source: record.source.clone(),
            });
        }
    }
    state.psionics.repose_declaration = None;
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
    ) -> Result<PlayResult, String> {
        if d.class_play.psionics.fate_mantle_concentration.is_some() {
            return Err("Clear the unused Fate Concentration choice before declaring Repose; one focus cannot pay both".into());
        }
        crate::divine_mind::require_repose_focus(d)?;
        if !actual_free_action
            || !before_roll
            || source.trim().is_empty()
            || source.len() > 4000
            || d.class_play.psionics.repose_declaration.is_some()
        {
            return Err("Declare the next actual Repose Concentration use before rolling with sourced free-action circumstances and no prior declaration pending".into());
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or("This Repose free-action path requires a tracked actual own turn")?;
        let mut state = d.class_play.clone();
        state.psionics.repose_declaration = Some(ReposeDeclaration {
            seconds: state.scene.encounter.seconds,
            turn: turn.turn,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec!["Repose declared for the immediately following supported actual Concentration check. The check transaction spends focus and applies +5 once; declaration and previews spend nothing. Clear or renew if time/turn changes.".into()])
    }
    pub fn clear_repose_check(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.psionics.repose_declaration = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec![
                "Unused Repose declaration cleared; actual past focus expenditures remain spent."
                    .into(),
            ],
        )
    }
}
