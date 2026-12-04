//! RAW afflictions and rebuking share the encounter ledger and atomic commit path.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
/// Origin matters for Purity of Body and inherited ordinary-disease cures.
pub use pcgen_core::necromancy::DiseaseOrigin;
use pcgen_core::{class_play::*, necromancy::*};
use std::collections::BTreeMap;

pub(crate) fn require_turning_action(d: &CharacterDraft) -> Result<(), String> {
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
        return Err("This untargeted turning operation requires Act Normally while confused; weapon attacks, fleeing, retaliation and nearest-target behavior need their dedicated resolution".into());
    }
    if let Some(actor) = d.class_play.scene.actors.get("self") {
        if actor.dead
            || actor.unconscious
            || ["paralyzed", "dazed", "fascinated", "panicked"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(
                "Turning requires a conscious, capable actor able to present the divine focus"
                    .into(),
            );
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
pub(crate) fn require_actor(s: &ClassPlay, target: &str) -> Result<(), String> {
    if s.combat
        .combat_state
        .exposures
        .values()
        .any(|e| e.target == target && e.saved.is_none())
    {
        return Err(format!(
            "{target}: stench save pending; resolve it before using affected values"
        ));
    }
    if s.divine
        .necromancy
        .actors
        .get(target)
        .is_some_and(|a| a.needs_level_rebuild)
    {
        Err(format!("{target}: unavailable after permanent level loss; rebuild the external actor's class-dependent facts first"))
    } else {
        Ok(())
    }
}
fn finish(mut state: ClassPlay, facts: Vec<String>) -> Result<PlayResult, String> {
    crate::feature_resolution::refresh_aura_conditions(&mut state);
    state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
    Ok(PlayResult {
        state,
        success: true,
        facts,
    })
}
pub fn negative_levels(s: &ClassPlay, target: &str) -> i32 {
    s.divine
        .necromancy
        .negative_levels
        .iter()
        .filter(|x| x.target == target)
        .count() as i32
        + s.divine
            .necromancy
            .timed_negative_levels
            .iter()
            .filter(|level| level.target == target && level.expires > s.scene.encounter.seconds)
            .count() as i32
}
pub(crate) fn score(s: &ClassPlay, target: &str, key: &str) -> Result<i32, String> {
    score_with_context(s, target, key, None)
}
pub(crate) fn score_for_character(
    d: &CharacterDraft,
    target: &str,
    key: &str,
) -> Result<i32, String> {
    score_with_context(&d.class_play, target, key, Some(d))
}
fn score_with_context(
    s: &ClassPlay,
    target: &str,
    key: &str,
    draft: Option<&CharacterDraft>,
) -> Result<i32, String> {
    let a = s
        .divine
        .necromancy
        .actors
        .get(target)
        .ok_or("Record affliction ability scores first")?;
    let base = *a
        .scores
        .get(key)
        .ok_or_else(|| format!("{target}: {key} unavailable"))?;
    let enhancement = crate::augment_familiar::enhancement_delta(s, target, key)?;
    let base = (base
        .checked_add(enhancement)
        .ok_or("Ability enhancement overflow")?
        - a.damage.get(key).copied().unwrap_or(0) as i32
        - a.drain.get(key).copied().unwrap_or(0) as i32)
        .max(0);
    Ok(if let Some(draft) = draft {
        crate::combat::modified_score_for_character(draft, target, key, base)
    } else {
        crate::combat::modified_score(s, target, key, base)
    })
}
pub(crate) fn ability_delta(s: &ClassPlay, target: &str, key: &str) -> Result<i32, String> {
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
pub(crate) fn save_delta(s: &ClassPlay, target: &str, key: &str) -> Result<i32, String> {
    Ok(-negative_levels(s, target) + ability_delta(s, target, key)?)
}
fn conditional_save(
    engine: &Engine,
    d: &CharacterDraft,
    target: &str,
    disease: bool,
) -> Result<i32, String> {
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
            .ok_or_else(|| format!("{name}: save bonus unavailable")),
        None => Ok(0),
    }
}
fn fort(
    engine: &Engine,
    draft: &CharacterDraft,
    s: &ClassPlay,
    target: &str,
    dc: i32,
    roll: Option<u32>,
    extra: i32,
    facts: &mut Vec<String>,
) -> Result<bool, String> {
    require_actor(s, target)?;
    let roll = roll
        .filter(|n| (1..=20).contains(n))
        .ok_or("Fortitude d20 1-20 required")?;
    let mut context = draft.clone();
    context.class_play = s.clone();
    let bonus = engine
        .effective_save_bonus(&context, target, pcgen_core::magic::SaveKind::Fortitude)?
        .checked_add(extra)
        .ok_or("Affliction save bonus overflow")?;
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
    target: &str,
    rule: &DiseaseRule,
    r: &AfflictionRolls,
    extra: i32,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let old_con = score(s, target, "CON")?;
    let mut amounts = BTreeMap::new();
    for (key, sides) in &rule.damage {
        let n = r
            .damage
            .get(key)
            .copied()
            .filter(|n| *n >= 1 && *n <= *sides)
            .ok_or_else(|| format!("{key}: disease damage roll 1-{sides} required"))?;
        amounts.insert(key.clone(), n.min(score(s, target, key)? as u32));
    }
    let secondary = rule.blindness && amounts.values().any(|n| *n >= 2) || rule.drain;
    for (key, n) in &amounts {
        *s.divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or("Ability scores unavailable")?
            .damage
            .entry(key.clone())
            .or_default() += n;
    }
    let secondary_failed = secondary
        && !fort(
            engine,
            draft,
            s,
            target,
            rule.dc,
            r.secondary_save,
            extra,
            facts,
        )?;
    for (key, n) in &amounts {
        let drain = u32::from(rule.drain && secondary_failed && *n > 0);
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or("Ability scores unavailable")?;
        let dmg = a
            .damage
            .get_mut(key)
            .ok_or("Recorded ability damage unavailable")?;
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
            .ok_or("Record target HD first")?
            .hit_dice as i64;
        let delta = i64::from((new_con - 10).div_euclid(2) - (old_con - 10).div_euclid(2)) * hd;
        let negative_hp = i64::from(negative_levels(s, target)) * 5;
        let hp = s
            .scene
            .health
            .get_mut(target)
            .ok_or("Record target HP first")?;
        let next = (hp.maximum + negative_hp + delta).max(hd) - negative_hp;
        s.divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or("Ability scores unavailable")?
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
            let actor = s.scene.actors.get_mut(target).ok_or("Unknown actor")?;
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
pub(crate) fn touch_riders(
    engine: &Engine,
    draft: &CharacterDraft,
    s: &mut ClassPlay,
    target: &str,
    r: &AfflictionRolls,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let actor = s.scene.actors.get(target).ok_or("Unknown target")?;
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
    if let Some(armed) = s.divine.necromancy.armed_disease.take() {
        if immune_disease {
            facts.push(format!("{target}: disease immune; armed touch discharged"));
        } else if !fort(
            engine,
            draft,
            s,
            target,
            armed.dc,
            r.save,
            conditional_save(engine, draft, target, true)?,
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
                    target,
                    &armed.rule,
                    r,
                    conditional_save(engine, draft, target, true)?,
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
    }
    if let Some(armed) = s.divine.necromancy.armed_drain.take() {
        if immune_drain {
            facts.push(format!(
                "{target}: energy drain immune; armed touch discharged"
            ));
        } else {
            let feature = engine
                .class_feature_values(draft)?
                .into_iter()
                .find(|f| f.class_id == "Dread Necromancer" && f.name == "Enervating Touch")
                .ok_or("Enervating Touch no longer acquired")?;
            let spent = s
                .scene
                .resources
                .daily
                .entry("Dread Necromancer: Enervating Touch".into())
                .or_default();
            *spent = spent
                .checked_add(armed.count)
                .filter(|n| *n <= feature.daily_uses.unwrap_or(0))
                .ok_or("Enervating Touch daily negative-level budget exhausted")?;
            let hd = s
                .scene
                .encounter
                .combat
                .get(target)
                .ok_or("Record HD first")?
                .hit_dice;
            let hp = s.scene.health.get_mut(target).ok_or("Record HP first")?;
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
                    return Err("Unused power-loss choices remain after Enervating Touch".into());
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
                let a = s.scene.actors.get_mut(target).ok_or("Unknown target")?;
                a.dead = true;
                a.unconscious = true;
            }
            facts.push(format!("{target}: {} negative levels; -5 HP and -1 to rolls/effective level each; individual saves due in 24 hours",armed.count));
        }
    }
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
    ) -> Result<bool, String> {
        if target != "self" {
            return Ok(false);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err("Class immunity data unavailable".into());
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
                        && d.class_play
                            .martial_stealth
                            .monk_diamond_body_suppressions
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
    ) -> Result<PlayResult, String> {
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
            return Err("Register actor and all six ability scores (1-100)".into());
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
            return Err("Self baseline scores must match the character editor".into());
        }
        s.divine.necromancy.actors.insert(target.into(), actor);
        finish(s, vec![format!("{target}: saved affliction facts")])
    }
    pub fn arm_necromantic_touch(
        &self,
        d: &CharacterDraft,
        disease: Option<&str>,
        count: u32,
    ) -> Result<PlayResult, String> {
        let name = if disease.is_some() {
            "Scabrous Touch"
        } else {
            "Enervating Touch"
        };
        let f = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| f.class_id == "Dread Necromancer" && f.name == name)
            .ok_or("Class feature not acquired")?;
        let mut s = d.class_play.clone();
        let origin = s.scene.actors.get("self").ok_or("Register self first")?;
        if origin.dead || origin.unconscious {
            return Err("User cannot act".into());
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
            return Err("Insufficient daily uses or invalid negative-level count (1-2)".into());
        }
        if let Some(name) = disease {
            if s.divine.necromancy.armed_disease.is_some() {
                return Err("A disease touch is already armed".into());
            }
            let rule = self
                .class_magic("Dread Necromancer")
                .and_then(|m| m.diseases.iter().find(|x| x.name == name))
                .ok_or("Unknown disease")?
                .clone();
            s.divine.necromancy.armed_disease = Some(ArmedDisease {
                rule,
                dc: *f
                    .values
                    .get("initial_fortitude_dc")
                    .ok_or("Initial DC unavailable")?,
            });
        } else {
            if s.divine.necromancy.armed_drain.is_some() {
                return Err("An enervating touch is already armed".into());
            }
            s.divine.necromancy.armed_drain = Some(ArmedDrain {
                count,
                dc: *f
                    .values
                    .get("removal_save_dc")
                    .ok_or("Removal DC unavailable")?,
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
    ) -> Result<PlayResult, String> {
        let case = d
            .class_play
            .divine
            .necromancy
            .diseases
            .get(index)
            .ok_or("Unknown disease case")?;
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
            return Err("Guardian Spirit requires a due disease save on self, its feat, an available daily save reroll and immediate-use confirmation".into());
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
        finish(state,vec![format!("Guardian Spirit replacement {reroll} queued for due daily disease save {index}; the ordinary disease resolution owns damage and recovery")])
    }
    pub fn queue_guardian_spirit_disease_secondary_save(
        &self,
        d: &CharacterDraft,
        index: usize,
        reroll: u32,
        immediate_confirmed: bool,
    ) -> Result<PlayResult, String> {
        let case = d
            .class_play
            .divine
            .necromancy
            .diseases
            .get(index)
            .ok_or("Unknown disease case")?;
        if !case.rule.blindness && !case.rule.drain {
            return Err("This disease has no supported extra blindness/drain save".into());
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
            .ok_or("Guardian disease queue unavailable")?
            .kind = pcgen_core::magic::GuardianSpiritSaveKind::DiseaseSecondary;
        result.facts=vec![format!("Guardian Spirit replacement {reroll} queued for disease case {index}'s extra blindness/drain save, only if actual daily damage triggers it. The original daily save is unchanged.")];
        Ok(result)
    }
    pub fn resolve_disease_day(
        &self,
        d: &CharacterDraft,
        index: usize,
        r: &AfflictionRolls,
    ) -> Result<PlayResult, String> {
        let mut s = d.class_play.clone();
        let c = s
            .divine
            .necromancy
            .diseases
            .get(index)
            .ok_or("Unknown disease case")?
            .clone();
        if s.scene.encounter.seconds < c.due {
            return Err("Next disease save is not due yet".into());
        }
        let mut facts = Vec::new();
        let save = if c.target == "self" {
            let original = r
                .save
                .filter(|die| (1..=20).contains(die))
                .ok_or("Supply the original disease Fortitude d20")?;
            Some(self.guardian_spirit_save_roll(
                d,
                &mut s,
                pcgen_core::magic::GuardianSpiritSaveKind::Disease,
                &format!("disease:{index}:{}:{}:{}", c.rule.name, c.due, c.successes),
                0,
                original,
                &mut facts,
            )?)
        } else {
            r.save
        };
        let yes = fort(
            self,
            d,
            &s,
            &c.target,
            c.rule.dc,
            save,
            conditional_save(self, d, &c.target, true)?,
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
                            format!("{ability}: disease damage roll 1-{sides} required")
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
                    .ok_or("Supply the original extra disease Fortitude d20")?;
                damage_rolls.secondary_save = Some(self.guardian_spirit_save_roll(
                    d,
                    &mut s,
                    pcgen_core::magic::GuardianSpiritSaveKind::DiseaseSecondary,
                    &format!("disease:{index}:{}:{}:{}", c.rule.name, c.due, c.successes),
                    0,
                    original,
                    &mut facts,
                )?);
            }
            damage(
                self,
                d,
                &mut s,
                &c.target,
                &c.rule,
                &damage_rolls,
                conditional_save(self, d, &c.target, true)?,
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
    pub fn cure_disease(&self, d: &CharacterDraft, index: usize) -> Result<PlayResult, String> {
        let mut s = d.class_play.clone();
        if index >= s.divine.necromancy.diseases.len() {
            return Err("Unknown disease case".into());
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
    ) -> Result<PlayResult, String> {
        self.resolve_undead_turning(d, check, dice, false)
    }

    pub fn rebuke_undead(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
        _targets: &[String],
    ) -> Result<PlayResult, String> {
        self.resolve_undead_turning(d, check, dice, true)
    }
    fn resolve_undead_turning(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
        rebuke: bool,
    ) -> Result<PlayResult, String> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&check) || dice.iter().any(|n| !(1..=6).contains(n)) {
            return Err("Supply a d20 and two d6 rolls".into());
        }
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err("Character snapshot unavailable".into());
        }
        let t = snap.turning.ok_or("No turning ability")?;
        if t.mode
            != if rebuke {
                crate::TurningMode::Rebuke
            } else {
                crate::TurningMode::Turn
            }
        {
            return Err("Turning mode does not match the selected action".into());
        }
        let mut s = d.class_play.clone();
        if s.scene.resources.turning_spent >= t.times_per_day.max(0) as u32 {
            return Err("No rebuking attempts remaining".into());
        }
        crate::reactive_actions::spend_standard_action(&mut s)?;
        let origin = s.scene.actors.get("self").ok_or("Register self")?;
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
        let targets = &all_targets;
        let cha = (snap.stats.get("CHA").ok_or("CHA unavailable")? - 10).div_euclid(2);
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
        let mut eligible = vec![];
        let mut unique = std::collections::BTreeSet::new();
        for id in targets {
            if !unique.insert(id) {
                return Err("Duplicate rebuking target".into());
            }
            require_actor(&s, id)?;
            let a = s.scene.actors.get(id).ok_or("Unknown target")?;
            if a.body != TargetBody::Undead || a.dead {
                return Err("Select active undead only".into());
            }
            if crate::targeting::distance(origin, a) > 60
                || crate::monk_actions::require_same_plane(&s, "self", id).is_err()
                || !matches!(a.path, TargetPath::Clear | TargetPath::Obscured)
            {
                continue;
            }
            let hd = s
                .scene
                .encounter
                .combat
                .get(id)
                .ok_or("Record undead HD")?
                .hit_dice;
            let resistance = s
                .divine
                .necromancy
                .actors
                .get(id)
                .ok_or("Record undead turn resistance")?
                .turn_resistance;
            eligible.push((
                crate::targeting::distance(origin, a),
                id.clone(),
                bolstered_hd(&s, id, hd)
                    .checked_add(resistance)
                    .ok_or("Effective HD overflow")?,
                hd,
            ));
        }
        eligible.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut facts = vec![format!(
            "Undead turning: standard action spent, no opportunity attack; maximum effective HD {max_hd}; HD budget {budget}; Knowledge (religion) synergy +{synergy}; ability-check/negative-level penalty -{check_penalty}; turning check {result}"
        )];
        for (_, id, effective, _hd) in eligible {
            if effective > max_hd || effective > budget {
                continue;
            }
            budget -= effective;
            if !rebuke {
                if t.level >= 2 * effective {
                    s.scene.actors.get_mut(&id).ok_or("Unknown undead")?.dead = true;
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
                    facts.push(format!("{id}: turned for 10 rounds; flee or cower if unable to flee; approaching within 10 feet ends turning"));
                }
                continue;
            }
            let used = s
                .divine
                .necromancy
                .commands
                .values()
                .try_fold(0u32, |sum, hd| {
                    sum.checked_add(*hd)
                        .ok_or("Commanded-undead HD total overflow")
                })?;
            let after = used
                .checked_sub(s.divine.necromancy.commands.get(&id).copied().unwrap_or(0))
                .and_then(|remaining| remaining.checked_add(effective))
                .ok_or("Commanded-undead allocation overflow")?;
            if t.level
                >= effective
                    .checked_mul(2)
                    .ok_or("Commanding threshold overflow")?
                && after <= t.level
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
        }
        s.scene.resources.turning_spent += 1;
        finish(s, facts)
    }
    pub fn bolster_undead(
        &self,
        d: &CharacterDraft,
        roll: u32,
        targets: &[String],
        recipients_adjudicated: bool,
    ) -> Result<PlayResult, String> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&roll) || targets.is_empty() || !recipients_adjudicated {
            return Err("Supply a d20 and the source-adjudicated bolstering recipients".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err("Character snapshot unavailable".into());
        }
        let turning = snapshot.turning.ok_or("Acquire undead rebuking")?;
        if turning.mode != crate::TurningMode::Rebuke {
            return Err("Bolstering requires undead rebuking".into());
        }
        if d.class_play.scene.resources.turning_spent >= turning.times_per_day.max(0) as u32 {
            return Err("No rebuking uses remain".into());
        }
        let charisma =
            (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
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
            .map_err(|_| "Bolstering HD overflow")?;
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let mut unique = std::collections::BTreeSet::new();
        for target in targets {
            if !unique.insert(target) {
                return Err("Duplicate bolstering recipient".into());
            }
            let actor = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Register bolstering recipient")?;
            if actor.dead
                || actor.body != TargetBody::Undead
                || crate::targeting::distance(origin, actor) > 60
                || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
                || crate::monk_actions::require_same_plane(&d.class_play, "self", target).is_err()
            {
                return Err("Bolstering requires active undead within 60 feet, line of effect and the same plane; an undead origin may include itself".into());
            }
            if !d.class_play.scene.encounter.combat.contains_key(target) {
                return Err("Record recipient actual HD".into());
            }
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.scene.resources.turning_spent += 1;
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(60)
            .ok_or("Bolstering expiry overflow")?;
        state
            .divine
            .necromancy
            .bolsters
            .retain(|effect| effect.expires > state.scene.encounter.seconds);
        let mut facts=vec![format!("Bolstering check {check} (ability-check/negative-level penalty -{check_penalty}): table result {effective} effective HD, until second {expires}; standard action and one rebuking use spent. Recipient allocation was explicitly adjudicated.")];
        for target in targets {
            let actual = state
                .scene
                .encounter
                .combat
                .get(target)
                .ok_or("Recipient HD unavailable")?
                .hit_dice;
            if effective > actual {
                state.divine.necromancy.bolsters.push(UndeadBolster {
                    origin: "self".into(),
                    target: target.clone(),
                    effective_hd: effective,
                    expires,
                });
            }
            facts.push(format!("{target}: actual HD {actual}, bolstered turning HD {}; actual HP, BAB, saves and creature HD do not increase.",bolstered_hd(&state,target,actual)));
        }
        finish(state, facts)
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
    ) -> Result<PlayResult, String> {
        if origin == target || !d.class_play.scene.actors.contains_key(origin) {
            Err("Register a distinct original turning actor")?;
        }
        let recipient = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the turned undead")?;
        if recipient.dead
            || recipient.body != TargetBody::Undead
            || !(1..=60).contains(&remaining)
            || !(-10000..=10000).contains(&check)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record a living undead recipient, original check, remaining duration 1-60 seconds and event source".into());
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
            return Err("Another origin's turning is active; resolve overlapping source effects explicitly before replacing provenance".into());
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
        finish(state,vec![format!("External turning recorded: {origin} turned {target}, original check {check}, {remaining} seconds remaining; source {source}. No current actor action or turning use is spent for importing this already resolved event.")])
    }
    pub fn dispel_undead_turning(
        &self,
        d: &CharacterDraft,
        check: u32,
        dice: [u32; 2],
    ) -> Result<PlayResult, String> {
        require_turning_action(d)?;
        require_undead_turning_focus(d)?;
        if !(1..=20).contains(&check) || dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err("Supply a turning d20 and two damage d6 results".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err("Character snapshot unavailable".into());
        }
        let turning = snapshot.turning.ok_or("Acquire undead rebuking")?;
        if turning.mode != crate::TurningMode::Rebuke {
            return Err("Dispelling turning requires undead rebuking".into());
        }
        if d.class_play.scene.resources.turning_spent >= turning.times_per_day.max(0) as u32 {
            return Err("No rebuking uses remain".into());
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let charisma =
            (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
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
            let original=d.class_play.divine.necromancy.turning_sources.get(id).map(|record|record.check)
                .or_else(||d.class_play.divine.necromancy.turning_checks.get(id).copied())
                .ok_or("An active turning effect lacks its original check; establish source provenance before dispelling it")?;
            let hd = d
                .class_play
                .scene
                .encounter
                .combat
                .get(id)
                .ok_or("Record undead HD")?
                .hit_dice;
            let resistance = d
                .class_play
                .divine
                .necromancy
                .actors
                .get(id)
                .ok_or("Record undead turn resistance")?
                .turn_resistance;
            candidates.push((
                crate::targeting::distance(origin, actor),
                id.clone(),
                bolstered_hd(&d.class_play, id, hd)
                    .checked_add(resistance)
                    .ok_or("Effective HD overflow")?,
                original,
            ));
        }
        candidates.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.scene.resources.turning_spent += 1;
        let mut facts=vec![format!("Dispel turning: standard action and one rebuking use spent; check {total}, HD budget {budget}, religion synergy {synergy}, ability-check/negative-level penalty -{check_penalty}.")];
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
            facts.push(format!("{id}: turning ended, check {total} meets original {original}; {hd} effective HD spent. No rebuke or command is applied."));
        }
        finish(state, facts)
    }
    pub fn release_rebuked_undead(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<PlayResult, String> {
        let mut s = d.class_play.clone();
        s.divine
            .necromancy
            .commands
            .remove(target)
            .ok_or("Target is not commanded")?;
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
    ) -> Result<PlayResult, String> {
        let level = d
            .class_play
            .divine
            .necromancy
            .negative_levels
            .get(index)
            .ok_or("Unknown negative level")?;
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
            return Err("Guardian Spirit requires a due negative-level removal save on self, its feat, immediate-use confirmation and one remaining daily save reroll".into());
        }
        let mut state = d.class_play.clone();
        state.arcane.guardian_spirit_save = Some(pcgen_core::magic::GuardianSpiritSave {
            kind: pcgen_core::magic::GuardianSpiritSaveKind::NegativeLevel,
            casting: format!("negative-level:{index}:{}:{}", level.due, level.dc),
            round: 0,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        finish(state,vec![format!("Guardian Spirit replacement {reroll} queued for negative level {index}'s due removal save; ordinary removal/level-loss resolution remains required")])
    }
    pub fn resolve_negative_level(
        &self,
        d: &CharacterDraft,
        index: usize,
        roll: u32,
        removed_ranks: &BTreeMap<String, f64>,
        lost_ability: Option<&str>,
        lost_feat: Option<&str>,
        external_hp_loss: Option<u32>,
    ) -> Result<(CharacterDraft, Vec<String>), String> {
        let mut next = d.clone();
        let mut s = d.class_play.clone();
        crate::dragon_aura::refresh(&mut s);
        let n = s
            .divine
            .necromancy
            .negative_levels
            .get(index)
            .ok_or("Unknown negative level")?
            .clone();
        if s.scene.encounter.seconds < n.due {
            return Err("The 24-hour save is not due yet".into());
        }
        let mut facts = vec![];
        let roll = if n.target == "self" {
            self.guardian_spirit_save_roll(
                d,
                &mut s,
                pcgen_core::magic::GuardianSpiritSaveKind::NegativeLevel,
                &format!("negative-level:{index}:{}:{}", n.due, n.dc),
                0,
                roll,
                &mut facts,
            )?
        } else {
            roll
        };
        let success = fort(
            self,
            d,
            &s,
            &n.target,
            n.dc,
            Some(roll),
            conditional_save(self, d, &n.target, false)?,
            &mut facts,
        )?;
        s.divine.necromancy.negative_levels.remove(index);
        if let Some(loss_index) = n.psionic_loss_index {
            let loss = s
                .psionics
                .psionic_level_losses
                .get_mut(loss_index)
                .ok_or("Original negative-level power-loss record unavailable")?;
            if loss.target != n.target || loss.expires != u64::MAX {
                return Err("Original negative-level power-loss binding is inconsistent".into());
            }
            loss.ended=Some(if success {"Original negative level removed by successful 24-hour save"} else {"Original negative level converted to permanent level loss; eligibility requires the resulting actual progression"}.into());
            facts.push("Original psionic access block ended with its bound negative level; lost PP are not returned".into());
        }
        let hp = s.scene.health.get_mut(&n.target).ok_or("HP unavailable")?;
        hp.maximum += 5;
        hp.current += 5;
        if !success {
            if n.target == "self" {
                if d.is_gestalt() {
                    return Err("Permanent level loss requires an explicit lane history; this action handles single-class progression".into());
                }
                let frame = next.advancement.pop().ok_or("No level to lose")?;
                if next.advancement.is_empty() {
                    s.scene.actors.get_mut("self").ok_or("Register self")?.dead = true;
                } else {
                    let lane = frame.lanes.first().ok_or("Missing advancement lane")?;
                    let progression =
                        crate::progression::find_progression(self.pack(), &lane.class_id)
                            .ok_or("Missing lost-level class progression")?;
                    let progression =
                        crate::progression::spellthief_progression(d, &lane.class_id, progression);
                    let int = next.stats.get("INT").ok_or("INT unavailable")?;
                    let points = f64::from(crate::progression::skill_points_for_level(
                        &progression,
                        crate::progression::find_race(self.pack(), &next.race_id),
                        (int - 10).div_euclid(2),
                        false,
                    ));
                    let class_skills =
                        crate::effects::class_skill_names_for_class(self.pack(), d, &lane.class_id);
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
                            let cost = if class_skills.iter().any(|x| x.eq_ignore_ascii_case(&name))
                            {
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
                        facts.push("Unknown skill history: RAW fallback removes ranks from highest-ranked skills".into());
                    }
                    for (name, ranks) in &allocation {
                        let existing = next
                            .skills
                            .get_mut(name)
                            .ok_or("Unknown skill in level-loss allocation")?;
                        if !ranks.is_finite() || *ranks < 0.0 || *ranks > *existing {
                            return Err("Invalid removed skill ranks".into());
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
                        return Err(format!(
                            "Removed ranks cost {used}; last level supplied {points} skill points"
                        ));
                    }
                    if frame.character_level % 4 == 0 {
                        let key = lost_ability
                            .map(str::to_string)
                            .or_else(|| {
                                next.stats
                                    .iter()
                                    .max_by_key(|(_, v)| *v)
                                    .map(|(k, _)| k.clone())
                            })
                            .ok_or("Ability increase history unavailable")?;
                        *next.stats.get_mut(&key).ok_or("Unknown lost ability")? -= 1;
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
                        return Err("Select the feat acquired at the lost level".into());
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
                            "Remaining advancement frame has no class lane".to_string()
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
                    let after_snapshot = self.evaluate(&next);
                    if !before_snapshot.is_available() || !after_snapshot.is_available() {
                        return Err(format!(
                            "Permanent level-loss evaluation unavailable: {}",
                            after_snapshot.diagnostics.join("; ")
                        ));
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
                                .ok_or("Previous save unavailable")?
                                + 1;
                            let after = *after_snapshot
                                .saves
                                .get(key)
                                .ok_or("Post-loss save unavailable")?;
                            *total = total
                                .checked_add(after - before)
                                .ok_or("Save total overflow")?;
                        }
                    }
                    let change =
                        i64::from(after_snapshot.hit_points - (before_snapshot.hit_points + 5));
                    let hp = s.scene.health.get_mut("self").ok_or("Record self HP")?;
                    hp.maximum += change;
                    hp.current += change;
                    if let Some(a) = s.divine.necromancy.actors.get_mut("self") {
                        a.scores = next.stats.clone();
                    }
                    if let Some(c) = s.scene.encounter.combat.get_mut("self") {
                        c.hit_dice = c.hit_dice.saturating_sub(1);
                    }
                }
            } else {
                let loss = external_hp_loss
                    .filter(|n| *n > 0 && *n <= 1000)
                    .ok_or("Supply the HP gained at the victim's most recent level")?;
                let hp = s
                    .scene
                    .health
                    .get_mut(&n.target)
                    .ok_or("Record target HP")?;
                hp.maximum -= i64::from(loss);
                hp.current -= i64::from(loss);
                let c = s
                    .scene
                    .encounter
                    .combat
                    .get_mut(&n.target)
                    .ok_or("Record victim HD")?;
                c.hit_dice = c.hit_dice.saturating_sub(1);
                let a = s
                    .divine
                    .necromancy
                    .actors
                    .get_mut(&n.target)
                    .ok_or("Record victim abilities")?;
                a.permanent_levels_lost += 1;
                a.needs_level_rebuild = true;
                if c.hit_dice == 0 {
                    s.scene
                        .actors
                        .get_mut(&n.target)
                        .ok_or("Unknown target")?
                        .dead = true;
                }
                facts.push("External actor lost a level: update its class-dependent saves, BAB and abilities from its own advancement history before further actions".into());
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
        s.revision = s.revision.checked_add(1).ok_or("Revision overflow")?;
        next.class_play = s;
        Ok((next, facts))
    }
    pub fn recover_ability_damage(
        &self,
        d: &CharacterDraft,
        target: &str,
        bed_rest: bool,
    ) -> Result<PlayResult, String> {
        let mut s = d.class_play.clone();
        crate::dragon_aura::refresh(&mut s);
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or("Record ability scores")?;
        if s.scene.encounter.seconds < a.last_recovery + DAY {
            return Err("A full recovery day has not elapsed".into());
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
            .ok_or("Record ability scores")?;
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
            .ok_or("Record HD")?
            .hit_dice as i64;
        let delta =
            i64::from((after_con - 10).div_euclid(2) - (before_con - 10).div_euclid(2)) * hd;
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or("Record ability scores")?;
        let delta = delta.min(a.constitution_hp_loss);
        a.constitution_hp_loss -= delta;
        let hp = s.scene.health.get_mut(target).ok_or("Record HP")?;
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
    ) -> Result<(CharacterDraft, Vec<String>), String> {
        if d.class_play.divine.necromancy.lich {
            return Err("Already transformed".into());
        }
        if !d
            .class_levels()
            .iter()
            .any(|c| c.class_id == "Dread Necromancer" && c.level >= 20)
        {
            return Err("Dread Necromancer level 20 required".into());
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
            return Err("Only humanoids gain this transformation".into());
        }
        let total = d.advancement.iter().map(|f| f.lanes.len()).sum::<usize>();
        if rolls.len() != total || rolls.iter().any(|n| !(1..=12).contains(n)) {
            return Err("Supply one d12 HP reroll for every existing Hit Die".into());
        }
        if d.class_play.scene.actors.get("self").is_none_or(|a| a.dead) {
            return Err("Register a living humanoid before transformation".into());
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
            .ok_or("Register self")?;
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
            return Err(format!(
                "Lich snapshot unavailable: {}",
                snapshot.diagnostics.join("; ")
            ));
        }
        next.class_play.scene.defenses.insert(
            "self".into(),
            SpellDefenses {
                fortitude: *snapshot
                    .saves
                    .get("Fortitude")
                    .ok_or("Lich Fortitude unavailable")?,
                reflex: *snapshot
                    .saves
                    .get("Reflex")
                    .ok_or("Lich Reflex unavailable")?,
                will: *snapshot.saves.get("Will").ok_or("Lich Will unavailable")?,
                spell_resistance: next
                    .class_play
                    .scene
                    .defenses
                    .get("self")
                    .map(|d| d.spell_resistance)
                    .unwrap_or(0),
            },
        );
        let maximum = i64::from(snapshot.hit_points);
        let hp = next
            .class_play
            .scene
            .health
            .get_mut("self")
            .ok_or("Record self HP")?;
        let damage = hp.maximum - hp.current;
        hp.maximum = maximum;
        hp.current = maximum - damage;
        if hp.current <= 0 {
            let actor = next
                .class_play
                .scene
                .actors
                .get_mut("self")
                .ok_or("Unknown self actor")?;
            actor.dead = true;
            actor.unconscious = true;
        }
        next.class_play.revision += 1;
        Ok((next,vec!["Humanoid transformed: undead type, no Constitution, all HD rerolled as d12; phylactery created at no gold or XP cost".into()]))
    }
}
impl Engine {
    pub fn resolve_undead_spell(
        &self,
        d: &CharacterDraft,
        r: &UndeadSpellRequest,
    ) -> Result<PlayResult, String> {
        let animate = r.cast.spell.eq_ignore_ascii_case("Animate Dead");
        if !animate && !r.cast.spell.eq_ignore_ascii_case("Control Undead") {
            return Err("Choose Animate Dead or Control Undead".into());
        }
        if r.targets.is_empty() {
            return Err("Select targets".into());
        }
        let preview = self.cast_preview(d, &r.cast)?;
        if !r.cast.metamagic.is_empty() || r.cast.versatile || r.cast.heighten_to.is_some() {
            return Err("This single-class action requires an unmodified casting".into());
        }
        let result = self.cast_and_record(d, &r.cast)?;
        let mut s = result.state;
        let mut facts = result.facts;
        let origin = s.scene.actors.get("self").ok_or("Register self")?.clone();
        let mastery = self
            .class_feature_values(d)?
            .into_iter()
            .find(|f| f.class_id == "Dread Necromancer" && f.name == "Undead Mastery");
        let cl = u32::try_from(preview.caster_level).map_err(|_| "Negative caster level")?;
        let mut total = 0;
        let mut selected = std::collections::BTreeSet::new();
        let mut new_hd = BTreeMap::new();
        for id in &r.targets {
            if !selected.insert(id) {
                return Err("Duplicate target".into());
            }
            require_actor(&s, id)?;
            let a = s.scene.actors.get(id).ok_or("Unknown target")?;
            if !matches!(a.path, TargetPath::Clear | TargetPath::Obscured) {
                return Err("Target line of effect blocked".into());
            }
            if animate {
                if !a.dead || a.body != TargetBody::Living || !r.intact_remains {
                    return Err(
                        "Animation requires intact, anatomically suitable non-undead remains"
                            .into(),
                    );
                }
                if crate::targeting::distance(&origin, a) > origin.touch_reach_feet {
                    return Err("Corpse is outside touch reach".into());
                }
                let racial = *r
                    .racial_hit_dice
                    .get(id)
                    .ok_or("Supply racial HD, excluding class levels, for each corpse")?;
                let hd = racial.max(1) * if r.zombie { 2 } else { 1 };
                if hd > 20 {
                    return Err(
                        "Animate Dead cannot create a skeleton or zombie above 20 HD".into(),
                    );
                }
                new_hd.insert(id.clone(), hd);
                total += hd;
            } else {
                if a.body != TargetBody::Undead || a.dead {
                    return Err("Control Undead requires active undead".into());
                }
                if crate::targeting::distance(&origin, a) > 25 + 5 * (cl / 2) {
                    return Err("Target outside Close range".into());
                }
                for other in &r.targets {
                    let b = s.scene.actors.get(other).ok_or("Unknown target")?;
                    if crate::targeting::distance(a, b) > 30 {
                        return Err(
                            "Control Undead targets must be within 30 feet of each other".into(),
                        );
                    }
                }
                total += s
                    .scene
                    .encounter
                    .combat
                    .get(id)
                    .ok_or("Record target HD")?
                    .hit_dice;
            }
        }
        if animate {
            let create_cap = 2 * cl * if r.desecrated_altar { 2 } else { 1 };
            if total > create_cap {
                return Err(format!("Creation budget exceeded: {total}/{create_cap} HD"));
            }
            let cost = total.checked_mul(25).ok_or("Material cost overflow")?;
            if r.onyx_gp < cost {
                return Err(format!("Provide {cost} gp of black onyx"));
            }
            for id in &r.release {
                if !s.divine.necromancy.animated.contains_key(id) {
                    return Err("Only previous Animate Dead subjects may be released here".into());
                }
                s.divine.necromancy.animated.remove(id);
            }
            let cap = match &mastery {
                Some(m) => u32::try_from(
                    *m.values
                        .get("animate_dead_control_hd")
                        .ok_or("Undead Mastery control cap unavailable")?,
                )
                .map_err(|_| "Negative control cap")?,
                None => 4 * cl,
            };
            let old: u32 = s
                .divine
                .necromancy
                .animated
                .values()
                .map(|b| b.hit_dice)
                .sum();
            if old + total > cap {
                return Err(format!(
                    "Select previous subjects to release: control {}/{cap} HD",
                    old + total
                ));
            }
            for (id, hd) in new_hd {
                let rolled = *r
                    .hp_totals
                    .get(&id)
                    .filter(|n| **n >= hd && **n <= 12 * hd)
                    .ok_or("Supply a valid d12 HP total for each new undead")?;
                let a = s
                    .divine
                    .necromancy
                    .actors
                    .get_mut(&id)
                    .ok_or("Record corpse ability scores first")?;
                a.scores.remove("CON");
                a.scores.insert("INT".into(), 0);
                a.scores.insert("WIS".into(), 10);
                a.scores.insert("CHA".into(), 1);
                if r.zombie {
                    *a.scores.get_mut("STR").ok_or("STR unavailable")? += 2;
                    let dex = a.scores.get_mut("DEX").ok_or("DEX unavailable")?;
                    *dex = (*dex - 2).max(1);
                } else {
                    *a.scores.get_mut("DEX").ok_or("DEX unavailable")? += 2;
                }
                if mastery.is_some() {
                    *a.scores.get_mut("STR").ok_or("STR unavailable")? += 4;
                    *a.scores.get_mut("DEX").ok_or("DEX unavailable")? += 4;
                }
                a.damage.clear();
                a.drain.clear();
                a.immune_disease = true;
                a.immune_drain = true;
                let maximum = i64::from(
                    rolled
                        + if mastery.is_some() { 2 * hd } else { 0 }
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
                let actor = s.scene.actors.get_mut(&id).ok_or("Unknown corpse actor")?;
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
                    .ok_or("Record corpse combat facts")?;
                c.hit_dice = hd;
                c.intelligence = 0;
                c.base_attack_bonus = (hd / 2) as i32;
                c.fear_immune = true;
                let dex = (*a.scores.get("DEX").ok_or("DEX unavailable")? - 10).div_euclid(2);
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
                    if mastery.is_some() {
                        "+4 STR/DEX enhancement and +2 HP/HD"
                    } else {
                        "not acquired"
                    }
                ));
            }
            s.divine.necromancy.onyx_spent_gp = s
                .divine
                .necromancy
                .onyx_spent_gp
                .checked_add(cost)
                .ok_or("Onyx ledger overflow")?;
            facts.push(format!(
                "Consumed black onyx worth {cost} gp; indefinite Animate Dead control pool"
            ));
        } else {
            let cha = (self.evaluate(d).stats.get("CHA").ok_or("CHA unavailable")? - 10)
                .div_euclid(2)
                .max(0) as u32;
            let cap = cl * (2 + if mastery.is_some() { cha } else { 0 });
            if total > cap {
                return Err(format!(
                    "Control Undead target budget {total}/{cap} HD exceeded"
                ));
            }
            for id in &r.targets {
                let defense = s
                    .scene
                    .defenses
                    .get(id)
                    .ok_or("Record undead saves and SR")?;
                if defense.spell_resistance > 0 && !preview.bypass_sr {
                    let roll = r
                        .penetration
                        .get(id)
                        .copied()
                        .filter(|n| (1..=20).contains(n))
                        .ok_or("Supply SR caster-level d20")?;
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
                    .ok_or("Supply Will d20 for every target")?;
                let bonus = defense.will
                    + save_delta(&s, id, "WIS")?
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
        }
        finish(s, facts)
    }
    pub fn order_undead(
        &self,
        d: &CharacterDraft,
        target: &str,
        order: &str,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if ["dazed", "fascinated", "panicked"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("The current condition prevents issuing an undead order".into());
        }
        if order.trim().is_empty() || order.len() > 1000 {
            return Err("Enter a short order".into());
        }
        let mut s = d.class_play.clone();
        let origin = s.scene.actors.get("self").ok_or("Register self")?;
        if origin.dead || origin.unconscious {
            return Err("Cannot issue orders while unable to act".into());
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
                return Err(
                    "Issuing this mental command while confused requires Act Normally".into(),
                );
            }
            let recipient = s
                .scene
                .actors
                .get(target)
                .ok_or("Register the commanded undead")?;
            if recipient.dead || recipient.body != TargetBody::Undead {
                return Err("The commanded recipient must be an active undead creature".into());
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
        .ok_or("No active control over this undead")?;
        if bond
            .expires
            .is_some_and(|until| until <= s.scene.encounter.seconds)
        {
            return Err("Control expired".into());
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
    ) -> Result<PlayResult, String> {
        if target == "self" {
            return Err("Self level loss is derived directly from advancement".into());
        }
        let mut s = d.class_play.clone();
        let old = s.scene.encounter.combat.get(target).ok_or("Record HD")?;
        if old.hit_dice != combat.hit_dice {
            return Err("Rebuilt HD must match the post-loss Hit Dice".into());
        }
        if ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .iter()
            .any(|k| scores.get(*k).is_none_or(|n| !(1..=100).contains(n)))
        {
            return Err("All six post-loss baseline abilities are required".into());
        }
        let a = s
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or("Missing affliction facts")?;
        if !a.needs_level_rebuild {
            return Err("Actor does not require a level rebuild".into());
        }
        a.scores = scores;
        a.needs_level_rebuild = false;
        s.scene.encounter.combat.insert(target.into(), combat);
        s.scene.defenses.insert(target.into(), defense);
        finish(s,vec![format!("{target}: post-loss ability scores, BAB, saves and combat facts rebuilt; actor available")])
    }
}

pub(crate) fn apply_timed_negative_levels(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    source: &str,
    target: &str,
    count: u32,
    seconds: u64,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    if count == 0 || count > 20 || seconds == 0 {
        return Err("Require bounded positive temporary negative levels and duration".into());
    }
    let hd = state
        .scene
        .encounter
        .combat
        .get(target)
        .ok_or("Record target Hit Dice before temporary energy drain")?
        .hit_dice;
    let expires = state
        .scene
        .encounter
        .seconds
        .checked_add(seconds)
        .ok_or("Temporary negative-level duration overflow")?;
    if !state.scene.health.contains_key(target) {
        return Err("Initialize target HP before temporary energy drain".into());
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
            if let Some(ledger) = state.combat.tactics.spelltheft_casters.get_mut(target) {
                use pcgen_core::spelltheft::SpellResources;
                let lost = match &mut ledger.resources {
                    SpellResources::Prepared { spells } => {
                        if let Some(level) = spells.values().map(|spell| spell.level).max() {
                            let choices = spells
                                .iter()
                                .filter(|(_, spell)| spell.level == level)
                                .map(|(key, _)| key.clone())
                                .collect::<Vec<_>>();
                            let selected=prepared_choices.next().or_else(||if choices.len()==1 {choices.first().cloned()} else {None}).ok_or("The drained caster must choose a highest-level prepared copy to lose")?;
                            if !choices.contains(&selected) {
                                return Err("Drain choice must identify a currently available highest-level prepared copy".into());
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
                            *slots
                                .get_mut(&level)
                                .ok_or("Highest spontaneous slot unavailable")? -= 1;
                            Some((level, None))
                        } else {
                            None
                        }
                    }
                };
                if let Some((level, prepared_copy)) = lost {
                    facts.push(format!("{target}: energy drain consumes highest available level {level} spell resource, prepared copy {prepared_copy:?}"));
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
            }
        }
        let lost_slot = if target == "self" {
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
            if let Some(highest) = candidates.iter().map(|candidate| candidate.0).max() {
                candidates.retain(|candidate| candidate.0 == highest);
                let selected = prepared_choices.next();
                let choice = if let Some(selected) = selected {
                    candidates.iter().find(|(_,slot,prepared)|prepared.as_deref().unwrap_or(slot).eq_ignore_ascii_case(&selected)).cloned().ok_or("Self drain choice must select a highest-available prepared spell or spontaneous class slot")?
                } else if candidates.len() == 1 {
                    candidates.remove(0)
                } else {
                    return Err("Choose self's highest-available spell resource before resolving energy drain".into());
                };
                let (level, slot, prepared) = choice;
                let (track, _) = slot
                    .rsplit_once('|')
                    .ok_or("Invalid lost spell slot identity")?;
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
                state.divine.necromancy.spell_loss_events.push(
                    pcgen_core::necromancy::EnergyDrainSpellLoss {
                        source: source.into(),
                        target: target.into(),
                        level,
                        prepared_copy: prepared,
                        seconds: state.scene.encounter.seconds,
                    },
                );
                Some(slot)
            } else {
                None
            }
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
        return Err(
            "Unused prepared-copy drain choices: submit only this drain event's required losses"
                .into(),
        );
    }
    if let Some(choices) = state.psionics.psionic_drain_choices.remove(target) {
        if !choices.resources.is_empty() {
            return Err("Unused psionic loss choices remain; submit only this drain event's required losses".into());
        }
    }
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or("Target HP unavailable")?;
    hp.current = hp
        .current
        .checked_sub(5 * i64::from(count))
        .ok_or("Energy-drain current HP overflow")?;
    hp.maximum = hp
        .maximum
        .checked_sub(5 * i64::from(count))
        .ok_or("Energy-drain maximum HP overflow")?;
    let current_hp = hp.current;
    let actor = state
        .scene
        .actors
        .get_mut(target)
        .ok_or("Register drain target")?;
    if actor.living() && current_hp < 0 {
        if !actor.unconscious {
            state
                .divine
                .necromancy
                .timed_level_unconscious
                .insert(target.into());
        }
        actor.unconscious = true;
        state
            .scene
            .health
            .get_mut(target)
            .ok_or("Target HP unavailable")?
            .stable = false;
        if current_hp <= -10 {
            actor.dead = true;
        }
    } else if !actor.living() && current_hp <= 0 {
        actor.dead = true;
        actor.unconscious = true;
    }
    if negative_levels(state, target) >= hd as i32 {
        let actor = state
            .scene
            .actors
            .get_mut(target)
            .ok_or("Register drain target")?;
        actor.dead = true;
        actor.unconscious = true;
    }
    facts.push(format!("{target}: {count} temporary negative levels until second {expires}; -5 current/maximum HP per level, native roll/effective-level penalties, no permanence save"));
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
) -> Result<usize, String> {
    crate::dragon_aura::refresh(state);
    let actor = state
        .scene
        .actors
        .get(target)
        .ok_or("Register restoration target")?;
    if actor.dead {
        return Err("Restoration cannot resurrect a dead target".into());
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
        .ok_or("Negative-level count overflow")?;
    if count == 0 {
        return Ok(0);
    }
    let restored = i64::try_from(count)
        .map_err(|_| "Negative-level count overflow")?
        .checked_mul(5)
        .ok_or("Restoration HP overflow")?;
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or("Initialize restoration target HP")?;
    hp.maximum = hp
        .maximum
        .checked_add(restored)
        .ok_or("Restoration HP overflow")?;
    hp.current = hp
        .current
        .checked_add(restored)
        .ok_or("Restoration HP overflow")?;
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
    facts.push(format!("{target}: Restoration removed {pending} pending-save and {timed} timed negative levels; restored {restored} current/maximum HP. Their roll/capacity penalties end; already expended spells and experience-level losses are not refunded."));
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
    ) -> Result<crate::class_play::PlayResult, String> {
        if !completed_restoration || source.trim().is_empty() || source.len() > 1000 {
            return Err(
                "Identify a completed Restoration or Greater Restoration and its source event"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        let mut facts=vec![format!("Completed restoration source: {source}. Costs, delivery and other spell components were resolved externally; this entry records only negative-level recovery.")];
        if restore_negative_levels(&mut state, target, &mut facts)? == 0 {
            return Err("No negative levels on this target".into());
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
    ) -> Result<crate::class_play::PlayResult, String> {
        if target == "self" {
            if choices.len() > 20
                || choices
                    .iter()
                    .any(|choice| choice.trim().is_empty() || choice.len() > 500)
            {
                return Err("Supply bounded ordered self spell-resource identities".into());
            }
            let mut state = d.class_play.clone();
            state
                .combat
                .tactics
                .drain_prepared_choices
                .insert(target.into(), choices);
            return crate::feature_resolution::finish(state,true,vec!["Self energy-drain choices queued: prepared class|spell or spontaneous class|level; highest availability is checked on resolution. Repeated identities may represent separate available copies.".into()]);
        }
        let ledger = d
            .class_play
            .combat
            .tactics
            .spelltheft_casters
            .get(target)
            .ok_or("Register the victim's external spell resources first")?;
        let pcgen_core::spelltheft::SpellResources::Prepared { spells } = &ledger.resources else {
            return Err(
                "Spontaneous drain loses highest available slots without prepared-copy choices"
                    .into(),
            );
        };
        if choices.len() > 20
            || choices.iter().any(|key| !spells.contains_key(key))
            || choices
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != choices.len()
        {
            return Err("Supply up to twenty distinct currently prepared copy identities".into());
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .drain_prepared_choices
            .insert(target.into(), choices);
        crate::feature_resolution::finish(state,true,vec!["Victim's prepared-copy loss choices recorded in order for its next timed energy-drain event; highest available level is checked when each loss resolves".into()])
    }
}

impl Engine {
    /// Knowledge synergy changes the turning check, never turning damage or level.
    fn undead_turning_rank_synergy(&self, d: &CharacterDraft) -> Result<i32, String> {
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
    pub fn rebuking_command_capacity(&self, d: &CharacterDraft) -> Result<(u32, u32), String> {
        let used = d
            .class_play
            .divine
            .necromancy
            .commands
            .values()
            .try_fold(0u32, |sum, hd| {
                sum.checked_add(*hd)
                    .ok_or("Commanded-undead HD total overflow")
            })?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let capacity = snapshot
            .turning
            .filter(|turning| turning.mode == crate::TurningMode::Rebuke)
            .map_or(0, |turning| turning.level);
        Ok((used, capacity))
    }
}

fn require_undead_turning_focus(d: &CharacterDraft) -> Result<(), String> {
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
        return Err("Present an actual holy or unholy symbol for this current undead-turning attempt; record its current physical presentation and source first".into());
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
    ) -> Result<PlayResult, String> {
        if !actual
            || symbol.trim().is_empty()
            || symbol.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Identify the actual divine symbol and source-confirmed current presentation or loss of access".into());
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
        finish(state,vec![format!("Divine symbol {symbol}: presented {presented} at current second. This records actual physical access and presentation as part of the upcoming action; no separate action, item ownership, turning use or effect granted. Source: {source}")])
    }
    pub fn require_turning_focus_history_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.divine.turning_focus_events
            != after.class_play.divine.turning_focus_events
        {
            return Err(
                "Use actual divine-symbol presentation events rather than rewriting their history"
                    .into(),
            );
        }
        Ok(())
    }
}
