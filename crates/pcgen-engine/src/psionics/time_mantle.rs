//! CPsi p.71 Time mantle: one native direct incoming weapon damage delay.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
pub(crate) fn knight_context_matches(
    d: &CharacterDraft,
    state: &pcgen_core::class_play::ClassPlay,
    original: &pcgen_core::magic::TimeMantleAttackSource,
) -> bool {
    let now = state.scene.encounter.seconds;
    original.knight_level == d.level_in_class("Knight")
        && original.lawful_knight == crate::knight_defense::lawful(d)
        && original.fighting_challenge
            == state
                .combat
                .tactics
                .fighting
                .as_ref()
                .is_some_and(|challenge| {
                    challenge.target == original.attacker && challenge.expires > now
                })
        && original.test_of_mettle
            == state
                .combat
                .tactics
                .mettle
                .get(&original.attacker)
                .is_some_and(|until| *until > now)
        && original.mettle_reward_used == state.combat.tactics.mettle_reward
}
pub(crate) fn require_no_due_damage(
    state: &pcgen_core::class_play::ClassPlay,
) -> Result<(), String> {
    if state.psionics.time_mantle_damage.values().any(|record| {
        record.resolved.is_none()
            && record.damage.is_some()
            && record.due <= state.scene.encounter.seconds
    }) {
        return Err("Resolve due Time-mantle delayed damage before taking another action; a later defense cannot cancel the recorded impact".into());
    }
    Ok(())
}
pub(crate) fn require_clock_boundary(
    state: &pcgen_core::class_play::ClassPlay,
    next: u64,
) -> Result<(), String> {
    for record in state
        .psionics
        .time_mantle_damage
        .values()
        .filter(|record| record.resolved.is_none())
    {
        if record.damage.is_none() {
            return Err("Resolve the original Time-bound hit's final damage before advancing the encounter clock".into());
        }
        if record.due < next || record.due <= state.scene.encounter.seconds {
            return Err(format!(
                "Advance only to Time delayed damage deadline {} and settle it before continuing",
                record.due
            ));
        }
    }
    Ok(())
}
pub(crate) fn capture(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    hit: &str,
    amount: i64,
    fort: i32,
    massive: Option<u32>,
    facts: &mut Vec<String>,
) -> Result<bool, String> {
    let Some(record) = state.psionics.time_mantle_damage.get_mut(hit) else {
        return Ok(false);
    };
    if record.damage.is_some()
        || record.resolved.is_some()
        || record.activated != state.scene.encounter.seconds
    {
        return Err("Resolve the bound Time-mantle weapon damage once in its activation second before advancing time".into());
    }
    if amount >= 50 && massive.is_none_or(|die| !(1..=20).contains(&die)) {
        return Err(
            "Freeze the original massive-damage Fortitude d20 with delayed damage of 50 or more"
                .into(),
        );
    }
    record.damage = Some(amount);
    record.original_fortitude = Some(fort);
    record.massive_die = massive;
    record.massive_saved = if amount >= 50 {
        Some(crate::feature_resolution::saving_throw_succeeds(
            d,
            "self",
            massive.ok_or("Original massive-damage die missing")?,
            fort,
            15,
        ))
    } else {
        None
    };
    if amount == 0 {
        record.resolved = Some(state.scene.encounter.seconds);
    }
    facts.push(format!("Time mantle captured {amount} final weapon damage after original defenses; HP loss and damage injury events delayed until {}. Original Fortitude {fort} and massive-damage die {massive:?} frozen. No second mitigation or new immunity is applied later.",record.due));
    Ok(true)
}
impl Engine {
    pub fn reconcile_time_knight_resources(
        &self,
        d: &CharacterDraft,
        hit: &str,
        choice: pcgen_core::magic::TimeKnightContextChoice,
        source: &str,
        actual_ruling: bool,
    ) -> Result<PlayResult, String> {
        use pcgen_core::magic::{TimeKnightContextChoice, TimeKnightSettlementStatus};
        let record = d
            .class_play
            .psionics
            .time_mantle_damage
            .get(hit)
            .ok_or("Unknown original delayed hit")?;
        let settlement = record
            .knight_settlement
            .as_ref()
            .ok_or("No captured delayed Knight defeat")?;
        let original = record
            .original_attack
            .as_ref()
            .ok_or("Original attack evidence is missing; this operation cannot invent it")?;
        let current = settlement
            .context
            .as_ref()
            .ok_or("Original settlement evidence is missing")?;
        let event = format!("time:{hit}");
        if !actual_ruling
            || source.trim().is_empty()
            || source.len() > 4000
            || record.resolved.is_none()
            || settlement.status != TimeKnightSettlementStatus::ChangedContext
            || settlement.resolution.is_some()
            || settlement.seconds != d.class_play.scene.encounter.seconds
            || d.class_play.combat.knight_defeats.contains_key(&event)
            || original.attacker != current.attacker
            || original.target != current.target
            || original.attacker == "self"
        {
            return Err("Reconcile one unresolved changed-context delayed defeat in its original settlement second, with an explicit sourced impact/settlement ruling and no previous resource transaction".into());
        }
        let selected = match choice {
            TimeKnightContextChoice::Impact => original,
            TimeKnightContextChoice::Settlement => current,
        };
        let eligible = selected.knight_level > 0 && selected.lawful_knight;
        let lost = eligible && selected.fighting_challenge;
        let gained = eligible
            && selected.target == "self"
            && selected.test_of_mettle
            && !selected.mettle_reward_used;
        if gained && d.class_play.combat.tactics.mettle_reward {
            return Err("The daily Test of Mettle reward was already consumed; historical reward reordering needs separate resolution".into());
        }
        let mut state = d.class_play.clone();
        if lost {
            let used = state
                .scene
                .resources
                .daily
                .get("Knight: Knight's Challenge")
                .copied()
                .unwrap_or(0);
            state.scene.resources.daily.insert(
                "Knight: Knight's Challenge".into(),
                used.checked_add(2)
                    .ok_or("Challenge expenditure overflow")?,
            );
            if state
                .combat
                .tactics
                .fighting
                .as_ref()
                .is_some_and(|challenge| challenge.target == original.attacker)
            {
                state.combat.tactics.fighting = None;
            }
        }
        if gained {
            state.combat.tactics.mettle_reward = true;
            state.combat.tactics.extra_challenge = state
                .combat
                .tactics
                .extra_challenge
                .checked_add(1)
                .ok_or("Mettle reward overflow")?;
        }
        let seconds = state.scene.encounter.seconds;
        state.combat.knight_defeats.insert(
            event,
            pcgen_core::knight_defeat::KnightDefeat {
                original_target: Some(original.target.clone()),
                attacker: original.attacker.clone(),
                before: settlement.before,
                after: settlement.after,
                seconds,
                lost_uses: if lost { 2 } else { 0 },
                gained_use: gained,
                source: format!(
                    "Delayed Time mantle resource-only {choice:?} context ruling: {}",
                    source.trim()
                ),
            },
        );
        state
            .psionics
            .time_mantle_damage
            .get_mut(hit)
            .and_then(|record| record.knight_settlement.as_mut())
            .ok_or("Settlement record disappeared")?
            .resolution = Some(pcgen_core::magic::TimeKnightResolution {
            choice,
            seconds,
            lost_uses: if lost { 2 } else { 0 },
            gained_use: gained,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Delayed Knight resource-only reconciliation {hit}: {choice:?}, uses lost {}, reward {gained}. Original HP damage, focus, immediate action and daily Time use are not replayed. Source: {}",if lost {2} else {0},source.trim())])
    }
    pub fn delay_time_mantle_weapon_damage(
        &self,
        d: &CharacterDraft,
        hit: &str,
        source: &str,
        actual_unsuppressed_trigger: bool,
    ) -> Result<PlayResult, String> {
        if d.class_play
            .psionics
            .pain_mantle_uses
            .iter()
            .any(|record| record.resolved.is_none())
        {
            return Err("Pending Pain-mantle feedback requires explicit delayed-damage ordering before Time can bind this hit".into());
        }
        if !crate::mantle_access::acquired(d, "Time")
            || !actual_unsuppressed_trigger
            || source.trim().is_empty()
            || source.len() > 4000
            || d.class_play
                .scene
                .resources
                .daily
                .get("time_mantle_delay")
                .copied()
                .unwrap_or(0)
                > 0
            || d.class_play.psionics.time_mantle_damage.contains_key(hit)
        {
            return Err("Require an eligible unsuppressed acquired Time mantle, its unused daily delay and an actual damaging trigger with source evidence".into());
        }
        let incoming = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit)
            .ok_or("Record the actual incoming weapon hit first")?;
        if incoming.target != "self"
            || incoming.cancelled
            || incoming.resolved_damage.is_some()
            || incoming.shield_ally_absorption.is_some()
            || incoming.registered_seconds != Some(d.class_play.scene.encounter.seconds)
        {
            return Err("Time delay currently supports one current uncancelled direct weapon hit on self, before damage and without Shield Ally splitting".into());
        }
        crate::mounted_combat::require_resolved_weapon_miss_chance(incoming)?;
        if d.class_play.scene.actors.get("self").is_none_or(|actor| {
            actor.dead
                || actor.unconscious
                || actor.body != pcgen_core::class_play::TargetBody::Living
        }) || d
            .class_play
            .scene
            .health
            .get("self")
            .is_none_or(|hp| hp.temporary != 0)
        {
            return Err("The supported Time delay requires a conscious living self with initialized HP and no temporary HP at the original impact".into());
        }
        let mut state = d.class_play.clone();
        crate::psionic_focus::refresh(&mut state);
        if state.psionics.psionic_focus.is_none() {
            return Err("Acquire actual native psionic focus before expending it for Time".into());
        }
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::reactive_actions::spend_immediate(&mut state)?;
        state.psionics.psionic_focus = None;
        state
            .scene
            .resources
            .daily
            .insert("time_mantle_delay".into(), 1);
        let mut mantle_sources = Vec::new();
        if crate::ardent::mantle_granted(d, "Time") {
            if let Some(record) = crate::ardent::granted_mantle(d, "Time") {
                mantle_sources.push(pcgen_core::magic::TimeMantleSource {
                    class_id: "Ardent".into(),
                    acquisition_source: record.source.clone(),
                });
            }
        }
        if crate::divine_mind::mantle_granted(d, "Time") {
            if let Some(record) = crate::divine_mind::granted_mantle(d, "Time") {
                mantle_sources.push(pcgen_core::magic::TimeMantleSource {
                    class_id: "Divine Mind".into(),
                    acquisition_source: record.source.clone(),
                });
            }
        }
        let activated = state.scene.encounter.seconds;
        let due = activated
            .checked_add(6)
            .ok_or("Delayed damage time overflow")?;
        let deferred_survival =
            if state
                .combat
                .loyal_death_declaration
                .as_ref()
                .is_some_and(|declaration| {
                    declaration.hit == hit
                        && declaration.spell.is_none()
                        && declaration.redirect.is_none()
                })
            {
                state.combat.loyal_death_declaration.take()
            } else {
                None
            };
        let original_attack = Some(pcgen_core::magic::TimeMantleAttackSource {
            attacker: incoming.attacker.clone(),
            target: incoming.target.clone(),
            registered_seconds: incoming.registered_seconds,
            knight_level: d.level_in_class("Knight"),
            lawful_knight: crate::knight_defense::lawful(d),
            fighting_challenge: d.class_play.combat.tactics.fighting.as_ref().is_some_and(
                |challenge| challenge.target == incoming.attacker && challenge.expires > activated,
            ),
            test_of_mettle: d
                .class_play
                .combat
                .tactics
                .mettle
                .get(&incoming.attacker)
                .is_some_and(|until| *until > activated),
            mettle_reward_used: d.class_play.combat.tactics.mettle_reward,
        });
        state.psionics.time_mantle_damage.insert(
            hit.into(),
            pcgen_core::magic::TimeMantleDelayedDamage {
                deferred_survival,
                knight_settlement: None,
                original_attack,
                mantle_sources,
                hit: hit.into(),
                activated,
                due,
                source: source.trim().into(),
                damage: None,
                original_fortitude: None,
                massive_die: None,
                massive_saved: None,
                resolved: None,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Time mantle delay bound to hit {hit}; immediate action, actual focus and one daily use spent. Resolve the original hit's defenses/damage now; its captured final damage is due at {due}. Source: {source}")])
    }
    pub fn resolve_time_mantle_delayed_damage(
        &self,
        d: &CharacterDraft,
        hit: &str,
    ) -> Result<PlayResult, String> {
        let record = d
            .class_play
            .psionics
            .time_mantle_damage
            .get(hit)
            .ok_or("Unknown Time delayed hit")?;
        let damage = record
            .damage
            .ok_or("Resolve the original bound hit damage before delayed settlement")?;
        if record.resolved.is_some() || d.class_play.scene.encounter.seconds < record.due {
            return Err(
                "Resolve one unsettled delayed damage event after its original one-round deadline"
                    .into(),
            );
        }
        if d.class_play
            .scene
            .actors
            .get("self")
            .is_none_or(|actor| actor.body != pcgen_core::class_play::TargetBody::Living)
        {
            return Err("Changed body/HP regimes require a sourced delayed-damage conversion; later immunity cannot erase this recorded damage".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        if let Some(original) = record.original_attack.as_ref() {
            facts.push(format!("Delayed damage retains original attacker {}, actual target {}, registered at {:?}; original Knight level {}, lawful {}, Fighting Challenge {}, Test of Mettle {}, prior Mettle reward {}. This provenance does not itself resolve delayed Knight challenge defeat/reward ordering.",original.attacker,original.target,original.registered_seconds,original.knight_level,original.lawful_knight,original.fighting_challenge,original.test_of_mettle,original.mettle_reward_used));
        }
        // The supported original impact had no temporary HP. Newly gained
        // temporary HP are retained but cannot retroactively mitigate it.
        let temporary = state
            .scene
            .health
            .get("self")
            .ok_or("Self HP missing")?
            .temporary;
        state
            .scene
            .health
            .get_mut("self")
            .ok_or("Self HP missing")?
            .temporary = 0;
        // Mark locally before native damage reactions so the due-debt action
        // gate does not block a legitimate reaction to this very settlement.
        state
            .psionics
            .time_mantle_damage
            .get_mut(hit)
            .ok_or("Delayed record disappeared")?
            .resolved = Some(state.scene.encounter.seconds);
        let settlement_context = record.original_attack.as_ref().map(|original| {
            pcgen_core::magic::TimeMantleAttackSource {
                attacker: original.attacker.clone(),
                target: original.target.clone(),
                registered_seconds: Some(state.scene.encounter.seconds),
                knight_level: d.level_in_class("Knight"),
                lawful_knight: crate::knight_defense::lawful(d),
                fighting_challenge: state.combat.tactics.fighting.as_ref().is_some_and(
                    |challenge| {
                        challenge.target == original.attacker
                            && challenge.expires > state.scene.encounter.seconds
                    },
                ),
                test_of_mettle: state
                    .combat
                    .tactics
                    .mettle
                    .get(&original.attacker)
                    .is_some_and(|until| *until > state.scene.encounter.seconds),
                mettle_reward_used: state.combat.tactics.mettle_reward,
            }
        });
        let event_start = state.combat.native_damage_events.len();
        let defeat_before = state
            .scene
            .health
            .get("self")
            .ok_or("Self HP missing")?
            .current;
        let defeat_after = defeat_before
            .checked_sub(damage)
            .ok_or("Delayed Knight defeat HP overflow")?;
        if damage >= 50 && record.massive_saved.is_none() {
            return Err("Legacy delayed massive damage lacks its original-context save outcome; sourced reconciliation is required rather than using current defenses".into());
        }
        crate::loyal_death::trigger_time(self, d, &mut state, hit, damage, &mut facts)?;
        let mut context = d.clone();
        context.class_play = state.clone();
        crate::encounter_health::apply_damage_frozen_massive(
            self,
            &context,
            &mut state,
            crate::encounter_health::DamagePacket {
                target: "self",
                damage,
                massive: record.massive_die,
                fort: record
                    .original_fortitude
                    .ok_or("Original Fortitude missing")?,
            },
            record.massive_saved,
            &mut facts,
        )?;
        let mut knight_status = None;
        let mut knight_context = None;
        if defeat_before >= 0
            && defeat_after <= 0
            && defeat_after < defeat_before
            && d.level_in_class("Knight") > 0
        {
            if let Some(original) = record.original_attack.as_ref() {
                knight_context = settlement_context.clone();
                let unchanged = settlement_context.as_ref().is_some_and(|current| {
                    original.knight_level == current.knight_level
                        && original.lawful_knight == current.lawful_knight
                        && original.fighting_challenge == current.fighting_challenge
                        && original.test_of_mettle == current.test_of_mettle
                        && original.mettle_reward_used == current.mettle_reward_used
                });
                if unchanged {
                    knight_status =
                        Some(pcgen_core::magic::TimeKnightSettlementStatus::MatchingContext);
                    crate::tactical_features::record_native_knight_defeat(
                        d,
                        &mut state,
                        crate::tactical_features::NativeKnightDefeat {
                            attacker: &original.attacker,
                            original_target: &original.target,
                            event: &format!("time:{hit}"),
                            before: defeat_before,
                            after: defeat_after,
                        },
                        &mut facts,
                    )?;
                    facts.push("Delayed Knight defeat used matching impact and settlement eligibility; no new choice between competing source-time interpretations was needed.".into());
                } else {
                    knight_status =
                        Some(pcgen_core::magic::TimeKnightSettlementStatus::ChangedContext);
                    facts.push("Delayed Knight defeat reached zero/negative HP with changed challenge or Knight context. Impact evidence is retained; challenge loss/reward requires sourced reconciliation and was not inferred from the new context.".into());
                }
            } else {
                knight_status =
                    Some(pcgen_core::magic::TimeKnightSettlementStatus::MissingImpactEvidence);
                facts.push("Legacy delayed Knight defeat has no original attacker/challenge snapshot; no challenge expenditure or reward was fabricated.".into());
            }
        }
        if let Some(status) = knight_status {
            let seconds = state.scene.encounter.seconds;
            state
                .psionics
                .time_mantle_damage
                .get_mut(hit)
                .ok_or("Delayed record disappeared")?
                .knight_settlement = Some(pcgen_core::magic::TimeMantleKnightSettlement {
                resolution: None,
                context: knight_context,
                before: defeat_before,
                after: defeat_after,
                seconds,
                status,
            });
        }
        for event in state
            .combat
            .native_damage_events
            .iter_mut()
            .skip(event_start)
            .filter(|event| event.target == "self")
        {
            event.source_hit = Some(hit.into());
            event.source=format!("Time-mantle delayed weapon hit {hit}, original impact {}, attacker {:?}, original target {:?}",record.activated,record.original_attack.as_ref().map(|source|source.attacker.as_str()),record.original_attack.as_ref().map(|source|source.target.as_str()));
        }
        crate::psionic_focus::refresh(&mut state);
        state
            .scene
            .health
            .get_mut("self")
            .ok_or("Self HP missing")?
            .temporary = temporary;
        state
            .psionics
            .time_mantle_damage
            .get_mut(hit)
            .ok_or("Delayed record disappeared")?
            .resolved = Some(state.scene.encounter.seconds);
        facts.push(format!("Time mantle delayed hit {hit}: original final {damage} damage applied once without new DR/resistance/immunity or temporary-HP absorption. Later temporary HP {temporary} retained. Loss of mantle eligibility does not cancel an already delayed impact."));
        crate::feature_resolution::finish(state, true, facts)
    }
}
