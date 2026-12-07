//! CD p.18: actual XP-paid rite and immediate pre-death Heal discharge.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, TargetBody},
    spirit_shaman::*,
};
fn capable(d: &CharacterDraft) -> EngineResult<()> {
    crate::monk_actions::require_action_available(d)?;
    crate::combat::require_attention(d)?;
    if d.level_in_class("Spirit Shaman") < 19
        || d.class_play.scene.encounter.rage.is_some()
        || crate::concentration::grappled(&d.class_play)
        || d.class_play.scene.actors.get("self").is_none_or(|actor| {
            actor.dead
                || actor.unconscious
                || actor.body != TargetBody::Living
                || actor.creature_type.eq_ignore_ascii_case("undead")
        })
        || ["paralyzed", "fascinated", "panicked", "cowering"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
    {
        return Err(EngineError::rule_failure("Require capable Spirit Shaman 19 and a living body for the supported eight-hour rite; exceptional bodies need their own Heal rules"));
    }
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        if crate::necromancy::score(&d.class_play, "self", key)? <= 0 {
            return Err(EngineError::missing_evidence(
                "Register positive actual ability scores before beginning/completing this rite",
            ));
        }
    }
    if d.class_play
        .scene
        .health
        .get("self")
        .is_none_or(|hp| hp.current <= 0)
    {
        return Err(EngineError::missing_evidence(
            "Register positive actual self HP before performing this supported long rite",
        ));
    }
    Ok(())
}
pub(crate) fn try_trigger(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    target: &str,
    source: &str,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    if target != "self"
        || state
            .spirit
            .favored_spirit_protections
            .last()
            .is_none_or(|protection| {
                protection.ended.is_some() || protection.suppressed || protection.trigger.is_some()
            })
    {
        return Ok(false);
    }
    let hp = state
        .scene
        .health
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Favored protection requires actual self HP"))?
        .current;
    let mut zero = Vec::new();
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        if crate::necromancy::score(state, target, key)? == 0 {
            zero.push(key.to_string());
        }
    }
    if hp > 0 && zero.is_empty() {
        return Ok(false);
    }
    let level = d.level_in_class("Spirit Shaman");
    if level == 0 {
        return Err(EngineError::rule_failure("Favored protection's current explicit Spirit Shaman Heal caster level is unavailable after class loss"));
    }
    let now = state.scene.encounter.seconds;
    // Consume before healing so no dependent restoration can trigger twice.
    state
        .spirit
        .favored_spirit_protections
        .last_mut()
        .ok_or_else(|| EngineError::rule_failure("Protection disappeared"))?
        .trigger = Some(FavoredSpiritTrigger {
        seconds: now,
        caster_level: level,
        hp_before: hp,
        hp_after: hp,
        zero_scores: zero.clone(),
        source: source.into(),
    });
    crate::heal::apply(state, &d.encounter_ledger, target, level, facts)?;
    let after = state
        .scene
        .health
        .get(target)
        .ok_or_else(|| EngineError::rule_failure("Healed HP disappeared"))?
        .current;
    state
        .spirit
        .favored_spirit_protections
        .last_mut()
        .and_then(|protection| protection.trigger.as_mut())
        .ok_or_else(|| EngineError::rule_failure("Trigger disappeared"))?
        .hp_after = after;
    facts.push(format!("Favored of the Spirits discharged immediately before native death/zero-score consequences: HP {hp} -> {after}, zero scores {zero:?}, Heal CL {level}. No action, spell slot, new XP payment or resurrection; a new protection requires another eight-hour XP-paid rite."));
    Ok(true)
}
impl Engine {
    pub fn begin_favored_spirits(
        &self,
        d: &CharacterDraft,
        source: &str,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        crate::rogue_strike::require_synaptic_access(d, "self")?;
        capable(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if suppressed
            || source_invalid
            || d.class_play
                .spirit
                .favored_spirit_rites
                .iter()
                .any(|record| record.rite.ended.is_none() && !record.rite.completed)
            || d.class_play
                .spirit
                .favored_spirit_protections
                .last()
                .is_some_and(|protection| {
                    protection.ended.is_none() && protection.trigger.is_none()
                })
        {
            let msg = "Require sourced unsuppressed activation with no ongoing Favored rite or undischarged protection";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::missing_evidence(
                "Resolve actual initial activation threats or supply defensive Concentration",
            ));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let passed = defensive_die
            .map(|die| {
                self.actual_concentration_total(
                    d,
                    &mut state,
                    &mut ledger,
                    crate::concentration::ConcentrationRoll {
                        die,
                        event: &format!("favored-spirit-defensive:{}", d.class_play.revision),
                        source,
                        combat_casting: true,
                    },
                    &mut facts,
                )
                .map(|total| total >= 21)
            })
            .transpose()?
            .unwrap_or(true);
        let now = state.scene.encounter.seconds;
        let event = format!(
            "favored-rite:{}:{}",
            state.revision,
            state.spirit.favored_spirit_rites.len()
        );
        crate::native_experience::spend(
            d,
            &mut state,
            1000,
            &event,
            "Favored of the Spirits explicit rite cost",
        )?;
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        state.spirit.favored_spirit_rites.push(FavoredSpiritRite {
            xp_event: event,
            rite: SpiritBlessingRite {
                started: now,
                ready_at: now
                    .checked_add(28800)
                    .ok_or_else(|| EngineError::overflow("Favored rite time overflow"))?,
                caster_level: d.level_in_class("Spirit Shaman"),
                source: source.trim().into(),
                ended: if passed {
                    None
                } else {
                    Some((now, "Initial defensive Concentration failed".into()))
                },
                completed: false,
                injuries: Vec::new(),
            },
        });
        facts.push(format!("Favored rite begun {passed}: 1,000 actual XP and initial full-round action spent, no level-floor violation. Eight uninterrupted hours and resolved injuries are required; no protective trigger exists before completion. Executed failure or later interruption does not refund the XP component."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn complete_favored_spirits(
        &self,
        d: &CharacterDraft,
        source: &str,
        uninterrupted: bool,
    ) -> EngineResult<PlayResult> {
        let staged = crate::spirit_shaman::ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let pool_exhausted = staged
            .pools
            .get(&pcgen_core::encounter_ledger::PoolKey::new(
                self_actor.clone(),
                pcgen_core::mechanisms::PoolId::new(
                    crate::spirit_shaman::ledger::FAVORED_SPIRITS_POOL_ID,
                ),
            ))
            .is_some_and(|pool| pool.remaining() == 0);
        if crate::spirit_shaman::ledger::is_favored_spirits_active(&staged, &self_actor)
            || pool_exhausted
        {
            return Err(EngineError::rule_failure(
                "An undischarged Favored of the Spirits protection is already active in EncounterLedger",
            ));
        }
        capable(d)?;
        let record = d
            .class_play
            .spirit
            .favored_spirit_rites
            .last()
            .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
            .ok_or_else(|| {
                EngineError::rule_failure("Begin an actual XP-paid Favored rite first")
            })?;
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if !uninterrupted
            || source_invalid
            || d.class_play.scene.encounter.seconds < record.rite.ready_at
            || record
                .rite
                .injuries
                .iter()
                .any(|injury| injury.passed != Some(true))
            || record.rite.caster_level != d.level_in_class("Spirit Shaman")
        {
            let msg = "Complete eight actual uninterrupted hours with unchanged class level and resolved injuries/source evidence";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        if !d
            .class_play
            .scene
            .experience
            .as_ref()
            .is_some_and(|ledger| {
                ledger
                    .entries
                    .iter()
                    .any(|entry| entry.event == record.xp_event && entry.change == -1000)
            })
        {
            return Err(EngineError::missing_evidence("This rite's actual 1,000-XP payment event is missing; completion cannot invent a paid component"));
        }
        let mut state = d.class_play.clone();
        let index = state.spirit.favored_spirit_rites.len() - 1;
        state.spirit.favored_spirit_rites[index].rite.completed = true;
        state
            .spirit
            .favored_spirit_protections
            .push(FavoredSpiritProtection {
                rite_index: index,
                created: state.scene.encounter.seconds,
                source: format!("{}; completion: {}", record.rite.source, source.trim()),
                ended: None,
                suppressed: false,
                trigger: None,
            });
        let play = crate::feature_resolution::finish(state,true,vec!["Favored of the Spirits self protection established until dismissed/discharged. Native HP damage and ability damage/drain now trigger immediate Heal before their death consequences; the explicit Heal CL is current Spirit Shaman class level, not default SLA HD. No second XP cost, slot or daily use.".into()])?;
        crate::spirit_shaman::ledger::finalize_spirit_play(self, d, staged, play)
    }
    pub fn resolve_favored_spirits_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> EngineResult<PlayResult> {
        let record = d
            .class_play
            .spirit
            .favored_spirit_rites
            .last()
            .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
            .ok_or_else(|| EngineError::rule_failure("No ongoing Favored rite"))?;
        let injury = record
            .rite
            .injuries
            .get(index)
            .filter(|injury| injury.passed.is_none())
            .ok_or_else(|| EngineError::invalid_input("Choose an unresolved actual rite injury"))?;
        if injury.seconds != d.class_play.scene.encounter.seconds {
            return Err(EngineError::rule_failure("Resolve the injury at its actual time; historical Concentration requires ordered replay"));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            &mut ledger,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("favored-rite-injury:{}:{index}", d.class_play.revision),
                source: &record.rite.source,
                combat_casting: false,
            },
            &mut facts,
        )?;
        let dc = (if injury.continuous {
            injury.damage / 2
        } else {
            injury.damage
        })
        .checked_add(16)
        .ok_or_else(|| EngineError::overflow("Favored injury DC overflow"))?;
        let passed = total >= dc;
        let rite = &mut state
            .spirit
            .favored_spirit_rites
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Rite disappeared"))?
            .rite;
        let injury = rite
            .injuries
            .get_mut(index)
            .ok_or_else(|| EngineError::rule_failure("Injury disappeared"))?;
        injury.die = Some(die);
        injury.total = Some(total);
        injury.passed = Some(passed);
        if !passed {
            rite.ended = Some((
                state.scene.encounter.seconds,
                "Failed Favored rite Concentration".into(),
            ));
        }
        facts.push(format!("Favored rite Concentration {total} vs DC {dc}, maintained {passed}; no Combat Casting injury bonus, XP refund or replayed damage."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn manage_favored_spirits(
        &self,
        d: &CharacterDraft,
        operation: &str,
        source: &str,
        actual_event: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_event
            || source.trim().is_empty()
            || source.len() > 1000
            || !["interrupt", "dismiss", "dispel", "suppress", "restore"].contains(&operation)
        {
            let msg = "Confirm an actual Favored rite/protection event with source evidence";
            return Err(if !actual_event {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        if operation == "interrupt" {
            let rite = &mut state
                .spirit
                .favored_spirit_rites
                .last_mut()
                .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
                .ok_or_else(|| EngineError::rule_failure("No ongoing Favored rite"))?
                .rite;
            rite.ended = Some((now, source.trim().into()));
        } else {
            let protection = state
                .spirit
                .favored_spirit_protections
                .last()
                .filter(|protection| protection.ended.is_none() && protection.trigger.is_none())
                .ok_or_else(|| EngineError::rule_failure("No undischarged Favored protection"))?;
            if matches!(operation, "suppress" | "restore")
                && protection.suppressed == (operation == "suppress")
            {
                return Err(EngineError::rule_failure(
                    "This suppression state already applies",
                ));
            }
            if operation == "dismiss" {
                crate::monk_actions::require_action_available(d)?;
                crate::combat::require_attention(d)?;
                let actor = state
                    .scene
                    .actors
                    .get("self")
                    .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
                if actor.dead || actor.unconscious {
                    return Err(EngineError::rule_failure(
                        "A dead/unconscious caster cannot dismiss protection",
                    ));
                }
                crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
            }
            let protection = state
                .spirit
                .favored_spirit_protections
                .last_mut()
                .ok_or_else(|| EngineError::rule_failure("Protection disappeared"))?;
            if matches!(operation, "dismiss" | "dispel") {
                protection.ended = Some((now, format!("{operation}: {}", source.trim())));
            } else {
                protection.suppressed = operation == "suppress";
                protection
                    .source
                    .push_str(&format!("; second {now}, {operation}: {}", source.trim()));
            }
        }
        crate::feature_resolution::finish(state,true,vec!["Actual Favored source event recorded. Interrupted/dismissed/dispelled/discharged protection is not recreated and XP is not refunded. Suppression restoration does not replay an old injury or resurrect an already dead actor.".into()])
    }
}
