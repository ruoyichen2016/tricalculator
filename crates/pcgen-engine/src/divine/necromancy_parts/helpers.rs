use super::negative_levels;
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, necromancy::*};
use std::collections::BTreeMap;

pub(crate) fn require_turning_action(d: &CharacterDraft) -> EngineResult<()> {
    crate::spellthief::require_supernatural_use(d, "self")?;
    crate::monk_actions::require_action_available(d)?;
    crate::native_charge::require_ordinary_action(d)?;
    crate::combat::require_attention(d)?;
    if crate::mantle_confusion::confused(d, "self")
        && !d
            .class_play
            .combat
            .tactics
            .confusion_turn
            .is_some_and(|(_, behavior)| {
                behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
            })
    {
        return Err(EngineError::rule_failure(
            "This untargeted turning operation requires Act Normally while confused; weapon attacks, fleeing, retaliation and nearest-target behavior need their dedicated resolution",
        ));
    }
    if let Some(actor) = d.class_play.scene.actors.get("self") {
        if actor.dead
            || actor.unconscious
            || ["paralyzed", "dazed", "fascinated", "panicked"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "Turning requires a conscious, capable actor able to present the divine focus",
            ));
        }
    }
    Ok(())
}

pub(crate) fn bolstered_hd(state: &ClassPlay, target: &str, actual: u32) -> u32 {
    state
        .divine
        .necromancy
        .bolsters
        .iter()
        .filter(|effect| effect.target == target && effect.expires > state.scene.encounter.seconds)
        .map(|effect| effect.effective_hd)
        .fold(actual, u32::max)
}

pub(super) const DAY: u64 = 86_400;
pub(crate) fn require_actor(s: &ClassPlay, target: &str) -> EngineResult<()> {
    if s.combat
        .combat_state
        .exposures
        .values()
        .any(|e| e.target == target && e.saved.is_none())
    {
        return Err(EngineError::rule_failure(format!(
            "{target}: stench save pending; resolve it before using affected values"
        )));
    }
    if s.divine
        .necromancy
        .actors
        .get(target)
        .is_some_and(|a| a.needs_level_rebuild)
    {
        Err(EngineError::missing_evidence(format!(
            "{target}: unavailable after permanent level loss; rebuild the external actor's class-dependent facts first"
        )))
    } else {
        Ok(())
    }
}
pub(super) fn finish(mut state: ClassPlay, facts: Vec<String>) -> EngineResult<PlayResult> {
    crate::feature_resolution::refresh_aura_conditions(&mut state);
    state.revision = state
        .revision
        .checked_add(1)
        .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
    Ok(PlayResult {
        state,
        ledger: None,
        success: true,
        facts,
    })
}
pub(crate) fn score(s: &ClassPlay, target: &str, key: &str) -> EngineResult<i32> {
    score_with_context(s, target, key, None)
}
pub(crate) fn score_for_character(
    d: &CharacterDraft,
    target: &str,
    key: &str,
) -> EngineResult<i32> {
    score_with_context(&d.class_play, target, key, Some(d))
}
fn score_with_context(
    s: &ClassPlay,
    target: &str,
    key: &str,
    draft: Option<&CharacterDraft>,
) -> EngineResult<i32> {
    let a =
        s.divine.necromancy.actors.get(target).ok_or_else(|| {
            EngineError::missing_evidence("Record affliction ability scores first")
        })?;
    let base = *a
        .scores
        .get(key)
        .ok_or_else(|| EngineError::missing_evidence(format!("{target}: {key} unavailable")))?;
    let enhancement = crate::augment_familiar::enhancement_delta(s, target, key)?;
    let base = (base
        .checked_add(enhancement)
        .ok_or_else(|| EngineError::overflow("Ability enhancement overflow"))?
        - a.damage.get(key).copied().unwrap_or(0) as i32
        - a.drain.get(key).copied().unwrap_or(0) as i32)
        .max(0);
    Ok(if let Some(draft) = draft {
        crate::combat::modified_score_for_character(draft, target, key, base)
    } else {
        crate::combat::modified_score(s, target, key, base)
    })
}
pub(crate) fn ability_delta(s: &ClassPlay, target: &str, key: &str) -> EngineResult<i32> {
    let Some(base) = s
        .divine
        .necromancy
        .actors
        .get(target)
        .and_then(|actor| actor.scores.get(key))
    else {
        return Ok(0);
    };
    Ok((score(s, target, key)? - 10).div_euclid(2) - (base - 10).div_euclid(2))
}
pub(crate) fn save_delta(s: &ClassPlay, target: &str, key: &str) -> EngineResult<i32> {
    Ok(-negative_levels(s, target) + ability_delta(s, target, key)?)
}
pub(super) fn conditional_save(
    engine: &Engine,
    d: &CharacterDraft,
    target: &str,
    disease: bool,
) -> EngineResult<i32> {
    if target != "self" {
        return Ok(0);
    }
    let (name, key) = if disease {
        (
            "Mental Bastion",
            "sleep_stun_poison_paralysis_disease_save_bonus",
        )
    } else {
        ("Negative Energy Resistance", "save_bonus")
    };
    match engine
        .class_feature_values(d)?
        .iter()
        .find(|f| f.class_id == "Dread Necromancer" && f.name == name)
    {
        Some(f) => f
            .values
            .get(key)
            .copied()
            .ok_or_else(|| EngineError::rule_data(format!("{name}: save bonus unavailable"))),
        None => Ok(0),
    }
}
#[derive(Debug, Clone, Copy)]
pub struct NegativeLevelResolution<'a> {
    pub index: usize,
    pub roll: u32,
    pub removed_ranks: &'a BTreeMap<String, f64>,
    pub lost_ability: Option<&'a str>,
    pub lost_feat: Option<&'a str>,
    pub external_hp_loss: Option<u32>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct FortitudeCheck<'a> {
    pub(super) target: &'a str,
    pub(super) dc: i32,
    pub(super) roll: Option<u32>,
    pub(super) extra: i32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct DiseaseDamageContext<'a> {
    pub(super) target: &'a str,
    pub(super) rule: &'a DiseaseRule,
    pub(super) rolls: &'a AfflictionRolls,
    pub(super) extra: i32,
}

