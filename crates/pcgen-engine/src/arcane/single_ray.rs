//! Native single ranged-touch spell delivery, followed by shared target defenses.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::*, magic::SingleRayDelivery};
/// Later damage is attached by the original successful ray, not a new attack.
pub(crate) fn attached_recurring(cast: &CastEffect, target: &str) -> bool {
    cast.native_ranged_attack_required
        && cast.recurring_damage
        && cast.rounds > 1
        && cast.bound_target.as_deref() == Some(target)
        && cast
            .resolved
            .get(&format!("0:{target}"))
            .is_some_and(|outcome| {
                !outcome.resisted
                    && (matches!(outcome.effect.as_str(), "full" | "half")
                        || outcome.effect == "immune"
                            && cast.energy.is_some()
                            && cast.hit_point_damage == Some(true))
            })
}
impl Engine {
    pub fn deliver_single_ray(
        &self,
        d: &CharacterDraft,
        r: &SingleRayDelivery,
    ) -> Result<PlayResult, String> {
        self.deliver_single_ray_with_concealment_kind(d, r, false)
    }
    pub fn deliver_single_ray_with_concealment_kind(
        &self,
        d: &CharacterDraft,
        r: &SingleRayDelivery,
        concealment_is_visual: bool,
    ) -> Result<PlayResult, String> {
        let (visual, nonvisual) = if concealment_is_visual {
            (r.concealment, 0)
        } else {
            (0, r.concealment)
        };
        self.deliver_single_ray_with_concealment_components(d, r, visual, nonvisual)
    }
    pub fn deliver_single_ray_with_concealment_components(
        &self,
        d: &CharacterDraft,
        r: &SingleRayDelivery,
        visual: u32,
        nonvisual: u32,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confused_spell_target(d, &r.defense.target)?;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(&r.casting)
            .ok_or("Unknown ray casting")?;
        if cast.ended
            || !cast.native_ranged_attack_required
            || cast.native_blast.is_some()
            || cast.caster_actor.as_deref().unwrap_or("self") != "self"
            || d.class_play
                .combat
                .tactics
                .pending_single_rays
                .get(&r.casting)
                != Some(&d.class_play.scene.encounter.seconds)
        {
            return Err("Deliver a self-cast native single ray in its casting second".into());
        }
        if cast.damage_packets.len() > 1 {
            return Err("This casting has multiple damage projectiles and requires per-projectile allocation and attack resolution; single-ray delivery cannot end the entire casting or allocate Warmage Edge".into());
        }
        if !(1..=20).contains(&r.attack_die) || r.concealment > 50 || visual > 50 || nonvisual > 50
        {
            return Err("Supply an attack d20 and concealment components 0-50".into());
        }
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.defense.target)
            .ok_or("Register blast target")?;
        if r.defense.target == "self"
            || target.dead
            || observer.dead
            || observer.unconscious
            || crate::bard::fascinated(d, "self")
            || ["paralyzed", "panicked"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
        {
            return Err("Require a capable conscious attacker and another valid target".into());
        }
        if target.body == TargetBody::Object {
            return Err("Object HP delivery is not yet supported".into());
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name == cast.spell)
            .ok_or("Ray profile unavailable")?;
        if !definition.profile.ranged_touch {
            return Err("This spell has no native single-ray profile".into());
        }
        let multiplier = if cast
            .prepared_metamagic
            .contains(&pcgen_core::magic::SpellRule::Enlarge)
        {
            2
        } else {
            1
        };
        let range = crate::targeting::range_feet(
            definition.profile.range,
            cast.caster_level,
            multiplier,
            definition.profile.fixed_range_feet,
        )?
        .ok_or("Ray range unavailable")?;
        if crate::targeting::distance(observer, target) > range
            || !matches!(target.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err(format!(
                "The ray requires an accessible target within its frozen {range}-foot range"
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &r.defense.target)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let (invisible_attack, invisible_ac, _) =
            crate::ninja_ghost::invisible_ranged_terms(d, &r.defense.target)?;
        let precise = self.pack().entities.iter().any(|entity| {
            entity.name.eq_ignore_ascii_case("Precise Shot")
                && crate::effects::ability_matches_draft(self.pack(), d, entity)
        });
        let melee_penalty = if r.target_in_melee && !precise { 4 } else { 0 };
        let kiai_bonus = crate::samurai::kiai_bonus(d);
        let attack = crate::divine_mind::justice_attack_bonus(d, "self", &r.defense.target)
            + kiai_bonus
            + snapshot.ranged_attack
            + snapshot.attack_bonuses.get("ALL").copied().unwrap_or(0)
            + crate::paladin::mount_death_penalty(d)
            + snapshot.attack_bonuses.get("TOHIT").copied().unwrap_or(0)
            + snapshot
                .attack_bonuses
                .get("TOHIT.RANGED")
                .copied()
                .unwrap_or(0)
            + invisible_attack
            - melee_penalty
            + crate::feature_resolution::knight_code_delta(d, "self")
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            - crate::combat::attack_condition_penalty(&d.class_play, "self");
        let ac = d
            .class_play
            .scene
            .encounter
            .combat
            .get(&r.defense.target)
            .ok_or("Record target touch AC")?
            .touch_ac
            - crate::dark_companion::penalty(d, &r.defense.target)
            + self.spirit_circle_recipient_ac_delta(d, &r.defense.target, cast.caster_spirit)?
            + invisible_ac
            + crate::combat::stunned_ac_delta(&d.class_play, &r.defense.target)?
            + crate::combat::helpless_ac_delta(&d.class_play, &r.defense.target)?
            + crate::combat::blinded_ac_delta(&d.class_play, &r.defense.target)?
            + crate::combat::prone_ac_delta(&d.class_play, &r.defense.target, false)
            + crate::necromancy::ability_delta(&d.class_play, &r.defense.target, "DEX")?;
        let mut current = d.clone();
        let mut facts = Vec::new();
        crate::samurai::consume_kiai(&mut current.class_play, kiai_bonus, &mut facts);
        let lucky = current.class_play.combat.tactics.next_lucky_attack.take();
        let attack_die = crate::swashbuckler::lucky_attack_roll(
            d,
            &mut current.class_play,
            crate::swashbuckler::LuckyAttackRoll {
                queued: lucky.as_ref(),
                target: &r.defense.target,
                phase: pcgen_core::tactics::LuckyAttackPhase::Attack,
                original: r.attack_die,
                bonus: attack,
                ac,
            },
            &mut facts,
        )?;
        crate::object_sunder::note_attack_roll(&mut current.class_play);
        let hit = attack_die == 20
            || attack_die != 1 && i64::from(attack_die) + i64::from(attack) >= i64::from(ac);
        let concealment = crate::combat::ranged_concealment(
            self,
            d,
            &r.defense.target,
            visual,
            nonvisual,
            &mut facts,
        )?;
        let concealed = if hit && concealment > 0 {
            r.concealment_die
                .filter(|die| (1..=100).contains(die))
                .ok_or("Supply the ray concealment percentile")?
                <= concealment
        } else {
            false
        };
        let incorporeal = |target: &str| crate::spirit_form::incorporeal(&d.class_play, target);
        let target_incorporeal = incorporeal(&r.defense.target);
        let source_incorporeal = incorporeal("self");
        let incorporeal_ignored = if hit
            && !concealed
            && !crate::divine_mind::force_attack_available(d, "self")
            && cast.damage_bounds.is_some()
            && crate::spirit_shaman::incorporeal_damage_ignore_active(
                &d.class_play,
                &r.defense.target,
            )
            && !source_incorporeal
            && cast.damage_kind != Some(pcgen_core::combat::DamageKind::NegativeEnergy)
            && !definition
                .descriptors
                .iter()
                .any(|descriptor| descriptor.eq_ignore_ascii_case("Force"))
        {
            r.incorporeal_die.filter(|die|(1..=100).contains(die)).ok_or("Supply a separate incorporeal damage-ignore percentile; the unmodified blast is not a force effect")?<=50
        } else {
            false
        };
        let critical = if hit
            && !concealed
            && !incorporeal_ignored
            && !target_incorporeal
            && (cast.damage_bounds.is_some()
                || matches!(
                    cast.impact,
                    Some(pcgen_core::combat::TouchImpact::Enervation { .. })
                ))
            && attack_die == 20
            && !crate::combat::immune(&d.class_play, &r.defense.target, BodyImmunity::CriticalHits)
        {
            let die = r
                .confirmation
                .filter(|die| (1..=20).contains(die))
                .ok_or("Supply the ray critical confirmation d20")?;
            let confirmation_bonus =
                attack + crate::divine_mind::critical_confirmation_bonus(d, "self", &mut facts);
            let die = crate::swashbuckler::lucky_attack_roll(
                d,
                &mut current.class_play,
                crate::swashbuckler::LuckyAttackRoll {
                    queued: lucky.as_ref(),
                    target: &r.defense.target,
                    phase: pcgen_core::tactics::LuckyAttackPhase::Confirmation,
                    original: die,
                    bonus: confirmation_bonus,
                    ac,
                },
                &mut facts,
            )?;
            die == 20 || die != 1 && i64::from(die) + i64::from(confirmation_bonus) >= i64::from(ac)
        } else {
            false
        };
        facts.push(format!("Single ray {}: d20 {attack_die} + {attack} vs touch AC {ac}; hit {hit}, concealment miss {concealed}, critical {critical}. In-melee penalty {melee_penalty}; Blind-Fight does not negate ranged invisibility advantages.",r.casting));
        if target_incorporeal {
            facts.push(format!("Incorporeal target: source incorporeal {source_incorporeal}, separate 50% damage-ignore result {incorporeal_ignored}. Damage-ignore applies to corporeal-source nonforce HP damage; a non-HP ray has no damage packet to ignore. Incorporeality independently prevents critical hits."));
        }
        if target_incorporeal && crate::spirit_shaman::weakened(&d.class_play, &r.defense.target) {
            facts.push("Weaken Spirits removes the incorporeal damage-ignore roll for this ray; subtype, touch AC, critical-hit and precision immunities are retained.".into());
        }
        current
            .class_play
            .combat
            .tactics
            .pending_single_rays
            .remove(&r.casting);
        crate::combat::note_confusion_attack(d, &mut current.class_play, "self", &r.defense.target);
        crate::warlock_skill_invocations::break_walk_unseen(&mut current.class_play, &mut facts);
        if !hit || concealed || incorporeal_ignored {
            let event = current
                .class_play
                .scene
                .cast_effects
                .get_mut(&r.casting)
                .ok_or("Blast event unavailable")?;
            event.ended = true;
            event.resolved.insert(
                format!("0:{}", r.defense.target),
                DefenseOutcome {
                    resisted: false,
                    saved: None,
                    damage: Some(0),
                    effect: (if incorporeal_ignored {
                        "incorporeal"
                    } else {
                        "missed"
                    })
                    .into(),
                    facts: facts.clone(),
                },
            );
            return crate::feature_resolution::finish(current.class_play, false, facts);
        }
        current
            .class_play
            .scene
            .cast_effects
            .get_mut(&r.casting)
            .ok_or("Blast event unavailable")?
            .bound_target = Some(r.defense.target.clone());
        crate::samurai::attach_kiai_damage(&mut current.class_play, &r.casting, kiai_bonus);
        let mut result =
            self.resolve_delivered_spell(&current, &r.casting, &r.defense, critical)?;
        crate::swashbuckler::spell_critical_abilities(
            d,
            &mut result.state,
            &r.casting,
            &r.defense.target,
            critical,
            &mut facts,
        )?;
        let event = result
            .state
            .scene
            .cast_effects
            .get_mut(&r.casting)
            .ok_or("Ray event unavailable")?;
        if attached_recurring(event, &r.defense.target) {
            facts.push("The recurring ray remains attached to its original victim. Energy immunity or resistance reducing this hit to zero does not neutralize the attached effect. Later due damage rounds use current defenses, need no new ray attack and do not repeat initial-hit critical damage or attack-only riders.".into());
        } else {
            event.ended = true;
        }
        facts.extend(result.facts);
        crate::feature_resolution::finish(result.state, true, facts)
    }
}
