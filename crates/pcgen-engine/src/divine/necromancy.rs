//! RAW afflictions and rebuking share the encounter ledger and atomic commit path.
use crate::{
    class_play::PlayResult,
    mechanism_vm::{
        resolve_damage_pipeline, DamageDefenseContext, DamagePipelineReport, DamagePipelineRequest,
        InvocationParams, MechanismVm, RawDamageComponent, RollAnswer, SaveMitigationInput,
        TargetHpState, VmEvent, VmInvokeRequest, VmStep,
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
/// Origin matters for Purity of Body and inherited ordinary-disease cures.
pub use pcgen_core::necromancy::DiseaseOrigin;
use pcgen_core::{
    abstract_values::DiceTerm,
    class_play::*,
    encounter_ledger::{EncounterLedger, PoolKey},
    mechanisms::{
        ActionEconomyCost, ActorId, ChoiceItem, ConditionId, DamageKindTag, DamageStageHook,
        DamageTransformSpec, HookTag, MechanismAtom, MechanismSpec, ParamSpec, PoolId, PoolKind,
        PoolResetCadence, PoolSpec, RiderHookSpec, SaveDamageEffect,
    },
    necromancy::*,
    rule_lens::DrClosureLens,
};
pub use pcgen_engine_core::play_queries::necromancy::negative_levels;
use std::collections::{BTreeMap, BTreeSet};

#[path = "ledger.rs"]
pub mod ledger;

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

const DAY: u64 = 86_400;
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
fn finish(mut state: ClassPlay, facts: Vec<String>) -> EngineResult<PlayResult> {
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
fn conditional_save(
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
struct FortitudeCheck<'a> {
    target: &'a str,
    dc: i32,
    roll: Option<u32>,
    extra: i32,
}

#[derive(Debug, Clone, Copy)]
struct DiseaseDamageContext<'a> {
    target: &'a str,
    rule: &'a DiseaseRule,
    rolls: &'a AfflictionRolls,
    extra: i32,
}

fn fort(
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
fn damage(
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
impl Engine {
    /// Class-granted immunity only; body type and externally recorded immunity
    /// remain the responsibility of the event's existing protection checks.
    pub fn class_affliction_immunity(
        &self,
        d: &CharacterDraft,
        target: &str,
        kind: BodyImmunity,
        origin: DiseaseOrigin,
    ) -> EngineResult<bool> {
        if target != "self" {
            return Ok(false);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure("Class immunity data unavailable"));
        }
        let has = |id: &str| snapshot.active_abilities.iter().any(|a| a == id);
        Ok(match kind {
            BodyImmunity::Disease => {
                (d.level_in_class("Paladin") >= 3 && crate::paladin::active(d))
                    || origin == DiseaseOrigin::Ordinary && has("monk_~_purity_of_body")
            }
            BodyImmunity::Poison => {
                crate::druid_actions::druid_abilities_available(d) && has("druid_~_venom_immunity")
                    || has("monk_~_diamond_body")
                        && d.encounter_ledger
                            .monk_diamond_body_suppressions()
                            .is_empty()
                        && !crate::spellthief::supernatural_use_blocked(&d.class_play, "self")
            }
            _ => false,
        })
    }

    pub fn necromancy_diseases(&self) -> Vec<DiseaseRule> {
        self.class_magic("Dread Necromancer")
            .map(|m| m.diseases.clone())
            .unwrap_or_default()
    }
    pub fn save_affliction_actor(
        &self,
        d: &CharacterDraft,
        target: &str,
        mut actor: AfflictedActor,
    ) -> EngineResult<PlayResult> {
        if !d.class_play.scene.actors.contains_key(target)
            || ["STR", "DEX", "CON", "INT", "WIS", "CHA"].iter().any(|k| {
                let undead = d
                    .class_play
                    .scene
                    .actors
                    .get(target)
                    .is_some_and(|a| a.body == TargetBody::Undead);
                if undead && *k == "CON" {
                    false
                } else {
                    actor.scores.get(*k).is_none_or(|n| {
                        !(if undead && *k == "INT" { 0 } else { 1 }..=100).contains(n)
                    })
                }
            })
        {
            return Err(EngineError::invalid_input(
                "Register actor and all six ability scores (1-100)",
            ));
        }
        let mut s = d.class_play.clone();
        if let Some(old) = s.divine.necromancy.actors.get(target) {
            actor.damage = old.damage.clone();
            actor.drain = old.drain.clone();
            actor.last_recovery = old.last_recovery;
            actor.constitution_hp_loss = old.constitution_hp_loss;
            actor.permanent_levels_lost = old.permanent_levels_lost;
            actor.needs_level_rebuild = old.needs_level_rebuild;
        } else {
            actor.last_recovery = s.scene.encounter.seconds;
        }
        if target == "self" && actor.scores != d.stats {
            return Err(EngineError::rule_failure(
                "Self baseline scores must match the character editor",
            ));
        }
        s.divine.necromancy.actors.insert(target.into(), actor);
        finish(s, vec![format!("{target}: saved affliction facts")])
    }
    pub fn arm_necromantic_touch(
        &self,
        d: &CharacterDraft,
        disease: Option<&str>,
        count: u32,
    ) -> EngineResult<PlayResult> {
        let name = if disease.is_some() {
            "Scabrous Touch"
        } else {
            "Enervating Touch"
        };
        let f = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| f.class_id == "Dread Necromancer" && f.name == name)
            .ok_or_else(|| EngineError::rule_failure("Class feature not acquired"))?;
        let mut s = d.class_play.clone();
        let origin = s
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self first"))?;
        if origin.dead || origin.unconscious {
            return Err(EngineError::rule_failure("User cannot act"));
        }
        let spent = s
            .scene
            .resources
            .daily
            .entry(format!("{}: {}", f.class_id, f.name))
            .or_default();
        let cost = if disease.is_some() { 1 } else { count };
        if cost == 0
            || cost > 2
            || spent
                .checked_add(cost)
                .is_none_or(|n| n > f.daily_uses.unwrap_or(0))
        {
            return Err(EngineError::rule_failure(
                "Insufficient daily uses or invalid negative-level count (1-2)",
            ));
        }
        if let Some(name) = disease {
            if s.divine.necromancy.armed_disease.is_some() {
                return Err(EngineError::rule_failure(
                    "A disease touch is already armed",
                ));
            }
            let rule = self
                .class_magic("Dread Necromancer")
                .and_then(|m| m.diseases.iter().find(|x| x.name == name))
                .ok_or_else(|| EngineError::invalid_input("Unknown disease"))?
                .clone();
            s.divine.necromancy.armed_disease = Some(ArmedDisease {
                rule,
                dc: *f
                    .values
                    .get("initial_fortitude_dc")
                    .ok_or_else(|| EngineError::rule_data("Initial DC unavailable"))?,
            });
        } else {
            if s.divine.necromancy.armed_drain.is_some() {
                return Err(EngineError::rule_failure(
                    "An enervating touch is already armed",
                ));
            }
            s.divine.necromancy.armed_drain = Some(ArmedDrain {
                count,
                dc: *f
                    .values
                    .get("removal_save_dc")
                    .ok_or_else(|| EngineError::rule_data("Removal DC unavailable"))?,
            });
        }
        if disease.is_some() {
            *spent += cost;
        }
        finish(
            s,
            vec![format!(
                "Swift action: {name} armed until the next successful Charnel Touch"
            )],
        )
    }
    pub fn queue_guardian_spirit_disease_save(
        &self,
        d: &CharacterDraft,
        index: usize,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        let case = d
            .class_play
            .divine
            .necromancy
            .diseases
            .get(index)
            .ok_or_else(|| EngineError::invalid_input("Unknown disease case"))?;
        if !self.has_guardian_spirit(d)
            || !immediate_confirmed
            || !(1..=20).contains(&reroll)
            || case.target != "self"
            || d.class_play.scene.encounter.seconds < case.due
            || d.class_play.arcane.guardian_spirit_save.is_some()
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || d.class_play
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0)
                >= 1
            || d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.dead)
        {
            return Err(EngineError::rule_failure(
                "Guardian Spirit requires a due disease save on self, its feat, an available daily save reroll and immediate-use confirmation",
            ));
        }
        let mut state = d.class_play.clone();
        state.arcane.guardian_spirit_save = Some(pcgen_core::magic::GuardianSpiritSave {
            kind: pcgen_core::magic::GuardianSpiritSaveKind::Disease,
            casting: format!(
                "disease:{index}:{}:{}:{}",
                case.rule.name, case.due, case.successes
            ),
            round: 0,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        finish(
            state,
            vec![format!(
                "Guardian Spirit replacement {reroll} queued for due daily disease save {index}; the ordinary disease resolution owns damage and recovery"
            )],
        )
    }
    pub fn queue_guardian_spirit_disease_secondary_save(
        &self,
        d: &CharacterDraft,
        index: usize,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        let case = d
            .class_play
            .divine
            .necromancy
            .diseases
            .get(index)
            .ok_or_else(|| EngineError::invalid_input("Unknown disease case"))?;
        if !case.rule.blindness && !case.rule.drain {
            return Err(EngineError::rule_failure(
                "This disease has no supported extra blindness/drain save",
            ));
        }
        // Reuse the daily-case eligibility and unique binding, then identify
        // the extra check separately so it cannot replace the primary save.
        let mut result =
            self.queue_guardian_spirit_disease_save(d, index, reroll, immediate_confirmed)?;
        result
            .state
            .arcane
            .guardian_spirit_save
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Guardian disease queue unavailable"))?
            .kind = pcgen_core::magic::GuardianSpiritSaveKind::DiseaseSecondary;
        result.facts = vec![format!(
            "Guardian Spirit replacement {reroll} queued for disease case {index}'s extra blindness/drain save, only if actual daily damage triggers it. The original daily save is unchanged."
        )];
        Ok(result)
    }
    pub fn resolve_disease_day(
        &self,
        d: &CharacterDraft,
        index: usize,
        r: &AfflictionRolls,
    ) -> EngineResult<PlayResult> {
        let mut s = d.class_play.clone();
        let c = s
            .divine
            .necromancy
            .diseases
            .get(index)
            .ok_or_else(|| EngineError::invalid_input("Unknown disease case"))?
            .clone();
        if s.scene.encounter.seconds < c.due {
            return Err(EngineError::rule_failure(
                "Next disease save is not due yet",
            ));
        }
        let mut facts = Vec::new();
        let save = if c.target == "self" {
            let original = r.save.filter(|die| (1..=20).contains(die)).ok_or_else(|| {
                EngineError::invalid_input("Supply the original disease Fortitude d20")
            })?;
            Some(self.guardian_spirit_save_roll(
                d,
                &mut s,
                crate::class_features::GuardianSpiritSaveRoll {
                    kind: pcgen_core::magic::GuardianSpiritSaveKind::Disease,
                    casting: &format!("disease:{index}:{}:{}:{}", c.rule.name, c.due, c.successes),
                    round: 0,
                    original,
                },
                &mut facts,
            )?)
        } else {
            r.save
        };
        let yes = fort(
            self,
            d,
            &s,
            FortitudeCheck {
                target: &c.target,
                dc: c.rule.dc,
                roll: save,
                extra: conditional_save(self, d, &c.target, true)?,
            },
            &mut facts,
        )?;
        facts.push(format!(
            "{}: {} daily save {}",
            c.target,
            c.rule.name,
            if yes { "succeeded" } else { "failed" }
        ));
        if !yes {
            let mut damage_rolls = r.clone();
            let mut blindness_trigger = false;
            if c.rule.blindness {
                for (ability, sides) in &c.rule.damage {
                    let amount = r
                        .damage
                        .get(ability)
                        .copied()
                        .filter(|amount| *amount >= 1 && *amount <= *sides)
                        .ok_or_else(|| {
                            EngineError::invalid_input(format!(
                                "{ability}: disease damage roll 1-{sides} required"
                            ))
                        })?;
                    blindness_trigger |=
                        amount.min(score(&s, &c.target, ability)?.max(0) as u32) >= 2;
                }
            }
            let extra_save = c.rule.drain || blindness_trigger;
            if c.target == "self" && extra_save {
                let original = r
                    .secondary_save
                    .filter(|die| (1..=20).contains(die))
                    .ok_or_else(|| {
                        EngineError::invalid_input(
                            "Supply the original extra disease Fortitude d20",
                        )
                    })?;
                damage_rolls.secondary_save = Some(self.guardian_spirit_save_roll(
                    d,
                    &mut s,
                    crate::class_features::GuardianSpiritSaveRoll {
                        kind: pcgen_core::magic::GuardianSpiritSaveKind::DiseaseSecondary,
                        casting: &format!(
                            "disease:{index}:{}:{}:{}",
                            c.rule.name, c.due, c.successes
                        ),
                        round: 0,
                        original,
                    },
                    &mut facts,
                )?);
            }
            damage(
                self,
                d,
                &mut s,
                DiseaseDamageContext {
                    target: &c.target,
                    rule: &c.rule,
                    rolls: &damage_rolls,
                    extra: conditional_save(self, d, &c.target, true)?,
                },
                &mut facts,
            )?;
        }
        let current = &mut s.divine.necromancy.diseases[index];
        current.successes = if yes { current.successes + 1 } else { 0 };
        current.due += DAY;
        if current.successes >= 2 {
            s.divine.necromancy.diseases.remove(index);
            facts.push(
                "Two consecutive successes: disease cured; existing ability damage remains".into(),
            );
        }
        finish(s, facts)
    }
    pub fn cure_disease(&self, d: &CharacterDraft, index: usize) -> EngineResult<PlayResult> {
        let mut s = d.class_play.clone();
        if index >= s.divine.necromancy.diseases.len() {
            return Err(EngineError::invalid_input("Unknown disease case"));
        }
        s.divine.necromancy.diseases.remove(index);
        finish(
            s,
            vec!["External disease cure recorded; ability damage and drain remain".into()],
        )
    }
    pub fn turn_undead(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
    ) -> EngineResult<PlayResult> {
        self.resolve_undead_turning(d, check, dice, false)
    }

    pub fn rebuke_undead(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
        _targets: &[String],
    ) -> EngineResult<PlayResult> {
        self.resolve_undead_turning(d, check, dice, true)
    }
    fn collect_turning_targets(
        s: &ClassPlay,
        rebuke: bool,
    ) -> EngineResult<Vec<(u32, String, u32, u32)>> {
        let origin = s
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let all_targets: Vec<_> = s
            .scene
            .actors
            .iter()
            .filter(|(id, a)| {
                id.as_str() != "self"
                    && a.body == TargetBody::Undead
                    && !a.dead
                    && (!rebuke || !s.divine.necromancy.commands.contains_key(*id))
            })
            .map(|(id, _)| id.clone())
            .collect();
        let mut eligible = vec![];
        let mut unique = std::collections::BTreeSet::new();
        for id in &all_targets {
            if !unique.insert(id) {
                return Err(EngineError::invalid_input("Duplicate rebuking target"));
            }
            require_actor(s, id)?;
            let a = s
                .scene
                .actors
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
            if a.body != TargetBody::Undead || a.dead {
                return Err(EngineError::rule_failure("Select active undead only"));
            }
            if crate::targeting::distance(origin, a) > 60
                || crate::monk_actions::require_same_plane(s, "self", id).is_err()
                || !matches!(a.path, TargetPath::Clear | TargetPath::Obscured)
            {
                continue;
            }
            let hd = s
                .scene
                .encounter
                .combat
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead HD"))?
                .hit_dice;
            let resistance = s
                .divine
                .necromancy
                .actors
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead turn resistance"))?
                .turn_resistance;
            eligible.push((
                crate::targeting::distance(origin, a),
                id.clone(),
                bolstered_hd(s, id, hd)
                    .checked_add(resistance)
                    .ok_or_else(|| EngineError::overflow("Effective HD overflow"))?,
                hd,
            ));
        }
        eligible.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        Ok(eligible)
    }
    fn apply_turning_target(
        s: &mut ClassPlay,
        id: String,
        effective: u32,
        turning_level: u32,
        result: i32,
        rebuke: bool,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if !rebuke {
            if turning_level >= 2 * effective {
                s.scene
                    .actors
                    .get_mut(&id)
                    .ok_or_else(|| EngineError::missing_evidence("Unknown undead"))?
                    .dead = true;
                if let Some(hp) = s.scene.health.get_mut(&id) {
                    hp.current = 0;
                }
                facts.push(format!("{id}: destroyed by turning"));
            } else {
                s.scene
                    .encounter
                    .conditions
                    .retain(|c| !(c.target == id && c.source == "Turn Undead"));
                s.scene.encounter.conditions.push(EncounterCondition {
                    source: "Turn Undead".into(),
                    target: id.clone(),
                    name: "turned".into(),
                    remaining_seconds: Some(60),
                    aura_radius_feet: None,
                });
                s.divine
                    .necromancy
                    .turning_checks
                    .insert(id.clone(), result);
                s.divine.necromancy.turning_sources.insert(
                    id.clone(),
                    UndeadTurningSource {
                        origin: "self".into(),
                        check: result,
                        source: "Native undead turning".into(),
                    },
                );
                facts.push(format!(
                    "{id}: turned for 10 rounds; flee or cower if unable to flee; approaching within 10 feet ends turning"
                ));
            }
            return Ok(());
        }
        let used = s
            .divine
            .necromancy
            .commands
            .values()
            .try_fold(0u32, |sum, hd| {
                sum.checked_add(*hd)
                    .ok_or_else(|| EngineError::overflow("Commanded-undead HD total overflow"))
            })?;
        let after = used
            .checked_sub(s.divine.necromancy.commands.get(&id).copied().unwrap_or(0))
            .and_then(|remaining| remaining.checked_add(effective))
            .ok_or_else(|| EngineError::overflow("Commanded-undead allocation overflow"))?;
        if turning_level
            >= effective
                .checked_mul(2)
                .ok_or_else(|| EngineError::overflow("Commanding threshold overflow"))?
            && after <= turning_level
        {
            s.divine.necromancy.commands.insert(id.clone(), effective);
            facts.push(format!(
                "{id}: commanded indefinitely (separate rebuking pool)"
            ));
        } else {
            s.scene
                .encounter
                .conditions
                .retain(|c| !(c.target == id && c.source == "Rebuke Undead"));
            s.scene.encounter.conditions.push(EncounterCondition {
                source: "Rebuke Undead".into(),
                target: id.clone(),
                name: "cowering".into(),
                remaining_seconds: Some(60),
                aura_radius_feet: None,
            });
            facts.push(format!(
                "{id}: cowering for 10 rounds; attacks against it gain +2"
            ));
        }
        Ok(())
    }
    fn attach_turning_ledger(
        &self,
        d: &CharacterDraft,
        mut next_ledger: EncounterLedger,
        mut play: PlayResult,
        max_uses: u32,
        spent_before: u32,
        rebuke: bool,
    ) -> EngineResult<PlayResult> {
        let actor_id = ActorId::new("self");
        next_ledger.register_pool(
            actor_id.clone(),
            PoolId::new(TURN_UNDEAD_POOL_ID),
            max_uses,
            PoolResetCadence::Daily,
        );
        if let Some(p) = next_ledger.pools.get_mut(&PoolKey::new(
            actor_id.clone(),
            PoolId::new(TURN_UNDEAD_POOL_ID),
        )) {
            p.spent = spent_before.min(max_uses);
        }
        let spec = dnd35_turning_mechanism_spec(max_uses, rebuke);
        let step = MechanismVm::start(
            &next_ledger,
            VmInvokeRequest {
                actor: actor_id,
                spec,
                open_riders: Vec::new(),
                owned_features: BTreeSet::new(),
                flex_catalog: Vec::new(),
                params: InvocationParams::default(),
            },
        )?;
        if let VmStep::Complete(out) = step {
            next_ledger = out.ledger;
        }
        ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    fn resolve_undead_turning(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
        rebuke: bool,
    ) -> EngineResult<PlayResult> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&check) || dice.iter().any(|n| !(1..=6).contains(n)) {
            return Err(EngineError::invalid_input("Supply a d20 and two d6 rolls"));
        }
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err(EngineError::rule_failure("Character snapshot unavailable"));
        }
        let t = snap
            .turning
            .ok_or_else(|| EngineError::rule_failure("No turning ability"))?;
        if t.mode
            != if rebuke {
                crate::TurningMode::Rebuke
            } else {
                crate::TurningMode::Turn
            }
        {
            return Err(EngineError::rule_failure(
                "Turning mode does not match the selected action",
            ));
        }
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let ledger_spent = ledger::require_ledger_pool_available(
            &next_ledger,
            &ActorId::new("self"),
            &PoolId::new(TURN_UNDEAD_POOL_ID),
            "No rebuking attempts remaining",
        )?;
        let max_uses = t.times_per_day.max(0) as u32;
        let spent_before = d
            .class_play
            .scene
            .resources
            .turning_spent
            .max(ledger_spent.unwrap_or(0));
        if spent_before >= max_uses {
            return Err(EngineError::rule_failure("No rebuking attempts remaining"));
        }
        let mut s = d.class_play.clone();
        s.scene.resources.turning_spent = spent_before;
        crate::reactive_actions::spend_standard_action(&mut s)?;
        let eligible = Self::collect_turning_targets(&s, rebuke)?;
        let cha = (snap
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("CHA unavailable"))?
            - 10)
            .div_euclid(2);
        let synergy = self.undead_turning_rank_synergy(d)?;
        let check_penalty = crate::combat::ability_check_condition_penalty(&d.class_play, "self")
            + negative_levels(&d.class_play, "self");
        let result = check as i32 + cha + synergy - check_penalty;
        let offset = if result <= 0 {
            -4
        } else if result >= 22 {
            4
        } else {
            (result - 1) / 3 - 3
        };
        let max_hd = (t.level as i32 + offset).max(0) as u32;
        let mut budget = (dice[0] as i32 + dice[1] as i32 + t.damage_bonus).max(0) as u32;
        let mut facts = vec![format!(
            "Undead turning: standard action spent, no opportunity attack; maximum effective HD {max_hd}; HD budget {budget}; Knowledge (religion) synergy +{synergy}; ability-check/negative-level penalty -{check_penalty}; turning check {result}"
        )];
        for (_, id, effective, _hd) in eligible {
            if effective > max_hd || effective > budget {
                continue;
            }
            budget -= effective;
            Self::apply_turning_target(&mut s, id, effective, t.level, result, rebuke, &mut facts)?;
        }
        s.scene.resources.turning_spent = spent_before + 1;
        let play = finish(s, facts)?;
        self.attach_turning_ledger(d, next_ledger, play, max_uses, spent_before, rebuke)
    }
    pub fn bolster_undead(
        &self,
        d: &CharacterDraft,
        roll: u32,
        targets: &[String],
        recipients_adjudicated: bool,
    ) -> EngineResult<PlayResult> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&roll) || targets.is_empty() || !recipients_adjudicated {
            return Err(EngineError::invalid_input(
                "Supply a d20 and the source-adjudicated bolstering recipients",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure("Character snapshot unavailable"));
        }
        let turning = snapshot
            .turning
            .ok_or_else(|| EngineError::rule_failure("Acquire undead rebuking"))?;
        if turning.mode != crate::TurningMode::Rebuke {
            return Err(EngineError::rule_failure(
                "Bolstering requires undead rebuking",
            ));
        }
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let ledger_spent = ledger::require_ledger_pool_available(
            &next_ledger,
            &ActorId::new("self"),
            &PoolId::new(TURN_UNDEAD_POOL_ID),
            "No rebuking uses remain",
        )?;
        let spent_before = d
            .class_play
            .scene
            .resources
            .turning_spent
            .max(ledger_spent.unwrap_or(0));
        if spent_before >= turning.times_per_day.max(0) as u32 {
            return Err(EngineError::rule_failure("No rebuking uses remain"));
        }
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let synergy = self.undead_turning_rank_synergy(d)?;
        let check_penalty = crate::combat::ability_check_condition_penalty(&d.class_play, "self")
            + negative_levels(&d.class_play, "self");
        let check =
            i64::from(roll) + i64::from(charisma) + i64::from(synergy) - i64::from(check_penalty);
        let offset = if check <= 0 {
            -4
        } else if check >= 22 {
            4
        } else {
            (check - 1) / 3 - 3
        };
        let effective = u32::try_from((i64::from(turning.level) + offset).max(0))
            .map_err(|_| EngineError::overflow("Bolstering HD overflow"))?;
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let mut unique = std::collections::BTreeSet::new();
        for target in targets {
            if !unique.insert(target) {
                return Err(EngineError::invalid_input("Duplicate bolstering recipient"));
            }
            let actor =
                d.class_play.scene.actors.get(target).ok_or_else(|| {
                    EngineError::missing_evidence("Register bolstering recipient")
                })?;
            if actor.dead
                || actor.body != TargetBody::Undead
                || crate::targeting::distance(origin, actor) > 60
                || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
                || crate::monk_actions::require_same_plane(&d.class_play, "self", target).is_err()
            {
                return Err(EngineError::rule_failure(
                    "Bolstering requires active undead within 60 feet, line of effect and the same plane; an undead origin may include itself",
                ));
            }
            if !d.class_play.scene.encounter.combat.contains_key(target) {
                return Err(EngineError::missing_evidence("Record recipient actual HD"));
            }
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.scene.resources.turning_spent = spent_before + 1;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(60)
            .ok_or_else(|| EngineError::overflow("Bolstering expiry overflow"))?;
        state
            .divine
            .necromancy
            .bolsters
            .retain(|effect| effect.expires > state.scene.encounter.seconds);
        let mut facts = vec![format!(
            "Bolstering check {check} (ability-check/negative-level penalty -{check_penalty}): table result {effective} effective HD, until second {expires}; standard action and one rebuking use spent. Recipient allocation was explicitly adjudicated."
        )];
        for target in targets {
            let actual = state
                .scene
                .encounter
                .combat
                .get(target)
                .ok_or_else(|| EngineError::missing_evidence("Recipient HD unavailable"))?
                .hit_dice;
            if effective > actual {
                state.divine.necromancy.bolsters.push(UndeadBolster {
                    origin: "self".into(),
                    target: target.clone(),
                    effective_hd: effective,
                    expires,
                });
            }
            facts.push(format!(
                "{target}: actual HD {actual}, bolstered turning HD {}; actual HP, BAB, saves and creature HD do not increase.",
                bolstered_hd(&state, target, actual)
            ));
        }
        let mut play = finish(state, facts)?;
        ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }
    /// Import a source-adjudicated ongoing turning event, not another attempt.
    pub fn record_external_undead_turning(
        &self,
        d: &CharacterDraft,
        origin: &str,
        target: &str,
        check: i32,
        remaining: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if origin == target || !d.class_play.scene.actors.contains_key(origin) {
            return Err(EngineError::missing_evidence(
                "Register a distinct original turning actor",
            ));
        }
        let recipient = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the turned undead"))?;
        if recipient.dead
            || recipient.body != TargetBody::Undead
            || !(1..=60).contains(&remaining)
            || !(-10000..=10000).contains(&check)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Record a living undead recipient, original check, remaining duration 1-60 seconds and event source",
            ));
        }
        let active = d
            .class_play
            .scene
            .encounter
            .conditions
            .iter()
            .any(|effect| {
                effect.target == target
                    && effect.source == "Turn Undead"
                    && effect.name == "turned"
                    && effect.remaining_seconds.is_none_or(|seconds| seconds > 0)
            });
        if active
            && d.class_play
                .divine
                .necromancy
                .turning_sources
                .get(target)
                .is_some_and(|record| record.origin != origin)
        {
            return Err(EngineError::rule_failure(
                "Another origin's turning is active; resolve overlapping source effects explicitly before replacing provenance",
            ));
        }
        let mut state = d.class_play.clone();
        state.scene.encounter.conditions.retain(|effect| {
            !(effect.target == target && effect.source == "Turn Undead" && effect.name == "turned")
        });
        state.scene.encounter.conditions.push(EncounterCondition {
            source: "Turn Undead".into(),
            target: target.into(),
            name: "turned".into(),
            remaining_seconds: Some(remaining),
            aura_radius_feet: None,
        });
        state.divine.necromancy.turning_checks.remove(target);
        state.divine.necromancy.turning_sources.insert(
            target.into(),
            UndeadTurningSource {
                origin: origin.into(),
                check,
                source: source.trim().into(),
            },
        );
        finish(
            state,
            vec![format!(
                "External turning recorded: {origin} turned {target}, original check {check}, {remaining} seconds remaining; source {source}. No current actor action or turning use is spent for importing this already resolved event."
            )],
        )
    }
    pub fn dispel_undead_turning(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
    ) -> EngineResult<PlayResult> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&check) || dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err(EngineError::invalid_input(
                "Supply a turning d20 and two damage d6 results",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure("Character snapshot unavailable"));
        }
        let turning = snapshot
            .turning
            .ok_or_else(|| EngineError::rule_failure("Acquire undead rebuking"))?;
        if turning.mode != crate::TurningMode::Rebuke {
            return Err(EngineError::rule_failure(
                "Dispelling turning requires undead rebuking",
            ));
        }
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let ledger_spent = ledger::require_ledger_pool_available(
            &next_ledger,
            &ActorId::new("self"),
            &PoolId::new(TURN_UNDEAD_POOL_ID),
            "No rebuking uses remain",
        )?;
        let spent_before = d
            .class_play
            .scene
            .resources
            .turning_spent
            .max(ledger_spent.unwrap_or(0));
        if spent_before >= turning.times_per_day.max(0) as u32 {
            return Err(EngineError::rule_failure("No rebuking uses remain"));
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let synergy = self.undead_turning_rank_synergy(d)?;
        let check_penalty = crate::combat::ability_check_condition_penalty(&d.class_play, "self")
            + negative_levels(&d.class_play, "self");
        let total = check as i32 + charisma + synergy - check_penalty;
        let mut budget = (dice[0] as i32 + dice[1] as i32 + turning.damage_bonus).max(0) as u32;
        let mut candidates = Vec::new();
        for (id, actor) in &d.class_play.scene.actors {
            let active = d
                .class_play
                .scene
                .encounter
                .conditions
                .iter()
                .any(|effect| {
                    effect.target == *id
                        && effect.source == "Turn Undead"
                        && effect.name == "turned"
                        && effect
                            .remaining_seconds
                            .is_none_or(|remaining| remaining > 0)
                });
            if actor.dead
                || actor.body != TargetBody::Undead
                || !active
                || crate::targeting::distance(origin, actor) > 60
                || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
                || crate::monk_actions::require_same_plane(&d.class_play, "self", id).is_err()
            {
                continue;
            }
            let original = d
                .class_play
                .divine
                .necromancy
                .turning_sources
                .get(id)
                .map(|record| record.check)
                .or_else(|| d.class_play.divine.necromancy.turning_checks.get(id).copied())
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "An active turning effect lacks its original check; establish source provenance before dispelling it",
                    )
                })?;
            let hd = d
                .class_play
                .scene
                .encounter
                .combat
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead HD"))?
                .hit_dice;
            let resistance = d
                .class_play
                .divine
                .necromancy
                .actors
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead turn resistance"))?
                .turn_resistance;
            candidates.push((
                crate::targeting::distance(origin, actor),
                id.clone(),
                bolstered_hd(&d.class_play, id, hd)
                    .checked_add(resistance)
                    .ok_or_else(|| EngineError::overflow("Effective HD overflow"))?,
                original,
            ));
        }
        candidates.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.scene.resources.turning_spent = spent_before + 1;
        let mut facts = vec![format!(
            "Dispel turning: standard action and one rebuking use spent; check {total}, HD budget {budget}, religion synergy {synergy}, ability-check/negative-level penalty -{check_penalty}."
        )];
        let mut dispelled_targets = Vec::new();
        for (_, id, hd, original) in candidates {
            if total < original || hd > budget {
                continue;
            }
            budget -= hd;
            state.scene.encounter.conditions.retain(|effect| {
                !(effect.target == id && effect.source == "Turn Undead" && effect.name == "turned")
            });
            state.divine.necromancy.turning_checks.remove(&id);
            state.divine.necromancy.turning_sources.remove(&id);
            facts.push(format!(
                "{id}: turning ended, check {total} meets original {original}; {hd} effective HD spent. No rebuke or command is applied."
            ));
            dispelled_targets.push(id);
        }
        let mut play = finish(state, facts)?;
        for dispelled in dispelled_targets {
            next_ledger.remove_condition(
                &ActorId::new(dispelled.as_str()),
                &ConditionId::new("turned"),
            );
        }
        ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }
    pub fn release_rebuked_undead(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<PlayResult> {
        let mut s = d.class_play.clone();
        s.divine
            .necromancy
            .commands
            .remove(target)
            .ok_or_else(|| EngineError::rule_failure("Target is not commanded"))?;
        s.divine.necromancy.mental_orders.remove(target);
        finish(s, vec![format!("{target}: command relinquished")])
    }
}
impl Engine {
    /// A permanent level loss edits the sole advancement history, never an offset level.
    pub fn queue_guardian_spirit_negative_level_save(
        &self,
        d: &CharacterDraft,
        index: usize,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        let level = d
            .class_play
            .divine
            .necromancy
            .negative_levels
            .get(index)
            .ok_or_else(|| EngineError::invalid_input("Unknown negative level"))?;
        if !self.has_guardian_spirit(d)
            || !immediate_confirmed
            || !(1..=20).contains(&reroll)
            || level.target != "self"
            || d.class_play.scene.encounter.seconds < level.due
            || d.class_play.arcane.guardian_spirit_save.is_some()
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || d.class_play
                .scene
                .resources
                .daily
                .get("guardian_spirit_save")
                .copied()
                .unwrap_or(0)
                >= 1
            || d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.dead)
        {
            return Err(EngineError::rule_failure(
                "Guardian Spirit requires a due negative-level removal save on self, its feat, immediate-use confirmation and one remaining daily save reroll",
            ));
        }
        let mut state = d.class_play.clone();
        state.arcane.guardian_spirit_save = Some(pcgen_core::magic::GuardianSpiritSave {
            kind: pcgen_core::magic::GuardianSpiritSaveKind::NegativeLevel,
            casting: format!("negative-level:{index}:{}:{}", level.due, level.dc),
            round: 0,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        finish(
            state,
            vec![format!(
                "Guardian Spirit replacement {reroll} queued for negative level {index}'s due removal save; ordinary removal/level-loss resolution remains required"
            )],
        )
    }
    pub fn resolve_negative_level(
        &self,
        d: &CharacterDraft,
        resolution: NegativeLevelResolution<'_>,
    ) -> EngineResult<(CharacterDraft, Vec<String>)> {
        let NegativeLevelResolution {
            index,
            roll,
            external_hp_loss,
            ..
        } = resolution;
        let mut next = d.clone();
        let mut s = d.class_play.clone();
        crate::dragon_aura::refresh(&mut s);
        let n = s
            .divine
            .necromancy
            .negative_levels
            .get(index)
            .ok_or_else(|| EngineError::invalid_input("Unknown negative level"))?
            .clone();
        if s.scene.encounter.seconds < n.due {
            return Err(EngineError::rule_failure("The 24-hour save is not due yet"));
        }
        let mut facts = vec![];
        let roll = if n.target == "self" {
            self.guardian_spirit_save_roll(
                d,
                &mut s,
                crate::class_features::GuardianSpiritSaveRoll {
                    kind: pcgen_core::magic::GuardianSpiritSaveKind::NegativeLevel,
                    casting: &format!("negative-level:{index}:{}:{}", n.due, n.dc),
                    round: 0,
                    original: roll,
                },
                &mut facts,
            )?
        } else {
            roll
        };
        let success = fort(
            self,
            d,
            &s,
            FortitudeCheck {
                target: &n.target,
                dc: n.dc,
                roll: Some(roll),
                extra: conditional_save(self, d, &n.target, false)?,
            },
            &mut facts,
        )?;
        s.divine.necromancy.negative_levels.remove(index);
        if let Some(loss_index) = n.psionic_loss_index {
            let loss = s
                .psionics
                .psionic_level_losses
                .get_mut(loss_index)
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "Original negative-level power-loss record unavailable",
                    )
                })?;
            if loss.target != n.target || loss.expires != u64::MAX {
                return Err(EngineError::rule_failure(
                    "Original negative-level power-loss binding is inconsistent",
                ));
            }
            loss.ended = Some(
                if success {
                    "Original negative level removed by successful 24-hour save"
                } else {
                    "Original negative level converted to permanent level loss; eligibility requires the resulting actual progression"
                }
                .into(),
            );
            facts.push(
                "Original psionic access block ended with its bound negative level; lost PP are not returned"
                    .into(),
            );
        }
        let hp = s
            .scene
            .health
            .get_mut(&n.target)
            .ok_or_else(|| EngineError::missing_evidence("HP unavailable"))?;
        hp.maximum += 5;
        hp.current += 5;
        if !success {
            if n.target == "self" {
                self.apply_self_permanent_level_loss(d, &mut next, &mut s, resolution, &mut facts)?;
            } else {
                let loss = external_hp_loss
                    .filter(|n| *n > 0 && *n <= 1000)
                    .ok_or_else(|| {
                        EngineError::invalid_input(
                            "Supply the HP gained at the victim's most recent level",
                        )
                    })?;
                let hp = s
                    .scene
                    .health
                    .get_mut(&n.target)
                    .ok_or_else(|| EngineError::missing_evidence("Record target HP"))?;
                hp.maximum -= i64::from(loss);
                hp.current -= i64::from(loss);
                let c = s
                    .scene
                    .encounter
                    .combat
                    .get_mut(&n.target)
                    .ok_or_else(|| EngineError::missing_evidence("Record victim HD"))?;
                c.hit_dice = c.hit_dice.saturating_sub(1);
                let a = s
                    .divine
                    .necromancy
                    .actors
                    .get_mut(&n.target)
                    .ok_or_else(|| EngineError::missing_evidence("Record victim abilities"))?;
                a.permanent_levels_lost += 1;
                a.needs_level_rebuild = true;
                if c.hit_dice == 0 {
                    s.scene
                        .actors
                        .get_mut(&n.target)
                        .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?
                        .dead = true;
                }
                facts.push(
                    "External actor lost a level: update its class-dependent saves, BAB and abilities from its own advancement history before further actions"
                        .into(),
                );
            }
            facts.push(
                "Failed save: negative level removed, most recent character level permanently lost"
                    .into(),
            );
        } else {
            facts.push("Negative level removed; 5 HP restored".into());
        }
        crate::paladin::capture_mount_death(
            d,
            &mut s,
            &n.target,
            "Native permanent level-loss death",
            &mut facts,
        );
        crate::paladin::refresh_mount(&mut s);
        s.revision = s
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        next.class_play = s;
        Ok((next, facts))
    }
    fn remove_lost_level_skill_ranks(
        &self,
        d: &CharacterDraft,
        next: &mut CharacterDraft,
        class_id: &str,
        removed_ranks: &BTreeMap<String, f64>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let progression = crate::progression::find_progression(self.pack(), class_id)
            .ok_or_else(|| EngineError::rule_data("Missing lost-level class progression"))?;
        let progression = crate::progression::spellthief_progression(d, class_id, progression);
        let int = next
            .stats
            .get("INT")
            .ok_or_else(|| EngineError::missing_evidence("INT unavailable"))?;
        let points = f64::from(crate::progression::skill_points_for_level(
            &progression,
            crate::progression::find_race(self.pack(), &next.race_id),
            (int - 10).div_euclid(2),
            false,
        ));
        let class_skills = crate::effects::class_skill_names_for_class(self.pack(), d, class_id);
        let mut used = 0.0;
        let mut allocation = removed_ranks.clone();
        if allocation.values().all(|n| *n == 0.0) {
            let mut remaining = points;
            let mut ranked: Vec<_> = next
                .skills
                .iter()
                .map(|(name, ranks)| (name.clone(), *ranks))
                .collect();
            ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            for (name, ranks) in ranked {
                let cost = if class_skills.iter().any(|x| x.eq_ignore_ascii_case(&name)) {
                    1.0
                } else {
                    2.0
                };
                let lost = ranks.min(remaining / cost);
                allocation.insert(name, lost);
                remaining -= lost * cost;
                if remaining <= 0.0 {
                    break;
                }
            }
            facts.push(
                "Unknown skill history: RAW fallback removes ranks from highest-ranked skills"
                    .into(),
            );
        }
        for (name, ranks) in &allocation {
            let existing = next.skills.get_mut(name).ok_or_else(|| {
                EngineError::invalid_input("Unknown skill in level-loss allocation")
            })?;
            if !ranks.is_finite() || *ranks < 0.0 || *ranks > *existing {
                return Err(EngineError::invalid_input("Invalid removed skill ranks"));
            }
            used += ranks
                * if class_skills.iter().any(|x| x.eq_ignore_ascii_case(name)) {
                    1.0
                } else {
                    2.0
                };
            *existing -= ranks;
        }
        if used > points {
            return Err(EngineError::rule_failure(format!(
                "Removed ranks cost {used}; last level supplied {points} skill points"
            )));
        }
        Ok(())
    }

    fn apply_self_permanent_level_loss(
        &self,
        d: &CharacterDraft,
        next: &mut CharacterDraft,
        s: &mut ClassPlay,
        resolution: NegativeLevelResolution<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let NegativeLevelResolution {
            removed_ranks,
            lost_ability,
            lost_feat,
            ..
        } = resolution;
        if d.is_gestalt() {
            return Err(EngineError::not_implemented(
                "Permanent level loss requires an explicit lane history; this action handles single-class progression",
            ));
        }
        let frame = next
            .advancement
            .pop()
            .ok_or_else(|| EngineError::rule_failure("No level to lose"))?;
        if next.advancement.is_empty() {
            s.scene
                .actors
                .get_mut("self")
                .ok_or_else(|| EngineError::missing_evidence("Register self"))?
                .dead = true;
            return Ok(());
        }
        let lane = frame
            .lanes
            .first()
            .ok_or_else(|| EngineError::missing_evidence("Missing advancement lane"))?;
        self.remove_lost_level_skill_ranks(d, next, &lane.class_id, removed_ranks, facts)?;
        if frame.character_level % 4 == 0 {
            let key = lost_ability
                .map(str::to_string)
                .or_else(|| {
                    next.stats
                        .iter()
                        .max_by_key(|(_, v)| *v)
                        .map(|(k, _)| k.clone())
                })
                .ok_or_else(|| {
                    EngineError::missing_evidence("Ability increase history unavailable")
                })?;
            *next
                .stats
                .get_mut(&key)
                .ok_or_else(|| EngineError::invalid_input("Unknown lost ability"))? -= 1;
        }
        let gained: Vec<_> = next
            .feat_acquired_at
            .iter()
            .filter(|(_, level)| **level == frame.character_level)
            .map(|(name, _)| name.clone())
            .collect();
        if frame.character_level % 3 == 0
            && gained.is_empty()
            && lost_feat.is_none()
            && !next.abilities.is_empty()
        {
            return Err(EngineError::invalid_input(
                "Select the feat acquired at the lost level",
            ));
        }
        for name in gained.iter().map(String::as_str).chain(lost_feat) {
            next.abilities.retain(|(_, f)| f != name);
            next.feat_acquired_at.remove(name);
        }
        let level = i32::try_from(next.advancement.len()).unwrap_or(i32::MAX);
        let midpoint = 500i32.saturating_mul(level).saturating_mul(level);
        let previous: i32 = next
            .advancement
            .iter()
            .take(next.advancement.len().saturating_sub(1))
            .flat_map(|f| &f.lanes)
            .fold(0i32, |acc, l| acc.saturating_add(l.experience_gained));
        let last_lane = next
            .advancement
            .last_mut()
            .and_then(|frame| frame.lanes.first_mut())
            .ok_or_else(|| {
                EngineError::missing_evidence("Remaining advancement frame has no class lane")
            })?;
        last_lane.experience_gained = midpoint.saturating_sub(previous);
        let learning_prefix = format!("{}.AdvancedLearning.", lane.class_id);
        next.choices.retain(|key, _| {
            key.strip_prefix(&learning_prefix)
                .and_then(|n| n.parse::<u32>().ok())
                .is_none_or(|n| n < lane.class_level)
        });
        next.class_play = s.clone();
        let before_snapshot = self.evaluate(d);
        let after_snapshot = self.evaluate(next);
        if !before_snapshot.is_available() || !after_snapshot.is_available() {
            return Err(EngineError::rule_failure(format!(
                "Permanent level-loss evaluation unavailable: {}",
                after_snapshot.diagnostics.join("; ")
            )));
        }
        if let Some(defense) = s.scene.defenses.get_mut("self") {
            for (key, total) in [
                ("Fortitude", &mut defense.fortitude),
                ("Reflex", &mut defense.reflex),
                ("Will", &mut defense.will),
            ] {
                let before = *before_snapshot
                    .saves
                    .get(key)
                    .ok_or_else(|| EngineError::rule_failure("Previous save unavailable"))?
                    + 1;
                let after = *after_snapshot
                    .saves
                    .get(key)
                    .ok_or_else(|| EngineError::rule_failure("Post-loss save unavailable"))?;
                *total = total
                    .checked_add(after - before)
                    .ok_or_else(|| EngineError::overflow("Save total overflow"))?;
            }
        }
        let change = i64::from(after_snapshot.hit_points - (before_snapshot.hit_points + 5));
        let hp = s
            .scene
            .health
            .get_mut("self")
            .ok_or_else(|| EngineError::missing_evidence("Record self HP"))?;
        hp.maximum += change;
        hp.current += change;
        if let Some(a) = s.divine.necromancy.actors.get_mut("self") {
            a.scores = next.stats.clone();
        }
        if let Some(c) = s.scene.encounter.combat.get_mut("self") {
            c.hit_dice = c.hit_dice.saturating_sub(1);
        }
        Ok(())
    }
    pub fn recover_ability_damage(
        &self,
        d: &CharacterDraft,
        target: &str,
        bed_rest: bool,
    ) -> EngineResult<PlayResult> {
        let mut s = d.class_play.clone();
        crate::dragon_aura::refresh(&mut s);
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Record ability scores"))?;
        if s.scene.encounter.seconds < a.last_recovery + DAY {
            return Err(EngineError::rule_failure(
                "A full recovery day has not elapsed",
            ));
        }
        let before_con = score(&d.class_play, target, "CON")?;
        let was_comatose = ["INT", "WIS", "CHA"]
            .iter()
            .any(|key| score(&d.class_play, target, key) == Ok(0));
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Record ability scores"))?;
        a.last_recovery += DAY;
        for n in a.damage.values_mut() {
            *n = n.saturating_sub(if bed_rest { 2 } else { 1 });
        }
        let after_con = score(&s, target, "CON")?;
        let hd = s
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Record HD"))?
            .hit_dice as i64;
        let delta =
            i64::from((after_con - 10).div_euclid(2) - (before_con - 10).div_euclid(2)) * hd;
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Record ability scores"))?;
        let delta = delta.min(a.constitution_hp_loss);
        a.constitution_hp_loss -= delta;
        let hp = s
            .scene
            .health
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Record HP"))?;
        hp.maximum += delta;
        hp.current += delta;
        let recovered = ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .iter()
            .all(|key| score(&s, target, key).is_ok_and(|n| n > 0));
        if recovered {
            s.scene
                .encounter
                .conditions
                .retain(|c| !(c.target == target && c.source == "Ability Score Loss"));
            if was_comatose && s.scene.health.get(target).is_some_and(|h| h.current >= 0) {
                if let Some(a) = s.scene.actors.get_mut(target) {
                    if !a.dead {
                        a.unconscious = false;
                    }
                }
            }
        }
        finish(
            s,
            vec!["One day of ability damage recovery; permanent drain is unchanged".into()],
        )
    }
    pub fn transform_dread_lich(
        &self,
        d: &CharacterDraft,
        rolls: &[u32],
    ) -> EngineResult<(CharacterDraft, Vec<String>)> {
        if d.class_play.divine.necromancy.lich {
            return Err(EngineError::rule_failure("Already transformed"));
        }
        if !d
            .class_levels()
            .iter()
            .any(|c| c.class_id == "Dread Necromancer" && c.level >= 20)
        {
            return Err(EngineError::rule_failure(
                "Dread Necromancer level 20 required",
            ));
        }
        let humanoid = self.pack().races.get(&d.race_id).is_some_and(|r| {
            r.traits
                .race_type
                .as_deref()
                .is_some_and(|t| t.eq_ignore_ascii_case("Humanoid"))
                || r.type_tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case("Humanoid"))
        });
        if !humanoid {
            return Err(EngineError::rule_failure(
                "Only humanoids gain this transformation",
            ));
        }
        let total = d.advancement.iter().map(|f| f.lanes.len()).sum::<usize>();
        if rolls.len() != total || rolls.iter().any(|n| !(1..=12).contains(n)) {
            return Err(EngineError::invalid_input(
                "Supply one d12 HP reroll for every existing Hit Die",
            ));
        }
        if d.class_play.scene.actors.get("self").is_none_or(|a| a.dead) {
            return Err(EngineError::rule_failure(
                "Register a living humanoid before transformation",
            ));
        }
        let mut next = d.clone();
        for (l, n) in next
            .advancement
            .iter_mut()
            .flat_map(|f| &mut f.lanes)
            .zip(rolls)
        {
            l.hit_points_gained = Some(*n as i32);
        }
        next.class_play.divine.necromancy.lich = true;
        next.stats.remove("CON");
        let actor = next
            .class_play
            .scene
            .actors
            .get_mut("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        actor.body = TargetBody::Undead;
        actor.creature_type = "Undead".into();
        if let Some(a) = next.class_play.divine.necromancy.actors.get_mut("self") {
            a.immune_disease = true;
            a.immune_drain = true;
        }
        next.class_play
            .divine
            .necromancy
            .diseases
            .retain(|c| c.target != "self");
        next.class_play
            .divine
            .necromancy
            .negative_levels
            .retain(|c| c.target != "self");
        next.class_play
            .divine
            .necromancy
            .timed_negative_levels
            .retain(|level| level.target != "self");
        let snapshot = self.evaluate(&next);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(format!(
                "Lich snapshot unavailable: {}",
                snapshot.diagnostics.join("; ")
            )));
        }
        let spell_resistance = next
            .class_play
            .scene
            .defenses
            .get("self")
            .map(|d| d.spell_resistance)
            .unwrap_or(0);
        next.class_play.scene.defenses.insert(
            "self".into(),
            SpellDefenses {
                fortitude: *snapshot
                    .saves
                    .get("Fortitude")
                    .ok_or_else(|| EngineError::rule_failure("Lich Fortitude unavailable"))?,
                reflex: *snapshot
                    .saves
                    .get("Reflex")
                    .ok_or_else(|| EngineError::rule_failure("Lich Reflex unavailable"))?,
                will: *snapshot
                    .saves
                    .get("Will")
                    .ok_or_else(|| EngineError::rule_failure("Lich Will unavailable"))?,
                spell_resistance,
            },
        );
        let maximum = i64::from(snapshot.hit_points);
        let hp = next
            .class_play
            .scene
            .health
            .get_mut("self")
            .ok_or_else(|| EngineError::missing_evidence("Record self HP"))?;
        let damage = hp.maximum - hp.current;
        hp.maximum = maximum;
        hp.current = maximum - damage;
        if hp.current <= 0 {
            let actor = next
                .class_play
                .scene
                .actors
                .get_mut("self")
                .ok_or_else(|| EngineError::missing_evidence("Unknown self actor"))?;
            actor.dead = true;
            actor.unconscious = true;
        }
        next.class_play.revision += 1;
        Ok((
            next,
            vec!["Humanoid transformed: undead type, no Constitution, all HD rerolled as d12; phylactery created at no gold or XP cost".into()],
        ))
    }
}
struct ControlUndeadContext<'a> {
    request: &'a UndeadSpellRequest,
    preview: &'a crate::magic::CastResolution,
    total: u32,
    has_mastery: bool,
}

