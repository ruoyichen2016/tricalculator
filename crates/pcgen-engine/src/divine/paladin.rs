//! Core Paladin class actions using persistent daily/weekly resources.
use crate::{
    class_play::PlayResult,
    primitives::{
        pool::{
            cure_unblocked_diseases, resolve_touch_healing_pool, spend_daily_use, DailyCounter,
            TouchHealingEffect, TouchHealingPoolSpec, TouchHealingRequest, UndeadPoolBehavior,
        },
        sla::{
            finish_checked, resolve_concentration_check, resolve_save_vs_dc, resolve_sr_check,
            spell_penetration_feat_bonus, validate_d20, validate_target_present,
            validate_touch_geometry, ConcentrationCheckRequest, SaveCheckRequest, SrCheckRequest,
            SrOutcome, TouchWillingness,
        },
        timed::{checked_expiry, is_active_at, is_elapsed_window_active},
    },
    spell_saves::SpellSaveAdjustments,
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::class_play::{TargetBody, TargetPath};
pub(crate) use pcgen_engine_core::play_queries::paladin::{
    active, divine_grace_bonus, standing_allows,
};

const MOUNT_DEATH_WINDOW_SECONDS: u64 = 30 * 86400;
const LAY_ON_HANDS_POOL_KEY: &str = "Paladin: Lay on Hands";

#[derive(Debug, Clone, Copy, Default)]
pub struct PaladinRemoveDiseaseRequest<'a> {
    pub target: &'a str,
    pub resistance_lowered: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub suppressed: bool,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub sr_die: Option<u32>,
    pub save_waived: bool,
    pub fortitude_die: Option<u32>,
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PaladinLayOnHandsRequest<'a> {
    pub target: &'a str,
    pub points: u32,
    pub touch_roll: Option<u32>,
    pub clamp_to_remaining: bool,
    pub massive_roll: Option<u32>,
}

fn require_mount_recall_eligibility_checked(d: &CharacterDraft) -> EngineResult<()> {
    if let Some(death) = d.class_play.companions.paladin_mount_deaths.last() {
        let now = d.class_play.scene.encounter.seconds;
        if is_active_at(
            death.seconds.saturating_add(MOUNT_DEATH_WINDOW_SECONDS),
            now,
            false,
            false,
        ) && d.level_in_class("Paladin") <= death.paladin_level
        {
            return Err(EngineError::rule_failure(
                "Mount death prevents recall or replacement for thirty days or until a new Paladin level, even after resurrection",
            ));
        }
    }
    Ok(())
}

/// Registered baseline saves include the raw-profile Charisma grace amount;
/// encounter Charisma damage/penalties change its native contribution.
pub(crate) fn divine_grace_save_delta_checked(
    d: &CharacterDraft,
    target: &str,
) -> EngineResult<i32> {
    if target == "self" && d.level_in_class("Divine Mind") >= 4 {
        if let Some((included, source)) = &d.class_play.psionics.divine_mind_grace_baseline {
            if !(0..=500).contains(included) || source.trim().is_empty() {
                return Err(EngineError::invalid_input(
                    "Record valid Divine Grace save provenance",
                ));
            }
            let current = crate::necromancy::score(&d.class_play, target, "CHA")
                .map_err(EngineError::from_legacy)?;
            return Ok(divine_grace_bonus(d, current) - included);
        }
        if d.class_play.psionics.divine_mind_fall.is_some() {
            return Err(EngineError::missing_evidence(
                "Record the Divine Grace contribution already included in registered self saves before resolving an ex-Divine Mind save",
            ));
        }
    }
    if target != "self"
        || !(d.level_in_class("Paladin") >= 2 && active(d)
            || d.level_in_class("Divine Mind") >= 4 && crate::divine_mind::active(d))
    {
        return Ok(0);
    }
    let base = *d
        .class_play
        .divine
        .necromancy
        .actors
        .get(target)
        .and_then(|actor| actor.scores.get("CHA"))
        .ok_or_else(|| {
            EngineError::missing_evidence(
                "Record base Charisma before applying native Divine Grace save changes",
            )
        })?;
    let current =
        crate::necromancy::score(&d.class_play, target, "CHA").map_err(EngineError::from_legacy)?;
    Ok(divine_grace_bonus(d, current) - divine_grace_bonus(d, base))
}

pub(crate) fn divine_grace_save_delta(d: &CharacterDraft, target: &str) -> Result<i32, String> {
    divine_grace_save_delta_checked(d, target).map_err(Into::into)
}

pub(crate) fn courage_active(d: &CharacterDraft) -> bool {
    active(d)
        && d.level_in_class("Paladin") >= 3
        && d.class_play.divine.paladin_courage_suppression.is_none()
        && d.class_play.divine.paladin_courage_suppressions.is_empty()
        && !crate::combat::condition(&d.class_play, "self", "unconscious")
        && d.class_play
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| !actor.dead && !actor.unconscious)
}

pub(crate) fn mount_present(d: &CharacterDraft, target: &str) -> bool {
    let now = d.class_play.scene.encounter.seconds;
    active(d)
        && d.level_in_class("Paladin") >= 5
        && d.class_play
            .companions
            .paladin_mount
            .as_ref()
            .is_some_and(|mount| {
                mount.actor_id == target
                    && mount.absent_actor.is_none()
                    && mount
                        .called_until
                        .is_some_and(|until| is_active_at(until, now, false, false))
                    && d.class_play
                        .scene
                        .actors
                        .get(target)
                        .is_some_and(|actor| !actor.dead)
            })
}

pub(crate) fn mount_spell_resistance(d: &CharacterDraft, target: &str) -> u32 {
    if !mount_present(d, target) || d.level_in_class("Paladin") < 15 {
        return 0;
    }
    d.level_in_class("Paladin")
        .saturating_sub(crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32)
        + 5
}

pub(crate) fn fear_immune(d: &CharacterDraft, target: &str) -> bool {
    target == "self" && courage_active(d)
}

pub(crate) fn courage_ally_bonus(d: &CharacterDraft, target: &str) -> i32 {
    if target == "self" || !courage_active(d) {
        return 0;
    }
    let Some(origin) = d.class_play.scene.actors.get("self") else {
        return 0;
    };
    let Some(ally) = d.class_play.scene.actors.get(target) else {
        return 0;
    };
    if ally.allied
        && !ally.dead
        && crate::monk_actions::actor_plane(&d.class_play, "self")
            == crate::monk_actions::actor_plane(&d.class_play, target)
        && crate::targeting::distance(origin, ally) <= 10
    {
        4
    } else {
        0
    }
}

struct ValidatedRemoveDisease {
    snapshot: crate::CharacterSnapshot,
    caster_level: i32,
    allowance: u32,
}

