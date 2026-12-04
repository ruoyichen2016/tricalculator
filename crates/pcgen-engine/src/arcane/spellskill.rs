//! Dragon #353 p.85 Spellskill: timed skill bonuses with sourced action rulings.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::spelltheft::{
    SpellskillActivationAction, SpellskillEffect, SpellskillPair, SpellskillSuppressionChange,
    SpellthiefSubstitution,
};

impl Engine {
    /// The caller selects an adjudicated action; the article supplies none.
    /// Native modes spend that action here. ExternallyResolved must refer to an
    /// already completed action and deliberately avoids a second ledger debit.
    pub fn record_spellskill_activation_with_action(
        &self,
        d: &CharacterDraft,
        pair: SpellskillPair,
        action: SpellskillActivationAction,
        source: &str,
        actual_context: bool,
    ) -> Result<PlayResult, String> {
        if !actual_context || source.trim().is_empty() || source.len() > 1000 {
            return Err("Supply the actual Spellskill action ruling, resolved activation circumstances and source; the magazine does not assign an action or ability type".into());
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the Spellskill user")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("A living conscious actor able to perform the adjudicated Spellskill activation is required".into());
        }
        if crate::mantle_confusion::confused(d, "self")
            && !d
                .class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(_, behavior)| {
                    behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
                })
        {
            return Err(
                "This deliberate Spellskill activation requires Act Normally while confused".into(),
            );
        }
        let level = d.level_in_class("Spellthief");
        if level < pair.minimum_level()
            || !d
                .spellthief_substitutions
                .contains(&SpellthiefSubstitution::Spellskill)
        {
            return Err(
                "Select Spellskill and meet this skill pair's Spellthief level requirement".into(),
            );
        }
        if d.spellthief_substitutions
            .iter()
            .any(|option| option.conflicts_with(SpellthiefSubstitution::Spellskill))
        {
            return Err("Spellskill conflicts with the selected casting replacement".into());
        }
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get("spellskill")
            .copied()
            .unwrap_or(0);
        if used >= level / 2 {
            return Err("No Spellskill daily uses remain".into());
        }
        if action != SpellskillActivationAction::ExternallyResolved {
            let turn = d
                .class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .ok_or(
                "Initialize actual turn tracking before spending the adjudicated action natively",
            )?;
            if action != SpellskillActivationAction::Immediate && !turn.own_turn_open {
                return Err("This adjudicated Spellskill action requires the actual own turn; only the explicitly selected immediate-action ruling supports off-turn activation".into());
            }
        }
        let mut state = d.class_play.clone();
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(level) * 60)
            .ok_or("Spellskill duration overflow")?;
        match action {
            SpellskillActivationAction::ExternallyResolved | SpellskillActivationAction::Free => {}
            SpellskillActivationAction::Swift => crate::reactive_actions::spend_swift(&mut state)?,
            SpellskillActivationAction::Immediate => {
                crate::reactive_actions::spend_immediate(&mut state)?
            }
            SpellskillActivationAction::Move => {
                crate::reactive_actions::spend_move_action(&mut state)?
            }
            SpellskillActivationAction::Standard => {
                crate::reactive_actions::spend_standard_action(&mut state)?
            }
            SpellskillActivationAction::FullRound => {
                crate::reactive_actions::spend_full_round_action(&mut state)?
            }
        }
        crate::divine_mind::interrupt_aura_meditation(
            &mut state,
            "Spellskill activation interrupted aura meditation",
        );
        crate::dragon_vitality::end_commune(
            &mut state,
            "Spellskill activation interrupted the commune",
        );
        crate::spirit_shaman::interrupt_meditation(
            &mut state,
            "Spellskill activation interrupted quiet meditation",
        );
        crate::spirit_shaman::interrupt_blessing_rite(
            &mut state,
            "Spellskill activation interrupted the meditative blessing rite",
        );
        state.scene.resources.daily.insert(
            "spellskill".into(),
            used.checked_add(1).ok_or("Spellskill usage overflow")?,
        );
        state.martial_stealth.spellskill = Some(SpellskillEffect {
            pair,
            bonus: level / 3,
            expires,
            activation_source: source.trim().into(),
            activation_action: action,
            started: Some(state.scene.encounter.seconds),
            suppression_changes: Vec::new(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Spellskill: {:?}, enhancement +{}, expires at encounter second {expires}; daily use {}/{}. Replaces the previous pair without refund. Adjudicated action: {action:?}; source: {source}. A native action choice is charged here; ExternallyResolved records an already resolved action without charging it again. No spell slot or stolen spell is consumed and skill checks do not discharge this duration-based bonus.",pair.skills(),level/3,used+1,level/2)])
    }

    /// Record actual suppression/resumption of this specific existing effect.
    /// No Ex/Su/Sp classification or automatic antimagic rule is inferred.
    pub fn record_spellskill_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
        actual_context: bool,
    ) -> Result<PlayResult, String> {
        if !actual_context || source.trim().is_empty() || source.len() > 1000 {
            return Err("Supply the actual source-adjudicated suppression or resumption of this Spellskill effect".into());
        }
        let effect = d
            .class_play
            .martial_stealth
            .spellskill
            .as_ref()
            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
            .ok_or("Select an unexpired Spellskill effect")?;
        if effect.suppressed() == suppressed {
            return Err(
                "This Spellskill effect already has the requested suppression state".into(),
            );
        }
        let expires = effect.expires;
        let mut state = d.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state
            .martial_stealth
            .spellskill
            .as_mut()
            .ok_or("Spellskill effect unavailable")?
            .suppression_changes
            .push(SpellskillSuppressionChange {
                seconds,
                suppressed,
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec![format!("Spellskill suppression {suppressed}, source: {source}. Original expiry remains {expires}; no duration pause/refresh, daily-use refund, new activation, spell payment, or action expenditure is inferred.")])
    }
}
