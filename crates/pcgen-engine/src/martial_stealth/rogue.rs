//! Rogue delayed enchantment defenses and PF1 Unchained Rogue *Finesse Training*
//! multi-modal delivery-scoped DEX-to-damage evaluation.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::weapon_modes::{AttackDelivery, WeaponSpec};
use pcgen_engine_core::wield_eval::{
    evaluate_weapon_modes, FeatureDeliveryScope, MultiModalWeaponEvaluation, StatReplacementRule,
    WeaponEvalContext,
};
use serde::{Deserialize, Serialize};

/// Construct a PF1 Unchained Rogue *Finesse Training* rule strictly scoped to
/// `AttackDelivery::Melee` so DEX-to-damage NEVER leaks onto `AttackDelivery::Thrown`.
pub fn finesse_training_rule(trained_weapon_id: impl Into<String>) -> StatReplacementRule {
    StatReplacementRule {
        source: "Unchained Rogue: Finesse Training".to_string(),
        weapon_id_filter: Some(trained_weapon_id.into()),
        scope: FeatureDeliveryScope::OnlyDelivery(AttackDelivery::Melee),
        replaces_attack: false,
        replaces_damage: true,
        ability: "DEX".to_string(),
    }
}

/// Construct *Desna's Shooting Star* (*Way of the Shooting Star*) scoped across
/// `AnyWeaponDelivery`, applying CHA to both melee and thrown Starknife attacks.
pub fn way_of_shooting_star_rule() -> StatReplacementRule {
    StatReplacementRule {
        source: "Divine Fighting Technique: Way of the Shooting Star".to_string(),
        weapon_id_filter: Some("starknife".to_string()),
        scope: FeatureDeliveryScope::AnyWeaponDelivery,
        replaces_attack: true,
        replaces_damage: true,
        ability: "CHA".to_string(),
    }
}

/// Multi-modal evaluation summary for an Unchained Rogue's *Finesse Training* weapon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RogueFinesseTrainingEvaluation {
    pub evaluation: MultiModalWeaponEvaluation,
    pub melee_attack_ability: Option<String>,
    pub melee_damage_ability: Option<String>,
    pub melee_damage_bonus: Option<i32>,
    pub thrown_attack_ability: Option<String>,
    pub thrown_damage_ability: Option<String>,
    pub thrown_damage_bonus: Option<i32>,
}

