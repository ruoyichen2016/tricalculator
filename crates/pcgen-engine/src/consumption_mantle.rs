//! CPsi p.67: actual wound-triggered immediate temporary HP.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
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
pub(crate) fn refresh(state: &mut ClassPlay, facts: &mut Vec<String>) -> Result<(), String> {
    let suppressed = crate::dragon_adaptation::magic_suppressed(state, "self");
    let now = state.scene.encounter.seconds;
    for index in 0..state.psionics.consumption_wound_uses.len() {
        let record = state.psionics.consumption_wound_uses[index].clone();
        if record.ended.is_some() {
            continue;
        }
        if record.expires <= now {
            remove_pool(state);
            let stored = &mut state.psionics.consumption_wound_uses[index];
            stored.ended = Some((now, "Original duration expired".into()));
            stored.suppressed_hp = None;
        } else if suppressed && record.suppressed_hp.is_none() {
            let remaining = remove_pool(state);
            state.psionics.consumption_wound_uses[index].suppressed_hp = Some(remaining);
            facts.push(format!("Consumption mantle temporary HP suppressed; {remaining} remaining HP withheld without pausing original expiry."));
        } else if !suppressed {
            if let Some(remaining) = record.suppressed_hp {
                crate::combat::apply_temporary(
                    state,
                    "self",
                    POOL,
                    remaining,
                    record.expires,
                    facts,
                )?;
                state.psionics.consumption_wound_uses[index].suppressed_hp = None;
                facts.push(format!("Consumption mantle restored only {remaining} unspent temporary HP through original expiry {}.",record.expires));
            }
        }
    }
    Ok(())
}
impl Engine {
    pub fn consume_nearby_wound(
        &self,
        d: &CharacterDraft,
        damage_event: usize,
        source: &str,
        actual_immediate_trigger: bool,
    ) -> Result<PlayResult, String> {
        if !actual_immediate_trigger
            || source.trim().is_empty()
            || source.len() > 4000
            || !crate::mantle_access::acquired(d, "Consumption")
            || !crate::psionic_focus::focused(&d.class_play)
            || crate::dragon_adaptation::magic_suppressed(&d.class_play, "self")
            || d.class_play
                .psionics
                .consumption_wound_uses
                .iter()
                .any(|record| record.damage_event == damage_event)
        {
            return Err("Require acquired Consumption, actual focus and a new actual immediate wound trigger with source evidence".into());
        }
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.class_play
            .combat
            .native_damage_events
            .len()
            .checked_sub(1)
            != Some(damage_event)
        {
            return Err("This supported reaction binds the latest actual wound before another damage event; earlier windows require ordered replay".into());
        }
        let event = d
            .class_play
            .combat
            .native_damage_events
            .get(damage_event)
            .ok_or("Unknown actual wound event")?;
        let wound=event.wound.as_ref().filter(|wound|wound.hit_point_loss>0 && wound.target_body==TargetBody::Living).ok_or("This path needs a recorded living creature's actual HP wound, excluding nonlethal damage and fully absorbed temporary-HP damage")?;
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&event.target)
            .ok_or("Original wounded creature is unavailable")?;
        if event.seconds != d.class_play.scene.encounter.seconds
            || wound.distance_to_self > 10
            || wound.self_plane != wound.target_plane
            || [observer.x, observer.y] != wound.self_position
            || [target.x, target.y] != wound.target_position
            || crate::monk_actions::actor_plane(&d.class_play, "self") != wound.self_plane
            || crate::monk_actions::actor_plane(&d.class_play, &event.target) != wound.target_plane
        {
            return Err("The immediate wound must be within ten feet on the same plane with its original positions and current event time; later movement cannot qualify an older wound".into());
        }
        if !d.class_play.scene.health.contains_key("self") {
            return Err("Initialize actual self HP before gaining temporary HP".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        refresh(&mut state, &mut facts)?;
        crate::reactive_actions::spend_immediate(&mut state)?;
        state.psionics.psionic_focus = None;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(60)
            .ok_or("Consumption expiry overflow")?;
        let mut sources = Vec::new();
        if crate::ardent::mantle_granted(d, "Consumption") {
            if let Some(record) = crate::ardent::granted_mantle(d, "Consumption") {
                sources.push(ConsumptionMantleSource {
                    class_id: "Ardent".into(),
                    acquisition_source: record.source.clone(),
                });
            }
        }
        if crate::divine_mind::mantle_granted(d, "Consumption") {
            if let Some(record) = crate::divine_mind::granted_mantle(d, "Consumption") {
                sources.push(ConsumptionMantleSource {
                    class_id: "Divine Mind".into(),
                    acquisition_source: record.source.clone(),
                });
            }
        }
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
        crate::combat::apply_temporary(&mut state, "self", POOL, 5, expires, &mut facts)?;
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
        crate::feature_resolution::finish(state, true, facts)
    }
}
