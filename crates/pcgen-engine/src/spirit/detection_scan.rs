//! Unified `EngineResult`-native state machine for 3-round concentration
//! detection cones (Detect Evil, Detect Magic, and Detect Spirits).

use crate::{
    class_play::PlayResult,
    mechanism_vm::{InvocationParams, MechanismVm, VmInvokeRequest, VmStep},
    primitives::{
        ledger_error_to_engine_error,
        pool::{sync_ledger_pool, DailyCounter},
        sla::{
            finish_checked, injury_concentration_dc, map_legacy_check_error,
            resolve_concentration_check, resolve_grappled_casting_check_checked,
            resolve_ongoing_environment_checks_checked, resolve_sla_activation_injuries_checked,
            resolve_sla_environment_checks_checked, validate_d20, ConcentrationCheckRequest,
        },
        timed::{
            checked_expiry, is_active_at, round_expiry, sync_ledger_clock_from_seconds,
            SECONDS_PER_ROUND,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::{ClassPlay, EncounterCondition},
    encounter_ledger::{ClockInstanceKey, EncounterLedger, StartClockRequest},
    mechanisms::{
        ActionEconomyCost, ActorId, ClockSpec, ConcurrencyGroupId, ConcurrencySlot, ConditionId,
        MechanismAtom, MechanismId, MechanismSpec, ParamSpec, PoolId, PoolKind, PoolResetCadence,
        PoolSpec, RelationalMarkSpec, ReplacePolicy,
    },
    rule_lens::{ConcentrationLens, ContestLens, RuleLens},
    spelltheft::{SpellLikeActivationInjury, SpellLikeEnvironmentCheck},
    spirit_shaman::SpiritDetection,
    tactics::{DetectionConcentrationDamage, EvilDetection},
};
use std::collections::BTreeSet;

/// Concurrency group for an actor's own active concentration detection spell/SLA (cap 1).
pub const DETECTION_CONCURRENCY_GROUP: &str = "concentration_detection";
/// Concurrency group for a Spirit Shaman's *Guide Magic* maintained effect (cap 1, separate from self).
pub const GUIDE_MAGIC_CONCURRENCY_GROUP: &str = "guide_magic_concentration";
/// Relational mark kind for PF1 Paladin Move-action single-target *Detect Evil* focus.
pub const DETECT_EVIL_FOCUS_MARK_KIND: &str = "detect_evil_focus";

/// Seconds per d6 pip for SRD lingering/residual aura decay (faint..=overwhelming).
pub(crate) const LINGERING_SECONDS_PER_DIE: [u64; 4] = [6, 60, 600, 86_400];

/// Action-economy mode for concentration detection cones and PF1 Paladin focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DetectionActionMode {
    /// Standard 3-round 60-ft cone concentration (`ActionEconomyCost::Standard`).
    StandardCone,
    /// PF1 Paladin at-will Move-action single-target focus yielding immediate Round-3 aura strength.
    Pf1MoveFocus,
}

/// Paired `ClassPlay` + `EncounterLedger` result for bridged 3-round detection cones.
#[derive(Debug)]
pub struct DetectionLedgerResult {
    pub play: PlayResult,
    pub ledger: EncounterLedger,
    pub action_cost: ActionEconomyCost,
    pub studied_rounds: u32,
    pub clock_active: bool,
    pub guided: bool,
    pub evicted_clocks: Vec<String>,
}

/// Identifies which native 3-round concentration detection cone owns a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DetectionSlot {
    Evil,
    Magic,
    Spirits,
}

/// Read-only snapshot of the shared fields carried by every detection session.
#[derive(Debug, Clone, Copy)]
pub(crate) struct SessionSnapshot<'a> {
    pub(crate) guided: bool,
    pub(crate) area: &'a str,
    pub(crate) expires: u64,
    pub(crate) next_study: u64,
    pub(crate) concentration_until: u64,
    pub(crate) rounds: u32,
    pub(crate) injuries: &'a [DetectionConcentrationDamage],
}

macro_rules! with_slot_mut {
    ($slot:expr, $state:expr, |$s:ident| $body:expr) => {
        match $slot {
            DetectionSlot::Evil => $state
                .combat
                .tactics
                .paladin_evil_detection
                .as_mut()
                .map(|$s| $body),
            DetectionSlot::Magic => $state
                .combat
                .tactics
                .spellthief_detect_magic
                .as_mut()
                .map(|$s| $body),
            DetectionSlot::Spirits => $state.spirit.spirit_detection.as_mut().map(|$s| $body),
        }
    };
}

impl DetectionSlot {
    pub(crate) fn from_kind(kind: &str) -> Option<Self> {
        match kind {
            "detect_magic" => Some(Self::Magic),
            "detect_evil" => Some(Self::Evil),
            "detect_spirits" => Some(Self::Spirits),
            _ => None,
        }
    }

    pub(crate) fn spell_level(self) -> u32 {
        match self {
            Self::Magic => 0,
            Self::Evil | Self::Spirits => 1,
        }
    }

    pub(crate) fn duration_seconds_per_cl(self) -> u64 {
        match self {
            Self::Evil => 600,
            Self::Magic | Self::Spirits => 60,
        }
    }

    pub(crate) fn clock_id(self) -> &'static str {
        match self {
            Self::Evil => "detect_evil",
            Self::Magic => "detect_magic",
            Self::Spirits => "detect_spirits",
        }
    }

    pub(crate) fn mechanism_id(self, mode: DetectionActionMode) -> &'static str {
        match (self, mode) {
            (Self::Evil, DetectionActionMode::StandardCone) => "paladin_detect_evil_cone",
            (Self::Evil, DetectionActionMode::Pf1MoveFocus) => "paladin_detect_evil_move_focus",
            (Self::Magic, _) => "detect_magic_cone",
            (Self::Spirits, _) => "detect_spirits_cone",
        }
    }

    pub(crate) fn display_name(self, mode: DetectionActionMode) -> &'static str {
        match (self, mode) {
            (Self::Evil, DetectionActionMode::StandardCone) => "Detect Evil (60-ft Cone)",
            (Self::Evil, DetectionActionMode::Pf1MoveFocus) => "Detect Evil (Move-Action Focus)",
            (Self::Magic, _) => "Detect Magic (60-ft Cone)",
            (Self::Spirits, _) => "Detect Spirits (60-ft Cone)",
        }
    }

    pub(crate) fn max_duration_rounds(self, caster_level: u32) -> u32 {
        match self {
            Self::Evil => caster_level.saturating_mul(100),
            Self::Magic | Self::Spirits => caster_level.saturating_mul(10),
        }
    }

    pub(crate) fn snapshot(self, state: &ClassPlay) -> Option<SessionSnapshot<'_>> {
        macro_rules! snap {
            ($opt:expr) => {
                $opt.as_ref().map(|s| SessionSnapshot {
                    guided: s.guide_source.is_some(),
                    area: &s.area,
                    expires: s.expires,
                    next_study: s.next_study,
                    concentration_until: s.concentration_until,
                    rounds: s.rounds,
                    injuries: &s.injuries,
                })
            };
        }
        match self {
            Self::Evil => snap!(state.combat.tactics.paladin_evil_detection),
            Self::Magic => snap!(state.combat.tactics.spellthief_detect_magic),
            Self::Spirits => snap!(state.spirit.spirit_detection),
        }
    }

    pub(crate) fn is_guided(self, state: &ClassPlay) -> bool {
        self.snapshot(state).is_some_and(|s| s.guided)
    }

    pub(crate) fn clear(self, state: &mut ClassPlay) {
        match self {
            Self::Evil => state.combat.tactics.paladin_evil_detection = None,
            Self::Magic => state.combat.tactics.spellthief_detect_magic = None,
            Self::Spirits => state.spirit.spirit_detection = None,
        }
    }

    pub(crate) fn spend_maintenance_standard_action(
        self,
        state: &mut ClassPlay,
    ) -> EngineResult<()> {
        let res = match self {
            Self::Evil => crate::reactive_actions::spend_detection_standard_action(state, false),
            Self::Magic => crate::reactive_actions::spend_detection_standard_action(state, true),
            Self::Spirits => {
                let saved = state.spirit.spirit_detection.take();
                let spent = crate::reactive_actions::spend_standard_action(state);
                state.spirit.spirit_detection = saved;
                spent
            }
        };
        res.map_err(EngineError::rule_failure)
    }
}

