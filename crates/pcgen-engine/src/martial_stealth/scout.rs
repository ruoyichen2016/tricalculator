//! Complete Adventurer pp.12-13: Scout conditional class bonuses.
use crate::rogue_strike::precision_pipeline::{
    checked_expiry, evaluate_available_checked, evaluate_class_play_skirmish, finish_play,
    registered_actor, validate_d20, validate_source_text, LegacyExt, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::EquipmentDefinition;
pub use pcgen_engine_core::play_queries::scout::effective_skirmish_level;
pub(crate) use pcgen_engine_core::play_queries::scout::{
    battle_fortitude, light_armor, lightly_equipped,
};

/// Current, target-specific native Scout blindsight; descriptive vision strings
/// do not establish a functioning sensory channel.
pub(crate) fn attack_blindsight(d: &CharacterDraft, target: &str) -> bool {
    use pcgen_core::class_play::TargetPath;
    let Some((at, blocked, vacuum)) = d
        .class_play
        .combat
        .tactics
        .scout_sensory_context
        .get(target)
    else {
        return false;
    };
    let (Some(origin), Some(actor)) = (
        d.class_play.scene.actors.get("self"),
        d.class_play.scene.actors.get(target),
    ) else {
        return false;
    };
    d.level_in_class("Scout") >= 20
        && *at == d.class_play.scene.encounter.seconds
        && !*blocked
        && !*vacuum
        && !origin.dead
        && !origin.unconscious
        && !crate::combat::condition(&d.class_play, "self", "unconscious")
        && target != "self"
        && crate::targeting::distance(origin, actor) <= 30
        && crate::monk_actions::actor_plane(&d.class_play, "self")
            == crate::monk_actions::actor_plane(&d.class_play, target)
        && matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
}

fn crossbow_proficient(
    state: &crate::effects::EffectState,
    kind: pcgen_core::tactics::CrossbowKind,
) -> bool {
    let word = match kind {
        pcgen_core::tactics::CrossbowKind::Hand => "hand",
        pcgen_core::tactics::CrossbowKind::Light => "light",
        pcgen_core::tactics::CrossbowKind::Heavy => "heavy",
    };
    state
        .weapon_proficiencies
        .contains(&format!("crossbow_({word})"))
        || state
            .weapon_proficiencies
            .contains(&format!("{word}_crossbow"))
}

#[derive(Debug, Clone, Copy)]
pub struct FlawlessStrideTerrain<'a> {
    pub ordinary_cost: u32,
    pub slowing_terrain: bool,
    pub requires_climb_or_swim: bool,
    pub magically_impedes: bool,
    pub terrain_damage: u32,
    pub impairments: &'a [String],
}

pub(crate) fn skirmish_damage(
    d: &CharacterDraft,
    equipment: &[EquipmentDefinition],
    r: &pcgen_core::tactics::SkirmishStrike,
) -> EngineResult<i64> {
    evaluate_class_play_skirmish(d, equipment, r)
}

fn resolve_scout_bonus_choice_checked(
    pack: &pcgen_core::CompiledRulePack,
    feat: &pcgen_core::CompiledEntity,
    skill: Option<&str>,
) -> EngineResult<(bool, bool, Option<pcgen_core::tactics::ClassFeatChoice>)> {
    let skill_focus = feat.name.eq_ignore_ascii_case("Skill Focus");
    let rapid_reload = feat.name.eq_ignore_ascii_case("Rapid Reload");
    let choice = if skill_focus {
        let skill = skill.or_input("Choose a catalog skill for Skill Focus")?;
        let definition = pack
            .skills
            .values()
            .find(|definition| {
                definition.name.eq_ignore_ascii_case(skill)
                    || definition.id.eq_ignore_ascii_case(skill)
            })
            .or_input("Unknown Skill Focus skill")?;
        Some(pcgen_core::tactics::ClassFeatChoice::Skill {
            name: definition.name.clone(),
        })
    } else if rapid_reload {
        let kind = match skill
            .or_input("Choose hand, light or heavy crossbow")?
            .trim()
            .to_ascii_lowercase()
            .as_str()
        {
            "hand" => pcgen_core::tactics::CrossbowKind::Hand,
            "light" => pcgen_core::tactics::CrossbowKind::Light,
            "heavy" => pcgen_core::tactics::CrossbowKind::Heavy,
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose hand, light or heavy crossbow",
                ))
            }
        };
        Some(pcgen_core::tactics::ClassFeatChoice::Crossbow { kind })
    } else {
        if skill.is_some() {
            return Err(EngineError::invalid_input(
                "This feat does not accept a native target choice",
            ));
        }
        None
    };
    if !skill_focus
        && !rapid_reload
        && feat
            .effects
            .iter()
            .any(|effect| matches!(&effect.action, pcgen_core::EffectAction::Choose { .. }))
    {
        return Err(EngineError::not_implemented(
            "This feat requires a target choice; native Scout choice binding is not implemented yet",
        ));
    }
    Ok((skill_focus, rapid_reload, choice))
}

