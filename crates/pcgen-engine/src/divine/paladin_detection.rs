//! PHB Paladin Detect Evil; SRD Detect Evil aura table and staged reports.
pub use crate::spirit_detection::{DetectionActionMode, DetectionLedgerResult};
use crate::{
    class_play::PlayResult,
    spirit_detection::detection_scan::{
        aura_power_name, compute_lingering_expiry, hampered_sla_caster_level,
        has_overwhelming_stun_trigger, strongest_aura_name, tier_from_thresholds, ActivationChecks,
        ConeBarrierCheck, DetectionProfile, DetectionScanEngine, DetectionSlot,
        ImmediateRound1Input, LingeringAuraSpec, StudyExecutionInput, StudyOutcome,
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::EncounterCondition,
    encounter_ledger::EncounterLedger,
    mechanisms::{ActionEconomyCost, ActorId, ConditionId, MechanismSpec},
    tactics::{EvilAura, EvilAuraKind},
};

/// Caller request for PF1 Paladin at-will Move-action single-target *Detect Evil* focus
/// (PF1 CRB p.60: immediate Round-3 aura strength against one creature/item within 60 ft).
#[derive(Debug, Clone, Copy)]
pub struct PaladinMoveFocusRequest<'a> {
    pub target_id: &'a str,
    /// Present if the focused creature/item carries an evil or lingering evil aura; `None` if non-evil.
    pub aura: Option<&'a EvilAura>,
    pub suppressed: bool,
}

/// Deterministic outcome of PF1 Paladin Move-action *Detect Evil* focus across `ClassPlay`
/// and `EncounterLedger`.
#[derive(Debug)]
pub struct PaladinMoveFocusOutcome {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
    pub action_cost: ActionEconomyCost,
    pub effective_study_rounds: u32,
    pub evil_detected: bool,
    pub aura_strength: &'static str,
    pub stunned_by_overwhelming_aura: bool,
    pub evicted_clocks: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
pub struct PaladinDetectEvilRequest<'a> {
    pub area: &'a str,
    pub auras: &'a [EvilAura],
    pub suppressed: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}

const PALADIN_DETECT_EVIL: DetectionProfile = DetectionProfile {
    slot: DetectionSlot::Evil,
    title: "Detect Evil",
    slug: "detect-evil",
    residual_name: "dim residual",
    fallback_name: "unknown",
    trim_area: false,
    spend_standard_first: true,
    end_fact: "Detect Evil concentration ended; no action, slot or daily-use refund.",
};