/// Declarative RAW parameters for a 3-round concentration detection cone.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DetectionProfile {
    pub(crate) slot: DetectionSlot,
    pub(crate) title: &'static str,
    pub(crate) slug: &'static str,
    pub(crate) residual_name: &'static str,
    pub(crate) fallback_name: &'static str,
    pub(crate) trim_area: bool,
    pub(crate) spend_standard_first: bool,
    pub(crate) end_fact: &'static str,
}

impl DetectionProfile {
    fn deadline_overflow_msg(self) -> &'static str {
        match self.slot {
            DetectionSlot::Evil => "Detection time overflow",
            DetectionSlot::Magic => "Time overflow",
            DetectionSlot::Spirits => "Detection deadline overflow",
        }
    }

    pub(crate) fn timing_window_msg(self) -> &'static str {
        match self.slot {
            DetectionSlot::Evil => {
                "Maintain uninterrupted Detect Evil on the actual next concentration round"
            }
            DetectionSlot::Magic => {
                "Detection requires an unexpired, uninterrupted concentration round and an available standard action"
            }
            DetectionSlot::Spirits => {
                "Maintain an uninterrupted current detection round after resolving injury checks"
            }
        }
    }

    pub(crate) fn area_invalid_msg(self) -> &'static str {
        if self.slot == DetectionSlot::Magic {
            "Supply a bounded study area and aura list"
        } else {
            self.timing_window_msg()
        }
    }

    fn missing_grapple_msg(self) -> &'static str {
        match self.slot {
            DetectionSlot::Evil => {
                "Maintaining Detect Evil while grappling or pinned requires a Concentration d20"
            }
            DetectionSlot::Magic => {
                "Maintaining Detect Magic while grappling or pinned requires a Concentration d20"
            }
            DetectionSlot::Spirits => {
                "Grappled/pinned maintenance requires its own Concentration d20; do not provide one outside an actual grapple"
            }
        }
    }

    fn unexpected_grapple_msg(self) -> &'static str {
        if self.slot == DetectionSlot::Spirits {
            self.missing_grapple_msg()
        } else {
            "A grapple maintenance die requires an actual current grappled or pinned condition"
        }
    }

    fn grapple_facts(self, total: i64, dc: i64, passed: bool) -> Vec<String> {
        if self.slot == DetectionSlot::Spirits {
            return vec![if passed {
                format!("Grappled maintenance Concentration {total} vs DC {dc}; no Combat Casting maintenance bonus.")
            } else {
                format!("Grappled Detect Spirits maintenance: Concentration {total} vs DC {dc}, failed. Standard action spent; detection ended with no new aura report.")
            }];
        }
        let (lvl_note, fail_tail) = if self.slot == DetectionSlot::Evil {
            (
                "Includes spell level one",
                "Concentration standard action spent; detection ends without new aura information.",
            )
        } else {
            (
                "Spell level zero",
                "Concentration standard action spent; detection ends without aura information or a daily-use refund.",
            )
        };
        let head = format!(
            "Grappled/pinned {} maintenance: Concentration {total} vs DC {dc}; passed {passed}. {lvl_note}; Combat Casting does not apply to maintaining an existing effect.",
            self.title
        );
        if passed {
            vec![head]
        } else {
            vec![head, fail_tail.into()]
        }
    }

    fn injury_fact(self, index: usize, total: i64, dc: i64, passed: bool) -> String {
        match self.slot {
            DetectionSlot::Evil => format!(
                "Detect Evil injury {index}: Concentration {total} vs DC {dc}; maintained {passed}. Existing damage is not applied again; Combat Casting does not apply to injury checks."
            ),
            DetectionSlot::Magic => format!(
                "Detect Magic injury {index}: Concentration {total} vs DC {dc}; maintained {passed}. No HP change and no daily use refund; a failed check ends detection."
            ),
            DetectionSlot::Spirits => format!(
                "Detect Spirits injury: Concentration {total} vs DC {dc}, maintained {passed}; spell level one included, existing damage not replayed."
            ),
        }
    }
}

/// SRD 60-ft cone and barrier penetration inputs shared across detection cones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ConeBarrierCheck {
    pub(crate) within_cone: bool,
    pub(crate) distance_feet: u32,
    pub(crate) stone_inches: u32,
    pub(crate) metal_inches: u32,
    pub(crate) lead_sheet: bool,
    pub(crate) wood_or_dirt_inches: u32,
}

impl ConeBarrierCheck {
    pub(crate) fn barriers_clear(self) -> bool {
        self.within_cone
            && self.stone_inches < 12
            && self.metal_inches < 1
            && !self.lead_sheet
            && self.wood_or_dirt_inches < 36
    }

    pub(crate) fn penetrates_cone(self) -> bool {
        self.barriers_clear() && self.distance_feet <= 60
    }
}

/// Inputs for validating and computing a frozen d6 lingering/residual aura expiry.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LingeringAuraSpec<'a> {
    pub(crate) id: &'a str,
    pub(crate) source: &'a str,
    pub(crate) max_source_len: usize,
    pub(crate) ended_at: u64,
    pub(crate) die: u32,
    pub(crate) already_recorded: bool,
    pub(crate) invalid_message: &'static str,
    pub(crate) overflow_message: &'static str,
}

/// Activation Concentration inputs for [`DetectionScanEngine::run_activation_concentration`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct ActivationChecks<'a> {
    pub(crate) defensive_die: Option<u32>,
    pub(crate) injuries: &'a [SpellLikeActivationInjury],
    pub(crate) environment: &'a [SpellLikeEnvironmentCheck],
    pub(crate) clear_other_unguided: Option<DetectionSlot>,
}

/// Validated session timing `(expires, next_study)` produced when a detection starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SessionTiming {
    pub(crate) expires: u64,
    pub(crate) next_study: u64,
}

/// Validated study-round window metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StudySessionContext {
    pub(crate) guided: bool,
    pub(crate) rounds: u32,
    pub(crate) now: u64,
}

/// Inputs for executing a validated study round.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StudyExecutionInput<'a> {
    pub(crate) area: &'a str,
    pub(crate) grapple_die: Option<u32>,
    pub(crate) environment: &'a [SpellLikeEnvironmentCheck],
    pub(crate) context: StudySessionContext,
}

/// Outcome returned by a detection module's staged round disclosure hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum StudyOutcome {
    Continue,
    OverwhelmingStun {
        source: &'static str,
        fact: &'static str,
    },
}

/// Inputs for immediate round-1 activation (Detect Evil & Detect Spirits).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ImmediateRound1Input<'a> {
    pub(crate) area: &'a str,
    pub(crate) caster_level: u32,
    pub(crate) checks: ActivationChecks<'a>,
    pub(crate) success_fact: &'a str,
    pub(crate) failure_fact: &'static str,
}

/// Inputs for returning a guide-maintained detection session to self concentration.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ResumeGuideRequest<'a> {
    pub(crate) source: &'a str,
    pub(crate) grapple_die: Option<u32>,
    pub(crate) environment: &'a [SpellLikeEnvironmentCheck],
    pub(crate) missing_session_msg: &'static str,
}

pub(crate) fn tier_from_thresholds(value: u32, thresholds: [u32; 3]) -> u32 {
    1 + thresholds.iter().filter(|t| value > **t).count() as u32
}

pub(crate) fn aura_power_name(
    power: u32,
    residual_label: &'static str,
    fallback: &'static str,
) -> &'static str {
    match power {
        0 => residual_label,
        1 => "faint",
        2 => "moderate",
        3 => "strong",
        4 => "overwhelming",
        _ => fallback,
    }
}

pub(crate) fn lingering_duration_unit(original_power: u32) -> Option<u64> {
    original_power
        .checked_sub(1)
        .and_then(|idx| LINGERING_SECONDS_PER_DIE.get(idx as usize).copied())
}

pub(crate) fn compute_lingering_expiry<F>(
    now: u64,
    spec: LingeringAuraSpec<'_>,
    resolve_power: F,
) -> EngineResult<(u32, u64)>
where
    F: FnOnce() -> EngineResult<u32>,
{
    if spec.id.trim().is_empty()
        || spec.id.len() > 200
        || spec.source.trim().is_empty()
        || spec.source.len() > spec.max_source_len
        || spec.already_recorded
        || !(1..=6).contains(&spec.die)
        || spec.ended_at > now
    {
        return Err(EngineError::invalid_input(spec.invalid_message));
    }
    let power = resolve_power()?;
    let unit = lingering_duration_unit(power)
        .ok_or_else(|| EngineError::invalid_input(spec.invalid_message))?;
    let expires = checked_expiry(
        spec.ended_at,
        u64::from(spec.die),
        unit,
        spec.overflow_message,
    )?;
    Ok((power, expires))
}

