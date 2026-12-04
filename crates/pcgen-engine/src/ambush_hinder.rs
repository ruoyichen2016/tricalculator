//! Hal Maclean, Out of the Shadows, Dragon #344 pp.102-103.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    ambush::AmbushPrecisionPool,
    ambush_hinder::{
        HinderAttack, HinderEffect, HinderLandMoveRequest, HinderLandProfile, HinderMove,
    },
    class_play::{ClassPlay, TargetBody},
};

pub(crate) fn active(state: &ClassPlay, target: &str) -> bool {
    state.martial_stealth.hinder_effects.iter().any(|effect| {
        effect.target == target
            && effect.started <= state.scene.encounter.seconds
            && effect.expires > state.scene.encounter.seconds
    })
}

/// Each hit expires independently. The floor belongs only to Hinder: it never
/// grants movement to a creature with zero or less than five feet of base speed.
pub(crate) fn land_speed(state: &ClassPlay, target: &str, base: u32) -> u32 {
    if base <= 5 {
        return base;
    }
    let reduction = state
        .martial_stealth
        .hinder_effects
        .iter()
        .filter(|effect| {
            effect.target == target
                && effect.started <= state.scene.encounter.seconds
                && effect.expires > state.scene.encounter.seconds
        })
        .fold(0u32, |sum, effect| {
            sum.saturating_add(effect.reduction_feet)
        });
    base.saturating_sub(reduction).max(5)
}

fn source_text(source: &str) -> Result<(), String> {
    if source.trim().is_empty() || source.len() > 4000 {
        return Err("Record a nonempty Hinder rule or scene source up to 4000 characters".into());
    }
    Ok(())
}

fn target_profile<'a>(state: &'a ClassPlay, target: &str) -> Result<&'a HinderLandProfile, String> {
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or("Register the actual Hinder target")?;
    let profile = state
        .martial_stealth
        .hinder_land_profiles
        .get(target)
        .ok_or("Record this actor's sourced unhindered base land speed first")?;
    if profile.seconds > state.scene.encounter.seconds
        || profile.body != actor.body
        || profile.creature_type != actor.creature_type
    {
        return Err("The land-speed profile does not describe this actor's current form; resolve the changed-form movement rule explicitly".into());
    }
    Ok(profile)
}
pub(crate) fn current_land_speed(state: &ClassPlay, target: &str) -> Result<u32, String> {
    let profile = target_profile(state, target)?;
    Ok(land_speed(state, target, profile.base_land_speed))
}

