//! PHB II pp.27-28: Shield Block, Bulwark of Defense and Vigilant Defender.

#[path = "ledger.rs"]
pub mod ledger;

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::movement::LandMovementContext;
pub(crate) use pcgen_engine_core::play_queries::knight_defense::{land_movement, lawful};
pub(crate) fn bulwark_active(d: &CharacterDraft) -> bool {
    d.level_in_class("Knight") >= 3
        && d.class_play
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| !actor.dead && !actor.unconscious)
        && !["stunned", "paralyzed", "helpless", "fascinated"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
}

#[derive(Debug, Clone, Copy)]
pub struct KnightTumbleRequest<'a> {
    pub event: &'a str,
    pub opponent: &'a str,
    pub turn_id: &'a str,
    pub base_dc: u32,
    pub die: u32,
    pub modifier: i32,
    pub ranks: f64,
    pub source: &'a str,
    pub actual_context: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct KnightFoePathRequest<'a> {
    pub opponent: &'a str,
    pub turn_id: &'a str,
    pub event: &'a str,
    pub steps: &'a [pcgen_core::knight_tumble::KnightPathStep],
    pub source: &'a str,
    pub move_available: bool,
    pub ordinary_land: bool,
    pub opportunities_resolved: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct KnightMixedPathPlanRequest<'a> {
    pub event: &'a str,
    pub opponent: &'a str,
    pub turn_id: &'a str,
    pub steps: &'a [pcgen_core::knight_tumble::KnightPathStep],
    pub speed: pcgen_core::knight_tumble::KnightTumbleSpeed,
    pub task: pcgen_core::knight_tumble::KnightTumbleTask,
    pub start_threatened: bool,
    pub source: &'a str,
    pub before_roll: bool,
}

#[derive(Debug, Clone, Copy)]
struct KnightPathEvalInput<'a> {
    opponent: &'a str,
    turn_id: &'a str,
    event: &'a str,
    steps: &'a [pcgen_core::knight_tumble::KnightPathStep],
    from: [i32; 2],
    tumble_speed: Option<pcgen_core::knight_tumble::KnightTumbleSpeed>,
    plan: Option<&'a pcgen_core::knight_tumble::KnightPathPlan>,
    diagonal_before: u32,
}

struct KnightPathEvalOutcome {
    diagonals: u32,
    base_cost: u32,
    movement_cost: u32,
    terrain_cost: u32,
    stopped_before_occupied: Option<[i32; 2]>,
    executed_steps: u32,
    to: [i32; 2],
}