pub(crate) fn is_good_alignment(alignment: &str) -> bool {
    matches!(
        alignment.trim().to_ascii_lowercase().as_str(),
        "lg" | "ng" | "cg" | "lawful good" | "neutral good" | "chaotic good"
    )
}

pub(crate) fn has_overwhelming_stun_trigger(
    observer_level: u32,
    auras: impl IntoIterator<Item = (u32, u32)>,
) -> bool {
    let threshold = u64::from(observer_level).saturating_mul(2);
    auras
        .into_iter()
        .any(|(power, level_or_hd)| power == 4 && u64::from(level_or_hd) >= threshold)
}

pub(crate) fn next_study_round(
    previous_area: &str,
    current_area: &str,
    previous_rounds: u32,
) -> u32 {
    if current_area == previous_area {
        previous_rounds.saturating_add(1).min(3)
    } else {
        1
    }
}

pub(crate) fn strongest_aura_name(
    powers: impl IntoIterator<Item = u32>,
    profile: &DetectionProfile,
) -> &'static str {
    powers
        .into_iter()
        .max()
        .map(|power| aura_power_name(power, profile.residual_name, profile.fallback_name))
        .unwrap_or("none")
}

pub(crate) fn self_cannot_concentrate(d: &CharacterDraft) -> bool {
    d.class_play.scene.encounter.rage.is_some()
        || d.class_play
            .scene
            .actors
            .get("self")
            .is_none_or(|actor| actor.dead || actor.unconscious)
        || crate::bard::fascinated(d, "self")
}

pub(crate) fn hampered_sla_caster_level(
    state: &ClassPlay,
    base_level: u32,
    overflow_msg: &'static str,
    invalid_msg: &'static str,
) -> EngineResult<u32> {
    let base = i32::try_from(base_level).map_err(|_| EngineError::overflow(overflow_msg))?;
    let hampered = crate::spellthief::hampered_caster_level(state, "self", base)
        .map_err(EngineError::rule_failure)?;
    u32::try_from(hampered).map_err(|_| EngineError::rule_failure(invalid_msg))
}

/// Shared `EngineResult`-native state machine for 3-round concentration detection cones.
pub(crate) struct DetectionScanEngine;

impl DetectionScanEngine {
    pub(crate) fn finish(
        state: ClassPlay,
        success: bool,
        facts: Vec<String>,
    ) -> EngineResult<PlayResult> {
        finish_checked(state, success, facts)
    }

    pub(crate) fn map_concentration_err(message: String) -> EngineError {
        map_legacy_check_error(message)
    }

