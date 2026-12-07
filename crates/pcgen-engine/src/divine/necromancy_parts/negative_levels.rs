use super::helpers::{
    conditional_save, finish, fort, score, FortitudeCheck, NegativeLevelResolution, DAY,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::class_play::*;
use std::collections::BTreeMap;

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
            return Err(EngineError::needs_ruling(
                "Permanent level loss in simultaneous multi-lane (gestalt) advancement requires an explicit table ruling on lane history; single-class progression cannot infer it",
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
