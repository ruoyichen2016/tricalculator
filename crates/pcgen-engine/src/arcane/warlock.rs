//! Complete Arcane p.8: explicit supernatural suppression for native Warlock features.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
pub(crate) use pcgen_engine_core::play_queries::warlock::valid_energy_choices;

impl Engine {
    /// Preserve the spell-specific retry barrier and completed substitutions.
    /// New checks use the dedicated operation, never editable result fields.
    pub fn require_warlock_imbue_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.warlock_imbue_item != after.warlock_imbue_item {
            return Err(EngineError::rule_failure(
                "Ordinary editing cannot rewrite Imbue Item attempts or failure lockouts; perform a native check or a sourced history correction",
            ));
        }
        Ok(())
    }

    /// CAr p.8: the two chosen energy types cannot be changed.
    pub fn require_warlock_energy_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if let Some(chosen) = before
            .warlock_energy_resistance
            .filter(valid_energy_choices)
        {
            let retained = after.warlock_energy_resistance.is_some_and(|new| {
                valid_energy_choices(&new) && chosen.iter().all(|energy| new.contains(energy))
            });
            if !retained {
                return Err(EngineError::rule_failure(
                    "Ordinary editing cannot remove or replace the permanent Warlock energy resistance types; use a sourced history correction",
                ));
            }
        } else if after.warlock_energy_resistance.is_some() && after.level_in_class("Warlock") < 10
        {
            return Err(EngineError::rule_failure(
                "Acquire Warlock level 10 before selecting its permanent energy resistance types",
            ));
        }
        if after
            .warlock_energy_resistance
            .is_some_and(|choices| !valid_energy_choices(&choices))
        {
            return Err(EngineError::invalid_input(
                "Warlock energy resistance requires two different types: acid, cold, electricity, fire or sonic",
            ));
        }
        Ok(())
    }

    pub fn record_nonlethal_wounds(
        &self,
        d: &CharacterDraft,
        target: &str,
        amount: u32,
        eligible: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        self.record_nonlethal_healing_eligibility(d, target, amount, eligible, eligible, source)
    }

    pub fn record_nonlethal_healing_eligibility(
        &self,
        d: &CharacterDraft,
        target: &str,
        amount: u32,
        eligible: u32,
        magical_eligible: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if amount > 1000000
            || eligible > amount
            || source.trim().is_empty()
            || source.len() > 1000
            || !d.class_play.scene.actors.contains_key(target)
            || !d.class_play.scene.health.contains_key(target)
        {
            return Err(EngineError::invalid_input(
                "Record a registered recipient's bounded nonlethal total, eligible subset and source",
            ));
        }
        if magical_eligible < eligible || magical_eligible > amount {
            return Err(EngineError::invalid_input(
                "Magically healable nonlethal wounds must include the fast-healable subset and cannot exceed total wounds; unusual inverse restrictions need source-specific handling",
            ));
        }
        if amount > 0
            && crate::combat::immune(
                &d.class_play,
                target,
                pcgen_core::class_play::BodyImmunity::NonlethalDamage,
            )
        {
            return Err(EngineError::rule_failure(
                "Recipient is immune to nonlethal damage",
            ));
        }
        let mut state = d.class_play.clone();
        state.scene.nonlethal_wounds.insert(
            target.into(),
            pcgen_core::class_play::NonlethalWounds {
                magical_healing_eligible: Some(magical_eligible),
                amount,
                fast_healing_eligible: eligible,
                source: source.trim().into(),
            },
        );
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "{target}: sourced current nonlethal damage {amount}, fast-healing eligible {eligible}, magically healable {magical_eligible}. Fast-healable wounds are included in the magical subset. No lethal HP are changed; native condition queries derive unconsciousness/staggering from current HP. External damage and direct actor-flag consumers require separate integration."
            )],
        )
    }

    pub fn attempt_warlock_imbue_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::warlock::ImbueSpellRequest,
    ) -> EngineResult<CharacterDraft> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if d.level_in_class("Warlock") < 12
            || d.class_play.combat.tactics.warlock_supernatural_suppressed
        {
            return Err(EngineError::rule_failure(
                "Require unsuppressed Warlock 12 Imbue Item",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self before crafting"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure(
                "The Warlock cannot perform crafting work",
            ));
        }
        if request.project.trim().is_empty()
            || request.project.len() > 200
            || request.spell_level > 9
            || d.warlock_imbue_item.attempts.len() >= 10000
        {
            return Err(EngineError::invalid_input(
                "Supply a bounded crafting project and spell level 0-9",
            ));
        }
        let feats = [
            "Brew Potion",
            "Craft Magic Arms and Armor",
            "Craft Rod",
            "Craft Staff",
            "Craft Wand",
            "Craft Wondrous Item",
            "Forge Ring",
            "Scribe Scroll",
        ];
        let feat = feats
            .iter()
            .find(|name| name.eq_ignore_ascii_case(&request.creation_feat))
            .ok_or_else(|| {
                EngineError::invalid_input("Select the corresponding supported item creation feat")
            })?;
        if !self.pack().entities.iter().any(|entity| {
            entity.category == pcgen_core::EntityCategory::Feat
                && entity.name.eq_ignore_ascii_case(feat)
                && crate::effects::ability_matches_draft(self.pack(), d, entity)
        }) {
            return Err(EngineError::rule_failure(
                "Acquire the corresponding item creation feat; Imbue Item does not waive it",
            ));
        }
        if d.warlock_imbue_item.attempts.iter().any(|attempt| {
            attempt.project == request.project && !attempt.creation_feat.eq_ignore_ascii_case(feat)
        }) {
            return Err(EngineError::rule_failure(
                "A crafting project cannot change its corresponding creation feat",
            ));
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.id.eq_ignore_ascii_case(&request.spell)
                    || spell.name.eq_ignore_ascii_case(&request.spell)
            })
            .ok_or_else(|| EngineError::invalid_input("Unknown required crafting spell"))?;
        let required_power = if request.divine {
            pcgen_core::SpellPowerType::Divine
        } else {
            pcgen_core::SpellPowerType::Arcane
        };
        let sourced_level = spell.class_levels.iter().any(|(track, spell_level)| {
            *spell_level == request.spell_level
                && self.pack().classes.values().any(|class| {
                    class.id.eq_ignore_ascii_case(track) && class.spell_power == required_power
                })
        });
        if !sourced_level {
            return Err(EngineError::rule_failure(
                "Imbue Item requires the selected spell level and arcane/divine type to match a loaded class spell list; unsupported domain or external lists need explicit source integration",
            ));
        }
        let level = d.total_level();
        let failed_level = d
            .warlock_imbue_item
            .failed_at_level
            .iter()
            .filter(|(id, _)| id.eq_ignore_ascii_case(&spell.id))
            .map(|(_, failed)| *failed)
            .chain(
                d.warlock_imbue_item
                    .attempts
                    .iter()
                    .filter(|attempt| {
                        !attempt.succeeded && attempt.spell.eq_ignore_ascii_case(&spell.id)
                    })
                    .map(|attempt| attempt.character_level),
            )
            .max();
        if failed_level.is_some_and(|failed| level <= failed) {
            return Err(EngineError::rule_failure(
                "A failed Imbue Item check for this spell cannot be retried until a new character level is gained, even on another project",
            ));
        }
        if d.warlock_imbue_item.attempts.iter().any(|attempt| {
            attempt.project == request.project
                && attempt.spell.eq_ignore_ascii_case(&spell.id)
                && attempt.succeeded
        }) {
            return Err(EngineError::rule_failure(
                "This project's spell prerequisite is already substituted",
            ));
        }
        let total = self
            .skill_check_total(d, "Use Magic Device", request.die, true)
            .map_err(EngineError::from_legacy)?;
        let dc = (if request.divine { 25 } else { 15 }) + i64::from(request.spell_level);
        let succeeded = total >= dc;
        let mut result = d.clone();
        result
            .warlock_imbue_item
            .attempts
            .push(pcgen_core::warlock::ImbueSpellAttempt {
                project: request.project.clone(),
                creation_feat: (*feat).into(),
                spell: spell.id.clone(),
                spell_level: request.spell_level,
                divine: request.divine,
                character_level: level,
                total,
                dc,
                succeeded,
            });
        if !succeeded {
            result
                .warlock_imbue_item
                .failed_at_level
                .insert(spell.id.clone(), level);
        }
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }

    pub fn activate_warlock_resilience(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let level = d.level_in_class("Warlock");
        if level < 8 || d.class_play.combat.tactics.warlock_supernatural_suppressed {
            return Err(EngineError::rule_failure(
                "Require unsuppressed Warlock 8 Fiendish Resilience",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || ["dazed", "stunned", "paralyzed"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "The Warlock cannot activate Fiendish Resilience",
            ));
        }
        if !matches!(
            actor.body,
            pcgen_core::class_play::TargetBody::Living | pcgen_core::class_play::TargetBody::Undead
        ) || !d.class_play.scene.health.contains_key("self")
        {
            return Err(EngineError::missing_evidence(
                "Initialize supported living/undead encounter HP before activation",
            ));
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| {
                EngineError::rule_failure("Track the actual own turn for this free action")
            })?
            .turn;
        if d.class_play
            .scene
            .resources
            .daily
            .get("warlock_fiendish_resilience")
            .copied()
            .unwrap_or(0)
            > 0
        {
            return Err(EngineError::rule_failure(
                "Fiendish Resilience has already been used today",
            ));
        }
        let mut state = d.class_play.clone();
        crate::dragon_vitality::end_commune(
            &mut state,
            "Fiendish Resilience activation interrupted the commune",
        );
        state
            .scene
            .resources
            .daily
            .insert("warlock_fiendish_resilience".into(), 1);
        let effective = crate::warlock_skill_invocations::effective_invocation_level(d);
        let rate = if effective >= 18 {
            5
        } else if effective >= 13 {
            2
        } else {
            1
        };
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(120)
            .ok_or_else(|| EngineError::overflow("Resilience expiration overflow"))?;
        state.combat.tactics.warlock_resilience = Some(pcgen_core::tactics::WarlockResilience {
            expires,
            fast_healing: rate,
            last_turn: turn,
        });
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Fiendish Resilience activated as a free action: daily use spent, fast healing {rate} until second {expires}. Resolve healing once at each subsequent actual own-turn start; no retroactive healing is granted."
            )],
        )
    }

    /// Activate Fiendish Resilience while checking and spending its canonical Table 2 daily pool
    /// and starting its Table 3 clock in `EncounterLedger` alongside `ClassPlay`.
    pub fn activate_warlock_resilience_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &pcgen_core::encounter_ledger::EncounterLedger,
    ) -> EngineResult<crate::warlock_blast::WarlockBlastLedgerOutcome> {
        let mut synced = ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut synced,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let resilience_pool =
            pcgen_core::mechanisms::PoolId::new(crate::warlock_blast::WARLOCK_RESILIENCE_POOL_ID);
        if crate::primitives::pool::ledger_pool_counter(&synced, &self_actor, &resilience_pool, 1)
            .remaining()
            == 0
        {
            return Err(EngineError::rule_failure(
                "Fiendish Resilience has already been used today",
            ));
        }
        let play = self.activate_warlock_resilience(d)?;
        crate::warlock_blast::sync_warlock_blast_to_ledger(&play.state, &mut synced)?;
        Ok(crate::warlock_blast::WarlockBlastLedgerOutcome {
            play,
            ledger: synced,
        })
    }

    pub fn resolve_warlock_resilience_turn(
        &self,
        d: &CharacterDraft,
        eligible_hit_point_loss: u32,
    ) -> EngineResult<PlayResult> {
        let effect = d
            .class_play
            .combat
            .tactics
            .warlock_resilience
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No Fiendish Resilience activation"))?;
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| {
                EngineError::rule_failure("Begin the actual own turn before resolving fast healing")
            })?
            .turn;
        if turn <= effect.last_turn {
            return Err(EngineError::rule_failure(
                "This actual turn has already been accounted for by Fiendish Resilience",
            ));
        }
        if d.class_play.combat.tactics.own_standard_action_turn == Some(turn)
            || d.class_play
                .combat
                .tactics
                .own_move_actions
                .is_some_and(|(id, count)| id == turn && count > 0)
            || d.class_play.combat.tactics.lowered_spell_resistance_turn == Some(turn)
            || d.class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|ledger| ledger.swift_used)
            || crate::native_charge::active(&d.class_play)
            || d.class_play
                .combat
                .tactics
                .running_defense
                .is_some_and(|(id, _)| id == turn)
        {
            return Err(EngineError::rule_failure(
                "Resolve start-of-turn Fiendish Resilience before taking this turn's recorded actions; it cannot heal injuries acquired later in the same turn",
            ));
        }
        let hp = d
            .class_play
            .scene
            .health
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Self HP unavailable"))?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead {
            return Err(EngineError::rule_failure(
                "Fast healing cannot restore a dead or destroyed creature",
            ));
        }
        if !matches!(
            actor.body,
            pcgen_core::class_play::TargetBody::Living | pcgen_core::class_play::TargetBody::Undead
        ) {
            return Err(EngineError::rule_failure(
                "Fiendish Resilience requires supported living/undead HP at healing time; a changed construct or object body needs its own healing rule",
            ));
        }
        let missing = hp
            .maximum
            .checked_sub(hp.current)
            .ok_or_else(|| EngineError::overflow("HP deficit overflow"))?
            .max(0);
        if i64::from(eligible_hit_point_loss) > missing {
            return Err(EngineError::invalid_input(
                "Eligible fast-healing wounds cannot exceed current missing HP",
            ));
        }
        let active = effect.expires > d.class_play.scene.encounter.seconds
            && !d.class_play.combat.tactics.warlock_supernatural_suppressed
            && d.level_in_class("Warlock") >= 8;
        let budget = if active { effect.fast_healing } else { 0 };
        let nonlethal = d
            .class_play
            .scene
            .nonlethal_wounds
            .get("self")
            .map_or(0, |wounds| wounds.amount);
        let eligible_nonlethal = d
            .class_play
            .scene
            .nonlethal_wounds
            .get("self")
            .map_or(0, |wounds| wounds.fast_healing_eligible.min(wounds.amount));
        let nonlethal_healed = budget.min(eligible_nonlethal);
        // Ineligible nonlethal damage cannot be bypassed to heal lethal wounds.
        let amount = if nonlethal > nonlethal_healed {
            0
        } else {
            (budget - nonlethal_healed).min(eligible_hit_point_loss)
        };
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .warlock_resilience
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Resilience state unavailable"))?
            .last_turn = turn;
        crate::dragon_aura::refresh(&mut state);
        if let Some(wounds) = state.scene.nonlethal_wounds.get_mut("self") {
            wounds.amount -= nonlethal_healed;
            wounds.fast_healing_eligible = wounds
                .fast_healing_eligible
                .saturating_sub(nonlethal_healed);
            if let Some(eligible) = wounds.magical_healing_eligible.as_mut() {
                *eligible = eligible.saturating_sub(nonlethal_healed);
            }
        }
        let mut facts = vec![format!(
            "Fiendish Resilience turn {turn}: active {active}, eligible lethal wounds {eligible_hit_point_loss}; nonlethal healed first {nonlethal_healed}, remaining {}, lethal healing budget {amount}. Exclude starvation, thirst and suffocation; body parts do not regrow. Native nonlethal condition queries update from current wounds and HP; independent unconsciousness sources remain.",
            nonlethal - nonlethal_healed
        )];
        if amount > 0 {
            crate::encounter_health::apply_healing(
                &mut state,
                "self",
                i64::from(amount),
                false,
                &mut facts,
            )?;
        }
        crate::primitives::sla::finish_checked(state, active, facts)
    }

    pub fn select_warlock_energy_resistance(
        &self,
        d: &CharacterDraft,
        energies: [pcgen_core::magic::Energy; 2],
    ) -> EngineResult<CharacterDraft> {
        use pcgen_core::magic::Energy;
        if d.level_in_class("Warlock") < 10 {
            return Err(EngineError::rule_failure(
                "Warlock energy resistance is acquired at class level 10",
            ));
        }
        if d.warlock_energy_resistance.is_some() {
            return Err(EngineError::rule_failure(
                "Warlock energy types are permanent and cannot be reselected",
            ));
        }
        let allowed = [
            Energy::Acid,
            Energy::Cold,
            Energy::Electricity,
            Energy::Fire,
            Energy::Sonic,
        ];
        if energies[0] == energies[1] || energies.iter().any(|energy| !allowed.contains(energy)) {
            return Err(EngineError::invalid_input(
                "Select two different types: acid, cold, electricity, fire or sonic",
            ));
        }
        let mut result = d.clone();
        result.warlock_energy_resistance = Some(energies);
        Ok(result)
    }

    pub fn record_warlock_supernatural_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        if d.level_in_class("Warlock") == 0 {
            return Err(EngineError::rule_failure(
                "Acquire Warlock before recording its supernatural suppression",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.warlock_supernatural_suppressed = suppressed;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Warlock supernatural suppression recorded: {suppressed}. Native cold-iron damage reduction follows this state; extraordinary Deceive Item is unaffected. This is a supplied suppression fact, not automatic antimagic area detection."
            )],
        )
    }
}
pub(crate) fn add_energy_resistance(
    d: &CharacterDraft,
    protections: &mut pcgen_core::class_play::Protections,
) {
    let level = d.level_in_class("Warlock");
    if level < 10 || d.class_play.combat.tactics.warlock_supernatural_suppressed {
        return;
    }
    if let Some(energies) = d.warlock_energy_resistance.filter(valid_energy_choices) {
        let effective = crate::warlock_skill_invocations::effective_invocation_level(d);
        let amount = if effective >= 20 { 10 } else { 5 };
        for energy in energies {
            let existing = protections.resistance.entry(energy).or_insert(0);
            *existing = (*existing).max(amount);
        }
    }
}
