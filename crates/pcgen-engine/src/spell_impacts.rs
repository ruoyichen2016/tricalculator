//! Non-energy touch effects resolve through the ordinary frozen spell event.
use crate::Engine;
use pcgen_core::{class_play::*, combat::*};
pub(crate) fn formula(text: &str, cl: i32) -> Result<i32, String> {
    pcgen_formula::Formula::parse(text)
        .and_then(|f| {
            f.eval_i32(&std::collections::HashMap::from([(
                "CASTERLEVEL".into(),
                cl,
            )]))
        })
        .map_err(|e| format!("Spell effect formula unavailable: {e}"))
}
fn effect(
    s: &mut ClassPlay,
    cast: &CastEffect,
    casting: &str,
    target: &str,
    condition: SpellCondition,
    seconds: u64,
) {
    match &condition {
        SpellCondition::Shaken => crate::fear::prepare_spell_fear(s, cast, target, "shaken"),
        SpellCondition::Panicked => crate::fear::prepare_spell_fear(s, cast, target, "panicked"),
        _ => {}
    }
    let key = format!("{casting}:{target}:{}", s.combat.combat_state.effects.len());
    s.combat.combat_state.effects.insert(
        key,
        ActiveSpell {
            casting: casting.into(),
            name: cast.spell.clone(),
            target: target.into(),
            caster_level: cast.caster_level,
            expires: s.scene.encounter.seconds + seconds * u64::from(cast.duration_multiplier),
            condition,
        },
    );
}
pub(crate) fn score_damage(
    s: &mut ClassPlay,
    target: &str,
    key: &str,
    amount: u32,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let current = crate::necromancy::score(s, target, key)?;
    let n = amount.min(current as u32);
    *s.divine
        .necromancy
        .actors
        .get_mut(target)
        .ok_or("Record ability scores before ability damage")?
        .damage
        .entry(key.into())
        .or_default() += n;
    if current == n as i32 {
        s.scene.encounter.conditions.push(EncounterCondition {
            source: "Ability Score Loss".into(),
            target: target.into(),
            name: "helpless".into(),
            remaining_seconds: None,
            aura_radius_feet: None,
        });
    }
    facts.push(format!("{target}: {key} ability damage {n}"));
    Ok(())
}
impl Engine {
    pub(crate) fn resolve_touch_impact(
        &self,
        draft: &crate::CharacterDraft,
        s: &mut ClassPlay,
        cast: &CastEffect,
        casting: &str,
        r: &DefenseRequest,
        saved: Option<bool>,
        damage: Option<i64>,
        victim_hp_before: i64,
        facts: &mut Vec<String>,
    ) -> Result<(), String> {
        let Some(impact) = &cast.impact else {
            return Ok(());
        };
        let target = &r.target;
        let die = |sides: u32| {
            r.effect_roll
                .filter(|n| (1..=sides).contains(n))
                .ok_or_else(|| format!("{} requires an effect d{sides} roll", cast.spell))
        };
        match impact {
            TouchImpact::Heal => {
                let level = u32::try_from(cast.caster_level)
                    .map_err(|_| "Invalid original Heal caster level")?;
                crate::heal::apply(s, target, level, facts)?;
            }
            TouchImpact::AugmentFamiliar => {
                crate::augment_familiar::require_duration_metamagic(
                    &cast.spell,
                    &cast.prepared_metamagic,
                )?;
                if cast.duration_multiplier != 1 {
                    return Err("Legacy Augment Familiar duration multipliers require source-specific reconciliation; do not silently double a concentration tail".into());
                }
                let caster = cast.caster_actor.as_deref().unwrap_or(match &cast.origin {
                    EffectOrigin::Spell => "self",
                    EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
                });
                if caster != "self" {
                    return Err("External Augment Familiar concentration requires its caster's actual action ledger".into());
                }
                let tail_seconds = u64::try_from(cast.caster_level)
                    .ok()
                    .filter(|level| *level > 0)
                    .ok_or("Augment Familiar requires positive caster level")?
                    .checked_mul(6)
                    .and_then(|seconds| seconds.checked_mul(u64::from(cast.duration_multiplier)))
                    .ok_or("Augment Familiar tail overflow")?;
                let concentration_until = s
                    .scene
                    .encounter
                    .seconds
                    .checked_add(6)
                    .ok_or("Concentration time overflow")?;
                let expires = concentration_until
                    .checked_add(tail_seconds)
                    .ok_or("Augment Familiar duration overflow")?;
                crate::augment_familiar::end_self_concentration(s);
                s.companions.augment_familiar_sessions.insert(
                    casting.into(),
                    pcgen_core::hexblade::AugmentFamiliarSession {
                        guide_source: None,
                        target: target.clone(),
                        caster: caster.into(),
                        concentration_until,
                        tail_seconds,
                        tail_until: None,
                        injuries: Vec::new(),
                        distractions: std::collections::BTreeMap::new(),
                        grapple_maintenance: Vec::new(),
                    },
                );
                s.combat.combat_state.effects.insert(
                    format!("{casting}:augment_familiar:{target}"),
                    ActiveSpell {
                        casting: casting.into(),
                        name: cast.spell.clone(),
                        target: target.clone(),
                        caster_level: cast.caster_level,
                        expires,
                        condition: SpellCondition::AugmentFamiliar,
                    },
                );
                facts.push(format!("{target}: Augment Familiar concentration session established; DR 5/magic active. Typed ability/save bonuses and damage-distraction concentration checks remain unfinished."));
            }
            TouchImpact::PhantomThreat { seconds } => {
                let duration = u64::try_from(formula(seconds, cast.caster_level)?)
                    .map_err(|_| "Negative Phantom Threat duration")?
                    .checked_mul(u64::from(cast.duration_multiplier))
                    .ok_or("Phantom Threat duration overflow")?;
                let expires = s
                    .scene
                    .encounter
                    .seconds
                    .checked_add(duration)
                    .ok_or("Phantom Threat expiry overflow")?;
                s.combat.combat_state.effects.insert(
                    format!("{casting}:phantom_threat:{target}"),
                    ActiveSpell {
                        casting: casting.into(),
                        name: cast.spell.clone(),
                        target: target.clone(),
                        caster_level: cast.caster_level,
                        expires,
                        condition: SpellCondition::PhantomThreat,
                    },
                );
                facts.push(format!("{target}: Phantom Threat until second {expires}; considered flanked without another threatening creature. No extra creature, attack or target is created. Native attack use still resolves anti-flanking defenses."));
            }
            TouchImpact::Flare { sightless, source } => {
                if *sightless
                    || crate::combat::blinded(s, target)
                    || crate::combat::condition(s, target, "dazzled")
                {
                    facts.push(format!("{target}: Flare has no effect on a sightless, currently blinded or already dazzled recipient. Source: {source}"));
                } else {
                    s.scene.encounter.conditions.push(EncounterCondition {
                        aura_radius_feet: None,
                        source: format!("Flare {casting}: {source}"),
                        target: target.clone(),
                        name: "dazzled".into(),
                        remaining_seconds: Some(60),
                    });
                    facts.push(format!("{target}: Flare dazzled for 60 seconds; native attack/Search/Spot condition consumers apply"));
                }
            }
            TouchImpact::RemoveCurse => {
                let before = s
                    .martial_stealth
                    .cursed_blow_effects
                    .iter()
                    .filter(|curse| {
                        curse.target == *target && curse.expires > s.scene.encounter.seconds
                    })
                    .count();
                s.martial_stealth
                    .cursed_blow_effects
                    .retain(|curse| curse.target != *target);
                let hexblade = crate::hexblade::remove_curses(
                    s,
                    target,
                    &format!("Native Remove Curse casting {casting}"),
                );
                facts.push(format!("{target}: also removed {hexblade} native Hexblade curses; daily curse uses and successful-save immunity are unchanged."));
                facts.push(format!("{target}: Remove Curse removes {before} native Cursed Blow effects, including weaker nonstacking copies. No spent source slots are refunded. Other unmodeled curses and cursed equipment still require their source-specific removal rules."));
            }
            TouchImpact::Shield => {
                if cast.bound_target.as_deref() != Some(target.as_str()) {
                    return Err(
                        "Resolve Shield only on its bound personal or explicitly shared recipient"
                            .into(),
                    );
                }
                let seconds = if cast
                    .prepared_metamagic
                    .contains(&pcgen_core::magic::SpellRule::Persistent)
                {
                    86400
                } else {
                    u64::try_from(cast.caster_level)
                        .ok()
                        .filter(|level| *level > 0)
                        .ok_or("Shield requires positive caster level")?
                        .checked_mul(60)
                        .and_then(|seconds| {
                            seconds.checked_mul(u64::from(cast.duration_multiplier))
                        })
                        .ok_or("Shield duration overflow")?
                };
                let expires = s
                    .scene
                    .encounter
                    .seconds
                    .checked_add(seconds)
                    .ok_or("Shield duration overflow")?;
                s.combat.combat_state.effects.insert(
                    format!("{casting}:shield:{target}"),
                    ActiveSpell {
                        casting: casting.into(),
                        name: "Shield".into(),
                        target: target.clone(),
                        caster_level: cast.caster_level,
                        expires,
                        condition: SpellCondition::Shield,
                    },
                );
                facts.push(format!("{target}: Shield until second {expires}; +4 shield AC, no stacking with another shield bonus, and Magic Missile protection. No equipment, armor check penalty, arcane spell failure or cover is granted."));
            }
            TouchImpact::Enervation {
                critical_multiplier,
            } => {
                let multiplier = *critical_multiplier;
                if !(1..=2).contains(&multiplier) {
                    return Err("Unsupported Enervation critical multiplier".into());
                }
                let empower = cast
                    .prepared_metamagic
                    .contains(&pcgen_core::magic::SpellRule::Empower);
                let maximize = cast
                    .prepared_metamagic
                    .contains(&pcgen_core::magic::SpellRule::Maximize);
                let rolled = if maximize && !empower {
                    0
                } else {
                    r.effect_roll.filter(|roll|(multiplier..=4*multiplier).contains(roll)).ok_or("Supply the ordinary Enervation d4 total, or 2d4 total for a confirmed critical")?
                };
                let count = match (maximize, empower) {
                    (true, true) => 4 * multiplier + rolled / 2,
                    (true, false) => 4 * multiplier,
                    (false, true) => rolled + rolled / 2,
                    (false, false) => rolled,
                };
                if s.scene.actors[target].body == TargetBody::Undead {
                    crate::combat::apply_spell_temporary(
                        s,
                        casting,
                        target,
                        "Enervation",
                        5 * i64::from(count),
                        s.scene
                            .encounter
                            .seconds
                            .checked_add(3600)
                            .ok_or("Enervation duration overflow")?,
                        facts,
                    )?;
                } else if s.scene.actors[target].living()
                    && !crate::combat::immune(s, target, BodyImmunity::EnergyDrain)
                {
                    let seconds = u64::from(cast.caster_level.clamp(1, 15) as u32) * 3600;
                    crate::necromancy::apply_timed_negative_levels(
                        self, draft, s, casting, target, count, seconds, facts,
                    )?;
                } else {
                    facts.push(format!("{target}: Enervation drain immune or ineligible; no temporary negative levels"));
                }
            }
            TouchImpact::RayStrengthPenalty { seconds } => {
                crate::necromancy::score(s, target, "STR")?;
                let flat = (cast.caster_level.max(0) as u32 / 2).min(5);
                let empower = cast
                    .prepared_metamagic
                    .contains(&pcgen_core::magic::SpellRule::Empower);
                let maximize = cast
                    .prepared_metamagic
                    .contains(&pcgen_core::magic::SpellRule::Maximize);
                let rolled = if maximize && !empower {
                    0
                } else {
                    die(6)? + flat
                };
                let amount = match (maximize, empower) {
                    (true, true) => 6 + flat + rolled / 2,
                    (true, false) => 6 + flat,
                    (false, true) => rolled + rolled / 2,
                    (false, false) => rolled,
                };
                let duration = u64::try_from(formula(seconds, cast.caster_level)?)
                    .map_err(|_| "Negative ray penalty duration")?;
                effect(
                    s,
                    cast,
                    casting,
                    target,
                    SpellCondition::RayStrengthPenalty { amount },
                    duration,
                );
                facts.push(format!("{target}: Ray of Enfeeblement Strength penalty {amount}, minimum Strength 1; copies do not add together, no save"));
            }
            TouchImpact::Vampiric { temporary_seconds } => {
                let n = damage
                    .ok_or("Vampiric damage unavailable")?
                    .min((victim_hp_before + 10).max(0));
                let recipient = cast.caster_actor.as_deref().unwrap_or(match &cast.origin {
                    EffectOrigin::Spell => "self",
                    EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
                });
                let expires = s
                    .scene
                    .encounter
                    .seconds
                    .checked_add(u64::from(*temporary_seconds))
                    .ok_or("Vampiric Touch duration overflow")?;
                crate::combat::apply_spell_temporary(
                    s,
                    casting,
                    recipient,
                    "Vampiric Touch",
                    n,
                    expires,
                    facts,
                )?;
            }
            TouchImpact::Chill { strength_damage } => {
                if s.scene.actors[target].body == TargetBody::Undead {
                    if saved == Some(false) {
                        let seconds = u64::from(die(4)? + cast.caster_level.max(0) as u32) * 6;
                        effect(s, cast, casting, target, SpellCondition::Panicked, seconds);
                        facts.push(format!(
                            "{target}: undead panicked for {} rounds (specific Chill Touch rule)",
                            seconds / 6
                        ));
                    }
                } else if saved == Some(false)
                    && !s.scene.actors[target].dead
                    && !crate::combat::immune(s, target, BodyImmunity::PhysicalAbilityDamage)
                {
                    score_damage(s, target, "STR", *strength_damage, facts)?;
                }
            }
            TouchImpact::Fatigue { seconds } => {
                if saved == Some(false) && !crate::combat::condition(s, target, "fatigued") {
                    for key in ["STR", "DEX"] {
                        crate::necromancy::score(s, target, key)?;
                    }
                    effect(
                        s,
                        cast,
                        casting,
                        target,
                        SpellCondition::Fatigued,
                        u64::try_from(formula(seconds, cast.caster_level)?)
                            .map_err(|_| "Negative fatigue duration")?,
                    );
                    facts.push(format!(
                        "{target}: fatigued; this spell does not cause exhaustion"
                    ));
                }
            }
            TouchImpact::Idiocy { seconds } => {
                for key in ["INT", "WIS", "CHA"] {
                    crate::necromancy::score(s, target, key)?;
                }
                let amount = die(6)?;
                effect(
                    s,
                    cast,
                    casting,
                    target,
                    SpellCondition::AbilityPenalty {
                        abilities: vec!["INT".into(), "WIS".into(), "CHA".into()],
                        amount,
                        floor: 1,
                    },
                    u64::try_from(formula(seconds, cast.caster_level)?)
                        .map_err(|_| "Negative idiocy duration")?,
                );
                facts.push(format!(
                    "{target}: INT/WIS/CHA penalty {amount}, minimum score 1; no save"
                ));
            }
            TouchImpact::Ghoul { radius_feet } => {
                if saved == Some(false)
                    && !crate::combat::immune(s, target, BodyImmunity::Paralysis)
                    && !crate::dragon_aura::body_immune(
                        self.pack(),
                        draft,
                        target,
                        BodyImmunity::Paralysis,
                    )
                {
                    crate::necromancy::score(s, target, "DEX")?;
                    crate::necromancy::score(s, target, "STR")?;
                    let seconds = u64::from(die(6)? + 2) * 6;
                    effect(s, cast, casting, target, SpellCondition::Paralyzed, seconds);
                    s.combat.combat_state.stench.insert(
                        format!("{casting}:{target}"),
                        StenchAura {
                            casting: casting.into(),
                            target: target.clone(),
                            caster_level: cast.caster_level,
                            dc: cast.save_dc,
                            expires: s.scene.encounter.seconds
                                + seconds * u64::from(cast.duration_multiplier),
                            radius_feet: *radius_feet,
                        },
                    );
                    crate::combat::refresh_stench(s);
                    facts.push(format!("{target}: paralyzed for {} rounds; stench Fortitude saves queued for exposed living actors",seconds/6));
                }
            }
            TouchImpact::Dispel { maximum_bonus } => {
                // The greater spell's curse exception is source-specific;
                // raising a different effect's dispel-check cap does not grant it.
                let greater = matches!(
                    cast.spell.trim().to_ascii_lowercase().as_str(),
                    "greater dispel magic" | "dispel magic, greater" | "dispel magic (greater)"
                );
                let mut candidates: Vec<_> = s
                    .combat
                    .combat_state
                    .effects
                    .values()
                    .filter(|e| e.target == *target && e.expires > s.scene.encounter.seconds)
                    .map(|e| (e.caster_level, e.casting.clone()))
                    .collect();
                candidates.extend(crate::warlock_skill_invocations::dispel_candidates(
                    s, target,
                ));
                candidates.extend(crate::dragon_adaptation::dispel_candidates(s, target));
                candidates.extend(crate::mantle_light_countering::dispel_candidates(s, target));
                candidates.extend(crate::native_powers::dispel_candidates(s, target));
                candidates.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
                candidates.dedup();
                for (cl, id) in candidates {
                    if let Some(source) = s.scene.cast_effects.get(&id) {
                        let instantaneous = self
                            .pack()
                            .spells
                            .values()
                            .find(|definition| {
                                definition.name.eq_ignore_ascii_case(&source.spell)
                                    || definition.id.eq_ignore_ascii_case(&source.spell)
                            })
                            .is_some_and(|definition| {
                                definition.profile.instantaneous == Some(true)
                            });
                        if instantaneous {
                            facts.push(format!("{id}: instantaneous source; its lasting consequences are not ongoing dispellable magic"));
                            continue;
                        }
                        if crate::spellthief_effect::ordinary_dispel_immune(&source.spell)
                            && !greater
                        {
                            facts.push(format!("{id}: {} is immune to ordinary Dispel Magic, including its own caster's automatic check success",source.spell));
                            continue;
                        }
                        let required = match source.spell.trim().to_ascii_lowercase().as_str() {
                            "mark of justice" => Some(i64::from(source.caster_level)),
                            "geas/quest" | "geas" | "quest" => {
                                Some(i64::from(source.caster_level) + 2)
                            }
                            _ => None,
                        };
                        if greater
                            && required
                                .is_some_and(|required| i64::from(cast.caster_level) < required)
                        {
                            facts.push(format!("{id}: Greater Dispel Magic does not meet {}'s Remove Curse caster-level requirement; no check or automatic own-source success",source.spell));
                            continue;
                        }
                    }
                    let caster = |event: &CastEffect| {
                        event
                            .caster_actor
                            .clone()
                            .unwrap_or_else(|| match &event.origin {
                                EffectOrigin::Spell => "self".into(),
                                EffectOrigin::SpellLike { actor_id, .. } => actor_id.clone(),
                            })
                    };
                    let dispeller = caster(cast);
                    let own = s
                        .scene
                        .cast_effects
                        .get(&id)
                        .is_some_and(|source| caster(source) == dispeller)
                        || dispeller == "self"
                            && crate::native_powers::own_dispel_candidate(s, target, &id)
                        || dispeller == "self"
                            && target == "self"
                            && id.strip_prefix("warlock-invocation:").is_some_and(|name| {
                                s.combat
                                    .tactics
                                    .warlock_skill_invocations
                                    .contains_key(name)
                            });
                    let dispelled = if own {
                        facts.push(format!("{id}: automatically dispelled by its original caster; no check die or caster-level cap applies"));
                        true
                    } else {
                        let roll = r
                            .dispel_rolls
                            .get(&id)
                            .copied()
                            .filter(|n| (1..=20).contains(n))
                            .ok_or_else(|| {
                                format!("Dispel check d20 required for {id} (CL {cl})")
                            })?;
                        let total = roll as i32 + cast.caster_level.min(*maximum_bonus as i32);
                        let dc = 11 + cl;
                        facts.push(format!("{id}: dispel {total} vs {dc}; natural 1/20 do not determine this check"));
                        total >= dc
                    };
                    if dispelled {
                        let invocation =
                            crate::warlock_skill_invocations::remove_dispelled(s, target, &id);
                        let native_power = crate::native_powers::remove_dispelled(s, target, &id);
                        crate::spellthief_effect::end_source_target_effects(s, &id, target);
                        crate::combat::refresh_stench(s);
                        facts.push(format!(
                            "{id}: one ongoing effect on {target} dispelled (native invocation {invocation}, native power {native_power}); carried items unaffected"
                        ));
                        // This delivery targets one creature: targeted dispel
                        // checks every ongoing candidate, unlike area dispel's
                        // first success per creature.
                    }
                }
            }
            TouchImpact::Teleport { feet } => {
                if saved != Some(false) {
                    return Ok(());
                }
                if crate::combat::condition(s, target, "dimensional_anchor") {
                    facts.push("Teleportation blocked by dimensional anchor".into());
                    return Ok(());
                }
                let (x, y) = r.destination.ok_or("Choose a visible destination square")?;
                let old = s.scene.actors.get(target).ok_or("Unknown target")?.clone();
                let mut destination = old.clone();
                destination.x = x;
                destination.y = y;
                destination.path = r
                    .destination_path
                    .ok_or("Record destination visibility before teleportation")?;
                if x.unsigned_abs() > 10000
                    || y.unsigned_abs() > 10000
                    || crate::targeting::distance(&old, &destination)
                        > u32::try_from(formula(feet, cast.caster_level)?)
                            .map_err(|_| "Negative teleport distance")?
                {
                    return Err("Destination exceeds Dimension Hop range".into());
                }
                if !matches!(
                    destination.path,
                    TargetPath::Clear | TargetPath::TransparentSolid
                ) {
                    return Err("Destination line of sight is not established in the scene".into());
                }
                if s.scene.actors.iter().any(|(id, a)| {
                    id != target
                        && !a.dead
                        && (i64::from(x) < i64::from(a.x) + i64::from(a.space)
                            && i64::from(a.x) < i64::from(x) + i64::from(old.space))
                        && (i64::from(y) < i64::from(a.y) + i64::from(a.space)
                            && i64::from(a.y) < i64::from(y) + i64::from(old.space))
                }) {
                    return Err("Teleport destination is occupied".into());
                }
                s.scene.actors.insert(target.clone(), destination);
                crate::feature_resolution::refresh_aura_conditions(s);
                crate::combat::refresh_stench(s);
                facts.push(format!("{target}: teleported to ({x}, {y})"));
            }
        }
        Ok(())
    }
}