impl Engine {
    fn collect_undead_spell_targets(
        s: &ClassPlay,
        r: &UndeadSpellRequest,
        origin: &SceneActor,
        animate: bool,
        cl: u32,
    ) -> EngineResult<(u32, BTreeMap<String, u32>)> {
        let mut total = 0;
        let mut selected = std::collections::BTreeSet::new();
        let mut new_hd = BTreeMap::new();
        for id in &r.targets {
            if !selected.insert(id) {
                return Err(EngineError::invalid_input("Duplicate target"));
            }
            require_actor(s, id)?;
            let a = s
                .scene
                .actors
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
            if !matches!(a.path, TargetPath::Clear | TargetPath::Obscured) {
                return Err(EngineError::rule_failure("Target line of effect blocked"));
            }
            if animate {
                if !a.dead || a.body != TargetBody::Living || !r.intact_remains {
                    return Err(EngineError::rule_failure(
                        "Animation requires intact, anatomically suitable non-undead remains",
                    ));
                }
                if crate::targeting::distance(origin, a) > origin.touch_reach_feet {
                    return Err(EngineError::rule_failure("Corpse is outside touch reach"));
                }
                let racial = *r.racial_hit_dice.get(id).ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Supply racial HD, excluding class levels, for each corpse",
                    )
                })?;
                let hd = racial.max(1) * if r.zombie { 2 } else { 1 };
                if hd > 20 {
                    return Err(EngineError::rule_failure(
                        "Animate Dead cannot create a skeleton or zombie above 20 HD",
                    ));
                }
                new_hd.insert(id.clone(), hd);
                total += hd;
            } else {
                if a.body != TargetBody::Undead || a.dead {
                    return Err(EngineError::rule_failure(
                        "Control Undead requires active undead",
                    ));
                }
                if crate::targeting::distance(origin, a) > 25 + 5 * (cl / 2) {
                    return Err(EngineError::rule_failure("Target outside Close range"));
                }
                for other in &r.targets {
                    let b = s
                        .scene
                        .actors
                        .get(other)
                        .ok_or_else(|| EngineError::missing_evidence("Unknown target"))?;
                    if crate::targeting::distance(a, b) > 30 {
                        return Err(EngineError::rule_failure(
                            "Control Undead targets must be within 30 feet of each other",
                        ));
                    }
                }
                total += s
                    .scene
                    .encounter
                    .combat
                    .get(id)
                    .ok_or_else(|| EngineError::missing_evidence("Record target HD"))?
                    .hit_dice;
            }
        }
        Ok((total, new_hd))
    }

    fn animate_single_corpse(
        s: &mut ClassPlay,
        r: &UndeadSpellRequest,
        id: String,
        hd: u32,
        has_mastery: bool,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let rolled = *r
            .hp_totals
            .get(&id)
            .filter(|n| **n >= hd && **n <= 12 * hd)
            .ok_or_else(|| {
                EngineError::invalid_input("Supply a valid d12 HP total for each new undead")
            })?;
        let a =
            s.divine.necromancy.actors.get_mut(&id).ok_or_else(|| {
                EngineError::missing_evidence("Record corpse ability scores first")
            })?;
        a.scores.remove("CON");
        a.scores.insert("INT".into(), 0);
        a.scores.insert("WIS".into(), 10);
        a.scores.insert("CHA".into(), 1);
        if r.zombie {
            *a.scores
                .get_mut("STR")
                .ok_or_else(|| EngineError::missing_evidence("STR unavailable"))? += 2;
            let dex = a
                .scores
                .get_mut("DEX")
                .ok_or_else(|| EngineError::missing_evidence("DEX unavailable"))?;
            *dex = (*dex - 2).max(1);
        } else {
            *a.scores
                .get_mut("DEX")
                .ok_or_else(|| EngineError::missing_evidence("DEX unavailable"))? += 2;
        }
        if has_mastery {
            *a.scores
                .get_mut("STR")
                .ok_or_else(|| EngineError::missing_evidence("STR unavailable"))? += 4;
            *a.scores
                .get_mut("DEX")
                .ok_or_else(|| EngineError::missing_evidence("DEX unavailable"))? += 4;
        }
        a.damage.clear();
        a.drain.clear();
        a.immune_disease = true;
        a.immune_drain = true;
        let dex = (*a
            .scores
            .get("DEX")
            .ok_or_else(|| EngineError::missing_evidence("DEX unavailable"))?
            - 10)
            .div_euclid(2);
        let maximum = i64::from(
            rolled
                + if has_mastery { 2 * hd } else { 0 }
                + if r.desecrated_altar {
                    if r.desecrate_altar {
                        2 * hd
                    } else {
                        hd
                    }
                } else {
                    0
                },
        );
        s.scene.health.insert(
            id.clone(),
            HitPoints {
                maximum,
                current: maximum,
                temporary: 0,
                stable: true,
            },
        );
        let actor = s
            .scene
            .actors
            .get_mut(&id)
            .ok_or_else(|| EngineError::missing_evidence("Unknown corpse actor"))?;
        actor.dead = false;
        actor.unconscious = false;
        actor.body = TargetBody::Undead;
        actor.creature_type = "Undead".into();
        s.combat.combat_state.reductions.insert(
            id.clone(),
            vec![pcgen_core::combat::PhysicalReduction {
                amount: 5,
                bypass: vec![vec![if r.zombie {
                    pcgen_core::combat::WeaponTrait::Slashing
                } else {
                    pcgen_core::combat::WeaponTrait::Bludgeoning
                }]],
            }],
        );
        let c = s
            .scene
            .encounter
            .combat
            .get_mut(&id)
            .ok_or_else(|| EngineError::missing_evidence("Record corpse combat facts"))?;
        c.hit_dice = hd;
        c.intelligence = 0;
        c.base_attack_bonus = (hd / 2) as i32;
        c.fear_immune = true;
        c.touch_ac = 10 + dex;
        s.scene.defenses.insert(
            id.clone(),
            SpellDefenses {
                fortitude: (hd / 3) as i32,
                reflex: (hd / 3) as i32 + dex,
                will: 2 + (hd / 2) as i32,
                spell_resistance: 0,
            },
        );
        s.divine.necromancy.animated.insert(
            id.clone(),
            UndeadBond {
                source: "Animate Dead".into(),
                hit_dice: hd,
                expires: None,
                orders: String::new(),
            },
        );
        facts.push(format!(
            "{id}: {} created, {hd}d12, {maximum} HP; Undead Mastery {}",
            if r.zombie { "zombie" } else { "skeleton" },
            if has_mastery {
                "+4 STR/DEX enhancement and +2 HP/HD"
            } else {
                "not acquired"
            }
        ));
        Ok(())
    }

    fn apply_animate_dead_spell(
        s: &mut ClassPlay,
        r: &UndeadSpellRequest,
        cl: u32,
        total: u32,
        new_hd: BTreeMap<String, u32>,
        mastery_cap: Option<u32>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let has_mastery = mastery_cap.is_some();
        let create_cap = 2 * cl * if r.desecrated_altar { 2 } else { 1 };
        if total > create_cap {
            return Err(EngineError::rule_failure(format!(
                "Creation budget exceeded: {total}/{create_cap} HD"
            )));
        }
        let cost = total
            .checked_mul(25)
            .ok_or_else(|| EngineError::overflow("Material cost overflow"))?;
        if r.onyx_gp < cost {
            return Err(EngineError::rule_failure(format!(
                "Provide {cost} gp of black onyx"
            )));
        }
        for id in &r.release {
            if !s.divine.necromancy.animated.contains_key(id) {
                return Err(EngineError::rule_failure(
                    "Only previous Animate Dead subjects may be released here",
                ));
            }
            s.divine.necromancy.animated.remove(id);
        }
        let cap = mastery_cap.unwrap_or(4 * cl);
        let old: u32 = s
            .divine
            .necromancy
            .animated
            .values()
            .map(|b| b.hit_dice)
            .sum();
        if old + total > cap {
            return Err(EngineError::rule_failure(format!(
                "Select previous subjects to release: control {}/{cap} HD",
                old + total
            )));
        }
        for (id, hd) in new_hd {
            Self::animate_single_corpse(s, r, id, hd, has_mastery, facts)?;
        }
        s.divine.necromancy.onyx_spent_gp = s
            .divine
            .necromancy
            .onyx_spent_gp
            .checked_add(cost)
            .ok_or_else(|| EngineError::overflow("Onyx ledger overflow"))?;
        facts.push(format!(
            "Consumed black onyx worth {cost} gp; indefinite Animate Dead control pool"
        ));
        Ok(())
    }

    fn apply_control_undead_spell(
        &self,
        d: &CharacterDraft,
        s: &mut ClassPlay,
        ctx: ControlUndeadContext<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        let ControlUndeadContext {
            request: r,
            preview,
            total,
            has_mastery,
        } = ctx;
        let cl = u32::try_from(preview.caster_level)
            .map_err(|_| EngineError::invalid_input("Negative caster level"))?;
        let cha = (self
            .evaluate(d)
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("CHA unavailable"))?
            - 10)
            .div_euclid(2)
            .max(0) as u32;
        let cap = cl * (2 + if has_mastery { cha } else { 0 });
        if total > cap {
            return Err(EngineError::rule_failure(format!(
                "Control Undead target budget {total}/{cap} HD exceeded"
            )));
        }
        for id in &r.targets {
            let defense = s
                .scene
                .defenses
                .get(id)
                .ok_or_else(|| EngineError::missing_evidence("Record undead saves and SR"))?;
            if defense.spell_resistance > 0 && !preview.bypass_sr {
                let roll = r
                    .penetration
                    .get(id)
                    .copied()
                    .filter(|n| (1..=20).contains(n))
                    .ok_or_else(|| EngineError::invalid_input("Supply SR caster-level d20"))?;
                if (roll as i32 + preview.caster_level + preview.penetration_bonus)
                    < defense.spell_resistance as i32
                {
                    facts.push(format!("{id}: spell resisted"));
                    continue;
                }
            }
            let roll = r
                .saves
                .get(id)
                .copied()
                .filter(|n| (1..=20).contains(n))
                .ok_or_else(|| EngineError::invalid_input("Supply Will d20 for every target"))?;
            let bonus = defense.will
                + save_delta(s, id, "WIS")?
                + crate::feature_resolution::knight_code_delta(d, id);
            if crate::feature_resolution::saving_throw_succeeds(
                d,
                id,
                roll,
                bonus,
                i64::from(preview.save_dc),
            ) {
                facts.push(format!("{id}: Will save succeeded"));
                continue;
            }
            let hd = s.scene.encounter.combat[id].hit_dice;
            s.divine.necromancy.spell_bonds.insert(
                id.clone(),
                UndeadBond {
                    source: "Control Undead".into(),
                    hit_dice: hd,
                    expires: Some(s.scene.encounter.seconds + 60 * u64::from(cl)),
                    orders: String::new(),
                },
            );
            facts.push(format!(
                "{id}: controlled for {cl} minutes; understands spoken orders in any language"
            ));
        }
        Ok(())
    }

    pub fn resolve_undead_spell(
        &self,
        d: &CharacterDraft,
        r: &UndeadSpellRequest,
    ) -> EngineResult<PlayResult> {
        let animate = r.cast.spell.eq_ignore_ascii_case("Animate Dead");
        if !animate && !r.cast.spell.eq_ignore_ascii_case("Control Undead") {
            return Err(EngineError::invalid_input(
                "Choose Animate Dead or Control Undead",
            ));
        }
        if r.targets.is_empty() {
            return Err(EngineError::invalid_input("Select targets"));
        }
        let preview = self.cast_preview(d, &r.cast)?;
        if !r.cast.metamagic.is_empty() || r.cast.versatile || r.cast.heighten_to.is_some() {
            return Err(EngineError::rule_failure(
                "This single-class action requires an unmodified casting",
            ));
        }
        let result = self.cast_and_record(d, &r.cast)?;
        let mut s = result.state;
        let mut facts = result.facts;
        let origin = s
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?
            .clone();
        let mastery = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| f.class_id == "Dread Necromancer" && f.name == "Undead Mastery");
        let cl = u32::try_from(preview.caster_level)
            .map_err(|_| EngineError::invalid_input("Negative caster level"))?;
        let (total, new_hd) = Self::collect_undead_spell_targets(&s, r, &origin, animate, cl)?;
        if animate {
            let mastery_cap = match &mastery {
                Some(m) => Some(
                    u32::try_from(*m.values.get("animate_dead_control_hd").ok_or_else(|| {
                        EngineError::rule_data("Undead Mastery control cap unavailable")
                    })?)
                    .map_err(|_| EngineError::rule_data("Negative control cap"))?,
                ),
                None => None,
            };
            Self::apply_animate_dead_spell(&mut s, r, cl, total, new_hd, mastery_cap, &mut facts)?;
        } else {
            self.apply_control_undead_spell(
                d,
                &mut s,
                ControlUndeadContext {
                    request: r,
                    preview: &preview,
                    total,
                    has_mastery: mastery.is_some(),
                },
                &mut facts,
            )?;
        }
        finish(s, facts)
    }
    pub fn order_undead(
        &self,
        d: &CharacterDraft,
        target: &str,
        order: &str,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if ["dazed", "fascinated", "panicked"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "The current condition prevents issuing an undead order",
            ));
        }
        if order.trim().is_empty() || order.len() > 1000 {
            return Err(EngineError::invalid_input("Enter a short order"));
        }
        let mut s = d.class_play.clone();
        let origin = s
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if origin.dead || origin.unconscious {
            return Err(EngineError::rule_failure(
                "Cannot issue orders while unable to act",
            ));
        }
        if s.divine.necromancy.commands.contains_key(target) {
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
                    "Issuing this mental command while confused requires Act Normally",
                ));
            }
            let recipient =
                s.scene.actors.get(target).ok_or_else(|| {
                    EngineError::missing_evidence("Register the commanded undead")
                })?;
            if recipient.dead || recipient.body != TargetBody::Undead {
                return Err(EngineError::rule_failure(
                    "The commanded recipient must be an active undead creature",
                ));
            }
            crate::reactive_actions::spend_standard_action(&mut s)?;
            s.divine.necromancy.mental_orders.insert(
                target.into(),
                UndeadMentalOrder {
                    instruction: order.trim().into(),
                    issued_seconds: s.scene.encounter.seconds,
                },
            );
            return finish(
                s,
                vec![format!(
                    "Standard action: mental command to {target}: {order}"
                )],
            );
        }
        let bond = if s.divine.necromancy.spell_bonds.contains_key(target) {
            s.divine.necromancy.spell_bonds.get_mut(target)
        } else {
            s.divine.necromancy.animated.get_mut(target)
        }
        .ok_or_else(|| EngineError::rule_failure("No active control over this undead"))?;
        if bond
            .expires
            .is_some_and(|until| until <= s.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure("Control expired"));
        }
        bond.orders = order.into();
        finish(s, vec![format!("Spoken order to {target}: {order}")])
    }
}
impl Engine {
    pub fn rebuild_drained_actor(
        &self,
        d: &CharacterDraft,
        target: &str,
        scores: BTreeMap<String, i32>,
        combat: CombatFacts,
        defense: SpellDefenses,
    ) -> EngineResult<PlayResult> {
        if target == "self" {
            return Err(EngineError::rule_failure(
                "Self level loss is derived directly from advancement",
            ));
        }
        let mut s = d.class_play.clone();
        let old = s
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Record HD"))?;
        if old.hit_dice != combat.hit_dice {
            return Err(EngineError::rule_failure(
                "Rebuilt HD must match the post-loss Hit Dice",
            ));
        }
        if ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .iter()
            .any(|k| scores.get(*k).is_none_or(|n| !(1..=100).contains(n)))
        {
            return Err(EngineError::invalid_input(
                "All six post-loss baseline abilities are required",
            ));
        }
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Missing affliction facts"))?;
        if !a.needs_level_rebuild {
            return Err(EngineError::rule_failure(
                "Actor does not require a level rebuild",
            ));
        }
        a.scores = scores;
        a.needs_level_rebuild = false;
        s.scene.encounter.combat.insert(target.into(), combat);
        s.scene.defenses.insert(target.into(), defense);
        finish(
            s,
            vec![format!(
                "{target}: post-loss ability scores, BAB, saves and combat facts rebuilt; actor available"
            )],
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct TimedNegativeLevels<'a> {
    pub(crate) source: &'a str,
    pub(crate) target: &'a str,
    pub(crate) count: u32,
    pub(crate) seconds: u64,
}

fn drain_external_caster_slot(
    state: &mut ClassPlay,
    target: &str,
    source: &str,
    prepared_choices: &mut std::vec::IntoIter<String>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let Some(ledger) = state.combat.tactics.spelltheft_casters.get_mut(target) else {
        return Ok(());
    };
    use pcgen_core::spelltheft::SpellResources;
    let lost = match &mut ledger.resources {
        SpellResources::Prepared { spells } => {
            if let Some(level) = spells.values().map(|spell| spell.level).max() {
                let choices = spells
                    .iter()
                    .filter(|(_, spell)| spell.level == level)
                    .map(|(key, _)| key.clone())
                    .collect::<Vec<_>>();
                let selected = prepared_choices
                    .next()
                    .or_else(|| {
                        if choices.len() == 1 {
                            choices.first().cloned()
                        } else {
                            None
                        }
                    })
                    .ok_or_else(|| {
                        EngineError::missing_evidence(
                            "The drained caster must choose a highest-level prepared copy to lose",
                        )
                    })?;
                if !choices.contains(&selected) {
                    return Err(EngineError::invalid_input(
                        "Drain choice must identify a currently available highest-level prepared copy",
                    ));
                }
                spells.remove(&selected);
                Some((level, Some(selected)))
            } else {
                None
            }
        }
        SpellResources::Spontaneous { slots, .. } => {
            if let Some(level) = slots
                .iter()
                .filter(|(_, remaining)| **remaining > 0)
                .map(|(level, _)| *level)
                .max()
            {
                *slots.get_mut(&level).ok_or_else(|| {
                    EngineError::rule_failure("Highest spontaneous slot unavailable")
                })? -= 1;
                Some((level, None))
            } else {
                None
            }
        }
    };
    if let Some((level, prepared_copy)) = lost {
        facts.push(format!(
            "{target}: energy drain consumes highest available level {level} spell resource, prepared copy {prepared_copy:?}"
        ));
        state.divine.necromancy.spell_loss_events.push(
            pcgen_core::necromancy::EnergyDrainSpellLoss {
                source: source.into(),
                target: target.into(),
                level,
                prepared_copy,
                seconds: state.scene.encounter.seconds,
            },
        );
    }
    Ok(())
}

fn drain_self_spell_slot(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    source: &str,
    prepared_choices: &mut std::vec::IntoIter<String>,
) -> EngineResult<Option<String>> {
    let mut current = d.clone();
    current.class_play = state.clone();
    let snapshot = engine.evaluate(&current);
    let mut candidates = Vec::<(u32, String, Option<String>)>::new();
    for (slot, capacity) in &snapshot.spell_slots {
        let Some((track, level)) = slot.rsplit_once('|') else {
            continue;
        };
        let Ok(level) = level.parse::<u32>() else {
            continue;
        };
        let spent = state
            .scene
            .resources
            .slots_spent
            .get(&track.to_ascii_lowercase())
            .and_then(|slots| slots.get(&level))
            .copied()
            .unwrap_or(0);
        if *capacity <= spent {
            continue;
        }
        let prepared = engine
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case(track))
            .is_some_and(|class| class.casting_type == pcgen_core::CastingType::Prepared);
        if prepared {
            for (key, copies) in &snapshot.prepared_spells {
                let Some((class, name)) = key.split_once('|') else {
                    continue;
                };
                let used = state
                    .scene
                    .resources
                    .prepared_spent
                    .get(&key.to_ascii_lowercase())
                    .copied()
                    .unwrap_or(0);
                if !class.eq_ignore_ascii_case(track) || *copies <= used {
                    continue;
                }
                let spell_level = engine
                    .pack()
                    .spells
                    .values()
                    .find(|spell| spell.name.eq_ignore_ascii_case(name))
                    .and_then(|spell| {
                        spell
                            .class_levels
                            .iter()
                            .find(|(class, _)| class.eq_ignore_ascii_case(track))
                            .map(|(_, level)| *level)
                    });
                if spell_level == Some(level) {
                    candidates.push((level, slot.clone(), Some(key.to_ascii_lowercase())));
                }
            }
        } else {
            candidates.push((level, slot.clone(), None));
        }
    }
    let Some(highest) = candidates.iter().map(|candidate| candidate.0).max() else {
        return Ok(None);
    };
    candidates.retain(|candidate| candidate.0 == highest);
    let selected = prepared_choices.next();
    let choice = if let Some(selected) = selected {
        candidates
            .iter()
            .find(|(_, slot, prepared)| {
                prepared
                    .as_deref()
                    .unwrap_or(slot)
                    .eq_ignore_ascii_case(&selected)
            })
            .cloned()
            .ok_or_else(|| {
                EngineError::invalid_input(
                    "Self drain choice must select a highest-available prepared spell or spontaneous class slot",
                )
            })?
    } else if candidates.len() == 1 {
        candidates.remove(0)
    } else {
        return Err(EngineError::missing_evidence(
            "Choose self's highest-available spell resource before resolving energy drain",
        ));
    };
    let (level, slot, prepared) = choice;
    let (track, _) = slot
        .rsplit_once('|')
        .ok_or_else(|| EngineError::rule_data("Invalid lost spell slot identity"))?;
    *state
        .scene
        .resources
        .slots_spent
        .entry(track.to_ascii_lowercase())
        .or_default()
        .entry(level)
        .or_default() += 1;
    if let Some(key) = &prepared {
        *state
            .scene
            .resources
            .prepared_spent
            .entry(key.clone())
            .or_default() += 1;
    }
    state
        .divine
        .necromancy
        .spell_loss_events
        .push(pcgen_core::necromancy::EnergyDrainSpellLoss {
            source: source.into(),
            target: "self".into(),
            level,
            prepared_copy: prepared,
            seconds: state.scene.encounter.seconds,
        });
    Ok(Some(slot))
}

pub(crate) fn apply_timed_negative_levels(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    req: TimedNegativeLevels<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let TimedNegativeLevels {
        source,
        target,
        count,
        seconds,
    } = req;
    if count == 0 || count > 20 || seconds == 0 {
        return Err(EngineError::invalid_input(
            "Require bounded positive temporary negative levels and duration",
        ));
    }
    let hd = state
        .scene
        .encounter
        .combat
        .get(target)
        .ok_or_else(|| {
            EngineError::missing_evidence("Record target Hit Dice before temporary energy drain")
        })?
        .hit_dice;
    let expires = state
        .scene
        .encounter
        .seconds
        .checked_add(seconds)
        .ok_or_else(|| EngineError::overflow("Temporary negative-level duration overflow"))?;
    if !state.scene.health.contains_key(target) {
        return Err(EngineError::missing_evidence(
            "Initialize target HP before temporary energy drain",
        ));
    }
    let mut prepared_choices = state
        .combat
        .tactics
        .drain_prepared_choices
        .remove(target)
        .unwrap_or_default()
        .into_iter();
    for _ in 0..count {
        crate::psionic_drain::apply_one(engine, d, state, target, source, expires, facts)?;
        if target != "self" {
            drain_external_caster_slot(state, target, source, &mut prepared_choices, facts)?;
        }
        let lost_slot = if target == "self" {
            drain_self_spell_slot(engine, d, state, source, &mut prepared_choices)?
        } else {
            None
        };
        state.divine.necromancy.timed_negative_levels.push(
            pcgen_core::necromancy::TimedNegativeLevel {
                slot_loss_after_refresh: false,
                source: source.into(),
                target: target.into(),
                expires,
                lost_slot,
            },
        );
    }
    if prepared_choices.next().is_some() {
        return Err(EngineError::invalid_input(
            "Unused prepared-copy drain choices: submit only this drain event's required losses",
        ));
    }
    if let Some(choices) = state.psionics.psionic_drain_choices.remove(target) {
        if !choices.resources.is_empty() {
            return Err(EngineError::invalid_input(
                "Unused psionic loss choices remain; submit only this drain event's required losses",
            ));
        }
    }
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Target HP unavailable"))?;
    hp.current = hp
        .current
        .checked_sub(5 * i64::from(count))
        .ok_or_else(|| EngineError::overflow("Energy-drain current HP overflow"))?;
    hp.maximum = hp
        .maximum
        .checked_sub(5 * i64::from(count))
        .ok_or_else(|| EngineError::overflow("Energy-drain maximum HP overflow"))?;
    let current_hp = hp.current;
    {
        let scene = &mut *state.scene;
        let actor = scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Register drain target"))?;
        if actor.living() && current_hp < 0 {
            if !actor.unconscious {
                state
                    .divine
                    .necromancy
                    .timed_level_unconscious
                    .insert(target.into());
            }
            actor.unconscious = true;
            scene
                .health
                .get_mut(target)
                .ok_or_else(|| EngineError::missing_evidence("Target HP unavailable"))?
                .stable = false;
            if current_hp <= -10 {
                actor.dead = true;
            }
        } else if !actor.living() && current_hp <= 0 {
            actor.dead = true;
            actor.unconscious = true;
        }
    }
    if negative_levels(state, target) >= hd as i32 {
        let actor = state
            .scene
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::missing_evidence("Register drain target"))?;
        actor.dead = true;
        actor.unconscious = true;
    }
    facts.push(format!(
        "{target}: {count} temporary negative levels until second {expires}; -5 current/maximum HP per level, native roll/effective-level penalties, no permanence save"
    ));
    crate::paladin::capture_mount_death(d, state, target, "Native timed energy-drain death", facts);
    Ok(())
}
pub(crate) fn recover_timed_level_unconscious(state: &mut ClassPlay, target: &str) {
    crate::dragon_aura::refresh(state);
    if !state
        .divine
        .necromancy
        .timed_level_unconscious
        .contains(target)
    {
        return;
    }
    if ["unconscious", "sleeping", "asleep"]
        .iter()
        .any(|name| crate::combat::condition(state, target, name))
    {
        return;
    }
    if state
        .scene
        .health
        .get(target)
        .is_some_and(|hp| hp.current >= 0)
    {
        if let Some(actor) = state
            .scene
            .actors
            .get_mut(target)
            .filter(|actor| !actor.dead)
        {
            actor.unconscious = false;
            if let Some(hp) = state.scene.health.get_mut(target) {
                hp.stable = true;
            }
            state
                .divine
                .necromancy
                .timed_level_unconscious
                .remove(target);
        }
    }
}
pub(crate) fn expire_timed_negative_levels(state: &mut ClassPlay, facts: &mut Vec<String>) {
    let mut restored = BTreeMap::<String, i64>::new();
    state
        .divine
        .necromancy
        .timed_negative_levels
        .retain(|level| {
            if level.expires <= state.scene.encounter.seconds {
                *restored.entry(level.target.clone()).or_default() += 5;
                false
            } else {
                true
            }
        });
    for (target, amount) in restored {
        if let Some(hp) = state.scene.health.get_mut(&target) {
            hp.current += amount;
            hp.maximum += amount;
        }
        recover_timed_level_unconscious(state, &target);
        facts.push(format!("{target}: temporary negative levels expired, restoring {amount} current/maximum HP and their slot-capacity penalties; this does not resurrect a dead actor"));
    }
}

