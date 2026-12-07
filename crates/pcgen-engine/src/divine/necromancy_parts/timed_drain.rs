use super::helpers::finish;
use super::negative_levels;
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::*;
use std::collections::BTreeMap;

impl Engine {
    pub fn rebuild_drained_actor(
        &self,
        d: &CharacterDraft,
        target: &str,
        scores: BTreeMap<String, i32>,
        combat: CombatFacts,
        defense: SpellDefenses,
    ) -> EngineResult<PlayResult> {
        if target == "self" {
            return Err(EngineError::rule_failure(
                "Self level loss is derived directly from advancement",
            ));
        }
        let mut s = d.class_play.clone();
        let old = s
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Record HD"))?;
        if old.hit_dice != combat.hit_dice {
            return Err(EngineError::rule_failure(
                "Rebuilt HD must match the post-loss Hit Dice",
            ));
        }
        if ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .iter()
            .any(|k| scores.get(*k).is_none_or(|n| !(1..=100).contains(n)))
        {
            return Err(EngineError::invalid_input(
                "All six post-loss baseline abilities are required",
            ));
        }
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Missing affliction facts"))?;
        if !a.needs_level_rebuild {
            return Err(EngineError::rule_failure(
                "Actor does not require a level rebuild",
            ));
        }
        a.scores = scores;
        a.needs_level_rebuild = false;
        s.scene.encounter.combat.insert(target.into(), combat);
        s.scene.defenses.insert(target.into(), defense);
        finish(
            s,
            vec![format!(
                "{target}: post-loss ability scores, BAB, saves and combat facts rebuilt; actor available"
            )],
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TimedNegativeLevels<'a> {
    pub(crate) source: &'a str,
    pub(crate) target: &'a str,
    pub(crate) count: u32,
    pub(crate) seconds: u64,
}

fn drain_external_caster_slot(
    state: &mut ClassPlay,
    target: &str,
    source: &str,
    prepared_choices: &mut std::vec::IntoIter<String>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let Some(ledger) = state.combat.tactics.spelltheft_casters.get_mut(target) else {
        return Ok(());
    };
    use pcgen_core::spelltheft::SpellResources;
    let lost = match &mut ledger.resources {
        SpellResources::Prepared { spells } => {
            if let Some(level) = spells.values().map(|spell| spell.level).max() {
                let choices = spells
                    .iter()
                    .filter(|(_, spell)| spell.level == level)
                    .map(|(key, _)| key.clone())
                    .collect::<Vec<_>>();
                let selected = prepared_choices
                    .next()
                    .or_else(|| {
                        if choices.len() == 1 {
                            choices.first().cloned()
                        } else {
                            None
                        }
                    })
                    .ok_or_else(|| {
                        EngineError::missing_evidence(
                            "The drained caster must choose a highest-level prepared copy to lose",
                        )
                    })?;
                if !choices.contains(&selected) {
                    return Err(EngineError::invalid_input(
                        "Drain choice must identify a currently available highest-level prepared copy",
                    ));
                }
                spells.remove(&selected);
                Some((level, Some(selected)))
            } else {
                None
            }
        }
        SpellResources::Spontaneous { slots, .. } => {
            if let Some(level) = slots
                .iter()
                .filter(|(_, remaining)| **remaining > 0)
                .map(|(level, _)| *level)
                .max()
            {
                *slots.get_mut(&level).ok_or_else(|| {
                    EngineError::rule_failure("Highest spontaneous slot unavailable")
                })? -= 1;
                Some((level, None))
            } else {
                None
            }
        }
    };
    if let Some((level, prepared_copy)) = lost {
        facts.push(format!(
            "{target}: energy drain consumes highest available level {level} spell resource, prepared copy {prepared_copy:?}"
        ));
        state.divine.necromancy.spell_loss_events.push(
            pcgen_core::necromancy::EnergyDrainSpellLoss {
                source: source.into(),
                target: target.into(),
                level,
                prepared_copy,
                seconds: state.scene.encounter.seconds,
            },
        );
    }
    Ok(())
}

fn drain_self_spell_slot(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    source: &str,
    prepared_choices: &mut std::vec::IntoIter<String>,
) -> EngineResult<Option<String>> {
    let mut current = d.clone();
    current.class_play = state.clone();
    let snapshot = engine.evaluate(&current);
    let mut candidates = Vec::<(u32, String, Option<String>)>::new();
    for (slot, capacity) in &snapshot.spell_slots {
        let Some((track, level)) = slot.rsplit_once('|') else {
            continue;
        };
        let Ok(level) = level.parse::<u32>() else {
            continue;
        };
        let spent = state
            .scene
            .resources
            .slots_spent
            .get(&track.to_ascii_lowercase())
            .and_then(|slots| slots.get(&level))
            .copied()
            .unwrap_or(0);
        if *capacity <= spent {
            continue;
        }
        let prepared = engine
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case(track))
            .is_some_and(|class| class.casting_type == pcgen_core::CastingType::Prepared);
        if prepared {
            for (key, copies) in &snapshot.prepared_spells {
                let Some((class, name)) = key.split_once('|') else {
                    continue;
                };
                let used = ledger.prepared_spell_spent(&key.to_ascii_lowercase());
                if !class.eq_ignore_ascii_case(track) || *copies <= used {
                    continue;
                }
                let spell_level = engine
                    .pack()
                    .spells
                    .values()
                    .find(|spell| spell.name.eq_ignore_ascii_case(name))
                    .and_then(|spell| {
                        spell
                            .class_levels
                            .iter()
                            .find(|(class, _)| class.eq_ignore_ascii_case(track))
                            .map(|(_, level)| *level)
                    });
                if spell_level == Some(level) {
                    candidates.push((level, slot.clone(), Some(key.to_ascii_lowercase())));
                }
            }
        } else {
            candidates.push((level, slot.clone(), None));
        }
    }
    let Some(highest) = candidates.iter().map(|candidate| candidate.0).max() else {
        return Ok(None);
    };
    candidates.retain(|candidate| candidate.0 == highest);
    let selected = prepared_choices.next();
    let choice = if let Some(selected) = selected {
        candidates
            .iter()
            .find(|(_, slot, prepared)| {
                prepared
                    .as_deref()
                    .unwrap_or(slot)
                    .eq_ignore_ascii_case(&selected)
            })
            .cloned()
            .ok_or_else(|| {
                EngineError::invalid_input(
                    "Self drain choice must select a highest-available prepared spell or spontaneous class slot",
                )
            })?
    } else if candidates.len() == 1 {
        candidates.remove(0)
    } else {
        return Err(EngineError::missing_evidence(
            "Choose self's highest-available spell resource before resolving energy drain",
        ));
    };
    let (level, slot, prepared) = choice;
    let (track, _) = slot
        .rsplit_once('|')
        .ok_or_else(|| EngineError::rule_data("Invalid lost spell slot identity"))?;
    *state
        .scene
        .resources
        .slots_spent
        .entry(track.to_ascii_lowercase())
        .or_default()
        .entry(level)
        .or_default() += 1;
    if let Some(key) = &prepared {
        ledger.add_prepared_spell_spent(key, 1);
    }
    state
        .divine
        .necromancy
        .spell_loss_events
        .push(pcgen_core::necromancy::EnergyDrainSpellLoss {
            source: source.into(),
            target: "self".into(),
            level,
            prepared_copy: prepared,
            seconds: state.scene.encounter.seconds,
        });
    Ok(Some(slot))
}

pub(crate) fn apply_timed_negative_levels(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    req: TimedNegativeLevels<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let TimedNegativeLevels {
        source,
        target,
        count,
        seconds,
    } = req;
    if count == 0 || count > 20 || seconds == 0 {
        return Err(EngineError::invalid_input(
            "Require bounded positive temporary negative levels and duration",
        ));
    }
    let hd = state
        .scene
        .encounter
        .combat
        .get(target)
        .ok_or_else(|| {
            EngineError::missing_evidence("Record target Hit Dice before temporary energy drain")
        })?
        .hit_dice;
    let expires = state
        .scene
        .encounter
        .seconds
        .checked_add(seconds)
        .ok_or_else(|| EngineError::overflow("Temporary negative-level duration overflow"))?;
    if !state.scene.health.contains_key(target) {
        return Err(EngineError::missing_evidence(
            "Initialize target HP before temporary energy drain",
        ));
    }
    let mut prepared_choices = state
        .combat
        .tactics
        .drain_prepared_choices
        .remove(target)
        .unwrap_or_default()
        .into_iter();
    for _ in 0..count {
        crate::psionic_drain::apply_one(engine, d, state, target, source, expires, facts)?;
        if target != "self" {
            drain_external_caster_slot(state, target, source, &mut prepared_choices, facts)?;
        }
        let lost_slot = if target == "self" {
            drain_self_spell_slot(engine, d, state, ledger, source, &mut prepared_choices)?
        } else {
            None
        };
        state.divine.necromancy.timed_negative_levels.push(
            pcgen_core::necromancy::TimedNegativeLevel {
                slot_loss_after_refresh: false,
                source: source.into(),
                target: target.into(),
                expires,
                lost_slot,
            },
        );
    }
    if prepared_choices.next().is_some() {
        return Err(EngineError::invalid_input(
            "Unused prepared-copy drain choices: submit only this drain event's required losses",
        ));
    }
    if let Some(choices) = state.psionics.psionic_drain_choices.remove(target) {
        if !choices.resources.is_empty() {
            return Err(EngineError::invalid_input(
                "Unused psionic loss choices remain; submit only this drain event's required losses",
            ));
        }
    }
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Target HP unavailable"))?;
    hp.current = hp
        .current
        .checked_sub(5 * i64::from(count))
        .ok_or_else(|| EngineError::overflow("Energy-drain current HP overflow"))?;
    hp.maximum = hp
        .maximum
        .checked_sub(5 * i64::from(count))
        .ok_or_else(|| EngineError::overflow("Energy-drain maximum HP overflow"))?;
    let current_hp = hp.current;
    {
        let scene = &mut *state.scene;
        let actor = scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Register drain target"))?;
        if actor.living() && current_hp < 0 {
            if !actor.unconscious {
                state
                    .divine
                    .necromancy
                    .timed_level_unconscious
                    .insert(target.into());
            }
            actor.unconscious = true;
            scene
                .health
                .get_mut(target)
                .ok_or_else(|| EngineError::missing_evidence("Target HP unavailable"))?
                .stable = false;
            if current_hp <= -10 {
                actor.dead = true;
            }
        } else if !actor.living() && current_hp <= 0 {
            actor.dead = true;
            actor.unconscious = true;
        }
    }
    if negative_levels(state, target) >= hd as i32 {
        let actor = state
            .scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Register drain target"))?;
        actor.dead = true;
        actor.unconscious = true;
    }
    facts.push(format!(
        "{target}: {count} temporary negative levels until second {expires}; -5 current/maximum HP per level, native roll/effective-level penalties, no permanence save"
    ));
    crate::paladin::capture_mount_death(d, state, target, "Native timed energy-drain death", facts);
    Ok(())
}
pub(crate) fn recover_timed_level_unconscious(state: &mut ClassPlay, target: &str) {
    crate::dragon_aura::refresh(state);
    if !state
        .divine
        .necromancy
        .timed_level_unconscious
        .contains(target)
    {
        return;
    }
    if ["unconscious", "sleeping", "asleep"]
        .iter()
        .any(|name| crate::combat::condition(state, target, name))
    {
        return;
    }
    if state
        .scene
        .health
        .get(target)
        .is_some_and(|hp| hp.current >= 0)
    {
        if let Some(actor) = state
            .scene
            .actors
            .get_mut(target)
            .filter(|actor| !actor.dead)
        {
            actor.unconscious = false;
            if let Some(hp) = state.scene.health.get_mut(target) {
                hp.stable = true;
            }
            state
                .divine
                .necromancy
                .timed_level_unconscious
                .remove(target);
        }
    }
}
pub(crate) fn expire_timed_negative_levels(state: &mut ClassPlay, facts: &mut Vec<String>) {
    let mut restored = BTreeMap::<String, i64>::new();
    state
        .divine
        .necromancy
        .timed_negative_levels
        .retain(|level| {
            if level.expires <= state.scene.encounter.seconds {
                *restored.entry(level.target.clone()).or_default() += 5;
                false
            } else {
                true
            }
        });
    for (target, amount) in restored {
        if let Some(hp) = state.scene.health.get_mut(&target) {
            hp.current += amount;
            hp.maximum += amount;
        }
        recover_timed_level_unconscious(state, &target);
        facts.push(format!("{target}: temporary negative levels expired, restoring {amount} current/maximum HP and their slot-capacity penalties; this does not resurrect a dead actor"));
    }
}

/// Shared Restoration component: neither experience levels nor spent spells.
pub(crate) fn restore_negative_levels(
    state: &mut ClassPlay,
    target: &str,
    facts: &mut Vec<String>,
) -> EngineResult<usize> {
    crate::dragon_aura::refresh(state);
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register restoration target"))?;
    if actor.dead {
        return Err(EngineError::rule_failure(
            "Restoration cannot resurrect a dead target",
        ));
    }
    let pending = state
        .divine
        .necromancy
        .negative_levels
        .iter()
        .filter(|level| level.target == target)
        .count();
    let timed = state
        .divine
        .necromancy
        .timed_negative_levels
        .iter()
        .filter(|level| level.target == target)
        .count();
    let count = pending
        .checked_add(timed)
        .ok_or_else(|| EngineError::overflow("Negative-level count overflow"))?;
    if count == 0 {
        return Ok(0);
    }
    let restored = i64::try_from(count)
        .map_err(|_| EngineError::overflow("Negative-level count overflow"))?
        .checked_mul(5)
        .ok_or_else(|| EngineError::overflow("Restoration HP overflow"))?;
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Initialize restoration target HP"))?;
    hp.maximum = hp
        .maximum
        .checked_add(restored)
        .ok_or_else(|| EngineError::overflow("Restoration HP overflow"))?;
    hp.current = hp
        .current
        .checked_add(restored)
        .ok_or_else(|| EngineError::overflow("Restoration HP overflow"))?;
    state
        .divine
        .necromancy
        .negative_levels
        .retain(|level| level.target != target);
    state
        .divine
        .necromancy
        .timed_negative_levels
        .retain(|level| level.target != target);
    for loss in &mut state.psionics.psionic_level_losses {
        if loss.target == target && loss.ended.is_none() {
            loss.ended = Some("Negative levels removed by Restoration".into());
        }
    }
    recover_timed_level_unconscious(state, target);
    facts.push(format!(
        "{target}: Restoration removed {pending} pending-save and {timed} timed negative levels; restored {restored} current/maximum HP. Their roll/capacity penalties end; already expended spells and experience-level losses are not refunded."
    ));
    Ok(count)
}
impl Engine {
    /// Record an externally completed Restoration's negative-level component.
    /// Legacy operation name is retained for existing forms and callers.
    pub fn record_timed_level_restoration(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        completed_restoration: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !completed_restoration || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify a completed Restoration or Greater Restoration and its source event",
            ));
        }
        let mut state = d.class_play.clone();
        let mut facts = vec![format!(
            "Completed restoration source: {source}. Costs, delivery and other spell components were resolved externally; this entry records only negative-level recovery."
        )];
        if restore_negative_levels(&mut state, target, &mut facts)? == 0 {
            return Err(EngineError::rule_failure(
                "No negative levels on this target",
            ));
        }
        crate::feature_resolution::finish(state, true, facts)
    }
}

