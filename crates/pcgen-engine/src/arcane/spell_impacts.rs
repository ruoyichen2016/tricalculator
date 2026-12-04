//! Non-energy touch effects resolve through the ordinary frozen spell event.
use crate::{Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, combat::*};

fn eval_formula(text: &str, cl: i32) -> EngineResult<i32> {
    pcgen_formula::Formula::parse(text)
        .and_then(|f| {
            f.eval_i32(&std::collections::HashMap::from([(
                "CASTERLEVEL".into(),
                cl,
            )]))
        })
        .map_err(|e| EngineError::formula(format!("Spell effect formula unavailable: {e}")))
}

pub(crate) fn formula(text: &str, cl: i32) -> Result<i32, String> {
    eval_formula(text, cl).map_err(Into::into)
}

fn cast_origin_actor(cast: &CastEffect) -> &str {
    cast.caster_actor.as_deref().unwrap_or(match &cast.origin {
        EffectOrigin::Spell => "self",
        EffectOrigin::SpellLike { actor_id, .. } => actor_id.as_str(),
    })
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

fn score_damage(
    s: &mut ClassPlay,
    target: &str,
    key: &str,
    amount: u32,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let current = crate::necromancy::score(s, target, key).map_err(EngineError::from_legacy)?;
    let n = amount.min(current as u32);
    *s.divine
        .necromancy
        .actors
        .get_mut(target)
        .ok_or_else(|| {
            EngineError::missing_evidence("Record ability scores before ability damage")
        })?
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

pub(crate) struct TouchImpactContext<'a> {
    pub(crate) draft: &'a crate::CharacterDraft,
    pub(crate) cast: &'a CastEffect,
    pub(crate) casting: &'a str,
    pub(crate) request: &'a DefenseRequest,
    pub(crate) saved: Option<bool>,
    pub(crate) damage: Option<i64>,
    pub(crate) victim_hp_before: i64,
}

impl<'a> TouchImpactContext<'a> {
    fn target(&self) -> &'a str {
        &self.request.target
    }

    fn effect_die(&self, sides: u32) -> EngineResult<u32> {
        self.request
            .effect_roll
            .filter(|n| (1..=sides).contains(n))
            .ok_or_else(|| {
                EngineError::invalid_input(format!(
                    "{} requires an effect d{sides} roll",
                    self.cast.spell
                ))
            })
    }

    fn formula_u64(&self, text: &str, negative_msg: &str) -> EngineResult<u64> {
        u64::try_from(eval_formula(text, self.cast.caster_level)?)
            .map_err(|_| EngineError::invalid_input(negative_msg))
    }
}

