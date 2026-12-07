use super::helpers::{finish, require_actor, save_delta};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, necromancy::*};
use std::collections::BTreeMap;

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
            crate::reactive_actions::spend_standard_action(&mut s, &d.encounter_ledger)?;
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
