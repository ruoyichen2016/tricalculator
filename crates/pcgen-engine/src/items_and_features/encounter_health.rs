//! Encounter HP transitions. No spell lookup, metamagic or HTML dependencies.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::*;
fn note_concentration_damage(
    state: &mut ClassPlay,
    target: &str,
    damage: i64,
    continuous: bool,
    hit_point_loss: Option<i64>,
    facts: &mut Vec<String>,
) {
    if damage > 0 {
        let index = state.combat.native_damage_events.len();
        let wound = hit_point_loss.filter(|loss| *loss > 0).and_then(|loss| {
            state
                .scene
                .actors
                .get("self")
                .zip(state.scene.actors.get(target))
                .map(|(observer, recipient)| pcgen_core::combat::NativeWound {
                    hit_point_loss: loss,
                    target_body: recipient.body,
                    self_position: [observer.x, observer.y],
                    target_position: [recipient.x, recipient.y],
                    distance_to_self: crate::targeting::distance(observer, recipient),
                    self_plane: crate::monk_actions::actor_plane(state, "self"),
                    target_plane: crate::monk_actions::actor_plane(state, target),
                })
        });
        state
            .combat
            .native_damage_events
            .push(pcgen_core::combat::NativeDamageEvent {
                wound,
                target: target.into(),
                seconds: state.scene.encounter.seconds,
                damage,
                continuous,
                source: "Native HP/nonlethal damage transition".into(),
                source_hit: None,
            });
        facts.push(format!("Native damage event damage:{index}: {target}, damage {damage}, continuous {continuous}. Existing damage is not replayed by later Concentration checks."));
    }
    crate::augment_familiar::note_damage(state, target, damage, continuous, facts);
    if target == "self" && damage > 0 {
        if let Some(record) = state
            .spirit
            .favored_spirit_rites
            .last_mut()
            .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
        {
            record
                .rite
                .injuries
                .push(pcgen_core::spirit_shaman::SpiritRiteInjury {
                    seconds: state.scene.encounter.seconds,
                    damage,
                    continuous,
                    die: None,
                    total: None,
                    passed: None,
                });
            facts.push(
                "Favored rite injury Concentration pending (Heal-equivalent level six).".into(),
            );
        }
    }

    if target == "self" && damage > 0 {
        if let Some(record) = state
            .spirit
            .spirit_warding_rites
            .last_mut()
            .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
        {
            record
                .rite
                .injuries
                .push(pcgen_core::spirit_shaman::SpiritRiteInjury {
                    seconds: state.scene.encounter.seconds,
                    damage,
                    continuous,
                    die: None,
                    total: None,
                    passed: None,
                });
            facts.push("Warding rite injury Concentration pending: DC 13 + damage (half damage for continuous injury).".into());
        }
    }

    if target == "self" && damage > 0 {
        if let Some(rite) = state
            .spirit
            .spirit_blessing_rites
            .last_mut()
            .filter(|rite| rite.ended.is_none() && !rite.completed)
        {
            rite.injuries
                .push(pcgen_core::spirit_shaman::SpiritRiteInjury {
                    seconds: state.scene.encounter.seconds,
                    damage,
                    continuous,
                    die: None,
                    total: None,
                    passed: None,
                });
            facts.push(format!(
                "Blessing rite injury {} requires Concentration before continuation.",
                rite.injuries.len() - 1
            ));
        }
        if crate::spirit_shaman::interrupt_meditation(
            state,
            "Native damage interrupted quiet meditation",
        ) {
            facts.push("Spirit Shaman meditation interrupted by damage; a new uninterrupted hour is required, without spell recovery.".into());
        }
        let now = state.scene.encounter.seconds;
        for (key, casting) in state
            .arcane
            .one_round_castings
            .iter_mut()
            .filter(|(_, casting)| !casting.completed && casting.ended.is_none())
        {
            casting
                .injuries
                .push(pcgen_core::magic::OneRoundCastingInjury {
                    source_hit: None,
                    total: None,
                    damage,
                    continuous,
                    die: None,
                    passed: None,
                });
            facts.push(format!(
                "One-round casting {key}: injury Concentration check {} pending",
                casting.injuries.len() - 1
            ));
        }
        if crate::bard::concentrating(state) {
            state
                .bard
                .performance_injuries
                .push(pcgen_core::bard::PerformanceInjury { damage, continuous });
            facts.push(format!("Performance injury Concentration check pending: damage {damage}, continuous {continuous}; resolve before continuation."));
        }
        if let Some(session) = state
            .draconic
            .dragon_commune
            .as_mut()
            .filter(|session| !session.ended && now < session.ready_at)
        {
            session.injuries.push(DragonCommuneInjury {
                damage,
                continuous,
                die: None,
                total: None,
                passed: None,
            });
            facts.push(format!(
                "Dragon commune casting injury check pending: {}; DC 15 + {}.",
                session.injuries.len() - 1,
                if continuous { damage / 2 } else { damage }
            ));
        }
        if state
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .is_some_and(|session| session.guide_source.is_some())
        {
            facts.push(
                "Guide Magic: Detect Magic ignores injury distractions affecting the shaman."
                    .into(),
            );
        } else if state
            .scene
            .actors
            .get(target)
            .is_some_and(|actor| actor.dead || actor.unconscious)
            || crate::combat::condition(state, target, "unconscious")
        {
            if state
                .combat
                .tactics
                .spellthief_detect_magic
                .take()
                .is_some()
            {
                facts.push("Detect Magic concentration ended through incapacitation; daily use is not refunded.".into());
            }
        } else if let Some(session) = state
            .combat
            .tactics
            .spellthief_detect_magic
            .as_mut()
            .filter(|session| session.expires > now && session.concentration_until >= now)
        {
            session
                .injuries
                .push(pcgen_core::tactics::DetectionConcentrationDamage {
                    damage,
                    continuous,
                    die: None,
                    passed: None,
                });
            facts.push(format!("Detect Magic concentration damage check pending: {}; DC 10 + {} (continuous {continuous}). Resolve before another study round.",session.injuries.len()-1,if continuous {damage/2} else {damage}));
        }
        if state
            .combat
            .tactics
            .paladin_evil_detection
            .as_ref()
            .is_some_and(|session| session.guide_source.is_some())
        {
            facts.push(
                "Guide Magic: Detect Evil ignores injury distractions affecting the shaman.".into(),
            );
        } else if state
            .scene
            .actors
            .get(target)
            .is_some_and(|actor| actor.dead || actor.unconscious)
            || crate::combat::condition(state, target, "unconscious")
        {
            if state.combat.tactics.paladin_evil_detection.take().is_some() {
                facts.push("Detect Evil concentration ended through incapacitation.".into());
            }
        } else if let Some(session) = state
            .combat
            .tactics
            .paladin_evil_detection
            .as_mut()
            .filter(|session| session.expires > now && session.concentration_until >= now)
        {
            session
                .injuries
                .push(pcgen_core::tactics::DetectionConcentrationDamage {
                    damage,
                    continuous,
                    die: None,
                    passed: None,
                });
            facts.push(format!(
                "Detect Evil concentration injury {} pending: DC 11 + {}.",
                session.injuries.len() - 1,
                if continuous { damage / 2 } else { damage }
            ));
        }
        if state
            .spirit
            .spirit_detection
            .as_ref()
            .is_some_and(|session| session.guide_source.is_some())
        {
            facts.push("Guide Magic: the shaman's injury does not require the spirit guide to check Concentration.".into());
        } else if state
            .scene
            .actors
            .get(target)
            .is_some_and(|actor| actor.dead || actor.unconscious)
            || crate::combat::condition(state, target, "unconscious")
        {
            if state.spirit.spirit_detection.take().is_some() {
                facts.push("Detect Spirits concentration ended through incapacitation.".into());
            }
        } else if let Some(session) = state
            .spirit
            .spirit_detection
            .as_mut()
            .filter(|session| session.expires > now && session.concentration_until >= now)
        {
            session
                .injuries
                .push(pcgen_core::tactics::DetectionConcentrationDamage {
                    damage,
                    continuous,
                    die: None,
                    passed: None,
                });
            facts.push(format!(
                "Detect Spirits injury {} pending; DC 11 + {}.",
                session.injuries.len() - 1,
                if continuous { damage / 2 } else { damage }
            ));
        }
    }
}
fn ordinary_familiar_maximum(state: &ClassPlay, target: &str) -> EngineResult<Option<i64>> {
    let Some(binding) = state.companions.ordinary_familiar_health.get(target) else {
        return Ok(None);
    };
    if !state
        .combat
        .tactics
        .encounter_familiars
        .get(target)
        .is_some_and(|(master, source)| master == &binding.master && !source.trim().is_empty())
    {
        return Err(EngineError::rule_failure("Ordinary familiar HP binding no longer matches its encounter relationship; reconcile conversion or ownership first"));
    }
    let master =
        state.scene.health.get(&binding.master).ok_or_else(|| {
            EngineError::missing_evidence("Ordinary familiar master HP unavailable")
        })?;
    let maximum = master.maximum / 2;
    if maximum < 1 {
        return Err(EngineError::rule_failure(
            "Derived ordinary familiar maximum HP is below the structured HP model's minimum",
        ));
    }
    Ok(Some(maximum))
}
pub(crate) fn apply_nonlethal_damage(
    state: &mut ClassPlay,
    target: &str,
    amount: u32,
    source: &str,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    if amount == 0 {
        return Ok(());
    }
    if let Some(maximum) = ordinary_familiar_maximum(state, target)? {
        if state
            .scene
            .health
            .get(target)
            .is_none_or(|hp| hp.maximum != maximum)
        {
            return Err(EngineError::rule_failure("Synchronize ordinary familiar HP after the master's maximum changes before resolving nonlethal damage"));
        }
    }
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register nonlethal recipient"))?;
    if actor.dead || !state.scene.health.contains_key(target) {
        return Err(EngineError::rule_failure(
            "Nonlethal damage requires a living recipient with recorded HP",
        ));
    }
    if crate::combat::immune(state, target, BodyImmunity::NonlethalDamage) {
        facts.push(format!(
            "{target}: immune to nonlethal damage; HP unchanged"
        ));
        return Ok(());
    }
    let wounds = state
        .scene
        .nonlethal_wounds
        .entry(target.into())
        .or_insert(NonlethalWounds {
            amount: 0,
            fast_healing_eligible: 0,
            magical_healing_eligible: Some(0),
            source: source.into(),
        });
    let magical = wounds
        .magical_healing_eligible
        .unwrap_or(wounds.fast_healing_eligible);
    wounds.amount = wounds
        .amount
        .checked_add(amount)
        .ok_or_else(|| EngineError::overflow("Nonlethal damage overflow"))?;
    wounds.fast_healing_eligible = wounds
        .fast_healing_eligible
        .checked_add(amount)
        .ok_or_else(|| EngineError::overflow("Eligible nonlethal overflow"))?;
    wounds.magical_healing_eligible = Some(
        magical
            .checked_add(amount)
            .ok_or_else(|| EngineError::overflow("Magical nonlethal overflow"))?,
    );
    wounds.source = format!("Current wound ledger plus {source}");
    facts.push(format!("{target}: {amount} nonlethal damage from {source}; total {}; lethal HP and massive-damage saves unchanged",wounds.amount));
    crate::bard::break_fascination(state, target, facts);
    note_concentration_damage(state, target, i64::from(amount), false, None, facts);
    crate::feature_resolution::refresh_aura_conditions(state);
    Ok(())
}
/// Ordinary magical HP healing also repairs eligible nonlethal damage; fast
/// healing uses a separate nonlethal-first allocation and must not call this.
pub(crate) fn apply_magical_healing(
    state: &mut ClassPlay,
    target: &str,
    amount: i64,
    cap_half: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    if amount < 0 {
        return Err(EngineError::invalid_input(
            "Magical healing must be nonnegative",
        ));
    }
    apply_healing(state, target, amount, cap_half, facts)?;
    if let Some(wounds) = state.scene.nonlethal_wounds.get_mut(target) {
        let eligible = wounds
            .magical_healing_eligible
            .unwrap_or(wounds.fast_healing_eligible)
            .min(wounds.amount);
        let healed = i64::from(eligible).min(amount) as u32;
        wounds.amount -= healed;
        wounds.fast_healing_eligible = wounds.fast_healing_eligible.saturating_sub(healed);
        if let Some(eligible) = wounds.magical_healing_eligible.as_mut() {
            *eligible = eligible.saturating_sub(healed);
        }
        facts.push(format!("{target}: magical healing also removes {healed} eligible nonlethal damage; {} remains. No extra healing-pool points or action are spent.",wounds.amount));
    }
    Ok(())
}
pub(crate) fn apply_healing(
    state: &mut ClassPlay,
    target: &str,
    amount: i64,
    cap_half: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    // Observe the old consciousness state before healing can remove its cause.
    crate::dragon_aura::refresh(state);
    crate::necromancy::require_actor(state, target).map_err(EngineError::from_legacy)?;
    let loyal = crate::loyal_death::active(state, target);
    let scene = &mut *state.scene;
    let actor = scene
        .actors
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
    if actor.dead {
        return Err(EngineError::rule_failure(
            "Healing cannot restore a dead or destroyed creature",
        ));
    }
    let hp = scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Target HP unavailable"))?;
    let was_dying = hp.current < 0;
    let cap = if cap_half { hp.maximum / 2 } else { hp.maximum };
    let healed = amount.min((cap - hp.current).max(0));
    hp.current = hp
        .current
        .checked_add(healed)
        .ok_or_else(|| EngineError::overflow("HP overflow"))?;
    if healed > 0 {
        hp.stable = true;
        if was_dying && hp.current >= 0 && !loyal {
            actor.unconscious = false;
        }
    }
    facts.push(format!(
        "{target}: healed {healed}; HP {}/{}",
        hp.current, hp.maximum
    ));
    if loyal {
        facts.push("Loyal Beyond Death healing: actual HP restored without erasing an independent unconsciousness flag, refunding challenge uses or settling the paid period. Explicit cessation uses the resulting HP.".into());
    }
    Ok(())
}
#[derive(Debug, Clone, Copy)]
pub(crate) struct DamagePacket<'a> {
    pub(crate) target: &'a str,
    pub(crate) damage: i64,
    pub(crate) massive: Option<u32>,
    pub(crate) fort: i32,
}

