//! CD p.17 Detect Spirits inherits Detect Undead, not Detect Evil or vision.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{ClassPlay, EncounterCondition},
    spirit_shaman::{SpiritDetection, SpiritObservation},
};
pub(crate) fn detection_is_guided(state: &ClassPlay, kind: &str) -> bool {
    match kind {
        "detect_magic" => state
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .is_some_and(|session| session.guide_source.is_some()),
        "detect_evil" => state
            .combat
            .tactics
            .paladin_evil_detection
            .as_ref()
            .is_some_and(|session| session.guide_source.is_some()),
        "detect_spirits" => state
            .spirit
            .spirit_detection
            .as_ref()
            .is_some_and(|session| session.guide_source.is_some()),
        _ => false,
    }
}
pub(crate) fn guide_busy(state: &ClassPlay) -> bool {
    detection_is_guided(state, "detect_magic")
        || detection_is_guided(state, "detect_evil")
        || state
            .spirit
            .spirit_detection
            .as_ref()
            .is_some_and(|session| session.guide_source.is_some())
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
pub(crate) fn require_guide_assignment(d: &CharacterDraft, suppressed: bool) -> Result<(), String> {
    crate::monk_actions::require_action_available(d)?;
    crate::combat::require_attention(d)?;
    crate::spellthief::require_supernatural_use(d, "self")?;
    if d.level_in_class("Spirit Shaman") < 10
        || suppressed
        || guide_magic_suppressed(&d.class_play)
        || guide_busy(&d.class_play)
        || d.class_play.scene.encounter.rage.is_some()
        || d.class_play
            .scene
            .actors
            .get("self")
            .is_none_or(|actor| actor.dead || actor.unconscious)
        || crate::bard::fascinated(d, "self")
        || d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| !turn.own_turn_open)
    {
        return Err("Require capable Spirit Shaman 10, actual own turn, unsuppressed Guide Magic and no other effect assigned to the one guide".into());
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
    if guide_magic_suppressed(state) {
        if detection_is_guided(state, "detect_magic") {
            if let Some(session) = state.combat.tactics.spellthief_detect_magic.take() {
                if session.expires > state.scene.encounter.seconds {
                    if let Some(record) = state
                        .spirit
                        .guide_magic_suppressions
                        .iter_mut()
                        .rev()
                        .find(|record| record.ended.is_none())
                    {
                        record.interrupted_magic.push(session);
                    }
                }
            }
        }
        if detection_is_guided(state, "detect_evil") {
            if let Some(session) = state.combat.tactics.paladin_evil_detection.take() {
                if session.expires > state.scene.encounter.seconds {
                    if let Some(record) = state
                        .spirit
                        .guide_magic_suppressions
                        .iter_mut()
                        .rev()
                        .find(|record| record.ended.is_none())
                    {
                        record.interrupted_evil.push(session);
                    }
                }
            }
        }
    }
    if guide_magic_suppressed(state) {
        let interrupted = crate::augment_familiar::end_guide_concentration(state);
        if let Some(record) = state
            .spirit
            .guide_magic_suppressions
            .iter_mut()
            .rev()
            .find(|record| record.ended.is_none())
        {
            record.interrupted_augments.extend(interrupted);
        }
    }
    if guide_magic_suppressed(state)
        && state
            .spirit
            .spirit_detection
            .as_ref()
            .is_some_and(|session| session.guide_source.is_some())
    {
        if let Some(session) = state.spirit.spirit_detection.take() {
            if session.expires > state.scene.encounter.seconds {
                if let Some(record) = state
                    .spirit
                    .guide_magic_suppressions
                    .iter_mut()
                    .rev()
                    .find(|record| record.ended.is_none())
                {
                    record.interrupted_detections.push(session);
                }
            }
        }
    }
}
fn power(hd: u32) -> u32 {
    match hd {
        0..=1 => 1,
        2..=4 => 2,
        5..=10 => 3,
        _ => 4,
    }
}
fn name(tier: u32) -> &'static str {
    match tier {
        0 => "dim residual",
        1 => "faint",
        2 => "moderate",
        3 => "strong",
        4 => "overwhelming",
        _ => "none",
    }
}
fn capable(d: &CharacterDraft, suppressed: bool) -> Result<(), String> {
    crate::monk_actions::require_action_available(d)?;
    crate::combat::require_attention(d)?;
    if d.level_in_class("Spirit Shaman") < 3
        || suppressed
        || d.class_play.scene.encounter.rage.is_some()
        || d.class_play
            .scene
            .actors
            .get("self")
            .is_none_or(|actor| actor.dead || actor.unconscious)
        || crate::bard::fascinated(d, "self")
    {
        return Err("Detect Spirits requires capable Spirit Shaman 3, unsuppressed spell-like power and concentration".into());
    }
    Ok(())
}
fn spend_maintenance(state: &mut ClassPlay) -> Result<(), String> {
    let session = state.spirit.spirit_detection.take();
    let result = crate::reactive_actions::spend_standard_action(state);
    state.spirit.spirit_detection = session;
    result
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
    pub fn resume_class_detection_with_environment(
        &self,
        d: &CharacterDraft,
        kind: &str,
        source: &str,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        crate::combat::require_confusion_nonattack_action(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if guide_magic_suppressed(&d.class_play)
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.scene.encounter.rage.is_some()
            || d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.dead || actor.unconscious)
            || crate::bard::fascinated(d, "self")
        {
            return Err("Require an actual uninterrupted guide concentration, capable shaman and current handover source; no retroactive rescue after suppression".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let (guided, expires, level) = match kind {
            "detect_magic" => {
                let session = d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_detect_magic
                    .as_ref()
                    .ok_or("No Detect Magic")?;
                (session.guide_source.is_some(), session.expires, 0)
            }
            "detect_evil" => {
                let session = d
                    .class_play
                    .combat
                    .tactics
                    .paladin_evil_detection
                    .as_ref()
                    .ok_or("No Detect Evil")?;
                if !crate::paladin::active(d) {
                    return Err("Detect Evil's native Paladin source is unavailable".into());
                }
                (session.guide_source.is_some(), session.expires, 1)
            }
            _ => return Err("Choose actual Detect Magic or Detect Evil for this handover".into()),
        };
        if !guided || expires <= now {
            return Err("Return only an unexpired guide-maintained detection; this cannot recreate a spell or extend its duration".into());
        }
        let grappled = crate::concentration::grappled(&d.class_play);
        if grappled != grapple_die.is_some() {
            return Err(
                "Supply an actual grapple/pin maintenance d20 only when currently required".into(),
            );
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let total = grapple_die
            .map(|die| {
                self.actual_concentration_total(
                    d,
                    &mut state,
                    crate::concentration::ConcentrationRoll {
                        die,
                        event: &format!("class-detection-resume:{}", d.class_play.revision),
                        source,
                        combat_casting: false,
                    },
                    &mut facts,
                )
            })
            .transpose()?;
        let environment_passed =
            self.resolve_ongoing_environment_checks(d, &mut state, level, environment, &mut facts)?;
        let dc = 20 + i64::from(level);
        let passed = total.is_none_or(|total| total >= dc) && environment_passed;
        let deadline = now.checked_add(6).ok_or("Handover time overflow")?;
        crate::reactive_actions::spend_standard_action(&mut state)?;
        match kind {
            "detect_magic" => {
                if passed {
                    let session = state
                        .combat
                        .tactics
                        .spellthief_detect_magic
                        .as_mut()
                        .ok_or("Detection disappeared")?;
                    session.guide_source = None;
                    session.concentration_until = deadline;
                    session.next_study = session.next_study.max(deadline);
                } else {
                    state.combat.tactics.spellthief_detect_magic = None;
                }
            }
            _ => {
                if passed {
                    let session = state
                        .combat
                        .tactics
                        .paladin_evil_detection
                        .as_mut()
                        .ok_or("Detection disappeared")?;
                    session.guide_source = None;
                    session.concentration_until = deadline;
                    session.next_study = session.next_study.max(deadline);
                } else {
                    state.combat.tactics.paladin_evil_detection = None;
                }
            }
        }
        facts.push(format!("{kind} returned to shaman concentration: maintained {passed}; grapple total {total:?} vs DC {dc} when applicable, no Combat Casting maintenance bonus. Standard action spent; no aura report, duration reset, daily-use refund or lost-concentration recovery."));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn guide_class_detection(
        &self,
        d: &CharacterDraft,
        kind: &str,
        source: &str,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        require_guide_assignment(d, suppressed)?;
        if source.trim().is_empty() || source.len() > 1000 {
            return Err("Supply actual Guide Magic assignment evidence".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let (expires, until, pending) = match kind {
            "detect_magic" => {
                let session = d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_detect_magic
                    .as_ref()
                    .ok_or("Activate actual class Detect Magic first")?;
                (
                    session.expires,
                    session.concentration_until,
                    session
                        .injuries
                        .iter()
                        .any(|injury| injury.passed != Some(true)),
                )
            }
            "detect_evil" => {
                let session = d
                    .class_play
                    .combat
                    .tactics
                    .paladin_evil_detection
                    .as_ref()
                    .ok_or("Activate actual Detect Evil first")?;
                (
                    session.expires,
                    session.concentration_until,
                    session
                        .injuries
                        .iter()
                        .any(|injury| injury.passed != Some(true)),
                )
            }
            _ => {
                return Err(
                    "Choose the supported actual class Detect Magic or Detect Evil session".into(),
                )
            }
        };
        if expires <= now || until < now || pending {
            return Err("Assign only an ongoing uninterrupted detection after resolving all pending injuries; no retroactive rescue or duration reset".into());
        }
        let mut state = d.class_play.clone();
        match kind {
            "detect_magic" => {
                state
                    .combat
                    .tactics
                    .spellthief_detect_magic
                    .as_mut()
                    .ok_or("Detection disappeared")?
                    .guide_source = Some(source.trim().into())
            }
            _ => {
                state
                    .combat
                    .tactics
                    .paladin_evil_detection
                    .as_mut()
                    .ok_or("Detection disappeared")?
                    .guide_source = Some(source.trim().into())
            }
        }
        crate::feature_resolution::finish(state,true,vec![format!("Guide Magic assigned to {kind} as a free action. Original activation/daily cost, maximum duration, staged information and source restrictions remain. One guide cannot maintain another supported effect simultaneously; shaman actions/injuries do not interrupt guide concentration.")])
    }
    pub fn record_guide_magic_suppression(
        &self,
        d: &CharacterDraft,
        event: &str,
        suppressed: bool,
        source: &str,
        actual_event: bool,
    ) -> Result<PlayResult, String> {
        if !actual_event
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Confirm the actual supernatural suppression source/event identity and bounded evidence; the guide is not a separately targetable creature".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let mut state = d.class_play.clone();
        if suppressed {
            if d.level_in_class("Spirit Shaman") < 10
                || state
                    .spirit
                    .guide_magic_suppressions
                    .iter()
                    .any(|record| record.event == event.trim())
            {
                return Err("Require Spirit Shaman 10 and a new actual suppression-instance identity; an old ended source cannot be reopened".into());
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
                .find(|record| record.event == event.trim() && record.ended.is_none())
                .ok_or("Choose this exact still-active Guide Magic suppression instance")?;
            if record.started > now {
                return Err("Suppression cannot end before its actual onset".into());
            }
            record.ended = Some((now, source.trim().into()));
        }
        let remaining = state
            .spirit
            .guide_magic_suppressions
            .iter()
            .filter(|record| record.ended.is_none())
            .count();
        crate::feature_resolution::finish(state,true,vec![format!("Guide Magic suppression event {event}: active {suppressed}; remaining independent suppression sources {remaining}. New guide assignments are unavailable while any source remains. Loss of guide concentration ends its maintained Detect Spirits and archives that session; ending suppression does not recreate it or spend/refresh any action. Self-maintained detection is not assigned to the guide automatically. Ordinary Dispel Magic cannot suppress the supernatural Guide Magic ability, and Hamper Magic's new-use restriction is not an ongoing-source suppression event.")])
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
    pub fn dispel_detect_spirits_with_kind(
        &self,
        d: &CharacterDraft,
        req: ExternalSpiritDispel<'_>,
    ) -> Result<PlayResult, String> {
        let ExternalSpiritDispel {
            event,
            attacker,
            caster_level,
            die,
            greater,
            source,
            ..
        } = req;
        let total = self.external_spirit_dispel_check(d, req)?;
        let now = d.class_play.scene.encounter.seconds;
        let session = d
            .class_play
            .spirit
            .spirit_detection
            .as_ref()
            .ok_or("No ongoing Detect Spirits to dispel")?;
        if session.expires <= now
            || session.guide_source.is_none() && session.concentration_until < now
        {
            return Err("The detection has already expired or lost concentration".into());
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
            state.spirit.spirit_detection = None;
        }
        crate::feature_resolution::finish(state,dispelled,vec![format!("Targeted dispel vs Detect Spirits: d20 {die}, source CL {caster_level}, Greater {greater}, capped total {total}, DC {dc}; dispelled {dispelled}. Natural 1/20 have no automatic result. Success ends this SLA and releases its guide assignment; failure leaves duration, stage and ownership unchanged. Guide Magic itself is supernatural and is not dispelled. External casting resources are not replayed; area/creature-target dispel ordering and exceptional modifiers need their own paths.")])
    }
    pub fn guide_detect_spirits(
        &self,
        d: &CharacterDraft,
        source: &str,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        if guide_magic_suppressed(&d.class_play) {
            return Err("Guide Magic is suppressed by a recorded actual source; no guide assignment or retroactive handover is available".into());
        }
        require_guide_assignment(d, suppressed)?;
        if d.level_in_class("Spirit Shaman") < 10 || source.trim().is_empty() || source.len() > 1000
        {
            return Err(
                "Require Spirit Shaman 10 and actual unsuppressed Guide Magic source evidence"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let session = state
            .spirit
            .spirit_detection
            .as_mut()
            .ok_or("Begin an actual Detect Spirits session before assigning the guide")?;
        if session.guide_source.is_some()
            || session.expires <= now
            || session.concentration_until < now
            || session
                .injuries
                .iter()
                .any(|injury| injury.passed != Some(true))
        {
            return Err("Assign the guide once to an ongoing uninterrupted detection after resolving all existing injuries; no retroactive rescue".into());
        }
        session.guide_source = Some(source.trim().into());
        crate::feature_resolution::finish(state,true,vec!["Guide Magic assigned to Detect Spirits as a free action. The guide maintains this one SLA without the shaman's standard action or injury/grapple/environment checks. Maximum duration and staged observations remain; no separate guide actor is created. Other concentration spells and direct assignment switching require further integration.".into()])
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
    pub fn resume_detect_spirits_with_environment(
        &self,
        d: &CharacterDraft,
        source: &str,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        crate::native_charge::require_ordinary_action(d)?;
        crate::combat::require_confusion_nonattack_action(d)?;
        if guide_magic_suppressed(&d.class_play) {
            return Err("The guide already lost concentration to suppression; an after-the-event handover cannot rescue the ended SLA. Resolve source order or activate a fresh detection".into());
        }
        capable(d, false)?;
        if source.trim().is_empty() || source.len() > 1000 {
            return Err("Supply actual concentration handover evidence".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let session = d
            .class_play
            .spirit
            .spirit_detection
            .as_ref()
            .ok_or("No actual Detect Spirits session to resume")?;
        if session.guide_source.is_none() || session.expires <= now {
            return Err("Resume an unexpired guide-maintained session; ended magic cannot be recreated by handover".into());
        }
        let grappled = crate::concentration::grappled(&d.class_play);
        if grappled != grapple_die.is_some() {
            return Err("Supply a maintenance Concentration d20 only when the shaman is actually grappled/pinned".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let total = grapple_die
            .map(|die| {
                self.actual_concentration_total(
                    d,
                    &mut state,
                    crate::concentration::ConcentrationRoll {
                        die,
                        event: &format!("detect-spirits-resume:{}", d.class_play.revision),
                        source,
                        combat_casting: false,
                    },
                    &mut facts,
                )
            })
            .transpose()?;
        let environment_passed =
            self.resolve_ongoing_environment_checks(d, &mut state, 1, environment, &mut facts)?;
        let passed = total.is_none_or(|total| total >= 21) && environment_passed;
        let deadline = now
            .checked_add(6)
            .ok_or("Concentration handover deadline overflow")?;
        spend_maintenance(&mut state)?;
        if passed {
            let session = state
                .spirit
                .spirit_detection
                .as_mut()
                .ok_or("Detection disappeared during handover")?;
            session.guide_source = None;
            session.concentration_until = deadline;
            session.next_study = session.next_study.max(deadline);
        } else {
            state.spirit.spirit_detection = None;
        }
        facts.push(format!("Detect Spirits concentration returned to shaman: maintained {passed}; grapple Concentration {total:?} vs DC 21 if applicable. Standard action spent, no Combat Casting maintenance bonus, new aura report, duration extension or progress reset. Original source evidence: {}",source.trim()));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn record_spirit_residual_aura(
        &self,
        d: &CharacterDraft,
        req: SpiritResidualAuraRecord<'_>,
    ) -> Result<PlayResult, String> {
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
        if !destroyed_spirit_confirmed
            || id.trim().is_empty()
            || id.len() > 200
            || d.class_play.scene.actors.contains_key(id.trim())
            || d.class_play
                .spirit
                .spirit_residual_auras
                .contains_key(id.trim())
            || !(1..=4).contains(&original_power)
            || !(1..=6).contains(&die)
            || ended_at > d.class_play.scene.encounter.seconds
            || x.unsigned_abs() > 10000
            || y.unsigned_abs() > 10000
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record a unique destroyed spirit's residual identity separate from actor IDs, original strength 1–4, actual past/current destruction time, fixed location/plane, one d6 and source evidence; moving an intact spirit does not create a residual aura".into());
        }
        let unit = match original_power {
            1 => 6,
            2 => 60,
            3 => 600,
            _ => 86400,
        };
        let expires = ended_at
            .checked_add(u64::from(die) * unit)
            .ok_or("Spirit residual expiry overflow")?;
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
        crate::feature_resolution::finish(state,true,vec![format!("Destroyed spirit residual {id}: original {}, one frozen d6 {die}, dim aura at ({x},{y}) on {plane:?} until second {expires}. It is not a creature and cannot regain original aura power or trigger overwhelming-aura stun.",name(original_power))])
    }
    fn observed_spirits<'a>(
        &self,
        d: &CharacterDraft,
        observations: &'a [SpiritObservation],
    ) -> Result<Vec<(&'a SpiritObservation, u32, u32)>, String> {
        if observations.len() > 1000 {
            return Err("Supply at most 1000 sourced spirit observations".into());
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register observer")?;
        let mut seen = std::collections::BTreeSet::new();
        let mut result = Vec::new();
        for observation in observations {
            if !seen.insert(&observation.target)
                || observation.source.trim().is_empty()
                || observation.source.len() > 1000
            {
                return Err(
                    "Use distinct actor observations with bounded actual cone/barrier evidence"
                        .into(),
                );
            }
            if !observation.within_cone
                || observation.stone_inches >= 12
                || observation.metal_inches >= 1
                || observation.wood_or_dirt_inches >= 36
                || observation.lead_sheet
            {
                continue;
            }
            if let Some(residual) = d
                .class_play
                .spirit
                .spirit_residual_auras
                .get(&observation.target)
            {
                if observation.additional.is_some() {
                    return Err("A dim residual is not an active creature category; omit additional spirit evidence".into());
                }
                let mut location = origin.clone();
                location.x = residual.x;
                location.y = residual.y;
                location.space = 1;
                if residual.expires > d.class_play.scene.encounter.seconds
                    && residual.plane == crate::monk_actions::actor_plane(&d.class_play, "self")
                    && crate::targeting::distance(origin, &location) <= 60
                {
                    result.push((observation, 0, 0));
                }
                continue;
            }
            let actor = d
                .class_play
                .scene
                .actors
                .get(&observation.target)
                .ok_or("Register the observed actor")?;
            if actor.dead
                || actor.body == pcgen_core::class_play::TargetBody::Object
                || !observation.within_cone
                || crate::targeting::distance(origin, actor) > 60
                || observation.stone_inches >= 12
                || observation.metal_inches >= 1
                || observation.wood_or_dirt_inches >= 36
                || observation.lead_sheet
                || crate::monk_actions::actor_plane(&d.class_play, "self")
                    != crate::monk_actions::actor_plane(&d.class_play, &observation.target)
            {
                continue;
            }
            if !self.spirit_shaman_target_eligibility(
                d,
                &observation.target,
                observation
                    .additional
                    .as_ref()
                    .map(|(kind, source)| (*kind, source.as_str())),
            )? {
                continue;
            }
            let hd = d
                .class_play
                .scene
                .encounter
                .combat
                .get(&observation.target)
                .filter(|facts| facts.hit_dice > 0)
                .ok_or("Record the spirit's current actual Hit Dice before aura strength")?
                .hit_dice;
            result.push((observation, power(hd), hd));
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
    pub fn start_detect_spirits_with_context(
        &self,
        d: &CharacterDraft,
        req: DetectSpiritsStartRequest<'_>,
    ) -> Result<PlayResult, String> {
        let DetectSpiritsStartRequest {
            area,
            observations,
            suppressed,
            defensive_die,
            threats_resolved,
            injuries,
            environment,
        } = req;
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::combat::require_confusion_nonattack_action(d)?;
        capable(d, suppressed)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        if area.trim().is_empty()
            || area.len() > 1000
            || d.class_play.spirit.spirit_detection.is_some()
        {
            return Err(
                "Use a bounded cone-area identity and end an existing Detect Spirits session first"
                    .into(),
            );
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(
                "Resolve spell-like activation threats or supply defensive Concentration".into(),
            );
        }
        let observed = self.observed_spirits(d, observations)?;
        let caster_level = u32::try_from(crate::spirit_shaman::spirit_sla_caster_level(d)?)
            .map_err(|_| "Invalid detection caster level")?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let mut passed = if let Some(die) = defensive_die {
            self.actual_concentration_total(
                d,
                &mut state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("detect-spirits-defensive:{}", d.class_play.revision),
                    source: "Actual defensive Detect Spirits activation",
                    combat_casting: true,
                },
                &mut facts,
            )? >= 16
        } else {
            true
        };
        passed &= self.resolve_sla_activation_injuries(d, &mut state, 1, injuries, &mut facts)?;
        passed &= self.resolve_sla_environment_checks(d, &mut state, 1, environment, &mut facts)?;
        crate::reactive_actions::spend_standard_action(&mut state)?;
        passed &= self.resolve_grappled_casting_check(d, &mut state, 1, &mut facts)?;
        if passed {
            let now = state.scene.encounter.seconds;
            let next = now.checked_add(6).ok_or("Detection deadline overflow")?;
            state.spirit.spirit_detection = Some(SpiritDetection {
                guide_source: None,
                area: area.trim().into(),
                caster_level,
                expires: now
                    .checked_add(u64::from(caster_level) * 60)
                    .ok_or("Detection expiry overflow")?,
                next_study: next,
                concentration_until: next,
                rounds: 1,
                injuries: Vec::new(),
            });
            facts.push(format!("Detect Spirits first round: spirits present {}. At-will SLA; standard action, no slot/components/SR/save, caster level {caster_level}, concentration up to {caster_level} minutes.",!observed.is_empty()));
        } else {
            facts.push("Detect Spirits activation failed Concentration; standard action spent, no session or aura information granted.".into());
        }
        crate::feature_resolution::finish(state, passed, facts)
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
    pub fn study_detect_spirits_with_context(
        &self,
        d: &CharacterDraft,
        area: &str,
        observations: &[SpiritObservation],
        suppressed: bool,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        capable(d, suppressed)?;
        let session = d
            .class_play
            .spirit
            .spirit_detection
            .as_ref()
            .ok_or("Activate Detect Spirits first")?;
        let now = d.class_play.scene.encounter.seconds;
        if session.guide_source.is_none() {
            crate::native_charge::require_ordinary_action(d)?;
            crate::combat::require_confusion_nonattack_action(d)?;
        }
        if area.trim().is_empty()
            || area.len() > 1000
            || now >= session.expires
            || session.guide_source.is_none() && now > session.concentration_until
            || now < session.next_study
            || session
                .injuries
                .iter()
                .any(|injury| injury.passed != Some(true))
        {
            return Err(
                "Maintain an uninterrupted current detection round after resolving injury checks"
                    .into(),
            );
        }
        let observed = self.observed_spirits(d, observations)?;
        let grappled =
            session.guide_source.is_none() && crate::concentration::grappled(&d.class_play);
        if grappled != grapple_die.is_some() {
            return Err("Grappled/pinned maintenance requires its own Concentration d20; do not provide one outside an actual grapple".into());
        }
        let mut state = d.class_play.clone();
        let mut check_facts = Vec::new();
        if session.guide_source.is_some() && !environment.is_empty() {
            return Err("Guide-owned concentration does not use self environmental checks".into());
        }
        if session.guide_source.is_none()
            && !self.resolve_ongoing_environment_checks(
                d,
                &mut state,
                1,
                environment,
                &mut check_facts,
            )?
        {
            spend_maintenance(&mut state)?;
            state.spirit.spirit_detection = None;
            check_facts.push("Environmental distraction ended Detect Spirits; maintenance action spent without new aura information.".into());
            return crate::feature_resolution::finish(state, false, check_facts);
        }
        let grapple = grapple_die
            .map(|die| {
                self.actual_concentration_total(
                    d,
                    &mut state,
                    crate::concentration::ConcentrationRoll {
                        die,
                        event: &format!("detect-spirits-maintenance:{}", d.class_play.revision),
                        source: "Actual grappled Detect Spirits maintenance",
                        combat_casting: false,
                    },
                    &mut check_facts,
                )
            })
            .transpose()?;
        if session.guide_source.is_none() {
            spend_maintenance(&mut state)?;
        }
        if grapple.is_some_and(|total| total < 21) {
            state.spirit.spirit_detection = None;
            check_facts.push(format!("Grappled Detect Spirits maintenance: Concentration {} vs DC 21, failed. Standard action spent; detection ended with no new aura report.",grapple.unwrap_or(0)));
            return crate::feature_resolution::finish(state, false, check_facts);
        }
        let rounds = if area.trim() == session.area {
            session.rounds.saturating_add(1).min(3)
        } else {
            1
        };
        let mut facts = vec![format!(
            "Detect Spirits round {rounds}: spirits present {}.",
            !observed.is_empty()
        )];
        facts.extend(check_facts);
        if let Some(total) = grapple {
            facts.push(format!("Grappled maintenance Concentration {total} vs DC 21; no Combat Casting maintenance bonus."));
        }
        if rounds >= 2 {
            let strongest = observed.iter().map(|(_, tier, _)| *tier).max().unwrap_or(0);
            facts.push(format!(
                "Spirit aura count {}; strongest {}.",
                observed.len(),
                if observed.is_empty() {
                    "none"
                } else {
                    name(strongest)
                }
            ));
            let good = [
                "lg",
                "ng",
                "cg",
                "lawful good",
                "neutral good",
                "chaotic good",
            ]
            .contains(&d.alignment.trim().to_ascii_lowercase().as_str());
            if good
                && observed.iter().any(|(_, tier, hd)| {
                    *tier == 4 && u64::from(*hd) >= 2 * u64::from(d.total_level())
                })
            {
                state.spirit.spirit_detection = None;
                state.scene.encounter.conditions.push(EncounterCondition {
                    source: "Detect Spirits overwhelming aura".into(),
                    target: "self".into(),
                    name: "stunned".into(),
                    remaining_seconds: Some(6),
                    aura_radius_feet: None,
                });
                facts.push("Overwhelming spirit aura at least twice this good observer's character level: stunned one round and detection ends.".into());
                return crate::feature_resolution::finish(state, false, facts);
            }
        }
        if rounds >= 3 {
            for (observation, tier, _) in observed {
                facts.push(format!(
                    "Spirit {}: {}; {}; source {}.",
                    observation.target,
                    name(tier),
                    if observation.in_line_of_sight {
                        "location discerned"
                    } else {
                        "direction only, exact location not discerned"
                    },
                    observation.source
                ));
            }
        }
        let session = state
            .spirit
            .spirit_detection
            .as_mut()
            .ok_or("Detection disappeared")?;
        session.area = area.trim().into();
        session.rounds = rounds;
        session.next_study = now.checked_add(6).ok_or("Detection deadline overflow")?;
        session.concentration_until = session.next_study;
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn resolve_detect_spirits_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> Result<PlayResult, String> {
        let session = d
            .class_play
            .spirit
            .spirit_detection
            .as_ref()
            .ok_or("No ongoing Detect Spirits")?;
        if session.expires <= d.class_play.scene.encounter.seconds
            || session.concentration_until < d.class_play.scene.encounter.seconds
        {
            return Err("Detection concentration expired before injury resolution".into());
        }
        let injury = session
            .injuries
            .get(index)
            .filter(|injury| injury.passed.is_none())
            .ok_or("Choose an unresolved actual detection injury")?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("detect-spirits-injury:{}:{index}", d.class_play.revision),
                source: "Actual ongoing Detect Spirits injury",
                combat_casting: false,
            },
            &mut facts,
        )?;
        let basis = if injury.continuous {
            injury.damage / 2
        } else {
            injury.damage
        };
        let dc = basis
            .checked_add(11)
            .ok_or("Detection injury DC overflow")?;
        let passed = total >= dc;
        if passed {
            let injury = state
                .spirit
                .spirit_detection
                .as_mut()
                .and_then(|session| session.injuries.get_mut(index))
                .ok_or("Injury disappeared")?;
            injury.die = Some(die);
            injury.passed = Some(true);
        } else {
            state.spirit.spirit_detection = None;
        }
        facts.push(format!("Detect Spirits injury: Concentration {total} vs DC {dc}, maintained {passed}; spell level one included, existing damage not replayed."));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn end_detect_spirits(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.spirit.spirit_detection = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec![
                "Detect Spirits concentration ended; no slot, action or daily use refunded.".into(),
            ],
        )
    }
}