/// Evaluate `weapon` with Unchained Rogue *Finesse Training* applied for `trained_weapons`.
///
/// Guarantees that DEX-to-damage applies ONLY to `AttackDelivery::Melee` and NEVER leaks
/// onto `AttackDelivery::Thrown` (even on a dual-mode Dagger or Starknife!).
pub fn evaluate_rogue_finesse_training(
    weapon: &WeaponSpec,
    base_ctx: &WeaponEvalContext,
    trained_weapons: &[String],
) -> RogueFinesseTrainingEvaluation {
    let mut ctx = base_ctx.clone();
    ctx.has_weapon_finesse = true;
    for trained in trained_weapons {
        ctx.stat_replacements.push(finesse_training_rule(trained));
    }
    let evaluation = evaluate_weapon_modes(weapon, &ctx);
    let melee = evaluation.first_for_delivery(AttackDelivery::Melee);
    let thrown = evaluation.first_for_delivery(AttackDelivery::Thrown);
    RogueFinesseTrainingEvaluation {
        melee_attack_ability: melee.map(|m| m.attack_ability.clone()),
        melee_damage_ability: melee.map(|m| m.damage_ability.clone()),
        melee_damage_bonus: melee.map(|m| m.damage_ability_bonus),
        thrown_attack_ability: thrown.map(|m| m.attack_ability.clone()),
        thrown_damage_ability: thrown.map(|m| m.damage_ability.clone()),
        thrown_damage_bonus: thrown.map(|m| m.damage_ability_bonus),
        evaluation,
    }
}
pub(crate) fn require_slippery_retry_clock(
    state: &pcgen_core::class_play::ClassPlay,
    next: u64,
) -> Result<(), String> {
    if state
        .scene
        .actors
        .get("self")
        .is_some_and(|actor| !actor.dead)
        && state.martial_stealth.slippery_mind.values().any(|retry| {
            !retry.resolved
                && retry.due_seconds >= state.scene.encounter.seconds
                && next > retry.due_seconds
                && state.combat.combat_state.effects.values().any(|effect| {
                    effect.casting == retry.casting
                        && effect.target == "self"
                        && effect.expires > retry.due_seconds
                })
        })
    {
        return Err("Advance to the pending Slippery Mind one-round boundary, then resolve or explicitly forgo that optional save before advancing farther".into());
    }
    Ok(())
}
impl Engine {
    pub fn forgo_slippery_mind(&self, d: &CharacterDraft, key: &str) -> Result<PlayResult, String> {
        let retry = d
            .class_play
            .martial_stealth
            .slippery_mind
            .get(key)
            .filter(|retry| !retry.resolved)
            .ok_or("Select an unused Slippery Mind retry")?;
        let mut state = d.class_play.clone();
        for other in state
            .martial_stealth
            .slippery_mind
            .values_mut()
            .filter(|other| other.casting == retry.casting)
        {
            other.resolved = true;
        }
        crate::feature_resolution::finish(state,true,vec![format!("Slippery Mind {key} explicitly forgone; original one-round boundary {}, no die rolled, action charged or source effect replayed/removed. This optional chance cannot be banked or recreated by later clock advancement.",retry.due_seconds)])
    }
    pub fn require_trap_weapon_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.martial_stealth.trap_weapon_attacks
            != after.class_play.martial_stealth.trap_weapon_attacks
        {
            return Err("Use actual trap weapon attack resolution instead of rewriting retained attack evidence".into());
        }
        Ok(())
    }
    pub fn resolve_mechanical_trap_weapon_attack(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::rogue::TrapWeaponAttackRequest,
    ) -> Result<PlayResult, String> {
        use pcgen_core::rogue::TrapWeaponAttack;
        let trap = d
            .class_play
            .martial_stealth
            .traps
            .get(&r.trap)
            .ok_or("Register the actual trap before its attack")?;
        if trap.disabled || trap.magical {
            return Err("This path requires an enabled mechanical trap weapon attack; spell traps use their own native casting defenses".into());
        }
        if r.event.trim().is_empty()
            || r.event.len() > 200
            || r.source.trim().is_empty()
            || r.source.len() > 1000
            || !(1..=20).contains(&r.die)
            || !(-1000..=1000).contains(&r.attack_modifier)
            || !(-1000..=1000).contains(&r.baseline_ac)
            || d.class_play
                .martial_stealth
                .trap_weapon_attacks
                .contains_key(&r.event)
            || d.class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .contains_key(&r.event)
            || d.class_play
                .combat
                .tactics
                .deflected_attacks
                .contains(&r.event)
        {
            return Err("Supply a unique actual trap attack event, sourced AC excluding Trap Sense, bounded modifier/AC and d20".into());
        }
        let source = d
            .class_play
            .scene
            .actors
            .get(&r.source_actor)
            .ok_or("Register the actual trap launcher as a scene object")?;
        if r.source_actor == "self"
            || source.dead
            || source.body != pcgen_core::class_play::TargetBody::Object
        {
            return Err("A mechanical trap attack requires a separate intact scene-object source, not an invented creature attacker".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the actual defender")?;
        if actor.dead {
            return Err("This living-defense path does not resolve attacks on corpses".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, &r.source_actor, "self")?;
        if !r.traits.iter().any(|kind| {
            matches!(
                kind,
                pcgen_core::combat::WeaponTrait::Bludgeoning
                    | pcgen_core::combat::WeaponTrait::Piercing
                    | pcgen_core::combat::WeaponTrait::Slashing
            )
        }) {
            return Err("Identify the trap weapon's physical damage type".into());
        }
        let cannot_dodge = r.denied_dexterity
            || actor.unconscious
            || d.class_play
                .scene
                .protections
                .get("self")
                .is_some_and(|protection| protection.helpless)
            || [
                "unconscious",
                "helpless",
                "paralyzed",
                "stunned",
                "immobilized",
            ]
            .iter()
            .any(|condition| crate::combat::condition(&d.class_play, "self", condition));
        let bonus = if cannot_dodge {
            0
        } else {
            self.core_trap_sense_bonus(d)
        };
        let ac = r.baseline_ac.checked_add(bonus).ok_or("Trap AC overflow")?;
        let total = i32::try_from(r.die)
            .map_err(|_| "Attack die overflow")?
            .checked_add(r.attack_modifier)
            .ok_or("Trap attack overflow")?;
        if !(-1000..=1000).contains(&total) {
            return Err("The actual attack total exceeds native incoming-weapon bounds".into());
        }
        let hit = r.die == 20 || r.die != 1 && total >= ac;
        let mut result = if hit {
            self.record_incoming_weapon_hit(
                d,
                crate::mounted_combat::IncomingWeaponHitRequest {
                    id: &r.event,
                    attacker: &r.source_actor,
                    target: "self",
                    attack_total: total,
                    source: r.delivery,
                    traits: r.traits.clone(),
                },
            )?
        } else {
            crate::feature_resolution::finish(d.class_play.clone(), false, Vec::new())?
        };
        result
            .state
            .martial_stealth
            .traps
            .get_mut(&r.trap)
            .ok_or("Trap source disappeared")?
            .triggered = true;
        result.state.martial_stealth.trap_weapon_attacks.insert(
            r.event.clone(),
            TrapWeaponAttack {
                request: r.clone(),
                trap_snapshot: trap.clone(),
                seconds: d.class_play.scene.encounter.seconds,
                attack_total: total,
                trap_sense_dodge: bonus,
                armor_class: ac,
                hit,
            },
        );
        result.facts.push(format!("Mechanical trap {} actual attack {}: d20 {} {:+} = {total} vs sourced baseline AC {} + Trap Sense dodge {bonus} = {ac}; hit {hit}. Natural 1 misses and natural 20 hits. Source: {}. No damage was applied by this attack operation; a hit uses the same event identity in native incoming-weapon reaction/damage settlement. A miss creates no incoming hit. Critical confirmation and trap trigger geometry remain external.",r.trap,r.event,r.die,r.attack_modifier,r.baseline_ac,r.source));
        result.success = hit;
        Ok(result)
    }
    /// PHB/CAd Improved Uncanny Dodge; class stacking requires each source's
    /// Uncanny Dodge grant to have actually been acquired.
    pub fn core_uncanny_flanking(
        &self,
        d: &CharacterDraft,
        attacker_rogue_levels: u32,
    ) -> Result<PlayResult, String> {
        if attacker_rogue_levels > 1000 {
            return Err("Supply bounded attacking rogue levels".into());
        }
        let barbarian = d.level_in_class("Barbarian");
        let rogue = d.level_in_class("Rogue");
        let scout = d.level_in_class("Scout");
        let barbarian_grant = barbarian >= 2;
        let rogue_grant = rogue >= 4;
        let scout_grant = scout >= 2;
        let grants = u32::from(barbarian_grant) + u32::from(rogue_grant) + u32::from(scout_grant);
        let improved = barbarian >= 5 || rogue >= 8 || grants >= 2;
        let levels = (if barbarian_grant { barbarian } else { 0u32 })
            .checked_add(if rogue_grant { rogue } else { 0 })
            .and_then(|levels| levels.checked_add(if scout_grant { scout } else { 0 }))
            .ok_or("Uncanny Dodge level overflow")?;
        let minimum = levels.checked_add(4).ok_or("Flanking threshold overflow")?;
        let denied = improved && attacker_rogue_levels < minimum;
        crate::feature_resolution::finish(d.class_play.clone(),denied,vec![format!("PHB/CAd Improved Uncanny Dodge acquired {improved}; contributing class levels {levels}; attacker rogue levels {attacker_rogue_levels}; flanking denied by this feature {denied}. {}",if improved {format!("The rogue exception requires at least {minimum} rogue levels.")} else {"This feature imposes no flanking restriction.".into()}),
            "This query includes Barbarian, Rogue and Scout grants; it is not automatic attack resolution or blanket sneak-attack immunity. Dexterity denial can still independently permit sneak attack. Other sourcebooks' class grants, replacements and effective rogue-level features require separate source-specific integration.".into()])
    }

    /// Core I Trap Sense bonuses stack by class, not by combined class level.
    /// Other sourcebooks must add explicit class progressions separately.
    pub fn core_trap_sense_bonus(&self, d: &CharacterDraft) -> i32 {
        (d.level_in_class("Barbarian").min(20) / 3 + d.level_in_class("Rogue").min(20) / 3) as i32
    }

    pub fn trap_sense_defense(
        &self,
        d: &CharacterDraft,
        trap: &str,
        denied_dexterity: bool,
        reflex: Option<(u32, i32)>,
    ) -> Result<PlayResult, String> {
        let record = d
            .class_play
            .martial_stealth
            .traps
            .get(trap)
            .ok_or("Register the actual trap")?;
        if record.disabled {
            return Err("This trap is disabled".into());
        }
        let bonus = self.core_trap_sense_bonus(d);
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let cannot_dodge = denied_dexterity
            || actor.dead
            || actor.unconscious
            || d.class_play
                .scene
                .protections
                .get("self")
                .is_some_and(|protection| protection.helpless)
            || ["helpless", "paralyzed", "stunned", "immobilized"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition));
        let ac_bonus = if cannot_dodge { 0 } else { bonus };
        let mut facts=vec![format!("Trap {trap}: Core I Trap Sense dodge AC bonus +{ac_bonus} against this trap's attacks; Reflex bonus +{bonus} to avoid this trap. Add only to the corresponding defense, not to Search or Disable Device.")];
        let success = if let Some((roll, dc)) = reflex {
            if !(1..=20).contains(&roll) || !(0..=10000).contains(&dc) {
                return Err("Supply a Reflex d20 and bounded trap DC".into());
            }
            let total = self
                .effective_save_bonus(d, "self", pcgen_core::magic::SaveKind::Reflex)?
                .checked_add(bonus)
                .ok_or("Save bonus overflow")?;
            let saved = crate::feature_resolution::saving_throw_succeeds(
                d,
                "self",
                roll,
                total,
                i64::from(dc),
            );
            facts.push(format!("Trap Reflex {roll} + {total} vs DC {dc}; saved {saved}. Resolve the trap's actual consequences separately, including Evasion eligibility where appropriate."));
            saved
        } else {
            true
        };
        crate::feature_resolution::finish(d.class_play.clone(), success, facts)
    }

    pub fn queue_guardian_spirit_slippery_save(
        &self,
        d: &CharacterDraft,
        key: &str,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> Result<PlayResult, String> {
        let retry = d
            .class_play
            .martial_stealth
            .slippery_mind
            .get(key)
            .ok_or("Unknown Slippery Mind retry")?;
        if !self.has_guardian_spirit(d)
            || !immediate_confirmed
            || !(1..=20).contains(&reroll)
            || d.class_play
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0)
                >= 1
            || d.class_play.arcane.guardian_spirit_save.is_some()
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || retry.resolved
            || d.class_play.scene.encounter.seconds != retry.due_seconds
            || d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.dead)
            || !d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .any(|effect| {
                    effect.casting == retry.casting
                        && effect.target == "self"
                        && effect.expires > d.class_play.scene.encounter.seconds
                })
        {
            return Err("Guardian Spirit requires a due unused Slippery Mind save, an ongoing source, its feat and one available daily save reroll; confirm immediate timing".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available()
            || !crate::swashbuckler::slippery_mind(d, &snapshot.active_abilities)
        {
            return Err("Slippery Mind is not currently available".into());
        }
        let mut state = d.class_play.clone();
        state.arcane.guardian_spirit_save = Some(pcgen_core::magic::GuardianSpiritSave {
            kind: pcgen_core::magic::GuardianSpiritSaveKind::SlipperyMind,
            casting: crate::swashbuckler::slippery_lucky_source(key, retry),
            round: 0,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Guardian Spirit replacement {reroll} queued for Slippery Mind save {key}; this changes its die, not the number of retries")])
    }
    pub fn retry_slippery_mind(
        &self,
        d: &CharacterDraft,
        key: &str,
        roll: u32,
    ) -> Result<PlayResult, String> {
        self.retry_delayed_enchantment(d, key, roll, false, false)
    }
    pub fn retry_follow_guide(
        &self,
        d: &CharacterDraft,
        key: &str,
        roll: u32,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.retry_delayed_enchantment(d, key, roll, true, suppressed)
    }
    fn retry_delayed_enchantment(
        &self,
        d: &CharacterDraft,
        key: &str,
        roll: u32,
        guide: bool,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        if !(1..=20).contains(&roll) {
            return Err("Supply a d20 roll from 1 to 20".into());
        }
        let retries = if guide {
            &d.class_play.spirit.follow_guide_retries
        } else {
            &d.class_play.martial_stealth.slippery_mind
        };
        let retry = retries
            .get(key)
            .ok_or("Unknown delayed enchantment retry")?;
        if d.class_play.scene.encounter.seconds != retry.due_seconds {
            return Err("This delayed enchantment save resolves at its actual one-round-later event; earlier or historical retries require ordered event resolution".into());
        }
        if d.class_play
            .scene
            .actors
            .get("self")
            .is_none_or(|actor| actor.dead)
        {
            return Err("Slippery Mind requires a surviving self".into());
        }
        if retry.resolved || d.class_play.scene.encounter.seconds < retry.due_seconds {
            return Err("This retry is already used or not yet due".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if guide {
            if d.level_in_class("Spirit Shaman") < 5 || suppressed {
                return Err("Follow the Guide requires unsuppressed Spirit Shaman 5".into());
            }
            crate::spellthief::require_supernatural_use(d, "self")?;
        } else if !crate::swashbuckler::slippery_mind(d, &snapshot.active_abilities) {
            return Err("Slippery Mind is not active".into());
        }
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(&retry.casting)
            .ok_or("Original effect unavailable")?;
        if !self.pack().spells.values().any(|spell| {
            (spell.name.eq_ignore_ascii_case(&cast.spell)
                || spell.id.eq_ignore_ascii_case(&cast.spell))
                && spell.school.eq_ignore_ascii_case("Enchantment")
        }) {
            return Err("Slippery Mind requires an Enchantment source; it is not a general second saving throw".into());
        }
        let active = d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .any(|effect| {
                effect.casting == retry.casting
                    && effect.target == "self"
                    && effect.expires > d.class_play.scene.encounter.seconds
            });
        if !active {
            let mut state = d.class_play.clone();
            let retries = if guide {
                &mut state.spirit.follow_guide_retries
            } else {
                &mut state.martial_stealth.slippery_mind
            };
            for other in retries
                .values_mut()
                .filter(|other| other.casting == retry.casting)
            {
                other.resolved = true;
            }
            return crate::feature_resolution::finish(state,true,vec!["The source's ongoing self condition has already ended; close the unused delayed enchantment retry without a new save or effect rollback.".into()]);
        }
        let adj = self.spell_save_adjustments(d, "self", cast, retry.save)?;
        let source = crate::spell_saves::spell_source_actor(cast);
        let crate::spell_saves::SpellSaveAdjustments {
            familiar_resistance,
            spirit_resistance,
            alignment_resistance,
            psychic_aura,
            courage,
            devotion,
            ..
        } = adj;
        let bonus = self
            .effective_save_bonus(d, "self", retry.save)?
            .checked_add(adj.over_save_bonus()?)
            .ok_or("Delayed save bonus overflow")?;
        let performance = self.countersong_save_total(d, "self", &cast.spell);
        let save_result = |die| {
            let success = crate::feature_resolution::saving_throw_succeeds(
                d,
                "self",
                die,
                bonus,
                i64::from(retry.dc),
            );
            success
                || performance.is_some_and(|total| {
                    total > i64::from(die) + i64::from(bonus) && total >= i64::from(retry.dc)
                })
        };
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let roll = if guide {
            roll
        } else {
            self.guardian_spirit_save_roll(
                d,
                &mut state,
                crate::class_features::GuardianSpiritSaveRoll {
                    kind: pcgen_core::magic::GuardianSpiritSaveKind::SlipperyMind,
                    casting: &crate::swashbuckler::slippery_lucky_source(key, retry),
                    round: 0,
                    original: roll,
                },
                &mut facts,
            )?
        };
        let roll = if guide {
            roll
        } else {
            crate::swashbuckler::lucky_save_roll(
                d,
                &mut state,
                &crate::swashbuckler::slippery_lucky_source(key, retry),
                retry.save,
                roll,
                save_result(roll),
                &mut facts,
            )?
        };
        let saved = save_result(roll);
        let retries = if guide {
            &mut state.spirit.follow_guide_retries
        } else {
            &mut state.martial_stealth.slippery_mind
        };
        for other in retries
            .values_mut()
            .filter(|other| other.casting == retry.casting)
        {
            other.resolved = true;
        }
        if saved {
            crate::spellthief_effect::end_source_target_effects(&mut state, &retry.casting, "self");
        }
        facts.push(format!("{}: final d20 {roll} + {bonus} vs original DC {}; saved: {saved}. Eligible Countersong total {performance:?}. This ability's one retry is spent. No action or source damage is replayed.",if guide {"Follow the Guide"} else {"Slippery Mind"},retry.dc));
        facts.push(format!("Delayed save source {source}: spirit resistance delta {spirit_resistance:+}, familiar resistance delta {familiar_resistance:+}, Law/Chaos resistance delta {alignment_resistance:+}, classified psychic aura {psychic_aura:+}; Courage/Devotion morale deltas {courage:+}/{devotion:+} use their maximum."));
        state
            .scene
            .cast_effects
            .get_mut(&retry.casting)
            .ok_or("Original delayed-save casting disappeared")?
            .resolved
            .insert(
                format!(
                    "{}:{key}",
                    if guide {
                        "follow-guide"
                    } else {
                        "slippery-mind"
                    }
                ),
                pcgen_core::class_play::DefenseOutcome {
                    resisted: false,
                    saved: Some(saved),
                    damage: None,
                    effect: if saved {
                        "negated".into()
                    } else {
                        "full".into()
                    },
                    facts: facts.clone(),
                },
            );
        crate::feature_resolution::finish(state, saved, facts)
    }
}

impl Engine {
    /// The GM supplies the secret die and the trap's published DCs. A triggered
    /// trap remains a pending hazard; its damage is resolved by its own action.
    pub fn resolve_trap_skill(
        &self,
        d: &CharacterDraft,
        id: &str,
        action: pcgen_core::rogue::TrapAction,
        roll: u32,
    ) -> Result<PlayResult, String> {
        self.resolve_trap_skill_with_take_ten(d, id, action, Some(roll), true)
    }
    pub fn resolve_trap_skill_with_take_ten(
        &self,
        d: &CharacterDraft,
        id: &str,
        action: pcgen_core::rogue::TrapAction,
        roll: Option<u32>,
        distracted: bool,
    ) -> Result<PlayResult, String> {
        self.trap_skill_context(d, id, action, roll, distracted, None)
    }
    pub fn resolve_trap_work(
        &self,
        d: &CharacterDraft,
        id: &str,
        action: pcgen_core::rogue::TrapAction,
        roll: Option<u32>,
        distracted: bool,
        work: &pcgen_core::rogue::TrapWork,
    ) -> Result<PlayResult, String> {
        use pcgen_core::rogue::{DeviceComplexity, TrapAction};
        crate::monk_actions::require_action_available(d)?;
        if !work.uninterrupted {
            return Err(
                "Confirm uninterrupted work; resolve intervening hazards and actions separately"
                    .into(),
            );
        }
        let count = if matches!(action, TrapAction::Search) {
            0
        } else {
            match work.complexity {
                DeviceComplexity::Simple => 0,
                DeviceComplexity::Tricky => 1,
                _ => 2,
            }
        };
        if work.time_dice.len() != count || work.time_dice.iter().any(|die| !(1..=4).contains(die))
        {
            return Err(format!(
                "Supply {count} individual work-duration d4 results"
            ));
        }
        let rounds = if count == 0 {
            1
        } else {
            work.time_dice.iter().sum::<u32>()
        };
        let mut working = d.clone();
        crate::reactive_actions::spend_full_round_action(&mut working.class_play)?;
        let elapsed = self.advance_ability_time(&working, rounds * 6)?;
        working.class_play = elapsed.state;
        let mut result =
            self.trap_skill_context(&working, id, action, roll, distracted, Some(work))?;
        result.facts.splice(0..0, elapsed.facts);
        result.facts.push(format!("Completed {rounds} full rounds of uninterrupted trap work; the initial full-round action was recorded and concentrating performances interrupted. Further actual own-turn boundaries and intervening hazards require explicit encounter handling."));
        Ok(result)
    }
    fn trap_skill_context(
        &self,
        d: &CharacterDraft,
        id: &str,
        action: pcgen_core::rogue::TrapAction,
        roll: Option<u32>,
        distracted: bool,
        work: Option<&pcgen_core::rogue::TrapWork>,
    ) -> Result<PlayResult, String> {
        use pcgen_core::rogue::TrapAction;
        crate::monk_actions::require_action_available(d)?;
        let effective = self.scout_freedom_context(d);
        let effective_state = effective
            .as_ref()
            .map(|draft| &draft.class_play)
            .unwrap_or(&d.class_play);
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self before trap work")?;
        if actor.dead
            || actor.unconscious
            || crate::combat::condition(effective_state, "self", "paralyzed")
        {
            return Err(
                "The character cannot perform trap work under the recorded conditions".into(),
            );
        }
        if roll.is_some_and(|roll| !(1..=20).contains(&roll)) {
            return Err("Supply a d20 roll from 1 to 20 or declare taking 10".into());
        }
        let trap = d
            .class_play
            .martial_stealth
            .traps
            .get(id)
            .ok_or("Unknown trap")?;
        let searching = matches!(action, TrapAction::Search);
        if !searching && !trap.discovered {
            return Err("Locate the trap before working on it".into());
        }
        if !searching && (!trap.disarmable || trap.disabled || trap.triggered) {
            return Err(
                "This trap cannot currently be disabled; resolve/reset a triggered trap first"
                    .into(),
            );
        }
        let skill = if searching {
            "Search"
        } else {
            "Disable Device"
        };
        if !searching
            && !d
                .skills
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case(skill) && *v >= 1.0)
        {
            return Err("Disable Device requires training".into());
        }
        let mut input = d.clone();
        if searching && !input.skills.keys().any(|k| k.eq_ignore_ascii_case(skill)) {
            input.skills.insert(skill.into(), 0.0);
        }
        let snapshot = self.evaluate(&input);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let trapfinding = d.level_in_class("Rogue") > 0
            || d.level_in_class("Scout") > 0
            || d.level_in_class("Ninja") > 0
            || d.level_in_class("Spellthief") > 0
                && !d
                    .spellthief_substitutions
                    .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
            || snapshot
                .active_abilities
                .iter()
                .any(|id| id == "trapfinding" || id.ends_with("_~_trapfinding"));
        let dc = (if searching {
            trap.search_dc
        } else {
            trap.disable_dc
        })
        .checked_add(
            if !searching && work.is_some_and(|work| work.leave_no_trace) {
                5
            } else {
                0
            },
        )
        .ok_or("Trap DC overflow")?;
        if !trapfinding && ((searching && dc > 20) || (!searching && trap.magical)) {
            return Err("Trapfinding is required for this task".into());
        }
        if matches!(action, TrapAction::Bypass) && !trapfinding {
            return Err("Bypassing the trap with the party requires Trapfinding".into());
        }
        let tool_delta = if searching {
            0
        } else if let Some(work) = work {
            if !(-2..=2).contains(&work.included_tool_modifier) {
                return Err(
                    "Supply the tool modifier already included in the skill total, from -2 to +2"
                        .into(),
                );
            }
            let modifier = match work.tools {
                pcgen_core::rogue::TrapTools::Improvised => -2,
                pcgen_core::rogue::TrapTools::Ordinary => 0,
                pcgen_core::rogue::TrapTools::Masterwork => 2,
            };
            modifier - work.included_tool_modifier
        } else {
            0
        };
        let total = self.skill_check_total(d, skill, roll, distracted)? + i64::from(tool_delta);
        let success = total >= i64::from(dc);
        let mut state = d.class_play.clone();
        let changed = state
            .martial_stealth
            .traps
            .get_mut(id)
            .ok_or("Unknown trap")?;
        let outcome = match action {
            TrapAction::Search => {
                if success {
                    changed.discovered = true;
                }
                if success {
                    "Trap located"
                } else {
                    "No trap located"
                }
            }
            TrapAction::Disable | TrapAction::Bypass => {
                if total >= i64::from(dc) + 10 && matches!(action, TrapAction::Bypass) {
                    changed.party_can_bypass = true;
                    "Party can bypass the still-active trap"
                } else if success {
                    changed.disabled = true;
                    "Trap disabled"
                } else if total <= i64::from(dc) - 5 {
                    changed.triggered = true;
                    "Trap triggered; resolve its effect before another attempt"
                } else {
                    "Attempt failed; retry is possible if failure is known"
                }
            }
        };
        crate::feature_resolution::finish(state,success,vec![format!("{outcome}: {skill} {total} vs DC {dc}; taking 10: {}; threatened/distracted: {distracted}. Skill Mastery bypasses stress only, not training or Trapfinding requirements. Resolve required search/work time separately.",roll.is_none())])
    }
    pub fn register_trap(
        &self,
        d: &CharacterDraft,
        id: &str,
        search_dc: u32,
        disable_dc: u32,
        magical: bool,
        disarmable: bool,
    ) -> Result<PlayResult, String> {
        if id.trim().is_empty()
            || id.len() > 100
            || d.class_play.martial_stealth.traps.contains_key(id)
        {
            return Err("Supply a new trap identifier".into());
        }
        let mut state = d.class_play.clone();
        state.martial_stealth.traps.insert(
            id.into(),
            pcgen_core::rogue::TrapRecord {
                search_dc,
                disable_dc,
                magical,
                disarmable,
                discovered: false,
                disabled: false,
                party_can_bypass: false,
                triggered: false,
            },
        );
        crate::feature_resolution::finish(
            state,
            true,
            vec![
                "Trap recorded. Use published DCs; magical traps normally use 25 + spell level."
                    .into(),
            ],
        )
    }
}

impl Engine {
    /// Resolve an incoming blow before it is applied to HP. Do not use this
    /// after another damage action has already deducted the same hit.
    pub fn defensive_roll(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::rogue::DefensiveRollRequest,
    ) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        let (damage, saved) = self.defensive_roll_damage(d, r, &mut state, &mut facts)?;
        let fort = self.effective_save_bonus(d, "self", pcgen_core::magic::SaveKind::Fortitude)?;
        crate::encounter_health::apply_damage(
            self,
            d,
            &mut state,
            crate::encounter_health::DamagePacket {
                target: "self",
                damage,
                massive: r.massive_damage_roll,
                fort,
            },
            &mut facts,
        )?;
        crate::feature_resolution::finish(state, saved, facts)
    }
    pub(crate) fn defensive_roll_damage(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::rogue::DefensiveRollRequest,
        state: &mut pcgen_core::class_play::ClassPlay,
        facts: &mut Vec<String>,
    ) -> Result<(i64, bool), String> {
        use pcgen_core::{magic::SaveKind, rogue::IncomingDamageSource};
        let freedom_context = self.scout_freedom_context(d);
        let effective_state = freedom_context
            .as_ref()
            .map(|draft| &draft.class_play)
            .unwrap_or(&d.class_play);
        if r.damage <= 0 || !(1..=20).contains(&r.reflex_roll) {
            return Err("Positive damage and a d20 result are required".into());
        }
        if !matches!(r.source, IncomingDamageSource::WeaponOrBlow) {
            return Err("Defensive Roll cannot reduce spell or special-ability damage".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self first")?;
        if actor.dead
            || actor.unconscious
            || !r.aware
            || r.denied_dexterity
            || crate::confusion_movement::running_denies_dex(&d.class_play, "self")
            || crate::combat::condition(effective_state, "self", "paralyzed")
            || ["helpless", "stunned", "immobilized", "bound"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || d.class_play
                .scene
                .protections
                .get("self")
                .is_some_and(|protection| protection.helpless)
        {
            return Err(
                "Defensive Roll requires awareness and the ability to react with Dexterity".into(),
            );
        }
        let hp = d
            .class_play
            .scene
            .health
            .get("self")
            .ok_or("Record self HP first")?;
        if i128::from(hp.current) + i128::from(hp.temporary) > i128::from(r.damage) {
            return Err("This blow would not reduce HP to zero or below".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let retains_dex = snapshot
            .uncanny_dodge
            .as_ref()
            .is_some_and(|feature| feature.uncanny_dodge);
        if crate::combat::condition(&d.class_play, "self", "flat-footed") && !retains_dex {
            return Err("A flat-footed defender needs functioning Uncanny Dodge to retain Dexterity for Defensive Roll".into());
        }
        if !snapshot
            .active_abilities
            .iter()
            .any(|id| id == "rogue_special_ability_~_defensive_roll")
        {
            return Err("Defensive Roll is not acquired".into());
        }
        let key = "rogue_defensive_roll";
        if d.class_play
            .scene
            .resources
            .daily
            .get(key)
            .copied()
            .unwrap_or(0)
            > 0
        {
            return Err("Defensive Roll has already been used today".into());
        }
        let bonus = self.effective_save_bonus(d, "self", SaveKind::Reflex)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            "self",
            r.reflex_roll,
            bonus,
            r.damage,
        );
        let damage = if saved { r.damage / 2 } else { r.damage };
        state.scene.resources.daily.insert(key.into(), 1);
        facts.push(format!("Defensive Roll: {} + {bonus} vs damage DC {}; saved {saved}; final damage {damage}. Evasion does not apply.",r.reflex_roll,r.damage));
        Ok((damage, saved))
    }

    /// Evaluate a multi-modal weapon under PF1 Unchained Rogue *Finesse Training*,
    /// enforcing melee-only DEX-to-damage with zero leak onto thrown delivery.
    pub fn evaluate_rogue_finesse_training(
        &self,
        weapon: &WeaponSpec,
        base_ctx: &WeaponEvalContext,
        trained_weapons: &[String],
    ) -> RogueFinesseTrainingEvaluation {
        evaluate_rogue_finesse_training(weapon, base_ctx, trained_weapons)
    }
}

#[cfg(test)]
mod finesse_training_tests {
    use super::*;
    use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
    use pcgen_core::weapon_modes::{CreatureSize, DrawAction, PostThrowState, WeaponUsageMode};
    use std::collections::BTreeMap;

    #[test]
    fn rogue_finesse_training_applies_dex_on_melee_with_zero_leak_on_thrown_dagger() {
        let dagger = WeaponSpec {
            id: "dagger".to_string(),
            name: "Dagger".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string(), "slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::Thrown {
                    range_increment: 10,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state: PostThrowState::ImmediateReturn,
                },
            ],
        };
        let base_ctx = WeaponEvalContext {
            ability_mods: BTreeMap::from([("STR".to_string(), 1), ("DEX".to_string(), 5)]),
            ..WeaponEvalContext::default()
        };

        let eval = evaluate_rogue_finesse_training(&dagger, &base_ctx, &["dagger".to_string()]);
        // Melee: DEX +5 attack AND DEX +5 damage!
        assert_eq!(eval.melee_attack_ability.as_deref(), Some("DEX"));
        assert_eq!(eval.melee_damage_ability.as_deref(), Some("DEX"));
        assert_eq!(eval.melee_damage_bonus, Some(5));
        // Thrown: DEX +5 attack, STR +1 damage — ZERO DEX-to-damage leak!
        assert_eq!(eval.thrown_attack_ability.as_deref(), Some("DEX"));
        assert_eq!(eval.thrown_damage_ability.as_deref(), Some("STR"));
        assert_eq!(eval.thrown_damage_bonus, Some(1));
    }

    #[test]
    fn way_of_shooting_star_applies_cha_across_both_melee_and_thrown_starknife() {
        let starknife = WeaponSpec {
            id: "starknife".to_string(),
            name: "Starknife".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::TRIPLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::Thrown {
                    range_increment: 20,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state: PostThrowState::ImmediateReturn,
                },
            ],
        };
        let ctx = WeaponEvalContext {
            ability_mods: BTreeMap::from([
                ("STR".to_string(), 0),
                ("DEX".to_string(), 2),
                ("CHA".to_string(), 5),
            ]),
            stat_replacements: vec![way_of_shooting_star_rule()],
            ..WeaponEvalContext::default()
        };
        let eval = evaluate_weapon_modes(&starknife, &ctx);
        let melee = match eval.melee_one_handed() {
            Some(m) => m,
            None => panic!("expected melee mode"),
        };
        let thrown = match eval.thrown() {
            Some(m) => m,
            None => panic!("expected thrown mode"),
        };
        assert_eq!(melee.attack_ability, "CHA");
        assert_eq!(melee.damage_ability, "CHA");
        assert_eq!(melee.damage_ability_bonus, 5);
        assert_eq!(thrown.attack_ability, "CHA");
        assert_eq!(thrown.damage_ability, "CHA");
        assert_eq!(thrown.damage_ability_bonus, 5);
    }
}
