//! Dragon #344 pp.102-103: source-specific Eldritch Erosion [Ambush].
use crate::rogue_strike::precision_pipeline::{
    ambush_hit_eligible, checked_expiry, finish_play, has_dragon344_feat, has_pack_feat,
    registered_actor, validate_ambush_queue_budget, validate_d20, validate_source_text, OptionExt,
};
pub use crate::rogue_strike::precision_pipeline::{
    evaluate_precision_trigger, resolve_precision_attack_roll, resolve_precision_damage_pipeline,
    AmbushDiceCost, AmbushDicePayment, PrecisionConcealmentState, PrecisionDamageResolutionRequest,
    PrecisionDelivery, PrecisionEvaluation, PrecisionGateBlockReason, PrecisionRollResolution,
    PrecisionSourceKind, PrecisionTargetGate, PrecisionTriggerContext, PRECISION_RANGED_MAX_FEET,
    SKIRMISH_MIN_DISPLACEMENT_FEET,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    ambush::{AmbushPrecisionPool, EldritchErosionAttack, EldritchErosionEffect},
    class_play::ClassPlay,
};
pub(crate) use pcgen_engine_core::play_queries::ambush::native_precision_dice;

pub(crate) fn end_native_burning_links(
    state: &mut ClassPlay,
    master: &str,
    recipient: &str,
    class_id: &str,
    reason: &str,
) {
    for link in state
        .martial_stealth
        .burning_link_connections
        .iter_mut()
        .filter(|link| {
            link.ended.is_none()
                && link.master == master
                && link.recipient == recipient
                && link.class_id.eq_ignore_ascii_case(class_id)
        })
    {
        link.ended = Some(state.scene.encounter.seconds);
        link.source
            .push_str(&format!("; native lifecycle ended: {reason}"));
    }
}

/// A death effect can bypass HP damage entirely. Close captured native
/// companion evidence at commit, without treating temporary scene absence as
/// release or changing the selected companion's own lifecycle.
pub(crate) fn refresh_companion_link_deaths(state: &mut ClassPlay, facts: &mut Vec<String>) {
    let now = state.scene.encounter.seconds;
    let actors = &state.scene.actors;
    for link in state
        .martial_stealth
        .burning_link_connections
        .iter_mut()
        .filter(|link| {
            link.ended.is_none()
                && link.master == "self"
                && link.native_companion_species.is_some()
                && (link.class_id.eq_ignore_ascii_case("Druid")
                    || link.class_id.eq_ignore_ascii_case("Ranger"))
        })
    {
        if actors.get(&link.recipient).is_some_and(|actor| actor.dead) {
            link.ended = Some(now);
            link.source.push_str(
                "; native lifecycle ended: captured animal companion actually dead at operation commit",
            );
            facts.push(format!(
                "Burning Link {} ended at {now}: its captured native animal companion is dead. Companion selection and unrelated class links remain unchanged.",
                link.id
            ));
        }
    }
}

fn active(state: &ClassPlay, target: &str) -> bool {
    state
        .martial_stealth
        .eldritch_erosion_effects
        .get(target)
        .is_some_and(|effect| effect.expires > state.scene.encounter.seconds)
}

fn active_sr_theft(state: &ClassPlay, target: &str) -> bool {
    state
        .combat
        .tactics
        .stolen_spell_resistance
        .iter()
        .any(|effect| {
            effect.expires > state.scene.encounter.seconds
                && (effect.target == target || target == "self")
        })
}

/// A floor-one penalty and fixed-source floor-zero theft do not have an
/// established native ordering. Preserve both source identities and fail closed.
fn require_no_sr_theft_overlap(state: &ClassPlay, target: &str) -> EngineResult<()> {
    if active_sr_theft(state, target) {
        return Err(EngineError::rule_failure(
            "Dragon 344 Eldritch Erosion and active Steal Spell Resistance need source-specific reduction/floor ordering; this native path cannot combine them",
        ));
    }
    Ok(())
}

/// Call before committing either willing or hostile SR theft. The theft changes
/// both its victim's SR and self's gained SR, so both recipients matter.
pub(crate) fn require_sr_theft_compatible(d: &CharacterDraft, target: &str) -> EngineResult<()> {
    if active(&d.class_play, target) || active(&d.class_play, "self") {
        return Err(EngineError::rule_failure(
            "Resolve active Dragon 344 Eldritch Erosion before combining it with Steal Spell Resistance; source-specific floor ordering is not implemented and no theft resource was spent",
        ));
    }
    Ok(())
}

/// Apply after independent numeric SR sources are assembled. Zero stays zero;
/// this debuff does not create resistance and does not change stored baselines.
pub(crate) fn eldritch_erosion_sr(
    d: &CharacterDraft,
    target: &str,
    base: u32,
) -> EngineResult<u32> {
    if !active(&d.class_play, target) {
        return Ok(base);
    }
    require_no_sr_theft_overlap(&d.class_play, target)?;
    Ok(if base == 0 {
        0
    } else {
        base.saturating_sub(5).max(1)
    })
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BurningLinkPacket<'a> {
    pub(crate) attack: &'a pcgen_core::ambush::BurningLinkAttack,
    pub(crate) recipient: &'a str,
    pub(crate) dice: [u32; 2],
    pub(crate) precision: i64,
    pub(crate) traits: &'a std::collections::BTreeSet<pcgen_core::combat::WeaponTrait>,
    pub(crate) nonlethal: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AmbushPrecisionContext<'a> {
    pub(crate) target: &'a str,
    pub(crate) remaining_dice: &'a [u32],
    pub(crate) qualified_damage: i64,
}

#[derive(Debug, Clone, Copy)]
pub struct BurningLinkConnectionRequest<'a> {
    pub id: &'a str,
    pub master: &'a str,
    pub recipient: &'a str,
    pub class_id: &'a str,
    pub class_level: u32,
    pub benefit: pcgen_core::ambush::BurningLinkBenefit,
    pub evidence: &'a str,
    pub actual_class_grant: bool,
}