fn visible_auras<'a>(
    state: &pcgen_core::class_play::ClassPlay,
    auras: &'a [EvilAura],
) -> EngineResult<Vec<(&'a EvilAura, u32, u32)>> {
    if auras.len() > 1000 {
        return Err(EngineError::invalid_input(
            "Supply at most 1000 sourced evil aura facts",
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut result = vec![];
    for aura in auras {
        if aura.id.trim().is_empty()
            || aura.id.len() > 200
            || !seen.insert(&aura.id)
            || aura.source.trim().is_empty()
            || aura.source.len() > 4000
            || aura.categories.len() > 5
        {
            return Err(EngineError::invalid_input(
                "Use distinct bounded evil aura identities, a source and applicable aura categories",
            ));
        }
        let check = ConeBarrierCheck {
            within_cone: aura.within_cone,
            distance_feet: aura.distance_feet,
            stone_inches: aura.stone_inches,
            metal_inches: aura.metal_inches,
            lead_sheet: aura.lead_sheet,
            wood_or_dirt_inches: aura.wood_or_dirt_inches,
        };
        if let Some(residual) = state.combat.tactics.lingering_evil_auras.get(&aura.id) {
            if residual.expires > state.scene.encounter.seconds && check.penetrates_cone() {
                result.push((aura, 0, 0));
            }
            continue;
        }
        if aura.categories.is_empty() {
            return Err(EngineError::missing_evidence(
                "Active evil auras require their source categories/levels",
            ));
        }
        let mut power = 0;
        let mut strongest_level = 0;
        for (kind, level) in &aura.categories {
            if *level == 0 || *level > 10000 {
                return Err(EngineError::invalid_input(
                    "Aura HD/class/caster levels must be 1–10000",
                ));
            }
            let thresholds = match kind {
                EvilAuraKind::Creature => [10, 25, 50],
                EvilAuraKind::Undead | EvilAuraKind::Magic => [2, 8, 20],
                EvilAuraKind::Outsider | EvilAuraKind::EvilCleric => [1, 4, 10],
            };
            let candidate = tier_from_thresholds(*level, thresholds);
            if candidate > power {
                power = candidate;
                strongest_level = *level;
            } else if candidate == power {
                strongest_level = strongest_level.max(*level);
            }
        }
        if check.penetrates_cone() {
            result.push((aura, power, strongest_level));
        }
    }
    Ok(result)
}

fn power_name(power: u32) -> &'static str {
    aura_power_name(
        power,
        PALADIN_DETECT_EVIL.residual_name,
        PALADIN_DETECT_EVIL.fallback_name,
    )
}

impl Engine {
    pub fn record_lingering_evil_aura_checked(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
        original_power: u32,
        ended_at: u64,
        die: u32,
    ) -> EngineResult<PlayResult> {
        let (_, expires) = compute_lingering_expiry(
            d.class_play.scene.encounter.seconds,
            LingeringAuraSpec {
                id,
                source,
                max_source_len: 4000,
                ended_at,
                die,
                already_recorded: d
                    .class_play
                    .combat
                    .tactics
                    .lingering_evil_auras
                    .contains_key(id),
                invalid_message: "Record a unique ended evil source, original power 1–4, past/current end time and one d6",
                overflow_message: "Residual evil duration overflow",
            },
            || Ok(original_power),
        )?;
        let mut state = d.class_play.clone();
        state.combat.tactics.lingering_evil_auras.insert(
            id.into(),
            pcgen_core::tactics::LingeringEvilAura {
                source: source.into(),
                original_power,
                ended_at,
                expires,
                die,
            },
        );
        DetectionScanEngine::finish(
            state,
            true,
            vec![format!(
                "Evil aura {id}: source ended at {ended_at}, frozen d6 {die}, dim residual until {expires}. The source is not restored and residual evil cannot trigger overwhelming-aura stun."
            )],
        )
    }

    pub fn record_lingering_evil_aura(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
        original_power: u32,
        ended_at: u64,
        die: u32,
    ) -> Result<PlayResult, String> {
        self.record_lingering_evil_aura_checked(d, id, source, original_power, ended_at, die)
            .map_err(Into::into)
    }

    pub fn resolve_detect_evil_injury_checked(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> EngineResult<PlayResult> {
        DetectionScanEngine::resolve_injury_checked(self, d, index, die, &PALADIN_DETECT_EVIL)
    }

    pub fn resolve_detect_evil_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> Result<PlayResult, String> {
        self.resolve_detect_evil_injury_checked(d, index, die)
            .map_err(Into::into)
    }

    pub fn activate_paladin_detect_evil(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
    ) -> Result<PlayResult, String> {
        self.activate_paladin_detect_evil_with_context(
            d,
            PaladinDetectEvilRequest {
                area,
                auras,
                suppressed,
                defensive_die,
                threats_resolved,
                injuries: &[],
                environment: &[],
            },
        )
    }

    pub fn activate_paladin_detect_evil_with_context_checked(
        &self,
        d: &CharacterDraft,
        request: PaladinDetectEvilRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let PaladinDetectEvilRequest {
            area,
            auras,
            suppressed,
            defensive_die,
            threats_resolved,
            injuries,
            environment,
        } = request;
        DetectionScanEngine::require_activation_guards(d, false, true)?;
        let area_invalid = area.trim().is_empty() || area.len() > 1000;
        if !crate::paladin::active(d)
            || suppressed
            || !crate::dragon_aura::conscious_source(&d.class_play)
            || d.class_play.scene.encounter.rage.is_some()
            || area_invalid
            || d.class_play.combat.tactics.paladin_evil_detection.is_some()
        {
            let msg = "Detect Evil requires an active Paladin, unsuppressed SLA, concentration, a bounded area and no prior detection session";
            return Err(if area_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::missing_evidence(
                "Resolve activation threats or provide defensive Concentration",
            ));
        }
        let visible = visible_auras(&d.class_play, auras)?;
        let cl = hampered_sla_caster_level(
            &d.class_play,
            d.total_level(),
            "SLA caster level overflow",
            "Invalid SLA caster level",
        )?;
        let success_fact = format!(
            "Detect Evil first round: evil present {}. CL {cl}; at will, no slot or daily use; one standard action spent.",
            !visible.is_empty()
        );
        DetectionScanEngine::activate_immediate_round1(
            self,
            d,
            &PALADIN_DETECT_EVIL,
            ImmediateRound1Input {
                area,
                caster_level: cl,
                checks: ActivationChecks {
                    defensive_die,
                    injuries,
                    environment,
                    clear_other_unguided: Some(DetectionSlot::Magic),
                },
                success_fact: &success_fact,
                failure_fact: "Detect Evil activation failed its Concentration check; action spent, no information or session created.",
            },
        )
    }

    pub fn activate_paladin_detect_evil_with_context(
        &self,
        d: &CharacterDraft,
        request: PaladinDetectEvilRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.activate_paladin_detect_evil_with_context_checked(d, request)
            .map_err(Into::into)
    }

    pub fn study_paladin_detect_evil(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.study_paladin_detect_evil_with_grapple(d, area, auras, suppressed, None)
    }

    pub fn study_paladin_detect_evil_with_grapple(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
        grapple_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.study_paladin_detect_evil_with_context(d, area, auras, suppressed, grapple_die, &[])
    }

    pub fn study_paladin_detect_evil_with_context_checked(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::rule_failure)?;
        crate::combat::require_attention(d).map_err(EngineError::rule_failure)?;
        let context =
            DetectionScanEngine::validate_study_session(d, &PALADIN_DETECT_EVIL, area, |_| {
                if !crate::paladin::active(d)
                    || suppressed
                    || !crate::dragon_aura::conscious_source(&d.class_play)
                    || d.class_play.scene.encounter.rage.is_some()
                {
                    return Err(EngineError::rule_failure(
                        PALADIN_DETECT_EVIL.timing_window_msg(),
                    ));
                }
                Ok(())
            })?;
        let visible = visible_auras(&d.class_play, auras)?;
        DetectionScanEngine::execute_study_round(
            self,
            d,
            &PALADIN_DETECT_EVIL,
            StudyExecutionInput {
                area,
                grapple_die,
                environment,
                context,
            },
            |_state, rounds, round_facts| {
                let round1 = format!(
                    "Detect Evil round {rounds}: evil present {}.",
                    !visible.is_empty()
                );
                if rounds >= 2 {
                    round_facts.push(format!(
                        "{} evil auras; strongest {}.",
                        visible.len(),
                        strongest_aura_name(
                            visible.iter().map(|(_, p, _)| *p),
                            &PALADIN_DETECT_EVIL,
                        )
                    ));
                    if has_overwhelming_stun_trigger(
                        d.total_level(),
                        visible.iter().map(|(_, p, lvl)| (*p, *lvl)),
                    ) {
                        return Ok((
                            round1,
                            StudyOutcome::OverwhelmingStun {
                                source: "Detect Evil overwhelming aura",
                                fact: "Overwhelming evil at least twice character level stuns this good observer for one round and ends detection.",
                            },
                        ));
                    }
                }
                if rounds >= 3 {
                    for &(aura, power, _) in &visible {
                        round_facts.push(format!(
                            "Aura {}: {}; {}. Source: {}.",
                            aura.id,
                            power_name(power),
                            if aura.in_line_of_sight {
                                "location discerned"
                            } else {
                                "direction only; exact location not discerned"
                            },
                            aura.source
                        ));
                    }
                }
                Ok((round1, StudyOutcome::Continue))
            },
        )
    }

    pub fn study_paladin_detect_evil_with_context(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        self.study_paladin_detect_evil_with_context_checked(
            d,
            area,
            auras,
            suppressed,
            grapple_die,
            environment,
        )
        .map_err(Into::into)
    }

    pub fn end_paladin_detect_evil_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        DetectionScanEngine::end_session_checked(d, &PALADIN_DETECT_EVIL)
    }

    pub fn end_paladin_detect_evil(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.end_paladin_detect_evil_checked(d).map_err(Into::into)
    }

    /// Build the declarative `MechanismIR` spec for Paladin *Detect Evil*.
    ///
    /// - Under 3.5e (`Dnd35Opposed`), only `DetectionActionMode::StandardCone` is legal.
    /// - Under PF1 (`Pf1CmbCmd`), both `StandardCone` (3-round cone) and `Pf1MoveFocus`
    ///   (Move-action single-target immediate Round-3 focus) are legal.
    pub fn paladin_detect_evil_mechanism_spec(
        &self,
        d: &CharacterDraft,
        mode: DetectionActionMode,
    ) -> EngineResult<MechanismSpec> {
        if !crate::paladin::active(d) {
            return Err(EngineError::rule_failure(
                "Detect Evil requires an active Paladin",
            ));
        }
        if mode == DetectionActionMode::Pf1MoveFocus
            && !DetectionScanEngine::is_pf1_detection_lens(self.pack(), d)
        {
            return Err(EngineError::rule_failure(
                "Move-action single-target Detect Evil focus requires a Pathfinder 1e rule lens; D&D 3.5e Detect Evil requires standard-action 3-round concentration",
            ));
        }
        let cl = hampered_sla_caster_level(
            &d.class_play,
            d.total_level(),
            "SLA caster level overflow",
            "Invalid SLA caster level",
        )?;
        Ok(DetectionScanEngine::build_mechanism_spec(
            DetectionSlot::Evil,
            cl,
            mode,
            None,
        ))
    }

    /// Activate standard 3-round Paladin *Detect Evil* cone (Round 1) and mirror its sustained
    /// clock onto `EncounterLedger` via `MechanismVm`.
    pub fn activate_paladin_detect_evil_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        request: PaladinDetectEvilRequest<'_>,
    ) -> EngineResult<DetectionLedgerResult> {
        let play = self.activate_paladin_detect_evil_with_context_checked(d, request)?;
        let caster_level = play
            .state
            .combat
            .tactics
            .paladin_evil_detection
            .as_ref()
            .map(|s| s.caster_level)
            .unwrap_or_else(|| d.total_level().max(1));
        if !play.success {
            return Ok(DetectionLedgerResult {
                play,
                ledger: ledger.clone(),
                action_cost: ActionEconomyCost::Standard,
                studied_rounds: 0,
                clock_active: false,
                guided: false,
                evicted_clocks: Vec::new(),
            });
        }
        let spec = DetectionScanEngine::build_mechanism_spec(
            DetectionSlot::Evil,
            caster_level,
            DetectionActionMode::StandardCone,
            None,
        );
        let (mut next_ledger, evicted_clocks) = DetectionScanEngine::start_ledger_session(
            ledger,
            spec,
            None,
            play.state.scene.encounter.seconds,
            None,
        )?;
        clear_detect_evil_focus_marks(&mut next_ledger);
        Ok(DetectionLedgerResult {
            play,
            ledger: next_ledger,
            action_cost: ActionEconomyCost::Standard,
            studied_rounds: 1,
            clock_active: true,
            guided: false,
            evicted_clocks,
        })
    }

    /// Study an ongoing standard 3-round Paladin *Detect Evil* cone (Rounds 2–3) and mirror
    /// progression, cessation, or overwhelming-aura stun onto `EncounterLedger`.
    pub fn study_paladin_detect_evil_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
    ) -> EngineResult<DetectionLedgerResult> {
        let caster_level = d
            .class_play
            .combat
            .tactics
            .paladin_evil_detection
            .as_ref()
            .map(|s| s.caster_level)
            .unwrap_or_else(|| d.total_level().max(1));
        let play = self.study_paladin_detect_evil_with_context_checked(
            d,
            area,
            auras,
            suppressed,
            None,
            &[],
        )?;
        let (next_ledger, studied_rounds, clock_active, guided) =
            DetectionScanEngine::sync_study_outcome_to_ledger(
                ledger,
                DetectionSlot::Evil,
                &play,
                caster_level,
            )?;
        Ok(DetectionLedgerResult {
            play,
            ledger: next_ledger,
            action_cost: if guided {
                ActionEconomyCost::NonAction
            } else {
                ActionEconomyCost::Standard
            },
            studied_rounds,
            clock_active,
            guided,
            evicted_clocks: Vec::new(),
        })
    }

    /// Execute PF1 Paladin at-will Move-action single-target *Detect Evil* focus (PF1 CRB p.60).
    ///
    /// Spends a Move action (leaving the Paladin's Standard action free on the same turn),
    /// focuses exclusively on `req.target_id` within 60 ft via a `(self, "detect_evil_focus", target)`
    /// relational mark in `EncounterLedger`, and immediately discloses Round-3 aura strength
    /// (still checking barrier penetration and overwhelming-aura stun).
    pub fn paladin_detect_evil_move_focus_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: PaladinMoveFocusRequest<'_>,
    ) -> EngineResult<PaladinMoveFocusOutcome> {
        if !DetectionScanEngine::is_pf1_detection_lens(self.pack(), d) {
            return Err(EngineError::rule_failure(
                "Move-action single-target Detect Evil focus requires a Pathfinder 1e rule lens; D&D 3.5e Detect Evil requires standard-action 3-round concentration",
            ));
        }
        DetectionScanEngine::require_activation_guards(d, false, true)?;
        let target_invalid = req.target_id.trim().is_empty() || req.target_id.len() > 200;
        if target_invalid {
            return Err(EngineError::invalid_input(
                "Move-action Detect Evil focus requires a non-empty bounded target ID",
            ));
        }
        if !crate::paladin::active(d)
            || req.suppressed
            || !crate::dragon_aura::conscious_source(&d.class_play)
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err(EngineError::rule_failure(
                "Move-action Detect Evil focus requires an active, conscious, unsuppressed Paladin outside Rage",
            ));
        }
        let self_actor = ActorId::new("self");
        for cond in ["unconscious", "stunned", "dazed", "paralyzed"] {
            if ledger.has_effective_condition(&self_actor, &ConditionId::new(cond)) {
                return Err(EngineError::rule_failure(format!(
                    "Cannot focus Detect Evil while {cond}"
                )));
            }
        }
        let aura_slice = req.aura.map(std::slice::from_ref).unwrap_or(&[]);
        let visible = visible_auras(&d.class_play, aura_slice)?;
        let cl = hampered_sla_caster_level(
            &d.class_play,
            d.total_level(),
            "SLA caster level overflow",
            "Invalid SLA caster level",
        )?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state)
            .map_err(EngineError::rule_failure)?;
        // Focusing on one creature/item replaces an active unguided cone session.
        if !DetectionSlot::Evil.is_guided(&state) {
            DetectionSlot::Evil.clear(&mut state);
        }
        let spec = DetectionScanEngine::build_mechanism_spec(
            DetectionSlot::Evil,
            cl,
            DetectionActionMode::Pf1MoveFocus,
            None,
        );
        let target_actor = ActorId::new(req.target_id);
        let (mut next_ledger, evicted_clocks) = DetectionScanEngine::start_ledger_session(
            ledger,
            spec,
            Some(target_actor),
            state.scene.encounter.seconds,
            None,
        )?;
        let stunned = has_overwhelming_stun_trigger(
            d.total_level(),
            visible.iter().map(|(_, power, level)| (*power, *level)),
        );
        let (evil_detected, aura_strength) = match visible.first() {
            Some(&(_, power, _)) => (true, power_name(power)),
            None => (false, "none"),
        };
        let mut facts = vec![format!(
            "PF1 Detect Evil move-action focus on {}: evil present {}, immediate round-3 strength {}. Standard action remains available; other targets in range are not scanned.",
            req.target_id, evil_detected, aura_strength
        )];
        if stunned {
            state.scene.encounter.conditions.push(EncounterCondition {
                source: "Detect Evil overwhelming aura".into(),
                target: "self".into(),
                name: "stunned".into(),
                remaining_seconds: Some(6),
                aura_radius_feet: None,
            });
            next_ledger
                .cease_clock(&ActorId::new("self"), DetectionSlot::Evil.clock_id())
                .map_err(DetectionScanEngine::map_ledger_error)?;
            clear_detect_evil_focus_marks(&mut next_ledger);
            next_ledger
                .apply_condition(
                    ActorId::new("self"),
                    format!("overwhelming_stun:detect_evil:{}", next_ledger.clock.round),
                    ConditionId::new("stunned"),
                    "Detect Evil overwhelming aura".to_string(),
                    Some(1),
                )
                .map_err(DetectionScanEngine::map_ledger_error)?;
            facts.push("Overwhelming evil at least twice character level stuns this good observer for one round and ends detection.".into());
        }
        let play = DetectionScanEngine::finish(state, !stunned, facts)?;
        Ok(PaladinMoveFocusOutcome {
            play,
            ledger: next_ledger,
            action_cost: ActionEconomyCost::Move,
            effective_study_rounds: 3,
            evil_detected,
            aura_strength,
            stunned_by_overwhelming_aura: stunned,
            evicted_clocks,
        })
    }

    /// Voluntarily end an active Paladin *Detect Evil* cone or Move-focus in both `ClassPlay`
    /// and `EncounterLedger`, ceasing its clock and clearing any active `detect_evil_focus` mark.
    pub fn end_paladin_detect_evil_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<DetectionLedgerResult> {
        let play = self.end_paladin_detect_evil_checked(d)?;
        let mut next_ledger = DetectionScanEngine::end_ledger_session(
            ledger,
            DetectionSlot::Evil,
            play.state.scene.encounter.seconds,
        )?;
        clear_detect_evil_focus_marks(&mut next_ledger);
        Ok(DetectionLedgerResult {
            play,
            ledger: next_ledger,
            action_cost: ActionEconomyCost::Free,
            studied_rounds: 0,
            clock_active: false,
            guided: false,
            evicted_clocks: Vec::new(),
        })
    }
}

