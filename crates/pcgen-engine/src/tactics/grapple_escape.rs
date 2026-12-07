//! SRD Special Attacks, Escape from Grapple; Escape Artist, Action.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{ClassPlay, SceneActor},
    magic::{GrappleEscapeOutcome, GrappleEscapeRequest},
};
use std::collections::{BTreeMap, BTreeSet};

struct GrappleEscapeCheckSummary {
    checked_state: ClassPlay,
    facts: Vec<String>,
    modifier: i64,
    total: i64,
    own_totals: BTreeMap<String, i64>,
    opposed: BTreeMap<String, i64>,
    passed: bool,
}

fn validate_grapple_escape_preconditions(
    d: &CharacterDraft,
    r: &GrappleEscapeRequest,
    freedom_class: Option<&str>,
) -> EngineResult<(SceneActor, BTreeSet<String>)> {
    if freedom_class.is_some() && !r.spend_freedom_focus {
        return Err(EngineError::invalid_input(
            "Select a Freedom source only when actually spending focus",
        ));
    }
    if !r.actual_context
        || r.event.trim().is_empty()
        || r.event.len() > 200
        || d.class_play.combat.grapple_escapes.contains_key(&r.event)
        || r.source.trim().is_empty()
        || r.source.len() > 4000
        || !(1..=20).contains(&r.die)
        || r.opponents.is_empty()
        || r.opponents.len() > 64
    {
        return Err(EngineError::invalid_input(
            "Identify one actual Escape Artist escape, complete grappler roster, d20 and bounded source evidence",
        ));
    }
    crate::monk_actions::require_action_available(d)?;
    let state = &d.class_play;
    let actor = state
        .scene
        .actors
        .get("self")
        .filter(|actor| !actor.dead && !actor.unconscious)
        .ok_or_else(|| EngineError::missing_evidence("Register capable self"))?;
    if !state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .is_some_and(|ledger| ledger.own_turn_open)
    {
        return Err(EngineError::rule_failure(
            "Grapple escape requires an open tracked own turn",
        ));
    }
    if crate::spirit_form::incorporeal(state, "self") {
        return Err(EngineError::rule_failure(
            "Reconcile incorporeal grapple release first",
        ));
    }
    if state.scene.encounter.conditions.iter().any(|c| {
        c.name == "pinned"
            && c.remaining_seconds != Some(0)
            && (c.target == "self" || c.source == "self")
    }) {
        return Err(EngineError::rule_failure(
            "Break a pin on self first; release an opponent being pinned before attempting to escape another grapple",
        ));
    }
    let mut actual = BTreeSet::new();
    for c in state.scene.encounter.conditions.iter().filter(|c| {
        c.remaining_seconds != Some(0) && matches!(c.name.as_str(), "grappled" | "grappling")
    }) {
        let other = if c.target == "self" {
            Some(&c.source)
        } else if c.source == "self" {
            Some(&c.target)
        } else {
            None
        };
        if let Some(other) = other {
            if c.aura_radius_feet.is_some()
                || other == "self"
                || !state.scene.actors.contains_key(other)
            {
                return Err(EngineError::missing_evidence(
                    "Migrate every self grapple condition to a registered opposing creature source before native escape",
                ));
            }
            actual.insert(other.clone());
        }
    }
    let declared: BTreeSet<String> = r
        .opponents
        .iter()
        .map(|entry| entry.actor.clone())
        .collect();
    if actual.is_empty() || declared.len() != r.opponents.len() || actual != declared {
        return Err(EngineError::invalid_input(
            "Supply each current grappler exactly once, including those voluntarily not holding; omitted opponents cannot be escaped",
        ));
    }
    Ok((actor.clone(), actual))
}