/// Shared Restoration component: neither experience levels nor spent spells.
pub(crate) fn restore_negative_levels(
    state: &mut ClassPlay,
    target: &str,
    facts: &mut Vec<String>,
) -> EngineResult<usize> {
    crate::dragon_aura::refresh(state);
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register restoration target"))?;
    if actor.dead {
        return Err(EngineError::rule_failure(
            "Restoration cannot resurrect a dead target",
        ));
    }
    let pending = state
        .divine
        .necromancy
        .negative_levels
        .iter()
        .filter(|level| level.target == target)
        .count();
    let timed = state
        .divine
        .necromancy
        .timed_negative_levels
        .iter()
        .filter(|level| level.target == target)
        .count();
    let count = pending
        .checked_add(timed)
        .ok_or_else(|| EngineError::overflow("Negative-level count overflow"))?;
    if count == 0 {
        return Ok(0);
    }
    let restored = i64::try_from(count)
        .map_err(|_| EngineError::overflow("Negative-level count overflow"))?
        .checked_mul(5)
        .ok_or_else(|| EngineError::overflow("Restoration HP overflow"))?;
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::missing_evidence("Initialize restoration target HP"))?;
    hp.maximum = hp
        .maximum
        .checked_add(restored)
        .ok_or_else(|| EngineError::overflow("Restoration HP overflow"))?;
    hp.current = hp
        .current
        .checked_add(restored)
        .ok_or_else(|| EngineError::overflow("Restoration HP overflow"))?;
    state
        .divine
        .necromancy
        .negative_levels
        .retain(|level| level.target != target);
    state
        .divine
        .necromancy
        .timed_negative_levels
        .retain(|level| level.target != target);
    for loss in &mut state.psionics.psionic_level_losses {
        if loss.target == target && loss.ended.is_none() {
            loss.ended = Some("Negative levels removed by Restoration".into());
        }
    }
    recover_timed_level_unconscious(state, target);
    facts.push(format!(
        "{target}: Restoration removed {pending} pending-save and {timed} timed negative levels; restored {restored} current/maximum HP. Their roll/capacity penalties end; already expended spells and experience-level losses are not refunded."
    ));
    Ok(count)
}
impl Engine {
    /// Record an externally completed Restoration's negative-level component.
    /// Legacy operation name is retained for existing forms and callers.
    pub fn record_timed_level_restoration(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        completed_restoration: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !completed_restoration || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify a completed Restoration or Greater Restoration and its source event",
            ));
        }
        let mut state = d.class_play.clone();
        let mut facts = vec![format!(
            "Completed restoration source: {source}. Costs, delivery and other spell components were resolved externally; this entry records only negative-level recovery."
        )];
        if restore_negative_levels(&mut state, target, &mut facts)? == 0 {
            return Err(EngineError::rule_failure(
                "No negative levels on this target",
            ));
        }
        crate::feature_resolution::finish(state, true, facts)
    }
}

