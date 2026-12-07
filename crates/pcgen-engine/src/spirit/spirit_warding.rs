//! Complete Divine p.17 outward Warding of the Spirits, not inward binding.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::TargetPath, spirit_shaman::*};
fn capable(d: &CharacterDraft) -> EngineResult<()> {
    crate::monk_actions::require_action_available(d)?;
    crate::combat::require_attention(d)?;
    if d.level_in_class("Spirit Shaman") < 7
        || d.class_play.scene.encounter.rage.is_some()
        || d.class_play
            .scene
            .actors
            .get("self")
            .is_none_or(|actor| actor.dead || actor.unconscious)
        || crate::bard::fascinated(d, "self")
        || crate::concentration::grappled(&d.class_play)
    {
        return Err(EngineError::rule_failure(
            "Require capable Spirit Shaman 7 outside Rage/grapple for the one-minute rite",
        ));
    }
    Ok(())
}
pub(crate) fn covers(d: &CharacterDraft, target: &str) -> EngineResult<bool> {
    let state = &d.class_play;
    let now = state.scene.encounter.seconds;
    let Some(recipient) = state.scene.actors.get(target) else {
        return Ok(false);
    };
    for ward in state
        .spirit
        .spirit_wardings
        .iter()
        .filter(|ward| ward.ended.is_none() && !ward.suppressed && ward.expires > now)
    {
        let center = state.scene.actors.get(&ward.center).ok_or_else(|| {
            EngineError::missing_evidence("Warding's actual center actor is unavailable")
        })?;
        if crate::monk_actions::actor_plane(state, &ward.center)
            != crate::monk_actions::actor_plane(state, target)
            || crate::targeting::distance(center, recipient) > 10
        {
            continue;
        }
        if target == ward.center {
            return Ok(true);
        }
        let path = if ward.center == "self" {
            recipient.path
        } else {
            let path = ward.paths.get(target).ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record the actual Warding center-to-recipient line of effect; self's view is not a substitute",
                )
            })?;
            if path.center_position != [center.x, center.y]
                || path.target_position != [recipient.x, recipient.y]
                || path.center_plane != crate::monk_actions::actor_plane(state, &ward.center)
                || path.target_plane != crate::monk_actions::actor_plane(state, target)
                || path.source.trim().is_empty()
            {
                return Err(EngineError::missing_evidence("Warding line-of-effect evidence is stale after movement; record the current center-to-recipient path"));
            }
            path.path
        };
        if matches!(path, TargetPath::Clear | TargetPath::Obscured) {
            return Ok(true);
        }
    }
    Ok(false)
}
pub use crate::spirit_shaman::ExternalSpiritDispel;

