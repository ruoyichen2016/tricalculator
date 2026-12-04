//! A single charge lifecycle for ordinary touches and Duskblade channeling.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::*, tactics::*};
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
    pub(crate) fn arm_touch_charge(&self, s: &mut ClassPlay, key: &str) -> Result<(), String> {
        let cast = s.scene.cast_effects.get(key).ok_or("Casting unavailable")?;

        let profile = &self
            .pack()
            .spells
            .values()
            .find(|v| v.name == cast.spell)
            .ok_or("Touch profile unavailable")?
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
            .ok_or("Touch count unavailable")?;
        s.scene
            .cast_effects
            .get_mut(key)
            .ok_or("Casting unavailable")?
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
    ) -> Result<PlayResult, String> {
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
    ) -> Result<PlayResult, String> {
        if shield_check_penalty > 100
            || !use_finesse && shield_check_penalty != 0
            || use_finesse && (source.trim().is_empty() || source.len() > 4000)
        {
            return Err("Choosing touch Weapon Finesse requires bounded actual shield-check penalty and source evidence, including zero when no shield penalty applies".into());
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", &r.defense.target)?;
        let mut charge = d
            .class_play
            .combat
            .tactics
            .channel
            .clone()
            .ok_or("No held touch charge")?;
        if charge.mode == ChargeMode::FullChannel {
            return Err("Full-attack channeling must use its weapon delivery; ordinary touch cannot extend it".into());
        }
        let casting = d
            .class_play
            .scene
            .cast_effects
            .get(&charge.casting)
            .ok_or("Casting unavailable")?;
        if d.class_play
            .companions
            .familiar_touch_designation
            .as_ref()
            .is_some_and(|designation| designation.casting == charge.casting)
        {
            return Err("This charge was assigned to the familiar during casting; the master cannot also deliver the same held charge".into());
        }
        if casting.ended || charge.remaining == 0 {
            return Err("Touch charge exhausted".into());
        }
        let mut current = d.clone();
        let mut facts = vec![];
        let force_aura = crate::divine_mind::force_attack_available(d, "self");
        crate::necromancy::require_actor(&d.class_play, "self")?;
        crate::necromancy::require_actor(&d.class_play, &r.defense.target)?;
        let origin = d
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
            .ok_or("Unknown touch target")?;
        if origin.dead
            || origin.unconscious
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
            || crate::combat::condition(&d.class_play, "self", "panicked")
        {
            return Err("Caster cannot deliver a touch".into());
        }
        if target.dead
            || crate::targeting::distance(origin, target) > origin.touch_reach_feet
            || !matches!(target.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err("Touch target dead, blocked or outside reach".into());
        }
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err("Character snapshot unavailable".into());
        }
        if use_finesse && !crate::weapon_finesse::active(d, &snap) {
            return Err(
                "Dexterity-based spell touch attacks require an active Weapon Finesse grant".into(),
            );
        }
        let finesse_delta = if use_finesse {
            let strength =
                (*snap.stats.get("STR").ok_or("Strength unavailable")? - 10).div_euclid(2);
            let dexterity =
                (*snap.stats.get("DEX").ok_or("Dexterity unavailable")? - 10).div_euclid(2);
            let delta = dexterity - strength - shield_check_penalty as i32;
            facts.push(format!("Weapon Finesse chosen for this spell touch: replace Strength {strength} with Dexterity {dexterity}, shield check penalty -{shield_check_penalty}, attack/confirmation delta {delta}. Spell damage is unchanged. Source: {source}"));
            delta
        } else {
            0
        };
        let mut critical = false;
        let mut kiai_bonus = 0;
        if !target.willing && r.defense.target != "self" {
            crate::combat::require_confused_spell_target(d, &r.defense.target)?;
            let (invisible_attack, invisible_ac, invisible_denied) =
                crate::ninja_ghost::invisible_melee_terms(d, &r.defense.target)?;
            let die = r
                .roll
                .filter(|n| (1..=20).contains(n))
                .ok_or("Touch attack d20 required")?;
            let ac = d
                .class_play
                .scene
                .encounter
                .combat
                .get(&r.defense.target)
                .ok_or("Target touch AC unavailable")?
                .touch_ac
                - crate::dark_companion::penalty(d, &r.defense.target)
                + invisible_ac
                + crate::feature_resolution::feint_ac_delta(
                    d,
                    &r.defense.target,
                    invisible_denied,
                )?
                + self.spirit_circle_recipient_ac_delta(
                    d,
                    &r.defense.target,
                    casting.caster_spirit,
                )?
                + crate::combat::stunned_ac_delta(&d.class_play, &r.defense.target)?
                + crate::combat::helpless_ac_delta(&d.class_play, &r.defense.target)?
                + crate::combat::blinded_ac_delta(&d.class_play, &r.defense.target)?
                + crate::combat::prone_ac_delta(&d.class_play, &r.defense.target, true)
                + crate::necromancy::ability_delta(&d.class_play, &r.defense.target, "DEX")?
                + self.inspire_heroics_ac_bonus(
                    d,
                    &r.defense.target,
                    crate::feature_resolution::feint_applies(d, &r.defense.target),
                );
            let flank_delta = crate::swashbuckler::melee_flank_delta(d, &r.defense.target)?;
            kiai_bonus = crate::samurai::kiai_bonus(d);
            crate::samurai::consume_kiai(&mut current.class_play, kiai_bonus, &mut facts);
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
                + finesse_delta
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
                &mut facts,
            )?;
            crate::rogue_strike::require_supported_lurk_delivery(d)?;
            crate::object_sunder::note_attack_roll(&mut current.class_play);
            facts.push(format!(
                "Melee touch d20 {die} + {bonus} vs touch AC {ac}; includes current Power Attack penalty -{power_penalty}; no weapon damage or Power Attack spell-damage bonus"
            ));
            crate::feature_resolution::consume_feint(
                &mut current.class_play,
                &r.defense.target,
                &mut facts,
            );
            let incorporeal_percentile = current.class_play.spirit.next_incorporeal_melee.take();
            crate::combat::note_confusion_attack(
                d,
                &mut current.class_play,
                "self",
                &r.defense.target,
            );
            if let Some(flank) = current.class_play.combat.tactics.next_melee_flank.take() {
                facts.push(format!("Queued melee flank {} consumed; touch attack/confirmation adjustment {flank_delta}",flank.target));
            }
            if target.body != TargetBody::Object {
                crate::warlock_skill_invocations::break_walk_unseen(
                    &mut current.class_play,
                    &mut facts,
                );
            }
            let attack_hit = die != 1 && (die == 20 || die as i32 + bonus >= ac);
            let blind_miss = crate::combat::blind_melee_missed(
                self,
                d,
                &mut current.class_play,
                &r.defense.target,
                attack_hit,
                &mut facts,
            )?;
            if !attack_hit || blind_miss {
                facts.push("Touch missed; charge retained without spending another slot".into());
                return crate::feature_resolution::finish(current.class_play, true, facts);
            }
            let definition = self
                .pack()
                .spells
                .values()
                .find(|spell| {
                    spell.id.eq_ignore_ascii_case(&casting.spell)
                        || spell.name.eq_ignore_ascii_case(&casting.spell)
                })
                .ok_or("Native touch spell definition unavailable")?;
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
                    Some(incorporeal_percentile.filter(|(target,seconds,_)|target==&r.defense.target && *seconds==d.class_play.scene.encounter.seconds).map(|(_,_,die)|die).ok_or("Queue the actual current touch target's separate incorporeal damage-ignore percentile")?)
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
                    return Err(
                        "This touch contact already has an incorporeal defense result".into(),
                    );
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
                facts.push(format!("Touch contact incorporeal defense: Force aura {force_aura}, separate percentile {die:?}, HP damage ignored {ignored}. Concealment and non-HP effects remain separate."));
            }
            if die == 20
                && casting.damage_bounds.is_some()
                && !crate::spirit_form::incorporeal(&d.class_play, &r.defense.target)
                && !crate::combat::immune(
                    &d.class_play,
                    &r.defense.target,
                    BodyImmunity::CriticalHits,
                )
            {
                let confirm = r
                    .confirmation
                    .filter(|n| (1..=20).contains(n))
                    .ok_or("Touch critical threat requires confirmation d20")?;
                let confirmation_bonus =
                    bonus + crate::divine_mind::critical_confirmation_bonus(d, "self", &mut facts);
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
                    &mut facts,
                )?;
                critical = confirm == 20
                    || confirm != 1
                        && confirm as i64 + i64::from(confirmation_bonus) >= i64::from(ac);
                facts.push(format!(
                    "Touch critical confirmed: {critical}; use the full spell damage dice total"
                ));
            }
        } else {
            facts.push("Willing recipient: touch requires no attack roll".into());
        }
        crate::samurai::attach_kiai_damage(&mut current.class_play, &charge.casting, kiai_bonus);
        let result =
            self.resolve_delivered_spell(&current, &charge.casting, &r.defense, critical)?;
        current.class_play = result.state;
        facts.extend(result.facts);
        crate::swashbuckler::spell_critical_abilities(
            d,
            &mut current.class_play,
            &charge.casting,
            &r.defense.target,
            critical,
            &mut facts,
        )?;
        charge.remaining -= 1;
        current
            .class_play
            .scene
            .cast_effects
            .get_mut(&charge.casting)
            .ok_or("Casting disappeared")?
            .contact_sequence += 1;
        if charge.remaining == 0 {
            current.class_play.combat.tactics.channel = Some(charge);
            if let Some(f) = discharge(&mut current.class_play, "All touches delivered") {
                facts.push(f);
            }
        } else {
            facts.push(format!(
                "{} touches remaining; a save or SR still consumes the delivered touch",
                charge.remaining
            ));
            current.class_play.combat.tactics.channel = Some(charge);
        }
        crate::feature_resolution::finish(current.class_play, true, facts)
    }
    /// Physical contact with an object consumes the charge even if that object is ineligible.
    pub fn record_charge_object_contact(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        if d.class_play.companions.familiar_touch_designation.is_some() {
            return Err("The familiar holds this charge; master object contact cannot discharge it. Familiar-specific accidental object contact remains unimplemented".into());
        }
        let mut state = d.class_play.clone();
        if state
            .combat
            .tactics
            .channel
            .as_ref()
            .is_some_and(|c| c.mode == ChargeMode::FullChannel)
        {
            return Err("Use full-attack weapon delivery or advance to round end".into());
        }
        let charge = state
            .combat
            .tactics
            .channel
            .as_mut()
            .ok_or("No held charge")?;
        charge.remaining -= 1;
        let mut facts =
            vec!["Incidental object contact: one touch expended; no target effect inferred".into()];
        if charge.remaining == 0 {
            if let Some(f) = discharge(&mut state, "Incidental object contact") {
                facts.push(f);
            }
        }
        crate::feature_resolution::finish(state, true, facts)
    }
}
