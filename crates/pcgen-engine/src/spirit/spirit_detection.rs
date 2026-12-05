//! CD p.17 Detect Spirits inherits Detect Undead, not Detect Evil or vision.

#[path = "detection_scan.rs"]
pub(crate) mod detection_scan;

pub use detection_scan::{
    DetectionActionMode, DetectionLedgerResult, DETECTION_CONCURRENCY_GROUP,
    DETECT_EVIL_FOCUS_MARK_KIND, GUIDE_MAGIC_CONCURRENCY_GROUP,
};

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use detection_scan::{
    aura_power_name, compute_lingering_expiry, has_overwhelming_stun_trigger, is_good_alignment,
    self_cannot_concentrate, strongest_aura_name, tier_from_thresholds, ActivationChecks,
    ConeBarrierCheck, DetectionProfile, DetectionScanEngine, DetectionSlot, ImmediateRound1Input,
    LingeringAuraSpec, ResumeGuideRequest, StudyExecutionInput, StudyOutcome,
};
use pcgen_core::{
    class_play::ClassPlay,
    encounter_ledger::EncounterLedger,
    mechanisms::{ActionEconomyCost, MechanismSpec},
    spirit_shaman::SpiritObservation,
};

const DETECT_SPIRITS: DetectionProfile = DetectionProfile {
    slot: DetectionSlot::Spirits,
    title: "Detect Spirits",
    slug: "detect-spirits",
    residual_name: "dim residual",
    fallback_name: "none",
    trim_area: true,
    spend_standard_first: false,
    end_fact: "Detect Spirits concentration ended; no slot, action or daily use refunded.",
};

pub(crate) fn detection_is_guided(state: &ClassPlay, kind: &str) -> bool {
    DetectionSlot::from_kind(kind).is_some_and(|slot| slot.is_guided(state))
}

pub(crate) fn guide_busy(state: &ClassPlay) -> bool {
    [
        DetectionSlot::Magic,
        DetectionSlot::Evil,
        DetectionSlot::Spirits,
    ]
    .iter()
    .any(|slot| slot.is_guided(state))
        || state
            .companions
            .augment_familiar_sessions
            .iter()
            .any(|(casting, session)| {
                session.guide_source.is_some()
                    && session.tail_until.is_none()
                    && crate::augment_familiar::active(state, casting, &session.target)
            })
}

pub(crate) fn require_guide_assignment(d: &CharacterDraft, suppressed: bool) -> EngineResult<()> {
    crate::monk_actions::require_action_available(d).map_err(EngineError::rule_failure)?;
    crate::combat::require_attention(d).map_err(EngineError::rule_failure)?;
    crate::spellthief::require_supernatural_use(d, "self").map_err(EngineError::rule_failure)?;
    if d.level_in_class("Spirit Shaman") < 10
        || suppressed
        || guide_magic_suppressed(&d.class_play)
        || guide_busy(&d.class_play)
        || self_cannot_concentrate(d)
        || d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| !turn.own_turn_open)
    {
        return Err(EngineError::rule_failure(
            "Require capable Spirit Shaman 10, actual own turn, unsuppressed Guide Magic and no other effect assigned to the one guide",
        ));
    }
    Ok(())
}

pub(crate) fn guide_magic_suppressed(state: &ClassPlay) -> bool {
    state
        .spirit
        .guide_magic_suppressions
        .iter()
        .any(|record| record.ended.is_none())
}

pub(crate) fn refresh_guide_suppression(state: &mut ClassPlay) {
    if !guide_magic_suppressed(state) {
        return;
    }
    let now = state.scene.encounter.seconds;
    let magic = DetectionSlot::Magic
        .is_guided(state)
        .then(|| state.combat.tactics.spellthief_detect_magic.take())
        .flatten()
        .filter(|s| s.expires > now);
    let evil = DetectionSlot::Evil
        .is_guided(state)
        .then(|| state.combat.tactics.paladin_evil_detection.take())
        .flatten()
        .filter(|s| s.expires > now);
    let spirits = DetectionSlot::Spirits
        .is_guided(state)
        .then(|| state.spirit.spirit_detection.take())
        .flatten()
        .filter(|s| s.expires > now);
    let augments = crate::augment_familiar::end_guide_concentration(state);
    if let Some(rec) = state
        .spirit
        .guide_magic_suppressions
        .iter_mut()
        .rev()
        .find(|r| r.ended.is_none())
    {
        rec.interrupted_magic.extend(magic);
        rec.interrupted_evil.extend(evil);
        rec.interrupted_augments.extend(augments);
        rec.interrupted_detections.extend(spirits);
    }
}

fn power(hd: u32) -> u32 {
    tier_from_thresholds(hd, [1, 4, 10])
}

fn name(tier: u32) -> &'static str {
    aura_power_name(
        tier,
        DETECT_SPIRITS.residual_name,
        DETECT_SPIRITS.fallback_name,
    )
}