impl Engine {
    pub fn dispel_spirit_warding(
        &self,
        d: &CharacterDraft,
        index: usize,
        path: TargetPath,
        req: ExternalSpiritDispel<'_>,
    ) -> EngineResult<PlayResult> {
        let ExternalSpiritDispel {
            event,
            attacker,
            caster_level,
            die,
            greater,
            source,
            ..
        } = req;
        let ward = d
            .class_play
            .spirit
            .spirit_wardings
            .get(index)
            .filter(|ward| {
                ward.ended.is_none() && ward.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or_else(|| {
                EngineError::rule_failure("Choose an actual ongoing unexpired Warding")
            })?;
        if ward.suppressed {
            return Err(EngineError::rule_failure("Resolve the suppressing source's dispel interaction first; this native path targets an active outward ward"));
        }
        let total = self.external_spirit_dispel_check_target(d, &ward.center, path, req)?;
        let dc = 11 + i64::from(ward.caster_level);
        let dispelled = total >= dc;
        let now = d.class_play.scene.encounter.seconds;
        let mut state = d.class_play.clone();
        if dispelled {
            state
                .spirit
                .spirit_wardings
                .get_mut(index)
                .ok_or_else(|| EngineError::rule_failure("Ward disappeared"))?
                .ended = Some((now, format!("Targeted dispel {event}: {}", source.trim())));
        }
        state.spirit.spirit_warding_dispels.insert(
            event.trim().into(),
            SpiritWardingDispel {
                ward_index: index,
                ward: ward.clone(),
                attacker: attacker.into(),
                seconds: now,
                caster_level,
                greater,
                path,
                die,
                total,
                dc,
                dispelled,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,dispelled,vec![format!("Targeted {} dispel vs outward Warding {index} around {}: {total} vs DC {dc}; dispelled {dispelled}. Actual source-to-center medium range/path and plane checked. Natural 1/20 have no automatic result. Success ends this circle and its current protection; failure leaves center, expiry, daily use and other circles unchanged. No defender action or external casting resources replayed.",if greater {"Greater"} else {"ordinary"},ward.center)])
    }
    pub fn record_spirit_circle_ac_baseline(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if target == "self" {
            return self.record_spirit_ward_ac_baseline(d, included, source);
        }
        if included > 1000 || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply the actual included deflection bonus and its current source evidence",
            ));
        }
        let normal = d
            .class_play
            .combat
            .tactics
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register actual recipient normal AC"))?
            .armor_class;
        let touch = d
            .class_play
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register actual recipient touch AC"))?
            .touch_ac;
        let mut state = d.class_play.clone();
        state.spirit.spirit_circle_ac_baselines.insert(
            target.into(),
            SpiritWardAcBaseline {
                included,
                totals: [normal, touch],
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec!["Recipient deflection baseline bound to actual normal/touch AC. Recording components grants no protection; refresh after AC or source components change.".into()])
    }
    pub(crate) fn spirit_circle_recipient_ac_delta(
        &self,
        d: &CharacterDraft,
        target: &str,
        source_spirit: Option<bool>,
    ) -> EngineResult<i32> {
        // Self's derived snapshot uses the existing attacker-specific query.
        if target == "self"
            || source_spirit == Some(false)
            || !d.class_play.spirit.spirit_wardings.iter().any(|ward| {
                ward.ended.is_none()
                    && !ward.suppressed
                    && ward.expires > d.class_play.scene.encounter.seconds
            })
        {
            return Ok(0);
        }
        if !covers(d, target)? {
            return Ok(0);
        }
        if !source_spirit.ok_or_else(|| {
            EngineError::missing_evidence(
                "Original attack/effect spirit-source classification is unknown; do not borrow the current holder's type",
            )
        })? {
            return Ok(0);
        }
        let baseline = d
            .class_play
            .spirit
            .spirit_circle_ac_baselines
            .get(target)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record the actual Warding recipient's included deflection component",
                )
            })?;
        let normal = d
            .class_play
            .combat
            .tactics
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Recipient normal AC unavailable"))?
            .armor_class;
        let touch = d
            .class_play
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Recipient touch AC unavailable"))?
            .touch_ac;
        if baseline.source.trim().is_empty() || baseline.totals != [normal, touch] {
            return Err(EngineError::missing_evidence("Warding recipient deflection baseline is stale after normal/touch AC changed; record current typed components"));
        }
        Ok(2u32.saturating_sub(baseline.included) as i32)
    }
    pub fn begin_spirit_warding(
        &self,
        d: &CharacterDraft,
        center: &str,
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
            || !d.class_play.scene.actors.contains_key(center)
            || d.class_play
                .spirit
                .spirit_warding_rites
                .iter()
                .any(|record| record.rite.ended.is_none() && !record.rite.completed)
            || d.class_play
                .spirit
                .spirit_blessing_rites
                .iter()
                .any(|rite| rite.ended.is_none() && !rite.completed)
        {
            let msg = "Choose an actual center and unsuppressed sourced rite with no other ongoing blessing/warding rite";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("spirit_shaman_warding")
            .copied()
            .unwrap_or(0);
        if spent >= 1 {
            return Err(EngineError::rule_failure(
                "Warding of the Spirits daily use is already spent",
            ));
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
                        event: &format!("spirit-warding-defensive:{}", d.class_play.revision),
                        source,
                        combat_casting: true,
                    },
                    &mut facts,
                )
                .map(|total| total >= 18)
            })
            .transpose()?
            .unwrap_or(true);
        let cl = u32::try_from(crate::spirit_shaman::spirit_sla_caster_level(d)?)
            .map_err(|_| EngineError::rule_failure("Invalid Warding caster level"))?;
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        state
            .scene
            .resources
            .daily
            .insert("spirit_shaman_warding".into(), spent + 1);
        if passed {
            let now = state.scene.encounter.seconds;
            state.spirit.spirit_warding_rites.push(SpiritWardingRite {
                center: center.into(),
                rite: SpiritBlessingRite {
                    started: now,
                    ready_at: now
                        .checked_add(60)
                        .ok_or_else(|| EngineError::overflow("Warding rite time overflow"))?,
                    caster_level: cl,
                    source: source.trim().into(),
                    ended: None,
                    completed: false,
                    injuries: Vec::new(),
                },
            });
        }
        facts.push(format!("Warding rite initial activation success {passed}; full-round action and one daily use spent. Complete one actual uninterrupted minute; center contact is checked at completion. No protection yet."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn complete_spirit_warding(
        &self,
        d: &CharacterDraft,
        source: &str,
        uninterrupted: bool,
    ) -> EngineResult<PlayResult> {
        let staged = crate::spirit_shaman::ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        capable(d)?;
        let record = d
            .class_play
            .spirit
            .spirit_warding_rites
            .last()
            .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
            .ok_or_else(|| EngineError::rule_failure("Begin an actual Warding rite first"))?;
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if !uninterrupted
            || source_invalid
            || d.class_play.scene.encounter.seconds < record.rite.ready_at
            || record
                .rite
                .injuries
                .iter()
                .any(|injury| injury.passed != Some(true))
        {
            let msg = "Complete one actual uninterrupted minute and all injury checks with source evidence";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register caster"))?;
        let center = d
            .class_play
            .scene
            .actors
            .get(&record.center)
            .ok_or_else(|| EngineError::missing_evidence("Register actual center"))?;
        if center.dead
            || center.body == pcgen_core::class_play::TargetBody::Object
            || record.center != "self" && !center.willing()
            || crate::targeting::distance(origin, center) > origin.touch_reach_feet
            || !matches!(center.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err(EngineError::rule_failure("At completion touch an actual surviving willing creature center; unwilling contact/harmless-save workflows are not yet supported"));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &record.center)?;
        let now = d.class_play.scene.encounter.seconds;
        let expires = u64::from(record.rite.caster_level)
            .checked_mul(600)
            .and_then(|duration| now.checked_add(duration))
            .ok_or_else(|| EngineError::overflow("Warding duration overflow"))?;
        let mut state = d.class_play.clone();
        state
            .spirit
            .spirit_warding_rites
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Rite disappeared"))?
            .rite
            .completed = true;
        state.spirit.spirit_wardings.push(SpiritWarding {
            center: record.center.clone(),
            created: now,
            caster_level: record.rite.caster_level,
            expires,
            source: format!("{}; completion: {}", record.rite.source, source.trim()),
            ended: None,
            suppressed: false,
            paths: Default::default(),
        });
        let play = crate::feature_resolution::finish(state,true,vec![format!("Outward Warding completed around {}; ten-foot emanation until {expires}, ten minutes per captured SLA caster level. All creatures in the actual area are considered, with no ally-only filter. Native sourced resistance saves and self AC use nonstacking spirit protection. Mental control, summoned entry/contact and inward binding remain unfinished.",record.center)])?;
        crate::spirit_shaman::ledger::finalize_spirit_play(self, d, staged, play)
    }
    pub fn resolve_spirit_warding_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> EngineResult<PlayResult> {
        let record = d
            .class_play
            .spirit
            .spirit_warding_rites
            .last()
            .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
            .ok_or_else(|| EngineError::rule_failure("No ongoing Warding rite"))?;
        let injury = record
            .rite
            .injuries
            .get(index)
            .filter(|injury| injury.passed.is_none())
            .ok_or_else(|| EngineError::invalid_input("Choose unresolved actual rite injury"))?;
        if injury.seconds != d.class_play.scene.encounter.seconds {
            return Err(EngineError::rule_failure("Resolve the injury at its actual time; historical modifiers require ordered replay"));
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
                event: &format!("warding-rite-injury:{}:{index}", d.class_play.revision),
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
        .checked_add(13)
        .ok_or_else(|| EngineError::overflow("Warding injury DC overflow"))?;
        let passed = total >= dc;
        let rite = &mut state
            .spirit
            .spirit_warding_rites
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
                "Failed Warding rite Concentration".into(),
            ));
        }
        facts.push(format!("Warding injury Concentration {total} vs DC {dc}, maintained {passed}; spell level three, no Combat Casting injury bonus, damage not replayed."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn record_spirit_warding_path(
        &self,
        d: &CharacterDraft,
        index: usize,
        target: &str,
        path: TargetPath,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply actual center-to-recipient path evidence",
            ));
        }
        let ward = d
            .class_play
            .spirit
            .spirit_wardings
            .get(index)
            .filter(|ward| {
                ward.ended.is_none() && ward.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or_else(|| EngineError::rule_failure("Choose an ongoing actual Warding"))?;
        let center = d
            .class_play
            .scene
            .actors
            .get(&ward.center)
            .ok_or_else(|| EngineError::missing_evidence("Register center"))?;
        let target_actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register recipient"))?;
        let mut state = d.class_play.clone();
        state
            .spirit
            .spirit_wardings
            .get_mut(index)
            .ok_or_else(|| EngineError::rule_failure("Ward disappeared"))?
            .paths
            .insert(
                target.into(),
                SpiritWardingPath {
                    center_plane: crate::monk_actions::actor_plane(&d.class_play, &ward.center),
                    target_plane: crate::monk_actions::actor_plane(&d.class_play, target),
                    center_position: [center.x, center.y],
                    target_position: [target_actor.x, target_actor.y],
                    path,
                    source: source.trim().into(),
                },
            );
        crate::feature_resolution::finish(state,true,vec!["Actual center-to-recipient Warding path recorded; movement invalidates it. This grants no spell, action or alignment.".into()])
    }
    pub fn record_spirit_circle_save_baseline(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: [u32; 3],
        source: &str,
    ) -> EngineResult<PlayResult> {
        if target == "self" {
            return self.record_spirit_ward_save_baseline(d, included, source);
        }
        if included.iter().any(|value| *value > 1000)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Supply actual included resistance components and source",
            ));
        }
        let saves = d
            .class_play
            .scene
            .defenses
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register actual recipient saves"))?;
        let mut state = d.class_play.clone();
        state.spirit.spirit_circle_save_baselines.insert(
            target.into(),
            SpiritWardSaveBaseline {
                included,
                totals: [saves.fortitude, saves.reflex, saves.will],
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec!["Recipient resistance components bound to current registered saves; registration itself grants no bonus.".into()])
    }
    pub fn manage_spirit_warding(
        &self,
        d: &CharacterDraft,
        index: usize,
        operation: &str,
        source: &str,
        actual_event: bool,
    ) -> EngineResult<PlayResult> {
        let staged = crate::spirit_shaman::ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let clock_key = pcgen_core::encounter_ledger::ClockInstanceKey::new(
            self_actor,
            crate::spirit_shaman::ledger::spirit_warding_clock_id(index),
        );
        if let Some(clock) = staged.sustained_clocks.get(&clock_key) {
            if !clock.active
                || clock
                    .expires_round
                    .is_some_and(|exp| exp <= staged.clock.round)
            {
                return Err(EngineError::rule_failure(
                    "Warding of the Spirits circle is already ended or expired in EncounterLedger",
                ));
            }
            if let Some(ward) = d.class_play.spirit.spirit_wardings.get(index) {
                let center = pcgen_core::mechanisms::ActorId::new(ward.center.as_str());
                if matches!(operation, "suppress" | "restore")
                    && crate::spirit_shaman::ledger::is_spirit_warding_suppressed(
                        &staged, &center, index,
                    ) == (operation == "suppress")
                {
                    return Err(EngineError::rule_failure(
                        "This Warding suppression state already applies in EncounterLedger",
                    ));
                }
            }
        }
        if !actual_event
            || source.trim().is_empty()
            || source.len() > 1000
            || !["dismiss", "dispel", "suppress", "restore"].contains(&operation)
        {
            let msg = "Confirm an actually resolved Warding dismissal/dispel/suppression event with source evidence";
            return Err(if !actual_event {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let ward = d
            .class_play
            .spirit
            .spirit_wardings
            .get(index)
            .filter(|ward| {
                ward.ended.is_none() && ward.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or_else(|| EngineError::rule_failure("Choose an ongoing unexpired Warding"))?;
        if matches!(operation, "suppress" | "restore")
            && ward.suppressed == (operation == "suppress")
        {
            return Err(EngineError::rule_failure(
                "This suppression state already applies",
            ));
        }
        let mut state = d.class_play.clone();
        if operation == "dismiss" {
            crate::monk_actions::require_action_available(d)?;
            crate::combat::require_attention(d)?;
            let caster =
                d.class_play.scene.actors.get("self").ok_or_else(|| {
                    EngineError::missing_evidence("Register the dismissing caster")
                })?;
            let center =
                d.class_play.scene.actors.get(&ward.center).ok_or_else(|| {
                    EngineError::missing_evidence("Register actual circle center")
                })?;
            if caster.dead
                || caster.unconscious
                || crate::bard::fascinated(d, "self")
                || crate::targeting::distance(caster, center) > caster.touch_reach_feet
                || ward.center != "self"
                    && !matches!(center.path, TargetPath::Clear | TargetPath::Obscured)
            {
                return Err(EngineError::rule_failure("Dismiss this touch-range circle only as a capable caster in actual touch range/line of effect of its center"));
            }
            crate::monk_actions::require_same_plane(&d.class_play, "self", &ward.center)?;
            crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        }
        let now = state.scene.encounter.seconds;
        let ward = state
            .spirit
            .spirit_wardings
            .get_mut(index)
            .ok_or_else(|| EngineError::rule_failure("Ward disappeared"))?;
        if matches!(operation, "dismiss" | "dispel") {
            ward.ended = Some((now, format!("{operation}: {}", source.trim())));
        } else {
            ward.suppressed = operation == "suppress";
            ward.source
                .push_str(&format!("; second {now}, {operation}: {}", source.trim()));
        }
        let play = crate::feature_resolution::finish(state,true,vec!["Warding status updated from actual source evidence. Dismissal spends a standard action; resolved external dispel/suppression spends no defender action. Restoration cannot extend the original expiry or refund its daily use.".into()])?;
        crate::spirit_shaman::ledger::finalize_spirit_play(self, d, staged, play)
    }
    pub fn interrupt_spirit_warding(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply actual rite interruption evidence",
            ));
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let record = state
            .spirit
            .spirit_warding_rites
            .last_mut()
            .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
            .ok_or_else(|| EngineError::rule_failure("No ongoing Warding rite"))?;
        record.rite.ended = Some((now, source.trim().into()));
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Actual Warding rite interrupted; no protection and no daily-use refund.".into()],
        )
    }
}
