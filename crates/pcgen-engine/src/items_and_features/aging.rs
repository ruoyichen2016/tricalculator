//! Forward age transitions and Timeless Body; racial age thresholds are scene facts.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::aging::AgeStage;
impl Engine {
    pub fn advance_age_stage(
        &self,
        d: &CharacterDraft,
        next: AgeStage,
        magical: bool,
    ) -> EngineResult<PlayResult> {
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let timeless = snapshot
            .active_abilities
            .iter()
            .any(|id| id == "druid_~_timeless_body" || id == "monk_~_timeless_body");
        if magical && timeless {
            return crate::primitives::sla::finish_checked(
                d.class_play.clone(),
                false,
                vec!["Timeless Body prevents magical aging.".into()],
            );
        }
        let previous = &d.class_play.scene.aging;
        if next <= previous.stage {
            return Err(EngineError::invalid_input(
                "Choose a later age stage; this action cannot rejuvenate or repeat an age transition",
            ));
        }
        let mut state = d.class_play.clone();
        state.scene.aging.stage = next;
        state.scene.aging.mental_bonus += next.mental_bonus() - previous.stage.mental_bonus();
        if !timeless {
            state.scene.aging.physical_penalty +=
                next.physical_penalty() - previous.stage.physical_penalty();
        }
        crate::primitives::sla::finish_checked(state,true,vec![format!("Age advanced to {next:?}. Prior penalties remain; mental age bonuses accrue. Timeless Body active: {timeless}."),"Age thresholds and maximum lifespan remain campaign facts; Timeless Body does not prevent death from old age.".into()])
    }
}
