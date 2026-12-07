//! SRD Track, Ranger Swift Tracker, and Druid Trackless Step.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::tracking::*;

#[derive(Debug, Clone, Copy)]
pub struct WoodlandStrideRequest<'a> {
    pub event: &'a str,
    pub steps: &'a [[i32; 2]],
    pub terrain: &'a UndergrowthPassage,
    pub route_and_interruptions_resolved: bool,
    pub source: &'a str,
    pub trail: Option<&'a WoodlandTrailChoice>,
}

#[derive(Debug, Clone, Copy)]
pub struct HideOpposedRequest<'a> {
    pub observer: &'a str,
    pub context: &'a HideContext,
    pub hide_die: u32,
    pub spot_die: u32,
    pub spot_bonus: i32,
    pub movement_penalty: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct TrackingAttemptRequest<'a> {
    pub trail_id: &'a str,
    pub event: &'a str,
    pub request: &'a TrackingRequest,
    pub recorded_event: Option<&'a str>,
    pub completed_context: bool,
    pub do_retry_search: bool,
    pub source: &'a str,
}

fn measure_woodland_stride_route(
    d: &CharacterDraft,
    actor: &pcgen_core::class_play::SceneActor,
    steps: &[[i32; 2]],
) -> EngineResult<(u64, [i32; 2], u32, u32)> {
    let turn = d
        .class_play
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .filter(|turn| turn.own_turn_open)
        .ok_or_else(|| EngineError::rule_failure("Begin the actual own turn before moving"))?
        .turn;
    let prior = d
        .class_play
        .martial_stealth
        .woodland_stride_moves
        .values()
        .filter(|movement| movement.own_turn == turn)
        .collect::<Vec<_>>();
    let used = d
        .class_play
        .combat
        .tactics
        .own_move_actions
        .filter(|(id, _)| *id == turn)
        .map_or(0, |(_, count)| count);
    if usize::try_from(used).map_err(|_| EngineError::overflow("Move count overflow"))?
        != prior.len()
    {
        return Err(EngineError::rule_failure("Other movement occurred this turn; its original diagonal history needs reconciliation before this route can resume"));
    }
    let mut diagonal = prior.iter().try_fold(0u32, |total, movement| {
        total
            .checked_add(movement.diagonal_steps)
            .ok_or_else(|| EngineError::overflow("Diagonal history overflow"))
    })?;
    let before = diagonal;
    let mut position = [actor.x, actor.y];
    let mut cost = 0u32;
    for step in steps {
        let dx = (i64::from(step[0]) - i64::from(position[0])).abs();
        let dy = (i64::from(step[1]) - i64::from(position[1])).abs();
        if step[0].unsigned_abs() > 10000
            || step[1].unsigned_abs() > 10000
            || dx > 1
            || dy > 1
            || dx + dy == 0
        {
            return Err(EngineError::invalid_input(
                "Each route step must enter an adjacent bounded grid square",
            ));
        }
        let distance = if dx == 1 && dy == 1 {
            diagonal = diagonal
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Diagonal count overflow"))?;
            if diagonal % 2 == 0 {
                10
            } else {
                5
            }
        } else {
            5
        };
        cost = cost
            .checked_add(distance)
            .ok_or_else(|| EngineError::overflow("Route cost overflow"))?;
        position = *step;
    }
    Ok((turn, position, cost, diagonal - before))
}
fn require_visual_tracking(d: &CharacterDraft) -> EngineResult<()> {
    if crate::combat::blinded(&d.class_play, "self") {
        return Err(EngineError::rule_failure("Visual physical-track reading automatically fails while blind; scent, tactile evidence or another source-specific nonvisual tracking method needs its own resolver"));
    }
    Ok(())
}

