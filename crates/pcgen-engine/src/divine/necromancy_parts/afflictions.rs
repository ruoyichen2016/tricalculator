use super::helpers::{
    conditional_save, damage, finish, fort, score, DiseaseDamageContext, FortitudeCheck, DAY,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, necromancy::*};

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
}