impl Engine {
    pub fn queue_drain_prepared_choices(
        &self,
        d: &CharacterDraft,
        target: &str,
        choices: Vec<String>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if target == "self" {
            if choices.len() > 20
                || choices
                    .iter()
                    .any(|choice| choice.trim().is_empty() || choice.len() > 500)
            {
                return Err(EngineError::invalid_input(
                    "Supply bounded ordered self spell-resource identities",
                ));
            }
            let mut state = d.class_play.clone();
            state
                .combat
                .tactics
                .drain_prepared_choices
                .insert(target.into(), choices);
            return crate::feature_resolution::finish(
                state,
                true,
                vec!["Self energy-drain choices queued: prepared class|spell or spontaneous class|level; highest availability is checked on resolution. Repeated identities may represent separate available copies.".into()],
            );
        }
        let ledger = d
            .class_play
            .combat
            .tactics
            .spelltheft_casters
            .get(target)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Register the victim's external spell resources first",
                )
            })?;
        let pcgen_core::spelltheft::SpellResources::Prepared { spells } = &ledger.resources else {
            return Err(EngineError::rule_failure(
                "Spontaneous drain loses highest available slots without prepared-copy choices",
            ));
        };
        if choices.len() > 20
            || choices.iter().any(|key| !spells.contains_key(key))
            || choices
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != choices.len()
        {
            return Err(EngineError::invalid_input(
                "Supply up to twenty distinct currently prepared copy identities",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .drain_prepared_choices
            .insert(target.into(), choices);
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Victim's prepared-copy loss choices recorded in order for its next timed energy-drain event; highest available level is checked when each loss resolves".into()],
        )
    }
}
