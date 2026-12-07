//! Complete Adventurer pp.15-16: Spellgrace is conditional competence vs spells.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::EffectOrigin, magic::SaveKind};

pub(crate) use pcgen_engine_core::play_queries::spellthief::{
    cursed_blow_penalty, sneak_attack_dice,
};

impl Engine {
    pub fn select_spellthief_trickster(
        &self,
        d: &CharacterDraft,
        replacements_confirmed: bool,
    ) -> EngineResult<CharacterDraft> {
        use pcgen_core::spelltheft::SpellthiefSubstitution;
        if !replacements_confirmed
            || d.build_history.is_some()
            || d.total_level() != 1
            || d.level_in_class("Spellthief") != 1
        {
            return Err(EngineError::rule_failure(
                "Select Trickster during first-character-level creation; historical or later multiclass acquisition needs its own advancement path",
            ));
        }
        if d.skills.values().any(|ranks| *ranks != 0.0)
            || !d.spells.is_empty()
            || !d.preparations.is_empty()
            || !d.class_play.scene.cast_effects.is_empty()
        {
            return Err(EngineError::rule_failure(
                "Select Trickster before assigning skill ranks, learning spells or recording casting",
            ));
        }
        if d.spellthief_substitutions
            .iter()
            .any(|option| option.conflicts_with(SpellthiefSubstitution::Trickster))
        {
            return Err(EngineError::rule_failure(
                "Trickster conflicts with Spellskill or Cursed Blow",
            ));
        }
        let mut updated = d.clone();
        if !updated
            .spellthief_substitutions
            .insert(SpellthiefSubstitution::Trickster)
        {
            return Err(EngineError::rule_failure("Trickster is already selected"));
        }
        let class = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case("Spellthief"))
            .ok_or_else(|| EngineError::rule_data("Native Spellthief class unavailable"))?;
        self.spellthief_casting_projection(&updated, class)?;
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }

    /// Ordinary edits cannot silently restore features surrendered to a substitution.
    /// Retraining and historical acquisition require their own source-aware path.
    pub fn require_spellthief_substitution_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if !before
            .spellthief_substitutions
            .is_subset(&after.spellthief_substitutions)
        {
            return Err(EngineError::rule_failure(
                "Retain acquired Spellthief substitutions; removing a replacement requires an explicit retraining path",
            ));
        }
        for option in &after.spellthief_substitutions {
            if after
                .spellthief_substitutions
                .iter()
                .any(|other| option.conflicts_with(*other))
            {
                return Err(EngineError::rule_failure(
                    "Selected Spellthief substitutions replace the same class feature",
                ));
            }
        }
        Ok(())
    }

    pub fn select_spellthief_hamper_magic(
        &self,
        d: &CharacterDraft,
        replacement_at_three_confirmed: bool,
    ) -> EngineResult<CharacterDraft> {
        if d.build_history.is_some() {
            return Err(EngineError::missing_evidence(
                "Historical Hamper Magic selection requires advancement-history integration",
            ));
        }
        if d.level_in_class("Spellthief") < 3 || !replacement_at_three_confirmed {
            return Err(EngineError::rule_failure(
                "Confirm the level-3 Hamper Magic replacement of energy-resistance theft and level-5 SLA theft",
            ));
        }
        let mut updated = d.clone();
        if !updated
            .spellthief_substitutions
            .insert(pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            return Err(EngineError::rule_failure(
                "Hamper Magic is already selected",
            ));
        }
        updated.class_play.combat.tactics.steal_energy_attack = None;
        updated.class_play.combat.tactics.steal_sla_attack = None;
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }

    pub fn hamper_magic_blocks_supernatural(&self, d: &CharacterDraft, target: &str) -> bool {
        supernatural_use_blocked(&d.class_play, target)
    }

    pub fn queue_hamper_magic_attack(
        &self,
        d: &CharacterDraft,
        request: pcgen_core::spelltheft::HamperMagicAttack,
    ) -> EngineResult<PlayResult> {
        if d.level_in_class("Spellthief") < 3
            || !d
                .spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            return Err(EngineError::rule_failure(
                "Acquire the level-3 Hamper Magic substitution first",
            ));
        }
        if d.class_play.martial_stealth.hamper_magic_attack.is_some() {
            return Err(EngineError::rule_failure(
                "Resolve the previous Hamper Magic declaration",
            ));
        }
        self.effective_save_bonus(d, &request.target, pcgen_core::magic::SaveKind::Will)?;
        if request.dice_forgone == 0
            || !(1..=20).contains(&request.will_die)
            || request.adjudication.trim().is_empty()
            || request.adjudication.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Supply at least one forgone die, a Will d20, and externally resolved ability-type/SR interactions",
            ));
        }
        if d.class_play
            .martial_stealth
            .hampered_magic
            .get(&request.target)
            .is_some_and(|effect| effect.expires > d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::needs_ruling(
                "Overlapping Hamper Magic applications require external adjudication; this path does not invent stacking",
            ));
        }
        let sneak = d
            .class_play
            .combat
            .tactics
            .rogue_sneak_attack
            .as_ref()
            .filter(|sneak| sneak.target == request.target)
            .ok_or_else(|| {
                EngineError::rule_failure("Queue Sneak Attack against the same target first")
            })?;
        if crate::rogue_strike::sneak_damage(d, sneak)? <= 0
            || request.dice_forgone as usize > sneak.dice.len()
        {
            return Err(EngineError::rule_failure(
                "Hamper Magic requires sufficient qualified Sneak Attack dice",
            ));
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.hamper_magic_attack = Some(request);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Hamper Magic declared for the next native weapon attack. A miss or another target consumes the declaration; qualifying hits forgo distinct Sneak Attack dice after other substitutions.".into()],
        )
    }

    pub fn select_spellthief_spellskill(
        &self,
        d: &CharacterDraft,
        replacement_at_four_confirmed: bool,
    ) -> EngineResult<CharacterDraft> {
        use pcgen_core::spelltheft::SpellthiefSubstitution;
        if d.build_history.is_some() {
            return Err(EngineError::missing_evidence(
                "Record historical Spellskill acquisition through advancement history before selecting a current configuration",
            ));
        }
        if d.level_in_class("Spellthief") < 4 || !replacement_at_four_confirmed {
            return Err(EngineError::rule_failure(
                "Spellskill replaces Spellthief casting at class level 4; confirm that acquisition choice",
            ));
        }
        if d.spellthief_substitutions
            .iter()
            .any(|option| option.conflicts_with(SpellthiefSubstitution::Spellskill))
        {
            return Err(EngineError::rule_failure(
                "Spellskill conflicts with Trickster's replacement of the same casting progression",
            ));
        }
        let mut updated = d.clone();
        if !updated
            .spellthief_substitutions
            .insert(SpellthiefSubstitution::Spellskill)
        {
            return Err(EngineError::rule_failure("Spellskill is already selected"));
        }
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }

    /// Records an externally adjudicated activation; action type is not invented.
    /// Selection UI and acquisition-history validation remain separate boundaries.
    pub fn record_spellskill_activation(
        &self,
        d: &CharacterDraft,
        pair: pcgen_core::spelltheft::SpellskillPair,
        source: &str,
    ) -> EngineResult<PlayResult> {
        self.record_spellskill_activation_with_action(
            d,
            pair,
            pcgen_core::spelltheft::SpellskillActivationAction::ExternallyResolved,
            source,
            true,
        )
    }

    pub fn spelleater_available(&self, d: &CharacterDraft) -> bool {
        d.level_in_class("Spellthief") >= 7
            && d.spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater)
    }

    /// A declaration reserves no resource. Its actual successful theft must
    /// recheck the swift action and the selected energy before committing.
    pub(crate) fn require_spelleater_consumption(
        &self,
        d: &CharacterDraft,
        spell_like: bool,
        mode: &pcgen_core::spelltheft::SpelleaterConsumption,
    ) -> EngineResult<()> {
        use pcgen_core::spelltheft::SpelleaterConsumption;
        if !self.spelleater_available(d) {
            return Err(EngineError::rule_failure(
                "Immediate consumption requires the acquired level-7 Spelleater substitution",
            ));
        }
        if !matches!(mode, SpelleaterConsumption::Healing)
            && (spell_like || d.level_in_class("Spellthief") < 12)
        {
            return Err(EngineError::rule_failure(
                "Advanced Spelleater consumption requires Spellthief 12 and a stolen spell, not an SLA",
            ));
        }
        if let SpelleaterConsumption::Restoration {
            drained_ability,
            other_components_resolved,
        } = mode
        {
            if !other_components_resolved {
                return Err(EngineError::needs_ruling(
                    "Resolve Restoration's unrecognized magical penalties and experience-level components before declaring consumption",
                ));
            }
            if drained_ability.as_deref().is_some_and(|ability| {
                !matches!(ability, "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA")
            }) {
                return Err(EngineError::invalid_input(
                    "Choose a standard ability for Restoration drain recovery",
                ));
            }
        }
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let mut available = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut available).map_err(EngineError::from_legacy)
    }

    /// Shared by stored energy and an atomic successful theft/consumption.
    pub fn consume_spelleater(
        &self,
        d: &CharacterDraft,
        id: &str,
        spell_like: bool,
        mode: &pcgen_core::spelltheft::SpelleaterConsumption,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::spelltheft::{SpelleaterConsumption, SpelleaterRemedy};
        self.require_spelleater_consumption(d, spell_like, mode)?;
        match mode {
            SpelleaterConsumption::Healing => self.consume_spelleater_healing(d, id, spell_like),
            SpelleaterConsumption::NeutralizePoison => {
                self.consume_spelleater_remedy(d, id, SpelleaterRemedy::NeutralizePoison)
            }
            SpelleaterConsumption::RemoveDisease => {
                self.consume_spelleater_remedy(d, id, SpelleaterRemedy::RemoveDisease)
            }
            SpelleaterConsumption::Restoration {
                drained_ability,
                other_components_resolved,
            } => self.consume_spelleater_restoration(
                d,
                id,
                drained_ability.as_deref(),
                *other_components_resolved,
            ),
        }
    }

    pub fn select_spellthief_cursed_blow(
        &self,
        d: &CharacterDraft,
        replacement_confirmed: bool,
    ) -> EngineResult<CharacterDraft> {
        use pcgen_core::spelltheft::SpellthiefSubstitution;
        if d.build_history.is_some() {
            return Err(EngineError::missing_evidence(
                "Historical Cursed Blow selection requires advancement-history integration",
            ));
        }
        if d.level_in_class("Spellthief") < 5 || !replacement_confirmed {
            return Err(EngineError::rule_failure(
                "Cursed Blow replaces the level-5 Sneak Attack increase; explicitly confirm that replacement",
            ));
        }
        if d.spellthief_substitutions
            .iter()
            .any(|option| option.conflicts_with(SpellthiefSubstitution::CursedBlow))
        {
            return Err(EngineError::rule_failure(
                "Cursed Blow conflicts with Trickster's replacement of Sneak Attack growth",
            ));
        }
        if d.class_play.combat.tactics.rogue_sneak_attack.is_some() {
            return Err(EngineError::rule_failure(
                "Resolve or clear the queued Sneak Attack before changing its available dice",
            ));
        }
        let mut result = d.clone();
        if !result
            .spellthief_substitutions
            .insert(SpellthiefSubstitution::CursedBlow)
        {
            return Err(EngineError::rule_failure("Cursed Blow is already selected"));
        }
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }

    pub fn select_spellthief_spelleater(
        &self,
        d: &CharacterDraft,
        replacement_confirmed: bool,
    ) -> EngineResult<CharacterDraft> {
        if d.build_history.is_some() {
            return Err(EngineError::missing_evidence(
                "Historical Spelleater selection requires advancement-history integration",
            ));
        }
        if d.level_in_class("Spellthief") < 7 || !replacement_confirmed {
            return Err(EngineError::rule_failure(
                "Spelleater is a level-7 replacement for Absorb Spell; explicitly select that replacement",
            ));
        }
        let mut result = d.clone();
        if !result
            .spellthief_substitutions
            .insert(pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater)
        {
            return Err(EngineError::rule_failure("Spelleater is already selected"));
        }
        result.class_play.combat.tactics.immediate_absorption = None;
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }

    fn spend_spelleater_energy(
        &self,
        d: &CharacterDraft,
        id: &str,
        spell_like: bool,
        advanced: bool,
    ) -> EngineResult<(pcgen_core::class_play::ClassPlay, u32)> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !self.spelleater_available(d) {
            return Err(EngineError::rule_failure(
                "Select the level-7 Spelleater substitution first",
            ));
        }
        if advanced && (d.level_in_class("Spellthief") < 12 || spell_like) {
            return Err(EngineError::rule_failure(
                "Advanced Spelleater remedies require Spellthief 12 and a stolen spell, not an SLA",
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
            || ["dazed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "The Spellthief cannot consume stolen energy",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let level = if spell_like {
            let stored = d
                .class_play
                .combat
                .tactics
                .stolen_spell_like
                .get(id)
                .ok_or_else(|| EngineError::invalid_input("Select a stored stolen SLA"))?;
            if stored.expires <= now {
                return Err(EngineError::rule_failure("The stolen SLA has expired"));
            }
            stored.ability.spell_level
        } else {
            let stored = d
                .class_play
                .combat
                .tactics
                .stolen_spells
                .get(id)
                .ok_or_else(|| EngineError::invalid_input("Select a stored stolen spell"))?;
            if stored.expires <= now {
                return Err(EngineError::rule_failure("The stolen spell has expired"));
            }
            stored.spell.level
        };
        if advanced && level < 5 {
            return Err(EngineError::rule_failure(
                "Advanced Spelleater remedies consume a stolen spell of level 5 or higher",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state).map_err(EngineError::from_legacy)?;
        if spell_like {
            state.combat.tactics.stolen_spell_like.remove(id);
        } else {
            state.combat.tactics.stolen_spells.remove(id);
        }
        if state
            .combat
            .tactics
            .immediate_absorption
            .as_ref()
            .is_some_and(|window| window.spell_id == id)
        {
            state.combat.tactics.immediate_absorption = None;
        }
        Ok((state, level))
    }

    pub fn consume_spelleater_healing(
        &self,
        d: &CharacterDraft,
        id: &str,
        spell_like: bool,
    ) -> EngineResult<PlayResult> {
        let (mut state, level) = self.spend_spelleater_energy(d, id, spell_like, false)?;
        let amount = i64::from(level) * 2;
        let mut facts = vec![format!(
            "Spelleater consumed stored {} {id} at spell level {level}: swift action spent, healing {amount}. No new source-owner use, own spell slot, casting component or XP cost is charged.",
            if spell_like { "SLA" } else { "spell" }
        )];
        crate::encounter_health::apply_magical_healing(
            &mut state, "self", amount, false, &mut facts,
        )?;
        crate::primitives::sla::finish_checked(state, true, facts)
    }

    /// Native Restoration recovery components. Unrecognized penalty sources and
    /// historical experience-level restoration require external resolution first.
    pub fn consume_spelleater_restoration(
        &self,
        d: &CharacterDraft,
        id: &str,
        drained_ability: Option<&str>,
        other_components_resolved: bool,
    ) -> EngineResult<PlayResult> {
        if !other_components_resolved {
            return Err(EngineError::needs_ruling(
                "Resolve Restoration's unrecognized magical penalties and experience-level components before recording native recovery",
            ));
        }
        let actor = d
            .class_play
            .divine
            .necromancy
            .actors
            .get("self")
            .ok_or_else(|| {
                EngineError::missing_evidence("Register self ability scores before Restoration")
            })?;
        if actor.permanent_levels_lost > 0 || actor.needs_level_rebuild {
            return Err(EngineError::missing_evidence(
                "Restoration of drained experience levels requires advancement-history recovery before this native component path",
            ));
        }
        let damage = actor
            .damage
            .iter()
            .filter(|(_, amount)| **amount > 0)
            .map(|(ability, amount)| (ability.clone(), *amount))
            .collect();
        let mut drain = std::collections::BTreeMap::new();
        if let Some(ability) = drained_ability {
            if !matches!(ability, "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA") {
                return Err(EngineError::invalid_input(
                    "Select one standard ability for Restoration drain recovery",
                ));
            }
            let amount = actor
                .drain
                .get(ability)
                .copied()
                .filter(|amount| *amount > 0)
                .ok_or_else(|| {
                    EngineError::rule_failure("No permanent drain on the selected ability")
                })?;
            drain.insert(ability.into(), amount);
        } else if actor.drain.values().any(|amount| *amount > 0) {
            return Err(EngineError::invalid_input(
                "Choose the one drained ability to restore",
            ));
        }
        let (mut state, level) = self.spend_spelleater_energy(d, id, false, true)?;
        let mut facts = vec![format!(
            "Spelleater consumed level-{level} stolen spell {id} for Restoration on self: one swift action. Unrecognized magical penalties and experience-level recovery were resolved separately or absent; no HP-healing mode or second resource payment."
        )];
        let sources: std::collections::BTreeSet<String> = state
            .combat
            .combat_state
            .effects
            .values()
            .filter(|effect| {
                effect.target == "self"
                    && effect.expires > state.scene.encounter.seconds
                    && state
                        .scene
                        .cast_effects
                        .get(&effect.casting)
                        .is_some_and(|cast| {
                            !crate::spellthief_effect::ordinary_dispel_immune(&cast.spell)
                        })
                    && match &effect.condition {
                        pcgen_core::combat::SpellCondition::RayStrengthPenalty { amount } => {
                            *amount > 0
                        }
                        pcgen_core::combat::SpellCondition::HellrimeDexterity => true,
                        pcgen_core::combat::SpellCondition::AbilityPenalty {
                            abilities,
                            amount,
                            ..
                        } => {
                            *amount > 0
                                && abilities.iter().any(|ability| {
                                    matches!(
                                        ability.as_str(),
                                        "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA"
                                    )
                                })
                        }
                        pcgen_core::combat::SpellCondition::Fatigued => true,
                        _ => false,
                    }
            })
            .map(|effect| effect.casting.clone())
            .collect();
        for casting in &sources {
            crate::spellthief_effect::end_source_target_effects(&mut state, casting, "self");
        }
        facts.push(format!(
            "Restoration ended {} registered spell/SLA sources causing native ability penalties or magical fatigue on self; other recipients remain unaffected.",
            sources.len()
        ));
        facts.push("Bestow Curse, Mark of Justice and Geas-family penalty sources retain their own removal requirements; Restoration does not remove those sources.".into());
        crate::ability_damage::restore(&mut state, "self", &damage, &mut facts)?;
        crate::ability_damage::restore_drain(&mut state, "self", &drain, &mut facts)?;
        crate::necromancy::restore_negative_levels(&mut state, "self", &mut facts)
            .map_err(EngineError::from_legacy)?;
        state.scene.encounter.fatigued = false;
        state.combat.combat_state.effects.retain(|_, effect| {
            effect.target != "self"
                || !matches!(
                    effect.condition,
                    pcgen_core::combat::SpellCondition::Fatigued
                )
        });
        state.scene.encounter.conditions.retain(|condition| {
            condition.target != "self"
                || !matches!(condition.name.as_str(), "fatigued" | "exhausted")
        });
        facts.push("Restored all recorded temporary ability damage, all drain from the selected ability, native negative levels, fatigue and exhaustion. Other abilities' permanent drain remains.".into());
        crate::primitives::sla::finish_checked(state, true, facts)
    }

    pub fn consume_spelleater_remedy(
        &self,
        d: &CharacterDraft,
        id: &str,
        remedy: pcgen_core::spelltheft::SpelleaterRemedy,
    ) -> EngineResult<PlayResult> {
        let (mut state, level) = self.spend_spelleater_energy(d, id, false, true)?;
        let caster_level = d.level_in_class("Spellthief");
        let mut facts = vec![format!(
            "Spelleater consumed stolen spell {id}, level {level}, for {remedy:?} on self at Spellthief caster level {caster_level}. One swift action; no simultaneous HP-healing mode or second resource payment."
        )];
        match remedy {
            pcgen_core::spelltheft::SpelleaterRemedy::NeutralizePoison => {
                let started = state.scene.encounter.seconds;
                let expires = started
                    .checked_add(u64::from(caster_level) * 600)
                    .ok_or_else(|| EngineError::overflow("Neutralize Poison duration overflow"))?;
                state.combat.tactics.neutralized_poison_protections.push(
                    pcgen_core::tactics::NeutralizedPoisonProtection {
                        target: "self".into(),
                        source: format!("Spelleater:{id}"),
                        started,
                        expires,
                    },
                );
                let mut closed = 0;
                let tactics = &mut state.combat.tactics;
                for (index, exposure) in tactics.poison_exposures.iter().enumerate() {
                    if exposure.target != "self" {
                        continue;
                    }
                    let progress = tactics.poison_progress.entry(index).or_default();
                    if !progress.initial_resolved || !progress.secondary_resolved {
                        closed += 1;
                    }
                    progress.initial_resolved = true;
                    progress.secondary_resolved = true;
                }
                state.scene.encounter.conditions.retain(|condition| {
                    !(condition.target == "self" && condition.name == "poisoned")
                });
                let ended = crate::poison_use::end_temporary_effects(&mut state, "self");
                let stench_sources = state
                    .combat
                    .combat_state
                    .stench
                    .values()
                    .map(|aura| aura.casting.clone())
                    .collect::<std::collections::BTreeSet<_>>();
                let before = state.combat.combat_state.effects.len();
                state.combat.combat_state.effects.retain(|_, effect| {
                    !(effect.target == "self"
                        && effect.name == "Ghoul Touch stench"
                        && matches!(
                            effect.condition,
                            pcgen_core::combat::SpellCondition::Sickened
                        )
                        && stench_sources.contains(&effect.casting))
                });
                let stench_ended = before - state.combat.combat_state.effects.len();
                facts.push(format!(
                    "Neutralize Poison removed {stench_ended} native Ghoul Touch stench sickening effects on self. Separate paralysis and unrelated sickening remain."
                ));
                facts.push(format!(
                    "Neutralize Poison ended {ended} source-bound temporary poison conditions; unrelated conditions and instantaneous losses remain."
                ));
                facts.push(format!(
                    "Neutralized {closed} current self poison exposures, preserving their record indices. Poison exposures from second {started} until {expires} are permanently ineffective, even if resolved later. Existing instantaneous damage is not restored."
                ));
            }
            pcgen_core::spelltheft::SpelleaterRemedy::RemoveDisease => {
                let blocked = state
                    .scene
                    .disease_cure_blocks
                    .get("self")
                    .cloned()
                    .unwrap_or_default();
                let before = state.divine.necromancy.diseases.len();
                for case in state
                    .divine
                    .necromancy
                    .diseases
                    .iter()
                    .filter(|case| case.target == "self")
                {
                    if let Some(minimum) = &case.remove_disease_minimum {
                        if minimum.caster_level == 0 || minimum.source.trim().is_empty() {
                            return Err(EngineError::missing_evidence(
                                "Disease cure minimum lacks valid source evidence",
                            ));
                        }
                        facts.push(format!(
                            "{}: Remove Disease requires CL {}; Spelleater CL {caster_level}; source {}",
                            case.rule.name, minimum.caster_level, minimum.source
                        ));
                    }
                }
                state.divine.necromancy.diseases.retain(|case| {
                    case.target != "self"
                        || blocked
                            .iter()
                            .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
                        || case
                            .remove_disease_minimum
                            .as_ref()
                            .is_some_and(|minimum| caster_level < minimum.caster_level)
                });
                let remaining = state
                    .divine
                    .necromancy
                    .diseases
                    .iter()
                    .filter(|case| case.target == "self")
                    .count();
                if remaining == 0 {
                    state.scene.encounter.conditions.retain(|condition| {
                        !(condition.target == "self" && condition.name == "diseased")
                    });
                }
                facts.push(format!(
                    "Removed {} self disease cases; {remaining} cure-restricted cases remain. Existing ability damage/drain and other actors' diseases are unchanged.",
                    before - state.divine.necromancy.diseases.len()
                ));
            }
        }
        crate::primitives::sla::finish_checked(state, true, facts)
    }

    pub fn spellgrace_casting_context(
        &self,
        d: &CharacterDraft,
        casting: &str,
    ) -> EngineResult<PlayResult> {
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::missing_evidence("Register the actual casting first"))?;
        if cast.ended {
            return Err(EngineError::rule_failure("This casting has ended"));
        }
        let mut facts = vec![format!(
            "Spellgrace for casting {casting}: {}; source {:?}; supernatural suppression {}.",
            cast.spell,
            cast.origin,
            d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
        )];
        for save in [SaveKind::Fortitude, SaveKind::Reflex, SaveKind::Will] {
            let delta = self.spellgrace_save_delta(d, "self", &cast.origin, save)?;
            facts.push(format!(
                "{save:?}: additional Spellgrace competence bonus {delta:+}; already-stacked same-type bonuses are preserved."
            ));
        }
        crate::primitives::sla::finish_checked(d.class_play.clone(), true, facts)
    }

    pub fn record_spellthief_supernatural_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.spellthief_supernatural_suppressed = suppressed;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Spellthief supernatural suppression recorded: {suppressed}. Spell-like powers require their own suppression rules."
            )],
        )
    }

    pub fn spellgrace_save_delta(
        &self,
        d: &CharacterDraft,
        target: &str,
        origin: &EffectOrigin,
        save: SaveKind,
    ) -> EngineResult<i32> {
        if target != "self"
            || save == SaveKind::None
            || !matches!(origin, EffectOrigin::Spell)
            || d.level_in_class("Spellthief") < 2
            || d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed
        {
            return Ok(0);
        }
        let ordinary = self.evaluate(d);
        let conditional = self.evaluate_spellgrace_context(d, true);
        if !ordinary.is_available() || !conditional.is_available() {
            return Err(EngineError::missing_evidence(
                "Spellgrace save context unavailable",
            ));
        }
        let key = match save {
            SaveKind::Fortitude => "Fortitude",
            SaveKind::Reflex => "Reflex",
            SaveKind::Will => "Will",
            SaveKind::None => return Ok(0),
        };
        conditional
            .saves
            .get(key)
            .copied()
            .ok_or_else(|| EngineError::missing_evidence("Conditional save unavailable"))?
            .checked_sub(
                ordinary
                    .saves
                    .get(key)
                    .copied()
                    .ok_or_else(|| EngineError::missing_evidence("Ordinary save unavailable"))?,
            )
            .ok_or_else(|| EngineError::overflow("Spellgrace delta overflow"))
    }
}

