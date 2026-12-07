//! Executable PHB II tactical actions use shared saves, mitigation and HP transitions.
use crate::{
    class_features::ResolvedClassFeature, class_play::PlayResult, CharacterDraft, Engine,
    EngineError, EngineResult,
};
use pcgen_core::{class_play::*, magic::*, tactics::*};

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
) -> EngineResult<()> {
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
        return Err(EngineError::rule_failure(
            "This Knight defeat identity has different original damage/source evidence",
        ));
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
            used.checked_add(2).ok_or_else(|| {
                EngineError::overflow("Fighting Challenge defeat expenditure overflow")
            })?,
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
            .ok_or_else(|| EngineError::overflow("Test of Mettle reward overflow"))?;
    }
    state.combat.knight_defeats.insert(event.into(), pcgen_core::knight_defeat::KnightDefeat {
        original_target: Some(original_target.into()),
        attacker: attacker.into(),
        before,
        after,
        seconds: now,
        lost_uses: if lost { 2 } else { 0 },
        gained_use: gained,
        source: "Actual native HP damage before a subsequent immediate healing reaction; any survival payment already made remains spent. Mettle reward requires the actual original attack to target the knight".into(),
    });
    facts.push(format!("Native Knight defeat {event}, source {attacker}: HP {before} -> {after}; Fighting Challenge extra uses lost {}, Test of Mettle daily reward {gained}. Actual survival does not negate the HP defeat; this event cannot be charged twice.", if lost { 2 } else { 0 }));
    Ok(())
}

fn breath_template_targets(
    s: &ClassPlay,
    origin: &SceneActor,
    direction: (i64, i64),
    range: u32,
    cone: bool,
) -> Vec<String> {
    s.scene
        .actors
        .iter()
        .filter(|(id, a)| {
            if id.as_str() == "self"
                || a.dead
                || crate::monk_actions::require_same_plane(s, "self", id).is_err()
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
                        && if cone {
                            side.abs() <= forward
                        } else {
                            side == 0
                        }
                })
            })
        })
        .map(|(id, _)| id.clone())
        .collect()
}

fn knight_challenge_duration(
    r: &FeatureRequest,
    f: &ResolvedClassFeature,
    mode: ChallengeMode,
    facts: &mut Vec<String>,
) -> EngineResult<u64> {
    if mode == ChallengeMode::Daunting {
        let ruling = r.duration_ruling.as_ref().ok_or_else(|| {
            EngineError::needs_ruling(
                "PHB II does not specify Daunting Challenge duration; supply a duration ruling",
            )
        })?;
        if ruling.rounds == 0 || ruling.reason.trim().is_empty() {
            return Err(EngineError::invalid_input(
                "Duration ruling requires positive rounds and a reason",
            ));
        }
        let seconds = ruling
            .rounds
            .checked_mul(6)
            .ok_or_else(|| EngineError::overflow("Duration is too large"))?;
        facts.push(format!(
            "Daunting Challenge duration ruling: {} rounds ({})",
            ruling.rounds, ruling.reason
        ));
        Ok(u64::from(seconds))
    } else {
        let rounds = *f
            .values
            .get("duration_rounds")
            .ok_or_else(|| EngineError::rule_data("Challenge duration unavailable"))?;
        u64::try_from(rounds)
            .ok()
            .filter(|rounds| *rounds > 0)
            .and_then(|rounds| rounds.checked_mul(6))
            .ok_or_else(|| EngineError::rule_data("Challenge requires a positive bounded duration"))
    }
}

