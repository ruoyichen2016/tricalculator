//! A single charge lifecycle for ordinary touches and Duskblade channeling.
use crate::{
    class_play::PlayResult, CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult,
};
use pcgen_core::{class_play::*, tactics::*};

struct ValidatedHeldTouch<'a> {
    charge: ChannelState,
    casting: &'a CastEffect,
    target: &'a SceneActor,
    snap: CharacterSnapshot,
    finesse_delta: i32,
}

struct TouchIncorporealInput<'a> {
    request: &'a TouchRequest,
    charge: &'a ChannelState,
    casting: &'a CastEffect,
    force_aura: bool,
    percentile: Option<(String, u64, u32)>,
}

enum TouchAttackOutcome {
    Missed(Box<PlayResult>),
    Connected { critical: bool, kiai_bonus: i32 },
}

pub(crate) fn discharge(s: &mut ClassPlay, reason: &str) -> Option<String> {
    s.companions.familiar_touch_designation = None;
    let charge = s.combat.tactics.channel.take()?;
    s.combat.tactics.channel_action_turn = None;
    if let Some(c) = s.scene.cast_effects.get_mut(&charge.casting) {
        c.ended = true;
    }
    Some(format!("{}: charge discharged ({reason})", charge.casting))
}

impl Engine {
    pub(crate) fn arm_touch_charge(&self, s: &mut ClassPlay, key: &str) -> EngineResult<()> {
        let cast = s
            .scene
            .cast_effects
            .get(key)
            .ok_or_else(|| EngineError::invalid_input("Casting unavailable"))?;

        let profile = &self
            .pack()
            .spells
            .values()
            .find(|v| v.name == cast.spell)
            .ok_or_else(|| EngineError::rule_data("Touch profile unavailable"))?
            .profile;
        if profile.range != pcgen_core::magic::SpellRange::Touch {
            return Ok(());
        }
        s.companions.familiar_touch_designation = None;
        let uses = profile
            .touch_uses
            .as_ref()
            .map(|f| crate::spell_impacts::formula(f, cast.caster_level))
            .transpose()?
            .unwrap_or(1);
        let remaining = u32::try_from(uses)
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| EngineError::rule_data("Touch count unavailable"))?;
        s.scene
            .cast_effects
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Casting unavailable"))?
            .requires_touch = true;
        s.combat.tactics.channel = Some(ChannelState {
            casting: key.into(),
            mode: ChargeMode::Touch,
            remaining,
            expires: None,
            targets: Default::default(),
            attacks_used: 0,
            attack_limit: 0,
            attacks_closed: true,
        });
        Ok(())
    }

    pub fn deliver_held_touch(
        &self,
        d: &CharacterDraft,
        r: &TouchRequest,
    ) -> EngineResult<PlayResult> {
        self.deliver_held_touch_with_finesse(d, r, false, 0, "")
    }

    /// Optional Weapon Finesse affects only the attack ability, not spell damage.
    pub fn deliver_held_touch_with_finesse(
        &self,
        d: &CharacterDraft,
        r: &TouchRequest,
        use_finesse: bool,
        shield_check_penalty: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let mut facts = vec![];
        let mut validated = self.validate_held_touch_delivery(
            d,
            r,
            use_finesse,
            shield_check_penalty,
            source,
            &mut facts,
        )?;
        let mut current = d.clone();
        let (critical, kiai_bonus) = if !validated.target.willing && r.defense.target != "self" {
            match self.resolve_unwilling_touch_attack(d, &mut current, r, &validated, &mut facts)? {
                TouchAttackOutcome::Missed(result) => return Ok(*result),
                TouchAttackOutcome::Connected {
                    critical,
                    kiai_bonus,
                } => (critical, kiai_bonus),
            }
        } else {
            facts.push("Willing recipient: touch requires no attack roll".into());
            (false, 0)
        };
        crate::samurai::attach_kiai_damage(
            &mut current.class_play,
            &validated.charge.casting,
            kiai_bonus,
        );
        let result = self.resolve_delivered_spell(
            &current,
            &validated.charge.casting,
            &r.defense,
            critical,
        )?;
        current.class_play = result.state;
        facts.extend(result.facts);
        crate::swashbuckler::spell_critical_abilities(
            d,
            &mut current.class_play,
            &validated.charge.casting,
            &r.defense.target,
            critical,
            &mut facts,
        )?;
        validated.charge.remaining -= 1;
        current
            .class_play
            .scene
            .cast_effects
            .get_mut(&validated.charge.casting)
            .ok_or_else(|| EngineError::rule_failure("Casting disappeared"))?
            .contact_sequence += 1;
        if validated.charge.remaining == 0 {
            current.class_play.combat.tactics.channel = Some(validated.charge);
            if let Some(f) = discharge(&mut current.class_play, "All touches delivered") {
                facts.push(f);
            }
        } else {
            facts.push(format!(
                "{} touches remaining; a save or SR still consumes the delivered touch",
                validated.charge.remaining
            ));
            current.class_play.combat.tactics.channel = Some(validated.charge);
        }
        crate::primitives::sla::finish_checked(current.class_play, true, facts)
    }

    fn validate_held_touch_delivery<'a>(
        &self,
        d: &'a CharacterDraft,
        r: &TouchRequest,
        use_finesse: bool,
        shield_check_penalty: u32,
        source: &str,
        facts: &mut Vec<String>,
    ) -> EngineResult<ValidatedHeldTouch<'a>> {
        if shield_check_penalty > 100
            || !use_finesse && shield_check_penalty != 0
            || use_finesse && (source.trim().is_empty() || source.len() > 4000)
        {
            return Err(EngineError::invalid_input(
                "Choosing touch Weapon Finesse requires bounded actual shield-check penalty and source evidence, including zero when no shield penalty applies",
            ));
        }
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", &r.defense.target)
            .map_err(EngineError::from_legacy)?;
        let charge = d
            .class_play
            .combat
            .tactics
            .channel
            .clone()
            .ok_or_else(|| EngineError::rule_failure("No held touch charge"))?;
        if charge.mode == ChargeMode::FullChannel {
            return Err(EngineError::rule_failure(
                "Full-attack channeling must use its weapon delivery; ordinary touch cannot extend it",
            ));
        }
        let casting = d
            .class_play
            .scene
            .cast_effects
            .get(&charge.casting)
            .ok_or_else(|| EngineError::rule_failure("Casting unavailable"))?;
        if d.class_play
            .companions
            .familiar_touch_designation
            .as_ref()
            .is_some_and(|designation| designation.casting == charge.casting)
        {
            return Err(EngineError::rule_failure(
                "This charge was assigned to the familiar during casting; the master cannot also deliver the same held charge",
            ));
        }
        if casting.ended || charge.remaining == 0 {
            return Err(EngineError::rule_failure("Touch charge exhausted"));
        }
        crate::necromancy::require_actor(&d.class_play, "self")
            .map_err(EngineError::from_legacy)?;
        crate::necromancy::require_actor(&d.class_play, &r.defense.target)
            .map_err(EngineError::from_legacy)?;
        let origin = d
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
            .ok_or_else(|| EngineError::missing_evidence("Unknown touch target"))?;
        if origin.dead
            || origin.unconscious
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
            || crate::combat::condition(&d.class_play, "self", "panicked")
        {
            return Err(EngineError::rule_failure("Caster cannot deliver a touch"));
        }
        if target.dead
            || crate::targeting::distance(origin, target) > origin.touch_reach_feet
            || !matches!(target.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err(EngineError::rule_failure(
                "Touch target dead, blocked or outside reach",
            ));
        }
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err(EngineError::missing_evidence(
                "Character snapshot unavailable",
            ));
        }
        if use_finesse && !crate::weapon_finesse::active(d, &snap) {
            return Err(EngineError::rule_failure(
                "Dexterity-based spell touch attacks require an active Weapon Finesse grant",
            ));
        }
        let finesse_delta = if use_finesse {
            let strength = (*snap
                .stats
                .get("STR")
                .ok_or_else(|| EngineError::missing_evidence("Strength unavailable"))?
                - 10)
                .div_euclid(2);
            let dexterity = (*snap
                .stats
                .get("DEX")
                .ok_or_else(|| EngineError::missing_evidence("Dexterity unavailable"))?
                - 10)
                .div_euclid(2);
            let delta = dexterity - strength - shield_check_penalty as i32;
            facts.push(format!(
                "Weapon Finesse chosen for this spell touch: replace Strength {strength} with Dexterity {dexterity}, shield check penalty -{shield_check_penalty}, attack/confirmation delta {delta}. Spell damage is unchanged. Source: {source}"
            ));
            delta
        } else {
            0
        };
        Ok(ValidatedHeldTouch {
            charge,
            casting,
            target,
            snap,
            finesse_delta,
        })
    }

    fn compute_unwilling_touch_ac(
        &self,
        d: &CharacterDraft,
        target: &str,
        caster_spirit: Option<bool>,
        invisible_ac: i32,
        invisible_denied: bool,
    ) -> EngineResult<i32> {
        let base_ac = d
            .class_play
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Target touch AC unavailable"))?
            .touch_ac;
        Ok(base_ac - crate::dark_companion::penalty(d, target)
            + invisible_ac
            + crate::feature_resolution::feint_ac_delta(d, target, invisible_denied)?
            + self
                .spirit_circle_recipient_ac_delta(d, target, caster_spirit)
                .map_err(EngineError::from_legacy)?
            + crate::combat::stunned_ac_delta(&d.class_play, target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::helpless_ac_delta(&d.class_play, target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::blinded_ac_delta(&d.class_play, target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::prone_ac_delta(&d.class_play, target, true)
            + crate::necromancy::ability_delta(&d.class_play, target, "DEX")
                .map_err(EngineError::from_legacy)?
            + self.inspire_heroics_ac_bonus(
                d,
                target,
                crate::feature_resolution::feint_applies(d, target),
            ))
    }

    fn resolve_unwilling_touch_attack(
        &self,
        d: &CharacterDraft,
        current: &mut CharacterDraft,
        r: &TouchRequest,
        validated: &ValidatedHeldTouch<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<TouchAttackOutcome> {
        let charge = &validated.charge;
        let casting = validated.casting;
        let snap = &validated.snap;
        let force_aura = crate::divine_mind::force_attack_available(d, "self");
        crate::combat::require_confused_spell_target(d, &r.defense.target)
            .map_err(EngineError::from_legacy)?;
        let (invisible_attack, invisible_ac, invisible_denied) =
            crate::ninja_ghost::invisible_melee_terms(d, &r.defense.target)
                .map_err(EngineError::from_legacy)?;
        let die = r
            .roll
            .filter(|n| (1..=20).contains(n))
            .ok_or_else(|| EngineError::invalid_input("Touch attack d20 required"))?;
        let ac = self.compute_unwilling_touch_ac(
            d,
            &r.defense.target,
            casting.caster_spirit,
            invisible_ac,
            invisible_denied,
        )?;
        let flank_delta = crate::swashbuckler::melee_flank_delta(d, &r.defense.target)?;
        let kiai_bonus = crate::samurai::kiai_bonus(d);
        crate::samurai::consume_kiai(&mut current.class_play, kiai_bonus, facts);
        let power_penalty = crate::object_sunder::power_attack_penalty(d);
        let generic_attack = [
            "ALL",
            "TOHIT",
            "TOHIT.MELEE",
            "COMBAT.TOHIT",
            "COMBAT.TOHIT.MELEE",
        ]
        .iter()
        .map(|key| snap.attack_bonuses.get(*key).copied().unwrap_or(0))
        .sum::<i32>();
        let bonus = crate::divine_mind::justice_attack_bonus(d, "self", &r.defense.target)
            + validated.finesse_delta
            + kiai_bonus
            + snap.melee_attack
            + invisible_attack
            + generic_attack
            + flank_delta
            + crate::combat::helpless_melee_bonus(&d.class_play, &r.defense.target)
            + crate::feature_resolution::knight_code_delta(d, "self")
            + crate::paladin::mount_death_penalty(d)
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            - crate::combat::attack_condition_penalty(&d.class_play, "self")
            - crate::combat::prone_melee_penalty(&d.class_play, "self")
            - power_penalty;
        let lucky = current.class_play.combat.tactics.next_lucky_attack.take();
        let die = crate::swashbuckler::lucky_attack_roll(
            d,
            &mut current.class_play,
            crate::swashbuckler::LuckyAttackRoll {
                queued: lucky.as_ref(),
                target: &r.defense.target,
                phase: pcgen_core::tactics::LuckyAttackPhase::Attack,
                original: die,
                bonus,
                ac,
            },
            facts,
        )?;
        crate::rogue_strike::require_supported_lurk_delivery(d)?;
        crate::object_sunder::note_attack_roll(&mut current.class_play);
        facts.push(format!(
            "Melee touch d20 {die} + {bonus} vs touch AC {ac}; includes current Power Attack penalty -{power_penalty}; no weapon damage or Power Attack spell-damage bonus"
        ));
        crate::feature_resolution::consume_feint(&mut current.class_play, &r.defense.target, facts);
        let incorporeal_percentile = current.class_play.spirit.next_incorporeal_melee.take();
        crate::combat::note_confusion_attack(d, &mut current.class_play, "self", &r.defense.target);
        if let Some(flank) = current.class_play.combat.tactics.next_melee_flank.take() {
            facts.push(format!(
                "Queued melee flank {} consumed; touch attack/confirmation adjustment {flank_delta}",
                flank.target
            ));
        }
        if validated.target.body != TargetBody::Object {
            crate::warlock_skill_invocations::break_walk_unseen(&mut current.class_play, facts);
        }
        let attack_hit = die != 1 && (die == 20 || die as i32 + bonus >= ac);
        let blind_miss = crate::combat::blind_melee_missed(
            self,
            d,
            &mut current.class_play,
            &r.defense.target,
            attack_hit,
            facts,
        )
        .map_err(EngineError::from_legacy)?;
        if !attack_hit || blind_miss {
            facts.push("Touch missed; charge retained without spending another slot".into());
            return Ok(TouchAttackOutcome::Missed(Box::new(
                crate::primitives::sla::finish_checked(
                    current.class_play.clone(),
                    true,
                    std::mem::take(facts),
                )?,
            )));
        }
        self.record_touch_incorporeal_defense(
            d,
            current,
            TouchIncorporealInput {
                request: r,
                charge,
                casting,
                force_aura,
                percentile: incorporeal_percentile,
            },
            facts,
        )?;
        let critical = if die == 20
            && casting.damage_bounds.is_some()
            && !crate::spirit_form::incorporeal(&d.class_play, &r.defense.target)
            && !crate::combat::immune(&d.class_play, &r.defense.target, BodyImmunity::CriticalHits)
        {
            let confirm = r
                .confirmation
                .filter(|n| (1..=20).contains(n))
                .ok_or_else(|| {
                    EngineError::invalid_input("Touch critical threat requires confirmation d20")
                })?;
            let confirmation_bonus =
                bonus + crate::divine_mind::critical_confirmation_bonus(d, "self", facts);
            let confirm = crate::swashbuckler::lucky_attack_roll(
                d,
                &mut current.class_play,
                crate::swashbuckler::LuckyAttackRoll {
                    queued: lucky.as_ref(),
                    target: &r.defense.target,
                    phase: pcgen_core::tactics::LuckyAttackPhase::Confirmation,
                    original: confirm,
                    bonus: confirmation_bonus,
                    ac,
                },
                facts,
            )?;
            let confirmed = confirm == 20
                || confirm != 1 && confirm as i64 + i64::from(confirmation_bonus) >= i64::from(ac);
            facts.push(format!(
                "Touch critical confirmed: {confirmed}; use the full spell damage dice total"
            ));
            confirmed
        } else {
            false
        };
        Ok(TouchAttackOutcome::Connected {
            critical,
            kiai_bonus,
        })
    }

    fn record_touch_incorporeal_defense(
        &self,
        d: &CharacterDraft,
        current: &mut CharacterDraft,
        input: TouchIncorporealInput<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let TouchIncorporealInput {
            request: r,
            charge,
            casting,
            force_aura,
            percentile: incorporeal_percentile,
        } = input;
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.id.eq_ignore_ascii_case(&casting.spell)
                    || spell.name.eq_ignore_ascii_case(&casting.spell)
            })
            .ok_or_else(|| EngineError::rule_data("Native touch spell definition unavailable"))?;
        if casting.damage_bounds.is_some()
            && casting.hit_point_damage != Some(false)
            && crate::spirit_shaman::incorporeal_damage_ignore_active(
                &d.class_play,
                &r.defense.target,
            )
            && !crate::spirit_form::incorporeal(&d.class_play, "self")
            && casting.damage_kind != Some(pcgen_core::combat::DamageKind::NegativeEnergy)
            && !definition
                .descriptors
                .iter()
                .any(|descriptor| descriptor.eq_ignore_ascii_case("Force"))
        {
            let die = if force_aura {
                None
            } else {
                Some(
                    incorporeal_percentile
                        .filter(|(target, seconds, _)| {
                            target == &r.defense.target
                                && *seconds == d.class_play.scene.encounter.seconds
                        })
                        .map(|(_, _, die)| die)
                        .ok_or_else(|| {
                            EngineError::missing_evidence(
                                "Queue the actual current touch target's separate incorporeal damage-ignore percentile",
                            )
                        })?,
                )
            };
            let ignored = die.is_some_and(|die| die <= 50);
            let key = format!(
                "{}:touch-{}:{}",
                charge.casting, casting.contact_sequence, r.defense.target
            );
            if current
                .class_play
                .scene
                .touch_incorporeal_defenses
                .contains_key(&key)
            {
                return Err(EngineError::rule_failure(
                    "This touch contact already has an incorporeal defense result",
                ));
            }
            current.class_play.scene.touch_incorporeal_defenses.insert(
                key,
                pcgen_core::magic::TouchIncorporealDefense {
                    casting: charge.casting.clone(),
                    contact: casting.contact_sequence,
                    target: r.defense.target.clone(),
                    seconds: d.class_play.scene.encounter.seconds,
                    force_aura,
                    die,
                    ignored,
                },
            );
            facts.push(format!(
                "Touch contact incorporeal defense: Force aura {force_aura}, separate percentile {die:?}, HP damage ignored {ignored}. Concealment and non-HP effects remain separate."
            ));
        }
        Ok(())
    }

    /// Physical contact with an object consumes the charge even if that object is ineligible.
    pub fn record_charge_object_contact(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        if d.class_play.companions.familiar_touch_designation.is_some() {
            return Err(EngineError::not_implemented(
                "The familiar holds this charge; master object contact cannot discharge it. Familiar-specific accidental object contact remains unimplemented",
            ));
        }
        let mut state = d.class_play.clone();
        if state
            .combat
            .tactics
            .channel
            .as_ref()
            .is_some_and(|c| c.mode == ChargeMode::FullChannel)
        {
            return Err(EngineError::rule_failure(
                "Use full-attack weapon delivery or advance to round end",
            ));
        }
        let charge = state
            .combat
            .tactics
            .channel
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("No held charge"))?;
        charge.remaining -= 1;
        let mut facts =
            vec!["Incidental object contact: one touch expended; no target effect inferred".into()];
        if charge.remaining == 0 {
            if let Some(f) = discharge(&mut state, "Incidental object contact") {
                facts.push(f);
            }
        }
        crate::primitives::sla::finish_checked(state, true, facts)
    }
}