/// Used at a new casting attempt; existing spell effects retain captured CL.
pub(crate) fn hampered_caster_level(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
    base: i32,
) -> EngineResult<i32> {
    let reduction = state
        .martial_stealth
        .hampered_magic
        .get(target)
        .filter(|effect| effect.expires > state.scene.encounter.seconds)
        .map_or(0, |effect| effect.caster_level_reduction);
    let effective = base.saturating_sub(
        i32::try_from(reduction)
            .map_err(|_| EngineError::overflow("Hamper Magic reduction overflow"))?,
    );
    if reduction > 0 && effective <= 0 {
        return Err(EngineError::rule_failure(
            "Hamper Magic reduced caster level to zero; no casting attempt or resource expenditure is permitted",
        ));
    }
    Ok(effective)
}

pub(crate) fn supernatural_use_blocked(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
) -> bool {
    state
        .martial_stealth
        .hampered_magic
        .get(target)
        .is_some_and(|effect| {
            effect.expires > state.scene.encounter.seconds && effect.supernatural_blocked
        })
}

/// Prevents a new use, without treating Hamper Magic as antimagic or dispelling
/// already established effects. Passive and ongoing abilities need specific rules.
pub(crate) fn require_supernatural_use(d: &CharacterDraft, target: &str) -> EngineResult<()> {
    if supernatural_use_blocked(&d.class_play, target) {
        return Err(EngineError::rule_failure(
            "Hamper Magic currently prevents using supernatural abilities; no action or resource was spent",
        ));
    }
    Ok(())
}
