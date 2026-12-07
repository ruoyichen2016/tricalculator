//! Native Monk actions. Source: https://www.d20srd.org/srd/classes/monk.htm

#[path = "ledger.rs"]
pub mod ledger;

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{BodyImmunity, TargetBody},
    magic::SaveKind,
};
pub(crate) use pcgen_engine_core::play_queries::monk_actions::{actor_plane, require_same_plane};

#[derive(Debug, Clone, Copy)]
pub(crate) struct StunningFistHit<'a> {
    pub(crate) target: &'a str,
    pub(crate) damaging_hit: bool,
    pub(crate) unarmed: bool,
    pub(crate) qualifying_sneak: bool,
}

pub(crate) fn end_stunning_fist_stuns(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    source: &str,
) {
    for stun in state
        .martial_stealth
        .stunning_fist_stuns
        .iter_mut()
        .chain(state.psionics.lurk_stuns.iter_mut())
        .filter(|stun| stun.target == target && stun.ended.is_none())
    {
        stun.ended = Some(state.scene.encounter.seconds);
        stun.source.push_str(&format!("; ended: {source}"));
    }
}
pub(crate) fn expire_stunning_fist_stuns(
    state: &mut pcgen_core::class_play::ClassPlay,
    facts: &mut Vec<String>,
) {
    let Some(turn) = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .map(|turn| turn.turn)
    else {
        return;
    };
    for stun in state
        .martial_stealth
        .stunning_fist_stuns
        .iter_mut()
        .chain(state.psionics.lurk_stuns.iter_mut())
        .filter(|stun| stun.ended.is_none() && turn >= stun.ends_on_turn)
    {
        stun.ended = Some(state.scene.encounter.seconds);
        facts.push(format!("Stun on {} ended before actual own turn {turn}; its source and dropped-item history remain.",stun.target));
    }
}
pub(crate) fn drop_stunned_objects(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    source: &str,
    record_unresolved: bool,
    facts: &mut Vec<String>,
) {
    let Some(actor) = state.scene.actors.get(target) else {
        return;
    };
    let body = actor.body;
    let creature_type = actor.creature_type.clone();
    let mut items = std::collections::BTreeMap::new();
    let mut unresolved_hands = true;
    if let Some(profile) = state
        .martial_stealth
        .lacerate_hands
        .get_mut(target)
        .filter(|profile| profile.body == body && profile.creature_type == creature_type)
    {
        unresolved_hands = false;
        for (hand, item) in &mut profile.hands {
            if let Some(item) = item.take() {
                items.insert(hand.clone(), item);
            }
        }
    }
    if items.is_empty() && !record_unresolved {
        return;
    }
    facts.push(format!("Stunned held items dropped {items:?} for {target}; unresolved or changed hand profile {unresolved_hands}. Unknown held identities are not invented."));
    state
        .martial_stealth
        .stunned_held_drops
        .push(pcgen_core::class_play::StunnedHeldDrop {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            items,
            unresolved_hands,
            source: source.into(),
        });
}
pub(crate) fn refresh_stunned_held_objects(
    state: &mut pcgen_core::class_play::ClassPlay,
    facts: &mut Vec<String>,
) {
    let targets = state
        .martial_stealth
        .lacerate_hands
        .keys()
        .filter(|target| {
            state
                .scene
                .actors
                .get(*target)
                .is_some_and(|actor| !actor.dead)
                && crate::combat::condition(state, target, "stunned")
        })
        .cloned()
        .collect::<Vec<_>>();
    for target in targets {
        let sources = state
            .scene
            .encounter
            .conditions
            .iter()
            .filter(|condition| {
                condition.target == target
                    && condition.name.eq_ignore_ascii_case("stunned")
                    && condition
                        .remaining_seconds
                        .is_none_or(|remaining| remaining > 0)
            })
            .map(|condition| condition.source.clone())
            .collect::<Vec<_>>();
        let source = if sources.is_empty() {
            "Actual registered native stunned state at operation commit".into()
        } else {
            format!(
                "Actual registered stunned condition sources: {}",
                sources.join("; ")
            )
        };
        drop_stunned_objects(state, &target, &source, false, facts);
    }
}
pub(crate) fn stunning_fist_declaration_active(
    state: &pcgen_core::class_play::ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> bool {
    match (
        ledger.stunning_fist_used_turn(),
        state.combat.tactics.reactive_actions.as_ref(),
    ) {
        (Some(used), Some(turn)) => used == turn.turn,
        (Some(_), None) => false,
        (None, _) => state.combat.tactics.stunning_fist_next_use > state.scene.encounter.seconds,
    }
}

/// The GM supplies the random open destination and confirms that nearer
/// search regions contain no suitable space. Dice are individual d6 results.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StepArrival {
    Clear,
    Shunted100 {
        x: i32,
        y: i32,
        damage: [u32; 1],
    },
    Shunted1000 {
        x: i32,
        y: i32,
        damage: [u32; 3],
        no_space_within_100: bool,
    },
    Failed {
        damage: [u32; 7],
        no_space_within_1000: bool,
    },
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepPassengerSize {
    MediumOrSmaller,
    Large,
    Huge,
    Gargantuan,
    Colossal,
}
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StepPassenger {
    pub size: StepPassengerSize,
    pub within_maximum_load: bool,
    /// A selected creature or self, physically touched at departure.
    pub touching: String,
    pub arrival_x: i32,
    pub arrival_y: i32,
    pub arrival_clear: bool,
}

/// Teleport distance is displacement, not melee reach between occupied edges.
pub(crate) fn step_distance(ax: i32, ay: i32, bx: i32, by: i32) -> u64 {
    let dx = (i64::from(ax) - i64::from(bx)).unsigned_abs();
    let dy = (i64::from(ay) - i64::from(by)).unsigned_abs();
    (dx.max(dy) + dx.min(dy) / 2) * 5
}

pub(crate) fn require_teleport_action_available(
    state: &pcgen_core::class_play::ClassPlay,
    enc_ledger: &pcgen_core::encounter_ledger::EncounterLedger,
) -> EngineResult<()> {
    crate::time_mantle::require_no_due_damage(state)?;
    crate::loyal_death::require_no_due(state)?;
    if crate::spirit_form::materialization_pending(state) {
        return Err(EngineError::rule_failure(
            "Resolve actual Spirit Form materialization from solid terrain before taking another action; no ejection or open-space destination is assumed",
        ));
    }
    let locked = match (
        enc_ledger.dimension_door_action_turn(),
        state.combat.tactics.reactive_actions.as_ref(),
    ) {
        (Some(turn), Some(ledger)) => turn == ledger.turn,
        _ => enc_ledger
            .dimension_door_actions_until()
            .is_some_and(|until| until > state.scene.encounter.seconds),
    };
    if locked {
        Err(EngineError::rule_failure(
            "Dimension Door prevents further actions until the next actual own turn; elapsed seconds do not discharge a tracked lock",
        ))
    } else {
        Ok(())
    }
}
pub(crate) fn require_action_available(d: &CharacterDraft) -> EngineResult<()> {
    if crate::combat::condition(&d.class_play, "self", "unconscious") {
        return Err(EngineError::rule_failure(
            "An unconscious actor cannot take actions; nonlethal damage is compared with current HP",
        ));
    }
    if crate::mantle_confusion::confused(d, "self") {
        if !crate::combat::confusion_behavior_current(d) {
            return Err(EngineError::missing_evidence(
                "Record behavior for the currently active confusion source",
            ));
        }
        let ledger = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Track the confused actor's actual own turn before taking an action",
                )
            })?;
        let (_, behavior) = d
            .class_play
            .combat
            .tactics
            .confusion_turn
            .filter(|(turn, _)| *turn == ledger.turn)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record this own turn's confusion behavior before taking an action",
                )
            })?;
        if behavior == pcgen_core::combat::ConfusionBehavior::Babble {
            return Err(EngineError::rule_failure(
                "Confusion requires doing nothing but babbling this turn",
            ));
        }
    }
    if d.class_play
        .combat
        .tactics
        .ninja_ghost_effect
        .as_ref()
        .is_some_and(|effect| {
            effect.mode != pcgen_core::tactics::NinjaGhostMode::InvisibleStep
                && (effect.expires <= d.class_play.scene.encounter.seconds
                    || d.class_play.combat.tactics.ninja_ki_suppressed)
        })
    {
        return Err(EngineError::rule_failure(
            "Resolve Ninja ethereal materialization before taking another action",
        ));
    }
    if crate::combat::condition(&d.class_play, "self", "dazed") {
        return Err(EngineError::rule_failure(
            "A dazed creature cannot take actions",
        ));
    }
    if crate::combat::condition(&d.class_play, "self", "stunned") {
        return Err(EngineError::rule_failure(
            "A stunned creature cannot take actions",
        ));
    }
    if d.class_play
        .martial_stealth
        .empty_body
        .as_ref()
        .is_some_and(|effect| effect.expires <= d.class_play.scene.encounter.seconds)
    {
        return Err(EngineError::rule_failure(
            "Resolve Empty Body materialization before taking another action",
        ));
    }
    require_teleport_action_available(&d.class_play, &d.encounter_ledger)
}

pub(crate) fn material_space_occupied(
    state: &pcgen_core::class_play::ClassPlay,
    x: i32,
    y: i32,
    space: u32,
) -> bool {
    state.scene.actors.iter().any(|(id, actor)| {
        id != "self"
            && actor_plane(state, id) == pcgen_core::class_play::EncounterPlane::Material
            && i64::from(x) < i64::from(actor.x) + i64::from(actor.space)
            && i64::from(actor.x) < i64::from(x) + i64::from(space)
            && i64::from(y) < i64::from(actor.y) + i64::from(actor.space)
            && i64::from(actor.y) < i64::from(y) + i64::from(space)
    })
}

