//! Hal Maclean, Out of the Shadows, Dragon #344 pp.102-103.
use crate::rogue_strike::precision_pipeline::{
    ambush_hit_eligible, checked_expiry, finish_play, has_dragon344_feat, has_pack_feat,
    registered_actor, validate_ambush_queue_budget, validate_source_text, AmbushDiceCost,
    OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    ambush::AmbushPrecisionPool,
    ambush_hinder::{
        HinderAttack, HinderEffect, HinderLandMoveRequest, HinderLandProfile, HinderMove,
    },
    class_play::{ClassPlay, TargetBody},
};
pub(crate) use pcgen_engine_core::play_queries::ambush_hinder::{active, land_speed};

fn source_text(source: &str) -> EngineResult<&str> {
    validate_source_text(
        source,
        4000,
        "Record a nonempty Hinder rule or scene source up to 4000 characters",
    )
}

fn target_profile<'a>(state: &'a ClassPlay, target: &str) -> EngineResult<&'a HinderLandProfile> {
    let actor = registered_actor(state, target, "Register the actual Hinder target")?;
    let profile = state
        .martial_stealth
        .hinder_land_profiles
        .get(target)
        .or_missing("Record this actor's sourced unhindered base land speed first")?;
    if profile.seconds > state.scene.encounter.seconds
        || profile.body != actor.body
        || profile.creature_type != actor.creature_type
    {
        return Err(EngineError::rule_failure(
            "The land-speed profile does not describe this actor's current form; resolve the changed-form movement rule explicitly",
        ));
    }
    Ok(profile)
}

pub(crate) fn current_land_speed(state: &ClassPlay, target: &str) -> EngineResult<u32> {
    let profile = target_profile(state, target)?;
    Ok(land_speed(state, target, profile.base_land_speed))
}

impl Engine {
    pub fn hinder_available(&self, d: &CharacterDraft) -> bool {
        d.level_in_class("Scout") >= 5
            && has_pack_feat(self, d, "Improved Initiative")
            && has_dragon344_feat(self, d, "hinder_(dragon_344)")
    }