impl Engine {
    pub fn record_paladin_courage_suppression_checked(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if d.level_in_class("Paladin") < 3 {
            return Err(EngineError::rule_failure(
                "Aura of Courage requires Paladin 3",
            ));
        }
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Identify the specific Aura of Courage suppression source to add or remove",
            ));
        }
        let mut state = d.class_play.clone();
        if let Some(legacy) = state.divine.paladin_courage_suppression.take() {
            state.divine.paladin_courage_suppressions.insert(legacy);
        }
        if suppressed {
            state
                .divine
                .paladin_courage_suppressions
                .insert(source.trim().into());
        } else if !state
            .divine
            .paladin_courage_suppressions
            .remove(source.trim())
        {
            return Err(EngineError::rule_failure(
                "That Aura of Courage suppression source is not recorded",
            ));
        }
        finish_checked(
            state,
            true,
            vec![format!(
                "Aura of Courage suppression {suppressed}: {source}. Only this suppression source changes; the aura remains suppressed while any other source remains. This does not erase independent fear immunity or existing fear effects."
            )],
        )
    }

    pub fn record_paladin_courage_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.record_paladin_courage_suppression_checked(d, suppressed, source)
            .map_err(Into::into)
    }

    pub fn cast_companion_and_mount_spell_checked(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
    ) -> EngineResult<PlayResult> {
        let mount = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Bind a special mount first"))?;
        let target = mount.actor_id.as_str();
        if !mount_present(d, target) {
            return Err(EngineError::rule_failure(
                "Simultaneous sharing requires the currently called living special mount",
            ));
        }
        let companion = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .and_then(|selection| selection.actor_id.as_deref())
            .ok_or_else(|| EngineError::rule_failure("Bind the active animal companion first"))?;
        if companion == target {
            return Err(EngineError::invalid_input(
                "The two native sharing recipients must have distinct identities",
            ));
        }
        let master = validate_target_present(&d.class_play, "self", "Register self")?;
        let actor = validate_target_present(&d.class_play, target, "Mount unavailable")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)
            .map_err(EngineError::from_legacy)?;
        if !actor.willing()
            || crate::targeting::distance(master, actor) > 5
            || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err(EngineError::rule_failure(
                "The willing mount must be within five feet with line of effect when sharing begins",
            ));
        }
        // The companion entry validates the other recipient and pays exactly
        // one ordinary casting's costs. The second delivery is not another cast.
        let mut result = self
            .cast_companion_spell(d, request, pcgen_core::druid::CompanionSpellMode::ShareSelf)
            .map_err(EngineError::from_legacy)?;
        if !result.success {
            return Ok(result);
        }
        let link = result
            .state
            .companions
            .companion_shared_spells
            .iter()
            .find(|(id, link)| {
                !d.class_play
                    .companions
                    .companion_shared_spells
                    .contains_key(*id)
                    && link.companion == companion
            })
            .map(|(_, link)| link.clone())
            .ok_or_else(|| EngineError::rule_failure("New companion sharing source unavailable"))?;
        let key = format!("{}:paladin-mount", link.master_casting);
        let mut copy = result
            .state
            .scene
            .cast_effects
            .get(&link.master_casting)
            .ok_or_else(|| EngineError::rule_failure("Original shared casting unavailable"))?
            .clone();
        copy.bound_target = Some(target.into());
        copy.requires_touch = false;
        copy.resolved.clear();
        if let Some(targeting) = &mut copy.targeting {
            targeting.creature_types.clear();
        }
        result.state.scene.cast_effects.insert(key.clone(), copy);
        if let Some(plane) = result
            .state
            .scene
            .casting_planes
            .get(&link.master_casting)
            .copied()
        {
            result.state.scene.casting_planes.insert(key.clone(), plane);
        }
        result.state.companions.companion_shared_spells.insert(
            key.clone(),
            pcgen_core::druid::CompanionSharedSpell {
                familiar: false,
                companion: target.into(),
                master_casting: link.master_casting,
                range_limited: link.range_limited,
                ended: false,
            },
        );
        result.facts.push(format!(
            "One self-cast spell shared independently with animal companion and special mount; extra delivery {key} pays no additional slot, component, XP or action. Each recipient's defenses and continuing five-foot link resolve independently."
        ));
        Ok(result)
    }

    pub fn cast_companion_and_mount_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
    ) -> Result<PlayResult, String> {
        self.cast_companion_and_mount_spell_checked(d, request)
            .map_err(Into::into)
    }

    pub fn cast_paladin_mount_spell_checked(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        mode: pcgen_core::druid::CompanionSpellMode,
    ) -> EngineResult<PlayResult> {
        let target = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .map(|mount| mount.actor_id.as_str())
            .ok_or_else(|| EngineError::rule_failure("Bind a special mount first"))?;
        if !mount_present(d, target) {
            return Err(EngineError::rule_failure(
                "Share Spells requires the active Paladin's currently called living mount",
            ));
        }
        let mut result = self
            .cast_bound_shared_spell(d, request, mode, target, "paladin-mount")
            .map_err(EngineError::from_legacy)?;
        result.facts.push("Special mount Share Spells: only the master's native spell casting is shared, not an SLA or invocation. Spell costs and action are paid once; the mount's native defenses still apply. Creature-type exclusion alone is waived.".into());
        Ok(result)
    }

    pub fn cast_paladin_mount_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        mode: pcgen_core::druid::CompanionSpellMode,
    ) -> Result<PlayResult, String> {
        self.cast_paladin_mount_spell_checked(d, request, mode)
            .map_err(Into::into)
    }

    pub fn record_paladin_mount_saves_checked(
        &self,
        d: &CharacterDraft,
        facts: pcgen_core::class_play::PaladinMountSaveFacts,
    ) -> EngineResult<PlayResult> {
        if facts.source.trim().is_empty()
            || facts.source.len() > 4000
            || facts
                .own_base
                .iter()
                .chain(&facts.included_base)
                .any(|value| !(0..=1000).contains(value))
            || facts
                .own_base
                .iter()
                .zip(&facts.included_base)
                .any(|(own, included)| included < own)
        {
            return Err(EngineError::invalid_input(
                "Record sourced nonnegative mount base saves and base components already included in its scene totals",
            ));
        }
        let mut state = d.class_play.clone();
        let mount = state
            .companions
            .paladin_mount
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Bind a mount first"))?;
        if !state.scene.defenses.contains_key(&mount.actor_id) {
            return Err(EngineError::missing_evidence(
                "Record the mount's scene saving-throw totals first",
            ));
        }
        mount.save_facts = Some(facts);
        finish_checked(
            state,
            true,
            vec!["Mount base-save provenance recorded. Share Saving Throws substitutes the higher base only; own abilities and other mount bonuses remain in entered totals. No master Divine Grace, resistance or other total-save bonuses are copied.".into()],
        )
    }

    pub fn record_paladin_mount_saves(
        &self,
        d: &CharacterDraft,
        facts: pcgen_core::class_play::PaladinMountSaveFacts,
    ) -> Result<PlayResult, String> {
        self.record_paladin_mount_saves_checked(d, facts)
            .map_err(Into::into)
    }

    pub(crate) fn mount_save_adjustments_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<Option<[i32; 3]>> {
        if !mount_present(d, target) {
            return Ok(None);
        }
        let Some(facts) = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .and_then(|mount| mount.save_facts.as_ref())
        else {
            return Ok(None);
        };
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let base = crate::bab::derive_base_saves(self.pack(), d, &snapshot.variables)?;
        let kinds = [
            pcgen_core::SaveKind::Fortitude,
            pcgen_core::SaveKind::Reflex,
            pcgen_core::SaveKind::Will,
        ];
        let mut delta = [0; 3];
        for (index, kind) in kinds.iter().enumerate() {
            delta[index] = facts.own_base[index].max(base.get(kind).copied().unwrap_or(0))
                - facts.included_base[index];
        }
        Ok(Some(delta))
    }

    pub(crate) fn mount_save_adjustments(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<Option<[i32; 3]>, String> {
        self.mount_save_adjustments_checked(d, target)
            .map_err(Into::into)
    }

    pub fn record_paladin_mount_death_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let mount = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No special mount is bound"))?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(&mount.actor_id)
            .or(mount.absent_actor.as_ref())
            .ok_or_else(|| EngineError::missing_evidence("Mount profile unavailable"))?;
        if !actor.dead || source.trim().is_empty() || source.len() > 4000 {
            return Err(EngineError::invalid_input(
                "Record a sourced actual death of the bound mount",
            ));
        }
        if d.class_play
            .companions
            .paladin_mount_deaths
            .iter()
            .any(|death| death.actor_id == mount.actor_id)
        {
            return Err(EngineError::rule_failure(
                "This mount identity already has a death record; resurrection needs its separate lifecycle",
            ));
        }
        let mut state = d.class_play.clone();
        if mount.absent_actor.is_none() {
            return_mount_to_reserve_checked(&mut state)?;
        }
        let record = state
            .companions
            .paladin_mount
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Mount unavailable"))?;
        let gear = std::mem::take(&mut record.gear);
        state
            .companions
            .paladin_mount_deaths
            .push(pcgen_core::class_play::PaladinMountDeath {
                actor_id: mount.actor_id.clone(),
                seconds: state.scene.encounter.seconds,
                paladin_level: d.level_in_class("Paladin"),
                source: source.into(),
                dropped_gear: gear,
            });
        crate::ambush::end_native_burning_links(
            &mut state,
            "self",
            &mount.actor_id,
            "Paladin",
            "special mount death recorded",
        );
        finish_checked(
            state,
            true,
            vec!["Special mount death recorded at the current encounter second and Paladin level; creature disappears, recorded gear is retained in the ground-drop manifest. Replacement requires thirty days or a new Paladin level. The thirty-day attack/weapon-damage penalty is independent of replacement eligibility.".into()],
        )
    }

    pub fn record_paladin_mount_death(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.record_paladin_mount_death_checked(d, source)
            .map_err(Into::into)
    }

    pub fn release_paladin_mount_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        require_mount_recall_eligibility_checked(d)?;
        let mount = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No special mount is bound"))?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(&mount.actor_id)
            .or(mount.absent_actor.as_ref())
            .ok_or_else(|| EngineError::missing_evidence("Mount profile unavailable"))?;
        if actor.dead {
            let death = d
                .class_play
                .companions
                .paladin_mount_deaths
                .iter()
                .rev()
                .find(|death| death.actor_id == mount.actor_id)
                .ok_or_else(|| {
                    EngineError::rule_failure("Record the mount's actual death before replacement")
                })?;
            let now = d.class_play.scene.encounter.seconds;
            if is_active_at(
                death.seconds.saturating_add(MOUNT_DEATH_WINDOW_SECONDS),
                now,
                false,
                false,
            ) && d.level_in_class("Paladin") <= death.paladin_level
            {
                return Err(EngineError::rule_failure(
                    "Thirty days must pass or an actual Paladin level must be gained before replacing this dead mount",
                ));
            }
        } else if mount.absent_actor.is_none() {
            return Err(EngineError::rule_failure(
                "Dismiss a living mount before releasing it from service",
            ));
        }
        let mut state = d.class_play.clone();
        crate::ambush::end_native_burning_links(
            &mut state,
            "self",
            &mount.actor_id,
            "Paladin",
            "special mount released from service",
        );
        state.companions.paladin_mount = None;
        finish_checked(
            state,
            true,
            vec!["Special mount released; a different sourced mount may be bound. Daily call expenditure and historical death penalties remain unchanged.".into()],
        )
    }

    pub fn release_paladin_mount(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.release_paladin_mount_checked(d).map_err(Into::into)
    }

    pub fn bind_paladin_mount_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        gear: Vec<String>,
    ) -> EngineResult<PlayResult> {
        require_mount_recall_eligibility_checked(d)?;
        if !active(d)
            || d.level_in_class("Paladin") < 5
            || d.class_play.companions.paladin_mount.is_some()
            || target == "self"
            || source.trim().is_empty()
            || source.len() > 4000
            || gear.len() > 100
            || gear
                .iter()
                .any(|item| item.trim().is_empty() || item.len() > 500)
        {
            return Err(EngineError::rule_failure(
                "Bind one sourced special mount for an active Paladin 5; replacement/release needs its separate lifecycle",
            ));
        }
        if d.animal_companion
            .as_ref()
            .and_then(|selection| selection.actor_id.as_deref())
            == Some(target)
        {
            return Err(EngineError::invalid_input(
                "The special mount cannot reuse the animal companion's actor identity",
            ));
        }
        let actor = validate_target_present(
            &d.class_play,
            target,
            "Register the sourced mount scene profile first",
        )?;
        let hp = d.class_play.scene.health.get(target).ok_or_else(|| {
            EngineError::missing_evidence("Register the mount's encounter HP first")
        })?;
        if !actor.allied || actor.dead || actor.body != TargetBody::Living || hp.maximum <= 0 {
            return Err(EngineError::rule_failure(
                "Bind a living allied mount profile with positive maximum HP",
            ));
        }
        let mut state = d.class_play.clone();
        let actor = state
            .scene
            .actors
            .remove(target)
            .ok_or_else(|| EngineError::missing_evidence("Mount profile unavailable"))?;
        state.companions.paladin_mount = Some(pcgen_core::class_play::PaladinMount {
            actor_id: target.into(),
            source: source.into(),
            gear,
            absent_actor: Some(actor),
            called_until: None,
            save_facts: None,
        });
        if state.combat.tactics.riding_mount.as_deref() == Some(target) {
            state.combat.tactics.riding_mount = None;
        }
        finish_checked(
            state,
            true,
            vec!["Special mount bound to its sourced profile and recorded gear in the celestial reserve. Registration is not a free calling or a replacement ritual; the absent mount is removed from scene targets.".into()],
        )
    }

    pub fn bind_paladin_mount(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        gear: Vec<String>,
    ) -> Result<PlayResult, String> {
        self.bind_paladin_mount_checked(d, target, source, gear)
            .map_err(Into::into)
    }

    pub fn call_paladin_mount_checked(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        arrival_clear: bool,
    ) -> EngineResult<PlayResult> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")
            .map_err(EngineError::from_legacy)?;
        require_mount_recall_eligibility_checked(d)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        let level = d.level_in_class("Paladin");
        if !active(d)
            || level < 5
            || !arrival_clear
            || x.unsigned_abs() > 10000
            || y.unsigned_abs() > 10000
        {
            return Err(EngineError::rule_failure(
                "An active Paladin 5 and an explicitly clear adjacent arrival are required",
            ));
        }
        let origin = validate_target_present(&d.class_play, "self", "Register self")?;
        if origin.dead || origin.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "The Paladin cannot call the mount",
            ));
        }
        let mount = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Bind a sourced special mount first"))?;
        let mut actor = mount
            .absent_actor
            .clone()
            .ok_or_else(|| EngineError::rule_failure("The mount is already in the scene"))?;
        if actor.dead || d.class_play.scene.actors.contains_key(&mount.actor_id) {
            return Err(EngineError::rule_failure(
                "Calling cannot resurrect a dead mount or overwrite a scene actor",
            ));
        }
        actor.x = x;
        actor.y = y;
        if crate::targeting::distance(origin, &actor) != 5 {
            return Err(EngineError::rule_failure(
                "The mount must appear adjacent without overlapping the Paladin",
            ));
        }
        let call_key = "paladin_call_mount";
        DailyCounter::from_map(&d.class_play.scene.resources.daily, call_key, 1)
            .require_available(1, "The special mount has already been called today")?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        let hp = state
            .scene
            .health
            .get_mut(&mount.actor_id)
            .ok_or_else(|| EngineError::missing_evidence("Mount HP profile unavailable"))?;
        hp.current = hp.maximum;
        hp.stable = true;
        actor.unconscious = false;
        actor.creature_type = "magical_beast".into();
        state.scene.actors.insert(mount.actor_id.clone(), actor);
        state.scene.actor_planes.insert(
            mount.actor_id.clone(),
            crate::monk_actions::actor_plane(&d.class_play, "self"),
        );
        spend_daily_use(
            &mut state.scene.resources.daily,
            call_key,
            1,
            1,
            "The special mount has already been called today",
        )?;
        let until = checked_expiry(
            state.scene.encounter.seconds,
            u64::from(level),
            7200,
            "Mount duration overflow",
        )?;
        let record = state
            .companions
            .paladin_mount
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Mount unavailable"))?;
        record.absent_actor = None;
        record.called_until = Some(until);
        finish_checked(
            state,
            true,
            vec![format!(
                "Special mount called adjacent with a full-round action; one daily call spent, full current maximum HP restored, recorded gear retained, duration until second {until}. Conjuration (calling), equivalent spell level {}. No automatic mounting or gear transfer.",
                level / 3
            )],
        )
    }

    pub fn call_paladin_mount(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        arrival_clear: bool,
    ) -> Result<PlayResult, String> {
        self.call_paladin_mount_checked(d, x, y, arrival_clear)
            .map_err(Into::into)
    }

    pub fn dismiss_paladin_mount_checked(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        let actor = validate_target_present(&d.class_play, "self", "Register self")?;
        if !active(d) || actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "A capable active Paladin is required for voluntary dismissal",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| !turn.own_turn_open)
        {
            return Err(EngineError::rule_failure(
                "Voluntary free-action dismissal requires the Paladin's own turn",
            ));
        }
        let mut state = d.class_play.clone();
        return_mount_to_reserve_checked(&mut state)?;
        finish_checked(
            state,
            true,
            vec!["Special mount dismissed as a free action; scene presence and riding link end, recorded identity/gear and daily expenditure persist.".into()],
        )
    }

    pub fn dismiss_paladin_mount(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        self.dismiss_paladin_mount_checked(d).map_err(Into::into)
    }

    pub fn record_paladin_fall_checked(
        &self,
        d: &CharacterDraft,
        reason: pcgen_core::tactics::PaladinFallReason,
        note: &str,
    ) -> EngineResult<PlayResult> {
        if d.level_in_class("Paladin") == 0
            || d.class_play.divine.paladin_fall.is_some()
            || note.trim().is_empty()
            || note.len() > 4000
        {
            return Err(EngineError::rule_failure(
                "Record a sourced fall for a Paladin without an existing unresolved fall",
            ));
        }
        if reason == pcgen_core::tactics::PaladinFallReason::LostLawfulGoodAlignment
            && ["lg", "lawful good"].contains(&d.alignment.trim().to_ascii_lowercase().as_str())
        {
            return Err(EngineError::rule_failure(
                "Update the actual alignment before recording loss of lawful-good alignment",
            ));
        }
        let mut state = d.class_play.clone();
        state.divine.paladin_fall = Some(pcgen_core::tactics::PaladinFall {
            reason,
            source_note: note.into(),
            recorded_at: state.scene.encounter.seconds,
        });
        state.divine.pending_smite_target = None;
        state.combat.tactics.devoted_inquisitor_save = None;
        finish_checked(
            state,
            true,
            vec!["Paladin fall recorded. Returning to lawful-good alignment alone does not clear this record; record appropriate completed atonement. Pending Smite Evil declaration cancelled without refunding previously spent uses.".into()],
        )
    }

    pub fn record_paladin_fall(
        &self,
        d: &CharacterDraft,
        reason: pcgen_core::tactics::PaladinFallReason,
        note: &str,
    ) -> Result<PlayResult, String> {
        self.record_paladin_fall_checked(d, reason, note)
            .map_err(Into::into)
    }

    pub fn record_paladin_atonement_checked(
        &self,
        d: &CharacterDraft,
        note: &str,
        completed: bool,
    ) -> EngineResult<PlayResult> {
        if !completed
            || note.trim().is_empty()
            || note.len() > 4000
            || !["lg", "lawful good"].contains(&d.alignment.trim().to_ascii_lowercase().as_str())
        {
            return Err(EngineError::rule_failure(
                "Restore lawful-good alignment and record the GM-resolved appropriate atonement before restoring class eligibility",
            ));
        }
        let mut state = d.class_play.clone();
        let fall = state
            .divine
            .paladin_fall
            .take()
            .ok_or_else(|| EngineError::rule_failure("No recorded fall awaits atonement"))?;
        state
            .divine
            .paladin_atonements
            .push(pcgen_core::tactics::PaladinAtonement {
                fall,
                resolution_note: note.into(),
                recorded_at: state.scene.encounter.seconds,
            });
        finish_checked(
            state,
            true,
            vec!["Completed atonement recorded; native Paladin eligibility restored. Daily/weekly expenditures are unchanged. This records the resolved ritual, not a free casting of Atonement.".into()],
        )
    }

    pub fn record_paladin_atonement(
        &self,
        d: &CharacterDraft,
        note: &str,
        completed: bool,
    ) -> Result<PlayResult, String> {
        self.record_paladin_atonement_checked(d, note, completed)
            .map_err(Into::into)
    }

    /// Compatibility entry points require explicit activation evidence through
    /// the extended path. Existing ability damage/drain are not healed.
    pub fn record_disease_cure_minimum_checked(
        &self,
        d: &CharacterDraft,
        index: usize,
        caster_level: u32,
        source: &str,
        actual_rule: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_rule
            || caster_level == 0
            || caster_level > 1000
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err(EngineError::invalid_input(
                "Record the actual Remove Disease minimum caster level with its rule source; class-level, time-limit and other prerequisites need separate restrictions",
            ));
        }
        let mut state = d.class_play.clone();
        let case = state
            .divine
            .necromancy
            .diseases
            .get_mut(index)
            .ok_or_else(|| EngineError::invalid_input("Select a current disease case"))?;
        case.remove_disease_minimum = Some(pcgen_core::necromancy::DiseaseCureMinimum {
            caster_level,
            source: source.trim().into(),
        });
        finish_checked(
            state,
            true,
            vec![format!(
                "Recorded Remove Disease minimum CL {caster_level} on disease case {index}. This does not clear any separate cure block, alter disease origin, spend an action or cure disease. Source: {source}"
            )],
        )
    }

    pub fn record_disease_cure_minimum(
        &self,
        d: &CharacterDraft,
        index: usize,
        caster_level: u32,
        source: &str,
        actual_rule: bool,
    ) -> Result<PlayResult, String> {
        self.record_disease_cure_minimum_checked(d, index, caster_level, source, actual_rule)
            .map_err(Into::into)
    }

    pub fn paladin_remove_disease(
        &self,
        d: &CharacterDraft,
        target: &str,
        resistance_lowered: bool,
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_with_activation(
            d,
            target,
            resistance_lowered,
            None,
            false,
            false,
        )
    }

    pub fn paladin_remove_disease_with_activation(
        &self,
        d: &CharacterDraft,
        target: &str,
        resistance_lowered: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_with_injuries(
            d,
            PaladinRemoveDiseaseRequest {
                target,
                resistance_lowered,
                defensive_die,
                threats_resolved,
                suppressed,
                ..Default::default()
            },
        )
    }

    pub fn paladin_remove_disease_with_injuries(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_with_resistance(
            d,
            PaladinRemoveDiseaseRequest {
                sr_die: None,
                save_waived: false,
                fortitude_die: None,
                environment: &[],
                ..request
            },
        )
    }

    pub fn paladin_remove_disease_with_resistance(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_with_save(
            d,
            PaladinRemoveDiseaseRequest {
                save_waived: false,
                fortitude_die: None,
                environment: &[],
                ..request
            },
        )
    }

    pub fn paladin_remove_disease_with_save(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_with_environment(
            d,
            PaladinRemoveDiseaseRequest {
                environment: &[],
                ..request
            },
        )
    }

    fn validate_remove_disease_access(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> EngineResult<ValidatedRemoveDisease> {
        let target = request.target;
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")
            .map_err(EngineError::from_legacy)?;
        crate::combat::require_confusion_spell_allowed(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)
            .map_err(EngineError::from_legacy)?;
        let level = d.level_in_class("Paladin");
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if level < 6 || !active(d) {
            return Err(EngineError::rule_failure(
                "Remove Disease requires an active Paladin of level 6 or higher",
            ));
        }
        if request.suppressed
            || d.class_play.scene.encounter.rage.is_some()
            || ["paralyzed", "fascinated", "panicked", "cowering"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "Remove Disease requires an unsuppressed spell-like ability and a capable caster outside Rage",
            ));
        }
        let caster = validate_target_present(&d.class_play, "self", "Register self first")?;
        let recipient = validate_target_present(&d.class_play, target, "Unknown recipient")?;
        if caster.dead || caster.unconscious || recipient.dead {
            return Err(EngineError::rule_failure(
                "A conscious living caster and living recipient are required",
            ));
        }
        if target != "self" {
            validate_touch_geometry(
                caster,
                recipient,
                TouchWillingness::ExplicitOnly,
                "Remove Disease requires a willing recipient within touch reach and line of effect",
            )?;
        }
        let caster_level =
            crate::concentration::default_sla_caster_level(d).map_err(EngineError::from_legacy)?;
        let allowance = level / 3 - 1;
        DailyCounter::from_map(
            &d.class_play.scene.resources.weekly,
            "paladin_remove_disease",
            allowance,
        )
        .require_available(1, "No weekly Remove Disease uses remain")?;
        if request.defensive_die.is_none() && !request.threats_resolved {
            return Err(EngineError::rule_failure(
                "Resolve ordinary spell-like activation threats or supply defensive Concentration before Remove Disease",
            ));
        }
        Ok(ValidatedRemoveDisease {
            snapshot,
            caster_level,
            allowance,
        })
    }

    pub fn paladin_remove_disease_checked(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let ValidatedRemoveDisease {
            snapshot,
            caster_level,
            allowance,
        } = self.validate_remove_disease_access(d, request)?;
        let target = request.target;
        let key = "paladin_remove_disease";
        let mut facts = Vec::new();
        let mut state = d.class_play.clone();
        let mut passed = if let Some(die) = request.defensive_die {
            let event = format!("remove-disease-defensive:{}", d.class_play.revision);
            let check = resolve_concentration_check(
                self,
                d,
                &mut state,
                ConcentrationCheckRequest {
                    die,
                    dc: 18,
                    event: &event,
                    source: "Actual defensive Remove Disease activation",
                    combat_casting: true,
                },
                &mut facts,
            )?;
            facts.push(format!(
                "Defensive Remove Disease: Concentration {} vs DC 18; passed {}. Spell level three and eligible Combat Casting included.",
                check.total, check.passed
            ));
            check.passed
        } else {
            true
        };
        if passed {
            passed = self
                .resolve_sla_activation_injuries(d, &mut state, 3, request.injuries, &mut facts)
                .map_err(EngineError::from_legacy)?;
        }
        if passed {
            passed = self
                .resolve_sla_environment_checks(d, &mut state, 3, request.environment, &mut facts)
                .map_err(EngineError::from_legacy)?;
        }
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        let weekly = spend_daily_use(
            &mut state.scene.resources.weekly,
            key,
            allowance,
            1,
            "No weekly Remove Disease uses remain",
        )?;
        if passed {
            passed = self
                .resolve_grappled_casting_check(d, &mut state, 3, &mut facts)
                .map_err(EngineError::from_legacy)?;
        }
        if !passed {
            facts.push(format!(
                "Remove Disease activation failed; standard action and weekly use {}/{allowance} remain spent. No disease or condition was cured.",
                weekly.spent
            ));
            return finish_checked(state, false, facts);
        }
        if !self.resolve_remove_disease_sr_and_save_checked(
            d,
            &snapshot,
            request,
            caster_level,
            &mut facts,
        )? {
            return finish_checked(state, false, facts);
        }
        // Special disease cure restrictions are retained until their separate
        // prerequisite has been resolved and removed from the scene record.
        for case in state
            .divine
            .necromancy
            .diseases
            .iter()
            .filter(|case| case.target == target)
        {
            if let Some(minimum) = &case.remove_disease_minimum {
                if minimum.caster_level == 0 || minimum.source.trim().is_empty() {
                    return Err(EngineError::missing_evidence(
                        "Disease cure minimum lacks valid source evidence",
                    ));
                }
                facts.push(format!(
                    "{}: Remove Disease requires CL {}; actual CL {caster_level}; source {}",
                    case.rule.name, minimum.caster_level, minimum.source
                ));
            }
        }
        let (removed, remaining) = cure_unblocked_diseases(&mut state, target, Some(caster_level));
        // Only a recorded successful cure establishes that the corresponding
        // generic disease marker can end. A source-less flag alone is not a
        // structured disease case and must not bypass special cure rules.
        if removed > 0 && remaining == 0 {
            state
                .scene
                .encounter
                .conditions
                .retain(|condition| condition.target != target || condition.name != "diseased");
        }
        facts.push(format!(
            "Remove Disease: cured {removed} recorded diseases; {remaining} cure-restricted cases remain; weekly uses {}/{allowance}",
            weekly.spent
        ));
        facts.push("Existing damage and drain remain; special cure restrictions and reinfection remain possible. A generic diseased marker is cleared only after a recorded cure leaves no disease cases; source-less markers need source-specific resolution. Parasites, unregistered source-spell distractions and source-specific save rerolls remain outside this component path.".into());
        finish_checked(state, true, facts)
    }

    pub fn paladin_remove_disease_with_environment(
        &self,
        d: &CharacterDraft,
        request: PaladinRemoveDiseaseRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_checked(d, request)
            .map_err(Into::into)
    }

    fn resolve_remove_disease_sr_and_save_checked(
        &self,
        d: &CharacterDraft,
        snapshot: &crate::CharacterSnapshot,
        request: PaladinRemoveDiseaseRequest<'_>,
        caster_level: i32,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let penetration = spell_penetration_feat_bonus(self, d, snapshot);
        match resolve_sr_check(
            self,
            d,
            SrCheckRequest {
                target: request.target,
                caster_level,
                penetration_bonus: penetration,
                sr_die: request.sr_die,
                resistance_lowered: request.resistance_lowered,
                missing_die_message:
                    "Supply the actual caster-level d20 against nonwaived spell resistance",
            },
        )? {
            SrOutcome::NotApplicable => {}
            SrOutcome::BlockedBySpellImmunity => {
                facts.push("Remove Disease was blocked by active SR-style spell immunity; standard action and weekly use remain spent. No cure occurred.".into());
                return Ok(false);
            }
            SrOutcome::Checked {
                die,
                caster_level,
                penetration_bonus,
                total,
                target_sr,
                penetrated,
            } => {
                facts.push(format!(
                    "Remove Disease SR: {die} + SLA caster level {caster_level} + penetration {penetration_bonus} = {total} vs {target_sr}. Natural 1/20 are not automatic; caster level uses actual HD, negative levels and Hamper Magic, not half Paladin spellcasting level."
                ));
                if !penetrated {
                    facts.push("Spell resistance prevented every cure; standard action and weekly use remain spent.".into());
                    return Ok(false);
                }
            }
        }
        if request.save_waived {
            if request.fortitude_die.is_some() {
                return Err(EngineError::invalid_input(
                    "Choose either voluntary save waiver or an actual Fortitude roll, not both",
                ));
            }
            facts.push("Recipient explicitly forgoes the harmless Fortitude save; willingness to be touched alone did not waive it.".into());
        } else {
            let charisma = crate::necromancy::score(&d.class_play, "self", "CHA")
                .map_err(EngineError::from_legacy)?;
            let dc = 13i64 + i64::from((charisma - 10).div_euclid(2));
            let spirit = self
                .spirit_shaman_target_eligibility(d, "self", None)
                .map_err(EngineError::from_legacy)?;
            let spirit_delta = self
                .spirit_blessing_save_delta(
                    d,
                    request.target,
                    pcgen_core::magic::SaveKind::Fortitude,
                    Some(spirit),
                )
                .map_err(EngineError::from_legacy)?;
            let outcome = resolve_save_vs_dc(
                self,
                d,
                SaveCheckRequest {
                    target: request.target,
                    kind: pcgen_core::magic::SaveKind::Fortitude,
                    dc,
                    die: request.fortitude_die,
                    adjustments: SpellSaveAdjustments {
                        spirit_resistance: spirit_delta,
                        ..Default::default()
                    },
                    missing_die_message:
                        "Confirm voluntary save waiver or supply the recipient's actual Fortitude d20",
                },
            )?;
            facts.push(format!(
                "Remove Disease harmless Fortitude: {} + {} vs DC {}; saved {}. SLA DC uses spell level 3 and current Charisma, not Paladin spellcasting Wisdom. Actual spirit-source ward adjustment included when applicable.",
                outcome.die, outcome.total_bonus, outcome.dc, outcome.saved
            ));
            if outcome.saved {
                facts.push("Recipient negated the cure; standard action and weekly use remain spent. Disease and condition records are unchanged.".into());
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Queries the Paladin's daily Lay on Hands healing pool counter (`level * CHA mod`),
    /// validating active Paladin >= 2 and current Charisma >= 12.
    pub fn paladin_lay_on_hands_pool_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<DailyCounter> {
        let level = d.level_in_class("Paladin");
        if level < 2 || !active(d) {
            return Err(EngineError::rule_failure(
                "Lay on Hands requires an active Paladin of level 2 or higher",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let cha = snapshot.stats.get("CHA").copied().unwrap_or(0);
        if cha < 12 {
            return Err(EngineError::rule_failure(
                "Lay on Hands requires current Charisma 12 or higher",
            ));
        }
        let capacity = self
            .class_feature_values(d)
            .ok()
            .and_then(|features| {
                features.into_iter().find_map(|f| {
                    (f.class_id == "Paladin" && f.name.eq_ignore_ascii_case("Lay on Hands"))
                        .then_some(f.daily_uses)
                        .flatten()
                })
            })
            .unwrap_or_else(|| level.saturating_mul(((cha - 10).div_euclid(2)).max(0) as u32));
        Ok(DailyCounter::from_map(
            &d.class_play.scene.resources.daily,
            LAY_ON_HANDS_POOL_KEY,
            capacity,
        ))
    }

    /// Typed `EngineResult`-native Paladin Lay on Hands resolver delegating
    /// pool validation, clamping, undead positive-energy damage, and daily
    /// spend to `crate::primitives::pool`.
    pub fn paladin_lay_on_hands_checked(
        &self,
        d: &CharacterDraft,
        request: PaladinLayOnHandsRequest<'_>,
    ) -> EngineResult<PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self").map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        crate::native_charge::require_ordinary_action(d).map_err(EngineError::from_legacy)?;
        let pool = self.paladin_lay_on_hands_pool_checked(d)?;
        let caster = validate_target_present(&d.class_play, "self", "Register self in the scene")?;
        if caster.dead || caster.unconscious {
            return Err(EngineError::rule_failure(
                "An unconscious or dead actor cannot use this ability",
            ));
        }
        let recipient = validate_target_present(&d.class_play, request.target, "Unknown target")?;
        if recipient.dead {
            return Err(EngineError::rule_failure("Target is dead or destroyed"));
        }
        if recipient.body == TargetBody::LivingConstruct {
            return Err(EngineError::not_implemented(
                "Vitality rules for living constructs are not structured",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", request.target)
            .map_err(EngineError::from_legacy)?;
        if request.target != "self" {
            validate_touch_geometry(
                caster,
                recipient,
                TouchWillingness::Any,
                "Target is outside touch reach or line of effect",
            )?;
        }
        let empty_ability = std::collections::BTreeMap::new();
        let spec = TouchHealingPoolSpec {
            pool_key: LAY_ON_HANDS_POOL_KEY,
            daily_capacity: pool.capacity,
            max_single_touch: None,
            clamp_to_remaining: request.clamp_to_remaining,
            cap_half_hp: false,
            undead_behavior: UndeadPoolBehavior::Damages,
            living_construct_half_effect: false,
            condition_costs: None,
            supported_conditions: &[],
            ability_damage_point_cost: None,
            negative_level_cost: None,
            insufficient_points_message: "Insufficient Lay on Hands points",
        };
        let outcome = resolve_touch_healing_pool(
            &d.class_play,
            &spec,
            &TouchHealingRequest {
                target: request.target,
                healing_points: request.points,
                conditions: &[],
                ability_recovery: &empty_ability,
                negative_levels: 0,
            },
        )?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)
            .map_err(EngineError::from_legacy)?;
        let mut facts = vec![
            "Lay on Hands spends one standard action on the tracked actual own turn, including an unsuccessful undead touch; healing points are spent only after a successful touch.".into(),
        ];
        let needs_touch_attack = matches!(outcome.effect, TouchHealingEffect::DamagedUndead { .. })
            || request.target != "self" && !recipient.willing();
        if needs_touch_attack && !self.resolve_paladin_touch_hit(d, request, &mut facts)? {
            facts.push("Touch missed; no healing points spent. The attempted touch action remains spent; choose the point expenditure only after a hit.".into());
            return finish_checked(state, false, facts);
        }
        let updated = spend_daily_use(
            &mut state.scene.resources.daily,
            LAY_ON_HANDS_POOL_KEY,
            pool.capacity,
            outcome.total_points_spent,
            spec.insufficient_points_message,
        )?;
        match outcome.effect {
            TouchHealingEffect::HealedLiving { effective_hp, .. } => {
                crate::encounter_health::apply_magical_healing(
                    &mut state,
                    request.target,
                    effective_hp,
                    false,
                    &mut facts,
                )
                .map_err(EngineError::from_legacy)?;
            }
            TouchHealingEffect::DamagedUndead { damage, .. } => {
                let fort = self
                    .effective_save_bonus(d, request.target, pcgen_core::magic::SaveKind::Fortitude)
                    .map_err(EngineError::from_legacy)?;
                crate::encounter_health::apply_damage(
                    self,
                    d,
                    &mut state,
                    crate::encounter_health::DamagePacket {
                        target: request.target,
                        damage,
                        massive: request.massive_roll,
                        fort,
                    },
                    &mut facts,
                )
                .map_err(EngineError::from_legacy)?;
            }
            TouchHealingEffect::HealedUndead { .. }
            | TouchHealingEffect::CuresOnly
            | TouchHealingEffect::UnaffectedUndead => {
                facts.push(format!("{}: unaffected body type", request.target));
            }
        }
        facts.push(format!(
            "Lay on Hands: spent {} points ({}/{} daily used, {} remaining).",
            outcome.total_points_spent,
            updated.spent,
            updated.capacity,
            updated.remaining()
        ));
        finish_checked(state, true, facts)
    }

    fn resolve_paladin_touch_hit(
        &self,
        d: &CharacterDraft,
        request: PaladinLayOnHandsRequest<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let roll = validate_d20(
            request.touch_roll.unwrap_or(0),
            "A d20 roll from 1 to 20 is required",
        )?;
        let defense = d
            .class_play
            .scene
            .encounter
            .combat
            .get(request.target)
            .ok_or_else(|| EngineError::missing_evidence("Record target touch AC first"))?;
        let snapshot = self.evaluate(d);
        let strength = snapshot
            .stats
            .get("STR")
            .ok_or_else(|| EngineError::rule_data("STR unavailable"))?;
        let bonus = snapshot.base_attack_bonus
            + (strength - 10).div_euclid(2)
            + crate::combat::helpless_melee_bonus(&d.class_play, request.target)
            + mount_death_penalty(d)
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            - crate::necromancy::negative_levels(&d.class_play, "self");
        let ac = defense.touch_ac - crate::dark_companion::penalty(d, request.target)
            + crate::necromancy::ability_delta(&d.class_play, request.target, "DEX")
                .map_err(EngineError::from_legacy)?
            + crate::combat::stunned_ac_delta(&d.class_play, request.target)
                .map_err(EngineError::from_legacy)?
            + crate::combat::helpless_ac_delta(&d.class_play, request.target)
                .map_err(EngineError::from_legacy)?;
        let hit = roll == 20 || roll != 1 && roll as i32 + bonus >= ac;
        facts.push(format!(
            "{}: melee touch d20 {roll} + {bonus} vs AC {ac}",
            request.target
        ));
        Ok(hit)
    }

    pub fn paladin_lay_on_hands(
        &self,
        d: &CharacterDraft,
        request: PaladinLayOnHandsRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.paladin_lay_on_hands_checked(d, request)
            .map_err(Into::into)
    }

    pub fn declare_smite_evil_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<PlayResult> {
        crate::spellthief::require_supernatural_use(d, "self").map_err(EngineError::from_legacy)?;
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        let level = d.level_in_class("Paladin");
        if level == 0 || !active(d) {
            return Err(EngineError::rule_failure(
                "Smite Evil requires an active Paladin",
            ));
        }
        if !d.class_play.scene.actors.contains_key(target)
            || !d.class_play.scene.actor_evil.contains_key(target)
        {
            return Err(EngineError::missing_evidence(
                "Record the target and its evil alignment fact first",
            ));
        }
        let total = (1 + level / 5).min(5);
        DailyCounter::from_map(
            &d.class_play.scene.resources.daily,
            "paladin_smite_evil",
            total,
        )
        .require_available(1, "No Smite Evil uses remain")?;
        if d.class_play.divine.pending_smite_target.is_some() {
            return Err(EngineError::rule_failure("A smite is already declared"));
        }
        let mut state = d.class_play.clone();
        state.divine.pending_smite_target = Some(target.into());
        state.combat.tactics.devoted_inquisitor_save = None;
        state.revision = state
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(PlayResult {
            state,
            success: true,
            facts: vec!["Smite Evil declared for the next melee attack against this target; that attack consumes the daily use even on a miss or a non-evil target.".into()],
        })
    }

    pub fn declare_smite_evil(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<PlayResult, String> {
        self.declare_smite_evil_checked(d, target)
            .map_err(Into::into)
    }
}

pub(crate) fn mount_death_penalty(d: &CharacterDraft) -> i32 {
    let now = d.class_play.scene.encounter.seconds;
    if d.class_play
        .companions
        .paladin_mount_deaths
        .iter()
        .any(|death| is_elapsed_window_active(death.seconds, MOUNT_DEATH_WINDOW_SECONDS, now))
    {
        -1
    } else {
        0
    }
}

/// Capture the exact level/time at native HP death. Presence is removed only
/// at the operation boundary so remaining same-event riders can read the actor.
pub(crate) fn capture_mount_death(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    source: &str,
    facts: &mut Vec<String>,
) {
    let Some(mount) = state
        .companions
        .paladin_mount
        .as_ref()
        .filter(|mount| mount.actor_id == target)
    else {
        return;
    };
    if !state
        .scene
        .actors
        .get(target)
        .is_some_and(|actor| actor.dead)
        || state
            .companions
            .paladin_mount_deaths
            .iter()
            .any(|death| death.actor_id == target)
    {
        return;
    }
    let actor_id = mount.actor_id.clone();
    crate::ambush::end_native_burning_links(
        state,
        "self",
        &actor_id,
        "Paladin",
        "special mount died during native HP resolution",
    );
    let gear = state
        .companions
        .paladin_mount
        .as_mut()
        .map(|mount| std::mem::take(&mut mount.gear))
        .unwrap_or_default();
    state
        .companions
        .paladin_mount_deaths
        .push(pcgen_core::class_play::PaladinMountDeath {
            actor_id,
            seconds: state.scene.encounter.seconds,
            paladin_level: d.level_in_class("Paladin"),
            source: source.into(),
            dropped_gear: gear,
        });
    facts.push("Special mount death captured at this native HP event's time and Paladin level; thirty-day consequences and dropped-gear manifest recorded.".into());
}

fn return_mount_to_reserve_checked(
    state: &mut pcgen_core::class_play::ClassPlay,
) -> EngineResult<()> {
    let mount = state
        .companions
        .paladin_mount
        .as_mut()
        .ok_or_else(|| EngineError::rule_failure("No special mount is bound"))?;
    if mount.absent_actor.is_some() {
        return Err(EngineError::rule_failure("The mount is already absent"));
    }
    let actor = state
        .scene
        .actors
        .remove(&mount.actor_id)
        .ok_or_else(|| EngineError::missing_evidence("Active mount actor unavailable"))?;
    mount.absent_actor = Some(actor);
    mount.called_until = None;
    if state.combat.tactics.riding_mount.as_deref() == Some(mount.actor_id.as_str()) {
        state.combat.tactics.riding_mount = None;
    }
    Ok(())
}

pub(crate) fn refresh_mount(state: &mut pcgen_core::class_play::ClassPlay) {
    let now = state.scene.encounter.seconds;
    if let Some(mount) = state.companions.paladin_mount.as_ref().filter(|mount| {
        mount.absent_actor.is_none()
            && mount
                .called_until
                .is_some_and(|until| is_active_at(until, now, false, false))
    }) {
        if let Some(actor) = state
            .scene
            .actors
            .get_mut(&mount.actor_id)
            .filter(|actor| !actor.dead)
        {
            actor.creature_type = "magical_beast".into();
        }
    }
    if state
        .companions
        .paladin_mount
        .as_ref()
        .is_some_and(|mount| {
            mount.absent_actor.is_none()
                && (mount
                    .called_until
                    .is_some_and(|until| !is_active_at(until, now, false, false))
                    || state.divine.paladin_fall.is_some()
                    || state
                        .scene
                        .actors
                        .get(&mount.actor_id)
                        .is_some_and(|actor| actor.dead))
        })
    {
        let _ = return_mount_to_reserve_checked(state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{
        class_play::{CombatFacts, HitPoints, SceneActor, SpellDefenses},
        AdvancementFrame,
    };

    fn paladin_draft() -> CharacterDraft {
        let mut d = CharacterDraft {
            alignment: "LG".into(),
            ..CharacterDraft::default()
        };
        for (stat, value) in [
            ("STR", 16),
            ("DEX", 10),
            ("CON", 14),
            ("INT", 10),
            ("WIS", 12),
            ("CHA", 16),
        ] {
            d.stats.insert(stat.into(), value);
        }
        for lvl in 1..=4 {
            d.advancement
                .push(AdvancementFrame::single(lvl, "Paladin", lvl, 10, 0));
        }
        d.class_play.scene.actors.insert(
            "self".into(),
            SceneActor {
                body: TargetBody::Living,
                creature_type: "humanoid".into(),
                dead: false,
                allied: true,
                willing: true,
                unconscious: false,
                x: 0,
                y: 0,
                space: 5,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        d.class_play.scene.health.insert(
            "self".into(),
            HitPoints {
                current: 20,
                maximum: 40,
                temporary: 0,
                stable: true,
            },
        );
        d.class_play.scene.actors.insert(
            "undead".into(),
            SceneActor {
                body: TargetBody::Undead,
                creature_type: "undead".into(),
                dead: false,
                allied: false,
                willing: false,
                unconscious: false,
                x: 5,
                y: 0,
                space: 5,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        d.class_play.scene.health.insert(
            "undead".into(),
            HitPoints {
                current: 30,
                maximum: 30,
                temporary: 0,
                stable: true,
            },
        );
        d.class_play.scene.encounter.combat.insert(
            "undead".into(),
            CombatFacts {
                fear_immune: true,
                touch_ac: 12,
                hit_dice: 4,
                intelligence: 10,
                sense_motive: 0,
                base_attack_bonus: 2,
            },
        );
        d.class_play.scene.defenses.insert(
            "undead".into(),
            SpellDefenses {
                fortitude: 3,
                reflex: 2,
                will: 4,
                spell_resistance: 0,
            },
        );
        d
    }

    #[test]
    fn paladin_lay_on_hands_unifies_pool_clamping_and_undead_damage() {
        let mut pack = pcgen_core::CompiledRulePack::default();
        let mut paladin = pcgen_core::domain::ClassDefinition::new("Paladin", "Paladin");
        paladin.hit_die = "d10".into();
        paladin.attack_progression = pcgen_core::AttackProgression::Full;
        paladin.fortitude = pcgen_core::SaveProgression::Good;
        paladin.reflex = pcgen_core::SaveProgression::Poor;
        paladin.will = pcgen_core::SaveProgression::Poor;
        pack.classes.insert("Paladin".into(), paladin);
        pack.progressions.insert(
            "Paladin".into(),
            pcgen_core::domain::ClassProgression {
                base_attack_bonus: vec![1, 2, 3, 4],
                fortitude: vec![2, 3, 3, 4],
                reflex: vec![0, 0, 1, 1],
                will: vec![0, 0, 1, 1],
                hit_die: "d10".into(),
                ..Default::default()
            },
        );
        let engine = Engine::new(pack);
        let mut d = paladin_draft();

        // Paladin 4 with CHA 16 (+3) has a 12-point daily Lay on Hands pool.
        let pool = engine
            .paladin_lay_on_hands_pool_checked(&d)
            .expect("pool available");
        assert_eq!(pool.capacity, 12);
        assert_eq!(pool.remaining(), 12);

        // Heal self for 5 points -> HP 20 -> 25, 7 points remain.
        let healed = engine
            .paladin_lay_on_hands_checked(
                &d,
                PaladinLayOnHandsRequest {
                    target: "self",
                    points: 5,
                    ..Default::default()
                },
            )
            .expect("living Lay on Hands succeeds");
        assert!(healed.success);
        assert_eq!(healed.state.scene.health["self"].current, 25);
        assert_eq!(healed.state.scene.resources.daily[LAY_ON_HANDS_POOL_KEY], 5);
        d.class_play = healed.state;

        // Missed undead touch spends 0 pool points.
        let missed = engine
            .paladin_lay_on_hands_checked(
                &d,
                PaladinLayOnHandsRequest {
                    target: "undead",
                    points: 7,
                    touch_roll: Some(1),
                    ..Default::default()
                },
            )
            .expect("missed undead touch returns success=false");
        assert!(!missed.success);
        assert_eq!(missed.state.scene.health["undead"].current, 30);
        assert_eq!(missed.state.scene.resources.daily[LAY_ON_HANDS_POOL_KEY], 5);

        // Clamped undead touch hit (requesting 10 with 7 remaining) deals 7 damage and empties pool.
        let hit = engine
            .paladin_lay_on_hands_checked(
                &d,
                PaladinLayOnHandsRequest {
                    target: "undead",
                    points: 10,
                    touch_roll: Some(20),
                    clamp_to_remaining: true,
                    ..Default::default()
                },
            )
            .expect("clamped undead touch hit succeeds");
        assert!(hit.success);
        assert_eq!(hit.state.scene.health["undead"].current, 23);
        assert_eq!(hit.state.scene.resources.daily[LAY_ON_HANDS_POOL_KEY], 12);
    }
}