impl Engine {
    pub fn hinder_available(&self, d: &CharacterDraft) -> bool {
        let scout = d.level_in_class("Scout");
        scout >= 5
            && self.pack().entities.iter().any(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case("Improved Initiative")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
            && self.pack().entities.iter().any(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.id.source == "dragon344_spellthief"
                    && entity.id.key == "hinder_(dragon_344)"
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
    }

    pub fn record_hinder_land_profile(
        &self,
        d: &CharacterDraft,
        target: &str,
        base_land_speed: u32,
        source: &str,
    ) -> Result<PlayResult, String> {
        source_text(source)?;
        if target == "self" {
            return Err(
                "Self land speed comes from the native character movement projection".into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the actual creature")?;
        if actor.body == TargetBody::Object || base_land_speed > 10000 {
            return Err(
                "Record a creature's unhindered base land speed from zero to 10000 feet".into(),
            );
        }
        if active(&d.class_play, target) {
            return Err("An active Hinder reduction retains its original land-speed profile; registering an actor or speed again cannot reset or replace that baseline".into());
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.hinder_land_profiles.insert(
            target.into(),
            HinderLandProfile {
                base_land_speed,
                body: actor.body,
                creature_type: actor.creature_type.clone(),
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Recorded {target}'s unhindered base land speed: {base_land_speed} feet. Hinder effects are separate timed entries, not changes to this baseline. Source: {source}.")])
    }

    pub fn queue_hinder_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
        precision: AmbushPrecisionPool,
        reduction_feet: u32,
        source: &str,
        declared_before_attack_roll: bool,
    ) -> Result<PlayResult, String> {
        source_text(source)?;
        if !self.hinder_available(d) {
            return Err("Acquire Dragon 344 Hinder, Improved Initiative and native Skirmish +2d6 before declaring this ambush".into());
        }
        if precision != AmbushPrecisionPool::Skirmish {
            return Err("Dragon 344 Hinder specifically requires and spends Skirmish; the article's Sneak Attack equivalence does not replace an explicit Skirmish reference".into());
        }
        if !declared_before_attack_roll || !(1..=10).contains(&reduction_feet) {
            return Err("Declare Hinder before the attack roll and choose a positive land-speed reduction no greater than ten feet".into());
        }
        if d.class_play.martial_stealth.hinder_attack.is_some() {
            return Err("Resolve or clear the pending Hinder declaration".into());
        }
        if target == "self" {
            return Err("Choose another creature for this native ambush attack".into());
        }
        target_profile(&d.class_play, target)?;
        let queued = d
            .class_play
            .combat
            .tactics
            .skirmish_strike
            .as_ref()
            .filter(|strike| strike.target == target)
            .ok_or("Queue the actual target's native Skirmish attack first")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let additional = crate::sensory_ambush::pending_precision_cost(
            &d.class_play,
            target,
            AmbushPrecisionPool::Skirmish,
        );
        if queued.dice.len() < 2 + additional
            || crate::scout::skirmish_damage(d, &snapshot.equipment, queued)? <= 0
        {
            return Err("Hinder must spend one distinct qualified Skirmish die and leave at least one after all declared Skirmish ambush costs".into());
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.hinder_attack = Some(HinderAttack {
            target: target.into(),
            precision,
            reduction_feet,
            declared: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Dragon 344 Hinder declared against {target}: sacrifice one Skirmish d6 on a qualified hit to reduce base land speed by {reduction_feet} feet for one minute, stacking with other Hinder hits to a five-foot minimum. The next native melee attack consumes this declaration, including a miss or different target. Source: {source}.")])
    }

    pub fn clear_hinder_attack(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.martial_stealth.hinder_attack = None;
        crate::feature_resolution::finish(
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
        target: &str,
        remaining_skirmish_dice: &[u32],
        qualified_skirmish_damage: i64,
        facts: &mut Vec<String>,
    ) -> Result<i64, String> {
        if declaration.target != target
            || qualified_skirmish_damage <= 0
            || crate::combat::precision_damage_immune(state, target)
        {
            return Ok(0);
        }
        if !self.hinder_available(d)
            || declaration.precision != AmbushPrecisionPool::Skirmish
            || !(1..=10).contains(&declaration.reduction_feet)
            || declaration.declared > state.scene.encounter.seconds
        {
            return Err("Hinder requires the acquired source-specific feat, its current Skirmish prerequisite and a preceding valid declaration".into());
        }
        if remaining_skirmish_dice.len() < 2
            || remaining_skirmish_dice
                .iter()
                .any(|die| !(1..=6).contains(die))
        {
            return Err("Hinder needs one unspent Skirmish d6 and at least one Skirmish d6 remaining after all ambush substitutions".into());
        }
        let base = target_profile(state, target)?.base_land_speed;
        let before = land_speed(state, target, base);
        let forgone_die = remaining_skirmish_dice[0];
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(60)
            .ok_or("Hinder duration overflow")?;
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
        facts.push(format!("Dragon 344 Hinder sacrifices one Skirmish die ({forgone_die} damage); {target}'s base land speed changes from {before} to {after} feet. This hit's chosen {}-foot reduction expires at second {expires}; separate hits stack and expire independently, with Hinder's five-foot floor. No save or extra action is added, and other movement modes are unaffected. Source: {}.",declaration.reduction_feet,declaration.source));
        Ok(i64::from(forgone_die))
    }

    /// Ordinary non-self movement uses a sourced actor profile. This transition
    /// changes position and records the externally spent move action; it does
    /// not pretend self's action ledger controls another creature's turn.
    pub fn move_hindered_actor(
        &self,
        d: &CharacterDraft,
        r: &HinderLandMoveRequest,
    ) -> Result<PlayResult, String> {
        if d.class_play
            .combat
            .knight_tumble_checks
            .contains_key(&r.event)
        {
            return Err("This actual Tumble event has a half/full-speed choice; use its Knight land path so the ordinary move entry cannot bypass its movement budget".into());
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
            return Err("This opponent began its current turn in Bulwark threat; use the Knight square-by-square land path so actual terrain costs cannot be bypassed".into());
        }
        self.move_hindered_actor_with_cost(d, r, None)
    }
    pub(crate) fn move_hindered_actor_with_cost(
        &self,
        d: &CharacterDraft,
        r: &HinderLandMoveRequest,
        movement_cost: Option<u32>,
    ) -> Result<PlayResult, String> {
        source_text(&r.source)?;
        if r.target == "self" {
            return Err("Use self's native movement actions and derived land speed".into());
        }
        if r.event.trim().is_empty()
            || r.event.len() > 200
            || d.class_play
                .martial_stealth
                .hinder_moves
                .contains_key(&r.event)
        {
            return Err("Record a unique actual target move-action event".into());
        }
        if !r.move_action_available || !r.ordinary_land_conditions || !r.opportunities_resolved {
            return Err("This movement needs an available external actor move action, ordinary unobstructed land movement with no armor/load or other speed changes, and resolved or absent opportunities; record those facts in the source".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(&r.target)
            .ok_or("Register the moving actor")?;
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
            return Err(
                "Recorded conditions require a separate restricted-movement rule for this actor"
                    .into(),
            );
        }
        let profile = target_profile(&d.class_play, &r.target)?;
        let speed = land_speed(&d.class_play, &r.target, profile.base_land_speed);
        let displacement = crate::monk_actions::step_distance(actor.x, actor.y, r.x, r.y);
        let cost = movement_cost.unwrap_or(r.path_feet);
        let failed_entry_stop = movement_cost == Some(0) && r.path_feet == 0;
        if failed_entry_stop && speed == 0 {
            return Err(
                "A zero land-speed profile does not establish an available Tumble movement attempt"
                    .into(),
            );
        }
        if r.x.unsigned_abs() > 10000
            || r.y.unsigned_abs() > 10000
            || displacement == 0 && !failed_entry_stop
            || displacement > u64::from(r.path_feet)
            || cost < r.path_feet
            || cost > speed
        {
            return Err("The actual land route must cover the displacement and fit within the actor's current Hinder-adjusted land speed".into());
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
                source: r.source.trim().into(),
            },
        );
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(state,true,vec![format!("{} moves a base route of {} feet to ({},{}), paying {cost} feet from current land speed {speed} after timed Hinder reductions. One external actor move action recorded as {}; no free step, run, charge or opportunity protection is granted. Source: {}.",r.target,r.path_feet,r.x,r.y,r.event,r.source)])
    }
}
