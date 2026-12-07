use super::helpers::GhostWarriorTouchRequest;
use crate::{CharacterDraft, CharacterSnapshot, EffectState, Engine, EngineError, EngineResult};

impl Engine {
    pub fn record_ghost_warrior_weapon(
        &self,
        d: &CharacterDraft,
        held: bool,
        suppressed: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if d.level_in_class("Spirit Shaman") < 6 || source_invalid {
            let msg = "Require Spirit Shaman 6 and current held-weapon/suppression evidence";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let weapon = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or_else(|| EngineError::missing_evidence("Select the actual melee weapon first"))?;
        if !self.pack().equipment.contains_key(&weapon.equipment) {
            return Err(EngineError::rule_data(
                "Selected weapon definition unavailable",
            ));
        }
        let mut state = d.class_play.clone();
        state.spirit.ghost_warrior_weapon = Some(pcgen_core::spirit_shaman::GhostWarriorWeapon {
            equipment: weapon.equipment.clone(),
            held,
            suppressed,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec!["Ghost Warrior held-weapon facts recorded for the selected weapon. Ghost touch is conditional while held and unsuppressed; no enhancement bonus, permanent item property, draw action or DR bypass is granted. Update these facts after releasing/disarming the weapon.".into()])
    }
    pub fn queue_incorporeal_melee(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let die_invalid = !(1..=100).contains(&die);
        if die_invalid
            || d.encounter_ledger.next_incorporeal_melee().is_some()
            || !crate::spirit_form::incorporeal(&d.class_play, target)
        {
            let msg = "Queue one separate damage-ignore percentile for a current incorporeal target; clear an earlier queue first";
            return Err(if die_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_next_incorporeal_melee(Some((target, state.scene.encounter.seconds, die)));
        crate::feature_resolution::finish_ledger(state, ledger, true, vec!["Queued one current melee incorporeal damage-ignore percentile. It is consumed by the next melee attack even if it misses or attacks another target, and is separate from concealment/Blind-Fight.".into()])
    }
    pub fn clear_incorporeal_melee(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_next_incorporeal_melee(None);
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec!["Pending incorporeal melee percentile cleared.".into()],
        )
    }
    /// Resolve only contact for an externally spent incoming incorporeal touch.
    /// Its source-specific damage/ability effects must not be treated as weapon
    /// damage merely to use the incoming physical-weapon ledger.
    pub fn resolve_ghost_warrior_touch(
        &self,
        d: &CharacterDraft,
        req: GhostWarriorTouchRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let GhostWarriorTouchRequest {
            event,
            attacker,
            die,
            attack_bonus,
            normal_ac,
            ordinary_contact_confirmed,
            suppressed,
            source,
        } = req;
        let input_invalid = !(1..=20).contains(&die)
            || !(-1000..=1000).contains(&attack_bonus)
            || !(-1000..=1000).contains(&normal_ac)
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000;
        if d.level_in_class("Spirit Shaman") < 6
            || suppressed
            || !ordinary_contact_confirmed
            || input_invalid
            || d.class_play
                .spirit
                .ghost_warrior_touches
                .contains_key(event.trim())
        {
            let msg = "Require unsuppressed Spirit Shaman 6, a unique incoming touch event, valid d20, sourced current complete attack bonus/normal AC and confirmed ordinary physical contact circumstances";
            return Err(if !ordinary_contact_confirmed {
                EngineError::missing_evidence(msg)
            } else if input_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        crate::spellthief::require_supernatural_use(d, "self")?;
        let origin =
            d.class_play.scene.actors.get(attacker).ok_or_else(|| {
                EngineError::missing_evidence("Register the incorporeal attacker")
            })?;
        let target =
            d.class_play.scene.actors.get("self").ok_or_else(|| {
                EngineError::missing_evidence("Register the Spirit Shaman defender")
            })?;
        if attacker == "self"
            || origin.dead
            || origin.unconscious
            || target.dead
            || crate::targeting::distance(origin, target) > origin.touch_reach_feet
            || !matches!(
                target.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
            || !crate::spirit_form::incorporeal(&d.class_play, attacker)
        {
            return Err(EngineError::rule_failure("Use an actual capable separate incorporeal attacker in reach of the surviving defender; ordinary corporeal and remote-touch attacks need their own workflow"));
        }
        crate::monk_actions::require_same_plane(&d.class_play, attacker, "self")?;
        crate::necromancy::require_actor(&d.class_play, attacker)?;
        if self.spirit_shaman_target_eligibility(d, attacker, None)?
            && (d
                .class_play
                .spirit
                .spirit_blessing
                .as_ref()
                .is_some_and(|blessing| blessing.ended.is_none() && !blessing.suppressed)
                || crate::spirit_warding::covers(d, "self")?)
        {
            let native_ac = self.knight_ac_against(d, attacker, false)?;
            if normal_ac != native_ac {
                return Err(EngineError::rule_failure(format!("With an active spirit blessing, supply native current normal AC {native_ac}, including its nonstacking deflection adjustment; exceptional external AC components need separate integration")));
            }
        }
        let contact = die == 20
            || die != 1 && i64::from(die) + i64::from(attack_bonus) >= i64::from(normal_ac);
        let mut state = d.class_play.clone();
        state.spirit.ghost_warrior_touches.insert(
            event.trim().into(),
            pcgen_core::spirit_shaman::GhostWarriorTouch {
                attacker: attacker.into(),
                seconds: state.scene.encounter.seconds,
                die,
                attack_bonus,
                normal_ac,
                contact,
                source: source.trim().into(),
            },
        );
        crate::combat::note_confusion_attack(d, &mut state, attacker, "self");
        crate::feature_resolution::finish(state,contact,vec![format!("Ghost Warrior incoming incorporeal touch {event}: d20 {die} + {attack_bonus} vs normal AC {normal_ac}, contact {contact}. Normal armor/shield/natural-armor contributions remain eligible rather than using touch AC. Current complete totals and ordinary contact circumstances are sourced; no defender action, attacker action refresh, damage, critical or source ability effect is granted/replayed.")])
    }
    pub fn recover_spirit_spells(
        &self,
        d: &CharacterDraft,
        prior: &[pcgen_core::spirit_shaman::SpiritSlotExpenditure],
        complete_prior_history: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let now = d.class_play.scene.encounter.seconds;
        let record = d
            .class_play
            .spirit
            .spirit_meditation
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No native daily meditation"))?;
        let session = record
            .sessions
            .last()
            .filter(|session| {
                session.completed == Some(now)
                    && session.retrieval_committed
                    && !session.recovery_applied
                    && session.interrupted.is_none()
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Recover once at the actual completed meditation after committing its retrieved selections",
                )
            })?;
        let input_invalid = source.trim().is_empty() || source.len() > 1000 || prior.len() > 1000;
        if session.class_level != d.level_in_class("Spirit Shaman") || input_invalid {
            let msg = "Require unchanged class level and a bounded recovery/history source";
            return Err(if input_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        if d.class_play
            .divine
            .necromancy
            .timed_negative_levels
            .iter()
            .any(|loss| loss.target == "self" && loss.expires > now)
        {
            return Err(EngineError::not_implemented("Spirit Shaman recovery with active timed negative-level slot losses requires its dedicated track-choice integration before recovery"));
        }
        let tracking = record.cast_tracking_started.ok_or_else(|| {
            EngineError::missing_evidence("Native cast-history coverage is unavailable")
        })?;
        let cutoff = now.saturating_sub(28800);
        if (now < 28800 || tracking > cutoff) && !complete_prior_history {
            return Err(EngineError::missing_evidence("Confirm complete actual spell-slot expenditure history for the part of the preceding eight hours before native tracking began, including an explicit empty history if none"));
        }
        if !prior.is_empty()
            && record
                .sessions
                .iter()
                .any(|session| session.recovery_applied)
        {
            return Err(EngineError::rule_failure("Pre-tracking history was already established by an earlier recovery; do not submit it again"));
        }
        let mut recent = std::collections::BTreeMap::<u32, u32>::new();
        for event in prior {
            if event.seconds < cutoff
                || event.seconds >= tracking
                || event.seconds > now
                || event.level > 9
                || event.count == 0
                || event.count > 1000
            {
                return Err(EngineError::invalid_input("External history covers only actual bounded expenditures in the preceding eight hours before native tracking; do not duplicate native events"));
            }
        }
        for event in record
            .expenditures
            .iter()
            .chain(prior)
            .filter(|event| event.seconds >= cutoff && event.seconds <= now)
        {
            let count = recent.entry(event.level).or_default();
            *count = count.checked_add(event.count).ok_or_else(|| {
                EngineError::overflow("Recent Spirit Shaman expenditure overflow")
            })?;
        }
        let mut state = d.class_play.clone();
        state
            .scene
            .resources
            .slots_spent
            .retain(|class, _| !class.eq_ignore_ascii_case("Spirit Shaman"));
        state
            .scene
            .resources
            .slots_spent
            .insert("spirit shaman".into(), recent.clone());
        let record = state
            .spirit
            .spirit_meditation
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Meditation disappeared"))?;
        record.expenditures.extend_from_slice(prior);
        let session = record
            .sessions
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Meditation disappeared"))?;
        session.recovery_applied = true;
        session
            .source
            .push_str(&format!("; recovery/history: {}", source.trim()));
        crate::feature_resolution::finish(state,true,vec![format!("Spirit Shaman daily spell recovery applied once; preceding-eight-hour expenditure remains unavailable by slot level: {recent:?}. Other class slots, daily powers and existing spell effects are preserved. Recovery source: {}",source.trim())])
    }
    pub fn commit_spirit_retrieval(
        &self,
        d: &CharacterDraft,
        spells: &[String],
    ) -> EngineResult<CharacterDraft> {
        let choices = spells
            .iter()
            .map(|spell| pcgen_core::spirit_shaman::SpiritRetrievalChoice {
                spell: spell.clone(),
                metamagic: Vec::new(),
                heighten_to: None,
            })
            .collect::<Vec<_>>();
        self.commit_spirit_retrieval_variants(d, &choices)
    }
    pub fn commit_spirit_retrieval_variants(
        &self,
        d: &CharacterDraft,
        spells: &[pcgen_core::spirit_shaman::SpiritRetrievalChoice],
    ) -> EngineResult<CharacterDraft> {
        if d.build_history.is_some() || spells.len() > 100 {
            let msg = "Use current daily retrieval with at most 100 selected variants; historical acquisition needs its own ordered path";
            return Err(if spells.len() > 100 {
                EngineError::invalid_input(msg)
            } else {
                EngineError::not_implemented(msg)
            });
        }
        let session = d
            .class_play
            .spirit
            .spirit_meditation
            .as_ref()
            .and_then(|record| record.sessions.last())
            .filter(|session| {
                session.completed.is_some()
                    && session.interrupted.is_none()
                    && !session.retrieval_committed
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Complete an unused uninterrupted meditation before committing the entire daily selection",
                )
            })?;
        if session.completed != Some(d.class_play.scene.encounter.seconds)
            || session.class_level != d.level_in_class("Spirit Shaman")
        {
            return Err(EngineError::rule_failure("Bind retrieval to the actual completion time and unchanged class level; do not reconstruct past selections using later qualifications"));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let wisdom = *snapshot
            .stats
            .get("WIS")
            .ok_or_else(|| EngineError::missing_evidence("Wisdom unavailable"))?;
        let catalog = self.spell_catalog_checked(d, "Spirit Shaman")?;
        let effects = self.apply_effects(d);
        let mut qualified = d.clone();
        qualified.stats = snapshot.stats.clone();
        let ctx = SpiritRetrievalContext {
            wisdom,
            snapshot: &snapshot,
            catalog: &catalog,
            effects: &effects,
            qualified: &qualified,
        };
        let mut selected = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        let mut counts = std::collections::BTreeMap::<u32, u32>::new();
        for choice in spells {
            let entry =
                self.resolve_retrieved_spirit_choice(d, &ctx, choice, &mut names, &mut counts)?;
            selected.push(entry);
        }
        let mut result = d.clone();
        result.spells.retain(|spell| {
            !spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Spirit Shaman"))
        });
        let mut base_names = std::collections::BTreeSet::new();
        for spell in &selected {
            if !base_names.insert(spell.spell.to_ascii_lowercase()) {
                continue;
            }
            result.spells.push(pcgen_core::character::DraftSpell {
                name: spell.spell.clone(),
                level: spell.base_level,
                class_id: Some("Spirit Shaman".into()),
                times_memorized: 0,
                book: Some(format!(
                    "Spirit retrieval at {}",
                    d.class_play.scene.encounter.seconds
                )),
            });
        }
        let session = result
            .class_play
            .spirit
            .spirit_meditation
            .as_mut()
            .and_then(|record| record.sessions.last_mut())
            .ok_or_else(|| EngineError::rule_failure("Meditation disappeared"))?;
        session.retrieved = selected;
        session.retrieval_committed = true;
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }
    fn resolve_retrieved_spirit_choice(
        &self,
        d: &CharacterDraft,
        ctx: &SpiritRetrievalContext<'_>,
        choice: &pcgen_core::spirit_shaman::SpiritRetrievalChoice,
        names: &mut std::collections::BTreeSet<String>,
        counts: &mut std::collections::BTreeMap<u32, u32>,
    ) -> EngineResult<pcgen_core::spirit_shaman::RetrievedSpiritSpell> {
        let name = &choice.spell;
        let candidate = ctx
            .catalog
            .iter()
            .find(|entry| entry.spell.eq_ignore_ascii_case(name) && !entry.prohibited)
            .ok_or_else(|| {
                EngineError::rule_failure(format!(
                    "{name}: unavailable on the current Spirit Shaman source list"
                ))
            })?;
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name.eq_ignore_ascii_case(&candidate.spell))
            .ok_or_else(|| EngineError::rule_data("Retrieved spell definition unavailable"))?;
        let mut retrieval_level = candidate.level;
        let mut effective = candidate.level as i32;
        let mut duration = definition.profile.duration.clone();
        let mut multiplier = 1;
        let mut applied = Vec::new();
        for rule in &choice.metamagic {
            if applied.contains(rule) {
                return Err(EngineError::invalid_input(
                    "The same metamagic feat cannot be applied twice to one retrieved variant",
                ));
            }
            let entity = self
                .pack()
                .entities
                .iter()
                .find(|entity| {
                    entity.metadata.spell_rule == Some(*rule)
                        && (crate::effects::ability_matches_draft(self.pack(), d, entity)
                            || ctx.effects.active_abilities.contains(&entity.id.key))
                })
                .ok_or_else(|| {
                    EngineError::rule_failure(format!(
                        "The retrieved variant requires an actually held metamagic feat: {rule:?}"
                    ))
                })?;
            for requirement in &entity.requirements {
                if crate::effects::predicate_result(Some(requirement), ctx.qualified, ctx.effects)
                    != Some(true)
                {
                    return Err(EngineError::rule_failure(format!(
                        "Unmet or unresolved retrieval feat prerequisite: {}",
                        entity.name
                    )));
                }
            }
            let increase = if *rule == pcgen_core::magic::SpellRule::Heighten {
                let heightened = choice
                    .heighten_to
                    .filter(|level| *level > candidate.level && *level <= 9)
                    .ok_or_else(|| {
                        EngineError::invalid_input(
                            "Heighten retrieval requires an explicit higher effective spell level, at most nine",
                        )
                    })?;
                effective = heightened as i32;
                heightened - candidate.level
            } else {
                let adjustment = crate::metamagic::transform(
                    self.pack(),
                    definition,
                    *rule,
                    false,
                    crate::metamagic::MetamagicState {
                        effective: &mut effective,
                        duration: &mut duration,
                        range: definition.profile.range,
                        multiplier: &mut multiplier,
                    },
                )?;
                crate::class_features::improved_cost(self.pack(), d, adjustment)
            };
            retrieval_level = retrieval_level
                .checked_add(increase)
                .ok_or_else(|| EngineError::overflow("Retrieval slot level overflow"))?;
            applied.push(*rule);
        }
        if choice.heighten_to.is_some()
            && !applied.contains(&pcgen_core::magic::SpellRule::Heighten)
        {
            return Err(EngineError::invalid_input(
                "A heightened level requires Heighten Spell in this retrieved variant",
            ));
        }
        if candidate.level > 9 || retrieval_level > 9 || ctx.wisdom < 10 + effective {
            return Err(EngineError::rule_failure("Retrieval requires supported spell/slot levels through nine and sufficient Wisdom for the effective spell level"));
        }
        let mut identity = applied
            .iter()
            .map(|rule| format!("{rule:?}"))
            .collect::<Vec<_>>();
        identity.sort();
        if !names.insert(format!(
            "{}|{}|{:?}",
            candidate.spell.to_ascii_lowercase(),
            identity.join(","),
            choice.heighten_to
        )) {
            return Err(EngineError::invalid_input("Do not retrieve an identical variant twice; one identity permits repeated casts from daily slots"));
        }
        if ctx
            .snapshot
            .spell_slots
            .get(&format!("Spirit Shaman|{retrieval_level}"))
            .copied()
            .unwrap_or(0)
            == 0
        {
            return Err(EngineError::rule_failure(
                "The retrieved variant's adjusted level has no current daily casting capacity",
            ));
        }
        let count = counts.entry(retrieval_level).or_default();
        *count += 1;
        let limit = ctx
            .snapshot
            .known_limits
            .get(&format!("Spirit Shaman|{retrieval_level}"))
            .copied()
            .unwrap_or(0);
        if *count > limit {
            return Err(EngineError::rule_failure(format!(
                "Spell level {retrieval_level} exceeds its printed daily retrieval limit {limit}"
            )));
        }
        Ok(pcgen_core::spirit_shaman::RetrievedSpiritSpell {
            spell: candidate.spell.clone(),
            base_level: candidate.level,
            retrieval_level,
            metamagic: applied,
            heighten_to: choice.heighten_to,
        })
    }
    pub fn begin_spirit_meditation(
        &self,
        d: &CharacterDraft,
        scheduled_second: u32,
        earliest_after_missed_time: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Spirit Shaman");
        let now = d.class_play.scene.encounter.seconds;
        let input_invalid =
            scheduled_second >= 86400 || source.trim().is_empty() || source.len() > 1000;
        if level == 0 || d.build_history.is_some() || input_invalid {
            let msg = "Require a current Spirit Shaman, daily scheduled second 0–86399 and a bounded source for quiet meditation; historical retrieval requires an ordered history";
            return Err(if input_invalid {
                EngineError::invalid_input(msg)
            } else if d.build_history.is_some() {
                EngineError::not_implemented(msg)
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
            || crate::bard::fascinated(d, "self")
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err(EngineError::rule_failure(
                "The shaman must be conscious and able to meditate quietly",
            ));
        }
        if now % 86400 != u64::from(scheduled_second) && !earliest_after_missed_time {
            return Err(EngineError::rule_failure("Begin at the chosen daily time, or supply evidence that this is the first opportunity after missing it"));
        }
        if let Some(record) = &d.class_play.spirit.spirit_meditation {
            if record.scheduled_second != scheduled_second {
                return Err(EngineError::rule_failure("The chosen daily meditation time is already fixed; this operation cannot move it to obtain another recovery"));
            }
            if record
                .sessions
                .iter()
                .any(|session| session.completed.is_none() && session.interrupted.is_none())
            {
                return Err(EngineError::rule_failure(
                    "Complete or interrupt the ongoing meditation first",
                ));
            }
            if record
                .sessions
                .iter()
                .any(|session| session.day == now / 86400 && session.completed.is_some())
            {
                return Err(EngineError::rule_failure("This daily meditation has already been completed; retrieval cannot create another recovery today"));
            }
        }
        let mut state = d.class_play.clone();
        crate::concentration::end_detection_concentration(&mut state);
        crate::augment_familiar::end_self_concentration(&mut state);
        crate::bard::end_concentrating_music(&mut state);
        let record = state.spirit.spirit_meditation.get_or_insert_with(|| {
            pcgen_core::spirit_shaman::SpiritMeditation {
                scheduled_second,
                sessions: Vec::new(),
                cast_tracking_started: Some(now),
                expenditures: Vec::new(),
            }
        });
        if record.cast_tracking_started.is_none() {
            record.cast_tracking_started = Some(now);
        }
        record
            .sessions
            .push(pcgen_core::spirit_shaman::SpiritMeditationSession {
                day: now / 86400,
                started: now,
                class_level: level,
                source: source.trim().into(),
                completed: None,
                interrupted: None,
                retrieval_committed: false,
                recovery_applied: false,
                retrieved: Vec::new(),
            });
        crate::feature_resolution::finish(state,true,vec!["One-hour Spirit Shaman meditation started; elapsed time must advance separately. No slots, retrieved spells or daily class powers are refreshed at the start.".into()])
    }
    pub fn complete_spirit_meditation(
        &self,
        d: &CharacterDraft,
        uninterrupted: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let record = d
            .class_play
            .spirit
            .spirit_meditation
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Begin the daily meditation first"))?;
        let session = record
            .sessions
            .last()
            .filter(|session| session.completed.is_none() && session.interrupted.is_none())
            .ok_or_else(|| EngineError::rule_failure("No unfinished meditation"))?;
        let now = d.class_play.scene.encounter.seconds;
        let ready_at = session
            .started
            .checked_add(3600)
            .ok_or_else(|| EngineError::overflow("Meditation time overflow"))?;
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if !uninterrupted
            || source_invalid
            || now < ready_at
            || session.class_level != d.level_in_class("Spirit Shaman")
        {
            let msg = "Complete one uninterrupted hour at the recorded class level with current source evidence; beginning or waiting less than an hour grants no recovery";
            return Err(if source_invalid {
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
            || crate::bard::fascinated(d, "self")
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err(EngineError::rule_failure(
                "The shaman cannot complete quiet meditation in this state",
            ));
        }
        let mut state = d.class_play.clone();
        let session = state
            .spirit
            .spirit_meditation
            .as_mut()
            .and_then(|record| record.sessions.last_mut())
            .ok_or_else(|| EngineError::rule_failure("Meditation disappeared"))?;
        session.completed = Some(now);
        session
            .source
            .push_str(&format!("; completion: {}", source.trim()));
        crate::feature_resolution::finish(state,true,vec!["One uninterrupted hour of Spirit Shaman meditation completed. The completed event is available for a single retrieval transaction; this operation alone does not clear spent slots, grant spells or reset Chastise Spirits.".into()])
    }
    pub fn interrupt_spirit_meditation(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply a bounded interruption source",
            ));
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let session = state
            .spirit
            .spirit_meditation
            .as_mut()
            .and_then(|record| record.sessions.last_mut())
            .filter(|session| session.completed.is_none() && session.interrupted.is_none())
            .ok_or_else(|| EngineError::rule_failure("No ongoing meditation"))?;
        session.interrupted = Some((now, source.trim().into()));
        crate::feature_resolution::finish(state,true,vec!["Spirit meditation interrupted; no spell recovery or retrieval awarded. A later attempt must complete a new uninterrupted hour.".into()])
    }
}

struct SpiritRetrievalContext<'a> {
    wisdom: i32,
    snapshot: &'a CharacterSnapshot,
    catalog: &'a [crate::magic::AccessibleSpell],
    effects: &'a EffectState,
    qualified: &'a CharacterDraft,
}
