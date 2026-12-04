//! Explicit synchronization of native companion growth into scene base facts.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::class_play::{CombatFacts, HitPoints, SpellDefenses};
impl Engine {
    /// Replace scene base statistics, retaining current wounds and afflictions.
    /// Temporary modifiers should remain separate from these recorded base facts.
    pub fn synchronize_animal_companion(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let selection = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .ok_or("No active animal companion")?;
        let target = selection
            .actor_id
            .as_deref()
            .ok_or("Bind the companion to a scene actor")?;
        if target == "self" {
            return Err("Companion actor cannot be self".into());
        }
        let stats = self
            .animal_companion_statistics(d, selection)?
            .ok_or("Record the companion base profile first")?;
        let base = selection
            .base_profile
            .as_ref()
            .ok_or("Record the companion base profile first")?;
        for (_, choice) in base.feat_acquisitions.range(..=stats.total_hit_dice) {
            if ![
                "Toughness",
                "Great Fortitude",
                "Lightning Reflexes",
                "Iron Will",
            ]
            .iter()
            .any(|name| self.companion_feat_matches(&choice.feat_id, name))
            {
                return Err(format!(
                    "Companion scene synchronization does not yet implement the acquired feat {}",
                    choice.feat_id
                ));
            }
        }
        if stats.unassigned_ability_increases > 0
            || stats.unallocated_skill_points > 0
            || stats.unassigned_feat_slots > 0
        {
            return Err("Allocate acquired companion ability, skill and feat choices before scene synchronization".into());
        }
        let armor_class = stats.armor_class.ok_or("Record sourced base normal AC")?;
        let touch_ac = stats
            .touch_armor_class
            .ok_or("Record sourced base touch AC")?;
        if !d.class_play.combat.tactics.actors.contains_key(target) {
            return Err(
                "Record companion tactical defense facts before synchronizing normal AC".into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Companion actor is unavailable")?;
        if actor.dead || !actor.creature_type.eq_ignore_ascii_case("animal") {
            return Err("Synchronize a living Animal scene actor; this operation cannot resurrect a companion".into());
        }
        if crate::necromancy::negative_levels(&d.class_play, target) > 0
            || d.class_play
                .divine
                .necromancy
                .actors
                .get(target)
                .is_some_and(|actor| actor.needs_level_rebuild || actor.permanent_levels_lost > 0)
        {
            return Err("Resolve the companion's level loss before synchronizing growth".into());
        }
        let mut state = d.class_play.clone();
        let afflicted = state
            .divine
            .necromancy
            .actors
            .entry(target.into())
            .or_default();
        afflicted.scores = stats.scores.clone();
        let base_con = stats.scores["CON"];
        let constitution = (i64::from(base_con)
            - i64::from(afflicted.damage.get("CON").copied().unwrap_or(0))
            - i64::from(afflicted.drain.get("CON").copied().unwrap_or(0)))
        .max(0) as i32;
        let delta = (constitution - 10).div_euclid(2) - (base_con - 10).div_euclid(2);
        let maximum = (stats.hit_points + i64::from(delta) * i64::from(stats.total_hit_dice))
            .max(i64::from(stats.total_hit_dice));
        afflicted.constitution_hp_loss = stats.hit_points - maximum;
        let hp = state
            .scene
            .health
            .entry(target.into())
            .or_insert(HitPoints {
                maximum,
                current: maximum,
                temporary: 0,
                stable: false,
            });
        let wounds = (hp.maximum - hp.current).max(0);
        hp.maximum = maximum;
        hp.current = maximum.checked_sub(wounds).ok_or("Companion HP overflow")?;
        let current = hp.current;
        let scene = state
            .scene
            .actors
            .get_mut(target)
            .ok_or("Companion actor unavailable")?;
        if constitution == 0 || current <= -10 {
            scene.dead = true;
            scene.unconscious = true;
        } else if current < 0 {
            scene.unconscious = true;
        }
        let resistance = state
            .scene
            .defenses
            .get(target)
            .map_or(0, |defense| defense.spell_resistance);
        state.scene.defenses.insert(
            target.into(),
            SpellDefenses {
                fortitude: stats.fortitude,
                reflex: stats.reflex,
                will: stats.will,
                spell_resistance: resistance,
            },
        );
        let combat = state
            .scene
            .encounter
            .combat
            .entry(target.into())
            .or_insert(CombatFacts {
                fear_immune: false,
                touch_ac,
                hit_dice: stats.total_hit_dice,
                intelligence: stats.scores["INT"] as u32,
                sense_motive: 0,
                base_attack_bonus: stats.base_attack_bonus,
            });
        combat.touch_ac = touch_ac;
        combat.hit_dice = stats.total_hit_dice;
        combat.intelligence = stats.scores["INT"] as u32;
        combat.base_attack_bonus = stats.base_attack_bonus;
        if let Some(tactics) = state.combat.tactics.actors.get_mut(target) {
            tactics.armor_class = armor_class;
        }
        state.scene.protections.entry(target.into()).or_default();
        crate::feature_resolution::finish(state,true,vec![format!(
            "Companion {target}: synchronized HD {}, BAB {}, saves, base ability scores and AC. HP {current}/{maximum}; {wounds} damage and existing temporary HP retained. Existing unconsciousness is not cleared automatically.",stats.total_hit_dice,stats.base_attack_bonus)])
    }
}
