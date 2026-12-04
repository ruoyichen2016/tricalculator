//! Complete Warrior pp.11-12: native base-class defensive and critical features.
use crate::CharacterDraft;

pub(crate) fn lightly_equipped(
    d: &CharacterDraft,
    equipment: &[pcgen_core::EquipmentDefinition],
) -> bool {
    use pcgen_core::movement::{ArmorWeight, LoadCategory};
    let Some(context) = &d.class_play.combat.land_movement else {
        return false;
    };
    if context.load != LoadCategory::Light {
        return false;
    }
    if let Some(armor) = context.effective_armor_override {
        return matches!(armor, ArmorWeight::None | ArmorWeight::Light);
    }
    !equipment.iter().any(|item| {
        item.type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Armor"))
            && !item
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Shield"))
            && !item.location.as_deref().is_some_and(|location| {
                location.eq_ignore_ascii_case("Carried")
                    || location.eq_ignore_ascii_case("Not Carried")
            })
            && item
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Medium") || tag.eq_ignore_ascii_case("Heavy"))
    })
}

pub(crate) fn grace(d: &CharacterDraft, equipment: &[pcgen_core::EquipmentDefinition]) -> i32 {
    let level = d.level_in_class("Swashbuckler");
    if level < 2 || !lightly_equipped(d, equipment) {
        return 0;
    }
    let effective = level
        .saturating_sub(crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32);
    match effective {
        0..=10 => 1,
        11..=19 => 2,
        _ => 3,
    }
}

pub(crate) fn insightful_strike(
    d: &CharacterDraft,
    snapshot: &crate::CharacterSnapshot,
    weapon: &pcgen_core::EquipmentDefinition,
    natural: bool,
    target: &str,
) -> Result<i32, String> {
    if d.level_in_class("Swashbuckler") < 3 || !lightly_equipped(d, &snapshot.equipment) {
        return Ok(0);
    }
    let finesse = crate::weapon_finesse::eligible(weapon, natural);
    if !finesse {
        return Ok(0);
    }
    d.class_play
        .scene
        .actors
        .get(target)
        .ok_or("Register the Insightful Strike target")?;
    if crate::combat::precision_damage_immune(&d.class_play, target) {
        return Ok(0);
    }
    Ok((snapshot
        .stats
        .get("INT")
        .ok_or("Intelligence unavailable for Insightful Strike")?
        - 10)
        .div_euclid(2)
        .max(0))
}

pub(crate) fn acrobatic_mastery(d: &CharacterDraft, skill: &str) -> bool {
    d.level_in_class("Swashbuckler") >= 13
        && ["Jump", "Tumble"]
            .iter()
            .any(|name| skill.eq_ignore_ascii_case(name))
}

fn require_flankable(d: &CharacterDraft, target: &str) -> Result<(), String> {
    let actor = d
        .class_play
        .scene
        .actors
        .get(target)
        .ok_or("Register the flanked creature")?;
    if ["elemental", "ooze"]
        .iter()
        .any(|kind| actor.creature_type.eq_ignore_ascii_case(kind))
    {
        return Err("Elementals and oozes cannot be flanked; Improved Flanking and Phantom Threat do not remove that type trait".into());
    }
    Ok(())
}
pub(crate) fn melee_flank_delta(d: &CharacterDraft, target: &str) -> Result<i32, String> {
    let Some(flank) = d
        .class_play
        .combat
        .tactics
        .next_melee_flank
        .as_ref()
        .filter(|flank| flank.target == target)
    else {
        return Ok(0);
    };
    require_flankable(d, target)?;
    if let Some(key) = &flank.phantom_threat_effect {
        if !d
            .class_play
            .combat
            .combat_state
            .effects
            .get(key)
            .is_some_and(|effect| {
                effect.target == target
                    && effect.expires > d.class_play.scene.encounter.seconds
                    && matches!(
                        effect.condition,
                        pcgen_core::combat::SpellCondition::PhantomThreat
                    )
                    && crate::animal_companion::shared_delivery_active(
                        &d.class_play,
                        &effect.casting,
                    )
            })
        {
            return Err("The bound Phantom Threat expired, was dispelled or is suppressed; clear and record a current qualifying flank".into());
        }
    }
    let origin = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or("Register self")?;
    let victim = d
        .class_play
        .scene
        .actors
        .get(target)
        .ok_or("Register the flanked target")?;
    if flank.seconds != d.class_play.scene.encounter.seconds
        || (origin.x, origin.y) != (flank.origin_x, flank.origin_y)
        || (victim.x, victim.y) != (flank.target_x, flank.target_y)
        || origin.touch_reach_feet == 0
        || origin.space != flank.origin_space
        || victim.space != flank.target_space
        || origin.touch_reach_feet != flank.reach_feet
        || crate::monk_actions::actor_plane(&d.class_play, "self") != flank.plane
        || crate::monk_actions::actor_plane(&d.class_play, target) != flank.plane
    {
        return Err("Flanking facts are stale after time, position or reach changes; clear and record the current flank".into());
    }
    let bonus = if d.level_in_class("Swashbuckler") >= 8 {
        4
    } else {
        2
    };
    Ok(bonus.max(flank.included_bonus) as i32 - flank.included_bonus as i32)
}

