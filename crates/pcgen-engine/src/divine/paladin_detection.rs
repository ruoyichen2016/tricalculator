//! PHB Paladin Detect Evil; SRD Detect Evil aura table and staged reports.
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
use pcgen_core::tactics::{EvilAura, EvilAuraKind};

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
}
