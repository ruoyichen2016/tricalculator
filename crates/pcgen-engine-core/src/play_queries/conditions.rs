//! Read-only `ClassPlay` / `CharacterDraft` queries (conditions).

pub mod bard {

    pub fn fascinate_participants_eligible(
        state: &pcgen_core::class_play::ClassPlay,
        target: &str,
    ) -> bool {
        crate::play_queries::monk_actions::require_same_plane(state, "self", target).is_ok()
            && !crate::play_queries::combat::condition(state, "self", "unconscious")
            && !crate::play_queries::combat::condition(state, target, "unconscious")
            && state
                .scene
                .actors
                .get("self")
                .zip(state.scene.actors.get(target))
                .is_some_and(|(bard, listener)| {
                    target != "self"
                        && !bard.dead
                        && !bard.unconscious
                        && !listener.dead
                        && !listener.unconscious
                        && crate::play_queries::targeting::distance(bard, listener) <= 90
                        && listener.path == pcgen_core::class_play::TargetPath::Clear
                })
            && !["deaf", "deafened"]
                .iter()
                .any(|name| crate::play_queries::combat::condition(state, target, name))
            && !crate::play_queries::combat::condition(state, target, "blinded")
            && !crate::play_queries::combat::condition(state, "self", "blinded")
            && !crate::play_queries::combat::immune(
                state,
                target,
                pcgen_core::class_play::BodyImmunity::MindAffecting,
            )
    }
}

pub mod bard_greatness {

    use pcgen_core::class_play::{BodyImmunity, ClassPlay};

    pub fn active(state: &ClassPlay, target: &str) -> bool {
        !crate::play_queries::combat::immune(state, target, BodyImmunity::MindAffecting)
            && state.bard.greatness.iter().any(|p| {
                p.listeners.get(target).is_some_and(|until| {
                    until.map_or(p.performing, |n| n > state.scene.encounter.seconds)
                })
            })
    }
}

pub mod class_actions {
    use crate::CharacterDraft;

    pub fn devoted_dazed(state: &pcgen_core::class_play::ClassPlay, target: &str) -> bool {
        state
            .martial_stealth
            .devoted_inquisitor_dazes
            .iter()
            .any(|effect| {
                effect.target == target
                    && effect.ended.is_none()
                    && state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_none_or(|turn| turn.turn < effect.ends_on_turn)
            })
    }

    impl crate::Engine {
        pub fn selected_class_pair_feat(&self, d: &CharacterDraft, name: &str) -> bool {
            let Some(entity) = self.pack().entities.iter().find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case(name)
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            }) else {
                return false;
            };
            let mut state = self.apply_effects(d);
            if !crate::play_queries::paladin::standing_allows(d) {
                state.active_abilities.retain(|key| {
                    !key.trim()
                        .to_ascii_lowercase()
                        .replace(' ', "_")
                        .starts_with("paladin_~_")
                });
            }
            entity
                .requirements
                .iter()
                .all(|predicate| crate::effects::predicate_holds(Some(predicate), d, &state))
        }
    }
}

pub mod combat {
    use crate::CharacterDraft;
    use pcgen_core::{class_play::*, combat::*};

    pub fn immune(s: &ClassPlay, target: &str, kind: BodyImmunity) -> bool {
        if kind == BodyImmunity::CriticalHits
            && target == "self"
            && crate::play_queries::spirit_form::active(s)
        {
            return true;
        }
        s.scene.actors.get(target).is_some_and(|a| {
            a.body.immunities().contains(&kind)
                || a.body == TargetBody::Construct
                || matches!(kind, BodyImmunity::CriticalHits)
                    && (["elemental", "ooze", "plant", "undead"]
                        .iter()
                        .any(|creature_type| a.creature_type.eq_ignore_ascii_case(creature_type))
                        || a.creature_type.eq_ignore_ascii_case("construct")
                            && a.body != TargetBody::LivingConstruct)
        }) || s
            .combat
            .combat_state
            .immunities
            .get(target)
            .is_some_and(|a| a.contains(&kind))
    }