impl Engine {
    pub fn require_woodland_movement_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.martial_stealth.tracking_attempts
            != after.class_play.martial_stealth.tracking_attempts
        {
            return Err(EngineError::rule_failure("Use actual source-bound tracking attempts instead of rewriting failed checks and retry work"));
        }
        if before.class_play.martial_stealth.woodland_stride_moves
            != after.class_play.martial_stealth.woodland_stride_moves
        {
            return Err(EngineError::rule_failure(
                "Use actual Woodland Stride movement instead of rewriting route expenditure",
            ));
        }
        Ok(())
    }
    pub fn traverse_woodland_stride(
        &self,
        d: &CharacterDraft,
        event: &str,
        steps: &[[i32; 2]],
        terrain: &UndergrowthPassage,
        route_and_interruptions_resolved: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.traverse_woodland_stride_with_trail(
            d,
            WoodlandStrideRequest {
                event,
                steps,
                terrain,
                route_and_interruptions_resolved,
                source,
                trail: None,
            },
        )
    }
    pub fn traverse_woodland_stride_with_trail(
        &self,
        d: &CharacterDraft,
        request: WoodlandStrideRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let WoodlandStrideRequest {
            event,
            steps,
            terrain,
            route_and_interruptions_resolved,
            source,
            trail,
        } = request;
        crate::five_foot_step::require_no_step(&d.class_play).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        if event.trim().is_empty()
            || event.len() > 200
            || d.class_play
                .martial_stealth
                .woodland_stride_moves
                .contains_key(event)
            || source.trim().is_empty()
            || source.len() > 1000
            || steps.is_empty()
            || steps.len() > 200
            || !route_and_interruptions_resolved
        {
            return Err(EngineError::invalid_input("Identify one actual bounded route/event and source, with obstacles, occupied spaces, interruptions and opportunities resolved"));
        }
        let terrain_result = self.resolve_undergrowth(d, terrain)?;
        if !terrain_result.woodland_stride {
            return Err(EngineError::rule_failure("Woodland Stride must actually apply to this undergrowth; magical impediments and ordinary hazard movement require separate execution"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the moving character"))?;
        if actor.dead
            || actor.unconscious
            || crate::spirit_form::incorporeal(&d.class_play, "self")
            || crate::combat::blinded(&d.class_play, "self")
            || [
                "prone",
                "paralyzed",
                "bound",
                "immobilized",
                "entangled",
                "slowed",
                "fascinated",
                "panicked",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure("This route requires capable ordinary corporeal land movement; restricted movement needs its own source-specific resolver"));
        }
        if crate::mantle_confusion::confused(d, "self")
            && !d
                .class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(_, behavior)| {
                    behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
                })
        {
            return Err(EngineError::rule_failure(
                "This deliberate route while confused requires actual Act Normally behavior",
            ));
        }
        let (turn, position, mut cost, diagonal_steps) =
            measure_woodland_stride_route(d, actor, steps)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let speed = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or_else(|| EngineError::rule_data("Derived land speed unavailable"))?;
        if cost > speed {
            return Err(EngineError::rule_failure(
                "One Woodland Stride move cannot exceed current derived land speed",
            ));
        }
        let trail = trail
            .map(|choice| -> EngineResult<WoodlandTrailSnapshot> {
                if choice
                    .pass_without_trace_source
                    .as_ref()
                    .is_some_and(|source| source.trim().is_empty() || source.len() > 1000)
                {
                    return Err(EngineError::invalid_input("Identify the actual externally resolved Pass Without Trace effect, or omit that source"));
                }
                let presence = self.character_trail_presence(
                    d,
                    choice.natural_surroundings,
                    choice.deliberately_leave_trail,
                    choice.pass_without_trace_source.is_some(),
                )?;
                let size = match snapshot.size_rank {
                    0 => TrackSize::Fine,
                    1 => TrackSize::Diminutive,
                    2 => TrackSize::Tiny,
                    3 => TrackSize::Small,
                    4 => TrackSize::Medium,
                    5 => TrackSize::Large,
                    6 => TrackSize::Huge,
                    7 => TrackSize::Gargantuan,
                    8 => TrackSize::Colossal,
                    _ => {
                        return Err(EngineError::rule_data(
                            "Original movement size has no supported tracking category",
                        ))
                    }
                };
                Ok(WoodlandTrailSnapshot {
                    size: Some(size),
                    choice: choice.clone(),
                    presence,
                    druid_level: d.level_in_class("Druid"),
                    scout_level: d.level_in_class("Scout"),
                })
            })
            .transpose()?;
        if trail
            .as_ref()
            .is_some_and(|trail| trail.choice.conceal_trail == Some(true))
        {
            if trail
                .as_ref()
                .is_some_and(|trail| trail.presence != TrailPresence::Present)
            {
                return Err(EngineError::rule_failure("Trail concealment requires an actual physical trail; Trackless Step or Pass Without Trace already leaves no trackable route"));
            }
            cost = cost
                .checked_mul(2)
                .ok_or_else(|| EngineError::overflow("Concealed-trail movement cost overflow"))?;
            if cost > speed {
                return Err(EngineError::rule_failure("Concealing the trail requires half-speed movement; this route exceeds the actual movement budget"));
            }
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state).map_err(EngineError::from_legacy)?;
        crate::five_foot_step::note_movement(&mut state);
        let lost_feints =
            crate::feature_resolution::break_feints_on_route(&mut state, "self", steps);
        let mut destination = actor.clone();
        destination.x = position[0];
        destination.y = position[1];
        crate::targeting::end_turning_on_approach(&mut state, "self", actor, &destination);
        state.scene.actors.insert("self".into(), destination);
        state.martial_stealth.woodland_stride_moves.insert(
            event.into(),
            WoodlandStrideMove {
                trail,
                own_turn: turn,
                seconds: state.scene.encounter.seconds,
                from: [actor.x, actor.y],
                steps: steps.to_vec(),
                movement_cost: cost,
                diagonal_steps,
                source: source.trim().into(),
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Woodland Stride move {event}: {lost_feints} feints ended by intermediate loss of melee reach; one actual move action, {cost} feet of current speed {speed}, ending at ({},{}). This undergrowth adds no movement cost, damage or impairment; other terrain/hazards are not waived. Diagonal parity retained within this tracked turn. Actual route/interruptions source: {source}.",position[0],position[1])])
    }
    /// Resolve one observer's opposed check after the native terrain/class gate.
    pub fn resolve_hide_opposed(
        &self,
        d: &CharacterDraft,
        request: HideOpposedRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let HideOpposedRequest {
            observer,
            context,
            hide_die,
            spot_die,
            spot_bonus,
            movement_penalty,
        } = request;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        if observer == "self"
            || !d.class_play.scene.actors.contains_key(observer)
            || !(1..=20).contains(&hide_die)
            || !(1..=20).contains(&spot_die)
            || spot_bonus.unsigned_abs() > 1000
            || ![0, -5, -20].contains(&movement_penalty)
        {
            return Err(EngineError::invalid_input("Supply another registered observer, opposed d20s, a bounded Spot modifier and Hide movement penalty 0/-5/-20"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure(
                "A conscious living actor is required to hide",
            ));
        }
        let watcher = d
            .class_play
            .scene
            .actors
            .get(observer)
            .ok_or_else(|| EngineError::missing_evidence("Register observer"))?;
        crate::necromancy::require_actor(&d.class_play, observer)
            .map_err(EngineError::from_legacy)?;
        if watcher.dead
            || watcher.unconscious
            || crate::combat::condition(&d.class_play, observer, "unconscious")
            || crate::combat::blinded(&d.class_play, observer)
        {
            return Err(EngineError::rule_failure("This observer cannot make a visual Spot check; resolve any independent nonvisual senses separately instead of rolling opposed Hide/Spot"));
        }
        if crate::monk_actions::actor_plane(&d.class_play, "self")
            != crate::monk_actions::actor_plane(&d.class_play, observer)
        {
            return Err(EngineError::needs_ruling("Cross-plane observation requires a sourced perception rule before an opposed Hide check; this entry resolves same-plane vision"));
        }
        if d.class_play
            .combat
            .tactics
            .ninja_observers
            .get(observer)
            .is_some_and(|facts| {
                facts.recorded_at == d.class_play.scene.encounter.seconds && facts.nonsighted
            })
        {
            return Err(EngineError::rule_failure("Current observer facts use nonvisual perception; Hide/Spot cannot decide that sense's detection rules"));
        }
        let eligibility = self.hide_eligibility(d, context)?;
        if !eligibility.allowed {
            return Err(EngineError::rule_failure(
                eligibility
                    .reason
                    .unwrap_or_else(|| "Hiding is not permitted".into()),
            ));
        }
        let hide = self
            .skill_check_total(d, "Hide", Some(hide_die), true)
            .map_err(EngineError::from_legacy)?
            + i64::from(eligibility.diversion_penalty)
            + i64::from(movement_penalty);
        let spot_adjustment =
            i64::from(
                crate::necromancy::ability_delta(&d.class_play, observer, "WIS")
                    .map_err(EngineError::from_legacy)?,
            ) - i64::from(crate::necromancy::negative_levels(&d.class_play, observer))
                - i64::from(crate::combat::ability_check_condition_penalty(
                    &d.class_play,
                    observer,
                ))
                - i64::from(crate::spellthief::cursed_blow_penalty(
                    &d.class_play,
                    observer,
                ))
                - if crate::combat::condition(&d.class_play, observer, "fascinated") {
                    4
                } else {
                    0
                }
                - i64::from(crate::combat::condition(&d.class_play, observer, "dazzled"));
        let spot_bonus = i64::from(spot_bonus) + spot_adjustment;
        let spot = i64::from(spot_die) + spot_bonus;
        let hide_bonus = hide - i64::from(hide_die);
        if hide == spot && hide_bonus == spot_bonus {
            return Err(EngineError::rule_failure(
                "Opposed Hide/Spot totals and modifiers tie; reroll both checks",
            ));
        }
        let hidden = hide > spot || hide == spot && hide_bonus > spot_bonus;
        crate::primitives::sla::finish_checked(d.class_play.clone(),hidden,vec![format!("Hide vs observer {observer}: {hide} against Spot {spot}; hidden {hidden}. Camouflage {}, Hide in Plain Sight {}; diversion {}, movement {}. Ties use higher modifier; natural 1/20 do not automatically decide skill checks.",eligibility.camouflage,eligibility.hide_in_plain_sight,eligibility.diversion_penalty,movement_penalty),"This resolves one observer's check only; it does not grant invisibility, update attacks or execute movement. Spot modifiers include observer distance/senses and must be sourced in the scene.".into()])
    }
    pub fn resolve_recorded_woodland_tracking(
        &self,
        d: &CharacterDraft,
        event: &str,
        r: &TrackingRequest,
    ) -> EngineResult<TrackingResult> {
        let movement = d
            .class_play
            .martial_stealth
            .woodland_stride_moves
            .get(event)
            .ok_or_else(|| {
                EngineError::missing_evidence("Select an actual retained Woodland Stride route")
            })?;
        let trail = movement.trail.as_ref().ok_or_else(|| {
            EngineError::missing_evidence("This older route has no original trail snapshot; current abilities cannot reconstruct its past footprints")
        })?;
        if r.trail.creatures != 1 {
            return Err(EngineError::invalid_input(
                "This retained route records one character, not a combined group trail",
            ));
        }
        let elapsed = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_sub(movement.seconds)
            .ok_or_else(|| {
                EngineError::rule_failure("The tracking time precedes this original route")
            })?;
        let mut request = r.clone();
        request.trail.presence = trail.presence;
        request.trail.largest_size = trail.size.ok_or_else(|| {
            EngineError::missing_evidence("This older route has no original size snapshot; current shape or a supplied size cannot reconstruct old footprints")
        })?;
        request.trail.age_hours = u32::try_from(elapsed / 3600)
            .map_err(|_| EngineError::overflow("Recorded trail age overflow"))?;
        request.trail.hidden_trail = trail.choice.conceal_trail == Some(true);
        self.resolve_tracking(d, &request)
    }
    /// Capture the character's trail when traversing this terrain. A later
    /// change of class or choice cannot retroactively create footprints.
    pub fn character_trail_presence(
        &self,
        d: &CharacterDraft,
        natural_surroundings: bool,
        deliberately_leave_trail: bool,
        pass_without_trace: bool,
    ) -> EngineResult<TrailPresence> {
        if pass_without_trace || crate::warlock_skill_invocations::active(d, "Entropic Warding") {
            return Ok(TrailPresence::PassWithoutTrace);
        }
        let s = self.evaluate(d);
        if !s.is_available() {
            return Err(EngineError::rule_failure(s.diagnostics.join("; ")));
        }
        Ok(
            if natural_surroundings
                && !deliberately_leave_trail
                && (d.level_in_class("Scout") >= 3
                    || s.active_abilities
                        .iter()
                        .any(|id| id == "druid_~_trackless_step"))
            {
                TrailPresence::TracklessStep
            } else {
                TrailPresence::Present
            },
        )
    }

    pub fn perform_tracking_attempt(
        &self,
        d: &CharacterDraft,
        attempt: TrackingAttemptRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let TrackingAttemptRequest {
            trail_id,
            event,
            request: r,
            recorded_event,
            completed_context,
            do_retry_search,
            source,
        } = attempt;
        require_visual_tracking(d)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the actual tracker"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure(
                "An actual tracking attempt requires a conscious living tracker",
            ));
        }
        if trail_id.trim().is_empty()
            || trail_id.len() > 200
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 4000
            || !completed_context
            || d.class_play
                .martial_stealth
                .tracking_attempts
                .values()
                .flatten()
                .any(|attempt| attempt.event == event)
        {
            return Err(EngineError::invalid_input("Identify one stable actual trail and unique check event, with actual task/travel circumstances and source confirmed"));
        }
        if recorded_event.is_some_and(|event| trail_id != format!("woodland:{event}")) {
            return Err(EngineError::invalid_input("A recorded Woodland route uses its original woodland:event trail identity for retry history"));
        }
        // Validate current skill-use capability before any submitted long work
        // could expire the condition that originally prevented starting it.
        self.skill_check_total(d, "Survival", Some(r.die), true)
            .map_err(EngineError::from_legacy)?;
        let previous = d
            .class_play
            .martial_stealth
            .tracking_attempts
            .get(trail_id)
            .and_then(|attempts| attempts.last());
        let required = previous
            .filter(|attempt| !attempt.success && attempt.blocked.is_none())
            .map_or(0, |attempt| attempt.retry_search_seconds);
        if required > 0 && !do_retry_search {
            return Err(EngineError::rule_failure(format!("Retrying this actual trail requires {required} seconds of active search; mere elapsed clock time is not recorded search work")));
        }
        if required == 0 && do_retry_search {
            return Err(EngineError::rule_failure(
                "No failed valid check on this trail requires retry search work",
            ));
        }
        let mut context = d.clone();
        let mut facts = Vec::new();
        if required > 0 {
            crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
            crate::reactive_actions::spend_full_round_action(&mut context.class_play)
                .map_err(EngineError::from_legacy)?;
            let elapsed = self.advance_ability_time(&context, required)?;
            context.class_play = elapsed.state;
            facts.extend(elapsed.facts);
            facts.push(format!("Completed {required} seconds of active retry search for trail {trail_id}; initial full-round work action spent. Intervening turns and uninterrupted work were confirmed by source {source}."));
        } else if !r.following {
            crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
            crate::reactive_actions::spend_full_round_action(&mut context.class_play)
                .map_err(EngineError::from_legacy)?;
            facts.push("Finding tracks: initial full-round action spent. Followed-mile travel, where selected, remains an actual external task fact.".into());
        }
        let result = if let Some(event) = recorded_event {
            self.resolve_recorded_woodland_tracking(&context, event, r)?
        } else {
            self.resolve_tracking(&context, r)?
        };
        let snapshot = self.evaluate(&context);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let roll = TrackingRollSnapshot {
            die: r.die,
            survival_bonus: result.survival_bonus,
            favored_enemy_bonus: result.favored_enemy_bonus,
            pace_penalty: result.pace_penalty,
            pace: r.pace,
            following: r.following,
            indoors: r.indoors,
            ranger_level: context.level_in_class("Ranger"),
            track_granted: snapshot.active_abilities.iter().any(|id| id == "track"),
            swift_tracker_granted: snapshot
                .active_abilities
                .iter()
                .any(|id| id == "ranger_~_swift_tracker"),
            enemy_type: r
                .tracked_enemy
                .as_ref()
                .map(|enemy| enemy.creature_type.clone()),
            enemy_subtypes: r
                .tracked_enemy
                .as_ref()
                .map_or_else(Vec::new, |enemy| enemy.subtypes.clone()),
        };
        let mut state = context.class_play;
        let retry = if result.reason.is_none() {
            result.retry_search_seconds
        } else {
            0
        };
        state
            .martial_stealth
            .tracking_attempts
            .entry(trail_id.into())
            .or_default()
            .push(TrackingAttempt {
                roll: Some(roll),
                event: event.into(),
                seconds: state.scene.encounter.seconds,
                difficulty: result.difficulty,
                total: result.total,
                success: result.success,
                blocked: result.reason.clone(),
                retry_search_seconds: retry,
                completed_retry_search_seconds: required,
                previous_attempt: previous.map(|attempt| attempt.event.clone()),
                source: source.trim().into(),
            });
        facts.push(format!("Actual tracking {event}, trail {trail_id}: total {} vs DC {}, success {}, next active retry search {retry} seconds. Swift Tracker modifies tracking pace, not this search requirement. Blocked reason: {:?}. Trail/weather/age facts describe the time of this completed check.",result.total,result.difficulty,result.success,result.reason));
        crate::primitives::sla::finish_checked(state, result.success, facts)
    }
    /// Resolve finding a trail or following one mile; callers schedule another
    /// check when conditions change. Does not advance the travel clock.
    pub fn resolve_tracking(
        &self,
        d: &CharacterDraft,
        r: &TrackingRequest,
    ) -> EngineResult<TrackingResult> {
        require_visual_tracking(d)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        if !(1..=20).contains(&r.die) {
            return Err(EngineError::invalid_input("Supply a d20 roll from 1 to 20"));
        }
        if r.trail.creatures == 0 {
            return Err(EngineError::invalid_input(
                "A trail requires at least one creature",
            ));
        }
        let mut evaluated = d.clone();
        if !evaluated
            .skills
            .keys()
            .any(|k| k.eq_ignore_ascii_case("Survival"))
        {
            evaluated.skills.insert("Survival".into(), 0.0);
        }
        let s = self.evaluate(&evaluated);
        if !s.is_available() {
            return Err(EngineError::rule_failure(s.diagnostics.join("; ")));
        }
        let has = |id: &str| s.active_abilities.iter().any(|a| a == id);
        let swift = has("ranger_~_swift_tracker");
        let pace_penalty = if !r.following {
            0
        } else {
            match r.pace {
                TrackingPace::Half => 0,
                TrackingPace::Normal => {
                    if swift {
                        0
                    } else {
                        -5
                    }
                }
                TrackingPace::Double => {
                    if swift {
                        -10
                    } else {
                        -20
                    }
                }
            }
        };
        let t = &r.trail;
        let base = match t.surface {
            TrackSurface::VerySoft => 5,
            TrackSurface::Soft => 10,
            TrackSurface::Firm => 15,
            TrackSurface::Hard => 20,
        };
        let size = match t.largest_size {
            TrackSize::Fine => 8,
            TrackSize::Diminutive => 4,
            TrackSize::Tiny => 2,
            TrackSize::Small => 1,
            TrackSize::Medium => 0,
            TrackSize::Large => -1,
            TrackSize::Huge => -2,
            TrackSize::Gargantuan => -4,
            TrackSize::Colossal => -8,
        };
        let visibility = if t.moonless_or_overcast_night {
            6
        } else if t.moonlight || t.fog_or_precipitation {
            3
        } else {
            0
        };
        let difficulty = i64::from(base + size + visibility) - i64::from(t.creatures / 3)
            + i64::from(t.age_hours / 24)
            + i64::from(t.rain_hours)
            + if t.fresh_snow { 10 } else { 0 }
            + if t.hidden_trail { 5 } else { 0 };
        let skill_total = self
            .skill_check_total(&evaluated, "Survival", Some(r.die), true)
            .map_err(EngineError::from_legacy)?;
        let survival_bonus = i32::try_from(skill_total - i64::from(r.die))
            .map_err(|_| EngineError::overflow("Tracking Survival modifier overflow"))?;
        let favored_enemy_bonus = r
            .tracked_enemy
            .as_ref()
            .map(|target| {
                self.favored_enemy_skill_bonus(d, target, "Survival")
                    .map_err(EngineError::from_legacy)
            })
            .transpose()?
            .unwrap_or(0);
        let total = i64::from(favored_enemy_bonus) + skill_total + i64::from(pace_penalty);
        let reason = if !matches!(t.presence, TrailPresence::Present) {
            Some("No physical trail is available to this tracking check".into())
        } else if r.following && difficulty > 10 && !has("track") {
            Some("Following tracks above DC 10 requires Track".into())
        } else {
            None
        };
        let success = reason.is_none() && total >= difficulty;
        Ok(TrackingResult {
            difficulty,
            survival_bonus,
            favored_enemy_bonus,
            pace_penalty,
            total,
            success,
            retry_search_seconds: if success || reason.is_some() {
                0
            } else if r.indoors {
                600
            } else {
                3600
            },
            reason,
        })
    }
}