/// Commit the declared attack's physical result without another revision.
pub(crate) fn resolve_declared_blow(
    state: &mut pcgen_core::class_play::ClassPlay,
    ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
    level: u32,
    target: &str,
    dealt_damage: bool,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    let Some(declared_target) = ledger.take_pending_quivering_palm() else {
        return Ok(false);
    };
    if crate::spellthief::supernatural_use_blocked(state, "self") {
        facts.push("Hamper Magic prevents establishing Quivering Palm vibrations on this attack; its prior weekly expenditure is not refunded. Ordinary weapon damage still resolves.".into());
        return Ok(false);
    }
    if declared_target != target {
        facts.push(format!("Quivering Palm was declared against {declared_target}, but the next attack targeted {target}; the declaration ends and its weekly use remains spent."));
        return Ok(false);
    }
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Unknown Quivering Palm victim"))?;
    let immune = actor.dead
        || actor.body != TargetBody::Living
        || ["ooze", "plant", "construct", "undead"]
            .iter()
            .any(|kind| actor.creature_type.eq_ignore_ascii_case(kind))
        || state.scene.actor_subtypes.get(target).is_some_and(|types| {
            types
                .iter()
                .any(|kind| kind.eq_ignore_ascii_case("incorporeal"))
        })
        || crate::combat::immune(state, target, BodyImmunity::CriticalHits);
    let success = dealt_damage && !immune;
    if success {
        let until = state
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(level) * 86400)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?;
        ledger.set_quivering_palm(target, until);
    }
    facts.push(format!(
        "{target}: declared Quivering Palm established {success}; weekly use spent"
    ));
    Ok(success)
}

fn reject_if_changed<T: PartialEq>(before: &T, after: &T, message: &str) -> EngineResult<()> {
    if before != after {
        Err(EngineError::rule_failure(message))
    } else {
        Ok(())
    }
}

fn resolve_step_arrival_destination<'a>(
    intended: &pcgen_core::class_play::SceneActor,
    arrival: &'a StepArrival,
) -> EngineResult<(pcgen_core::class_play::SceneActor, &'a [u32], bool)> {
    let mut destination = intended.clone();
    let (dice, search_range, arrived): (&[u32], u32, bool) = match arrival {
        StepArrival::Clear => (&[], 0, true),
        StepArrival::Shunted100 { x, y, damage } => {
            destination.x = *x;
            destination.y = *y;
            (damage, 100, true)
        }
        StepArrival::Shunted1000 {
            x,
            y,
            damage,
            no_space_within_100,
        } => {
            if !no_space_within_100 {
                return Err(EngineError::rule_failure(
                    "The 1,000-foot search requires no suitable space within 100 feet",
                ));
            }
            destination.x = *x;
            destination.y = *y;
            (damage, 1000, true)
        }
        StepArrival::Failed {
            damage,
            no_space_within_1000,
        } => {
            if !no_space_within_1000 {
                return Err(EngineError::rule_failure(
                    "Failure requires no suitable space within 1,000 feet",
                ));
            }
            (damage, 0, false)
        }
    };
    if dice.iter().any(|die| !(1..=6).contains(die)) {
        return Err(EngineError::invalid_input(
            "Shunting damage requires valid individual d6 rolls",
        ));
    }
    if arrived
        && search_range > 0
        && step_distance(intended.x, intended.y, destination.x, destination.y)
            > u64::from(search_range)
    {
        return Err(EngineError::invalid_input(
            "Random open destination exceeds the shunting search radius",
        ));
    }
    if destination.x.unsigned_abs() > 10000 || destination.y.unsigned_abs() > 10000 {
        return Err(EngineError::invalid_input(
            "Arrival is outside the scene bounds",
        ));
    }
    Ok((destination, dice, arrived))
}

#[derive(Debug, Clone, Copy)]
pub struct AbundantStepGroupRequest<'a> {
    pub x: i32,
    pub y: i32,
    pub within_maximum_load: bool,
    pub passengers: &'a std::collections::BTreeMap<String, StepPassenger>,
    pub arrival: &'a StepArrival,
    pub passenger_damage: &'a std::collections::BTreeMap<String, Vec<u32>>,
}