impl Engine {
    pub fn queue_drain_prepared_choices(
        &self,
        d: &CharacterDraft,
        target: &str,
        choices: Vec<String>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if target == "self" {
            if choices.len() > 20
                || choices
                    .iter()
                    .any(|choice| choice.trim().is_empty() || choice.len() > 500)
            {
                return Err(EngineError::invalid_input(
                    "Supply bounded ordered self spell-resource identities",
                ));
            }
            let mut state = d.class_play.clone();
            state
                .combat
                .tactics
                .drain_prepared_choices
                .insert(target.into(), choices);
            return crate::feature_resolution::finish(
                state,
                true,
                vec!["Self energy-drain choices queued: prepared class|spell or spontaneous class|level; highest availability is checked on resolution. Repeated identities may represent separate available copies.".into()],
            );
        }
        let ledger = d
            .class_play
            .combat
            .tactics
            .spelltheft_casters
            .get(target)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Register the victim's external spell resources first",
                )
            })?;
        let pcgen_core::spelltheft::SpellResources::Prepared { spells } = &ledger.resources else {
            return Err(EngineError::rule_failure(
                "Spontaneous drain loses highest available slots without prepared-copy choices",
            ));
        };
        if choices.len() > 20
            || choices.iter().any(|key| !spells.contains_key(key))
            || choices
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != choices.len()
        {
            return Err(EngineError::invalid_input(
                "Supply up to twenty distinct currently prepared copy identities",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .drain_prepared_choices
            .insert(target.into(), choices);
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Victim's prepared-copy loss choices recorded in order for its next timed energy-drain event; highest available level is checked when each loss resolves".into()],
        )
    }
}