impl Engine {
    /// Resolve only the impairments caused by this undergrowth. Other terrain
    /// costs and hazards remain independent and must not be passed as these.
    pub fn resolve_undergrowth(
        &self,
        d: &CharacterDraft,
        r: &UndergrowthPassage,
    ) -> EngineResult<UndergrowthResolution> {
        if r.ordinary_movement_cost == 0 {
            return Err(EngineError::invalid_input("Movement cost must be positive"));
        }
        let s = self.evaluate(d);
        if !s.is_available() {
            return Err(EngineError::rule_failure(s.diagnostics.join("; ")));
        }
        let woodland_stride = r.undergrowth
            && !r.magically_impedes_movement
            && (s
                .active_abilities
                .iter()
                .any(|id| id == "druid_~_woodland_stride" || id == "ranger_~_woodland_stride")
                || d.level_in_class("Scout") >= 6
                    && crate::scout::lightly_equipped(d, &s.equipment));
        Ok(UndergrowthResolution {
            woodland_stride,
            movement_cost: if woodland_stride {
                1
            } else {
                r.ordinary_movement_cost
            },
            damage: if woodland_stride {
                0
            } else {
                r.ordinary_damage
            },
            impairments: if woodland_stride {
                Vec::new()
            } else {
                r.ordinary_impairments.clone()
            },
        })
    }