pub(crate) fn lucky_attack_roll(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    queued: Option<&pcgen_core::tactics::NativeLuckyAttack>,
    target: &str,
    phase: pcgen_core::tactics::LuckyAttackPhase,
    original: u32,
    bonus: i32,
    ac: i32,
    facts: &mut Vec<String>,
) -> Result<u32, String> {
    let Some(lucky) = queued.filter(|lucky| {
        lucky.target == target
            && lucky.phase == phase
            && lucky.seconds == state.scene.encounter.seconds
    }) else {
        return Ok(original);
    };
    if original == 20 || original != 1 && original as i64 + i64::from(bonus) >= i64::from(ac) {
        facts.push(format!(
            "Lucky {phase:?}: original roll succeeded; no reroll or daily expenditure"
        ));
        return Ok(original);
    }
    if !(1..=20).contains(&lucky.reroll) {
        return Err("Lucky requires a replacement d20".into());
    }
    spend_lucky(d, state)?;
    facts.push(format!("Lucky {phase:?}: failed d20 {original} replaced by {}; the new result is mandatory even if worse. One shared daily Lucky use spent.",lucky.reroll));
    Ok(lucky.reroll)
}

fn spend_lucky(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
) -> Result<(), String> {
    if d.level_in_class("Swashbuckler") < 11
        || state
            .scene
            .resources
            .daily
            .get("swashbuckler_lucky")
            .copied()
            .unwrap_or(0)
            >= 1
    {
        return Err("Lucky requires Swashbuckler 11 and its single unspent daily use across all check kinds".into());
    }
    state
        .scene
        .resources
        .daily
        .insert("swashbuckler_lucky".into(), 1);
    Ok(())
}

pub(crate) fn lucky_save_roll(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    casting: &str,
    save: pcgen_core::magic::SaveKind,
    original: u32,
    already_saved: bool,
    facts: &mut Vec<String>,
) -> Result<u32, String> {
    let matches = state
        .combat
        .tactics
        .next_lucky_save
        .as_ref()
        .is_some_and(|queued| {
            queued.source == casting
                && queued.save == save
                && queued.seconds == state.scene.encounter.seconds
        });
    if !matches {
        return Ok(original);
    }
    let queued = state
        .combat
        .tactics
        .next_lucky_save
        .take()
        .ok_or("Lucky save queue unavailable")?;
    if already_saved {
        facts.push("Lucky save: the original save already succeeded, including any Countersong substitution; no daily use spent".into());
        return Ok(original);
    }
    if !(1..=20).contains(&queued.reroll) {
        return Err("Lucky requires a replacement save d20".into());
    }
    spend_lucky(d, state)?;
    facts.push(format!("Lucky {save:?}: failed save d20 {original} replaced by {}; the new die is mandatory even if worse. One shared daily Lucky use spent.",queued.reroll));
    Ok(queued.reroll)
}

pub(crate) fn slippery_lucky_source(
    key: &str,
    retry: &pcgen_core::rogue::SlipperyMindRetry,
) -> String {
    format!("slippery:{key}:{}:{}", retry.casting, retry.due_seconds)
}

