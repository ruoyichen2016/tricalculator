//! PHB II p.24 Arcane Attunement: native Flare activation and shared payment.

#[path = "duskblade_ledger.rs"]
pub mod ledger;

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
pub(crate) fn refresh_lights(state: &mut pcgen_core::class_play::ClassPlay) {
    let origin = state
        .scene
        .actors
        .get("self")
        .map(|actor| [actor.x, actor.y]);
    let plane = crate::monk_actions::actor_plane(state, "self");
    let ended = state
        .scene
        .cast_effects
        .iter()
        .filter(|(_, cast)| cast.ended)
        .map(|(id, _)| id.clone())
        .collect::<std::collections::BTreeSet<_>>();
    for (id, lights) in &mut state.arcane.dancing_lights {
        if lights.ended.is_some() {
            continue;
        }
        if ended.contains(id) {
            lights.ended = Some("Original Dancing Lights effect ended".into());
            continue;
        }
        for point in &mut lights.points {
            if point.ended.is_none()
                && origin.is_none_or(|origin| {
                    plane != lights.plane
                        || crate::monk_actions::step_distance(
                            origin[0],
                            origin[1],
                            point.position[0],
                            point.position[1],
                        ) > u64::from(lights.range_feet)
                })
            {
                point.ended = Some("Light left its original caster's range".into());
            }
        }
    }
}
pub(crate) fn light_points(
    state: &pcgen_core::class_play::ClassPlay,
) -> Vec<(String, [i32; 2], pcgen_core::class_play::EncounterPlane)> {
    state
        .arcane
        .dancing_lights
        .iter()
        .filter(|(id, lights)| {
            lights.ended.is_none()
                && lights.started <= state.scene.encounter.seconds
                && lights.expires > state.scene.encounter.seconds
                && state
                    .scene
                    .cast_effects
                    .get(*id)
                    .is_some_and(|cast| !cast.ended)
        })
        .flat_map(|(id, lights)| {
            lights
                .points
                .iter()
                .enumerate()
                .filter(|(_, point)| point.ended.is_none())
                .map(move |(index, point)| {
                    (
                        format!("{id}:dancing:{index}"),
                        point.position,
                        lights.plane,
                    )
                })
        })
        .collect()
}
#[derive(Debug, Clone, Copy)]
pub struct DuskbladeAttunementContext<'a> {
    pub source: &'a str,
    pub activation: &'a pcgen_core::tactics::DetectMagicActivation,
    pub suppressed: bool,
    pub actual_context: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct NativeReadMagicDecipher<'a> {
    pub event: &'a str,
    pub session: &'a str,
    pub writing: &'a str,
    pub started: u64,
    pub pages: u32,
    pub source: &'a str,
    pub actual_reading: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ReadMagicWardIdentification<'a> {
    pub event: &'a str,
    pub session: &'a str,
    pub inscription: &'a str,
    pub kind: &'a str,
    pub spell_level: Option<u32>,
    pub die: u32,
    pub source: &'a str,
    pub actual_context: bool,
}

#[derive(Debug, Clone)]
pub struct DancingLightsRedirect<'a> {
    pub casting: &'a str,
    pub center: [i32; 2],
    pub positions: Vec<[i32; 2]>,
    pub path_feet: Vec<u32>,
    pub source: &'a str,
    pub actual_routes: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct GhostSoundHearing<'a> {
    pub casting: &'a str,
    pub listener: &'a str,
    pub die: Option<u32>,
    pub interaction: bool,
    pub source: &'a str,
    pub actual_hearing: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct GhostSoundListenRequest<'a> {
    pub event: &'a str,
    pub casting: &'a str,
    pub listener: &'a str,
    pub die: u32,
    pub external_bonus: Option<i32>,
    pub base_dc: i32,
    pub doors: u32,
    pub walls: u32,
    pub distracted: bool,
    pub retry: bool,
    pub source: &'a str,
    pub actual_context: bool,
}

impl Engine {
    fn pay_duskblade_attunement(
        &self,
        d: &CharacterDraft,
        ctx: DuskbladeAttunementContext<'_>,
    ) -> EngineResult<(
        pcgen_core::class_play::ClassPlay,
        i32,
        i32,
        bool,
        Vec<String>,
    )> {
        let DuskbladeAttunementContext {
            source,
            activation,
            suppressed,
            actual_context,
        } = ctx;
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::from_legacy)?;
        if d.level_in_class("Duskblade") == 0
            || suppressed
            || !actual_context
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err(EngineError::rule_failure(
                "Require acquired unsuppressed Arcane Attunement, actual resolved opportunity context with source",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let int = *snapshot
            .stats
            .get("INT")
            .ok_or_else(|| EngineError::missing_evidence("Intelligence unavailable"))?;
        let cha = *snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?;
        let cap = ledger::arcane_attunement_capacity(int);
        const KEY: &str = ledger::ARCANE_ATTUNEMENT_DAILY_KEY;
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get(KEY)
            .copied()
            .unwrap_or(0);
        if used >= cap {
            return Err(EngineError::rule_failure(
                "No shared Arcane Attunement uses remain",
            ));
        }
        let level = i32::try_from(d.level_in_class("Duskblade"))
            .map_err(|_| EngineError::overflow("Caster level overflow"))?;
        let cl = crate::spellthief::hampered_caster_level(&d.class_play, "self", level)?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let mut passed = true;
        if let Some(die) = activation.defensive_die {
            let total = self.actual_concentration_total(
                d,
                &mut state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("attunement-defensive:{}", d.class_play.revision),
                    source,
                    combat_casting: true,
                },
                &mut facts,
            )?;
            passed = total >= 15;
        }
        let injuries = activation
            .injuries
            .iter()
            .map(|injury| pcgen_core::spelltheft::SpellLikeActivationInjury {
                hit_id: injury.hit_id.clone(),
                die: injury.die,
            })
            .collect::<Vec<_>>();
        passed &= self.resolve_sla_activation_injuries(d, &mut state, 0, &injuries, &mut facts)?;
        passed &= self.resolve_sla_environment_checks(
            d,
            &mut state,
            0,
            &activation.environment,
            &mut facts,
        )?;
        passed &= self.resolve_grappled_casting_check(d, &mut state, 0, &mut facts)?;
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        state.scene.resources.daily.insert(KEY.into(), used + 1);
        facts.push(format!(
            "Arcane Attunement activation passed {passed}: one standard action and shared use {}/{cap} spent; no spell slot, components or armor failure. Source: {source}",
            used + 1
        ));
        Ok((state, cl, 10 + (cha - 10).div_euclid(2), passed, facts))
    }

