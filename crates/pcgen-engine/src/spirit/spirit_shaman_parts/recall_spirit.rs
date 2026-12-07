use super::helpers::{recall_ability_recovery, spirit_sla_caster_level, RecallSpiritRequest};
use super::ledger;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};

impl Engine {
    pub fn record_affliction_origin(
        &self,
        d: &CharacterDraft,
        poison: bool,
        index: usize,
        origin: pcgen_core::necromancy::AfflictionOrigin,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if origin == pcgen_core::necromancy::AfflictionOrigin::Unknown
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input("Supply an actual ordinary, magical or supernatural origin with bounded source evidence; unknown is not ordinary"));
        }
        let mut state = d.class_play.clone();
        if poison {
            let exposure = state
                .combat
                .tactics
                .poison_exposures
                .get_mut(index)
                .ok_or_else(|| EngineError::invalid_input("Unknown current poison exposure"))?;
            exposure.origin = origin;
            exposure.origin_source = source.trim().into();
        } else {
            let case = state
                .divine
                .necromancy
                .diseases
                .get_mut(index)
                .ok_or_else(|| EngineError::invalid_input("Unknown current disease case"))?;
            case.origin = origin;
            case.origin_source = source.trim().into();
        }
        crate::feature_resolution::finish(state,true,vec!["Actual affliction origin recorded on this case/exposure. No cure, saving throw, damage recovery or action is granted.".into()])
    }
    pub fn recall_spirit(
        &self,
        d: &CharacterDraft,
        req: RecallSpiritRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.recall_spirit_with_sr(d, req, None)
    }
    pub fn recall_spirit_with_sr(
        &self,
        d: &CharacterDraft,
        req: RecallSpiritRequest<'_>,
        sr_die: Option<u32>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.recall_spirit_with_activation(d, req, sr_die, &[])
    }
    pub fn recall_spirit_with_activation(
        &self,
        d: &CharacterDraft,
        req: RecallSpiritRequest<'_>,
        sr_die: Option<u32>,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut staged = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let working = ledger::hydrate_weekly_pool_into_draft(
            d,
            &staged,
            ledger::RECALL_SPIRIT_POOL_ID,
            ledger::RECALL_SPIRIT_WEEKLY_KEY,
            "Recall Spirit's weekly use is already spent",
        )?;
        let RecallSpiritRequest {
            target,
            defensive_die,
            threats_resolved,
            sr_waived,
            source,
            ..
        } = req;
        let ability_recovery = validate_recall_spirit_target(&working, req)?;
        let resistance = self.resolve_recall_spirit_sr(&working, target, sr_waived, sr_die)?;
        let spent = staged.weekly_resource_spent("spirit_shaman_recall");
        if spent >= 1 {
            return Err(EngineError::rule_failure(
                "Recall Spirit's weekly use is already spent",
            ));
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::missing_evidence(
                "Resolve ordinary spell-like activation threats or supply defensive Concentration",
            ));
        }
        let now = working.class_play.scene.encounter.seconds;
        let mut facts = Vec::new();
        let mut state = working.class_play.clone();
        let mut passed = if let Some(die) = defensive_die {
            let total = self.actual_concentration_total(
                &working,
                &mut state,
                &mut staged,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("recall-spirit-defensive:{}", working.class_play.revision),
                    source,
                    combat_casting: true,
                },
                &mut facts,
            )?;
            facts.push(format!("Defensive Recall Spirit activation: Concentration {total} vs DC 20; passed {}. Combat Casting applies to this defensive activation only.",total>=20));
            total >= 20
        } else {
            true
        };
        let (injuries_ok, injury_checks) = self.resolve_recall_spirit_injuries(
            &working,
            &mut state,
            &mut staged,
            injuries,
            &mut facts,
        )?;
        passed &= injuries_ok;
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        staged.set_weekly_resource_spent("spirit_shaman_recall", spent + 1);
        passed &=
            self.resolve_grappled_casting_check(&working, &mut state, &mut staged, 5, &mut facts)?;
        if !passed {
            state
                .spirit
                .recall_spirit_uses
                .push(pcgen_core::spirit_shaman::RecallSpiritUse {
                    target: target.into(),
                    seconds: now,
                    source: source.trim().into(),
                    succeeded: false,
                    resistance: None,
                    ability_damage_restored: Default::default(),
                    cured_disease_sources: Vec::new(),
                    injury_checks,
                });
            facts.push("Recall Spirit activation failed Concentration; standard action and weekly use remain spent, with no revival or SR roll.".into());
            let play = crate::feature_resolution::finish(state, false, facts)?;
            return ledger::finalize_spirit_play(self, &working, staged, play);
        }
        if let Some(check) = &resistance {
            facts.push(format!("Recall Spirit SR: d20 {} + caster level {} + penetration {} = {} vs {}; passed {}. Natural 1/20 have no automatic result.",check.die,check.caster_level,check.penetration_bonus,check.total,check.resistance,check.passed));
        }
        let penetrated = resistance.as_ref().is_none_or(|check| check.passed);
        state
            .spirit
            .recall_spirit_uses
            .push(pcgen_core::spirit_shaman::RecallSpiritUse {
                target: target.into(),
                seconds: now,
                source: source.trim().into(),
                succeeded: penetrated,
                resistance,
                ability_damage_restored: if penetrated {
                    ability_recovery.clone()
                } else {
                    Default::default()
                },
                cured_disease_sources: Vec::new(),
                injury_checks,
            });
        if !penetrated {
            facts.push("Recall Spirit was resisted; standard action and weekly use remain spent, and the actual death/deadline is unchanged.".into());
            let play = crate::feature_resolution::finish(state, false, facts)?;
            return ledger::finalize_spirit_play(self, &working, staged, play);
        }
        apply_recall_spirit_recovery(&mut state, target, &ability_recovery, source, &mut facts)?;
        let play = crate::feature_resolution::finish(state, true, facts)?;
        ledger::finalize_spirit_play(self, &working, staged, play)
    }
    fn resolve_recall_spirit_sr(
        &self,
        d: &CharacterDraft,
        target: &str,
        sr_waived: bool,
        sr_die: Option<u32>,
    ) -> EngineResult<Option<pcgen_core::spirit_shaman::RecallSpiritResistance>> {
        let defense = self.encounter_spell_defenses(d, target)?;
        if defense.spell_resistance == 0 || sr_waived {
            return Ok(None);
        }
        let die = sr_die.filter(|die| (1..=20).contains(die)).ok_or_else(|| {
            EngineError::invalid_input(
                "Supply an actual caster-level d20 against the deceased target's nonwaived harmless SR",
            )
        })?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let has = |name: &str| {
            self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case(name)
                    && (crate::effects::ability_matches_draft(self.pack(), d, entity)
                        || snapshot.active_abilities.contains(&entity.id.key))
            })
        };
        let penetration_bonus = 2 * i32::from(has("Spell Penetration"))
            + 2 * i32::from(has("Greater Spell Penetration"));
        let caster_level = spirit_sla_caster_level(d)?;
        let total = i64::from(die) + i64::from(caster_level) + i64::from(penetration_bonus);
        Ok(Some(pcgen_core::spirit_shaman::RecallSpiritResistance {
            die,
            caster_level,
            penetration_bonus,
            resistance: defense.spell_resistance,
            total,
            passed: total >= i64::from(defense.spell_resistance),
        }))
    }
    fn resolve_recall_spirit_injuries(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        facts: &mut Vec<String>,
    ) -> EngineResult<(bool, Vec<pcgen_core::spirit_shaman::RecallSpiritInjury>)> {
        if injuries.len() > 100 {
            return Err(EngineError::invalid_input(
                "Supply at most 100 distinct actual Recall Spirit activation injuries",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let mut seen = std::collections::BTreeSet::new();
        let mut injury_checks = Vec::new();
        let mut passed = true;
        for injury in injuries {
            let (damage, continuous, identity) = if let Some(index) =
                injury.hit_id.strip_prefix("damage:")
            {
                if d.class_play
                    .combat
                    .tactics
                    .incoming_weapon_hits
                    .contains_key(&injury.hit_id)
                {
                    return Err(EngineError::needs_ruling("Ambiguous legacy weapon/native damage identity; reconcile the event identity before resolving Concentration"));
                }
                let index = index.parse::<usize>().map_err(|_| {
                    EngineError::invalid_input("Invalid native damage event identity")
                })?;
                let event = d
                    .class_play
                    .combat
                    .native_damage_events
                    .get(index)
                    .ok_or_else(|| EngineError::invalid_input("Unknown native damage event"))?;
                if event.target != "self" || event.seconds != now || event.damage <= 0 {
                    return Err(EngineError::rule_failure(
                        "Select actual current native damage to the shaman during this activation",
                    ));
                }
                (
                    event.damage,
                    event.continuous,
                    event
                        .source_hit
                        .as_ref()
                        .map(|hit| format!("weapon:{hit}"))
                        .unwrap_or_else(|| format!("damage:{index}")),
                )
            } else {
                let hit = d
                    .class_play
                    .combat
                    .tactics
                    .incoming_weapon_hits
                    .get(&injury.hit_id)
                    .ok_or_else(|| {
                        EngineError::missing_evidence("Resolve the actual interrupting hit first")
                    })?;
                let damage = hit
                    .resolved_damage
                    .filter(|damage| *damage > 0)
                    .ok_or_else(|| {
                        EngineError::rule_failure(
                            "The activation injury must be an actual damaging resolved hit",
                        )
                    })?;
                if hit.target != "self" || hit.cancelled || hit.resolved_at != Some(now) {
                    return Err(EngineError::rule_failure("Recall Spirit injury evidence must be a current resolved hit on the shaman, actually occurring during this activation"));
                }
                (damage, false, format!("weapon:{}", injury.hit_id))
            };
            if !seen.insert(identity) {
                return Err(EngineError::rule_failure("The same injury cannot be checked again through a weapon-hit/native-damage alias"));
            }
            let total = self.actual_concentration_total(
                d,
                state,
                ledger,
                crate::concentration::ConcentrationRoll {
                    die: injury.die,
                    event: &format!(
                        "recall-spirit-injury:{}:{}",
                        d.class_play.revision, injury.hit_id
                    ),
                    source: &format!("Actual Recall Spirit injury {}", injury.hit_id),
                    combat_casting: false,
                },
                facts,
            )?;
            let basis = if continuous { damage / 2 } else { damage };
            let dc = basis
                .checked_add(15)
                .ok_or_else(|| EngineError::overflow("Recall Spirit injury DC overflow"))?;
            let survived = total >= dc;
            passed &= survived;
            injury_checks.push(pcgen_core::spirit_shaman::RecallSpiritInjury {
                hit: injury.hit_id.clone(),
                damage,
                continuous,
                die: injury.die,
                total,
                dc,
                passed: survived,
            });
            facts.push(format!("Recall Spirit activation injury {}: Concentration {total} vs DC {dc}, passed {survived}; continuous {continuous}. Spell level five included; no Combat Casting injury bonus or repeated damage.",injury.hit_id));
        }
        Ok((passed, injury_checks))
    }
    pub fn record_external_death(
        &self,
        d: &CharacterDraft,
        target: &str,
        seconds: u64,
        source: &str,
        actual_death_confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !actual_death_confirmed
            || seconds > d.class_play.scene.encounter.seconds
            || source.trim().is_empty()
            || source.len() > 1000
        {
            let msg = "Supply an actual past/current death event and bounded evidence; observing a dead actor does not establish when it died";
            return Err(if !actual_death_confirmed {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the deceased actor"))?;
        if !actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
            return Err(EngineError::rule_failure(
                "Use an actually dead creature actor; this operation does not kill a creature",
            ));
        }
        if d.class_play
            .spirit
            .recorded_deaths
            .get(target)
            .is_some_and(|event| event.revived.is_none())
        {
            return Err(EngineError::rule_failure("This death already has an authoritative time; do not replace it to reopen a revival deadline"));
        }
        let mut state = d.class_play.clone();
        state.spirit.recorded_deaths.insert(
            target.into(),
            pcgen_core::spirit_shaman::RecordedDeath {
                seconds,
                source: source.trim().into(),
                revived: None,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Death of {target} recorded at actual second {seconds}. No revival, deadline extension, HP edit or spell recovery is granted.")])
    }
}

fn validate_recall_spirit_target(
    d: &CharacterDraft,
    req: RecallSpiritRequest<'_>,
) -> EngineResult<std::collections::BTreeMap<String, u32>> {
    let RecallSpiritRequest {
        target,
        soul_free_willing,
        body_and_cause_eligible,
        suppressed,
        source,
        ..
    } = req;
    crate::rogue_strike::require_synaptic_access(d, "self")?;
    crate::combat::require_confusion_spell_allowed(d)?;
    crate::native_charge::require_ordinary_action(d)?;
    crate::monk_actions::require_action_available(d)?;
    crate::combat::require_attention(d)?;
    let source_invalid = source.trim().is_empty() || source.len() > 1000;
    if d.level_in_class("Spirit Shaman") < 11
        || suppressed
        || !soul_free_willing
        || !body_and_cause_eligible
        || source_invalid
    {
        let msg = "Require unsuppressed Spirit Shaman 11, a free willing soul and sourced Raise Dead-eligible intact body/death cause; old age, death effects and former undead are excluded";
        return Err(if source_invalid {
            EngineError::invalid_input(msg)
        } else {
            EngineError::rule_failure(msg)
        });
    }
    let caster = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
    let actor = d
        .class_play
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register the deceased target"))?;
    if caster.dead
        || caster.unconscious
        || ["paralyzed", "fascinated", "panicked", "cowering"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        || d.class_play.scene.encounter.rage.is_some()
    {
        return Err(EngineError::rule_failure(
            "The shaman cannot activate Recall Spirit in this state",
        ));
    }
    if target == "self"
        || !actor.dead
        || actor.body != pcgen_core::class_play::TargetBody::Living
        || ["construct", "elemental", "outsider", "undead"]
            .iter()
            .any(|kind| actor.creature_type.eq_ignore_ascii_case(kind))
    {
        return Err(EngineError::rule_failure("Use a dead eligible living-body creature; unsupported LivingConstruct recovery and excluded creature types need their own source rules"));
    }
    let death = d
        .class_play
        .spirit
        .recorded_deaths
        .get(target)
        .filter(|event| event.revived.is_none())
        .ok_or_else(|| EngineError::missing_evidence("Record the actual death time first"))?;
    let now = d.class_play.scene.encounter.seconds;
    if now < death.seconds || now - death.seconds > 6 {
        return Err(EngineError::rule_failure("Recall Spirit must be activated within one actual round of the recorded death; the deadline cannot be refreshed by observing the corpse"));
    }
    if crate::targeting::distance(caster, actor) > caster.touch_reach_feet
        || !matches!(
            actor.path,
            pcgen_core::class_play::TargetPath::Clear
                | pcgen_core::class_play::TargetPath::Obscured
        )
    {
        return Err(EngineError::rule_failure(
            "Recall Spirit inherits Raise Dead's touch range; establish actual access to the body",
        ));
    }
    crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
    if !d.class_play.scene.health.contains_key(target) {
        return Err(EngineError::missing_evidence(
            "Record the deceased creature's actual HP profile",
        ));
    }
    if d.class_play.divine.necromancy.diseases.iter().any(|case| {
        case.target == target
            && (case.origin == pcgen_core::necromancy::AfflictionOrigin::Unknown
                || case.origin_source.trim().is_empty())
    }) || d
        .class_play
        .combat
        .tactics
        .poison_exposures
        .iter()
        .enumerate()
        .any(|(index, exposure)| {
            exposure.target == target
                && (d
                    .class_play
                    .combat
                    .tactics
                    .poison_progress
                    .get(&index)
                    .is_none_or(|progress| {
                        !progress.initial_resolved || !progress.secondary_resolved
                    })
                    || crate::poison_use::has_temporary_effect(&d.class_play, index))
                && (exposure.origin == pcgen_core::necromancy::AfflictionOrigin::Unknown
                    || exposure.origin_source.trim().is_empty())
        })
    {
        return Err(EngineError::missing_evidence("Classify the actual ordinary/magical/supernatural origin of each current poison and disease before inherited Raise Dead recovery"));
    }
    if d.class_play.divine.necromancy.diseases.iter().any(|case| {
        case.target == target
            && case.origin == pcgen_core::necromancy::AfflictionOrigin::Ordinary
            && d.encounter_ledger
                .disease_cure_blocks_for(target)
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
    }) {
        return Err(EngineError::rule_failure("An ordinary-classified disease has a specific cure restriction; resolve its source exception before Recall Spirit"));
    }
    recall_ability_recovery(&d.class_play, target)
}

fn apply_recall_spirit_recovery(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    ability_recovery: &std::collections::BTreeMap<String, u32>,
    source: &str,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    let before_diseases = state.divine.necromancy.diseases.len();
    let cured_sources = state
        .divine
        .necromancy
        .diseases
        .iter()
        .filter(|case| {
            case.target == target
                && case.origin == pcgen_core::necromancy::AfflictionOrigin::Ordinary
        })
        .map(|case| format!("{}: {}", case.rule.name, case.origin_source))
        .collect();
    state
        .spirit
        .recall_spirit_uses
        .last_mut()
        .ok_or_else(|| EngineError::rule_failure("Recall use record disappeared"))?
        .cured_disease_sources = cured_sources;
    state.divine.necromancy.diseases.retain(|case| {
        case.target != target || case.origin != pcgen_core::necromancy::AfflictionOrigin::Ordinary
    });
    let mut cured_poisons = 0;
    let tactics = &mut state.combat.tactics;
    for (index, exposure) in tactics.poison_exposures.iter().enumerate() {
        if exposure.target != target
            || exposure.origin != pcgen_core::necromancy::AfflictionOrigin::Ordinary
        {
            continue;
        }
        let progress = tactics.poison_progress.entry(index).or_default();
        if !progress.initial_resolved || !progress.secondary_resolved {
            cured_poisons += 1;
        }
        progress.initial_resolved = true;
        progress.secondary_resolved = true;
    }
    let poison_conditions = crate::poison_use::end_temporary_effects_by_origin(
        state,
        target,
        Some(pcgen_core::necromancy::AfflictionOrigin::Ordinary),
    );
    facts.push(format!("Recall Spirit ended {poison_conditions} ordinary-poison temporary conditions; magical/supernatural poison conditions and independent unconsciousness remain. Revival itself still leaves the recipient unconscious at -1 HP."));
    facts.push(format!("Inherited Raise Dead recovery cures {} ordinary disease cases and {cured_poisons} active ordinary poison exposures. Magical/supernatural afflictions, curses, exposure history, existing nonzero ability damage and drain remain.",before_diseases-state.divine.necromancy.diseases.len()));
    crate::ability_damage::restore(state, target, ability_recovery, facts)?;
    if ability_recovery.contains_key("INT") {
        let intelligence = u32::try_from(crate::necromancy::score(state, target, "INT")?)
            .map_err(|_| EngineError::rule_failure("Invalid restored Intelligence"))?;
        if let Some(combat) = state.scene.encounter.combat.get_mut(target) {
            combat.intelligence = intelligence;
        }
    }
    let actor = state
        .scene
        .actors
        .get_mut(target)
        .ok_or_else(|| EngineError::rule_failure("Deceased target disappeared"))?;
    actor.dead = false;
    actor.unconscious = true;
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::rule_failure("Deceased HP disappeared"))?;
    hp.current = -1;
    hp.stable = true;
    state
        .spirit
        .recorded_deaths
        .get_mut(target)
        .ok_or_else(|| EngineError::rule_failure("Death event disappeared"))?
        .revived = Some(now);
    facts.push(format!("Recall Spirit restored {target} at second {now}: -1 HP, stable and unconscious. Standard action and one weekly use spent. No level/HD, Constitution or spell loss; existing levels, XP, spells, other resources and possessions are preserved. No material component is charged for this spell-like ability. Source: {}",source.trim()));
    Ok(())
}