fn resolve_augment_familiar(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = ctx.target();
    let cast = ctx.cast;
    crate::augment_familiar::require_duration_metamagic(&cast.spell, &cast.prepared_metamagic)
        .map_err(EngineError::from_legacy)?;
    if cast.duration_multiplier != 1 {
        return Err(EngineError::needs_ruling(
            "Legacy Augment Familiar duration multipliers require source-specific reconciliation; do not silently double a concentration tail",
        ));
    }
    let caster = cast_origin_actor(cast);
    if caster != "self" {
        return Err(EngineError::rule_failure(
            "External Augment Familiar concentration requires its caster's actual action ledger",
        ));
    }
    let tail_seconds = u64::try_from(cast.caster_level)
        .ok()
        .filter(|level| *level > 0)
        .ok_or_else(|| {
            EngineError::invalid_input("Augment Familiar requires positive caster level")
        })?
        .checked_mul(6)
        .and_then(|seconds| seconds.checked_mul(u64::from(cast.duration_multiplier)))
        .ok_or_else(|| EngineError::overflow("Augment Familiar tail overflow"))?;
    let concentration_until = s
        .scene
        .encounter
        .seconds
        .checked_add(6)
        .ok_or_else(|| EngineError::overflow("Concentration time overflow"))?;
    let expires = concentration_until
        .checked_add(tail_seconds)
        .ok_or_else(|| EngineError::overflow("Augment Familiar duration overflow"))?;
    crate::augment_familiar::end_self_concentration(s);
    s.companions.augment_familiar_sessions.insert(
        ctx.casting.into(),
        pcgen_core::hexblade::AugmentFamiliarSession {
            guide_source: None,
            target: target.into(),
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
        format!("{}:augment_familiar:{target}", ctx.casting),
        ActiveSpell {
            casting: ctx.casting.into(),
            name: cast.spell.clone(),
            target: target.into(),
            caster_level: cast.caster_level,
            expires,
            condition: SpellCondition::AugmentFamiliar,
        },
    );
    facts.push(format!("{target}: Augment Familiar concentration session established; DR 5/magic active. Typed ability/save bonuses and damage-distraction concentration checks remain unfinished."));
    Ok(())
}

fn resolve_phantom_threat(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    seconds: &str,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = ctx.target();
    let duration = ctx
        .formula_u64(seconds, "Negative Phantom Threat duration")?
        .checked_mul(u64::from(ctx.cast.duration_multiplier))
        .ok_or_else(|| EngineError::overflow("Phantom Threat duration overflow"))?;
    let expires = s
        .scene
        .encounter
        .seconds
        .checked_add(duration)
        .ok_or_else(|| EngineError::overflow("Phantom Threat expiry overflow"))?;
    s.combat.combat_state.effects.insert(
        format!("{}:phantom_threat:{target}", ctx.casting),
        ActiveSpell {
            casting: ctx.casting.into(),
            name: ctx.cast.spell.clone(),
            target: target.into(),
            caster_level: ctx.cast.caster_level,
            expires,
            condition: SpellCondition::PhantomThreat,
        },
    );
    facts.push(format!("{target}: Phantom Threat until second {expires}; considered flanked without another threatening creature. No extra creature, attack or target is created. Native attack use still resolves anti-flanking defenses."));
    Ok(())
}

fn resolve_flare(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    sightless: bool,
    source: &str,
    facts: &mut Vec<String>,
) {
    let target = ctx.target();
    if sightless
        || crate::combat::blinded(s, target)
        || crate::combat::condition(s, target, "dazzled")
    {
        facts.push(format!("{target}: Flare has no effect on a sightless, currently blinded or already dazzled recipient. Source: {source}"));
    } else {
        s.scene.encounter.conditions.push(EncounterCondition {
            aura_radius_feet: None,
            source: format!("Flare {}: {source}", ctx.casting),
            target: target.into(),
            name: "dazzled".into(),
            remaining_seconds: Some(60),
        });
        facts.push(format!("{target}: Flare dazzled for 60 seconds; native attack/Search/Spot condition consumers apply"));
    }
}

fn resolve_remove_curse(ctx: &TouchImpactContext<'_>, s: &mut ClassPlay, facts: &mut Vec<String>) {
    let target = ctx.target();
    let before = s
        .martial_stealth
        .cursed_blow_effects
        .iter()
        .filter(|curse| curse.target == target && curse.expires > s.scene.encounter.seconds)
        .count();
    s.martial_stealth
        .cursed_blow_effects
        .retain(|curse| curse.target != target);
    let hexblade = crate::hexblade::remove_curses(
        s,
        target,
        &format!("Native Remove Curse casting {}", ctx.casting),
    );
    facts.push(format!("{target}: also removed {hexblade} native Hexblade curses; daily curse uses and successful-save immunity are unchanged."));
    facts.push(format!("{target}: Remove Curse removes {before} native Cursed Blow effects, including weaker nonstacking copies. No spent source slots are refunded. Other unmodeled curses and cursed equipment still require their source-specific removal rules."));
}

fn resolve_shield(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = ctx.target();
    let cast = ctx.cast;
    if cast.bound_target.as_deref() != Some(target) {
        return Err(EngineError::rule_failure(
            "Resolve Shield only on its bound personal or explicitly shared recipient",
        ));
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
            .ok_or_else(|| EngineError::invalid_input("Shield requires positive caster level"))?
            .checked_mul(60)
            .and_then(|seconds| seconds.checked_mul(u64::from(cast.duration_multiplier)))
            .ok_or_else(|| EngineError::overflow("Shield duration overflow"))?
    };
    let expires = s
        .scene
        .encounter
        .seconds
        .checked_add(seconds)
        .ok_or_else(|| EngineError::overflow("Shield duration overflow"))?;
    s.combat.combat_state.effects.insert(
        format!("{}:shield:{target}", ctx.casting),
        ActiveSpell {
            casting: ctx.casting.into(),
            name: "Shield".into(),
            target: target.into(),
            caster_level: cast.caster_level,
            expires,
            condition: SpellCondition::Shield,
        },
    );
    facts.push(format!("{target}: Shield until second {expires}; +4 shield AC, no stacking with another shield bonus, and Magic Missile protection. No equipment, armor check penalty, arcane spell failure or cover is granted."));
    Ok(())
}

fn resolve_ray_strength_penalty(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    seconds: &str,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = ctx.target();
    let cast = ctx.cast;
    crate::necromancy::score(s, target, "STR").map_err(EngineError::from_legacy)?;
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
        ctx.effect_die(6)? + flat
    };
    let amount = match (maximize, empower) {
        (true, true) => 6 + flat + rolled / 2,
        (true, false) => 6 + flat,
        (false, true) => rolled + rolled / 2,
        (false, false) => rolled,
    };
    let duration = ctx.formula_u64(seconds, "Negative ray penalty duration")?;
    effect(
        s,
        cast,
        ctx.casting,
        target,
        SpellCondition::RayStrengthPenalty { amount },
        duration,
    );
    facts.push(format!("{target}: Ray of Enfeeblement Strength penalty {amount}, minimum Strength 1; copies do not add together, no save"));
    Ok(())
}

