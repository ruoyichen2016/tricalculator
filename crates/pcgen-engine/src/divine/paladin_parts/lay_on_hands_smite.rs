use super::active;
use super::mount_courage::mount_death_penalty;
use super::types_specs::{
    dnd35_lay_on_hands_spec, extra_lay_on_hands_count, has_hands_of_a_healer,
    normalize_feature_token, pf1_lay_on_hands_spec, require_capable_paladin_actor,
    resolve_paladin_rule_lens, PaladinLayOnHandsRequest, Pf1LayOnHandsOutcome,
    Pf1LayOnHandsProfile, Pf1LayOnHandsRequest, LAY_ON_HANDS_POOL_KEY, PF1_LAY_ON_HANDS_POOL_ID,
};
use crate::{
    class_play::PlayResult,
    mechanism_vm::{
        resolve_single_d20_pipeline, InvocationParams, MechanismVm, PreRollPoolConfig, RollAnswer,
        RollPipelineConfig, VmInvokeRequest, VmStep,
    },
    primitives::{
        pool::{
            ledger_pool_counter, resolve_touch_healing_pool, spend_daily_use,
            sync_ledger_hp_from_play, sync_ledger_pool, DailyCounter, TouchHealingEffect,
            TouchHealingPoolSpec, TouchHealingRequest, UndeadPoolBehavior,
        },
        sla::{
            finish_checked, validate_d20, validate_target_present, validate_touch_geometry,
            TouchWillingness,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::TargetBody,
    encounter_ledger::EncounterLedger,
    mechanisms::{ActorId, MechanismSpec, PoolId, PoolResetCadence, RiderHookSpec, RiderPayload},
    rule_lens::ContestLens,
    weapon_modes::AttackDelivery,
};
use std::collections::BTreeSet;

impl Engine {
    /// Queries the Paladin's daily 3.5e Lay on Hands healing point pool (`level * CHA mod`),
    /// scaling with *Extra Lay on Hands* (`+2 * CHA mod` per feat instance) and
    /// *Hands of a Healer* (`+2` effective Charisma) while preserving bit-identical baseline math.
    pub fn paladin_lay_on_hands_pool_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<DailyCounter> {
        let level = d.level_in_class("Paladin");
        if level < 2 || !active(d) {
            return Err(EngineError::rule_failure(
                "Lay on Hands requires an active Paladin of level 2 or higher",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let cha = snapshot.stats.get("CHA").copied().unwrap_or(0);
        let hands_healer = has_hands_of_a_healer(d);
        let extra_feats = extra_lay_on_hands_count(d);
        let effective_cha = cha.saturating_add(if hands_healer { 2 } else { 0 });
        if effective_cha < 12 {
            return Err(EngineError::rule_failure(
                "Lay on Hands requires current Charisma 12 or higher",
            ));
        }
        let cha_mod = ((effective_cha - 10).div_euclid(2)).max(0) as u32;
        let base_capacity = self
            .class_feature_values(d)
            .ok()
            .and_then(|features| {
                features.into_iter().find_map(|f| {
                    (f.class_id == "Paladin" && f.name.eq_ignore_ascii_case("Lay on Hands"))
                        .then_some(f.daily_uses)
                        .flatten()
                })
            })
            .unwrap_or_else(|| level.saturating_mul(((cha - 10).div_euclid(2)).max(0) as u32));
        let hands_bonus = if hands_healer { level } else { 0 };
        let extra_bonus = extra_feats.saturating_mul(2).saturating_mul(cha_mod);
        let capacity = base_capacity
            .saturating_add(hands_bonus)
            .saturating_add(extra_bonus);
        Ok(DailyCounter::from_map(
            &d.class_play.scene.resources.daily,
            LAY_ON_HANDS_POOL_KEY,
            capacity,
        ))
    }

    /// Resolve a Paladin's PF1 Lay on Hands discrete-use pool (`level / 2 + CHA mod + 2 * Extra Lay on Hands`)
    /// and `(level / 2)d6` dice count.
    pub fn pf1_lay_on_hands_profile_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<Pf1LayOnHandsProfile> {
        let level = d.level_in_class("Paladin");
        if level < 2 || !active(d) {
            return Err(EngineError::rule_failure(
                "Lay on Hands requires an active Paladin of level 2 or higher",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let cha = snapshot.stats.get("CHA").copied().unwrap_or(10);
        let charisma_mod = (cha - 10).div_euclid(2);
        let extra_feats = extra_lay_on_hands_count(d);
        let base_uses = (i32::try_from(level / 2).unwrap_or(i32::MAX) + charisma_mod).max(0) as u32;
        let daily_uses = base_uses.saturating_add(extra_feats.saturating_mul(2));
        Ok(Pf1LayOnHandsProfile {
            paladin_level: level,
            charisma_mod,
            extra_lay_on_hands_feats: extra_feats,
            daily_uses,
            dice_count: level / 2,
        })
    }

    /// Build the edition-appropriate Lay on Hands [`MechanismSpec`] using the character's
    /// effective [`RuleLens`] (`Pf1CmbCmd` -> PF1 open-hook discrete uses; `Dnd35Opposed` -> 3.5e point pool).
    pub fn lay_on_hands_mechanism_spec(
        &self,
        d: &CharacterDraft,
        self_target: bool,
        harm_undead: bool,
        dnd35_spend_points: u32,
    ) -> EngineResult<MechanismSpec> {
        let lens = resolve_paladin_rule_lens(self.pack(), d);
        if matches!(lens.horizon.contest, ContestLens::Pf1CmbCmd) {
            let profile = self.pf1_lay_on_hands_profile_checked(d)?;
            Ok(pf1_lay_on_hands_spec(
                profile.daily_uses,
                profile.dice_count,
                self_target,
                harm_undead,
            ))
        } else {
            let pool = self.paladin_lay_on_hands_pool_checked(d)?;
            Ok(dnd35_lay_on_hands_spec(
                pool.capacity,
                dnd35_spend_points.max(1),
                false,
            ))
        }
    }

    /// Execute PF1 Lay on Hands via `MechanismIR` + `MechanismVm`, firing all unlocked open
    /// `InvokeHook("lay_on_hands")` Mercy riders and updating `EncounterLedger`.
    pub fn pf1_lay_on_hands_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: Pf1LayOnHandsRequest<'_>,
    ) -> EngineResult<Pf1LayOnHandsOutcome> {
        if req.target.trim().is_empty() {
            return Err(EngineError::invalid_input(
                "Lay on Hands requires a non-empty target actor ID",
            ));
        }
        require_capable_paladin_actor(d, ledger)?;
        let profile = self.pf1_lay_on_hands_profile_checked(d)?;
        if req.dice_rolls.len() != profile.dice_count as usize
            || req.dice_rolls.iter().any(|&die| !(1..=6).contains(&die))
        {
            return Err(EngineError::invalid_input(format!(
                "PF1 Lay on Hands requires {} d6 roll(s) in 1..=6",
                profile.dice_count
            )));
        }
        let self_target = req.target == "self" && !req.target_is_undead;
        let spec = pf1_lay_on_hands_spec(
            profile.daily_uses,
            profile.dice_count,
            self_target,
            req.target_is_undead,
        );
        let action_cost = spec.action_cost;
        let mut owned = req.owned_features.clone();
        for (_, name) in &d.abilities {
            owned.insert(name.trim().to_string());
            let norm = normalize_feature_token(name);
            if !norm.is_empty() {
                owned.insert(norm);
            }
        }
        // PF1 Mercies curing conditions apply only when healing living targets, not harming undead.
        let active_riders: Vec<RiderHookSpec> = if req.target_is_undead {
            req.open_riders
                .iter()
                .filter(|r| !matches!(r.payload, RiderPayload::CureConditions { .. }))
                .cloned()
                .collect()
        } else {
            req.open_riders.to_vec()
        };
        let target_id = ActorId::new(req.target);
        let actor_id = ActorId::new("self");
        let step = MechanismVm::start(
            ledger,
            VmInvokeRequest {
                actor: actor_id.clone(),
                spec,
                open_riders: active_riders,
                owned_features: owned.clone(),
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    target: Some(target_id.clone()),
                    damage_defense: req.target_defense,
                    ..InvocationParams::default()
                },
            },
        )?;
        let mut outcome = match step {
            VmStep::Complete(out) => *out,
            VmStep::AwaitRoll {
                request,
                continuation,
            } => {
                let resumed = MechanismVm::resume(
                    *continuation,
                    RollAnswer::new(request.request_id, req.dice_rolls.to_vec()),
                )?;
                match resumed {
                    VmStep::Complete(out) => *out,
                    VmStep::AwaitRoll { request: extra, .. } => {
                        return Err(EngineError::rule_failure(format!(
                            "Unexpected extra roll prompt '{}' during Lay on Hands",
                            extra.request_id
                        )));
                    }
                }
            }
        };
        let dice_sum: i64 = req
            .dice_rolls
            .iter()
            .fold(0i64, |acc, &d6| acc.saturating_add(i64::from(d6)));
        let mut healed_hp = 0i64;
        let mut applied_suppression_masks = Vec::new();
        if !req.target_is_undead {
            healed_hp =
                crate::heal::apply_ledger_healing(&mut outcome.ledger, &target_id, dice_sum);
            for mask in req.suppression_masks {
                if owned.contains(&mask.required_feature) {
                    crate::heal::suppress_ledger_conditions(
                        &mut outcome.ledger,
                        &target_id,
                        &mask.mask_id,
                        mask.suppressed_conditions.clone(),
                        &mask.label,
                        mask.duration_rounds,
                    )?;
                    applied_suppression_masks.push(mask.mask_id.clone());
                }
            }
        } else if let Some(report) = &outcome.damage_report {
            crate::heal::apply_ledger_damage_report(&mut outcome.ledger, &target_id, report);
        }
        let pool_counter = ledger_pool_counter(
            &outcome.ledger,
            &actor_id,
            &PoolId::new(PF1_LAY_ON_HANDS_POOL_ID),
            profile.daily_uses,
        );
        let (pool_remaining, pool_capacity) = (pool_counter.remaining(), pool_counter.capacity);
        Ok(Pf1LayOnHandsOutcome {
            ledger: outcome.ledger,
            action_cost,
            pool_remaining,
            pool_capacity,
            dice_count: profile.dice_count,
            dice_sum,
            healed_hp,
            damage_report: outcome.damage_report,
            triggered_riders: outcome.triggered_riders,
            applied_suppression_masks,
            events: outcome.events,
        })
    }

    fn attach_lay_on_hands_ledger(
        mut next_ledger: EncounterLedger,
        mut play: PlayResult,
        pool_before: DailyCounter,
        request: PaladinLayOnHandsRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let spent_after = play
            .state
            .scene
            .resources
            .daily
            .get(LAY_ON_HANDS_POOL_KEY)
            .copied()
            .unwrap_or(pool_before.spent);
        let points_spent = spent_after.saturating_sub(pool_before.spent);
        let actor_id = ActorId::new("self");
        let target_id = ActorId::new(request.target);
        let pool_id = PoolId::new(PF1_LAY_ON_HANDS_POOL_ID);
        sync_ledger_pool(
            &mut next_ledger,
            &actor_id,
            &pool_id,
            pool_before,
            PoolResetCadence::Daily,
        );
        if play.success && points_spent > 0 {
            let spec = dnd35_lay_on_hands_spec(
                pool_before.capacity,
                points_spent,
                request.clamp_to_remaining,
            );
            let step = MechanismVm::start(
                &next_ledger,
                VmInvokeRequest {
                    actor: actor_id,
                    spec,
                    open_riders: Vec::new(),
                    owned_features: BTreeSet::new(),
                    flex_catalog: Vec::new(),
                    params: InvocationParams {
                        target: Some(target_id),
                        ..InvocationParams::default()
                    },
                },
            )?;
            if let VmStep::Complete(out) = step {
                next_ledger = out.ledger;
            }
            sync_ledger_hp_from_play(&mut next_ledger, &play.state, request.target);
        }
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    /// Typed `EngineResult`-native Paladin Lay on Hands resolver delegating
    /// pool validation, clamping, undead positive-energy damage, daily
    /// spend, and authoritative `EncounterLedger` synchronization.
    pub fn paladin_lay_on_hands(
        &self,
        d: &CharacterDraft,
        request: PaladinLayOnHandsRequest<'_>,
    ) -> EngineResult<PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        let mut pool = self.paladin_lay_on_hands_pool_checked(d)?;
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let ledger_spent = crate::necromancy::ledger::require_ledger_pool_available(
            &next_ledger,
            &ActorId::new("self"),
            &PoolId::new(PF1_LAY_ON_HANDS_POOL_ID),
            "Insufficient Lay on Hands points",
        )?;
        let mut staged = d.clone();
        if let Some(spent) = ledger_spent {
            let entry = staged
                .class_play
                .scene
                .resources
                .daily
                .entry(LAY_ON_HANDS_POOL_KEY.to_string())
                .or_default();
            *entry = (*entry).max(spent);
            pool.spent = pool.spent.max(spent);
        }
        let caster =
            validate_target_present(&staged.class_play, "self", "Register self in the scene")?;
        if caster.dead || caster.unconscious {
            return Err(EngineError::rule_failure(
                "An unconscious or dead actor cannot use this ability",
            ));
        }
        let recipient =
            validate_target_present(&staged.class_play, request.target, "Unknown target")?;
        if recipient.dead {
            return Err(EngineError::rule_failure("Target is dead or destroyed"));
        }
        if recipient.body == TargetBody::LivingConstruct {
            return Err(EngineError::needs_ruling(
                "Supernatural Lay on Hands vitality interaction with Living Construct bodies requires an explicit table ruling",
            ));
        }
        crate::monk_actions::require_same_plane(&staged.class_play, "self", request.target)?;
        if request.target != "self" {
            validate_touch_geometry(
                caster,
                recipient,
                TouchWillingness::Any,
                "Target is outside touch reach or line of effect",
            )?;
        }
        let empty_ability = std::collections::BTreeMap::new();
        let spec = TouchHealingPoolSpec {
            pool_key: LAY_ON_HANDS_POOL_KEY,
            daily_capacity: pool.capacity,
            max_single_touch: None,
            clamp_to_remaining: request.clamp_to_remaining,
            cap_half_hp: false,
            undead_behavior: UndeadPoolBehavior::Damages,
            living_construct_half_effect: false,
            condition_costs: None,
            supported_conditions: &[],
            ability_damage_point_cost: None,
            negative_level_cost: None,
            insufficient_points_message: "Insufficient Lay on Hands points",
        };
        let outcome = resolve_touch_healing_pool(
            &staged.class_play,
            &spec,
            &TouchHealingRequest {
                target: request.target,
                healing_points: request.points,
                conditions: &[],
                ability_recovery: &empty_ability,
                negative_levels: 0,
            },
        )?;
        let mut state = staged.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        let mut facts = vec![
            "Lay on Hands spends one standard action on the tracked actual own turn, including an unsuccessful undead touch; healing points are spent only after a successful touch.".into(),
        ];
        let needs_touch_attack = matches!(outcome.effect, TouchHealingEffect::DamagedUndead { .. })
            || request.target != "self" && !recipient.willing();
        if needs_touch_attack && !self.resolve_paladin_touch_hit(&staged, request, &mut facts)? {
            facts.push("Touch missed; no healing points spent. The attempted touch action remains spent; choose the point expenditure only after a hit.".into());
            let play = finish_checked(state, false, facts)?;
            return Self::attach_lay_on_hands_ledger(next_ledger, play, pool, request);
        }
        let updated = spend_daily_use(
            &mut state.scene.resources.daily,
            LAY_ON_HANDS_POOL_KEY,
            pool.capacity,
            outcome.total_points_spent,
            spec.insufficient_points_message,
        )?;
        match outcome.effect {
            TouchHealingEffect::HealedLiving { effective_hp, .. } => {
                crate::encounter_health::apply_magical_healing(
                    &mut state,
                    request.target,
                    effective_hp,
                    false,
                    &mut facts,
                )?;
            }
            TouchHealingEffect::DamagedUndead { damage, .. } => {
                let fort = self.effective_save_bonus(
                    &staged,
                    request.target,
                    pcgen_core::magic::SaveKind::Fortitude,
                )?;
                crate::encounter_health::apply_damage(
                    self,
                    &staged,
                    &mut state,
                    crate::encounter_health::DamagePacket {
                        target: request.target,
                        damage,
                        massive: request.massive_roll,
                        fort,
                    },
                    &mut facts,
                )?;
            }
            TouchHealingEffect::HealedUndead { .. }
            | TouchHealingEffect::CuresOnly
            | TouchHealingEffect::UnaffectedUndead => {
                facts.push(format!("{}: unaffected body type", request.target));
            }
        }
        facts.push(format!(
            "Lay on Hands: spent {} points ({}/{} daily used, {} remaining).",
            outcome.total_points_spent,
            updated.spent,
            updated.capacity,
            updated.remaining()
        ));
        let play = finish_checked(state, true, facts)?;
        Self::attach_lay_on_hands_ledger(next_ledger, play, pool, request)
    }

    fn resolve_paladin_touch_hit(
        &self,
        d: &CharacterDraft,
        request: PaladinLayOnHandsRequest<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let roll = validate_d20(
            request.touch_roll.unwrap_or(0),
            "A d20 roll from 1 to 20 is required",
        )?;
        let defense = d
            .class_play
            .scene
            .encounter
            .combat
            .get(request.target)
            .ok_or_else(|| EngineError::missing_evidence("Record target touch AC first"))?;
        let snapshot = self.evaluate(d);
        let strength = snapshot
            .stats
            .get("STR")
            .ok_or_else(|| EngineError::rule_data("STR unavailable"))?;
        let bonus = snapshot.base_attack_bonus
            + (strength - 10).div_euclid(2)
            + crate::combat::helpless_melee_bonus(&d.class_play, request.target)
            + mount_death_penalty(d)
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            - crate::necromancy::negative_levels(&d.class_play, "self");
        let ac = defense.touch_ac - crate::dark_companion::penalty(d, request.target)
            + crate::necromancy::ability_delta(&d.class_play, request.target, "DEX")?
            + crate::combat::stunned_ac_delta(&d.class_play, request.target)?
            + crate::combat::helpless_ac_delta(&d.class_play, request.target)?;
        let outcome = resolve_single_d20_pipeline(
            RollPipelineConfig {
                label: "Paladin Lay on Hands Touch".to_string(),
                delivery: AttackDelivery::Melee,
                base_modifier: bonus,
                target_dc: Some(ac),
                crit_profile: None,
                stack_crit_doublers: false,
                pre_roll: PreRollPoolConfig::default(),
                concealment: None,
                post_roll_interrupts: Vec::new(),
            },
            roll,
        )?;
        facts.push(format!(
            "{}: melee touch d20 {roll} + {bonus} vs AC {ac}",
            request.target
        ));
        Ok(outcome.hit)
    }

    pub fn declare_smite_evil(&self, d: &CharacterDraft, target: &str) -> EngineResult<PlayResult> {
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = ActorId::new("self");
        let ledger_spent = crate::necromancy::ledger::require_ledger_pool_available(
            &next_ledger,
            &self_actor,
            &PoolId::new(crate::necromancy::ledger::PALADIN_SMITE_EVIL_POOL_ID),
            "No Smite Evil uses remain",
        )?;
        if crate::necromancy::ledger::active_smite_evil_target(&next_ledger, &self_actor).is_some()
            || d.encounter_ledger.pending_smite_target().is_some()
        {
            return Err(EngineError::rule_failure("A smite is already declared"));
        }
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Paladin");
        if level == 0 || !active(d) {
            return Err(EngineError::rule_failure(
                "Smite Evil requires an active Paladin",
            ));
        }
        if !d.class_play.scene.actors.contains_key(target)
            || !d.class_play.scene.actor_evil.contains_key(target)
        {
            return Err(EngineError::missing_evidence(
                "Record the target and its evil alignment fact first",
            ));
        }
        let total = (1 + level / 5).min(5);
        let mut smite_counter = DailyCounter::from_map(
            &d.class_play.scene.resources.daily,
            crate::necromancy::ledger::PALADIN_SMITE_MIRROR_KEY,
            total,
        );
        if let Some(spent) = ledger_spent {
            smite_counter.spent = smite_counter.spent.max(spent);
        }
        smite_counter.require_available(1, "No Smite Evil uses remain")?;
        let mut state = d.class_play.clone();
        if let Some(spent) = ledger_spent {
            let entry = state
                .scene
                .resources
                .daily
                .entry(crate::necromancy::ledger::PALADIN_SMITE_MIRROR_KEY.to_string())
                .or_default();
            *entry = (*entry).max(spent);
        }
        next_ledger.set_pending_smite_target(Some(target));
        let mut staged = d.clone();
        staged.encounter_ledger = next_ledger.clone();
        crate::necromancy::ledger::sync_paladin_to_ledger(self, &staged, &state, &mut next_ledger)?;
        state.combat.tactics.devoted_inquisitor_save = None;
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(PlayResult {
            state,
            ledger: Some(next_ledger),
            success: true,
            facts: vec!["Smite Evil declared for the next melee attack against this target; that attack consumes the daily use even on a miss or a non-evil target.".into()],
        })
    }
}