    /// Eligibility for Hide against one observer. Resolve the opposed skill
    /// rolls separately after this gate; camouflage does not grant invisibility.
    pub fn hide_eligibility(
        &self,
        d: &CharacterDraft,
        r: &HideContext,
    ) -> EngineResult<HideEligibility> {
        let s = self.evaluate(d);
        if !s.is_available() {
            return Err(EngineError::rule_failure(s.diagnostics.join("; ")));
        }
        let has = |id: &str| s.active_abilities.iter().any(|a| a == id);
        let scout_equipped = crate::scout::lightly_equipped(d, &s.equipment);
        let camouflage = r.natural_terrain
            && (has("ranger_~_camouflage") || d.level_in_class("Scout") >= 8 && scout_equipped);
        let hide_in_plain_sight = r.natural_terrain
            && (has("ranger_~_hide_in_plain_sight")
                || d.level_in_class("Scout") >= 14 && scout_equipped);
        let using_diversion =
            r.observed && !hide_in_plain_sight && r.diversion && r.hiding_place_reachable;
        let reason = if !r.cover_or_concealment && !camouflage {
            Some("Hiding requires cover or concealment in this terrain".into())
        } else if r.observed && !hide_in_plain_sight && !using_diversion {
            Some("The observer must be distracted and a hiding place reachable".into())
        } else {
            None
        };
        Ok(HideEligibility {
            allowed: reason.is_none(),
            camouflage,
            hide_in_plain_sight,
            diversion_penalty: if using_diversion { -10 } else { 0 },
            reason,
        })
    }
}