fn clear_detect_evil_focus_marks(ledger: &mut EncounterLedger) {
    ledger.relational_marks.retain(|key, _| {
        !(key.source.as_str() == "self"
            && key.kind == crate::spirit_detection::DETECT_EVIL_FOCUS_MARK_KIND)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spirit_detection::DETECT_EVIL_FOCUS_MARK_KIND;
    use pcgen_core::{
        class_play::{SceneActor, TargetBody, TargetPath},
        encounter_ledger::{ClockInstanceKey, RelationalMarkKey},
        rule_lens::HorizonLens,
        AdvancementFrame,
    };
    use std::collections::BTreeMap;

    fn paladin_observer(levels: u32, pf1: bool) -> CharacterDraft {
        let mut d = CharacterDraft {
            id: "paladin".into(),
            name: "Paladin".into(),
            race_id: "Human".into(),
            alignment: "LG".into(),
            stats: BTreeMap::from([
                ("STR".into(), 16),
                ("DEX".into(), 10),
                ("CON".into(), 14),
                ("INT".into(), 10),
                ("WIS".into(), 12),
                ("CHA".into(), 16),
            ]),
            horizon_lens: if pf1 {
                Some(HorizonLens::pf1_core())
            } else {
                None
            },
            ..CharacterDraft::default()
        };
        for lvl in 1..=levels {
            d.advancement
                .push(AdvancementFrame::single(lvl, "Paladin", lvl, 10, 0));
        }
        d.class_play.scene.actors.insert(
            "self".into(),
            SceneActor {
                body: TargetBody::Living,
                creature_type: "Humanoid".into(),
                dead: false,
                allied: true,
                willing: true,
                unconscious: false,
                x: 0,
                y: 0,
                space: 5,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        d
    }

    #[test]
    fn detect_evil_35e_standard_cone_bridges_rounds_and_overwhelming_stun_to_ledger() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());
        let mut d = paladin_observer(5, false);
        // 3.5e forbids PF1 Move-action focus.
        assert!(engine
            .paladin_detect_evil_mechanism_spec(&d, DetectionActionMode::Pf1MoveFocus)
            .is_err());
        assert!(engine
            .paladin_detect_evil_move_focus_checked(
                &d,
                &EncounterLedger::new(),
                PaladinMoveFocusRequest {
                    target_id: "cultist",
                    aura: None,
                    suppressed: false,
                },
            )
            .is_err());

        let cultist = EvilAura {
            id: "cultist".into(),
            source: "Evil Cleric 5".into(),
            categories: vec![(EvilAuraKind::EvilCleric, 5)],
            distance_feet: 30,
            within_cone: true,
            in_line_of_sight: true,
            stone_inches: 0,
            metal_inches: 0,
            lead_sheet: false,
            wood_or_dirt_inches: 0,
        };
        let r1 = match engine.activate_paladin_detect_evil_with_ledger_checked(
            &d,
            &EncounterLedger::new(),
            PaladinDetectEvilRequest {
                area: "chapel",
                auras: std::slice::from_ref(&cultist),
                suppressed: false,
                defensive_die: None,
                threats_resolved: true,
                injuries: &[],
                environment: &[],
            },
        ) {
            Ok(res) => res,
            Err(err) => panic!("round 1 detect evil failed: {err}"),
        };
        assert_eq!(r1.action_cost, ActionEconomyCost::Standard);
        assert_eq!(r1.studied_rounds, 1);
        assert!(r1.clock_active);
        assert!(r1
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new("self", "detect_evil"))
            .is_some_and(|c| c.active));

        // Round 2 & Round 3 progress cleanly.
        d.class_play = r1.play.state;
        d.class_play.scene.encounter.seconds = 6;
        let r2 = match engine.study_paladin_detect_evil_with_ledger_checked(
            &d,
            &r1.ledger,
            "chapel",
            std::slice::from_ref(&cultist),
            false,
        ) {
            Ok(res) => res,
            Err(err) => panic!("round 2 detect evil failed: {err}"),
        };
        assert_eq!(r2.studied_rounds, 2);
        assert!(r2.clock_active);

        d.class_play = r2.play.state;
        d.class_play.scene.encounter.seconds = 12;
        let r3 = match engine.study_paladin_detect_evil_with_ledger_checked(
            &d,
            &r2.ledger,
            "chapel",
            &[cultist],
            false,
        ) {
            Ok(res) => res,
            Err(err) => panic!("round 3 detect evil failed: {err}"),
        };
        assert_eq!(r3.studied_rounds, 3);
        assert!(r3.clock_active);

        d.class_play = r3.play.state;
        let ended = match engine.end_paladin_detect_evil_with_ledger_checked(&d, &r3.ledger) {
            Ok(res) => res,
            Err(err) => panic!("end detect evil failed: {err}"),
        };
        assert!(!ended.clock_active);
        assert!(ended
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new("self", "detect_evil"))
            .is_some_and(|c| !c.active));

        // Overwhelming aura on Round 2 stuns self in EncounterLedger and ceases the clock.
        let pit_fiend = EvilAura {
            id: "fiend".into(),
            source: "Pit Fiend".into(),
            categories: vec![(EvilAuraKind::Outsider, 11)],
            distance_feet: 30,
            within_cone: true,
            in_line_of_sight: true,
            stone_inches: 0,
            metal_inches: 0,
            lead_sheet: false,
            wood_or_dirt_inches: 0,
        };
        let mut stun_draft = paladin_observer(5, false);
        let s1 = match engine.activate_paladin_detect_evil_with_ledger_checked(
            &stun_draft,
            &EncounterLedger::new(),
            PaladinDetectEvilRequest {
                area: "altar",
                auras: std::slice::from_ref(&pit_fiend),
                suppressed: false,
                defensive_die: None,
                threats_resolved: true,
                injuries: &[],
                environment: &[],
            },
        ) {
            Ok(res) => res,
            Err(err) => panic!("stun r1 failed: {err}"),
        };
        stun_draft.class_play = s1.play.state;
        stun_draft.class_play.scene.encounter.seconds = 6;
        let s2 = match engine.study_paladin_detect_evil_with_ledger_checked(
            &stun_draft,
            &s1.ledger,
            "altar",
            &[pit_fiend],
            false,
        ) {
            Ok(res) => res,
            Err(err) => panic!("stun r2 failed: {err}"),
        };
        assert!(!s2.play.success);
        assert!(!s2.clock_active);
        assert!(s2
            .ledger
            .has_effective_condition(&ActorId::new("self"), &ConditionId::new("stunned")));
    }

    #[test]
    fn detect_evil_pf1_move_action_focus_preserves_standard_action_and_tracks_exclusive_mark() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());
        let mut d = paladin_observer(5, true);
        let init = match engine.initialize_reactive_actions(&d) {
            Ok(r) => r,
            Err(err) => panic!("init reactive failed: {err}"),
        };
        d.class_play = init.state;
        let turn = match engine.begin_reactive_turn(&d, "turn_1") {
            Ok(r) => r,
            Err(err) => panic!("begin turn failed: {err}"),
        };
        d.class_play = turn.state;

        let spec = match engine
            .paladin_detect_evil_mechanism_spec(&d, DetectionActionMode::Pf1MoveFocus)
        {
            Ok(s) => s,
            Err(err) => panic!("pf1 move focus spec failed: {err}"),
        };
        assert_eq!(spec.action_cost, ActionEconomyCost::Move);

        let cultist = EvilAura {
            id: "cultist".into(),
            source: "Evil Cleric 5".into(),
            categories: vec![(EvilAuraKind::EvilCleric, 5)],
            distance_feet: 25,
            within_cone: true,
            in_line_of_sight: true,
            stone_inches: 0,
            metal_inches: 0,
            lead_sheet: false,
            wood_or_dirt_inches: 0,
        };
        let focus1 = match engine.paladin_detect_evil_move_focus_checked(
            &d,
            &EncounterLedger::new(),
            PaladinMoveFocusRequest {
                target_id: "cultist",
                aura: Some(&cultist),
                suppressed: false,
            },
        ) {
            Ok(o) => o,
            Err(err) => panic!("pf1 move focus failed: {err}"),
        };
        assert_eq!(focus1.action_cost, ActionEconomyCost::Move);
        assert_eq!(focus1.effective_study_rounds, 3);
        assert!(focus1.evil_detected);
        assert_eq!(focus1.aura_strength, "strong");
        assert!(!focus1.stunned_by_overwhelming_aura);
        // Move action consumed, Standard action remains completely free on turn 1!
        assert_eq!(
            focus1.play.state.combat.tactics.own_move_actions,
            Some((1, 1))
        );
        assert_eq!(
            focus1.play.state.combat.tactics.own_standard_action_turn,
            None
        );
        assert!(focus1
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                "self",
                DETECT_EVIL_FOCUS_MARK_KIND,
                "cultist",
            )));

        // Switching focus to a second target replaces the prior mark (exclusive single-target focus)
        // and respects lead-sheet barrier blocking.
        d.class_play = focus1.play.state;
        let lead_blocked = EvilAura {
            id: "chest".into(),
            lead_sheet: true,
            ..cultist
        };
        let focus2 = match engine.paladin_detect_evil_move_focus_checked(
            &d,
            &focus1.ledger,
            PaladinMoveFocusRequest {
                target_id: "chest",
                aura: Some(&lead_blocked),
                suppressed: false,
            },
        ) {
            Ok(o) => o,
            Err(err) => panic!("second move focus failed: {err}"),
        };
        assert!(!focus2.evil_detected);
        assert_eq!(focus2.aura_strength, "none");
        assert_eq!(focus2.ledger.relational_marks.len(), 1);
        assert!(focus2
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                "self",
                DETECT_EVIL_FOCUS_MARK_KIND,
                "chest",
            )));

        // Ending Detect Evil voluntarily also clears any active detect_evil_focus relational mark.
        let ended_focus =
            match engine.end_paladin_detect_evil_with_ledger_checked(&d, &focus2.ledger) {
                Ok(o) => o,
                Err(err) => panic!("end move focus failed: {err}"),
            };
        assert!(!ended_focus.clock_active);
        assert!(ended_focus.ledger.relational_marks.is_empty());

        // Focusing on an overwhelming outsider immediately stuns the PF1 Paladin in EncounterLedger
        // and clears the detect_evil_focus mark so no stale active focus lingers after stun.
        let mut d_stun = paladin_observer(5, true);
        let pit_fiend = EvilAura {
            id: "pit_fiend".into(),
            source: "Pit Fiend".into(),
            categories: vec![(EvilAuraKind::Outsider, 11)],
            distance_feet: 30,
            within_cone: true,
            in_line_of_sight: true,
            stone_inches: 0,
            metal_inches: 0,
            lead_sheet: false,
            wood_or_dirt_inches: 0,
        };
        d_stun.class_play.scene.encounter.seconds = 12;
        let focus_stun = match engine.paladin_detect_evil_move_focus_checked(
            &d_stun,
            &focus2.ledger,
            PaladinMoveFocusRequest {
                target_id: "pit_fiend",
                aura: Some(&pit_fiend),
                suppressed: false,
            },
        ) {
            Ok(o) => o,
            Err(err) => panic!("overwhelming move focus failed: {err}"),
        };
        assert!(focus_stun.stunned_by_overwhelming_aura);
        assert!(focus_stun
            .ledger
            .has_effective_condition(&ActorId::new("self"), &ConditionId::new("stunned")));
        assert!(focus_stun
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new("self", "detect_evil"))
            .is_some_and(|c| !c.active));
        assert!(!focus_stun
            .ledger
            .relational_marks
            .contains_key(&RelationalMarkKey::new(
                "self",
                DETECT_EVIL_FOCUS_MARK_KIND,
                "pit_fiend",
            )));
        assert!(focus_stun.ledger.relational_marks.is_empty());
    }
}
