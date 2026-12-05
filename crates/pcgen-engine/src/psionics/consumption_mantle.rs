//! CPsi p.67: actual wound-triggered immediate temporary HP.
use crate::divine_mind::aura_engine::{
    reject_missing, reject_rule, ActionCost, AuraContext, LegacyExt, MantleAuraEngine, MantleGate,
    OptionExt, TimedSuppressionStep,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    consumption_mantle::*,
};

const POOL: &str = "mantle:consumption:self";

fn remove_pool(state: &mut ClassPlay) -> i64 {
    let remaining = state
        .combat
        .combat_state
        .temporary
        .get_mut("self")
        .and_then(|entries| entries.remove(POOL))
        .map_or(0, |pool| pool.remaining);
    if let Some(hp) = state.scene.health.get_mut("self") {
        hp.temporary = (hp.temporary - remaining).max(0);
    }
    remaining
}

pub(crate) fn refresh_checked(state: &mut ClassPlay, facts: &mut Vec<String>) -> EngineResult<()> {
    let suppressed = crate::dragon_adaptation::magic_suppressed(state, "self");
    let now = state.scene.encounter.seconds;
    for index in 0..state.psionics.consumption_wound_uses.len() {
        let record = state.psionics.consumption_wound_uses[index].clone();
        if record.ended.is_some() {
            continue;
        }
        match AuraContext::evaluate_timed_suppression(
            record.expires,
            now,
            suppressed,
            record.suppressed_hp.is_some(),
        ) {
            TimedSuppressionStep::Expired => {
                remove_pool(state);
                let stored = &mut state.psionics.consumption_wound_uses[index];
                stored.ended = Some((now, "Original duration expired".into()));
                stored.suppressed_hp = None;
            }
            TimedSuppressionStep::Suppress => {
                let remaining = remove_pool(state);
                state.psionics.consumption_wound_uses[index].suppressed_hp = Some(remaining);
                facts.push(format!("Consumption mantle temporary HP suppressed; {remaining} remaining HP withheld without pausing original expiry."));
            }
            TimedSuppressionStep::Restore => {
                if let Some(remaining) = record.suppressed_hp {
                    crate::combat::apply_temporary(
                        state,
                        "self",
                        POOL,
                        remaining,
                        record.expires,
                        facts,
                    )
                    .engine()?;
                    state.psionics.consumption_wound_uses[index].suppressed_hp = None;
                    facts.push(format!("Consumption mantle restored only {remaining} unspent temporary HP through original expiry {}.", record.expires));
                }
            }
            TimedSuppressionStep::NoChange => {}
        }
    }
    Ok(())
}
pub(crate) fn refresh(state: &mut ClassPlay, facts: &mut Vec<String>) -> Result<(), String> {
    refresh_checked(state, facts).map_err(Into::into)
}

impl Engine {
    pub fn consume_nearby_wound_checked(
        &self,
        d: &CharacterDraft,
        damage_event: usize,
        source: &str,
        actual_immediate_trigger: bool,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        let ctx = MantleAuraEngine::aura_context(d);
        let req_msg = "Require acquired Consumption, actual focus and a new actual immediate wound trigger with source evidence";
        MantleGate::require_source(source, actual_immediate_trigger, 4000, req_msg)?;
        gate.require_acquired("Consumption", req_msg)?;
        gate.require_focused(req_msg)?;
        gate.require_not_magic_suppressed(req_msg)?;
        reject_rule(
            d.class_play
                .psionics
                .consumption_wound_uses
                .iter()
                .any(|record| record.damage_event == damage_event),
            req_msg,
        )?;
        gate.require_supernatural_self()?;
        reject_rule(
            d.class_play.combat.native_damage_events.len().checked_sub(1) != Some(damage_event),
            "This supported reaction binds the latest actual wound before another damage event; earlier windows require ordered replay",
        )?;
        let event = d
            .class_play
            .combat
            .native_damage_events
            .get(damage_event)
            .or_missing("Unknown actual wound event")?;
        let wound = event
            .wound
            .as_ref()
            .filter(|w| w.hit_point_loss > 0 && w.target_body == TargetBody::Living)
            .or_rule("This path needs a recorded living creature's actual HP wound, excluding nonlethal damage and fully absorbed temporary-HP damage")?;
        let observer = ctx.actor("self", "Register self")?;
        let target = ctx.actor(&event.target, "Original wounded creature is unavailable")?;
        reject_rule(
            event.seconds != d.class_play.scene.encounter.seconds
                || wound.distance_to_self > 10
                || wound.self_plane != wound.target_plane
                || [observer.x, observer.y] != wound.self_position
                || [target.x, target.y] != wound.target_position
                || crate::monk_actions::actor_plane(&d.class_play, "self") != wound.self_plane
                || crate::monk_actions::actor_plane(&d.class_play, &event.target) != wound.target_plane,
            "The immediate wound must be within ten feet on the same plane with its original positions and current event time; later movement cannot qualify an older wound",
        )?;
        reject_missing(
            !d.class_play.scene.health.contains_key("self"),
            "Initialize actual self HP before gaining temporary HP",
        )?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        refresh_checked(&mut state, &mut facts)?;
        MantleGate::spend_focus_and_action(&mut state, ActionCost::Immediate)?;
        let expires = AuraContext::checked_expiry(
            state.scene.encounter.seconds,
            60,
            "Consumption expiry overflow",
        )?;
        let sources = gate
            .granted_sources("Consumption")
            .into_iter()
            .map(|src| ConsumptionMantleSource {
                class_id: src.class_id.into(),
                acquisition_source: src.acquisition_source,
            })
            .collect();
        remove_pool(&mut state);
        for record in state
            .psionics
            .consumption_wound_uses
            .iter_mut()
            .filter(|record| record.ended.is_none())
        {
            record.ended = Some((
                state.scene.encounter.seconds,
                "Replaced by a later paid Consumption use".into(),
            ));
            record.suppressed_hp = None;
        }
        crate::combat::apply_temporary(&mut state, "self", POOL, 5, expires, &mut facts)
            .engine()?;
        state
            .psionics
            .consumption_wound_uses
            .push(ConsumptionWoundUse {
                damage_event,
                wounded: event.target.clone(),
                wound: wound.clone(),
                started: state.scene.encounter.seconds,
                expires,
                source: source.into(),
                sources,
                ended: None,
                suppressed_hp: None,
            });
        facts.push(format!("Consumption mantle reacted once to damage:{damage_event}: immediate action and actual focus spent, five temporary HP through {expires}. Original wound was not replayed or healed; no PP theft occurred."));
        MantleAuraEngine::finish(state, true, facts)
    }
    pub fn consume_nearby_wound(
        &self,
        d: &CharacterDraft,
        damage_event: usize,
        source: &str,
        actual_immediate_trigger: bool,
    ) -> Result<PlayResult, String> {
        self.consume_nearby_wound_checked(d, damage_event, source, actual_immediate_trigger)
            .map_err(Into::into)
    }
}
