//! PHB/SRD Combat Casting applies to defensive spell/SLA activation checks.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
pub(crate) fn grappled(state: &pcgen_core::class_play::ClassPlay) -> bool {
    ["grappling", "grappled", "pinned"]
        .iter()
        .any(|condition| crate::combat::condition(state, "self", condition))
}
pub(crate) fn end_detection_concentration(state: &mut pcgen_core::class_play::ClassPlay) -> bool {
    let magic = if crate::spirit_detection::detection_is_guided(state, "detect_magic") {
        false
    } else {
        state
            .combat
            .tactics
            .spellthief_detect_magic
            .take()
            .is_some()
    };
    let evil = if crate::spirit_detection::detection_is_guided(state, "detect_evil") {
        false
    } else {
        state.combat.tactics.paladin_evil_detection.take().is_some()
    };
    let spirits = if state
        .spirit
        .spirit_detection
        .as_ref()
        .is_some_and(|session| session.guide_source.is_some())
    {
        false
    } else {
        state.spirit.spirit_detection.take().is_some()
    };
    magic || evil || spirits
}
pub(crate) fn refresh_detections(state: &mut pcgen_core::class_play::ClassPlay) {
    crate::spirit_detection::refresh_guide_suppression(state);
    let incapable = state
        .scene
        .actors
        .get("self")
        .is_none_or(|actor| actor.dead || actor.unconscious)
        || [
            "unconscious",
            "sleeping",
            "asleep",
            "stunned",
            "dazed",
            "fascinated",
            "nauseated",
        ]
        .iter()
        .any(|condition| crate::combat::condition(state, "self", condition))
        || state.scene.encounter.rage.is_some();
    if incapable {
        end_detection_concentration(state);
        if state
            .spirit
            .spirit_detection
            .as_ref()
            .is_some_and(|session| session.expires <= state.scene.encounter.seconds)
        {
            state.spirit.spirit_detection = None;
        }
        if state
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .is_some_and(|session| session.expires <= state.scene.encounter.seconds)
        {
            state.combat.tactics.spellthief_detect_magic = None;
        }
        if state
            .combat
            .tactics
            .paladin_evil_detection
            .as_ref()
            .is_some_and(|session| session.expires <= state.scene.encounter.seconds)
        {
            state.combat.tactics.paladin_evil_detection = None;
        }
        return;
    }
    let now = state.scene.encounter.seconds;
    if state
        .combat
        .tactics
        .spellthief_detect_magic
        .as_ref()
        .is_some_and(|session| {
            session.expires <= now
                || session.guide_source.is_none() && session.concentration_until < now
        })
    {
        state.combat.tactics.spellthief_detect_magic = None;
    }
    if state
        .combat
        .tactics
        .paladin_evil_detection
        .as_ref()
        .is_some_and(|session| {
            session.expires <= now
                || session.guide_source.is_none() && session.concentration_until < now
        })
    {
        state.combat.tactics.paladin_evil_detection = None;
    }
    if state
        .spirit
        .spirit_detection
        .as_ref()
        .is_some_and(|session| {
            session.expires <= now
                || session.guide_source.is_none() && session.concentration_until < now
        })
    {
        state.spirit.spirit_detection = None;
    }
}
pub(crate) fn default_sla_caster_level(d: &CharacterDraft) -> EngineResult<i32> {
    let actual = d
        .class_play
        .scene
        .encounter
        .combat
        .get("self")
        .ok_or_else(|| {
            EngineError::missing_evidence(
                "Register actual self Hit Dice before using a SLA with no designated caster level",
            )
        })?
        .hit_dice;
    if actual == 0 || actual < d.total_level() {
        return Err(EngineError::missing_evidence(
            "Self Hit Dice are missing or stale below current character levels; include actual racial HD, but not level adjustment or temporary effective-HD bonuses",
        ));
    }
    let base = i32::try_from(actual)
        .map_err(|_| EngineError::overflow("SLA Hit Dice overflow"))?
        .checked_sub(crate::necromancy::negative_levels(&d.class_play, "self").max(0))
        .ok_or_else(|| EngineError::overflow("SLA negative-level overflow"))?;
    if base <= 0 {
        return Err(EngineError::rule_failure(
            "Negative levels leave no positive caster level for this SLA",
        ));
    }
    crate::spellthief::hampered_caster_level(&d.class_play, "self", base)
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ConcentrationRoll<'a> {
    pub(crate) die: u32,
    pub(crate) event: &'a str,
    pub(crate) source: &'a str,
    pub(crate) combat_casting: bool,
}