    pub fn condition(s: &ClassPlay, target: &str, name: &str) -> bool {
        if crate::play_queries::sensory_ambush::condition(s, target, name) {
            return true;
        }
        if matches!(name, "grappling" | "grappled" | "pinned")
            && crate::play_queries::spirit_form::incorporeal(s, target)
        {
            return false;
        }
        if matches!(name, "shaken" | "frightened" | "panicked") {
            return crate::play_queries::fear::effective_severity(s, target)
                == match name {
                    "shaken" => 1,
                    "frightened" => 2,
                    _ => 3,
                };
        }
        if matches!(name, "unconscious" | "helpless" | "staggered")
            && s.scene.nonlethal_wounds.get(target).is_some_and(|wounds| {
                wounds.amount > 0
                    && s.scene.health.get(target).is_some_and(|hp| {
                        if name == "staggered" {
                            i64::from(wounds.amount) == hp.current
                        } else {
                            i64::from(wounds.amount) > hp.current
                        }
                    })
            })
        {
            return true;
        }
        if target == "self" && name == "invisible" && crate::play_queries::ninja_ghost::invisible(s)
        {
            return true;
        }
        if name == "dazed"
            && s.combat
                .tactics
                .dazed_until
                .get(target)
                .is_some_and(|until| *until > s.scene.encounter.seconds)
        {
            return true;
        }
        if name == "dazed" && crate::play_queries::class_actions::devoted_dazed(s, target) {
            return true;
        }
        if name == "stunned"
            && s.combat
                .tactics
                .stunned_until
                .get(target)
                .is_some_and(|until| *until > s.scene.encounter.seconds)
        {
            return true;
        }
        if name == "stunned" && crate::play_queries::monk_actions::stunning_fist_stunned(s, target)
        {
            return true;
        }
        if name == "fascinated"
            && s.bard.fascinate.as_ref().is_some_and(|p| {
                p.concentration_until > s.scene.encounter.seconds
                    && p.maximum_until > s.scene.encounter.seconds
                    && p.targets.iter().any(|id| id == target)
            })
            && crate::play_queries::bard::fascinate_participants_eligible(s, target)
        {
            return true;
        }

        s.scene
            .encounter
            .conditions
            .iter()
            .any(|c| c.target == target && c.name == name)
            || s.combat.combat_state.effects.values().any(|e| {
                e.target == target
                    && e.expires > s.scene.encounter.seconds
                    && crate::play_queries::animal_companion::shared_delivery_active(s, &e.casting)
                    && matches!(
                        (&e.condition, name),
                        (SpellCondition::Nauseated, "nauseated")
                            | (SpellCondition::Confused, "confused")
                            | (SpellCondition::Blinded, "blind" | "blinded")
                            | (SpellCondition::Fatigued, "fatigued")
                            | (SpellCondition::Paralyzed, "paralyzed")
                            | (SpellCondition::Panicked, "panicked")
                            | (SpellCondition::Sickened, "sickened")
                            | (SpellCondition::Shaken, "shaken")
                    )
            })
            || target == "self" && name == "fatigued" && s.scene.encounter.fatigued
    }

    pub fn blinded(state: &ClassPlay, target: &str) -> bool {
        condition(state, target, "blind") || condition(state, target, "blinded")
    }

    pub fn modified_score_for_character(
        d: &CharacterDraft,
        target: &str,
        key: &str,
        base: i32,
    ) -> i32 {
        modified_score_with_fatigue(
            &d.class_play,
            target,
            key,
            base,
            crate::play_queries::divine_mind::fatigue_severity(d, target),
        )
    }

    pub fn modified_score_with_fatigue(
        s: &ClassPlay,
        target: &str,
        key: &str,
        base: i32,
        fatigue: u8,
    ) -> i32 {
        if condition(s, target, "paralyzed") && ["STR", "DEX"].contains(&key) {
            return 0;
        }
        let mut n = base.saturating_add(crate::play_queries::physical_power::ability_bonus(
            s, target, key,
        ));
        if ["STR", "DEX"].contains(&key) {
            if fatigue == 2 {
                n -= 6;
            } else if fatigue == 1 {
                n -= 2;
            }
        }
        let mut penalty = 0;
        let mut floor = 0;
        for e in s.combat.combat_state.effects.values().filter(|e| {
            e.target == target
                && e.expires > s.scene.encounter.seconds
                && crate::play_queries::animal_companion::shared_delivery_active(s, &e.casting)
        }) {
            if let SpellCondition::AbilityPenalty {
                abilities,
                amount,
                floor: f,
            } = &e.condition
            {
                if abilities.iter().any(|a| a == key) {
                    penalty = penalty.max(*amount as i32);
                    floor = floor.max(*f);
                }
            }
        }
        if penalty > 0 {
            n = (n - penalty).max(floor.min(n));
        }
        if key == "STR" {
            let ray_penalty = s
                .combat
                .combat_state
                .effects
                .values()
                .filter(|effect| {
                    effect.target == target
                        && effect.expires > s.scene.encounter.seconds
                        && crate::play_queries::animal_companion::shared_delivery_active(
                            s,
                            &effect.casting,
                        )
                })
                .filter_map(|effect| {
                    if let SpellCondition::RayStrengthPenalty { amount } = effect.condition {
                        Some(amount)
                    } else {
                        None
                    }
                })
                .max()
                .unwrap_or(0);
            if ray_penalty > 0 {
                n = (n - ray_penalty as i32).max(1.min(n));
            }
        }
        if key == "DEX"
            && s.combat.combat_state.effects.values().any(|effect| {
                effect.target == target
                    && effect.expires > s.scene.encounter.seconds
                    && crate::play_queries::animal_companion::shared_delivery_active(
                        s,
                        &effect.casting,
                    )
                    && matches!(effect.condition, SpellCondition::HellrimeDexterity)
            })
        {
            // Hellrime copies do not stack with each other; unrelated penalties
            // remain independent and retain their own sources and durations.
            n -= 4;
        }
        n.max(0)
    }