impl Engine {
    /// Knowledge synergy changes the turning check, never turning damage or level.
    fn undead_turning_rank_synergy(&self, d: &CharacterDraft) -> EngineResult<i32> {
        if !self
            .pack()
            .skills
            .values()
            .any(|skill| skill.name.eq_ignore_ascii_case("Knowledge (religion)"))
        {
            return Ok(0);
        }
        Ok(
            if self.actual_skill_ranks(d, "Knowledge (religion)")? >= 5.0 {
                2
            } else {
                0
            },
        )
    }
}

impl Engine {
    /// Existing commands remain explicit; this query never chooses releases.
    pub fn rebuking_command_capacity(&self, d: &CharacterDraft) -> EngineResult<(u32, u32)> {
        let used = d
            .class_play
            .divine
            .necromancy
            .commands
            .values()
            .try_fold(0u32, |sum, hd| {
                sum.checked_add(*hd)
                    .ok_or_else(|| EngineError::overflow("Commanded-undead HD total overflow"))
            })?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let capacity = snapshot
            .turning
            .filter(|turning| turning.mode == crate::TurningMode::Rebuke)
            .map_or(0, |turning| turning.level);
        Ok((used, capacity))
    }
}

fn require_undead_turning_focus(d: &CharacterDraft) -> EngineResult<()> {
    if d.class_play.divine.turning_focus_events.is_empty() {
        return Ok(());
    }
    let event = d
        .class_play
        .divine
        .turning_focus_events
        .last()
        .filter(|event| {
            event.presented
                && event.seconds == d.class_play.scene.encounter.seconds
                && !event.symbol.trim().is_empty()
                && !event.source.trim().is_empty()
        });
    if event.is_none() {
        return Err(EngineError::rule_failure(
            "Present an actual holy or unholy symbol for this current undead-turning attempt; record its current physical presentation and source first",
        ));
    }
    Ok(())
}
impl Engine {
    pub fn record_turning_focus(
        &self,
        d: &CharacterDraft,
        symbol: &str,
        presented: bool,
        source: &str,
        actual: bool,
    ) -> EngineResult<PlayResult> {
        if !actual
            || symbol.trim().is_empty()
            || symbol.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Identify the actual divine symbol and source-confirmed current presentation or loss of access",
            ));
        }
        if presented {
            require_turning_action(d)?;
        }
        let mut state = d.class_play.clone();
        state.divine.turning_focus_events.push(TurningFocusEvent {
            symbol: symbol.trim().into(),
            presented,
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        finish(
            state,
            vec![format!(
                "Divine symbol {symbol}: presented {presented} at current second. This records actual physical access and presentation as part of the upcoming action; no separate action, item ownership, turning use or effect granted. Source: {source}"
            )],
        )
    }
    pub fn require_turning_focus_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.divine.turning_focus_events
            != after.class_play.divine.turning_focus_events
        {
            return Err(EngineError::rule_failure(
                "Use actual divine-symbol presentation events rather than rewriting their history",
            ));
        }
        Ok(())
    }
}