    pub fn record_hinder_land_profile(
        &self,
        d: &CharacterDraft,
        target: &str,
        base_land_speed: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let trimmed = source_text(source)?;
        if target == "self" {
            return Err(EngineError::rule_failure(
                "Self land speed comes from the native character movement projection",
            ));
        }
        let actor = registered_actor(&d.class_play, target, "Register the actual creature")?;
        if actor.body == TargetBody::Object || base_land_speed > 10000 {
            return Err(EngineError::invalid_input(
                "Record a creature's unhindered base land speed from zero to 10000 feet",
            ));
        }
        if active(&d.class_play, target) {
            return Err(EngineError::rule_failure(
                "An active Hinder reduction retains its original land-speed profile; registering an actor or speed again cannot reset or replace that baseline",
            ));
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.hinder_land_profiles.insert(
            target.into(),
            HinderLandProfile {
                base_land_speed,
                body: actor.body,
                creature_type: actor.creature_type.clone(),
                seconds: state.scene.encounter.seconds,
                source: trimmed.into(),
            },
        );
        finish_play(
            state,
            true,
            vec![format!(
                "Recorded {target}'s unhindered base land speed: {base_land_speed} feet. Hinder effects are separate timed entries, not changes to this baseline. Source: {source}."
            )],
        )
    }

    pub fn queue_hinder_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
        precision: AmbushPrecisionPool,
        reduction_feet: u32,
        source: &str,
        declared_before_attack_roll: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed = source_text(source)?;
        if !self.hinder_available(d) {
            return Err(EngineError::rule_failure(
                "Acquire Dragon 344 Hinder, Improved Initiative and native Skirmish +2d6 before declaring this ambush",
            ));
        }
        if precision != AmbushPrecisionPool::Skirmish {
            return Err(EngineError::rule_failure(
                "Dragon 344 Hinder specifically requires and spends Skirmish; the article's Sneak Attack equivalence does not replace an explicit Skirmish reference",
            ));
        }
        if !declared_before_attack_roll || !(1..=10).contains(&reduction_feet) {
            return Err(EngineError::invalid_input(
                "Declare Hinder before the attack roll and choose a positive land-speed reduction no greater than ten feet",
            ));
        }
        if d.class_play.martial_stealth.hinder_attack.is_some() {
            return Err(EngineError::rule_failure(
                "Resolve or clear the pending Hinder declaration",
            ));
        }
        if target == "self" {
            return Err(EngineError::invalid_input(
                "Choose another creature for this native ambush attack",
            ));
        }
        target_profile(&d.class_play, target)?;
        validate_ambush_queue_budget(
            self,
            d,
            target,
            AmbushPrecisionPool::Skirmish,
            AmbushDiceCost::standard_ambush(1)?,
            "Hinder must spend one distinct qualified Skirmish die and leave at least one after all declared Skirmish ambush costs",
        )?;
        let mut state = d.class_play.clone();
        state.martial_stealth.hinder_attack = Some(HinderAttack {
            target: target.into(),
            precision,
            reduction_feet,
            declared: state.scene.encounter.seconds,
            source: trimmed.into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Dragon 344 Hinder declared against {target}: sacrifice one Skirmish d6 on a qualified hit to reduce base land speed by {reduction_feet} feet for one minute, stacking with other Hinder hits to a five-foot minimum. The next native melee attack consumes this declaration, including a miss or different target. Source: {source}."
            )],
        )
    }

    pub fn clear_hinder_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.martial_stealth.hinder_attack = None;
        finish_play(
            state,
            true,
            vec!["Pending Hinder declaration cleared; existing timed reductions remain.".into()],
        )
    }

    /// Called only for an actual native hit, after all earlier costs have been
    /// removed from this same Skirmish pool. A positive return consumes one die.
    pub(crate) fn resolve_hinder(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        declaration: &HinderAttack,
        ctx: crate::ambush::AmbushPrecisionContext<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        if !ambush_hit_eligible(&declaration.target, state, ctx) {
            return Ok(0);
        }
        let target = ctx.target;
        if !self.hinder_available(d)
            || declaration.precision != AmbushPrecisionPool::Skirmish
            || !(1..=10).contains(&declaration.reduction_feet)
            || declaration.declared > state.scene.encounter.seconds
        {
            return Err(EngineError::rule_failure(
                "Hinder requires the acquired source-specific feat, its current Skirmish prerequisite and a preceding valid declaration",
            ));
        }
        let payment = AmbushDiceCost::standard_ambush(1)?.pay_from_remaining(
            ctx.remaining_dice,
            "Hinder needs one unspent Skirmish d6 and at least one Skirmish d6 remaining after all ambush substitutions",
        )?;
        let base = target_profile(state, target)?.base_land_speed;
        let before = land_speed(state, target, base);
        let forgone_die = payment.forgone_dice[0];
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            60,
            "Hinder duration overflow",
        )?;
        state.martial_stealth.hinder_effects.push(HinderEffect {
            target: target.into(),
            precision: declaration.precision,
            reduction_feet: declaration.reduction_feet,
            started: state.scene.encounter.seconds,
            expires,
            forgone_die,
            source: declaration.source.clone(),
        });
        let after = land_speed(state, target, base);
        facts.push(format!(
            "Dragon 344 Hinder sacrifices one Skirmish die ({forgone_die} damage); {target}'s base land speed changes from {before} to {after} feet. This hit's chosen {}-foot reduction expires at second {expires}; separate hits stack and expire independently, with Hinder's five-foot floor. No save or extra action is added, and other movement modes are unaffected. Source: {}.",
            declaration.reduction_feet, declaration.source
        ));
        Ok(payment.forgone_damage)
    }

    /// Ordinary non-self movement uses a sourced actor profile. This transition
    /// changes position and records the externally spent move action; it does
    /// not pretend self's action ledger controls another creature's turn.
    pub fn move_hindered_actor(
        &self,
        d: &CharacterDraft,
        r: &HinderLandMoveRequest,
    ) -> EngineResult<PlayResult> {
        if d.class_play
            .combat
            .knight_tumble_checks
            .contains_key(&r.event)
        {
            return Err(EngineError::rule_failure(
                "This actual Tumble event has a half/full-speed choice; use its Knight land path so the ordinary move entry cannot bypass its movement budget",
            ));
        }
        if crate::knight_defense::bulwark_active(d)
            && !crate::spirit_form::incorporeal(&d.class_play, &r.target)
            && d.class_play
                .combat
                .tactics
                .knight_foe_turns
                .get(&r.target)
                .is_some_and(|turn| !turn.ended && turn.started_threatened)
            && crate::monk_actions::actor_plane(&d.class_play, "self")
                == crate::monk_actions::actor_plane(&d.class_play, &r.target)
        {
            return Err(EngineError::rule_failure(
                "This opponent began its current turn in Bulwark threat; use the Knight square-by-square land path so actual terrain costs cannot be bypassed",
            ));
        }
        self.move_hindered_actor_with_cost(d, r, None)
    }

    pub(crate) fn move_hindered_actor_with_cost(
        &self,
        d: &CharacterDraft,
        r: &HinderLandMoveRequest,
        movement_cost: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let trimmed = source_text(&r.source)?;
        if r.target == "self" {
            return Err(EngineError::rule_failure(
                "Use self's native movement actions and derived land speed",
            ));
        }
        if validate_source_text(&r.event, 200, "invalid event").is_err()
            || d.class_play
                .martial_stealth
                .hinder_moves
                .contains_key(&r.event)
        {
            return Err(EngineError::invalid_input(
                "Record a unique actual target move-action event",
            ));
        }
        if !r.move_action_available || !r.ordinary_land_conditions || !r.opportunities_resolved {
            return Err(EngineError::rule_failure(
                "This movement needs an available external actor move action, ordinary unobstructed land movement with no armor/load or other speed changes, and resolved or absent opportunities; record those facts in the source",
            ));
        }
        let actor = registered_actor(&d.class_play, &r.target, "Register the moving actor")?;
        if actor.dead
            || actor.unconscious
            || actor.body == TargetBody::Object
            || crate::bard::fascinated(d, &r.target)
            || crate::combat::blinded(&d.class_play, &r.target)
            || crate::divine_mind::fatigue_severity(d, &r.target) > 0
            || [
                "paralyzed",
                "prone",
                "bound",
                "immobilized",
                "dazed",
                "panicked",
                "confused",
                "entangled",
                "slowed",
                "staggered",
                "nauseated",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, &r.target, name))
        {
            return Err(EngineError::rule_failure(
                "Recorded conditions require a separate restricted-movement rule for this actor",
            ));
        }
        let profile = target_profile(&d.class_play, &r.target)?;
        let speed = land_speed(&d.class_play, &r.target, profile.base_land_speed);
        let displacement = crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y);
        let cost = movement_cost.unwrap_or(r.path_feet);
        let failed_entry_stop = movement_cost == Some(0) && r.path_feet == 0;
        if failed_entry_stop && speed == 0 {
            return Err(EngineError::rule_failure(
                "A zero land-speed profile does not establish an available Tumble movement attempt",
            ));
        }
        if r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || (displacement == 0 && !failed_entry_stop)
            || displacement > u64::from(r.path_feet)
            || cost < r.path_feet
            || cost > speed
        {
            return Err(EngineError::rule_failure(
                "The actual land route must cover the displacement and fit within the actor's current Hinder-adjusted land speed",
            ));
        }
        let mut destination = actor.clone();
        destination.x = r.x;
        destination.y = r.y;
        let mut state = d.class_play.clone();
        crate::targeting::end_turning_on_approach(&mut state, &r.target, actor, &destination);
        state.scene.actors.insert(r.target.clone(), destination);
        state.martial_stealth.hinder_moves.insert(
            r.event.clone(),
            HinderMove {
                movement_cost,
                target: r.target.clone(),
                from: [actor.x, actor.y],
                to: [r.x, r.y],
                path_feet: r.path_feet,
                base_land_speed: profile.base_land_speed,
                effective_land_speed: speed,
                seconds: state.scene.encounter.seconds,
                source: trimmed.into(),
            },
        );
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        finish_play(
            state,
            true,
            vec![format!(
                "{} moves a base route of {} feet to ({},{}), paying {cost} feet from current land speed {speed} after timed Hinder reductions. One external actor move action recorded as {}; no free step, run, charge or opportunity protection is granted. Source: {}.",
                r.target, r.path_feet, r.x, r.y, r.event, r.source
            )],
        )
    }
}
