//! CAd Steal Spell: preserve donor baselines and apply new-use Hamper Magic.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    magic::{SpellCastingTime, SpellRule},
    spelltheft::StolenSpellCast,
};
impl Engine {
    pub fn cast_spellthief_with_stolen_energy(
        &self,
        d: &CharacterDraft,
        id: &str,
        spell: &str,
        armor: pcgen_core::magic::ArmorContext,
        request: &StolenSpellCast,
    ) -> Result<PlayResult, String> {
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spellskill)
        {
            return Err("Spellskill retains casting the stolen spell itself, but replaces native spells known used for energy conversion".into());
        }
        let energy = d
            .class_play
            .combat
            .tactics
            .stolen_spells
            .get(id)
            .ok_or("Unknown stolen energy")?;
        if energy.expires <= d.class_play.scene.encounter.seconds {
            return Err("Stolen energy has expired".into());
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
            .spell_catalog(d, "Spellthief")?
            .into_iter()
            .find(|known| known.spell.eq_ignore_ascii_case(&cast.spell) && known.known)
            .ok_or("Conversion requires an actually known Spellthief spell")?;
        let mut working = d.clone();
        let stored = working
            .class_play
            .combat
            .tactics
            .stolen_spells
            .get_mut(id)
            .ok_or("Stolen energy unavailable")?;
        stored.spell = pcgen_core::spelltheft::TheftSpell {
            source_class: Some("Spellthief".into()),
            spell: cast.spell.clone(),
            level: own.level,
            caster_level: u32::try_from(cast.caster_level)
                .map_err(|_| "Negative own caster level")?,
            save_dc: cast.save_dc,
            arcane: true,
            prepared_metamagic: vec![],
        };
        let mut execution = request.clone();
        execution.armor_failure = cast
            .arcane_failure_percent
            .ok_or("Own-spell arcane failure context unavailable")?;
        execution.shield_failure = 0;
        // The own-spell preview already applied the recipient's Hamper Magic.
        // Recover its pre-reduction baseline for provenance, never apply the
        // same reduction again through the transferred-spell execution path.
        let reduction = d
            .class_play
            .martial_stealth
            .hampered_magic
            .get("self")
            .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
            .map_or(0, |effect| effect.caster_level_reduction);
        let own_base = cast
            .caster_level
            .checked_add(i32::try_from(reduction).map_err(|_| "Hamper Magic reduction overflow")?)
            .ok_or("Own caster level provenance overflow")?;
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
                .ok_or("Converted spell casting record unavailable")?;
            let recorded = result
                .state
                .scene
                .cast_effects
                .get_mut(&key)
                .ok_or("Converted casting unavailable")?;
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
                .ok_or("Spell penetration overflow")?;
            recorded.bypass_sr = cast.bypass_sr;
            let provenance = result
                .state
                .combat
                .tactics
                .transferred_casting_levels
                .get_mut(&key)
                .ok_or("Converted caster-level provenance unavailable")?;
            provenance.owner = energy.owner.clone();
            provenance.donor_spell = energy.spell.spell.clone();
            provenance.donor_caster_level = energy.spell.caster_level;
        }
        result.facts.push(format!("Converted stolen level {} energy into known own Spellthief spell {} level {}. Own CL/DC and own-spell armor policy apply; the original owner's parameters do not. Ordinary slot expenditure is unchanged, even if all ordinary slots were already spent. This entry supports unmodified own spells only.",energy.spell.level,cast.spell,own.level));
        Ok(result)
    }
    pub fn cast_stolen_spell(
        &self,
        d: &CharacterDraft,
        id: &str,
        request: &StolenSpellCast,
    ) -> Result<PlayResult, String> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        self.cast_stolen_spell_with_prevalidated_level(d, id, request, None)
    }
    /// Only the own-spell conversion preview can supply an already reduced CL.
    fn cast_stolen_spell_with_prevalidated_level(
        &self,
        d: &CharacterDraft,
        id: &str,
        request: &StolenSpellCast,
        own_level: Option<(i32, i32)>,
    ) -> Result<PlayResult, String> {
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
            .ok_or("Unknown stored stolen spell")?;
        if stored.expires <= d.class_play.scene.encounter.seconds {
            return Err("This stolen spell's one-hour energy has expired".into());
        }
        let (base_caster_level, caster_level) = if let Some(level) = own_level {
            level
        } else {
            let base = i32::try_from(stored.spell.caster_level)
                .map_err(|_| "Original stolen caster level overflow")?;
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
                return Err(
                    "Spelleater does not retain Improved Absorb Spell immediate reuse".into(),
                );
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
                return Err("Immediate reuse requires Spellthief 20 and this just-absorbed spell's unchanged reaction window".into());
            }
        } else if !request.subsequent_turn {
            return Err("Ordinary stolen-spell use requires a subsequent turn".into());
        }
        if !request.action_available || !request.components_available {
            return Err("Required casting action and all components/foci must be available".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("The spellthief cannot cast".into());
        }
        if d.class_play.scene.encounter.rage.is_some() {
            return Err("Rage prevents casting a stolen spell".into());
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&stored.spell.spell)
                    || spell.id.eq_ignore_ascii_case(&stored.spell.spell)
            })
            .ok_or("Stolen spell definition unavailable")?;
        let mut metamagic = vec![];
        for name in &stored.spell.prepared_metamagic {
            let key = name
                .to_ascii_lowercase()
                .replace(" spell", "")
                .replace(' ', "_");
            let rule: SpellRule = serde_json::from_value(serde_json::Value::String(key))
                .map_err(|_| "Stored prepared metamagic variant is not supported natively")?;
            if metamagic.contains(&rule) {
                return Err(
                    "Duplicate stored metamagic rule requires source-specific treatment".into(),
                );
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
                return Err("An original Bard spell cannot carry Silent Spell".into());
            }
            component_profile.verbal = Some(true);
        }
        if crate::druid_actions::active_shape(d).is_some() {
            let effects = self.apply_effects(d);
            if !effects.diagnostics.is_empty() {
                return Err(effects.diagnostics.join("; "));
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
                .ok_or("Somatic component data unavailable")?
        };
        let verbal = if metamagic.contains(&SpellRule::Silent) {
            false
        } else {
            component_profile
                .verbal
                .ok_or("Verbal component data unavailable")?
        };
        crate::spell_components::require_physical_components(d, &component_profile, &metamagic)?;
        if request.armor_failure > 100 || request.shield_failure > 100 {
            return Err("Armor and shield failure percentages must each be 0-100".into());
        }
        let failure = if stored.spell.arcane && somatic {
            request
                .armor_failure
                .saturating_add(request.shield_failure)
                .min(100)
        } else {
            0
        };
        let time = definition
            .profile
            .casting_time
            .as_ref()
            .ok_or("Original casting-time data unavailable")?;
        let swift = request.immediate_absorption
            || metamagic.contains(&SpellRule::Quicken)
            || matches!(time, SpellCastingTime::Swift | SpellCastingTime::Immediate);
        if crate::concentration::grappled(&d.class_play)
            && (somatic
                || !swift && matches!(time, SpellCastingTime::FullRound | SpellCastingTime::Longer))
        {
            return Err("Grappled stolen-spell casting requires no somatic component and at most one standard action".into());
        }
        if !swift {
            crate::native_charge::require_ordinary_action(d)?;
        }
        if swift
            && d.class_play.combat.tactics.reactive_actions.is_none()
            && !request.immediate_absorption
            && !matches!(time, SpellCastingTime::Immediate)
            && (d.class_play.combat.tactics.ninja_next_swift > d.class_play.scene.encounter.seconds
                || d.class_play.combat.tactics.spellthief_next_swift
                    > d.class_play.scene.encounter.seconds)
        {
            return Err("The recorded swift/immediate action window is unavailable".into());
        }
        if !request.immediate_absorption && matches!(time, SpellCastingTime::Longer) {
            return Err(
                "Longer stolen-spell casting requires an explicit uninterrupted casting workflow"
                    .into(),
            );
        }
        let material = definition
            .profile
            .material_cost_gp
            .ok_or("Material cost data unavailable")?;
        let xp = definition
            .profile
            .xp_cost
            .ok_or("XP cost data unavailable")?;
        let damage = definition
            .profile
            .damage
            .as_ref()
            .map(|profile| crate::class_actions::damage_range(profile, caster_level, 0, &metamagic))
            .transpose()?;
        let mut success = true;
        let mut facts = vec![];
        let mut state = d.class_play.clone();
        if let Some(die) = request.defensive_die {
            let total = self.actual_concentration_total(
                d,
                &mut state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("stolen-spell-defensive:{}:{id}", d.class_play.revision),
                    source: "Actual defensive stolen-spell casting",
                    combat_casting: true,
                },
                &mut facts,
            )?;
            let dc = 15 + i64::from(stored.spell.level);
            let passed = total >= dc;
            success &= passed;
            facts.push(format!("Defensive stolen-spell casting: Concentration {total} vs DC {dc}; passed {passed}."));
        }
        if failure > 0 {
            let die = request
                .failure_die
                .filter(|die| (1..=100).contains(die))
                .ok_or("Supply arcane spell-failure percentile")?;
            success &= die > failure;
            facts.push(format!("Stolen arcane spell ASF {failure}%, percentile {die}; Spellthief light-armor exception does not apply."));
        }
        if verbal && crate::combat::condition(&d.class_play, "self", "deafened") {
            let die = request
                .deaf_die
                .filter(|die| (1..=100).contains(die))
                .ok_or("Supply verbal casting deafness percentile")?;
            success &= die > 20;
            facts.push(format!(
                "Deaf verbal casting percentile {die} vs 20% failure."
            ));
        }
        state.combat.tactics.stolen_spells.remove(id);
        if state
            .combat
            .tactics
            .immediate_absorption
            .as_ref()
            .is_some_and(|window| window.spell_id == id)
        {
            state.combat.tactics.immediate_absorption = None;
        }
        if swift {
            if request.immediate_absorption || matches!(time, SpellCastingTime::Immediate) {
                crate::reactive_actions::spend_immediate(&mut state)?;
            } else if state.combat.tactics.reactive_actions.is_some() {
                crate::reactive_actions::spend_swift(&mut state)?;
            }
            state.combat.tactics.spellthief_next_swift = state
                .scene
                .encounter
                .seconds
                .checked_add(6)
                .ok_or("Time overflow")?;
        } else if matches!(time, SpellCastingTime::FullRound) {
            crate::reactive_actions::spend_full_round_action(&mut state)?;
        } else {
            crate::reactive_actions::spend_standard_action(&mut state)?;
        }
        state.combat.tactics.stolen_spell_components_gp_spent = state
            .combat
            .tactics
            .stolen_spell_components_gp_spent
            .checked_add(u64::from(material))
            .ok_or("Material expenditure overflow")?;
        crate::native_experience::spend(
            d,
            &mut state,
            xp,
            &format!("stolen-spell:{id}"),
            &format!("Original stolen spell {}", stored.spell.spell),
        )?;
        state.combat.tactics.stolen_spell_xp_spent = state
            .combat
            .tactics
            .stolen_spell_xp_spent
            .checked_add(u64::from(xp))
            .ok_or("XP expenditure overflow")?;
        success &= self.resolve_grappled_casting_check(
            d,
            &mut state,
            i64::from(stored.spell.level),
            &mut facts,
        )?;
        if crate::concentration::end_detection_concentration(&mut state) {
            facts.push("Casting another spell ends the prior detection concentration.".into());
        }
        crate::touch_charges::discharge(&mut state, "Another spell was cast");
        if success {
            let casting = self.record_spell_effect(
                d,
                &mut state,
                crate::spell_defenses::recording::SpellEffectRecord {
                    spell: &stored.spell.spell,
                    cl: caster_level,
                    dc: stored.spell.save_dc,
                    damage: damage.as_ref(),
                    use_feats: false,
                    metamagic: &metamagic,
                },
            )?;
            state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or("Stolen casting event unavailable")?
                .donor_source_class = stored.spell.source_class.clone();
            let event = state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or("Stolen casting event unavailable")?;
            event.original_arcane = Some(stored.spell.arcane);
            event.original_base_spell_level = Some(stored.spell.level);
            event.original_resource_spell_level = Some(stored.spell.level);
            state.combat.tactics.transferred_casting_levels.insert(
                casting.clone(),
                pcgen_core::spelltheft::TransferredCastingLevel {
                    resource: id.into(),
                    owner: stored.owner.clone(),
                    donor_spell: stored.spell.spell.clone(),
                    donor_caster_level: stored.spell.caster_level,
                    actor: "self".into(),
                    base_caster_level,
                    effective_caster_level: caster_level,
                    seconds: state.scene.encounter.seconds,
                    hamper_magic: d
                        .class_play
                        .martial_stealth
                        .hampered_magic
                        .get("self")
                        .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
                        .cloned(),
                    converted_own_spell: own_level.is_some(),
                },
            );
            self.arm_touch_charge(&mut state, &casting)?;
            facts.push(format!("Stolen spell registered as {casting}; original caster level {}, new-use base caster level {base_caster_level}, effective caster level {caster_level} after current recipient Hamper Magic, original save DC {}, casting time {time:?}, stored prepared metamagic only. Resolve targets, saves and damage through native spell defenses.",stored.spell.caster_level,stored.spell.save_dc));
        }
        facts.push(format!("Stored spell {id} consumed on this attempt, including failure; material expenditure {material} gp, XP expenditure {xp}. No ordinary spell slot or minimum ability-score requirement charged."));
        facts.push("Original standard/full-round casting expenditure is recorded when actual-turn tracking is active, including ASF or Concentration failure; swift/immediate overrides retain their separate action ledger. Delayed target delivery does not spend this casting action again.".into());
        if request.immediate_absorption {
            facts.push("Spellthief 20 Absorb Spell reuse: immediate action overrides original casting time; all component and failure rules still apply. The one-event reaction window and stored energy are consumed.".into());
        }
        crate::feature_resolution::finish(state, success, facts)
    }
}