fn knight_challenge_targets(
    s: &ClassPlay,
    origin: &SceneActor,
    r: &FeatureRequest,
    mode: ChallengeMode,
) -> EngineResult<Vec<String>> {
    let now = s.scene.encounter.seconds;
    if mode == ChallengeMode::Fighting {
        if r.target == "self" {
            return Err(EngineError::invalid_input(
                "A fighting challenge requires another creature",
            ));
        }
        crate::monk_actions::require_same_plane(s, "self", &r.target)?;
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
                return Err(EngineError::rule_failure(
                    "The original fighting challenge foe is still active",
                ));
            }
        }
        Ok(vec![r.target.clone()])
    } else {
        Ok(s.scene
            .actors
            .iter()
            .filter(|(id, a)| {
                id.as_str() != "self"
                    && crate::monk_actions::require_same_plane(s, "self", id).is_ok()
                    && (mode == ChallengeMode::Daunting || !a.allied)
                    && !a.dead
                    && a.path == TargetPath::Clear
                    && crate::targeting::distance(origin, a) <= 100
            })
            .map(|(id, _)| id.clone())
            .collect())
    }
}

#[derive(Clone, Copy)]
struct ChallengeApplySpec<'a> {
    r: &'a FeatureRequest,
    f: &'a ResolvedClassFeature,
    mode: ChallengeMode,
    expires: u64,
    condition_seconds: u32,
}