fn validate_flurry_of_throws_slots(
    slots: &[pcgen_core::ambush::ThrowsAttackSlot],
    request: &pcgen_core::ambush::FlurryThrowsRequest,
) -> EngineResult<()> {
    use pcgen_core::ambush::{ThrowsAttackKind, ThrowsSequenceAttack};
    let mut distinct = std::collections::BTreeSet::new();
    for (slot, attack) in slots.iter().zip(&request.attacks) {
        match attack {
            ThrowsSequenceAttack::Melee { .. } if slot.kind != ThrowsAttackKind::Iterative => {
                return Err(EngineError::rule_failure(
                    "Rapid Shot and feat-extra slots require shuriken",
                ))
            }
            ThrowsSequenceAttack::Shuriken { attack, precision } => {
                if slot.kind == ThrowsAttackKind::Iterative && precision.is_some() {
                    return Err(EngineError::rule_failure(
                        "Ordinary iterative attacks in this feat sequence do not gain Sudden Strike",
                    ));
                }
                if slot.kind != ThrowsAttackKind::Iterative {
                    let facts = precision.as_ref().or_missing(
                        "Record actual ranged Sudden Strike vulnerability and full d6 results for each Rapid Shot/feat-extra target",
                    )?;
                    if facts.target != attack.strike.target {
                        return Err(EngineError::invalid_input(
                            "Precision facts must describe this actual shuriken target",
                        ));
                    }
                }
                if (slot.kind == ThrowsAttackKind::FlurryOfThrows
                    || (request.rapid_shot_distinct && slot.kind == ThrowsAttackKind::RapidShot))
                    && !distinct.insert(attack.strike.target.clone())
                {
                    return Err(EngineError::rule_failure(
                        "Extra shuriken targets must be distinct under the selected Rapid Shot scope ruling",
                    ));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

impl Engine {
    pub fn flurry_of_throws(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::ambush::FlurryThrowsRequest,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::ambush::{ThrowsAttackKind, ThrowsSequenceAttack};
        crate::native_charge::require_attack_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        let (bab, count) = self.native_throws_progression(d)?;
        let ledger = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .or_rule("Flurry of Throws requires actual own-turn tracking")?;
        let slots = pcgen_core::ambush::flurry_of_throws_schedule(
            bab,
            count,
            request.sacrificed,
            request.penalty_reading,
        )?;
        if validate_source_text(&request.sequence, 200, "invalid sequence").is_err()
            || validate_source_text(&request.source, 4000, "invalid source").is_err()
            || request.attacks.len() != slots.len()
            || request.steps.len() > 1
            || request.steps.keys().any(|index| *index > slots.len())
            || request
                .attacks
                .iter()
                .all(|attack| matches!(attack, ThrowsSequenceAttack::Forfeit))
            || d.encounter_ledger.native_attack_roll_turn() == Some(ledger.turn)
            || d.class_play
                .martial_stealth
                .throws_rounds
                .iter()
                .any(|round| round.sequence == request.sequence || round.turn == ledger.turn)
            || d.class_play.combat.tactics.sudden_strike.is_some()
            || d.class_play.combat.tactics.rogue_sneak_attack.is_some()
            || d.class_play.combat.tactics.skirmish_strike.is_some()
        {
            return Err(EngineError::rule_failure(
                "Declare a unique complete Rapid Shot/Flurry of Throws sequence before its attacks, with sourced penalty/precision/distinct-target rulings and no unrelated precision queue",
            ));
        }
        let penalty = bab
            - slots
                .iter()
                .find(|slot| slot.kind == ThrowsAttackKind::RapidShot)
                .or_rule("Rapid Shot slot missing")?
                .base_attack;
        validate_flurry_of_throws_slots(&slots, request)?;

        let mut working = d.clone();
        crate::reactive_actions::spend_full_round_action(
            &mut working.class_play,
            &working.encounter_ledger,
        )?;
        working
            .class_play
            .martial_stealth
            .throws_rounds
            .push(pcgen_core::ambush::ThrowsRound {
                forfeited_slots: request
                    .attacks
                    .iter()
                    .enumerate()
                    .filter_map(|(index, attack)| {
                        matches!(attack, ThrowsSequenceAttack::Forfeit).then_some(index)
                    })
                    .collect(),
                penalty_reading: Some(request.penalty_reading),
                rapid_shot_precision: Some(request.rapid_shot_precision),
                rapid_shot_distinct: Some(request.rapid_shot_distinct),
                sacrificed: Some(request.sacrificed),
                sequence: request.sequence.clone(),
                turn: ledger.turn,
                penalty,
                source: request.source.clone(),
            });
        let mut facts = vec![format!(
            "Flurry of Throws {}: full-round action spent; all attacks in this own-turn interval take -{penalty}, including Rapid Shot. Source: {}",
            request.sequence, request.source
        )];
        let mut any_hit = false;
        for (index, (slot, attack)) in slots.iter().zip(&request.attacks).enumerate() {
            if let Some(step) = request.steps.get(&index) {
                let result = self.five_foot_step(&working, step)?;
                working.class_play = result.state;
                facts.extend(result.facts);
            }
            if matches!(attack, ThrowsSequenceAttack::Forfeit) {
                facts.push(format!(
                    "Flurry of Throws slot {index} ({:?}) forfeited: no attack roll, projectile, precision packet or hit rider; full-round expenditure and round penalty remain.",
                    slot.kind
                ));
                continue;
            }
            self.native_throws_progression(&working)?;
            let iterative = bab - slot.base_attack - penalty;
            match attack {
                ThrowsSequenceAttack::Forfeit => {}
                ThrowsSequenceAttack::Shuriken { attack, precision } => {
                    let mut attack = attack.clone();
                    attack.terms.sudden_strike_cost = 0;
                    if slot.kind != ThrowsAttackKind::Iterative {
                        let precision = precision
                            .as_ref()
                            .or_missing("Missing extra target facts")?;
                        if crate::ninja::ranged_sudden_strike_damage(&working, precision)? <= 0 {
                            return Err(EngineError::rule_failure(
                                "The next extra shuriken target no longer qualifies for ranged Sudden Strike",
                            ));
                        }
                        if slot.kind == ThrowsAttackKind::FlurryOfThrows
                            || request.rapid_shot_precision
                        {
                            working.class_play.combat.tactics.sudden_strike =
                                Some(precision.clone());
                            attack.terms.sudden_strike_cost = request.sacrificed;
                        }
                    }
                    let result =
                        self.throw_shuriken_in_routine_checked(&working, &attack, iterative)?;
                    working.class_play = result.state;
                    any_hit |= result.success;
                    facts.extend(result.facts);
                }
                ThrowsSequenceAttack::Melee { setup, strike } => {
                    let setup = self.validated_melee_weapon_setup(&working, setup.clone())?;
                    let item = self
                        .pack()
                        .equipment
                        .get(&setup.equipment)
                        .or_input("Unknown ordinary iterative weapon")?;
                    let outcome = self.weapon_hit_with_delivery(
                        &working,
                        &crate::combat::WeaponDeliveryContext {
                            strike,
                            iterative,
                            flurry_attack: false,
                            setup: &setup,
                            eq: item,
                            manufactured_off_hand: false,
                            natural: None,
                            ranged: None,
                        },
                    )?;
                    working.class_play = outcome.state;
                    if let Some(ledger) = outcome.ledger {
                        working.encounter_ledger = ledger;
                    }
                    any_hit |= outcome.hit;
                    facts.extend(outcome.facts);
                }
            }
        }
        if let Some(step) = request.steps.get(&slots.len()) {
            let result = self.five_foot_step(&working, step)?;
            facts.extend(result.apply_to(&mut working));
        }
        crate::feature_resolution::finish_ledger(
            working.class_play,
            working.encounter_ledger,
            any_hit,
            facts,
        )
    }

    pub fn throw_shuriken(
        &self,
        d: &CharacterDraft,
        attack: &pcgen_core::ambush::ShurikenAttack,
    ) -> EngineResult<PlayResult> {
        if attack.terms.sudden_strike_cost != 0 {
            return Err(EngineError::rule_failure(
                "A single ordinary throw cannot invent a Flurry of Throws dice payment",
            ));
        }
        crate::native_charge::require_attack_action(d)?;
        let mut working = d.clone();
        crate::reactive_actions::spend_standard_action(
            &mut working.class_play,
            &working.encounter_ledger,
        )?;
        self.throw_shuriken_in_routine_checked(&working, attack, 0)
    }

    fn throw_shuriken_in_routine_checked(
        &self,
        d: &CharacterDraft,
        attack: &pcgen_core::ambush::ShurikenAttack,
        iterative: i32,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::painful_strike::require_lacerate_free_hand(&d.class_play)?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", &attack.strike.target)?;
        let stock = d
            .class_play
            .martial_stealth
            .shuriken_stocks
            .get(&attack.stock)
            .or_missing("Register actual shuriken quantity first")?;
        let item = self
            .pack()
            .equipment
            .get(&attack.setup.equipment)
            .or_input("Choose the stock's actual shuriken definition")?;
        let snapshot = self.evaluate(d);
        let actor = registered_actor(&d.class_play, "self", "Register the thrower")?;
        if !snapshot.is_available()
            || !item.name.eq_ignore_ascii_case("Shuriken")
            || stock.equipment != item.id
            || !snapshot.equipment.iter().any(|owned| owned.id == item.id)
            || stock.available == 0
            || actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || crate::combat::condition(&d.class_play, "self", "prone")
            || crate::druid_actions::equipment_is_melded(d, &item.id)
            || attack.setup.two_handed
            || attack.setup.enhancement > 10
            || attack.setup.alignments.iter().any(|trait_| {
                !matches!(
                    trait_,
                    pcgen_core::combat::WeaponTrait::Good
                        | pcgen_core::combat::WeaponTrait::Evil
                        | pcgen_core::combat::WeaponTrait::Lawful
                        | pcgen_core::combat::WeaponTrait::Chaotic
                )
            })
            || attack.terms.range_increment != 10
            || attack.terms.maximum_increments != 5
            || !attack.opportunities_resolved
            || validate_source_text(&attack.event, 200, "invalid event").is_err()
            || validate_source_text(&attack.source, 4000, "invalid source").is_err()
            || d.class_play
                .martial_stealth
                .shuriken_stocks
                .values()
                .any(|stock| stock.uses.iter().any(|event| event.event == attack.event))
        {
            return Err(EngineError::rule_failure(
                "Require a capable thrower, accessible sourced shuriken stock, unique actual event, one-handed legal setup, ten-foot/five-increment range and resolved throwing opportunities",
            ));
        }
        let cp = &d.class_play;
        if cp.combat.tactics.rogue_sneak_attack.is_some()
            || cp.combat.tactics.skirmish_strike.is_some()
            || d.encounter_ledger.pending_quivering_palm().is_some()
            || cp.combat.tactics.pending_charge_attack.is_some()
            || cp.martial_stealth.eldritch_erosion_attack.is_some()
            || cp.martial_stealth.hinder_attack.is_some()
            || cp.martial_stealth.dazzling_strike_attack.is_some()
            || cp.martial_stealth.ring_the_ear_attack.is_some()
            || cp.martial_stealth.painful_strike_attack.is_some()
            || cp.martial_stealth.weaken_heart_attack.is_some()
            || cp.martial_stealth.lacerate_attack.is_some()
            || cp.martial_stealth.burning_link_attack.is_some()
            || cp.combat.tactics.steal_spell_attack.is_some()
            || cp.combat.tactics.steal_energy_attack.is_some()
            || cp.combat.tactics.steal_sr_attack.is_some()
            || cp.combat.tactics.steal_sla_attack.is_some()
            || cp.combat.tactics.steal_effect_attack.is_some()
            || cp.martial_stealth.hamper_magic_attack.is_some()
            || cp.combat.tactics.weapon_poisons.contains_key(&item.id)
            || cp.combat.tactics.next_weapon_finesse.contains_key(&item.id)
            || cp
                .combat
                .tactics
                .weapon_finesse_sequences
                .contains_key(&item.id)
        {
            return Err(EngineError::rule_failure(
                "This ranged weapon path supports ordinary and native Sudden Strike delivery; queued melee riders, other precision pools, poison and finesse need their own ranged integration before this attack",
            ));
        }
        let outcome = self.weapon_hit_with_delivery(
            d,
            &crate::combat::WeaponDeliveryContext {
                strike: &attack.strike,
                iterative,
                flurry_attack: false,
                setup: &attack.setup,
                eq: item,
                manufactured_off_hand: false,
                natural: None,
                ranged: Some(&attack.terms),
            },
        )?;
        let (mut state, hit, mut facts) = (outcome.state, outcome.hit, outcome.facts);
        let event = pcgen_core::ambush::ShurikenUse {
            event: attack.event.clone(),
            target: attack.strike.target.clone(),
            hit,
            loss_die: if hit { None } else { attack.loss_die },
            destroyed_or_lost: hit || attack.loss_die.is_some_and(|die| die <= 50),
            recovered: false,
            seconds: state.scene.encounter.seconds,
            source: attack.source.clone(),
        };
        state
            .martial_stealth
            .shuriken_stocks
            .get_mut(&attack.stock)
            .or_missing("Shuriken stock unavailable")?
            .record_throw(event)?;
        crate::combat::note_confusion_attack(d, &mut state, "self", &attack.strike.target);
        facts.push(format!(
            "Native shuriken attack {} consumed exactly one projectile from {}; weapon damage and qualified Sudden Strike share physical DR. No spell is delivered.",
            attack.event, attack.stock
        ));
        let mut res = finish_play(state, hit, facts)?;
        res.ledger = outcome.ledger;
        Ok(res)
    }

    pub fn register_shuriken_stock(
        &self,
        d: &CharacterDraft,
        id: &str,
        equipment: &str,
        quantity: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let item = self
            .pack()
            .equipment
            .get(equipment)
            .or_input("Choose the actual shuriken equipment definition")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available()
            || !item.name.eq_ignore_ascii_case("Shuriken")
            || !snapshot.equipment.iter().any(|owned| owned.id == item.id)
            || crate::druid_actions::equipment_is_melded(d, equipment)
            || validate_source_text(id, 200, "invalid id").is_err()
            || quantity == 0
            || quantity > 1000000
            || validate_source_text(source, 4000, "invalid source").is_err()
            || d.class_play
                .martial_stealth
                .shuriken_stocks
                .contains_key(id)
        {
            return Err(EngineError::invalid_input(
                "Register a unique bounded stock of actual owned accessible shuriken with a sourced quantity; registration cannot overwrite spent stock",
            ));
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.shuriken_stocks.insert(
            id.into(),
            pcgen_core::ambush::ShurikenStock {
                equipment: equipment.into(),
                available: quantity,
                source: source.trim().into(),
                uses: Vec::new(),
            },
        );
        finish_play(
            state,
            true,
            vec![format!(
                "Registered shuriken stock {id}: {quantity} actual projectiles. Equipment selection alone supplies no inferred quantity; no attack or purchase executed."
            )],
        )
    }

    pub fn plan_flurry_of_throws_with_stock(
        &self,
        d: &CharacterDraft,
        stock: &str,
        sacrificed: u32,
        reading: pcgen_core::ambush::ThrowsPenaltyReading,
        targets: &[pcgen_core::tactics::NinjaSuddenStrike],
        source: &str,
    ) -> EngineResult<pcgen_core::ambush::ThrowsAttackPlan> {
        let plan = self.plan_flurry_of_throws(d, sacrificed, reading, targets, source)?;
        let ammunition = d
            .class_play
            .martial_stealth
            .shuriken_stocks
            .get(stock)
            .or_missing("Register sourced shuriken quantity before planning ammunition use")?;
        let snapshot = self.evaluate(d);
        if !snapshot
            .equipment
            .iter()
            .any(|item| item.id == ammunition.equipment)
            || crate::druid_actions::equipment_is_melded(d, &ammunition.equipment)
            || ammunition.available < (1 + sacrificed)
        {
            return Err(EngineError::rule_failure(
                "Rapid Shot and the extra feat attacks require accessible shuriken stock; ordinary iterative attacks need their own ammunition if also thrown",
            ));
        }
        Ok(plan)
    }

    /// Bridge an externally resolved throw into quantity tracking. This does
    /// not simulate an attack, spend its action again or replay its HP damage.
    pub fn record_external_shuriken_throw(
        &self,
        d: &CharacterDraft,
        stock: &str,
        event: pcgen_core::ambush::ShurikenUse,
        attack_and_action_resolved: bool,
    ) -> EngineResult<PlayResult> {
        if !attack_and_action_resolved
            || event.seconds != d.class_play.scene.encounter.seconds
            || event.target == "self"
            || !d.class_play.scene.actors.contains_key(&event.target)
            || d.class_play
                .martial_stealth
                .shuriken_stocks
                .values()
                .any(|stock| stock.uses.iter().any(|old| old.event == event.event))
        {
            return Err(EngineError::rule_failure(
                "Record a unique actual externally resolved throw in the current scene, including its attack, action cost and consequences; this operation grants none of them",
            ));
        }
        if d.encounter_ledger.samurai_kiai_bonus().is_some()
            || d.class_play.combat.tactics.next_lucky_attack.is_some()
            || d.class_play.combat.tactics.sudden_strike.is_some()
            || d.class_play.combat.tactics.rogue_sneak_attack.is_some()
            || d.class_play.combat.tactics.skirmish_strike.is_some()
        {
            return Err(EngineError::rule_failure(
                "Resolve or clear pending native next-attack declarations before importing an externally resolved throw; quantity recording cannot decide their effects",
            ));
        }
        let ammunition = d
            .class_play
            .martial_stealth
            .shuriken_stocks
            .get(stock)
            .or_missing("Register shuriken stock first")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available()
            || !snapshot
                .equipment
                .iter()
                .any(|item| item.id == ammunition.equipment)
            || crate::druid_actions::equipment_is_melded(d, &ammunition.equipment)
        {
            return Err(EngineError::rule_failure(
                "The recorded stock must still refer to actual accessible owned equipment",
            ));
        }
        let target = event.target.clone();
        let identity = event.event.clone();
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        state
            .martial_stealth
            .shuriken_stocks
            .get_mut(stock)
            .or_missing("Shuriken stock unavailable")?
            .record_throw(event)?;
        crate::object_sunder::note_attack_roll(&mut state, &mut ledger);
        crate::combat::note_confusion_attack(d, &mut state, "self", &target);
        let mut facts = vec![format!(
            "External throw {identity} recorded once in stock {stock}; one projectile spent. Attack/action/damage remain the supplied external event and are not replayed."
        )];
        crate::warlock_skill_invocations::break_walk_unseen(&mut state, &mut facts);
        let mut play = finish_play(state, true, facts)?;
        play.ledger = Some(ledger);
        Ok(play)
    }

    pub fn recover_shuriken_miss(
        &self,
        d: &CharacterDraft,
        stock: &str,
        event: &str,
        reachable: bool,
        opportunities_resolved: bool,
        source: &str,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::painful_strike::require_lacerate_free_hand(&d.class_play)?;
        if !reachable || !opportunities_resolved {
            return Err(EngineError::rule_failure(
                "Reach the surviving projectile and resolve retrieval's actual opportunity attacks before picking it up",
            ));
        }
        let actor = registered_actor(&d.class_play, "self", "Register the retrieving character")?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure(
                "A living conscious character is required to retrieve the projectile",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .martial_stealth
            .shuriken_stocks
            .get_mut(stock)
            .or_missing("No such shuriken stock")?
            .recover_miss(event, source)?;
        crate::reactive_actions::spend_move_action(&mut state, &d.encounter_ledger)?;
        finish_play(
            state,
            true,
            vec![format!(
                "Surviving missed shuriken {event} returned once to stock {stock}; one move action spent. Movement and opportunity attacks were resolved separately."
            )],
        )
    }

    fn native_throws_progression(&self, d: &CharacterDraft) -> EngineResult<(i32, u32)> {
        let snapshot = self.evaluate(d);
        let level = d.level_in_class("Ninja");
        if !snapshot.is_available()
            || snapshot.stats.get("DEX").copied().unwrap_or(0) < 13
            || level < 7
            || crate::ninja::acrobatics(d) == 0
            || !snapshot
                .choice_bindings
                .get("weapon_focus")
                .is_some_and(|choices| {
                    choices
                        .iter()
                        .any(|choice| choice.trim().eq_ignore_ascii_case("shuriken"))
                })
            || ![
                "Point Blank Shot",
                "Precise Shot",
                "Rapid Shot",
                "Weapon Focus",
                "Flurry of Throws (Dragon 344)",
            ]
            .iter()
            .all(|name| has_pack_feat(self, d, name))
        {
            return Err(EngineError::rule_failure(
                "Flurry of Throws requires actual Dexterity 13, its selected feats, resolved shuriken Weapon Focus, Ninja Acrobatics and four native Sudden Strike dice",
            ));
        }
        Ok((snapshot.base_attack_bonus, 1 + (level.min(20) - 1) / 2))
    }

    /// Read-only planning, not an attack or an action/resource commitment.
    pub fn plan_flurry_of_throws(
        &self,
        d: &CharacterDraft,
        sacrificed: u32,
        reading: pcgen_core::ambush::ThrowsPenaltyReading,
        targets: &[pcgen_core::tactics::NinjaSuddenStrike],
        source: &str,
    ) -> EngineResult<pcgen_core::ambush::ThrowsAttackPlan> {
        let (bab, count) = self.native_throws_progression(d)?;
        if validate_source_text(source, 4000, "invalid source").is_err()
            || targets.len() != sacrificed as usize
        {
            return Err(EngineError::invalid_input(
                "Supply one distinct actual target per extra feat attack and a source for the selected penalty interpretation",
            ));
        }
        let slots = pcgen_core::ambush::flurry_of_throws_schedule(bab, count, sacrificed, reading)?;
        let origin = registered_actor(&d.class_play, "self", "Register the actual thrower")?;
        if origin.dead || origin.unconscious {
            return Err(EngineError::rule_failure(
                "The thrower must be alive and conscious",
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut precision_packets = Vec::with_capacity(targets.len());
        for facts in targets {
            if !seen.insert(facts.target.clone())
                || crate::ninja::ranged_sudden_strike_damage(d, facts)? <= 0
            {
                return Err(EngineError::rule_failure(
                    "Extra Flurry of Throws attacks require distinct targets qualified for actual ranged Sudden Strike within thirty feet; melee feint alone does not qualify",
                ));
            }
            precision_packets.push(pcgen_core::ambush::throws_precision_packet(
                &facts.target,
                &facts.dice,
                sacrificed,
            )?);
        }
        Ok(pcgen_core::ambush::ThrowsAttackPlan {
            slots,
            extra_targets: targets.to_vec(),
            precision_packets,
            sacrificed,
            penalty_reading: reading,
            source: source.trim().into(),
        })
    }

    /// Recompute one planned extra attack against its current scene. Never
    /// trust a serialized plan's cached precision amount or prior eligibility.
    pub fn recheck_flurry_of_throws_packet(
        &self,
        d: &CharacterDraft,
        plan: &pcgen_core::ambush::ThrowsAttackPlan,
        index: usize,
    ) -> EngineResult<pcgen_core::ambush::ThrowsPrecisionPacket> {
        let (bab, count) = self.native_throws_progression(d)?;
        let expected = pcgen_core::ambush::flurry_of_throws_schedule(
            bab,
            count,
            plan.sacrificed,
            plan.penalty_reading,
        )?;
        let distinct = plan
            .extra_targets
            .iter()
            .map(|facts| facts.target.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        if plan.slots != expected
            || plan.extra_targets.len() != plan.sacrificed as usize
            || distinct.len() != plan.extra_targets.len()
            || validate_source_text(&plan.source, 4000, "invalid source").is_err()
        {
            return Err(EngineError::rule_failure(
                "Renew the sourced Flurry of Throws plan after progression changes; duplicate targets or altered attack slots do not authorize an attack",
            ));
        }
        let target = plan
            .extra_targets
            .get(index)
            .or_input("No extra attack at this plan index")?;
        if crate::ninja::ranged_sudden_strike_damage(d, target)? <= 0 {
            return Err(EngineError::rule_failure(
                "This extra target no longer qualifies for actual ranged Sudden Strike",
            ));
        }
        Ok(pcgen_core::ambush::throws_precision_packet(
            &target.target,
            &target.dice,
            plan.sacrificed,
        )?)
    }

    pub fn burning_link_available(&self, d: &CharacterDraft) -> bool {
        native_precision_dice(d) >= 3
            && d.skills.iter().any(|(name, ranks)| {
                name.eq_ignore_ascii_case("Knowledge (arcana)") && *ranks >= 1.0
            })
            && d.skills.iter().any(|(name, ranks)| {
                name.eq_ignore_ascii_case("Knowledge (nature)") && *ranks >= 1.0
            })
            && has_dragon344_feat(self, d, "burning_link_(dragon_344)")
    }

    pub fn queue_burning_link(
        &self,
        d: &CharacterDraft,
        attack: pcgen_core::ambush::BurningLinkAttack,
        before_roll: bool,
    ) -> EngineResult<PlayResult> {
        if !self.burning_link_available(d)
            || !before_roll
            || d.class_play.martial_stealth.burning_link_attack.is_some()
            || attack.target == "self"
            || attack.declared != d.class_play.scene.encounter.seconds
            || validate_source_text(&attack.source, 4000, "invalid source").is_err()
            || attack
                .massive_roll
                .is_some_and(|die| validate_d20(die, "invalid d20").is_err())
        {
            return Err(EngineError::rule_failure(
                "Acquire Burning Link and declare one sourced original target, directed connection and qualified precision pool before the attack roll",
            ));
        }
        let recipient = self.burning_link_recipient(d, &attack.connection, &attack.target)?;
        if !d.class_play.scene.health.contains_key(&recipient) {
            return Err(EngineError::missing_evidence(
                "Register linked-recipient actual HP before transferring damage",
            ));
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.burning_link_attack = Some(attack);
        finish_play(
            state,
            true,
            vec![
                "Burning Link declared for the next native melee attempt; miss or another target consumes it. Only the selected pool's remaining precision damage transfers after its separate two-die payment."
                    .into(),
            ],
        )
    }

    pub fn clear_burning_link(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.martial_stealth.burning_link_attack = None;
        finish_play(
            state,
            true,
            vec![
                "Unused Burning Link declaration cleared; connection and past damage records retained."
                    .into(),
            ],
        )
    }

    pub(crate) fn burning_link_packet(
        &self,
        d: &CharacterDraft,
        attack: &pcgen_core::ambush::BurningLinkAttack,
        target: &str,
        dice: &[u32],
        qualified: i64,
    ) -> EngineResult<Option<(String, [u32; 2], i64)>> {
        if attack.target != target || qualified <= 0 {
            return Ok(None);
        }
        if !self.burning_link_available(d) {
            return Err(EngineError::rule_failure(
                "Burning Link requires its current feat prerequisites, two distinct remaining dice and a retained precision die",
            ));
        }
        let payment = AmbushDiceCost::standard_ambush(2)?.pay_from_remaining(
            dice,
            "Burning Link requires its current feat prerequisites, two distinct remaining dice and a retained precision die",
        )?;
        let recipient = self.burning_link_recipient(d, &attack.connection, target)?;
        let remaining = qualified
            .checked_sub(payment.forgone_damage)
            .filter(|amount| *amount > 0)
            .or_rule("No actual precision damage remains to transfer")?;
        Ok(Some((
            recipient,
            [payment.forgone_dice[0], payment.forgone_dice[1]],
            remaining,
        )))
    }

    pub(crate) fn apply_burning_link_packet(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        packet: BurningLinkPacket<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let BurningLinkPacket {
            attack,
            recipient,
            dice,
            precision,
            traits,
            nonlethal,
        } = packet;
        let rules = self.encounter_physical_reductions(d, recipient)?;
        let mut amount = crate::combat::physical_after_dr(&rules, traits, precision, facts);
        if nonlethal
            && crate::combat::immune(
                state,
                recipient,
                pcgen_core::class_play::BodyImmunity::NonlethalDamage,
            )
        {
            amount = 0;
        }
        if amount > 0 {
            if nonlethal {
                let nonlethal_amt = u32::try_from(amount)
                    .map_err(|_| EngineError::overflow("Transferred nonlethal damage overflow"))?;
                crate::encounter_health::apply_nonlethal_damage(
                    state,
                    recipient,
                    nonlethal_amt,
                    "Burning Link",
                    facts,
                )?;
            } else {
                let mut context = d.clone();
                context.class_play = state.clone();
                let fort = self.effective_save_bonus(
                    &context,
                    recipient,
                    pcgen_core::magic::SaveKind::Fortitude,
                )?;
                crate::encounter_health::apply_damage(
                    self,
                    &context,
                    state,
                    crate::encounter_health::DamagePacket {
                        target: recipient,
                        damage: amount,
                        massive: attack.massive_roll,
                        fort,
                    },
                    facts,
                )?;
            }
        }
        state
            .martial_stealth
            .burning_link_outcomes
            .push(pcgen_core::ambush::BurningLinkOutcome {
                attack: attack.clone(),
                recipient: recipient.into(),
                seconds: state.scene.encounter.seconds,
                forgone_dice: dice,
                transferred_precision: precision,
                applied_damage: amount,
                nonlethal,
            });
        facts.push(format!(
            "Burning Link redirects only {precision} remaining precision damage to {recipient}, applying {amount} after its own DR/immunity; paid dice {dice:?}. No weapon base, Strength, poison or mantle energy packet is duplicated."
        ));
        Ok(())
    }

    pub fn record_burning_link_connection(
        &self,
        d: &CharacterDraft,
        req: BurningLinkConnectionRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let BurningLinkConnectionRequest {
            id,
            master,
            recipient,
            class_id,
            class_level,
            benefit,
            evidence,
            actual_class_grant,
        } = req;
        let owner = registered_actor(
            &d.class_play,
            master,
            "Register the actual class-link master",
        )?;
        let linked = registered_actor(
            &d.class_play,
            recipient,
            "Register the actual class-linked recipient",
        )?;
        if master == "self" && d.level_in_class(class_id) != class_level {
            return Err(EngineError::rule_failure(
                "Self's class connection level must match actual native class levels",
            ));
        }
        if master == "self"
            && class_id.eq_ignore_ascii_case("Hexblade")
            && d.class_play
                .companions
                .hexblade_familiar_binding
                .as_ref()
                .is_some_and(|binding| {
                    binding.actor == recipient
                        && (binding.retired || binding.death_pending.is_some())
                })
        {
            return Err(EngineError::rule_failure(
                "Resolve the native familiar's recorded death/loss and actual restored service before recording a renewed Hexblade connection",
            ));
        }
        if d.class_play
            .companions
            .familiar_growth_bindings
            .get(recipient)
            .is_some_and(|binding| binding.master != master)
            || d.class_play
                .companions
                .ordinary_familiar_health
                .get(recipient)
                .is_some_and(|binding| binding.master != master)
        {
            return Err(EngineError::rule_failure(
                "The proposed class-link master contradicts the recipient's native familiar owner",
            ));
        }
        if !actual_class_grant
            || master == recipient
            || owner.dead
            || linked.dead
            || validate_source_text(id, 200, "invalid id").is_err()
            || validate_source_text(class_id, 200, "invalid class_id").is_err()
            || class_level == 0
            || class_level > 1000
            || validate_source_text(evidence, 4000, "invalid evidence").is_err()
            || d.class_play
                .martial_stealth
                .burning_link_connections
                .iter()
                .any(|link| {
                    link.id == id
                        || (link.master == master
                            && link.recipient == recipient
                            && link.class_id.eq_ignore_ascii_case(class_id.trim())
                            && link.ended.is_none())
                })
        {
            return Err(EngineError::rule_failure(
                "Record one unique actual directed class-level connection granting the recipient HD, HP or abilities, with original source evidence; an ally or companion name alone is insufficient",
            ));
        }
        let mut state = d.class_play.clone();
        let native_familiar_level = state
            .companions
            .familiar_growth_bindings
            .get(recipient)
            .filter(|binding| binding.master == master)
            .map(|binding| binding.effective_level);
        let native_health_master = state
            .companions
            .ordinary_familiar_health
            .get(recipient)
            .filter(|binding| binding.master == master)
            .map(|binding| binding.master.clone());
        let native_hexblade_ritual = state
            .companions
            .hexblade_familiar_binding
            .as_ref()
            .filter(|binding| {
                master == "self"
                    && class_id.eq_ignore_ascii_case("Hexblade")
                    && binding.actor == recipient
                    && !binding.retired
                    && binding.death_pending.is_none()
            })
            .map(|binding| binding.ritual_index);
        let native_companion_species = if master == "self"
            && (class_id.eq_ignore_ascii_case("Druid") || class_id.eq_ignore_ascii_case("Ranger"))
            && self.bound_companion_growth(d, recipient)?.is_some()
        {
            d.animal_companion
                .as_ref()
                .map(|selection| selection.species.clone())
        } else {
            None
        };
        let native_companion_level = native_companion_species
            .as_ref()
            .map(|_| crate::animal_companion::companion_master_level(d));
        let native_mount_source = state
            .companions
            .paladin_mount
            .as_ref()
            .filter(|mount| {
                master == "self"
                    && class_id.eq_ignore_ascii_case("Paladin")
                    && mount.actor_id == recipient
            })
            .map(|mount| mount.source.clone());
        state.martial_stealth.burning_link_connections.push(
            pcgen_core::ambush::BurningLinkConnection {
                native_familiar_level,
                native_health_master,
                native_hexblade_ritual,
                native_companion_species,
                native_companion_level,
                native_mount_source,
                id: id.into(),
                master: master.into(),
                recipient: recipient.into(),
                class_id: class_id.trim().into(),
                class_level,
                benefit,
                master_body: owner.body,
                master_type: owner.creature_type.clone(),
                recipient_body: linked.body,
                recipient_type: linked.creature_type.clone(),
                started: state.scene.encounter.seconds,
                ended: None,
                source: evidence.trim().into(),
            },
        );
        finish_play(
            state,
            true,
            vec![format!(
                "Burning Link connection {id}: {master} -> {recipient}, {class_id} {class_level}, benefit {benefit:?}. This records actual grant evidence, not an attack, damage, summon or new companion. Source: {evidence}"
            )],
        )
    }

    pub fn end_burning_link_connection(
        &self,
        d: &CharacterDraft,
        id: &str,
        evidence: &str,
    ) -> EngineResult<PlayResult> {
        let trimmed = validate_source_text(
            evidence,
            4000,
            "Record the actual class connection termination source",
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let link = state
            .martial_stealth
            .burning_link_connections
            .iter_mut()
            .find(|link| link.id == id && link.ended.is_none())
            .or_missing("No active class connection with this identity")?;
        link.ended = Some(now);
        link.source.push_str(&format!("; ended: {trimmed}"));
        finish_play(
            state,
            true,
            vec![format!(
                "Class connection {id} ended without erasing its original provenance or replaying past damage."
            )],
        )
    }

    pub fn burning_link_recipient(
        &self,
        d: &CharacterDraft,
        id: &str,
        master: &str,
    ) -> EngineResult<String> {
        let link = d
            .class_play
            .martial_stealth
            .burning_link_connections
            .iter()
            .find(|link| {
                link.id == id
                    && link.master == master
                    && link.ended.is_none()
                    && link.started <= d.class_play.scene.encounter.seconds
            })
            .or_missing("No current directed class connection for the attacked master")?;
        let owner = registered_actor(&d.class_play, master, "Class-link master missing")?;
        let recipient = registered_actor(
            &d.class_play,
            &link.recipient,
            "Class-linked recipient missing",
        )?;
        if master == "self"
            && link.class_id.eq_ignore_ascii_case("Hexblade")
            && d.class_play
                .companions
                .hexblade_familiar_binding
                .as_ref()
                .is_some_and(|binding| {
                    binding.actor == link.recipient
                        && (binding.retired || binding.death_pending.is_some())
                })
        {
            return Err(EngineError::rule_failure(
                "The actual native Hexblade familiar is retired or still awaiting death/loss reconciliation",
            ));
        }
        if let Some(species) = link.native_companion_species.as_ref() {
            if !d.animal_companion.as_ref().is_some_and(|selection| {
                selection.actor_id.as_deref() == Some(link.recipient.as_str())
                    && &selection.species == species
            }) || self.bound_companion_growth(d, &link.recipient)?.is_none()
                || link.native_companion_level
                    != Some(crate::animal_companion::companion_master_level(d))
            {
                return Err(EngineError::rule_failure(
                    "The captured native animal companion relationship or effective master level changed; record its actual connection transition",
                ));
            }
        }
        if link.native_mount_source.as_ref().is_some_and(|source| {
            !d.class_play
                .companions
                .paladin_mount
                .as_ref()
                .is_some_and(|mount| mount.actor_id == link.recipient && &mount.source == source)
        }) {
            return Err(EngineError::rule_failure(
                "The captured native special mount binding changed; record its actual connection transition",
            ));
        }
        if d.class_play
            .companions
            .familiar_growth_bindings
            .get(&link.recipient)
            .is_some_and(|binding| binding.master != master)
            || link.native_familiar_level.is_some_and(|level| {
                !d.class_play
                    .companions
                    .familiar_growth_bindings
                    .get(&link.recipient)
                    .is_some_and(|binding| {
                        binding.master == master && binding.effective_level == level
                    })
            })
            || link.native_health_master.as_ref().is_some_and(|owner| {
                !d.class_play
                    .companions
                    .ordinary_familiar_health
                    .get(&link.recipient)
                    .is_some_and(|binding| &binding.master == owner)
            })
            || link.native_hexblade_ritual.is_some_and(|ritual| {
                !d.class_play
                    .companions
                    .hexblade_familiar_binding
                    .as_ref()
                    .is_some_and(|binding| {
                        binding.ritual_index == ritual
                            && binding.actor == link.recipient
                            && !binding.retired
                            && binding.death_pending.is_none()
                    })
            })
        {
            return Err(EngineError::rule_failure(
                "The captured native familiar relationship ended, changed master or changed growth source; record its actual class-link transition before damage transfer",
            ));
        }
        if owner.dead
            || recipient.dead
            || owner.body != link.master_body
            || owner.creature_type != link.master_type
            || recipient.body != link.recipient_body
            || recipient.creature_type != link.recipient_type
            || (master == "self" && d.level_in_class(&link.class_id) != link.class_level)
        {
            return Err(EngineError::rule_failure(
                "Class connection no longer describes actual living actors/body/type/level; record its source transition first",
            ));
        }
        if crate::combat::immune(
            &d.class_play,
            &link.recipient,
            pcgen_core::class_play::BodyImmunity::CriticalHits,
        ) || crate::spirit_form::incorporeal(&d.class_play, &link.recipient)
        {
            return Err(EngineError::rule_failure(
                "The linked creature's precision-immune body prevents Burning Link",
            ));
        }
        Ok(link.recipient.clone())
    }

    pub fn eldritch_erosion_available(&self, d: &CharacterDraft) -> bool {
        native_precision_dice(d) >= 3
            && has_dragon344_feat(self, d, "eldritch_erosion_(dragon_344)")
    }

    pub fn queue_eldritch_erosion_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        declared_before_attack_roll: bool,
    ) -> EngineResult<PlayResult> {
        self.queue_eldritch_erosion_attack_with_pool(
            d,
            target,
            AmbushPrecisionPool::SneakAttack,
            source,
            declared_before_attack_roll,
        )
    }

    pub fn queue_eldritch_erosion_attack_with_pool(
        &self,
        d: &CharacterDraft,
        target: &str,
        precision: AmbushPrecisionPool,
        source: &str,
        declared_before_attack_roll: bool,
    ) -> EngineResult<PlayResult> {
        if !self.eldritch_erosion_available(d) {
            return Err(EngineError::rule_failure(
                "Acquire Eldritch Erosion (Dragon 344) with a supported precision-damage prerequisite of at least +3d6",
            ));
        }
        if !declared_before_attack_roll
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::invalid_input(
                "Declare Dragon 344 Eldritch Erosion before making the actual attack roll and record the declaration source",
            ));
        }
        if d.class_play
            .martial_stealth
            .eldritch_erosion_attack
            .is_some()
        {
            return Err(EngineError::rule_failure(
                "Resolve or clear the previous Eldritch Erosion declaration",
            ));
        }
        if target == "self" {
            return Err(EngineError::invalid_input(
                "Select another creature for the native ambush attack",
            ));
        }
        validate_ambush_queue_budget(
            self,
            d,
            target,
            precision,
            AmbushDiceCost::standard_ambush(2)?,
            "Eldritch Erosion must retain one die after its two-die cost and all other declared costs in the selected precision pool",
        )?;
        require_no_sr_theft_overlap(&d.class_play, target)?;
        if d.class_play
            .combat
            .tactics
            .steal_sr_attack
            .as_ref()
            .is_some_and(|attack| attack.target == target)
        {
            return Err(EngineError::rule_failure(
                "Eldritch Erosion cannot share this attack with queued SR theft until their source-specific floor ordering is implemented",
            ));
        }
        self.encounter_spell_defenses(d, target)?;
        let mut state = d.class_play.clone();
        state.martial_stealth.eldritch_erosion_attack = Some(EldritchErosionAttack {
            target: target.into(),
            precision,
            declared: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        finish_play(
            state,
            true,
            vec![format!(
                "Dragon 344 Eldritch Erosion declared before the attack roll against {target}, paying from {precision:?}. On a qualified hit it sacrifices two distinct remaining d6 in that pool and must leave at least one. No separate action or saving throw is added. The next native melee attack consumes this declaration on a miss, an ineligible hit or a different target; source: {source}."
            )],
        )
    }

    pub fn clear_eldritch_erosion_attack(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.martial_stealth.eldritch_erosion_attack = None;
        finish_play(
            state,
            true,
            vec![
                "Pending Dragon 344 Eldritch Erosion declaration cleared; no attack, damage or resistance effect is created."
                    .into(),
            ],
        )
    }

    /// Called only after the native attack hits. The caller removes the queued
    /// declaration before hit/miss resolution and passes the actual remaining
    /// selected precision dice after theft and other substitutions. Return the damage
    /// represented by the first two dice; every positive return costs two dice.
    pub(crate) fn resolve_eldritch_erosion(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        declaration: &EldritchErosionAttack,
        ctx: AmbushPrecisionContext<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        if !ambush_hit_eligible(&declaration.target, &d.class_play, ctx) {
            return Ok(0);
        }
        let target = ctx.target;
        if declaration.declared > state.scene.encounter.seconds {
            return Err(EngineError::rule_failure(
                "Eldritch Erosion declaration cannot originate after this attack",
            ));
        }
        if !self.eldritch_erosion_available(d) {
            return Err(EngineError::rule_failure(
                "The acquired Dragon 344 feat and supported precision-damage prerequisite must still be available at the hit",
            ));
        }
        let payment = AmbushDiceCost::standard_ambush(2)?.pay_from_remaining(
            ctx.remaining_dice,
            "Eldritch Erosion needs two distinct remaining d6 in the chosen precision pool and at least one extra die left after all substitutions",
        )?;
        require_no_sr_theft_overlap(state, target)?;
        let dice = [payment.forgone_dice[0], payment.forgone_dice[1]];
        let damage = payment.forgone_damage;
        let mut context = d.clone();
        context.class_play = state.clone();
        let current = self
            .encounter_spell_defenses(&context, target)?
            .spell_resistance;
        if current == 0 {
            facts.push(format!(
                "Dragon 344 Eldritch Erosion sacrifices two {:?} dice ({damage} damage) but {target} has no current numeric SR to reduce. No SR is granted or deferred debuff created; at least one extra die remains.",
                declaration.precision
            ));
            return Ok(damage);
        }
        let expires = checked_expiry(
            state.scene.encounter.seconds,
            60,
            "Eldritch Erosion duration overflow",
        )?;
        let refreshed = active(state, target);
        state.martial_stealth.eldritch_erosion_effects.insert(
            target.into(),
            EldritchErosionEffect {
                precision: declaration.precision,
                started: state.scene.encounter.seconds,
                expires,
                source: declaration.source.clone(),
                forgone_dice: dice,
            },
        );
        facts.push(format!(
            "Dragon 344 Eldritch Erosion sacrifices two {:?} dice ({damage} damage): {target}'s numeric SR is reduced by five, minimum one, until second {expires}. Existing application refreshed: {refreshed}; reductions do not stack. At least one extra damage die remains. No save, SR check or additional action is imposed; source: {}.",
            declaration.precision, declaration.source
        ));
        Ok(damage)
    }
}