fn resolve_vampiric(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    temporary_seconds: u32,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let n = ctx
        .damage
        .ok_or_else(|| EngineError::rule_failure("Vampiric damage unavailable"))?
        .min((ctx.victim_hp_before + 10).max(0));
    let recipient = cast_origin_actor(ctx.cast);
    let expires = s
        .scene
        .encounter
        .seconds
        .checked_add(u64::from(temporary_seconds))
        .ok_or_else(|| EngineError::overflow("Vampiric Touch duration overflow"))?;
    crate::combat::apply_spell_temporary(
        s,
        ctx.casting,
        recipient,
        "Vampiric Touch",
        n,
        expires,
        facts,
    )
    .map_err(EngineError::from_legacy)
}

fn resolve_chill(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    strength_damage: u32,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = ctx.target();
    if s.scene.actors[target].body == TargetBody::Undead {
        if ctx.saved == Some(false) {
            let seconds = u64::from(ctx.effect_die(4)? + ctx.cast.caster_level.max(0) as u32) * 6;
            effect(
                s,
                ctx.cast,
                ctx.casting,
                target,
                SpellCondition::Panicked,
                seconds,
            );
            facts.push(format!(
                "{target}: undead panicked for {} rounds (specific Chill Touch rule)",
                seconds / 6
            ));
        }
    } else if ctx.saved == Some(false)
        && !s.scene.actors[target].dead
        && !crate::combat::immune(s, target, BodyImmunity::PhysicalAbilityDamage)
    {
        score_damage(s, target, "STR", strength_damage, facts)?;
    }
    Ok(())
}

fn resolve_fatigue(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    seconds: &str,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = ctx.target();
    if ctx.saved == Some(false) && !crate::combat::condition(s, target, "fatigued") {
        for key in ["STR", "DEX"] {
            crate::necromancy::score(s, target, key).map_err(EngineError::from_legacy)?;
        }
        let duration = ctx.formula_u64(seconds, "Negative fatigue duration")?;
        effect(
            s,
            ctx.cast,
            ctx.casting,
            target,
            SpellCondition::Fatigued,
            duration,
        );
        facts.push(format!(
            "{target}: fatigued; this spell does not cause exhaustion"
        ));
    }
    Ok(())
}

