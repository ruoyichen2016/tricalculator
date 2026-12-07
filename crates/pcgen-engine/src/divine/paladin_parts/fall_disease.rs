use super::active;
use super::types_specs::{PaladinRemoveDiseaseRequest, ValidatedRemoveDisease};
use crate::{
    class_play::PlayResult,
    primitives::{
        pool::{cure_unblocked_diseases, DailyCounter},
        sla::{
            finish_checked, resolve_concentration_check, resolve_grappled_casting_check_checked,
            resolve_save_vs_dc, resolve_sla_activation_injuries_checked,
            resolve_sla_environment_checks_checked, resolve_sr_check, spell_penetration_feat_bonus,
            validate_target_present, validate_touch_geometry, ConcentrationCheckRequest,
            SaveCheckRequest, SrCheckRequest, SrOutcome, TouchWillingness,
        },
    },
    spell_saves::SpellSaveAdjustments,
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    encounter_ledger::EncounterLedger,
    mechanisms::{ActorId, ConditionId, PoolId},
};

impl Engine {
    pub fn record_paladin_fall(
        &self,
        d: &CharacterDraft,
        reason: pcgen_core::tactics::PaladinFallReason,
        note: &str,
    ) -> EngineResult<PlayResult> {
        if d.level_in_class("Paladin") == 0
            || d.class_play.divine.paladin_fall.is_some()
            || note.trim().is_empty()
            || note.len() > 4000
        {
            return Err(EngineError::rule_failure(
                "Record a sourced fall for a Paladin without an existing unresolved fall",
            ));
        }
        if reason == pcgen_core::tactics::PaladinFallReason::LostLawfulGoodAlignment
            && ["lg", "lawful good"].contains(&d.alignment.trim().to_ascii_lowercase().as_str())
        {
            return Err(EngineError::rule_failure(
                "Update the actual alignment before recording loss of lawful-good alignment",
            ));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        state.divine.paladin_fall = Some(pcgen_core::tactics::PaladinFall {
            reason,
            source_note: note.into(),
            recorded_at: state.scene.encounter.seconds,
        });
        ledger.set_pending_smite_target(None);
        state.combat.tactics.devoted_inquisitor_save = None;
        crate::primitives::sla::finish_ledger_checked(
            state,
            ledger,
            true,
            vec!["Paladin fall recorded. Returning to lawful-good alignment alone does not clear this record; record appropriate completed atonement. Pending Smite Evil declaration cancelled without refunding previously spent uses.".into()],
        )
    }

    pub fn record_paladin_atonement(
        &self,
        d: &CharacterDraft,
        note: &str,
        completed: bool,
    ) -> EngineResult<PlayResult> {
        if !completed
            || note.trim().is_empty()
            || note.len() > 4000
            || !["lg", "lawful good"].contains(&d.alignment.trim().to_ascii_lowercase().as_str())
        {
            return Err(EngineError::rule_failure(
                "Restore lawful-good alignment and record the GM-resolved appropriate atonement before restoring class eligibility",
            ));
        }
        let mut state = d.class_play.clone();
        let fall = state
            .divine
            .paladin_fall
            .take()
            .ok_or_else(|| EngineError::rule_failure("No recorded fall awaits atonement"))?;
        state
            .divine
            .paladin_atonements
            .push(pcgen_core::tactics::PaladinAtonement {
                fall,
                resolution_note: note.into(),
                recorded_at: state.scene.encounter.seconds,
            });
        finish_checked(
            state,
            true,
            vec!["Completed atonement recorded; native Paladin eligibility restored. Daily/weekly expenditures are unchanged. This records the resolved ritual, not a free casting of Atonement.".into()],
        )
    }

    /// Compatibility entry points require explicit activation evidence through
    /// the extended path. Existing ability damage/drain are not healed.
    pub fn record_disease_cure_minimum(
        &self,
        d: &CharacterDraft,
        index: usize,
        caster_level: u32,
        source: &str,
        actual_rule: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_rule
            || caster_level == 0
            || caster_level > 1000
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err(EngineError::invalid_input(
                "Record the actual Remove Disease minimum caster level with its rule source; class-level, time-limit and other prerequisites need separate restrictions",
            ));
        }
        let mut state = d.class_play.clone();
        let case = state
            .divine
            .necromancy
            .diseases
            .get_mut(index)
            .ok_or_else(|| EngineError::invalid_input("Select a current disease case"))?;
        case.remove_disease_minimum = Some(pcgen_core::necromancy::DiseaseCureMinimum {
            caster_level,
            source: source.trim().into(),
        });
        finish_checked(
            state,
            true,
            vec![format!(
                "Recorded Remove Disease minimum CL {caster_level} on disease case {index}. This does not clear any separate cure block, alter disease origin, spend an action or cure disease. Source: {source}"
            )],
        )
    }

