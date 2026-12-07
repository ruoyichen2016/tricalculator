//! CAd Steal Spell: preserve donor baselines and apply new-use Hamper Magic.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::ClassPlay,
    magic::{SpellCastingTime, SpellRule},
    spelltheft::{StolenSpell, StolenSpellCast},
};

struct ValidatedStolenSpellCast<'a> {
    id: &'a str,
    stored: &'a StolenSpell,
    request: &'a StolenSpellCast,
    base_caster_level: i32,
    caster_level: i32,
    metamagic: Vec<SpellRule>,
    verbal: bool,
    failure: u32,
    time: SpellCastingTime,
    swift: bool,
    material: u32,
    xp: u32,
    damage: Option<crate::class_actions::DamageResolution>,
    converted_own_spell: bool,
}

impl Engine {
    pub fn cast_spellthief_with_stolen_energy(
        &self,
        d: &CharacterDraft,
        id: &str,
        spell: &str,
        armor: pcgen_core::magic::ArmorContext,
        request: &StolenSpellCast,
    ) -> EngineResult<PlayResult> {
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spellskill)
        {
            return Err(EngineError::rule_failure(
                "Spellskill retains casting the stolen spell itself, but replaces native spells known used for energy conversion",
            ));
        }
        let energy = d
            .class_play
            .combat
            .tactics
            .stolen_spells
            .get(id)
            .ok_or_else(|| EngineError::invalid_input("Unknown stolen energy"))?;
        if energy.expires <= d.class_play.scene.encounter.seconds {
            return Err(EngineError::rule_failure("Stolen energy has expired"));
        }
        let cast_request = pcgen_core::magic::CastRequest {
            class_id: "Spellthief".into(),
            spell: spell.into(),
            armor: Some(armor),
            ..Default::default()
        };
        let cast = self.cast_preview_energy(
            d,
            &cast_request,
            Some(energy.spell.level),
            request.immediate_absorption,
        )?;
        let own = self
            .spell_catalog_checked(d, "Spellthief")?
            .into_iter()
            .find(|known| known.spell.eq_ignore_ascii_case(&cast.spell) && known.known)
            .ok_or_else(|| {
                EngineError::rule_failure("Conversion requires an actually known Spellthief spell")
            })?;
        let mut working = d.clone();
        let stored = working
            .class_play
            .combat
            .tactics
            .stolen_spells
            .get_mut(id)
            .ok_or_else(|| EngineError::rule_failure("Stolen energy unavailable"))?;
        stored.spell = pcgen_core::spelltheft::TheftSpell {
            source_class: Some("Spellthief".into()),
            spell: cast.spell.clone(),
            level: own.level,
            caster_level: u32::try_from(cast.caster_level)
                .map_err(|_| EngineError::rule_failure("Negative own caster level"))?,
            save_dc: cast.save_dc,
            arcane: true,
            prepared_metamagic: vec![],
        };
        let mut execution = request.clone();
        execution.armor_failure = cast.arcane_failure_percent.ok_or_else(|| {
            EngineError::missing_evidence("Own-spell arcane failure context unavailable")
        })?;
        execution.shield_failure = 0;
        let reduction = d
            .class_play
            .martial_stealth
            .hampered_magic
            .get("self")
            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
            .map_or(0, |effect| effect.caster_level_reduction);
        let own_base = cast
            .caster_level
            .checked_add(
                i32::try_from(reduction)
                    .map_err(|_| EngineError::overflow("Hamper Magic reduction overflow"))?,
            )
            .ok_or_else(|| EngineError::overflow("Own caster level provenance overflow"))?;
        let mut result = self.cast_stolen_spell_with_prevalidated_level(
            &working,
            id,
            &execution,
            Some((own_base, cast.caster_level)),
        )?;
        for fact in &mut result.facts {
            *fact = fact
                .replace("Stolen arcane spell ASF", "Converted own-spell ASF")
                .replace(
                    "Spellthief light-armor exception does not apply.",
                    "Native own-spell armor policy applies.",
                )
                .replace("original caster level", "own caster level")
                .replace("original save DC", "own save DC");
        }
        if result.success {
            let key = result
                .state
                .scene
                .cast_effects
                .keys()
                .find(|key| !d.class_play.scene.cast_effects.contains_key(*key))
                .cloned()
                .ok_or_else(|| {
                    EngineError::rule_failure("Converted spell casting record unavailable")
                })?;
            let recorded = result
                .state
                .scene
                .cast_effects
                .get_mut(&key)
                .ok_or_else(|| EngineError::rule_failure("Converted casting unavailable"))?;
            let penetration = 2 * ["Spell Penetration", "Greater Spell Penetration"]
                .iter()
                .filter(|name| {
                    self.pack().entities.iter().any(|entity| {
                        entity.name.eq_ignore_ascii_case(name)
                            && crate::effects::ability_matches_draft(self.pack(), d, entity)
                    })
                })
                .count() as i32;
            recorded.source_class = Some("Spellthief".into());
            recorded.penetration_bonus = cast
                .penetration_bonus
                .checked_add(penetration)
                .ok_or_else(|| EngineError::overflow("Spell penetration overflow"))?;
            recorded.bypass_sr = cast.bypass_sr;
            let provenance = result
                .state
                .combat
                .tactics
                .transferred_casting_levels
                .get_mut(&key)
                .ok_or_else(|| {
                    EngineError::rule_failure("Converted caster-level provenance unavailable")
                })?;
            provenance.owner = energy.owner.clone();
            provenance.donor_spell = energy.spell.spell.clone();
            provenance.donor_caster_level = energy.spell.caster_level;
        }
        result.facts.push(format!(
            "Converted stolen level {} energy into known own Spellthief spell {} level {}. Own CL/DC and own-spell armor policy apply; the original owner's parameters do not. Ordinary slot expenditure is unchanged, even if all ordinary slots were already spent. This entry supports unmodified own spells only.",
            energy.spell.level, cast.spell, own.level
        ));
        Ok(result)
    }

    pub fn cast_stolen_spell(
        &self,
        d: &CharacterDraft,
        id: &str,
        request: &StolenSpellCast,
    ) -> EngineResult<PlayResult> {
        crate::rogue_strike::require_synaptic_access(d, "self")?;
        self.cast_stolen_spell_with_prevalidated_level(d, id, request, None)
    }

    fn resolve_stolen_spell_components(
        &self,
        d: &CharacterDraft,
        stored: &StolenSpell,
        request: &StolenSpellCast,
        definition: &pcgen_core::SpellDefinition,
    ) -> EngineResult<(Vec<SpellRule>, bool, bool, u32)> {
        let mut metamagic = vec![];
        for name in &stored.spell.prepared_metamagic {
            let key = name
                .to_ascii_lowercase()
                .replace(" spell", "")
                .replace(' ', "_");
            let rule: SpellRule =
                serde_json::from_value(serde_json::Value::String(key)).map_err(|_| {
                    EngineError::not_implemented(
                        "Stored prepared metamagic variant is not supported natively",
                    )
                })?;
            if metamagic.contains(&rule) {
                return Err(EngineError::needs_ruling(
                    "Duplicate stored metamagic rule requires source-specific treatment",
                ));
            }
            metamagic.push(rule);
        }
        let mut component_profile = definition.profile.clone();
        crate::augment_familiar::require_duration_metamagic(&definition.name, &metamagic)?;
        if stored
            .spell
            .source_class
            .as_deref()
            .is_some_and(|class| class.eq_ignore_ascii_case("Bard"))
        {
            if metamagic.contains(&SpellRule::Silent) {
                return Err(EngineError::rule_failure(
                    "An original Bard spell cannot carry Silent Spell",
                ));
            }
            component_profile.verbal = Some(true);
        }
        if crate::druid_actions::active_shape(d).is_some() {
            let effects = self.apply_effects(d);
            if !effects.diagnostics.is_empty() {
                return Err(EngineError::rule_failure(effects.diagnostics.join("; ")));
            }
            self.require_shape_spell_components(
                d,
                &component_profile,
                &metamagic,
                &effects.active_abilities,
            )?;
        }
        let somatic = if metamagic.contains(&SpellRule::Still) {
            false
        } else {
            component_profile
                .somatic
                .ok_or_else(|| EngineError::rule_data("Somatic component data unavailable"))?
        };
        let verbal = if metamagic.contains(&SpellRule::Silent) {
            false
        } else {
            component_profile
                .verbal
                .ok_or_else(|| EngineError::rule_data("Verbal component data unavailable"))?
        };
        crate::spell_components::require_physical_components(d, &component_profile, &metamagic)?;
        if request.armor_failure > 100 || request.shield_failure > 100 {
            return Err(EngineError::invalid_input(
                "Armor and shield failure percentages must each be 0-100",
            ));
        }
        let failure = if stored.spell.arcane && somatic {
            request
                .armor_failure
                .saturating_add(request.shield_failure)
                .min(100)
        } else {
            0
        };
        Ok((metamagic, somatic, verbal, failure))
    }

    fn validate_stolen_spell_cast<'a>(
        &self,
        d: &'a CharacterDraft,
        id: &'a str,
        request: &'a StolenSpellCast,
        own_level: Option<(i32, i32)>,
    ) -> EngineResult<ValidatedStolenSpellCast<'a>> {
        self.require_wu_jen_taboo_spellcasting(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        let stored = d
            .class_play
            .combat
            .tactics
            .stolen_spells
            .get(id)
            .ok_or_else(|| EngineError::invalid_input("Unknown stored stolen spell"))?;
        if stored.expires <= d.class_play.scene.encounter.seconds {
            return Err(EngineError::rule_failure(
                "This stolen spell's one-hour energy has expired",
            ));
        }
        let (base_caster_level, caster_level) = if let Some(level) = own_level {
            level
        } else {
            let base = i32::try_from(stored.spell.caster_level)
                .map_err(|_| EngineError::overflow("Original stolen caster level overflow"))?;
            (
                base,
                crate::spellthief::hampered_caster_level(&d.class_play, "self", base)?,
            )
        };
        if request.immediate_absorption {
            crate::spellthief::require_supernatural_use(d, "self")?;
            if d.spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater)
            {
                return Err(EngineError::rule_failure(
                    "Spelleater does not retain Improved Absorb Spell immediate reuse",
                ));
            }
            if d.level_in_class("Spellthief") < 20
                || !d
                    .class_play
                    .combat
                    .tactics
                    .immediate_absorption
                    .as_ref()
                    .is_some_and(|window| {
                        window.spell_id == id && window.available_revision == d.class_play.revision
                    })
            {
                return Err(EngineError::rule_failure(
                    "Immediate reuse requires Spellthief 20 and this just-absorbed spell's unchanged reaction window",
                ));
            }
        } else if !request.subsequent_turn {
            return Err(EngineError::rule_failure(
                "Ordinary stolen-spell use requires a subsequent turn",
            ));
        }
        if !request.action_available || !request.components_available {
            return Err(EngineError::rule_failure(
                "Required casting action and all components/foci must be available",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure("The spellthief cannot cast"));
        }
        if d.class_play.scene.encounter.rage.is_some() {
            return Err(EngineError::rule_failure(
                "Rage prevents casting a stolen spell",
            ));
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&stored.spell.spell)
                    || spell.id.eq_ignore_ascii_case(&stored.spell.spell)
            })
            .ok_or_else(|| EngineError::rule_data("Stolen spell definition unavailable"))?;
        let (metamagic, somatic, verbal, failure) =
            self.resolve_stolen_spell_components(d, stored, request, definition)?;
        let time = definition
            .profile
            .casting_time
            .ok_or_else(|| EngineError::rule_data("Original casting-time data unavailable"))?;
        let swift = request.immediate_absorption
            || metamagic.contains(&SpellRule::Quicken)
            || matches!(time, SpellCastingTime::Swift | SpellCastingTime::Immediate);
        if crate::concentration::grappled(&d.class_play)
            && (somatic
                || !swift && matches!(time, SpellCastingTime::FullRound | SpellCastingTime::Longer))
        {
            return Err(EngineError::rule_failure(
                "Grappled stolen-spell casting requires no somatic component and at most one standard action",
            ));
        }
        if !swift {
            crate::native_charge::require_ordinary_action(d)?;
        }
        if swift
            && d.class_play.combat.tactics.reactive_actions.is_none()
            && !request.immediate_absorption
            && !matches!(time, SpellCastingTime::Immediate)
            && (d.class_play.combat.tactics.ninja_next_swift > d.class_play.scene.encounter.seconds
                || d.encounter_ledger.spellthief_next_swift()
                    > d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "The recorded swift/immediate action window is unavailable",
            ));
        }
        if !request.immediate_absorption && matches!(time, SpellCastingTime::Longer) {
            return Err(EngineError::not_implemented(
                "Longer stolen-spell casting requires an explicit uninterrupted casting workflow",
            ));
        }
        let material = definition
            .profile
            .material_cost_gp
            .ok_or_else(|| EngineError::rule_data("Material cost data unavailable"))?;
        let xp = definition
            .profile
            .xp_cost
            .ok_or_else(|| EngineError::rule_data("XP cost data unavailable"))?;
        let damage = definition
            .profile
            .damage
            .as_ref()
            .map(|profile| crate::class_actions::damage_range(profile, caster_level, 0, &metamagic))
            .transpose()?;
        Ok(ValidatedStolenSpellCast {
            id,
            stored,
            request,
            base_caster_level,
            caster_level,
            metamagic,
            verbal,
            failure,
            time,
            swift,
            material,
            xp,
            damage,
            converted_own_spell: own_level.is_some(),
        })
    }

    fn resolve_stolen_spell_failure_checks(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        plan: &ValidatedStolenSpellCast<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let mut success = true;
        if let Some(die) = plan.request.defensive_die {
            let total = self.actual_concentration_total(
                d,
                state,
                ledger,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!(
                        "stolen-spell-defensive:{}:{}",
                        d.class_play.revision, plan.id
                    ),
                    source: "Actual defensive stolen-spell casting",
                    combat_casting: true,
                },
                facts,
            )?;
            let dc = 15 + i64::from(plan.stored.spell.level);
            let passed = total >= dc;
            success &= passed;
            facts.push(format!(
                "Defensive stolen-spell casting: Concentration {total} vs DC {dc}; passed {passed}."
            ));
        }
        if plan.failure > 0 {
            let die = plan
                .request
                .failure_die
                .filter(|die| (1..=100).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input("Supply arcane spell-failure percentile")
                })?;
            success &= die > plan.failure;
            facts.push(format!(
                "Stolen arcane spell ASF {}%, percentile {die}; Spellthief light-armor exception does not apply.",
                plan.failure
            ));
        }
        if plan.verbal && crate::combat::condition(&d.class_play, "self", "deafened") {
            let die = plan
                .request
                .deaf_die
                .filter(|die| (1..=100).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input("Supply verbal casting deafness percentile")
                })?;
            success &= die > 20;
            facts.push(format!(
                "Deaf verbal casting percentile {die} vs 20% failure."
            ));
        }
        Ok(success)
    }

    fn commit_stolen_spell_casting(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        plan: &ValidatedStolenSpellCast<'_>,
        initial_success: bool,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        state.combat.tactics.stolen_spells.remove(plan.id);
        if state
            .combat
            .tactics
            .immediate_absorption
            .as_ref()
            .is_some_and(|window| window.spell_id == plan.id)
        {
            state.combat.tactics.immediate_absorption = None;
        }
        if plan.swift {
            if plan.request.immediate_absorption || matches!(plan.time, SpellCastingTime::Immediate)
            {
                crate::reactive_actions::spend_immediate(state, ledger)?;
            } else if state.combat.tactics.reactive_actions.is_some() {
                crate::reactive_actions::spend_swift(state, ledger)?;
            }
            ledger.set_spellthief_next_swift(
                state
                    .scene
                    .encounter
                    .seconds
                    .checked_add(6)
                    .ok_or_else(|| EngineError::overflow("Time overflow"))?,
            );
        } else if matches!(plan.time, SpellCastingTime::FullRound) {
            crate::reactive_actions::spend_full_round_action(state, ledger)?;
        } else {
            crate::reactive_actions::spend_standard_action(state, ledger)?;
        }
        state.combat.tactics.stolen_spell_components_gp_spent = state
            .combat
            .tactics
            .stolen_spell_components_gp_spent
            .checked_add(u64::from(plan.material))
            .ok_or_else(|| EngineError::overflow("Material expenditure overflow"))?;
        crate::native_experience::spend(
            d,
            state,
            plan.xp,
            &format!("stolen-spell:{}", plan.id),
            &format!("Original stolen spell {}", plan.stored.spell.spell),
        )?;
        state.combat.tactics.stolen_spell_xp_spent = state
            .combat
            .tactics
            .stolen_spell_xp_spent
            .checked_add(u64::from(plan.xp))
            .ok_or_else(|| EngineError::overflow("XP expenditure overflow"))?;
        let success = initial_success
            & self.resolve_grappled_casting_check(
                d,
                state,
                ledger,
                i64::from(plan.stored.spell.level),
                facts,
            )?;
        if crate::concentration::end_detection_concentration(state) {
            facts.push("Casting another spell ends the prior detection concentration.".into());
        }
        crate::touch_charges::discharge(state, "Another spell was cast");
        if success {
            let casting = self.record_spell_effect(
                d,
                state,
                crate::spell_defenses::recording::SpellEffectRecord {
                    spell: &plan.stored.spell.spell,
                    cl: plan.caster_level,
                    dc: plan.stored.spell.save_dc,
                    damage: plan.damage.as_ref(),
                    use_feats: false,
                    metamagic: &plan.metamagic,
                },
            )?;
            let event = state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or_else(|| EngineError::rule_failure("Stolen casting event unavailable"))?;
            event.donor_source_class = plan.stored.spell.source_class.clone();
            event.original_arcane = Some(plan.stored.spell.arcane);
            event.original_base_spell_level = Some(plan.stored.spell.level);
            event.original_resource_spell_level = Some(plan.stored.spell.level);
            state.combat.tactics.transferred_casting_levels.insert(
                casting.clone(),
                pcgen_core::spelltheft::TransferredCastingLevel {
                    resource: plan.id.into(),
                    owner: plan.stored.owner.clone(),
                    donor_spell: plan.stored.spell.spell.clone(),
                    donor_caster_level: plan.stored.spell.caster_level,
                    actor: "self".into(),
                    base_caster_level: plan.base_caster_level,
                    effective_caster_level: plan.caster_level,
                    seconds: state.scene.encounter.seconds,
                    hamper_magic: d
                        .class_play
                        .martial_stealth
                        .hampered_magic
                        .get("self")
                        .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
                        .cloned(),
                    converted_own_spell: plan.converted_own_spell,
                },
            );
            self.arm_touch_charge(state, &casting)?;
            facts.push(format!(
                "Stolen spell registered as {casting}; original caster level {}, new-use base caster level {}, effective caster level {} after current recipient Hamper Magic, original save DC {}, casting time {:?}, stored prepared metamagic only. Resolve targets, saves and damage through native spell defenses.",
                plan.stored.spell.caster_level,
                plan.base_caster_level,
                plan.caster_level,
                plan.stored.spell.save_dc,
                plan.time
            ));
        }
        facts.push(format!(
            "Stored spell {} consumed on this attempt, including failure; material expenditure {} gp, XP expenditure {}. No ordinary spell slot or minimum ability-score requirement charged.",
            plan.id, plan.material, plan.xp
        ));
        facts.push("Original standard/full-round casting expenditure is recorded when actual-turn tracking is active, including ASF or Concentration failure; swift/immediate overrides retain their separate action ledger. Delayed target delivery does not spend this casting action again.".into());
        if plan.request.immediate_absorption {
            facts.push("Spellthief 20 Absorb Spell reuse: immediate action overrides original casting time; all component and failure rules still apply. The one-event reaction window and stored energy are consumed.".into());
        }
        Ok(success)
    }

    /// Only the own-spell conversion preview can supply an already reduced CL.
    fn cast_stolen_spell_with_prevalidated_level(
        &self,
        d: &CharacterDraft,
        id: &str,
        request: &StolenSpellCast,
        own_level: Option<(i32, i32)>,
    ) -> EngineResult<PlayResult> {
        let plan = self.validate_stolen_spell_cast(d, id, request, own_level)?;
        let mut facts = vec![];
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let initial_success = self.resolve_stolen_spell_failure_checks(
            d,
            &mut state,
            &mut ledger,
            &plan,
            &mut facts,
        )?;
        let success = self.commit_stolen_spell_casting(
            d,
            &mut state,
            &mut ledger,
            &plan,
            initial_success,
            &mut facts,
        )?;
        crate::spellthief_theft::ledger::sync_spellthief_to_ledger(self, d, &state, &mut ledger)?;
        crate::primitives::sla::finish_ledger_checked(state, ledger, success, facts)
    }
}