fn resolve_idiocy(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    seconds: &str,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = ctx.target();
    for key in ["INT", "WIS", "CHA"] {
        crate::necromancy::score(s, target, key).map_err(EngineError::from_legacy)?;
    }
    let amount = ctx.effect_die(6)?;
    let duration = ctx.formula_u64(seconds, "Negative idiocy duration")?;
    effect(
        s,
        ctx.cast,
        ctx.casting,
        target,
        SpellCondition::AbilityPenalty {
            abilities: vec!["INT".into(), "WIS".into(), "CHA".into()],
            amount,
            floor: 1,
        },
        duration,
    );
    facts.push(format!(
        "{target}: INT/WIS/CHA penalty {amount}, minimum score 1; no save"
    ));
    Ok(())
}

fn collect_dispel_candidates(s: &ClassPlay, target: &str) -> Vec<(i32, String)> {
    let mut candidates: Vec<_> = s
        .combat
        .combat_state
        .effects
        .values()
        .filter(|e| e.target == target && e.expires > s.scene.encounter.seconds)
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
    candidates
}

fn resolve_teleport(
    ctx: &TouchImpactContext<'_>,
    s: &mut ClassPlay,
    feet: &str,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let target = ctx.target();
    if ctx.saved != Some(false) {
        return Ok(());
    }
    if crate::combat::condition(s, target, "dimensional_anchor") {
        facts.push("Teleportation blocked by dimensional anchor".into());
        return Ok(());
    }
    let (x, y) = ctx
        .request
        .destination
        .ok_or_else(|| EngineError::invalid_input("Choose a visible destination square"))?;
    let old = s
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?
        .clone();
    let mut destination = old.clone();
    destination.x = x;
    destination.y = y;
    destination.path = ctx.request.destination_path.ok_or_else(|| {
        EngineError::missing_evidence("Record destination visibility before teleportation")
    })?;
    if x.unsigned_abs() > 10000
        || y.unsigned_abs() > 10000
        || crate::targeting::distance(&old, &destination)
            > u32::try_from(eval_formula(feet, ctx.cast.caster_level)?)
                .map_err(|_| EngineError::invalid_input("Negative teleport distance"))?
    {
        return Err(EngineError::rule_failure(
            "Destination exceeds Dimension Hop range",
        ));
    }
    if !matches!(
        destination.path,
        TargetPath::Clear | TargetPath::TransparentSolid
    ) {
        return Err(EngineError::rule_failure(
            "Destination line of sight is not established in the scene",
        ));
    }
    if s.scene.actors.iter().any(|(id, a)| {
        id != target
            && !a.dead
            && (i64::from(x) < i64::from(a.x) + i64::from(a.space)
                && i64::from(a.x) < i64::from(x) + i64::from(old.space))
            && (i64::from(y) < i64::from(a.y) + i64::from(a.space)
                && i64::from(a.y) < i64::from(y) + i64::from(old.space))
    }) {
        return Err(EngineError::rule_failure(
            "Teleport destination is occupied",
        ));
    }
    s.scene.actors.insert(target.into(), destination);
    crate::feature_resolution::refresh_aura_conditions(s);
    crate::combat::refresh_stench(s);
    facts.push(format!("{target}: teleported to ({x}, {y})"));
    Ok(())
}