    /// Core I class DR is native typed rule data. No equipment, load or alignment
    /// restriction applies to these retained class features.
    pub fn native_class_reductions(d: &CharacterDraft) -> Vec<PhysicalReduction> {
        let mut rules = vec![];
        let barbarian = d.level_in_class("Barbarian");
        if barbarian >= 7 {
            rules.push(PhysicalReduction {
                amount: 1 + (barbarian.min(20) - 7) / 3,
                bypass: vec![],
            });
        }
        if d.level_in_class("Monk") >= 20 {
            rules.push(PhysicalReduction {
                amount: 10,
                bypass: vec![vec![WeaponTrait::Magic]],
            });
        }
        if d.level_in_class("Spirit Shaman") >= 20 {
            rules.push(PhysicalReduction {
                amount: 5,
                bypass: vec![vec![WeaponTrait::ColdIron]],
            });
        }
        let warlock = d.level_in_class("Warlock");
        if warlock >= 3 && !d.class_play.combat.tactics.warlock_supernatural_suppressed {
            rules.push(PhysicalReduction {
                amount: 1
                    + crate::play_queries::warlock_skill_invocations::effective_invocation_level(d)
                        .min(20)
                        .saturating_sub(3)
                        / 4,
                bypass: vec![vec![WeaponTrait::ColdIron]],
            });
        }
        rules
    }
}

pub mod confusion_movement {

    pub fn running_denies_dex(state: &pcgen_core::class_play::ClassPlay, target: &str) -> bool {
        target == "self"
            && state
                .combat
                .tactics
                .running_defense
                .is_some_and(|(turn, retained)| {
                    !retained
                        && state
                            .combat
                            .tactics
                            .reactive_actions
                            .as_ref()
                            .is_some_and(|ledger| ledger.turn == turn)
                })
    }
}

pub mod fear {

    pub fn severity(name: &str) -> u32 {
        match name {
            "shaken" => 1,
            "frightened" => 2,
            "panicked" => 3,
            _ => 0,
        }
    }

    pub fn active_sources(
        state: &pcgen_core::class_play::ClassPlay,
        target: &str,
    ) -> std::collections::BTreeMap<String, u32> {
        let mut sources = std::collections::BTreeMap::<String, u32>::new();
        for effect in state.scene.encounter.conditions.iter().filter(|effect| {
            effect.target == target
                && severity(&effect.name) > 0
                && effect.remaining_seconds != Some(0)
        }) {
            let entry = sources
                .entry(format!("condition:{}", effect.source))
                .or_default();
            *entry = (*entry).max(severity(&effect.name));
        }
        for effect in state.combat.combat_state.effects.values().filter(|effect| {
            effect.target == target
                && effect.expires > state.scene.encounter.seconds
                && crate::play_queries::animal_companion::shared_delivery_active(
                    state,
                    &effect.casting,
                )
        }) {
            let rank = match effect.condition {
                pcgen_core::combat::SpellCondition::Shaken => 1,
                pcgen_core::combat::SpellCondition::Panicked => 3,
                _ => 0,
            };
            if rank == 0 {
                continue;
            }
            let source = state
                .scene
                .cast_effects
                .get(&effect.casting)
                .map(|cast| {
                    format!(
                        "spell:{}:{}",
                        cast.caster_actor.as_deref().unwrap_or("self"),
                        cast.spell.to_ascii_lowercase()
                    )
                })
                .unwrap_or_else(|| format!("spell:{}", effect.casting));
            let entry = sources.entry(source).or_default();
            *entry = (*entry).max(rank);
        }
        sources
    }

