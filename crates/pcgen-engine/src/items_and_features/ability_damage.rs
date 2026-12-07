//! Shared native ability-score damage and resulting HP/zero-score transitions.
use crate::{EngineError, EngineResult};
use pcgen_core::class_play::{BodyImmunity, EncounterCondition};

#[derive(Debug, Clone, Copy)]
pub struct AbilityRecoveryGroupDay<'a> {
    pub targets: &'a [String],
    pub complete_bed_rest: bool,
    pub ordinary_recovery_allowed: bool,
    pub care: Option<&'a std::collections::BTreeMap<String, u32>>,
    pub care_conditions: bool,
    pub source: &'a str,
}

impl crate::Engine {
    pub fn require_ability_recovery_edit(
        &self,
        before: &crate::CharacterDraft,
        after: &crate::CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.scene.ability_recovery_days
            != after.class_play.scene.ability_recovery_days
        {
            return Err(EngineError::rule_failure("Use actual timed natural ability recovery instead of rewriting completed recovery intervals"));
        }
        Ok(())
    }
    pub fn recover_ability_damage_day(
        &self,
        d: &crate::CharacterDraft,
        target: &str,
        complete_bed_rest: bool,
        ordinary_recovery_allowed: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.recover_ability_damage_group_day(
            d,
            AbilityRecoveryGroupDay {
                targets: &[target.to_owned()],
                complete_bed_rest,
                ordinary_recovery_allowed,
                care: None,
                care_conditions: false,
                source,
            },
        )
    }
    fn validate_recovery_group_day(
        &self,
        d: &crate::CharacterDraft,
        request: AbilityRecoveryGroupDay<'_>,
    ) -> EngineResult<()> {
        let AbilityRecoveryGroupDay {
            targets,
            complete_bed_rest,
            ordinary_recovery_allowed,
            care,
            care_conditions,
            source,
        } = request;
        if !ordinary_recovery_allowed
            || source.trim().is_empty()
            || source.len() > 4000
            || targets.is_empty()
            || targets.len() > 6
            || targets
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != targets.len()
        {
            return Err(EngineError::invalid_input("Confirm a bounded group of distinct living recovery recipients and this actual day's eligibility/intervening effects with their source"));
        }
        for target in targets {
            let actor = d.class_play.scene.actors.get(target).ok_or_else(|| {
                EngineError::missing_evidence("Register each recovering creature")
            })?;
            if !actor.living() {
                return Err(EngineError::rule_failure(
                    "Natural ability recovery requires surviving living recipients",
                ));
            }
            let losses = d
                .class_play
                .divine
                .necromancy
                .actors
                .get(target)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Record each recipient's actual ability damage")
                })?;
            if !losses.damage.values().any(|amount| *amount > 0) {
                return Err(EngineError::rule_failure(
                    "Every selected recipient must have recorded temporary ability damage",
                ));
            }
        }
        if let Some(rolls) = care {
            crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
            crate::combat::require_patient_attention(d).map_err(EngineError::from_legacy)?;
            let healer = d
                .class_play
                .scene
                .actors
                .get("self")
                .ok_or_else(|| EngineError::missing_evidence("Register the actual healer"))?;
            if !complete_bed_rest
                || !care_conditions
                || !healer.living()
                || healer.unconscious
                || targets.iter().any(|target| target == "self")
                || rolls.len() != targets.len()
                || targets
                    .iter()
                    .any(|target| rolls.get(target).is_none_or(|die| !(1..=20).contains(die)))
            {
                return Err(EngineError::invalid_input("Full-day care requires a capable separate healer, suitable supplies/light activity, complete patient bed rest and one actual Heal d20 per patient (at most six); eight-hour care needs separate daily-cycle support"));
            }
            for target in targets {
                crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
            }
            for die in rolls.values() {
                self.skill_check_total(d, "Heal", Some(*die), false)
                    .map_err(EngineError::from_legacy)?;
            }
        }
        Ok(())
    }
    pub fn recover_ability_damage_group_day(
        &self,
        d: &crate::CharacterDraft,
        request: AbilityRecoveryGroupDay<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.validate_recovery_group_day(d, request)?;
        let AbilityRecoveryGroupDay {
            targets,
            complete_bed_rest,
            care,
            source,
            ..
        } = request;
        let started = d.class_play.scene.encounter.seconds;
        let mut result = self.advance_ability_time(d, 86400)?;
        let mut context = d.clone();
        context.class_play = result.state.clone();
        let mut any = false;
        for target in targets {
            let care_record = if let Some(rolls) = care {
                let die = *rolls.get(target).ok_or_else(|| {
                    EngineError::missing_evidence("Original patient care roll unavailable")
                })?;
                let capable = result
                    .state
                    .scene
                    .actors
                    .get("self")
                    .is_some_and(|actor| actor.living() && !actor.unconscious)
                    && !crate::combat::condition(&result.state, "self", "unconscious");
                let total = if capable {
                    self.skill_check_total(&context, "Heal", Some(die), false)
                        .map_err(EngineError::from_legacy)?
                } else {
                    0
                };
                Some(pcgen_core::rogue::AbilityRecoveryCare {
                    healer: "self".into(),
                    die,
                    total,
                    passed: capable && total >= 15,
                })
            } else {
                None
            };
            let mut restored = std::collections::BTreeMap::new();
            if result
                .state
                .scene
                .actors
                .get(target)
                .is_some_and(|actor| actor.living())
            {
                let ordinary = if complete_bed_rest { 2u32 } else { 1 };
                let rate = if care_record.as_ref().is_some_and(|care| care.passed) {
                    ordinary * 2
                } else {
                    ordinary
                };
                let losses = result
                    .state
                    .divine
                    .necromancy
                    .actors
                    .get(target)
                    .ok_or_else(|| {
                        EngineError::missing_evidence("Original ability damage record disappeared")
                    })?;
                for (key, amount) in &losses.damage {
                    if matches!(key.as_str(), "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA")
                        && *amount > 0
                    {
                        restored.insert(key.clone(), (*amount).min(rate));
                    }
                }
                restore(&mut result.state, target, &restored, &mut result.facts)?;
            }
            any |= !restored.is_empty();
            result.facts.push(format!("Actual recovery day for {target}: complete bed rest {complete_bed_rest}, care {care_record:?}, restored {restored:?}. Failed care retains ordinary eligible recovery; permanent drain remains separate. Source: {source}."));
            let completed = result.state.scene.encounter.seconds;
            result
                .state
                .scene
                .ability_recovery_days
                .push(pcgen_core::rogue::AbilityRecoveryDay {
                    care: care_record,
                    target: target.clone(),
                    started,
                    completed,
                    complete_bed_rest,
                    restored,
                    source: source.trim().into(),
                });
        }
        crate::primitives::sla::finish_checked(result.state, any, result.facts)
    }
}
/// Restore actual recorded damage, never permanent drain or a temporary penalty.
pub(crate) fn restore(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    amounts: &std::collections::BTreeMap<String, u32>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    restore_loss(state, target, amounts, false, facts)
}
/// Restoration repairs permanent drain through a separate ledger, never by
/// converting it to temporary damage eligible for ordinary recovery.
pub(crate) fn restore_drain(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    amounts: &std::collections::BTreeMap<String, u32>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    restore_loss(state, target, amounts, true, facts)
}
fn restore_loss(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    amounts: &std::collections::BTreeMap<String, u32>,
    permanent: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    crate::dragon_aura::refresh(state);
    if amounts.is_empty() {
        return Ok(());
    }
    let before_con =
        crate::necromancy::score(state, target, "CON").map_err(EngineError::from_legacy)?;
    let was_comatose = ["INT", "WIS", "CHA"]
        .iter()
        .any(|key| crate::necromancy::score(state, target, key) == Ok(0));
    let actor = state
        .divine
        .necromancy
        .actors
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Record recipient ability scores"))?;
    for (key, amount) in amounts {
        if !matches!(key.as_str(), "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA") || *amount == 0 {
            return Err(EngineError::invalid_input(
                "Choose a valid ability and positive damage recovery",
            ));
        }
        let damage = if permanent {
            actor.drain.get_mut(key)
        } else {
            actor.damage.get_mut(key)
        }
        .ok_or_else(|| EngineError::rule_failure("No recorded loss to this ability"))?;
        *damage = damage
            .checked_sub(*amount)
            .ok_or_else(|| EngineError::rule_failure("Recovery exceeds recorded ability damage"))?;
        facts.push(format!(
            "{target}: restored {amount} {key} {}; other loss ledger unchanged",
            if permanent {
                "permanent drain"
            } else {
                "temporary damage"
            }
        ));
    }
    let after_con =
        crate::necromancy::score(state, target, "CON").map_err(EngineError::from_legacy)?;
    if after_con != before_con {
        let hd = i64::from(
            state
                .scene
                .encounter
                .combat
                .get(target)
                .ok_or_else(|| EngineError::missing_evidence("Record recipient HD"))?
                .hit_dice,
        );
        let delta = i64::from((after_con - 10).div_euclid(2) - (before_con - 10).div_euclid(2))
            .checked_mul(hd)
            .ok_or_else(|| EngineError::overflow("Constitution recovery HP overflow"))?;
        let actor = state
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Record recipient ability scores"))?;
        let delta = delta.max(0).min(actor.constitution_hp_loss.max(0));
        actor.constitution_hp_loss -= delta;
        let hp = state
            .scene
            .health
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Record recipient HP"))?;
        hp.maximum = hp
            .maximum
            .checked_add(delta)
            .ok_or_else(|| EngineError::overflow("Maximum HP overflow"))?;
        hp.current = hp
            .current
            .checked_add(delta)
            .ok_or_else(|| EngineError::overflow("Current HP overflow"))?;
        facts.push(format!(
            "{target}: Constitution recovery restores {delta} current and maximum HP"
        ));
    }
    if ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
        .iter()
        .all(|key| crate::necromancy::score(state, target, key).is_ok_and(|score| score > 0))
    {
        state.scene.encounter.conditions.retain(|condition| {
            condition.target != target || condition.source != "Ability Score Loss"
        });
        if was_comatose
            && state
                .scene
                .health
                .get(target)
                .is_some_and(|hp| hp.current >= 0)
        {
            if let Some(actor) = state.scene.actors.get_mut(target) {
                if !actor.dead {
                    actor.unconscious = false;
                }
            }
        }
    }
    Ok(())
}
pub(crate) fn apply(
    d: &crate::CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    key: &str,
    amount: u32,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    apply_loss(d, state, target, key, amount, false, facts)
}
pub(crate) fn apply_drain(
    d: &crate::CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    key: &str,
    amount: u32,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    apply_loss(d, state, target, key, amount, true, facts)
}
fn apply_constitution_hp_loss(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    old_con: i32,
    new_con: i32,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let hd = i64::from(
        state
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register target HD"))?
            .hit_dice,
    );
    let delta = i64::from((new_con - 10).div_euclid(2) - (old_con - 10).div_euclid(2))
        .checked_mul(hd)
        .ok_or_else(|| EngineError::overflow("HP delta overflow"))?;
    let negative = i64::from(crate::necromancy::negative_levels(state, target)) * 5;
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Register target HP"))?;
    let next = hp
        .maximum
        .checked_add(negative)
        .and_then(|value| value.checked_add(delta))
        .ok_or_else(|| EngineError::overflow("HP overflow"))?
        .max(hd)
        - negative;
    let change = next
        .checked_sub(hp.maximum)
        .ok_or_else(|| EngineError::overflow("HP delta overflow"))?;
    hp.current = hp
        .current
        .checked_add(change)
        .ok_or_else(|| EngineError::overflow("HP overflow"))?;
    let loss = state
        .divine
        .necromancy
        .actors
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Scores unavailable"))?;
    loss.constitution_hp_loss = loss
        .constitution_hp_loss
        .checked_add(hp.maximum - next)
        .ok_or_else(|| EngineError::overflow("Constitution HP loss overflow"))?;
    hp.maximum = next;
    facts.push(format!(
        "{target}: Constitution adjusts actual HP to {}/{}",
        hp.current, hp.maximum
    ));
    Ok(())
}
fn apply_zero_score_and_hp_transitions(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    key: &str,
) -> EngineResult<()> {
    if crate::necromancy::score(state, target, key).map_err(EngineError::from_legacy)? == 0 {
        let actor = state
            .scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Actor unavailable"))?;
        if key == "CON" {
            actor.dead = true;
            actor.unconscious = true;
        } else if matches!(key, "INT" | "WIS" | "CHA") {
            actor.unconscious = true;
        }
        state.scene.encounter.conditions.push(EncounterCondition {
            source: "Ability Score Loss".into(),
            target: target.into(),
            name: "helpless".into(),
            remaining_seconds: None,
            aura_radius_feet: None,
        });
    }
    if state
        .scene
        .health
        .get(target)
        .is_some_and(|hp| hp.current <= -10)
    {
        let actor = state
            .scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Actor unavailable"))?;
        actor.dead = true;
        actor.unconscious = true;
    } else if state
        .scene
        .health
        .get(target)
        .is_some_and(|hp| hp.current < 0)
    {
        state
            .scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Actor unavailable"))?
            .unconscious = true;
        state
            .scene
            .health
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("HP unavailable"))?
            .stable = false;
    }
    Ok(())
}
fn apply_loss(
    d: &crate::CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    key: &str,
    amount: u32,
    permanent: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    if amount == 0 {
        return Ok(());
    }
    if permanent
        && (crate::combat::immune(state, target, BodyImmunity::AbilityDrain)
            || state
                .divine
                .necromancy
                .actors
                .get(target)
                .is_some_and(|actor| actor.immune_drain))
    {
        facts.push(format!("{target}: immune to permanent ability drain"));
        return Ok(());
    }
    if !permanent
        && matches!(key, "STR" | "DEX" | "CON")
        && crate::combat::immune(state, target, BodyImmunity::PhysicalAbilityDamage)
    {
        facts.push(format!("{target}: immune to physical ability damage"));
        return Ok(());
    }
    let old_con =
        crate::necromancy::score(state, target, "CON").map_err(EngineError::from_legacy)?;
    let was_dead = state
        .scene
        .actors
        .get(target)
        .is_some_and(|actor| actor.dead);
    let current = crate::necromancy::score(state, target, key)
        .map_err(EngineError::from_legacy)?
        .max(0) as u32;
    let amount = amount.min(current);
    let actor = state
        .divine
        .necromancy
        .actors
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Register affliction scores"))?;
    let damage = if permanent {
        actor.drain.entry(key.into()).or_default()
    } else {
        actor.damage.entry(key.into()).or_default()
    };
    *damage = damage
        .checked_add(amount)
        .ok_or_else(|| EngineError::overflow("Ability damage overflow"))?;
    facts.push(format!(
        "{target}: {key} {} {amount}",
        if permanent {
            "permanent ability drain"
        } else {
            "ability damage"
        }
    ));
    let new_con =
        crate::necromancy::score(state, target, "CON").map_err(EngineError::from_legacy)?;
    if new_con != old_con {
        apply_constitution_hp_loss(state, target, old_con, new_con, facts)?;
    }
    crate::favored_spirits::try_trigger(
        d,
        state,
        target,
        if permanent {
            "Native ability drain/Constitution HP loss"
        } else {
            "Native ability damage/Constitution HP loss"
        },
        facts,
    )
    .map_err(EngineError::from_legacy)?;
    apply_zero_score_and_hp_transitions(state, target, key)?;
    crate::paladin::capture_mount_death(
        d,
        state,
        target,
        "Native ability damage, Constitution zero or resulting HP death",
        facts,
    );
    if !was_dead {
        crate::spirit_shaman::capture_native_death(
            state,
            target,
            if permanent {
                "Native ability drain/Constitution loss death transition"
            } else {
                "Native ability damage/Constitution loss death transition"
            },
        );
    }
    Ok(())
}