pub(crate) fn apply_damage(
    engine: &Engine,
    draft: &CharacterDraft,
    state: &mut ClassPlay,
    packet: DamagePacket<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    apply_damage_concentration(engine, draft, state, packet, false, facts)
}
pub(crate) fn apply_damage_concentration(
    engine: &Engine,
    draft: &CharacterDraft,
    state: &mut ClassPlay,
    packet: DamagePacket<'_>,
    continuous: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    apply_damage_internal(engine, draft, state, packet, continuous, None, facts)
}
pub(crate) fn apply_damage_frozen_massive(
    engine: &Engine,
    draft: &CharacterDraft,
    state: &mut ClassPlay,
    packet: DamagePacket<'_>,
    frozen_massive: Option<bool>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    apply_damage_internal(engine, draft, state, packet, false, frozen_massive, facts)
}
fn apply_damage_internal(
    engine: &Engine,
    draft: &CharacterDraft,
    state: &mut ClassPlay,
    packet: DamagePacket<'_>,
    continuous: bool,
    frozen_massive: Option<bool>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let DamagePacket {
        target,
        damage,
        massive,
        fort,
    } = packet;
    if target == "self" {
        crate::loyal_death::require_no_due(state).map_err(EngineError::from_legacy)?;
    }
    if let Some(maximum) = ordinary_familiar_maximum(state, target)? {
        if state
            .scene
            .health
            .get(target)
            .is_none_or(|hp| hp.maximum != maximum)
        {
            return Err(EngineError::rule_failure("Synchronize ordinary familiar HP after the master's maximum changes before resolving damage"));
        }
    }
    crate::necromancy::require_actor(state, target).map_err(EngineError::from_legacy)?;
    let absorbed = {
        let scene = &mut *state.scene;
        let actor = scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
        if matches!(actor.body, TargetBody::LivingConstruct | TargetBody::Object) {
            return Err(EngineError::not_implemented(
                "HP rules for living constructs and objects are not yet structured",
            ));
        }
        let hp = scene.health.get_mut(target).ok_or_else(|| {
            EngineError::missing_evidence("Target HP unavailable; initialize encounter HP")
        })?;
        if actor.dead {
            return Err(EngineError::rule_failure("Target is dead or destroyed"));
        }
        let absorbed = hp.temporary.min(damage);
        hp.temporary -= absorbed;
        hp.current = hp
            .current
            .checked_sub(damage - absorbed)
            .ok_or_else(|| EngineError::overflow("HP overflow"))?;
        absorbed
    };
    // Release HP/actor field borrows before the immediate source-bound Heal.
    let favored_triggered = crate::favored_spirits::try_trigger(
        draft,
        state,
        target,
        "Native incoming HP damage",
        facts,
    )
    .map_err(EngineError::from_legacy)?;
    let fort = if favored_triggered && damage >= 50 && frozen_massive.is_none() {
        let mut healed_context = draft.clone();
        healed_context.class_play = state.clone();
        let current = engine.effective_save_bonus(
            &healed_context,
            target,
            pcgen_core::magic::SaveKind::Fortitude,
        )?;
        facts.push(format!("Favored immediate Heal refreshed the subsequent massive-damage Fortitude bonus: {fort} -> {current}. Heal does not waive the required massive-damage save or resurrect a failed-save victim."));
        current
    } else {
        fort
    };
    let loyal = crate::loyal_death::active(state, target);
    let scene = &mut *state.scene;
    let actor = scene
        .actors
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Damage target disappeared"))?;
    let hp = scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Damage HP disappeared"))?;
    if actor.body == TargetBody::Living {
        if hp.current <= -10 && !loyal {
            actor.dead = true;
        } else if damage >= 50 {
            let die = massive.ok_or_else(|| {
                EngineError::invalid_input("Massive damage: Fortitude d20 against DC 15 required")
            })?;
            if !(1..=20).contains(&die) {
                return Err(EngineError::invalid_input(
                    "Massive damage requires a Fortitude d20 from 1 to 20",
                ));
            }
            if !frozen_massive.unwrap_or_else(|| {
                crate::feature_resolution::saving_throw_succeeds(draft, target, die, fort, 15)
            }) {
                actor.dead = true;
            }
            facts.push(format!(
                "Massive damage Fortitude d20 {die} + {fort} against DC 15; frozen original result {frozen_massive:?}"
            ));
        }
        if hp.current < 0 && damage > absorbed {
            hp.stable = false;
        }
        if hp.current < 0 && !loyal || actor.dead {
            actor.unconscious = true;
        }
    } else if hp.current <= 0 {
        actor.dead = true;
        actor.unconscious = true;
    }
    facts.push(format!(
        "HP {}/{}; temporary {} (absorbed {}); {}",
        hp.current,
        hp.maximum,
        hp.temporary,
        absorbed,
        if actor.dead {
            "dead/destroyed"
        } else if hp.current < 0 {
            if hp.stable {
                "stable"
            } else {
                "dying"
            }
        } else if hp.current == 0 {
            "disabled"
        } else {
            "alive"
        }
    ));
    if damage > 0 {
        crate::bard::break_fascination(state, target, facts);
    }
    crate::combat::consume_temporary(state, target, absorbed);
    note_concentration_damage(
        state,
        target,
        damage,
        continuous,
        Some(damage - absorbed),
        facts,
    );
    crate::feature_resolution::refresh_aura_conditions(state);
    crate::paladin::capture_mount_death(
        draft,
        state,
        target,
        "Native encounter damage or massive-damage death",
        facts,
    );
    crate::animal_companion::capture_companion_link_death(draft, state, target);
    crate::spirit_shaman::capture_damage_death(state, target);
    Ok(())
}
impl Engine {
    pub(crate) fn evasion_with_freedom(
        &self,
        d: &CharacterDraft,
        state: &ClassPlay,
        target: &str,
        actor: &SceneActor,
        p: &Protections,
    ) -> bool {
        if target != "self" || d.level_in_class("Scout") < 18 {
            return evasion_applies(state, target, actor, p);
        }
        let mut working = d.clone();
        working.class_play = state.clone();
        let effective = self.scout_freedom_context(&working);
        evasion_applies(
            effective
                .as_ref()
                .map(|draft| &draft.class_play)
                .unwrap_or(state),
            target,
            actor,
            p,
        )
    }
    /// Resolve the active character's imported class grants and worn armor at use
    /// time, so changing equipment cannot leave stale scene protection flags.
    /// Other scene actors have no character sheet and retain explicit facts.
    pub fn encounter_protections(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<Protections> {
        let mut p = d
            .class_play
            .scene
            .protections
            .get(target)
            .cloned()
            .ok_or_else(|| EngineError::missing_evidence("Target protections unavailable"))?;
        crate::dragon_aura::add_resistance(self.pack(), d, target, &mut p);
        crate::divine_mind::add_energy_mantle_resistance(d, target, &mut p);
        let familiar_evasion =
            crate::hexblade_familiar::ordinary_profile_active(&d.class_play, target);
        if familiar_evasion {
            p.evasion = Evasion::Improved;
            // Innate familiar Ex ability has no Monk/Rogue armor restriction.
            // Helplessness and freedom to move remain separate prerequisites.
            p.armor_blocks_evasion = false;
        }
        if target != "self" {
            if crate::paladin::mount_present(d, target) {
                p.evasion = Evasion::Improved;
                // This mount feature has no Monk/Rogue armor limitation.
                p.armor_blocks_evasion = false;
            }
            if let Some(growth) = self.bound_companion_growth(d, target)? {
                if growth.improved_evasion {
                    p.evasion = Evasion::Improved;
                } else if growth.evasion && p.evasion == Evasion::None {
                    p.evasion = Evasion::Evasion;
                }
            }
            return Ok(p);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(
                "Character defenses unavailable: resolve character diagnostics first",
            ));
        }
        let has = |suffix: &str| {
            snapshot.active_abilities.iter().any(|name| {
                ["monk", "rogue", "ranger", "rogue_special_ability"]
                    .iter()
                    .any(|class| {
                        name == &format!(
                            "{class}_~_{}",
                            suffix.to_ascii_lowercase().replace(' ', "_")
                        )
                    })
            })
        };
        let native_scout_evasion = d.level_in_class("Scout") >= 5;
        let native_lurk_evasion = d.level_in_class("Lurk") >= 9;
        let native_ninja_evasion = d.level_in_class("Ninja") >= 12
            && crate::ninja::unarmored_light(d, &snapshot.equipment);
        if has("Improved Evasion") {
            p.evasion = Evasion::Improved;
        } else if (has("Evasion")
            || native_scout_evasion
            || native_lurk_evasion
            || native_ninja_evasion)
            && p.evasion == Evasion::None
        {
            p.evasion = Evasion::Evasion;
        }
        if !familiar_evasion
            && (has("Evasion")
                || has("Improved Evasion")
                || native_scout_evasion
                || native_lurk_evasion)
        {
            p.armor_blocks_evasion |= !crate::scout::light_armor(d, &snapshot.equipment);
        }
        crate::warlock::add_energy_resistance(d, &mut p);
        crate::favored_soul::add_energy_resistance(d, &mut p).map_err(EngineError::from_legacy)?;
        Ok(p)
    }

