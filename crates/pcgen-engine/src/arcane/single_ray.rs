//! Native single ranged-touch spell delivery, followed by shared target defenses.
use crate::{
    class_play::PlayResult, CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult,
};
use pcgen_core::{class_play::*, domain::SpellDefinition, magic::SingleRayDelivery};

struct ValidatedRayDelivery<'a> {
    cast: &'a CastEffect,
    definition: &'a SpellDefinition,
    snapshot: CharacterSnapshot,
}

struct RayAttackTerms {
    attack: i32,
    ac: i32,
    melee_penalty: i32,
    kiai_bonus: i32,
}

enum RayRollOutcome {
    Missed(Box<PlayResult>),
    Hit {
        current: Box<CharacterDraft>,
        facts: Vec<String>,
        kiai_bonus: i32,
        critical: bool,
    },
}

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
    ) -> EngineResult<PlayResult> {
        self.deliver_single_ray_with_concealment_kind(d, r, false)
    }

    pub fn deliver_single_ray_with_concealment_kind(
        &self,
        d: &CharacterDraft,
        r: &SingleRayDelivery,
        concealment_is_visual: bool,
    ) -> EngineResult<PlayResult> {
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
    ) -> EngineResult<PlayResult> {
        let validated = self.validate_single_ray_delivery(d, r, visual, nonvisual)?;
        let terms = self.compute_single_ray_terms(d, r, validated.cast, &validated.snapshot)?;
        let (mut current, mut facts, kiai_bonus, critical) =
            match self.resolve_single_ray_roll(d, r, &validated, terms, visual, nonvisual)? {
                RayRollOutcome::Missed(result) => return Ok(*result),
                RayRollOutcome::Hit {
                    current,
                    facts,
                    kiai_bonus,
                    critical,
                } => (*current, facts, kiai_bonus, critical),
            };
        current
            .class_play
            .scene
            .cast_effects
            .get_mut(&r.casting)
            .ok_or_else(|| EngineError::rule_failure("Blast event unavailable"))?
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
            .ok_or_else(|| EngineError::rule_failure("Ray event unavailable"))?;
        if attached_recurring(event, &r.defense.target) {
            facts.push("The recurring ray remains attached to its original victim. Energy immunity or resistance reducing this hit to zero does not neutralize the attached effect. Later due damage rounds use current defenses, need no new ray attack and do not repeat initial-hit critical damage or attack-only riders.".into());
        } else {
            event.ended = true;
        }
        facts.extend(result.facts);
        crate::primitives::sla::finish_checked(result.state, true, facts)
    }

    fn validate_single_ray_delivery<'a>(
        &'a self,
        d: &'a CharacterDraft,
        r: &SingleRayDelivery,
        visual: u32,
        nonvisual: u32,
    ) -> EngineResult<ValidatedRayDelivery<'a>> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_confused_spell_target(d, &r.defense.target)
            .map_err(EngineError::from_legacy)?;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(&r.casting)
            .ok_or_else(|| EngineError::invalid_input("Unknown ray casting"))?;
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
            return Err(EngineError::rule_failure(
                "Deliver a self-cast native single ray in its casting second",
            ));
        }
        if cast.damage_packets.len() > 1 {
            return Err(EngineError::not_implemented(
                "This casting has multiple damage projectiles and requires per-projectile allocation and attack resolution; single-ray delivery cannot end the entire casting or allocate Warmage Edge",
            ));
        }
        if !(1..=20).contains(&r.attack_die) || r.concealment > 50 || visual > 50 || nonvisual > 50
        {
            return Err(EngineError::invalid_input(
                "Supply an attack d20 and concealment components 0-50",
            ));
        }
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.defense.target)
            .ok_or_else(|| EngineError::missing_evidence("Register blast target"))?;
        if r.defense.target == "self"
            || target.dead
            || observer.dead
            || observer.unconscious
            || crate::bard::fascinated(d, "self")
            || ["paralyzed", "panicked"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
        {
            return Err(EngineError::rule_failure(
                "Require a capable conscious attacker and another valid target",
            ));
        }
        if target.body == TargetBody::Object {
            return Err(EngineError::not_implemented(
                "Object HP delivery is not yet supported",
            ));
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name == cast.spell)
            .ok_or_else(|| EngineError::rule_data("Ray profile unavailable"))?;
        if !definition.profile.ranged_touch {
            return Err(EngineError::rule_failure(
                "This spell has no native single-ray profile",
            ));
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
        .ok_or_else(|| EngineError::rule_data("Ray range unavailable"))?;
        if crate::targeting::distance(observer, target) > range
            || !matches!(target.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err(EngineError::rule_failure(format!(
                "The ray requires an accessible target within its frozen {range}-foot range"
            )));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", &r.defense.target)
            .map_err(EngineError::from_legacy)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::missing_evidence(
                snapshot.diagnostics.join("; "),
            ));
        }
        Ok(ValidatedRayDelivery {
            cast,
            definition,
            snapshot,
        })
    }

    fn compute_single_ray_terms(
        &self,
        d: &CharacterDraft,
        r: &SingleRayDelivery,
        cast: &CastEffect,
        snapshot: &CharacterSnapshot,
    ) -> EngineResult<RayAttackTerms> {
        let (invisible_attack, invisible_ac, _) =
            crate::ninja_ghost::invisible_ranged_terms(d, &r.defense.target)
                .map_err(EngineError::from_legacy)?;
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
            .ok_or_else(|| EngineError::missing_evidence("Record target touch AC"))?
            .touch_ac
            - crate::dark_companion::penalty(d, &r.defense.target)
            + self
                .spirit_circle_recipient_ac_delta(d, &r.defense.target, cast.caster_spirit)
                .map_err(EngineError::from_legacy)?
            + invisible_ac
            + crate::combat::stunned_ac_delta(&d.class_play, &r.defense.target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::helpless_ac_delta(&d.class_play, &r.defense.target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::blinded_ac_delta(&d.class_play, &r.defense.target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::prone_ac_delta(&d.class_play, &r.defense.target, false)
            + crate::necromancy::ability_delta(&d.class_play, &r.defense.target, "DEX")
                .map_err(EngineError::from_legacy)?;
        Ok(RayAttackTerms {
            attack,
            ac,
            melee_penalty,
            kiai_bonus,
        })
    }

    fn resolve_single_ray_roll(
        &self,
        d: &CharacterDraft,
        r: &SingleRayDelivery,
        validated: &ValidatedRayDelivery<'_>,
        terms: RayAttackTerms,
        visual: u32,
        nonvisual: u32,
    ) -> EngineResult<RayRollOutcome> {
        let cast = validated.cast;
        let definition = validated.definition;
        let mut current = d.clone();
        let mut facts = Vec::new();
        crate::samurai::consume_kiai(&mut current.class_play, terms.kiai_bonus, &mut facts);
        let lucky = current.class_play.combat.tactics.next_lucky_attack.take();
        let attack_die = crate::swashbuckler::lucky_attack_roll(
            d,
            &mut current.class_play,
            crate::swashbuckler::LuckyAttackRoll {
                queued: lucky.as_ref(),
                target: &r.defense.target,
                phase: pcgen_core::tactics::LuckyAttackPhase::Attack,
                original: r.attack_die,
                bonus: terms.attack,
                ac: terms.ac,
            },
            &mut facts,
        )?;
        crate::object_sunder::note_attack_roll(&mut current.class_play);
        let hit = attack_die == 20
            || attack_die != 1
                && i64::from(attack_die) + i64::from(terms.attack) >= i64::from(terms.ac);
        let concealment = crate::combat::ranged_concealment(
            self,
            d,
            &r.defense.target,
            visual,
            nonvisual,
            &mut facts,
        )
        .map_err(EngineError::from_legacy)?;
        let concealed = if hit && concealment > 0 {
            r.concealment_die
                .filter(|die| (1..=100).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input("Supply the ray concealment percentile")
                })?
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
            r.incorporeal_die
                .filter(|die| (1..=100).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Supply a separate incorporeal damage-ignore percentile; the unmodified blast is not a force effect",
                    )
                })?
                <= 50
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
                .ok_or_else(|| {
                    EngineError::invalid_input("Supply the ray critical confirmation d20")
                })?;
            let confirmation_bonus = terms.attack
                + crate::divine_mind::critical_confirmation_bonus(d, "self", &mut facts);
            let die = crate::swashbuckler::lucky_attack_roll(
                d,
                &mut current.class_play,
                crate::swashbuckler::LuckyAttackRoll {
                    queued: lucky.as_ref(),
                    target: &r.defense.target,
                    phase: pcgen_core::tactics::LuckyAttackPhase::Confirmation,
                    original: die,
                    bonus: confirmation_bonus,
                    ac: terms.ac,
                },
                &mut facts,
            )?;
            die == 20
                || die != 1 && i64::from(die) + i64::from(confirmation_bonus) >= i64::from(terms.ac)
        } else {
            false
        };
        facts.push(format!(
            "Single ray {}: d20 {attack_die} + {} vs touch AC {}; hit {hit}, concealment miss {concealed}, critical {critical}. In-melee penalty {}; Blind-Fight does not negate ranged invisibility advantages.",
            r.casting, terms.attack, terms.ac, terms.melee_penalty
        ));
        if target_incorporeal {
            facts.push(format!(
                "Incorporeal target: source incorporeal {source_incorporeal}, separate 50% damage-ignore result {incorporeal_ignored}. Damage-ignore applies to corporeal-source nonforce HP damage; a non-HP ray has no damage packet to ignore. Incorporeality independently prevents critical hits."
            ));
        }
        if target_incorporeal && crate::spirit_shaman::weakened(&d.class_play, &r.defense.target) {
            facts.push(
                "Weaken Spirits removes the incorporeal damage-ignore roll for this ray; subtype, touch AC, critical-hit and precision immunities are retained."
                    .into(),
            );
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
                .ok_or_else(|| EngineError::rule_failure("Blast event unavailable"))?;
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
            return Ok(RayRollOutcome::Missed(Box::new(
                crate::primitives::sla::finish_checked(current.class_play, false, facts)?,
            )));
        }
        Ok(RayRollOutcome::Hit {
            current: Box::new(current),
            facts,
            kiai_bonus: terms.kiai_bonus,
            critical,
        })
    }
}
