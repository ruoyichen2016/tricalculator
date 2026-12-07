//! PHB one-round casting; CAr p.110 Hail of Stone pilot consumer.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::{
    CastRequest, OneRoundCasting, OneRoundCastingInjury, OneRoundDistractionCheck, SpellRule,
};
pub(crate) fn refresh(state: &mut pcgen_core::class_play::ClassPlay) {
    let reason = if !crate::dragon_aura::conscious_source(state) {
        Some("Caster lost consciousness or died during casting")
    } else if crate::combat::condition(state, "self", "nauseated") {
        Some("Nauseated caster cannot continue casting or concentration")
    } else if ["grappling", "grappled", "pinned"]
        .iter()
        .any(|condition| crate::combat::condition(state, "self", condition))
    {
        Some("Grappling permits only eligible spells of one standard action or less; this one-round casting is interrupted")
    } else {
        None
    };
    if let Some(reason) = reason {
        for casting in state
            .arcane
            .one_round_castings
            .values_mut()
            .filter(|casting| !casting.completed && casting.ended.is_none())
        {
            casting.ended = Some(reason.into());
        }
    }
}
pub(crate) fn finish_hail_if_resolved(state: &mut pcgen_core::class_play::ClassPlay, key: &str) {
    let complete = state
        .arcane
        .hail_of_stone_areas
        .get(key)
        .is_some_and(|area| {
            state.scene.cast_effects.get(key).is_some_and(|cast| {
                area.recipients
                    .iter()
                    .all(|target| cast.resolved.contains_key(&format!("0:{target}")))
            })
        });
    if complete {
        if let Some(cast) = state.scene.cast_effects.get_mut(key) {
            cast.ended = true;
        }
    }
}
#[derive(Debug, Clone)]
pub struct HailOfStoneAreaSpec<'a> {
    pub key: &'a str,
    pub x: i32,
    pub y: i32,
    pub recipients: std::collections::BTreeSet<String>,
    pub geometry_source: &'a str,
    pub complete_footprint_confirmed: bool,
    pub origin_line_of_effect: bool,
}

fn validate_hail_of_stone_start(
    d: &CharacterDraft,
    request: &CastRequest,
    threats_and_initial_distractions_resolved: bool,
    defensive_die: Option<u32>,
) -> EngineResult<(u64, u64)> {
    if ["grappling", "grappled", "pinned"]
        .iter()
        .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
    {
        return Err(EngineError::rule_failure(
            "Hail of Stone's one-round casting time is not permitted while grappling or pinned, even if somatic components were removed",
        ));
    }
    if !crate::dragon_aura::conscious_source(&d.class_play)
        || crate::combat::condition(&d.class_play, "self", "nauseated")
    {
        return Err(EngineError::missing_evidence(
            "Register a conscious capable caster before starting a one-round spell",
        ));
    }
    if !request.spell.eq_ignore_ascii_case("Hail of Stone")
        || !threats_and_initial_distractions_resolved && defensive_die.is_none()
        || request.quiescent
        || request.quick_cast
        || request.instant_metamagic.is_some()
        || request.heighten_to.is_some()
        || request
            .metamagic
            .iter()
            .any(|rule| !request.sudden.contains(rule))
        || request.metamagic.contains(&SpellRule::Quicken)
    {
        return Err(EngineError::invalid_input(
            "This one-round entry handles Hail of Stone without casting-time-changing metamagic; resolve initial threats/distractions first",
        ));
    }
    let turn = d
        .class_play
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .filter(|turn| turn.own_turn_open)
        .ok_or_else(|| {
            EngineError::rule_failure("Begin the actual own turn before starting a one-round spell")
        })?
        .turn;
    let ready_at = d
        .class_play
        .scene
        .encounter
        .seconds
        .checked_add(6)
        .ok_or_else(|| EngineError::overflow("Casting completion time overflow"))?;
    Ok((turn, ready_at))
}

