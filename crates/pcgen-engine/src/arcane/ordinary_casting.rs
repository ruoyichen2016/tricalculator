//! SRD Casting Spells: defensive casting with actual resource settlement.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::ClassPlay, ordinary_casting::*};

fn injury_evidence(state: &ClassPlay, hit_id: &str) -> EngineResult<(i64, bool, String)> {
    if let Some(index) = hit_id.strip_prefix("damage:") {
        if state
            .combat
            .tactics
            .incoming_weapon_hits
            .contains_key(hit_id)
        {
            return Err(EngineError::needs_ruling(
                "Reconcile the ambiguous weapon/native damage identifier before Concentration",
            ));
        }
        let index = index
            .parse::<usize>()
            .map_err(|_| EngineError::invalid_input("Invalid native damage event identifier"))?;
        let event = state
            .combat
            .native_damage_events
            .get(index)
            .filter(|event| {
                event.target == "self"
                    && event.damage > 0
                    && event.seconds == state.scene.encounter.seconds
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Choose actual current positive native damage to this caster",
                )
            })?;
        Ok((
            event.damage,
            event.continuous,
            event
                .source_hit
                .as_ref()
                .map(|hit| format!("weapon:{hit}"))
                .unwrap_or_else(|| format!("damage:{index}")),
        ))
    } else {
        let hit = state
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .filter(|hit| {
                hit.target == "self"
                    && !hit.cancelled
                    && hit.resolved_at == Some(state.scene.encounter.seconds)
            })
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Resolve the actual current interrupting hit on self first",
                )
            })?;
        let damage = hit
            .resolved_damage
            .filter(|damage| *damage > 0)
            .ok_or_else(|| {
                EngineError::rule_failure("An injury check requires positive resolved damage")
            })?;
        Ok((damage, false, format!("weapon:{hit_id}")))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OrdinaryCastingInjuryInput<'a> {
    pub class_id: &'a str,
    pub spell: &'a str,
    pub hit_id: &'a str,
    pub die: u32,
    pub source: &'a str,
    pub actual_during_casting: bool,
}

