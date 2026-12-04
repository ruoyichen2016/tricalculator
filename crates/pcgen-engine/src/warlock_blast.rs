//! Native unmodified CAr Eldritch Blast: one ray attack, then shared SR/damage.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::*, warlock::EldritchBlastDelivery};
impl Engine {
    pub fn deliver_eldritch_blast(
        &self,
        d: &CharacterDraft,
        r: &EldritchBlastDelivery,
    ) -> Result<PlayResult, String> {
        self.deliver_eldritch_blast_with_concealment_components(d, r, 0, r.concealment)
    }
    pub fn deliver_eldritch_blast_with_concealment_components(
        &self,
        d: &CharacterDraft,
        r: &EldritchBlastDelivery,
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
            .ok_or("Unknown blast activation")?;
        if cast.ended
            || cast.spell != "Eldritch Blast"
            || !cast.native_ranged_attack_required
            || cast.source_class.as_deref() != Some("Warlock")
            || d.class_play
                .combat
                .tactics
                .pending_eldritch_blasts
                .get(&r.casting)
                != Some(&d.class_play.scene.encounter.seconds)
        {
            return Err("Deliver an unresolved native blast in its activation second; a blast cannot be stored for a later round".into());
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
            return Err(
                "Blast object half-damage and object HP delivery are not yet supported".into(),
            );
        }
        let range = cast
            .native_blast
            .as_ref()
            .map(|blast| blast.range_feet)
            .unwrap_or(60);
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
            lucky.as_ref(),
            &r.defense.target,
            pcgen_core::tactics::LuckyAttackPhase::Attack,
            r.attack_die,
            attack,
            ac,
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
            && crate::spirit_shaman::incorporeal_damage_ignore_active(
                &d.class_play,
                &r.defense.target,
            )
            && !source_incorporeal
            && cast.damage_kind != Some(pcgen_core::combat::DamageKind::NegativeEnergy)
        {
            r.incorporeal_die.filter(|die|(1..=100).contains(die)).ok_or("Supply a separate incorporeal damage-ignore percentile; the unmodified blast is not a force effect")?<=50
        } else {
            false
        };
        let critical = if hit
            && !concealed
            && !incorporeal_ignored
            && !target_incorporeal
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
                lucky.as_ref(),
                &r.defense.target,
                pcgen_core::tactics::LuckyAttackPhase::Confirmation,
                die,
                confirmation_bonus,
                ac,
                &mut facts,
            )?;
            die == 20 || die != 1 && i64::from(die) + i64::from(confirmation_bonus) >= i64::from(ac)
        } else {
            false
        };
        facts.push(format!("Eldritch Blast {}: d20 {attack_die} + {attack} vs touch AC {ac}; hit {hit}, concealment miss {concealed}, critical {critical}. In-melee penalty {melee_penalty}; Blind-Fight does not negate ranged invisibility advantages.",r.casting));
        if target_incorporeal {
            facts.push(format!("Incorporeal target: source incorporeal {source_incorporeal}, separate 50% damage-ignore result {incorporeal_ignored}. The unmodified blast is magical untyped damage, not force; incorporeality independently prevents critical hits."));
        }
        if target_incorporeal && crate::spirit_shaman::weakened(&d.class_play, &r.defense.target) {
            facts.push("Weaken Spirits removes the incorporeal damage-ignore roll for this blast; subtype, touch AC, critical-hit and precision immunities are retained.".into());
        }
        current
            .class_play
            .combat
            .tactics
            .pending_eldritch_blasts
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
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::RepellingBlast)
        {
            let size = d
                .class_play
                .combat
                .tactics
                .actor_size_categories
                .get(&r.defense.target)
                .ok_or("Record the struck target's actual size for Repelling Blast")?;
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            if *size <= pcgen_core::tactics::CreatureSize::Medium
                && !outcome.resisted
                && !matches!(outcome.effect.as_str(), "immune" | "negated" | "absorbed")
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
            {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Reflex,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if !saved {
                    let impact = r
                        .repelling
                        .as_ref()
                        .ok_or("Failed Repelling save requires displacement/collision facts")?;
                    if !(1..=6).contains(&impact.distance_die)
                        || !impact.directly_away
                        || impact.travelled_feet > impact.distance_die * 5
                        || impact.travelled_feet % 5 != 0
                        || impact.destination_x.unsigned_abs() > 10000
                        || impact.destination_y.unsigned_abs() > 10000
                    {
                        return Err("Supply bounded directly-away grid displacement within 1d6 times five feet".into());
                    }
                    if !impact.solid_collision && impact.travelled_feet != impact.distance_die * 5 {
                        return Err(
                            "Without a solid collision, use the full rolled knockback distance"
                                .into(),
                        );
                    }
                    let victim = result
                        .state
                        .scene
                        .actors
                        .get(&r.defense.target)
                        .ok_or("Repelling target unavailable")?;
                    if crate::monk_actions::step_distance(
                        victim.x,
                        victim.y,
                        impact.destination_x,
                        impact.destination_y,
                    ) != u64::from(impact.travelled_feet)
                    {
                        return Err(
                            "Repelling endpoint must match the travelled grid distance".into()
                        );
                    }
                    let dx = i64::from(victim.x) - i64::from(observer.x);
                    let dy = i64::from(victim.y) - i64::from(observer.y);
                    let mx = i64::from(impact.destination_x) - i64::from(victim.x);
                    let my = i64::from(impact.destination_y) - i64::from(victim.y);
                    if impact.travelled_feet > 0 && dx * mx + dy * my <= 0 {
                        return Err("Repelling displacement must move away from the caster".into());
                    }
                    let count = if impact.solid_collision {
                        impact.travelled_feet / 10
                    } else {
                        0
                    };
                    if impact.collision_dice.len() != count as usize
                        || impact
                            .collision_dice
                            .iter()
                            .any(|die| !(1..=6).contains(die))
                    {
                        return Err(format!("Supply exactly {count} collision d6 results"));
                    }
                    let victim = result
                        .state
                        .scene
                        .actors
                        .get_mut(&r.defense.target)
                        .ok_or("Repelling target unavailable")?;
                    victim.x = impact.destination_x;
                    victim.y = impact.destination_y;
                    if !crate::combat::condition(&result.state, &r.defense.target, "prone") {
                        result
                            .state
                            .scene
                            .encounter
                            .conditions
                            .push(EncounterCondition {
                                source: r.casting.clone(),
                                target: r.defense.target.clone(),
                                name: "prone".into(),
                                remaining_seconds: None,
                                aura_radius_feet: None,
                            });
                    }
                    let damage = impact
                        .collision_dice
                        .iter()
                        .map(|die| i64::from(*die))
                        .sum();
                    if damage > 0 {
                        crate::encounter_health::apply_damage(
                            self,
                            &context,
                            &mut result.state,
                            &r.defense.target,
                            damage,
                            None,
                            self.effective_save_bonus(
                                &context,
                                &r.defense.target,
                                pcgen_core::magic::SaveKind::Fortitude,
                            )?,
                            &mut facts,
                        )?;
                    }
                    crate::feature_resolution::refresh_aura_conditions(&mut result.state);
                    facts.push(format!("Repelling Blast moved target {} feet directly away and knocked it prone; collision damage {damage}. Forced movement spends no target action and does not provoke opportunity attacks.",impact.travelled_feet));
                }
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::UtterdarkBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            let eligible = !outcome.resisted
                && !matches!(outcome.effect.as_str(), "immune" | "negated" | "absorbed")
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
                && !crate::combat::immune(
                    &result.state,
                    &r.defense.target,
                    BodyImmunity::EnergyDrain,
                )
                && !crate::combat::immune(
                    &result.state,
                    &r.defense.target,
                    BodyImmunity::FortitudeUnlessObjectOrHarmless,
                );
            if eligible {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Fortitude,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if !saved {
                    crate::necromancy::apply_timed_negative_levels(
                        self,
                        &context,
                        &mut result.state,
                        &r.casting,
                        &r.defense.target,
                        2,
                        3600,
                        &mut facts,
                    )?;
                }
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
                facts.push(format!("Utterdark Blast Fortitude DC {}: saved {saved}; failure adds two temporary negative levels for one hour, independently of initial negative-energy HP resolution.",cast.save_dc));
            } else {
                facts.push("Utterdark energy drain not applied: resisted/negated, dead, or energy-drain/nonobject-Fortitude immunity. Undead negative-energy healing remains independent.".into());
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::VitriolicBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            if !matches!(outcome.effect.as_str(), "negated" | "absorbed")
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
            {
                let now = result.state.scene.encounter.seconds;
                let rounds = cast.caster_level.max(0) as u64 / 5;
                if rounds > 0 {
                    let expires = now
                        .checked_add(rounds * 6)
                        .ok_or("Vitriolic duration overflow")?;
                    let next_tick = now.checked_add(6).ok_or("Vitriolic tick overflow")?;
                    result.state.combat.tactics.vitriolic_acid.insert(
                        r.casting.clone(),
                        pcgen_core::warlock::VitriolicAcid {
                            target: r.defense.target.clone(),
                            next_tick,
                            expires,
                        },
                    );
                    facts.push(format!("Vitriolic acid persists for {rounds} following rounds, 2d6 acid each round, no ignition save and no SR. Initial acid resistance does not remove the remaining acid."));
                }
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::NoxiousBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            let eligible = !outcome.resisted
                && !matches!(outcome.effect.as_str(), "immune" | "negated" | "absorbed")
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
                && !crate::combat::immune(
                    &result.state,
                    &r.defense.target,
                    BodyImmunity::FortitudeUnlessObjectOrHarmless,
                )
                && !crate::combat::immune(
                    &result.state,
                    &r.defense.target,
                    BodyImmunity::Nauseated,
                );
            if eligible {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Fortitude,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if !saved {
                    let expires = result
                        .state
                        .scene
                        .encounter
                        .seconds
                        .checked_add(60)
                        .ok_or("Noxious duration overflow")?;
                    result.state.combat.combat_state.effects.insert(
                        format!("{}:noxious:{}", r.casting, r.defense.target),
                        pcgen_core::combat::ActiveSpell {
                            casting: r.casting.clone(),
                            name: "Noxious Blast".into(),
                            target: r.defense.target.clone(),
                            caster_level: cast.caster_level,
                            expires,
                            condition: pcgen_core::combat::SpellCondition::Nauseated,
                        },
                    );
                }
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
                facts.push(format!("Noxious Blast Fortitude DC {}: saved {saved}; failure nauseates for one minute without reducing initial blast damage. This essence is not classified as poison.",cast.save_dc));
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::BewitchingBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            let protected =
                crate::mantle_confusion::protected_in_state(d, &result.state, &r.defense.target);
            let eligible = !outcome.resisted
                && !matches!(outcome.effect.as_str(), "immune" | "negated" | "absorbed")
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
                && !crate::combat::immune(
                    &result.state,
                    &r.defense.target,
                    BodyImmunity::MindAffecting,
                )
                && !protected;
            if eligible {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Will,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if !saved {
                    let expires = result
                        .state
                        .scene
                        .encounter
                        .seconds
                        .checked_add(6)
                        .ok_or("Bewitching duration overflow")?;
                    result.state.combat.combat_state.effects.insert(
                        format!("{}:bewitching:{}", r.casting, r.defense.target),
                        pcgen_core::combat::ActiveSpell {
                            casting: r.casting.clone(),
                            name: "Bewitching Blast".into(),
                            target: r.defense.target.clone(),
                            caster_level: cast.caster_level,
                            expires,
                            condition: pcgen_core::combat::SpellCondition::Confused,
                        },
                    );
                }
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
                facts.push(format!("Bewitching Blast Will DC {}: saved {saved}; failure confuses for one round. This mind-affecting aspect does not reduce blast damage.",cast.save_dc));
            } else {
                facts.push(format!("Bewitching confusion not applied: resisted/negated, dead, mind-affecting immunity or focused Corruption and Madness protection ({protected}); initial damage remains independent. No dormant confusion is created by a protected application."));
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::BrimstoneBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            if !outcome.resisted
                && !matches!(outcome.effect.as_str(), "negated" | "absorbed")
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
            {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Reflex,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if !saved {
                    let rounds = (cast.caster_level.max(0) as u64) / 5;
                    let now = result.state.scene.encounter.seconds;
                    if rounds > 0 {
                        let expires = now
                            .checked_add(rounds * 6)
                            .ok_or("Brimstone duration overflow")?;
                        let next_tick = now.checked_add(6).ok_or("Brimstone tick overflow")?;
                        result.state.combat.tactics.brimstone_burns.insert(
                            r.casting.clone(),
                            pcgen_core::warlock::BrimstoneBurn {
                                target: r.defense.target.clone(),
                                next_tick,
                                expires,
                            },
                        );
                    }
                }
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
                facts.push(format!("Brimstone Blast Reflex DC {}: saved {saved}; failure ignites for one round per five frozen Warlock caster levels. Full-round extinguishing ends the flames; overlapping burns share a 2d6 per-round cap.",cast.save_dc));
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::BeshadowedBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            let eligible = !outcome.resisted
                && !matches!(outcome.effect.as_str(), "immune" | "negated" | "absorbed")
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| actor.living() && !actor.dead)
                && !crate::combat::immune(
                    &result.state,
                    &r.defense.target,
                    BodyImmunity::FortitudeUnlessObjectOrHarmless,
                );
            if eligible {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Fortitude,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if !saved {
                    let expires = result
                        .state
                        .scene
                        .encounter
                        .seconds
                        .checked_add(6)
                        .ok_or("Beshadowed duration overflow")?;
                    result.state.combat.combat_state.effects.insert(
                        format!("{}:beshadowed:{}", r.casting, r.defense.target),
                        pcgen_core::combat::ActiveSpell {
                            casting: r.casting.clone(),
                            name: "Beshadowed Blast".into(),
                            target: r.defense.target.clone(),
                            caster_level: cast.caster_level,
                            expires,
                            condition: pcgen_core::combat::SpellCondition::Blinded,
                        },
                    );
                }
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
                facts.push(format!("Beshadowed Blast Fortitude DC {}: saved {saved}; failure blinds the living target for one round without changing blast damage.",cast.save_dc));
            } else {
                facts.push("Beshadowed aspect not applied: resisted/immune, nonliving or dead; applicable blast damage remains independent.".into());
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::HellrimeBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            let eligible = !outcome.resisted
                && !matches!(outcome.effect.as_str(), "negated" | "absorbed")
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
                && !crate::combat::immune(
                    &result.state,
                    &r.defense.target,
                    BodyImmunity::FortitudeUnlessObjectOrHarmless,
                );
            if eligible {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Fortitude,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if !saved {
                    let expires = result
                        .state
                        .scene
                        .encounter
                        .seconds
                        .checked_add(600)
                        .ok_or("Hellrime duration overflow")?;
                    result.state.combat.combat_state.effects.insert(
                        format!("{}:hellrime:{}", r.casting, r.defense.target),
                        pcgen_core::combat::ActiveSpell {
                            casting: r.casting.clone(),
                            name: "Hellrime Blast".into(),
                            target: r.defense.target.clone(),
                            caster_level: cast.caster_level,
                            expires,
                            condition: pcgen_core::combat::SpellCondition::HellrimeDexterity,
                        },
                    );
                }
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
                facts.push(format!("Hellrime Blast Fortitude DC {}: saved {saved}; failure adds -4 Dexterity for 10 minutes. Hellrime penalties do not add together; cold damage immunity/resistance alone does not prevent this separate aspect.",cast.save_dc));
            } else {
                facts.push("Hellrime Dexterity aspect not applied: resisted/negated, dead or immune to the nonobject Fortitude effect. The cold damage result remains independent.".into());
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::FrightfulBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            let fear_immune = crate::combat::immune(
                &result.state,
                &r.defense.target,
                BodyImmunity::MindAffecting,
            ) || crate::paladin::fear_immune(d, &r.defense.target)
                || result
                    .state
                    .scene
                    .encounter
                    .combat
                    .get(&r.defense.target)
                    .is_some_and(|actor| actor.fear_immune || actor.intelligence == 0);
            let already_afraid = ["shaken", "frightened", "panicked"]
                .iter()
                .any(|name| crate::combat::condition(&result.state, &r.defense.target, name));
            if !outcome.resisted
                && !matches!(outcome.effect.as_str(), "immune" | "negated" | "absorbed")
                && !fear_immune
                && !already_afraid
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
            {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_fear_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Will,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if !saved {
                    let expires = result
                        .state
                        .scene
                        .encounter
                        .seconds
                        .checked_add(60)
                        .ok_or("Frightful duration overflow")?;
                    result.state.combat.combat_state.effects.insert(
                        format!("{}:frightful:{}", r.casting, r.defense.target),
                        pcgen_core::combat::ActiveSpell {
                            casting: r.casting.clone(),
                            name: "Frightful Blast".into(),
                            target: r.defense.target.clone(),
                            caster_level: cast.caster_level,
                            expires,
                            condition: pcgen_core::combat::SpellCondition::Shaken,
                        },
                    );
                }
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
                facts.push(format!("Frightful Blast Will DC {}: saved {saved}; failure adds one minute shaken without changing blast damage.",cast.save_dc));
            } else {
                facts.push("Frightful aspect not applied: resisted/immune, mindless, dead or already afraid. Existing fear is not refreshed or escalated, and applicable blast damage remains unchanged.".into());
            }
        }
        if cast.native_blast.as_ref().and_then(|blast| blast.essence)
            == Some(pcgen_core::warlock::BlastEssence::SickeningBlast)
        {
            let outcome = result
                .state
                .scene
                .cast_effects
                .get(&r.casting)
                .and_then(|event| event.resolved.get(&format!("0:{}", r.defense.target)))
                .ok_or("Blast damage outcome unavailable")?;
            let eligible = !outcome.resisted
                && !matches!(outcome.effect.as_str(), "immune" | "negated" | "absorbed")
                && target.living()
                && result
                    .state
                    .scene
                    .actors
                    .get(&r.defense.target)
                    .is_some_and(|actor| !actor.dead)
                && !crate::combat::immune(
                    &result.state,
                    &r.defense.target,
                    BodyImmunity::FortitudeUnlessObjectOrHarmless,
                )
                && !crate::combat::immune(&result.state, &r.defense.target, BodyImmunity::Sickened)
                && !crate::combat::condition(&result.state, &r.defense.target, "sickened");
            if eligible {
                let mut context = current.clone();
                context.class_play = result.state.clone();
                let saved = self.effective_save(
                    &context,
                    &r.defense.target,
                    pcgen_core::magic::SaveKind::Fortitude,
                    cast.save_dc,
                    r.defense.save_roll,
                    &mut facts,
                )?;
                if let Some(outcome) = result
                    .state
                    .scene
                    .cast_effects
                    .get_mut(&r.casting)
                    .and_then(|event| event.resolved.get_mut(&format!("0:{}", r.defense.target)))
                {
                    outcome.saved = Some(saved);
                }
                if !saved {
                    let expires = result
                        .state
                        .scene
                        .encounter
                        .seconds
                        .checked_add(60)
                        .ok_or("Sickening duration overflow")?;
                    result.state.combat.combat_state.effects.insert(
                        format!("{}:sickening:{}", r.casting, r.defense.target),
                        pcgen_core::combat::ActiveSpell {
                            casting: r.casting.clone(),
                            name: "Sickening Blast".into(),
                            target: r.defense.target.clone(),
                            caster_level: cast.caster_level,
                            expires,
                            condition: pcgen_core::combat::SpellCondition::Sickened,
                        },
                    );
                }
                facts.push(format!("Sickening Blast Fortitude DC {}: saved {saved}; a failed save adds one minute of sickness without reducing blast damage.",cast.save_dc));
            } else {
                facts.push("Sickening aspect not applied: resisted/immune, nonliving/dead or already sickened; otherwise applicable blast damage remains unchanged and existing sickness is not refreshed.".into());
            }
        }
        result
            .state
            .scene
            .cast_effects
            .get_mut(&r.casting)
            .ok_or("Blast event unavailable")?
            .ended = true;
        facts.extend(result.facts);
        result.facts = facts;
        Ok(result)
    }
}

impl Engine {
    pub fn dismiss_warlock_blast_effect(
        &self,
        d: &CharacterDraft,
        casting: &str,
        standard_available: bool,
        gesture_available: bool,
    ) -> Result<PlayResult, String> {
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if !standard_available
            || !gesture_available
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "panicked", "fascinated", "dazed", "nauseated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(
                "Require a capable actor, dismissal gesture and available standard action".into(),
            );
        }
        let event = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or("Unknown invocation source")?;
        if event.source_class.as_deref() != Some("Warlock")
            || event.spell != "Eldritch Blast"
            || event.caster_actor.as_deref().unwrap_or("self") != "self"
        {
            return Err("Dismiss only a native blast invocation created by self".into());
        }
        let parameters = event
            .native_blast
            .as_ref()
            .filter(|blast| blast.essence.is_some())
            .ok_or("No native essence source")?;
        let now = d.class_play.scene.encounter.seconds;
        let mut targets = d
            .class_play
            .combat
            .combat_state
            .effects
            .values()
            .filter(|effect| effect.casting == casting && effect.expires > now)
            .map(|effect| effect.target.clone())
            .collect::<std::collections::BTreeSet<_>>();
        if let Some(burn) = d
            .class_play
            .combat
            .tactics
            .brimstone_burns
            .get(casting)
            .filter(|burn| burn.expires >= now)
        {
            targets.insert(burn.target.clone());
        }
        if let Some(acid) = d
            .class_play
            .combat
            .tactics
            .vitriolic_acid
            .get(casting)
            .filter(|acid| acid.expires >= now)
        {
            targets.insert(acid.target.clone());
        }
        if targets.is_empty() {
            return Err("This invocation has no ongoing native effect to dismiss".into());
        }
        for target in &targets {
            let victim = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Register the ongoing effect's target")?;
            if crate::targeting::distance(actor, victim) > parameters.range_feet {
                return Err(
                    "The invocation effect is outside its original range for dismissal".into(),
                );
            }
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .combat_state
            .effects
            .retain(|_, effect| effect.casting != casting);
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.combat.tactics.brimstone_burns.remove(casting);
        state.combat.tactics.suppressed_brimstone.remove(casting);
        state.combat.tactics.vitriolic_acid.remove(casting);
        crate::feature_resolution::finish(state,true,vec![format!("Invocation source {casting} dismissed with a standard action and gesture; its ongoing native conditions, burning and Vitriolic acid end without reversing damage or affecting other sources. Prior forced displacement, prone status and energy-drain consequences are not undone by this operation")])
    }
    pub fn resolve_brimstone_burning(
        &self,
        d: &CharacterDraft,
        target: &str,
        dice: [u32; 2],
        massive: Option<u32>,
    ) -> Result<PlayResult, String> {
        if dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err("Supply two burning d6 results".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        if !d
            .class_play
            .combat
            .tactics
            .brimstone_burns
            .values()
            .any(|burn| burn.target == target && burn.next_tick <= now && burn.expires >= now)
        {
            return Err("No due active Brimstone burn for this target".into());
        }
        if d.class_play
            .combat
            .tactics
            .brimstone_last_damage
            .get(target)
            .is_some_and(|at| now.saturating_sub(*at) < 6)
        {
            return Err("This target already resolved Brimstone burning within the current six-second interval".into());
        }
        let protections = self.encounter_protections(d, target)?;
        let protections = crate::spellthief_resistance::energy_protection(d, target, &protections);
        let mut facts=vec!["Resolve one shared 2d6 Brimstone burning packet; overlapping sources do not add damage".into()];
        let active = d
            .class_play
            .combat
            .tactics
            .brimstone_burns
            .iter()
            .any(|(key, burn)| {
                burn.target == target
                    && burn.next_tick <= now
                    && burn.expires >= now
                    && !d
                        .class_play
                        .combat
                        .tactics
                        .suppressed_brimstone
                        .contains(key)
            });
        let damage = if active {
            crate::encounter_health::energy_after_resistance(
                &protections,
                pcgen_core::magic::Energy::Fire,
                dice.iter().map(|die| i64::from(*die)).sum(),
                &mut facts,
            )
        } else {
            facts.push("All due Brimstone sources are suppressed: no damage; duration still elapses and no suppressed damage is banked".into());
            0
        };
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .brimstone_last_damage
            .insert(target.into(), now);
        for burn in state
            .combat
            .tactics
            .brimstone_burns
            .values_mut()
            .filter(|burn| burn.target == target && burn.next_tick <= now)
        {
            burn.next_tick = now.checked_add(6).ok_or("Burn tick overflow")?;
        }
        state
            .combat
            .tactics
            .brimstone_burns
            .retain(|_, burn| burn.expires > now);
        let retained = state
            .combat
            .tactics
            .brimstone_burns
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        state
            .combat
            .tactics
            .suppressed_brimstone
            .retain(|key| retained.contains(key));
        if damage > 0 {
            crate::encounter_health::apply_damage_concentration(
                self,
                d,
                &mut state,
                target,
                damage,
                massive,
                self.effective_save_bonus(d, target, pcgen_core::magic::SaveKind::Fortitude)?,
                true,
                &mut facts,
            )?;
        }
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn record_brimstone_suppression(
        &self,
        d: &CharacterDraft,
        casting: &str,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        let burn = d
            .class_play
            .combat
            .tactics
            .brimstone_burns
            .get(casting)
            .ok_or("Unknown Brimstone burning source")?;
        if burn.expires < d.class_play.scene.encounter.seconds {
            return Err("This Brimstone source has expired".into());
        }
        let mut state = d.class_play.clone();
        if suppressed {
            state
                .combat
                .tactics
                .suppressed_brimstone
                .insert(casting.into());
        } else {
            state.combat.tactics.suppressed_brimstone.remove(casting);
        }
        crate::feature_resolution::finish(state,true,vec![format!("Brimstone burning source {casting}: suppression {suppressed}; expiration unchanged")])
    }
    pub fn extinguish_brimstone(
        &self,
        d: &CharacterDraft,
        full_round_available: bool,
    ) -> Result<PlayResult, String> {
        self.extinguish_actor_brimstone(d, "self", full_round_available)
    }
    pub fn extinguish_actor_brimstone(
        &self,
        d: &CharacterDraft,
        target: &str,
        full_round_available: bool,
    ) -> Result<PlayResult, String> {
        if target == "self" {
            crate::native_charge::require_ordinary_action(d)?;
        }
        if target == "self" {
            crate::monk_actions::require_action_available(d)?;
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the acting burning target")?;
        if !full_round_available
            || actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, target, "unconscious")
            || [
                "paralyzed",
                "panicked",
                "fascinated",
                "stunned",
                "dazed",
                "nauseated",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, target, name))
        {
            return Err("A capable actor and available full-round action are required to extinguish its own Brimstone flames".into());
        }
        let mut state = d.class_play.clone();
        if !state
            .combat
            .tactics
            .brimstone_burns
            .values()
            .any(|burn| burn.target == target && burn.expires >= state.scene.encounter.seconds)
        {
            return Err("The acting target has no unexpired Brimstone flames".into());
        }
        if target == "self" {
            crate::reactive_actions::spend_full_round_action(&mut state)?;
        }
        state
            .combat
            .tactics
            .brimstone_burns
            .retain(|_, burn| burn.target != target);
        let retained = state
            .combat
            .tactics
            .brimstone_burns
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        state
            .combat
            .tactics
            .suppressed_brimstone
            .retain(|key| retained.contains(key));
        crate::feature_resolution::finish(state,true,vec![format!("{target} used its own full-round action to extinguish all Brimstone flames; no additional Reflex save required")])
    }
}

impl Engine {
    pub fn confusion_cannot_act(
        &self,
        d: &CharacterDraft,
        required_action_impossible: bool,
    ) -> Result<PlayResult, String> {
        if !required_action_impossible
            || !crate::mantle_confusion::confused(d, "self")
            || !crate::combat::confusion_behavior_current(d)
        {
            return Err("Confirm that the current active source's required confusion behavior cannot be carried out".into());
        }
        let ledger = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or("Open the actual own turn")?;
        let (turn, behavior) = d
            .class_play
            .combat
            .tactics
            .confusion_turn
            .filter(|(turn, _)| *turn == ledger.turn)
            .ok_or("Record the current confusion behavior first")?;
        if matches!(
            behavior,
            pcgen_core::combat::ConfusionBehavior::ActNormally
                | pcgen_core::combat::ConfusionBehavior::Babble
        ) {
            return Err("Only an impossible forced confusion behavior changes to babbling".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.confusion_turn =
            Some((turn, pcgen_core::combat::ConfusionBehavior::Babble));
        crate::feature_resolution::finish(state,true,vec!["The required confusion action cannot be carried out: actor babbles instead for this turn; the behavior die cannot be rerolled".into()])
    }
    pub fn record_confusion_turn(
        &self,
        d: &CharacterDraft,
        percentile: u32,
    ) -> Result<PlayResult, String> {
        let ledger = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or("Open the actual own turn before determining confusion behavior")?;
        if crate::combat::confusion_behavior_current(d)
            && d.class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(turn, _)| turn == ledger.turn)
        {
            return Err(
                "Confusion behavior is already recorded for this own turn; do not reroll".into(),
            );
        }
        let mut state = d.class_play.clone();
        let active = crate::combat::active_confusion_sources(d, &state);
        if active.is_empty() {
            return Err(
                "Source-tracked active confusion is required for turn behavior recording".into(),
            );
        }
        let targets = state
            .combat
            .tactics
            .confusion_retaliation_pending
            .iter()
            .filter(|(_, sources)| sources.iter().any(|source| active.contains(source)))
            .map(|(target, _)| target.clone())
            .collect::<std::collections::BTreeSet<_>>();
        let behavior = if targets.is_empty() {
            self.confusion_behavior(d, "self", percentile)?
        } else {
            pcgen_core::combat::ConfusionBehavior::AttackAttackers
        };
        state.combat.tactics.confusion_retaliation_targets = targets;
        state.combat.tactics.confusion_retaliation_pending.clear();
        state.combat.tactics.confusion_turn_sources = active;
        state.combat.tactics.confusion_turn = Some((ledger.turn, behavior));
        crate::feature_resolution::finish(state,true,vec![format!("Own-turn confusion behavior {behavior:?} recorded once for turn {}; if the indicated action is impossible, babble. Retaliation and nearest-target execution remain separate.",ledger.turn)])
    }
    pub fn confusion_behavior(
        &self,
        d: &CharacterDraft,
        target: &str,
        percentile: u32,
    ) -> Result<pcgen_core::combat::ConfusionBehavior, String> {
        use pcgen_core::combat::ConfusionBehavior;
        if !d.class_play.scene.actors.contains_key(target)
            || !crate::mantle_confusion::confused(d, target)
        {
            return Err("A registered currently confused actor is required".into());
        }
        Ok(match percentile {
            1..=10 => ConfusionBehavior::AttackCaster,
            11..=20 => ConfusionBehavior::ActNormally,
            21..=50 => ConfusionBehavior::Babble,
            51..=70 => ConfusionBehavior::FleeCaster,
            71..=100 => ConfusionBehavior::AttackNearest,
            _ => return Err("Supply a confusion percentile from 1 to 100".into()),
        })
    }
}

impl Engine {
    pub fn resolve_vitriolic_acid(
        &self,
        d: &CharacterDraft,
        casting: &str,
        dice: [u32; 2],
        massive: Option<u32>,
    ) -> Result<PlayResult, String> {
        if dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err("Supply two Vitriolic acid d6 results".into());
        }
        let acid = d
            .class_play
            .combat
            .tactics
            .vitriolic_acid
            .get(casting)
            .ok_or("Unknown Vitriolic acid source")?;
        let now = d.class_play.scene.encounter.seconds;
        if now < acid.next_tick || now > acid.expires {
            return Err("Resolve a due unexpired Vitriolic acid tick".into());
        }
        let protections = self.encounter_protections(d, &acid.target)?;
        let protections =
            crate::spellthief_resistance::energy_protection(d, &acid.target, &protections);
        let mut facts=vec![format!("Vitriolic source {casting}: subsequent 2d6 acid packet, no attack roll, saving throw or spell resistance")];
        let damage = crate::encounter_health::energy_after_resistance(
            &protections,
            pcgen_core::magic::Energy::Acid,
            dice.iter().map(|die| i64::from(*die)).sum(),
            &mut facts,
        );
        let mut state = d.class_play.clone();
        if now == acid.expires {
            state.combat.tactics.vitriolic_acid.remove(casting);
        } else {
            state
                .combat
                .tactics
                .vitriolic_acid
                .get_mut(casting)
                .ok_or("Acid source unavailable")?
                .next_tick = now.checked_add(6).ok_or("Vitriolic tick overflow")?;
        }
        if damage > 0 {
            crate::encounter_health::apply_damage_concentration(
                self,
                d,
                &mut state,
                &acid.target,
                damage,
                massive,
                self.effective_save_bonus(d, &acid.target, pcgen_core::magic::SaveKind::Fortitude)?,
                true,
                &mut facts,
            )?;
        }
        crate::feature_resolution::finish(state, true, facts)
    }
}

impl Engine {
    pub fn record_actor_size_category(
        &self,
        d: &CharacterDraft,
        target: &str,
        size: pcgen_core::tactics::CreatureSize,
    ) -> Result<PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target) {
            return Err("Register the actor before its actual size category".into());
        }
        if target == "self" {
            return Err("Self size is derived from the current character/form; record only external actors here".into());
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .actor_size_categories
            .insert(target.into(), size);
        crate::feature_resolution::finish(state,true,vec![format!("{target}: actual current creature size {size:?} recorded independently of occupied space; update this fact after size changes")])
    }
}

impl Engine {
    pub fn resolve_entropic_ranged_spell(
        &self,
        d: &CharacterDraft,
        casting: &str,
        requires_ranged_attack: bool,
        otherwise_hit: bool,
        percentile: u32,
    ) -> Result<PlayResult, String> {
        if !requires_ranged_attack || !otherwise_hit {
            return Err("This reaction requires an otherwise hitting ranged attack roll, not a range-only or area effect".into());
        }
        if !(1..=100).contains(&percentile) {
            return Err("Supply a ward percentile from 1 to 100".into());
        }
        let event = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or("Register the incoming spell effect first")?;
        if event.ended || event.requires_touch {
            return Err("Require an unresolved incoming ranged spell effect".into());
        }
        let caster = event.caster_actor.as_deref().unwrap_or("self");
        if caster == "self" || !d.class_play.scene.actors.contains_key(caster) {
            return Err("An incoming spell event must identify another registered caster".into());
        }
        let key = format!("{}:self", event.round);
        let check = format!("{casting}:{key}");
        if d.class_play
            .combat
            .tactics
            .external_ranged_spell_wards
            .get(&check)
            != Some(&true)
        {
            return Err("The incoming ranged delivery did not freeze an active Entropic Warding or Aura of Unluck source".into());
        }
        if event.resolved.contains_key(&key)
            || d.class_play
                .combat
                .tactics
                .entropic_ranged_spell_checks
                .contains_key(&check)
        {
            return Err(
                "This incoming spell attack already resolved its ward check or target outcome"
                    .into(),
            );
        }
        let missed = percentile <= 20;
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .entropic_ranged_spell_checks
            .insert(check, missed);
        let mut facts=vec![format!("Incoming ranged spell {casting}: recorded nonvisual 20% ward/unluck percentile {percentile}, missed {missed}; this is not visual concealment and True Seeing does not bypass it")];
        if missed {
            state
                .scene
                .cast_effects
                .get_mut(casting)
                .ok_or("Spell event unavailable")?
                .resolved
                .insert(
                    key.clone(),
                    DefenseOutcome {
                        resisted: false,
                        saved: None,
                        damage: Some(0),
                        effect: "warded".into(),
                        facts: facts.clone(),
                    },
                );
            crate::loyal_death::close_untriggered_spell(
                &mut state,
                casting,
                &key,
                "Captured ward prevented incoming ranged spell contact",
                &mut facts,
            );
        }
        crate::feature_resolution::finish(state, missed, facts)
    }
}