    pub fn save_encounter_health(
        &self,
        d: &CharacterDraft,
        target: &str,
        hp: HitPoints,
        protections: Protections,
    ) -> EngineResult<PlayResult> {
        if ordinary_familiar_maximum(&d.class_play, target)?
            .is_some_and(|maximum| maximum != hp.maximum)
        {
            return Err(EngineError::rule_failure("Ordinary familiar maximum HP must equal half its master's non-temporary maximum, rounded down; synchronize instead of adding Constitution-based HP"));
        }
        let loyal = crate::loyal_death::active(&d.class_play, target);
        if loyal && d.class_play.scene.health.get(target) != Some(&hp) {
            return Err(EngineError::rule_failure("Use actual damage/healing and Loyal Beyond Death settlement instead of importing different HP during an open paid survival period"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
        if matches!(actor.body, TargetBody::LivingConstruct | TargetBody::Object) {
            return Err(EngineError::not_implemented(
                "HP rules for this body type are unavailable",
            ));
        }
        if hp.maximum < 1
            || hp.maximum > 1000000
            || hp.current > hp.maximum
            || hp.current < -1000000
            || !(0..=1000000).contains(&hp.temporary)
            || protections.resistance.values().any(|n| *n > 1000000)
        {
            return Err(EngineError::invalid_input(
                "Invalid encounter HP or resistance",
            ));
        }
        let mut state = d.class_play.clone();
        crate::dragon_aura::refresh(&mut state);
        let a = state
            .scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
        if !loyal {
            a.dead = hp.current <= if a.body == TargetBody::Living { -10 } else { 0 };
            if hp.current < 0 || a.dead {
                a.unconscious = true;
            }
        }
        state.scene.health.insert(target.into(), hp);
        state.scene.protections.insert(target.into(), protections);
        crate::dragon_aura::refresh(&mut state);
        let mut facts = vec![format!(
            "Encounter HP and protections recorded for {target}"
        )];
        crate::hexblade_familiar::capture_bound_death(&mut state);
        crate::hexblade_familiar::refresh_touch_designation(&mut state);
        crate::paladin::capture_mount_death(
            d,
            &mut state,
            target,
            "Explicit encounter HP death transition",
            &mut facts,
        );
        crate::animal_companion::capture_companion_link_death(d, &mut state, target);
        crate::paladin::refresh_mount(&mut state);
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(PlayResult {
            state,
            success: true,
            facts,
        })
    }
}

impl Engine {
    /// Advance only this dying creature's turn; spell clocks are separate.
    pub fn dying_turn(
        &self,
        d: &CharacterDraft,
        target: &str,
        percentile: u32,
    ) -> EngineResult<PlayResult> {
        if !(1..=100).contains(&percentile) {
            return Err(EngineError::invalid_input(
                "Stabilization roll must be 1-100",
            ));
        }
        if crate::loyal_death::active(&d.class_play, target) {
            return Err(EngineError::rule_failure("Resolve Loyal Beyond Death continuation or cessation instead of an ordinary dying-round stabilization roll"));
        }
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        {
            let scene = &mut *state.scene;
            let actor = scene
                .actors
                .get(target)
                .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
            let hp = scene
                .health
                .get_mut(target)
                .ok_or_else(|| EngineError::missing_evidence("HP unavailable"))?;
            if actor.body != TargetBody::Living || actor.dead || hp.current >= 0 || hp.stable {
                return Err(EngineError::rule_failure(
                    "Only a living, dying creature makes this stabilization roll",
                ));
            }
            if percentile <= 10 {
                hp.stable = true;
                facts.push("Stabilized; no HP lost this round".into());
            } else {
                hp.current -= 1;
                let actor = scene
                    .actors
                    .get_mut(target)
                    .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
                actor.dead = hp.current <= -10;
                facts.push(format!(
                    "Stabilization failed: HP {}; {}",
                    hp.current,
                    if actor.dead { "dead" } else { "dying" }
                ));
            }
        }
        crate::paladin::capture_mount_death(
            d,
            &mut state,
            target,
            "Native dying-turn HP death",
            &mut facts,
        );
        crate::animal_companion::capture_companion_link_death(d, &mut state, target);
        crate::paladin::refresh_mount(&mut state);
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(PlayResult {
            state,
            success: percentile <= 10,
            facts,
        })
    }
}

pub(crate) fn evasion_applies(
    state: &ClassPlay,
    target: &str,
    actor: &SceneActor,
    p: &Protections,
) -> bool {
    !crate::combat::condition(state, target, "paralyzed")
        && !crate::combat::condition(state, target, "unconscious")
        && !crate::combat::condition(state, target, "helpless")
        && !p.armor_blocks_evasion
        && !p.helpless
        && !p.bound_or_squeezing
        && !actor.unconscious
        && !actor.dead
}
pub(crate) fn energy_after_resistance(
    p: &Protections,
    energy: pcgen_core::magic::Energy,
    amount: i64,
    facts: &mut Vec<String>,
) -> i64 {
    if p.immunity.contains(&energy) {
        facts.push(format!("{energy:?} immunity: no damage"));
        return 0;
    }
    let resistance = i64::from(p.resistance.get(&energy).copied().unwrap_or(0));
    let n = (amount - resistance).max(0);
    facts.push(format!(
        "{energy:?} resistance {resistance} per attack; final damage {n}"
    ));
    n
}

#[cfg(test)]
mod evasion_tests {
    use super::*;
    use pcgen_core::combat::{ActiveSpell, SpellCondition};

    #[test]
    fn paralysis_disables_evasion_until_expiry_without_manual_flags() {
        let mut state = ClassPlay::default();
        let actor = SceneActor {
            body: TargetBody::Living,
            creature_type: "humanoid".into(),
            dead: false,
            allied: true,
            willing: true,
            unconscious: false,
            x: 0,
            y: 0,
            space: 1,
            touch_reach_feet: 5,
            path: TargetPath::Clear,
        };
        for kind in [Evasion::Evasion, Evasion::Improved] {
            let mut p = Protections {
                evasion: kind,
                ..Default::default()
            };
            state.scene.encounter.seconds = 0;
            state.combat.combat_state.effects.insert(
                "ghoul".into(),
                ActiveSpell {
                    casting: "cast-1".into(),
                    name: "Ghoul Touch".into(),
                    target: "self".into(),
                    caster_level: 3,
                    expires: 6,
                    condition: SpellCondition::Paralyzed,
                },
            );
            assert!(!evasion_applies(&state, "self", &actor, &p));
            assert!(evasion_applies(&state, "other", &actor, &p));
            state.scene.encounter.seconds = 6;
            assert!(evasion_applies(&state, "self", &actor, &p));
            p.armor_blocks_evasion = true;
            assert!(!evasion_applies(&state, "self", &actor, &p));
            p.armor_blocks_evasion = false;
            p.helpless = true;
            assert!(!evasion_applies(&state, "self", &actor, &p));
        }
    }
}