/// Canonical `EncounterLedger` pool ID for PF1 Cleric Channel Energy.
pub const CHANNEL_ENERGY_POOL_ID: &str = "channel_energy";
/// Canonical `EncounterLedger` pool ID for 3.5e Turn/Rebuke Undead parity.
pub const TURN_UNDEAD_POOL_ID: &str = "turn_undead";
/// Canonical open `InvokeHook` tag emitted by Channel Energy invocations.
pub const CHANNEL_ENERGY_HOOK_TAG: &str = "channel_energy";
/// Standard PF1 Channel Energy burst radius in feet.
pub const CHANNEL_ENERGY_RADIUS_FEET: u32 = 30;

/// Energy polarity channeled by a Cleric (PF1 CRB p.40).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelPolarity {
    Positive,
    Negative,
}

/// Whether a Channel Energy burst heals or harms its matching creature category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelIntent {
    Heal,
    Harm,
}

/// Resolved PF1 Channel Energy scaling, daily pool, DC, and feat modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelEnergyProfile {
    pub cleric_level: u32,
    pub polarity: ChannelPolarity,
    pub charisma_mod: i32,
    pub extra_channel_feats: u32,
    pub daily_uses: u32,
    pub dice_count: u32,
    pub save_dc: i32,
    pub has_selective_channel: bool,
    pub max_selective_exclusions: usize,
    pub has_quick_channel: bool,
}

/// One creature inside or around a PF1 Channel Energy 30-ft burst.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelEnergyTarget {
    pub actor_id: ActorId,
    pub body: TargetBody,
    pub distance_feet: u32,
    pub has_line_of_effect: bool,
    pub same_plane: bool,
    /// Required (`Some(true/false)`) for any non-excluded in-range creature harmed by the burst.
    pub will_save_succeeded: Option<bool>,
    /// Optional explicit 6-stage damage defense context; when `None`, derived from `EncounterLedger`.
    pub defense: Option<DamageDefenseContext>,
}

/// Caller request for PF1 Channel Energy resolved through `MechanismIR` and `MechanismVm`.
#[derive(Debug, Clone)]
pub struct ChannelEnergyRequest<'a> {
    pub polarity: ChannelPolarity,
    pub intent: ChannelIntent,
    /// When `true`, uses *Quick Channel* (Move action, spends 2 daily uses).
    pub quick_channel: bool,
    pub dice_rolls: &'a [u32],
    pub targets: &'a [ChannelEnergyTarget],
    /// Targets excluded via *Selective Channeling* (up to Charisma modifier).
    pub excluded_targets: &'a [ActorId],
    /// Independent open riders subscribing to `HookTag("channel_energy")`.
    pub open_riders: &'a [RiderHookSpec],
    pub owned_features: &'a BTreeSet<String>,
}

/// Per-target resolution outcome for a Channel Energy burst.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelTargetDisposition {
    ExcludedBySelectiveChannel,
    OutOfRangeOrBlocked,
    UnaffectedBodyType,
    Healed {
        amount: i64,
    },
    Harmed {
        save_succeeded: bool,
        raw_damage: i64,
        applied_damage: i64,
        report: DamagePipelineReport,
    },
}

/// Recorded effect of Channel Energy on one actor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelTargetOutcome {
    pub actor_id: ActorId,
    pub disposition: ChannelTargetDisposition,
}

/// Deterministic outcome of PF1 Channel Energy through `MechanismVm`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelEnergyOutcome {
    pub ledger: EncounterLedger,
    pub polarity: ChannelPolarity,
    pub intent: ChannelIntent,
    pub action_cost: ActionEconomyCost,
    pub uses_spent: u32,
    pub uses_remaining: u32,
    pub uses_capacity: u32,
    pub dice_count: u32,
    pub dice_sum: i64,
    pub save_dc: i32,
    pub excluded_targets: Vec<ActorId>,
    pub target_outcomes: Vec<ChannelTargetOutcome>,
    pub triggered_riders: Vec<String>,
    pub events: Vec<VmEvent>,
}

fn has_channel_feat(d: &CharacterDraft, owned_features: &BTreeSet<String>, names: &[&str]) -> bool {
    d.abilities.iter().any(|(_, ability)| {
        let trimmed = ability.trim();
        names.iter().any(|n| trimmed.eq_ignore_ascii_case(n))
    }) || owned_features.iter().any(|feat| {
        let trimmed = feat.trim();
        names.iter().any(|n| trimmed.eq_ignore_ascii_case(n))
    })
}

fn extra_channel_count(d: &CharacterDraft) -> u32 {
    d.abilities
        .iter()
        .filter(|(_, name)| {
            let trimmed = name.trim();
            trimmed.eq_ignore_ascii_case("Extra Channel")
                || trimmed.eq_ignore_ascii_case("extra_channel")
        })
        .count() as u32
}

/// Build a declarative `MechanismIR` spec for PF1 Channel Energy.
///
/// - Standard Channel: `ActionEconomyCost::Standard`, `spend_cost: 1`
/// - Quick Channel: `ActionEconomyCost::Move`, `spend_cost: 2`
/// - Emits open `InvokeHook("channel_energy")` so feats/archetype riders attach declaratively.
pub fn pf1_channel_energy_spec(
    profile: &ChannelEnergyProfile,
    intent: ChannelIntent,
    quick_channel: bool,
) -> MechanismSpec {
    let action_cost = if quick_channel {
        ActionEconomyCost::Move
    } else {
        ActionEconomyCost::Standard
    };
    let spend_cost = if quick_channel { 2 } else { 1 };
    let label = match (profile.polarity, intent) {
        (ChannelPolarity::Positive, ChannelIntent::Heal) => "Channel Positive Energy (Heal Living)",
        (ChannelPolarity::Positive, ChannelIntent::Harm) => "Channel Positive Energy (Harm Undead)",
        (ChannelPolarity::Negative, ChannelIntent::Heal) => "Channel Negative Energy (Heal Undead)",
        (ChannelPolarity::Negative, ChannelIntent::Harm) => "Channel Negative Energy (Harm Living)",
    };
    let mut spec = MechanismSpec::new("cleric_channel_energy", label, action_cost);
    spec.emits_invoke_hooks
        .push(HookTag::new(CHANNEL_ENERGY_HOOK_TAG));
    spec.params.push(ParamSpec::Select {
        name: "intent".to_string(),
        label: "Channel Mode".to_string(),
        options: vec![
            ChoiceItem::new("heal", "Heal"),
            ChoiceItem::new("harm", "Harm (Will half)"),
        ],
        required: true,
    });
    spec.params.push(ParamSpec::Boolean {
        name: "quick_channel".to_string(),
        label: "Quick Channel (Move action, 2 uses)".to_string(),
        default_checked: quick_channel,
    });
    if profile.has_selective_channel {
        spec.params.push(ParamSpec::Integer {
            name: "selective_exclusions".to_string(),
            label: "Selective Channel Exclusions".to_string(),
            min: 0,
            max: i32::try_from(profile.max_selective_exclusions).unwrap_or(i32::MAX),
            default_value: 0,
        });
    }
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(CHANNEL_ENERGY_POOL_ID),
        max_charges: profile.daily_uses,
        spend_cost,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::DiscreteUses,
        clamp_to_remaining: false,
    }));
    if intent == ChannelIntent::Harm && profile.dice_count > 0 {
        let damage_kind = match profile.polarity {
            ChannelPolarity::Positive => DamageKindTag::Positive,
            ChannelPolarity::Negative => DamageKindTag::Negative,
        };
        spec.atoms
            .push(MechanismAtom::DamageTransform(DamageTransformSpec {
                transform_id: "channel_energy_burst".to_string(),
                stage: DamageStageHook::RawDice {
                    term: DiceTerm::dice_only(profile.dice_count, 6),
                    empowered: false,
                    maximized: false,
                    damage_kind,
                    bypass_traits: BTreeSet::new(),
                    weapon_enhancement: 0,
                },
            }));
    }
    spec
}

/// Declarative `MechanismIR` spec for 3.5e Turn / Rebuke Undead pool parity.
pub fn dnd35_turning_mechanism_spec(max_uses: u32, rebuke: bool) -> MechanismSpec {
    let (id, name) = if rebuke {
        ("cleric_rebuke_undead", "Rebuke Undead")
    } else {
        ("cleric_turn_undead", "Turn Undead")
    };
    let mut spec = MechanismSpec::new(id, name, ActionEconomyCost::Standard);
    spec.atoms.push(MechanismAtom::Pool(PoolSpec {
        pool_id: PoolId::new(TURN_UNDEAD_POOL_ID),
        max_charges: max_uses,
        spend_cost: 1,
        cadence: PoolResetCadence::Daily,
        kind: PoolKind::DiscreteUses,
        clamp_to_remaining: false,
    }));
    spec
}