    pub fn activate_duskblade_flare(
        &self,
        d: &CharacterDraft,
        target: &str,
        sightless: bool,
        ctx: DuskbladeAttunementContext<'_>,
    ) -> EngineResult<PlayResult> {
        let source = ctx.source;
        let (mut state, cl, dc, passed, mut facts) = self.pay_duskblade_attunement(d, ctx)?;
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let recipient = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register Flare target"))?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        if recipient.dead
            || recipient.path != pcgen_core::class_play::TargetPath::Clear
            || crate::targeting::distance(origin, recipient) > 25 + 5 * (cl.max(0) as u32 / 2)
        {
            return Err(EngineError::rule_failure(
                "Flare requires a surviving actual target within close range and clear line of effect",
            ));
        }
        if passed {
            let casting = self.record_spell_like_effect(d, &mut state, "self", "Flare", cl, dc)?;
            let event = state
                .scene
                .cast_effects
                .get_mut(&casting)
                .ok_or_else(|| EngineError::rule_failure("Flare effect unavailable"))?;
            event.source_class = Some("Duskblade".into());
            event.bound_target = Some(target.into());
            event.defense = Some(pcgen_core::magic::SpellDefenseRule {
                save: pcgen_core::magic::SaveKind::Fortitude,
                on_save: pcgen_core::magic::SaveEffect::Negates,
                harmless: false,
                spell_resistance: true,
            });
            event.hit_point_damage = Some(false);
            event.undead_immunity = Some(true);
            event.impact = Some(pcgen_core::combat::TouchImpact::Flare {
                sightless,
                source: source.trim().into(),
            });
            facts.push(format!(
                "Arcane Attunement Flare casting {casting}: actual CL {cl}, Charisma-based zero-level SLA DC {dc}; target Fortitude and SR pending. Source: {source}"
            ));
        }
        crate::primitives::sla::finish_checked(state, passed, facts)
    }

    pub fn activate_duskblade_read_magic(
        &self,
        d: &CharacterDraft,
        source: &str,
        activation: &pcgen_core::tactics::DetectMagicActivation,
        suppressed: bool,
        actual_context: bool,
    ) -> EngineResult<PlayResult> {
        let (mut state, cl, dc, passed, mut facts) = self.pay_duskblade_attunement(
            d,
            DuskbladeAttunementContext {
                source,
                activation,
                suppressed,
                actual_context,
            },
        )?;
        if passed {
            let casting =
                self.record_spell_like_effect(d, &mut state, "self", "Read Magic", cl, dc)?;
            let seconds = u64::try_from(cl)
                .map_err(|_| {
                    EngineError::rule_failure("Read Magic requires positive caster level")
                })?
                .checked_mul(600)
                .ok_or_else(|| EngineError::overflow("Read Magic duration overflow"))?;
            if seconds == 0 {
                return Err(EngineError::rule_failure(
                    "Read Magic requires positive caster level",
                ));
            }
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(seconds)
                .ok_or_else(|| EngineError::overflow("Read Magic expiration overflow"))?;
            if let Some(effect) = state.scene.cast_effects.get_mut(&casting) {
                effect.source_class = Some("Duskblade".into());
                effect.bound_target = Some("self".into());
            }
            state.arcane.read_magic_sessions.insert(
                casting.clone(),
                pcgen_core::class_play::ReadMagicSession {
                    started: state.scene.encounter.seconds,
                    expires,
                    caster_level: cl,
                    source: source.trim().into(),
                    ended: None,
                },
            );
            facts.push(format!(
                "Read Magic session {casting} active through second {expires}; permits sourced reading at one page per minute. No writing is deciphered or spell learned by activation alone"
            ));
        }
        crate::primitives::sla::finish_checked(state, passed, facts)
    }

