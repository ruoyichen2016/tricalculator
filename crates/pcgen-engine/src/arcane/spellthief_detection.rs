//! CAd p.15 Detect Magic; SRD Detect Magic staged aura information.
pub use crate::spirit_detection::{DetectionActionMode, DetectionLedgerResult};
use crate::{
    class_play::PlayResult,
    spirit_detection::detection_scan::{
        aura_power_name, compute_lingering_expiry, hampered_sla_caster_level, strongest_aura_name,
        tier_from_thresholds, ActivationChecks, ConeBarrierCheck, DetectionProfile,
        DetectionScanEngine, DetectionSlot, LingeringAuraSpec, StudyExecutionInput, StudyOutcome,
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    encounter_ledger::EncounterLedger,
    mechanisms::{ActionEconomyCost, MechanismSpec, PoolId},
    tactics::{DetectMagicAura, SpellthiefDetectMagic},
};

/// Canonical `EncounterLedger` pool ID for limited-use class *Detect Magic* (Spellthief / Duskblade).
pub const DETECT_MAGIC_POOL_ID: &str = "detect_magic";

const DETECT_MAGIC: DetectionProfile = DetectionProfile {
    slot: DetectionSlot::Magic,
    title: "Detect Magic",
    slug: "detect-magic",
    residual_name: "dim",
    fallback_name: "unknown",
    trim_area: false,
    spend_standard_first: false,
    end_fact: "Spellthief Detect Magic ended; daily expenditure retained.",
};

pub(crate) fn strength(aura: &DetectMagicAura) -> EngineResult<u32> {
    if aura.id.trim().is_empty() || aura.source.trim().is_empty() {
        return Err(EngineError::invalid_input(
            "Supply each aura's identity and source",
        ));
    }
    original_strength(aura.spell_level, aura.item_caster_level)
}

pub(crate) fn original_strength(spell: Option<u32>, item: Option<u32>) -> EngineResult<u32> {
    let spell = spell.map(|level| tier_from_thresholds(level, [3, 6, 9]));
    let item = item.map(|level| tier_from_thresholds(level, [5, 11, 20]));
    spell.into_iter().chain(item).max().ok_or_else(|| {
        EngineError::missing_evidence("Supply a functioning spell level or magic-item caster level")
    })
}

pub(crate) fn name(power: u32) -> &'static str {
    aura_power_name(
        power,
        DETECT_MAGIC.residual_name,
        DETECT_MAGIC.fallback_name,
    )
}

#[derive(Debug, Clone, Copy)]
pub struct DetectMagicInitialAurasRequest<'a> {
    pub class: &'a str,
    pub area: &'a str,
    pub standard_available: bool,
    pub suppressed: bool,
    pub activation: &'a pcgen_core::tactics::DetectMagicActivation,
    pub auras: &'a [DetectMagicAura],
}

#[derive(Debug, Clone, Copy)]
pub struct LingeringMagicAuraRecord<'a> {
    pub id: &'a str,
    pub source: &'a str,
    pub spell_level: Option<u32>,
    pub item_level: Option<u32>,
    pub ended_at: u64,
    pub die: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct DetectMagicStudyRequest<'a> {
    pub area: &'a str,
    pub auras: &'a [DetectMagicAura],
    pub standard_available: bool,
    pub sla_suppressed: bool,
    pub grapple_die: Option<u32>,
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}

fn aura_cone_check(aura: &DetectMagicAura) -> ConeBarrierCheck {
    ConeBarrierCheck {
        within_cone: aura.within_cone,
        distance_feet: aura.distance_feet,
        stone_inches: aura.stone_inches,
        metal_inches: aura.metal_inches,
        lead_sheet: aura.lead_sheet,
        wood_or_dirt_inches: aura.wood_or_dirt_inches,
    }
}

fn require_self_capable(d: &CharacterDraft, incapable_msg: &'static str) -> EngineResult<()> {
    let actor = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
    if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
        return Err(EngineError::rule_failure(incapable_msg));
    }
    Ok(())
}