impl Engine {
    pub fn resolve_one_round_spell_distraction(
        &self,
        d: &CharacterDraft,
        key: &str,
        source_casting: &str,
        source_round: u32,
        die: u32,
        actual_distraction_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        let pending = d
            .class_play
            .arcane
            .one_round_castings
            .get(key)
            .filter(|casting| !casting.completed && casting.ended.is_none())
            .ok_or_else(|| EngineError::rule_failure("No active one-round casting"))?;
        let source = d
            .class_play
            .scene
            .cast_effects
            .get(source_casting)
            .ok_or_else(|| EngineError::missing_evidence("Unknown distracting spell event"))?;
        let outcome_key = format!("{source_round}:self");
        let outcome = source.resolved.get(&outcome_key).ok_or_else(|| {
            EngineError::missing_evidence("Resolve the distracting spell's effect on self first")
        })?;
        let seconds = d
            .encounter_ledger
            .spell_defense_time(source_casting, &outcome_key)
            .ok_or_else(|| {
                EngineError::missing_evidence("Distracting spell resolution time is unavailable")
            })?;
        let event = format!("spell-distraction:{source_casting}:{source_round}");
        if !actual_distraction_confirmed
            || !(1..=20).contains(&die)
            || source.hit_point_damage != Some(false)
            || outcome.effect != "full"
            || outcome.resisted
            || seconds < pending.ready_at.saturating_sub(6)
            || seconds > d.class_play.scene.encounter.seconds
            || pending.distractions.contains_key(&event)
        {
            return Err(EngineError::rule_failure(
                "Confirm a new actual nondamaging spell distraction that affected self during this casting; resisted, negated, damaging or untimed events do not qualify",
            ));
        }
        let dc = i64::from(source.save_dc)
            .checked_add(i64::from(pending.spell_level))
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
                event: &format!("one-round-source:{}:{key}", d.class_play.revision),
                source: &format!("Actual distracting spell {source_casting}, round {source_round}"),
                combat_casting: false,
            },
            &mut facts,
        )?;
        let passed = total >= dc;
        let casting = state
            .arcane
            .one_round_castings
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Casting unavailable"))?;
        casting.distractions.insert(
            event.clone(),
            OneRoundDistractionCheck {
                kind: pcgen_core::magic::OneRoundDistraction::NondamagingSpell,
                source: format!(
                    "{source_casting}, round {source_round}, resolved second {seconds}"
                ),
                die,
                total,
                dc,
                passed,
                seconds: d.class_play.scene.encounter.seconds,
            },
        );
        if !passed {
            casting.ended = Some(format!("Failed Concentration against {event}"));
        }
        facts.push(format!("Nondamaging spell distraction {source_casting}: Concentration {total} vs frozen source DC plus casting level {dc}, passed {passed}. Source spell effects and resources are not replayed."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn resolve_one_round_distraction(
        &self,
        d: &CharacterDraft,
        key: &str,
        event: &str,
        kind: pcgen_core::magic::OneRoundDistraction,
        source: &str,
        die: u32,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::magic::OneRoundDistraction::*;
        let casting = d
            .class_play
            .arcane
            .one_round_castings
            .get(key)
            .filter(|casting| !casting.completed && casting.ended.is_none())
            .ok_or_else(|| EngineError::rule_failure("No active one-round casting"))?;
        if event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || !(1..=20).contains(&die)
            || casting.distractions.contains_key(event)
        {
            return Err(EngineError::invalid_input(
                "Supply a new actual distraction event, source and Concentration d20",
            ));
        }
        let base = match kind {
            VigorousMotion | WindDrivenDebris => 10,
            ViolentMotion | Entangled => 15,
            ExtraordinaryMotion => 20,
            BlindingWindRain => 5,
            DefensiveCasting => {
                return Err(EngineError::rule_failure(
                    "Choose defensive casting when beginning the spell; it cannot retroactively avoid provocation",
                ));
            }
            NondamagingSpell => {
                return Err(EngineError::invalid_input(
                    "Use the resolved-source spell distraction transaction",
                ));
            }
        };
        if matches!(kind, Entangled)
            && !crate::combat::condition(&d.class_play, "self", "entangled")
        {
            return Err(EngineError::rule_failure(
                "An entanglement casting check requires the actual current native condition",
            ));
        }
        let dc = i64::from(base)
            + if matches!(kind, Entangled) {
                0
            } else {
                i64::from(casting.spell_level)
            };
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            &mut ledger,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("one-round-environment:{}:{key}", d.class_play.revision),
                source,
                combat_casting: false,
            },
            &mut facts,
        )?;
        let passed = total >= dc;
        let seconds = state.scene.encounter.seconds;
        let casting = state
            .arcane
            .one_round_castings
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Casting unavailable"))?;
        casting.distractions.insert(
            event.into(),
            OneRoundDistractionCheck {
                kind,
                source: source.into(),
                die,
                total,
                dc,
                passed,
                seconds,
            },
        );
        if !passed {
            casting.ended = Some(format!("Failed Concentration against distraction {event}"));
        }
        facts.push(format!("Casting {key}: {kind:?}, Concentration {total} vs DC {dc}, passed {passed}. Failure permanently loses this casting; no extra action or refund. Source: {source}"));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn allocate_hail_of_stone_area(
        &self,
        d: &CharacterDraft,
        req: HailOfStoneAreaSpec<'_>,
    ) -> EngineResult<PlayResult> {
        let HailOfStoneAreaSpec {
            key,
            x,
            y,
            recipients,
            geometry_source,
            complete_footprint_confirmed,
            origin_line_of_effect,
        } = req;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(key)
            .filter(|cast| {
                cast.spell.eq_ignore_ascii_case("Hail of Stone")
                    && !cast.ended
                    && cast.resolved.is_empty()
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Allocate the completed Hail of Stone before any defenses",
                )
            })?;
        if !d
            .class_play
            .arcane
            .one_round_castings
            .get(key)
            .is_some_and(|casting| {
                casting.completed
                    && casting.completed_at == Some(d.class_play.scene.encounter.seconds)
            })
            || d.class_play.arcane.hail_of_stone_areas.contains_key(key)
            || !complete_footprint_confirmed
            || !origin_line_of_effect
            || geometry_source.trim().is_empty()
            || geometry_source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Record the complete cylinder footprint, vertical coverage and origin line of effect once in the spell's completion second",
            ));
        }
        let source = cast.caster_actor.as_deref().unwrap_or("self");
        let caster = d
            .class_play
            .scene
            .actors
            .get(source)
            .ok_or_else(|| EngineError::missing_evidence("Register the actual caster"))?;
        let mut point = caster.clone();
        point.x = x;
        point.y = y;
        point.space = 1;
        let multiplier = if cast.prepared_metamagic.contains(&SpellRule::Enlarge) {
            2
        } else {
            1
        };
        let range = crate::targeting::range_feet(
            pcgen_core::magic::SpellRange::Medium,
            cast.caster_level,
            multiplier,
            None,
        )?
        .ok_or_else(|| EngineError::rule_data("Hail range unavailable"))?;
        if crate::targeting::distance(caster, &point) > range {
            return Err(EngineError::rule_failure(
                "Cylinder origin is outside the completed spell's range",
            ));
        }
        for target in &recipients {
            let actor =
                d.class_play.scene.actors.get(target).ok_or_else(|| {
                    EngineError::missing_evidence("Register each affected creature")
                })?;
            if actor.dead
                || actor.body == pcgen_core::class_play::TargetBody::Object
                || crate::targeting::distance(&point, actor) > 5
            {
                return Err(EngineError::rule_failure(
                    "This cylinder delivery handles living registered creatures within the confirmed five-foot footprint; object delivery remains separate",
                ));
            }
            crate::monk_actions::require_same_plane(&d.class_play, source, target)?;
        }
        let mut state = d.class_play.clone();
        state.arcane.hail_of_stone_areas.insert(
            key.into(),
            pcgen_core::magic::HailOfStoneArea {
                x,
                y,
                recipients,
                seconds: state.scene.encounter.seconds,
                geometry_source: geometry_source.into(),
            },
        );
        if state.arcane.hail_of_stone_areas[key].recipients.is_empty() {
            state
                .scene
                .cast_effects
                .get_mut(key)
                .ok_or_else(|| EngineError::rule_failure("Casting unavailable"))?
                .ended = true;
        }
        crate::primitives::sla::finish_checked(state,true,vec![format!("Hail of Stone {key}: affected creature set frozen for the confirmed five-foot-radius, forty-foot-high cylinder. Origin range checked; vertical/grid footprint evidence: {geometry_source}. No additional action or spell resource spent.")])
    }
    pub fn begin_hail_of_stone(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        threats_and_initial_distractions_resolved: bool,
    ) -> EngineResult<PlayResult> {
        self.begin_hail_of_stone_with_defense(
            d,
            request,
            threats_and_initial_distractions_resolved,
            None,
        )
    }
    pub fn begin_hail_of_stone_with_defense(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        threats_and_initial_distractions_resolved: bool,
        defensive_die: Option<u32>,
    ) -> EngineResult<PlayResult> {
        self.begin_hail_of_stone_with_injuries(
            d,
            request,
            threats_and_initial_distractions_resolved,
            defensive_die,
            &[],
        )
    }
    fn resolve_hail_initial_injuries(
        &self,
        d: &CharacterDraft,
        attempt_context: &mut CharacterDraft,
        effective_level: i32,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        initial_facts: &mut Vec<String>,
    ) -> EngineResult<Vec<OneRoundCastingInjury>> {
        if injuries.len() > 100 {
            return Err(EngineError::invalid_input(
                "Supply at most 100 distinct initial casting injuries",
            ));
        }
        let mut checked = std::collections::BTreeSet::new();
        let mut initial_injuries = Vec::new();
        for injury in injuries {
            if !checked.insert(&injury.hit_id) || !(1..=20).contains(&injury.die) {
                return Err(EngineError::invalid_input(
                    "Use distinct initial hit identities and valid Concentration d20 rolls",
                ));
            }
            let hit = d
                .class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(&injury.hit_id)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Resolve the initial interrupting hit first")
                })?;
            let damage = hit
                .resolved_damage
                .filter(|damage| *damage > 0)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Initial casting injury requires positive resolved damage",
                    )
                })?;
            if hit.cancelled
                || hit.target != "self"
                || hit.resolved_at != Some(d.class_play.scene.encounter.seconds)
            {
                return Err(EngineError::rule_failure(
                    "Select only current resolved injuries against self that actually interrupted this casting",
                ));
            }
            let dc = damage
                .checked_add(10 + i64::from(effective_level))
                .ok_or_else(|| EngineError::overflow("Concentration DC overflow"))?;
            let total = self.actual_concentration_total(
                d,
                &mut attempt_context.class_play,
                &mut attempt_context.encounter_ledger,
                crate::concentration::ConcentrationRoll {
                    die: injury.die,
                    event: &format!(
                        "one-round-start-injury:{}:{}",
                        d.class_play.revision, injury.hit_id
                    ),
                    source: &format!("Actual initial one-round casting injury {}", injury.hit_id),
                    combat_casting: false,
                },
                initial_facts,
            )?;
            let passed = total >= dc;
            initial_injuries.push(OneRoundCastingInjury {
                source_hit: Some(injury.hit_id.clone()),
                total: Some(total),
                damage,
                continuous: false,
                die: Some(injury.die),
                passed: Some(passed),
            });
            initial_facts.push(format!("Initial casting injury {}: Concentration {total} vs DC {dc}, passed {passed}; already recorded HP damage is not applied again", injury.hit_id));
        }
        Ok(initial_injuries)
    }
    fn resolve_hail_initial_defensive(
        &self,
        d: &CharacterDraft,
        attempt_context: &mut CharacterDraft,
        effective_level: i32,
        defensive_die: Option<u32>,
        initial_facts: &mut Vec<String>,
    ) -> EngineResult<Option<OneRoundDistractionCheck>> {
        let Some(die) = defensive_die else {
            return Ok(None);
        };
        if !(1..=20).contains(&die) {
            return Err(EngineError::invalid_input(
                "Supply a defensive Concentration d20 from 1 to 20",
            ));
        }
        let total = self.actual_concentration_total(
            d,
            &mut attempt_context.class_play,
            &mut attempt_context.encounter_ledger,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("one-round-start-defensive:{}", d.class_play.revision),
                source: "Actual one-round defensive casting",
                combat_casting: true,
            },
            initial_facts,
        )?;
        let dc = 15 + i64::from(effective_level);
        Ok(Some(OneRoundDistractionCheck {
            kind: pcgen_core::magic::OneRoundDistraction::DefensiveCasting,
            source: "Defensive casting chosen at spell start".into(),
            die,
            total,
            dc,
            passed: total >= dc,
            seconds: d.class_play.scene.encounter.seconds,
        }))
    }
    pub fn begin_hail_of_stone_with_injuries(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        threats_and_initial_distractions_resolved: bool,
        defensive_die: Option<u32>,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
    ) -> EngineResult<PlayResult> {
        let (turn, ready_at) = validate_hail_of_stone_start(
            d,
            request,
            threats_and_initial_distractions_resolved,
            defensive_die,
        )?;
        let mut preview_request = request.clone();
        crate::class_resources::fund_request(d, &mut preview_request);
        let preview = self.cast_preview_energy_action(
            d,
            &preview_request,
            None,
            false,
            Some(pcgen_core::actions::ActionCost::FullRound),
        )?;
        let mut initial_facts = Vec::new();
        let mut attempt_context = d.clone();
        let initial_injuries = self.resolve_hail_initial_injuries(
            d,
            &mut attempt_context,
            preview.effective_level,
            injuries,
            &mut initial_facts,
        )?;
        let defensive = self.resolve_hail_initial_defensive(
            d,
            &mut attempt_context,
            preview.effective_level,
            defensive_die,
            &mut initial_facts,
        )?;
        let arcane_failure_percent = preview
            .arcane_failure_percent
            .filter(|percent| *percent <= 100)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Verify the applicable arcane spell failure chance before beginning the one-round spell",
                )
            })?;
        let mut result = self.cast_and_record_action(
            &attempt_context,
            request,
            Some(pcgen_core::actions::ActionCost::FullRound),
        )?;
        if result.ledger.is_none() {
            result.ledger = Some(attempt_context.encounter_ledger);
        }
        if !result.success {
            result.facts.extend(initial_facts);
            return Ok(result);
        }
        let key = result
            .state
            .scene
            .cast_effects
            .keys()
            .find(|key| !d.class_play.scene.cast_effects.contains_key(*key))
            .cloned()
            .ok_or_else(|| EngineError::rule_failure("Frozen casting event unavailable"))?;
        let effect = result
            .state
            .scene
            .cast_effects
            .remove(&key)
            .ok_or_else(|| EngineError::rule_failure("Frozen casting event unavailable"))?;
        let spell_level = u32::try_from(preview.effective_level)
            .map_err(|_| EngineError::invalid_input("Invalid effective spell level"))?;
        let mut distractions = std::collections::BTreeMap::new();
        let ended = if initial_injuries
            .iter()
            .any(|injury| injury.passed == Some(false))
        {
            Some("Failed initial injury Concentration".to_string())
        } else {
            defensive
                .as_ref()
                .filter(|check| !check.passed)
                .map(|_| "Failed initial defensive casting Concentration".to_string())
        };
        if let Some(check) = defensive {
            result.facts.push(format!("Defensive casting: Concentration {} vs DC {}, passed {}. Combat Casting applies only to this qualifying check; no provocation from the attempt.", check.total, check.dc, check.passed));
            distractions.insert("initial-defensive-casting".into(), check);
        }
        let failed = ended.is_some();
        result.state.arcane.one_round_castings.insert(
            key.clone(),
            OneRoundCasting {
                spell_level,
                distractions,
                completed_at: None,
                arcane_failure_percent,
                arcane_failure_die: None,
                effect,
                started_turn: turn,
                ready_at,
                injuries: initial_injuries,
                ended,
                completed: false,
            },
        );
        result.facts.extend(initial_facts);
        result
            .facts
            .retain(|fact| !fact.starts_with("Recorded casting"));
        result.success = !failed;
        result.facts.push(if failed {
            format!("Hail of Stone {key} lost to failed initial Concentration; full-round action and spell resources spent once, with no active effect or refund")
        } else {
            format!("One-round Hail of Stone {key} started: full-round action and casting resources spent once. No active spell effect exists yet. Complete at the next own-turn boundary, not before encounter second {ready_at}; maintain concentration.")
        });
        Ok(result)
    }
    pub fn resolve_one_round_casting_injury(
        &self,
        d: &CharacterDraft,
        key: &str,
        index: usize,
        die: u32,
    ) -> EngineResult<PlayResult> {
        let casting = d
            .class_play
            .arcane
            .one_round_castings
            .get(key)
            .filter(|casting| !casting.completed && casting.ended.is_none())
            .ok_or_else(|| EngineError::rule_failure("No active one-round casting"))?;
        let injury = casting
            .injuries
            .get(index)
            .filter(|injury| injury.passed.is_none())
            .ok_or_else(|| EngineError::invalid_input("Unknown or resolved casting injury"))?;
        if !(1..=20).contains(&die) {
            return Err(EngineError::invalid_input(
                "Supply a Concentration d20 from 1 to 20",
            ));
        }
        let damage = if injury.continuous {
            injury.damage / 2
        } else {
            injury.damage
        };
        let dc = (10i64 + i64::from(casting.spell_level))
            .checked_add(damage)
            .ok_or_else(|| EngineError::overflow("Concentration DC overflow"))?;
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            &mut ledger,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("one-round-injury:{}:{key}:{index}", d.class_play.revision),
                source: "Actual injury during one-round casting",
                combat_casting: false,
            },
            &mut facts,
        )?;
        let passed = total >= dc;
        let casting = state
            .arcane
            .one_round_castings
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Casting unavailable"))?;
        let injury = casting
            .injuries
            .get_mut(index)
            .ok_or_else(|| EngineError::rule_failure("Injury unavailable"))?;
        injury.die = Some(die);
        injury.total = Some(total);
        injury.passed = Some(passed);
        if !passed {
            casting.ended = Some("Failed injury Concentration check".into());
        }
        facts.push(format!("One-round casting {key}: Concentration {total} vs DC {dc}; passed {passed}. A failed casting loses its committed resources without creating an effect."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn end_one_round_casting(
        &self,
        d: &CharacterDraft,
        key: &str,
        reason: &str,
    ) -> EngineResult<PlayResult> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record the interruption or abandonment reason",
            ));
        }
        let mut state = d.class_play.clone();
        let casting = state
            .arcane
            .one_round_castings
            .get_mut(key)
            .filter(|casting| !casting.completed && casting.ended.is_none())
            .ok_or_else(|| EngineError::rule_failure("No active one-round casting"))?;
        casting.ended = Some(reason.into());
        crate::primitives::sla::finish_checked(state,false,vec![format!("One-round casting {key} ended: {reason}. Committed action, spell slot and preparation are not refunded.")])
    }
    pub fn complete_one_round_casting(
        &self,
        d: &CharacterDraft,
        key: &str,
        other_interruptions_resolved: bool,
    ) -> EngineResult<PlayResult> {
        self.complete_one_round_casting_with_failure(d, key, other_interruptions_resolved, None)
    }
    pub fn complete_one_round_casting_with_failure(
        &self,
        d: &CharacterDraft,
        key: &str,
        other_interruptions_resolved: bool,
        failure_die: Option<u32>,
    ) -> EngineResult<PlayResult> {
        self.require_wu_jen_taboo_spellcasting(d)?;
        let casting = d
            .class_play
            .arcane
            .one_round_castings
            .get(key)
            .filter(|casting| !casting.completed && casting.ended.is_none())
            .ok_or_else(|| EngineError::rule_failure("No active one-round casting"))?;
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| {
                EngineError::rule_failure("Complete at the next actual own-turn boundary")
            })?;
        if !other_interruptions_resolved
            || turn.turn
                != casting
                    .started_turn
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Turn overflow"))?
            || d.class_play.scene.encounter.seconds < casting.ready_at
            || turn.swift_used
            || d.class_play.combat.tactics.own_standard_action_turn == Some(turn.turn)
            || d.class_play
                .combat
                .tactics
                .own_move_actions
                .is_some_and(|(id, count)| id == turn.turn && count > 0)
            || casting
                .injuries
                .iter()
                .any(|injury| injury.passed != Some(true))
        {
            return Err(EngineError::rule_failure(
                "Complete at the next own-turn boundary before acting, after the full casting round and all concentration/distraction checks",
            ));
        }
        if !crate::dragon_aura::conscious_source(&d.class_play)
            || [
                "paralyzed",
                "fascinated",
                "panicked",
                "nauseated",
                "grappling",
                "grappled",
                "pinned",
            ]
            .iter()
            .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
        {
            return Err(EngineError::rule_failure(
                "The caster's current condition prevents completion of this one-round spell; record its interruption",
            ));
        }
        if d.class_play.scene.cast_effects.contains_key(key) {
            return Err(EngineError::rule_failure(
                "Casting event identity already exists",
            ));
        }
        if casting.arcane_failure_percent > 100 {
            return Err(EngineError::rule_data(
                "Invalid frozen arcane failure percentage",
            ));
        }
        let die = if casting.arcane_failure_percent > 0 {
            Some(
                failure_die
                    .filter(|die| (1..=100).contains(die))
                    .ok_or_else(|| {
                        EngineError::invalid_input(
                            "Supply the arcane spell failure percentile at completion",
                        )
                    })?,
            )
        } else {
            None
        };
        let failed = die.is_some_and(|die| die <= casting.arcane_failure_percent);
        let mut state = d.class_play.clone();
        if !failed {
            state
                .scene
                .cast_effects
                .insert(key.into(), casting.effect.clone());
        }
        let pending = state
            .arcane
            .one_round_castings
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Casting unavailable"))?;
        pending.arcane_failure_die = die;
        if failed {
            pending.ended = Some(format!(
                "Arcane spell failure: percentile {} against {}%",
                die.unwrap_or(0),
                casting.arcane_failure_percent
            ));
        } else {
            pending.completed = true;
            pending.completed_at = Some(state.scene.encounter.seconds);
        }
        crate::primitives::sla::finish_checked(
            state,
            !failed,
            vec![if failed {
                format!("One-round spell {key} failed its frozen {}% arcane failure check (d100 {}); no active effect created, committed resources remain spent", casting.arcane_failure_percent, die.unwrap_or(0))
            } else {
                format!("One-round spell {key} completed at the next own-turn boundary; resolve native target defenses and damage now. No second action, slot or preparation spent.")
            }],
        )
    }
}