    pub fn paladin_remove_disease(
        &self,
        d: &CharacterDraft,
        target: &str,
        resistance_lowered: bool,
    ) -> EngineResult<PlayResult> {
        self.paladin_remove_disease_with_activation(
            d,
            target,
            resistance_lowered,
            None,
            false,
            false,
        )
    }

    pub fn paladin_remove_disease_with_activation(
        &self,
        d: &CharacterDraft,
        target: &str,
        resistance_lowered: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        self.paladin_remove_disease_with_injuries(
            d,
            PaladinRemoveDiseaseRequest {
                target,
                resistance_lowered,
                defensive_die,
                threats_resolved,
                suppressed,
                ..Default::default()
            },
        )
    }

    pub fn paladin_remove_disease_with_injuries(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> EngineResult<PlayResult> {
        self.paladin_remove_disease_with_resistance(
            d,
            PaladinRemoveDiseaseRequest {
                sr_die: None,
                save_waived: false,
                fortitude_die: None,
                environment: &[],
                ..request
            },
        )
    }

    pub fn paladin_remove_disease_with_resistance(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> EngineResult<PlayResult> {
        self.paladin_remove_disease_with_save(
            d,
            PaladinRemoveDiseaseRequest {
                save_waived: false,
                fortitude_die: None,
                environment: &[],
                ..request
            },
        )
    }

    pub fn paladin_remove_disease_with_save(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> EngineResult<PlayResult> {
        self.paladin_remove_disease_with_environment(
            d,
            PaladinRemoveDiseaseRequest {
                environment: &[],
                ..request
            },
        )
    }

    fn validate_remove_disease_access(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> EngineResult<ValidatedRemoveDisease> {
        let target = request.target;
        crate::rogue_strike::require_synaptic_access(d, "self")?;
        crate::combat::require_confusion_spell_allowed(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        let level = d.level_in_class("Paladin");
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if level < 6 || !active(d) {
            return Err(EngineError::rule_failure(
                "Remove Disease requires an active Paladin of level 6 or higher",
            ));
        }
        if request.suppressed
            || d.class_play.scene.encounter.rage.is_some()
            || ["paralyzed", "fascinated", "panicked", "cowering"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "Remove Disease requires an unsuppressed spell-like ability and a capable caster outside Rage",
            ));
        }
        let caster = validate_target_present(&d.class_play, "self", "Register self first")?;
        let recipient = validate_target_present(&d.class_play, target, "Unknown recipient")?;
        if caster.dead || caster.unconscious || recipient.dead {
            return Err(EngineError::rule_failure(
                "A conscious living caster and living recipient are required",
            ));
        }
        if target != "self" {
            validate_touch_geometry(
                caster,
                recipient,
                TouchWillingness::ExplicitOnly,
                "Remove Disease requires a willing recipient within touch reach and line of effect",
            )?;
        }
        let caster_level = crate::concentration::default_sla_caster_level(d)?;
        let allowance = level / 3 - 1;
        DailyCounter {
            spent: d
                .encounter_ledger
                .weekly_resource_spent("paladin_remove_disease"),
            capacity: allowance,
        }
        .require_available(1, "No weekly Remove Disease uses remain")?;
        if request.defensive_die.is_none() && !request.threats_resolved {
            return Err(EngineError::rule_failure(
                "Resolve ordinary spell-like activation threats or supply defensive Concentration before Remove Disease",
            ));
        }
        Ok(ValidatedRemoveDisease {
            snapshot,
            caster_level,
            allowance,
        })
    }

    fn finish_remove_disease_ledger(
        &self,
        d: &CharacterDraft,
        mut next_ledger: EncounterLedger,
        state: pcgen_core::class_play::ClassPlay,
        success: bool,
        facts: Vec<String>,
        clear_diseased_target: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let mut play = finish_checked(state, success, facts)?;
        crate::necromancy::ledger::sync_paladin_to_ledger(self, d, &play.state, &mut next_ledger)?;
        if let Some(cured_target) = clear_diseased_target {
            next_ledger
                .remove_condition(&ActorId::new(cured_target), &ConditionId::new("diseased"));
        }
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    pub fn paladin_remove_disease_with_environment(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let _ = crate::necromancy::ledger::require_ledger_pool_available(
            &next_ledger,
            &ActorId::new("self"),
            &PoolId::new(crate::necromancy::ledger::PALADIN_REMOVE_DISEASE_POOL_ID),
            "No weekly Remove Disease uses remain",
        )?;
        let staged = d.clone();
        let target = request.target;
        let had_disease_before = staged
            .class_play
            .divine
            .necromancy
            .diseases
            .iter()
            .any(|case| case.target == target);
        let ValidatedRemoveDisease {
            snapshot,
            caster_level,
            allowance,
        } = self.validate_remove_disease_access(&staged, request)?;
        let key = "paladin_remove_disease";
        let mut facts = Vec::new();
        let mut state = staged.class_play.clone();
        let mut passed = if let Some(die) = request.defensive_die {
            let event = format!("remove-disease-defensive:{}", staged.class_play.revision);
            let check = resolve_concentration_check(
                self,
                &staged,
                &mut state,
                &mut next_ledger,
                ConcentrationCheckRequest {
                    die,
                    dc: 18,
                    event: &event,
                    source: "Actual defensive Remove Disease activation",
                    combat_casting: true,
                },
                &mut facts,
            )?;
            facts.push(format!(
                "Defensive Remove Disease: Concentration {} vs DC 18; passed {}. Spell level three and eligible Combat Casting included.",
                check.total, check.passed
            ));
            check.passed
        } else {
            true
        };
        if passed {
            passed = resolve_sla_activation_injuries_checked(
                self,
                &staged,
                &mut state,
                &mut next_ledger,
                3,
                request.injuries,
                &mut facts,
            )?;
        }
        if passed {
            passed = resolve_sla_environment_checks_checked(
                self,
                &staged,
                &mut state,
                &mut next_ledger,
                3,
                request.environment,
                &mut facts,
            )?;
        }
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        let prior_weekly = next_ledger.weekly_resource_spent(key);
        if prior_weekly >= allowance {
            return Err(EngineError::rule_failure(
                "No weekly Remove Disease uses remain",
            ));
        }
        let next_weekly = prior_weekly
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Weekly Remove Disease expenditure overflow"))?;
        next_ledger.set_weekly_resource_spent(key, next_weekly);
        let weekly = DailyCounter {
            spent: next_weekly,
            capacity: allowance,
        };
        if passed {
            passed = resolve_grappled_casting_check_checked(
                self,
                &staged,
                &mut state,
                &mut next_ledger,
                3,
                &mut facts,
            )?;
        }
        if !passed {
            facts.push(format!(
                "Remove Disease activation failed; standard action and weekly use {}/{allowance} remain spent. No disease or condition was cured.",
                weekly.spent
            ));
            return self.finish_remove_disease_ledger(
                &staged,
                next_ledger,
                state,
                false,
                facts,
                None,
            );
        }
        if !self.resolve_remove_disease_sr_and_save_checked(
            &staged,
            &snapshot,
            request,
            caster_level,
            &mut facts,
        )? {
            return self.finish_remove_disease_ledger(
                &staged,
                next_ledger,
                state,
                false,
                facts,
                None,
            );
        }
        // Special disease cure restrictions are retained until their separate
        // prerequisite has been resolved and removed from the scene record.
        for case in state
            .divine
            .necromancy
            .diseases
            .iter()
            .filter(|case| case.target == target)
        {
            if let Some(minimum) = &case.remove_disease_minimum {
                if minimum.caster_level == 0 || minimum.source.trim().is_empty() {
                    return Err(EngineError::missing_evidence(
                        "Disease cure minimum lacks valid source evidence",
                    ));
                }
                facts.push(format!(
                    "{}: Remove Disease requires CL {}; actual CL {caster_level}; source {}",
                    case.rule.name, minimum.caster_level, minimum.source
                ));
            }
        }
        let (removed, remaining) =
            cure_unblocked_diseases(&mut state, &next_ledger, target, Some(caster_level));
        // Only a recorded successful cure establishes that the corresponding
        // generic disease marker can end. A source-less flag alone is not a
        // structured disease case and must not bypass special cure rules.
        if removed > 0 && remaining == 0 {
            state
                .scene
                .encounter
                .conditions
                .retain(|condition| condition.target != target || condition.name != "diseased");
        }
        facts.push(format!(
            "Remove Disease: cured {removed} recorded diseases; {remaining} cure-restricted cases remain; weekly uses {}/{allowance}",
            weekly.spent
        ));
        facts.push("Existing damage and drain remain; special cure restrictions and reinfection remain possible. A generic diseased marker is cleared only after a recorded cure leaves no disease cases; source-less markers need source-specific resolution. Parasites, unregistered source-spell distractions and source-specific save rerolls remain outside this component path.".into());
        let clear_target = (had_disease_before && remaining == 0).then_some(target);
        self.finish_remove_disease_ledger(&staged, next_ledger, state, true, facts, clear_target)
    }

    fn resolve_remove_disease_sr_and_save_checked(
        &self,
        d: &CharacterDraft,
        snapshot: &crate::CharacterSnapshot,
        request: PaladinRemoveDiseaseRequest<'_>,
        caster_level: i32,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let penetration = spell_penetration_feat_bonus(self, d, snapshot);
        match resolve_sr_check(
            self,
            d,
            SrCheckRequest {
                target: request.target,
                caster_level,
                penetration_bonus: penetration,
                sr_die: request.sr_die,
                resistance_lowered: request.resistance_lowered,
                missing_die_message:
                    "Supply the actual caster-level d20 against nonwaived spell resistance",
            },
        )? {
            SrOutcome::NotApplicable => {}
            SrOutcome::BlockedBySpellImmunity => {
                facts.push("Remove Disease was blocked by active SR-style spell immunity; standard action and weekly use remain spent. No cure occurred.".into());
                return Ok(false);
            }
            SrOutcome::Checked {
                die,
                caster_level,
                penetration_bonus,
                total,
                target_sr,
                penetrated,
            } => {
                facts.push(format!(
                    "Remove Disease SR: {die} + SLA caster level {caster_level} + penetration {penetration_bonus} = {total} vs {target_sr}. Natural 1/20 are not automatic; caster level uses actual HD, negative levels and Hamper Magic, not half Paladin spellcasting level."
                ));
                if !penetrated {
                    facts.push("Spell resistance prevented every cure; standard action and weekly use remain spent.".into());
                    return Ok(false);
                }
            }
        }
        if request.save_waived {
            if request.fortitude_die.is_some() {
                return Err(EngineError::invalid_input(
                    "Choose either voluntary save waiver or an actual Fortitude roll, not both",
                ));
            }
            facts.push("Recipient explicitly forgoes the harmless Fortitude save; willingness to be touched alone did not waive it.".into());
        } else {
            let charisma = crate::necromancy::score(&d.class_play, "self", "CHA")?;
            let dc = 13i64 + i64::from((charisma - 10).div_euclid(2));
            let spirit = self.spirit_shaman_target_eligibility(d, "self", None)?;
            let spirit_delta = self.spirit_blessing_save_delta(
                d,
                request.target,
                pcgen_core::magic::SaveKind::Fortitude,
                Some(spirit),
            )?;
            let outcome = resolve_save_vs_dc(
                self,
                d,
                SaveCheckRequest {
                    target: request.target,
                    kind: pcgen_core::magic::SaveKind::Fortitude,
                    dc,
                    die: request.fortitude_die,
                    adjustments: SpellSaveAdjustments {
                        spirit_resistance: spirit_delta,
                        ..Default::default()
                    },
                    missing_die_message:
                        "Confirm voluntary save waiver or supply the recipient's actual Fortitude d20",
                },
            )?;
            facts.push(format!(
                "Remove Disease harmless Fortitude: {} + {} vs DC {}; saved {}. SLA DC uses spell level 3 and current Charisma, not Paladin spellcasting Wisdom. Actual spirit-source ward adjustment included when applicable.",
                outcome.die, outcome.total_bonus, outcome.dc, outcome.saved
            ));
            if outcome.saved {
                facts.push("Recipient negated the cure; standard action and weekly use remain spent. Disease and condition records are unchanged.".into());
                return Ok(false);
            }
        }
        Ok(true)
    }
}