pub(super) fn fort(
    engine: &Engine,
    draft: &CharacterDraft,
    s: &ClassPlay,
    check: FortitudeCheck<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<bool> {
    let FortitudeCheck {
        target,
        dc,
        roll,
        extra,
    } = check;
    require_actor(s, target)?;
    let roll = roll
        .filter(|n| (1..=20).contains(n))
        .ok_or_else(|| EngineError::invalid_input("Fortitude d20 1-20 required"))?;
    let mut context = draft.clone();
    context.class_play = s.clone();
    let bonus = engine
        .effective_save_bonus(&context, target, pcgen_core::magic::SaveKind::Fortitude)?
        .checked_add(extra)
        .ok_or_else(|| EngineError::overflow("Affliction save bonus overflow"))?;
    let yes =
        crate::feature_resolution::saving_throw_succeeds(draft, target, roll, bonus, i64::from(dc));
    facts.push(format!(
        "{target}: Fortitude {roll} + {bonus} vs {dc}: {}",
        if yes { "saved" } else { "failed" }
    ));
    Ok(yes)
}
pub(super) fn damage(
    engine: &Engine,
    draft: &CharacterDraft,
    s: &mut ClassPlay,
    ctx: DiseaseDamageContext<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let DiseaseDamageContext {
        target,
        rule,
        rolls: r,
        extra,
    } = ctx;
    let old_con = score(s, target, "CON")?;
    let mut amounts = BTreeMap::new();
    for (key, sides) in &rule.damage {
        let n = r
            .damage
            .get(key)
            .copied()
            .filter(|n| *n >= 1 && *n <= *sides)
            .ok_or_else(|| {
                EngineError::invalid_input(format!("{key}: disease damage roll 1-{sides} required"))
            })?;
        amounts.insert(key.clone(), n.min(score(s, target, key)? as u32));
    }
    let secondary = rule.blindness && amounts.values().any(|n| *n >= 2) || rule.drain;
    for (key, n) in &amounts {
        *s.divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Ability scores unavailable"))?
            .damage
            .entry(key.clone())
            .or_default() += n;
    }
    let secondary_failed = secondary
        && !fort(
            engine,
            draft,
            s,
            FortitudeCheck {
                target,
                dc: rule.dc,
                roll: r.secondary_save,
                extra,
            },
            facts,
        )?;
    for (key, n) in &amounts {
        let drain = u32::from(rule.drain && secondary_failed && *n > 0);
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Ability scores unavailable"))?;
        let dmg = a
            .damage
            .get_mut(key)
            .ok_or_else(|| EngineError::rule_failure("Recorded ability damage unavailable"))?;
        *dmg = dmg.saturating_sub(drain);
        *a.drain.entry(key.clone()).or_default() += drain;
        facts.push(format!(
            "{target}: {key} damage {}, permanent drain {drain}",
            n - drain
        ));
    }
    if rule.blindness && secondary_failed {
        s.scene.encounter.conditions.push(EncounterCondition {
            source: rule.name.clone(),
            target: target.into(),
            name: "blinded".into(),
            remaining_seconds: None,
            aura_radius_feet: None,
        });
    }
    let new_con = score(s, target, "CON")?;
    if new_con != old_con {
        let hd = s
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Record target HD first"))?
            .hit_dice as i64;
        let delta = i64::from((new_con - 10).div_euclid(2) - (old_con - 10).div_euclid(2)) * hd;
        let negative_hp = i64::from(negative_levels(s, target)) * 5;
        let hp = s
            .scene
            .health
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Record target HP first"))?;
        let next = (hp.maximum + negative_hp + delta).max(hd) - negative_hp;
        s.divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Ability scores unavailable"))?
            .constitution_hp_loss += hp.maximum - next;
        hp.current += next - hp.maximum;
        hp.maximum = next;
        facts.push(format!(
            "{target}: Constitution updates HP to {}/{}",
            hp.current, hp.maximum
        ));
    }
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        if score(s, target, key)? == 0 {
            let actor = s
                .scene
                .actors
                .get_mut(target)
                .ok_or_else(|| EngineError::missing_evidence("Unknown actor"))?;
            if key == "CON" {
                actor.dead = true;
                actor.unconscious = true;
            } else if ["INT", "WIS", "CHA"].contains(&key) {
                actor.unconscious = true;
            }
            s.scene.encounter.conditions.push(EncounterCondition {
                source: "Ability Score Loss".into(),
                target: target.into(),
                name: "helpless".into(),
                remaining_seconds: None,
                aura_radius_feet: None,
            });
        }
    }
    crate::paladin::capture_mount_death(
        draft,
        s,
        target,
        "Native disease ability damage or drain death",
        facts,
    );
    Ok(())
}

