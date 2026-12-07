use super::channel_energy::{dnd35_turning_mechanism_spec, TURN_UNDEAD_POOL_ID};
use super::helpers::{bolstered_hd, finish, require_actor, require_turning_action};
use super::{ledger, negative_levels};
use crate::{
    class_play::PlayResult,
    mechanism_vm::{InvocationParams, MechanismVm, VmInvokeRequest, VmStep},
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::*,
    encounter_ledger::{EncounterLedger, PoolKey},
    mechanisms::{ActorId, ConditionId, PoolId, PoolResetCadence},
    necromancy::*,
};
use std::collections::BTreeSet;

impl Engine {
    pub fn turn_undead(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
    ) -> EngineResult<PlayResult> {
        self.resolve_undead_turning(d, check, dice, false)
    }

    pub fn rebuke_undead(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
        _targets: &[String],
    ) -> EngineResult<PlayResult> {
        self.resolve_undead_turning(d, check, dice, true)
    }
    fn collect_turning_targets(
        s: &ClassPlay,
        rebuke: bool,
    ) -> EngineResult<Vec<(u32, String, u32, u32)>> {
        let origin = s
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let all_targets: Vec<_> = s
            .scene
            .actors
            .iter()
            .filter(|(id, a)| {
                id.as_str() != "self"
                    && a.body == TargetBody::Undead
                    && !a.dead
                    && (!rebuke || !s.divine.necromancy.commands.contains_key(*id))
            })
            .map(|(id, _)| id.clone())
            .collect();
        let mut eligible = vec![];
        let mut unique = std::collections::BTreeSet::new();
        for id in &all_targets {
            if !unique.insert(id) {
                return Err(EngineError::invalid_input("Duplicate rebuking target"));
            }
            require_actor(s, id)?;
            let a = s
                .scene
                .actors
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
            if a.body != TargetBody::Undead || a.dead {
                return Err(EngineError::rule_failure("Select active undead only"));
            }
            if crate::targeting::distance(origin, a) > 60
                || crate::monk_actions::require_same_plane(s, "self", id).is_err()
                || !matches!(a.path, TargetPath::Clear | TargetPath::Obscured)
            {
                continue;
            }
            let hd = s
                .scene
                .encounter
                .combat
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead HD"))?
                .hit_dice;
            let resistance = s
                .divine
                .necromancy
                .actors
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead turn resistance"))?
                .turn_resistance;
            eligible.push((
                crate::targeting::distance(origin, a),
                id.clone(),
                bolstered_hd(s, id, hd)
                    .checked_add(resistance)
                    .ok_or_else(|| EngineError::overflow("Effective HD overflow"))?,
                hd,
            ));
        }
        eligible.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        Ok(eligible)
    }
    fn apply_turning_target(
        s: &mut ClassPlay,
        id: String,
        effective: u32,
        turning_level: u32,
        result: i32,
        rebuke: bool,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if !rebuke {
            if turning_level >= 2 * effective {
                s.scene
                    .actors
                    .get_mut(&id)
                    .ok_or_else(|| EngineError::missing_evidence("Unknown undead"))?
                    .dead = true;
                if let Some(hp) = s.scene.health.get_mut(&id) {
                    hp.current = 0;
                }
                facts.push(format!("{id}: destroyed by turning"));
            } else {
                s.scene
                    .encounter
                    .conditions
                    .retain(|c| !(c.target == id && c.source == "Turn Undead"));
                s.scene.encounter.conditions.push(EncounterCondition {
                    source: "Turn Undead".into(),
                    target: id.clone(),
                    name: "turned".into(),
                    remaining_seconds: Some(60),
                    aura_radius_feet: None,
                });
                s.divine
                    .necromancy
                    .turning_checks
                    .insert(id.clone(), result);
                s.divine.necromancy.turning_sources.insert(
                    id.clone(),
                    UndeadTurningSource {
                        origin: "self".into(),
                        check: result,
                        source: "Native undead turning".into(),
                    },
                );
                facts.push(format!(
                    "{id}: turned for 10 rounds; flee or cower if unable to flee; approaching within 10 feet ends turning"
                ));
            }
            return Ok(());
        }
        let used = s
            .divine
            .necromancy
            .commands
            .values()
            .try_fold(0u32, |sum, hd| {
                sum.checked_add(*hd)
                    .ok_or_else(|| EngineError::overflow("Commanded-undead HD total overflow"))
            })?;
        let after = used
            .checked_sub(s.divine.necromancy.commands.get(&id).copied().unwrap_or(0))
            .and_then(|remaining| remaining.checked_add(effective))
            .ok_or_else(|| EngineError::overflow("Commanded-undead allocation overflow"))?;
        if turning_level
            >= effective
                .checked_mul(2)
                .ok_or_else(|| EngineError::overflow("Commanding threshold overflow"))?
            && after <= turning_level
        {
            s.divine.necromancy.commands.insert(id.clone(), effective);
            facts.push(format!(
                "{id}: commanded indefinitely (separate rebuking pool)"
            ));
        } else {
            s.scene
                .encounter
                .conditions
                .retain(|c| !(c.target == id && c.source == "Rebuke Undead"));
            s.scene.encounter.conditions.push(EncounterCondition {
                source: "Rebuke Undead".into(),
                target: id.clone(),
                name: "cowering".into(),
                remaining_seconds: Some(60),
                aura_radius_feet: None,
            });
            facts.push(format!(
                "{id}: cowering for 10 rounds; attacks against it gain +2"
            ));
        }
        Ok(())
    }
    fn attach_turning_ledger(
        &self,
        d: &CharacterDraft,
        mut next_ledger: EncounterLedger,
        mut play: PlayResult,
        max_uses: u32,
        spent_before: u32,
        rebuke: bool,
    ) -> EngineResult<PlayResult> {
        let actor_id = ActorId::new("self");
        next_ledger.register_pool(
            actor_id.clone(),
            PoolId::new(TURN_UNDEAD_POOL_ID),
            max_uses,
            PoolResetCadence::Daily,
        );
        if let Some(p) = next_ledger.pools.get_mut(&PoolKey::new(
            actor_id.clone(),
            PoolId::new(TURN_UNDEAD_POOL_ID),
        )) {
            p.spent = spent_before.min(max_uses);
        }
        let spec = dnd35_turning_mechanism_spec(max_uses, rebuke);
        let step = MechanismVm::start(
            &next_ledger,
            VmInvokeRequest {
                actor: actor_id,
                spec,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams::default(),
            },
        )?;
        if let VmStep::Complete(out) = step {
            next_ledger = out.ledger;
        }
        ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    fn resolve_undead_turning(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
        rebuke: bool,
    ) -> EngineResult<PlayResult> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&check) || dice.iter().any(|n| !(1..=6).contains(n)) {
            return Err(EngineError::invalid_input("Supply a d20 and two d6 rolls"));
        }
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err(EngineError::rule_failure("Character snapshot unavailable"));
        }
        let t = snap
            .turning
            .ok_or_else(|| EngineError::rule_failure("No turning ability"))?;
        if t.mode
            != if rebuke {
                crate::TurningMode::Rebuke
            } else {
                crate::TurningMode::Turn
            }
        {
            return Err(EngineError::rule_failure(
                "Turning mode does not match the selected action",
            ));
        }
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let ledger_spent = ledger::require_ledger_pool_available(
            &next_ledger,
            &ActorId::new("self"),
            &PoolId::new(TURN_UNDEAD_POOL_ID),
            "No rebuking attempts remaining",
        )?;
        let max_uses = t.times_per_day.max(0) as u32;
        let spent_before = d
            .class_play
            .scene
            .resources
            .turning_spent
            .max(ledger_spent.unwrap_or(0));
        if spent_before >= max_uses {
            return Err(EngineError::rule_failure("No rebuking attempts remaining"));
        }
        let mut s = d.class_play.clone();
        s.scene.resources.turning_spent = spent_before;
        crate::reactive_actions::spend_standard_action(&mut s, &d.encounter_ledger)?;
        let eligible = Self::collect_turning_targets(&s, rebuke)?;
        let cha = (snap
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("CHA unavailable"))?
            - 10)
            .div_euclid(2);
        let synergy = self.undead_turning_rank_synergy(d)?;
        let check_penalty = crate::combat::ability_check_condition_penalty(&d.class_play, "self")
            + negative_levels(&d.class_play, "self");
        let result = check as i32 + cha + synergy - check_penalty;
        let offset = if result <= 0 {
            -4
        } else if result >= 22 {
            4
        } else {
            (result - 1) / 3 - 3
        };
        let max_hd = (t.level as i32 + offset).max(0) as u32;
        let mut budget = (dice[0] as i32 + dice[1] as i32 + t.damage_bonus).max(0) as u32;
        let mut facts = vec![format!(
            "Undead turning: standard action spent, no opportunity attack; maximum effective HD {max_hd}; HD budget {budget}; Knowledge (religion) synergy +{synergy}; ability-check/negative-level penalty -{check_penalty}; turning check {result}"
        )];
        for (_, id, effective, _hd) in eligible {
            if effective > max_hd || effective > budget {
                continue;
            }
            budget -= effective;
            Self::apply_turning_target(&mut s, id, effective, t.level, result, rebuke, &mut facts)?;
        }
        s.scene.resources.turning_spent = spent_before + 1;
        let play = finish(s, facts)?;
        self.attach_turning_ledger(d, next_ledger, play, max_uses, spent_before, rebuke)
    }
    pub fn bolster_undead(
        &self,
        d: &CharacterDraft,
        roll: u32,
        targets: &[String],
        recipients_adjudicated: bool,
    ) -> EngineResult<PlayResult> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&roll) || targets.is_empty() || !recipients_adjudicated {
            return Err(EngineError::invalid_input(
                "Supply a d20 and the source-adjudicated bolstering recipients",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure("Character snapshot unavailable"));
        }
        let turning = snapshot
            .turning
            .ok_or_else(|| EngineError::rule_failure("Acquire undead rebuking"))?;
        if turning.mode != crate::TurningMode::Rebuke {
            return Err(EngineError::rule_failure(
                "Bolstering requires undead rebuking",
            ));
        }
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let ledger_spent = ledger::require_ledger_pool_available(
            &next_ledger,
            &ActorId::new("self"),
            &PoolId::new(TURN_UNDEAD_POOL_ID),
            "No rebuking uses remain",
        )?;
        let spent_before = d
            .class_play
            .scene
            .resources
            .turning_spent
            .max(ledger_spent.unwrap_or(0));
        if spent_before >= turning.times_per_day.max(0) as u32 {
            return Err(EngineError::rule_failure("No rebuking uses remain"));
        }
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let synergy = self.undead_turning_rank_synergy(d)?;
        let check_penalty = crate::combat::ability_check_condition_penalty(&d.class_play, "self")
            + negative_levels(&d.class_play, "self");
        let check =
            i64::from(roll) + i64::from(charisma) + i64::from(synergy) - i64::from(check_penalty);
        let offset = if check <= 0 {
            -4
        } else if check >= 22 {
            4
        } else {
            (check - 1) / 3 - 3
        };
        let effective = u32::try_from((i64::from(turning.level) + offset).max(0))
            .map_err(|_| EngineError::overflow("Bolstering HD overflow"))?;
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let mut unique = std::collections::BTreeSet::new();
        for target in targets {
            if !unique.insert(target) {
                return Err(EngineError::invalid_input("Duplicate bolstering recipient"));
            }
            let actor =
                d.class_play.scene.actors.get(target).ok_or_else(|| {
                    EngineError::missing_evidence("Register bolstering recipient")
                })?;
            if actor.dead
                || actor.body != TargetBody::Undead
                || crate::targeting::distance(origin, actor) > 60
                || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
                || crate::monk_actions::require_same_plane(&d.class_play, "self", target).is_err()
            {
                return Err(EngineError::rule_failure(
                    "Bolstering requires active undead within 60 feet, line of effect and the same plane; an undead origin may include itself",
                ));
            }
            if !d.class_play.scene.encounter.combat.contains_key(target) {
                return Err(EngineError::missing_evidence("Record recipient actual HD"));
            }
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state.scene.resources.turning_spent = spent_before + 1;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(60)
            .ok_or_else(|| EngineError::overflow("Bolstering expiry overflow"))?;
        state
            .divine
            .necromancy
            .bolsters
            .retain(|effect| effect.expires > state.scene.encounter.seconds);
        let mut facts = vec![format!(
            "Bolstering check {check} (ability-check/negative-level penalty -{check_penalty}): table result {effective} effective HD, until second {expires}; standard action and one rebuking use spent. Recipient allocation was explicitly adjudicated."
        )];
        for target in targets {
            let actual = state
                .scene
                .encounter
                .combat
                .get(target)
                .ok_or_else(|| EngineError::missing_evidence("Recipient HD unavailable"))?
                .hit_dice;
            if effective > actual {
                state.divine.necromancy.bolsters.push(UndeadBolster {
                    origin: "self".into(),
                    target: target.clone(),
                    effective_hd: effective,
                    expires,
                });
            }
            facts.push(format!(
                "{target}: actual HD {actual}, bolstered turning HD {}; actual HP, BAB, saves and creature HD do not increase.",
                bolstered_hd(&state, target, actual)
            ));
        }
        let mut play = finish(state, facts)?;
        ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }
    /// Import a source-adjudicated ongoing turning event, not another attempt.
    pub fn record_external_undead_turning(
        &self,
        d: &CharacterDraft,
        origin: &str,
        target: &str,
        check: i32,
        remaining: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if origin == target || !d.class_play.scene.actors.contains_key(origin) {
            return Err(EngineError::missing_evidence(
                "Register a distinct original turning actor",
            ));
        }
        let recipient = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the turned undead"))?;
        if recipient.dead
            || recipient.body != TargetBody::Undead
            || !(1..=60).contains(&remaining)
            || !(-10000..=10000).contains(&check)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Record a living undead recipient, original check, remaining duration 1-60 seconds and event source",
            ));
        }
        let active = d
            .class_play
            .scene
            .encounter
            .conditions
            .iter()
            .any(|effect| {
                effect.target == target
                    && effect.source == "Turn Undead"
                    && effect.name == "turned"
                    && effect.remaining_seconds.is_none_or(|seconds| seconds > 0)
            });
        if active
            && d.class_play
                .divine
                .necromancy
                .turning_sources
                .get(target)
                .is_some_and(|record| record.origin != origin)
        {
            return Err(EngineError::rule_failure(
                "Another origin's turning is active; resolve overlapping source effects explicitly before replacing provenance",
            ));
        }
        let mut state = d.class_play.clone();
        state.scene.encounter.conditions.retain(|effect| {
            !(effect.target == target && effect.source == "Turn Undead" && effect.name == "turned")
        });
        state.scene.encounter.conditions.push(EncounterCondition {
            source: "Turn Undead".into(),
            target: target.into(),
            name: "turned".into(),
            remaining_seconds: Some(remaining),
            aura_radius_feet: None,
        });
        state.divine.necromancy.turning_checks.remove(target);
        state.divine.necromancy.turning_sources.insert(
            target.into(),
            UndeadTurningSource {
                origin: origin.into(),
                check,
                source: source.trim().into(),
            },
        );
        finish(
            state,
            vec![format!(
                "External turning recorded: {origin} turned {target}, original check {check}, {remaining} seconds remaining; source {source}. No current actor action or turning use is spent for importing this already resolved event."
            )],
        )
    }
    pub fn dispel_undead_turning(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
    ) -> EngineResult<PlayResult> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&check) || dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err(EngineError::invalid_input(
                "Supply a turning d20 and two damage d6 results",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure("Character snapshot unavailable"));
        }
        let turning = snapshot
            .turning
            .ok_or_else(|| EngineError::rule_failure("Acquire undead rebuking"))?;
        if turning.mode != crate::TurningMode::Rebuke {
            return Err(EngineError::rule_failure(
                "Dispelling turning requires undead rebuking",
            ));
        }
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let ledger_spent = ledger::require_ledger_pool_available(
            &next_ledger,
            &ActorId::new("self"),
            &PoolId::new(TURN_UNDEAD_POOL_ID),
            "No rebuking uses remain",
        )?;
        let spent_before = d
            .class_play
            .scene
            .resources
            .turning_spent
            .max(ledger_spent.unwrap_or(0));
        if spent_before >= turning.times_per_day.max(0) as u32 {
            return Err(EngineError::rule_failure("No rebuking uses remain"));
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let synergy = self.undead_turning_rank_synergy(d)?;
        let check_penalty = crate::combat::ability_check_condition_penalty(&d.class_play, "self")
            + negative_levels(&d.class_play, "self");
        let total = check as i32 + charisma + synergy - check_penalty;
        let mut budget = (dice[0] as i32 + dice[1] as i32 + turning.damage_bonus).max(0) as u32;
        let mut candidates = Vec::new();
        for (id, actor) in &d.class_play.scene.actors {
            let active = d
                .class_play
                .scene
                .encounter
                .conditions
                .iter()
                .any(|effect| {
                    effect.target == *id
                        && effect.source == "Turn Undead"
                        && effect.name == "turned"
                        && effect
                            .remaining_seconds
                            .is_none_or(|remaining| remaining > 0)
                });
            if actor.dead
                || actor.body != TargetBody::Undead
                || !active
                || crate::targeting::distance(origin, actor) > 60
                || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
                || crate::monk_actions::require_same_plane(&d.class_play, "self", id).is_err()
            {
                continue;
            }
            let original = d
                .class_play
                .divine
                .necromancy
                .turning_sources
                .get(id)
                .map(|record| record.check)
                .or_else(|| d.class_play.divine.necromancy.turning_checks.get(id).copied())
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "An active turning effect lacks its original check; establish source provenance before dispelling it",
                    )
                })?;
            let hd = d
                .class_play
                .scene
                .encounter
                .combat
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead HD"))?
                .hit_dice;
            let resistance = d
                .class_play
                .divine
                .necromancy
                .actors
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead turn resistance"))?
                .turn_resistance;
            candidates.push((
                crate::targeting::distance(origin, actor),
                id.clone(),
                bolstered_hd(&d.class_play, id, hd)
                    .checked_add(resistance)
                    .ok_or_else(|| EngineError::overflow("Effective HD overflow"))?,
                original,
            ));
        }
        candidates.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state.scene.resources.turning_spent = spent_before + 1;
        let mut facts = vec![format!(
            "Dispel turning: standard action and one rebuking use spent; check {total}, HD budget {budget}, religion synergy {synergy}, ability-check/negative-level penalty -{check_penalty}."
        )];
        let mut dispelled_targets = Vec::new();
        for (_, id, hd, original) in candidates {
            if total < original || hd > budget {
                continue;
            }
            budget -= hd;
            state.scene.encounter.conditions.retain(|effect| {
                !(effect.target == id && effect.source == "Turn Undead" && effect.name == "turned")
            });
            state.divine.necromancy.turning_checks.remove(&id);
            state.divine.necromancy.turning_sources.remove(&id);
            facts.push(format!(
                "{id}: turning ended, check {total} meets original {original}; {hd} effective HD spent. No rebuke or command is applied."
            ));
            dispelled_targets.push(id);
        }
        let mut play = finish(state, facts)?;
        for dispelled in dispelled_targets {
            next_ledger.remove_condition(
                &ActorId::new(dispelled.as_str()),
                &ConditionId::new("turned"),
            );
        }
        ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }
    pub fn release_rebuked_undead(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<PlayResult> {
        let mut s = d.class_play.clone();
        s.divine
            .necromancy
            .commands
            .remove(target)
            .ok_or_else(|| EngineError::rule_failure("Target is not commanded"))?;
        s.divine.necromancy.mental_orders.remove(target);
        finish(s, vec![format!("{target}: command relinquished")])
    }
}

