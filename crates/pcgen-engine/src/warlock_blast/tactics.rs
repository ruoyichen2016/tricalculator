//! Confusion turn adjudication, actor size registration, and Entropic Warding
//! incoming ranged spell checks.

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::DefenseOutcome, combat::ConfusionBehavior};

pub(super) fn map_confusion_percentile(percentile: u32) -> EngineResult<ConfusionBehavior> {
    Ok(match percentile {
        1..=10 => ConfusionBehavior::AttackCaster,
        11..=20 => ConfusionBehavior::ActNormally,
        21..=50 => ConfusionBehavior::Babble,
        51..=70 => ConfusionBehavior::FleeCaster,
        71..=100 => ConfusionBehavior::AttackNearest,
        _ => {
            return Err(EngineError::invalid_input(
                "Supply a confusion percentile from 1 to 100",
            ))
        }
    })
}

impl Engine {
    pub fn confusion_cannot_act(
        &self,
        d: &CharacterDraft,
        required_action_impossible: bool,
    ) -> Result<PlayResult, String> {
        if !required_action_impossible
            || !crate::mantle_confusion::confused(d, "self")
            || !crate::combat::confusion_behavior_current(d)
        {
            return Err(EngineError::rule_failure(
                "Confirm that the current active source's required confusion behavior cannot be carried out",
            )
            .into());
        }
        let ledger = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| EngineError::rule_failure("Open the actual own turn"))?;
        let (turn, behavior) = d
            .class_play
            .combat
            .tactics
            .confusion_turn
            .filter(|(turn, _)| *turn == ledger.turn)
            .ok_or_else(|| {
                EngineError::rule_failure("Record the current confusion behavior first")
            })?;
        if matches!(
            behavior,
            ConfusionBehavior::ActNormally | ConfusionBehavior::Babble
        ) {
            return Err(EngineError::rule_failure(
                "Only an impossible forced confusion behavior changes to babbling",
            )
            .into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.confusion_turn = Some((turn, ConfusionBehavior::Babble));
        crate::feature_resolution::finish(
            state,
            true,
            vec![
                "The required confusion action cannot be carried out: actor babbles instead for this turn; the behavior die cannot be rerolled"
                    .into(),
            ],
        )
    }

    pub fn record_confusion_turn(
        &self,
        d: &CharacterDraft,
        percentile: u32,
    ) -> Result<PlayResult, String> {
        let ledger = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Open the actual own turn before determining confusion behavior",
                )
            })?;
        if crate::combat::confusion_behavior_current(d)
            && d.class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(turn, _)| turn == ledger.turn)
        {
            return Err(EngineError::rule_failure(
                "Confusion behavior is already recorded for this own turn; do not reroll",
            )
            .into());
        }
        let mut state = d.class_play.clone();
        let active = crate::combat::active_confusion_sources(d, &state);
        if active.is_empty() {
            return Err(EngineError::rule_failure(
                "Source-tracked active confusion is required for turn behavior recording",
            )
            .into());
        }
        let targets = state
            .combat
            .tactics
            .confusion_retaliation_pending
            .iter()
            .filter(|(_, sources)| sources.iter().any(|source| active.contains(source)))
            .map(|(target, _)| target.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let behavior = if targets.is_empty() {
            self.confusion_behavior(d, "self", percentile)?
        } else {
            ConfusionBehavior::AttackAttackers
        };
        state.combat.tactics.confusion_retaliation_targets = targets;
        state.combat.tactics.confusion_retaliation_pending.clear();
        state.combat.tactics.confusion_turn_sources = active;
        state.combat.tactics.confusion_turn = Some((ledger.turn, behavior));
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Own-turn confusion behavior {behavior:?} recorded once for turn {}; if the indicated action is impossible, babble. Retaliation and nearest-target execution remain separate.",
                ledger.turn
            )],
        )
    }

    pub fn confusion_behavior(
        &self,
        d: &CharacterDraft,
        target: &str,
        percentile: u32,
    ) -> Result<ConfusionBehavior, String> {
        if !d.class_play.scene.actors.contains_key(target)
            || !crate::mantle_confusion::confused(d, target)
        {
            return Err(EngineError::rule_failure(
                "A registered currently confused actor is required",
            )
            .into());
        }
        map_confusion_percentile(percentile).map_err(String::from)
    }

    pub fn record_actor_size_category(
        &self,
        d: &CharacterDraft,
        target: &str,
        size: pcgen_core::tactics::CreatureSize,
    ) -> Result<PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target) {
            return Err(EngineError::missing_evidence(
                "Register the actor before its actual size category",
            )
            .into());
        }
        if target == "self" {
            return Err(EngineError::invalid_input(
                "Self size is derived from the current character/form; record only external actors here",
            )
            .into());
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .actor_size_categories
            .insert(target.into(), size);
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "{target}: actual current creature size {size:?} recorded independently of occupied space; update this fact after size changes"
            )],
        )
    }

    pub fn resolve_entropic_ranged_spell(
        &self,
        d: &CharacterDraft,
        casting: &str,
        requires_ranged_attack: bool,
        otherwise_hit: bool,
        percentile: u32,
    ) -> Result<PlayResult, String> {
        if !requires_ranged_attack || !otherwise_hit {
            return Err(EngineError::rule_failure(
                "This reaction requires an otherwise hitting ranged attack roll, not a range-only or area effect",
            )
            .into());
        }
        if !(1..=100).contains(&percentile) {
            return Err(
                EngineError::invalid_input("Supply a ward percentile from 1 to 100").into(),
            );
        }
        let event = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| {
                EngineError::missing_evidence("Register the incoming spell effect first")
            })?;
        if event.ended || event.requires_touch {
            return Err(EngineError::rule_failure(
                "Require an unresolved incoming ranged spell effect",
            )
            .into());
        }
        let caster = event.caster_actor.as_deref().unwrap_or("self");
        if caster == "self" || !d.class_play.scene.actors.contains_key(caster) {
            return Err(EngineError::rule_failure(
                "An incoming spell event must identify another registered caster",
            )
            .into());
        }
        let key = format!("{}:self", event.round);
        let check = format!("{casting}:{key}");
        if d.class_play
            .combat
            .tactics
            .external_ranged_spell_wards
            .get(&check)
            != Some(&true)
        {
            return Err(EngineError::rule_failure(
                "The incoming ranged delivery did not freeze an active Entropic Warding or Aura of Unluck source",
            )
            .into());
        }
        if event.resolved.contains_key(&key)
            || d.class_play
                .combat
                .tactics
                .entropic_ranged_spell_checks
                .contains_key(&check)
        {
            return Err(EngineError::rule_failure(
                "This incoming spell attack already resolved its ward check or target outcome",
            )
            .into());
        }
        let missed = percentile <= 20;
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .entropic_ranged_spell_checks
            .insert(check, missed);
        let mut facts = vec![format!(
            "Incoming ranged spell {casting}: recorded nonvisual 20% ward/unluck percentile {percentile}, missed {missed}; this is not visual concealment and True Seeing does not bypass it"
        )];
        if missed {
            state
                .scene
                .cast_effects
                .get_mut(casting)
                .ok_or_else(|| EngineError::rule_failure("Spell event unavailable"))?
                .resolved
                .insert(
                    key.clone(),
                    DefenseOutcome {
                        resisted: false,
                        saved: None,
                        damage: Some(0),
                        effect: "warded".into(),
                        facts: facts.clone(),
                    },
                );
            crate::loyal_death::close_untriggered_spell(
                &mut state,
                casting,
                &key,
                "Captured ward prevented incoming ranged spell contact",
                &mut facts,
            );
        }
        crate::feature_resolution::finish(state, missed, facts)
    }
}