fn validate_grapple_escape_destination(
    state: &ClassPlay,
    actor: &SceneActor,
    actual: &BTreeSet<String>,
    r: &GrappleEscapeRequest,
) -> EngineResult<SceneActor> {
    let mut destination = actor.clone();
    destination.x = r.x;
    destination.y = r.y;
    if !r.destination_clear
        || !(-1_000_000..=1_000_000).contains(&r.x)
        || !(-1_000_000..=1_000_000).contains(&r.y)
        || !actual.iter().any(|id| {
            state
                .scene
                .actors
                .get(id)
                .is_some_and(|other| crate::targeting::distance(&destination, other) == 5)
        })
    {
        return Err(EngineError::rule_failure(
            "Successful escape must finish in a confirmed clear space adjacent to a former opponent",
        ));
    }
    for (id, other) in &state.scene.actors {
        if id == "self"
            || crate::monk_actions::actor_plane(state, id)
                != crate::monk_actions::actor_plane(state, "self")
        {
            continue;
        }
        if i64::from(r.x) < i64::from(other.x) + i64::from(other.space)
            && i64::from(other.x) < i64::from(r.x) + i64::from(actor.space)
            && i64::from(r.y) < i64::from(other.y) + i64::from(other.space)
            && i64::from(other.y) < i64::from(r.y) + i64::from(actor.space)
        {
            return Err(EngineError::rule_failure(
                "The escape destination overlaps a registered creature on the same plane",
            ));
        }
    }
    Ok(destination)
}