impl Engine {
    /// Knowledge synergy changes the turning check, never turning damage or level.
    fn undead_turning_rank_synergy(&self, d: &CharacterDraft) -> EngineResult<i32> {
        if !self
            .pack()
            .skills
            .values()
            .any(|skill| skill.name.eq_ignore_ascii_case("Knowledge (religion)"))
        {
            return Ok(0);
        }
        Ok(
            if self.actual_skill_ranks(d, "Knowledge (religion)")? >= 5.0 {
                2
            } else {
                0
            },
        )
    }
}

impl Engine {
    /// Existing commands remain explicit; this query never chooses releases.
    pub fn rebuking_command_capacity(&self, d: &CharacterDraft) -> EngineResult<(u32, u32)> {
        let used = d
            .class_play
            .divine
            .necromancy
            .commands
            .values()
            .try_fold(0u32, |sum, hd| {
                sum.checked_add(*hd)
                    .ok_or_else(|| EngineError::overflow("Commanded-undead HD total overflow"))
            })?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let capacity = snapshot
            .turning
            .filter(|turning| turning.mode == crate::TurningMode::Rebuke)
            .map_or(0, |turning| turning.level);
        Ok((used, capacity))
    }
}

fn require_undead_turning_focus(d: &CharacterDraft) -> EngineResult<()> {
    if d.class_play.divine.turning_focus_events.is_empty() {
        return Ok(());
    }
    let event = d
        .class_play
        .divine
        .turning_focus_events
        .last()
        .filter(|event| {
            event.presented
                && event.seconds == d.class_play.scene.encounter.seconds
                && !event.symbol.trim().is_empty()
                && !event.source.trim().is_empty()
        });
    if event.is_none() {
        return Err(EngineError::rule_failure(
            "Present an actual holy or unholy symbol for this current undead-turning attempt; record its current physical presentation and source first",
        ));
    }
    Ok(())
}
impl Engine {
    pub fn record_turning_focus(
        &self,
        d: &CharacterDraft,
        symbol: &str,
        presented: bool,
        source: &str,
        actual: bool,
    ) -> EngineResult<PlayResult> {
        if !actual
            || symbol.trim().is_empty()
            || symbol.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Identify the actual divine symbol and source-confirmed current presentation or loss of access",
            ));
        }
        if presented {
            require_turning_action(d)?;
        }
        let mut state = d.class_play.clone();
        state.divine.turning_focus_events.push(TurningFocusEvent {
            symbol: symbol.trim().into(),
            presented,
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        finish(
            state,
            vec![format!(
                "Divine symbol {symbol}: presented {presented} at current second. This records actual physical access and presentation as part of the upcoming action; no separate action, item ownership, turning use or effect granted. Source: {source}"
            )],
        )
    }
    pub fn require_turning_focus_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.divine.turning_focus_events
            != after.class_play.divine.turning_focus_events
        {
            return Err(EngineError::rule_failure(
                "Use actual divine-symbol presentation events rather than rewriting their history",
            ));
        }
        Ok(())
    }
}
