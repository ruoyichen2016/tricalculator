//! PHB II pp.27-28: Shield Block, Bulwark of Defense and Vigilant Defender.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::movement::{ArmorWeight, LandMovementContext, LandMovementResult, LoadCategory};
pub(crate) fn lawful(d: &CharacterDraft) -> bool {
    [
        "lg",
        "ln",
        "le",
        "lawful good",
        "lawful neutral",
        "lawful evil",
    ]
    .contains(&d.alignment.trim().to_ascii_lowercase().as_str())
}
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

pub(crate) fn land_movement(
    d: &CharacterDraft,
    equipment: &[pcgen_core::EquipmentDefinition],
    normal_speed: u32,
    context: &LandMovementContext,
    run_feat: bool,
) -> Result<LandMovementResult, String> {
    if normal_speed > 10000 || context.other_speed_cap.is_some_and(|cap| cap > 10000) {
        return Err("Movement constraints require bounded speeds".into());
    }
    let mut armor = ArmorWeight::None;
    for item in equipment.iter().filter(|item| {
        item.type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Armor"))
            && !item
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Shield"))
            && !item.location.as_deref().is_some_and(|location| {
                location.eq_ignore_ascii_case("Carried")
                    || location.eq_ignore_ascii_case("Not Carried")
            })
    }) {
        if armor != ArmorWeight::None {
            return Err("Record only one worn armor or an explicit corrected equipment set".into());
        }
        armor = if item
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Heavy"))
        {
            ArmorWeight::Heavy
        } else if item
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Medium"))
        {
            ArmorWeight::Medium
        } else {
            ArmorWeight::Light
        };
    }
    armor = context.effective_armor_override.unwrap_or(armor);
    let knight = d.level_in_class("Knight");
    let mastery =
        armor == ArmorWeight::Medium && knight >= 4 || armor == ArmorWeight::Heavy && knight >= 9;
    let armor_reduces = matches!(armor, ArmorWeight::Medium | ArmorWeight::Heavy)
        && !mastery
        && !context.ignores_armor_slowing;
    let load_reduces = matches!(context.load, LoadCategory::Medium | LoadCategory::Heavy)
        && !context.ignores_load_slowing;
    let overloaded = context.load == LoadCategory::Overloaded;
    let mut speed = normal_speed;
    if armor_reduces || load_reduces {
        if context
            .standard_reduced_speed
            .is_some_and(|speed| speed > normal_speed)
        {
            return Err("Reduced speed cannot exceed the unencumbered speed".into());
        }
        speed = if let Some(reduced) = context.standard_reduced_speed {
            reduced
        } else {
            match normal_speed {0=>0,20=>15,30=>20,40=>30,50=>35,60=>40,70=>50,80=>55,90=>60,100=>70,
                _=>return Err("This speed needs an explicit standard reduced speed from its applicable movement rule".into())}
        };
    }
    if overloaded {
        speed = speed.min(5);
    }
    if let Some(cap) = context.other_speed_cap {
        speed = speed.min(cap);
    }
    let heavy_run = armor == ArmorWeight::Heavy || context.load == LoadCategory::Heavy;
    Ok(LandMovementResult {
        unencumbered_speed: normal_speed,
        effective_armor: armor,
        armor_mastery_applies: mastery,
        armor_reduces_speed: armor_reduces,
        load_reduces_speed: load_reduces,
        speed,
        run_multiplier: if overloaded || speed == 0 {
            0
        } else {
            (if heavy_run { 3 } else { 4 }) + u32::from(run_feat)
        },
        overloaded_full_round: overloaded,
    })
}