impl Engine {
    /// SRD Combat Reflexes: one normal opportunity plus positive Dexterity
    /// bonus, and permission to react while flat-footed. The caller supplies
    /// an actual provoking event; this function does not infer threatened squares.
    pub(crate) fn spend_opportunity(
        &self,
        d: &CharacterDraft,
        event: &pcgen_core::tactics::OpportunityEvent,
    ) -> EngineResult<pcgen_core::class_play::ClassPlay> {
        require_teleport_action_available(&d.class_play, &d.encounter_ledger)?;
        if crate::combat::condition(&d.class_play, "self", "unconscious")
            || crate::combat::condition(&d.class_play, "self", "helpless")
        {
            return Err(EngineError::rule_failure(
                "An unconscious or helpless actor cannot make an opportunity attack",
            ));
        }
        crate::combat::require_confused_opportunity(d, &event.opponent)?;
        if event.cover || event.total_concealment {
            return Err(EngineError::rule_failure(
                "Cover or total concealment prevents this opportunity attack",
            ));
        }
        if d.level_in_class("Knight") >= 5 {
            if self.knight_tumble_protects(d, event)? {
                return Err(EngineError::rule_failure(
                    "This actual movement successfully Tumbled against Vigilant Defender; omitting the movement-protection marker cannot create an opportunity attack",
                ));
            }
            if event.movement_protection
                == pcgen_core::tactics::MovementProtection::SuccessfulTumble
            {
                return Err(EngineError::missing_evidence(
                    "Resolve the actual trained Tumble event against this knight's modified DC with this exact movement opportunity identity first",
                ));
            }
        }
        if event.movement_protection != pcgen_core::tactics::MovementProtection::None {
            return Err(if event.movement {
                EngineError::rule_failure(
                    "This movement is protected by a five-foot step, withdrawal starting square or successful Tumble",
                )
            } else {
                EngineError::invalid_input(
                    "Movement protection cannot describe a nonmovement provocation",
                )
            });
        }
        if event.id.trim().is_empty()
            || event.id.len() > 200
            || event.opponent == "self"
            || !d.class_play.scene.actors.contains_key(&event.opponent)
        {
            return Err(EngineError::invalid_input(
                "Supply a provoking event ID and a registered opponent",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let reflexes = snapshot
            .active_abilities
            .iter()
            .any(|key| key.eq_ignore_ascii_case("combat_reflexes"));
        if crate::combat::condition(&d.class_play, "self", "total defense")
            || crate::combat::condition(&d.class_play, "self", "total-defense")
        {
            return Err(EngineError::rule_failure(
                "Total defense prevents opportunity attacks",
            ));
        }
        let setup = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or_else(|| {
                EngineError::missing_evidence("Save the threatening melee weapon first")
            })?;
        let weapon = self
            .pack()
            .equipment
            .get(&setup.equipment)
            .ok_or_else(|| EngineError::invalid_input("Unknown threatening weapon"))?;
        let unarmed = weapon.name.eq_ignore_ascii_case("Unarmed Strike")
            || weapon
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Unarmed"));
        if unarmed
            && d.level_in_class("Monk") == 0
            && !snapshot
                .active_abilities
                .iter()
                .any(|key| key.eq_ignore_ascii_case("improved_unarmed_strike"))
        {
            return Err(EngineError::rule_failure(
                "An ordinary unarmed attacker does not threaten squares; Improved Unarmed Strike is required",
            ));
        }
        if !reflexes && crate::combat::condition(&d.class_play, "self", "flat-footed") {
            return Err(EngineError::rule_failure(
                "Opportunity attacks while flat-footed require Combat Reflexes",
            ));
        }
        let dex = (*snapshot
            .stats
            .get("DEX")
            .ok_or_else(|| EngineError::missing_evidence("Dexterity unavailable"))?
            - 10)
            .div_euclid(2)
            .max(0) as u32;
        let limit = 1 + if reflexes { dex } else { 0 };
        let mut state = d.class_play.clone();
        let round = state.scene.encounter.seconds / 6;
        let tracked_turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|ledger| ledger.turn);
        let refresh = match (tracked_turn, state.combat.tactics.opportunity_turn) {
            (Some(current), Some(previous)) => current != previous,
            _ => state.combat.tactics.opportunity_round != round,
        };
        state.combat.tactics.opportunity_turn = tracked_turn;
        if refresh {
            state.combat.tactics.opportunity_round = round;
            state.combat.tactics.opportunities_used = 0;
            state.combat.tactics.opportunity_events.clear();
            state.combat.tactics.opportunity_movers.clear();
        }
        if state.combat.tactics.opportunity_events.contains(&event.id)
            || event.movement
                && state
                    .combat
                    .tactics
                    .opportunity_movers
                    .contains(&event.opponent)
        {
            return Err(EngineError::rule_failure(
                "This provocation or this opponent's movement opportunity was already used this round",
            ));
        }
        if state.combat.tactics.opportunities_used >= limit {
            return Err(EngineError::rule_failure(
                "Opportunity attack budget exhausted for this round",
            ));
        }
        if crate::mantle_confusion::confused(d, "self") {
            state.combat.tactics.confusion_opportunity_target = Some(event.opponent.clone());
        }
        state.combat.tactics.opportunities_used += 1;
        state
            .combat
            .tactics
            .opportunity_events
            .insert(event.id.clone());
        if event.movement {
            state
                .combat
                .tactics
                .opportunity_movers
                .insert(event.opponent.clone());
        }
        Ok(state)
    }

    pub fn melee_opportunity_attack(
        &self,
        d: &CharacterDraft,
        strike: &pcgen_core::tactics::MeleeStrike,
        event: &pcgen_core::tactics::OpportunityEvent,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut working = d.clone();
        if strike.target != event.opponent {
            return Err(EngineError::invalid_input(
                "Opportunity attack must target the provoking opponent",
            ));
        }
        working.class_play = self.spend_opportunity(d, event)?;
        let mut result = self.resolve_melee_attack_without_action(&working, strike)?;
        result
            .facts
            .push("One provoked opportunity attack spent; full attack bonus used.".into());
        Ok(result)
    }

    /// Source: https://www.d20srd.org/srd/feats.htm#deflectArrows
    /// Non-action reaction against a registered, unresolved ranged weapon hit.
    /// Cancellation is enforced by the shared incoming damage resolver.
    pub fn deflect_arrows(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::tactics::DeflectArrowsRequest,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::painful_strike::require_lacerate_free_hand(&d.class_play)?;
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(&r.attack_id)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record the confirmed incoming weapon hit before attempting Deflect Arrows",
                )
            })?;
        if hit.target != "self"
            || hit.attacker != r.attacker
            || hit.source != pcgen_core::tactics::PhysicalWeaponSource::Ranged
            || hit.cancelled
            || hit.resolved_damage.is_some()
        {
            return Err(EngineError::rule_failure(
                "Deflect Arrows requires an uncancelled, unresolved ranged weapon hit against self from the recorded attacker",
            ));
        }
        crate::mounted_combat::require_resolved_weapon_miss_chance(hit)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if !snapshot
            .active_abilities
            .iter()
            .any(|id| id.eq_ignore_ascii_case("deflect_arrows"))
        {
            return Err(EngineError::rule_failure("Deflect Arrows is not active"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead
            || actor.unconscious
            || ["stunned", "paralyzed", "helpless", "flat-footed"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
        {
            return Err(EngineError::rule_failure(
                "The defender cannot deflect this attack in the current condition",
            ));
        }
        if r.attack_id.trim().is_empty()
            || r.attack_id.len() > 200
            || r.attacker == "self"
            || !d.class_play.scene.actors.contains_key(&r.attacker)
        {
            return Err(EngineError::invalid_input(
                "Supply a unique ranged attack ID and a registered attacker",
            ));
        }
        require_same_plane(&d.class_play, &r.attacker, "self")?;
        if !r.would_hit
            || !r.free_hand
            || !r.aware
            || r.flat_footed
            || r.unusually_massive
            || r.spell_generated
        {
            return Err(EngineError::rule_failure(
                "Deflection requires a normal ranged weapon hit, awareness, an empty hand and a defender who is not flat-footed; massive or spell-generated attacks are excluded",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .deflected_attacks
            .contains(&r.attack_id)
        {
            return Err(EngineError::rule_failure(
                "This ranged attack has already been deflected",
            ));
        }
        let tracked_turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .map(|ledger| ledger.turn);
        let already_used = match (
            tracked_turn,
            d.class_play.combat.tactics.deflect_arrows_used_turn,
        ) {
            (Some(current), Some(used)) => current == used,
            _ => {
                d.class_play.combat.tactics.deflect_arrows_next_use
                    > d.class_play.scene.encounter.seconds
            }
        };
        if already_used {
            return Err(EngineError::rule_failure(
                "Deflect Arrows has already been used this round; advancing seconds does not refresh a tracked use",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.deflect_arrows_used_turn = tracked_turn;
        state.combat.tactics.deflect_arrows_next_use = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?;
        state
            .combat
            .tactics
            .deflected_attacks
            .insert(r.attack_id.clone());
        state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(&r.attack_id)
            .ok_or_else(|| EngineError::missing_evidence("Hit unavailable"))?
            .cancelled = true;
        crate::feature_resolution::finish(
            state,
            true,
            vec![
                format!(
                    "Ranged attack {} from {} deflected: no damage; no action spent.",
                    r.attack_id, r.attacker
                ),
                "The incoming weapon hit is cancelled. Its damage resolver can only close it without applying damage."
                    .into(),
            ],
        )
    }

    /// Source: https://www.d20srd.org/srd/feats.htm#stunningFist
    /// The target's die is recorded in advance but consumed only on a damaging hit.
    /// Unverified boundary: dropped equipment and all actor-specific action
    /// paths still require integration. AC consumers require recorded Dexterity.
    pub fn declare_stunning_fist(
        &self,
        d: &CharacterDraft,
        target: &str,
        fortitude_roll: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut synced = ledger::prepare_martial_ledger(d)?;
        let mut working = d.clone();
        ledger::hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            ledger::STUNNING_FIST_POOL_ID,
            ledger::STUNNING_FIST_MIRROR_KEY,
            1,
            "No Stunning Fist uses remain today",
        )?;
        let d = &working;
        require_action_available(d)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if !snapshot
            .active_abilities
            .iter()
            .any(|id| id.eq_ignore_ascii_case("stunning_fist"))
        {
            return Err(EngineError::rule_failure("Stunning Fist is not active"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure(
                "A conscious attacker is required",
            ));
        }
        if target == "self"
            || !d.class_play.scene.actors.contains_key(target)
            || !(1..=20).contains(&fortitude_roll)
        {
            return Err(EngineError::invalid_input(
                "Choose another registered target and a Fortitude d20 from 1 to 20",
            ));
        }
        if synced.stunning_fist_used_turn().is_some()
            && d.class_play.combat.tactics.reactive_actions.is_none()
        {
            return Err(EngineError::missing_evidence(
                "Restore actual turn tracking before declaring another turn-bound Stunning Fist attempt",
            ));
        }
        let used_this_round =
            if let Some(turn) = d.class_play.combat.tactics.reactive_actions.as_ref() {
                synced.stunning_fist_used_turn() == Some(turn.turn)
                    || synced.stunning_fist_used_turn().is_none()
                        && d.class_play.combat.tactics.stunning_fist_next_use
                            > d.class_play.scene.encounter.seconds
            } else {
                d.class_play.combat.tactics.stunning_fist_next_use
                    > d.class_play.scene.encounter.seconds
            };
        if used_this_round {
            return Err(EngineError::rule_failure(
                "Stunning Fist can be attempted only once per round",
            ));
        }
        let monk = d.level_in_class("Monk");
        let limit = monk + d.total_level().saturating_sub(monk) / 4;
        let mut state = d.class_play.clone();
        let spent = state
            .scene
            .resources
            .daily
            .entry("stunning_fist".into())
            .or_default();
        if *spent >= limit {
            return Err(EngineError::rule_failure(
                "No Stunning Fist uses remain today",
            ));
        }
        *spent += 1;
        state.combat.tactics.stunning_fist = Some(pcgen_core::tactics::StunningFistDeclaration {
            target: target.into(),
            fortitude_roll,
        });
        synced.set_stunning_fist_used_turn(
            state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .map(|turn| turn.turn),
        );
        state.combat.tactics.stunning_fist_next_use = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?;
        let play = crate::feature_resolution::finish(
            state,
            true,
            vec!["Stunning Fist declared; one daily use spent even if the attack misses.".into()],
        )?;
        ledger::finalize_martial_play(self, d, synced, play)
    }

    pub(crate) fn resolve_stunning_fist(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &pcgen_core::encounter_ledger::EncounterLedger,
        hit: StunningFistHit<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let StunningFistHit {
            target,
            damaging_hit,
            unarmed,
            qualifying_sneak,
        } = hit;
        if !stunning_fist_declaration_active(state, ledger) {
            state.combat.tactics.stunning_fist = None;
            return Ok(());
        }
        let Some(pending) = state.combat.tactics.stunning_fist.take() else {
            return Ok(());
        };
        if pending.target != target {
            facts.push(format!("Stunning Fist was declared against {}, but the next attack targeted {target}; the declaration ends and its daily use remains spent.",pending.target));
            return Ok(());
        }
        if !damaging_hit {
            facts.push("Stunning Fist failed to deliver damage; use remains spent.".into());
            return Ok(());
        }
        let actor = state
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown victim"))?;
        if actor.dead {
            facts.push("Stunning Fist target died from the attack; no additional stun save or live-hand drop event is created. The attempt remains spent.".into());
            return Ok(());
        }
        if ["construct", "ooze", "plant", "undead"]
            .iter()
            .any(|kind| actor.creature_type.eq_ignore_ascii_case(kind))
            || crate::combat::immune(state, target, BodyImmunity::Stunning)
            || crate::combat::immune(state, target, BodyImmunity::CriticalHits)
        {
            facts.push(format!("{target}: immune to Stunning Fist"));
            return Ok(());
        }
        let snapshot = self.evaluate(d);
        let wisdom = (*snapshot
            .stats
            .get("WIS")
            .ok_or_else(|| EngineError::missing_evidence("Wisdom unavailable"))?
            - 10)
            .div_euclid(2);
        let hunter = if unarmed && self.selected_class_pair_feat(d, "Ascetic Hunter") {
            let enemy = pcgen_core::favored_enemy::EnemyIdentity {
                creature_type: actor.creature_type.clone(),
                subtypes: state
                    .scene
                    .actor_subtypes
                    .get(target)
                    .cloned()
                    .unwrap_or_default(),
            };
            self.favored_enemy_weapon_damage_bonus(d, &enemy)?.max(0) / 2
        } else {
            0
        };
        let rogue =
            if unarmed && qualifying_sneak && self.selected_class_pair_feat(d, "Ascetic Rogue") {
                2
            } else {
                0
            };
        let dc = 10 + (d.total_level() / 2) as i32 + wisdom + hunter + rogue;
        let bonus = self.effective_save_bonus(d, target, SaveKind::Fortitude)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            target,
            pending.fortitude_roll,
            bonus,
            i64::from(dc),
        );
        facts.push(format!("{target}: Stunning Fist Fortitude {} + {bonus} vs DC {dc}; Ascetic Hunter +{hunter}, Ascetic Rogue +{rogue}; saved {saved}",pending.fortitude_roll));
        if !saved {
            if let Some(turn) = state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .filter(|turn| turn.own_turn_open)
                .map(|turn| turn.turn)
            {
                state.martial_stealth.stunning_fist_stuns.push(
                    pcgen_core::class_play::StunningFistStun {
                        target: target.into(),
                        applied_turn: turn,
                        ends_on_turn: turn
                            .checked_add(1)
                            .ok_or_else(|| EngineError::overflow("Stun turn overflow"))?,
                        started: state.scene.encounter.seconds,
                        ended: None,
                        source: format!(
                            "Native Stunning Fist failed Fortitude save against DC {dc}"
                        ),
                    },
                );
            } else {
                let until = state
                    .scene
                    .encounter
                    .seconds
                    .checked_add(6)
                    .ok_or_else(|| EngineError::overflow("Time overflow"))?;
                state
                    .combat
                    .tactics
                    .stunned_until
                    .entry(target.into())
                    .and_modify(|old| *old = (*old).max(until))
                    .or_insert(until);
            }
            drop_stunned_objects(
                state,
                target,
                &format!("Native Stunning Fist failed Fortitude save against DC {dc}"),
                true,
                facts,
            );
        }
        Ok(())
    }

    /// SRD Monk, Bonus Feat: these selections waive ordinary prerequisites
    /// and do not consume general feat slots.
    pub fn select_monk_bonus_feat(
        &self,
        d: &CharacterDraft,
        feat: pcgen_core::character::MonkBonusFeat,
    ) -> EngineResult<CharacterDraft> {
        let Some(level) = crate::bonus_feats::monk_bonus_feat_level_for(self.pack(), feat) else {
            return Err(EngineError::rule_data(format!(
                "{} is not configured in any Monk bonus feat slot in the active rules",
                feat.name()
            )));
        };
        if d.level_in_class("Monk") < level {
            return Err(EngineError::rule_failure(format!(
                "This selection requires Monk level {level}"
            )));
        }
        if !self.pack().entities.iter().any(|entity| {
            entity.category.is_ability_like() && entity.name.eq_ignore_ascii_case(feat.name())
        }) {
            return Err(EngineError::rule_data(format!(
                "{} is absent from the active rules",
                feat.name()
            )));
        }
        if d.abilities.iter().any(|(_, name)| {
            name.eq_ignore_ascii_case(feat.name())
                || name.eq_ignore_ascii_case(&feat.name().to_ascii_lowercase().replace(' ', "_"))
        }) {
            return Err(EngineError::rule_failure(
                "This feat is already selected outside the Monk bonus slot",
            ));
        }
        let mut result = d.clone();
        result.monk_bonus_feats.insert(level, feat);
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }

    /// Full attack using the saved melee weapon. External extra attacks are not
    /// inferred. A six-second interval carries the penalty to subsequent attacks.
    /// Source: SRD Monk, Flurry of Blows and Greater Flurry.
    pub fn monk_flurry(
        &self,
        d: &CharacterDraft,
        light_load_confirmed: bool,
        strikes: &[pcgen_core::tactics::MeleeStrike],
    ) -> EngineResult<crate::class_play::PlayResult> {
        let weapon = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or_else(|| EngineError::missing_evidence("Save a weapon setup first"))?;
        let attacks = strikes
            .iter()
            .map(|attack| pcgen_core::tactics::FlurryStrike {
                weapon: weapon.clone(),
                attack: attack.clone(),
                stunning_fist_save: None,
            })
            .collect::<Vec<_>>();
        self.monk_mixed_flurry(d, light_load_confirmed, &attacks)
    }

    /// Weapon changes here describe attacks with weapons already available;
    /// they do not grant free draws, equipment swaps or extra hands.
    pub fn monk_mixed_flurry(
        &self,
        d: &CharacterDraft,
        light_load_confirmed: bool,
        strikes: &[pcgen_core::tactics::FlurryStrike],
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::native_charge::require_attack_action(d)?;
        require_action_available(d)?;
        let level = d.level_in_class("Monk");
        if level == 0 {
            return Err(EngineError::rule_failure(
                "Flurry of Blows requires Monk levels",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if !light_load_confirmed
            || d.class_play
                .combat
                .land_movement
                .as_ref()
                .is_some_and(|context| context.load != pcgen_core::movement::LoadCategory::Light)
            || snapshot.equipment.iter().any(|item| {
                item.type_tags.iter().any(|tag| {
                    tag.eq_ignore_ascii_case("Armor") || tag.eq_ignore_ascii_case("Shield")
                })
            })
        {
            return Err(EngineError::rule_failure(
                "Flurry requires no armor, no shield and no more than a light load",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure(
                "A conscious attacker is required",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .flurry
            .as_ref()
            .is_some_and(|round| round.expires > d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "A flurry has already been used during this turn interval",
            ));
        }
        let mut weapons = Vec::with_capacity(strikes.len());
        for strike in strikes {
            let weapon = self
                .pack()
                .equipment
                .get(&strike.weapon.equipment)
                .ok_or_else(|| EngineError::invalid_input("Unknown flurry weapon"))?;
            let unarmed = weapon.name.eq_ignore_ascii_case("Unarmed Strike")
                || weapon
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Unarmed"));
            if !unarmed
                && !["kama", "nunchaku", "quarterstaff", "sai", "siangham"]
                    .iter()
                    .any(|name| weapon.name.eq_ignore_ascii_case(name))
            {
                return Err(EngineError::rule_failure(
                    "This melee flurry requires unarmed strikes or a supported special monk melee weapon",
                ));
            }
            weapons.push(self.validated_melee_weapon_setup(d, strike.weapon.clone())?);
        }
        let base_attacks = 1 + (snapshot.base_attack_bonus.max(1) - 1) / 5;
        let extras = if level >= 11 { 2 } else { 1 };
        let mut penalties = vec![0; extras];
        penalties.extend((0..base_attacks).map(|index| index * 5));
        if strikes.is_empty() || strikes.len() > penalties.len() {
            return Err(EngineError::invalid_input(format!(
                "Supply between 1 and {} attacks; omitted attacks are forfeited",
                penalties.len()
            )));
        }
        let mut working = d.clone();
        working.class_play.combat.tactics.flurry = Some(pcgen_core::tactics::FlurryRound {
            penalty: if level >= 9 {
                0
            } else if level >= 5 {
                1
            } else {
                2
            },
            expires: d
                .class_play
                .scene
                .encounter
                .seconds
                .checked_add(6)
                .ok_or_else(|| EngineError::overflow("Time overflow"))?,
        });
        crate::reactive_actions::spend_full_round_action(
            &mut working.class_play,
            &working.encounter_ledger,
        )?;
        let mut facts = vec![
            "Flurry consumes a full attack; remaining attacks omitted from this action are forfeited."
                .into(),
        ];
        let mut any_hit = false;
        let mut ledger_changed = false;
        for ((strike, weapon), penalty) in strikes.iter().zip(weapons).zip(penalties) {
            working.class_play.combat.combat_state.weapon = Some(weapon);
            if let Some(save) = strike.stunning_fist_save {
                let declaration =
                    self.declare_stunning_fist(&working, &strike.attack.target, save)?;
                if declaration.ledger.is_some() {
                    ledger_changed = true;
                }
                facts.extend(declaration.apply_to(&mut working));
            }
            let outcome = self.weapon_hit_in_routine(&working, &strike.attack, penalty, true)?;
            working.class_play = outcome.state;
            if let Some(ledger) = outcome.ledger {
                working.encounter_ledger = ledger;
                ledger_changed = true;
            }
            any_hit |= outcome.hit;
            facts.extend(outcome.facts);
        }
        for strike in strikes {
            crate::weapon_finesse::close_sequence(
                &mut working.class_play,
                &strike.weapon.equipment,
                &mut facts,
            );
        }
        working.class_play.combat.combat_state.weapon =
            d.class_play.combat.combat_state.weapon.clone();
        let mut res = crate::feature_resolution::finish(working.class_play, any_hit, facts)?;
        if ledger_changed {
            res.ledger = Some(working.encounter_ledger);
        }
        Ok(res)
    }

    /// SRD Monk tables: intrinsic dice, before effects that improve damage.
    /// Only the explicitly published Small/Medium/Large tables are resolved.
    pub fn monk_unarmed_damage_dice(
        &self,
        d: &CharacterDraft,
        size_rank: usize,
    ) -> EngineResult<Option<(i64, i64)>> {
        let level = self.ascetic_unarmed_level(d);
        if level == 0 {
            return Ok(None);
        }
        let tier = match level {
            1..=3 => 0,
            4..=7 => 1,
            8..=11 => 2,
            12..=15 => 3,
            16..=19 => 4,
            _ => 5,
        };
        let table = match size_rank {
            0 => [(1, 1), (1, 2), (1, 3), (1, 4), (1, 6), (1, 8)],
            1 => [(1, 2), (1, 3), (1, 4), (1, 6), (1, 8), (1, 10)],
            2 => [(1, 3), (1, 4), (1, 6), (1, 8), (1, 10), (2, 6)],
            3 => [(1, 4), (1, 6), (1, 8), (1, 10), (2, 6), (2, 8)],
            4 => [(1, 6), (1, 8), (1, 10), (2, 6), (2, 8), (2, 10)],
            5 => [(1, 8), (2, 6), (2, 8), (3, 6), (3, 8), (4, 8)],
            6 => [(2, 6), (3, 6), (3, 8), (4, 6), (4, 8), (6, 8)],
            7 => [(3, 6), (4, 6), (4, 8), (6, 6), (6, 8), (8, 8)],
            8 => [(4, 6), (6, 6), (6, 8), (8, 6), (8, 8), (12, 8)],
            _ => {
                return Err(EngineError::invalid_input(format!(
                    "Invalid creature size rank {size_rank}; expected Fine (0) through Colossal (8)"
                )))
            }
        };
        Ok(Some(table[tier]))
    }

    /// Ki Strike changes DR bypass without granting enhancement attack/damage
    /// bonuses or changing weapon material for unrelated purposes.
    pub fn monk_ki_strike_traits(
        &self,
        d: &CharacterDraft,
    ) -> std::collections::BTreeSet<pcgen_core::combat::WeaponTrait> {
        use pcgen_core::combat::WeaponTrait;
        let level = d.level_in_class("Monk");
        let mut traits = std::collections::BTreeSet::new();
        if !d.encounter_ledger.monk_ki_strike_suppressions().is_empty()
            || crate::spellthief::supernatural_use_blocked(&d.class_play, "self")
        {
            return traits;
        }
        if level >= 4 {
            traits.insert(WeaponTrait::Magic);
        }
        if level >= 10 {
            traits.insert(WeaponTrait::Lawful);
        }
        if level >= 16 {
            traits.insert(WeaponTrait::Adamantine);
        }
        traits
    }

    pub fn require_magical_type_precedence_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        let (b, a) = (&before.class_play, &after.class_play);
        reject_if_changed(
            &b.combat.external_attack_wards,
            &a.combat.external_attack_wards,
            "Use source-bound external attack ward operations instead of ordinary editing",
        )?;
        reject_if_changed(
            &before.encounter_ledger.samurai_kiai_turn(),
            &after.encounter_ledger.samurai_kiai_turn(),
            "Use native Kiai Smite activation and actual turns instead of rewriting its per-round limit",
        )?;
        reject_if_changed(
            &before.encounter_ledger.hexblade_curse_turn(),
            &after.encounter_ledger.hexblade_curse_turn(),
            "Use native Hexblade's Curse and actual turns instead of rewriting its per-round limit",
        )?;
        reject_if_changed(
            &b.arcane.hexblade_curse_endings,
            &a.arcane.hexblade_curse_endings,
            "Use source-bound curse removal instead of rewriting Hexblade curse termination history",
        )?;
        reject_if_changed(
            &before.encounter_ledger.stunning_fist_used_turn(),
            &after.encounter_ledger.stunning_fist_used_turn(),
            "Use native Stunning Fist declarations and actual turn boundaries instead of rewriting its round allowance",
        )?;
        reject_if_changed(
            &b.martial_stealth.stunned_held_drops,
            &a.martial_stealth.stunned_held_drops,
            "Use native stunned-object drop and pickup transitions instead of rewriting held-drop history",
        )?;
        reject_if_changed(
            &b.martial_stealth.stunning_fist_stuns,
            &a.martial_stealth.stunning_fist_stuns,
            "Use native Stunning Fist duration, cure and actual turn boundaries instead of editing stun history",
        )?;
        reject_if_changed(
            &b.martial_stealth.devoted_inquisitor_dazes,
            &a.martial_stealth.devoted_inquisitor_dazes,
            "Use native Devoted Inquisitor delivery, cures and actual turns instead of editing daze history",
        )?;
        reject_if_changed(
            &before.encounter_ledger.mounted_combat_used_turn(),
            &after.encounter_ledger.mounted_combat_used_turn(),
            "Use actual Mounted Combat reactions and turn boundaries instead of rewriting their round allowance",
        )?;
        reject_if_changed(
            &b.combat.loyal_death_closed_declarations,
            &a.combat.loyal_death_closed_declarations,
            "Use actual injury resolution instead of editing untriggered Loyal Beyond Death declaration history",
        )?;
        reject_if_changed(
            &(
                &b.combat.tactics.shield_ally_full_turn,
                b.combat.tactics.shield_ally_next_full,
                &b.combat.tactics.shield_ally,
            ),
            &(
                &a.combat.tactics.shield_ally_full_turn,
                a.combat.tactics.shield_ally_next_full,
                &a.combat.tactics.shield_ally,
            ),
            "Use native Shield Ally activation, absorption and actual turn boundaries instead of editing protection or its full-absorption allowance",
        )?;
        reject_if_changed(
            &(
                &b.combat.five_foot_steps,
                before.encounter_ledger.ordinary_movement_turn(),
            ),
            &(
                &a.combat.five_foot_steps,
                after.encounter_ledger.ordinary_movement_turn(),
            ),
            "Use actual five-foot-step movement instead of ordinary editing",
        )?;
        reject_if_changed(
            &(&b.martial_stealth.shuriken_stocks, &b.martial_stealth.throws_rounds),
            &(&a.martial_stealth.shuriken_stocks, &a.martial_stealth.throws_rounds),
            "Use sourced shuriken stock, Flurry of Throws, actual throw and recovery operations instead of ordinary editing",
        )?;
        reject_if_changed(
            &b.martial_stealth.burning_link_connections,
            &a.martial_stealth.burning_link_connections,
            "Use sourced Burning Link connection operations instead of ordinary editing",
        )?;
        reject_if_changed(
            &(
                &b.martial_stealth.burning_link_attack,
                &b.martial_stealth.burning_link_outcomes,
            ),
            &(
                &a.martial_stealth.burning_link_attack,
                &a.martial_stealth.burning_link_outcomes,
            ),
            "Use actual native Burning Link attack operations instead of ordinary editing",
        )?;
        reject_if_changed(
            &(
                &b.martial_stealth.lacerate_hands,
                &b.martial_stealth.lacerate_attack,
                &b.martial_stealth.lacerate_outcomes,
            ),
            &(
                &a.martial_stealth.lacerate_hands,
                &a.martial_stealth.lacerate_attack,
                &a.martial_stealth.lacerate_outcomes,
            ),
            "Use native Lacerate anatomy, declaration and effect operations instead of ordinary editing",
        )?;
        reject_if_changed(
            &before.encounter_ledger.power_attack_round(),
            &after.encounter_ledger.power_attack_round(),
            "Record Power Attack through its actual own-turn operation instead of ordinary editing",
        )?;
        reject_if_changed(
            &before.encounter_ledger.native_attack_roll_turn(),
            &after.encounter_ledger.native_attack_roll_turn(),
            "Native attack timing cannot be rewritten through ordinary editing",
        )?;
        reject_if_changed(
            &b.combat.power_attack_history,
            &a.combat.power_attack_history,
            "Retain completed Power Attack round history through ordinary editing",
        )?;
        reject_if_changed(
            &before.encounter_ledger.monk_diamond_body_suppressions(),
            &after.encounter_ledger.monk_diamond_body_suppressions(),
            "Use source-specific Diamond Body suppression operations instead of rewriting poison-immunity availability",
        )?;
        reject_if_changed(
            &before.encounter_ledger.monk_ki_strike_suppressions(),
            &after.encounter_ledger.monk_ki_strike_suppressions(),
            "Use actual source-specific Ki Strike suppression operations instead of rewriting current suppression facts",
        )?;
        reject_if_changed(
            &b.scene.magical_type_precedence,
            &a.scene.magical_type_precedence,
            "Use the sourced magical-type precedence operation instead of rewriting capstone ruling history",
        )
    }
    pub fn record_monk_ki_strike_suppression(
        &self,
        d: &CharacterDraft,
        source: &str,
        present: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let source = source.trim();
        if source.is_empty() || source.len() > 1000 || present && d.level_in_class("Monk") < 4 {
            return Err(EngineError::invalid_input(
                "Identify the actual suppression source affecting acquired Ki Strike",
            ));
        }
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        if present {
            ledger.add_monk_ki_strike_suppression(source);
        } else if !ledger.remove_monk_ki_strike_suppression(source) {
            return Err(EngineError::rule_failure(
                "No matching Ki Strike suppression source is recorded",
            ));
        }
        let remaining = ledger.monk_ki_strike_suppressions().len();
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Ki Strike suppression source {source}: present {present}, {remaining} independent sources remain. Future unarmed DR-bypass traits follow current supernatural availability; ordinary unarmed damage and other independent weapon enhancements remain separate. Actual area geometry is externally adjudicated."
            )],
        )
    }
    pub fn record_monk_diamond_body_suppression(
        &self,
        d: &CharacterDraft,
        source: &str,
        present: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let source = source.trim();
        if source.is_empty() || source.len() > 1000 || present && d.level_in_class("Monk") < 11 {
            return Err(EngineError::invalid_input(
                "Identify the actual suppression source affecting acquired Diamond Body",
            ));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        if present {
            ledger.add_monk_diamond_body_suppression(source);
        } else if !ledger.remove_monk_diamond_body_suppression(source) {
            return Err(EngineError::rule_failure(
                "No matching Diamond Body suppression source is recorded",
            ));
        }
        let remaining = ledger.monk_diamond_body_suppressions().len();
        let mut probe = d.clone();
        probe.encounter_ledger = ledger.clone();
        self.reopen_class_immune_stench(&probe, &mut state)?;
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Diamond Body suppression source {source}: present {present}; {remaining} independent sources remain. Current class poison-immunity checks follow this source set and supernatural availability. Immunity-only Ghoul Touch stench closures reopen while actually exposed if no class poison immunity remains; independent immunities and rolled saves remain separate. Other area effects remain outside this operation."
            )],
        )
    }
    pub fn record_magical_type_precedence(
        &self,
        d: &CharacterDraft,
        priority: pcgen_core::class_play::MagicalTypePriority,
        source: &str,
        confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let actor = d.class_play.scene.actors.get("self").ok_or_else(|| {
            EngineError::missing_evidence("Register self's actual original creature type")
        })?;
        if !confirmed
            || source.trim().is_empty()
            || source.len() > 4000
            || d.level_in_class("Monk") < 20
            || d.level_in_class("Spirit Shaman") < 20
            || !actor.creature_type.eq_ignore_ascii_case("humanoid")
        {
            return Err(EngineError::rule_failure(
                "Record the actual sourced table precedence only for the current humanoid Perfect Self/Spirit Who Walks conflict",
            ));
        }
        let mut state = d.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state
            .scene
            .magical_type_precedence
            .push(pcgen_core::class_play::MagicalTypePrecedence {
                priority,
                original_type: actor.creature_type.clone(),
                monk_level: d.level_in_class("Monk"),
                spirit_shaman_level: d.level_in_class("Spirit Shaman"),
                seconds,
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Actual magical-type precedence recorded: {priority:?}, original type {}, source {source}. This is an explicit table ruling, not inferred official errata or a new class acquisition. Original body, physical type and prior effect parameters are retained.",
                actor.creature_type
            )],
        )
    }
    /// Perfect Self changes magical targeting, not the stored original type.
    /// Resurrection may therefore continue using the creature's original type.
    pub fn magical_creature_type(&self, d: &CharacterDraft, target: &str) -> EngineResult<String> {
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown scene actor"))?;
        if target == "self"
            && d.level_in_class("Spirit Shaman") >= 20
            && actor.creature_type.eq_ignore_ascii_case("humanoid")
        {
            if d.level_in_class("Monk") >= 20 {
                let ruling = d
                    .class_play
                    .scene
                    .magical_type_precedence
                    .iter()
                    .rev()
                    .find(|ruling| ruling.original_type.eq_ignore_ascii_case(&actor.creature_type))
                    .ok_or_else(|| {
                        EngineError::needs_ruling(
                            "Spirit Who Walks and Perfect Self conflict; record their actual sourced table precedence before resolving a type-restricted effect",
                        )
                    })?;
                return Ok(match ruling.priority {
                    pcgen_core::class_play::MagicalTypePriority::PerfectSelf => "outsider",
                    pcgen_core::class_play::MagicalTypePriority::SpiritWhoWalks => "fey",
                }
                .into());
            }
            return Ok("fey".into());
        }
        if target == "self" && d.level_in_class("Monk") >= 20 {
            Ok("outsider".into())
        } else {
            Ok(actor.creature_type.clone())
        }
    }

    /// Force and abjuration extend Material -> Ethereal, never in reverse.
    /// Source: SRD Ethereal Jaunt, inherited by Etherealness and Empty Body.
    pub fn spell_reaches_plane(
        &self,
        d: &CharacterDraft,
        source: &str,
        target: &str,
        spell: &str,
    ) -> EngineResult<bool> {
        let from = actor_plane(&d.class_play, source);
        let to = actor_plane(&d.class_play, target);
        self.spell_reaches_between_planes(from, to, spell)
    }

    pub(crate) fn spell_reaches_between_planes(
        &self,
        from: pcgen_core::class_play::EncounterPlane,
        to: pcgen_core::class_play::EncounterPlane,
        spell: &str,
    ) -> EngineResult<bool> {
        use pcgen_core::class_play::EncounterPlane;
        if from == to {
            return Ok(true);
        }
        if from != EncounterPlane::Material || to != EncounterPlane::Ethereal {
            return Ok(false);
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
            .ok_or_else(|| EngineError::invalid_input("Unknown spell for planar interaction"))?;
        Ok(definition.school.eq_ignore_ascii_case("Abjuration")
            || definition
                .descriptors
                .iter()
                .any(|descriptor| descriptor.eq_ignore_ascii_case("Force")))
    }

    /// Scene fact editing does not spend a character action. Empty Body remains
    /// a temporary override and cannot be silently cancelled by this operation.
    pub fn record_actor_plane(
        &self,
        d: &CharacterDraft,
        target: &str,
        plane: pcgen_core::class_play::EncounterPlane,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !d.class_play.scene.actors.contains_key(target) {
            return Err(EngineError::missing_evidence("Unknown scene actor"));
        }
        if target == "self" && d.class_play.martial_stealth.empty_body.is_some() {
            return Err(EngineError::rule_failure(
                "End Empty Body before changing the monk's underlying plane",
            ));
        }
        if target == "self" && d.class_play.combat.tactics.ninja_ghost_effect.is_some() {
            return Err(EngineError::rule_failure(
                "Resolve the Ninja ghost effect before editing the underlying plane",
            ));
        }
        let mut state = d.class_play.clone();
        state.scene.actor_planes.insert(target.into(), plane);
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!("{target}: scene plane recorded as {plane:?}")],
        )
    }

    pub fn start_empty_body(
        &self,
        d: &CharacterDraft,
        rounds: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let synced = ledger::prepare_martial_ledger(d)?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        ledger::enforce_no_active_ledger_clock(
            &synced,
            &self_actor,
            ledger::MONK_EMPTY_BODY_CLOCK_ID,
            "End the current Empty Body use first",
        )?;
        ledger::enforce_no_active_ledger_clock(
            &synced,
            &self_actor,
            ledger::NINJA_GHOST_CLOCK_ID,
            "Resolve the Ninja ghost effect before Empty Body",
        )?;
        let mut working = d.clone();
        ledger::hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            ledger::MONK_EMPTY_BODY_POOL_ID,
            ledger::MONK_EMPTY_BODY_MIRROR_KEY,
            rounds,
            "Insufficient Empty Body rounds today",
        )?;
        let d = &working;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::native_charge::require_ordinary_action(d)?;
        require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Monk");
        if level < 19 || rounds == 0 {
            return Err(EngineError::rule_failure(
                "Empty Body requires Monk 19 and a positive number of rounds",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure("The monk cannot act"));
        }
        if d.class_play.martial_stealth.empty_body.is_some() {
            return Err(EngineError::rule_failure(
                "End the current Empty Body use first",
            ));
        }
        if d.class_play.combat.tactics.ninja_ghost_effect.is_some() {
            return Err(EngineError::rule_failure(
                "Resolve the Ninja ghost effect before Empty Body",
            ));
        }
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("monk_empty_body_rounds")
            .copied()
            .unwrap_or(0);
        let total = spent
            .checked_add(rounds)
            .filter(|n| *n <= level)
            .ok_or_else(|| EngineError::rule_failure("Insufficient Empty Body rounds today"))?;
        if crate::combat::condition(&d.class_play, "self", "dimensional_anchor") {
            return Err(EngineError::rule_failure(
                "Dimensional Anchor prevents ethereal travel",
            ));
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state
            .scene
            .resources
            .daily
            .insert("monk_empty_body_rounds".into(), total);
        state.martial_stealth.empty_body = Some(pcgen_core::class_play::EmptyBodyState {
            started: now,
            expires: now
                .checked_add(u64::from(rounds) * 6)
                .ok_or_else(|| EngineError::overflow("Time overflow"))?,
            reserved_rounds: rounds,
        });
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        let play = crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Empty Body entered with a standard supernatural action for up to {rounds} rounds; daily rounds reserved"
            )],
        )?;
        ledger::finalize_martial_play(self, d, synced, play)
    }

    pub fn end_empty_body(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let synced = ledger::prepare_martial_ledger(d)?;
        let mut working = d.clone();
        ledger::hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            ledger::MONK_EMPTY_BODY_POOL_ID,
            ledger::MONK_EMPTY_BODY_MIRROR_KEY,
            0,
            "Insufficient Empty Body rounds today",
        )?;
        let d = &working;
        let voluntary = d
            .class_play
            .martial_stealth
            .empty_body
            .as_ref()
            .is_some_and(|effect| effect.expires > d.class_play.scene.encounter.seconds);
        if voluntary {
            require_action_available(d)?;
            crate::combat::require_attention(d)?;
            crate::native_charge::require_ordinary_action(d)?;
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if voluntary && (actor.dead || actor.unconscious || crate::bard::fascinated(d, "self")) {
            return Err(EngineError::rule_failure(
                "A capable conscious Monk is required to end Empty Body voluntarily",
            ));
        }
        if material_space_occupied(&d.class_play, actor.x, actor.y, actor.space) {
            return Err(EngineError::rule_failure(
                "Materialization space is occupied; resolve shunting to the nearest open space",
            ));
        }
        let mut state = d.class_play.clone();
        if voluntary {
            crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        }
        let effect = state
            .martial_stealth
            .empty_body
            .take()
            .ok_or_else(|| EngineError::rule_failure("No active Empty Body use"))?;
        let elapsed = state.scene.encounter.seconds.saturating_sub(effect.started);
        let used = elapsed
            .div_ceil(6)
            .max(1)
            .min(u64::from(effect.reserved_rounds)) as u32;
        let refund = effect.reserved_rounds - used;
        if let Some(spent) = state
            .scene
            .resources
            .daily
            .get_mut("monk_empty_body_rounds")
        {
            *spent = spent.saturating_sub(refund);
        }
        crate::feature_resolution::refresh_aura_conditions(&mut state);
        let play = crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Empty Body ended (voluntary standard action {voluntary}); {used} rounds spent, {refund} unused reserved rounds returned. Expired materialization does not spend an action."
            )],
        )?;
        ledger::finalize_martial_play(self, d, synced, play)
    }

