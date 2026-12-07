use super::active;
use super::types_specs::{
    mount_present, require_mount_recall_eligibility_checked, MOUNT_DEATH_WINDOW_SECONDS,
};
use crate::{
    class_play::PlayResult,
    primitives::{
        pool::{spend_daily_use, DailyCounter},
        sla::{finish_checked, validate_target_present},
        timed::{checked_expiry, is_active_at, is_elapsed_window_active, SECONDS_PER_HOUR},
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::class_play::{TargetBody, TargetPath};

impl Engine {
    pub fn record_paladin_courage_suppression(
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
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        if suppressed {
            ledger.add_paladin_courage_suppression(source.trim());
        } else if !ledger.remove_paladin_courage_suppression(source.trim()) {
            return Err(EngineError::rule_failure(
                "That Aura of Courage suppression source is not recorded",
            ));
        }
        crate::primitives::sla::finish_ledger_checked(
            state,
            ledger,
            true,
            vec![format!(
                "Aura of Courage suppression {suppressed}: {source}. Only this suppression source changes; the aura remains suppressed while any other source remains. This does not erase independent fear immunity or existing fear effects."
            )],
        )
    }

    pub fn cast_companion_and_mount_spell(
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
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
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
        let mut result = self.cast_companion_spell(
            d,
            request,
            pcgen_core::druid::CompanionSpellMode::ShareSelf,
        )?;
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

    pub fn cast_paladin_mount_spell(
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
        let mut result = self.cast_bound_shared_spell(d, request, mode, target, "paladin-mount")?;
        result.facts.push("Special mount Share Spells: only the master's native spell casting is shared, not an SLA or invocation. Spell costs and action are paid once; the mount's native defenses still apply. Creature-type exclusion alone is waived.".into());
        Ok(result)
    }

    pub fn record_paladin_mount_saves(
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

    pub(crate) fn mount_save_adjustments(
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

    pub fn record_paladin_mount_death(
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

    pub fn release_paladin_mount(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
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

    pub fn bind_paladin_mount(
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

    pub fn call_paladin_mount(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        arrival_clear: bool,
    ) -> EngineResult<PlayResult> {
        crate::rogue_strike::require_synaptic_access(d, "self")?;
        require_mount_recall_eligibility_checked(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::native_charge::require_ordinary_action(d)?;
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
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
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
            2 * SECONDS_PER_HOUR,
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

    pub fn dismiss_paladin_mount(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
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
