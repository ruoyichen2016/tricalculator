//! Source-bound Wu Jen magical writing and comprehension, before paid copying.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::{
    SpellbookStudy, SpellbookStudyResult, WritingDecipherResult, WuJenWriting,
};
fn evidence(source: &str) -> EngineResult<()> {
    if source.trim().is_empty() || source.len() > 4000 {
        return Err(EngineError::invalid_input(
            "Supply bounded actual source evidence",
        ));
    }
    Ok(())
}
fn same_writing(left: &WuJenWriting, right: &WuJenWriting) -> bool {
    left.document
        .trim()
        .eq_ignore_ascii_case(right.document.trim())
        && left.spell.eq_ignore_ascii_case(&right.spell)
}
fn writing_key(prefix: &str, document: &str, spell: &str) -> String {
    let document = document.trim().to_ascii_lowercase();
    let spell = spell.to_ascii_lowercase();
    format!("{prefix}:{}:{document}:{spell}", document.len())
}
/// Timestamped failure history outranks a stale daily-resource marker.
/// Markers without a corresponding failure retain their legacy reset boundary.
pub(crate) fn writing_decipher_retry_blocked(d: &CharacterDraft, writing: &WuJenWriting) -> bool {
    let latest = d
        .class_play
        .arcane
        .wu_jen_writings
        .values()
        .filter(|other| same_writing(writing, other))
        .flat_map(|other| other.deciphering.iter())
        .filter(|attempt| !attempt.passed)
        .map(|attempt| attempt.seconds)
        .max();
    if let Some(seconds) = latest {
        return seconds / 86400 >= d.class_play.scene.encounter.seconds / 86400;
    }
    let key = writing_key(
        "wu_jen_decipher_failed_document",
        &writing.document,
        &writing.spell,
    );
    d.class_play
        .scene
        .resources
        .daily
        .get(&key)
        .copied()
        .unwrap_or(0)
        > 0
        || d.class_play
            .arcane
            .wu_jen_writings
            .iter()
            .any(|(id, other)| {
                same_writing(writing, other)
                    && d.class_play
                        .scene
                        .resources
                        .daily
                        .get(&format!("wu_jen_decipher_failed:{id}"))
                        .copied()
                        .unwrap_or(0)
                        > 0
            })
}
fn source_consumed(d: &CharacterDraft, writing: &WuJenWriting) -> bool {
    writing.scroll
        && crate::magic_domain::physical_scroll_consumed(&d.class_play, &writing.document)
}
pub(crate) fn capable(d: &CharacterDraft) -> EngineResult<()> {
    let actor = d.class_play.scene.actors.get("self").ok_or_else(|| {
        EngineError::missing_evidence("Register the actual reader before magical-writing work")
    })?;
    if d.level_in_class("Wu Jen") == 0
        || actor.dead
        || actor.unconscious
        || d.class_play.scene.encounter.rage.is_some()
        || [
            "unconscious",
            "paralyzed",
            "stunned",
            "dazed",
            "fascinated",
            "nauseated",
            "blinded",
            "blind",
        ]
        .iter()
        .any(|name| crate::combat::condition(&d.class_play, "self", name))
    {
        return Err(EngineError::rule_failure(
            "A capable Wu Jen with actual access to readable magical writing is required",
        ));
    }
    Ok(())
}
#[derive(Debug, Clone, Copy)]
pub struct WuJenWritingRegistration<'a> {
    pub id: &'a str,
    pub spell: &'a str,
    pub document: &'a str,
    pub scroll: bool,
    pub source: &'a str,
    pub actual_document: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct WuJenDecipherCheck<'a> {
    pub id: &'a str,
    pub die: Option<u32>,
    pub automatic: Option<&'a str>,
    pub threatened_or_distracted: bool,
    pub included_scroll_synergy: bool,
    pub requested_school_modifier: i32,
    pub included_school_modifier: bool,
    pub source: &'a str,
    pub actual_access: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct WuJenBorrowedBookCheck<'a> {
    pub id: &'a str,
    pub die: Option<u32>,
    pub threatened_or_distracted: bool,
    pub requested_school_modifier: i32,
    pub included_school_modifier: bool,
    pub source: &'a str,
    pub actual_preparation: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct WuJenSpellStudyCheck<'a> {
    pub id: &'a str,
    pub die: Option<u32>,
    pub threatened_or_distracted: bool,
    pub requested_school_modifier: i32,
    pub included_school_modifier: bool,
    pub source: &'a str,
    pub actual_day_study: bool,
}