fn capable(d: &CharacterDraft, suppressed: bool) -> EngineResult<()> {
    crate::monk_actions::require_action_available(d).map_err(EngineError::rule_failure)?;
    crate::combat::require_attention(d).map_err(EngineError::rule_failure)?;
    if d.level_in_class("Spirit Shaman") < 3 || suppressed || self_cannot_concentrate(d) {
        return Err(EngineError::rule_failure(
            "Detect Spirits requires capable Spirit Shaman 3, unsuppressed spell-like power and concentration",
        ));
    }
    Ok(())
}

pub use crate::spirit_shaman::ExternalSpiritDispel;

#[derive(Debug, Clone, Copy)]
pub struct OrdinarySpiritDispel<'a> {
    pub event: &'a str,
    pub attacker: &'a str,
    pub caster_level: u32,
    pub die: u32,
    pub source: &'a str,
    pub casting_resolved: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct SpiritResidualAuraRecord<'a> {
    pub id: &'a str,
    pub original_power: u32,
    pub ended_at: u64,
    pub x: i32,
    pub y: i32,
    pub plane: pcgen_core::class_play::EncounterPlane,
    pub die: u32,
    pub destroyed_spirit_confirmed: bool,
    pub source: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct DetectSpiritsStartRequest<'a> {
    pub area: &'a str,
    pub observations: &'a [SpiritObservation],
    pub suppressed: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}

impl Engine {
    pub fn resume_class_detection(
        &self,
        d: &CharacterDraft,
        kind: &str,
        source: &str,
        grapple_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.resume_class_detection_with_environment(d, kind, source, grapple_die, &[])
    }