struct EnvironmentChecksRequest<'a> {
    level: u32,
    checks: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    activation: bool,
}

impl Engine {
    pub(crate) fn resolve_sla_environment_checks(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        level: u32,
        checks: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        self.resolve_concentration_environment_checks(
            d,
            state,
            ledger,
            EnvironmentChecksRequest {
                level,
                checks,
                activation: true,
            },
            facts,
        )
    }
    pub(crate) fn resolve_ongoing_environment_checks(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        level: u32,
        checks: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        self.resolve_concentration_environment_checks(
            d,
            state,
            ledger,
            EnvironmentChecksRequest {
                level,
                checks,
                activation: false,
            },
            facts,
        )
    }
    fn resolve_concentration_environment_checks(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        req: EnvironmentChecksRequest<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let EnvironmentChecksRequest {
            level,
            checks,
            activation,
        } = req;
        use pcgen_core::tactics::DetectionEnvironment::*;
        if checks.len() > 20 {
            return Err(EngineError::invalid_input(
                "Supply at most 20 actual environmental distractions",
            ));
        }
        let entangled = crate::combat::condition(&d.class_play, "self", "entangled");
        if entangled && !checks.iter().any(|check| matches!(check.kind, Entangled)) {
            return Err(EngineError::missing_evidence(
                "The entangled caster requires an actual environmental Concentration check",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut passed = true;
        for (index, check) in checks.iter().enumerate() {
            if !check.actual_during_activation
                || check.source.trim().is_empty()
                || check.source.len() > 1000
                || !(1..=20).contains(&check.die)
                || !seen.insert(format!("{:?}:{}", check.kind, check.source.trim()))
            {
                return Err(EngineError::invalid_input(
                    "Supply distinct actual distractions with source evidence and Concentration d20s",
                ));
            }
            if !matches!(check.kind, NondamagingSpell) && check.spell.is_some() {
                return Err(EngineError::invalid_input(
                    "Spell-caused distractions require the source spell DC path",
                ));
            }
            if matches!(check.kind, Entangled) && !seen.insert("condition:entangled".into()) {
                return Err(EngineError::invalid_input(
                    "The current entangled condition requires one activation check, not repeated checks under different source descriptions",
                ));
            }
            let base: i64 = match check.kind {
                VigorousMotion | WindDrivenDebris => 10,
                ViolentMotion => 15,
                ExtraordinaryMotion => 20,
                BlindingWindRain => 5,
                Entangled => {
                    if !entangled {
                        return Err(EngineError::rule_failure(
                            "No current native entangled condition",
                        ));
                    }
                    15
                }
                NondamagingSpell => {
                    let event = check.spell.as_ref().ok_or_else(|| {
                        EngineError::invalid_input(
                            "Select the distracting casting and resolution round",
                        )
                    })?;
                    if !seen.insert(format!("spell:{}:{}", event.casting, event.round)) {
                        return Err(EngineError::invalid_input(
                            "Duplicate source-spell distraction in this activation",
                        ));
                    }
                    let source = d
                        .class_play
                        .scene
                        .cast_effects
                        .get(&event.casting)
                        .ok_or_else(|| {
                            EngineError::missing_evidence("Unknown distracting spell")
                        })?;
                    let key = format!("{}:self", event.round);
                    let outcome = source.resolved.get(&key).ok_or_else(|| {
                        EngineError::missing_evidence("Resolve the source spell on self first")
                    })?;
                    let when = d.encounter_ledger.spell_defense_time(&event.casting, &key);
                    if source.hit_point_damage != Some(false)
                        || outcome.resisted
                        || outcome.effect != "full"
                        || when != Some(d.class_play.scene.encounter.seconds)
                    {
                        return Err(EngineError::rule_failure(
                            "Require a current resolved nondamaging spell that actually affected self; resisted, negated, damaging or untimed outcomes do not qualify",
                        ));
                    }
                    facts.push(format!("Distraction source {} round {}: frozen save DC {}; source effects and costs are not replayed.",event.casting,event.round,source.save_dc));
                    i64::from(source.save_dc)
                }
            };
            // Specific Casting Spells entanglement paragraph, applied through
            // the SLA equivalent-spell rule; general maintenance stays separate.
            let dc = if activation && matches!(check.kind, Entangled) {
                15
            } else {
                base.checked_add(i64::from(level))
                    .ok_or_else(|| EngineError::overflow("Distraction DC overflow"))?
            };
            let total = self.actual_concentration_total(
                d,
                state,
                ledger,
                crate::concentration::ConcentrationRoll {
                    die: check.die,
                    event: &format!("sla-environment:{}:{index}", d.class_play.revision),
                    source: &check.source,
                    combat_casting: false,
                },
                facts,
            )?;
            let success = total >= dc;
            passed &= success;
            if matches!(check.kind, Entangled) {
                facts.push(if activation {"SLA activation entanglement DC 15: specific casting paragraph applied through equivalent-spell behavior.".into()} else {format!("Ongoing concentration entanglement: table DC 15 + equivalent spell level {level}.")});
            }
            facts.push(format!("SLA environmental distraction {:?}: Concentration {total} vs DC {dc}; passed {success}. No Combat Casting bonus or extra action. Source: {}",check.kind,check.source));
        }
        Ok(passed)
    }
    /// Already-resolved injuries occurring during this actual SLA activation.
    /// No damage is replayed, and native/weapon aliases identify one injury.
    pub(crate) fn resolve_sla_activation_injuries(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        spell_level: u32,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        if injuries.len() > 100 {
            return Err(EngineError::invalid_input(
                "Supply at most 100 distinct actual activation injuries",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let mut seen = std::collections::BTreeSet::new();
        let mut passed = true;
        for injury in injuries {
            if !(1..=20).contains(&injury.die) {
                return Err(EngineError::invalid_input(
                    "Supply an activation injury Concentration d20 from 1 to 20",
                ));
            }
            let (damage, continuous, identity) = if let Some(index) =
                injury.hit_id.strip_prefix("damage:")
            {
                if d.class_play
                    .combat
                    .tactics
                    .incoming_weapon_hits
                    .contains_key(&injury.hit_id)
                {
                    return Err(EngineError::needs_ruling(
                        "Ambiguous weapon/native damage identity; reconcile it before Concentration",
                    ));
                }
                let index = index.parse::<usize>().map_err(|_| {
                    EngineError::invalid_input("Invalid native damage event identity")
                })?;
                let event = d
                    .class_play
                    .combat
                    .native_damage_events
                    .get(index)
                    .ok_or_else(|| EngineError::missing_evidence("Unknown native damage event"))?;
                if event.target != "self" || event.seconds != now || event.damage <= 0 {
                    return Err(EngineError::invalid_input(
                        "Select actual current positive damage to the activating caster",
                    ));
                }
                (
                    event.damage,
                    event.continuous,
                    event
                        .source_hit
                        .as_ref()
                        .map(|hit| format!("weapon:{hit}"))
                        .unwrap_or_else(|| format!("damage:{index}")),
                )
            } else {
                let hit = d
                    .class_play
                    .combat
                    .tactics
                    .incoming_weapon_hits
                    .get(&injury.hit_id)
                    .ok_or_else(|| {
                        EngineError::missing_evidence("Resolve the actual interrupting hit first")
                    })?;
                let damage = hit
                    .resolved_damage
                    .filter(|damage| *damage > 0)
                    .ok_or_else(|| {
                        EngineError::missing_evidence(
                            "The activation injury requires actual positive resolved damage",
                        )
                    })?;
                if hit.target != "self" || hit.cancelled || hit.resolved_at != Some(now) {
                    return Err(EngineError::rule_failure(
                        "Select a current resolved hit on the activating caster",
                    ));
                }
                (damage, false, format!("weapon:{}", injury.hit_id))
            };
            if !seen.insert(identity) {
                return Err(EngineError::rule_failure(
                    "The same injury cannot be checked twice through damage/weapon aliases",
                ));
            }
            let total = self.actual_concentration_total(
                d,
                state,
                ledger,
                crate::concentration::ConcentrationRoll {
                    die: injury.die,
                    event: &format!("sla-injury:{}:{}", d.class_play.revision, injury.hit_id),
                    source: &format!("Actual SLA activation injury {}", injury.hit_id),
                    combat_casting: false,
                },
                facts,
            )?;
            let basis = if continuous { damage / 2 } else { damage };
            let dc = basis
                .checked_add(10 + i64::from(spell_level))
                .ok_or_else(|| {
                    EngineError::overflow("Activation injury Concentration DC overflow")
                })?;
            let survived = total >= dc;
            passed &= survived;
            facts.push(format!("SLA activation injury {}: Concentration {total} vs DC {dc}; passed {survived}; actual damage {damage}, continuous {continuous}, spell level {spell_level}. No Combat Casting injury bonus, additional action or repeated damage.",injury.hit_id));
        }
        Ok(passed)
    }
    pub fn resolve_detection_spell_distraction(
        &self,
        d: &CharacterDraft,
        detection: &str,
        casting: &str,
        round: u32,
        die: u32,
        actual_distraction: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if crate::spirit_detection::detection_is_guided(&d.class_play, detection) {
            return Err(EngineError::rule_failure(
                "The spirit guide is not exposed to the shaman's distractions; no Concentration roll is required",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let (expires, until, level) = match detection {
            "detect_magic" => {
                let session = d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_detect_magic
                    .as_ref()
                    .ok_or_else(|| EngineError::rule_failure("No ongoing Detect Magic"))?;
                (session.expires, session.concentration_until, 0)
            }
            "detect_evil" => {
                let session = d
                    .class_play
                    .combat
                    .tactics
                    .paladin_evil_detection
                    .as_ref()
                    .ok_or_else(|| EngineError::rule_failure("No ongoing Detect Evil"))?;
                (session.expires, session.concentration_until, 1)
            }
            "detect_spirits" => {
                let session = d
                    .class_play
                    .spirit
                    .spirit_detection
                    .as_ref()
                    .ok_or_else(|| EngineError::rule_failure("No ongoing Detect Spirits"))?;
                (session.expires, session.concentration_until, 1)
            }
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose the active detection session",
                ))
            }
        };
        if expires <= now || until < now || !actual_distraction || !(1..=20).contains(&die) {
            return Err(EngineError::invalid_input(
                "Confirm an actual distracting spell during current detection concentration with a valid d20",
            ));
        }
        let source = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| EngineError::missing_evidence("Unknown distracting spell event"))?;
        let outcome_key = format!("{round}:self");
        let outcome = source.resolved.get(&outcome_key).ok_or_else(|| {
            EngineError::missing_evidence("Resolve the source spell on self first")
        })?;
        let seconds = d
            .encounter_ledger
            .spell_defense_time(casting, &outcome_key)
            .ok_or_else(|| {
                EngineError::missing_evidence("Source spell resolution time unavailable")
            })?;
        let event = format!("spell-distraction:{casting}:{round}");
        if event.len() > 200
            || source.hit_point_damage != Some(false)
            || outcome.effect != "full"
            || outcome.resisted
            || seconds != now
            || d.class_play
                .combat
                .tactics
                .detection_distraction_checks
                .contains_key(&event)
        {
            return Err(EngineError::rule_failure(
                "Use a new current nondamaging source spell that actually affected self; resisted, negated, damaging or untimed events do not qualify",
            ));
        }
        let dc = i64::from(source.save_dc)
            .checked_add(level)
            .ok_or_else(|| EngineError::overflow("Distraction DC overflow"))?;
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            &mut ledger,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("detection:{event}"),
                source: &format!("{casting}, round {round}, resolved second {seconds}"),
                combat_casting: false,
            },
            &mut facts,
        )?;
        let passed = total >= dc;
        state.combat.tactics.detection_distraction_checks.insert(
            event.clone(),
            pcgen_core::tactics::DetectionDistractionCheck {
                detection: detection.into(),
                kind: pcgen_core::tactics::DetectionEnvironment::NondamagingSpell,
                source: format!("{casting}, round {round}, resolved second {seconds}"),
                seconds: now,
                die,
                total,
                dc,
                passed,
            },
        );
        if !passed {
            match detection {
                "detect_magic" => state.combat.tactics.spellthief_detect_magic = None,
                "detect_spirits" => state.spirit.spirit_detection = None,
                _ => state.combat.tactics.paladin_evil_detection = None,
            }
        }
        facts.push(format!("{detection} source-spell distraction {event}: Concentration {total} vs DC {dc}; maintained {passed}. Uses frozen source DC plus detection spell level; no source effects, damage or resources are replayed."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn resolve_detection_environment(
        &self,
        d: &CharacterDraft,
        detection: &str,
        event: &str,
        kind: pcgen_core::tactics::DetectionEnvironment,
        source: &str,
        die: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if crate::spirit_detection::detection_is_guided(&d.class_play, detection) {
            return Err(EngineError::rule_failure(
                "The spirit guide is not exposed to the shaman's distractions; no Concentration roll is required",
            ));
        }
        use pcgen_core::tactics::{DetectionDistractionCheck, DetectionEnvironment};
        if event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || !(1..=20).contains(&die)
            || d.class_play
                .combat
                .tactics
                .detection_distraction_checks
                .contains_key(event)
        {
            return Err(EngineError::invalid_input(
                "Use a unique distraction event, bounded source and Concentration d20",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let (expires, until, level) = match detection {
            "detect_magic" => {
                let session = d
                    .class_play
                    .combat
                    .tactics
                    .spellthief_detect_magic
                    .as_ref()
                    .ok_or_else(|| EngineError::rule_failure("No ongoing Detect Magic"))?;
                (session.expires, session.concentration_until, 0)
            }
            "detect_evil" => {
                let session = d
                    .class_play
                    .combat
                    .tactics
                    .paladin_evil_detection
                    .as_ref()
                    .ok_or_else(|| EngineError::rule_failure("No ongoing Detect Evil"))?;
                (session.expires, session.concentration_until, 1)
            }
            "detect_spirits" => {
                let session = d
                    .class_play
                    .spirit
                    .spirit_detection
                    .as_ref()
                    .ok_or_else(|| EngineError::rule_failure("No ongoing Detect Spirits"))?;
                (session.expires, session.concentration_until, 1)
            }
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose the active Detect Magic, Detect Evil or Detect Spirits session",
                ));
            }
        };
        if expires <= now || until < now {
            return Err(EngineError::rule_failure(
                "Detection concentration is no longer current",
            ));
        }
        if matches!(kind, DetectionEnvironment::Entangled)
            && !crate::combat::condition(&d.class_play, "self", "entangled")
        {
            return Err(EngineError::rule_failure(
                "An entanglement maintenance check requires the actual current native condition",
            ));
        }
        let base = match kind {
            DetectionEnvironment::VigorousMotion | DetectionEnvironment::WindDrivenDebris => 10,
            DetectionEnvironment::ViolentMotion | DetectionEnvironment::Entangled => 15,
            DetectionEnvironment::ExtraordinaryMotion => 20,
            DetectionEnvironment::BlindingWindRain => 5,
            DetectionEnvironment::NondamagingSpell => {
                return Err(EngineError::invalid_input(
                    "Use the resolved-source spell distraction operation",
                ));
            }
        };
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let dc = base + level;
        let total = self.actual_concentration_total(
            d,
            &mut state,
            &mut ledger,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("detection:{event}"),
                source,
                combat_casting: false,
            },
            &mut facts,
        )?;
        let passed = total >= dc;
        state.combat.tactics.detection_distraction_checks.insert(
            event.into(),
            DetectionDistractionCheck {
                detection: detection.into(),
                kind,
                source: source.into(),
                seconds: now,
                die,
                total,
                dc,
                passed,
            },
        );
        if !passed {
            match detection {
                "detect_magic" => state.combat.tactics.spellthief_detect_magic = None,
                "detect_spirits" => state.spirit.spirit_detection = None,
                _ => state.combat.tactics.paladin_evil_detection = None,
            }
        }
        facts.push(format!("{detection} environmental distraction {event}: Concentration {total} vs DC {dc}, maintained {passed}. Spell level included; no Combat Casting bonus, extra action, resource refund or repeated event check."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub(crate) fn resolve_grappled_casting_check(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        effective_level: i64,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let check = state.combat.tactics.next_grappled_casting_check.take();
        if !grappled(&d.class_play) {
            return Ok(true);
        }
        let check = check
            .filter(|check| check.components_in_hand)
            .ok_or_else(|| {
                EngineError::missing_evidence("Queue the grapple casting Concentration check first")
            })?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let repose_bonus = if check.spend_repose_focus {
            crate::divine_mind::require_repose_focus(&context)?;
            state.psionics.psionic_focus = None;
            5
        } else {
            0
        };
        let total = self.actual_concentration_total(
            d,
            state,
            ledger,
            crate::concentration::ConcentrationRoll {
                die: check.die,
                event: &format!("grapple-casting:{}", d.class_play.revision),
                source: "Actual grappled casting with components in hand",
                combat_casting: true,
            },
            facts,
        )? + repose_bonus;
        if check.spend_repose_focus {
            state.psionics.psionic_focus = None;
            facts.push("Repose mantle: focus spent for +5 to this grapple casting Concentration check, without the focused passive +2. The next check receives neither the spent focus nor this one-check bonus.".into());
        }
        let dc = effective_level
            .checked_add(20)
            .ok_or_else(|| EngineError::overflow("Grapple Concentration DC overflow"))?;
        facts.push(format!("Grapple casting Concentration {total} vs DC {dc}; Combat Casting applies. Failure loses committed casting resources without an effect."));
        Ok(total >= dc)
    }
    /// Commit attempt-triggered consequences only at an actual casting consumer.
    /// The ordinary numeric helper remains usable for nonmutating previews.
    pub(crate) fn actual_concentration_total(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        roll: ConcentrationRoll<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        let ConcentrationRoll {
            die,
            event,
            source,
            combat_casting,
        } = roll;
        if !(1..=20).contains(&die) {
            return Err(EngineError::invalid_input(
                "An actual Concentration attempt needs a d20 from 1 to 20",
            ));
        }
        facts.extend(crate::weaken_heart::trigger_attempt(
            state, "self", event, source,
        )?);
        let fate = crate::fate_granted::consume_concentration(d, state, ledger, event, die, facts)?;
        let repose = crate::repose::consume(d, state, ledger, event, facts)?;
        let mut context = d.clone();
        context.class_play = state.clone();
        let total = if combat_casting {
            self.defensive_concentration_total(&context, die)?
        } else {
            self.skill_check_total(&context, "Concentration", Some(die), true)?
        };
        total
            .checked_add(i64::from(repose))
            .and_then(|value| value.checked_add(i64::from(fate)))
            .ok_or_else(|| EngineError::overflow("Granted Concentration bonus total overflow"))
    }
    pub(crate) fn defensive_concentration_total(
        &self,
        d: &CharacterDraft,
        die: u32,
    ) -> EngineResult<i64> {
        if !(1..=20).contains(&die) {
            return Err(EngineError::invalid_input(
                "Defensive Concentration requires a d20 from 1 to 20",
            ));
        }
        let total = self.skill_check_total(d, "Concentration", Some(die), true)?;
        let combat_casting = self.pack().entities.iter().any(|feat| {
            feat.name.eq_ignore_ascii_case("Combat Casting")
                && crate::effects::ability_matches_draft(self.pack(), d, feat)
        });
        total
            .checked_add(if combat_casting { 4 } else { 0 })
            .ok_or_else(|| EngineError::overflow("Defensive Concentration total overflow"))
    }

    /// Compute the edition-exact defensive casting Concentration DC:
    /// - D&D 3.0 / 3.5e (`ConcentrationLens::SkillOnDemand`): `15 + spell_level`
    /// - PF1 (`ConcentrationLens::CasterCheck`): `15 + 2 * spell_level`
    pub fn defensive_concentration_dc_by_lens(
        &self,
        draft: &CharacterDraft,
        spell_level: u32,
    ) -> i64 {
        let lens = self
            .effective_casting_rule_lens(draft)
            .horizon
            .concentration;
        match lens {
            pcgen_core::rule_lens::ConcentrationLens::SkillOnDemand => 15 + i64::from(spell_level),
            pcgen_core::rule_lens::ConcentrationLens::CasterCheck => {
                15 + 2 * i64::from(spell_level)
            }
        }
    }

    /// Resolve a defensive casting Concentration check using the active `RuleLens`:
    /// - 3.5e (`SkillOnDemand`): Concentration skill check (`+4` Combat Casting) vs `15 + spell_level`
    /// - PF1 (`CasterCheck`): `d20 + caster_level + casting_ability_mod (+4 Combat Casting)` vs `15 + 2 * spell_level`
    pub fn resolve_defensive_concentration_by_lens(
        &self,
        draft: &CharacterDraft,
        class_id: &str,
        spell_level: u32,
        die: u32,
    ) -> crate::EngineResult<crate::magic::ConcentrationCheckOutcome> {
        if !(1..=20).contains(&die) {
            return Err(crate::EngineError::invalid_input(
                "Defensive Concentration requires a d20 from 1 to 20",
            ));
        }
        let lens = self
            .effective_casting_rule_lens(draft)
            .horizon
            .concentration;
        let dc = self.defensive_concentration_dc_by_lens(draft, spell_level);
        let has_combat_casting = self.pack().entities.iter().any(|feat| {
            feat.name.eq_ignore_ascii_case("Combat Casting")
                && crate::effects::ability_matches_draft(self.pack(), draft, feat)
        }) || draft
            .abilities
            .iter()
            .any(|(_, name)| name.eq_ignore_ascii_case("Combat Casting"));
        let combat_casting_bonus = if has_combat_casting { 4 } else { 0 };

        match lens {
            pcgen_core::rule_lens::ConcentrationLens::SkillOnDemand => {
                let total = self.defensive_concentration_total(draft, die)?;
                let bonus = total - i64::from(die);
                Ok(crate::magic::ConcentrationCheckOutcome {
                    lens,
                    die,
                    bonus,
                    total,
                    dc,
                    passed: total >= dc,
                    combat_casting_bonus,
                })
            }
            pcgen_core::rule_lens::ConcentrationLens::CasterCheck => {
                let snap = self.evaluate(draft);
                let caster_level = snap
                    .caster_levels
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(class_id))
                    .map(|(_, &v)| v)
                    .unwrap_or_else(|| draft.level_in_class(class_id) as i32);
                let ability_key = self
                    .pack()
                    .classes
                    .values()
                    .find(|c| c.id.eq_ignore_ascii_case(class_id))
                    .and_then(|c| c.spellcasting_ability.as_deref())
                    .unwrap_or("INT");
                let ability_score = snap
                    .stats
                    .get(ability_key)
                    .copied()
                    .or_else(|| draft.stats.get(ability_key).copied())
                    .unwrap_or(10);
                let ability_mod = (ability_score - 10).div_euclid(2);
                let bonus = i64::from(caster_level) + i64::from(ability_mod) + combat_casting_bonus;
                let total = i64::from(die) + bonus;
                Ok(crate::magic::ConcentrationCheckOutcome {
                    lens,
                    die,
                    bonus,
                    total,
                    dc,
                    passed: total >= dc,
                    combat_casting_bonus,
                })
            }
        }
    }
}

#[cfg(test)]
mod lens_tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::rule_lens::{ConcentrationLens, HorizonLens};
    use pcgen_core::{CastingType, ClassDefinition, CompiledRulePack, SpellPowerType};

    #[test]
    fn concentration_lens_switches_between_35e_skill_and_pf1_caster_check() {
        let mut pack = CompiledRulePack::default();
        let mut wizard = ClassDefinition::new("Wizard", "Wizard");
        wizard.casting_type = CastingType::Prepared;
        wizard.spell_power = SpellPowerType::Arcane;
        wizard.spellcasting_ability = Some("INT".to_string());
        wizard.spell_slots.insert(5, vec![4, 3, 2, 1]);
        pack.classes.insert("Wizard".to_string(), wizard);
        let engine = Engine::new(pack);

        let mut pf1 = CharacterDraft {
            horizon_lens: Some(HorizonLens::pf1_core()),
            ..Default::default()
        };
        pf1.stats.insert("INT".to_string(), 18); // +4
        for lvl in 1..=5 {
            pf1.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Wizard", lvl, 4, 0)],
            ));
        }
        pf1.abilities
            .push(("feat".to_string(), "Combat Casting".to_string()));

        // PF1 level-3 spell: DC 15 + 2*3 = 21. Bonus = 5 + 4 + 4 = 13. Die 8 -> 21 passes!
        assert_eq!(engine.defensive_concentration_dc_by_lens(&pf1, 3), 21);
        let pf1_out = match engine.resolve_defensive_concentration_by_lens(&pf1, "Wizard", 3, 8) {
            Ok(o) => o,
            Err(err) => panic!("PF1 concentration check failed: {err}"),
        };
        assert_eq!(pf1_out.lens, ConcentrationLens::CasterCheck);
        assert_eq!(pf1_out.bonus, 13);
        assert_eq!(pf1_out.total, 21);
        assert_eq!(pf1_out.dc, 21);
        assert!(pf1_out.passed);

        // 3.5e level-3 spell: DC 15 + 3 = 18.
        let mut dnd35 = pf1;
        dnd35.horizon_lens = Some(HorizonLens::dnd35());
        assert_eq!(engine.defensive_concentration_dc_by_lens(&dnd35, 3), 18);
    }
}
