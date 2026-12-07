//! Environmental damage using current class grants and shared encounter HP.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};

#[derive(Debug, Clone, Copy)]
pub struct AmbientTemperatureExposure<'a> {
    pub target: &'a str,
    pub temperature_fahrenheit: i32,
    pub die: Option<u32>,
    pub difficulty: Option<u32>,
    pub endurance: Option<pcgen_core::environment::ExternalEnduranceTreatment>,
    pub source: &'a str,
}

impl Engine {
    /// Actual water only. Sand, smoke, vacuum and other air denial do not use
    /// the Draconic Adaptation's underwater-breathing exception.
    pub fn resolve_submerged_breath_check(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: Option<u32>,
        difficulty: Option<u32>,
        endurance: Option<pcgen_core::environment::ExternalEnduranceTreatment>,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the submerged recipient"))?;
        if actor.dead {
            return Err(EngineError::rule_failure(
                "A dead or destroyed creature cannot make a living breath check",
            ));
        }
        if self.draconic_adaptation_for(d, target)
            == Some(pcgen_core::dragon_aura::DraconicAdaptation::UnderwaterBreathing)
        {
            return crate::primitives::sla::finish_checked(d.class_play.clone(),true,vec![format!("{target}: continuous extraordinary underwater breathing applies; no underwater breath-holding check or drowning from inability to breathe water. No action, concentration, spell slot or daily use. This does not grant a swim speed, pressure/cold immunity, or air in smoke/vacuum; prior drowning injury is not healed.")]);
        }
        let die = die.filter(|die| (1..=20).contains(die)).ok_or_else(|| {
            EngineError::invalid_input(
                "Unprotected underwater exposure requires a Constitution d20 from 1 to 20",
            )
        })?;
        let difficulty = difficulty.ok_or_else(|| {
            EngineError::invalid_input(
                "Supply the current drowning Constitution-check DC, including previous-round increases",
            )
        })?;
        let mut state = d.class_play.clone();
        let mut facts = crate::weaken_heart::trigger_attempt(
            &mut state,
            target,
            &format!("submerged-breath:{}:{target}", d.class_play.revision),
            source,
        )?;
        let mut context = d.clone();
        context.class_play = state.clone();
        if target == "self" {
            let result = self.resolve_environmental_check(
                &context,
                &pcgen_core::environment::EnvironmentalCheckRequest {
                    situation: pcgen_core::environment::EnduranceSituation::HoldBreath,
                    die,
                    difficulty,
                },
            )?;
            facts.push(format!("Self underwater breath holding: Constitution check {die}, base {:+}, Endurance {:+}, total {}, DC {difficulty}, success {}. No natural-1/20 automatic save result. Breath reserve, round increases and drowning HP/death stages remain separate.",result.base_bonus,result.endurance_bonus,result.total,result.success));
            return crate::primitives::sla::finish_checked(state, result.success, facts);
        }
        if !matches!(
            actor.body,
            pcgen_core::class_play::TargetBody::Living
                | pcgen_core::class_play::TargetBody::LivingConstruct
        ) {
            return Err(EngineError::needs_ruling(
                "Resolve this body's breathing requirement separately",
            ));
        }
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify the external recipient's breath/Endurance source",
            ));
        }
        let endurance = endurance.ok_or_else(|| {
            EngineError::invalid_input("Record whether the external recipient has Endurance")
        })?;
        if endurance == pcgen_core::environment::ExternalEnduranceTreatment::AlreadyIncluded {
            return Err(EngineError::invalid_input("This check derives from a Constitution score, not a recorded save bonus; choose absent or add the Endurance feat bonus"));
        }
        let extra =
            if endurance == pcgen_core::environment::ExternalEnduranceTreatment::AddFeatBonus {
                4
            } else {
                0
            };
        let constitution = crate::necromancy::score_for_character(&context, target, "CON")?;
        let penalty = crate::necromancy::negative_levels(&state, target)
            + crate::combat::ability_check_condition_penalty(&state, target);
        let bonus = (constitution - 10).div_euclid(2) - penalty + extra;
        let total = i64::from(die) + i64::from(bonus);
        let success = total >= i64::from(difficulty);
        facts.push(format!("{target}: underwater Constitution check {die}{bonus:+}={total} vs DC {difficulty}, success {success}; Endurance {extra}, source {source}. This is an ability check, not a Fortitude save. Breath reserve, exposure rounds and drowning stages require separate resolution."));
        crate::primitives::sla::finish_checked(state, success, facts)
    }
    pub fn resolve_ambient_temperature_exposure_on(
        &self,
        d: &CharacterDraft,
        exposure: AmbientTemperatureExposure<'_>,
    ) -> EngineResult<PlayResult> {
        let AmbientTemperatureExposure {
            target,
            temperature_fahrenheit,
            die,
            difficulty,
            endurance,
            source,
        } = exposure;
        if target == "self" {
            return self.resolve_ambient_temperature_exposure(
                d,
                temperature_fahrenheit,
                die,
                difficulty,
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the exposed recipient"))?;
        if actor.dead {
            return Err(EngineError::rule_failure(
                "A dead or destroyed actor cannot resolve living exposure",
            ));
        }
        if self.draconic_endure_elements_protects_target(d, target, temperature_fahrenheit) {
            return crate::primitives::sla::finish_checked(d.class_play.clone(),true,vec![format!("{target}: ambient exposure {temperature_fahrenheit} F; active shared Endure Elements protects recipient and equipment, no Fortitude save or ambient temperature harm within -50 to 140 F. Its own defense result, expiry, dispel and suppression state apply; self's protection is not borrowed. Existing injuries, energy damage, smoke and lack of air are unchanged.")]);
        }
        if !matches!(
            actor.body,
            pcgen_core::class_play::TargetBody::Living
                | pcgen_core::class_play::TargetBody::LivingConstruct
        ) {
            return Err(EngineError::needs_ruling("Resolve this body's environmental immunities separately; ordinary living exposure is not inferred"));
        }
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify the external recipient's environmental/Endurance adjudication source",
            ));
        }
        let endurance = endurance.ok_or_else(|| {
            EngineError::invalid_input(
                "Specify whether Endurance is absent, included in the recorded bonus, or adds its feat bonus",
            )
        })?;
        let extra =
            if endurance == pcgen_core::environment::ExternalEnduranceTreatment::AddFeatBonus {
                4
            } else {
                0
            };
        let roll = die.filter(|die| (1..=20).contains(die)).ok_or_else(|| {
            EngineError::invalid_input("Supply the recipient's Fortitude d20 from 1 to 20")
        })?;
        let dc = difficulty
            .ok_or_else(|| EngineError::invalid_input("Supply the actual exposure difficulty"))?;
        let base = crate::feature_resolution::save_bonus(
            d,
            target,
            pcgen_core::magic::SaveKind::Fortitude,
        )?;
        let bonus = base
            .checked_add(extra)
            .ok_or_else(|| EngineError::overflow("Environmental save bonus overflow"))?;
        let success =
            crate::feature_resolution::saving_throw_succeeds(d, target, roll, bonus, i64::from(dc));
        crate::primitives::sla::finish_checked(d.class_play.clone(),success,vec![format!("{target}: ambient exposure {temperature_fahrenheit} F, no applicable shared Endure Elements protection; Fortitude {roll}+{base}, additional Endurance {extra}, DC {dc}, success {success}. Endurance treatment {endurance:?}; source {source}. Uses recipient saves/conditions, not the shaman's feats or statistics. Resolve hazard damage/fatigue and elapsed exposure separately.")])
    }
    /// Ordinary ambient heat/cold only; energy attacks and other hazards retain
    /// their independent mitigation and damage paths.
    pub fn resolve_ambient_temperature_exposure(
        &self,
        d: &CharacterDraft,
        temperature_fahrenheit: i32,
        die: Option<u32>,
        difficulty: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead {
            return Err(EngineError::rule_failure(
                "A dead or destroyed actor cannot resolve living exposure",
            ));
        }
        if self.draconic_endure_elements_protects(d, temperature_fahrenheit) {
            return crate::primitives::sla::finish_checked(d.class_play.clone(),true,vec![format!("Ambient exposure {temperature_fahrenheit} F: active Endure Elements protects self and equipment; no Fortitude save or ambient heat/cold harm within -50 to 140 F. No d20, action, spell slot or additional activation spent. This does not protect against fire/cold energy damage, smoke or lack of air; existing injury is not healed.")]);
        }
        let result = self.resolve_environmental_check(
            d,
            &pcgen_core::environment::EnvironmentalCheckRequest {
                situation: pcgen_core::environment::EnduranceSituation::HeatOrColdNonlethal,
                die: die.ok_or_else(|| {
                    EngineError::invalid_input("Unprotected exposure requires its Fortitude d20")
                })?,
                difficulty: difficulty.ok_or_else(|| {
                    EngineError::invalid_input("Supply the actual hazard's difficulty")
                })?,
            },
        )?;
        crate::primitives::sla::finish_checked(d.class_play.clone(),result.success,vec![format!("Ambient exposure {temperature_fahrenheit} F: no active applicable Endure Elements source; Fortitude base {:+}, Endurance {:+}, total {}, success {}. Resolve hazard-specific damage/fatigue and elapsed exposure separately.",result.base_bonus,result.endurance_bonus,result.total,result.success)])
    }
    /// Commit an actual check; numeric previews do not trigger consequences.
    pub fn resolve_actual_environmental_check(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::environment::EnvironmentalCheckRequest,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 4000 {
            return Err(EngineError::invalid_input(
                "Record the actual environmental exposure and check circumstances",
            ));
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        if !matches!(
            request.situation,
            pcgen_core::environment::EnduranceSituation::HeatOrColdNonlethal
                | pcgen_core::environment::EnduranceSituation::SuffocationDamage
        ) {
            facts.extend(crate::weaken_heart::trigger_attempt(
                &mut state,
                "self",
                &format!("environmental-check:{}", d.class_play.revision),
                source,
            )?);
        }
        let mut context = d.clone();
        context.class_play = state.clone();
        let result = self.resolve_environmental_check(&context, request)?;
        facts.push(format!("Actual environmental check: base {:+}, Endurance {:+}, total {}, save {}, success {}. Source: {source}. Apply hazard damage, elapsed time and other consequences separately.",result.base_bonus,result.endurance_bonus,result.total,result.saving_throw,result.success));
        crate::primitives::sla::finish_checked(state, result.success, facts)
    }
    /// Resolve the check only; damage and resource consequences depend on the
    /// environmental hazard and must be applied by its resolver.
    pub fn resolve_environmental_check(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::environment::EnvironmentalCheckRequest,
    ) -> EngineResult<pcgen_core::environment::EnvironmentalCheckResult> {
        use pcgen_core::environment::*;
        if !(1..=20).contains(&request.die) {
            return Err(EngineError::invalid_input("Supply a d20 roll from 1 to 20"));
        }
        let mut evaluated = d.clone();
        if request.situation == EnduranceSituation::SwimmingNonlethal
            && !evaluated
                .skills
                .keys()
                .any(|s| s.eq_ignore_ascii_case("Swim"))
        {
            evaluated.skills.insert("Swim".into(), 0.0);
        }
        let snapshot = self.evaluate(&evaluated);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let saving_throw = matches!(
            request.situation,
            EnduranceSituation::HeatOrColdNonlethal | EnduranceSituation::SuffocationDamage
        );
        let base_bonus = if saving_throw {
            *snapshot
                .saves
                .get("Fortitude")
                .ok_or_else(|| EngineError::rule_data("Fortitude unavailable"))?
        } else if request.situation == EnduranceSituation::SwimmingNonlethal {
            let total = self.skill_check_total(d, "Swim", Some(request.die), false)?;
            i32::try_from(total - i64::from(request.die))
                .map_err(|_| EngineError::overflow("Swim modifier overflow"))?
        } else {
            let score = *snapshot
                .stats
                .get("CON")
                .ok_or_else(|| EngineError::rule_data("Constitution unavailable"))?;
            if d.class_play.scene.actors.get("self").is_some_and(|a| {
                !matches!(
                    a.body,
                    pcgen_core::class_play::TargetBody::Living
                        | pcgen_core::class_play::TargetBody::LivingConstruct
                )
            }) {
                return Err(EngineError::rule_failure(
                    "This body has no ordinary living Constitution check",
                ));
            }
            (score - 10).div_euclid(2)
                - crate::necromancy::negative_levels(&d.class_play, "self")
                - crate::combat::ability_check_condition_penalty(&d.class_play, "self")
        };
        let endurance_bonus = if snapshot.active_abilities.iter().any(|a| a == "endurance") {
            4
        } else {
            0
        };
        let base_bonus = base_bonus
            + if saving_throw {
                crate::feature_resolution::knight_code_delta(d, "self")
            } else {
                0
            };
        let total = i64::from(request.die) + i64::from(base_bonus) + i64::from(endurance_bonus);
        let success = if saving_throw {
            crate::feature_resolution::saving_throw_succeeds(
                d,
                "self",
                request.die,
                base_bonus + endurance_bonus,
                i64::from(request.difficulty),
            )
        } else {
            total >= i64::from(request.difficulty)
        };
        Ok(EnvironmentalCheckResult {
            base_bonus,
            endurance_bonus,
            total,
            saving_throw,
            success,
        })
    }
    /// Apply only the armor consequence of a completed sleep period. Rest,
    /// healing and elapsed time are settled separately; existing fatigue stays.
    pub fn resolve_sleep_in_current_armor(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        if actor.dead {
            return Err(EngineError::rule_failure(
                "A dead actor cannot complete a sleep period",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let endurance = snapshot.active_abilities.iter().any(|a| a == "endurance");
        let causes_fatigue = snapshot.equipment.iter().any(|item| {
            let has = |tag: &str| item.type_tags.iter().any(|t| t.eq_ignore_ascii_case(tag));
            has("Armor") && (has("Heavy") || (has("Medium") && !endurance))
        });
        let mut state = d.class_play.clone();
        if causes_fatigue {
            let exhausted = crate::combat::condition(&state, "self", "fatigued")
                || crate::combat::condition(&state, "self", "exhausted");
            state
                .scene
                .encounter
                .conditions
                .retain(|c| !(c.target == "self" && c.source == "Sleep in armor"));
            state
                .scene
                .encounter
                .conditions
                .push(pcgen_core::class_play::EncounterCondition {
                    source: "Sleep in armor".into(),
                    target: "self".into(),
                    name: if exhausted { "exhausted" } else { "fatigued" }.into(),
                    remaining_seconds: None,
                    aura_radius_feet: None,
                });
        }
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        let mut next_ledger = d.encounter_ledger.clone();
        crate::item_casting::ledger::sync_environment_effects_to_ledger(&state, &mut next_ledger)?;
        Ok(PlayResult { state, ledger: Some(next_ledger), success: true, facts: vec![
            if causes_fatigue { "Sleeping in this armor causes fatigue, or exhaustion if already fatigued.".into() }
            else { "Sleeping in this armor causes no additional fatigue; existing fatigue is unchanged.".into() },
            "This resolves armor fatigue only, without advancing time or applying rest recovery.".into(),
        ] })
    }
    /// Settle a completed continuous period of complete rest for armor-sleep
    /// fatigue only. The caller accounts for time and other recovery separately.
    pub fn recover_armor_sleep_fatigue(
        &self,
        d: &CharacterDraft,
        complete_rest_seconds: u32,
    ) -> EngineResult<PlayResult> {
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        if actor.dead {
            return Err(EngineError::rule_failure(
                "A dead actor cannot recover through rest",
            ));
        }
        if complete_rest_seconds == 0 {
            return Err(EngineError::invalid_input(
                "Record a positive period of complete rest",
            ));
        }
        let mut state = d.class_play.clone();
        for condition in &mut state.scene.encounter.conditions {
            if condition.target != "self" || condition.source != "Sleep in armor" {
                continue;
            }
            if condition.name == "exhausted" && complete_rest_seconds >= 3600 {
                condition.name = "fatigued".into();
                if complete_rest_seconds >= 9 * 3600 {
                    condition.remaining_seconds = Some(0);
                }
            } else if condition.name == "fatigued" && complete_rest_seconds >= 8 * 3600 {
                condition.remaining_seconds = Some(0);
            }
        }
        state.scene.encounter.conditions.retain(|c| {
            !(c.target == "self" && c.source == "Sleep in armor" && c.remaining_seconds == Some(0))
        });
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        let mut next_ledger = d.encounter_ledger.clone();
        crate::item_casting::ledger::sync_environment_effects_to_ledger(&state, &mut next_ledger)?;
        Ok(PlayResult { state, ledger: Some(next_ledger), success: true, facts: vec![
            "Applied completed rest to armor-sleep fatigue only: exhaustion needs one hour to become fatigue, then fatigue needs eight hours. Other sources, time and HP are unchanged.".into()
        ] })
    }

    /// Effective distance for damage, not movement. Wall proximity is a scene
    /// fact; the ability and its progression come from the character sheet.
    pub fn slow_fall_distance(
        &self,
        d: &CharacterDraft,
        feet: u32,
        wall_within_reach: bool,
    ) -> EngineResult<u32> {
        if crate::spirit_form::incorporeal(&d.class_play, "self") {
            return Ok(0);
        }
        if !wall_within_reach {
            return Ok(feet);
        }
        // Core I progression is native class data, not a compatibility-import
        // ability key or a reference-project variable expression.
        let level = d.level_in_class("Monk");
        Ok(if level >= 20 {
            0
        } else if level >= 4 {
            feet.saturating_sub((level / 2) * 10)
        } else {
            feet
        })
    }

    /// Resolve an accidental fall onto hard ground. Deliberate jumps, yielding
    /// surfaces, skill checks and water use different nonlethal rules and are
    /// not accepted as this event type.
    pub fn resolve_accidental_hard_surface_fall(
        &self,
        d: &CharacterDraft,
        feet: u32,
        wall_within_reach: bool,
        dice: &[u32],
        massive_roll: Option<u32>,
    ) -> EngineResult<PlayResult> {
        if massive_roll.is_some_and(|roll| !(1..=20).contains(&roll)) {
            return Err(EngineError::invalid_input(
                "Massive damage d20 must be in 1..=20",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self before falling"))?;
        if actor.dead {
            return Err(EngineError::rule_failure(
                "Cannot resolve a living fall for a dead actor",
            ));
        }
        if crate::spirit_form::incorporeal(&d.class_play, "self") {
            if !dice.is_empty() || massive_roll.is_some() {
                return Err(EngineError::invalid_input("An incorporeal creature cannot fall or take falling damage; do not supply damage dice or a massive-damage save"));
            }
            return finish_environment_fall(
                d,
                d.class_play.clone(),
                vec!["Incorporeal creature: no accidental fall or falling damage occurs. No HP, injury Concentration, Slow Fall use, action or position change is applied. Resolve any later corporeal arrival/altitude separately.".into()],
            );
        }
        if d.class_play
            .draconic
            .draconic_feather_descents
            .iter()
            .any(|descent| descent.ended.is_none())
        {
            return Err(EngineError::rule_failure("Settle the tracked Feather Fall descent or record its actual interruption before using the ordinary fall endpoint"));
        }
        if feet > 0
            && crate::dragon_adaptation::active(
                d,
                pcgen_core::dragon_aura::DraconicAdaptation::FeatherFall,
            )
        {
            if !dice.is_empty() || massive_roll.is_some() {
                return Err(EngineError::invalid_input("An active Feather Fall landing consumes no falling-damage dice or massive-damage save"));
            }
            let mut state = d.class_play.clone();
            crate::dragon_adaptation::end_feather_fall_on_landing(&mut state);
            return finish_environment_fall(
                d,
                state,
                vec![format!("Landed after {feet} feet with active Feather Fall: no falling damage. All self Feather Fall adaptation sources end on landing; no action, slot or injury is charged. Actual descent time must already be reflected in the encounter clock; this landing operation does not simulate the trajectory.")],
            );
        }
        let helpless = actor.unconscious
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
            || d.class_play
                .scene
                .protections
                .get("self")
                .is_some_and(|p| p.helpless || p.bound_or_squeezing);
        let elemental_air = crate::divine_mind::focused_mantle_element(d)
            == Some(pcgen_core::magic::MantleElement::Air);
        let effective = self.slow_fall_distance(
            d,
            if elemental_air {
                feet.saturating_sub(20)
            } else {
                feet
            },
            wall_within_reach && !helpless,
        )?;
        let count = (effective / 10).min(20) as usize;
        if dice.len() != count || dice.iter().any(|n| !(1..=6).contains(n)) {
            return Err(EngineError::invalid_input(format!(
                "Fall requires exactly {count} d6 rolls in 1..=6"
            )));
        }
        let damage: i64 = dice.iter().map(|n| i64::from(*n)).sum();
        let mut state = d.class_play.clone();
        if feet > 0 {
            crate::dragon_adaptation::end_feather_fall_on_landing(&mut state);
        }
        let mut facts = vec![format!("Fall {feet} feet; effective damage distance {effective} feet; {count}d6 = {damage}. Weapon DR does not reduce falling damage.")];
        if damage > 0 {
            let fort =
                self.effective_save_bonus(d, "self", pcgen_core::magic::SaveKind::Fortitude)?;
            crate::encounter_health::apply_damage(
                self,
                d,
                &mut state,
                crate::encounter_health::DamagePacket {
                    target: "self",
                    damage,
                    massive: massive_roll,
                    fort,
                },
                &mut facts,
            )?;
        }
        finish_environment_fall(d, state, facts)
    }
}

fn finish_environment_fall(
    d: &CharacterDraft,
    state: pcgen_core::class_play::ClassPlay,
    facts: Vec<String>,
) -> EngineResult<PlayResult> {
    let mut next_ledger = d.encounter_ledger.clone();
    crate::item_casting::ledger::sync_environment_effects_to_ledger(&state, &mut next_ledger)?;
    crate::primitives::sla::finish_ledger_checked(state, next_ledger, true, facts)
}