impl Engine {
    /// PHB II p.27: each distinct violation spends a use, or causes a fixed
    /// -2 attack/save penalty for the rest of the day when no use is available.
    pub fn record_knight_code_violation(
        &self,
        d: &CharacterDraft,
        event: &str,
        reason: pcgen_core::tactics::KnightCodeViolation,
    ) -> EngineResult<PlayResult> {
        if !lawful(d) {
            return Err(EngineError::rule_failure(
                "Nonlawful ex-knights no longer take Knight's Code penalties (PHB II p.30)",
            ));
        }
        if d.level_in_class("Knight") == 0 {
            return Err(EngineError::rule_failure(
                "Record a unique code-violation event for a character with Knight levels",
            ));
        }
        if event.trim().is_empty()
            || event.len() > 200
            || d.class_play
                .combat
                .tactics
                .knight_code_events
                .contains(event)
        {
            return Err(EngineError::invalid_input(
                "Record a unique code-violation event for a character with Knight levels",
            ));
        }
        let cap = self
            .class_feature_values(d)?
            .into_iter()
            .find(|feature| feature.class_id == "Knight" && feature.name == "Knight's Challenge")
            .and_then(|feature| feature.daily_uses)
            .unwrap_or(0)
            .checked_add(d.class_play.combat.tactics.extra_challenge)
            .ok_or_else(|| EngineError::overflow("Challenge budget overflow"))?;
        let mut state = d.class_play.clone();
        let spent = state
            .scene
            .resources
            .daily
            .get("Knight: Knight's Challenge")
            .copied()
            .unwrap_or(0);
        let consequence = if spent < cap {
            state.scene.resources.daily.insert(
                "Knight: Knight's Challenge".into(),
                spent
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Challenge use overflow"))?,
            );
            "one Knight's Challenge use lost"
        } else {
            state
                .scene
                .resources
                .daily
                .insert("knight_code_penalty".into(), 1);
            "-2 on attack rolls and saving throws for the rest of the day; repeated violations do not multiply this fixed penalty"
        };
        state.combat.tactics.knight_code_events.insert(event.into());
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Knight's Code {reason:?}, event {event}: {consequence}."
            )],
        )
    }

    /// PHB II p.28: three class slots; all ordinary prerequisites still apply.
    /// Recording/backfill qualification is retained without inventing past stats.
    pub fn select_knight_bonus_feat(
        &self,
        d: &CharacterDraft,
        slot: u32,
        feat: pcgen_core::tactics::KnightBonusFeat,
    ) -> EngineResult<CharacterDraft> {
        let slot_levels = crate::bonus_feats::knight_bonus_feat_levels(self.pack());
        if !slot_levels.contains(&slot) || d.level_in_class("Knight") < slot {
            return Err(EngineError::rule_failure(format!(
                "Choose an acquired Knight level {} bonus slot",
                crate::bonus_feats::format_level_list(slot_levels, "or")
            )));
        }
        if d.knight_bonus_feats.contains_key(&slot) {
            return Err(EngineError::rule_failure(
                "This acquired Knight bonus feat is already recorded",
            ));
        }
        let entity = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case(feat.name())
            })
            .ok_or_else(|| EngineError::rule_data("Bonus feat is absent from the active rules"))?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if snapshot.active_abilities.contains(&entity.id.key) {
            return Err(EngineError::rule_failure("The character already has this feat; multiple Weapon Focus targets need a separate implementation"));
        }
        let state = self.apply_effects(d);
        let mut qualification = d.clone();
        qualification.stats = snapshot.stats.clone();
        for requirement in &entity.requirements {
            match crate::effects::predicate_result(Some(requirement), &qualification, &state) {
                Some(true) => {}
                Some(false) => {
                    return Err(EngineError::rule_failure(format!(
                        "Prerequisite not met for {}",
                        feat.name()
                    )))
                }
                None => {
                    return Err(EngineError::missing_evidence(format!(
                        "Prerequisite data is unresolved for {}",
                        feat.name()
                    )))
                }
            }
        }
        if feat == pcgen_core::tactics::KnightBonusFeat::WeaponFocusLance
            && !self
                .pack()
                .equipment
                .values()
                .any(|weapon| weapon.name.eq_ignore_ascii_case("Lance"))
        {
            return Err(EngineError::rule_data(
                "Lance weapon data is required for the fixed Weapon Focus selection",
            ));
        }
        let mut result = d.clone();
        result.knight_bonus_feats.insert(
            slot,
            pcgen_core::tactics::KnightFeatAcquisition {
                feat,
                recorded_character_level: d.total_level(),
                scores_at_recording: snapshot.stats,
                bab_at_recording: snapshot.base_attack_bonus,
                skill_ranks_at_recording: d.skills.clone(),
                held_abilities_at_recording: state.active_abilities,
            },
        );
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }

    pub(crate) fn knight_lance_focus_bonus(&self, d: &CharacterDraft, weapon: &str) -> i32 {
        let slot_levels = crate::bonus_feats::knight_bonus_feat_levels(self.pack());
        if weapon.eq_ignore_ascii_case("Lance")
            && d.knight_bonus_feats.iter().any(|(level, choice)| {
                slot_levels.contains(level)
                    && d.level_in_class("Knight") >= *level
                    && choice.feat == pcgen_core::tactics::KnightBonusFeat::WeaponFocusLance
            })
        {
            1
        } else {
            0
        }
    }

    pub fn clear_land_movement(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.land_movement = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec![
                "Land-speed conditions cleared; movement reports the unencumbered speed again."
                    .into(),
            ],
        )
    }
    pub fn record_land_movement(
        &self,
        d: &CharacterDraft,
        context: LandMovementContext,
    ) -> EngineResult<PlayResult> {
        // Derive with the new load already present: Monk/Barbarian class
        // movement eligibility depends on that load before armor/load slowing.
        let mut working = d.clone();
        working.class_play.combat.land_movement = Some(context.clone());
        let snapshot = self.evaluate(&working);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let speed = snapshot.movement.get("walk").copied().unwrap_or(0);
        let load = context.load;
        let mut state = d.class_play.clone();
        state.combat.land_movement = Some(context);
        crate::feature_resolution::finish(state,true,vec![format!("Recorded {load:?} load; derived land speed {speed} feet after current class eligibility and armor/load constraints. Other speed restrictions and armor classifications remain as recorded.")])
    }

    pub fn designate_shield_block(
        &self,
        d: &CharacterDraft,
        opponent: &str,
        during_own_action: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Knight") < 2 || !during_own_action {
            return Err(EngineError::rule_failure("Designate a Shield Block opponent during the knight's own action at Knight level 2 or higher"));
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or_else(|| {
                EngineError::rule_failure("Open the actual own turn before choosing a Shield Block opponent; the action-context checkbox does not create an own turn")
            })?
            .turn;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "A conscious, unfascinated knight is required",
            ));
        }
        if opponent == "self" || !d.class_play.scene.actors.contains_key(opponent) {
            return Err(EngineError::invalid_input(
                "Choose a separate registered opponent",
            ));
        }
        let next_ledger = ledger::prepare_tactics_ledger(d)?;
        let mut state = d.class_play.clone();
        state.combat.tactics.shield_block_target = Some(opponent.into());
        state.combat.tactics.shield_block_designated_turn = Some(turn);
        let play = crate::feature_resolution::finish(state,true,vec![format!("Shield Block opponent designated: {opponent}, during actual own turn {turn}. A usable shield is required for the AC benefit. Designation spends no additional action and persists until changed; it does not grant a free attack or shield.")])?;
        ledger::finalize_shield_block_ledger(self, d, next_ledger, opponent, play)
    }

    pub fn knight_shield_block_bonus(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        touch_attack: bool,
    ) -> EngineResult<i32> {
        if crate::spirit_form::active(&d.class_play) {
            return Ok(0);
        }
        let level = d.level_in_class("Knight");
        if level < 2
            || touch_attack
            || d.class_play.combat.tactics.shield_block_target.as_deref() != Some(attacker)
        {
            return Ok(0);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let shield = snapshot.equipment.iter().any(|item| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Shield"))
                && !item.location.as_deref().is_some_and(|location| {
                    location.eq_ignore_ascii_case("Carried")
                        || location.eq_ignore_ascii_case("Not Carried")
                })
        });
        Ok(if !shield {
            0
        } else if level >= 20 {
            3
        } else if level >= 11 {
            2
        } else {
            1
        })
    }

    /// Defense query for the active knight; base AC comes from the snapshot.
    /// Shield Block remains a shield bonus and does not apply to ordinary touch AC.
    pub fn knight_ac_against(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        touch_attack: bool,
    ) -> EngineResult<i32> {
        if !d.class_play.scene.actors.contains_key(attacker) {
            return Err(EngineError::invalid_input("Unknown attacker"));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let mut ac = if touch_attack {
            snapshot.touch_ac
        } else {
            snapshot.armor_class
        };
        ac +=
            self.spirit_blessing_ac_delta(d, attacker, [snapshot.armor_class, snapshot.touch_ac])?;
        if touch_attack && crate::spirit_form::incorporeal(&d.class_play, attacker) {
            ac += (if crate::shield::active(&d.class_play, "self") {
                4
            } else {
                0
            })
            .max(crate::native_powers::force_screen_bonus(
                &d.class_play,
                "self",
            ));
        }
        ac += self.knight_shield_block_bonus(d, attacker, touch_attack)?;
        ac += self.inspire_heroics_ac_bonus(d, "self", false);
        let helpless = crate::combat::helpless(&d.class_play, "self");
        let stunned = crate::combat::condition(&d.class_play, "self", "stunned");
        let dex = (*snapshot
            .stats
            .get("DEX")
            .ok_or_else(|| EngineError::missing_evidence("Dexterity unavailable"))?
            - 10)
            .div_euclid(2);
        if helpless {
            ac += -5 - dex;
        }
        if stunned {
            ac -= 2 + if helpless { 0 } else { dex.max(0) };
        }
        if crate::combat::blinded(&d.class_play, "self") {
            ac -= 2 + if helpless || stunned { 0 } else { dex.max(0) };
        }
        Ok(ac)
    }

    /// Starting-threat eligibility is a GM fact until full weapon-reach and
    /// threatened-square geometry are available. Record each enemy turn once.
    pub fn begin_knight_foe_turn(
        &self,
        d: &CharacterDraft,
        opponent: &str,
        turn_id: &str,
        started_threatened: bool,
    ) -> EngineResult<PlayResult> {
        if d.level_in_class("Knight") < 3 {
            return Err(EngineError::rule_failure(
                "Record a distinct opponent turn for a Knight of level 3 or higher",
            ));
        }
        if opponent == "self"
            || !d.class_play.scene.actors.contains_key(opponent)
            || turn_id.trim().is_empty()
            || turn_id.len() > 200
        {
            return Err(EngineError::invalid_input(
                "Record a distinct opponent turn for a Knight of level 3 or higher",
            ));
        }
        if d.encounter_ledger.has_knight_foe_turn(opponent, turn_id)
            || d.class_play
                .combat
                .tactics
                .knight_foe_turns
                .get(opponent)
                .is_some_and(|turn| !turn.ended || turn.turn_id == turn_id)
        {
            return Err(EngineError::rule_failure("End this opponent's current turn before recording another, and never reuse an earlier actual turn identity"));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.insert_knight_foe_turn(opponent, turn_id);
        if let Some(previous) = state.combat.tactics.knight_foe_turns.get(opponent) {
            ledger.insert_knight_foe_turn(opponent, &previous.turn_id);
        }
        state.combat.tactics.knight_foe_turns.insert(
            opponent.into(),
            pcgen_core::tactics::KnightFoeTurn {
                ended: false,
                started_seconds: Some(state.scene.encounter.seconds),
                turn_id: turn_id.into(),
                started_threatened,
            },
        );
        crate::feature_resolution::finish_ledger(state, ledger, true, vec![format!("{opponent} turn {turn_id}: started in knight's threatened area: {started_threatened}.")])
    }

    pub fn knight_terrain_cost(
        &self,
        d: &CharacterDraft,
        opponent: &str,
        turn_id: &str,
        base_feet: u32,
        square_threatened: bool,
        already_difficult: bool,
    ) -> EngineResult<pcgen_core::tactics::KnightTerrainCost> {
        if base_feet == 0 || base_feet > 10000 {
            return Err(EngineError::invalid_input(
                "Supply a positive movement cost up to 10,000 feet",
            ));
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .knight_foe_turns
            .get(opponent)
            .filter(|turn| turn.turn_id == turn_id && !turn.ended)
            .ok_or_else(|| {
                EngineError::rule_failure("Record this opponent's current open turn start")
            })?;
        let _knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let active = bulwark_active(d);
        let difficult = already_difficult || active && turn.started_threatened && square_threatened;
        Ok(pcgen_core::tactics::KnightTerrainCost {
            difficult_terrain: difficult,
            movement_feet: base_feet * if difficult { 2 } else { 1 },
            permits_five_foot_step: !difficult,
            permits_charge_or_run: !difficult,
        })
    }

    pub fn vigilant_defender_dc(
        &self,
        d: &CharacterDraft,
        base_dc: u32,
        avoids_knight_opportunity: bool,
    ) -> EngineResult<u32> {
        let level = d.level_in_class("Knight");
        base_dc
            .checked_add(if level >= 5 && avoids_knight_opportunity {
                level
            } else {
                0
            })
            .ok_or_else(|| EngineError::overflow("Tumble DC overflow"))
    }
    pub fn end_knight_foe_turn(
        &self,
        d: &CharacterDraft,
        opponent: &str,
        turn_id: &str,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        let turn = state
            .combat
            .tactics
            .knight_foe_turns
            .get_mut(opponent)
            .filter(|turn| turn.turn_id == turn_id && !turn.ended)
            .ok_or_else(|| EngineError::rule_failure("Select this opponent's current open turn"))?;
        turn.ended = true;
        crate::feature_resolution::finish(state,true,vec![format!("Opponent {opponent} turn {turn_id} ended. Its earlier Tumble and terrain evidence cannot transfer to a later turn.")])
    }
    pub fn resolve_knight_tumble(
        &self,
        d: &CharacterDraft,
        req: KnightTumbleRequest<'_>,
    ) -> EngineResult<PlayResult> {
        self.resolve_knight_tumble_inner(d, req, None, None)
    }
    pub fn resolve_knight_tumble_with_speed(
        &self,
        d: &CharacterDraft,
        req: KnightTumbleRequest<'_>,
        speed: pcgen_core::knight_tumble::KnightTumbleSpeed,
    ) -> EngineResult<PlayResult> {
        self.resolve_knight_tumble_inner(d, req, Some(speed), None)
    }
    pub fn resolve_knight_tumble_for_task(
        &self,
        d: &CharacterDraft,
        req: KnightTumbleRequest<'_>,
        speed: pcgen_core::knight_tumble::KnightTumbleSpeed,
        task: pcgen_core::knight_tumble::KnightTumbleTask,
    ) -> EngineResult<PlayResult> {
        self.resolve_knight_tumble_inner(d, req, Some(speed), Some(task))
    }
    fn resolve_knight_tumble_inner(
        &self,
        d: &CharacterDraft,
        req: KnightTumbleRequest<'_>,
        speed: Option<pcgen_core::knight_tumble::KnightTumbleSpeed>,
        task: Option<pcgen_core::knight_tumble::KnightTumbleTask>,
    ) -> EngineResult<PlayResult> {
        let KnightTumbleRequest {
            event,
            opponent,
            turn_id,
            base_dc,
            die,
            modifier,
            ranks,
            source,
            actual_context,
        } = req;
        if task == Some(pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace)
            && base_dc < 25
        {
            return Err(EngineError::rule_failure("Tumbling through this enemy-occupied space requires the original base DC of at least 25 before Knight level; resolve exceptional DC reductions separately"));
        }
        if !actual_context
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 4000
            || !(1..=20).contains(&die)
            || !(-1000..=1000).contains(&modifier)
            || !ranks.is_finite()
            || !(1.0..=1000.0).contains(&ranks)
            || !(15..=10000).contains(&base_dc)
            || d.class_play.combat.knight_tumble_checks.contains_key(event)
        {
            return Err(EngineError::invalid_input("Identify one new actual trained Tumble movement event, valid native DC/die, complete modifier and rank/action/threat source evidence"));
        }
        if d.level_in_class("Knight") < 5 || opponent == "self" {
            return Err(EngineError::rule_failure(
                "This check avoids an acquired Knight 5 Vigilant Defender's opportunity attack",
            ));
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .knight_foe_turns
            .get(opponent)
            .filter(|turn| turn.turn_id == turn_id && !turn.ended)
            .ok_or_else(|| {
                EngineError::rule_failure("Record the opponent's actual current turn first")
            })?;
        if turn.started_seconds.is_none() {
            return Err(EngineError::missing_evidence("Legacy turn lacks actual start evidence; record a subsequent actual turn instead of inventing one"));
        }
        let knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let mover =
            d.class_play.scene.actors.get(opponent).ok_or_else(|| {
                EngineError::missing_evidence("Register the actual moving opponent")
            })?;
        if knight.dead
            || knight.unconscious
            || mover.dead
            || mover.unconscious
            || ["stunned", "paralyzed", "helpless", "fascinated"]
                .iter()
                .any(|name| {
                    crate::combat::condition(&d.class_play, "self", name)
                        || crate::combat::condition(&d.class_play, opponent, name)
                })
        {
            return Err(EngineError::rule_failure(
                "Require a capable threatening knight and capable actual Tumble participant",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", opponent)?;
        let speed_penalty = if speed == Some(pcgen_core::knight_tumble::KnightTumbleSpeed::Full) {
            10
        } else {
            0
        };
        if let Some(plan) = d.class_play.combat.knight_path_plans.get(event) {
            let diagonal = d
                .class_play
                .combat
                .knight_land_moves
                .values()
                .filter(|record| record.opponent == opponent && record.turn_id == turn_id)
                .try_fold(0u32, |sum, record| {
                    sum.checked_add(record.diagonal_steps)
                        .ok_or_else(|| EngineError::overflow("Diagonal count overflow"))
                })?;
            if plan.opponent != opponent
                || plan.turn_id != turn_id
                || plan.seconds != d.class_play.scene.encounter.seconds
                || plan.from != [mover.x, mover.y]
                || plan.knight_position != [knight.x, knight.y]
                || plan.plane != crate::monk_actions::actor_plane(&d.class_play, opponent)
                || Some(plan.speed) != speed
                || Some(plan.task) != task
                || plan.diagonal_before != diagonal
            {
                return Err(EngineError::rule_failure("The actual Tumble must retain its original pre-roll path plan, participant, turn, positions, time, plane, diagonal context, speed and task"));
            }
        }
        let dc = self.vigilant_defender_dc(d, base_dc, true)?;
        let total = i64::from(die) + i64::from(modifier) - i64::from(speed_penalty);
        let passed = total >= i64::from(dc);
        let record = pcgen_core::knight_tumble::KnightTumbleCheck {
            task,
            speed,
            speed_penalty,
            opponent: opponent.into(),
            turn_id: turn_id.into(),
            seconds: d.class_play.scene.encounter.seconds,
            base_dc,
            knight_level: d.level_in_class("Knight"),
            dc,
            die,
            modifier,
            ranks,
            total,
            passed,
            knight_position: [knight.x, knight.y],
            opponent_position: [mover.x, mover.y],
            plane: crate::monk_actions::actor_plane(&d.class_play, "self"),
            source: source.trim().into(),
        };
        let mut state = d.class_play.clone();
        state
            .combat
            .knight_tumble_checks
            .insert(event.into(), record);
        crate::feature_resolution::finish(state,passed,vec![format!("Actual Tumble event {event}: {die} + {modifier} - speed penalty {speed_penalty} = {total} vs base DC {base_dc} + Knight {} = {dc}, passed {passed}, selected speed {speed:?}. Entered modifier excludes this separately applied accelerated penalty. Result binds this opponent/turn/movement opportunity; no movement, free action or attack is executed.",d.level_in_class("Knight"))])
    }
    pub(crate) fn knight_tumble_protects(
        &self,
        d: &CharacterDraft,
        event: &pcgen_core::tactics::OpportunityEvent,
    ) -> EngineResult<bool> {
        let Some(record) = d.class_play.combat.knight_tumble_checks.get(&event.id) else {
            return Ok(false);
        };
        if !event.movement || record.opponent != event.opponent {
            return Err(EngineError::rule_failure("This Tumble identity belongs to another opponent or a movement event, not this provocation"));
        }
        if !record.passed {
            return Ok(false);
        }
        let knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Original knight missing"))?;
        let mover = d
            .class_play
            .scene
            .actors
            .get(&event.opponent)
            .ok_or_else(|| EngineError::missing_evidence("Original Tumble participant missing"))?;
        if record.seconds != d.class_play.scene.encounter.seconds
            || record.knight_position != [knight.x, knight.y]
            || record.opponent_position != [mover.x, mover.y]
            || record.plane != crate::monk_actions::actor_plane(&d.class_play, "self")
            || record.plane != crate::monk_actions::actor_plane(&d.class_play, &event.opponent)
            || !d
                .class_play
                .combat
                .tactics
                .knight_foe_turns
                .get(&event.opponent)
                .is_some_and(|turn| !turn.ended && turn.turn_id == record.turn_id)
        {
            return Err(EngineError::rule_failure("The successful Tumble belongs to its original current movement/turn/positions; later movement needs its own event"));
        }
        Ok(true)
    }
    fn evaluate_knight_foe_steps(
        &self,
        d: &CharacterDraft,
        input: KnightPathEvalInput<'_>,
    ) -> EngineResult<KnightPathEvalOutcome> {
        let KnightPathEvalInput {
            opponent,
            turn_id,
            event,
            steps,
            from,
            tumble_speed,
            plan,
            diagonal_before,
        } = input;
        let mut previous = from;
        let mut diagonals = 0u32;
        let mut base_cost = 0u32;
        let mut movement_cost = 0u32;
        let mut terrain_cost = 0u32;
        let mut stopped_before_occupied = None;
        let mut executed_steps = 0u32;
        let mut previous_threatened = plan.is_some_and(|plan| plan.start_threatened);
        for (index, step) in steps.iter().enumerate() {
            let tumbling = step.tumble.unwrap_or(tumble_speed.is_some());
            if plan.is_some() && !tumbling && previous_threatened {
                return Err(EngineError::rule_failure("A walking segment leaving this knight's threatened square needs a separately ordered unprotected opportunity before this mixed route can execute"));
            }
            let dx = (i64::from(step.x) - i64::from(previous[0])).abs();
            let dy = (i64::from(step.y) - i64::from(previous[1])).abs();
            if step.x.unsigned_abs() > 10000
                || step.y.unsigned_abs() > 10000
                || dx > 1
                || dy > 1
                || dx + dy == 0
            {
                return Err(EngineError::invalid_input("Each route entry must be one adjacent unblocked grid square within supported coordinate bounds"));
            }
            let occupants = d
                .class_play
                .scene
                .actors
                .iter()
                .filter(|(id, actor)| {
                    id.as_str() != opponent && actor.x == step.x && actor.y == step.y
                })
                .map(|(id, _)| id.as_str())
                .collect::<Vec<_>>();
            if !occupants.is_empty() {
                if !tumbling {
                    return Err(EngineError::rule_failure("A walking segment cannot borrow another segment's occupied-space Tumble success"));
                }
                if occupants.len() != 1 || occupants[0] != "self" {
                    return Err(EngineError::rule_failure("Other occupied actors require their separate Tumble/space eligibility and checks"));
                }
                let check = d
                    .class_play
                    .combat
                    .knight_tumble_checks
                    .get(event)
                    .filter(|check| {
                        check.task
                            == Some(pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace)
                    })
                    .ok_or_else(|| {
                        EngineError::rule_failure("An ordinary avoidance or legacy Tumble result cannot authorize passage through the knight's occupied space")
                    })?;
                if !check.passed {
                    stopped_before_occupied = Some([step.x, step.y]);
                    break;
                }
                if index + 1 == steps.len() {
                    return Err(EngineError::rule_failure("Tumble permits passage through this enemy square, not ending movement in it"));
                }
            }
            let diagonal = dx == 1 && dy == 1;
            if diagonal {
                diagonals = diagonals
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Diagonal count overflow"))?;
            }
            let diagonal_ordinal = diagonal_before
                .checked_add(diagonals)
                .ok_or_else(|| EngineError::overflow("Diagonal count overflow"))?;
            let base = if diagonal && diagonal_ordinal % 2 == 0 {
                10
            } else {
                5
            };
            let terrain = self.knight_terrain_cost(
                d,
                opponent,
                turn_id,
                base,
                step.threatened,
                step.difficult,
            )?;
            let cost = if diagonal && terrain.difficult_terrain {
                15
            } else {
                terrain.movement_feet
            };
            let paid = if tumbling
                && tumble_speed == Some(pcgen_core::knight_tumble::KnightTumbleSpeed::Half)
            {
                cost.checked_mul(2)
                    .ok_or_else(|| EngineError::overflow("Half-speed segment cost overflow"))?
            } else {
                cost
            };
            base_cost = base_cost
                .checked_add(base)
                .ok_or_else(|| EngineError::overflow("Path cost overflow"))?;
            terrain_cost = terrain_cost
                .checked_add(cost)
                .ok_or_else(|| EngineError::overflow("Path cost overflow"))?;
            movement_cost = movement_cost
                .checked_add(paid)
                .ok_or_else(|| EngineError::overflow("Path cost overflow"))?;
            previous = [step.x, step.y];
            previous_threatened = step.threatened;
            executed_steps = executed_steps
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Path step count overflow"))?;
        }
        Ok(KnightPathEvalOutcome {
            diagonals,
            base_cost,
            movement_cost,
            terrain_cost,
            stopped_before_occupied,
            executed_steps,
            to: previous,
        })
    }
    fn validate_knight_foe_path_context<'a>(
        d: &'a CharacterDraft,
        req: KnightFoePathRequest<'_>,
        from: [i32; 2],
        knight_position: [i32; 2],
    ) -> EngineResult<(
        Option<pcgen_core::knight_tumble::KnightTumbleSpeed>,
        Option<&'a pcgen_core::knight_tumble::KnightPathPlan>,
        u32,
    )> {
        let KnightFoePathRequest {
            opponent,
            turn_id,
            event,
            steps,
            ..
        } = req;
        let tumble_speed = if let Some(check) = d.class_play.combat.knight_tumble_checks.get(event)
        {
            if check.opponent != opponent
                || check.turn_id != turn_id
                || check.seconds != d.class_play.scene.encounter.seconds
                || check.opponent_position != from
                || check.knight_position != knight_position
                || check.plane != crate::monk_actions::actor_plane(&d.class_play, opponent)
            {
                return Err(EngineError::rule_failure("Resolve movement from the Tumble check's original participant, turn, time, positions and plane"));
            }
            Some(check.speed.ok_or_else(|| {
                EngineError::missing_evidence("Legacy Tumble result has no pre-roll speed choice; do not infer it after seeing the die")
            })?)
        } else {
            None
        };
        let plan = d.class_play.combat.knight_path_plans.get(event);
        if let Some(plan) = plan {
            if plan.opponent != opponent
                || plan.turn_id != turn_id
                || plan.seconds != d.class_play.scene.encounter.seconds
                || plan.from != from
                || plan.knight_position != knight_position
                || plan.plane != crate::monk_actions::actor_plane(&d.class_play, opponent)
                || plan.steps.as_slice() != steps
                || tumble_speed != Some(plan.speed)
                || !d
                    .class_play
                    .combat
                    .knight_tumble_checks
                    .get(event)
                    .is_some_and(|check| check.task == Some(plan.task))
            {
                return Err(EngineError::rule_failure("Execute the original pre-roll mixed route and its actual matching Tumble result; changing segments after seeing the die is not supported"));
            }
        } else if steps.iter().any(|step| step.tumble.is_some()) {
            return Err(EngineError::rule_failure("Explicit walking/Tumble segments require a recorded pre-roll path plan before the actual check"));
        }
        if d.class_play
            .combat
            .knight_tumble_checks
            .get(event)
            .is_some_and(|check| {
                check.task == Some(pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace)
            })
            && !steps.iter().any(|step| [step.x, step.y] == knight_position)
        {
            return Err(EngineError::rule_failure("Supply the original intended occupied-space route including its attempted knight-square entry; a failed task cannot become a different movement after the roll"));
        }
        let diagonal_before = d
            .class_play
            .combat
            .knight_land_moves
            .values()
            .filter(|record| record.opponent == opponent && record.turn_id == turn_id)
            .try_fold(0u32, |sum, record| {
                sum.checked_add(record.diagonal_steps)
                    .ok_or_else(|| EngineError::overflow("Diagonal count overflow"))
            })?;
        if plan.is_some_and(|plan| plan.diagonal_before != diagonal_before) {
            return Err(EngineError::rule_failure("Actual movement changed the original planned diagonal context; this roll cannot transfer to another route"));
        }
        Ok((tumble_speed, plan, diagonal_before))
    }
    pub fn move_knight_foe_path(
        &self,
        d: &CharacterDraft,
        req: KnightFoePathRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let KnightFoePathRequest {
            opponent,
            turn_id,
            event,
            steps,
            source,
            move_available,
            ordinary_land,
            opportunities_resolved,
        } = req;
        if d.level_in_class("Knight") < 3 {
            return Err(EngineError::rule_failure(
                "Supply one new actual Knight-opponent land route of 1-200 adjacent grid steps",
            ));
        }
        if opponent == "self"
            || steps.is_empty()
            || steps.len() > 200
            || d.class_play.combat.knight_land_moves.contains_key(event)
        {
            return Err(EngineError::invalid_input(
                "Supply one new actual Knight-opponent land route of 1-200 adjacent grid steps",
            ));
        }
        if crate::spirit_form::incorporeal(&d.class_play, opponent) {
            return Err(EngineError::rule_failure("Incorporeal movement is not impeded by ordinary difficult terrain and needs its own path rules"));
        }
        let _turn = d
            .class_play
            .combat
            .tactics
            .knight_foe_turns
            .get(opponent)
            .filter(|turn| !turn.ended && turn.turn_id == turn_id && turn.started_seconds.is_some())
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Record this opponent's current actual open turn before moving",
                )
            })?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", opponent)?;
        let mover = d
            .class_play
            .scene
            .actors
            .get(opponent)
            .ok_or_else(|| EngineError::missing_evidence("Register the moving opponent"))?;
        let knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the knight"))?;
        let from = [mover.x, mover.y];
        let knight_position = [knight.x, knight.y];
        let (tumble_speed, plan, diagonal_before) =
            Self::validate_knight_foe_path_context(d, req, from, knight_position)?;
        let eval = self.evaluate_knight_foe_steps(
            d,
            KnightPathEvalInput {
                opponent,
                turn_id,
                event,
                steps,
                from,
                tumble_speed,
                plan,
                diagonal_before,
            },
        )?;
        let request = pcgen_core::ambush_hinder::HinderLandMoveRequest {
            target: opponent.into(),
            event: event.into(),
            x: eval.to[0],
            y: eval.to[1],
            path_feet: eval.base_cost,
            move_action_available: move_available,
            ordinary_land_conditions: ordinary_land,
            opportunities_resolved,
            source: source.into(),
        };
        let mut result =
            self.move_hindered_actor_with_cost(d, &request, Some(eval.movement_cost))?;
        let executed_route = steps
            .iter()
            .take(eval.executed_steps as usize)
            .map(|step| [step.x, step.y])
            .collect::<Vec<_>>();
        let mut ledger = result
            .ledger
            .take()
            .unwrap_or_else(|| d.encounter_ledger.clone());
        let lost_feints = crate::feature_resolution::break_feints_on_route(
            &mut result.state,
            &mut ledger,
            opponent,
            &executed_route,
        );
        result.ledger = Some(ledger);
        if lost_feints > 0 {
            result.facts.push(format!("{lost_feints} feints ended when an executed intermediate route square left melee reach; unexecuted planned squares do not affect continuity"));
        }
        result.state.combat.knight_land_moves.insert(
            event.into(),
            pcgen_core::knight_tumble::KnightLandMove {
                plan_source: plan.map(|plan| plan.source.clone()),
                stopped_before_occupied: eval.stopped_before_occupied,
                executed_steps: Some(eval.executed_steps),
                tumble_speed,
                terrain_cost: Some(eval.terrain_cost),
                opponent: opponent.into(),
                turn_id: turn_id.into(),
                steps: steps.to_vec(),
                from,
                to: eval.to,
                knight_position,
                base_cost: eval.base_cost,
                movement_cost: eval.movement_cost,
                diagonal_steps: eval.diagonals,
                diagonal_before,
                seconds: result.state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        if let Some(square) = eval.stopped_before_occupied {
            result.success = false;
            result.facts.push(format!("Failed occupied-space Tumble stopped before {square:?}, after {} actual entered steps. Only that prefix spent movement; the attempted move action remains used and its opportunity attack must be resolved, without rerolling this check.", eval.executed_steps));
        }
        result.facts.push(format!("Bulwark path {event}: base cost {}, terrain cost {}, selected Tumble speed {tumble_speed:?}, final budget cost {}; diagonal count before {diagonal_before}, added {}. Ordinary diagonal alternation and 15-foot difficult diagonal costs applied. No five-foot step, charge, run or free action granted.", eval.base_cost, eval.terrain_cost, eval.movement_cost, eval.diagonals));
        Ok(result)
    }
    fn evaluate_mixed_path_plan_cost(
        &self,
        d: &CharacterDraft,
        req: KnightMixedPathPlanRequest<'_>,
        from: [i32; 2],
        diagonal_before: u32,
    ) -> EngineResult<u32> {
        use pcgen_core::knight_tumble::{KnightTumbleSpeed, KnightTumbleTask};
        let mut previous = from;
        let mut previous_threatened = req.start_threatened;
        let mut diagonal = diagonal_before;
        let mut cost = 0u32;
        let mut occupied = false;
        for (index, step) in req.steps.iter().enumerate() {
            let dx = (i64::from(step.x) - i64::from(previous[0])).abs();
            let dy = (i64::from(step.y) - i64::from(previous[1])).abs();
            let tumbling = step.tumble == Some(true);
            if step.x.unsigned_abs() > 10000
                || step.y.unsigned_abs() > 10000
                || dx > 1
                || dy > 1
                || dx + dy == 0
            {
                return Err(EngineError::invalid_input(
                    "Plan adjacent supported grid squares only",
                ));
            }
            if !tumbling && previous_threatened {
                return Err(EngineError::rule_failure("A walking segment leaving this knight's threat needs separately ordered unprotected opportunity handling; do not borrow another segment's Tumble protection"));
            }
            for (id, actor) in &d.class_play.scene.actors {
                if id != req.opponent && actor.x == step.x && actor.y == step.y {
                    if id != "self"
                        || req.task != KnightTumbleTask::ThroughKnightSpace
                        || !tumbling
                        || index + 1 == req.steps.len()
                    {
                        return Err(EngineError::rule_failure("Only explicitly planned Tumble passage through this knight's square is supported; do not end there or pass another occupied actor"));
                    }
                    occupied = true;
                }
            }
            if dx == 1 && dy == 1 {
                diagonal = diagonal
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Diagonal count overflow"))?;
            }
            let base = if dx == 1 && dy == 1 && diagonal.is_multiple_of(2) {
                10
            } else {
                5
            };
            let terrain = self.knight_terrain_cost(
                d,
                req.opponent,
                req.turn_id,
                base,
                step.threatened,
                step.difficult,
            )?;
            let square = if dx == 1 && dy == 1 && terrain.difficult_terrain {
                15
            } else {
                terrain.movement_feet
            };
            let paid = if tumbling && req.speed == KnightTumbleSpeed::Half {
                square
                    .checked_mul(2)
                    .ok_or_else(|| EngineError::overflow("Segment cost overflow"))?
            } else {
                square
            };
            cost = cost
                .checked_add(paid)
                .ok_or_else(|| EngineError::overflow("Plan cost overflow"))?;
            previous = [step.x, step.y];
            previous_threatened = step.threatened;
        }
        if req.task == KnightTumbleTask::ThroughKnightSpace && !occupied {
            return Err(EngineError::rule_failure(
                "The original occupied-space task must plan that actual entry",
            ));
        }
        Ok(cost)
    }
    pub fn plan_knight_mixed_path(
        &self,
        d: &CharacterDraft,
        req: KnightMixedPathPlanRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let KnightMixedPathPlanRequest {
            event,
            opponent,
            turn_id,
            steps,
            speed,
            task,
            start_threatened,
            source,
            before_roll,
        } = req;
        use pcgen_core::knight_tumble::KnightPathPlan;
        if !before_roll
            || d.level_in_class("Knight") < 5
            || opponent == "self"
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 4000
            || steps.is_empty()
            || steps.len() > 200
            || steps.iter().any(|step| step.tumble.is_none())
            || !steps.iter().any(|step| step.tumble == Some(true))
            || d.class_play.combat.knight_path_plans.contains_key(event)
            || d.class_play.combat.knight_tumble_checks.contains_key(event)
            || d.class_play
                .martial_stealth
                .hinder_moves
                .contains_key(event)
        {
            return Err(EngineError::invalid_input("Record one new actual mixed route before rolling, with explicit per-step walking/Tumble choices, original speed/task and source"));
        }
        if !d
            .class_play
            .combat
            .tactics
            .knight_foe_turns
            .get(opponent)
            .is_some_and(|turn| {
                !turn.ended && turn.turn_id == turn_id && turn.started_seconds.is_some()
            })
        {
            return Err(EngineError::rule_failure(
                "Record the actual current opponent turn first",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", opponent)?;
        let mover = d
            .class_play
            .scene
            .actors
            .get(opponent)
            .ok_or_else(|| EngineError::missing_evidence("Register mover"))?;
        let knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register knight"))?;
        if mover.dead
            || mover.unconscious
            || mover.body == pcgen_core::class_play::TargetBody::Object
            || knight.dead
            || knight.unconscious
            || crate::spirit_form::incorporeal(&d.class_play, opponent)
        {
            return Err(EngineError::rule_failure(
                "Use the supported conscious corporeal land-movement context",
            ));
        }
        let from = [mover.x, mover.y];
        let knight_position = [knight.x, knight.y];
        let diagonal_before = d
            .class_play
            .combat
            .knight_land_moves
            .values()
            .filter(|record| record.opponent == opponent && record.turn_id == turn_id)
            .try_fold(0u32, |sum, record| {
                sum.checked_add(record.diagonal_steps)
                    .ok_or_else(|| EngineError::overflow("Diagonal count overflow"))
            })?;
        let cost = self.evaluate_mixed_path_plan_cost(d, req, from, diagonal_before)?;
        let current_speed = crate::ambush_hinder::current_land_speed(&d.class_play, opponent)?;
        if cost > current_speed {
            return Err(EngineError::rule_failure("The intended successful mixed route exceeds current Hinder-adjusted move speed; choose an available route before rolling"));
        }
        let plan = KnightPathPlan {
            opponent: opponent.into(),
            turn_id: turn_id.into(),
            seconds: d.class_play.scene.encounter.seconds,
            from,
            knight_position,
            plane: crate::monk_actions::actor_plane(&d.class_play, opponent),
            start_threatened,
            steps: steps.to_vec(),
            speed,
            task,
            source: source.trim().into(),
            diagonal_before,
            movement_cost_at_declaration: cost,
            speed_at_declaration: current_speed,
        };
        let mut state = d.class_play.clone();
        state.combat.knight_path_plans.insert(event.into(), plan);
        crate::feature_resolution::finish(state,true,vec![format!("Pre-roll mixed route {event} fixed at planned budget {cost}/{current_speed}. No die, movement or action spent by planning. Actual check and route must retain original step choices, speed, task and context.")])
    }
}