impl Engine {
    pub fn register_wu_jen_writing(
        &self,
        d: &CharacterDraft,
        req: WuJenWritingRegistration<'_>,
    ) -> EngineResult<PlayResult> {
        let WuJenWritingRegistration {
            id,
            spell,
            document,
            scroll,
            source,
            actual_document,
        } = req;
        evidence(source)?;
        if d.level_in_class("Wu Jen") == 0
            || !actual_document
            || id.is_empty()
            || id.len() > 200
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
            || document.trim().is_empty()
            || document.len() > 1000
            || d.class_play.arcane.wu_jen_writings.contains_key(id)
        {
            return Err(EngineError::invalid_input(
                "Register one actual source document with a unique simple writing ID and source locator",
            ));
        }
        let spell = self
            .spell_catalog_checked(d, "Wu Jen")?
            .into_iter()
            .find(|entry| entry.spell.eq_ignore_ascii_case(spell.trim()) && !entry.prohibited)
            .ok_or_else(|| {
                EngineError::invalid_input("Select a sourced spell on the accessible Wu Jen list")
            })?;
        if scroll
            && d.class_play.arcane.wu_jen_writings.values().any(|other| {
                other.scroll
                    && other.document.trim().eq_ignore_ascii_case(document.trim())
                    && other.spell.eq_ignore_ascii_case(&spell.spell)
                    && other.scroll_consumed.is_some()
            })
        {
            return Err(EngineError::rule_failure(
                "This source document's scroll spell was already consumed; another writing ID cannot restore it",
            ));
        }
        if scroll && crate::magic_domain::physical_scroll_consumed(&d.class_play, document) {
            return Err(EngineError::rule_failure(
                "The shared physical scroll section was already consumed",
            ));
        }
        if d.class_play
            .arcane
            .magic_domain_scrolls
            .values()
            .any(|other| {
                crate::magic_domain::same_scroll_document(&other.document, document)
                    && (!scroll || !other.spell.eq_ignore_ascii_case(&spell.spell))
            })
        {
            return Err(EngineError::rule_failure(
                "This physical section has a conflicting registered scroll identity",
            ));
        }
        let aliases: Vec<_> = d
            .class_play
            .arcane
            .wu_jen_writings
            .values()
            .filter(|other| {
                other.document.trim().eq_ignore_ascii_case(document.trim())
                    && other.spell.eq_ignore_ascii_case(&spell.spell)
            })
            .collect();
        if aliases
            .iter()
            .any(|other| other.scroll != scroll || other.level != spell.level)
        {
            return Err(EngineError::rule_failure(
                "One physical writing cannot change its scroll classification or spell level through another registration",
            ));
        }
        let deciphered = aliases.iter().any(|other| other.deciphered)
            || scroll && crate::magic_domain::physical_scroll_readable(&d.class_play, document);
        let deciphering = aliases
            .iter()
            .find(|other| other.deciphered)
            .map_or_else(Vec::new, |other| other.deciphering.clone());
        let mut state = d.class_play.clone();
        state.arcane.wu_jen_writings.insert(
            id.into(),
            WuJenWriting {
                spell: spell.spell,
                level: spell.level,
                document: document.trim().into(),
                source: source.trim().into(),
                scroll,
                deciphered,
                deciphering,
                studies: Vec::new(),
                inscriptions: Vec::new(),
                scroll_consumed: None,
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Magical writing {id} registered. No deciphering, spell knowledge, preparations, source scroll consumption or ownership is granted. Source: {source}")])
    }
    pub fn decipher_wu_jen_writing(
        &self,
        d: &CharacterDraft,
        id: &str,
        die: Option<u32>,
        automatic: Option<&str>,
        source: &str,
        actual_access: bool,
    ) -> EngineResult<PlayResult> {
        if automatic.is_none() && die.is_none() {
            return Err(EngineError::invalid_input(
                "Supply a deciphering d20 or explicitly select the take-10 operation",
            ));
        }
        self.decipher_wu_jen_writing_check(
            d,
            WuJenDecipherCheck {
                id,
                die,
                automatic,
                threatened_or_distracted: true,
                included_scroll_synergy: false,
                requested_school_modifier: 0,
                included_school_modifier: false,
                source,
                actual_access,
            },
        )
    }
    pub fn decipher_wu_jen_writing_check(
        &self,
        d: &CharacterDraft,
        req: WuJenDecipherCheck<'_>,
    ) -> EngineResult<PlayResult> {
        let WuJenDecipherCheck {
            id,
            die,
            automatic,
            threatened_or_distracted,
            included_scroll_synergy,
            requested_school_modifier,
            included_school_modifier,
            source,
            actual_access,
        } = req;
        capable(d)?;
        evidence(source)?;
        let writing = d
            .class_play
            .arcane
            .wu_jen_writings
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown magical writing"))?;
        if source_consumed(d, writing) {
            return Err(EngineError::rule_failure(
                "This physical source scroll spell has already been consumed by successful copying",
            ));
        }
        if actual_access
            && !writing.deciphered
            && writing.scroll
            && crate::magic_domain::physical_scroll_readable(&d.class_play, &writing.document)
        {
            let mut state = d.class_play.clone();
            crate::magic_domain::share_scroll_deciphering(
                &mut state,
                &writing.document,
                "previously_deciphered",
                source,
            );
            return crate::primitives::sla::finish_checked(state,true,vec![format!("Writing {id} inherits its already-deciphered physical section; no new check or reading action, learning or consumption. Source: {source}")]);
        }
        if !actual_access || writing.deciphered {
            return Err(EngineError::rule_failure(
                "Require actual access to a writing not already deciphered",
            ));
        }
        if automatic.is_some() && (requested_school_modifier != 0 || included_school_modifier) {
            return Err(EngineError::invalid_input(
                "Automatic deciphering does not use a specialist check modifier or inclusion declaration",
            ));
        }
        let school_modifier = if automatic.is_some() {
            0
        } else {
            self.spellcraft_school_adjustment(
                d,
                &writing.spell,
                requested_school_modifier,
                included_school_modifier,
            )?
        };
        if included_scroll_synergy
            && (!writing.scroll
                || automatic.is_some()
                || self
                    .scroll_decipher_synergy(d)
                    .map_err(EngineError::from_legacy)?
                    == 0)
        {
            return Err(EngineError::rule_failure(
                "Previously included scroll synergy requires a scroll Spellcraft check and five actual Use Magic Device ranks",
            ));
        }
        let (total, passed, method) = if let Some(method) = automatic {
            if die.is_some() || !matches!(method, "read_magic" | "creator_assistance") {
                return Err(EngineError::invalid_input(
                    "Use actual Read Magic or the writing creator's assistance without a simultaneous skill roll",
                ));
            }
            (None, true, method.to_string())
        } else {
            if writing.scroll
                && crate::magic_domain::scroll_decipher_failed_today(
                    &d.class_play,
                    &writing.document,
                )
                || writing_decipher_retry_blocked(d, writing)
            {
                return Err(EngineError::rule_failure(
                    "Deciphering this writing failed today; another Spellcraft attempt must wait until the next actual day",
                ));
            }
            let distracted = threatened_or_distracted
                || d.class_play
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .is_some_and(|turn| turn.own_turn_open);
            let total = self
                .skill_check_total(d, "Spellcraft", die, distracted)
                .map_err(EngineError::from_legacy)?
                + if writing.scroll && !included_scroll_synergy {
                    i64::from(
                        self.scroll_decipher_synergy(d)
                            .map_err(EngineError::from_legacy)?,
                    )
                } else {
                    0
                }
                + i64::from(school_modifier);
            let method = if die.is_none() {
                "spellcraft_take_ten"
            } else {
                "spellcraft"
            };
            (
                Some(total),
                total >= i64::from(20 + writing.level),
                method.into(),
            )
        };
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        // Failure is persisted below with its actual time, not as a rest-reset resource.
        let result=WritingDecipherResult {seconds:now,total,passed,method:method.clone(),source:format!("{}; scroll synergy previously included: {}; specialist adjustment: {}; specialist adjustment previously included: {}",source.trim(),included_scroll_synergy,school_modifier,included_school_modifier)};
        for (alias, other) in state.arcane.wu_jen_writings.iter_mut() {
            if same_writing(writing, other) && (passed || alias == id) {
                other.deciphered = passed;
                other.deciphering.push(result.clone());
            }
        }
        if passed && writing.scroll {
            crate::magic_domain::share_scroll_deciphering(
                &mut state,
                &writing.document,
                &method,
                source,
            );
        }
        if automatic.is_none() {
            crate::reactive_actions::spend_full_round_action(&mut state)
                .map_err(EngineError::from_legacy)?;
        }
        crate::primitives::sla::finish_checked(state,passed,vec![format!("Writing {id}: deciphered {passed}, method {method}, Spellcraft total {total:?}. Automatic methods record an externally resolved actual effect/assistance; no Read Magic casting or cost is invented. A deciphered writing never needs this check again. Source: {source}")])
    }
    /// Resolve a fresh check for one additional preparation, never permanent access.
    pub fn prepare_wu_jen_from_borrowed_book(
        &self,
        d: &CharacterDraft,
        id: &str,
        die: u32,
        source: &str,
        actual_preparation: bool,
    ) -> EngineResult<CharacterDraft> {
        self.prepare_wu_jen_from_borrowed_book_check(
            d,
            WuJenBorrowedBookCheck {
                id,
                die: Some(die),
                threatened_or_distracted: true,
                requested_school_modifier: 0,
                included_school_modifier: false,
                source,
                actual_preparation,
            },
        )
    }
    pub fn prepare_wu_jen_from_borrowed_book_check(
        &self,
        d: &CharacterDraft,
        req: WuJenBorrowedBookCheck<'_>,
    ) -> EngineResult<CharacterDraft> {
        let WuJenBorrowedBookCheck {
            id,
            die,
            threatened_or_distracted,
            requested_school_modifier,
            included_school_modifier,
            source,
            actual_preparation,
        } = req;
        capable(d)?;
        evidence(source)?;
        let writing = d
            .class_play
            .arcane
            .wu_jen_writings
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown borrowed writing"))?;
        if !actual_preparation || writing.scroll || !writing.deciphered {
            return Err(EngineError::rule_failure(
                "Confirm actual preparation time, rest, readable borrowed-book access and a deciphered non-scroll source; supply a Spellcraft d20",
            ));
        }
        if !d.spells.iter().any(|spell| {
            spell.name.eq_ignore_ascii_case(&writing.spell)
                && spell.level == writing.level
                && spell
                    .class_id
                    .as_deref()
                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
                && spell.book.as_deref().is_some_and(|book| {
                    !book.trim().is_empty() && !book.eq_ignore_ascii_case("Daily preparation")
                })
        }) {
            return Err(EngineError::rule_failure(
                "Borrowed-book preparation requires this spell already known and recorded in an own spellbook",
            ));
        }
        let key = writing_key(
            "wu_jen_borrow_failed_document",
            &writing.document,
            &writing.spell,
        );
        let legacy_key = format!(
            "wu_jen_borrow_failed:{}:{}",
            writing.document.trim().to_ascii_lowercase(),
            writing.spell.to_ascii_lowercase()
        );
        let latest_failure = d
            .class_play
            .arcane
            .wu_jen_borrowed_preparations
            .iter()
            .filter(|attempt| {
                !attempt.passed
                    && attempt
                        .document
                        .trim()
                        .eq_ignore_ascii_case(writing.document.trim())
                    && attempt.spell.eq_ignore_ascii_case(&writing.spell)
            })
            .map(|attempt| attempt.seconds)
            .max();
        let blocked = if let Some(seconds) = latest_failure {
            seconds / 86400 >= d.class_play.scene.encounter.seconds / 86400
        } else {
            d.class_play
                .scene
                .resources
                .daily
                .get(&key)
                .copied()
                .unwrap_or(0)
                > 0
                || d.class_play
                    .scene
                    .resources
                    .daily
                    .get(&legacy_key)
                    .copied()
                    .unwrap_or(0)
                    > 0
        };
        if blocked {
            return Err(EngineError::rule_failure(
                "Preparation from this physical book failed today; wait until the next actual encounter-clock day before another attempt from this source",
            ));
        }
        let copies = d
            .prepared_copies("Wu Jen", &writing.spell)
            .map_err(EngineError::from_legacy)?
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Preparation count overflow"))?;
        // Check capacity, ability and expenditure before rolling; failure must not
        // become a way to bypass an illegal preparation attempt.
        let candidate =
            self.prepare_spell_from_source(d, "Wu Jen", &writing.spell, copies, true)?;
        let school_modifier = self.spellcraft_school_adjustment(
            d,
            &writing.spell,
            requested_school_modifier,
            included_school_modifier,
        )?;
        let distracted = threatened_or_distracted
            || d.class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| turn.own_turn_open);
        let total = self
            .skill_check_total(d, "Spellcraft", die, distracted)
            .map_err(EngineError::from_legacy)?
            + i64::from(school_modifier);
        let dc = 15 + writing.level;
        let passed = total >= i64::from(dc);
        let mut updated = if passed { candidate } else { d.clone() };
        // This check's retry restriction follows actual days, not spell recovery.
        updated.class_play.arcane.wu_jen_borrowed_preparations.push(
            pcgen_core::magic::BorrowedBookPreparation {
                writing: id.into(),
                document: writing.document.clone(),
                spell: writing.spell.clone(),
                seconds: d.class_play.scene.encounter.seconds,
                total,
                dc,
                passed,
                source: source.trim().into(),
                die,
                take_ten: die.is_none(),
                threatened_or_distracted: distracted,
                school_modifier,
                included_school_modifier,
            },
        );
        // The preparation helper has already advanced the successful revision.
        if !passed {
            updated.class_play =
                crate::primitives::sla::finish_checked(updated.class_play, false, Vec::new())?
                    .state;
        }
        Ok(updated)
    }
    pub fn begin_wu_jen_spell_study(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
        actual_access: bool,
    ) -> EngineResult<PlayResult> {
        capable(d)?;
        evidence(source)?;
        let writing = d
            .class_play
            .arcane
            .wu_jen_writings
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown magical writing"))?;
        if source_consumed(d, writing) {
            return Err(EngineError::rule_failure(
                "This physical source scroll spell has already been consumed by successful copying",
            ));
        }
        if !actual_access
            || !writing.deciphered
            || writing.studies.iter().any(|study| {
                study
                    .result
                    .as_ref()
                    .is_some_and(|result| result.understood)
            })
        {
            return Err(EngineError::rule_failure(
                "Require actual access to deciphered writing whose spell is not already understood from this source",
            ));
        }
        if crate::spellbook_reconstruction::work_active(d) {
            return Err(EngineError::rule_failure(
                "Finish or abandon ongoing study/inscription before beginning another study day",
            ));
        }
        let current = self
            .actual_skill_ranks(d, "Spellcraft")
            .map_err(EngineError::from_legacy)?;
        let failed = d
            .class_play
            .arcane
            .wu_jen_writings
            .values()
            .filter(|other| other.spell.eq_ignore_ascii_case(&writing.spell))
            .flat_map(|other| other.studies.iter())
            .filter_map(|study| study.result.as_ref())
            .filter(|result| !result.understood)
            .map(|result| result.ranks)
            .fold(None, |highest: Option<f64>, rank| {
                Some(highest.map_or(rank, |old| old.max(rank)))
            });
        if failed.is_some_and(|failed| current < failed + 1.0) {
            return Err(EngineError::rule_failure(
                "Learning this spell previously failed; gain another actual Spellcraft rank before attempting it from any source",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if snapshot.stats.get("INT").copied().unwrap_or(0) < 10 + writing.level as i32 {
            return Err(EngineError::rule_failure(
                "Learning this Wu Jen spell requires sufficient current Intelligence",
            ));
        }
        let mut state = d.class_play.clone();
        let started = state.scene.encounter.seconds;
        let ready = started
            .checked_add(86400)
            .ok_or_else(|| EngineError::overflow("Spell study day overflow"))?;
        state
            .arcane
            .wu_jen_writings
            .get_mut(id)
            .ok_or_else(|| EngineError::rule_failure("Writing disappeared"))?
            .studies
            .push(SpellbookStudy {
                started,
                ready,
                ranks: current,
                result: None,
                abandoned: None,
            });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Writing {id}: study day begun at {started}; comprehension check available at {ready} after actual study. No new spell, prepared copy, ink cost or source consumption. Source: {source}")])
    }
    pub fn complete_wu_jen_spell_study(
        &self,
        d: &CharacterDraft,
        id: &str,
        die: u32,
        source: &str,
        actual_day_study: bool,
    ) -> EngineResult<PlayResult> {
        self.complete_wu_jen_spell_study_check(
            d,
            WuJenSpellStudyCheck {
                id,
                die: Some(die),
                threatened_or_distracted: true,
                requested_school_modifier: 0,
                included_school_modifier: false,
                source,
                actual_day_study,
            },
        )
    }
    pub fn complete_wu_jen_spell_study_check(
        &self,
        d: &CharacterDraft,
        req: WuJenSpellStudyCheck<'_>,
    ) -> EngineResult<PlayResult> {
        let WuJenSpellStudyCheck {
            id,
            die,
            threatened_or_distracted,
            requested_school_modifier,
            included_school_modifier,
            source,
            actual_day_study,
        } = req;
        capable(d)?;
        evidence(source)?;
        let writing = d
            .class_play
            .arcane
            .wu_jen_writings
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown magical writing"))?;
        if source_consumed(d, writing) {
            return Err(EngineError::rule_failure(
                "This physical source scroll spell has already been consumed by successful copying",
            ));
        }
        let study = writing
            .studies
            .last()
            .filter(|study| study.result.is_none() && study.abandoned.is_none())
            .ok_or_else(|| EngineError::rule_failure("No ongoing study for this source"))?;
        if !actual_day_study || d.class_play.scene.encounter.seconds < study.ready {
            return Err(EngineError::rule_failure(
                "Complete the actual study day before supplying one valid comprehension Spellcraft d20",
            ));
        }
        let current = self
            .actual_skill_ranks(d, "Spellcraft")
            .map_err(EngineError::from_legacy)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if snapshot.stats.get("INT").copied().unwrap_or(0) < 10 + writing.level as i32 {
            return Err(EngineError::rule_failure(
                "Understanding this Wu Jen spell still requires sufficient current Intelligence",
            ));
        }
        if !self
            .spell_catalog_checked(d, "Wu Jen")?
            .iter()
            .any(|spell| {
                spell.spell.eq_ignore_ascii_case(&writing.spell)
                    && spell.level == writing.level
                    && !spell.prohibited
            })
        {
            return Err(EngineError::rule_failure(
                "The studied spell must still match an accessible nonprohibited Wu Jen definition",
            ));
        }
        let failed = d
            .class_play
            .arcane
            .wu_jen_writings
            .values()
            .filter(|other| other.spell.eq_ignore_ascii_case(&writing.spell))
            .flat_map(|other| other.studies.iter())
            .filter_map(|study| study.result.as_ref())
            .filter(|result| !result.understood)
            .map(|result| result.ranks)
            .fold(None, |highest: Option<f64>, rank| {
                Some(highest.map_or(rank, |old| old.max(rank)))
            });
        if failed.is_some_and(|rank| current < rank + 1.0) {
            return Err(EngineError::rule_failure(
                "Actual Spellcraft ranks must still satisfy the prior failed-learning retry requirement at completion",
            ));
        }
        let school_modifier = self.spellcraft_school_adjustment(
            d,
            &writing.spell,
            requested_school_modifier,
            included_school_modifier,
        )?;
        let distracted = threatened_or_distracted
            || d.class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| turn.own_turn_open);
        let dc = 15 + writing.level;
        let total = self
            .skill_check_total(d, "Spellcraft", die, distracted)
            .map_err(EngineError::from_legacy)?
            + i64::from(school_modifier);
        let understood = total >= i64::from(dc);
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        state
            .arcane
            .wu_jen_writings
            .get_mut(id)
            .ok_or_else(|| EngineError::rule_failure("Writing disappeared"))?
            .studies
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Study disappeared"))?
            .result = Some(SpellbookStudyResult {
            seconds: now,
            total,
            dc,
            understood,
            ranks: current,
            source: source.trim().into(),
            die,
            take_ten: die.is_none(),
            threatened_or_distracted: distracted,
            school_modifier,
            included_school_modifier,
        });
        crate::primitives::sla::finish_checked(state,understood,vec![format!("Writing {id}: comprehension Spellcraft {total} vs DC {dc}, understood {understood}. Failure blocks attempts to learn this spell from any source until another actual rank is gained. Understanding is not inscription: no spellbook entry or preparation added and no source scroll consumed. Source: {source}")])
    }
    pub fn abandon_wu_jen_spell_study(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        evidence(source)?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let study = state
            .arcane
            .wu_jen_writings
            .get_mut(id)
            .and_then(|writing| writing.studies.last_mut())
            .filter(|study| study.result.is_none() && study.abandoned.is_none())
            .ok_or_else(|| EngineError::rule_failure("No ongoing source study to abandon"))?;
        study.abandoned = Some((now, source.trim().into()));
        crate::primitives::sla::finish_checked(state,true,vec![format!("Study of {id} abandoned at {now}; no failed skill check, extra-rank retry restriction, new knowledge or material cost is invented. A later study starts a new actual day. Source: {source}")])
    }
    pub fn supply_spellbook_ink(
        &self,
        d: &CharacterDraft,
        event: &str,
        pages: u32,
        source: &str,
        actual_materials: bool,
    ) -> EngineResult<PlayResult> {
        evidence(source)?;
        if !actual_materials
            || pages == 0
            || pages > 1000000
            || event.is_empty()
            || event.len() > 200
            || !event
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
            || d.class_play.arcane.spellbook_ink.events.contains_key(event)
        {
            return Err(EngineError::invalid_input(
                "Record actual standard writing materials once under a unique supply event; page units must be positive",
            ));
        }
        let mut state = d.class_play.clone();
        let value = state
            .arcane
            .spellbook_ink
            .available_value_cp()
            .checked_add(u64::from(pages) * 10000)
            .ok_or_else(|| EngineError::overflow("Writing-material inventory overflow"))?;
        state.arcane.spellbook_ink.set_available_value_cp(value);
        state.arcane.spellbook_ink.events.insert(
            event.into(),
            pcgen_core::magic::SpellbookInkEvent {
                available_change_cp: None,
                consumed_cp: None,
                seconds: state.scene.encounter.seconds,
                available_change: i64::from(pages),
                consumed_pages: 0,
                source: source.trim().into(),
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Actual standard spellbook materials supplied for {pages} pages (ordinary value {} gp). This records existing/prepaid materials, not free ink or an automatic gold debit. Source: {source}",u64::from(pages)*100)])
    }
    pub fn supply_spellbook_material_value(
        &self,
        d: &CharacterDraft,
        event: &str,
        value_cp: u64,
        source: &str,
        actual_materials: bool,
    ) -> EngineResult<PlayResult> {
        evidence(source)?;
        if !actual_materials
            || value_cp == 0
            || value_cp > 100000000000
            || event.is_empty()
            || event.len() > 200
            || !event
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
            || d.class_play.arcane.spellbook_ink.events.contains_key(event)
        {
            return Err(EngineError::invalid_input(
                "Record bounded actual material value once under a unique supply identity",
            ));
        }
        let mut state = d.class_play.clone();
        let balance = state
            .arcane
            .spellbook_ink
            .available_value_cp()
            .checked_add(value_cp)
            .ok_or_else(|| EngineError::overflow("Material inventory overflow"))?;
        state.arcane.spellbook_ink.set_available_value_cp(balance);
        state.arcane.spellbook_ink.events.insert(
            event.into(),
            pcgen_core::magic::SpellbookInkEvent {
                seconds: state.scene.encounter.seconds,
                available_change: 0,
                consumed_pages: 0,
                source: source.trim().into(),
                available_change_cp: Some(
                    i64::try_from(value_cp)
                        .map_err(|_| EngineError::overflow("Material value overflow"))?,
                ),
                consumed_cp: Some(0),
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Actual writing materials worth {}.{:02} gp supplied once. This is usable material value, not coin or an automatic payment. Source: {source}",value_cp/100,value_cp%100)])
    }
    pub fn begin_wu_jen_inscription(
        &self,
        d: &CharacterDraft,
        id: &str,
        book: &str,
        source: &str,
        actual_access: bool,
    ) -> EngineResult<PlayResult> {
        capable(d)?;
        evidence(source)?;
        let writing = d
            .class_play
            .arcane
            .wu_jen_writings
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown magical writing"))?;
        if source_consumed(d, writing) {
            return Err(EngineError::rule_failure(
                "This physical source scroll spell has already been consumed by successful copying",
            ));
        }
        if !actual_access
            || !writing.deciphered
            || !writing.studies.iter().any(|study| {
                study
                    .result
                    .as_ref()
                    .is_some_and(|result| result.understood)
            })
        {
            return Err(EngineError::rule_failure(
                "Require actual source/receiving-book access and successful native comprehension before inscription",
            ));
        }
        if d.spells.iter().any(|spell| {
            spell.name.eq_ignore_ascii_case(&writing.spell)
                && spell
                    .class_id
                    .as_deref()
                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
        }) {
            return Err(EngineError::rule_failure(
                "Existing known-spell/book duplication or replacement requires its separate reduced-cost procedure",
            ));
        }
        if crate::spellbook_reconstruction::work_active(d) {
            return Err(EngineError::rule_failure(
                "Finish or abandon the ongoing study/inscription before starting another",
            ));
        }
        let book = book.trim();
        let (used, capacity) = self.wu_jen_book_space(d, book)?;
        if d.class_play
            .arcane
            .wu_jen_book_access
            .get(&book.to_ascii_lowercase())
            .is_some_and(|record| !record.available)
        {
            return Err(EngineError::missing_evidence(
                "Record actual access to the receiving book before inscription",
            ));
        }
        let pages = writing.level.max(1);
        if used.checked_add(pages).is_none_or(|total| total > capacity) {
            return Err(EngineError::rule_failure(
                "The receiving physical book has insufficient unreserved pages",
            ));
        }
        if d.class_play.arcane.spellbook_ink.available_value_cp() < u64::from(pages) * 10000 {
            return Err(EngineError::rule_failure(
                "Supply the actual standard writing materials before reserving them for inscription",
            ));
        }
        let mut state = d.class_play.clone();
        let started = state.scene.encounter.seconds;
        let ready = started
            .checked_add(86400)
            .ok_or_else(|| EngineError::overflow("Inscription time overflow"))?;
        let index = writing.inscriptions.len();
        let event = format!("reserve:{id}:{index}");
        if state.arcane.spellbook_ink.events.contains_key(&event) {
            return Err(EngineError::rule_failure(
                "Inscription reservation already exists",
            ));
        }
        let remaining_cp =
            state.arcane.spellbook_ink.available_value_cp() - u64::from(pages) * 10000;
        state
            .arcane
            .spellbook_ink
            .set_available_value_cp(remaining_cp);
        state.arcane.spellbook_ink.events.insert(
            event,
            pcgen_core::magic::SpellbookInkEvent {
                available_change_cp: None,
                consumed_cp: None,
                seconds: started,
                available_change: -i64::from(pages),
                consumed_pages: 0,
                source: source.trim().into(),
            },
        );
        state
            .arcane
            .wu_jen_writings
            .get_mut(id)
            .ok_or_else(|| EngineError::rule_failure("Writing disappeared"))?
            .inscriptions
            .push(pcgen_core::magic::SpellbookInscription {
                book: book.into(),
                started,
                ready,
                pages,
                reserved_material_pages: pages,
                source: source.trim().into(),
                completed: None,
                abandoned: None,
                completed_character_level: None,
                completed_source: None,
                copied_spell: None,
                reserved_material_cp: Some(u64::from(pages) * 10000),
                abandoned_consumed_cp: None,
            });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Inscription {id}/{index} started: {pages} book pages and material page-units reserved; ordinary material value {} gp; ready at {ready} after a separate actual 24-hour writing period. No spell entry, preparation or source-scroll consumption yet. Source: {source}",u64::from(pages)*100)])
    }
    pub fn abandon_wu_jen_inscription(
        &self,
        d: &CharacterDraft,
        id: &str,
        consumed_pages: u32,
        spoiled_book_pages: u32,
        source: &str,
        actual_consumption: bool,
    ) -> EngineResult<PlayResult> {
        self.abandon_wu_jen_inscription_value(
            d,
            id,
            u64::from(consumed_pages) * 10000,
            spoiled_book_pages,
            source,
            actual_consumption,
        )
    }
    pub fn abandon_wu_jen_inscription_value(
        &self,
        d: &CharacterDraft,
        id: &str,
        consumed_cp: u64,
        spoiled_book_pages: u32,
        source: &str,
        actual_consumption: bool,
    ) -> EngineResult<PlayResult> {
        evidence(source)?;
        if !actual_consumption {
            return Err(EngineError::invalid_input(
                "Record actual materials already consumed before abandoning inscription",
            ));
        }
        let writing = d
            .class_play
            .arcane
            .wu_jen_writings
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown writing"))?;
        let index = writing
            .inscriptions
            .len()
            .checked_sub(1)
            .ok_or_else(|| EngineError::rule_failure("No inscription"))?;
        let copy = writing
            .inscriptions
            .last()
            .filter(|copy| copy.completed.is_none() && copy.abandoned.is_none())
            .ok_or_else(|| EngineError::rule_failure("No ongoing inscription"))?;
        if consumed_cp > copy.reserved_material_value_cp() || spoiled_book_pages > copy.pages {
            return Err(EngineError::invalid_input(
                "Actual material/page loss exceeds the reservation",
            ));
        }
        let reservation = d
            .class_play
            .arcane
            .spellbook_ink
            .events
            .get(&format!("reserve:{id}:{index}"))
            .ok_or_else(|| {
                EngineError::missing_evidence("Actual material reservation is missing")
            })?;
        if reservation.delta_value_cp()
            != Some(
                -i64::try_from(copy.reserved_material_value_cp())
                    .map_err(|_| EngineError::overflow("Material value overflow"))?,
            )
        {
            return Err(EngineError::rule_failure(
                "Material reservation does not match this inscription",
            ));
        }
        let unused = copy.reserved_material_value_cp() - consumed_cp;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let balance = state
            .arcane
            .spellbook_ink
            .available_value_cp()
            .checked_add(unused)
            .ok_or_else(|| EngineError::overflow("Material refund overflow"))?;
        state.arcane.spellbook_ink.set_available_value_cp(balance);
        state.arcane.spellbook_ink.events.insert(
            format!("abandon:{id}:{index}"),
            pcgen_core::magic::SpellbookInkEvent {
                available_change_cp: Some(
                    i64::try_from(unused)
                        .map_err(|_| EngineError::overflow("Material value overflow"))?,
                ),
                consumed_cp: Some(consumed_cp),
                seconds: now,
                available_change: 0,
                consumed_pages: 0,
                source: source.trim().into(),
            },
        );
        let copy = state
            .arcane
            .wu_jen_writings
            .get_mut(id)
            .ok_or_else(|| EngineError::rule_failure("Writing disappeared"))?
            .inscriptions
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Inscription disappeared"))?;
        copy.abandoned = Some((now, source.trim().into(), 0, spoiled_book_pages));
        copy.abandoned_consumed_cp = Some(consumed_cp);
        crate::primitives::sla::finish_checked(state,true,vec![format!("Inscription {id}/{index} abandoned: actual materials worth {}.{:02} gp consumed; {}.{:02} gp of unused materials returned. {spoiled_book_pages} actual spoiled pages remain occupied. No spell learned or source scroll consumed. Source: {source}",consumed_cp/100,consumed_cp%100,unused/100,unused%100)])
    }
    fn validate_wu_jen_inscription_completion(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
        actual_writing_and_access: bool,
    ) -> EngineResult<(
        usize,
        pcgen_core::magic::SpellbookInscription,
        pcgen_core::DraftSpell,
    )> {
        capable(d)?;
        evidence(source)?;
        let writing = d
            .class_play
            .arcane
            .wu_jen_writings
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown magical writing"))?;
        if source_consumed(d, writing) {
            return Err(EngineError::rule_failure(
                "This physical source scroll spell was already consumed",
            ));
        }
        let index = writing
            .inscriptions
            .len()
            .checked_sub(1)
            .ok_or_else(|| EngineError::rule_failure("No inscription"))?;
        let copy = writing
            .inscriptions
            .last()
            .filter(|copy| copy.completed.is_none() && copy.abandoned.is_none())
            .ok_or_else(|| EngineError::rule_failure("No ongoing inscription"))?;
        let now = d.class_play.scene.encounter.seconds;
        if !actual_writing_and_access || now < copy.ready {
            return Err(EngineError::rule_failure(
                "Complete the separate actual 24-hour inscription with source and receiving-book access first",
            ));
        }
        let understood = writing
            .studies
            .iter()
            .filter_map(|study| study.result.as_ref())
            .any(|result| {
                result.understood
                    && result.dc == 15 + writing.level
                    && result.total >= i64::from(result.dc)
                    && result.seconds <= copy.started
            });
        if !writing.deciphered
            || !understood
            || copy.ready
                != copy
                    .started
                    .checked_add(86400)
                    .ok_or_else(|| EngineError::overflow("Inscription time overflow"))?
            || copy.pages != writing.level.max(1)
            || copy.reserved_material_value_cp() != u64::from(copy.pages) * 10000
        {
            return Err(EngineError::rule_failure(
                "Inscription does not match its successful prior comprehension, duration or material/page requirement",
            ));
        }
        let spell = self
            .spell_catalog_checked(d, "Wu Jen")?
            .into_iter()
            .find(|spell| {
                spell.spell.eq_ignore_ascii_case(&writing.spell)
                    && spell.level == writing.level
                    && !spell.prohibited
            })
            .ok_or_else(|| {
                EngineError::rule_data(
                    "The sourced spell no longer matches the native Wu Jen spell definition",
                )
            })?;
        if d.spells.iter().any(|known| {
            known.name.eq_ignore_ascii_case(&spell.spell)
                && known
                    .class_id
                    .as_deref()
                    .is_some_and(|class| class.eq_ignore_ascii_case("Wu Jen"))
        }) {
            return Err(EngineError::needs_ruling(
                "This new spell is already recorded; reconcile the duplicate without automatically consuming or refunding the pending work",
            ));
        }
        let (used, capacity) = self.wu_jen_book_space(d, &copy.book)?;
        if used > capacity
            || d.class_play
                .arcane
                .wu_jen_book_access
                .get(&copy.book.to_ascii_lowercase())
                .is_some_and(|record| !record.available)
        {
            return Err(EngineError::rule_failure(
                "Restore actual receiving-book access and valid physical capacity before completion",
            ));
        }
        let reservation = d
            .class_play
            .arcane
            .spellbook_ink
            .events
            .get(&format!("reserve:{id}:{index}"))
            .ok_or_else(|| {
                EngineError::missing_evidence("Actual material reservation is missing")
            })?;
        if reservation.delta_value_cp()
            != Some(
                -i64::try_from(copy.reserved_material_value_cp())
                    .map_err(|_| EngineError::overflow("Material value overflow"))?,
            )
            || reservation.consumed_value_cp() != 0
            || reservation.seconds != copy.started
            || d.class_play
                .arcane
                .spellbook_ink
                .events
                .contains_key(&format!("consume:{id}:{index}"))
        {
            return Err(EngineError::rule_failure(
                "Material reservation is stale, mismatched or already consumed",
            ));
        }
        let entry = pcgen_core::DraftSpell {
            name: spell.spell,
            level: spell.level,
            class_id: Some("Wu Jen".into()),
            times_memorized: 0,
            book: Some(copy.book.clone()),
        };
        Ok((index, copy.clone(), entry))
    }
    pub fn complete_wu_jen_inscription(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
        actual_writing_and_access: bool,
    ) -> EngineResult<CharacterDraft> {
        let (index, copy, entry) =
            self.validate_wu_jen_inscription_completion(d, id, source, actual_writing_and_access)?;
        let writing = d
            .class_play
            .arcane
            .wu_jen_writings
            .get(id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown magical writing"))?;
        let now = d.class_play.scene.encounter.seconds;
        let mut updated = d.clone();
        updated.class_play.arcane.spellbook_ink.events.insert(
            format!("consume:{id}:{index}"),
            pcgen_core::magic::SpellbookInkEvent {
                available_change_cp: Some(0),
                consumed_cp: Some(copy.reserved_material_value_cp()),
                seconds: now,
                available_change: 0,
                consumed_pages: 0,
                source: source.trim().into(),
            },
        );
        let record = updated
            .class_play
            .arcane
            .wu_jen_writings
            .get_mut(id)
            .ok_or_else(|| EngineError::rule_failure("Writing disappeared"))?
            .inscriptions
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Inscription disappeared"))?;
        record.completed = Some(now);
        record.completed_character_level = Some(d.total_level());
        record.completed_source = Some(source.trim().into());
        record.copied_spell = Some(entry.clone());
        if writing.scroll {
            for scroll in updated
                .class_play
                .arcane
                .magic_domain_scrolls
                .values_mut()
                .filter(|scroll| {
                    crate::magic_domain::same_scroll_document(&scroll.document, &writing.document)
                })
            {
                scroll.consumed = true;
            }
            for other in updated
                .class_play
                .arcane
                .wu_jen_writings
                .values_mut()
                .filter(|other| {
                    other.scroll
                        && other
                            .document
                            .trim()
                            .eq_ignore_ascii_case(writing.document.trim())
                        && other.spell.eq_ignore_ascii_case(&writing.spell)
                })
            {
                other.scroll_consumed = Some((now, source.trim().into()));
            }
        }
        updated
            .class_play
            .arcane
            .wu_jen_book_access
            .entry(copy.book.to_ascii_lowercase())
            .or_insert(pcgen_core::magic::WuJenBookAccess {
                available: true,
                source: source.trim().into(),
                seconds: now,
                capacity: None,
            });
        if let Some(history) = updated.build_history.as_mut() {
            if history.recorded_through < d.total_level() {
                return Err(EngineError::missing_evidence(
                    "Record history through the current character level before adding this actual copied spell",
                ));
            }
            let event_index = history
                .events
                .partition_point(|event| event.level <= d.total_level());
            history.events.insert(
                event_index,
                pcgen_core::build::BuildEvent {
                    level: d.total_level(),
                    action: pcgen_core::build::Acquisition::WuJenCopiedSpell {
                        writing: id.into(),
                        inscription: u32::try_from(index)
                            .map_err(|_| EngineError::overflow("Inscription index overflow"))?,
                        spell: entry,
                    },
                },
            );
            updated
                .refresh_build_projection()
                .map_err(EngineError::from_legacy)?;
            self.require_wu_jen_native_acquisitions(&updated)?;
        } else {
            updated.spells.push(entry);
        }
        updated.class_play =
            crate::primitives::sla::finish_checked(updated.class_play, true, Vec::new())?.state;
        Ok(updated)
    }
    pub(crate) fn require_wu_jen_copy_event(
        &self,
        d: &CharacterDraft,
        id: &str,
        index: u32,
        spell: &pcgen_core::DraftSpell,
        level: u32,
    ) -> EngineResult<()> {
        let writing = d.class_play.arcane.wu_jen_writings.get(id).ok_or_else(|| {
            EngineError::missing_evidence(
                "Copied-spell acquisition lacks its actual source writing",
            )
        })?;
        let copy = writing.inscriptions.get(index as usize).ok_or_else(|| {
            EngineError::missing_evidence("Copied-spell acquisition lacks its actual inscription")
        })?;
        let completed = copy.completed.ok_or_else(|| {
            EngineError::rule_failure("Copied-spell acquisition precedes inscription completion")
        })?;
        let understood = writing.deciphered
            && writing.studies.iter().any(|study| {
                study.ready == study.started.saturating_add(86400)
                    && study.abandoned.is_none()
                    && study.result.as_ref().is_some_and(|result| {
                        result.understood
                            && result.dc == 15 + writing.level
                            && result.total >= i64::from(result.dc)
                            && study.ready <= result.seconds
                            && result.seconds <= copy.started
                    })
            });
        if !understood
            || copy.abandoned.is_some()
            || completed < copy.ready
            || copy.ready
                != copy
                    .started
                    .checked_add(86400)
                    .ok_or_else(|| EngineError::overflow("Inscription duration overflow"))?
            || copy.completed_character_level != Some(level)
            || copy.copied_spell.as_ref() != Some(spell)
            || !spell.name.eq_ignore_ascii_case(&writing.spell)
            || spell.level != writing.level
            || !spell.book.as_deref().is_some_and(|book| book == copy.book)
            || copy.pages != writing.level.max(1)
            || copy.reserved_material_value_cp() != u64::from(copy.pages) * 10000
            || copy
                .completed_source
                .as_deref()
                .is_none_or(|source| source.trim().is_empty())
            || writing.scroll
                && writing
                    .scroll_consumed
                    .as_ref()
                    .is_none_or(|(seconds, _)| *seconds != completed)
        {
            return Err(EngineError::rule_failure(
                "Copied-spell event does not match the completed native inscription and source consumption",
            ));
        }
        let reserve = d
            .class_play
            .arcane
            .spellbook_ink
            .events
            .get(&format!("reserve:{id}:{index}"))
            .ok_or_else(|| {
                EngineError::missing_evidence("Copied-spell event lacks its material reservation")
            })?;
        if reserve.seconds != copy.started
            || reserve.delta_value_cp()
                != Some(
                    -i64::try_from(copy.reserved_material_value_cp())
                        .map_err(|_| EngineError::overflow("Material value overflow"))?,
                )
            || reserve.consumed_value_cp() != 0
        {
            return Err(EngineError::rule_failure(
                "Copied-spell event has a mismatched material reservation",
            ));
        }
        let cost = d
            .class_play
            .arcane
            .spellbook_ink
            .events
            .get(&format!("consume:{id}:{index}"))
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Copied-spell event lacks actual consumed writing materials",
                )
            })?;
        if cost.seconds != completed
            || cost.delta_value_cp() != Some(0)
            || cost.consumed_value_cp() != copy.reserved_material_value_cp()
            || Some(cost.source.as_str()) != copy.completed_source.as_deref()
        {
            return Err(EngineError::rule_failure(
                "Copied-spell acquisition has mismatched material consumption",
            ));
        }
        Ok(())
    }
}
