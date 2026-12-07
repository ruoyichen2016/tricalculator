//! SRD Magic domain: device-use Wizard equivalence is not spellcasting.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
/// Document identity denotes one physical spell section, not a whole multi-spell roll.
pub(crate) fn same_scroll_document(left: &str, right: &str) -> bool {
    left.trim().eq_ignore_ascii_case(right.trim())
}
pub(crate) fn physical_scroll_consumed(
    state: &pcgen_core::class_play::ClassPlay,
    document: &str,
) -> bool {
    state
        .arcane
        .magic_domain_scrolls
        .values()
        .any(|s| same_scroll_document(&s.document, document) && s.consumed)
        || state.arcane.wu_jen_writings.values().any(|w| {
            w.scroll && same_scroll_document(&w.document, document) && w.scroll_consumed.is_some()
        })
}

pub(crate) fn physical_scroll_readable(
    state: &pcgen_core::class_play::ClassPlay,
    document: &str,
) -> bool {
    state
        .arcane
        .magical_inscriptions
        .values()
        .any(|w| same_scroll_document(&w.document, document) && w.deciphered)
        || state
            .arcane
            .wu_jen_writings
            .values()
            .any(|w| w.scroll && same_scroll_document(&w.document, document) && w.deciphered)
}
pub(crate) fn scroll_decipher_failed_today(
    state: &pcgen_core::class_play::ClassPlay,
    document: &str,
) -> bool {
    let day = state.scene.encounter.seconds / 86400;
    state.arcane.scroll_decipher_attempts.iter().any(|a| {
        same_scroll_document(&a.document, document) && !a.success && a.seconds / 86400 >= day
    }) || state
        .arcane
        .wu_jen_writings
        .values()
        .filter(|w| w.scroll && same_scroll_document(&w.document, document))
        .flat_map(|w| w.deciphering.iter())
        .any(|a| !a.passed && a.seconds / 86400 >= day)
}
pub(crate) fn share_scroll_deciphering(
    state: &mut pcgen_core::class_play::ClassPlay,
    document: &str,
    method: &str,
    source: &str,
) {
    for w in state
        .arcane
        .magical_inscriptions
        .values_mut()
        .filter(|w| same_scroll_document(&w.document, document))
    {
        w.deciphered = true;
    }
    let now = state.scene.encounter.seconds;
    for w in state
        .arcane
        .wu_jen_writings
        .values_mut()
        .filter(|w| w.scroll && same_scroll_document(&w.document, document) && !w.deciphered)
    {
        w.deciphered = true;
        w.deciphering
            .push(pcgen_core::magic::WritingDecipherResult {
                seconds: now,
                total: None,
                passed: true,
                method: format!("shared_physical_writing:{method}"),
                source: source.into(),
            });
    }
}

impl Engine {
    pub fn magic_domain_device_wizard_level(&self, d: &CharacterDraft) -> Option<u32> {
        self.magic_domain_device_wizard_level_checked(d)
            .ok()
            .flatten()
    }
    pub fn magic_domain_device_wizard_level_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<Option<u32>> {
        let selected = d
            .domains
            .iter()
            .any(|domain| domain.eq_ignore_ascii_case("Magic"))
            || d.advancement
                .iter()
                .flat_map(|frame| frame.lanes.iter())
                .any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Cleric")
                        && lane
                            .domains
                            .iter()
                            .any(|domain| domain.eq_ignore_ascii_case("Magic"))
                });
        let independent = crate::cleric_faith::independent_domain_grant(self.pack(), d, "Magic");
        let cleric = if crate::cleric_faith::active(d) {
            d.level_in_class("Cleric")
        } else {
            0
        };
        if !(cleric > 0 && selected) && !independent {
            return Ok(None);
        }
        let basis = if let Some(ruling) = d.domain_level_rulings.get("Magic") {
            if ruling.level > 10000 || ruling.reason.trim().is_empty() || ruling.reason.len() > 1000
            {
                return Err(EngineError::invalid_input(
                    "Magic-domain effective Cleric level needs a bounded actual table ruling and level from 0 to 10000",
                ));
            }
            ruling.level
        } else if cleric > 0 {
            cleric
        } else {
            return Err(EngineError::needs_ruling(
                "The independent Magic domain is acquired, but its effective Cleric level needs an explicit source ruling; prestige or caster levels are not inferred",
            ));
        };
        Ok(Some(
            d.level_in_class("Wizard")
                .checked_add((basis / 2).max(1))
                .ok_or_else(|| {
                    EngineError::overflow("Magic-domain Wizard device level overflow")
                })?,
        ))
    }
}