impl Engine {
    /// PHB II p.27: each distinct violation spends a use, or causes a fixed
    /// -2 attack/save penalty for the rest of the day when no use is available.
    pub fn record_knight_code_violation(
        &self,
        d: &CharacterDraft,
        event: &str,
        reason: pcgen_core::tactics::KnightCodeViolation,
    ) -> Result<PlayResult, String> {
        if !lawful(d) {
            return Err(
                "Nonlawful ex-knights no longer take Knight's Code penalties (PHB II p.30)".into(),
            );
        }
        if d.level_in_class("Knight") == 0
            || event.trim().is_empty()
            || event.len() > 200
            || d.class_play
                .combat
                .tactics
                .knight_code_events
                .contains(event)
        {
            return Err(
                "Record a unique code-violation event for a character with Knight levels".into(),
            );
        }
        let cap = self
            .class_feature_values(d)?
            .into_iter()
            .find(|feature| feature.class_id == "Knight" && feature.name == "Knight's Challenge")
            .and_then(|feature| feature.daily_uses)
            .unwrap_or(0)
            .checked_add(d.class_play.combat.tactics.extra_challenge)
            .ok_or("Challenge budget overflow")?;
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
                spent.checked_add(1).ok_or("Challenge use overflow")?,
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
    ) -> Result<CharacterDraft, String> {
        let slot_levels = crate::bonus_feats::knight_bonus_feat_levels(self.pack());
        if !slot_levels.contains(&slot) || d.level_in_class("Knight") < slot {
            return Err(format!(
                "Choose an acquired Knight level {} bonus slot",
                crate::bonus_feats::format_level_list(slot_levels, "or")
            ));
        }
        if d.knight_bonus_feats.contains_key(&slot) {
            return Err("This acquired Knight bonus feat is already recorded".into());
        }
        let entity = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case(feat.name())
            })
            .ok_or("Bonus feat is absent from the active rules")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if snapshot.active_abilities.contains(&entity.id.key) {
            return Err("The character already has this feat; multiple Weapon Focus targets need a separate implementation".into());
        }
        let state = self.apply_effects(d);
        let mut qualification = d.clone();
        qualification.stats = snapshot.stats.clone();
        for requirement in &entity.requirements {
            match crate::effects::predicate_result(Some(requirement), &qualification, &state) {
                Some(true) => {}
                Some(false) => return Err(format!("Prerequisite not met for {}", feat.name())),
                None => {
                    return Err(format!(
                        "Prerequisite data is unresolved for {}",
                        feat.name()
                    ))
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
            return Err(
                "Lance weapon data is required for the fixed Weapon Focus selection".into(),
            );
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
            .ok_or("Revision overflow")?;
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

    pub fn clear_land_movement(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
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
    ) -> Result<PlayResult, String> {
        // Derive with the new load already present: Monk/Barbarian class
        // movement eligibility depends on that load before armor/load slowing.
        let mut working = d.clone();
        working.class_play.combat.land_movement = Some(context.clone());
        let snapshot = self.evaluate(&working);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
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
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Knight") < 2 || !during_own_action {
            return Err("Designate a Shield Block opponent during the knight's own action at Knight level 2 or higher".into());
        }
        let turn=d.class_play.combat.tactics.reactive_actions.as_ref().filter(|ledger|ledger.own_turn_open).ok_or("Open the actual own turn before choosing a Shield Block opponent; the action-context checkbox does not create an own turn")?.turn;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("A conscious, unfascinated knight is required".into());
        }
        if opponent == "self" || !d.class_play.scene.actors.contains_key(opponent) {
            return Err("Choose a separate registered opponent".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.shield_block_target = Some(opponent.into());
        state.combat.tactics.shield_block_designated_turn = Some(turn);
        crate::feature_resolution::finish(state,true,vec![format!("Shield Block opponent designated: {opponent}, during actual own turn {turn}. A usable shield is required for the AC benefit. Designation spends no additional action and persists until changed; it does not grant a free attack or shield.")])
    }

    pub fn knight_shield_block_bonus(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        touch_attack: bool,
    ) -> Result<i32, String> {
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
            return Err(snapshot.diagnostics.join("; "));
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
    ) -> Result<i32, String> {
        if !d.class_play.scene.actors.contains_key(attacker) {
            return Err("Unknown attacker".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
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
        let dex = (*snapshot.stats.get("DEX").ok_or("Dexterity unavailable")? - 10).div_euclid(2);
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
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Knight") < 3
            || opponent == "self"
            || !d.class_play.scene.actors.contains_key(opponent)
            || turn_id.trim().is_empty()
            || turn_id.len() > 200
        {
            return Err("Record a distinct opponent turn for a Knight of level 3 or higher".into());
        }
        if d.class_play
            .combat
            .knight_foe_turn_history
            .contains(&(opponent.into(), turn_id.into()))
            || d.class_play
                .combat
                .tactics
                .knight_foe_turns
                .get(opponent)
                .is_some_and(|turn| !turn.ended || turn.turn_id == turn_id)
        {
            return Err("End this opponent's current turn before recording another, and never reuse an earlier actual turn identity".into());
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .knight_foe_turn_history
            .insert((opponent.into(), turn_id.into()));
        if let Some(previous) = state.combat.tactics.knight_foe_turns.get(opponent) {
            state
                .combat
                .knight_foe_turn_history
                .insert((opponent.into(), previous.turn_id.clone()));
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
        crate::feature_resolution::finish(state,true,vec![format!("{opponent} turn {turn_id}: started in knight's threatened area: {started_threatened}.")])
    }

    pub fn knight_terrain_cost(
        &self,
        d: &CharacterDraft,
        opponent: &str,
        turn_id: &str,
        base_feet: u32,
        square_threatened: bool,
        already_difficult: bool,
    ) -> Result<pcgen_core::tactics::KnightTerrainCost, String> {
        if base_feet == 0 || base_feet > 10000 {
            return Err("Supply a positive movement cost up to 10,000 feet".into());
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .knight_foe_turns
            .get(opponent)
            .filter(|turn| turn.turn_id == turn_id && !turn.ended)
            .ok_or("Record this opponent's current open turn start")?;
        let _knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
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
    ) -> Result<u32, String> {
        let level = d.level_in_class("Knight");
        base_dc
            .checked_add(if level >= 5 && avoids_knight_opportunity {
                level
            } else {
                0
            })
            .ok_or("Tumble DC overflow".into())
    }
    pub fn end_knight_foe_turn(
        &self,
        d: &CharacterDraft,
        opponent: &str,
        turn_id: &str,
    ) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        let turn = state
            .combat
            .tactics
            .knight_foe_turns
            .get_mut(opponent)
            .filter(|turn| turn.turn_id == turn_id && !turn.ended)
            .ok_or("Select this opponent's current open turn")?;
        turn.ended = true;
        crate::feature_resolution::finish(state,true,vec![format!("Opponent {opponent} turn {turn_id} ended. Its earlier Tumble and terrain evidence cannot transfer to a later turn.")])
    }
    pub fn resolve_knight_tumble(
        &self,
        d: &CharacterDraft,
        event: &str,
        opponent: &str,
        turn_id: &str,
        base_dc: u32,
        die: u32,
        modifier: i32,
        ranks: f64,
        source: &str,
        actual_context: bool,
    ) -> Result<PlayResult, String> {
        self.resolve_knight_tumble_inner(
            d,
            event,
            opponent,
            turn_id,
            base_dc,
            die,
            modifier,
            ranks,
            source,
            actual_context,
            None,
            None,
        )
    }
    pub fn resolve_knight_tumble_with_speed(
        &self,
        d: &CharacterDraft,
        event: &str,
        opponent: &str,
        turn_id: &str,
        base_dc: u32,
        die: u32,
        modifier: i32,
        ranks: f64,
        source: &str,
        actual_context: bool,
        speed: pcgen_core::knight_tumble::KnightTumbleSpeed,
    ) -> Result<PlayResult, String> {
        self.resolve_knight_tumble_inner(
            d,
            event,
            opponent,
            turn_id,
            base_dc,
            die,
            modifier,
            ranks,
            source,
            actual_context,
            Some(speed),
            None,
        )
    }
    pub fn resolve_knight_tumble_for_task(
        &self,
        d: &CharacterDraft,
        event: &str,
        opponent: &str,
        turn_id: &str,
        base_dc: u32,
        die: u32,
        modifier: i32,
        ranks: f64,
        source: &str,
        actual_context: bool,
        speed: pcgen_core::knight_tumble::KnightTumbleSpeed,
        task: pcgen_core::knight_tumble::KnightTumbleTask,
    ) -> Result<PlayResult, String> {
        self.resolve_knight_tumble_inner(
            d,
            event,
            opponent,
            turn_id,
            base_dc,
            die,
            modifier,
            ranks,
            source,
            actual_context,
            Some(speed),
            Some(task),
        )
    }
    fn resolve_knight_tumble_inner(
        &self,
        d: &CharacterDraft,
        event: &str,
        opponent: &str,
        turn_id: &str,
        base_dc: u32,
        die: u32,
        modifier: i32,
        ranks: f64,
        source: &str,
        actual_context: bool,
        speed: Option<pcgen_core::knight_tumble::KnightTumbleSpeed>,
        task: Option<pcgen_core::knight_tumble::KnightTumbleTask>,
    ) -> Result<PlayResult, String> {
        if task == Some(pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace)
            && base_dc < 25
        {
            return Err("Tumbling through this enemy-occupied space requires the original base DC of at least 25 before Knight level; resolve exceptional DC reductions separately".into());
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
            return Err("Identify one new actual trained Tumble movement event, valid native DC/die, complete modifier and rank/action/threat source evidence".into());
        }
        if d.level_in_class("Knight") < 5 || opponent == "self" {
            return Err(
                "This check avoids an acquired Knight 5 Vigilant Defender's opportunity attack"
                    .into(),
            );
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .knight_foe_turns
            .get(opponent)
            .filter(|turn| turn.turn_id == turn_id && !turn.ended)
            .ok_or("Record the opponent's actual current turn first")?;
        if turn.started_seconds.is_none() {
            return Err("Legacy turn lacks actual start evidence; record a subsequent actual turn instead of inventing one".into());
        }
        let knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let mover = d
            .class_play
            .scene
            .actors
            .get(opponent)
            .ok_or("Register the actual moving opponent")?;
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
            return Err(
                "Require a capable threatening knight and capable actual Tumble participant".into(),
            );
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
                        .ok_or("Diagonal count overflow")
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
                return Err("The actual Tumble must retain its original pre-roll path plan, participant, turn, positions, time, plane, diagonal context, speed and task".into());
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
    ) -> Result<bool, String> {
        let Some(record) = d.class_play.combat.knight_tumble_checks.get(&event.id) else {
            return Ok(false);
        };
        if !event.movement || record.opponent != event.opponent {
            return Err("This Tumble identity belongs to another opponent or a movement event, not this provocation".into());
        }
        if !record.passed {
            return Ok(false);
        }
        let knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Original knight missing")?;
        let mover = d
            .class_play
            .scene
            .actors
            .get(&event.opponent)
            .ok_or("Original Tumble participant missing")?;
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
            return Err("The successful Tumble belongs to its original current movement/turn/positions; later movement needs its own event".into());
        }
        Ok(true)
    }
    pub fn move_knight_foe_path(
        &self,
        d: &CharacterDraft,
        opponent: &str,
        turn_id: &str,
        event: &str,
        steps: &[pcgen_core::knight_tumble::KnightPathStep],
        source: &str,
        move_available: bool,
        ordinary_land: bool,
        opportunities_resolved: bool,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Knight") < 3
            || opponent == "self"
            || steps.is_empty()
            || steps.len() > 200
            || d.class_play.combat.knight_land_moves.contains_key(event)
        {
            return Err(
                "Supply one new actual Knight-opponent land route of 1-200 adjacent grid steps"
                    .into(),
            );
        }
        if crate::spirit_form::incorporeal(&d.class_play, opponent) {
            return Err("Incorporeal movement is not impeded by ordinary difficult terrain and needs its own path rules".into());
        }
        let _turn = d
            .class_play
            .combat
            .tactics
            .knight_foe_turns
            .get(opponent)
            .filter(|turn| !turn.ended && turn.turn_id == turn_id && turn.started_seconds.is_some())
            .ok_or("Record this opponent's current actual open turn before moving")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", opponent)?;
        let mover = d
            .class_play
            .scene
            .actors
            .get(opponent)
            .ok_or("Register the moving opponent")?;
        let knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the knight")?;
        let from = [mover.x, mover.y];
        let knight_position = [knight.x, knight.y];
        let mut previous = from;
        let tumble_speed = if let Some(check) = d.class_play.combat.knight_tumble_checks.get(event)
        {
            if check.opponent != opponent
                || check.turn_id != turn_id
                || check.seconds != d.class_play.scene.encounter.seconds
                || check.opponent_position != from
                || check.knight_position != knight_position
                || check.plane != crate::monk_actions::actor_plane(&d.class_play, opponent)
            {
                return Err("Resolve movement from the Tumble check's original participant, turn, time, positions and plane".into());
            }
            Some(check.speed.ok_or("Legacy Tumble result has no pre-roll speed choice; do not infer it after seeing the die")?)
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
                return Err("Execute the original pre-roll mixed route and its actual matching Tumble result; changing segments after seeing the die is not supported".into());
            }
        } else if steps.iter().any(|step| step.tumble.is_some()) {
            return Err("Explicit walking/Tumble segments require a recorded pre-roll path plan before the actual check".into());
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
            return Err("Supply the original intended occupied-space route including its attempted knight-square entry; a failed task cannot become a different movement after the roll".into());
        }
        let diagonal_before = d
            .class_play
            .combat
            .knight_land_moves
            .values()
            .filter(|record| record.opponent == opponent && record.turn_id == turn_id)
            .try_fold(0u32, |sum, record| {
                sum.checked_add(record.diagonal_steps)
                    .ok_or("Diagonal count overflow")
            })?;
        if plan.is_some_and(|plan| plan.diagonal_before != diagonal_before) {
            return Err("Actual movement changed the original planned diagonal context; this roll cannot transfer to another route".into());
        }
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
                return Err("A walking segment leaving this knight's threatened square needs a separately ordered unprotected opportunity before this mixed route can execute".into());
            }
            let dx = (i64::from(step.x) - i64::from(previous[0])).abs();
            let dy = (i64::from(step.y) - i64::from(previous[1])).abs();
            if step.x.unsigned_abs() > 10000
                || step.y.unsigned_abs() > 10000
                || dx > 1
                || dy > 1
                || dx + dy == 0
            {
                return Err("Each route entry must be one adjacent unblocked grid square within supported coordinate bounds".into());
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
                    return Err("A walking segment cannot borrow another segment's occupied-space Tumble success".into());
                }
                if occupants.len() != 1 || occupants[0] != "self" {
                    return Err("Other occupied actors require their separate Tumble/space eligibility and checks".into());
                }
                let check=d.class_play.combat.knight_tumble_checks.get(event).filter(|check|check.task==Some(pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace)).ok_or("An ordinary avoidance or legacy Tumble result cannot authorize passage through the knight's occupied space")?;
                if !check.passed {
                    stopped_before_occupied = Some([step.x, step.y]);
                    break;
                }
                if index + 1 == steps.len() {
                    return Err("Tumble permits passage through this enemy square, not ending movement in it".into());
                }
            }
            let diagonal = dx == 1 && dy == 1;
            if diagonal {
                diagonals = diagonals.checked_add(1).ok_or("Diagonal count overflow")?;
            }
            let diagonal_ordinal = diagonal_before
                .checked_add(diagonals)
                .ok_or("Diagonal count overflow")?;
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
                    .ok_or("Half-speed segment cost overflow")?
            } else {
                cost
            };
            base_cost = base_cost.checked_add(base).ok_or("Path cost overflow")?;
            terrain_cost = terrain_cost.checked_add(cost).ok_or("Path cost overflow")?;
            movement_cost = movement_cost
                .checked_add(paid)
                .ok_or("Path cost overflow")?;
            previous = [step.x, step.y];
            previous_threatened = step.threatened;
            executed_steps = executed_steps
                .checked_add(1)
                .ok_or("Path step count overflow")?;
        }
        let request = pcgen_core::ambush_hinder::HinderLandMoveRequest {
            target: opponent.into(),
            event: event.into(),
            x: previous[0],
            y: previous[1],
            path_feet: base_cost,
            move_action_available: move_available,
            ordinary_land_conditions: ordinary_land,
            opportunities_resolved,
            source: source.into(),
        };
        let mut result = self.move_hindered_actor_with_cost(d, &request, Some(movement_cost))?;
        let executed_route = steps
            .iter()
            .take(executed_steps as usize)
            .map(|step| [step.x, step.y])
            .collect::<Vec<_>>();
        let lost_feints = crate::feature_resolution::break_feints_on_route(
            &mut result.state,
            opponent,
            &executed_route,
        );
        if lost_feints > 0 {
            result.facts.push(format!("{lost_feints} feints ended when an executed intermediate route square left melee reach; unexecuted planned squares do not affect continuity"));
        }
        result.state.combat.knight_land_moves.insert(
            event.into(),
            pcgen_core::knight_tumble::KnightLandMove {
                plan_source: plan.map(|plan| plan.source.clone()),
                stopped_before_occupied,
                executed_steps: Some(executed_steps),
                tumble_speed,
                terrain_cost: Some(terrain_cost),
                opponent: opponent.into(),
                turn_id: turn_id.into(),
                steps: steps.to_vec(),
                from,
                to: previous,
                knight_position,
                base_cost,
                movement_cost,
                diagonal_steps: diagonals,
                diagonal_before,
                seconds: result.state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        if let Some(square) = stopped_before_occupied {
            result.success = false;
            result.facts.push(format!("Failed occupied-space Tumble stopped before {square:?}, after {executed_steps} actual entered steps. Only that prefix spent movement; the attempted move action remains used and its opportunity attack must be resolved, without rerolling this check."));
        }
        result.facts.push(format!("Bulwark path {event}: base cost {base_cost}, terrain cost {terrain_cost}, selected Tumble speed {tumble_speed:?}, final budget cost {movement_cost}; diagonal count before {diagonal_before}, added {diagonals}. Ordinary diagonal alternation and 15-foot difficult diagonal costs applied. No five-foot step, charge, run or free action granted."));
        Ok(result)
    }
    pub fn plan_knight_mixed_path(
        &self,
        d: &CharacterDraft,
        event: &str,
        opponent: &str,
        turn_id: &str,
        steps: &[pcgen_core::knight_tumble::KnightPathStep],
        speed: pcgen_core::knight_tumble::KnightTumbleSpeed,
        task: pcgen_core::knight_tumble::KnightTumbleTask,
        start_threatened: bool,
        source: &str,
        before_roll: bool,
    ) -> Result<PlayResult, String> {
        use pcgen_core::knight_tumble::{KnightPathPlan, KnightTumbleSpeed, KnightTumbleTask};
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
            return Err("Record one new actual mixed route before rolling, with explicit per-step walking/Tumble choices, original speed/task and source".into());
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
            return Err("Record the actual current opponent turn first".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", opponent)?;
        let mover = d
            .class_play
            .scene
            .actors
            .get(opponent)
            .ok_or("Register mover")?;
        let knight = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register knight")?;
        if mover.dead
            || mover.unconscious
            || mover.body == pcgen_core::class_play::TargetBody::Object
            || knight.dead
            || knight.unconscious
            || crate::spirit_form::incorporeal(&d.class_play, opponent)
        {
            return Err("Use the supported conscious corporeal land-movement context".into());
        }
        let from = [mover.x, mover.y];
        let knight_position = [knight.x, knight.y];
        let mut previous = from;
        let mut previous_threatened = start_threatened;
        let diagonal_before = d
            .class_play
            .combat
            .knight_land_moves
            .values()
            .filter(|record| record.opponent == opponent && record.turn_id == turn_id)
            .try_fold(0u32, |sum, record| {
                sum.checked_add(record.diagonal_steps)
                    .ok_or("Diagonal count overflow")
            })?;
        let mut diagonal = diagonal_before;
        let mut cost = 0u32;
        let mut occupied = false;
        for (index, step) in steps.iter().enumerate() {
            let dx = (i64::from(step.x) - i64::from(previous[0])).abs();
            let dy = (i64::from(step.y) - i64::from(previous[1])).abs();
            let tumbling = step.tumble == Some(true);
            if step.x.unsigned_abs() > 10000
                || step.y.unsigned_abs() > 10000
                || dx > 1
                || dy > 1
                || dx + dy == 0
            {
                return Err("Plan adjacent supported grid squares only".into());
            }
            if !tumbling && previous_threatened {
                return Err("A walking segment leaving this knight's threat needs separately ordered unprotected opportunity handling; do not borrow another segment's Tumble protection".into());
            }
            for (id, actor) in &d.class_play.scene.actors {
                if id != opponent && actor.x == step.x && actor.y == step.y {
                    if id != "self"
                        || task != KnightTumbleTask::ThroughKnightSpace
                        || !tumbling
                        || index + 1 == steps.len()
                    {
                        return Err("Only explicitly planned Tumble passage through this knight's square is supported; do not end there or pass another occupied actor".into());
                    }
                    occupied = true;
                }
            }
            if dx == 1 && dy == 1 {
                diagonal = diagonal.checked_add(1).ok_or("Diagonal count overflow")?;
            }
            let base = if dx == 1 && dy == 1 && diagonal % 2 == 0 {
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
            let square = if dx == 1 && dy == 1 && terrain.difficult_terrain {
                15
            } else {
                terrain.movement_feet
            };
            let paid = if tumbling && speed == KnightTumbleSpeed::Half {
                square.checked_mul(2).ok_or("Segment cost overflow")?
            } else {
                square
            };
            cost = cost.checked_add(paid).ok_or("Plan cost overflow")?;
            previous = [step.x, step.y];
            previous_threatened = step.threatened;
        }
        if task == KnightTumbleTask::ThroughKnightSpace && !occupied {
            return Err("The original occupied-space task must plan that actual entry".into());
        }
        let current_speed = crate::ambush_hinder::current_land_speed(&d.class_play, opponent)?;
        if cost > current_speed {
            return Err("The intended successful mixed route exceeds current Hinder-adjusted move speed; choose an available route before rolling".into());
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