impl Engine {
    pub(crate) fn resolve_breath(
        &self,
        d: &CharacterDraft,
        r: &FeatureRequest,
        f: &ResolvedClassFeature,
    ) -> EngineResult<PlayResult> {
        if f.class_id.eq_ignore_ascii_case("Dragon Shaman") {
            crate::dragon_aura::require_power(self.pack(), d)?;
            crate::spellthief::require_supernatural_use(d, "self")?;
        }
        crate::native_charge::require_ordinary_action(d)?;
        let mut s = d.class_play.clone();
        let mut facts = vec!["Breath Weapon: standard action".into()];
        let key = format!("{}: {}", f.class_id, f.name);
        if d.encounter_ledger
            .encounter_cooldown_until(&key)
            .is_some_and(|until| until > s.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure("Breath weapon is recharging"));
        }
        let m = self
            .class_magic(&f.class_id)
            .ok_or_else(|| EngineError::rule_data("Class magic unavailable"))?;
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
            .ok_or_else(|| EngineError::missing_evidence("Choose a valid totem dragon"))?;
        let value = |key: &str| {
            f.values
                .get(key)
                .copied()
                .ok_or_else(|| EngineError::rule_data(format!("Breath rule missing {key}")))
        };
        let dice = i64::from(value("damage_d6")?);
        let amount = r
            .damage_roll
            .filter(|n| *n >= dice && *n <= 6 * dice)
            .ok_or_else(|| {
                EngineError::invalid_input("Supply a valid shared breath damage roll")
            })?;
        let recharge = r
            .opposed_roll
            .filter(|n| (1..=4).contains(n))
            .ok_or_else(|| EngineError::invalid_input("Supply a recharge d4"))?;
        let range = value(if rule.cone { "cone_feet" } else { "line_feet" })? as u32;
        let direction = match r.target.as_str() {
            "east" => (1i64, 0i64),
            "west" => (-1, 0),
            "north" => (0, -1),
            "south" => (0, 1),
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose a cardinal breath direction",
                ))
            }
        };
        let origin = s
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?
            .clone();
        if origin.dead || origin.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "A conscious, unfascinated caster is required to use a breath weapon",
            ));
        }
        if origin.space != 1 {
            return Err(EngineError::rule_failure(
                "Choose a 5-foot origin before resolving this breath template",
            ));
        }
        let targets = breath_template_targets(&s, &origin, direction, range, rule.cone);
        // Commit this action only once for the entire template, including an
        // empty area or targets immune to its energy. Errors remain atomic.
        crate::reactive_actions::spend_standard_action(&mut s, &d.encounter_ledger)?;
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
            .ok_or_else(|| EngineError::overflow("Breath recharge time overflow"))?;
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_encounter_cooldown(&key, ready);
        facts.push(format!(
            "Shared {}d6 roll {amount}; {:?} {}; recharge {recharge} rounds",
            dice,
            rule.energy,
            if rule.cone { "cone" } else { "line" }
        ));
        crate::feature_resolution::finish_ledger(s, ledger, true, facts)
    }

    pub fn save_tactical_facts(
        &self,
        d: &CharacterDraft,
        target: &str,
        f: TacticalFacts,
    ) -> EngineResult<PlayResult> {
        if !d.class_play.scene.actors.contains_key(target)
            || !f.challenge_rating.is_finite()
            || !(0.0..=1000.0).contains(&f.challenge_rating)
            || f.armor_class.unsigned_abs() > 1000
        {
            return Err(EngineError::invalid_input(
                "Register actor and bounded CR / AC",
            ));
        }
        let mut s = d.class_play.clone();
        s.combat.tactics.actors.insert(target.into(), f);
        crate::feature_resolution::finish(s, true, vec![format!("{target}: tactical facts saved")])
    }

    fn apply_knight_challenge_target(
        &self,
        d: &CharacterDraft,
        s: &mut ClassPlay,
        spec: ChallengeApplySpec<'_>,
        target: &str,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let ChallengeApplySpec {
            r,
            f,
            mode,
            expires,
            condition_seconds,
        } = spec;
        crate::necromancy::require_actor(s, target)?;
        let actor = s
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::invalid_input("Unknown challenge target"))?;
        let c = s
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Record target Intelligence"))?;
        let t = s.combat.tactics.actors.get(target).ok_or_else(|| {
            EngineError::missing_evidence("Record target challenge rating and language")
        })?;
        let strong = t.challenge_rating >= f64::from(d.total_level()) - 2.0;
        let hears = t.hears
            && !crate::combat::condition(s, target, "deafened")
            && !crate::combat::condition(s, target, "deaf");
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
            return Ok(());
        }
        if mode == ChallengeMode::Fighting {
            let bonus = *f
                .values
                .get("fighting_bonus")
                .ok_or_else(|| EngineError::rule_data("Fighting bonus unavailable"))?;
            s.combat.tactics.fighting = Some(FightingChallenge {
                target: target.into(),
                bonus,
                expires,
            });
            facts.push(format!("{target}: +{bonus} morale to attacks and damage against this foe; +{bonus} morale to Will saves"));
            return Ok(());
        }
        let used = if mode == ChallengeMode::Mettle {
            &mut s.combat.tactics.mettle_used
        } else {
            &mut s.combat.tactics.daunting_used
        };
        if !used.insert(target.into()) {
            facts.push(format!(
                "{target}: already targeted by this challenge today"
            ));
            return Ok(());
        }
        if mode == ChallengeMode::Daunting
            && (c.fear_immune
                || crate::combat::immune(s, target, BodyImmunity::MindAffecting)
                || crate::paladin::fear_immune(d, target))
        {
            facts.push(format!("{target}: immune to fear or mind-affecting fear; the issued challenge and daily target attempt remain spent"));
            return Ok(());
        }
        let dc = *f
            .values
            .get("will_dc")
            .ok_or_else(|| EngineError::rule_data("Challenge DC unavailable"))?;
        let saved = if mode == ChallengeMode::Daunting {
            self.effective_fear_save(
                d,
                target,
                SaveKind::Will,
                dc,
                r.saves.get(target).copied(),
                facts,
            )?
        } else {
            self.effective_save(
                d,
                target,
                SaveKind::Will,
                dc,
                r.saves.get(target).copied(),
                facts,
            )?
        };
        if !saved {
            if mode == ChallengeMode::Mettle {
                s.combat.tactics.mettle.insert(target.into(), expires);
                facts.push(format!(
                    "{target}: must prefer attacking the knight; ends if another actor attacks it"
                ));
            } else {
                s.scene.encounter.conditions.push(EncounterCondition {
                    source: "Daunting Challenge".into(),
                    target: target.into(),
                    name: "shaken".into(),
                    remaining_seconds: Some(condition_seconds),
                    aura_radius_feet: None,
                });
            }
        }
        Ok(())
    }

    pub(crate) fn resolve_knight_challenge(
        &self,
        d: &CharacterDraft,
        r: &FeatureRequest,
        f: &ResolvedClassFeature,
        mode: ChallengeMode,
    ) -> EngineResult<PlayResult> {
        if !crate::knight_defense::lawful(d) {
            return Err(EngineError::rule_failure(
                "Nonlawful ex-knights cannot use challenge-dependent class abilities (PHB II p.30)",
            ));
        }
        let mut s = d.class_play.clone();
        let mut facts = vec![format!("{}: swift action", f.name)];
        let resource = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| f.class_id == "Knight" && f.name == "Knight's Challenge")
            .ok_or_else(|| EngineError::rule_failure("Knight's Challenge not acquired"))?;
        let cap = resource
            .daily_uses
            .ok_or_else(|| EngineError::rule_data("Challenge daily budget unavailable"))?
            .checked_add(s.combat.tactics.extra_challenge)
            .ok_or_else(|| EngineError::overflow("Challenge daily budget overflow"))?;
        let spent = s
            .scene
            .resources
            .daily
            .entry("Knight: Knight's Challenge".into())
            .or_default();
        if *spent >= cap {
            return Err(EngineError::rule_failure(
                "No knight's challenges remaining",
            ));
        }
        *spent += 1;
        let origin = s
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?
            .clone();
        if origin.dead
            || origin.unconscious
            || crate::bard::fascinated(d, "self")
            || ["dazed", "stunned", "paralyzed"]
                .iter()
                .any(|name| crate::combat::condition(&s, "self", name))
        {
            return Err(EngineError::rule_failure(
                "A conscious capable knight is required to issue a challenge",
            ));
        }
        // All three challenge modes share the same actual-turn swift budget,
        // even when no creature is eligible or all targets resist the effect.
        if s.combat.tactics.reactive_actions.is_some() {
            crate::reactive_actions::spend_swift(&mut s, &d.encounter_ledger)?;
        }
        let now = s.scene.encounter.seconds;
        let targets = knight_challenge_targets(&s, &origin, r, mode)?;
        let duration = knight_challenge_duration(r, f, mode, &mut facts)?;
        let expires = now
            .checked_add(duration)
            .ok_or_else(|| EngineError::overflow("Challenge expiry overflow"))?;
        let condition_seconds = u32::try_from(duration)
            .map_err(|_| EngineError::overflow("Challenge condition duration is too large"))?;
        let spec = ChallengeApplySpec {
            r,
            f,
            mode,
            expires,
            condition_seconds,
        };
        for target in targets {
            self.apply_knight_challenge_target(d, &mut s, spec, &target, &mut facts)?;
        }
        crate::feature_resolution::finish(s, true, facts)
    }

    /// Record who attacked whom, including attacks that miss; Test of Mettle ends on attack, not damage.
    pub fn record_challenge_attack(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        target: &str,
    ) -> EngineResult<PlayResult> {
        let next_ledger = crate::knight_defense::ledger::prepare_tactics_ledger(d)?;
        let active_in_ledger =
            crate::knight_defense::ledger::has_active_mettle_in_ledger(&next_ledger, target);
        let mut s = d.class_play.clone();
        if !s.scene.actors.contains_key(attacker) || !s.scene.actors.contains_key(target) {
            return Err(EngineError::missing_evidence("Register both actors"));
        }
        crate::combat::note_confusion_attack(d, &mut s, attacker, target);
        let mut facts = vec![format!("Attack event: {attacker} -> {target}")];
        if attacker != "self"
            && (s.combat.tactics.mettle.remove(target).is_some() || active_in_ledger)
        {
            facts.push("Test of Mettle ended for the attacked target".into());
        }
        facts.push("This attack marker does not settle HP defeat expenditures/rewards. Connected native damage consumers use original attacker, actual HP reduction and a unique damage event instead of inferring a new defeat from already-low HP.".into());
        let play = crate::feature_resolution::finish(s, true, facts)?;
        crate::knight_defense::ledger::finalize_challenge_attack_ledger(
            self,
            d,
            next_ledger,
            attacker,
            target,
            play,
        )
    }

    fn prepare_arcane_channel(
        &self,
        d: &CharacterDraft,
        r: &ChannelRequest,
        full: bool,
        max: usize,
        facts: &mut Vec<String>,
    ) -> EngineResult<(CharacterDraft, ChannelState)> {
        let mut current = d.clone();
        if r.resume {
            let held = d
                .class_play
                .combat
                .tactics
                .channel
                .clone()
                .ok_or_else(|| EngineError::rule_failure("No held channeling charge"))?;
            if held
                .expires
                .is_some_and(|until| until <= d.class_play.scene.encounter.seconds)
            {
                return Err(EngineError::rule_failure("Channeling expired"));
            }
            if !full && !r.opportunity {
                crate::reactive_actions::spend_standard_action(
                    &mut current.class_play,
                    &current.encounter_ledger,
                )?;
            }
            return Ok((current, held));
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(&r.cast.spell))
            .ok_or_else(|| EngineError::invalid_input("Unknown touch spell"))?;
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
            return Err(EngineError::rule_failure("Channeling requires a known touch spell with casting time at most one standard action"));
        }
        if !r.cast.metamagic.is_empty() || r.cast.heighten_to.is_some() {
            return Err(EngineError::rule_failure(
                "Spontaneous metamagic increases casting time beyond the channeling limit",
            ));
        }
        if r.cast.quick_cast || r.cast.quiescent {
            return Err(EngineError::rule_failure(
                "Channeling uses its own action and cannot use Quick Cast or quiescent storage",
            ));
        }
        if spell.profile.defense.is_none()
            || (spell.profile.impact.is_none()
                && (spell.profile.hit_point_damage != Some(true)
                    || spell.profile.damage.is_none()
                    || (spell.profile.damage_kind.is_none() && spell.profile.energy.is_none())))
        {
            return Err(EngineError::not_implemented(
                "Touch spell resolution unavailable; no partial action committed",
            ));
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
            .ok_or_else(|| EngineError::missing_evidence("New casting record unavailable"))?
            .clone();
        current.class_play = result.state;
        if let Some(turn) = current.class_play.combat.tactics.reactive_actions.as_ref() {
            current.class_play.combat.tactics.channel_action_turn = Some((key.clone(), turn.turn));
        }
        facts.extend(result.facts);
        let channel = ChannelState {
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
        };
        Ok((current, channel))
    }

    fn deliver_arcane_channel_strikes(
        &self,
        current: &mut CharacterDraft,
        r: &ChannelRequest,
        full: bool,
        channel: &mut ChannelState,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if r.opportunity {
            if r.strikes.len() != 1 {
                return Err(EngineError::invalid_input(
                    "One provoking opportunity permits exactly one melee attack",
                ));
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
                return Err(EngineError::invalid_input(
                    "Opportunity attack must target the provoking opponent",
                ));
            }
            current.class_play = self.spend_opportunity(current, event)?;
            facts.push("Recorded one provoked opportunity; normal attack bonus, outside the iterative sequence".into());
        }
        let origin = current
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?
            .clone();
        if origin.dead || origin.unconscious {
            return Err(EngineError::rule_failure("User cannot act"));
        }
        for strike in &r.strikes {
            let outcome = self.weapon_hit(
                current,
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
            current.class_play = outcome.state;
            if let Some(ledger) = outcome.ledger {
                current.encounter_ledger = ledger;
            }
            facts.extend(outcome.facts);
            if !outcome.hit {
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
                self.resolve_delivered_spell(current, &channel.casting, &defense, false)?;
            facts.extend(result.apply_to(current));
        }
        Ok(())
    }

    pub fn arcane_channel(
        &self,
        d: &CharacterDraft,
        r: &ChannelRequest,
    ) -> EngineResult<PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        let f = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| f.class_id == "Duskblade" && f.name == "Arcane Channeling")
            .ok_or_else(|| EngineError::rule_failure("Arcane Channeling not acquired"))?;
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err(EngineError::rule_failure("Character snapshot unavailable"));
        }
        let held = if r.resume {
            Some(
                d.class_play
                    .combat
                    .tactics
                    .channel
                    .as_ref()
                    .ok_or_else(|| EngineError::rule_failure("No held charge"))?,
            )
        } else {
            None
        };
        if held.is_some_and(|c| c.mode == pcgen_core::tactics::ChargeMode::Touch) {
            return Err(EngineError::rule_failure(
                "Ordinary touch charges use the held-touch form, not weapon channeling",
            ));
        }
        if r.opportunity && (!r.resume || r.strikes.len() != 1) {
            return Err(EngineError::rule_failure(
                "An opportunity delivers one existing charge through one provoked attack",
            ));
        }
        let full = held.map_or(r.full_attack, |c| {
            c.mode == pcgen_core::tactics::ChargeMode::FullChannel
        });
        if !r.opportunity {
            if r.resume && full {
                if let Some(turn) = d.class_play.combat.tactics.reactive_actions.as_ref() {
                    let casting = &held
                        .ok_or_else(|| {
                            EngineError::rule_failure("No full channeling action to resume")
                        })?
                        .casting;
                    if !turn.own_turn_open
                        || !d
                            .class_play
                            .combat
                            .tactics
                            .channel_action_turn
                            .as_ref()
                            .is_some_and(|(source, id)| source == casting && *id == turn.turn)
                    {
                        return Err(EngineError::rule_failure("Resume full-attack channeling only within its original recorded own-turn action"));
                    }
                }
            } else {
                crate::native_charge::require_attack_action(d)?;
            }
        }
        if full && f.values.get("full_attack") != Some(&1) {
            return Err(EngineError::rule_failure(
                "Full-attack channeling requires Duskblade level 13",
            ));
        }
        let max = if full {
            1 + (snap.base_attack_bonus.saturating_sub(1) / 5) as usize
        } else {
            1
        };
        if r.strikes.is_empty() && !(r.resume && r.finish_attacks && full) || r.strikes.len() > max
        {
            return Err(EngineError::invalid_input(
                "Supply the normal iterative melee attacks for this action",
            ));
        }
        let mut facts = vec![
            "Arcane Channeling: casting does not provoke; weapon damage resolves before the touch spell"
                .into(),
        ];
        let (mut current, mut channel) =
            self.prepare_arcane_channel(d, r, full, max, &mut facts)?;
        if full
            && !r.opportunity
            && !r.strikes.is_empty()
            && (channel.attacks_closed
                || channel.attacks_used + r.strikes.len() as u32 > channel.attack_limit)
        {
            return Err(EngineError::rule_failure("Full-attack sequence closed or iterative attacks exhausted; the index cannot be reset by another submission"));
        }
        current.class_play.combat.tactics.channel = Some(channel.clone());
        self.deliver_arcane_channel_strikes(&mut current, r, full, &mut channel, &mut facts)?;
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
            let expires = channel.expires.ok_or_else(|| {
                EngineError::missing_evidence("Full-attack channel expiry unavailable")
            })?;
            facts.push(format!(
                "Full attack: {}/{} iterative attacks used; sequence {}; distinct spell targets {}; charge expires at {} seconds",
                channel.attacks_used,
                channel.attack_limit,
                if channel.attacks_closed { "closed" } else { "open" },
                channel.targets.len(),
                expires
            ));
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
        crate::feature_resolution::finish_ledger(
            current.class_play,
            current.encounter_ledger,
            true,
            facts,
        )
    }
}