pub(crate) fn critical_abilities(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    critical: bool,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let level = d.level_in_class("Swashbuckler");
    if !critical
        || level < 14
        || crate::combat::immune(
            state,
            target,
            pcgen_core::class_play::BodyImmunity::CriticalHits,
        )
        || state
            .scene
            .actors
            .get(target)
            .is_none_or(|actor| actor.body == pcgen_core::class_play::TargetBody::Object)
    {
        return Ok(());
    }
    crate::ability_damage::apply(d, state, target, "STR", 2, facts)?;
    facts.push("Swashbuckler Weakening Critical: two Strength damage from the confirmed critical; no save and no multiplication by critical multiplier".into());
    if level >= 19 {
        crate::ability_damage::apply(d, state, target, "CON", 2, facts)?;
        facts.push("Swashbuckler Wounding Critical: two Constitution damage in addition to Weakening Critical; no save and no multiplication by critical multiplier".into());
    }
    Ok(())
}

/// One actual weaponlike-spell attack impact; later attached damage is not a hit.
pub(crate) fn spell_critical_abilities(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    casting: &str,
    target: &str,
    critical: bool,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    if !critical || d.level_in_class("Swashbuckler") < 14 {
        return Ok(());
    }
    let event = state
        .scene
        .cast_effects
        .get(casting)
        .ok_or("Critical spell event unavailable")?;
    let key = if event.requires_touch {
        format!("touch-{}:{target}", event.contact_sequence)
    } else {
        format!("0:{target}")
    };
    let outcome = event
        .resolved
        .get(&key)
        .ok_or("Critical spell impact outcome unavailable")?;
    // Whole-spell interception/negation is distinct from an energy defense
    // reducing HP damage after the critical attack has actually connected.
    if outcome.resisted
        || matches!(
            outcome.effect.as_str(),
            "resisted" | "negated" | "absorbed" | "missed" | "incorporeal"
        )
        || outcome.effect == "immune"
            && !(event.energy.is_some() && event.hit_point_damage == Some(true))
    {
        facts.push("Swashbuckler critical riders not applied: the weaponlike spell was intercepted, resisted, negated or wholly ineligible.".into());
        return Ok(());
    }
    critical_abilities(d, state, target, true, facts)
}

pub(crate) fn slippery_mind(d: &CharacterDraft, abilities: &[String]) -> bool {
    d.level_in_class("Swashbuckler") >= 17
        || d.level_in_class("Lurk") >= 15
        || abilities
            .iter()
            .any(|id| id == "rogue_special_ability_~_slippery_mind")
}