impl Engine {
    pub fn activate_detect_magic_with_initial_auras_checked(
        &self,
        d: &CharacterDraft,
        req: DetectMagicInitialAurasRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let DetectMagicInitialAurasRequest {
            class,
            area,
            standard_available,
            suppressed,
            activation,
            auras,
        } = req;
        if !matches!(class, "Spellthief" | "Warlock" | "Duskblade") {
            return Err(EngineError::invalid_input(
                "Choose Spellthief, Warlock or Duskblade as the native Detect Magic source",
            ));
        }
        let activated = self.activate_class_detect_magic_checked(
            d,
            class,
            area,
            standard_available,
            suppressed,
            activation,
        )?;
        if !activated.success {
            return Ok(activated);
        }
        let mut pending = d.clone();
        pending.class_play = activated.state;
        let mut reported =
            self.report_detect_magic_initial_round_checked(&pending, auras, suppressed)?;
        let mut facts = activated.facts;
        facts.extend(reported.facts);
        reported.facts = facts;
        Ok(reported)
    }

    pub fn activate_detect_magic_with_initial_auras(
        &self,
        d: &CharacterDraft,
        req: DetectMagicInitialAurasRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.activate_detect_magic_with_initial_auras_checked(d, req)
            .map_err(Into::into)
    }