    pub(crate) fn require_activation_guards(
        d: &CharacterDraft,
        require_ordinary: bool,
        require_confusion_spell: bool,
    ) -> EngineResult<()> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        if require_ordinary {
            crate::native_charge::require_ordinary_action(d).map_err(EngineError::rule_failure)?;
        }
        crate::combat::require_confusion_nonattack_action(d).map_err(EngineError::rule_failure)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::rule_failure)?;
        crate::combat::require_attention(d).map_err(EngineError::rule_failure)?;
        if require_confusion_spell {
            crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::rule_failure)?;
        }
        Ok(())
    }

    pub(crate) fn compute_session_timing(
        now: u64,
        caster_level: u32,
        profile: &DetectionProfile,
    ) -> EngineResult<SessionTiming> {
        let next_study = round_expiry(now, 1, profile.deadline_overflow_msg())?;
        let expiry_msg = match profile.slot {
            DetectionSlot::Evil => "Detection duration overflow",
            DetectionSlot::Magic => "Time overflow",
            DetectionSlot::Spirits => "Detection expiry overflow",
        };
        let expires = checked_expiry(
            now,
            u64::from(caster_level),
            profile.slot.duration_seconds_per_cl(),
            expiry_msg,
        )?;
        Ok(SessionTiming {
            expires,
            next_study,
        })
    }

    pub(crate) fn run_activation_concentration(
        engine: &Engine,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        profile: &DetectionProfile,
        checks: ActivationChecks<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let spell_level = profile.slot.spell_level();
        let defensive_dc = 15 + i64::from(spell_level);
        let magic_facts = profile.slot == DetectionSlot::Magic;
        let mut passed = if let Some(die) = checks.defensive_die {
            let event = format!("{}-defensive:{}", profile.slug, d.class_play.revision);
            let source = format!("Actual defensive {} activation", profile.title);
            let outcome = resolve_concentration_check(
                engine,
                d,
                state,
                ConcentrationCheckRequest {
                    die,
                    dc: defensive_dc,
                    event: &event,
                    source: &source,
                    combat_casting: true,
                },
                facts,
            )?;
            if magic_facts {
                facts.push(format!(
                    "Defensive Detect Magic Concentration {} vs DC {} (spell level zero); passed {}. No opportunity attack is provoked by defensive activation.",
                    outcome.total, outcome.dc, outcome.passed
                ));
            }
            outcome.passed
        } else {
            if magic_facts {
                facts.push("Ordinary spell-like activation provokes opportunity attacks; resolve any resulting damage before committing this activation.".into());
            }
            true
        };
        if profile.spend_standard_first {
            crate::reactive_actions::spend_standard_action(state)
                .map_err(EngineError::rule_failure)?;
        }
        passed &= resolve_sla_activation_injuries_checked(
            engine,
            d,
            state,
            spell_level,
            checks.injuries,
            facts,
        )?;
        passed &= resolve_sla_environment_checks_checked(
            engine,
            d,
            state,
            spell_level,
            checks.environment,
            facts,
        )?;
        if !profile.spend_standard_first {
            crate::reactive_actions::spend_standard_action(state)
                .map_err(EngineError::rule_failure)?;
        }
        if let Some(other) = checks.clear_other_unguided {
            if !other.is_guided(state) {
                other.clear(state);
            }
        }
        passed &= resolve_grappled_casting_check_checked(
            engine,
            d,
            state,
            i64::from(spell_level),
            facts,
        )?;
        Ok(passed)
    }

    pub(crate) fn activate_immediate_round1(
        engine: &Engine,
        d: &CharacterDraft,
        profile: &DetectionProfile,
        input: ImmediateRound1Input<'_>,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let passed = Self::run_activation_concentration(
            engine,
            d,
            &mut state,
            profile,
            input.checks,
            &mut facts,
        )?;
        if passed {
            let timing = Self::compute_session_timing(
                state.scene.encounter.seconds,
                input.caster_level,
                profile,
            )?;
            let area: String = if profile.trim_area {
                input.area.trim().into()
            } else {
                input.area.into()
            };
            match profile.slot {
                DetectionSlot::Evil => {
                    state.combat.tactics.paladin_evil_detection = Some(EvilDetection {
                        guide_source: None,
                        injuries: Vec::new(),
                        area,
                        caster_level: input.caster_level,
                        expires: timing.expires,
                        next_study: timing.next_study,
                        concentration_until: timing.next_study,
                        rounds: 1,
                    });
                }
                DetectionSlot::Spirits => {
                    state.spirit.spirit_detection = Some(SpiritDetection {
                        guide_source: None,
                        area,
                        caster_level: input.caster_level,
                        expires: timing.expires,
                        next_study: timing.next_study,
                        concentration_until: timing.next_study,
                        rounds: 1,
                        injuries: Vec::new(),
                    });
                }
                DetectionSlot::Magic => {
                    return Err(EngineError::rule_failure(
                        "Detect Magic uses deferred initial-round reporting",
                    ));
                }
            }
            facts.push(input.success_fact.into());
        } else {
            facts.push(input.failure_fact.into());
        }
        Self::finish(state, passed, facts)
    }

    pub(crate) fn validate_study_session<F>(
        d: &CharacterDraft,
        profile: &DetectionProfile,
        area: &str,
        extra_guard: F,
    ) -> EngineResult<StudySessionContext>
    where
        F: FnOnce(bool) -> EngineResult<()>,
    {
        let session = profile.slot.snapshot(&d.class_play).ok_or_else(|| {
            EngineError::rule_failure(format!("Activate {} first", profile.title))
        })?;
        if !session.guided {
            crate::combat::require_confusion_nonattack_action(d)
                .map_err(EngineError::rule_failure)?;
            crate::native_charge::require_ordinary_action(d).map_err(EngineError::rule_failure)?;
        }
        if session.injuries.iter().any(|i| i.passed != Some(true)) {
            let msg = match profile.slot {
                DetectionSlot::Evil => {
                    "Resolve pending Detect Evil concentration injuries before further study"
                }
                DetectionSlot::Magic => {
                    "Resolve all pending damage Concentration checks before studying auras"
                }
                DetectionSlot::Spirits => profile.timing_window_msg(),
            };
            return Err(EngineError::rule_failure(msg));
        }
        let now = d.class_play.scene.encounter.seconds;
        if !is_active_at(session.expires, now, false, false)
            || !session.guided && now > session.concentration_until
            || now < session.next_study
        {
            return Err(EngineError::rule_failure(profile.timing_window_msg()));
        }
        extra_guard(session.guided)?;
        if area.trim().is_empty() || area.len() > 1000 {
            return Err(EngineError::invalid_input(profile.area_invalid_msg()));
        }
        let current_area = if profile.trim_area { area.trim() } else { area };
        Ok(StudySessionContext {
            guided: session.guided,
            rounds: next_study_round(session.area, current_area, session.rounds),
            now,
        })
    }

    pub(crate) fn execute_study_round<F>(
        engine: &Engine,
        d: &CharacterDraft,
        profile: &DetectionProfile,
        input: StudyExecutionInput<'_>,
        disclose: F,
    ) -> EngineResult<PlayResult>
    where
        F: FnOnce(&mut ClassPlay, u32, &mut Vec<String>) -> EngineResult<(String, StudyOutcome)>,
    {
        let StudyExecutionInput {
            area,
            grapple_die,
            environment,
            context,
        } = input;
        let grappled = !context.guided && crate::concentration::grappled(&d.class_play);
        let is_spirits = profile.slot == DetectionSlot::Spirits;
        if is_spirits && grappled != grapple_die.is_some() {
            return Err(if grappled {
                EngineError::missing_evidence(profile.missing_grapple_msg())
            } else {
                EngineError::invalid_input(profile.unexpected_grapple_msg())
            });
        }
        if context.guided && !environment.is_empty() {
            return Err(EngineError::rule_failure(
                if profile.slot == DetectionSlot::Magic {
                    "Guide Magic owns this concentration; do not submit the shaman's maintenance distractions through the self-concentration path"
                } else {
                    "Guide-owned concentration does not use self environmental checks"
                },
            ));
        }
        let mut state = d.class_play.clone();
        let mut check_facts = Vec::new();
        let spell_level = profile.slot.spell_level();
        if !context.guided
            && !resolve_ongoing_environment_checks_checked(
                engine,
                d,
                &mut state,
                spell_level,
                environment,
                &mut check_facts,
            )?
        {
            profile.slot.spend_maintenance_standard_action(&mut state)?;
            profile.slot.clear(&mut state);
            check_facts.push(match profile.slot {
                DetectionSlot::Evil => "Environmental distraction ended Detect Evil; maintenance action spent without new aura information.".into(),
                DetectionSlot::Magic => "Environmental distraction broke Detect Magic maintenance. Standard action spent; no aura information or daily-use refund.".into(),
                DetectionSlot::Spirits => "Environmental distraction ended Detect Spirits; maintenance action spent without new aura information.".into(),
            });
            return Self::finish(state, false, check_facts);
        }
        let grapple_fact = match resolve_study_grapple(
            engine,
            d,
            &mut state,
            profile,
            grappled,
            grapple_die,
            &mut check_facts,
        )? {
            GrappleStep::Failed => return Self::finish(state, false, check_facts),
            GrappleStep::Passed(fact) => fact,
        };
        let mut round_facts = Vec::new();
        let (round1_fact, outcome) = disclose(&mut state, context.rounds, &mut round_facts)?;
        let mut facts = Vec::new();
        if !is_spirits {
            facts.extend(grapple_fact);
            facts.push(round1_fact);
            facts.extend(check_facts);
        } else {
            facts.push(round1_fact);
            facts.extend(check_facts);
            facts.extend(grapple_fact);
        }
        facts.extend(round_facts);
        if !context.guided {
            profile.slot.spend_maintenance_standard_action(&mut state)?;
        }
        match outcome {
            StudyOutcome::OverwhelmingStun { source, fact } => {
                profile.slot.clear(&mut state);
                state.scene.encounter.conditions.push(EncounterCondition {
                    source: source.into(),
                    target: "self".into(),
                    name: "stunned".into(),
                    remaining_seconds: Some(SECONDS_PER_ROUND as u32),
                    aura_radius_feet: None,
                });
                facts.push(fact.into());
                Self::finish(state, false, facts)
            }
            StudyOutcome::Continue => {
                let next_study = round_expiry(context.now, 1, profile.deadline_overflow_msg())?;
                let stored_area: String = if profile.trim_area {
                    area.trim().into()
                } else {
                    area.into()
                };
                with_slot_mut!(profile.slot, state, |s| {
                    s.area = stored_area;
                    s.rounds = context.rounds;
                    s.next_study = next_study;
                    s.concentration_until = next_study;
                })
                .ok_or_else(|| {
                    EngineError::rule_failure(if is_spirits {
                        "Detection disappeared"
                    } else {
                        "Detection unavailable"
                    })
                })?;
                Self::finish(state, true, facts)
            }
        }
    }

    pub(crate) fn resolve_injury_checked(
        engine: &Engine,
        d: &CharacterDraft,
        index: usize,
        die: u32,
        profile: &DetectionProfile,
    ) -> EngineResult<PlayResult> {
        let injury = validate_injury_target(d, index, die, profile)?;
        validate_d20(
            die,
            "An actual Concentration attempt needs a d20 from 1 to 20",
        )?;
        let dc = injury_concentration_dc(
            injury.damage,
            injury.continuous,
            profile.slot.spell_level(),
            if profile.slot == DetectionSlot::Spirits {
                "Detection injury DC overflow"
            } else {
                "Concentration DC overflow"
            },
        )?;
        let event_prefix = match profile.slot {
            DetectionSlot::Evil => "detect-evil-injury",
            DetectionSlot::Magic => "detect-magic-ongoing-injury",
            DetectionSlot::Spirits => "detect-spirits-injury",
        };
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let event = format!("{event_prefix}:{}:{index}", d.class_play.revision);
        let source = format!("Actual ongoing {} injury", profile.title);
        let outcome = resolve_concentration_check(
            engine,
            d,
            &mut state,
            ConcentrationCheckRequest {
                die,
                dc,
                event: &event,
                source: &source,
                combat_casting: false,
            },
            &mut facts,
        )?;
        let passed = outcome.passed;
        if passed {
            let updated = with_slot_mut!(profile.slot, state, |s| {
                s.injuries.get_mut(index).map(|item| {
                    item.die = Some(die);
                    item.passed = Some(true);
                })
            });
            match updated {
                Some(Some(())) => {}
                Some(None) => {
                    return Err(EngineError::rule_failure(
                        if profile.slot == DetectionSlot::Spirits {
                            "Injury disappeared"
                        } else {
                            "Injury unavailable"
                        },
                    ));
                }
                None => {
                    return Err(EngineError::rule_failure(
                        if profile.slot == DetectionSlot::Spirits {
                            "Injury disappeared"
                        } else {
                            "Detection unavailable"
                        },
                    ));
                }
            }
        } else {
            profile.slot.clear(&mut state);
        }
        facts.push(profile.injury_fact(index, outcome.total, outcome.dc, passed));
        Self::finish(state, passed, facts)
    }

    pub(crate) fn assign_guide_checked(
        d: &CharacterDraft,
        slot: DetectionSlot,
        source: &str,
        missing_session_msg: &'static str,
        invalid_state_msg: &'static str,
        fact: String,
    ) -> EngineResult<PlayResult> {
        let now = d.class_play.scene.encounter.seconds;
        let session = slot
            .snapshot(&d.class_play)
            .ok_or_else(|| EngineError::rule_failure(missing_session_msg))?;
        if session.guided
            || !is_active_at(session.expires, now, false, false)
            || session.concentration_until < now
            || session.injuries.iter().any(|i| i.passed != Some(true))
        {
            return Err(EngineError::rule_failure(invalid_state_msg));
        }
        let mut state = d.class_play.clone();
        with_slot_mut!(slot, state, |s| s.guide_source = Some(source.trim().into()))
            .ok_or_else(|| EngineError::rule_failure("Detection disappeared"))?;
        Self::finish(state, true, vec![fact])
    }

    pub(crate) fn resume_guided_session_checked<F>(
        engine: &Engine,
        d: &CharacterDraft,
        slot: DetectionSlot,
        req: ResumeGuideRequest<'_>,
        format_fact: F,
    ) -> EngineResult<PlayResult>
    where
        F: FnOnce(bool, Option<i64>, i64) -> String,
    {
        let is_spirits = slot == DetectionSlot::Spirits;
        let now = d.class_play.scene.encounter.seconds;
        let session = slot
            .snapshot(&d.class_play)
            .ok_or_else(|| EngineError::rule_failure(req.missing_session_msg))?;
        if !session.guided || !is_active_at(session.expires, now, false, false) {
            return Err(EngineError::rule_failure(if is_spirits {
                "Resume an unexpired guide-maintained session; ended magic cannot be recreated by handover"
            } else {
                "Return only an unexpired guide-maintained detection; this cannot recreate a spell or extend its duration"
            }));
        }
        let grappled = crate::concentration::grappled(&d.class_play);
        if grappled != req.grapple_die.is_some() {
            let msg = if is_spirits {
                "Supply a maintenance Concentration d20 only when the shaman is actually grappled/pinned"
            } else {
                "Supply an actual grapple/pin maintenance d20 only when currently required"
            };
            return Err(if grappled {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let level = slot.spell_level();
        let dc = 20 + i64::from(level);
        let prefix = if is_spirits {
            "detect-spirits-resume"
        } else {
            "class-detection-resume"
        };
        let event = format!("{prefix}:{}", d.class_play.revision);
        let grapple_outcome = req
            .grapple_die
            .map(|die| {
                resolve_concentration_check(
                    engine,
                    d,
                    &mut state,
                    ConcentrationCheckRequest {
                        die,
                        dc,
                        event: &event,
                        source: req.source,
                        combat_casting: false,
                    },
                    &mut facts,
                )
            })
            .transpose()?;
        let env_ok = resolve_ongoing_environment_checks_checked(
            engine,
            d,
            &mut state,
            level,
            req.environment,
            &mut facts,
        )?;
        let passed = grapple_outcome.is_none_or(|outcome| outcome.passed) && env_ok;
        let total = grapple_outcome.map(|outcome| outcome.total);
        let deadline = round_expiry(
            now,
            1,
            if is_spirits {
                "Concentration handover deadline overflow"
            } else {
                "Handover time overflow"
            },
        )?;
        if is_spirits {
            slot.spend_maintenance_standard_action(&mut state)?;
        } else {
            crate::reactive_actions::spend_standard_action(&mut state)
                .map_err(EngineError::rule_failure)?;
        }
        if passed {
            with_slot_mut!(slot, state, |s| {
                s.guide_source = None;
                s.concentration_until = deadline;
                s.next_study = s.next_study.max(deadline);
            })
            .ok_or_else(|| {
                EngineError::rule_failure(if is_spirits {
                    "Detection disappeared during handover"
                } else {
                    "Detection disappeared"
                })
            })?;
        } else {
            slot.clear(&mut state);
        }
        facts.push(format_fact(passed, total, dc));
        Self::finish(state, passed, facts)
    }

    pub(crate) fn end_session_checked(
        d: &CharacterDraft,
        profile: &DetectionProfile,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        profile.slot.clear(&mut state);
        Self::finish(state, true, vec![profile.end_fact.into()])
    }

    /// True if `d` currently evaluates under a Pathfinder 1e rule lens (`Pf1CmbCmd` / `CasterCheck`).
    pub(crate) fn is_pf1_detection_lens(
        pack: &pcgen_core::CompiledRulePack,
        d: &CharacterDraft,
    ) -> bool {
        let base = d
            .active_lens_id
            .as_ref()
            .and_then(|id| pack.rule_lenses.get(id).cloned())
            .unwrap_or_else(|| pack.active_rule_lens());
        let horizon = d.effective_horizon_lens(&base.horizon);
        let lens = RuleLens {
            id: base.id,
            frame: base.frame,
            horizon: horizon.clone(),
        };
        matches!(lens.horizon.contest, ContestLens::Pf1CmbCmd)
            || matches!(lens.horizon.concentration, ConcentrationLens::CasterCheck)
    }

    /// Build a declarative `MechanismIR` spec for a 3-round concentration detection cone
    /// or PF1 Paladin Move-action single-target focus.
    pub(crate) fn build_mechanism_spec(
        slot: DetectionSlot,
        caster_level: u32,
        mode: DetectionActionMode,
        daily_pool: Option<(PoolId, u32)>,
    ) -> MechanismSpec {
        let action_cost = match mode {
            DetectionActionMode::StandardCone => ActionEconomyCost::Standard,
            DetectionActionMode::Pf1MoveFocus => ActionEconomyCost::Move,
        };
        let mut spec = MechanismSpec::new(
            slot.mechanism_id(mode),
            slot.display_name(mode),
            action_cost,
        );
        if let Some((pool_id, max_charges)) = daily_pool {
            spec.atoms.push(MechanismAtom::Pool(PoolSpec {
                pool_id,
                max_charges,
                spend_cost: 1,
                cadence: PoolResetCadence::Daily,
                kind: PoolKind::DiscreteUses,
                clamp_to_remaining: false,
            }));
        }
        spec.atoms.push(MechanismAtom::Clock(ClockSpec {
            clock_id: slot.clock_id().to_string(),
            display_name: slot.display_name(mode).to_string(),
            max_duration_rounds: Some(slot.max_duration_rounds(caster_level).max(1)),
            upkeep_pool: None,
            upkeep_cost_per_round: 0,
            linger_rounds: 0,
            concurrency: Some(ConcurrencySlot::new(
                DETECTION_CONCURRENCY_GROUP,
                1,
                ReplacePolicy::SkipLinger,
            )),
            on_cease_conditions: Vec::new(),
        }));
        if mode == DetectionActionMode::Pf1MoveFocus {
            spec.params.push(ParamSpec::TargetActor {
                name: "target".to_string(),
                label: "Focused Creature or Item".to_string(),
                required: true,
                allow_self: false,
            });
            spec.atoms
                .push(MechanismAtom::RelationalMark(RelationalMarkSpec {
                    kind: DETECT_EVIL_FOCUS_MARK_KIND.to_string(),
                    duration_rounds: Some(1),
                    max_targets_per_source: 1,
                    replace_oldest_on_exceed: true,
                    bypass_dr: false,
                    channel_deltas: Vec::new(),
                    target_cooldown_hours: None,
                }));
        }
        spec
    }

    /// Clears all `(self, "detect_evil_focus", *)` relational marks from `ledger`.
    pub(crate) fn clear_detect_evil_focus_marks(ledger: &mut EncounterLedger) {
        ledger.relational_marks.retain(|key, _| {
            !(key.source.as_str() == "self" && key.kind == DETECT_EVIL_FOCUS_MARK_KIND)
        });
    }

    /// Ceases `slot`'s sustained clock, clears any `detect_evil_focus` mark for
    /// `DetectionSlot::Evil`, and records a 1-round overwhelming-aura stun on `self`.
    pub(crate) fn apply_overwhelming_stun_to_ledger(
        ledger: &mut EncounterLedger,
        slot: DetectionSlot,
        source: &str,
    ) -> EngineResult<()> {
        let actor = ActorId::new("self");
        ledger
            .cease_clock(&actor, slot.clock_id())
            .map_err(ledger_error_to_engine_error)?;
        if slot == DetectionSlot::Evil {
            Self::clear_detect_evil_focus_marks(ledger);
        }
        ledger
            .apply_condition(
                actor,
                format!(
                    "overwhelming_stun:{}:{}",
                    slot.clock_id(),
                    ledger.clock.round
                ),
                ConditionId::new("stunned"),
                source.to_string(),
                Some(1),
            )
            .map_err(ledger_error_to_engine_error)
    }

    /// Execute a detection `MechanismSpec` through `MechanismVm`, starting the sustained clock
    /// (and spending daily pool uses / installing focus marks / evicting competing unguided
    /// detection clocks via `ConcurrencySlot`).
    pub(crate) fn start_ledger_session(
        ledger: &EncounterLedger,
        spec: MechanismSpec,
        target: Option<ActorId>,
        encounter_seconds: u64,
        prior_pool_spend: Option<(PoolId, u32, u32)>,
    ) -> EngineResult<(EncounterLedger, Vec<String>)> {
        let mut staged = ledger.clone();
        sync_ledger_clock_from_seconds(&mut staged, encounter_seconds)?;
        let actor = ActorId::new("self");
        if let Some((pool_id, capacity, spent)) = prior_pool_spend {
            sync_ledger_pool(
                &mut staged,
                &actor,
                &pool_id,
                DailyCounter { spent, capacity },
                PoolResetCadence::Daily,
            );
        }
        let installs_focus_mark = spec.atoms.iter().any(|atom| {
            matches!(
                atom,
                MechanismAtom::RelationalMark(mark) if mark.kind == DETECT_EVIL_FOCUS_MARK_KIND
            )
        });
        let step = MechanismVm::start(
            &staged,
            VmInvokeRequest {
                actor,
                spec,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    target,
                    ..InvocationParams::default()
                },
            },
        )?;
        match step {
            VmStep::Complete(mut out) => {
                if !installs_focus_mark
                    && out
                        .evicted_occupants
                        .iter()
                        .any(|id| id == "clock:detect_evil")
                {
                    Self::clear_detect_evil_focus_marks(&mut out.ledger);
                }
                Ok((out.ledger, out.evicted_occupants))
            }
            VmStep::AwaitRoll { request, .. } => Err(EngineError::rule_failure(format!(
                "Unexpected roll prompt '{}' while starting detection session",
                request.request_id
            ))),
        }
    }

    /// Builds a unified [`DetectionLedgerResult`] after a standard cone Round-1 activation.
    pub(crate) fn build_activate_ledger_result(
        ledger: &EncounterLedger,
        slot: DetectionSlot,
        play: PlayResult,
        caster_level: u32,
        prior_pool: Option<(PoolId, u32, u32)>,
    ) -> EngineResult<DetectionLedgerResult> {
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
        let daily_pool = prior_pool.as_ref().map(|(id, cap, _)| (id.clone(), *cap));
        let spec = Self::build_mechanism_spec(
            slot,
            caster_level,
            DetectionActionMode::StandardCone,
            daily_pool,
        );
        let (mut next_ledger, evicted_clocks) = Self::start_ledger_session(
            ledger,
            spec,
            None,
            play.state.scene.encounter.seconds,
            prior_pool,
        )?;
        if slot == DetectionSlot::Evil {
            Self::clear_detect_evil_focus_marks(&mut next_ledger);
        }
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

    /// Mirror a completed study round (progress, session cessation, or overwhelming-aura stun)
    /// from `ClassPlay` onto `EncounterLedger`.
    pub(crate) fn sync_study_outcome_to_ledger(
        ledger: &EncounterLedger,
        slot: DetectionSlot,
        play: &PlayResult,
        caster_level: u32,
    ) -> EngineResult<(EncounterLedger, u32, bool, bool)> {
        let mut next = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next, play.state.scene.encounter.seconds)?;
        let actor = ActorId::new("self");
        if let Some(snap) = slot.snapshot(&play.state) {
            let group = if snap.guided {
                GUIDE_MAGIC_CONCURRENCY_GROUP
            } else {
                DETECTION_CONCURRENCY_GROUP
            };
            let key = ClockInstanceKey::new(actor.clone(), slot.clock_id());
            let group_id = ConcurrencyGroupId::new(group);
            let needs_start = match next.sustained_clocks.get(&key) {
                None => true,
                Some(existing) if !existing.active => true,
                Some(existing) => existing
                    .concurrency
                    .as_ref()
                    .is_some_and(|c| c.group != group_id),
            };
            if needs_start {
                let _ = next.cease_clock(&actor, slot.clock_id());
                next.start_clock(StartClockRequest {
                    actor,
                    clock_id: slot.clock_id().to_string(),
                    mechanism_id: MechanismId::new(
                        slot.mechanism_id(DetectionActionMode::StandardCone),
                    ),
                    display_name: slot
                        .display_name(DetectionActionMode::StandardCone)
                        .to_string(),
                    concurrency: Some(ConcurrencySlot::new(group_id, 1, ReplacePolicy::SkipLinger)),
                    max_duration_rounds: Some(slot.max_duration_rounds(caster_level).max(1)),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
            }
            return Ok((next, snap.rounds, true, snap.guided));
        }
        if let Some(stun_cond) = play
            .state
            .scene
            .encounter
            .conditions
            .iter()
            .rev()
            .find(|c| c.target == "self" && c.name == "stunned")
        {
            Self::apply_overwhelming_stun_to_ledger(&mut next, slot, &stun_cond.source)?;
        } else {
            next.cease_clock(&actor, slot.clock_id())
                .map_err(ledger_error_to_engine_error)?;
        }
        Ok((next, 0, false, false))
    }

    /// Builds a unified [`DetectionLedgerResult`] after a study round.
    pub(crate) fn build_study_ledger_result(
        ledger: &EncounterLedger,
        slot: DetectionSlot,
        play: PlayResult,
        caster_level: u32,
    ) -> EngineResult<DetectionLedgerResult> {
        let (next_ledger, studied_rounds, clock_active, guided) =
            Self::sync_study_outcome_to_ledger(ledger, slot, &play, caster_level)?;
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

    /// Reassign an active detection clock in `EncounterLedger` between self concentration
    /// (`concentration_detection`) and Spirit Shaman *Guide Magic* (`guide_magic_concentration`).
    pub(crate) fn reassign_guided_clock_in_ledger(
        ledger: &EncounterLedger,
        slot: DetectionSlot,
        caster_level: u32,
        guided: bool,
        encounter_seconds: u64,
    ) -> EngineResult<(EncounterLedger, Vec<String>)> {
        let mut next = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next, encounter_seconds)?;
        let actor = ActorId::new("self");
        next.cease_clock(&actor, slot.clock_id())
            .map_err(ledger_error_to_engine_error)?;
        let group = if guided {
            ConcurrencyGroupId::new(GUIDE_MAGIC_CONCURRENCY_GROUP)
        } else {
            ConcurrencyGroupId::new(DETECTION_CONCURRENCY_GROUP)
        };
        let evicted = next
            .start_clock(StartClockRequest {
                actor,
                clock_id: slot.clock_id().to_string(),
                mechanism_id: MechanismId::new(
                    slot.mechanism_id(DetectionActionMode::StandardCone),
                ),
                display_name: slot
                    .display_name(DetectionActionMode::StandardCone)
                    .to_string(),
                concurrency: Some(ConcurrencySlot::new(group, 1, ReplacePolicy::SkipLinger)),
                max_duration_rounds: Some(slot.max_duration_rounds(caster_level).max(1)),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
        Ok((next, evicted))
    }

    /// Cease a detection slot's sustained clock in `EncounterLedger` when the session ends.
    pub(crate) fn end_ledger_session(
        ledger: &EncounterLedger,
        slot: DetectionSlot,
        encounter_seconds: u64,
    ) -> EngineResult<EncounterLedger> {
        let mut next = ledger.clone();
        sync_ledger_clock_from_seconds(&mut next, encounter_seconds)?;
        let actor = ActorId::new("self");
        next.cease_clock(&actor, slot.clock_id())
            .map_err(ledger_error_to_engine_error)?;
        if slot == DetectionSlot::Evil {
            Self::clear_detect_evil_focus_marks(&mut next);
        }
        Ok(next)
    }

    /// Builds a unified [`DetectionLedgerResult`] when ending a detection session.
    pub(crate) fn build_end_ledger_result(
        ledger: &EncounterLedger,
        slot: DetectionSlot,
        play: PlayResult,
    ) -> EngineResult<DetectionLedgerResult> {
        let next_ledger =
            Self::end_ledger_session(ledger, slot, play.state.scene.encounter.seconds)?;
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

enum GrappleStep {
    Passed(Option<String>),
    Failed,
}

fn resolve_study_grapple(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    profile: &DetectionProfile,
    grappled: bool,
    grapple_die: Option<u32>,
    check_facts: &mut Vec<String>,
) -> EngineResult<GrappleStep> {
    if !grappled {
        if grapple_die.is_some() {
            return Err(EngineError::invalid_input(profile.unexpected_grapple_msg()));
        }
        return Ok(GrappleStep::Passed(None));
    }
    let die =
        grapple_die.ok_or_else(|| EngineError::missing_evidence(profile.missing_grapple_msg()))?;
    if profile.slot != DetectionSlot::Spirits {
        validate_d20(die, profile.missing_grapple_msg())?;
    }
    let dc = 20 + i64::from(profile.slot.spell_level());
    let event = format!("{}-maintenance:{}", profile.slug, d.class_play.revision);
    let source = format!("Actual grappled {} maintenance", profile.title);
    let outcome = resolve_concentration_check(
        engine,
        d,
        state,
        ConcentrationCheckRequest {
            die,
            dc,
            event: &event,
            source: &source,
            combat_casting: false,
        },
        check_facts,
    )?;
    if !outcome.passed {
        crate::reactive_actions::spend_standard_action(state).map_err(EngineError::rule_failure)?;
        profile.slot.clear(state);
        check_facts.extend(profile.grapple_facts(outcome.total, outcome.dc, false));
        return Ok(GrappleStep::Failed);
    }
    Ok(GrappleStep::Passed(
        profile
            .grapple_facts(outcome.total, outcome.dc, true)
            .into_iter()
            .next(),
    ))
}

fn validate_injury_target<'a>(
    d: &'a CharacterDraft,
    index: usize,
    die: u32,
    profile: &DetectionProfile,
) -> EngineResult<&'a DetectionConcentrationDamage> {
    let missing_msg = match profile.slot {
        DetectionSlot::Evil => "No ongoing Detect Evil",
        DetectionSlot::Magic => "No ongoing Spellthief Detect Magic",
        DetectionSlot::Spirits => "No ongoing Detect Spirits",
    };
    let session = profile
        .slot
        .snapshot(&d.class_play)
        .ok_or_else(|| EngineError::rule_failure(missing_msg))?;
    let now = d.class_play.scene.encounter.seconds;
    let expired =
        !is_active_at(session.expires, now, false, false) || session.concentration_until < now;
    match profile.slot {
        DetectionSlot::Spirits => {
            if expired {
                return Err(EngineError::rule_failure(
                    "Detection concentration expired before injury resolution",
                ));
            }
            session
                .injuries
                .get(index)
                .filter(|item| item.passed.is_none())
                .ok_or_else(|| {
                    EngineError::invalid_input("Choose an unresolved actual detection injury")
                })
        }
        DetectionSlot::Evil => {
            let item = session
                .injuries
                .get(index)
                .filter(|item| item.passed.is_none())
                .ok_or_else(|| {
                    EngineError::invalid_input("Choose an unresolved detection injury")
                })?;
            if expired {
                return Err(EngineError::rule_failure(
                    "Supply a valid Concentration die during the ongoing detection",
                ));
            }
            validate_d20(
                die,
                "Supply a valid Concentration die during the ongoing detection",
            )?;
            Ok(item)
        }
        DetectionSlot::Magic => {
            let item = session
                .injuries
                .get(index)
                .ok_or_else(|| EngineError::invalid_input("Unknown concentration injury"))?;
            if item.passed.is_some() {
                return Err(EngineError::rule_failure(
                    "This concentration injury has already been resolved",
                ));
            }
            if expired {
                return Err(EngineError::rule_failure(
                    "Concentration already expired; end the detection session",
                ));
            }
            Ok(item)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        paladin_detection::PaladinDetectEvilRequest,
        spellthief_detection::{
            DetectMagicInitialAurasRequest, DetectMagicStudyRequest, LingeringMagicAuraRecord,
        },
        spirit_detection::{DetectSpiritsStartRequest, SpiritResidualAuraRecord},
    };
    use pcgen_core::{
        build::DecisionStatus,
        class_play::{CombatFacts, EncounterPlane, SceneActor, TargetBody, TargetPath},
        spelltheft::SpellLikeEnvironmentCheck,
        spirit_shaman::SpiritObservation,
        tactics::{DetectMagicAura, DetectionEnvironment, EvilAura, EvilAuraKind},
        AdvancementFrame,
    };
    use std::collections::BTreeMap;

    fn test_engine() -> &'static Engine {
        static ENGINE: std::sync::OnceLock<Engine> = std::sync::OnceLock::new();
        ENGINE.get_or_init(|| Engine::new(pcgen_test_support::official_pack().clone()))
    }

    fn observer(class: &str, levels: u32, alignment: &str) -> CharacterDraft {
        let mut draft = CharacterDraft {
            id: "observer".into(),
            name: "Observer".into(),
            race_id: "Human".into(),
            alignment: alignment.into(),
            stats: BTreeMap::from([
                ("STR".into(), 12),
                ("DEX".into(), 12),
                ("CON".into(), 14),
                ("INT".into(), 14),
                ("WIS".into(), 14),
                ("CHA".into(), 16),
            ]),
            ..Default::default()
        };
        for level in 1..=levels {
            draft
                .advancement
                .push(AdvancementFrame::single(level, class, level, 4, 0));
        }
        draft.class_play.scene.actors.insert(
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
                space: 1,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        draft
    }

    #[test]
    fn shared_tiering_barriers_and_lingering_expiry_follow_raw() {
        assert_eq!(tier_from_thresholds(10, [10, 25, 50]), 1);
        assert_eq!(tier_from_thresholds(11, [10, 25, 50]), 2);
        assert_eq!(tier_from_thresholds(51, [10, 25, 50]), 4);
        assert_eq!(tier_from_thresholds(0, [3, 6, 9]), 1);
        assert_eq!(tier_from_thresholds(21, [5, 11, 20]), 4);
        assert_eq!(aura_power_name(0, "dim", "unknown"), "dim");
        assert_eq!(aura_power_name(0, "dim residual", "none"), "dim residual");
        assert_eq!(lingering_duration_unit(1), Some(6));
        assert_eq!(lingering_duration_unit(4), Some(86_400));
        assert_eq!(lingering_duration_unit(5), None);

        let spec = LingeringAuraSpec {
            id: "a1",
            source: "Ended spell",
            max_source_len: 1000,
            ended_at: 100,
            die: 4,
            already_recorded: false,
            invalid_message: "bad",
            overflow_message: "overflow",
        };
        assert_eq!(
            compute_lingering_expiry(120, spec, || Ok(3)).expect("valid"),
            (3, 2500)
        );
        let bad_die = compute_lingering_expiry(120, LingeringAuraSpec { die: 7, ..spec }, || Ok(2))
            .expect_err("die > 6");
        assert_eq!(bad_die.decision_status(), DecisionStatus::Failed);
        assert!(matches!(bad_die, EngineError::InvalidInput(_)));
        let ovf = compute_lingering_expiry(
            u64::MAX,
            LingeringAuraSpec {
                ended_at: u64::MAX,
                die: 1,
                ..spec
            },
            || Ok(4),
        )
        .expect_err("overflow");
        assert!(matches!(ovf, EngineError::ArithmeticOverflow(_)));

        let clear = ConeBarrierCheck {
            within_cone: true,
            distance_feet: 60,
            stone_inches: 11,
            metal_inches: 0,
            lead_sheet: false,
            wood_or_dirt_inches: 35,
        };
        assert!(clear.penetrates_cone());
        assert!(!ConeBarrierCheck {
            distance_feet: 65,
            ..clear
        }
        .penetrates_cone());
        assert!(!ConeBarrierCheck {
            stone_inches: 12,
            ..clear
        }
        .barriers_clear());
        assert!(!ConeBarrierCheck {
            metal_inches: 1,
            ..clear
        }
        .barriers_clear());
        assert!(!ConeBarrierCheck {
            lead_sheet: true,
            ..clear
        }
        .barriers_clear());
        assert!(!ConeBarrierCheck {
            wood_or_dirt_inches: 36,
            ..clear
        }
        .barriers_clear());
        assert!(is_good_alignment("LG") && !is_good_alignment("TN"));
        assert!(has_overwhelming_stun_trigger(6, [(4, 12)]));
        assert!(!has_overwhelming_stun_trigger(6, [(4, 11)]));
        assert_eq!(next_study_round("hall", "hall", 2), 3);
        assert_eq!(next_study_round("hall", "crypt", 3), 1);
    }

    #[test]
    fn paladin_detect_evil_classifies_missing_evidence_stun_and_failed() {
        let engine = test_engine();
        let paladin = observer("Paladin", 5, "LG");
        let fiend = EvilAura {
            id: "fiend".into(),
            source: "Pit fiend".into(),
            categories: vec![(EvilAuraKind::Outsider, 11)],
            distance_feet: 30,
            within_cone: true,
            in_line_of_sight: true,
            stone_inches: 0,
            metal_inches: 0,
            lead_sheet: false,
            wood_or_dirt_inches: 0,
        };
        let req = PaladinDetectEvilRequest {
            area: "nave",
            auras: std::slice::from_ref(&fiend),
            suppressed: false,
            defensive_die: None,
            threats_resolved: false,
            injuries: &[],
            environment: &[],
        };
        let missing = engine
            .activate_paladin_detect_evil_with_context(&paladin, req)
            .expect_err("missing threats");
        assert_eq!(missing.decision_status(), DecisionStatus::MissingEvidence);
        let started = engine
            .activate_paladin_detect_evil_with_context(
                &paladin,
                PaladinDetectEvilRequest {
                    threats_resolved: true,
                    ..req
                },
            )
            .expect("round 1");
        let mut r2 = paladin.clone();
        r2.class_play = started.state;
        r2.class_play.scene.encounter.seconds = SECONDS_PER_ROUND;
        let stunned = engine
            .study_paladin_detect_evil_with_context(&r2, "nave", &[fiend], false, None, &[])
            .expect("stun");
        assert!(
            !stunned.success
                && stunned
                    .state
                    .combat
                    .tactics
                    .paladin_evil_detection
                    .is_none()
        );
        let no_sess = engine
            .study_paladin_detect_evil_with_context(&paladin, "nave", &[], false, None, &[])
            .expect_err("no session");
        assert_eq!(no_sess.decision_status(), DecisionStatus::Failed);
    }

    #[test]
    fn detect_magic_classifies_grapple_missing_evidence_and_residual_needs_ruling() {
        let engine = test_engine();
        let mut warlock = observer("Warlock", 4, "CN");
        warlock.class_play.scene.encounter.seconds = 60;
        warlock.class_play = engine
            .record_lingering_magic_aura(
                &warlock,
                LingeringMagicAuraRecord {
                    id: "ward",
                    source: "Glyph",
                    spell_level: Some(4),
                    item_level: None,
                    ended_at: 60,
                    die: 3,
                },
            )
            .expect("linger")
            .state;
        warlock.class_play = engine
            .activate_detect_magic_with_initial_auras(
                &warlock,
                DetectMagicInitialAurasRequest {
                    class: "Warlock",
                    area: "vault",
                    standard_available: true,
                    suppressed: false,
                    activation: &Default::default(),
                    auras: &[],
                },
            )
            .expect("activate")
            .state;
        let study = DetectMagicStudyRequest {
            area: "vault",
            auras: &[],
            standard_available: true,
            sla_suppressed: false,
            grapple_die: None,
            environment: &[],
        };
        let mut grappled = warlock.clone();
        grappled.class_play.scene.encounter.seconds = 66;
        grappled
            .class_play
            .scene
            .encounter
            .conditions
            .push(EncounterCondition {
                source: "Ogre".into(),
                target: "self".into(),
                name: "grappled".into(),
                remaining_seconds: None,
                aura_radius_feet: None,
            });
        assert_eq!(
            engine
                .study_spellthief_detect_magic_with_context(&grappled, study)
                .expect_err("missing grapple die")
                .decision_status(),
            DecisionStatus::MissingEvidence
        );
        warlock.class_play.scene.encounter.seconds = 66;
        warlock.class_play = engine
            .study_spellthief_detect_magic_with_context(&warlock, study)
            .expect("r2")
            .state;
        warlock.class_play.scene.encounter.seconds = 72;
        let residual = DetectMagicAura {
            id: "ward".into(),
            source: "Glyph".into(),
            school: "Abjuration".into(),
            spell_level: None,
            item_caster_level: None,
            distance_feet: 15,
            within_cone: true,
            stone_inches: 0,
            metal_inches: 0,
            lead_sheet: false,
            wood_or_dirt_inches: 0,
            in_line_of_sight: true,
            spellcraft_die: Some(12),
        };
        let ruling = engine
            .study_spellthief_detect_magic_with_context(
                &warlock,
                DetectMagicStudyRequest {
                    auras: &[residual],
                    ..study
                },
            )
            .expect_err("needs ruling");
        assert!(matches!(ruling, EngineError::NeedsRuling(_)));
        assert_eq!(ruling.decision_status(), DecisionStatus::NeedsRuling);
    }

    #[test]
    fn detect_spirits_classifies_missing_evidence_injury_and_env_failures() {
        let engine = test_engine();
        let mut shaman = observer("Spirit Shaman", 3, "NG");
        shaman.class_play.scene.encounter.combat.insert(
            "self".into(),
            CombatFacts {
                fear_immune: false,
                touch_ac: 11,
                hit_dice: 3,
                intelligence: 14,
                sense_motive: 2,
                base_attack_bonus: 2,
            },
        );
        let obs = SpiritObservation {
            target: "ghost".into(),
            source: "Corridor".into(),
            within_cone: true,
            in_line_of_sight: true,
            stone_inches: 0,
            metal_inches: 0,
            wood_or_dirt_inches: 0,
            lead_sheet: false,
            additional: None,
        };
        let start_req = DetectSpiritsStartRequest {
            area: "shrine",
            observations: &[obs],
            suppressed: false,
            defensive_die: None,
            threats_resolved: true,
            injuries: &[],
            environment: &[],
        };
        assert_eq!(
            engine
                .start_detect_spirits_with_context(&shaman, start_req)
                .expect_err("unregistered")
                .decision_status(),
            DecisionStatus::MissingEvidence
        );
        assert_eq!(
            engine
                .record_spirit_residual_aura(
                    &shaman,
                    SpiritResidualAuraRecord {
                        id: "ash",
                        original_power: 2,
                        ended_at: 0,
                        x: 10,
                        y: 0,
                        plane: EncounterPlane::Material,
                        die: 3,
                        destroyed_spirit_confirmed: false,
                        source: "Rumor",
                    },
                )
                .expect_err("unconfirmed")
                .decision_status(),
            DecisionStatus::MissingEvidence
        );
        let empty_start = DetectSpiritsStartRequest {
            observations: &[],
            ..start_req
        };
        shaman.class_play = engine
            .start_detect_spirits_with_context(&shaman, empty_start)
            .expect("start")
            .state;
        if let Some(session) = shaman.class_play.spirit.spirit_detection.as_mut() {
            session.injuries.push(DetectionConcentrationDamage {
                damage: 30,
                continuous: false,
                die: None,
                passed: None,
            });
        }
        let inj = engine
            .resolve_detect_spirits_injury(&shaman, 0, 1)
            .expect("injury");
        assert!(!inj.success && inj.state.spirit.spirit_detection.is_none());
        shaman.class_play = inj.state;
        shaman.class_play = engine
            .start_detect_spirits_with_context(&shaman, empty_start)
            .expect("restart")
            .state;
        shaman.class_play.scene.encounter.seconds = SECONDS_PER_ROUND;
        let env = engine
            .study_detect_spirits_with_context(
                &shaman,
                "shrine",
                &[],
                false,
                None,
                &[SpellLikeEnvironmentCheck {
                    kind: DetectionEnvironment::ExtraordinaryMotion,
                    source: "Quake".into(),
                    die: 1,
                    actual_during_activation: true,
                    spell: None,
                }],
            )
            .expect("env fail");
        assert!(!env.success && env.state.spirit.spirit_detection.is_none());
        assert!(engine.end_detect_spirits(&shaman).expect("end").success);
    }

    #[test]
    fn spirit_guide_handover_and_legacy_string_bridges_preserve_raw() {
        let engine = test_engine();
        let mut shaman = observer("Spirit Shaman", 10, "NG");
        shaman.class_play.scene.encounter.combat.insert(
            "self".into(),
            CombatFacts {
                fear_immune: false,
                touch_ac: 11,
                hit_dice: 10,
                intelligence: 14,
                sense_motive: 2,
                base_attack_bonus: 7,
            },
        );
        shaman.class_play = engine
            .start_detect_spirits_with_context(
                &shaman,
                DetectSpiritsStartRequest {
                    area: "grove",
                    observations: &[],
                    suppressed: false,
                    defensive_die: None,
                    threats_resolved: true,
                    injuries: &[],
                    environment: &[],
                },
            )
            .expect("start")
            .state;
        shaman.class_play = engine
            .guide_detect_spirits(&shaman, "Guide takes watch", false)
            .expect("assign guide")
            .state;
        assert!(DetectionSlot::Spirits.is_guided(&shaman.class_play));

        shaman.class_play.scene.encounter.seconds = 12;
        let guide_env_err = engine
            .study_detect_spirits_with_context(
                &shaman,
                "grove",
                &[],
                false,
                None,
                &[SpellLikeEnvironmentCheck {
                    kind: DetectionEnvironment::VigorousMotion,
                    source: "Boat".into(),
                    die: 15,
                    actual_during_activation: true,
                    spell: None,
                }],
            )
            .expect_err("guide-owned session rejects self environmental checks");
        assert_eq!(guide_env_err.decision_status(), DecisionStatus::Failed);

        let resumed = engine
            .resume_detect_spirits_with_environment(&shaman, "Shaman resumes", None, &[])
            .expect("resume");
        assert!(resumed.success);
        assert!(!DetectionSlot::Spirits.is_guided(&resumed.state));

        // Typed EngineResult errors preserve inner rule messages.
        let detect_err = engine
            .resolve_detect_evil_injury(&shaman, 0, 10)
            .expect_err("no ongoing Detect Evil");
        assert!(detect_err.message().contains("No ongoing Detect Evil"));
        assert!(
            engine
                .end_paladin_detect_evil(&shaman)
                .expect("end evil")
                .success
        );
        assert!(
            engine
                .end_spellthief_detect_magic(&shaman)
                .expect("end magic")
                .success
        );
    }
}