fn apply_armed_disease_rider(
    engine: &Engine,
    draft: &CharacterDraft,
    s: &mut ClassPlay,
    target: &str,
    r: &AfflictionRolls,
    immune_disease: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let Some(armed) = s.divine.necromancy.armed_disease.take() else {
        return Ok(());
    };
    if immune_disease {
        facts.push(format!("{target}: disease immune; armed touch discharged"));
        return Ok(());
    }
    if !fort(
        engine,
        draft,
        s,
        FortitudeCheck {
            target,
            dc: armed.dc,
            roll: r.save,
            extra: conditional_save(engine, draft, target, true)?,
        },
        facts,
    )? {
        if s.divine
            .necromancy
            .diseases
            .iter()
            .any(|c| c.target == target && c.rule.name == armed.rule.name)
        {
            facts.push("Existing disease does not stack".into());
        } else {
            damage(
                engine,
                draft,
                s,
                DiseaseDamageContext {
                    target,
                    rule: &armed.rule,
                    rolls: r,
                    extra: conditional_save(engine, draft, target, true)?,
                },
                facts,
            )?;
            s.divine.necromancy.diseases.push(DiseaseCase {
                remove_disease_minimum: None,
                origin: AfflictionOrigin::Supernatural,
                origin_source: "Native supernatural disease touch rider".into(),
                target: target.into(),
                rule: armed.rule,
                due: s.scene.encounter.seconds + DAY,
                successes: 0,
            });
        }
    }
    Ok(())
}