#[derive(Debug, serde::Serialize)]
pub struct MagicDomainScrollEligibility {
    pub effective_wizard_level: i32,
    pub required_intelligence: u32,
    pub caster_level_check_dc: Option<u32>,
}
#[derive(Debug, Clone, Copy)]
pub struct MagicDomainScrollRegistration<'a> {
    pub id: &'a str,
    pub inscription: &'a str,
    pub name: &'a str,
    pub caster_level: u32,
    pub source: &'a str,
    pub actual: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ScrollDecipherCheck<'a> {
    pub id: &'a str,
    pub die: Option<u32>,
    pub threatened_or_distracted: bool,
    pub included_scroll_synergy: bool,
    pub requested_school_modifier: i32,
    pub included_school_modifier: bool,
    pub source: &'a str,
    pub actual: bool,
}

impl Engine {
    pub fn register_magic_domain_scroll(
        &self,
        d: &CharacterDraft,
        registration: MagicDomainScrollRegistration<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let MagicDomainScrollRegistration {
            id,
            inscription,
            name,
            caster_level,
            source,
            actual,
        } = registration;
        if !actual
            || id.trim().is_empty()
            || id.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || caster_level == 0
            || caster_level > 10000
            || d.class_play.arcane.magic_domain_scrolls.contains_key(id)
        {
            return Err(EngineError::invalid_input(
                "Register one unique actual unmodified arcane Wizard scroll with bounded source and caster level",
            ));
        }
        let writing = d
            .class_play
            .arcane
            .magical_inscriptions
            .get(inscription)
            .ok_or_else(|| {
                EngineError::missing_evidence("Register the exact physical inscription first")
            })?;
        if physical_scroll_consumed(&d.class_play, &writing.document) {
            return Err(EngineError::rule_failure(
                "The physical scroll spell is already consumed; registration cannot restore it",
            ));
        }
        if d.class_play
            .arcane
            .magic_domain_scrolls
            .values()
            .any(|scroll| same_scroll_document(&scroll.document, &writing.document))
        {
            return Err(EngineError::rule_failure(
                "This physical inscription already has a scroll identity; aliases cannot create another use",
            ));
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(name) || spell.id.eq_ignore_ascii_case(name)
            })
            .ok_or_else(|| EngineError::invalid_input("Choose a native scroll spell"))?;
        if d.class_play.arcane.wu_jen_writings.values().any(|w| {
            same_scroll_document(&w.document, &writing.document)
                && (!w.scroll || !w.spell.eq_ignore_ascii_case(&spell.name))
        }) {
            return Err(EngineError::rule_failure(
                "This physical section has a conflicting spell or book identity; reconcile it before scroll registration",
            ));
        }
        let level = *spell
            .class_levels
            .iter()
            .find(|(class, _)| class.eq_ignore_ascii_case("Wizard"))
            .map(|(_, level)| level)
            .ok_or_else(|| {
                EngineError::rule_failure("This workflow records an arcane Wizard-list scroll only")
            })?;
        if level > 9 || caster_level < (2 * level).saturating_sub(1).max(1) {
            return Err(EngineError::missing_evidence(
                "Scroll caster level is below the ordinary Wizard minimum; exceptional creation needs separate evidence",
            ));
        }
        let mut state = d.class_play.clone();
        state.arcane.magic_domain_scrolls.insert(
            id.into(),
            pcgen_core::class_play::MagicDomainScroll {
                document: writing.document.clone(),
                spell: spell.name.clone(),
                spell_level: level,
                caster_level,
                source: source.trim().into(),
                registered: state.scene.encounter.seconds,
                consumed: false,
            },
        );
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Arcane scroll {id} registered against exact physical writing; no deciphering, activation, use or spell effect granted. Source: {source}"
            )],
        )
    }
    pub fn magic_domain_scroll_eligibility(
        &self,
        d: &CharacterDraft,
        id: &str,
    ) -> EngineResult<MagicDomainScrollEligibility> {
        let scroll = d
            .class_play
            .arcane
            .magic_domain_scrolls
            .get(id)
            .filter(|scroll| !physical_scroll_consumed(&d.class_play, &scroll.document))
            .ok_or_else(|| EngineError::missing_evidence("No unconsumed registered scroll"))?;
        let domain = self
            .magic_domain_device_wizard_level_checked(d)?
            .ok_or_else(|| {
                EngineError::rule_failure("No acquired Magic-domain Wizard device role")
            })?;
        if !physical_scroll_readable(&d.class_play, &scroll.document) {
            return Err(EngineError::rule_failure(
                "This exact scroll writing has not been deciphered; registration or another writing's knowledge is insufficient",
            ));
        }
        if crate::combat::blinded(&d.class_play, "self") {
            return Err(EngineError::rule_failure(
                "Scroll reading requires sight; resolve blindness before activation",
            ));
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name.eq_ignore_ascii_case(&scroll.spell))
            .ok_or_else(|| EngineError::rule_data("Registered scroll definition unavailable"))?;
        if !spell.class_levels.iter().any(|(class, level)| {
            class.eq_ignore_ascii_case("Wizard") && *level == scroll.spell_level
        }) {
            return Err(EngineError::rule_failure(
                "Scroll Wizard-list level changed; reconcile its recorded physical identity",
            ));
        }
        if crate::magic::native_prohibited_schools(self.pack(), d)?
            .iter()
            .chain(crate::wizard_specialization::choices(d)?.1.iter())
            .any(|school| school.eq_ignore_ascii_case(&spell.school))
        {
            return Err(EngineError::rule_failure(
                "A native prohibited school blocks this scroll role",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let required = 10 + scroll.spell_level;
        if snapshot
            .stats
            .get("INT")
            .is_none_or(|score| *score < required as i32)
        {
            return Err(EngineError::rule_failure(format!(
                "Wizard-role scroll use requires Intelligence {required}"
            )));
        }
        let virtual_level =
            (domain as i32 - crate::necromancy::negative_levels(&d.class_play, "self")).max(0);
        let effective = virtual_level.max(
            snapshot
                .caster_levels
                .iter()
                .find(|(class, _)| class.eq_ignore_ascii_case("Wizard"))
                .map(|(_, level)| *level)
                .unwrap_or(0),
        );
        Ok(MagicDomainScrollEligibility {
            effective_wizard_level: effective,
            required_intelligence: required,
            caster_level_check_dc: if effective < scroll.caster_level as i32 {
                Some(scroll.caster_level + 1)
            } else {
                None
            },
        })
    }
}

impl Engine {
    /// School-specific modifiers require actual table evidence until specialist
    /// acquisition has its own native identity. No school restriction is inferred.
    pub fn decipher_registered_scroll(
        &self,
        d: &CharacterDraft,
        id: &str,
        die: u32,
        school_modifier: i32,
        source: &str,
        actual: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.decipher_registered_scroll_check(
            d,
            ScrollDecipherCheck {
                id,
                die: Some(die),
                threatened_or_distracted: true,
                included_scroll_synergy: false,
                requested_school_modifier: school_modifier,
                included_school_modifier: false,
                source,
                actual,
            },
        )
    }
    pub fn decipher_registered_scroll_check(
        &self,
        d: &CharacterDraft,
        check: ScrollDecipherCheck<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let ScrollDecipherCheck {
            id,
            die,
            threatened_or_distracted,
            included_scroll_synergy,
            requested_school_modifier,
            included_school_modifier,
            source,
            actual,
        } = check;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if !actual
            || source.trim().is_empty()
            || source.len() > 1000
            || ![-5, 0, 2].contains(&requested_school_modifier)
        {
            return Err(EngineError::invalid_input(
                "Confirm actual visible writing, uninterrupted full-round access, and sourced specialist modifier (-5, 0 or +2)",
            ));
        }
        require_specialist_check_modifier(d, requested_school_modifier)?;
        if crate::combat::blinded(&d.class_play, "self") {
            return Err(EngineError::rule_failure(
                "Deciphering scroll writing requires sight",
            ));
        }
        let scroll = d
            .class_play
            .arcane
            .magic_domain_scrolls
            .get(id)
            .filter(|s| !physical_scroll_consumed(&d.class_play, &s.document))
            .ok_or_else(|| {
                EngineError::missing_evidence("Select an unconsumed registered scroll")
            })?;
        let school_modifier = self.spellcraft_school_adjustment(
            d,
            &scroll.spell,
            requested_school_modifier,
            included_school_modifier,
        )?;
        let writing = d
            .class_play
            .arcane
            .magical_inscriptions
            .values()
            .filter(|w| same_scroll_document(&w.document, &scroll.document))
            .collect::<Vec<_>>();
        if writing.is_empty() || physical_scroll_readable(&d.class_play, &scroll.document) {
            return Err(EngineError::rule_failure(
                "Select existing physical scroll writing that has not already been deciphered",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        // Encounter time uses fixed 86400-second days; resting is not a new day.
        if scroll_decipher_failed_today(&d.class_play, &scroll.document)
            || d.class_play.arcane.wu_jen_writings.values().any(|w| {
                w.scroll
                    && same_scroll_document(&w.document, &scroll.document)
                    && crate::spellbook_learning::writing_decipher_retry_blocked(d, w)
            })
        {
            return Err(EngineError::rule_failure(
                "This physical writing already has a Spellcraft attempt today; retry on the next encounter-clock day, or use Read Magic",
            ));
        }
        // An active tracked turn is combat distraction even if the form claims quiet.
        let distracted = threatened_or_distracted
            || d.class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| turn.own_turn_open);
        let base = self.skill_check_total(d, "Spellcraft", die, distracted)?;
        let take_ten = die.is_none();
        let recorded_die = die.unwrap_or(10);
        let entitled = self.scroll_decipher_synergy(d)?;
        if included_scroll_synergy && entitled == 0 {
            return Err(EngineError::rule_failure(
                "No actual Use Magic Device rank entitlement supports a previously included scroll synergy bonus",
            ));
        }
        let synergy = if included_scroll_synergy { 0 } else { entitled };
        let total = base + i64::from(school_modifier) + i64::from(synergy);
        let dc = 20 + scroll.spell_level;
        let success = total >= i64::from(dc);
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        state
            .arcane
            .scroll_decipher_attempts
            .push(pcgen_core::class_play::ScrollDecipherAttempt {
                document: scroll.document.clone(),
                scroll: id.into(),
                seconds: now,
                die: recorded_die,
                total,
                dc,
                school_modifier,
                included_school_modifier,
                scroll_synergy: synergy,
                included_scroll_synergy,
                take_ten,
                threatened_or_distracted: distracted,
                source: source.trim().into(),
                success,
            });
        if success {
            share_scroll_deciphering(&mut state, &scroll.document, "spellcraft", source);
        }
        crate::feature_resolution::finish(
            state,
            success,
            vec![format!(
                "Scroll {id} Spellcraft: die basis {recorded_die}, take 10 {take_ten}, scroll synergy previously included {included_scroll_synergy}, threatened or distracted {distracted}, total {total}, DC {dc}, success {success}; full-round action spent. Physical-document aliases share the result and daily retry restriction. No activation or spell learning. Source: {source}"
            )],
        )
    }
}

impl Engine {
    /// Creator identity and actual on-hand assistance are source-established
    /// facts, not inferred from matching spell knowledge or class membership.
    pub fn decipher_scroll_with_creator(
        &self,
        d: &CharacterDraft,
        id: &str,
        creator: &str,
        source: &str,
        actual: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if !actual
            || creator.trim().is_empty()
            || creator.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Identify the actual creator of this exact writing and source-confirmed on-hand assistance, sight and physical access",
            ));
        }
        if crate::combat::blinded(&d.class_play, "self") {
            return Err(EngineError::rule_failure(
                "Reading requires sight even with the creator's assistance",
            ));
        }
        let scroll = d
            .class_play
            .arcane
            .magic_domain_scrolls
            .get(id)
            .filter(|s| !physical_scroll_consumed(&d.class_play, &s.document))
            .ok_or_else(|| EngineError::missing_evidence("Select an unconsumed physical scroll"))?;
        if !d
            .class_play
            .arcane
            .magical_inscriptions
            .values()
            .any(|w| same_scroll_document(&w.document, &scroll.document))
            || physical_scroll_readable(&d.class_play, &scroll.document)
        {
            return Err(EngineError::rule_failure(
                "Select registered physical writing that is not already readable",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        share_scroll_deciphering(&mut state, &scroll.document, "creator_assistance", source);
        state
            .arcane
            .scroll_creator_readings
            .push(pcgen_core::class_play::ScrollCreatorReading {
                document: scroll.document.clone(),
                scroll: id.into(),
                creator: creator.trim().into(),
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Physical scroll {id} deciphered automatically with its actual creator {creator} on hand; full-round reading spent, no skill check or training required. Existing failed-check history retained; aliases share readable state. No spell activation, learning or consumption. Source: {source}"
            )],
        )
    }
}

impl Engine {
    pub(crate) fn scroll_decipher_synergy(&self, d: &CharacterDraft) -> EngineResult<i32> {
        // Packs lacking this skill cannot establish a native rank entitlement.
        if !self
            .pack()
            .skills
            .values()
            .any(|s| s.name.eq_ignore_ascii_case("Use Magic Device"))
        {
            return Ok(0);
        }
        Ok(if self.actual_skill_ranks(d, "Use Magic Device")? >= 5.0 {
            2
        } else {
            0
        })
    }
}

/// Spellcraft's specialist modifier is separate from a prestige-class school ban.
pub(crate) fn require_specialist_check_modifier(
    d: &CharacterDraft,
    modifier: i32,
) -> EngineResult<()> {
    if ![-5, 0, 2].contains(&modifier) {
        return Err(EngineError::invalid_input(
            "Specialist Spellcraft modifier must be -5, 0 or +2",
        ));
    }
    if modifier != 0 && d.level_in_class("Wizard") == 0 {
        return Err(EngineError::rule_failure(
            "The specialist Wizard modifier needs actual Wizard levels and source-established specialization; a Magic-domain device role or prestige-class prohibition alone does not grant it",
        ));
    }
    Ok(())
}