impl Engine {
    pub fn skirmish_summary(&self, d: &CharacterDraft) -> (u32, u32, i32) {
        let eff = effective_skirmish_level(d).min(20);
        if eff == 0 {
            return (0, 0, 0);
        }
        let dice = 1 + (eff - 1) / 4;
        let ac = if eff >= 3 {
            1 + ((eff - 3) / 4) as i32
        } else {
            0
        };
        (eff, dice, ac)
    }

    pub fn record_native_initiative(
        &self,
        d: &CharacterDraft,
        event: &str,
        die: u32,
        source: &str,
    ) -> EngineResult<PlayResult> {
        self.record_native_initiative_with_fate(d, event, die, source, None, false)
    }

    pub fn record_native_initiative_with_fate(
        &self,
        d: &CharacterDraft,
        event: &str,
        die: u32,
        source: &str,
        fate_class: Option<&str>,
        prior_choice: bool,
    ) -> EngineResult<PlayResult> {
        if validate_d20(die, "invalid d20").is_err()
            || validate_source_text(event, 200, "invalid event").is_err()
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::invalid_input(
                "Supply an actual initiative event, d20 (1-20) and source",
            ));
        }
        if d.class_play
            .scene
            .native_initiative_checks
            .contains_key(event)
            || d.class_play
                .arcane
                .watchful_spirit_initiative
                .contains_key(event)
        {
            return Err(EngineError::rule_failure(
                "This initiative event already has a recorded roll or Watchful Spirit reroll",
            ));
        }
        let mut state = d.class_play.clone();
        let granted = if let Some(class) = fate_class {
            if !prior_choice {
                return Err(EngineError::rule_failure(
                    "Confirm the Fate mantle choice was made before the initiative roll",
                ));
            }
            crate::fate_granted::consume(d, &mut state, class, event, die, source)?
        } else {
            0
        };
        let mut context = d.clone();
        context.class_play = state.clone();
        let snapshot = evaluate_available_checked(self, &context)?;
        let mut facts = Vec::new();
        let fate = self.consume_divine_mind_fate(
            &context,
            &mut state,
            crate::mantle_fate::DivineMindFateCheck {
                recipient: "self",
                roll: pcgen_core::magic::FateAuraRoll::Initiative,
                subject: event,
                die,
                event,
                save: None,
            },
            &mut facts,
        )?;
        let modifier = snapshot
            .initiative
            .checked_add(fate)
            .and_then(|bonus| bonus.checked_add(granted))
            .or_overflow("Initiative bonus overflow")?;
        let total = i64::from(die) + i64::from(modifier);
        let seconds = state.scene.encounter.seconds;
        state.scene.native_initiative_checks.insert(
            event.into(),
            pcgen_core::class_play::NativeInitiativeCheck {
                die,
                modifier,
                total,
                seconds,
                source: source.trim().into(),
            },
        );
        facts.push(format!(
            "Initiative {event}: {die}{modifier:+}={total}, using the current derived modifier and any declared Fate aura increase. No natural-1/20 automatic outcome or turn action. Ordering and tie resolution remain encounter-controller decisions."
        ));
        if granted > 0 {
            facts.push(format!(
                "Fate mantle granted ability: +{granted} from its actual granting class; psionic focus and the campaign day's use spent before deriving initiative. This is separate from the aura's insight benefit."
            ));
        }
        finish_play(state, true, facts)
    }

    pub fn require_scout_battle_baseline_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.scene.native_initiative_checks
            != after.class_play.scene.native_initiative_checks
        {
            return Err(EngineError::rule_failure(
                "Ordinary editing cannot rewrite recorded initiative rolls; use an actual new event or sourced history correction",
            ));
        }
        if before.class_play.martial_stealth.scout_battle_save_baseline
            != after.class_play.martial_stealth.scout_battle_save_baseline
        {
            return Err(EngineError::rule_failure(
                "Ordinary editing cannot rewrite the Scout Fortitude baseline; bind the actual entered save with its competence sources",
            ));
        }
        Ok(())
    }

    pub fn bind_scout_battle_save(
        &self,
        d: &CharacterDraft,
        included: i32,
        other_competence: i32,
        source: &str,
        actual_total: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_total
            || !(0..=3).contains(&included)
            || !(0..=1000).contains(&other_competence)
            || validate_source_text(source, 1000, "invalid source").is_err()
        {
            return Err(EngineError::invalid_input(
                "Confirm the entered Fortitude total, included Battle Fortitude (0-3), other competence bonus (0-1000) and their source",
            ));
        }
        let entered = d
            .class_play
            .scene
            .defenses
            .get("self")
            .or_missing("Register self Fortitude first")?
            .fortitude;
        let mut state = d.class_play.clone();
        state.martial_stealth.scout_battle_save_baseline =
            Some(pcgen_core::class_play::ScoutBattleSaveBaseline {
                entered_fortitude: entered,
                included_battle_fortitude: included,
                other_competence,
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            });
        finish_play(
            state,
            true,
            vec![format!(
                "Scout Fortitude baseline bound to entered total {entered}: included Battle Fortitude {included}, other competence {other_competence}. Current armor/load qualification changes only the typed contribution; rebind after changing the entered total or other competence sources."
            )],
        )
    }

    pub(crate) fn scout_battle_save_context(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<Option<CharacterDraft>> {
        let Some(baseline) = &d.class_play.martial_stealth.scout_battle_save_baseline else {
            return Ok(None);
        };
        let entered = d
            .class_play
            .scene
            .defenses
            .get("self")
            .or_missing("Bound Scout Fortitude unavailable")?
            .fortitude;
        if entered != baseline.entered_fortitude {
            return Err(EngineError::rule_failure(
                "Entered Fortitude changed; rebind its Scout Battle Fortitude baseline before resolving saves",
            ));
        }
        if !(0..=3).contains(&baseline.included_battle_fortitude)
            || !(0..=1000).contains(&baseline.other_competence)
        {
            return Err(EngineError::invalid_input(
                "Invalid imported Scout Battle Fortitude baseline",
            ));
        }
        let mut diagnostics = Vec::new();
        let equipment = self.resolve_equipment(d, &mut diagnostics);
        if !diagnostics.is_empty() {
            return Err(EngineError::rule_failure(diagnostics.join("; ")));
        }
        let current_battle = battle_fortitude(d, &equipment);
        let current = current_battle.max(baseline.other_competence);
        let original = baseline
            .included_battle_fortitude
            .max(baseline.other_competence);
        let delta = current - original;
        let mut adjusted = d.clone();
        // Keep entered totals intact: other source-bound resistance baselines
        // validate against those same totals. Assignment makes nesting idempotent.
        adjusted
            .class_play
            .martial_stealth
            .scout_battle_save_adjustment = delta;
        adjusted.class_play.martial_stealth.scout_battle_competence = Some(current);
        Ok(Some(adjusted))
    }

    fn prepare_effective_save_context_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        kind: pcgen_core::magic::SaveKind,
    ) -> EngineResult<(CharacterDraft, Option<[i32; 3]>)> {
        let effective = self.scout_freedom_context(d);
        let input = effective.as_ref().unwrap_or(d);
        let battle = if target == "self" && kind == pcgen_core::magic::SaveKind::Fortitude {
            self.scout_battle_save_context(input)?
        } else {
            None
        };
        let input = battle.as_ref().unwrap_or(input);
        let luck = self.warlock_luck_save_context(input, target).engine()?;
        let input = luck.as_ref().unwrap_or(input);
        let mount_delta = self.mount_save_adjustments(input, target)?;
        Ok((input.clone(), mount_delta))
    }

    fn apply_mount_save_delta_checked(
        mut draft: CharacterDraft,
        target: &str,
        mount_delta: Option<[i32; 3]>,
    ) -> EngineResult<CharacterDraft> {
        if let Some(delta) = mount_delta {
            let saves = draft
                .class_play
                .scene
                .defenses
                .get_mut(target)
                .or_missing("Mount saves unavailable")?;
            saves.fortitude += delta[0];
            saves.reflex += delta[1];
            saves.will += delta[2];
        }
        Ok(draft)
    }

    pub(crate) fn effective_fear_save(
        &self,
        d: &CharacterDraft,
        target: &str,
        kind: pcgen_core::magic::SaveKind,
        dc: i32,
        roll: Option<u32>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let (input, delta) = self.prepare_effective_save_context_checked(d, target, kind)?;
        let adjusted = Self::apply_mount_save_delta_checked(input, target, delta)?;
        crate::feature_resolution::fear_saved(&adjusted, target, kind, dc, roll, facts).engine()
    }

    pub(crate) fn effective_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        kind: pcgen_core::magic::SaveKind,
    ) -> EngineResult<i32> {
        let (input, mount_delta) = self.prepare_effective_save_context_checked(d, target, kind)?;
        let delta = mount_delta
            .map(|delta| match kind {
                pcgen_core::magic::SaveKind::Fortitude => delta[0],
                pcgen_core::magic::SaveKind::Reflex => delta[1],
                pcgen_core::magic::SaveKind::Will => delta[2],
                _ => 0,
            })
            .unwrap_or(0);
        Ok(crate::feature_resolution::save_bonus(&input, target, kind).engine()? + delta)
    }

    pub(crate) fn effective_save(
        &self,
        d: &CharacterDraft,
        target: &str,
        kind: pcgen_core::magic::SaveKind,
        dc: i32,
        roll: Option<u32>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let (input, delta) = self.prepare_effective_save_context_checked(d, target, kind)?;
        let adjusted = Self::apply_mount_save_delta_checked(input, target, delta)?;
        crate::feature_resolution::saved(&adjusted, target, kind, dc, roll, facts).engine()
    }

    /// CAd p.13 / Freedom of Movement. A rules query, not effect dispelling.
    pub fn scout_free_movement(
        &self,
        d: &CharacterDraft,
        case: pcgen_core::tactics::FreeMovementCase,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::tactics::FreeMovementCase::*;
        let snapshot = evaluate_available_checked(self, d)?;
        let active = d.level_in_class("Scout") >= 18 && lightly_equipped(d, &snapshot.equipment);
        let (covered, automatic_check, detail) = match case {
            MagicalParalysis | MagicalSlow | SolidFog | Web => (
                true,
                false,
                "Move and attack normally despite the magical impediment; the original effect is not dispelled, and independent consequences remain.",
            ),
            ResistGrapple => (
                true,
                true,
                "Automatically succeed on the grapple check to resist an attempt; this does not automatically succeed on an offensive grapple.",
            ),
            EscapeGrapple | EscapePin => (
                true,
                true,
                "Automatically succeed on the grapple or Escape Artist check to escape this grapple or pin. The escape still uses its ordinary action.",
            ),
            UnderwaterHandWeapon => (
                true,
                false,
                "Move and attack normally underwater with a weapon wielded in hand. This grants neither water breathing nor a swim speed.",
            ),
            UnderwaterThrownWeapon => (
                false,
                false,
                "The underwater weapon exception excludes hurled weapons; normal underwater attack rules still apply.",
            ),
            EscapeRopes => (
                false,
                false,
                "The referenced spell grants automatic escape checks for grapples and pins, not a blanket automatic success against ropes or every restraint.",
            ),
            NonmagicalParalysis => (
                false,
                false,
                "The spell's movement-impeding magic clause does not establish general immunity to nonmagical paralysis.",
            ),
        };
        let applies = active && covered;
        finish_play(
            d.class_play.clone(),
            applies,
            vec![
                format!(
                    "Scout Free Movement active {active}; case {case:?}; applies {applies}; automatic qualifying check success {}. {}",
                    applies && automatic_check,
                    if applies {
                        detail
                    } else if !active {
                        "Scout 18, light/no armor and light load are required. No class benefit applies."
                    } else {
                        detail
                    }
                ),
                "This query grants no extra action, removes no stored condition and does not move actors. Existing action/ability-score/attack consumers still need effective-condition integration."
                    .into(),
            ],
        )
    }

    pub fn record_scout_sensory_context(
        &self,
        d: &CharacterDraft,
        target: &str,
        blocked: bool,
        vacuum: bool,
    ) -> EngineResult<PlayResult> {
        let result = self.scout_sense_target(d, target, blocked, vacuum)?;
        let mut state = d.class_play.clone();
        state.combat.tactics.scout_sensory_context.insert(
            target.into(),
            (state.scene.encounter.seconds, blocked, vacuum),
        );
        finish_play(
            state,
            result.located,
            vec![format!(
                "Scout sense {:?}: {}; current-second sensory context recorded for native attacks",
                result.sense, result.reason
            )],
        )
    }

    pub(crate) fn scout_attack_blindsight(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<bool, String> {
        Ok(attack_blindsight(d, target))
    }

    pub fn scout_sense_target(
        &self,
        d: &CharacterDraft,
        target: &str,
        sensory_channels_blocked: bool,
        vacuum: bool,
    ) -> EngineResult<pcgen_core::tactics::ScoutSenseResult> {
        use pcgen_core::{
            class_play::TargetPath,
            tactics::{ScoutSense, ScoutSenseResult},
        };
        let origin = registered_actor(&d.class_play, "self", "Register self")?;
        let actor = registered_actor(&d.class_play, target, "Register the sensed target")?;
        if target == "self" {
            return Err(EngineError::invalid_input(
                "Choose another creature or object",
            ));
        }
        let distance_feet = crate::targeting::distance(origin, actor);
        let level = d.level_in_class("Scout");
        let sense = if level >= 20 {
            Some(ScoutSense::Blindsight)
        } else if level >= 10 {
            Some(ScoutSense::Blindsense)
        } else {
            None
        };
        let blocked = if sense.is_none() {
            Some("Scout 10 is required for this class sense")
        } else if origin.dead
            || origin.unconscious
            || crate::combat::condition(&d.class_play, "self", "unconscious")
        {
            Some("The scout cannot currently perceive")
        } else if sense == Some(ScoutSense::Blindsense)
            && (actor.body == pcgen_core::class_play::TargetBody::Object || actor.dead)
        {
            Some(
                "This Blindsense query locates creatures; object detection is not established by its rule",
            )
        } else if crate::monk_actions::actor_plane(&d.class_play, "self")
            != crate::monk_actions::actor_plane(&d.class_play, target)
        {
            Some("This sense does not cross planes")
        } else if distance_feet > 30 {
            Some("Target is beyond the 30-foot class range")
        } else if !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured) {
            Some("No line of effect to the target")
        } else if sensory_channels_blocked {
            Some("The relevant nonvisual sensory channels are blocked")
        } else if vacuum && sense == Some(ScoutSense::Blindsight) {
            Some(
                "Blindsight does not function in a vacuum; other senses need separate adjudication",
            )
        } else {
            None
        };
        let located = blocked.is_none();
        let concealment_negated = located && sense == Some(ScoutSense::Blindsight);
        Ok(ScoutSenseResult {
            sense,
            located,
            concealment_negated,
            distance_feet,
            reason: blocked
                .unwrap_or(if concealment_negated {
                    "Blindsight locates the target and negates visual concealment; it does not read or distinguish color"
                } else {
                    "Blindsense locates the target, but unseen targets retain total concealment and ordinary Dexterity-denial rules"
                })
                .into(),
        })
    }

    pub fn scout_crossbow_reload(
        &self,
        d: &CharacterDraft,
        kind: pcgen_core::tactics::CrossbowKind,
    ) -> EngineResult<PlayResult> {
        let effects = self.apply_effects(d);
        let proficient = crossbow_proficient(&effects, kind);
        let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(self.pack());
        let rapid = proficient
            && d.scout_bonus_feats.iter().any(|(level, record)| {
                scout_slots.contains(level)
                    && d.level_in_class("Scout") >= *level
                    && record.feat_name.eq_ignore_ascii_case("Rapid Reload")
                    && record.choice
                        == Some(pcgen_core::tactics::ClassFeatChoice::Crossbow { kind })
            });
        let heavy = kind == pcgen_core::tactics::CrossbowKind::Heavy;
        let action = match (rapid, heavy) {
            (true, false) => "free",
            (true, true) => "move",
            (false, false) => "move",
            (false, true) => "full-round",
        };
        finish_play(
            d.class_play.clone(),
            rapid,
            vec![format!(
                "{kind:?} crossbow reload: {action} action; native Scout Rapid Reload applies {rapid}; current proficiency {proficient}. Reloading still provokes attacks of opportunity. Full bow-rate attacks supported by this feat: {}. This query does not reload ammunition, grant actions or resolve attacks; other feat sources require separate target binding.",
                rapid && !heavy
            )],
        )
    }

    pub fn select_scout_bonus_feat(
        &self,
        d: &CharacterDraft,
        slot: u32,
        name: &str,
    ) -> EngineResult<CharacterDraft> {
        self.select_scout_bonus_feat_with_target(d, slot, name, None)
    }

    pub fn select_scout_bonus_feat_with_skill(
        &self,
        d: &CharacterDraft,
        slot: u32,
        name: &str,
        skill: Option<&str>,
    ) -> EngineResult<CharacterDraft> {
        self.select_scout_bonus_feat_with_target(d, slot, name, skill)
    }

    pub fn select_scout_bonus_feat_with_target(
        &self,
        d: &CharacterDraft,
        slot: u32,
        name: &str,
        skill: Option<&str>,
    ) -> EngineResult<CharacterDraft> {
        const ALLOWED: &[&str] = &[
            "Acrobatic",
            "Agile",
            "Alertness",
            "Athletic",
            "Blind-Fight",
            "Brachiation",
            "Combat Expertise",
            "Danger Sense",
            "Dodge",
            "Endurance",
            "Far Shot",
            "Great Fortitude",
            "Hear the Unseen",
            "Improved Initiative",
            "Improved Swimming",
            "Iron Will",
            "Lightning Reflexes",
            "Mobility",
            "Point Blank Shot",
            "Precise Shot",
            "Quick Draw",
            "Quick Reconnoiter",
            "Rapid Reload",
            "Shot on the Run",
            "Skill Focus",
            "Spring Attack",
            "Track",
        ];
        let slot_levels = crate::bonus_feats::scout_bonus_feat_levels(self.pack());
        if !slot_levels.contains(&slot)
            || d.level_in_class("Scout") < slot
            || d.scout_bonus_feats.contains_key(&slot)
        {
            return Err(EngineError::rule_failure(format!(
                "Choose an acquired, unrecorded Scout bonus slot at level {}",
                crate::bonus_feats::format_level_list(slot_levels, "or")
            )));
        }
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && (entity.name.eq_ignore_ascii_case(name)
                        || entity.id.key.eq_ignore_ascii_case(name))
            })
            .or_input("The selected feat is absent from the active rules catalog")?;
        let dragon_hinder =
            feat.id.source == "dragon344_spellthief" && feat.id.key == "hinder_(dragon_344)";
        if !dragon_hinder
            && !ALLOWED
                .iter()
                .any(|allowed| feat.name.eq_ignore_ascii_case(allowed))
        {
            return Err(EngineError::rule_failure(
                "This feat is not on the printed Scout bonus list or its Dragon 344 Hinder addition",
            ));
        }
        let (skill_focus, rapid_reload, choice) =
            resolve_scout_bonus_choice_checked(self.pack(), feat, skill)?;
        let snapshot = evaluate_available_checked(self, d)?;
        let native_same = d
            .scout_bonus_feats
            .values()
            .any(|record| record.feat_id == feat.id.key);
        let general_same = d.abilities.iter().any(|(_, id)| {
            id.eq_ignore_ascii_case(&feat.id.key) || id.eq_ignore_ascii_case(&feat.name)
        });
        if snapshot.active_abilities.contains(&feat.id.key)
            && (!(skill_focus || rapid_reload) || !native_same || general_same)
        {
            return Err(EngineError::rule_failure(
                "The feat is already active from another source; mixed targeted acquisition needs a separate binding model",
            ));
        }
        if (skill_focus || rapid_reload)
            && d.scout_bonus_feats
                .values()
                .any(|record| record.feat_id == feat.id.key && record.choice == choice)
        {
            return Err(EngineError::rule_failure(
                "This targeted feat cannot be selected twice for the same target",
            ));
        }
        let state = self.apply_effects(d);
        if let Some(pcgen_core::tactics::ClassFeatChoice::Crossbow { kind }) = &choice {
            if !crossbow_proficient(&state, *kind) {
                return Err(EngineError::rule_failure(
                    "Rapid Reload requires proficiency with the selected crossbow type",
                ));
            }
        }
        let mut qualified = d.clone();
        qualified.stats = snapshot.stats.clone();
        for requirement in &feat.requirements {
            match crate::effects::predicate_result(Some(requirement), &qualified, &state) {
                Some(true) => {}
                Some(false) => {
                    return Err(EngineError::rule_failure(
                        "Scout bonus feat prerequisite is not met",
                    ))
                }
                None => {
                    return Err(EngineError::missing_evidence(
                        "Scout bonus feat prerequisite data is unresolved",
                    ))
                }
            }
        }
        let mut result = d.clone();
        result.scout_bonus_feats.insert(
            slot,
            pcgen_core::tactics::ClassFeatAcquisition {
                choice,
                feat_id: feat.id.key.clone(),
                feat_name: feat.name.clone(),
                recorded_character_level: d.total_level(),
                scores_at_recording: snapshot.stats,
                bab_at_recording: snapshot.base_attack_bonus,
                skill_ranks_at_recording: d.skills.clone(),
                held_abilities_at_recording: state.active_abilities,
            },
        );
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .or_overflow("Revision overflow")?;
        Ok(result)
    }

    /// Queue facts for one native melee attack, not a separate damage event.
    pub fn queue_scout_skirmish(
        &self,
        d: &CharacterDraft,
        r: pcgen_core::tactics::SkirmishStrike,
    ) -> EngineResult<PlayResult> {
        if d.class_play.combat.tactics.skirmish_strike.is_some() {
            return Err(EngineError::rule_failure(
                "Resolve or clear the queued Skirmish attack first",
            ));
        }
        let snapshot = evaluate_available_checked(self, d)?;
        let damage = skirmish_damage(d, &snapshot.equipment, &r)?;
        if damage == 0 {
            return Err(EngineError::rule_failure(
                "No Skirmish damage qualifies for this target under current turn, equipment and anatomy facts",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.skirmish_strike = Some(r);
        finish_play(
            state,
            true,
            vec![
                "Skirmish dice queued for the next native melee attack. The next attack consumes this queue even on a miss or different target. Extra dice are not multiplied on a critical and share the weapon's DR resolution."
                    .into(),
            ],
        )
    }

    pub fn clear_scout_skirmish(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.skirmish_strike = None;
        finish_play(
            state,
            true,
            vec!["Queued Skirmish attack cleared without applying damage.".into()],
        )
    }

    /// Explicit initiative boundary; a new turn clears the previous turn's AC.
    pub fn begin_scout_turn(&self, d: &CharacterDraft, id: &str) -> EngineResult<PlayResult> {
        if d.level_in_class("Scout") == 0
            || validate_source_text(id, 200, "invalid id").is_err()
            || d.class_play.combat.tactics.scout_turn_ids.contains(id)
        {
            return Err(EngineError::rule_failure(
                "Record a unique actual Scout turn ID",
            ));
        }
        let actor = registered_actor(
            &d.class_play,
            "self",
            "Register self before starting the turn",
        )?;
        let mut state = d.class_play.clone();
        state.combat.tactics.skirmish_strike = None;
        let expires = checked_expiry(state.scene.encounter.seconds, 6, "Time overflow")?;
        state.combat.tactics.scout_turn = Some(pcgen_core::tactics::ScoutTurn {
            id: id.into(),
            start_x: actor.x,
            start_y: actor.y,
            plane: crate::monk_actions::actor_plane(&d.class_play, "self"),
            expires,
            own_turn_open: true,
            qualifying_movement: false,
        });
        state.combat.tactics.scout_turn_ids.insert(id.into());
        finish_play(
            state,
            true,
            vec![
                "Scout turn start recorded before movement. Previous Skirmish qualification ends. Six seconds is the fallback expiry; record the actual next turn explicitly."
                    .into(),
            ],
        )
    }

    pub fn record_scout_skirmish_movement(
        &self,
        d: &CharacterDraft,
        actual_movement: bool,
    ) -> EngineResult<PlayResult> {
        let turn = d
            .class_play
            .combat
            .tactics
            .scout_turn
            .as_ref()
            .or_rule("Record the actual turn start before movement")?;
        if !turn.own_turn_open
            || turn.expires <= d.class_play.scene.encounter.seconds
            || !actual_movement
        {
            return Err(EngineError::rule_failure(
                "Record actual movement during the open Scout turn, not just an edited position",
            ));
        }
        crate::monk_actions::require_action_available(d).engine()?;
        let actor = registered_actor(&d.class_play, "self", "Register self")?;
        if actor.dead
            || actor.unconscious
            || d.class_play.combat.tactics.riding_mount.is_some()
            || turn.plane != crate::monk_actions::actor_plane(&d.class_play, "self")
        {
            return Err(EngineError::rule_failure(
                "Skirmish requires a capable, unmounted scout moving on the recorded plane",
            ));
        }
        let dx = (i64::from(actor.x) - i64::from(turn.start_x)).unsigned_abs();
        let dy = (i64::from(actor.y) - i64::from(turn.start_y)).unsigned_abs();
        let feet = (dx.max(dy) + dx.min(dy) / 2) * 5;
        if feet < u64::from(crate::rogue_strike::precision_pipeline::SKIRMISH_MIN_DISPLACEMENT_FEET)
        {
            return Err(EngineError::rule_failure(
                "Errata requires at least 10 feet away from the turn-start position; path length alone is insufficient",
            ));
        }
        let snapshot = evaluate_available_checked(self, d)?;
        if !lightly_equipped(d, &snapshot.equipment) {
            return Err(EngineError::rule_failure(
                "Skirmish requires light/no armor and light load",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .scout_turn
            .as_mut()
            .or_rule("Turn unavailable")?
            .qualifying_movement = true;
        finish_play(
            state,
            true,
            vec![format!(
                "Scout moved {feet} feet away from the recorded turn start. Skirmish movement qualified; its AC component now applies until the next turn (six-second fallback). This does not grant extra movement or infer a legal path."
            )],
        )
    }

    pub fn end_scout_own_turn(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .scout_turn
            .as_mut()
            .or_rule("No Scout turn is recorded")?
            .own_turn_open = false;
        state.combat.tactics.skirmish_strike = None;
        finish_play(
            state,
            true,
            vec![
                "Scout's own turn closed. Qualifying Skirmish AC can persist until the next turn; Skirmish damage cannot apply to off-turn attacks."
                    .into(),
            ],
        )
    }

    /// CAd p.13: negate the qualifying terrain's slowing, damage and impairment.
    pub fn scout_flawless_stride(
        &self,
        d: &CharacterDraft,
        terrain: FlawlessStrideTerrain<'_>,
    ) -> EngineResult<PlayResult> {
        let FlawlessStrideTerrain {
            ordinary_cost,
            slowing_terrain,
            requires_climb_or_swim,
            magically_impedes,
            terrain_damage,
            impairments,
        } = terrain;
        if ordinary_cost == 0 || ordinary_cost > 1000 {
            return Err(EngineError::invalid_input(
                "Supply a bounded positive terrain movement-cost multiplier",
            ));
        }
        let snapshot = evaluate_available_checked(self, d)?;
        let applies = d.level_in_class("Scout") >= 6
            && lightly_equipped(d, &snapshot.equipment)
            && slowing_terrain
            && !requires_climb_or_swim
            && !magically_impedes;
        let cost = if applies { 1 } else { ordinary_cost };
        let damage = if applies { 0 } else { terrain_damage };
        let remaining = if applies {
            vec![]
        } else {
            impairments.to_vec()
        };
        finish_play(
            d.class_play.clone(),
            applies,
            vec![format!(
                "Flawless Stride applies {applies}; terrain movement-cost multiplier {cost}; damage from this terrain {damage}; remaining terrain impairments {remaining:?}. This query does not move an actor or apply HP damage. Independent traps/spells/hazards remain; climbing/swimming terrain and magically impeded terrain do not qualify."
            )],
        )
    }
}