fn channel_body_matches(
    polarity: ChannelPolarity,
    intent: ChannelIntent,
    body: TargetBody,
) -> bool {
    match (polarity, intent) {
        (ChannelPolarity::Positive, ChannelIntent::Heal)
        | (ChannelPolarity::Negative, ChannelIntent::Harm) => matches!(body, TargetBody::Living),
        (ChannelPolarity::Positive, ChannelIntent::Harm)
        | (ChannelPolarity::Negative, ChannelIntent::Heal) => matches!(body, TargetBody::Undead),
    }
}

fn require_capable_channeler(d: &CharacterDraft, ledger: &EncounterLedger) -> EngineResult<()> {
    if d.class_play
        .scene
        .actors
        .get("self")
        .is_some_and(|a| a.dead || a.unconscious)
    {
        return Err(EngineError::rule_failure(
            "An unconscious or dead Cleric cannot Channel Energy",
        ));
    }
    let actor = ActorId::new("self");
    for cond in ["unconscious", "paralyzed", "dazed", "stunned"] {
        if ledger.has_effective_condition(&actor, &ConditionId::new(cond)) {
            return Err(EngineError::rule_failure(format!(
                "Cannot Channel Energy while {cond}"
            )));
        }
    }
    Ok(())
}

fn validate_channel_request(
    profile: &ChannelEnergyProfile,
    req: &ChannelEnergyRequest<'_>,
) -> EngineResult<BTreeSet<ActorId>> {
    if req.quick_channel && !profile.has_quick_channel {
        return Err(EngineError::rule_failure(
            "Quick Channel feat is required to channel energy as a move action",
        ));
    }
    let mut excluded_set = BTreeSet::new();
    let mut selective_count = 0usize;
    for id in req.excluded_targets {
        if id.is_empty() || !excluded_set.insert(id.clone()) {
            return Err(EngineError::invalid_input(
                "Selective Channeling exclusions must contain distinct non-empty actor IDs",
            ));
        }
        // PF1 CRB p.40: a Cleric may always choose whether to include herself without Selective Channeling.
        if id.as_str() != "self" {
            selective_count += 1;
        }
    }
    if selective_count > 0 {
        if !profile.has_selective_channel {
            return Err(EngineError::rule_failure(
                "Selective Channeling feat is required to exclude targets from Channel Energy",
            ));
        }
        if selective_count > profile.max_selective_exclusions {
            return Err(EngineError::rule_failure(format!(
                "Selective Channeling allows excluding at most {} target(s) (Charisma modifier), requested {}",
                profile.max_selective_exclusions,
                selective_count
            )));
        }
    }
    if req.dice_rolls.len() != profile.dice_count as usize
        || req.dice_rolls.iter().any(|&die| !(1..=6).contains(&die))
    {
        return Err(EngineError::invalid_input(format!(
            "Channel Energy requires {} d6 roll(s) in 1..=6",
            profile.dice_count
        )));
    }
    let mut seen_targets = BTreeSet::new();
    for target in req.targets {
        if target.actor_id.is_empty() || !seen_targets.insert(target.actor_id.clone()) {
            return Err(EngineError::invalid_input(
                "Channel Energy targets must have distinct non-empty actor IDs",
            ));
        }
        let in_burst = target.distance_feet <= CHANNEL_ENERGY_RADIUS_FEET
            && target.has_line_of_effect
            && target.same_plane;
        if req.intent == ChannelIntent::Harm
            && in_burst
            && !excluded_set.contains(&target.actor_id)
            && channel_body_matches(req.polarity, req.intent, target.body)
            && target.will_save_succeeded.is_none()
        {
            return Err(EngineError::missing_evidence(format!(
                "Record Will save outcome (DC {}) for harmed target '{}'",
                profile.save_dc, target.actor_id
            )));
        }
    }
    Ok(excluded_set)
}

fn resolve_channel_target(
    ledger: &mut EncounterLedger,
    profile: &ChannelEnergyProfile,
    req: &ChannelEnergyRequest<'_>,
    excluded: &BTreeSet<ActorId>,
    dice_sum: i64,
    target: &ChannelEnergyTarget,
) -> EngineResult<ChannelTargetOutcome> {
    if excluded.contains(&target.actor_id) {
        return Ok(ChannelTargetOutcome {
            actor_id: target.actor_id.clone(),
            disposition: ChannelTargetDisposition::ExcludedBySelectiveChannel,
        });
    }
    if target.distance_feet > CHANNEL_ENERGY_RADIUS_FEET
        || !target.has_line_of_effect
        || !target.same_plane
    {
        return Ok(ChannelTargetOutcome {
            actor_id: target.actor_id.clone(),
            disposition: ChannelTargetDisposition::OutOfRangeOrBlocked,
        });
    }
    if !channel_body_matches(req.polarity, req.intent, target.body) {
        return Ok(ChannelTargetOutcome {
            actor_id: target.actor_id.clone(),
            disposition: ChannelTargetDisposition::UnaffectedBodyType,
        });
    }
    if req.intent == ChannelIntent::Heal {
        let healed = crate::heal::apply_ledger_healing(ledger, &target.actor_id, dice_sum);
        return Ok(ChannelTargetOutcome {
            actor_id: target.actor_id.clone(),
            disposition: ChannelTargetDisposition::Healed { amount: healed },
        });
    }
    let saved = target.will_save_succeeded.ok_or_else(|| {
        EngineError::missing_evidence(format!(
            "Missing Will save outcome for target '{}'",
            target.actor_id
        ))
    })?;
    let damage_kind = match req.polarity {
        ChannelPolarity::Positive => DamageKindTag::Positive,
        ChannelPolarity::Negative => DamageKindTag::Negative,
    };
    let defense = target.defense.clone().unwrap_or_else(|| {
        let existing = ledger
            .conditions
            .get(&target.actor_id)
            .cloned()
            .unwrap_or_default();
        let current_temp: i64 = existing
            .temp_hp_pools
            .values()
            .fold(0i64, |acc, p| acc.saturating_add(p.remaining.max(0)));
        DamageDefenseContext {
            save: Some(SaveMitigationInput {
                saved,
                effect: SaveDamageEffect::Half,
            }),
            vulnerabilities: BTreeSet::new(),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::new(),
            dr_entries: Vec::new(),
            energy_resistances: BTreeMap::new(),
            splits: Vec::new(),
            target_hp: TargetHpState {
                max_hp: existing.max_hp,
                current_hp: existing.current_hp,
                current_temp_hp: current_temp,
                con_score: 10,
                rage_hp_mode: None,
            },
            dr_closure: DrClosureLens::Pf1EnhancementClosure,
        }
    });
    let save_input = defense.save.or(Some(SaveMitigationInput {
        saved,
        effect: SaveDamageEffect::Half,
    }));
    let report = resolve_damage_pipeline(&DamagePipelineRequest {
        components: vec![RawDamageComponent {
            label: "Channel Energy".to_string(),
            dice: DiceTerm::dice_only(profile.dice_count, 6),
            rolled_dice_sum: i32::try_from(dice_sum).unwrap_or(i32::MAX),
            empowered: false,
            maximized: false,
            kind: damage_kind,
            bypass_traits: BTreeSet::new(),
            weapon_enhancement: 0,
            dr_closure: defense.dr_closure,
        }],
        save: save_input,
        vulnerabilities: defense.vulnerabilities,
        immunities: defense.immunities,
        absorb_pools: defense.absorb_pools,
        dr_entries: defense.dr_entries,
        energy_resistances: defense.energy_resistances,
        splits: defense.splits,
        target_hp: defense.target_hp,
    })?;
    crate::heal::apply_ledger_damage_report(ledger, &target.actor_id, &report);
    Ok(ChannelTargetOutcome {
        actor_id: target.actor_id.clone(),
        disposition: ChannelTargetDisposition::Harmed {
            save_succeeded: saved,
            raw_damage: dice_sum,
            applied_damage: report.pre_split_total,
            report,
        },
    })
}

impl Engine {
    /// Resolve a Cleric's PF1 Channel Energy profile (daily uses, dice, Will DC,
    /// Selective Channeling exclusion cap, and Quick Channel availability).
    pub fn pf1_channel_energy_profile_checked(
        &self,
        d: &CharacterDraft,
        polarity: ChannelPolarity,
        owned_features: &BTreeSet<String>,
    ) -> EngineResult<ChannelEnergyProfile> {
        let cleric_level = crate::cleric_faith::validate_cleric_channel_faith(d, polarity)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let cha = snapshot.stats.get("CHA").copied().unwrap_or(10);
        let charisma_mod = (cha - 10).div_euclid(2);
        let extra_channel_feats = extra_channel_count(d);
        let base_uses = (3i32.saturating_add(charisma_mod)).max(0) as u32;
        let daily_uses = base_uses.saturating_add(extra_channel_feats.saturating_mul(2));
        let dice_count = cleric_level.saturating_add(1) / 2;
        let save_dc = 10i32
            .saturating_add(i32::try_from(cleric_level / 2).unwrap_or(i32::MAX))
            .saturating_add(charisma_mod);
        let has_selective_channel = has_channel_feat(
            d,
            owned_features,
            &[
                "Selective Channeling",
                "Selective Channel",
                "selective_channeling",
                "selective_channel",
            ],
        );
        let has_quick_channel =
            has_channel_feat(d, owned_features, &["Quick Channel", "quick_channel"]);
        let max_selective_exclusions = if has_selective_channel {
            usize::try_from(charisma_mod.max(0)).unwrap_or(0)
        } else {
            0
        };
        Ok(ChannelEnergyProfile {
            cleric_level,
            polarity,
            charisma_mod,
            extra_channel_feats,
            daily_uses,
            dice_count,
            save_dc,
            has_selective_channel,
            max_selective_exclusions,
            has_quick_channel,
        })
    }

