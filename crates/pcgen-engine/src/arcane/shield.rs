//! SRD Shield: source-bound, dismissible force shield and Magic Missile immunity.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::combat::SpellCondition;
pub(crate) use pcgen_engine_core::play_queries::shield::active;

impl Engine {
    pub fn dismiss_native_shield(
        &self,
        d: &CharacterDraft,
        casting: &str,
        standard_available: bool,
        gesture_available: bool,
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::from_legacy)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown Shield casting"))?;
        if !standard_available
            || !gesture_available
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "panicked", "dazed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || !cast.spell.eq_ignore_ascii_case("Shield")
            || cast.caster_actor.as_deref().unwrap_or("self") != "self"
        {
            return Err(EngineError::rule_failure(
                "Require a capable original caster, a standard action and gesture to dismiss its own Shield",
            ));
        }
        let live = d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .any(|effect| {
                effect.casting == casting
                    && effect.target == "self"
                    && effect.expires > d.class_play.scene.encounter.seconds
                    && matches!(effect.condition, SpellCondition::Shield)
            });
        let withheld = d
            .class_play
            .combat
            .tactics
            .stolen_spell_effects
            .values()
            .any(|theft| {
                theft.casting == casting
                    && theft.target == "self"
                    && theft.original.values().any(|effect| {
                        effect.expires > d.class_play.scene.encounter.seconds
                            && matches!(effect.condition, SpellCondition::Shield)
                    })
            });
        if !live && !withheld {
            return Err(EngineError::rule_failure(
                "This source has no active Shield on self to dismiss",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        crate::spellthief_effect::end_source_target_effects(&mut state, casting, "self");
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Shield source {casting} dismissed with a standard action and gesture; its shield AC and Magic Missile protection end, other sources remain"
            )],
        )
    }
}