impl Engine {
    fn ordinary_distraction_base(
        &self,
        state: &ClassPlay,
        ledger: &pcgen_core::encounter_ledger::EncounterLedger,
        input: &OrdinaryDistraction,
    ) -> EngineResult<i64> {
        use OrdinaryDistractionKind::*;
        if input.kind != NondamagingSpell && input.source_spell.is_some() {
            return Err(EngineError::invalid_input(
                "A source-spell event belongs only to the nondamaging-spell distraction path",
            ));
        }
        Ok(match input.kind {
            VigorousMotion | WindDrivenDebris => 10,
            ViolentMotion => 15,
            ExtraordinaryMotion => 20,
            BlindingWindRain => 5,
            Entangled => {
                if !crate::combat::condition(state, "self", "entangled") {
                    return Err(EngineError::rule_failure(
                        "No actual current entanglement requires this check",
                    ));
                }
                15
            }
            NondamagingSpell => {
                let (casting, round) = input.source_spell.as_ref().ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Identify the actual resolved distracting spell and round",
                    )
                })?;
                let source = state
                    .scene
                    .cast_effects
                    .get(casting)
                    .ok_or_else(|| EngineError::invalid_input("Unknown distracting casting"))?;
                let key = format!("{round}:self");
                let outcome = source.resolved.get(&key).ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Resolve the source spell on self before its distraction",
                    )
                })?;
                if source.hit_point_damage != Some(false)
                    || outcome.effect != "full"
                    || outcome.resisted
                    || ledger.spell_defense_time(casting, &key)
                        != Some(state.scene.encounter.seconds)
                {
                    return Err(EngineError::rule_failure(
                        "Require an actual current nonresisted nondamaging spell effect on self; source effects and costs are not replayed",
                    ));
                }
                i64::from(source.save_dc)
            }
        })
    }

    pub fn queue_ordinary_distraction(
        &self,
        d: &CharacterDraft,
        input: &OrdinaryDistraction,
        actual_during_casting: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_during_casting
            || input.event.trim().is_empty()
            || input.event.len() > 200
            || !(1..=20).contains(&input.die)
            || input.source.trim().is_empty()
            || input.source.len() > 4000
            || d.class_play.arcane.ordinary_distractions.len() >= 100
            || d.class_play
                .arcane
                .ordinary_distraction_outcomes
                .iter()
                .any(|outcome| outcome.input.event == input.event)
        {
            return Err(EngineError::invalid_input(
                "Identify a distinct actual casting distraction with its source and one Concentration d20",
            ));
        }
        let class = self
            .class(&input.class_id)
            .filter(|class| !class.is_psionic && d.level_in_class(&class.id) > 0)
            .ok_or_else(|| EngineError::invalid_input("Choose an actual native casting class"))?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|entry| {
                !entry.is_psionic
                    && (entry.name.eq_ignore_ascii_case(&input.spell)
                        || entry.id.eq_ignore_ascii_case(&input.spell))
            })
            .ok_or_else(|| EngineError::invalid_input("Choose the native spell being cast"))?;
        let mut input = input.clone();
        input.class_id = class.id.clone();
        input.spell = spell.name.clone();
        input.seconds = d.class_play.scene.encounter.seconds;
        self.ordinary_distraction_base(&d.class_play, &d.encounter_ledger, &input)?;
        for prior in &d.class_play.arcane.ordinary_distractions {
            if prior.class_id != input.class_id
                || prior.spell != input.spell
                || prior.seconds != input.seconds
            {
                return Err(EngineError::rule_failure(
                    "Resolve or clear the previous casting's distraction inputs first",
                ));
            }
            if prior.event == input.event
                || input.kind == OrdinaryDistractionKind::NondamagingSpell
                    && prior.source_spell == input.source_spell
                || input.kind == OrdinaryDistractionKind::Entangled && prior.kind == input.kind
            {
                return Err(EngineError::rule_failure(
                    "The same actual distraction cannot be checked twice through different labels",
                ));
            }
        }
        let mut state = d.class_play.clone();
        state.arcane.ordinary_distractions.push(input);
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Actual distraction bound to the named ordinary casting; DC and outcome resolve with the original resource transaction.".into()],
        )
    }

    pub fn clear_ordinary_distractions(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.arcane.ordinary_distractions.clear();
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Unsubmitted casting distractions cleared; actual conditions, source spells and committed outcomes remain.".into()],
        )
    }

    pub(crate) fn committed_ordinary_distractions(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        cast: &crate::magic::CastResolution,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        if crate::combat::condition(state, "self", "entangled")
            && !state
                .arcane
                .ordinary_distractions
                .iter()
                .any(|input| input.kind == OrdinaryDistractionKind::Entangled)
        {
            return Err(EngineError::missing_evidence(
                "Entangled ordinary casting requires its actual Concentration input before commitment",
            ));
        }
        let inputs = std::mem::take(&mut state.arcane.ordinary_distractions);
        let mut passed = true;
        for input in inputs {
            if input.class_id != cast.class_id
                || !input.spell.eq_ignore_ascii_case(&cast.spell)
                || input.seconds != state.scene.encounter.seconds
            {
                return Err(EngineError::rule_failure(
                    "Distractions must describe this actual class/spell casting in the current second",
                ));
            }
            let base = self.ordinary_distraction_base(state, ledger, &input)?;
            let dc = base
                .checked_add(if input.kind == OrdinaryDistractionKind::Entangled {
                    0
                } else {
                    i64::from(cast.effective_level)
                })
                .ok_or_else(|| EngineError::overflow("Casting distraction DC overflow"))?;
            let total = self.actual_concentration_total(
                d,
                state,
                ledger,
                crate::concentration::ConcentrationRoll {
                    die: input.die,
                    event: &format!("ordinary-distraction:{}", input.event),
                    source: &input.source,
                    combat_casting: false,
                },
                facts,
            )?;
            let survived = total >= dc;
            passed &= survived;
            facts.push(format!(
                "Ordinary {} {:?}: Concentration {total} vs DC {dc}, passed {survived}. No Combat Casting environmental bonus or replayed source effect; committed casting costs remain spent.",
                cast.spell, input.kind
            ));
            state
                .arcane
                .ordinary_distraction_outcomes
                .push(OrdinaryDistractionOutcome {
                    input,
                    total,
                    dc,
                    passed: survived,
                });
        }
        Ok(passed)
    }

    pub fn queue_ordinary_casting_injury(
        &self,
        d: &CharacterDraft,
        req: OrdinaryCastingInjuryInput<'_>,
    ) -> EngineResult<PlayResult> {
        let OrdinaryCastingInjuryInput {
            class_id,
            spell,
            hit_id,
            die,
            source,
            actual_during_casting,
        } = req;
        if !actual_during_casting
            || !(1..=20).contains(&die)
            || source.trim().is_empty()
            || source.len() > 4000
            || d.class_play.arcane.ordinary_casting_injuries.len() >= 100
        {
            return Err(EngineError::invalid_input(
                "Identify an actual injury during this casting, its Concentration d20 and source; at most 100 injuries per attempt",
            ));
        }
        let class = self
            .class(class_id)
            .filter(|class| !class.is_psionic && d.level_in_class(&class.id) > 0)
            .ok_or_else(|| EngineError::invalid_input("Choose an actual native casting class"))?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|entry| {
                !entry.is_psionic
                    && (entry.name.eq_ignore_ascii_case(spell)
                        || entry.id.eq_ignore_ascii_case(spell))
            })
            .ok_or_else(|| EngineError::invalid_input("Choose the original native spell"))?;
        let (_, _, identity) = injury_evidence(&d.class_play, hit_id)?;
        for injury in &d.class_play.arcane.ordinary_casting_injuries {
            if injury.class_id != class.id
                || injury.spell != spell.name
                || injury.seconds != d.class_play.scene.encounter.seconds
            {
                return Err(EngineError::rule_failure(
                    "Resolve or clear the injuries bound to the previous casting before preparing a different attempt",
                ));
            }
            if injury_evidence(&d.class_play, &injury.hit_id)?.2 == identity {
                return Err(EngineError::rule_failure(
                    "The same injury cannot be counted again through a weapon/native alias",
                ));
            }
        }
        let mut state = d.class_play.clone();
        state
            .arcane
            .ordinary_casting_injuries
            .push(OrdinaryCastingInjury {
                class_id: class.id.clone(),
                spell: spell.name.clone(),
                hit_id: hit_id.into(),
                die,
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            });
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Actual casting injury bound to the named ordinary spell. Damage is already resolved and will not be replayed; casting commits the Concentration attempt and original resources together.".into()],
        )
    }

    pub fn clear_ordinary_casting_injuries(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.arcane.ordinary_casting_injuries.clear();
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Unsubmitted ordinary injury-check inputs cleared; actual damage and committed outcomes remain.".into()],
        )
    }

    pub(crate) fn committed_ordinary_casting_injuries(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        cast: &crate::magic::CastResolution,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let injuries = std::mem::take(&mut state.arcane.ordinary_casting_injuries);
        let mut passed = true;
        let mut seen = std::collections::BTreeSet::new();
        for (index, injury) in injuries.into_iter().enumerate() {
            if !injury.class_id.eq_ignore_ascii_case(&cast.class_id)
                || !injury.spell.eq_ignore_ascii_case(&cast.spell)
                || injury.seconds != state.scene.encounter.seconds
            {
                return Err(EngineError::rule_failure(
                    "Casting injury inputs must match the current named class, spell and actual event second",
                ));
            }
            let (damage, continuous, identity) = injury_evidence(state, &injury.hit_id)?;
            if !seen.insert(identity.clone()) {
                return Err(EngineError::rule_failure(
                    "The same actual casting injury cannot be resolved twice",
                ));
            }
            let total = self.actual_concentration_total(
                d,
                state,
                ledger,
                crate::concentration::ConcentrationRoll {
                    die: injury.die,
                    event: &format!("ordinary-injury:{}:{index}", d.class_play.revision),
                    source: &injury.source,
                    combat_casting: false,
                },
                facts,
            )?;
            let dc = (10i64 + i64::from(cast.effective_level))
                .checked_add(if continuous { damage / 2 } else { damage })
                .ok_or_else(|| {
                    EngineError::overflow("Ordinary injury Concentration DC overflow")
                })?;
            let survived = total >= dc;
            passed &= survived;
            facts.push(format!(
                "Ordinary {} injury {identity}: Concentration {total} vs DC {dc}, passed {survived}; damage {damage}, continuous {continuous}. Combat Casting does not apply to injury; damage is not replayed and committed costs remain spent.",
                cast.spell
            ));
            state
                .arcane
                .ordinary_injury_outcomes
                .push(OrdinaryInjuryOutcome {
                    injury,
                    identity,
                    damage,
                    continuous,
                    total,
                    dc,
                    passed: survived,
                });
        }
        Ok(passed)
    }

    pub fn queue_ordinary_defensive_casting(
        &self,
        d: &CharacterDraft,
        class_id: &str,
        spell: &str,
        die: u32,
        source: &str,
        declared_before_attempt: bool,
    ) -> EngineResult<PlayResult> {
        if !declared_before_attempt
            || !(1..=20).contains(&die)
            || source.trim().is_empty()
            || source.len() > 4000
            || d.class_play.arcane.ordinary_defensive_casting.is_some()
        {
            return Err(EngineError::invalid_input(
                "Declare defensive casting before the attempt with one d20 and source; resolve or clear the previous declaration first",
            ));
        }
        let class = self
            .class(class_id)
            .filter(|class| !class.is_psionic && d.level_in_class(&class.id) > 0)
            .ok_or_else(|| {
                EngineError::invalid_input("Choose an actual native spellcasting class")
            })?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|entry| {
                !entry.is_psionic
                    && (entry.name.eq_ignore_ascii_case(spell)
                        || entry.id.eq_ignore_ascii_case(spell))
            })
            .ok_or_else(|| {
                EngineError::invalid_input("Choose an actual native spell definition")
            })?;
        let mut state = d.class_play.clone();
        state.arcane.ordinary_defensive_casting = Some(DefensiveCastingDeclaration {
            class_id: class.id.clone(),
            spell: spell.name.clone(),
            die,
            declared: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Defensive casting declared for the named class and spell. The actual casting validates access and pays its ordinary resources and action; this declaration grants no spell or automatic success.".into()],
        )
    }

    pub fn clear_ordinary_defensive_casting(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.arcane.ordinary_defensive_casting = None;
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec!["Unused defensive casting declaration cleared; committed outcomes and spent resources remain.".into()],
        )
    }

    pub(crate) fn committed_ordinary_defensive_casting(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        cast: &crate::magic::CastResolution,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let Some(declaration) = state.arcane.ordinary_defensive_casting.take() else {
            return Ok(true);
        };
        if declaration.declared != state.scene.encounter.seconds
            || !declaration.class_id.eq_ignore_ascii_case(&cast.class_id)
            || !declaration.spell.eq_ignore_ascii_case(&cast.spell)
        {
            return Err(EngineError::rule_failure(
                "The defensive declaration belongs to its named class/spell and current second; clear or renew it before a different casting",
            ));
        }
        let total = self.actual_concentration_total(
            d,
            state,
            ledger,
            crate::concentration::ConcentrationRoll {
                die: declaration.die,
                event: &format!("ordinary-defensive:{}", d.class_play.revision),
                source: &declaration.source,
                combat_casting: true,
            },
            facts,
        )?;
        let dc = 15i64
            .checked_add(i64::from(cast.effective_level))
            .ok_or_else(|| EngineError::overflow("Defensive casting DC overflow"))?;
        let passed = total >= dc;
        facts.push(format!(
            "Defensive {} casting: Concentration {total} vs DC {dc}, passed {passed}. This attempt does not provoke for casting; failure loses the committed spell, preparation, components and action without an effect. Combat Casting applies; other actual distractions require their own checks. Source: {}",
            cast.spell, declaration.source
        ));
        state
            .arcane
            .ordinary_defensive_outcomes
            .push(DefensiveCastingOutcome {
                declaration,
                seconds: state.scene.encounter.seconds,
                total,
                dc,
                passed,
            });
        Ok(passed)
    }
}