fn apply_armed_drain_rider(
    engine: &Engine,
    draft: &CharacterDraft,
    s: &mut ClassPlay,
    target: &str,
    immune_drain: bool,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let Some(armed) = s.divine.necromancy.armed_drain.take() else {
        return Ok(());
    };
    if immune_drain {
        facts.push(format!(
            "{target}: energy drain immune; armed touch discharged"
        ));
        return Ok(());
    }
    let feature = engine
        .class_feature_values(draft)?
        .into_iter()
        .find(|f| f.class_id == "Dread Necromancer" && f.name == "Enervating Touch")
        .ok_or_else(|| EngineError::rule_failure("Enervating Touch no longer acquired"))?;
    let spent = s
        .scene
        .resources
        .daily
        .entry("Dread Necromancer: Enervating Touch".into())
        .or_default();
    *spent = spent
        .checked_add(armed.count)
        .filter(|n| *n <= feature.daily_uses.unwrap_or(0))
        .ok_or_else(|| {
            EngineError::rule_failure("Enervating Touch daily negative-level budget exhausted")
        })?;
    let hd = s
        .scene
        .encounter
        .combat
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Record HD first"))?
        .hit_dice;
    let hp = s
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Record HP first"))?;
    hp.current -= 5 * i64::from(armed.count);
    hp.maximum -= 5 * i64::from(armed.count);
    for _ in 0..armed.count {
        let loss_start = s.psionics.psionic_level_losses.len();
        crate::psionic_drain::apply_one(
            engine,
            draft,
            s,
            target,
            "Dread Necromancer Enervating Touch",
            u64::MAX,
            facts,
        )?;
        let psionic_loss_index = if s.psionics.psionic_level_losses.len() > loss_start {
            Some(loss_start)
        } else {
            None
        };
        let lost_slot = if target == "self" {
            let mut current = draft.clone();
            current.class_play = s.clone();
            engine
                .evaluate(&current)
                .spell_slots
                .into_iter()
                .filter_map(|(key, cap)| {
                    let (track, level) = key.rsplit_once('|')?;
                    let level = level.parse::<u32>().ok()?;
                    let spent = s
                        .scene
                        .resources
                        .slots_spent
                        .get(&track.to_ascii_lowercase())
                        .and_then(|m| m.get(&level))
                        .copied()
                        .unwrap_or(0);
                    (cap > spent).then_some((level, key))
                })
                .max()
                .map(|(_, key)| key)
        } else {
            None
        };
        s.divine.necromancy.negative_levels.push(NegativeLevel {
            psionic_loss_index,
            target: target.into(),
            dc: armed.dc,
            due: s.scene.encounter.seconds + DAY,
            lost_slot,
        });
    }
    if let Some(choices) = s.psionics.psionic_drain_choices.remove(target) {
        if !choices.resources.is_empty() {
            return Err(EngineError::invalid_input(
                "Unused power-loss choices remain after Enervating Touch",
            ));
        }
    }
    if s.scene.health.contains_key("self") {
        crate::combat::apply_temporary(
            s,
            "self",
            "Enervating Touch",
            5 * i64::from(armed.count),
            s.scene.encounter.seconds + 3600,
            facts,
        )?;
    }
    if negative_levels(s, target) >= hd as i32 {
        let a = s
            .scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
        a.dead = true;
        a.unconscious = true;
    }
    facts.push(format!(
        "{target}: {} negative levels; -5 HP and -1 to rolls/effective level each; individual saves due in 24 hours",
        armed.count
    ));
    Ok(())
}

pub(crate) fn touch_riders(
    engine: &Engine,
    draft: &CharacterDraft,
    s: &mut ClassPlay,
    target: &str,
    r: &AfflictionRolls,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let actor = s
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
    let living = actor.body == TargetBody::Living;
    let immune_disease = engine.class_affliction_immunity(
        draft,
        target,
        BodyImmunity::Disease,
        DiseaseOrigin::Supernatural,
    )? || actor.dead
        || !living
        || s.divine
            .necromancy
            .actors
            .get(target)
            .is_some_and(|a| a.immune_disease);
    let immune_drain = actor.dead
        || !living
        || s.divine
            .necromancy
            .actors
            .get(target)
            .is_some_and(|a| a.immune_drain);
    apply_armed_disease_rider(engine, draft, s, target, r, immune_disease, facts)?;
    apply_armed_drain_rider(engine, draft, s, target, immune_drain, facts)?;
    crate::paladin::capture_mount_death(
        draft,
        s,
        target,
        "Native touch-rider energy-drain death",
        facts,
    );
    Ok(())
}