    /// Complete the information step of the already paid activation action.
    pub fn report_detect_magic_initial_round_checked(
        &self,
        d: &CharacterDraft,
        auras: &[DetectMagicAura],
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        let session = d
            .class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Activate Detect Magic first"))?;
        let now = d.class_play.scene.encounter.seconds;
        let too_many = auras.len() > 1000;
        if suppressed
            || !crate::dragon_aura::conscious_source(&d.class_play)
            || session.rounds != 0
            || session.next_study.checked_sub(6) != Some(now)
            || session.expires <= now
            || session.injuries.iter().any(|i| i.passed != Some(true))
            || too_many
        {
            let msg = "Report the first-round aura facts once, at the successful activation's current second, after resolving any concentration injuries";
            return Err(if too_many {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut present = false;
        for aura in auras {
            if !ids.insert(&aura.id) || aura.spellcraft_die.is_some() {
                return Err(EngineError::invalid_input(
                    "Use distinct aura identities without school-identification dice in the first round",
                ));
            }
            if visible_magic_aura_power(d, aura, now)?.is_some() {
                present = true;
            }
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .spellthief_detect_magic
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Detection unavailable"))?
            .rounds = 1;
        DetectionScanEngine::finish(
            state,
            true,
            vec![format!(
                "Detect Magic first round: magical auras present {present}. Information belongs to the activation action already spent; no second action or daily use. Aura count, strength, location and schools are not yet revealed."
            )],
        )
    }

    pub fn report_detect_magic_initial_round(
        &self,
        d: &CharacterDraft,
        auras: &[DetectMagicAura],
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.report_detect_magic_initial_round_checked(d, auras, suppressed)
            .map_err(Into::into)
    }

    pub fn resolve_detect_magic_injury_checked(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> EngineResult<PlayResult> {
        DetectionScanEngine::resolve_injury_checked(self, d, index, die, &DETECT_MAGIC)
    }

    pub fn resolve_detect_magic_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> Result<PlayResult, String> {
        self.resolve_detect_magic_injury_checked(d, index, die)
            .map_err(Into::into)
    }

    pub fn record_lingering_magic_aura_checked(
        &self,
        d: &CharacterDraft,
        req: LingeringMagicAuraRecord<'_>,
    ) -> EngineResult<PlayResult> {
        let LingeringMagicAuraRecord {
            id,
            source,
            spell_level,
            item_level,
            ended_at,
            die,
        } = req;
        let (power, expires) = compute_lingering_expiry(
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
                    .lingering_magic_auras
                    .contains_key(id),
                invalid_message: "Supply a unique ended-aura identity, source, actual past ending time and one duration d6; recorded durations cannot be rerolled",
                overflow_message: "Lingering aura time overflow",
            },
            || original_strength(spell_level, item_level),
        )?;
        let mut state = d.class_play.clone();
        state.combat.tactics.lingering_magic_auras.insert(
            id.into(),
            pcgen_core::tactics::LingeringMagicAura {
                source: source.into(),
                original_strength: power,
                ended_at,
                expires,
                duration_die: die,
            },
        );
        DetectionScanEngine::finish(
            state,
            true,
            vec![format!(
                "Ended aura {id}: original {}, one frozen d6 {die}, dim residual expires at second {expires}. This record is residual evidence, not an active spell or item power.",
                name(power)
            )],
        )
    }

    pub fn record_lingering_magic_aura(
        &self,
        d: &CharacterDraft,
        req: LingeringMagicAuraRecord<'_>,
    ) -> Result<PlayResult, String> {
        self.record_lingering_magic_aura_checked(d, req)
            .map_err(Into::into)
    }

    pub fn start_spellthief_detect_magic(
        &self,
        d: &CharacterDraft,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.activate_spellthief_detect_magic(
            d,
            area,
            standard_available,
            sla_suppressed,
            &Default::default(),
        )
    }

    pub fn activate_spellthief_detect_magic_checked(
        &self,
        d: &CharacterDraft,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
        activation: &pcgen_core::tactics::DetectMagicActivation,
    ) -> EngineResult<PlayResult> {
        self.activate_class_detect_magic_checked(
            d,
            "Spellthief",
            area,
            standard_available,
            sla_suppressed,
            activation,
        )
    }

    pub fn activate_spellthief_detect_magic(
        &self,
        d: &CharacterDraft,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
        activation: &pcgen_core::tactics::DetectMagicActivation,
    ) -> Result<PlayResult, String> {
        self.activate_spellthief_detect_magic_checked(
            d,
            area,
            standard_available,
            sla_suppressed,
            activation,
        )
        .map_err(Into::into)
    }

    pub fn activate_warlock_detect_magic_checked(
        &self,
        d: &CharacterDraft,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
        activation: &pcgen_core::tactics::DetectMagicActivation,
    ) -> EngineResult<PlayResult> {
        self.activate_class_detect_magic_checked(
            d,
            "Warlock",
            area,
            standard_available,
            sla_suppressed,
            activation,
        )
    }

    pub fn activate_warlock_detect_magic(
        &self,
        d: &CharacterDraft,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
        activation: &pcgen_core::tactics::DetectMagicActivation,
    ) -> Result<PlayResult, String> {
        self.activate_warlock_detect_magic_checked(
            d,
            area,
            standard_available,
            sla_suppressed,
            activation,
        )
        .map_err(Into::into)
    }

    fn activate_class_detect_magic_checked(
        &self,
        d: &CharacterDraft,
        class: &str,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
        activation: &pcgen_core::tactics::DetectMagicActivation,
    ) -> EngineResult<PlayResult> {
        DetectionScanEngine::require_activation_guards(d, true, false)?;
        let level = d.level_in_class(class);
        let at_will = class == "Warlock";
        let area_invalid = area.trim().is_empty() || area.len() > 1000;
        if level < if class == "Duskblade" { 1 } else { 2 }
            || !standard_available
            || sla_suppressed
            || area_invalid
            || d.class_play.scene.encounter.rage.is_some()
        {
            let msg = "Detect Magic requires its actual source-class acquisition level and an available standard action, an unsuppressed spell-like ability, concentration and an area identity";
            return Err(if area_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        require_self_capable(
            d,
            "The actor cannot activate this mental spell-like ability",
        )?;
        if d.class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .is_some()
        {
            return Err(EngineError::rule_failure(
                "End the existing detection first",
            ));
        }
        let (cap, resource_key, spent) = self.detect_magic_daily_pool_checked(d, class, at_will)?;
        let caster_level = hampered_sla_caster_level(
            &d.class_play,
            level,
            "Detect Magic caster level overflow",
            "Invalid Detect Magic caster level",
        )?;
        let injuries = activation
            .injuries
            .iter()
            .map(|i| pcgen_core::spelltheft::SpellLikeActivationInjury {
                hit_id: i.hit_id.clone(),
                die: i.die,
            })
            .collect::<Vec<_>>();
        let mut facts = vec![];
        let mut state = d.class_play.clone();
        let succeeded = DetectionScanEngine::run_activation_concentration(
            self,
            d,
            &mut state,
            &DETECT_MAGIC,
            ActivationChecks {
                defensive_die: activation.defensive_die,
                injuries: &injuries,
                environment: &activation.environment,
                clear_other_unguided: Some(DetectionSlot::Evil),
            },
            &mut facts,
        )?;
        if !at_will {
            state
                .scene
                .resources
                .daily
                .insert(resource_key.into(), spent + 1);
        }
        if succeeded {
            let timing = DetectionScanEngine::compute_session_timing(
                state.scene.encounter.seconds,
                caster_level,
                &DETECT_MAGIC,
            )?;
            state.combat.tactics.spellthief_detect_magic = Some(SpellthiefDetectMagic {
                guide_source: None,
                school_results: Default::default(),
                source_class: Some(class.into()),
                injuries: vec![],
                caster_level,
                expires: timing.expires,
                concentration_until: timing.next_study,
                area: area.into(),
                rounds: 0,
                next_study: timing.next_study,
            });
        }
        let resource = if at_will {
            "at-will Warlock ability; no daily use spent".into()
        } else {
            format!(
                "{class} daily pool {resource_key}: use {}/{cap} spent even on failure",
                spent + 1
            )
        };
        facts.push(format!(
            "Detect Magic activation success {succeeded}: {resource}, caster level {caster_level} including Hamper Magic, standard action. No components, armor failure or spell slots; successful concentration lasts up to {caster_level} minutes."
        ));
        DetectionScanEngine::finish(state, succeeded, facts)
    }

    fn detect_magic_daily_pool_checked(
        &self,
        d: &CharacterDraft,
        class: &str,
        at_will: bool,
    ) -> EngineResult<(u32, &'static str, u32)> {
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::missing_evidence(
                snapshot.diagnostics.join("; "),
            ));
        }
        let cap = if class == "Duskblade" {
            let int = snapshot
                .stats
                .get("INT")
                .ok_or_else(|| EngineError::missing_evidence("Intelligence unavailable"))?;
            (3 + (*int - 10).div_euclid(2)).max(0) as u32
        } else {
            let cha = snapshot
                .stats
                .get("CHA")
                .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?;
            (*cha - 10).div_euclid(2).max(1) as u32
        };
        let resource_key = if class == "Duskblade" {
            "Duskblade: Arcane Attunement"
        } else {
            "spellthief_detect_magic"
        };
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get(resource_key)
            .copied()
            .unwrap_or(0);
        if !at_will && spent >= cap {
            return Err(EngineError::rule_failure(
                "No uses remain in the selected Detect Magic source's daily pool",
            ));
        }
        Ok((cap, resource_key, spent))
    }

    pub fn study_spellthief_detect_magic(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[DetectMagicAura],
        standard_available: bool,
        sla_suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.study_spellthief_detect_magic_with_grapple(
            d,
            area,
            auras,
            standard_available,
            sla_suppressed,
            None,
        )
    }

    pub fn study_spellthief_detect_magic_with_grapple(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[DetectMagicAura],
        standard_available: bool,
        sla_suppressed: bool,
        grapple_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.study_spellthief_detect_magic_with_context(
            d,
            DetectMagicStudyRequest {
                area,
                auras,
                standard_available,
                sla_suppressed,
                grapple_die,
                environment: &[],
            },
        )
    }

    pub fn study_spellthief_detect_magic_with_context_checked(
        &self,
        d: &CharacterDraft,
        req: DetectMagicStudyRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let DetectMagicStudyRequest {
            area,
            auras,
            standard_available,
            sla_suppressed,
            grapple_die,
            environment,
        } = req;
        crate::monk_actions::require_action_available(d).map_err(EngineError::rule_failure)?;
        crate::combat::require_attention(d).map_err(EngineError::rule_failure)?;
        let context =
            DetectionScanEngine::validate_study_session(d, &DETECT_MAGIC, area, |guided| {
                if (!guided && !standard_available)
                    || sla_suppressed
                    || d.class_play.scene.encounter.rage.is_some()
                {
                    return Err(EngineError::rule_failure(DETECT_MAGIC.timing_window_msg()));
                }
                require_self_capable(d, "The actor cannot concentrate")?;
                if auras.len() > 1000 {
                    return Err(EngineError::invalid_input(DETECT_MAGIC.area_invalid_msg()));
                }
                Ok(())
            })?;
        let initial_schools = d
            .class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .map(|s| s.school_results.clone())
            .unwrap_or_default();
        DetectionScanEngine::execute_study_round(
            self,
            d,
            &DETECT_MAGIC,
            StudyExecutionInput {
                area,
                grapple_die,
                environment,
                context,
            },
            |state, rounds, round_facts| {
                let mut school_results = initial_schools;
                let visible = collect_visible_detect_magic_auras(d, auras, context.now)?;
                let round1 = format!(
                    "Detect Magic study round {rounds}; magical auras present: {}.",
                    !visible.is_empty()
                );
                if rounds >= 2 {
                    round_facts.push(format!(
                        "Aura count {}; strongest {}.",
                        visible.len(),
                        strongest_aura_name(visible.iter().map(|(_, p)| *p), &DETECT_MAGIC)
                    ));
                }
                if rounds >= 3 {
                    self.append_detect_magic_round3_facts(
                        d,
                        &visible,
                        &mut school_results,
                        round_facts,
                    )?;
                }
                state
                    .combat
                    .tactics
                    .spellthief_detect_magic
                    .as_mut()
                    .ok_or_else(|| EngineError::rule_failure("Detection unavailable"))?
                    .school_results = school_results;
                Ok((round1, StudyOutcome::Continue))
            },
        )
    }

    pub fn study_spellthief_detect_magic_with_context(
        &self,
        d: &CharacterDraft,
        req: DetectMagicStudyRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.study_spellthief_detect_magic_with_context_checked(d, req)
            .map_err(Into::into)
    }

    fn append_detect_magic_round3_facts(
        &self,
        d: &CharacterDraft,
        visible: &[(&DetectMagicAura, u32)],
        school_results: &mut std::collections::BTreeMap<String, Option<String>>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        for &(aura, power) in visible {
            facts.push(format!(
                "Aura {} at {}: {}.",
                aura.id,
                aura.source,
                name(power)
            ));
            if let Some(die) = aura.spellcraft_die {
                if school_results.contains_key(&aura.id) {
                    return Err(EngineError::invalid_input(
                        "This aura already has a school-identification result in this Detect Magic activation; omit another die",
                    ));
                }
                if power == 0 {
                    return Err(EngineError::needs_ruling(
                        "This school-identification path covers functioning auras; residual-aura identification needs its own source-specific adjudication",
                    ));
                }
                if !aura.in_line_of_sight {
                    return Err(EngineError::rule_failure(
                        "School identification requires line of sight to the aura-bearing item or creature",
                    ));
                }
                let dc = 15
                    + if let Some(level) = aura.spell_level {
                        i64::from(level)
                    } else {
                        i64::from(aura.item_caster_level.ok_or_else(|| {
                            EngineError::missing_evidence("Aura caster level unavailable")
                        })?) / 2
                    };
                let total = self
                    .skill_check_total(d, "Spellcraft", Some(die), true)
                    .map_err(DetectionScanEngine::map_concentration_err)?;
                school_results.insert(
                    aura.id.clone(),
                    if total >= dc {
                        Some(aura.school.clone())
                    } else {
                        None
                    },
                );
                facts.push(format!(
                    "Aura {} school-identification Spellcraft {total} vs DC {dc}.",
                    aura.id
                ));
            }
            if let Some(result) = school_results.get(&aura.id) {
                facts.push(format!(
                    "Aura {} school: {}.",
                    aura.id,
                    result.as_deref().unwrap_or("unknown")
                ));
            }
        }
        Ok(())
    }

    pub fn end_spellthief_detect_magic_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<PlayResult> {
        DetectionScanEngine::end_session_checked(d, &DETECT_MAGIC)
    }

    pub fn end_spellthief_detect_magic(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.end_spellthief_detect_magic_checked(d)
            .map_err(Into::into)
    }

    /// Build a declarative `MechanismIR` spec for class *Detect Magic* (at-will for Warlock;
    /// daily-pool backed for Spellthief / Duskblade).
    pub fn detect_magic_mechanism_spec(
        &self,
        d: &CharacterDraft,
        class: &str,
    ) -> EngineResult<MechanismSpec> {
        if !matches!(class, "Spellthief" | "Warlock" | "Duskblade") {
            return Err(EngineError::invalid_input(
                "Choose Spellthief, Warlock or Duskblade as the native Detect Magic source",
            ));
        }
        let level = d.level_in_class(class);
        let min_level = if class == "Duskblade" { 1 } else { 2 };
        if level < min_level {
            return Err(EngineError::rule_failure(format!(
                "{class} Detect Magic requires class level {min_level}"
            )));
        }
        let at_will = class == "Warlock";
        let caster_level = hampered_sla_caster_level(
            &d.class_play,
            level,
            "Detect Magic caster level overflow",
            "Invalid Detect Magic caster level",
        )?;
        let daily_pool = if at_will {
            None
        } else {
            let (cap, _, _) = self.detect_magic_daily_pool_checked(d, class, false)?;
            Some((PoolId::new(DETECT_MAGIC_POOL_ID), cap))
        };
        Ok(DetectionScanEngine::build_mechanism_spec(
            DetectionSlot::Magic,
            caster_level,
            DetectionActionMode::StandardCone,
            daily_pool,
        ))
    }

    /// Activate class *Detect Magic* with Round-1 initial auras and mirror its pool/clock onto
    /// `EncounterLedger` via `MechanismVm`.
    pub fn activate_detect_magic_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: DetectMagicInitialAurasRequest<'_>,
    ) -> EngineResult<DetectionLedgerResult> {
        let at_will = req.class == "Warlock";
        let prior_pool = if !at_will && matches!(req.class, "Spellthief" | "Duskblade") {
            let (cap, _, spent) = self.detect_magic_daily_pool_checked(d, req.class, false)?;
            Some((PoolId::new(DETECT_MAGIC_POOL_ID), cap, spent))
        } else {
            None
        };
        let play = self.activate_detect_magic_with_initial_auras_checked(d, req)?;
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
        let caster_level = play
            .state
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .map(|s| s.caster_level)
            .unwrap_or(1);
        let daily_pool = prior_pool.as_ref().map(|(id, cap, _)| (id.clone(), *cap));
        let spec = DetectionScanEngine::build_mechanism_spec(
            DetectionSlot::Magic,
            caster_level,
            DetectionActionMode::StandardCone,
            daily_pool,
        );
        let (next_ledger, evicted_clocks) = DetectionScanEngine::start_ledger_session(
            ledger,
            spec,
            None,
            play.state.scene.encounter.seconds,
            prior_pool,
        )?;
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

    /// Study an ongoing *Detect Magic* cone (Rounds 2–3) and mirror progression or cessation
    /// onto `EncounterLedger`.
    pub fn study_detect_magic_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: DetectMagicStudyRequest<'_>,
    ) -> EngineResult<DetectionLedgerResult> {
        let caster_level = d
            .class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .map(|s| s.caster_level)
            .unwrap_or(1);
        let play = self.study_spellthief_detect_magic_with_context_checked(d, req)?;
        let (next_ledger, studied_rounds, clock_active, guided) =
            DetectionScanEngine::sync_study_outcome_to_ledger(
                ledger,
                DetectionSlot::Magic,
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

    /// End *Detect Magic* in both `ClassPlay` and `EncounterLedger`, ceasing its sustained clock.
    pub fn end_detect_magic_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<DetectionLedgerResult> {
        let play = self.end_spellthief_detect_magic_checked(d)?;
        let next_ledger = DetectionScanEngine::end_ledger_session(
            ledger,
            DetectionSlot::Magic,
            play.state.scene.encounter.seconds,
        )?;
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

fn visible_magic_aura_power(
    d: &CharacterDraft,
    aura: &DetectMagicAura,
    now: u64,
) -> EngineResult<Option<u32>> {
    if !aura_cone_check(aura).penetrates_cone() {
        return Ok(None);
    }
    if let Some(lingering) = d
        .class_play
        .combat
        .tactics
        .lingering_magic_auras
        .get(&aura.id)
    {
        return Ok((lingering.expires > now).then_some(0));
    }
    strength(aura).map(Some)
}

fn collect_visible_detect_magic_auras<'a>(
    d: &CharacterDraft,
    auras: &'a [DetectMagicAura],
    now: u64,
) -> EngineResult<Vec<(&'a DetectMagicAura, u32)>> {
    let mut visible = vec![];
    let mut ids = std::collections::BTreeSet::new();
    for aura in auras {
        if !ids.insert(&aura.id) {
            return Err(EngineError::invalid_input(
                "Each aura must have a distinct identity",
            ));
        }
        if let Some(power) = visible_magic_aura_power(d, aura, now)? {
            visible.push((aura, power));
        }
    }
    Ok(visible)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        class_play::{SceneActor, TargetBody, TargetPath},
        encounter_ledger::{ClockInstanceKey, PoolKey},
        mechanisms::{ActorId, MechanismAtom},
        AdvancementFrame,
    };
    use std::collections::BTreeMap;

    fn magic_detector_draft(class: &str, levels: u32) -> CharacterDraft {
        let mut d = CharacterDraft {
            id: class.to_ascii_lowercase(),
            name: class.into(),
            race_id: "Human".into(),
            alignment: "CN".into(),
            stats: BTreeMap::from([
                ("STR".into(), 10),
                ("DEX".into(), 14),
                ("CON".into(), 12),
                ("INT".into(), 14),
                ("WIS".into(), 10),
                ("CHA".into(), 16),
            ]),
            ..CharacterDraft::default()
        };
        for lvl in 1..=levels {
            d.advancement
                .push(AdvancementFrame::single(lvl, class, lvl, 6, 0));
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
    fn detect_magic_bridges_daily_pool_warlock_at_will_and_concurrency_eviction_to_ledger() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());

        // 1. Spellthief 4 (CHA 16 -> 3/day pool): activates Detect Magic and studies Rounds 1->2->3.
        let mut thief = magic_detector_draft("Spellthief", 4);
        let thief_spec = match engine.detect_magic_mechanism_spec(&thief, "Spellthief") {
            Ok(s) => s,
            Err(err) => panic!("spellthief spec failed: {err}"),
        };
        assert!(thief_spec
            .atoms
            .iter()
            .any(|a| matches!(a, MechanismAtom::Pool(_))));

        let ring_aura = DetectMagicAura {
            id: "ring".into(),
            source: "Ring of Protection".into(),
            school: "Abjuration".into(),
            spell_level: None,
            item_caster_level: Some(5),
            distance_feet: 20,
            within_cone: true,
            stone_inches: 0,
            metal_inches: 0,
            lead_sheet: false,
            wood_or_dirt_inches: 0,
            in_line_of_sight: true,
            spellcraft_die: None,
        };
        let r1 = match engine.activate_detect_magic_with_ledger_checked(
            &thief,
            &EncounterLedger::new(),
            DetectMagicInitialAurasRequest {
                class: "Spellthief",
                area: "treasury",
                standard_available: true,
                suppressed: false,
                activation: &Default::default(),
                auras: std::slice::from_ref(&ring_aura),
            },
        ) {
            Ok(res) => res,
            Err(err) => panic!("spellthief r1 failed: {err}"),
        };
        assert_eq!(r1.studied_rounds, 1);
        assert!(r1.clock_active);
        assert_eq!(
            r1.ledger
                .pools
                .get(&PoolKey::new(
                    ActorId::new("self"),
                    PoolId::new(DETECT_MAGIC_POOL_ID),
                ))
                .map(|p| (p.remaining(), p.capacity)),
            Some((2, 3))
        );

        thief.class_play = r1.play.state;
        thief.class_play.scene.encounter.seconds = 6;
        let r2 = match engine.study_detect_magic_with_ledger_checked(
            &thief,
            &r1.ledger,
            DetectMagicStudyRequest {
                area: "treasury",
                auras: std::slice::from_ref(&ring_aura),
                standard_available: true,
                sla_suppressed: false,
                grapple_die: None,
                environment: &[],
            },
        ) {
            Ok(res) => res,
            Err(err) => panic!("spellthief r2 failed: {err}"),
        };
        assert_eq!(r2.studied_rounds, 2);
        assert!(r2.clock_active);

        thief.class_play = r2.play.state;
        thief.class_play.scene.encounter.seconds = 12;
        let r3 = match engine.study_detect_magic_with_ledger_checked(
            &thief,
            &r2.ledger,
            DetectMagicStudyRequest {
                area: "treasury",
                auras: &[ring_aura],
                standard_available: true,
                sla_suppressed: false,
                grapple_die: None,
                environment: &[],
            },
        ) {
            Ok(res) => res,
            Err(err) => panic!("spellthief r3 failed: {err}"),
        };
        assert_eq!(r3.studied_rounds, 3);
        assert!(r3.clock_active);

        // 2. Warlock 4 (at-will, no Pool atom): evicts prior unguided detect_evil clock cleanly.
        let warlock = magic_detector_draft("Warlock", 4);
        let warlock_spec = match engine.detect_magic_mechanism_spec(&warlock, "Warlock") {
            Ok(s) => s,
            Err(err) => panic!("warlock spec failed: {err}"),
        };
        assert!(!warlock_spec
            .atoms
            .iter()
            .any(|a| matches!(a, MechanismAtom::Pool(_))));

        // Seed an active unguided detect_evil clock in EncounterLedger.
        let evil_spec = DetectionScanEngine::build_mechanism_spec(
            DetectionSlot::Evil,
            4,
            DetectionActionMode::StandardCone,
            None,
        );
        let (seeded_ledger, _) = match DetectionScanEngine::start_ledger_session(
            &EncounterLedger::new(),
            evil_spec,
            None,
            0,
            None,
        ) {
            Ok(v) => v,
            Err(err) => panic!("seed detect_evil clock failed: {err}"),
        };
        let warlock_r1 = match engine.activate_detect_magic_with_ledger_checked(
            &warlock,
            &seeded_ledger,
            DetectMagicInitialAurasRequest {
                class: "Warlock",
                area: "sanctum",
                standard_available: true,
                suppressed: false,
                activation: &Default::default(),
                auras: &[],
            },
        ) {
            Ok(res) => res,
            Err(err) => panic!("warlock detect magic failed: {err}"),
        };
        assert_eq!(
            warlock_r1.evicted_clocks,
            vec!["clock:detect_evil".to_string()]
        );
        assert!(warlock_r1
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new("self", "detect_magic"))
            .is_some_and(|c| c.active));
        assert!(warlock_r1
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new("self", "detect_evil"))
            .is_some_and(|c| !c.active));
        assert!(warlock_r1.ledger.pools.is_empty());

        let mut ended_warlock = warlock;
        ended_warlock.class_play = warlock_r1.play.state;
        let ended =
            match engine.end_detect_magic_with_ledger_checked(&ended_warlock, &warlock_r1.ledger) {
                Ok(res) => res,
                Err(err) => panic!("end detect magic failed: {err}"),
            };
        assert!(!ended.clock_active);
        assert!(ended
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new("self", "detect_magic"))
            .is_some_and(|c| !c.active));
    }
}
