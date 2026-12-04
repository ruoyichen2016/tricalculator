//! Externally triggered NPC Frightful Presence; native recipient defenses.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{BodyImmunity, EncounterCondition},
    fear::*,
};
fn severity(name: &str) -> u32 {
    match name {
        "shaken" => 1,
        "frightened" => 2,
        "panicked" => 3,
        _ => 0,
    }
}
pub(crate) fn save_source_key(target: &str, source: &str) -> String {
    format!("{}:{target}{source}", target.len())
}
fn active_sources(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
) -> std::collections::BTreeMap<String, u32> {
    let mut sources = std::collections::BTreeMap::<String, u32>::new();
    for effect in state.scene.encounter.conditions.iter().filter(|effect| {
        effect.target == target && severity(&effect.name) > 0 && effect.remaining_seconds != Some(0)
    }) {
        let entry = sources
            .entry(format!("condition:{}", effect.source))
            .or_default();
        *entry = (*entry).max(severity(&effect.name));
    }
    for effect in state.combat.combat_state.effects.values().filter(|effect| {
        effect.target == target
            && effect.expires > state.scene.encounter.seconds
            && crate::animal_companion::shared_delivery_active(state, &effect.casting)
    }) {
        let rank = match effect.condition {
            pcgen_core::combat::SpellCondition::Shaken => 1,
            pcgen_core::combat::SpellCondition::Panicked => 3,
            _ => 0,
        };
        if rank == 0 {
            continue;
        }
        let source = state
            .scene
            .cast_effects
            .get(&effect.casting)
            .map(|cast| {
                format!(
                    "spell:{}:{}",
                    cast.caster_actor.as_deref().unwrap_or("self"),
                    cast.spell.to_ascii_lowercase()
                )
            })
            .unwrap_or_else(|| format!("spell:{}", effect.casting));
        let entry = sources.entry(source).or_default();
        *entry = (*entry).max(rank);
    }
    sources
}
pub(crate) fn effective_severity(state: &pcgen_core::class_play::ClassPlay, target: &str) -> u32 {
    let sources = active_sources(state, target);
    let base = sources.values().copied().max().unwrap_or(0);
    state
        .scene
        .fear_escalations
        .get(target)
        .filter(|record| {
            record
                .sources
                .iter()
                .any(|source| sources.contains_key(source))
        })
        .map_or(base, |record| base.max(record.severity))
}
pub(crate) fn refresh_escalations(state: &mut pcgen_core::class_play::ClassPlay) {
    let ended = state
        .scene
        .fear_escalations
        .iter()
        .filter(|(target, record)| {
            let active = active_sources(state, target);
            !record
                .sources
                .iter()
                .any(|source| active.contains_key(source))
        })
        .map(|(target, _)| target.clone())
        .collect::<Vec<_>>();
    for target in ended {
        state.scene.fear_escalations.remove(&target);
    }
}
fn record_new_fear_source(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    key: String,
    new_rank: u32,
) {
    let sources = active_sources(state, target);
    let current = effective_severity(state, target);
    let distinct = sources.keys().any(|old| old != &key) && !sources.contains_key(&key);
    let rank = if distinct {
        (current + new_rank).min(3)
    } else {
        current.max(new_rank)
    };
    let mut participants = state
        .scene
        .fear_escalations
        .get(target)
        .filter(|record| record.sources.iter().any(|old| sources.contains_key(old)))
        .map(|record| record.sources.clone())
        .unwrap_or_default();
    participants.extend(sources.into_keys());
    participants.insert(key);
    if participants.len() > 1 {
        state.scene.fear_escalations.insert(
            target.into(),
            FearEscalation {
                severity: rank,
                sources: participants,
            },
        );
    }
}
pub(crate) fn prepare_spell_fear(
    state: &mut pcgen_core::class_play::ClassPlay,
    cast: &pcgen_core::class_play::CastEffect,
    target: &str,
    name: &str,
) {
    let key = format!(
        "spell:{}:{}",
        cast.caster_actor.as_deref().unwrap_or("self"),
        cast.spell.to_ascii_lowercase()
    );
    record_new_fear_source(state, target, key, severity(name));
}
pub(crate) fn apply_cumulative_fear(
    state: &mut pcgen_core::class_play::ClassPlay,
    source: &str,
    target: &str,
    name: &str,
    seconds: u32,
) {
    record_new_fear_source(state, target, format!("condition:{source}"), severity(name));
    apply_same_source_fear(state, source, target, name, seconds);
}
pub(crate) fn apply_same_source_fear(
    state: &mut pcgen_core::class_play::ClassPlay,
    source: &str,
    target: &str,
    name: &str,
    seconds: u32,
) {
    let mut strongest = name.to_owned();
    let mut remaining = Some(seconds);
    for effect in state.scene.encounter.conditions.iter().filter(|effect| {
        effect.target == target
            && effect.source == source
            && severity(&effect.name) > 0
            && effect.remaining_seconds != Some(0)
    }) {
        if severity(&effect.name) > severity(&strongest) {
            strongest = effect.name.clone();
        }
        remaining = match (remaining, effect.remaining_seconds) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        };
    }
    state.scene.encounter.conditions.retain(|effect| {
        !(effect.target == target && effect.source == source && severity(&effect.name) > 0)
    });
    state.scene.encounter.conditions.push(EncounterCondition {
        source: source.into(),
        target: target.into(),
        name: strongest,
        remaining_seconds: remaining,
        aura_radius_feet: None,
    });
}
impl Engine {
    pub fn resolve_external_frightful_presence(
        &self,
        d: &CharacterDraft,
        r: &FrightfulPresenceRequest,
    ) -> Result<PlayResult, String> {
        if r.event.trim().is_empty()
            || r.event.len() > 200
            || r.source.trim().is_empty()
            || r.source.len() > 1000
            || !r.trigger_and_eligibility_confirmed
            || r.radius_feet == 0
            || r.radius_feet > 10000
            || !(-100..=1000).contains(&r.dc)
            || r.duration_rounds == 0
            || r.duration_rounds > 1000
            || !["shaken", "frightened", "panicked"].contains(&r.failed_condition.as_str())
        {
            return Err("Identify an actual Frightful Presence trigger and source, eligible recipient, bounded radius/DC/duration and its source-specific failed-save condition".into());
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get(&r.origin)
            .ok_or("Register the actual Frightful Presence source")?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.target)
            .ok_or("Register the recipient")?;
        if r.origin == r.target
            || origin.dead
            || target.dead
            || crate::targeting::distance(origin, target) > r.radius_feet
        {
            return Err(
                "Require separate living source/recipient within the actual ability radius".into(),
            );
        }
        crate::monk_actions::require_same_plane(&d.class_play, &r.origin, &r.target)?;
        if d.class_play
            .scene
            .frightful_presence_events
            .get(&r.event)
            .is_some_and(|event| event.origin != r.origin || event.recipients.contains(&r.target))
        {
            return Err(
                "An event identity cannot change its source or resolve the same recipient twice"
                    .into(),
            );
        }
        let dragon_resolve = r.target == "self"
            && d.level_in_class("Dragon Shaman") >= 4
            && crate::dragon_aura::compatible_totem(self.pack(), d)
            && origin.creature_type.eq_ignore_ascii_case("dragon");
        let previous_save = d
            .class_play
            .scene
            .frightful_presence_save_immunity
            .get(&r.origin)
            .and_then(|targets| targets.get(&r.target))
            .is_some_and(|until| *until > d.class_play.scene.encounter.seconds);
        let dragon_recipient = origin.creature_type.eq_ignore_ascii_case("dragon")
            && target.creature_type.eq_ignore_ascii_case("dragon");
        let immune = dragon_resolve
            || dragon_recipient
            || previous_save
            || crate::combat::immune(&d.class_play, &r.target, BodyImmunity::MindAffecting)
            || crate::paladin::fear_immune(d, &r.target)
            || d.class_play
                .scene
                .encounter
                .combat
                .get(&r.target)
                .is_some_and(|facts| facts.fear_immune || facts.intelligence == 0);
        let mut facts=vec![format!("Frightful Presence event {} from {} ({}) to {}; source {}. NPC trigger/action, awareness, HD eligibility, radius/DC/duration and special exceptions were adjudicated externally; this is not a fear spell or a new self action.",r.event,r.origin,origin.creature_type,r.target,r.source)];
        let saved = if immune {
            facts.push(format!("Recipient immune: Draconic Resolve {dragon_resolve}, dragon recipient of another dragon's presence {dragon_recipient}, prior source-specific successful-save protection {previous_save}; no Will roll required. No blanket dragon-fear spell immunity is granted."));
            None
        } else {
            Some(self.effective_fear_save(
                d,
                &r.target,
                pcgen_core::magic::SaveKind::Will,
                r.dc,
                r.save_die,
                &mut facts,
            )?)
        };
        let mut state = d.class_play.clone();
        state
            .scene
            .frightful_presence_events
            .entry(r.event.clone())
            .or_insert_with(|| FrightfulPresenceEvent {
                origin: r.origin.clone(),
                recipients: Default::default(),
            })
            .recipients
            .insert(r.target.clone());
        if saved == Some(true) {
            let until = state
                .scene
                .encounter
                .seconds
                .checked_add(86400)
                .ok_or("Fear immunity time overflow")?;
            state
                .scene
                .frightful_presence_save_immunity
                .entry(r.origin.clone())
                .or_default()
                .insert(r.target.clone(), until);
            facts.push(format!("Successful Will save: immune to this source's Frightful Presence until second {until}; other sources remain independent."));
        } else if saved == Some(false) {
            apply_cumulative_fear(
                &mut state,
                &format!("Frightful Presence ({})", r.origin),
                &r.target,
                &r.failed_condition,
                r.duration_rounds
                    .checked_mul(6)
                    .ok_or("Fear duration overflow")?,
            );
            let condition_source = format!("Frightful Presence ({})", r.origin);
            let key = save_source_key(&r.target, &condition_source);
            let previous = state
                .scene
                .fear_save_sources
                .get(&key)
                .filter(|record| record.expires > state.scene.encounter.seconds);
            let ambiguous = previous.is_some_and(|record| record.ambiguous || record.dc != r.dc);
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(u64::from(r.duration_rounds) * 6)
                .ok_or("Fear source expiry overflow")?
                .max(previous.map_or(0, |record| record.expires));
            state.scene.fear_save_sources.insert(
                key,
                FearSaveSource {
                    target: r.target.clone(),
                    condition_source,
                    event: r.event.clone(),
                    dc: r.dc,
                    expires,
                    ambiguous,
                },
            );
            facts.push(format!("Effective cumulative fear severity {} (1 shaken, 2 frightened, 3 panicked). Same-source repetition does not escalate; the worst combined stage persists while any participating effect remains.",effective_severity(&state,&r.target)));
            facts.push(format!("{} for {} rounds; leaving the initial radius does not invent an early duration end.",r.failed_condition,r.duration_rounds));
        }
        crate::feature_resolution::finish(state, immune || saved == Some(true), facts)
    }
}