impl Engine {
    pub fn record_entropic_trail_segment(
        &self,
        d: &CharacterDraft,
        segment: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if segment.trim().is_empty()
            || segment.len() > 500
            || d.class_play
                .combat
                .tactics
                .entropic_trail_segments
                .contains_key(segment)
        {
            return Err(EngineError::invalid_input(
                "Identify a new specific journey segment, not an existing historical segment",
            ));
        }
        if !crate::warlock_skill_invocations::active(d, "Entropic Warding") {
            return Err(EngineError::rule_failure("Entropic Warding must be active and unsuppressed when this trail segment is traversed"));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .entropic_trail_segments
            .insert(segment.into(), state.scene.encounter.seconds);
        crate::primitives::sla::finish_checked(state,true,vec![format!("Journey segment {segment}: no footprints or trackable scent laid by self while Entropic Warding was active. This does not erase earlier trails.")])
    }
    pub fn entropic_scent_interaction(
        &self,
        d: &CharacterDraft,
        segment: Option<&str>,
        ordinary_success: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let (success, fact) = if let Some(segment) = segment {
            let protected = d
                .class_play
                .combat
                .tactics
                .entropic_trail_segments
                .contains_key(segment);
            (ordinary_success && !protected,format!("Scent tracking of segment {segment}: protected when traversed {protected}. Protected segments remain without trackable scent after the invocation expires; older or unrecorded segments receive no inferred protection."))
        } else {
            (ordinary_success,"Scent detection uses its ordinary result: Entropic Warding does not prevent detecting the creature by scent.".into())
        };
        crate::primitives::sla::finish_checked(d.class_play.clone(),success,vec![fact,"Ordinary scent range, wind, odor strength and checks are supplied by the existing scene resolution; this operation applies only Entropic Warding's tracking/detection distinction.".into()])
    }
}