impl Engine {
    fn resolve_grapple_escape_opponents(
        &self,
        d: &CharacterDraft,
        r: &GrappleEscapeRequest,
        freedom_mantle: i32,
    ) -> EngineResult<GrappleEscapeCheckSummary> {
        let state = &d.class_play;
        let mut checked_state = state.clone();
        let mut facts = Vec::new();
        if r.opponents.iter().any(|entry| entry.holding) {
            facts.extend(crate::weaken_heart::trigger_attempt(
                &mut checked_state,
                "self",
                &format!("grapple-escape:{}", r.event),
                &r.source,
            )?);
        }
        let mut check_context = d.clone();
        check_context.class_play = checked_state.clone();
        let total = self.skill_check_total(&check_context, "Escape Artist", Some(r.die), true)?
            + i64::from(freedom_mantle);
        let modifier = total - i64::from(r.die);
        let mut opposed = BTreeMap::new();
        let mut own_totals = BTreeMap::new();
        let mut passed = true;
        for entry in &r.opponents {
            let other = state
                .scene
                .actors
                .get(&entry.actor)
                .ok_or_else(|| EngineError::missing_evidence("Grappler disappeared"))?;
            crate::monk_actions::require_same_plane(state, "self", &entry.actor)?;
            if other.dead {
                return Err(EngineError::rule_failure(
                    "Reconcile the dead grappler's hold before this attempt",
                ));
            }
            if !entry.holding {
                if entry.die.is_some() || entry.modifier.is_some() || !entry.rerolls.is_empty() {
                    return Err(EngineError::invalid_input(
                        "A voluntarily nonholding opponent makes no opposed roll or reroll",
                    ));
                }
                continue;
            }
            if other.unconscious {
                return Err(EngineError::rule_failure(
                    "An unconscious opponent cannot make a holding check",
                ));
            }
            let die = entry
                .die
                .filter(|die| (1..=20).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input("Supply each holding opponent's actual grapple d20")
                })?;
            let other_modifier = entry
                .modifier
                .filter(|value| (-500..=500).contains(value))
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Supply each holding opponent's complete grapple modifier",
                    )
                })?;
            if entry.rerolls.len() > 100 {
                return Err(EngineError::invalid_input(
                    "At most 100 actual tie-break pairs can be recorded per opponent in one submission",
                ));
            }
            let mut own_total = total;
            let mut own_modifier = modifier;
            let mut reroll_index = 0usize;
            let mut result = i64::from(die) + i64::from(other_modifier);
            let mut rerolls = entry.rerolls.iter();
            while own_total == result && own_modifier == i64::from(other_modifier) {
                let pair = rerolls.next().ok_or_else(|| {
                    EngineError::invalid_input(
                        "An exact opposed tie requires the next actual self/opponent d20 pair; preserve all earlier pairs",
                    )
                })?;
                if pair.iter().any(|die| !(1..=20).contains(die)) {
                    return Err(EngineError::invalid_input(
                        "Every tie-break die must be an actual d20 from 1 to 20",
                    ));
                }
                facts.extend(crate::weaken_heart::trigger_attempt(
                    &mut checked_state,
                    "self",
                    &format!("grapple-escape:{}:{}:{reroll_index}", r.event, entry.actor),
                    &r.source,
                )?);
                reroll_index += 1;
                check_context.class_play = checked_state.clone();
                own_total =
                    self.skill_check_total(&check_context, "Escape Artist", Some(pair[0]), true)?
                        + i64::from(freedom_mantle);
                own_modifier = own_total - i64::from(pair[0]);
                result = i64::from(pair[1]) + i64::from(other_modifier);
            }
            if rerolls.next().is_some() {
                return Err(EngineError::invalid_input(
                    "Unused reroll pairs cannot replace a resolved check or improve its result",
                ));
            }
            passed &= own_total > result
                || own_total == result && own_modifier > i64::from(other_modifier);
            own_totals.insert(entry.actor.clone(), own_total);
            opposed.insert(entry.actor.clone(), result);
        }
        Ok(GrappleEscapeCheckSummary {
            checked_state,
            facts,
            modifier,
            total,
            own_totals,
            opposed,
            passed,
        })
    }

    pub fn escape_grapple_with_skill(
        &self,
        d: &CharacterDraft,
        r: &GrappleEscapeRequest,
    ) -> EngineResult<PlayResult> {
        self.escape_grapple_with_skill_from_mantle(d, r, None)
    }

    pub fn escape_grapple_with_skill_from_mantle(
        &self,
        d: &CharacterDraft,
        r: &GrappleEscapeRequest,
        freedom_class: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let (actor, actual) = validate_grapple_escape_preconditions(d, r, freedom_class)?;
        let freedom_source = if r.spend_freedom_focus {
            Some(crate::mantle_access::freedom_focus_source(
                d,
                freedom_class,
            )?)
        } else {
            None
        };
        let freedom_mantle = freedom_source
            .as_ref()
            .map_or(0, |source| source.manifester_level as i32);
        let summary = self.resolve_grapple_escape_opponents(d, r, freedom_mantle)?;
        let destination = if summary.passed {
            Some(validate_grapple_escape_destination(
                &d.class_play,
                &actor,
                &actual,
                r,
            )?)
        } else {
            None
        };
        let mut state = summary.checked_state;
        let mut facts = summary.facts;
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        if r.spend_freedom_focus {
            state.psionics.psionic_focus = None;
        }
        let mut released = Vec::new();
        if let Some(destination) = destination {
            state.scene.encounter.conditions.retain(|c| {
                let remove = matches!(c.name.as_str(), "grappled" | "grappling")
                    && (c.target == "self" && actual.contains(&c.source)
                        || c.source == "self" && actual.contains(&c.target));
                if remove {
                    released.push(c.clone());
                }
                !remove
            });
            state.scene.actors.insert("self".into(), destination);
            crate::feature_resolution::refresh_aura_conditions(&mut state);
        }
        state.combat.grapple_escapes.insert(
            r.event.clone(),
            GrappleEscapeOutcome {
                freedom_source,
                freedom_mantle,
                own_totals: summary.own_totals,
                request: r.clone(),
                seconds: state.scene.encounter.seconds,
                modifier: summary.modifier,
                total: summary.total,
                opposed: summary.opposed,
                passed: summary.passed,
                released,
            },
        );
        facts.push(format!("Escape Artist grapple escape {}: native total {}; escaped all holding opponents {}. One standard action spent on success or failure. Successful escape releases only self's roster-bound holds and moves to ({}, {}), without spending a separate move action. Complete opposing modifiers, voluntary nonholding decisions and terrain/reaction resolution remain sourced scene facts. Source: {}", r.event, summary.total, summary.passed, r.x, r.y, r.source));
        crate::feature_resolution::finish(state, summary.passed, facts)
    }
}
