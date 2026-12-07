//! Executable PHB II tactical actions use shared saves, mitigation and HP transitions.
use crate::{class_features::ResolvedClassFeature, class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::*, magic::*};
pub(crate) fn refresh_challenge_expiry(state: &mut ClassPlay) {
    let now = state.scene.encounter.seconds;
    if state
        .combat
        .tactics
        .fighting
        .as_ref()
        .is_some_and(|challenge| challenge.expires <= now)
    {
        state.combat.tactics.fighting = None;
    }
    state.combat.tactics.mettle.retain(|_, until| *until > now);
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct NativeKnightDefeat<'a> {
    pub(crate) attacker: &'a str,
    pub(crate) original_target: &'a str,
    pub(crate) event: &'a str,
    pub(crate) before: i64,
    pub(crate) after: i64,
}

pub(crate) fn record_native_knight_defeat(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    defeat: NativeKnightDefeat<'_>,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let NativeKnightDefeat {
        attacker,
        original_target,
        event,
        before,
        after,
    } = defeat;
    if !crate::knight_defense::lawful(d)
        || d.level_in_class("Knight") == 0
        || attacker == "self"
        || before < 0
        || after > 0
        || after >= before
    {
        return Ok(());
    }
    if let Some(record) = state.combat.knight_defeats.get(event) {
        if record.attacker == attacker
            && record.original_target.as_deref() == Some(original_target)
            && record.before == before
            && record.after == after
            && record.seconds == state.scene.encounter.seconds
        {
            return Ok(());
        }
        return Err(
            "This Knight defeat identity has different original damage/source evidence".into(),
        );
    }
    let now = state.scene.encounter.seconds;
    let lost = state
        .combat
        .tactics
        .fighting
        .as_ref()
        .is_some_and(|challenge| challenge.target == attacker && challenge.expires > now);
    let gained = original_target == "self"
        && state
            .combat
            .tactics
            .mettle
            .get(attacker)
            .is_some_and(|until| *until > now)
        && !state.combat.tactics.mettle_reward;
    if !lost && !gained {
        return Ok(());
    }
    if lost {
        let used = state
            .scene
            .resources
            .daily
            .get("Knight: Knight's Challenge")
            .copied()
            .unwrap_or(0);
        state.scene.resources.daily.insert(
            "Knight: Knight's Challenge".into(),
            used.checked_add(2)
                .ok_or("Fighting Challenge defeat expenditure overflow")?,
        );
        state.combat.tactics.fighting = None;
    }
    if gained {
        state.combat.tactics.mettle_reward = true;
        state.combat.tactics.extra_challenge = state
            .combat
            .tactics
            .extra_challenge
            .checked_add(1)
            .ok_or("Test of Mettle reward overflow")?;
    }
    state.combat.knight_defeats.insert(event.into(),pcgen_core::knight_defeat::KnightDefeat {original_target:Some(original_target.into()),attacker:attacker.into(),before,after,seconds:now,lost_uses:if lost {2} else {0},gained_use:gained,source:"Actual native HP damage before a subsequent immediate healing reaction; any survival payment already made remains spent. Mettle reward requires the actual original attack to target the knight".into()});
    facts.push(format!("Native Knight defeat {event}, source {attacker}: HP {before} -> {after}; Fighting Challenge extra uses lost {}, Test of Mettle daily reward {gained}. Actual survival does not negate the HP defeat; this event cannot be charged twice.",if lost {2} else {0}));
    Ok(())
}
impl Engine {
    pub(crate) fn resolve_breath(
        &self,
        d: &CharacterDraft,
        r: &FeatureRequest,
        f: &ResolvedClassFeature,
    ) -> Result<PlayResult, String> {
        if f.class_id.eq_ignore_ascii_case("Dragon Shaman") {
            crate::dragon_aura::require_power(self.pack(), d)?;
            crate::spellthief::require_supernatural_use(d, "self")?;
        }
        crate::native_charge::require_ordinary_action(d)?;
        let mut s = d.class_play.clone();
        let mut facts = vec!["Breath Weapon: standard action".into()];
        let key = format!("{}: {}", f.class_id, f.name);
        if s.scene
            .encounter
            .cooldowns
            .get(&key)
            .is_some_and(|until| *until > s.scene.encounter.seconds)
        {
            return Err("Breath weapon is recharging".into());
        }
        let m = self
            .class_magic(&f.class_id)
            .ok_or("Class magic unavailable")?;
        let rule = m
            .choices
            .iter()
            .find(|c| c.options.iter().any(|o| o.breath.is_some()))
            .and_then(|c| {
                d.choices
                    .get(&c.key)
                    .and_then(|selected| c.options.iter().find(|o| &o.value == selected))
            })
            .and_then(|o| o.breath.as_ref())
            .ok_or("Choose a valid totem dragon")?;
        let value = |key: &str| {
            f.values
                .get(key)
                .copied()
                .ok_or_else(|| format!("Breath rule missing {key}"))
        };
        let dice = i64::from(value("damage_d6")?);
        let amount = r
            .damage_roll
            .filter(|n| *n >= dice && *n <= 6 * dice)
            .ok_or("Supply a valid shared breath damage roll")?;
        let recharge = r
            .opposed_roll
            .filter(|n| (1..=4).contains(n))
            .ok_or("Supply a recharge d4")?;
        let range = value(if rule.cone { "cone_feet" } else { "line_feet" })? as u32;
        let direction = match r.target.as_str() {
            "east" => (1i64, 0i64),
            "west" => (-1, 0),
            "north" => (0, -1),
            "south" => (0, 1),
            _ => return Err("Choose a cardinal breath direction".into()),
        };
        let origin = s.scene.actors.get("self").ok_or("Register self")?.clone();
        if origin.dead || origin.unconscious || crate::bard::fascinated(d, "self") {
            return Err(
                "A conscious, unfascinated caster is required to use a breath weapon".into(),
            );
        }
        if origin.space != 1 {
            return Err("Choose a 5-foot origin before resolving this breath template".into());
        }
        let targets: Vec<_> = s
            .scene
            .actors
            .iter()
            .filter(|(id, a)| {
                if id.as_str() == "self"
                    || a.dead
                    || crate::monk_actions::require_same_plane(&s, "self", id).is_err()
                    || !matches!(a.path, TargetPath::Clear | TargetPath::Obscured)
                {
                    return false;
                }
                (0..a.space).any(|x| {
                    (0..a.space).any(|y| {
                        let dx = i64::from(a.x) + i64::from(x) - i64::from(origin.x);
                        let dy = i64::from(a.y) + i64::from(y) - i64::from(origin.y);
                        let forward = dx * direction.0 + dy * direction.1;
                        let side = dx * direction.1 - dy * direction.0;
                        let distance = (dx.abs().max(dy.abs()) + dx.abs().min(dy.abs()) / 2) * 5;
                        forward > 0
                            && distance <= i64::from(range)
                            && if rule.cone {
                                side.abs() <= forward
                            } else {
                                side == 0
                            }
                    })
                })
            })
            .map(|(id, _)| id.clone())
            .collect();
        // Commit this action only once for the entire template, including an
        // empty area or targets immune to its energy. Errors remain atomic.
        crate::reactive_actions::spend_standard_action(&mut s)?;
        for target in targets {
            crate::necromancy::require_actor(&s, &target)?;
            let actor = s.scene.actors[&target].clone();
            let resolved_protections = self.encounter_protections(d, &target)?;
            let p = &resolved_protections;
            let immune = p.immunity.contains(&rule.energy);
            let saved = if immune {
                false
            } else {
                self.effective_save(
                    d,
                    &target,
                    SaveKind::Reflex,
                    value("reflex_dc")?,
                    r.saves.get(&target).copied(),
                    &mut facts,
                )?
            };
            let evade = self.evasion_with_freedom(d, &s, &target, &actor, p);
            let n = if saved && evade && p.evasion != Evasion::None {
                0
            } else if saved || evade && p.evasion == Evasion::Improved {
                amount / 2
            } else {
                amount
            };
            let energy_protection = crate::spellthief_resistance::energy_protection(d, &target, p);
            let n = crate::encounter_health::energy_after_resistance(
                &energy_protection,
                rule.energy,
                n,
                &mut facts,
            );
            if n > 0 {
                let fort = self.effective_save_bonus(d, &target, SaveKind::Fortitude)?;
                crate::encounter_health::apply_damage(
                    self,
                    d,
                    &mut s,
                    crate::encounter_health::DamagePacket {
                        target: &target,
                        damage: n,
                        massive: r.massive_rolls.get(&target).copied(),
                        fort,
                    },
                    &mut facts,
                )?;
            }
        }
        let ready = s
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(recharge) * 6)
            .ok_or("Breath recharge time overflow")?;
        s.scene.encounter.cooldowns.insert(key, ready);
        facts.push(format!(
            "Shared {}d6 roll {amount}; {:?} {}; recharge {recharge} rounds",
            dice,
            rule.energy,
            if rule.cone { "cone" } else { "line" }
        ));
        crate::feature_resolution::finish(s, true, facts).map_err(Into::into)
    }
}
use pcgen_core::tactics::*;
impl Engine {
    pub fn save_tactical_facts(
        &self,
        d: &CharacterDraft,
        target: &str,
        f: TacticalFacts,
    ) -> Result<PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target)
            || !f.challenge_rating.is_finite()
            || !(0.0..=1000.0).contains(&f.challenge_rating)
            || f.armor_class.unsigned_abs() > 1000
        {
            return Err("Register actor and bounded CR / AC".into());
        }
        let mut s = d.class_play.clone();
        s.combat.tactics.actors.insert(target.into(), f);
        crate::feature_resolution::finish(s, true, vec![format!("{target}: tactical facts saved")])
            .map_err(Into::into)
    }
    pub(crate) fn resolve_knight_challenge(
        &self,
        d: &CharacterDraft,
        r: &FeatureRequest,
        f: &ResolvedClassFeature,
        mode: ChallengeMode,
    ) -> Result<PlayResult, String> {
        if !crate::knight_defense::lawful(d) {
            return Err(
                "Nonlawful ex-knights cannot use challenge-dependent class abilities (PHB II p.30)"
                    .into(),
            );
        }
        let mut s = d.class_play.clone();
        let mut facts = vec![format!("{}: swift action", f.name)];
        let resource = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| f.class_id == "Knight" && f.name == "Knight's Challenge")
            .ok_or("Knight's Challenge not acquired")?;
        let cap = resource
            .daily_uses
            .ok_or("Challenge daily budget unavailable")?
            .checked_add(s.combat.tactics.extra_challenge)
            .ok_or("Challenge daily budget overflow")?;
        let spent = s
            .scene
            .resources
            .daily
            .entry("Knight: Knight's Challenge".into())
            .or_default();
        if *spent >= cap {
            return Err("No knight's challenges remaining".into());
        }
        *spent += 1;
        let origin = s.scene.actors.get("self").ok_or("Register self")?.clone();
        if origin.dead
            || origin.unconscious
            || crate::bard::fascinated(d, "self")
            || ["dazed", "stunned", "paralyzed"]
                .iter()
                .any(|name| crate::combat::condition(&s, "self", name))
        {
            return Err("A conscious capable knight is required to issue a challenge".into());
        }
        // All three challenge modes share the same actual-turn swift budget,
        // even when no creature is eligible or all targets resist the effect.
        if s.combat.tactics.reactive_actions.is_some() {
            crate::reactive_actions::spend_swift(&mut s)?;
        }
        let now = s.scene.encounter.seconds;
        let targets = if mode == ChallengeMode::Fighting {
            if r.target == "self" {
                return Err("A fighting challenge requires another creature".into());
            }
            crate::monk_actions::require_same_plane(&s, "self", &r.target)?;
            if let Some(active) = &s.combat.tactics.fighting {
                if active.expires > now
                    && !s.scene.actors.get(&active.target).is_none_or(|a| a.dead)
                    && !s
                        .combat
                        .tactics
                        .actors
                        .get(&active.target)
                        .is_some_and(|a| a.fled)
                {
                    return Err("The original fighting challenge foe is still active".into());
                }
            }
            vec![r.target.clone()]
        } else {
            s.scene
                .actors
                .iter()
                .filter(|(id, a)| {
                    id.as_str() != "self"
                        && crate::monk_actions::require_same_plane(&s, "self", id).is_ok()
                        && (mode == ChallengeMode::Daunting || !a.allied)
                        && !a.dead
                        && a.path == TargetPath::Clear
                        && crate::targeting::distance(&origin, a) <= 100
                })
                .map(|(id, _)| id.clone())
                .collect()
        };
        let duration = if mode == ChallengeMode::Daunting {
            let ruling = r.duration_ruling.as_ref().ok_or(
                "PHB II does not specify Daunting Challenge duration; supply a duration ruling",
            )?;
            if ruling.rounds == 0 || ruling.reason.trim().is_empty() {
                return Err("Duration ruling requires positive rounds and a reason".into());
            }
            let seconds = ruling
                .rounds
                .checked_mul(6)
                .ok_or("Duration is too large")?;
            facts.push(format!(
                "Daunting Challenge duration ruling: {} rounds ({})",
                ruling.rounds, ruling.reason
            ));
            u64::from(seconds)
        } else {
            let rounds = *f
                .values
                .get("duration_rounds")
                .ok_or("Challenge duration unavailable")?;
            u64::try_from(rounds)
                .ok()
                .filter(|rounds| *rounds > 0)
                .and_then(|rounds| rounds.checked_mul(6))
                .ok_or("Challenge requires a positive bounded duration")?
        };
        let expires = now
            .checked_add(duration)
            .ok_or("Challenge expiry overflow")?;
        let condition_seconds =
            u32::try_from(duration).map_err(|_| "Challenge condition duration is too large")?;
        for target in targets {
            crate::necromancy::require_actor(&s, &target)?;
            let actor = s
                .scene
                .actors
                .get(&target)
                .ok_or("Unknown challenge target")?;
            let c = s
                .scene
                .encounter
                .combat
                .get(&target)
                .ok_or("Record target Intelligence")?;
            let t = s
                .combat
                .tactics
                .actors
                .get(&target)
                .ok_or("Record target challenge rating and language")?;
            let strong = t.challenge_rating >= f64::from(d.total_level()) - 2.0;
            let hears = t.hears
                && !crate::combat::condition(&s, &target, "deafened")
                && !crate::combat::condition(&s, &target, "deaf");
            let eligible = c.intelligence >= 5
                && t.language
                && !actor.dead
                && !t.fled
                && if mode == ChallengeMode::Daunting {
                    !strong && hears
                } else {
                    strong && (mode == ChallengeMode::Fighting || hears)
                };
            if !eligible {
                facts.push(format!(
                    "{target}: ineligible; challenge expenditure remains spent"
                ));
                continue;
            }
            if mode == ChallengeMode::Fighting {
                let bonus = *f
                    .values
                    .get("fighting_bonus")
                    .ok_or("Fighting bonus unavailable")?;
                s.combat.tactics.fighting = Some(FightingChallenge {
                    target: target.clone(),
                    bonus,
                    expires,
                });
                facts.push(format!("{target}: +{bonus} morale to attacks and damage against this foe; +{bonus} morale to Will saves"));
                continue;
            }
            let used = if mode == ChallengeMode::Mettle {
                &mut s.combat.tactics.mettle_used
            } else {
                &mut s.combat.tactics.daunting_used
            };
            if !used.insert(target.clone()) {
                facts.push(format!(
                    "{target}: already targeted by this challenge today"
                ));
                continue;
            }
            if mode == ChallengeMode::Daunting
                && (c.fear_immune
                    || crate::combat::immune(&s, &target, BodyImmunity::MindAffecting)
                    || crate::paladin::fear_immune(d, &target))
            {
                facts.push(format!("{target}: immune to fear or mind-affecting fear; the issued challenge and daily target attempt remain spent"));
                continue;
            }
            let dc = *f.values.get("will_dc").ok_or("Challenge DC unavailable")?;
            let saved = if mode == ChallengeMode::Daunting {
                self.effective_fear_save(
                    d,
                    &target,
                    SaveKind::Will,
                    dc,
                    r.saves.get(&target).copied(),
                    &mut facts,
                )?
            } else {
                self.effective_save(
                    d,
                    &target,
                    SaveKind::Will,
                    dc,
                    r.saves.get(&target).copied(),
                    &mut facts,
                )?
            };
            if !saved {
                if mode == ChallengeMode::Mettle {
                    s.combat.tactics.mettle.insert(target.clone(), expires);
                    facts.push(format!("{target}: must prefer attacking the knight; ends if another actor attacks it"));
                } else {
                    s.scene.encounter.conditions.push(EncounterCondition {
                        source: "Daunting Challenge".into(),
                        target: target.clone(),
                        name: "shaken".into(),
                        remaining_seconds: Some(condition_seconds),
                        aura_radius_feet: None,
                    });
                }
            }
        }
        crate::feature_resolution::finish(s, true, facts).map_err(Into::into)
    }
    /// Record who attacked whom, including attacks that miss; Test of Mettle ends on attack, not damage.
    pub fn record_challenge_attack(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        target: &str,
    ) -> Result<PlayResult, String> {
        let mut s = d.class_play.clone();
        if !s.scene.actors.contains_key(attacker) || !s.scene.actors.contains_key(target) {
            Err("Register both actors")?;
        }
        crate::combat::note_confusion_attack(d, &mut s, attacker, target);
        let mut facts = vec![format!("Attack event: {attacker} -> {target}")];
        if attacker != "self" && s.combat.tactics.mettle.remove(target).is_some() {
            facts.push("Test of Mettle ended for the attacked target".into());
        }
        facts.push("This attack marker does not settle HP defeat expenditures/rewards. Connected native damage consumers use original attacker, actual HP reduction and a unique damage event instead of inferring a new defeat from already-low HP.".into());
        crate::feature_resolution::finish(s, true, facts).map_err(Into::into)
    }
    pub fn arcane_channel(
        &self,
        d: &CharacterDraft,
        r: &ChannelRequest,
    ) -> Result<PlayResult, String> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        let f = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| f.class_id == "Duskblade" && f.name == "Arcane Channeling")
            .ok_or("Arcane Channeling not acquired")?;
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err("Character snapshot unavailable".into());
        }
        let held = if r.resume {
            Some(
                d.class_play
                    .combat
                    .tactics
                    .channel
                    .as_ref()
                    .ok_or("No held charge")?,
            )
        } else {
            None
        };
        if held.is_some_and(|c| c.mode == pcgen_core::tactics::ChargeMode::Touch) {
            return Err(
                "Ordinary touch charges use the held-touch form, not weapon channeling".into(),
            );
        }
        if r.opportunity && (!r.resume || r.strikes.len() != 1) {
            return Err(
                "An opportunity delivers one existing charge through one provoked attack".into(),
            );
        }
        let full = held.map_or(r.full_attack, |c| {
            c.mode == pcgen_core::tactics::ChargeMode::FullChannel
        });
        if !r.opportunity {
            if r.resume && full {
                if let Some(turn) = d.class_play.combat.tactics.reactive_actions.as_ref() {
                    let casting = &held.ok_or("No full channeling action to resume")?.casting;
                    if !turn.own_turn_open
                        || !d
                            .class_play
                            .combat
                            .tactics
                            .channel_action_turn
                            .as_ref()
                            .is_some_and(|(source, id)| source == casting && *id == turn.turn)
                    {
                        return Err("Resume full-attack channeling only within its original recorded own-turn action".into());
                    }
                }
            } else {
                crate::native_charge::require_attack_action(d)?;
            }
        }
        if full && f.values.get("full_attack") != Some(&1) {
            return Err("Full-attack channeling requires Duskblade level 13".into());
        }
        let max = if full {
            1 + (snap.base_attack_bonus.saturating_sub(1) / 5) as usize
        } else {
            1
        };
        if r.strikes.is_empty() && !(r.resume && r.finish_attacks && full) || r.strikes.len() > max
        {
            return Err("Supply the normal iterative melee attacks for this action".into());
        }
        let mut facts=vec!["Arcane Channeling: casting does not provoke; weapon damage resolves before the touch spell".into()];
        let mut current = d.clone();
        let channel = if r.resume {
            let held = d
                .class_play
                .combat
                .tactics
                .channel
                .clone()
                .ok_or("No held channeling charge")?;
            if held
                .expires
                .is_some_and(|until| until <= d.class_play.scene.encounter.seconds)
            {
                return Err("Channeling expired".into());
            }
            if !full && !r.opportunity {
                crate::reactive_actions::spend_standard_action(&mut current.class_play)?;
            }
            held
        } else {
            let spell = self
                .pack()
                .spells
                .values()
                .find(|s| s.name.eq_ignore_ascii_case(&r.cast.spell))
                .ok_or("Unknown touch spell")?;
            if spell.profile.range != SpellRange::Touch
                || !matches!(
                    spell.profile.casting_time,
                    Some(
                        SpellCastingTime::Standard
                            | SpellCastingTime::Swift
                            | SpellCastingTime::Immediate
                    )
                )
            {
                return Err("Channeling requires a known touch spell with casting time at most one standard action".into());
            }
            if !r.cast.metamagic.is_empty() || r.cast.heighten_to.is_some() {
                return Err(
                    "Spontaneous metamagic increases casting time beyond the channeling limit"
                        .into(),
                );
            }
            if r.cast.quick_cast || r.cast.quiescent {
                return Err(
                    "Channeling uses its own action and cannot use Quick Cast or quiescent storage"
                        .into(),
                );
            }
            if spell.profile.defense.is_none()
                || (spell.profile.impact.is_none()
                    && (spell.profile.hit_point_damage != Some(true)
                        || spell.profile.damage.is_none()
                        || (spell.profile.damage_kind.is_none() && spell.profile.energy.is_none())))
            {
                return Err(
                    "Touch spell resolution unavailable; no partial action committed".into(),
                );
            }
            let cost = if full {
                pcgen_core::actions::ActionCost::FullRound
            } else {
                pcgen_core::actions::ActionCost::Standard
            };
            let result = self.cast_and_record_action(d, &r.cast, Some(cost))?;
            let key = result
                .state
                .scene
                .cast_effects
                .keys()
                .find(|k| !d.class_play.scene.cast_effects.contains_key(*k))
                .ok_or("New casting record unavailable")?
                .clone();
            current.class_play = result.state;
            if let Some(turn) = current.class_play.combat.tactics.reactive_actions.as_ref() {
                current.class_play.combat.tactics.channel_action_turn =
                    Some((key.clone(), turn.turn));
            }
            facts.extend(result.facts);
            ChannelState {
                casting: key,
                mode: if full {
                    pcgen_core::tactics::ChargeMode::FullChannel
                } else {
                    pcgen_core::tactics::ChargeMode::StandardChannel
                },
                remaining: 1,
                attacks_used: 0,
                attack_limit: max as u32,
                attacks_closed: false,
                expires: if full {
                    Some(current.class_play.scene.encounter.seconds + 6)
                } else {
                    None
                },
                targets: Default::default(),
            }
        };
        let mut channel = channel;
        if full
            && !r.opportunity
            && !r.strikes.is_empty()
            && (channel.attacks_closed
                || channel.attacks_used + r.strikes.len() as u32 > channel.attack_limit)
        {
            return Err("Full-attack sequence closed or iterative attacks exhausted; the index cannot be reset by another submission".into());
        }
        current.class_play.combat.tactics.channel = Some(channel.clone());
        if r.opportunity {
            if r.strikes.len() != 1 {
                return Err("One provoking opportunity permits exactly one melee attack".into());
            }
            let fallback = pcgen_core::tactics::OpportunityEvent {
                id: format!(
                    "channel-aoo-{}-{}",
                    current.class_play.scene.encounter.seconds,
                    current.class_play.combat.tactics.opportunities_used + 1
                ),
                opponent: r.strikes[0].target.clone(),
                movement: false,
                movement_protection: pcgen_core::tactics::MovementProtection::None,
                cover: false,
                total_concealment: false,
            };
            let event = r.opportunity_event.as_ref().unwrap_or(&fallback);
            if r.strikes[0].target != event.opponent {
                return Err("Opportunity attack must target the provoking opponent".into());
            }
            current.class_play = self.spend_opportunity(&current, event)?;
            facts.push("Recorded one provoked opportunity; normal attack bonus, outside the iterative sequence".into());
        }
        let origin = current
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?
            .clone();
        if origin.dead || origin.unconscious {
            return Err("User cannot act".into());
        }
        for strike in &r.strikes {
            let (state, hit, weapon_facts) = self.weapon_hit(
                &current,
                strike,
                if full && !r.opportunity {
                    channel.attacks_used as i32 * 5
                } else {
                    0
                },
            )?;
            if full && !r.opportunity {
                channel.attacks_used += 1;
            }
            current.class_play = state;
            facts.extend(weapon_facts);
            if !hit {
                continue;
            }
            if !channel.targets.insert(strike.target.clone()) {
                facts.push("Same target: spell affects it only once per channeling round".into());
                continue;
            }
            if current.class_play.scene.actors[&strike.target].dead {
                facts.push("Weapon damage killed the target before the spell rider".into());
                continue;
            }
            let mut defense = strike.spell.clone();
            defense.target = strike.target.clone();
            let result =
                self.resolve_delivered_spell(&current, &channel.casting, &defense, false)?;
            current.class_play = result.state;
            facts.extend(result.facts);
        }
        channel.attacks_closed = full
            && (channel.attacks_closed
                || channel.attacks_used >= channel.attack_limit
                || r.finish_attacks);
        if full && channel.attacks_closed && !r.opportunity {
            if let Some(weapon) = current
                .class_play
                .combat
                .combat_state
                .weapon
                .as_ref()
                .map(|weapon| weapon.equipment.clone())
            {
                crate::weapon_finesse::close_sequence(&mut current.class_play, &weapon, &mut facts);
            }
        }
        if full {
            let expires = channel
                .expires
                .ok_or("Full-attack channel expiry unavailable")?;
            facts.push(format!("Full attack: {}/{} iterative attacks used; sequence {}; distinct spell targets {}; charge expires at {} seconds",channel.attacks_used,channel.attack_limit,if channel.attacks_closed{"closed"}else{"open"},channel.targets.len(),expires));
        }
        if !full && !channel.targets.is_empty() {
            current.class_play.combat.tactics.channel = Some(channel);
            if let Some(f) = crate::touch_charges::discharge(
                &mut current.class_play,
                "Standard channel delivered its one touch (FAQ p.17)",
            ) {
                facts.push(f);
            }
        } else if channel.expires.is_some() || channel.targets.is_empty() {
            current.class_play.combat.tactics.channel = Some(channel);
        }
        crate::feature_resolution::finish(current.class_play, true, facts).map_err(Into::into)
    }
}