    pub fn resume_class_detection_with_environment_checked(
        &self,
        d: &CharacterDraft,
        kind: &str,
        source: &str,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> EngineResult<PlayResult> {
        crate::combat::require_confusion_nonattack_action(d).map_err(EngineError::rule_failure)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::rule_failure)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::rule_failure)?;
        crate::combat::require_attention(d).map_err(EngineError::rule_failure)?;
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if guide_magic_suppressed(&d.class_play) || source_invalid || self_cannot_concentrate(d) {
            let msg = "Require an actual uninterrupted guide concentration, capable shaman and current handover source; no retroactive rescue after suppression";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let (slot, missing_msg) = match kind {
            "detect_magic" => (DetectionSlot::Magic, "No Detect Magic"),
            "detect_evil" => {
                if d.class_play.combat.tactics.paladin_evil_detection.is_some()
                    && !crate::paladin::active(d)
                {
                    return Err(EngineError::rule_failure(
                        "Detect Evil's native Paladin source is unavailable",
                    ));
                }
                (DetectionSlot::Evil, "No Detect Evil")
            }
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose actual Detect Magic or Detect Evil for this handover",
                ));
            }
        };
        DetectionScanEngine::resume_guided_session_checked(
            self,
            d,
            slot,
            ResumeGuideRequest {
                source,
                grapple_die,
                environment,
                missing_session_msg: missing_msg,
            },
            |passed, total, dc| {
                format!(
                    "{kind} returned to shaman concentration: maintained {passed}; grapple total {total:?} vs DC {dc} when applicable, no Combat Casting maintenance bonus. Standard action spent; no aura report, duration reset, daily-use refund or lost-concentration recovery."
                )
            },
        )
    }

    pub fn resume_class_detection_with_environment(
        &self,
        d: &CharacterDraft,
        kind: &str,
        source: &str,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        self.resume_class_detection_with_environment_checked(
            d,
            kind,
            source,
            grapple_die,
            environment,
        )
        .map_err(Into::into)
    }

    pub fn guide_class_detection_checked(
        &self,
        d: &CharacterDraft,
        kind: &str,
        source: &str,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        require_guide_assignment(d, suppressed)?;
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::missing_evidence(
                "Supply actual Guide Magic assignment evidence",
            ));
        }
        let (slot, missing_msg) = match kind {
            "detect_magic" => (
                DetectionSlot::Magic,
                "Activate actual class Detect Magic first",
            ),
            "detect_evil" => (DetectionSlot::Evil, "Activate actual Detect Evil first"),
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose the supported actual class Detect Magic or Detect Evil session",
                ));
            }
        };
        DetectionScanEngine::assign_guide_checked(
            d,
            slot,
            source,
            missing_msg,
            "Assign only an ongoing uninterrupted detection after resolving all pending injuries; no retroactive rescue or duration reset",
            format!(
                "Guide Magic assigned to {kind} as a free action. Original activation/daily cost, maximum duration, staged information and source restrictions remain. One guide cannot maintain another supported effect simultaneously; shaman actions/injuries do not interrupt guide concentration."
            ),
        )
    }

    pub fn guide_class_detection(
        &self,
        d: &CharacterDraft,
        kind: &str,
        source: &str,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.guide_class_detection_checked(d, kind, source, suppressed)
            .map_err(Into::into)
    }

    pub fn record_guide_magic_suppression_checked(
        &self,
        d: &CharacterDraft,
        event: &str,
        suppressed: bool,
        source: &str,
        actual_event: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_event
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            let msg = "Confirm the actual supernatural suppression source/event identity and bounded evidence; the guide is not a separately targetable creature";
            return Err(if !actual_event {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let now = d.class_play.scene.encounter.seconds;
        let mut state = d.class_play.clone();
        if suppressed {
            if d.level_in_class("Spirit Shaman") < 10
                || state
                    .spirit
                    .guide_magic_suppressions
                    .iter()
                    .any(|r| r.event == event.trim())
            {
                return Err(EngineError::rule_failure(
                    "Require Spirit Shaman 10 and a new actual suppression-instance identity; an old ended source cannot be reopened",
                ));
            }
            state.spirit.guide_magic_suppressions.push(
                pcgen_core::spirit_shaman::GuideMagicSuppression {
                    interrupted_magic: Vec::new(),
                    interrupted_evil: Vec::new(),
                    interrupted_augments: Vec::new(),
                    event: event.trim().into(),
                    started: now,
                    source: source.trim().into(),
                    ended: None,
                    interrupted_detections: Vec::new(),
                },
            );
            refresh_guide_suppression(&mut state);
        } else {
            let record = state
                .spirit
                .guide_magic_suppressions
                .iter_mut()
                .find(|r| r.event == event.trim() && r.ended.is_none())
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Choose this exact still-active Guide Magic suppression instance",
                    )
                })?;
            if record.started > now {
                return Err(EngineError::rule_failure(
                    "Suppression cannot end before its actual onset",
                ));
            }
            record.ended = Some((now, source.trim().into()));
        }
        let remaining = state
            .spirit
            .guide_magic_suppressions
            .iter()
            .filter(|r| r.ended.is_none())
            .count();
        DetectionScanEngine::finish(
            state,
            true,
            vec![format!(
                "Guide Magic suppression event {event}: active {suppressed}; remaining independent suppression sources {remaining}. New guide assignments are unavailable while any source remains. Loss of guide concentration ends its maintained Detect Spirits and archives that session; ending suppression does not recreate it or spend/refresh any action. Self-maintained detection is not assigned to the guide automatically. Ordinary Dispel Magic cannot suppress the supernatural Guide Magic ability, and Hamper Magic's new-use restriction is not an ongoing-source suppression event."
            )],
        )
    }

    pub fn record_guide_magic_suppression(
        &self,
        d: &CharacterDraft,
        event: &str,
        suppressed: bool,
        source: &str,
        actual_event: bool,
    ) -> Result<PlayResult, String> {
        self.record_guide_magic_suppression_checked(d, event, suppressed, source, actual_event)
            .map_err(Into::into)
    }

    /// Resolve one external ordinary Dispel Magic targeted at this SLA only.
    /// Source casting expenditure is confirmed separately, never fabricated.
    pub fn dispel_detect_spirits(
        &self,
        d: &CharacterDraft,
        req: OrdinarySpiritDispel<'_>,
    ) -> Result<PlayResult, String> {
        self.dispel_detect_spirits_with_kind(
            d,
            ExternalSpiritDispel {
                event: req.event,
                attacker: req.attacker,
                caster_level: req.caster_level,
                die: req.die,
                greater: false,
                source: req.source,
                casting_resolved: req.casting_resolved,
            },
        )
    }

    pub fn dispel_detect_spirits_with_kind_checked(
        &self,
        d: &CharacterDraft,
        req: ExternalSpiritDispel<'_>,
    ) -> EngineResult<PlayResult> {
        let ExternalSpiritDispel {
            event,
            attacker,
            caster_level,
            die,
            greater,
            source,
            ..
        } = req;
        let total = self
            .external_spirit_dispel_check(d, req)
            .map_err(EngineError::from_legacy)?;
        let now = d.class_play.scene.encounter.seconds;
        let session = d
            .class_play
            .spirit
            .spirit_detection
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No ongoing Detect Spirits to dispel"))?;
        if session.expires <= now
            || session.guide_source.is_none() && session.concentration_until < now
        {
            return Err(EngineError::rule_failure(
                "The detection has already expired or lost concentration",
            ));
        }
        let dc = 11 + i64::from(session.caster_level);
        let dispelled = total >= dc;
        let mut state = d.class_play.clone();
        state.spirit.spirit_detection_dispels.insert(
            event.trim().into(),
            pcgen_core::spirit_shaman::SpiritDetectionDispel {
                greater,
                attacker: attacker.into(),
                seconds: now,
                caster_level,
                die,
                total,
                dc,
                dispelled,
                source: source.trim().into(),
                detection: session.clone(),
            },
        );
        if dispelled {
            DetectionSlot::Spirits.clear(&mut state);
        }
        DetectionScanEngine::finish(
            state,
            dispelled,
            vec![format!(
                "Targeted dispel vs Detect Spirits: d20 {die}, source CL {caster_level}, Greater {greater}, capped total {total}, DC {dc}; dispelled {dispelled}. Natural 1/20 have no automatic result. Success ends this SLA and releases its guide assignment; failure leaves duration, stage and ownership unchanged. Guide Magic itself is supernatural and is not dispelled. External casting resources are not replayed; area/creature-target dispel ordering and exceptional modifiers need their own paths."
            )],
        )
    }

    pub fn dispel_detect_spirits_with_kind(
        &self,
        d: &CharacterDraft,
        req: ExternalSpiritDispel<'_>,
    ) -> Result<PlayResult, String> {
        self.dispel_detect_spirits_with_kind_checked(d, req)
            .map_err(Into::into)
    }

    pub fn guide_detect_spirits_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        if guide_magic_suppressed(&d.class_play) {
            return Err(EngineError::rule_failure(
                "Guide Magic is suppressed by a recorded actual source; no guide assignment or retroactive handover is available",
            ));
        }
        require_guide_assignment(d, suppressed)?;
        let source_empty = source.trim().is_empty();
        if d.level_in_class("Spirit Shaman") < 10 || source_empty || source.len() > 1000 {
            let msg =
                "Require Spirit Shaman 10 and actual unsuppressed Guide Magic source evidence";
            return Err(if source_empty {
                EngineError::missing_evidence(msg)
            } else if source.len() > 1000 {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        DetectionScanEngine::assign_guide_checked(
            d,
            DetectionSlot::Spirits,
            source,
            "Begin an actual Detect Spirits session before assigning the guide",
            "Assign the guide once to an ongoing uninterrupted detection after resolving all existing injuries; no retroactive rescue",
            "Guide Magic assigned to Detect Spirits as a free action. The guide maintains this one SLA without the shaman's standard action or injury/grapple/environment checks. Maximum duration and staged observations remain; no separate guide actor is created. Other concentration spells and direct assignment switching require further integration.".into(),
        )
    }

    pub fn guide_detect_spirits(
        &self,
        d: &CharacterDraft,
        source: &str,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.guide_detect_spirits_checked(d, source, suppressed)
            .map_err(Into::into)
    }

    /// Re-establish the shaman's own concentration with its ordinary action;
    /// returning ownership is not a new SLA activation or duration reset.
    pub fn resume_detect_spirits_concentration(
        &self,
        d: &CharacterDraft,
        source: &str,
        grapple_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.resume_detect_spirits_with_environment(d, source, grapple_die, &[])
    }

    pub fn resume_detect_spirits_with_environment_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> EngineResult<PlayResult> {
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::rule_failure)?;
        crate::combat::require_confusion_nonattack_action(d).map_err(EngineError::rule_failure)?;
        if guide_magic_suppressed(&d.class_play) {
            return Err(EngineError::rule_failure(
                "The guide already lost concentration to suppression; an after-the-event handover cannot rescue the ended SLA. Resolve source order or activate a fresh detection",
            ));
        }
        capable(d, false)?;
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::missing_evidence(
                "Supply actual concentration handover evidence",
            ));
        }
        DetectionScanEngine::resume_guided_session_checked(
            self,
            d,
            DetectionSlot::Spirits,
            ResumeGuideRequest {
                source,
                grapple_die,
                environment,
                missing_session_msg: "No actual Detect Spirits session to resume",
            },
            |passed, total, dc| {
                format!(
                    "Detect Spirits concentration returned to shaman: maintained {passed}; grapple Concentration {total:?} vs DC {dc} if applicable. Standard action spent, no Combat Casting maintenance bonus, new aura report, duration extension or progress reset. Original source evidence: {}",
                    source.trim()
                )
            },
        )
    }

    pub fn resume_detect_spirits_with_environment(
        &self,
        d: &CharacterDraft,
        source: &str,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        self.resume_detect_spirits_with_environment_checked(d, source, grapple_die, environment)
            .map_err(Into::into)
    }

    pub fn record_spirit_residual_aura_checked(
        &self,
        d: &CharacterDraft,
        req: SpiritResidualAuraRecord<'_>,
    ) -> EngineResult<PlayResult> {
        let SpiritResidualAuraRecord {
            id,
            original_power,
            ended_at,
            x,
            y,
            plane,
            die,
            destroyed_spirit_confirmed,
            source,
        } = req;
        let invalid_msg = "Record a unique destroyed spirit's residual identity separate from actor IDs, original strength 1–4, actual past/current destruction time, fixed location/plane, one d6 and source evidence; moving an intact spirit does not create a residual aura";
        if !destroyed_spirit_confirmed {
            return Err(EngineError::missing_evidence(invalid_msg));
        }
        if d.class_play.scene.actors.contains_key(id.trim())
            || x.unsigned_abs() > 10000
            || y.unsigned_abs() > 10000
        {
            return Err(EngineError::invalid_input(invalid_msg));
        }
        let (_, expires) = compute_lingering_expiry(
            d.class_play.scene.encounter.seconds,
            LingeringAuraSpec {
                id,
                source,
                max_source_len: 1000,
                ended_at,
                die,
                already_recorded: d
                    .class_play
                    .spirit
                    .spirit_residual_auras
                    .contains_key(id.trim()),
                invalid_message: invalid_msg,
                overflow_message: "Spirit residual expiry overflow",
            },
            || Ok(original_power),
        )?;
        let mut state = d.class_play.clone();
        state.spirit.spirit_residual_auras.insert(
            id.trim().into(),
            pcgen_core::spirit_shaman::SpiritResidualAura {
                x,
                y,
                plane,
                original_power,
                ended_at,
                expires,
                die,
                source: source.trim().into(),
            },
        );
        DetectionScanEngine::finish(
            state,
            true,
            vec![format!(
                "Destroyed spirit residual {id}: original {}, one frozen d6 {die}, dim aura at ({x},{y}) on {plane:?} until second {expires}. It is not a creature and cannot regain original aura power or trigger overwhelming-aura stun.",
                name(original_power)
            )],
        )
    }

    pub fn record_spirit_residual_aura(
        &self,
        d: &CharacterDraft,
        req: SpiritResidualAuraRecord<'_>,
    ) -> Result<PlayResult, String> {
        self.record_spirit_residual_aura_checked(d, req)
            .map_err(Into::into)
    }

    fn observed_spirits<'a>(
        &self,
        d: &CharacterDraft,
        observations: &'a [SpiritObservation],
    ) -> EngineResult<Vec<(&'a SpiritObservation, u32, u32)>> {
        if observations.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply at most 1000 sourced spirit observations",
            ));
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register observer"))?;
        let mut seen = std::collections::BTreeSet::new();
        let mut result = Vec::new();
        for obs in observations {
            if !seen.insert(&obs.target) || obs.source.trim().is_empty() || obs.source.len() > 1000
            {
                return Err(EngineError::invalid_input(
                    "Use distinct actor observations with bounded actual cone/barrier evidence",
                ));
            }
            let barrier = ConeBarrierCheck {
                within_cone: obs.within_cone,
                distance_feet: 0,
                stone_inches: obs.stone_inches,
                metal_inches: obs.metal_inches,
                lead_sheet: obs.lead_sheet,
                wood_or_dirt_inches: obs.wood_or_dirt_inches,
            };
            if !barrier.barriers_clear() {
                continue;
            }
            if let Some(residual) = d.class_play.spirit.spirit_residual_auras.get(&obs.target) {
                if obs.additional.is_some() {
                    return Err(EngineError::invalid_input(
                        "A dim residual is not an active creature category; omit additional spirit evidence",
                    ));
                }
                let mut loc = origin.clone();
                loc.x = residual.x;
                loc.y = residual.y;
                loc.space = 1;
                if residual.expires > d.class_play.scene.encounter.seconds
                    && residual.plane == crate::monk_actions::actor_plane(&d.class_play, "self")
                    && crate::targeting::distance(origin, &loc) <= 60
                {
                    result.push((obs, 0, 0));
                }
                continue;
            }
            let actor = d
                .class_play
                .scene
                .actors
                .get(&obs.target)
                .ok_or_else(|| EngineError::missing_evidence("Register the observed actor"))?;
            if actor.dead
                || actor.body == pcgen_core::class_play::TargetBody::Object
                || crate::targeting::distance(origin, actor) > 60
                || crate::monk_actions::actor_plane(&d.class_play, "self")
                    != crate::monk_actions::actor_plane(&d.class_play, &obs.target)
            {
                continue;
            }
            if !self
                .spirit_shaman_target_eligibility(
                    d,
                    &obs.target,
                    obs.additional.as_ref().map(|(k, s)| (*k, s.as_str())),
                )
                .map_err(EngineError::from_legacy)?
            {
                continue;
            }
            let hd = d
                .class_play
                .scene
                .encounter
                .combat
                .get(&obs.target)
                .filter(|facts| facts.hit_dice > 0)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Record the spirit's current actual Hit Dice before aura strength",
                    )
                })?
                .hit_dice;
            result.push((obs, power(hd), hd));
        }
        Ok(result)
    }

    pub fn start_detect_spirits(
        &self,
        d: &CharacterDraft,
        area: &str,
        observations: &[SpiritObservation],
        suppressed: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
    ) -> Result<PlayResult, String> {
        self.start_detect_spirits_with_context(
            d,
            DetectSpiritsStartRequest {
                area,
                observations,
                suppressed,
                defensive_die,
                threats_resolved,
                injuries: &[],
                environment: &[],
            },
        )
    }

    pub fn start_detect_spirits_with_context_checked(
        &self,
        d: &CharacterDraft,
        req: DetectSpiritsStartRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let DetectSpiritsStartRequest {
            area,
            observations,
            suppressed,
            defensive_die,
            threats_resolved,
            injuries,
            environment,
        } = req;
        DetectionScanEngine::require_activation_guards(d, true, false)?;
        capable(d, suppressed)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::rule_failure)?;
        let area_invalid = area.trim().is_empty() || area.len() > 1000;
        if area_invalid || d.class_play.spirit.spirit_detection.is_some() {
            let msg =
                "Use a bounded cone-area identity and end an existing Detect Spirits session first";
            return Err(if area_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::missing_evidence(
                "Resolve spell-like activation threats or supply defensive Concentration",
            ));
        }
        let observed = self.observed_spirits(d, observations)?;
        let raw_cl =
            crate::spirit_shaman::spirit_sla_caster_level(d).map_err(EngineError::from_legacy)?;
        let caster_level = u32::try_from(raw_cl)
            .map_err(|_| EngineError::rule_failure("Invalid detection caster level"))?;
        let success_fact = format!(
            "Detect Spirits first round: spirits present {}. At-will SLA; standard action, no slot/components/SR/save, caster level {caster_level}, concentration up to {caster_level} minutes.",
            !observed.is_empty()
        );
        DetectionScanEngine::activate_immediate_round1(
            self,
            d,
            &DETECT_SPIRITS,
            ImmediateRound1Input {
                area,
                caster_level,
                checks: ActivationChecks {
                    defensive_die,
                    injuries,
                    environment,
                    clear_other_unguided: None,
                },
                success_fact: &success_fact,
                failure_fact: "Detect Spirits activation failed Concentration; standard action spent, no session or aura information granted.",
            },
        )
    }

    pub fn start_detect_spirits_with_context(
        &self,
        d: &CharacterDraft,
        req: DetectSpiritsStartRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.start_detect_spirits_with_context_checked(d, req)
            .map_err(Into::into)
    }

    pub fn study_detect_spirits(
        &self,
        d: &CharacterDraft,
        area: &str,
        observations: &[SpiritObservation],
        suppressed: bool,
        grapple_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.study_detect_spirits_with_context(d, area, observations, suppressed, grapple_die, &[])
    }

    pub fn study_detect_spirits_with_context_checked(
        &self,
        d: &CharacterDraft,
        area: &str,
        observations: &[SpiritObservation],
        suppressed: bool,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> EngineResult<PlayResult> {
        capable(d, suppressed)?;
        let context =
            DetectionScanEngine::validate_study_session(d, &DETECT_SPIRITS, area, |_| Ok(()))?;
        let observed = self.observed_spirits(d, observations)?;
        DetectionScanEngine::execute_study_round(
            self,
            d,
            &DETECT_SPIRITS,
            StudyExecutionInput {
                area,
                grapple_die,
                environment,
                context,
            },
            |_state, rounds, round_facts| {
                let round1 = format!(
                    "Detect Spirits round {rounds}: spirits present {}.",
                    !observed.is_empty()
                );
                if rounds >= 2 {
                    round_facts.push(format!(
                        "Spirit aura count {}; strongest {}.",
                        observed.len(),
                        strongest_aura_name(observed.iter().map(|(_, t, _)| *t), &DETECT_SPIRITS)
                    ));
                    if is_good_alignment(&d.alignment)
                        && has_overwhelming_stun_trigger(
                            d.total_level(),
                            observed.iter().map(|(_, t, hd)| (*t, *hd)),
                        )
                    {
                        return Ok((
                            round1,
                            StudyOutcome::OverwhelmingStun {
                                source: "Detect Spirits overwhelming aura",
                                fact: "Overwhelming spirit aura at least twice this good observer's character level: stunned one round and detection ends.",
                            },
                        ));
                    }
                }
                if rounds >= 3 {
                    for &(obs, tier, _) in &observed {
                        round_facts.push(format!(
                            "Spirit {}: {}; {}; source {}.",
                            obs.target,
                            name(tier),
                            if obs.in_line_of_sight {
                                "location discerned"
                            } else {
                                "direction only, exact location not discerned"
                            },
                            obs.source
                        ));
                    }
                }
                Ok((round1, StudyOutcome::Continue))
            },
        )
    }

    pub fn study_detect_spirits_with_context(
        &self,
        d: &CharacterDraft,
        area: &str,
        observations: &[SpiritObservation],
        suppressed: bool,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        self.study_detect_spirits_with_context_checked(
            d,
            area,
            observations,
            suppressed,
            grapple_die,
            environment,
        )
        .map_err(Into::into)
    }

    pub fn resolve_detect_spirits_injury_checked(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> EngineResult<PlayResult> {
        DetectionScanEngine::resolve_injury_checked(self, d, index, die, &DETECT_SPIRITS)
    }

    pub fn resolve_detect_spirits_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> Result<PlayResult, String> {
        self.resolve_detect_spirits_injury_checked(d, index, die)
            .map_err(Into::into)
    }

    pub fn end_detect_spirits_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        DetectionScanEngine::end_session_checked(d, &DETECT_SPIRITS)
    }

    pub fn end_detect_spirits(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.end_detect_spirits_checked(d).map_err(Into::into)
    }

    /// Build a declarative `MechanismIR` spec for Spirit Shaman *Detect Spirits* (at-will, Standard cone).
    pub fn detect_spirits_mechanism_spec(&self, d: &CharacterDraft) -> EngineResult<MechanismSpec> {
        if d.level_in_class("Spirit Shaman") < 3 {
            return Err(EngineError::rule_failure(
                "Detect Spirits requires Spirit Shaman 3",
            ));
        }
        let raw_cl =
            crate::spirit_shaman::spirit_sla_caster_level(d).map_err(EngineError::from_legacy)?;
        let caster_level = u32::try_from(raw_cl)
            .map_err(|_| EngineError::rule_failure("Invalid detection caster level"))?;
        Ok(DetectionScanEngine::build_mechanism_spec(
            DetectionSlot::Spirits,
            caster_level,
            DetectionActionMode::StandardCone,
            None,
        ))
    }

    /// Start *Detect Spirits* (Round 1) and mirror its sustained clock onto `EncounterLedger`.
    pub fn start_detect_spirits_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: DetectSpiritsStartRequest<'_>,
    ) -> EngineResult<DetectionLedgerResult> {
        let play = self.start_detect_spirits_with_context_checked(d, req)?;
        let caster_level = play
            .state
            .spirit
            .spirit_detection
            .as_ref()
            .map(|s| s.caster_level)
            .unwrap_or(1);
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
            DetectionSlot::Spirits,
            caster_level,
            DetectionActionMode::StandardCone,
            None,
        );
        let (next_ledger, evicted_clocks) = DetectionScanEngine::start_ledger_session(
            ledger,
            spec,
            None,
            play.state.scene.encounter.seconds,
            None,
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

    /// Advance *Detect Spirits* study (Rounds 2–3) and mirror progression or overwhelming stun
    /// onto `EncounterLedger`.
    pub fn study_detect_spirits_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        area: &str,
        observations: &[SpiritObservation],
        suppressed: bool,
    ) -> EngineResult<DetectionLedgerResult> {
        let caster_level = d
            .class_play
            .spirit
            .spirit_detection
            .as_ref()
            .map(|s| s.caster_level)
            .unwrap_or(1);
        let play = self.study_detect_spirits_with_context_checked(
            d,
            area,
            observations,
            suppressed,
            None,
            &[],
        )?;
        let (next_ledger, studied_rounds, clock_active, guided) =
            DetectionScanEngine::sync_study_outcome_to_ledger(
                ledger,
                DetectionSlot::Spirits,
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

    /// Hand off *Detect Spirits* concentration to Spirit Shaman *Guide Magic*, moving its clock
    /// in `EncounterLedger` to `guide_magic_concentration` so self concentration is freed.
    pub fn guide_detect_spirits_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        source: &str,
        suppressed: bool,
    ) -> EngineResult<DetectionLedgerResult> {
        let play = self.guide_detect_spirits_checked(d, source, suppressed)?;
        let (caster_level, rounds) = play
            .state
            .spirit
            .spirit_detection
            .as_ref()
            .map(|s| (s.caster_level, s.rounds))
            .unwrap_or((1, 1));
        let (next_ledger, evicted_clocks) = DetectionScanEngine::reassign_guided_clock_in_ledger(
            ledger,
            DetectionSlot::Spirits,
            caster_level,
            true,
            play.state.scene.encounter.seconds,
        )?;
        Ok(DetectionLedgerResult {
            play,
            ledger: next_ledger,
            action_cost: ActionEconomyCost::Free,
            studied_rounds: rounds,
            clock_active: true,
            guided: true,
            evicted_clocks,
        })
    }

    /// End *Detect Spirits* in both `ClassPlay` and `EncounterLedger`, ceasing its sustained clock.
    pub fn end_detect_spirits_with_ledger_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<DetectionLedgerResult> {
        let play = self.end_detect_spirits_checked(d)?;
        let next_ledger = DetectionScanEngine::end_ledger_session(
            ledger,
            DetectionSlot::Spirits,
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

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        class_play::{CombatFacts, SceneActor, TargetBody, TargetPath},
        encounter_ledger::ClockInstanceKey,
        mechanisms::{ActorId, ConcurrencyGroupId},
        AdvancementFrame,
    };
    use std::collections::BTreeMap;

    fn spirit_shaman_with_fey() -> CharacterDraft {
        let mut shaman = CharacterDraft {
            id: "shaman".into(),
            name: "Shaman".into(),
            race_id: "Human".into(),
            alignment: "NG".into(),
            stats: BTreeMap::from([
                ("STR".into(), 10),
                ("DEX".into(), 12),
                ("CON".into(), 14),
                ("INT".into(), 12),
                ("WIS".into(), 16),
                ("CHA".into(), 14),
            ]),
            ..CharacterDraft::default()
        };
        for lvl in 1..=10 {
            shaman
                .advancement
                .push(AdvancementFrame::single(lvl, "Spirit Shaman", lvl, 8, 0));
        }
        for (id, creature_type, allied, x, hd) in [
            ("self", "Humanoid", true, 0, 10),
            ("fey_spirit", "Fey", false, 20, 6),
        ] {
            shaman.class_play.scene.actors.insert(
                id.into(),
                SceneActor {
                    body: TargetBody::Living,
                    creature_type: creature_type.into(),
                    dead: false,
                    allied,
                    willing: allied,
                    unconscious: false,
                    x,
                    y: 0,
                    space: 5,
                    touch_reach_feet: 5,
                    path: TargetPath::Clear,
                },
            );
            shaman.class_play.scene.encounter.combat.insert(
                id.into(),
                CombatFacts {
                    fear_immune: false,
                    touch_ac: 12,
                    hit_dice: hd,
                    intelligence: 12,
                    sense_motive: 2,
                    base_attack_bonus: 3,
                },
            );
        }
        shaman
    }

    #[test]
    fn spirit_detection_bridges_three_round_cone_and_guide_magic_concurrency_to_ledger() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());
        let mut shaman = spirit_shaman_with_fey();

        let obs = SpiritObservation {
            target: "fey_spirit".into(),
            source: "Glade".into(),
            within_cone: true,
            in_line_of_sight: true,
            stone_inches: 0,
            metal_inches: 0,
            wood_or_dirt_inches: 0,
            lead_sheet: false,
            additional: None,
        };
        let spec = match engine.detect_spirits_mechanism_spec(&shaman) {
            Ok(s) => s,
            Err(err) => panic!("detect spirits spec failed: {err}"),
        };
        assert_eq!(spec.action_cost, ActionEconomyCost::Standard);

        let r1 = match engine.start_detect_spirits_with_ledger_checked(
            &shaman,
            &EncounterLedger::new(),
            DetectSpiritsStartRequest {
                area: "glade",
                observations: std::slice::from_ref(&obs),
                suppressed: false,
                defensive_die: None,
                threats_resolved: true,
                injuries: &[],
                environment: &[],
            },
        ) {
            Ok(res) => res,
            Err(err) => panic!("round 1 detect spirits failed: {err}"),
        };
        assert_eq!(r1.studied_rounds, 1);
        assert!(r1.clock_active);
        assert_eq!(
            r1.ledger.group_occupancy(
                &ActorId::new("self"),
                &ConcurrencyGroupId::new(DETECTION_CONCURRENCY_GROUP),
            ),
            1
        );

        // Hand off to Guide Magic: moves clock from concentration_detection -> guide_magic_concentration!
        shaman.class_play = r1.play.state;
        let guided = match engine.guide_detect_spirits_with_ledger_checked(
            &shaman,
            &r1.ledger,
            "Spirit Guide",
            false,
        ) {
            Ok(res) => res,
            Err(err) => panic!("guide detect spirits failed: {err}"),
        };
        assert!(guided.guided);
        assert_eq!(guided.action_cost, ActionEconomyCost::Free);
        assert_eq!(
            guided.ledger.group_occupancy(
                &ActorId::new("self"),
                &ConcurrencyGroupId::new(DETECTION_CONCURRENCY_GROUP),
            ),
            0
        );
        assert_eq!(
            guided.ledger.group_occupancy(
                &ActorId::new("self"),
                &ConcurrencyGroupId::new(GUIDE_MAGIC_CONCURRENCY_GROUP),
            ),
            1
        );

        // Study Rounds 2 and 3 while guided (action_cost == NonAction).
        shaman.class_play = guided.play.state;
        shaman.class_play.scene.encounter.seconds = 6;
        let r2 = match engine.study_detect_spirits_with_ledger_checked(
            &shaman,
            &guided.ledger,
            "glade",
            std::slice::from_ref(&obs),
            false,
        ) {
            Ok(res) => res,
            Err(err) => panic!("round 2 detect spirits failed: {err}"),
        };
        assert_eq!(r2.studied_rounds, 2);
        assert_eq!(r2.action_cost, ActionEconomyCost::NonAction);
        assert!(r2.guided);

        shaman.class_play = r2.play.state;
        shaman.class_play.scene.encounter.seconds = 12;
        let r3 = match engine.study_detect_spirits_with_ledger_checked(
            &shaman,
            &r2.ledger,
            "glade",
            &[obs],
            false,
        ) {
            Ok(res) => res,
            Err(err) => panic!("round 3 detect spirits failed: {err}"),
        };
        assert_eq!(r3.studied_rounds, 3);
        assert!(r3
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new("self", "detect_spirits"))
            .is_some_and(|c| c.active));

        shaman.class_play = r3.play.state;
        let ended = match engine.end_detect_spirits_with_ledger_checked(&shaman, &r3.ledger) {
            Ok(res) => res,
            Err(err) => panic!("end detect spirits failed: {err}"),
        };
        assert!(!ended.clock_active);
        assert!(ended
            .ledger
            .sustained_clocks
            .get(&ClockInstanceKey::new("self", "detect_spirits"))
            .is_some_and(|c| !c.active));
    }
}