impl crate::Engine {
    pub fn queue_swashbuckler_lucky_slippery(
        &self,
        d: &CharacterDraft,
        key: &str,
        reroll: u32,
    ) -> Result<crate::class_play::PlayResult, String> {
        let retry = d
            .class_play
            .martial_stealth
            .slippery_mind
            .get(key)
            .ok_or("Unknown Slippery Mind retry")?;
        if d.level_in_class("Swashbuckler") < 11
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
            || !(1..=20).contains(&reroll)
            || retry.resolved
            || d.class_play.scene.encounter.seconds != retry.due_seconds
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.dead)
            || !d
                .class_play
                .combat
                .combat_state
                .effects
                .values()
                .any(|effect| {
                    effect.casting == retry.casting
                        && effect.target == "self"
                        && effect.expires > d.class_play.scene.encounter.seconds
                })
        {
            return Err("Queue Lucky for a due, unresolved Slippery Mind save with a surviving self, an ongoing source and one unspent daily use".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = Some(pcgen_core::tactics::NativeLuckySave {
            source: slippery_lucky_source(key, retry),
            save: retry.save,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Conditional Lucky replacement {reroll} queued for Slippery Mind retry {key}. It can replace a failed retry roll, not create a second Slippery Mind chance.")])
    }
    pub fn queue_swashbuckler_lucky_poison(
        &self,
        d: &CharacterDraft,
        index: usize,
        secondary: bool,
        reroll: u32,
    ) -> Result<crate::class_play::PlayResult, String> {
        let exposure = d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .get(index)
            .ok_or("Unknown poison exposure")?;
        let progress = d
            .class_play
            .combat
            .tactics
            .poison_progress
            .get(&index)
            .cloned()
            .unwrap_or_default();
        if exposure.target != "self"
            || d.level_in_class("Swashbuckler") < 11
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
            || !(1..=20).contains(&reroll)
            || d.class_play.combat.tactics.next_lucky_save.is_some()
            || !secondary && progress.initial_resolved
            || secondary && (!progress.initial_resolved || progress.secondary_resolved)
        {
            return Err("Queue Lucky for an unresolved poison stage on self, with Swashbuckler 11 and an unspent shared daily use".into());
        }
        if secondary
            && d.class_play.scene.encounter.seconds
                < exposure
                    .seconds
                    .checked_add(60)
                    .ok_or("Poison stage time overflow")?
        {
            return Err("The secondary poison stage is not due yet".into());
        }
        let source = crate::poison_damage::lucky_source(index, exposure, secondary);
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = Some(pcgen_core::tactics::NativeLuckySave {
            source,
            save: pcgen_core::magic::SaveKind::Fortitude,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Conditional Lucky poison {} Fortitude replacement {reroll} queued for exposure {index} on self. Native poison immunity and the actual failed stage save still determine whether a use is spent.",if secondary {"secondary"} else {"initial"})])
    }
    pub fn queue_swashbuckler_lucky_save(
        &self,
        d: &CharacterDraft,
        casting: &str,
        save: pcgen_core::magic::SaveKind,
        reroll: u32,
    ) -> Result<crate::class_play::PlayResult, String> {
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or("Register the incoming casting before selecting its Lucky save")?;
        if d.level_in_class("Swashbuckler") < 11
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
            || !(1..=20).contains(&reroll)
            || save == pcgen_core::magic::SaveKind::None
            || !cast.defense.as_ref().is_some_and(|rule| rule.save == save)
            || cast.ended
            || cast.resolved.contains_key(&format!("{}:self", cast.round))
            || d.class_play.combat.tactics.next_lucky_save.is_some()
        {
            return Err("Queue one Lucky reroll for an unresolved native spell save with Swashbuckler 11 and one unspent shared daily use".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = Some(pcgen_core::tactics::NativeLuckySave {
            source: casting.into(),
            save,
            seconds: state.scene.encounter.seconds,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Conditional Lucky {save:?} replacement d20 {reroll} queued for self against {casting}. Only a failed actual matching spell save spends Lucky; SR, immunity, waived saves and other checks do not trigger it.")])
    }
    pub fn clear_swashbuckler_lucky_save(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_save = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Unused conditional Lucky save queue cleared".into()],
        )
    }
    pub fn resolve_swashbuckler_lucky_check(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::tactics::LuckyCheckRequest,
    ) -> Result<crate::class_play::PlayResult, String> {
        if r.event.trim().is_empty()
            || r.event.len() > 200
            || d.class_play
                .combat
                .tactics
                .swashbuckler_lucky_checks
                .contains_key(&r.event)
            || !(1..=20).contains(&r.original)
            || !(1..=20).contains(&r.reroll)
            || !(-10000..=10000).contains(&r.dc)
        {
            return Err(
                "Supply a new actual check identity, two d20 results and a bounded DC".into(),
            );
        }
        let (original_total, reroll_total) = match r.kind {
            pcgen_core::tactics::LuckyCheckKind::Skill => (
                self.skill_check_total(d, &r.subject, Some(r.original), true)?,
                self.skill_check_total(d, &r.subject, Some(r.reroll), true)?,
            ),
            pcgen_core::tactics::LuckyCheckKind::Ability => {
                let key = r.subject.trim().to_ascii_uppercase();
                if !["STR", "DEX", "CON", "INT", "WIS", "CHA"].contains(&key.as_str()) {
                    return Err("Choose one of the six ability abbreviations".into());
                }
                if key == "CON"
                    && d.class_play.scene.actors.get("self").is_some_and(|actor| {
                        matches!(
                            actor.body,
                            pcgen_core::class_play::TargetBody::Undead
                                | pcgen_core::class_play::TargetBody::Construct
                        )
                    })
                {
                    return Err("An absent Constitution score cannot be turned into a rolled check through Lucky".into());
                }
                let snapshot = self.evaluate(d);
                if !snapshot.is_available() {
                    return Err(snapshot.diagnostics.join("; "));
                }
                let score = *snapshot
                    .stats
                    .get(&key)
                    .ok_or("Ability score unavailable")?;
                if score <= 0 {
                    return Err(
                        "An absent or zero ability cannot use this ordinary rolled-check operation"
                            .into(),
                    );
                }
                let bonus = i64::from((score - 10).div_euclid(2))
                    - i64::from(crate::necromancy::negative_levels(&d.class_play, "self"))
                    - i64::from(crate::combat::ability_check_condition_penalty(
                        &d.class_play,
                        "self",
                    ));
                (i64::from(r.original) + bonus, i64::from(r.reroll) + bonus)
            }
        };
        if original_total >= i64::from(r.dc) {
            return Err("Lucky can replace only a failed original check".into());
        }
        let mut state = d.class_play.clone();
        spend_lucky(d, &mut state)?;
        let success = reroll_total >= i64::from(r.dc);
        state.combat.tactics.swashbuckler_lucky_checks.insert(
            r.event.clone(),
            pcgen_core::tactics::LuckyCheckResult {
                request: r.clone(),
                original_total,
                reroll_total,
                success,
                seconds: state.scene.encounter.seconds,
            },
        );
        crate::feature_resolution::finish(state,success,vec![format!("Lucky {:?} {}: original d20 {} total {original_total} failed DC {}; mandatory replacement d20 {} total {reroll_total}, success {success}. One shared daily Lucky use spent. Natural 1/20 do not automatically decide ordinary skill or ability checks. Apply the check's task consequences separately; an already committed task is not replayed.",r.kind,r.subject,r.original,r.dc,r.reroll)])
    }
    pub fn queue_swashbuckler_lucky_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
        phase: pcgen_core::tactics::LuckyAttackPhase,
        reroll: u32,
    ) -> Result<crate::class_play::PlayResult, String> {
        if d.level_in_class("Swashbuckler") < 11
            || d.class_play
                .scene
                .resources
                .daily
                .get("swashbuckler_lucky")
                .copied()
                .unwrap_or(0)
                >= 1
            || !(1..=20).contains(&reroll)
            || !d.class_play.scene.actors.contains_key(target)
            || d.class_play.combat.tactics.next_lucky_attack.is_some()
        {
            return Err("Queue one conditional Lucky reroll for a registered target with Swashbuckler 11 and an unspent daily use".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_attack = Some(pcgen_core::tactics::NativeLuckyAttack {
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            phase,
            reroll,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Lucky replacement d20 {reroll} queued for the next supported native weapon, touch or ray attack's {phase:?} roll against {target}, in this encounter second. It is used and charged only if the original roll fails; concealment is not an attack-roll failure.")])
    }
    pub fn clear_swashbuckler_lucky_attack(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.next_lucky_attack = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Pending conditional Lucky attack reroll cleared without spending a use".into()],
        )
    }
    pub fn queue_native_melee_flank(
        &self,
        d: &CharacterDraft,
        target: &str,
        qualifying_flank: bool,
        included_bonus: u32,
    ) -> Result<crate::class_play::PlayResult, String> {
        require_flankable(d, target)?;
        if !qualifying_flank
            || ![0, 2, 4].contains(&included_bonus)
            || target == "self"
            || d.class_play.combat.tactics.next_melee_flank.is_some()
        {
            return Err("Confirm a qualifying flank after threatening/opposite-side/anti-flanking rules, supply included flanking bonus 0, 2 or 4, and resolve/clear any earlier queue".into());
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let victim = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the flanked creature")?;
        if origin.dead
            || origin.unconscious
            || origin.touch_reach_feet == 0
            || victim.dead
            || victim.body == pcgen_core::class_play::TargetBody::Object
        {
            return Err(
                "Require a capable flanker with positive reach and another creature".into(),
            );
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        let mut state = d.class_play.clone();
        state.combat.tactics.next_melee_flank = Some(pcgen_core::tactics::NativeMeleeFlank {
            phantom_threat_effect: None,
            target: target.into(),
            seconds: state.scene.encounter.seconds,
            origin_x: origin.x,
            origin_y: origin.y,
            target_x: victim.x,
            target_y: victim.y,
            included_bonus,
            origin_space: origin.space,
            target_space: victim.space,
            reach_feet: origin.touch_reach_feet,
            plane: crate::monk_actions::actor_plane(&d.class_play, "self"),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Current qualifying flank against {target} queued for one native melee attack, including a miss; included flanking bonus {included_bonus}. Ordinary flank gives +2; Swashbuckler 8 Improved Flanking replaces it with +4 for self only. Partner geometry and anti-flanking defenses must already be resolved.")])
    }
    pub fn queue_phantom_threat_flank(
        &self,
        d: &CharacterDraft,
        target: &str,
        anti_flanking_resolved: bool,
        included_bonus: u32,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !anti_flanking_resolved {
            return Err("Resolve Improved Uncanny Dodge and other anti-flanking defenses before using Phantom Threat".into());
        }
        let key = d
            .class_play
            .combat
            .combat_state
            .effects
            .iter()
            .find(|(_, effect)| {
                effect.target == target
                    && effect.expires > d.class_play.scene.encounter.seconds
                    && matches!(
                        effect.condition,
                        pcgen_core::combat::SpellCondition::PhantomThreat
                    )
                    && crate::animal_companion::shared_delivery_active(
                        &d.class_play,
                        &effect.casting,
                    )
            })
            .map(|(key, _)| key.clone())
            .ok_or("No active unsuppressed Phantom Threat affects this creature")?;
        let mut result = self.queue_native_melee_flank(d, target, true, included_bonus)?;
        result
            .state
            .combat
            .tactics
            .next_melee_flank
            .as_mut()
            .ok_or("Flank queue unavailable")?
            .phantom_threat_effect = Some(key);
        result.facts=vec![format!("Phantom Threat flank against {target} queued for one native melee attack. No partner or opposite-side geometry is required; anti-flanking restrictions were resolved. No additional creature or attack is created. Included flanking bonus {included_bonus}.")];
        Ok(result)
    }
    pub fn clear_native_melee_flank(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.next_melee_flank = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Pending native melee flank cleared".into()],
        )
    }
    pub fn designate_swashbuckler_dodge(
        &self,
        d: &CharacterDraft,
        target: &str,
        during_action: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if d.level_in_class("Swashbuckler") < 5
            || !during_action
            || actor.dead
            || actor.unconscious
            || ["paralyzed", "panicked", "dazed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("Designate the Swashbuckler Dodge opponent during a capable actor's actual action at class level 5 or higher".into());
        }
        if target == "self"
            || !d.class_play.scene.actors.get(target).is_some_and(|actor| {
                !actor.dead && actor.body != pcgen_core::class_play::TargetBody::Object
            })
        {
            return Err("Choose another registered creature as the Dodge opponent".into());
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.swashbuckler_dodge_target = Some(target.into());
        crate::feature_resolution::finish(state,true,vec![format!("Swashbuckler Dodge opponent set to {target} during an existing action; no additional action or daily use. Only this class designation changes; a separate Dodge feat target remains independent. Armor/load and attack-specific Dexterity eligibility are checked when defending.")])
    }

    pub fn swashbuckler_dodge_bonus(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        melee: bool,
        denied_dexterity: bool,
    ) -> Result<i32, String> {
        let level = d.level_in_class("Swashbuckler");
        if level < 5
            || !melee
            || denied_dexterity
            || d.class_play
                .combat
                .tactics
                .swashbuckler_dodge_target
                .as_deref()
                != Some(attacker)
        {
            return Ok(0);
        }
        if !d.class_play.scene.actors.contains_key(attacker) {
            return Err("Register the selected attacking opponent".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead
            || actor.unconscious
            || crate::confusion_movement::running_denies_dex(&d.class_play, "self")
            || [
                "helpless",
                "paralyzed",
                "stunned",
                "bound",
                "immobilized",
                "blind",
                "blinded",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || d.class_play
                .scene
                .protections
                .get("self")
                .is_some_and(|protection| protection.helpless)
        {
            return Ok(0);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !lightly_equipped(d, &snapshot.equipment) {
            return Ok(0);
        }
        let uncanny = d.level_in_class("Barbarian") >= 2
            || d.level_in_class("Rogue") >= 4
            || d.level_in_class("Scout") >= 2
            || snapshot.active_abilities.iter().any(|name| {
                let key = name.to_ascii_lowercase();
                key.contains("uncanny_dodge") || key.contains("retain_dex")
            });
        if crate::combat::condition(&d.class_play, "self", "flat-footed") && !uncanny {
            return Ok(0);
        }
        let effective = level.saturating_sub(
            crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        );
        Ok((effective.min(20) / 5) as i32)
    }

    /// Resolve one actual physical melee weapon attack, before damage/reactions.
    pub fn resolve_swashbuckler_melee_defense(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::tactics::SwashbucklerDefenseRequest,
    ) -> Result<crate::class_play::PlayResult, String> {
        if d.level_in_class("Swashbuckler") < 5
            || !r.actual_attack_and_defenses
            || !(1..=20).contains(&r.die)
            || r.event.trim().is_empty()
            || r.event.len() > 200
            || r.source.trim().is_empty()
            || r.source.len() > 4000
            || !(-500..=500).contains(&r.attack_bonus)
            || !(-500..=500).contains(&r.supplied_ac)
            || !(0..=4).contains(&r.included_class_bonus)
            || r.attacker == "self"
            || d.class_play
                .combat
                .tactics
                .swashbuckler_defenses
                .contains_key(&r.event)
            || d.class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .contains_key(&r.event)
            || d.class_play
                .combat
                .tactics
                .deflected_attacks
                .contains(&r.event)
        {
            return Err("Supply a unique actual melee-weapon attack, bounded complete attack/AC totals, the included class dodge contribution and current source evidence".into());
        }
        let attacker = d
            .class_play
            .scene
            .actors
            .get(&r.attacker)
            .ok_or("Register the attacking creature")?;
        let defender = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if attacker.dead || attacker.unconscious || defender.dead {
            return Err(
                "The actual attacker must be alive/conscious and the defender alive".into(),
            );
        }
        crate::monk_actions::require_same_plane(&d.class_play, &r.attacker, "self")?;
        if !r.traits.iter().any(|kind| {
            matches!(
                kind,
                pcgen_core::combat::WeaponTrait::Bludgeoning
                    | pcgen_core::combat::WeaponTrait::Piercing
                    | pcgen_core::combat::WeaponTrait::Slashing
            )
        }) {
            return Err("Record the physical melee weapon's damage types".into());
        }
        let bonus = self.swashbuckler_dodge_bonus(d, &r.attacker, true, r.denied_dexterity)?;
        let ac = r
            .supplied_ac
            .checked_sub(r.included_class_bonus)
            .and_then(|ac| ac.checked_add(bonus))
            .ok_or("Defense AC overflow")?;
        let total = r
            .attack_bonus
            .checked_add(r.die as i32)
            .ok_or("Attack total overflow")?;
        let hit = r.die == 20 || r.die != 1 && total >= ac;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        if hit {
            let recorded = self.record_incoming_weapon_hit(
                d,
                &r.event,
                &r.attacker,
                "self",
                total,
                pcgen_core::tactics::PhysicalWeaponSource::Melee,
                r.traits.clone(),
            )?;
            state = recorded.state;
            facts.extend(recorded.facts);
            // The enclosing resolution commits exactly one revision.
            state.revision = d.class_play.revision;
        } else {
            crate::combat::note_confusion_attack(d, &mut state, &r.attacker, "self");
        }
        state.combat.tactics.swashbuckler_defenses.insert(
            r.event.clone(),
            pcgen_core::tactics::SwashbucklerMeleeDefense {
                attacker: r.attacker.clone(),
                seconds: d.class_play.scene.encounter.seconds,
                die: r.die,
                attack_bonus: r.attack_bonus,
                supplied_ac: r.supplied_ac,
                included_class_bonus: r.included_class_bonus,
                actual_class_bonus: bonus,
                resolved_ac: ac,
                hit,
                source: r.source.trim().into(),
            },
        );
        facts.push(format!("Melee defense {}: d20 {} + {} against AC {} (supplied {}, included class dodge {}, current class dodge {}), hit {}. Natural 1 misses and natural 20 hits. A hit enters native incoming-weapon reactions and damage; a miss creates no hit. Critical confirmation, attacker action cost, reach, concealment and other complete attack/defense facts were resolved separately. Source: {}",r.event,r.die,r.attack_bonus,ac,r.supplied_ac,r.included_class_bonus,bonus,hit,r.source));
        crate::feature_resolution::finish(state, hit, facts)
    }

    pub fn resolve_swashbuckler_dodge_defense(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        melee: bool,
        denied_dexterity: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        let bonus = self.swashbuckler_dodge_bonus(d, attacker, melee, denied_dexterity)?;
        crate::feature_resolution::finish(d.class_play.clone(),true,vec![format!("Swashbuckler Dodge against {attacker}: +{bonus} dodge AC for this attack; melee {melee}, attack-specific Dexterity denial {denied_dexterity}. Applies to qualifying melee touch attacks as well. Add once to the corresponding AC; this is not a global AC increase or an attack-roll resolution. Other dodge sources stack independently.")])
    }
}