    pub fn end_native_read_magic(
        &self,
        d: &CharacterDraft,
        session: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record Read Magic ending or suppression source",
            ));
        }
        let mut state = d.class_play.clone();
        let record = state
            .arcane
            .read_magic_sessions
            .get_mut(session)
            .filter(|record| record.ended.is_none())
            .ok_or_else(|| EngineError::rule_failure("No unended native Read Magic session"))?;
        record.ended = Some(source.trim().into());
        if let Some(cast) = state.scene.cast_effects.get_mut(session) {
            cast.ended = true;
        }
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Read Magic {session} ended; previously deciphered writing is unaffected and daily use is not refunded. Source: {source}"
            )],
        )
    }

    pub fn decipher_with_native_read_magic(
        &self,
        d: &CharacterDraft,
        req: NativeReadMagicDecipher<'_>,
    ) -> EngineResult<PlayResult> {
        let NativeReadMagicDecipher {
            event,
            session,
            writing,
            started,
            pages,
            source,
            actual_reading,
        } = req;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !actual_reading
            || event.trim().is_empty()
            || event.len() > 200
            || d.class_play.arcane.read_magic_readings.contains_key(event)
            || !(1..=10000).contains(&pages)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Record a unique actual reading, page count and source-confirmed access, sight and uninterrupted reading interval",
            ));
        }
        if crate::combat::blinded(&d.class_play, "self") {
            return Err(EngineError::rule_failure(
                "Read Magic reading requires actual visual access",
            ));
        }
        let record = d
            .class_play
            .arcane
            .read_magic_sessions
            .get(session)
            .filter(|record| record.ended.is_none())
            .ok_or_else(|| {
                EngineError::rule_failure("Select an unended native Read Magic session")
            })?;
        let now = d.class_play.scene.encounter.seconds;
        let completed = started
            .checked_add(u64::from(pages) * 60)
            .ok_or_else(|| EngineError::overflow("Read Magic reading time overflow"))?;
        if started < record.started
            || completed > now
            || now > record.expires
            || d.class_play
                .scene
                .cast_effects
                .get(session)
                .is_none_or(|cast| cast.ended)
        {
            return Err(EngineError::rule_failure(
                "Actual reading must fit the original active Read Magic interval at one page per minute; advance actual time before completion",
            ));
        }
        if d.class_play
            .arcane
            .read_magic_readings
            .values()
            .any(|prior| started < prior.completed && completed > prior.started)
        {
            return Err(EngineError::rule_failure(
                "This actual reading interval overlaps already committed magical reading",
            ));
        }
        let mut result = if let Some(inscription) =
            d.class_play.arcane.magical_inscriptions.get(writing)
        {
            if crate::magic_domain::physical_scroll_consumed(&d.class_play, &inscription.document) {
                return Err(EngineError::rule_failure(
                    "This physical scroll section has already been consumed; Read Magic cannot restore erased writing",
                ));
            }
            if inscription.deciphered || pages != inscription.pages {
                return Err(EngineError::invalid_input(
                    "Select an unread inscription and its actual registered page count",
                ));
            }
            let document = inscription.document.clone();
            let mut state = d.class_play.clone();
            crate::magic_domain::share_scroll_deciphering(
                &mut state,
                &document,
                "native_read_magic",
                source,
            );
            crate::primitives::sla::finish_checked(
                state,
                true,
                vec![format!(
                    "Physical inscription {document} deciphered; aliases of this same writing remain readable after Read Magic ends. No contained magic is automatically activated"
                )],
            )?
        } else {
            self.decipher_wu_jen_writing(d, writing, None, Some("read_magic"), source, true)?
        };
        result.state.arcane.read_magic_readings.insert(
            event.into(),
            pcgen_core::class_play::ReadMagicReading {
                session: session.into(),
                writing: writing.into(),
                started,
                completed,
                pages,
                source: source.trim().into(),
            },
        );
        result.facts.push(format!(
            "Read Magic {session}: writing {writing}, {pages} pages during seconds {started}–{completed}; permanently deciphered through existing physical-document alias handling, without learning or preparing the spell. Source: {source}"
        ));
        Ok(result)
    }

    pub fn register_magical_inscription(
        &self,
        d: &CharacterDraft,
        id: &str,
        document: &str,
        pages: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if id.trim().is_empty()
            || id.len() > 200
            || document.trim().is_empty()
            || document.len() > 1000
            || !(1..=10000).contains(&pages)
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.arcane.magical_inscriptions.contains_key(id)
            || d.class_play.arcane.wu_jen_writings.contains_key(id)
        {
            return Err(EngineError::invalid_input(
                "Record a new inscription ID, exact physical writing/section identity, bounded page count and source",
            ));
        }
        let document = document.trim();
        let aliases = d
            .class_play
            .arcane
            .magical_inscriptions
            .values()
            .filter(|writing| writing.document == document)
            .collect::<Vec<_>>();
        if aliases.iter().any(|writing| writing.pages != pages) {
            return Err(EngineError::rule_failure(
                "Aliases of the same physical inscription must retain the original page count",
            ));
        }
        let deciphered = aliases.iter().any(|writing| writing.deciphered)
            || crate::magic_domain::physical_scroll_readable(&d.class_play, document);
        let mut state = d.class_play.clone();
        state.arcane.magical_inscriptions.insert(
            id.into(),
            pcgen_core::class_play::MagicalInscription {
                document: document.into(),
                pages,
                source: source.trim().into(),
                deciphered,
            },
        );
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Inscription {id} registered: {pages} pages, previously deciphered {deciphered}. Registration grants no ownership, access, reading, spell knowledge or magic activation. Source: {source}"
            )],
        )
    }

    pub fn identify_ward_with_read_magic(
        &self,
        d: &CharacterDraft,
        req: ReadMagicWardIdentification<'_>,
    ) -> EngineResult<PlayResult> {
        let ReadMagicWardIdentification {
            event,
            session,
            inscription,
            kind,
            spell_level,
            die,
            source,
            actual_context,
        } = req;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !actual_context
            || event.trim().is_empty()
            || event.len() > 200
            || d.class_play
                .arcane
                .read_magic_ward_checks
                .contains_key(event)
            || !(1..=20).contains(&die)
            || source.trim().is_empty()
            || source.len() > 1000
            || crate::combat::blinded(&d.class_play, "self")
        {
            return Err(EngineError::invalid_input(
                "Require a new actual ward-identification event, visual access, actual Spellcraft d20 and source-resolved ward/hazard context",
            ));
        }
        let record = d
            .class_play
            .arcane
            .read_magic_sessions
            .get(session)
            .filter(|record| {
                record.ended.is_none() && record.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or_else(|| EngineError::rule_failure("Require active native Read Magic"))?;
        if d.class_play
            .scene
            .cast_effects
            .get(session)
            .is_none_or(|cast| cast.ended)
            || record.started > d.class_play.scene.encounter.seconds
        {
            return Err(EngineError::rule_failure(
                "Original Read Magic effect is unavailable",
            ));
        }
        let writing = d
            .class_play
            .arcane
            .magical_inscriptions
            .get(inscription)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Register this actual physical ward inscription first",
                )
            })?;
        let dc = match (kind, spell_level) {
            ("glyph", None) => 13,
            ("greater_glyph", None) => 16,
            ("symbol", Some(level)) if (1..=9).contains(&level) => 10 + level,
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose glyph or greater_glyph without a spell level, or symbol with its actual spell level 1–9",
                ));
            }
        };
        if d.class_play
            .arcane
            .read_magic_ward_checks
            .values()
            .any(|prior| {
                prior.document == writing.document
                    && (prior.kind != kind || prior.spell_level != spell_level)
            })
        {
            return Err(EngineError::rule_failure(
                "This physical ward already has a different source-recorded kind or spell level; resolve that history before another check",
            ));
        }
        let total = self
            .skill_check_total(d, "Spellcraft", Some(die), false)
            .map_err(EngineError::from_legacy)?;
        let passed = total >= i64::from(dc);
        let mut state = d.class_play.clone();
        state.arcane.read_magic_ward_checks.insert(
            event.into(),
            pcgen_core::class_play::ReadMagicWardCheck {
                session: session.into(),
                inscription: inscription.into(),
                document: writing.document.clone(),
                kind: kind.into(),
                spell_level,
                seconds: state.scene.encounter.seconds,
                die,
                total,
                dc,
                passed,
                source: source.trim().into(),
            },
        );
        crate::primitives::sla::finish_checked(
            state,
            passed,
            vec![format!(
                "Read Magic identifies ward {inscription}: Spellcraft {total} vs DC {dc}, passed {passed}. No additional standard/move action, reading-page time or daily use is charged. The ward is not disarmed, dispelled or automatically triggered; actual hazard and retry eligibility remain source-resolved. Source: {source}"
            )],
        )
    }

    pub fn activate_duskblade_dancing_lights(
        &self,
        d: &CharacterDraft,
        center: [i32; 2],
        positions: Vec<[i32; 2]>,
        ctx: DuskbladeAttunementContext<'_>,
    ) -> EngineResult<PlayResult> {
        let source = ctx.source;
        if positions.is_empty()
            || positions.len() > 4
            || center
                .iter()
                .any(|coordinate| coordinate.unsigned_abs() > 10000)
            || positions.iter().any(|point| {
                point
                    .iter()
                    .any(|coordinate| coordinate.unsigned_abs() > 10000)
                    || crate::monk_actions::step_distance(center[0], center[1], point[0], point[1])
                        > 10
            })
        {
            return Err(EngineError::invalid_input(
                "Choose one to four actual torch lights within one declared ten-foot-radius cluster and bounded grid coordinates",
            ));
        }
        let (mut state, cl, dc, passed, mut facts) = self.pay_duskblade_attunement(d, ctx)?;
        let origin = state
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let range = 100u32
            .checked_add(
                u32::try_from(cl)
                    .map_err(|_| EngineError::rule_failure("Invalid Dancing Lights CL"))?
                    .checked_mul(10)
                    .ok_or_else(|| EngineError::overflow("Dancing Lights range overflow"))?,
            )
            .ok_or_else(|| EngineError::overflow("Dancing Lights range overflow"))?;
        if positions.iter().any(|point| {
            crate::monk_actions::step_distance(origin.x, origin.y, point[0], point[1])
                > u64::from(range)
        }) {
            return Err(EngineError::rule_failure(
                "Every created light must be within the captured medium range",
            ));
        }
        if passed {
            let casting =
                self.record_spell_like_effect(d, &mut state, "self", "Dancing Lights", cl, dc)?;
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(60)
                .ok_or_else(|| EngineError::overflow("Dancing Lights expiration overflow"))?;
            let plane = crate::monk_actions::actor_plane(&state, "self");
            if let Some(cast) = state.scene.cast_effects.get_mut(&casting) {
                cast.source_class = Some("Duskblade".into());
            }
            state.arcane.dancing_lights.insert(
                casting.clone(),
                pcgen_core::class_play::DancingLights {
                    moves: Vec::new(),
                    started: state.scene.encounter.seconds,
                    expires,
                    range_feet: range,
                    plane,
                    points: positions
                        .into_iter()
                        .map(|position| pcgen_core::class_play::DancingLightPoint {
                            position,
                            ended: None,
                        })
                        .collect(),
                    source: source.trim().into(),
                    ended: None,
                },
            );
            facts.push(format!(
                "Dancing Lights {casting}: torch mode, bright 20 feet and shadowy 40 feet per light, expires at second {expires}; actual range {range}. No creatures, concentration requirement or damaging fire created"
            ));
        }
        crate::primitives::sla::finish_checked(state, passed, facts)
    }

    pub fn redirect_dancing_lights(
        &self,
        d: &CharacterDraft,
        req: DancingLightsRedirect<'_>,
    ) -> EngineResult<PlayResult> {
        let DancingLightsRedirect {
            casting,
            center,
            positions,
            path_feet,
            source,
            actual_routes,
        } = req;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_nonattack_action(d).map_err(EngineError::from_legacy)?;
        if !actual_routes
            || source.trim().is_empty()
            || source.len() > 1000
            || center
                .iter()
                .any(|coordinate| coordinate.unsigned_abs() > 10000)
        {
            return Err(EngineError::invalid_input(
                "Record actual clear light routes, intermediate range/cluster continuity and a bounded source",
            ));
        }
        let mut state = d.class_play.clone();
        refresh_lights(&mut state);
        let lights = state
            .arcane
            .dancing_lights
            .get(casting)
            .filter(|lights| {
                lights.ended.is_none() && lights.expires > state.scene.encounter.seconds
            })
            .ok_or_else(|| EngineError::rule_failure("Select active Dancing Lights"))?;
        if positions.len() != lights.points.len()
            || path_feet.len() != positions.len()
            || positions.iter().enumerate().any(|(index, point)| {
                point
                    .iter()
                    .any(|coordinate| coordinate.unsigned_abs() > 10000)
                    || lights.points[index].ended.is_none()
                        && crate::monk_actions::step_distance(
                            center[0], center[1], point[0], point[1],
                        ) > 10
            })
        {
            return Err(EngineError::invalid_input(
                "Retain each original light index within the declared ten-foot-radius cluster",
            ));
        }
        if lights.points.iter().all(|point| point.ended.is_some()) {
            return Err(EngineError::rule_failure(
                "No surviving lights can be redirected",
            ));
        }
        let round = state.scene.encounter.seconds / 6;
        for (index, point) in lights.points.iter().enumerate() {
            if point.ended.is_some() {
                if positions[index] != point.position || path_feet[index] != 0 {
                    return Err(EngineError::rule_failure(
                        "Extinguished lights cannot move or return",
                    ));
                }
                continue;
            }
            let minimum = crate::monk_actions::step_distance(
                point.position[0],
                point.position[1],
                positions[index][0],
                positions[index][1],
            );
            let spent = lights
                .moves
                .iter()
                .filter(|movement| movement.round == round)
                .try_fold(0u32, |total, movement| {
                    total
                        .checked_add(movement.path_feet.get(index).copied().unwrap_or(0))
                        .ok_or_else(|| EngineError::overflow("Light movement total overflow"))
                })?;
            if u64::from(path_feet[index]) < minimum
                || spent
                    .checked_add(path_feet[index])
                    .is_none_or(|total| total > 100)
            {
                return Err(EngineError::rule_failure(
                    "Each actual light route must cover displacement and retain the cumulative hundred-foot-per-round limit",
                ));
            }
        }
        crate::reactive_actions::spend_move_action(&mut state).map_err(EngineError::from_legacy)?;
        let lights = state
            .arcane
            .dancing_lights
            .get_mut(casting)
            .ok_or_else(|| EngineError::rule_failure("Dancing Lights unavailable"))?;
        for (point, position) in lights.points.iter_mut().zip(&positions) {
            if point.ended.is_none() {
                point.position = *position;
            }
        }
        lights.moves.push(pcgen_core::class_play::DancingLightMove {
            seconds: state.scene.encounter.seconds,
            round,
            positions,
            path_feet,
            source: source.trim().into(),
        });
        refresh_lights(&mut state);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Dancing Lights {casting} redirected with one move action, no concentration or opportunity attack. Original lifetime, light identities and captured range retained; out-of-range endpoints wink out. Source: {source}"
            )],
        )
    }

    pub fn dismiss_dancing_lights(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source: &str,
        mental_sla_dismissal_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !mental_sla_dismissal_confirmed || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record the actual original caster's mental SLA dismissal and source",
            ));
        }
        let mut state = d.class_play.clone();
        refresh_lights(&mut state);
        if !state
            .arcane
            .dancing_lights
            .get(casting)
            .is_some_and(|lights| {
                lights.ended.is_none() && lights.expires > state.scene.encounter.seconds
            })
        {
            return Err(EngineError::rule_failure(
                "No active Dancing Lights to dismiss",
            ));
        }
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        state
            .arcane
            .dancing_lights
            .get_mut(casting)
            .ok_or_else(|| EngineError::rule_failure("Lights unavailable"))?
            .ended = Some(format!("Dismissed by original caster: {source}"));
        if let Some(cast) = state.scene.cast_effects.get_mut(casting) {
            cast.ended = true;
        }
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Dancing Lights {casting} dismissed with one standard action; no opportunity attack, components, use refund or new light. Mental SLA dismissal context: {source}"
            )],
        )
    }

    pub fn activate_duskblade_ghost_sound(
        &self,
        d: &CharacterDraft,
        position: [i32; 2],
        character: &str,
        human_volume: u32,
        ctx: DuskbladeAttunementContext<'_>,
    ) -> EngineResult<PlayResult> {
        let source = ctx.source;
        if character.trim().is_empty()
            || character.len() > 1000
            || position
                .iter()
                .any(|coordinate| coordinate.unsigned_abs() > 10000)
        {
            return Err(EngineError::invalid_input(
                "Record fixed sound character and bounded actual origin coordinates",
            ));
        }
        let (mut state, cl, dc, passed, mut facts) = self.pay_duskblade_attunement(d, ctx)?;
        let level = u32::try_from(cl)
            .ok()
            .filter(|level| *level > 0)
            .ok_or_else(|| {
                EngineError::rule_failure("Ghost Sound requires positive effective CL")
            })?;
        let volume = level.saturating_mul(4).min(20);
        let actor = state
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if human_volume == 0
            || human_volume > volume
            || crate::monk_actions::step_distance(actor.x, actor.y, position[0], position[1])
                > u64::from(25 + 5 * (level / 2))
        {
            return Err(EngineError::rule_failure(
                "Ghost Sound needs an origin within close range and volume no greater than four humans per CL, maximum twenty",
            ));
        }
        if passed {
            let casting =
                self.record_spell_like_effect(d, &mut state, "self", "Ghost Sound", cl, dc)?;
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(u64::from(level) * 6)
                .ok_or_else(|| EngineError::overflow("Ghost Sound expiry overflow"))?;
            let plane = crate::monk_actions::actor_plane(&state, "self");
            if let Some(cast) = state.scene.cast_effects.get_mut(&casting) {
                cast.source_class = Some("Duskblade".into());
                cast.defense = None;
                cast.hit_point_damage = Some(false);
            }
            state.arcane.ghost_sounds.insert(
                casting.clone(),
                pcgen_core::class_play::GhostSound {
                    proofs: Default::default(),
                    warnings: Default::default(),
                    warning_disbelief: Default::default(),
                    position,
                    plane,
                    started: state.scene.encounter.seconds,
                    expires,
                    character: character.trim().into(),
                    human_volume,
                    save_dc: dc,
                    source: source.trim().into(),
                    ended: None,
                    heard: Default::default(),
                    disbelief: Default::default(),
                },
            );
            facts.push(format!(
                "Ghost Sound {casting}: fixed character {character}, volume {human_volume} humans, expires {expires}. Will disbelief DC {dc} only after actual interaction; no SR or creature created"
            ));
        }
        crate::primitives::sla::finish_checked(state, passed, facts)
    }

    pub fn hear_native_ghost_sound(
        &self,
        d: &CharacterDraft,
        req: GhostSoundHearing<'_>,
    ) -> EngineResult<PlayResult> {
        self.hear_native_ghost_sound_with_warning(d, req, false)
    }

    pub fn hear_native_ghost_sound_with_warning(
        &self,
        d: &CharacterDraft,
        req: GhostSoundHearing<'_>,
        use_warning: bool,
    ) -> EngineResult<PlayResult> {
        let GhostSoundHearing {
            casting,
            listener,
            die,
            interaction,
            source,
            actual_hearing,
        } = req;
        if !actual_hearing || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record actual auditory access, distance/obstacles and interaction source",
            ));
        }
        let sound = d
            .class_play
            .arcane
            .ghost_sounds
            .get(casting)
            .filter(|sound| {
                sound.ended.is_none() && sound.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or_else(|| EngineError::rule_failure("No active native Ghost Sound"))?;
        if d.class_play
            .scene
            .cast_effects
            .get(casting)
            .is_none_or(|cast| cast.ended)
        {
            return Err(EngineError::rule_failure(
                "Original Ghost Sound effect unavailable",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(listener)
            .ok_or_else(|| EngineError::missing_evidence("Register the actual listener"))?;
        if actor.dead
            || actor.unconscious
            || crate::monk_actions::actor_plane(&d.class_play, listener) != sound.plane
            || crate::combat::condition(&d.class_play, listener, "deafened")
            || crate::combat::condition(&d.class_play, listener, "deaf")
            || crate::combat::condition(&d.class_play, listener, "silenced")
        {
            return Err(EngineError::rule_failure(
                "This actor cannot currently hear the recorded same-plane sound",
            ));
        }
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        let mut passed = true;
        if let Some(die) = die {
            if !(1..=20).contains(&die)
                || sound.proofs.contains_key(listener)
                || sound
                    .disbelief
                    .get(listener)
                    .is_some_and(|save| save.passed)
                || sound
                    .warning_disbelief
                    .get(listener)
                    .is_some_and(|save| save.passed)
            {
                return Err(EngineError::invalid_input(
                    "Require an actual listener who has not already recognized this illusion and a valid d20",
                ));
            }
            if use_warning {
                if !sound.warnings.contains_key(listener)
                    || sound.warning_disbelief.contains_key(listener)
                {
                    return Err(EngineError::rule_failure(
                        "Require one unused communicated-warning save for this listener and effect",
                    ));
                }
            } else if !interaction || sound.disbelief.contains_key(listener) {
                return Err(EngineError::rule_failure(
                    "Require actual qualifying interaction and an unused ordinary disbelief attempt; hearing alone grants no save",
                ));
            }
            let bonus = self
                .effective_save_bonus(d, listener, pcgen_core::magic::SaveKind::Will)?
                .checked_add(if use_warning { 4 } else { 0 })
                .ok_or_else(|| EngineError::overflow("Ghost Sound save bonus overflow"))?;
            passed = crate::feature_resolution::saving_throw_succeeds(
                d,
                listener,
                die,
                bonus,
                i64::from(sound.save_dc),
            );
            let save = pcgen_core::class_play::GhostSoundDisbelief {
                seconds: state.scene.encounter.seconds,
                die,
                bonus,
                passed,
                source: source.trim().into(),
            };
            let recorded = state
                .arcane
                .ghost_sounds
                .get_mut(casting)
                .ok_or_else(|| EngineError::rule_failure("Sound unavailable"))?;
            if use_warning {
                recorded.warning_disbelief.insert(listener.into(), save);
            } else {
                recorded.disbelief.insert(listener.into(), save);
            }
            facts.push(format!(
                "{listener}: Ghost Sound disbelief (communicated warning {use_warning}) Will {die} + {bonus} vs {}, recognized illusion {passed}",
                sound.save_dc
            ));
        } else {
            facts.push(format!(
                "{listener} actually hears the Ghost Sound; no automatic disbelief save or compelled response"
            ));
        }
        state
            .arcane
            .ghost_sounds
            .get_mut(casting)
            .ok_or_else(|| EngineError::rule_failure("Sound unavailable"))?
            .heard
            .insert(listener.into(), source.trim().into());
        crate::primitives::sla::finish_checked(state, passed, facts)
    }

    pub fn dismiss_native_ghost_sound(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source: &str,
        actual_context: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !actual_context
            || source.trim().is_empty()
            || source.len() > 1000
            || !d
                .class_play
                .arcane
                .ghost_sounds
                .get(casting)
                .is_some_and(|sound| {
                    sound.ended.is_none() && sound.expires > d.class_play.scene.encounter.seconds
                })
        {
            return Err(EngineError::rule_failure(
                "Record an active original Ghost Sound and actual mental SLA dismissal source",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        state
            .arcane
            .ghost_sounds
            .get_mut(casting)
            .ok_or_else(|| EngineError::rule_failure("Sound unavailable"))?
            .ended = Some(source.trim().into());
        if let Some(cast) = state.scene.cast_effects.get_mut(casting) {
            cast.ended = true;
        }
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "Ghost Sound {casting} dismissed with one standard action, without refund or opportunity attack. Source: {source}"
            )],
        )
    }

    pub fn prove_native_ghost_sound(
        &self,
        d: &CharacterDraft,
        casting: &str,
        listener: &str,
        source: &str,
        actual_proof: bool,
    ) -> EngineResult<PlayResult> {
        let sound = d
            .class_play
            .arcane
            .ghost_sounds
            .get(casting)
            .filter(|sound| {
                sound.ended.is_none() && sound.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or_else(|| EngineError::rule_failure("No active Ghost Sound"))?;
        if !actual_proof
            || source.trim().is_empty()
            || source.len() > 1000
            || !sound.heard.contains_key(listener)
            || sound.proofs.contains_key(listener)
            || d.class_play
                .scene
                .cast_effects
                .get(casting)
                .is_none_or(|cast| cast.ended)
        {
            return Err(EngineError::rule_failure(
                "Record actual conclusive proof for an existing listener, not mere suspicion or another listener's warning",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(listener)
            .ok_or_else(|| EngineError::missing_evidence("Register listener"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure(
                "Listener cannot currently recognize the proof",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .arcane
            .ghost_sounds
            .get_mut(casting)
            .ok_or_else(|| EngineError::rule_failure("Sound unavailable"))?
            .proofs
            .insert(listener.into(), source.trim().into());
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "{listener} recognizes Ghost Sound {casting} from conclusive proof without a save; prior failed saves retained. No dispel or new action implied. Source: {source}"
            )],
        )
    }

    pub fn warn_native_ghost_sound(
        &self,
        d: &CharacterDraft,
        casting: &str,
        from: &str,
        to: &str,
        source: &str,
        actual_communication: bool,
    ) -> EngineResult<PlayResult> {
        let sound = d
            .class_play
            .arcane
            .ghost_sounds
            .get(casting)
            .filter(|sound| {
                sound.ended.is_none() && sound.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or_else(|| EngineError::rule_failure("No active Ghost Sound"))?;
        let recognized = sound.proofs.contains_key(from)
            || sound.disbelief.get(from).is_some_and(|save| save.passed)
            || sound
                .warning_disbelief
                .get(from)
                .is_some_and(|save| save.passed);
        if !actual_communication
            || from == to
            || !recognized
            || !sound.heard.contains_key(to)
            || sound.warnings.contains_key(to)
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play
                .scene
                .cast_effects
                .get(casting)
                .is_none_or(|cast| cast.ended)
        {
            return Err(EngineError::rule_failure(
                "Require a recognized source listener, a different actual listener, one new communicated warning and its source",
            ));
        }
        for actor in [from, to] {
            if d.class_play
                .scene
                .actors
                .get(actor)
                .is_none_or(|actor| actor.dead || actor.unconscious)
            {
                return Err(EngineError::rule_failure(
                    "Both warning participants must be available; communication capability and actual delivery must be resolved in the source",
                ));
            }
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        state
            .arcane
            .ghost_sounds
            .get_mut(casting)
            .ok_or_else(|| EngineError::rule_failure("Sound unavailable"))?
            .warnings
            .insert(
                to.into(),
                pcgen_core::class_play::GhostSoundWarning {
                    from: from.into(),
                    seconds: now,
                    source: source.trim().into(),
                },
            );
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "{from} actually warned {to} about Ghost Sound {casting}: one +4 disbelief save available, no automatic recognition or stacked warning bonus. Original normal save retained. Communication action already source-resolved: {source}"
            )],
        )
    }

    pub fn listen_for_native_ghost_sound(
        &self,
        d: &CharacterDraft,
        req: GhostSoundListenRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let GhostSoundListenRequest {
            event,
            casting,
            listener,
            die,
            external_bonus,
            base_dc,
            doors,
            walls,
            distracted,
            retry,
            source,
            actual_context,
        } = req;
        if !actual_context
            || event.trim().is_empty()
            || event.len() > 200
            || d.class_play
                .arcane
                .ghost_sound_listen_checks
                .contains_key(event)
            || !(1..=20).contains(&die)
            || !(-100..=100).contains(&base_dc)
            || doors > 100
            || walls > 100
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Record one actual Listen event, valid d20, sourced base sound DC and auditory obstacles",
            ));
        }
        let sound = d
            .class_play
            .arcane
            .ghost_sounds
            .get(casting)
            .filter(|sound| {
                sound.ended.is_none() && sound.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or_else(|| EngineError::rule_failure("No active Ghost Sound"))?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(listener)
            .ok_or_else(|| EngineError::missing_evidence("Register listener"))?;
        if actor.dead
            || actor.unconscious
            || crate::monk_actions::actor_plane(&d.class_play, listener) != sound.plane
            || ["deaf", "deafened", "silenced"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, listener, condition))
            || d.class_play
                .scene
                .cast_effects
                .get(casting)
                .is_none_or(|cast| cast.ended)
        {
            return Err(EngineError::rule_failure(
                "Listener cannot currently hear this active same-plane sound; sleeping wake-up needs separate support",
            ));
        }
        let previous = d
            .class_play
            .arcane
            .ghost_sound_listen_checks
            .values()
            .filter(|check| check.casting == casting && check.listener == listener)
            .max_by_key(|check| (check.seconds, check.revision));
        let reactive_from_movement = previous.is_some_and(|check| {
            check
                .listener_position
                .is_some_and(|position| position != [actor.x, actor.y])
        });
        if previous.is_some() && !reactive_from_movement && !retry {
            return Err(EngineError::rule_failure(
                "Another Listen attempt at the same recorded position needs its move action; a new movement-based reactive opportunity needs a changed actual listener position",
            ));
        }
        let total = if listener == "self" {
            if external_bonus.is_some() {
                return Err(EngineError::invalid_input(
                    "Self Listen uses native skill totals, not an external replacement bonus",
                ));
            }
            self.skill_check_total(d, "Listen", Some(die), distracted)
                .map_err(EngineError::from_legacy)?
        } else {
            let bonus = external_bonus
                .filter(|bonus| bonus.unsigned_abs() <= 1000)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "External listener needs its sourced complete current Listen modifier, including native conditions",
                    )
                })?;
            i64::from(die) + i64::from(bonus)
        };
        let distance = u32::try_from(crate::monk_actions::step_distance(
            actor.x,
            actor.y,
            sound.position[0],
            sound.position[1],
        ))
        .map_err(|_| EngineError::overflow("Listen distance overflow"))?;
        let dc = i64::from(base_dc)
            + i64::from(distance / 10)
            + i64::from(doors) * 5
            + i64::from(walls) * 15
            + if distracted { 5 } else { 0 };
        let passed = total >= dc;
        let mut state = d.class_play.clone();
        if retry && listener == "self" {
            crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
            crate::reactive_actions::spend_move_action(&mut state)
                .map_err(EngineError::from_legacy)?;
        }
        state.arcane.ghost_sound_listen_checks.insert(
            event.into(),
            pcgen_core::class_play::GhostSoundListenCheck {
                listener_position: Some([actor.x, actor.y]),
                revision: d.class_play.revision,
                reactive_from_movement: reactive_from_movement && !retry,
                casting: casting.into(),
                listener: listener.into(),
                seconds: state.scene.encounter.seconds,
                die,
                total,
                base_dc,
                distance_feet: distance,
                doors,
                walls,
                distracted,
                dc,
                passed,
                retry,
                source: source.trim().into(),
            },
        );
        if passed {
            let sound = state
                .arcane
                .ghost_sounds
                .get_mut(casting)
                .ok_or_else(|| EngineError::rule_failure("Sound unavailable"))?;
            sound.heard.insert(
                listener.into(),
                format!("Native Listen event {event}: {source}"),
            );
            if total >= 80 {
                sound.proofs.entry(listener.into()).or_insert_with(|| {
                    format!("Epic Listen DC 80 defeated auditory illusion, event {event}: {source}")
                });
            }
        }
        crate::primitives::sla::finish_checked(
            state,
            passed,
            vec![format!(
                "Ghost Sound Listen {event}: {total} vs DC {dc} (base {base_dc}, distance {distance} feet, doors {doors}, stone walls {walls}, distracted {distracted}); heard {passed}. Retry {retry}, new movement-based reactive context {reactive_from_movement}; external retry actions are source-resolved. Hearing alone gives no ordinary disbelief save; a heard DC-80 result recognizes the auditory illusion. No reaction, speech understanding or target compelled action is invented. Source: {source}"
            )],
        )
    }

    /// Return the Duskblade's unified [`pcgen_core::magic_track::WeaponChannelAdapter`]
    /// if the character has unlocked Arcane Channeling (Duskblade 3+ single attack,
    /// Duskblade 13+ full-attack channeling).
    pub fn duskblade_channel_adapter(
        &self,
        draft: &CharacterDraft,
    ) -> Option<pcgen_core::magic_track::WeaponChannelAdapter> {
        let level = draft.level_in_class("Duskblade");
        if level < 3 {
            return None;
        }
        Some(duskblade_arcane_channeling_adapter(level))
    }
}

/// Canonical PHB II p.20 Duskblade *Arcane Channeling* [`WeaponChannelAdapter`].
///
/// Unlike PF1 Magus *Spellstrike*, Duskblade Arcane Channeling:
/// - Unlocks at Duskblade level 3 (single melee touch delivery) and upgrades at
///   level 13 to `allows_full_attack_channel = true`;
/// - Does NOT inherit the weapon's expanded critical threat range for the spell
///   (`inherits_weapon_crit_threat = false`, spell crits only on natural 20 at x2).
pub fn duskblade_arcane_channeling_adapter(
    duskblade_level: u32,
) -> pcgen_core::magic_track::WeaponChannelAdapter {
    pcgen_core::magic_track::WeaponChannelAdapter {
        id: "duskblade_arcane_channeling".to_string(),
        label: if duskblade_level >= 13 {
            "Arcane Channeling (Full Attack)".to_string()
        } else {
            "Arcane Channeling".to_string()
        },
        allowed_deliveries: std::collections::BTreeSet::from([
            pcgen_core::weapon_modes::AttackDelivery::Melee,
        ]),
        requires_touch_spell: true,
        allows_full_attack_channel: duskblade_level >= 13,
        inherits_weapon_crit_threat: false,
        spell_crit_multiplier: pcgen_core::abstract_values::D20Mult::DOUBLE,
        unlocks_at_level: 3,
    }
}

#[cfg(test)]
mod arcane_channeling_tests {
    use super::*;
    use pcgen_core::abstract_values::D20Mult;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::weapon_modes::AttackDelivery;
    use pcgen_core::CompiledRulePack;

    #[test]
    fn duskblade_adapter_scales_from_level_3_single_to_level_13_full_attack() {
        let engine = Engine::new(CompiledRulePack::default());
        let mut draft = CharacterDraft::default();
        for lvl in 1..=2 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Duskblade", lvl, 8, 0)],
            ));
        }
        assert!(engine.duskblade_channel_adapter(&draft).is_none());

        draft.advancement.push(AdvancementFrame::new(
            3,
            vec![AdvancementLane::primary("Duskblade", 3, 8, 0)],
        ));
        let l3 = match engine.duskblade_channel_adapter(&draft) {
            Some(adapter) => adapter,
            None => panic!("Duskblade 3 must unlock Arcane Channeling"),
        };
        assert!(l3.can_channel(AttackDelivery::Melee, true, 3));
        assert!(!l3.can_channel(AttackDelivery::Projectile, true, 3));
        assert!(!l3.allows_full_attack_channel);
        assert!(!l3.inherits_weapon_crit_threat);
        assert_eq!(l3.spell_crit_multiplier, D20Mult::DOUBLE);

        for lvl in 4..=13 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Duskblade", lvl, 8, 0)],
            ));
        }
        let l13 = match engine.duskblade_channel_adapter(&draft) {
            Some(adapter) => adapter,
            None => panic!("Duskblade 13 must upgrade Arcane Channeling"),
        };
        assert!(l13.allows_full_attack_channel);
        assert!(!l13.inherits_weapon_crit_threat);
    }
}