    pub fn effective_severity(state: &pcgen_core::class_play::ClassPlay, target: &str) -> u32 {
        let sources = active_sources(state, target);
        let base = sources.values().copied().max().unwrap_or(0);
        state
            .scene
            .fear_escalations
            .get(target)
            .filter(|record| {
                record
                    .sources
                    .iter()
                    .any(|source| sources.contains_key(source))
            })
            .map_or(base, |record| base.max(record.severity))
    }
}

pub mod feature_resolution {
    use crate::CharacterDraft;

    use std::collections::BTreeMap;

    /// One ability-score input path for formula bindings and derived snapshots.
    pub fn encounter_stats(d: &CharacterDraft) -> BTreeMap<String, i32> {
        let mut stats = encounter_base_stats(d);
        for (key, n) in &mut stats {
            *n = crate::play_queries::combat::modified_score_for_character(d, "self", key, *n);
        }
        stats
    }

    pub fn encounter_base_stats(d: &CharacterDraft) -> BTreeMap<String, i32> {
        let mut stats = d.stats.clone();
        for key in ["STR", "DEX", "CON"] {
            if let Some(value) = stats.get_mut(key) {
                *value = (*value - d.class_play.scene.aging.physical_penalty).max(1);
            }
        }
        for key in ["INT", "WIS", "CHA"] {
            if let Some(value) = stats.get_mut(key) {
                *value += d.class_play.scene.aging.mental_bonus;
            }
        }

        if let Some(physical) = crate::play_queries::druid_actions::active_shape(d)
            .and_then(|shape| shape.form.physical.as_ref())
        {
            stats.insert("STR".into(), physical.strength);
            stats.insert("DEX".into(), physical.dexterity);
            stats.insert("CON".into(), physical.constitution);
        }
        if let Some(rage) = &d.class_play.scene.encounter.rage {
            for key in ["STR", "CON"] {
                if let Some(n) = stats.get_mut(key) {
                    *n += rage.ability_bonus;
                }
            }
        }
        if let Some(a) = d.class_play.divine.necromancy.actors.get("self") {
            for (key, n) in &mut stats {
                *n = (*n
                    - a.damage.get(key).copied().unwrap_or(0) as i32
                    - a.drain.get(key).copied().unwrap_or(0) as i32)
                    .max(0);
            }
        }
        stats
    }
}

pub mod monk_actions {

    pub fn stunning_fist_stunned(state: &pcgen_core::class_play::ClassPlay, target: &str) -> bool {
        state
            .martial_stealth
            .stunning_fist_stuns
            .iter()
            .chain(state.psionics.lurk_stuns.iter())
            .any(|stun| {
                stun.target == target
                    && stun.ended.is_none()
                    && state
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_none_or(|turn| turn.turn < stun.ends_on_turn)
            })
    }

    pub fn actor_plane(
        state: &pcgen_core::class_play::ClassPlay,
        target: &str,
    ) -> pcgen_core::class_play::EncounterPlane {
        // Retain the ethereal return pending state until open-space/shunting resolution.
        if target == "self"
            && state
                .combat
                .tactics
                .ninja_ghost_effect
                .as_ref()
                .is_some_and(|effect| {
                    effect.mode != pcgen_core::tactics::NinjaGhostMode::InvisibleStep
                })
        {
            return pcgen_core::class_play::EncounterPlane::Ethereal;
        }
        if target == "self"
            && state
                .martial_stealth
                .empty_body
                .as_ref()
                .is_some_and(|effect| effect.expires > state.scene.encounter.seconds)
        {
            pcgen_core::class_play::EncounterPlane::Ethereal
        } else {
            state
                .scene
                .actor_planes
                .get(target)
                .copied()
                .unwrap_or(pcgen_core::class_play::EncounterPlane::Material)
        }
    }

    pub fn require_same_plane(
        state: &pcgen_core::class_play::ClassPlay,
        source: &str,
        target: &str,
    ) -> crate::EngineResult<()> {
        if actor_plane(state, source) != actor_plane(state, target) {
            Err(crate::EngineError::rule_failure(
                "Ordinary physical interaction cannot cross between Material and Ethereal planes",
            ))
        } else {
            Ok(())
        }
    }
}

pub mod native_charge {

    use pcgen_core::class_play::ClassPlay;

    pub fn active(state: &ClassPlay) -> bool {
        state.combat.tactics.native_charge_turn.is_some_and(|turn| {
            state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|ledger| ledger.turn == turn)
        })
    }
}

pub mod necromancy {

    use pcgen_core::class_play::*;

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
}

pub mod ninja_ghost {

    use pcgen_core::class_play::ClassPlay;
    use pcgen_core::tactics::NinjaGhostMode;