    /// Execute PF1 Positive/Negative Channel Energy through `MechanismIR` and `MechanismVm`,
    /// enforcing faith/alignment gates, Selective Channeling exclusion limits (<= CHA mod),
    /// and Quick Channel (Move action, 2 uses).
    pub fn pf1_channel_energy_checked(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        req: ChannelEnergyRequest<'_>,
    ) -> EngineResult<ChannelEnergyOutcome> {
        require_capable_channeler(d, ledger)?;
        let profile =
            self.pf1_channel_energy_profile_checked(d, req.polarity, req.owned_features)?;
        let excluded_set = validate_channel_request(&profile, &req)?;
        let spec = pf1_channel_energy_spec(&profile, req.intent, req.quick_channel);
        let action_cost = spec.action_cost;
        let uses_spent = if req.quick_channel { 2 } else { 1 };
        let actor_id = ActorId::new("self");
        let mut owned = req.owned_features.clone();
        for (_, name) in &d.abilities {
            owned.insert(name.trim().to_string());
            owned.insert(name.trim().to_ascii_lowercase().replace(' ', "_"));
        }
        let step = MechanismVm::start(
            ledger,
            VmInvokeRequest {
                actor: actor_id.clone(),
                spec,
                open_riders: req.open_riders.to_vec(),
                owned_features: owned,
                flex_catalog: Vec::new(),
                params: InvocationParams {
                    booleans: BTreeMap::from([("quick_channel".to_string(), req.quick_channel)]),
                    ..InvocationParams::default()
                },
            },
        )?;
        let mut vm_outcome = match step {
            VmStep::Complete(out) => *out,
            VmStep::AwaitRoll {
                request,
                continuation,
            } => {
                let resumed = MechanismVm::resume(
                    *continuation,
                    RollAnswer::new(request.request_id, req.dice_rolls.to_vec()),
                )?;
                match resumed {
                    VmStep::Complete(out) => *out,
                    VmStep::AwaitRoll { request: extra, .. } => {
                        return Err(EngineError::rule_failure(format!(
                            "Unexpected extra roll prompt '{}' during Channel Energy",
                            extra.request_id
                        )));
                    }
                }
            }
        };
        let dice_sum: i64 = req
            .dice_rolls
            .iter()
            .fold(0i64, |acc, &die| acc.saturating_add(i64::from(die)));
        let mut target_outcomes = Vec::with_capacity(req.targets.len());
        for target in req.targets {
            let outcome = resolve_channel_target(
                &mut vm_outcome.ledger,
                &profile,
                &req,
                &excluded_set,
                dice_sum,
                target,
            )?;
            target_outcomes.push(outcome);
        }
        let pool_key = PoolKey::new(actor_id, PoolId::new(CHANNEL_ENERGY_POOL_ID));
        let (uses_remaining, uses_capacity) = vm_outcome
            .ledger
            .pools
            .get(&pool_key)
            .map(|p| (p.remaining(), p.capacity))
            .unwrap_or((0, profile.daily_uses));
        Ok(ChannelEnergyOutcome {
            ledger: vm_outcome.ledger,
            polarity: req.polarity,
            intent: req.intent,
            action_cost,
            uses_spent,
            uses_remaining,
            uses_capacity,
            dice_count: profile.dice_count,
            dice_sum,
            save_dc: profile.save_dc,
            excluded_targets: excluded_set.into_iter().collect(),
            target_outcomes,
            triggered_riders: vm_outcome.triggered_riders,
            events: vm_outcome.events,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        mechanisms::{HookTrigger, RiderPayload},
        AdvancementFrame,
    };

    fn cleric_engine() -> Engine {
        let mut pack = pcgen_core::CompiledRulePack::default();
        let mut cleric = pcgen_core::domain::ClassDefinition::new("Cleric", "Cleric");
        cleric.hit_die = "d8".into();
        cleric.attack_progression = pcgen_core::AttackProgression::ThreeQuarter;
        cleric.fortitude = pcgen_core::SaveProgression::Good;
        cleric.reflex = pcgen_core::SaveProgression::Poor;
        cleric.will = pcgen_core::SaveProgression::Good;
        pack.classes.insert("Cleric".into(), cleric);
        pack.progressions.insert(
            "Cleric".into(),
            pcgen_core::domain::ClassProgression {
                base_attack_bonus: vec![0, 1, 2, 3, 3, 4],
                fortitude: vec![2, 3, 3, 4, 4, 5],
                reflex: vec![0, 0, 1, 1, 1, 2],
                will: vec![2, 3, 3, 4, 4, 5],
                hit_die: "d8".into(),
                levels_per_feat: 2,
                ..Default::default()
            },
        );
        for dom in ["Good", "Sun", "Evil", "Death"] {
            pack.domains.insert(
                dom.into(),
                pcgen_core::domain::DomainDefinition::new(dom, dom),
            );
        }
        let mut pelor = pcgen_core::domain::DeityDefinition::new("Pelor", "Pelor");
        pelor.alignment = Some("NG".into());
        pelor.domains = vec!["Good".into(), "Sun".into()];
        pack.deities.insert("Pelor".into(), pelor);
        let mut nerull = pcgen_core::domain::DeityDefinition::new("Nerull", "Nerull");
        nerull.alignment = Some("NE".into());
        nerull.domains = vec!["Evil".into(), "Death".into()];
        pack.deities.insert("Nerull".into(), nerull);
        Engine::new(pack)
    }

    fn channel_cleric_draft(alignment: &str, level: u32, cha: i32) -> CharacterDraft {
        let (deity, domains) = if alignment.eq_ignore_ascii_case("NE") {
            ("Nerull", vec!["Evil".into(), "Death".into()])
        } else {
            ("Pelor", vec!["Good".into(), "Sun".into()])
        };
        let mut d = CharacterDraft {
            alignment: alignment.into(),
            deity: Some(deity.into()),
            domains,
            ..CharacterDraft::default()
        };
        for (stat, val) in [
            ("STR", 12),
            ("DEX", 10),
            ("CON", 14),
            ("INT", 10),
            ("WIS", 16),
            ("CHA", cha),
        ] {
            d.stats.insert(stat.into(), val);
        }
        for lvl in 1..=level {
            d.advancement
                .push(AdvancementFrame::single(lvl, "Cleric", lvl, 8, 0));
        }
        d
    }

    fn set_ledger_hp(ledger: &mut EncounterLedger, id: &str, current: i64, max: i64) {
        let entry = ledger.conditions.entry(ActorId::new(id)).or_default();
        entry.current_hp = current;
        entry.max_hp = max;
    }

    fn channel_target(
        id: &str,
        body: TargetBody,
        distance_feet: u32,
        will_save_succeeded: Option<bool>,
    ) -> ChannelEnergyTarget {
        ChannelEnergyTarget {
            actor_id: ActorId::new(id),
            body,
            distance_feet,
            has_line_of_effect: true,
            same_plane: true,
            will_save_succeeded,
            defense: None,
        }
    }

    fn good_channel_cleric() -> CharacterDraft {
        let mut cleric = channel_cleric_draft("NG", 5, 16);
        cleric
            .abilities
            .push(("FEAT".into(), "Selective Channeling".into()));
        cleric
            .abilities
            .push(("FEAT".into(), "Quick Channel".into()));
        cleric
            .abilities
            .push(("FEAT".into(), "Extra Channel".into()));
        cleric
    }

    #[test]
    fn pf1_channel_energy_positive_heal_and_selective_channel_cap() {
        let engine = cleric_engine();
        let good_cleric = good_channel_cleric();
        let owned = BTreeSet::from(["purifying_channel_rider".to_string()]);
        let profile = match engine.pf1_channel_energy_profile_checked(
            &good_cleric,
            ChannelPolarity::Positive,
            &owned,
        ) {
            Ok(p) => p,
            Err(err) => panic!("profile failed: {err}"),
        };
        // 3 + CHA(+3) + Extra Channel(+2) = 8 uses; L5 -> 3d6; DC 10 + 2 + 3 = 15; Selective cap 3.
        assert_eq!(profile.daily_uses, 8);
        assert_eq!(profile.dice_count, 3);
        assert_eq!(profile.save_dc, 15);
        assert!(profile.has_selective_channel);
        assert_eq!(profile.max_selective_exclusions, 3);
        assert!(profile.has_quick_channel);

        let mut ledger = EncounterLedger::new();
        set_ledger_hp(&mut ledger, "ally_near", 10, 40);
        set_ledger_hp(&mut ledger, "bandit_excluded", 10, 40);
        set_ledger_hp(&mut ledger, "ally_far", 10, 40);
        set_ledger_hp(&mut ledger, "skeleton_1", 30, 30);
        let heal_targets = vec![
            channel_target("ally_near", TargetBody::Living, 20, None),
            channel_target("bandit_excluded", TargetBody::Living, 15, None),
            channel_target("ally_far", TargetBody::Living, 35, None),
            channel_target("skeleton_1", TargetBody::Undead, 10, None),
        ];

        // 1. Standard Positive Heal Living with Selective Channeling excluding enemy bandit.
        let healed = match engine.pf1_channel_energy_checked(
            &good_cleric,
            &ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Positive,
                intent: ChannelIntent::Heal,
                quick_channel: false,
                dice_rolls: &[4, 5, 6],
                targets: &heal_targets,
                excluded_targets: &[ActorId::new("bandit_excluded")],
                open_riders: &[],
                owned_features: &owned,
            },
        ) {
            Ok(o) => o,
            Err(err) => panic!("positive heal failed: {err}"),
        };
        assert_eq!(healed.action_cost, ActionEconomyCost::Standard);
        assert_eq!(healed.uses_spent, 1);
        assert_eq!(healed.uses_remaining, 7);
        assert_eq!(healed.dice_sum, 15);
        assert_eq!(
            healed
                .ledger
                .conditions
                .get(&ActorId::new("ally_near"))
                .map(|s| s.current_hp),
            Some(25)
        );
        assert_eq!(
            healed
                .ledger
                .conditions
                .get(&ActorId::new("bandit_excluded"))
                .map(|s| s.current_hp),
            Some(10)
        );
        assert_eq!(
            healed.target_outcomes[1].disposition,
            ChannelTargetDisposition::ExcludedBySelectiveChannel
        );
        assert_eq!(
            healed.target_outcomes[2].disposition,
            ChannelTargetDisposition::OutOfRangeOrBlocked
        );
        assert_eq!(
            healed.target_outcomes[3].disposition,
            ChannelTargetDisposition::UnaffectedBodyType
        );

        // 2. Exceeding Selective Channeling cap (> CHA mod 3) is rejected atomically;
        // excluding "self" is free per PF1 CRB p.40 and does not consume a Selective slot.
        let too_many_excluded = [
            ActorId::new("e1"),
            ActorId::new("e2"),
            ActorId::new("e3"),
            ActorId::new("e4"),
        ];
        assert!(engine
            .pf1_channel_energy_checked(
                &good_cleric,
                &healed.ledger,
                ChannelEnergyRequest {
                    polarity: ChannelPolarity::Positive,
                    intent: ChannelIntent::Heal,
                    quick_channel: false,
                    dice_rolls: &[3, 3, 3],
                    targets: &[],
                    excluded_targets: &too_many_excluded,
                    open_riders: &[],
                    owned_features: &owned,
                },
            )
            .is_err());

        let self_plus_three = [
            ActorId::new("self"),
            ActorId::new("e1"),
            ActorId::new("e2"),
            ActorId::new("e3"),
        ];
        let with_self_excl = match engine.pf1_channel_energy_checked(
            &good_cleric,
            &healed.ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Positive,
                intent: ChannelIntent::Heal,
                quick_channel: false,
                dice_rolls: &[3, 3, 3],
                targets: &[],
                excluded_targets: &self_plus_three,
                open_riders: &[],
                owned_features: &owned,
            },
        ) {
            Ok(o) => o,
            Err(err) => panic!("free self exclusion failed: {err}"),
        };
        assert_eq!(with_self_excl.uses_remaining, 6);

        // 3. Incapacitated (stunned) Cleric cannot Channel Energy.
        let mut stunned_ledger = with_self_excl.ledger;
        assert!(stunned_ledger
            .apply_condition(
                ActorId::new("self"),
                "stun_1".to_string(),
                ConditionId::new("stunned"),
                "Test".to_string(),
                Some(1),
            )
            .is_ok());
        assert!(engine
            .pf1_channel_energy_checked(
                &good_cleric,
                &stunned_ledger,
                ChannelEnergyRequest {
                    polarity: ChannelPolarity::Positive,
                    intent: ChannelIntent::Heal,
                    quick_channel: false,
                    dice_rolls: &[3, 3, 3],
                    targets: &[],
                    excluded_targets: &[],
                    open_riders: &[],
                    owned_features: &owned,
                },
            )
            .is_err());
    }

    #[test]
    fn pf1_channel_energy_quick_channel_move_action_two_uses_and_open_rider() {
        let engine = cleric_engine();
        let good_cleric = good_channel_cleric();
        let owned = BTreeSet::from(["purifying_channel_rider".to_string()]);
        let mut ledger = EncounterLedger::new();
        set_ledger_hp(&mut ledger, "skeleton_1", 30, 30);
        set_ledger_hp(&mut ledger, "skeleton_2", 20, 20);
        set_ledger_hp(&mut ledger, "ally_near", 25, 40);

        let channel_rider = RiderHookSpec {
            rider_id: "channel_bless_temp_hp".to_string(),
            label: "Blessed Channel Temp HP".to_string(),
            trigger: HookTrigger::InvokeHook {
                hook_tag: HookTag::new(CHANNEL_ENERGY_HOOK_TAG),
            },
            required_features: vec!["purifying_channel_rider".to_string()],
            payload: RiderPayload::GrantTempHp {
                pool_name: "channel_ward".to_string(),
                amount: 5,
            },
        };
        let harm_targets = vec![
            channel_target("skeleton_1", TargetBody::Undead, 15, Some(false)),
            channel_target("skeleton_2", TargetBody::Undead, 20, Some(true)),
            channel_target("ally_near", TargetBody::Living, 10, None),
        ];
        let quick = match engine.pf1_channel_energy_checked(
            &good_cleric,
            &ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Positive,
                intent: ChannelIntent::Harm,
                quick_channel: true,
                dice_rolls: &[5, 4, 3],
                targets: &harm_targets,
                excluded_targets: &[],
                open_riders: &[channel_rider],
                owned_features: &owned,
            },
        ) {
            Ok(o) => o,
            Err(err) => panic!("quick channel harm failed: {err}"),
        };
        assert_eq!(quick.action_cost, ActionEconomyCost::Move);
        assert_eq!(quick.uses_spent, 2);
        assert_eq!(quick.uses_remaining, 6);
        assert_eq!(quick.dice_sum, 12);
        // Skeleton 1 failed Will save -> 12 damage (30 -> 18); Skeleton 2 saved -> 6 damage (20 -> 14).
        assert_eq!(
            quick
                .ledger
                .conditions
                .get(&ActorId::new("skeleton_1"))
                .map(|s| s.current_hp),
            Some(18)
        );
        assert_eq!(
            quick
                .ledger
                .conditions
                .get(&ActorId::new("skeleton_2"))
                .map(|s| s.current_hp),
            Some(14)
        );
        assert_eq!(
            quick.triggered_riders,
            vec!["channel_bless_temp_hp".to_string()]
        );

        // Quick Channel fails when only 1 use remains in pool.
        let mut low_ledger = quick.ledger.clone();
        if let Some(pool) = low_ledger.pools.get_mut(&PoolKey::new(
            ActorId::new("self"),
            PoolId::new(CHANNEL_ENERGY_POOL_ID),
        )) {
            pool.spent = 7; // 1 remaining
        }
        assert!(engine
            .pf1_channel_energy_checked(
                &good_cleric,
                &low_ledger,
                ChannelEnergyRequest {
                    polarity: ChannelPolarity::Positive,
                    intent: ChannelIntent::Heal,
                    quick_channel: true,
                    dice_rolls: &[3, 3, 3],
                    targets: &[],
                    excluded_targets: &[],
                    open_riders: &[],
                    owned_features: &owned,
                },
            )
            .is_err());
    }

    #[test]
    fn pf1_channel_energy_negative_polarity_and_missing_feat_rejection() {
        let engine = cleric_engine();
        let evil_cleric = channel_cleric_draft("NE", 3, 14);
        let empty_features = BTreeSet::new();
        let base_ledger = EncounterLedger::new();
        assert!(engine
            .pf1_channel_energy_checked(
                &evil_cleric,
                &base_ledger,
                ChannelEnergyRequest {
                    polarity: ChannelPolarity::Negative,
                    intent: ChannelIntent::Harm,
                    quick_channel: true,
                    dice_rolls: &[4, 4],
                    targets: &[],
                    excluded_targets: &[],
                    open_riders: &[],
                    owned_features: &empty_features,
                },
            )
            .is_err());
        assert!(engine
            .pf1_channel_energy_checked(
                &evil_cleric,
                &base_ledger,
                ChannelEnergyRequest {
                    polarity: ChannelPolarity::Negative,
                    intent: ChannelIntent::Harm,
                    quick_channel: false,
                    dice_rolls: &[4, 4],
                    targets: &[],
                    excluded_targets: &[ActorId::new("ally_near")],
                    open_riders: &[],
                    owned_features: &empty_features,
                },
            )
            .is_err());
        let mut neg_ledger = EncounterLedger::new();
        set_ledger_hp(&mut neg_ledger, "hero", 30, 30);
        set_ledger_hp(&mut neg_ledger, "ghoul", 10, 30);
        let neg_targets = vec![
            ChannelEnergyTarget {
                actor_id: ActorId::new("hero"),
                body: TargetBody::Living,
                distance_feet: 15,
                has_line_of_effect: true,
                same_plane: true,
                will_save_succeeded: Some(false),
                defense: None,
            },
            ChannelEnergyTarget {
                actor_id: ActorId::new("ghoul"),
                body: TargetBody::Undead,
                distance_feet: 15,
                has_line_of_effect: true,
                same_plane: true,
                will_save_succeeded: None,
                defense: None,
            },
        ];
        let neg_harm = match engine.pf1_channel_energy_checked(
            &evil_cleric,
            &neg_ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Negative,
                intent: ChannelIntent::Harm,
                quick_channel: false,
                dice_rolls: &[5, 6],
                targets: &neg_targets,
                excluded_targets: &[],
                open_riders: &[],
                owned_features: &empty_features,
            },
        ) {
            Ok(o) => o,
            Err(err) => panic!("negative harm failed: {err}"),
        };
        assert_eq!(neg_harm.uses_capacity, 5);
        assert_eq!(neg_harm.uses_remaining, 4);
        assert_eq!(
            neg_harm
                .ledger
                .conditions
                .get(&ActorId::new("hero"))
                .map(|s| s.current_hp),
            Some(19)
        );
        assert_eq!(
            neg_harm
                .ledger
                .conditions
                .get(&ActorId::new("ghoul"))
                .map(|s| s.current_hp),
            Some(10)
        );
        let neg_heal = match engine.pf1_channel_energy_checked(
            &evil_cleric,
            &neg_harm.ledger,
            ChannelEnergyRequest {
                polarity: ChannelPolarity::Negative,
                intent: ChannelIntent::Heal,
                quick_channel: false,
                dice_rolls: &[6, 4],
                targets: &neg_targets,
                excluded_targets: &[],
                open_riders: &[],
                owned_features: &empty_features,
            },
        ) {
            Ok(o) => o,
            Err(err) => panic!("negative heal undead failed: {err}"),
        };
        assert_eq!(neg_heal.uses_remaining, 3);
        assert_eq!(
            neg_heal
                .ledger
                .conditions
                .get(&ActorId::new("ghoul"))
                .map(|s| s.current_hp),
            Some(20)
        );
        assert_eq!(
            neg_heal
                .ledger
                .conditions
                .get(&ActorId::new("hero"))
                .map(|s| s.current_hp),
            Some(19)
        );
    }

    #[test]
    fn dnd35_turning_ledger_parity_preserves_classic_turn_undead() {
        let engine = Engine::new(pcgen_test_support::official_pack().clone());
        let mut d = channel_cleric_draft("NG", 4, 14);
        d.race_id = "Human".into();
        d.deity = None;
        d.domains.clear();
        d.class_play.scene.actors.insert(
            "self".into(),
            SceneActor {
                body: TargetBody::Living,
                creature_type: "Humanoid".into(),
                dead: false,
                allied: true,
                willing: true,
                unconscious: false,
                x: 0,
                y: 0,
                space: 1,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        d.class_play.scene.actors.insert(
            "zombie".into(),
            SceneActor {
                body: TargetBody::Undead,
                creature_type: "Undead".into(),
                dead: false,
                allied: false,
                willing: false,
                unconscious: false,
                x: 4,
                y: 0,
                space: 1,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        d.class_play.scene.encounter.combat.insert(
            "zombie".into(),
            CombatFacts {
                fear_immune: true,
                touch_ac: 10,
                hit_dice: 3,
                intelligence: 0,
                sense_motive: 0,
                base_attack_bonus: 1,
            },
        );
        d.class_play
            .divine
            .necromancy
            .actors
            .insert("zombie".into(), AfflictedActor::default());

        let turned = match engine.turn_undead(&d, 18, [5, 5]) {
            Ok(o) => o,
            Err(err) => panic!("3.5e turn undead failed: {err}"),
        };
        assert_eq!(turned.state.scene.resources.turning_spent, 1);
        assert!(turned
            .state
            .scene
            .encounter
            .conditions
            .iter()
            .any(|c| c.target == "zombie" && c.name == "turned"));
        assert!(turned.ledger.is_some());
        turned.apply_to(&mut d);
        // Cleric with CHA 14 (+2) -> 5 uses/day -> 4 remaining in EncounterLedger.
        let pool = d.encounter_ledger.pools.get(&PoolKey::new(
            ActorId::new("self"),
            PoolId::new(TURN_UNDEAD_POOL_ID),
        ));
        assert_eq!(pool.map(|p| (p.remaining(), p.capacity)), Some((4, 5)));
        assert!(!d
            .encounter_ledger
            .conditions
            .contains_key(&ActorId::new("self")));
        assert!(d
            .encounter_ledger
            .has_effective_condition(&ActorId::new("zombie"), &ConditionId::new("turned")));
    }
}