    /// The GM confirms both the obstruction and nearest open space, including
    /// terrain that is not represented by scene actors.
    pub fn end_empty_body_shunted(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        nearest_open_confirmed: bool,
        dice: &[u32],
        massive_roll: Option<u32>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !nearest_open_confirmed {
            return Err(EngineError::invalid_input(
                "Confirm an obstructed return and the nearest open space",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let distance = step_distance(actor.x, actor.y, x, y);
        if distance == 0
            || dice.len() as u64 != distance / 5
            || dice.iter().any(|n| !(1..=6).contains(n))
        {
            return Err(EngineError::invalid_input(
                "Supply one d6 for each five feet shunted to a different open space",
            ));
        }
        if x.unsigned_abs() > 10000
            || y.unsigned_abs() > 10000
            || material_space_occupied(&d.class_play, x, y, actor.space)
        {
            return Err(EngineError::rule_failure(
                "The chosen materialization space is not open within the scene",
            ));
        }
        let mut moved = d.clone();
        let destination = moved
            .class_play
            .scene
            .actors
            .get_mut("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        destination.x = x;
        destination.y = y;
        let mut result = self.end_empty_body(&moved)?;
        let damage = dice.iter().map(|n| i64::from(*n)).sum();
        let fort = self.effective_save_bonus(d, "self", SaveKind::Fortitude)?;
        crate::encounter_health::apply_damage(
            self,
            d,
            &mut result.state,
            crate::encounter_health::DamagePacket {
                target: "self",
                damage,
                massive: massive_roll,
                fort,
            },
            &mut result.facts,
        )?;
        result.facts.push(format!(
            "Materialization shunted {distance} feet to ({x}, {y}); {damage} damage"
        ));
        Ok(result)
    }

    /// Speaking with a living creature neither changes attitude nor supplies
    /// literacy, control, or the ability to speak through silence.
    pub fn spoken_communication(
        &self,
        d: &CharacterDraft,
        target: &str,
        target_languages: &[String],
        audible: bool,
    ) -> EngineResult<pcgen_core::social::SpokenCommunication> {
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown interlocutor"))?;
        let speaker = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let shared_languages: Vec<String> = snapshot
            .languages
            .iter()
            .filter(|language| {
                target_languages
                    .iter()
                    .any(|other| language.eq_ignore_ascii_case(other.trim()))
            })
            .cloned()
            .collect();
        let living =
            !actor.dead && matches!(actor.body, TargetBody::Living | TargetBody::LivingConstruct);
        let tongue_of_sun_and_moon = d.level_in_class("Monk") >= 17 && living;
        let mutual_hearing = audible
            && !crate::combat::condition(&d.class_play, target, "deafened")
            && !crate::combat::condition(&d.class_play, "self", "deafened")
            && !crate::combat::condition(&d.class_play, target, "silenced")
            && !crate::combat::condition(&d.class_play, "self", "silenced");
        let can_converse = !actor.dead
            && !actor.unconscious
            && !speaker.dead
            && !speaker.unconscious
            && mutual_hearing
            && (tongue_of_sun_and_moon || !shared_languages.is_empty());
        Ok(pcgen_core::social::SpokenCommunication {
            shared_languages,
            tongue_of_sun_and_moon,
            mutual_hearing,
            can_converse,
        })
    }

    /// Group travel to open destinations. Contact edges are explicit scene
    /// facts; each chain must reach the monk and satisfy recorded reach.
    pub fn abundant_step_group_clear(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        within_maximum_load: bool,
        passengers: &std::collections::BTreeMap<String, StepPassenger>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let passenger_damage = std::collections::BTreeMap::new();
        self.abundant_step_group(
            d,
            AbundantStepGroupRequest {
                x,
                y,
                within_maximum_load,
                passengers,
                arrival: &StepArrival::Clear,
                passenger_damage: &passenger_damage,
            },
        )
    }

    pub fn abundant_step_group(
        &self,
        d: &CharacterDraft,
        req: AbundantStepGroupRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let (dice_count, shunt_range, failed) = match req.arrival {
            StepArrival::Clear => (0, 0, false),
            StepArrival::Shunted100 { .. } => (1, 100, false),
            StepArrival::Shunted1000 { .. } => (3, 1000, false),
            StepArrival::Failed { .. } => (7, 0, true),
        };
        let mut capacity = 0u32;
        let mut destinations = std::collections::BTreeMap::new();
        let mut monk = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?
            .clone();
        let (origin_x, origin_y) = (monk.x, monk.y);
        let range = 400u64 + u64::from(d.level_in_class("Monk") / 2) * 40;
        match req.arrival {
            StepArrival::Clear => {
                monk.x = req.x;
                monk.y = req.y;
            }
            StepArrival::Shunted100 { x, y, .. } | StepArrival::Shunted1000 { x, y, .. } => {
                monk.x = *x;
                monk.y = *y;
            }
            StepArrival::Failed { .. } => {}
        }
        destinations.insert("self".to_string(), monk);
        for (id, input) in req.passengers {
            let actor = d
                .class_play
                .scene
                .actors
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Unknown passenger"))?;
            require_same_plane(&d.class_play, "self", id)?;
            if id == "self"
                || actor.dead
                || !actor.willing
                || !input.within_maximum_load
                || (!failed && !input.arrival_clear)
            {
                return Err(EngineError::rule_failure(
                    "Passengers must be willing, within maximum load, and have open arrival spaces",
                ));
            }
            capacity = capacity
                .checked_add(match input.size {
                    StepPassengerSize::MediumOrSmaller => 1,
                    StepPassengerSize::Large => 2,
                    StepPassengerSize::Huge => 4,
                    StepPassengerSize::Gargantuan => 8,
                    StepPassengerSize::Colossal => 16,
                })
                .ok_or_else(|| EngineError::overflow("Passenger capacity overflow"))?;
            let mut visited = std::collections::BTreeSet::new();
            let mut current = id.as_str();
            while current != "self" {
                if !visited.insert(current.to_string()) {
                    return Err(EngineError::rule_failure(
                        "Passenger contact chain does not reach the monk",
                    ));
                }
                let edge = req.passengers.get(current).ok_or_else(|| {
                    EngineError::rule_failure("Contact chain includes an unselected passenger")
                })?;
                let from =
                    d.class_play.scene.actors.get(current).ok_or_else(|| {
                        EngineError::missing_evidence("Unknown contact participant")
                    })?;
                let to = d
                    .class_play
                    .scene
                    .actors
                    .get(&edge.touching)
                    .ok_or_else(|| EngineError::missing_evidence("Unknown contact participant"))?;
                if crate::targeting::distance(from, to) > from.touch_reach_feet {
                    return Err(EngineError::rule_failure(
                        "Contact participants exceed touch reach",
                    ));
                }
                current = &edge.touching;
            }
            if input.arrival_x.unsigned_abs() > 10000 || input.arrival_y.unsigned_abs() > 10000 {
                return Err(EngineError::invalid_input(
                    "Passenger arrival exceeds scene bounds",
                ));
            }
            let mut destination = actor.clone();
            destination.x = input.arrival_x;
            destination.y = input.arrival_y;
            destination.path = pcgen_core::class_play::TargetPath::Clear;
            if !failed
                && shunt_range == 0
                && step_distance(origin_x, origin_y, destination.x, destination.y) > range
            {
                return Err(EngineError::rule_failure(
                    "Passenger arrival exceeds Abundant Step range",
                ));
            }
            if shunt_range > 0
                && step_distance(req.x, req.y, destination.x, destination.y) > shunt_range
            {
                return Err(EngineError::invalid_input(
                    "Passenger arrival exceeds the shunting search radius",
                ));
            }
            let anchored = crate::combat::condition(&d.class_play, id, "dimensional_anchor");
            if dice_count > 0 && !anchored {
                let dice = req.passenger_damage.get(id).ok_or_else(|| {
                    EngineError::invalid_input("Supply shunting dice for every passenger")
                })?;
                if dice.len() != dice_count || dice.iter().any(|n| !(1..=6).contains(n)) {
                    return Err(EngineError::invalid_input(
                        "Passenger shunting dice must match the arrival outcome",
                    ));
                }
            }
            if anchored || failed {
                destinations.insert(id.clone(), actor.clone());
            } else {
                destinations.insert(id.clone(), destination);
            }
        }
        if capacity > (d.level_in_class("Monk") / 2) / 3 {
            return Err(EngineError::rule_failure(
                "Passengers exceed Dimension Door's caster-level capacity",
            ));
        }
        Self::ensure_group_arrival_nonoverlapping(d, &destinations)?;
        destinations.remove("self");
        let mut result = self.abundant_step_commit(
            d,
            req.x,
            req.y,
            req.within_maximum_load,
            req.arrival,
            &destinations,
        )?;
        self.record_group_passenger_outcomes(d, req, dice_count, &mut result)?;
        if let Some(ledger) = result.ledger.as_mut() {
            crate::feature_resolution::refresh_ledger_aura_state(&mut result.state, ledger);
        } else {
            crate::feature_resolution::refresh_aura_conditions(&mut result.state);
        }
        Ok(result)
    }

    fn ensure_group_arrival_nonoverlapping(
        d: &CharacterDraft,
        destinations: &std::collections::BTreeMap<String, pcgen_core::class_play::SceneActor>,
    ) -> EngineResult<()> {
        let overlaps = |a: &pcgen_core::class_play::SceneActor,
                        b: &pcgen_core::class_play::SceneActor| {
            i64::from(a.x) < i64::from(b.x) + i64::from(b.space)
                && i64::from(b.x) < i64::from(a.x) + i64::from(a.space)
                && i64::from(a.y) < i64::from(b.y) + i64::from(b.space)
                && i64::from(b.y) < i64::from(a.y) + i64::from(a.space)
        };
        for (id, destination) in destinations {
            if destinations
                .iter()
                .any(|(other, a)| other != id && overlaps(destination, a))
                || d.class_play.scene.actors.iter().any(|(other, a)| {
                    !destinations.contains_key(other) && !a.dead && overlaps(destination, a)
                })
            {
                return Err(EngineError::rule_failure(
                    "Group arrival spaces must be open and nonoverlapping",
                ));
            }
        }
        Ok(())
    }

    fn record_group_passenger_outcomes(
        &self,
        d: &CharacterDraft,
        req: AbundantStepGroupRequest<'_>,
        dice_count: usize,
        result: &mut crate::class_play::PlayResult,
    ) -> EngineResult<()> {
        for id in req.passengers.keys() {
            let anchored = crate::combat::condition(&d.class_play, id, "dimensional_anchor");
            result.facts.push(format!(
                "{id}: passenger transported {}",
                result.success && !anchored
            ));
            if dice_count > 0
                && !anchored
                && !crate::combat::condition(&d.class_play, "self", "dimensional_anchor")
            {
                let damage = req.passenger_damage[id].iter().map(|n| i64::from(*n)).sum();
                crate::encounter_health::apply_damage(
                    self,
                    d,
                    &mut result.state,
                    crate::encounter_health::DamagePacket {
                        target: id,
                        damage,
                        massive: None,
                        fort: 0,
                    },
                    &mut result.facts,
                )?;
            }
        }
        Ok(())
    }

    /// Clear-destination, self-only Abundant Step. Occupied destinations and
    /// accompanying creatures require the separate Dimension Door resolver.
    pub fn abundant_step_clear(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        within_maximum_load: bool,
        destination_clear: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !destination_clear {
            return Err(EngineError::rule_failure(
                "Use shunting resolution for an occupied destination",
            ));
        }
        self.abundant_step_arrival(d, x, y, within_maximum_load, &StepArrival::Clear)
    }

    pub fn abundant_step_arrival(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        within_maximum_load: bool,
        arrival: &StepArrival,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.abundant_step_commit(
            d,
            x,
            y,
            within_maximum_load,
            arrival,
            &std::collections::BTreeMap::new(),
        )
    }

    fn abundant_step_commit(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        within_maximum_load: bool,
        arrival: &StepArrival,
        passengers: &std::collections::BTreeMap<String, pcgen_core::class_play::SceneActor>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        let level = d.level_in_class("Monk");
        if level < 12 {
            return Err(EngineError::rule_failure("Abundant Step requires Monk 12"));
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if origin.dead || origin.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure("The monk cannot act"));
        }
        require_teleport_action_available(&d.class_play, &d.encounter_ledger)?;
        if !within_maximum_load {
            return Err(EngineError::rule_failure(
                "Carried objects must be within maximum load",
            ));
        }
        if d.class_play
            .scene
            .resources
            .daily
            .get("monk_abundant_step")
            .copied()
            .unwrap_or(0)
            > 0
        {
            return Err(EngineError::rule_failure(
                "Abundant Step's daily use has been spent",
            ));
        }
        if x.unsigned_abs() > 10000 || y.unsigned_abs() > 10000 {
            return Err(EngineError::invalid_input(
                "Destination is outside the scene bounds",
            ));
        }
        let mut intended = origin.clone();
        intended.x = x;
        intended.y = y;
        let caster_level = level / 2;
        let range = 400u32
            .checked_add(
                caster_level
                    .checked_mul(40)
                    .ok_or_else(|| EngineError::overflow("Range overflow"))?,
            )
            .ok_or_else(|| EngineError::overflow("Range overflow"))?;
        if step_distance(origin.x, origin.y, intended.x, intended.y) > u64::from(range) {
            return Err(EngineError::rule_failure(
                "Destination exceeds Abundant Step range",
            ));
        }
        let (mut destination, dice, arrived) =
            resolve_step_arrival_destination(&intended, arrival)?;
        let (dest_x, dest_y) = (destination.x, destination.y);
        if arrived
            && d.class_play.scene.actors.iter().any(|(id, actor)| {
                id != "self"
                    && !passengers.contains_key(id)
                    && !actor.dead
                    && i64::from(dest_x) < i64::from(actor.x) + i64::from(actor.space)
                    && i64::from(actor.x) < i64::from(dest_x) + i64::from(origin.space)
                    && i64::from(dest_y) < i64::from(actor.y) + i64::from(actor.space)
                    && i64::from(actor.y) < i64::from(dest_y) + i64::from(origin.space)
            })
        {
            return Err(EngineError::rule_failure(
                "Occupied destinations require shunting resolution",
            ));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state
            .scene
            .resources
            .daily
            .insert("monk_abundant_step".into(), 1);
        let blocked = crate::combat::condition(&state, "self", "dimensional_anchor");
        ledger.set_dimension_door_actions_until(Some(
            state
                .scene
                .encounter
                .seconds
                .checked_add(6)
                .ok_or_else(|| EngineError::overflow("Time overflow"))?,
        ));
        ledger.set_dimension_door_action_turn(
            state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .map(|ledger| ledger.turn),
        );
        if !blocked && arrived {
            destination.path = pcgen_core::class_play::TargetPath::Clear;
            state.scene.actors.insert("self".into(), destination);
            for (id, actor) in passengers {
                state.scene.actors.insert(id.clone(), actor.clone());
            }
        }
        let mut facts = Vec::new();
        if !blocked && !dice.is_empty() {
            crate::encounter_health::apply_damage(
                self,
                d,
                &mut state,
                crate::encounter_health::DamagePacket {
                    target: "self",
                    damage: dice.iter().map(|n| i64::from(*n)).sum(),
                    massive: None,
                    fort: 0,
                },
                &mut facts,
            )?;
        }
        crate::feature_resolution::refresh_ledger_aura_state(&mut state, &mut ledger);
        facts.push(format!(
            "Abundant Step: standard action, caster level {caster_level}, range {range} feet; arrived {}; dimensional anchor blocked {blocked}; daily use and attempted action spent",
            arrived && !blocked
        ));
        crate::feature_resolution::finish_ledger(state, ledger, !blocked && arrived, facts)
    }

    pub fn declare_quivering_palm(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        require_action_available(d)?;
        if d.level_in_class("Monk") < 15 {
            return Err(EngineError::rule_failure("Quivering Palm requires Monk 15"));
        }
        let monk = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if monk.dead || monk.unconscious {
            return Err(EngineError::rule_failure("A conscious monk is required"));
        }
        if !d.class_play.scene.actors.contains_key(target) || target == "self" {
            return Err(EngineError::invalid_input("Choose another creature"));
        }
        if d.encounter_ledger.pending_quivering_palm().is_some() {
            return Err(EngineError::rule_failure(
                "Resolve the previously declared strike first",
            ));
        }
        if d.encounter_ledger
            .weekly_resource_spent("monk_quivering_palm")
            > 0
        {
            return Err(EngineError::rule_failure(
                "Quivering Palm's weekly use has been spent",
            ));
        }
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_weekly_resource_spent("monk_quivering_palm", 1);
        ledger.set_pending_quivering_palm(Some(target));
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec!["Quivering Palm declared before the attack; weekly use spent.".into()],
        )
    }

    /// External attack resolution supplies whether the declared blow dealt
    /// damage. This does not apply the blow's damage a second time.
    pub fn resolve_quivering_palm_blow(
        &self,
        d: &CharacterDraft,
        dealt_damage: bool,
        incorporeal: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let target = d
            .encounter_ledger
            .pending_quivering_palm()
            .map(str::to_string)
            .ok_or_else(|| {
                EngineError::rule_failure("Declare Quivering Palm before rolling the attack")
            })?;
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let success = resolve_declared_blow(
            &mut state,
            &mut ledger,
            d.level_in_class("Monk"),
            &target,
            dealt_damage && !incorporeal,
            &mut facts,
        )?;
        crate::feature_resolution::finish_ledger(state, ledger, success, facts)
    }

    pub fn trigger_quivering_palm(
        &self,
        d: &CharacterDraft,
        target: &str,
        roll: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        require_action_available(d)?;
        let until = d
            .encounter_ledger
            .quivering_palm_until(target)
            .ok_or_else(|| EngineError::rule_failure("No Quivering Palm on this victim"))?;
        if until <= d.class_play.scene.encounter.seconds {
            return Err(EngineError::rule_failure("Quivering Palm expired"));
        }
        if !(1..=20).contains(&roll) {
            return Err(EngineError::invalid_input("Supply a Fortitude d20"));
        }
        let monk = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if monk.dead || monk.unconscious {
            return Err(EngineError::rule_failure(
                "A conscious monk must will the victim to die",
            ));
        }
        let wisdom = *crate::feature_resolution::encounter_stats(d)
            .get("WIS")
            .ok_or_else(|| EngineError::missing_evidence("Wisdom unavailable"))?;
        let dc =
            10 + i64::from(d.level_in_class("Monk") / 2) + i64::from((wisdom - 10).div_euclid(2));
        let bonus = self.effective_save_bonus(d, target, SaveKind::Fortitude)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(d, target, roll, bonus, dc);
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.remove_quivering_palm(target);
        let victim = state
            .scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown victim"))?;
        if victim.dead {
            return Err(EngineError::rule_failure("Victim is already dead"));
        }
        if !saved {
            victim.dead = true;
            victim.unconscious = true;
        }
        crate::feature_resolution::refresh_ledger_aura_state(&mut state, &mut ledger);
        let mut facts = vec![format!(
            "{target}: free-action Quivering Palm; Fortitude {roll} + {bonus} vs {dc}; saved {saved}; this vibration ends"
        )];
        crate::paladin::capture_mount_death(
            d,
            &mut state,
            target,
            "Native Quivering Palm death",
            &mut facts,
        );
        crate::animal_companion::capture_companion_link_death(d, &mut state, target);
        crate::feature_resolution::finish_ledger(state, ledger, !saved, facts)
    }
}