    pub fn invisible(state: &ClassPlay) -> bool {
        (!state.combat.tactics.ninja_ki_suppressed
            && state
                .combat
                .tactics
                .ninja_ghost_effect
                .as_ref()
                .is_some_and(|effect| {
                    effect.expires > state.scene.encounter.seconds
                        && effect.mode == NinjaGhostMode::InvisibleStep
                }))
            || crate::play_queries::warlock_skill_invocations::walk_unseen_active(state)
    }
}

pub mod painful_strike {

    use pcgen_core::class_play::ClassPlay;

    pub fn active(state: &ClassPlay, target: &str) -> bool {
        state
            .martial_stealth
            .painful_strike_effects
            .iter()
            .any(|effect| {
                effect.target == target
                    && effect.started <= state.scene.encounter.seconds
                    && effect.expires > state.scene.encounter.seconds
            })
    }

    /// This is not sickened: it has no save, damage or other sickened penalty.
    /// Multiple applications supply one -2 penalty with independent expirations.
    pub fn penalty(state: &ClassPlay, target: &str) -> i32 {
        if active(state, target) {
            2
        } else {
            0
        }
    }
}

pub mod physical_power {

    use pcgen_core::{class_play::ClassPlay, magic::PhysicalPowerBoost};

    pub fn current(state: &ClassPlay, effect: &PhysicalPowerBoost) -> bool {
        effect.ended.is_none()
            && effect.started <= state.scene.encounter.seconds
            && effect.expires > state.scene.encounter.seconds
            && state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| turn.turn < effect.expires_before_turn)
    }

    /// Repeated uses of the same granted ability never add twice to one score.
    /// Spending focus is the activation cost, not a maintenance condition.
    pub fn ability_bonus(state: &ClassPlay, target: &str, key: &str) -> i32 {
        if target == "self"
            && state
                .psionics
                .physical_power_boosts
                .iter()
                .any(|effect| effect.ability.key() == key && current(state, effect))
        {
            2
        } else {
            0
        }
    }
}

pub mod sensory_ambush {

    use pcgen_core::{class_play::ClassPlay, sensory_ambush::*};

    pub fn live(effect: &SensoryAmbushEffect, now: u64) -> bool {
        effect.started <= now
            && effect.expires > now
            && effect.ended.is_none()
            && effect.save.as_ref().is_none_or(|save| !save.passed)
    }

    pub fn condition(state: &ClassPlay, target: &str, name: &str) -> bool {
        let kind = match name {
            "dazzled" => SensoryAmbushKind::DazzlingStrike,
            "deaf" | "deafened" => SensoryAmbushKind::RingTheEar,
            _ => return false,
        };
        state
            .martial_stealth
            .sensory_ambush_effects
            .iter()
            .any(|effect| {
                effect.target == target
                    && effect.kind == kind
                    && live(effect, state.scene.encounter.seconds)
            })
    }
}

pub mod shield {

    use pcgen_core::{class_play::ClassPlay, combat::SpellCondition};

    pub fn active(state: &ClassPlay, target: &str) -> bool {
        state.combat.combat_state.effects.values().any(|effect| {
            effect.target == target
                && effect.expires > state.scene.encounter.seconds
                && crate::play_queries::animal_companion::shared_delivery_active(
                    state,
                    &effect.casting,
                )
                && matches!(effect.condition, SpellCondition::Shield)
        })
    }
}

pub mod spirit_form {

    use pcgen_core::class_play::ClassPlay;

    pub fn active(state: &ClassPlay) -> bool {
        state.spirit.spirit_forms.last().is_some_and(|form| {
            form.ended.is_none() && !form.suppressed && form.expires > state.scene.encounter.seconds
        })
    }

    pub fn incorporeal(state: &ClassPlay, target: &str) -> bool {
        target == "self" && active(state)
            || state.scene.actor_subtypes.get(target).is_some_and(|types| {
                types
                    .iter()
                    .any(|kind| kind.eq_ignore_ascii_case("incorporeal"))
            })
    }
}

pub mod targeting {

    use pcgen_core::class_play::*;

    pub fn distance(a: &SceneActor, b: &SceneActor) -> u32 {
        let axis = |x: i32, w: u32, y: i32, v: u32| {
            let (x, y) = (i64::from(x), i64::from(y));
            (y - (x + i64::from(w) - 1))
                .max(x - (y + i64::from(v) - 1))
                .max(0) as u32
        };
        let dx = axis(a.x, a.space, b.x, b.space);
        let dy = axis(a.y, a.space, b.y, b.space);
        (dx.max(dy) + dx.min(dy) / 2) * 5
    }
}
