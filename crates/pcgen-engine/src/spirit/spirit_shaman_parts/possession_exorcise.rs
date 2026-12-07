use super::helpers::ExorciseSpiritRequest;
use super::ledger;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};

impl Engine {
    pub fn record_spirit_possession(
        &self,
        d: &CharacterDraft,
        host: &str,
        possessor: &str,
        source: &str,
        actual_possession: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.record_spirit_possession_at(
            d,
            host,
            possessor,
            d.class_play.scene.encounter.seconds,
            source,
            actual_possession,
        )
    }
    /// Record actual onset separately from entry time; an older possession is
    /// not expelled by a later blessing. Existing onset records are immutable.
    pub fn record_spirit_possession_at(
        &self,
        d: &CharacterDraft,
        host: &str,
        possessor: &str,
        began: u64,
        source: &str,
        actual_possession: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let staged = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        if ledger::is_exorcism_ban_active(&staged, host, possessor) {
            return Err(EngineError::rule_failure(
                "This possessor is barred from this same host by an active 24-hour Exorcism lockout in EncounterLedger",
            ));
        }
        if began > d.class_play.scene.encounter.seconds {
            return Err(EngineError::invalid_input(
                "Possession onset cannot be in the future",
            ));
        }
        if !actual_possession
            || host == possessor
            || source.trim().is_empty()
            || source.len() > 1000
        {
            let msg = "Supply distinct actual host/possessor actors and bounded evidence of an existing possession; this does not grant possession";
            return Err(if !actual_possession {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        for target in [host, possessor] {
            let actor =
                d.class_play.scene.actors.get(target).ok_or_else(|| {
                    EngineError::missing_evidence("Register both possession actors")
                })?;
            if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
                return Err(EngineError::rule_failure("Possession requires surviving creature actors, not an ordinary object or dead body"));
            }
        }
        if d.class_play
            .spirit
            .ended_spirit_possessions
            .iter()
            .any(|record| record.host == host && began <= record.ended)
        {
            return Err(EngineError::rule_failure("New possession onset overlaps an already ended possession on this host. Historical backfill or same-second ordering requires an ordered event record; do not reopen an ended event"));
        }
        if d.class_play.spirit.spirit_exorcisms.values().any(|event| {
            event.expelled
                && event.host == host
                && event.possessor == possessor
                && event.seconds <= began
                && began < event.seconds.saturating_add(86400)
        }) {
            return Err(EngineError::rule_failure("This actual possession onset falls within the native successful Exorcism's same-host/same-possessor 24-hour ban; waiting until registration cannot bypass it"));
        }
        if d.encounter_ledger
            .spirit_possession_ban_until(host, possessor)
            .is_some_and(|until| until > d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure("This possessor is barred from this same host by a successful Spirit Shaman exorcism"));
        }
        if let Some(existing) = d.class_play.spirit.spirit_possessions.get(host) {
            if existing.possessor != possessor {
                return Err(EngineError::rule_failure("Resolve the host's existing distinct possessor before replacing the possession record"));
            }
            if existing.recorded_at != began {
                return Err(EngineError::rule_failure("An existing possession onset cannot be rewritten; resolve its actual end before recording a distinct event"));
            }
            let play = crate::feature_resolution::finish(d.class_play.clone(),true,vec!["Existing authoritative possession and original source/onset retained. A later blessing/circle does not expel an already present life force, and duplicate registration cannot rewrite its evidence.".into()])?;
            return ledger::finalize_spirit_play(self, d, staged, play);
        }
        self.check_possession_ward_and_blessing_blocks(d, host, possessor, began)?;
        let mut state = d.class_play.clone();
        state.spirit.spirit_possessions.insert(
            host.into(),
            pcgen_core::spirit_shaman::SpiritPossession {
                possessor: possessor.into(),
                source: source.trim().into(),
                recorded_at: began,
            },
        );
        let play = crate::feature_resolution::finish(state,true,vec!["Actual possession recorded. No alignment, mind-control condition, source spell, HP or creature location is invented.".into()])?;
        ledger::finalize_spirit_play(self, d, staged, play)
    }
    fn check_possession_ward_and_blessing_blocks(
        &self,
        d: &CharacterDraft,
        host: &str,
        possessor: &str,
        began: u64,
    ) -> EngineResult<()> {
        if !self.spirit_shaman_target_eligibility(d, possessor, None)? {
            return Ok(());
        }
        let now = d.class_play.scene.encounter.seconds;
        if began == now {
            if crate::spirit_warding::covers(d, host)? {
                return Err(EngineError::rule_failure("Warding of the Spirits currently covers this host and prevents a new spirit possession; the protection applies regardless of the possessor's spell resistance. An earlier possession is not expelled"));
            }
        } else if d.class_play.spirit.spirit_wardings.iter().any(|ward| {
            ward.created <= began
                && began < ward.expires
                && ward.ended.as_ref().is_none_or(|(ended, _)| began <= *ended)
        }) {
            return Err(EngineError::missing_evidence("Historical possession overlaps a possible Warding interval; current positions, paths and suppression cannot establish past coverage. Supply ordered historical source geometry before registering this onset"));
        }
        if host != "self" {
            return Ok(());
        }
        for blessing in d
            .class_play
            .spirit
            .past_spirit_blessings
            .iter()
            .chain(d.class_play.spirit.spirit_blessing.iter())
        {
            if began < blessing.created
                || blessing
                    .ended
                    .as_ref()
                    .is_some_and(|(ended, _)| began > *ended)
            {
                continue;
            }
            let protected = if began == now {
                blessing.ended.is_none() && !blessing.suppressed
            } else {
                let history = blessing.status_history.as_ref().ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Historical possession overlaps a legacy blessing without suppression history; do not infer past protection from its current status",
                    )
                })?;
                if history.iter().any(|event| event.seconds == began) {
                    return Err(EngineError::needs_ruling("Possession and blessing status changed in the same historical second; their order needs explicit event-order integration"));
                }
                history
                    .iter()
                    .rev()
                    .find(|event| event.seconds <= began)
                    .map(|event| event.active)
                    .ok_or_else(|| {
                        EngineError::missing_evidence(
                            "Blessing history does not cover possession onset",
                        )
                    })?
            };
            if protected {
                return Err(EngineError::rule_failure("Blessing of the Spirits was active at possession onset and blocks this new spirit possession; an earlier possession is not expelled"));
            }
        }
        Ok(())
    }
    pub fn end_spirit_possession(
        &self,
        d: &CharacterDraft,
        host: &str,
        possessor: &str,
        source: &str,
        actual_end: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !actual_end || source.trim().is_empty() || source.len() > 1000 {
            let msg = "Confirm an actually resolved possession ending and its source; registration does not dispel or exorcise a creature";
            return Err(if !actual_end {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let possession = d
            .class_play
            .spirit
            .spirit_possessions
            .get(host)
            .ok_or_else(|| {
                EngineError::rule_failure("No registered ongoing possession on this host")
            })?;
        if possession.possessor != possessor
            || possession.recorded_at > d.class_play.scene.encounter.seconds
        {
            return Err(EngineError::rule_failure("Match the actual ongoing possessor/host and its valid onset before recording an end"));
        }
        let mut state = d.class_play.clone();
        state.spirit.spirit_possessions.remove(host);
        state.spirit.ended_spirit_possessions.push(
            pcgen_core::spirit_shaman::EndedSpiritPossession {
                host: host.into(),
                possession: possession.clone(),
                ended: state.scene.encounter.seconds,
                source: source.trim().into(),
                exorcism: None,
            },
        );
        crate::feature_resolution::finish(state,true,vec!["Actual possession end recorded with original onset/source retained. No action, dispel, expulsion, new immunity, same-host ban, body movement or removal of independent control effects is granted. Existing Exorcism bans remain unchanged.".into()])
    }
    pub fn exorcise_spirit(
        &self,
        d: &CharacterDraft,
        req: ExorciseSpiritRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let (possession, total, dc) = self.validate_exorcise_spirit(d, req)?;
        let ExorciseSpiritRequest {
            event,
            host,
            die,
            source,
            ..
        } = req;
        let expelled = total >= dc;
        let mut state = d.class_play.clone();
        let mut next_ledger = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        if expelled {
            state.spirit.spirit_possessions.remove(host);
            state.spirit.ended_spirit_possessions.push(
                pcgen_core::spirit_shaman::EndedSpiritPossession {
                    host: host.into(),
                    possession: possession.clone(),
                    ended: state.scene.encounter.seconds,
                    source: source.trim().into(),
                    exorcism: Some(event.trim().into()),
                },
            );
            let until = state
                .scene
                .encounter
                .seconds
                .checked_add(86400)
                .ok_or_else(|| EngineError::overflow("Exorcism protection expiry overflow"))?;
            next_ledger.set_spirit_possession_ban(host, &possession.possessor, until);
        }
        state.spirit.spirit_exorcisms.insert(
            event.trim().into(),
            pcgen_core::spirit_shaman::SpiritExorcism {
                host: host.into(),
                possessor: possession.possessor.clone(),
                seconds: state.scene.encounter.seconds,
                die,
                total,
                dc,
                expelled,
                source: format!(
                    "{}; possession evidence: {}",
                    source.trim(),
                    possession.source
                ),
            },
        );
        let play = crate::feature_resolution::finish(state, expelled, vec![format!("Spirit Shaman Exorcism: class-level check {total} vs DC {dc}, expelled {expelled}. Full-round action spent on either result; natural 1/20 do not automatically decide this check. Success clears this registered possession and bars this same possessor/host pair for 24 hours. Source-specific emergence, body return, source effects and placement still require possession-method resolution; no other enchantment or possession is removed.")])?;
        ledger::finalize_spirit_play(self, d, next_ledger, play)
    }
    fn validate_exorcise_spirit<'a>(
        &self,
        d: &'a CharacterDraft,
        req: ExorciseSpiritRequest<'_>,
    ) -> EngineResult<(&'a pcgen_core::spirit_shaman::SpiritPossession, i64, i64)> {
        let ExorciseSpiritRequest {
            event,
            host,
            die,
            suppressed,
            access_confirmed,
            source,
        } = req;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        let level = d.level_in_class("Spirit Shaman");
        let input_invalid = !(1..=20).contains(&die)
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000;
        if level < 13
            || suppressed
            || !access_confirmed
            || input_invalid
            || d.class_play
                .spirit
                .spirit_exorcisms
                .contains_key(event.trim())
        {
            let msg = "Require unsuppressed Spirit Shaman 13, a unique full-round attempt, actual d20 and sourced access to the possessed host";
            return Err(if !access_confirmed {
                EngineError::missing_evidence(msg)
            } else if input_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
        if actor.dead
            || actor.unconscious
            || ["paralyzed", "fascinated", "panicked", "cowering"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "The shaman cannot perform the exorcism full-round action",
            ));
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
            return Err(EngineError::rule_failure(
                "Exorcism during confusion requires Act Normally",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", host)?;
        let possession = d
            .class_play
            .spirit
            .spirit_possessions
            .get(host)
            .ok_or_else(|| EngineError::missing_evidence("Record the actual possession first"))?;
        let victim = d
            .class_play
            .scene
            .actors
            .get(host)
            .ok_or_else(|| EngineError::missing_evidence("Register the host"))?;
        if victim.dead {
            return Err(EngineError::rule_failure(
                "A dead host needs source-specific possession/death resolution",
            ));
        }
        if d.class_play
            .scene
            .actors
            .get(&possession.possessor)
            .is_none_or(|actor| actor.dead)
        {
            return Err(EngineError::rule_failure("The recorded possessor is unavailable or dead; reconcile the possession source before exorcising it"));
        }
        crate::necromancy::require_actor(&d.class_play, &possession.possessor)?;
        let hd = d
            .class_play
            .scene
            .encounter
            .combat
            .get(&possession.possessor)
            .filter(|facts| facts.hit_dice > 0)
            .ok_or_else(|| EngineError::missing_evidence("Record the possessor's actual Hit Dice"))?
            .hit_dice;
        let enemy_charisma =
            (crate::necromancy::score(&d.class_play, &possession.possessor, "CHA")? - 10)
                .div_euclid(2);
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Shaman Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let effective_level = level.saturating_sub(
            crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        );
        let total = i64::from(die) + i64::from(effective_level) + i64::from(charisma);
        let dc = 10 + i64::from(hd) + i64::from(enemy_charisma);
        Ok((possession, total, dc))
    }
}