impl Engine {
    fn resolve_enervation(
        &self,
        ctx: &TouchImpactContext<'_>,
        s: &mut ClassPlay,
        multiplier: u32,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if !(1..=2).contains(&multiplier) {
            return Err(EngineError::invalid_input(
                "Unsupported Enervation critical multiplier",
            ));
        }
        let target = ctx.target();
        let cast = ctx.cast;
        let empower = cast
            .prepared_metamagic
            .contains(&pcgen_core::magic::SpellRule::Empower);
        let maximize = cast
            .prepared_metamagic
            .contains(&pcgen_core::magic::SpellRule::Maximize);
        let rolled = if maximize && !empower {
            0
        } else {
            ctx.request
                .effect_roll
                .filter(|roll| (multiplier..=4 * multiplier).contains(roll))
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Supply the ordinary Enervation d4 total, or 2d4 total for a confirmed critical",
                    )
                })?
        };
        let count = match (maximize, empower) {
            (true, true) => 4 * multiplier + rolled / 2,
            (true, false) => 4 * multiplier,
            (false, true) => rolled + rolled / 2,
            (false, false) => rolled,
        };
        if s.scene.actors[target].body == TargetBody::Undead {
            let expires = s
                .scene
                .encounter
                .seconds
                .checked_add(3600)
                .ok_or_else(|| EngineError::overflow("Enervation duration overflow"))?;
            crate::combat::apply_spell_temporary(
                s,
                ctx.casting,
                target,
                "Enervation",
                5 * i64::from(count),
                expires,
                facts,
            )
            .map_err(EngineError::from_legacy)?;
        } else if s.scene.actors[target].living()
            && !crate::combat::immune(s, target, BodyImmunity::EnergyDrain)
        {
            let seconds = u64::from(cast.caster_level.clamp(1, 15) as u32) * 3600;
            crate::necromancy::apply_timed_negative_levels(
                self,
                ctx.draft,
                s,
                crate::necromancy::TimedNegativeLevels {
                    source: ctx.casting,
                    target,
                    count,
                    seconds,
                },
                facts,
            )
            .map_err(EngineError::from_legacy)?;
        } else {
            facts.push(format!(
                "{target}: Enervation drain immune or ineligible; no temporary negative levels"
            ));
        }
        Ok(())
    }

    fn resolve_ghoul(
        &self,
        ctx: &TouchImpactContext<'_>,
        s: &mut ClassPlay,
        radius_feet: u32,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target = ctx.target();
        if ctx.saved == Some(false)
            && !crate::combat::immune(s, target, BodyImmunity::Paralysis)
            && !crate::dragon_aura::body_immune(
                self.pack(),
                ctx.draft,
                target,
                BodyImmunity::Paralysis,
            )
        {
            crate::necromancy::score(s, target, "DEX").map_err(EngineError::from_legacy)?;
            crate::necromancy::score(s, target, "STR").map_err(EngineError::from_legacy)?;
            let seconds = u64::from(ctx.effect_die(6)? + 2) * 6;
            effect(
                s,
                ctx.cast,
                ctx.casting,
                target,
                SpellCondition::Paralyzed,
                seconds,
            );
            s.combat.combat_state.stench.insert(
                format!("{}:{target}", ctx.casting),
                StenchAura {
                    casting: ctx.casting.into(),
                    target: target.into(),
                    caster_level: ctx.cast.caster_level,
                    dc: ctx.cast.save_dc,
                    expires: s.scene.encounter.seconds
                        + seconds * u64::from(ctx.cast.duration_multiplier),
                    radius_feet,
                },
            );
            crate::combat::refresh_stench(s);
            facts.push(format!("{target}: paralyzed for {} rounds; stench Fortitude saves queued for exposed living actors", seconds / 6));
        }
        Ok(())
    }

    fn dispel_source_blocked(
        &self,
        cast: &CastEffect,
        source: &CastEffect,
        id: &str,
        greater: bool,
        facts: &mut Vec<String>,
    ) -> bool {
        let instantaneous = self
            .pack()
            .spells
            .values()
            .find(|definition| {
                definition.name.eq_ignore_ascii_case(&source.spell)
                    || definition.id.eq_ignore_ascii_case(&source.spell)
            })
            .is_some_and(|definition| definition.profile.instantaneous == Some(true));
        if instantaneous {
            facts.push(format!("{id}: instantaneous source; its lasting consequences are not ongoing dispellable magic"));
            return true;
        }
        if crate::spellthief_effect::ordinary_dispel_immune(&source.spell) && !greater {
            facts.push(format!("{id}: {} is immune to ordinary Dispel Magic, including its own caster's automatic check success", source.spell));
            return true;
        }
        let required = match source.spell.trim().to_ascii_lowercase().as_str() {
            "mark of justice" => Some(i64::from(source.caster_level)),
            "geas/quest" | "geas" | "quest" => Some(i64::from(source.caster_level) + 2),
            _ => None,
        };
        if greater && required.is_some_and(|required| i64::from(cast.caster_level) < required) {
            facts.push(format!("{id}: Greater Dispel Magic does not meet {}'s Remove Curse caster-level requirement; no check or automatic own-source success", source.spell));
            return true;
        }
        false
    }

    fn resolve_dispel(
        &self,
        ctx: &TouchImpactContext<'_>,
        s: &mut ClassPlay,
        maximum_bonus: u32,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let target = ctx.target();
        let cast = ctx.cast;
        // The greater spell's curse exception is source-specific;
        // raising a different effect's dispel-check cap does not grant it.
        let greater = matches!(
            cast.spell.trim().to_ascii_lowercase().as_str(),
            "greater dispel magic" | "dispel magic, greater" | "dispel magic (greater)"
        );
        let dispeller = cast_origin_actor(cast);
        for (cl, id) in collect_dispel_candidates(s, target) {
            if let Some(source) = s.scene.cast_effects.get(&id) {
                if self.dispel_source_blocked(cast, source, &id, greater, facts) {
                    continue;
                }
            }
            let own = s
                .scene
                .cast_effects
                .get(&id)
                .is_some_and(|source| cast_origin_actor(source) == dispeller)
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
                let roll = ctx
                    .request
                    .dispel_rolls
                    .get(&id)
                    .copied()
                    .filter(|n| (1..=20).contains(n))
                    .ok_or_else(|| {
                        EngineError::invalid_input(format!(
                            "Dispel check d20 required for {id} (CL {cl})"
                        ))
                    })?;
                let total = roll as i32 + cast.caster_level.min(maximum_bonus as i32);
                let dc = 11 + cl;
                facts.push(format!(
                    "{id}: dispel {total} vs {dc}; natural 1/20 do not determine this check"
                ));
                total >= dc
            };
            if dispelled {
                let invocation = crate::warlock_skill_invocations::remove_dispelled(s, target, &id);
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
        Ok(())
    }

    fn resolve_touch_impact_checked(
        &self,
        ctx: &TouchImpactContext<'_>,
        s: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let Some(impact) = &ctx.cast.impact else {
            return Ok(());
        };
        match impact {
            TouchImpact::Heal => {
                let level = u32::try_from(ctx.cast.caster_level).map_err(|_| {
                    EngineError::invalid_input("Invalid original Heal caster level")
                })?;
                crate::heal::apply(s, ctx.target(), level, facts).map_err(EngineError::from_legacy)
            }
            TouchImpact::AugmentFamiliar => resolve_augment_familiar(ctx, s, facts),
            TouchImpact::PhantomThreat { seconds } => {
                resolve_phantom_threat(ctx, s, seconds, facts)
            }
            TouchImpact::Flare { sightless, source } => {
                resolve_flare(ctx, s, *sightless, source, facts);
                Ok(())
            }
            TouchImpact::RemoveCurse => {
                resolve_remove_curse(ctx, s, facts);
                Ok(())
            }
            TouchImpact::Shield => resolve_shield(ctx, s, facts),
            TouchImpact::Enervation {
                critical_multiplier,
            } => self.resolve_enervation(ctx, s, *critical_multiplier, facts),
            TouchImpact::RayStrengthPenalty { seconds } => {
                resolve_ray_strength_penalty(ctx, s, seconds, facts)
            }
            TouchImpact::Vampiric { temporary_seconds } => {
                resolve_vampiric(ctx, s, *temporary_seconds, facts)
            }
            TouchImpact::Chill { strength_damage } => {
                resolve_chill(ctx, s, *strength_damage, facts)
            }
            TouchImpact::Fatigue { seconds } => resolve_fatigue(ctx, s, seconds, facts),
            TouchImpact::Idiocy { seconds } => resolve_idiocy(ctx, s, seconds, facts),
            TouchImpact::Ghoul { radius_feet } => self.resolve_ghoul(ctx, s, *radius_feet, facts),
            TouchImpact::Dispel { maximum_bonus } => {
                self.resolve_dispel(ctx, s, *maximum_bonus, facts)
            }
            TouchImpact::Teleport { feet } => resolve_teleport(ctx, s, feet, facts),
        }
    }

    pub(crate) fn resolve_touch_impact(
        &self,
        ctx: &TouchImpactContext<'_>,
        s: &mut ClassPlay,
        facts: &mut Vec<String>,
    ) -> Result<(), String> {
        self.resolve_touch_impact_checked(ctx, s, facts)
            .map_err(Into::into)
    }
}
