//! Core Paladin class actions using persistent weekly resources.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::class_play::TargetPath;
/// Paladin standing is independent of CPsi Divine Mind's Divine Grace grant.
pub(crate) fn standing_allows(d: &CharacterDraft) -> bool {
    d.class_play.divine.paladin_fall.is_none()
        && ["lg", "lawful good"].contains(&d.alignment.trim().to_ascii_lowercase().as_str())
}
pub(crate) fn active(d: &CharacterDraft) -> bool {
    d.level_in_class("Paladin") > 0 && standing_allows(d)
}
fn require_mount_recall_eligibility(d: &CharacterDraft) -> Result<(), String> {
    if let Some(death) = d.class_play.companions.paladin_mount_deaths.last() {
        if d.class_play
            .scene
            .encounter
            .seconds
            .saturating_sub(death.seconds)
            < 30 * 86400
            && d.level_in_class("Paladin") <= death.paladin_level
        {
            return Err("Mount death prevents recall or replacement for thirty days or until a new Paladin level, even after resurrection".into());
        }
    }
    Ok(())
}
/// Same-named Divine Grace grants apply positive Charisma once, not per class.
pub(crate) fn divine_grace_bonus(d: &CharacterDraft, charisma: i32) -> i32 {
    if d.level_in_class("Paladin") >= 2 && active(d)
        || d.level_in_class("Divine Mind") >= 4 && crate::divine_mind::active(d)
    {
        (charisma - 10).div_euclid(2).max(0)
    } else {
        0
    }
}
/// Registered baseline saves include the raw-profile Charisma grace amount;
/// encounter Charisma damage/penalties change its native contribution.
pub(crate) fn divine_grace_save_delta(d: &CharacterDraft, target: &str) -> Result<i32, String> {
    if target == "self" && d.level_in_class("Divine Mind") >= 4 {
        if let Some((included, source)) = &d.class_play.psionics.divine_mind_grace_baseline {
            if !(0..=500).contains(included) || source.trim().is_empty() {
                return Err("Record valid Divine Grace save provenance".into());
            }
            let current = crate::necromancy::score(&d.class_play, target, "CHA")?;
            return Ok(divine_grace_bonus(d, current) - included);
        }
        if d.class_play.psionics.divine_mind_fall.is_some() {
            return Err("Record the Divine Grace contribution already included in registered self saves before resolving an ex-Divine Mind save".into());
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
        .ok_or("Record base Charisma before applying native Divine Grace save changes")?;
    let current = crate::necromancy::score(&d.class_play, target, "CHA")?;
    Ok(divine_grace_bonus(d, current) - divine_grace_bonus(d, base))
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
                        .is_some_and(|until| until > d.class_play.scene.encounter.seconds)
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

impl Engine {
    pub fn record_paladin_courage_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Paladin") < 3 {
            return Err("Aura of Courage requires Paladin 3".into());
        }
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(
                "Identify the specific Aura of Courage suppression source to add or remove".into(),
            );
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
            return Err("That Aura of Courage suppression source is not recorded".into());
        }
        crate::feature_resolution::finish(state,true,vec![format!("Aura of Courage suppression {suppressed}: {source}. Only this suppression source changes; the aura remains suppressed while any other source remains. This does not erase independent fear immunity or existing fear effects.")])
    }
    pub fn cast_companion_and_mount_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
    ) -> Result<PlayResult, String> {
        let mount = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .ok_or("Bind a special mount first")?;
        let target = mount.actor_id.as_str();
        if !mount_present(d, target) {
            return Err(
                "Simultaneous sharing requires the currently called living special mount".into(),
            );
        }
        let companion = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .and_then(|selection| selection.actor_id.as_deref())
            .ok_or("Bind the active animal companion first")?;
        if companion == target {
            return Err("The two native sharing recipients must have distinct identities".into());
        }
        let master = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Mount unavailable")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        if !actor.willing()
            || crate::targeting::distance(master, actor) > 5
            || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
        {
            return Err("The willing mount must be within five feet with line of effect when sharing begins".into());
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
            .ok_or("New companion sharing source unavailable")?;
        let key = format!("{}:paladin-mount", link.master_casting);
        let mut copy = result
            .state
            .scene
            .cast_effects
            .get(&link.master_casting)
            .ok_or("Original shared casting unavailable")?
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
        result.facts.push(format!("One self-cast spell shared independently with animal companion and special mount; extra delivery {key} pays no additional slot, component, XP or action. Each recipient's defenses and continuing five-foot link resolve independently."));
        Ok(result)
    }
    pub fn cast_paladin_mount_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        mode: pcgen_core::druid::CompanionSpellMode,
    ) -> Result<PlayResult, String> {
        let target = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .map(|mount| mount.actor_id.as_str())
            .ok_or("Bind a special mount first")?;
        if !mount_present(d, target) {
            return Err(
                "Share Spells requires the active Paladin's currently called living mount".into(),
            );
        }
        let mut result = self.cast_bound_shared_spell(d, request, mode, target, "paladin-mount")?;
        result.facts.push("Special mount Share Spells: only the master's native spell casting is shared, not an SLA or invocation. Spell costs and action are paid once; the mount's native defenses still apply. Creature-type exclusion alone is waived.".into());
        Ok(result)
    }
    pub fn record_paladin_mount_saves(
        &self,
        d: &CharacterDraft,
        facts: pcgen_core::class_play::PaladinMountSaveFacts,
    ) -> Result<PlayResult, String> {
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
            return Err("Record sourced nonnegative mount base saves and base components already included in its scene totals".into());
        }
        let mut state = d.class_play.clone();
        let mount = state
            .companions
            .paladin_mount
            .as_mut()
            .ok_or("Bind a mount first")?;
        if !state.scene.defenses.contains_key(&mount.actor_id) {
            return Err("Record the mount's scene saving-throw totals first".into());
        }
        mount.save_facts = Some(facts);
        crate::feature_resolution::finish(state,true,vec!["Mount base-save provenance recorded. Share Saving Throws substitutes the higher base only; own abilities and other mount bonuses remain in entered totals. No master Divine Grace, resistance or other total-save bonuses are copied.".into()])
    }
    pub(crate) fn mount_save_adjustments(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<Option<[i32; 3]>, String> {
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
            return Err(snapshot.diagnostics.join("; "));
        }
        let base = crate::bab::derive_base_saves(self.pack(), d, &snapshot.variables)
            .map_err(|error| error.to_string())?;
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
    ) -> Result<PlayResult, String> {
        let mount = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .ok_or("No special mount is bound")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(&mount.actor_id)
            .or(mount.absent_actor.as_ref())
            .ok_or("Mount profile unavailable")?;
        if !actor.dead || source.trim().is_empty() || source.len() > 4000 {
            return Err("Record a sourced actual death of the bound mount".into());
        }
        if d.class_play
            .companions
            .paladin_mount_deaths
            .iter()
            .any(|death| death.actor_id == mount.actor_id)
        {
            return Err("This mount identity already has a death record; resurrection needs its separate lifecycle".into());
        }
        let mut state = d.class_play.clone();
        if mount.absent_actor.is_none() {
            return_mount_to_reserve(&mut state)?;
        }
        let record = state
            .companions
            .paladin_mount
            .as_mut()
            .ok_or("Mount unavailable")?;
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
        crate::feature_resolution::finish(state,true,vec!["Special mount death recorded at the current encounter second and Paladin level; creature disappears, recorded gear is retained in the ground-drop manifest. Replacement requires thirty days or a new Paladin level. The thirty-day attack/weapon-damage penalty is independent of replacement eligibility.".into()])
    }
    pub fn release_paladin_mount(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        require_mount_recall_eligibility(d)?;
        let mount = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .ok_or("No special mount is bound")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(&mount.actor_id)
            .or(mount.absent_actor.as_ref())
            .ok_or("Mount profile unavailable")?;
        if actor.dead {
            let death = d
                .class_play
                .companions
                .paladin_mount_deaths
                .iter()
                .rev()
                .find(|death| death.actor_id == mount.actor_id)
                .ok_or("Record the mount's actual death before replacement")?;
            if d.class_play
                .scene
                .encounter
                .seconds
                .saturating_sub(death.seconds)
                < 30 * 86400
                && d.level_in_class("Paladin") <= death.paladin_level
            {
                return Err("Thirty days must pass or an actual Paladin level must be gained before replacing this dead mount".into());
            }
        } else if mount.absent_actor.is_none() {
            return Err("Dismiss a living mount before releasing it from service".into());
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
        crate::feature_resolution::finish(state,true,vec!["Special mount released; a different sourced mount may be bound. Daily call expenditure and historical death penalties remain unchanged.".into()])
    }
    pub fn bind_paladin_mount(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        gear: Vec<String>,
    ) -> Result<PlayResult, String> {
        require_mount_recall_eligibility(d)?;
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
            return Err("Bind one sourced special mount for an active Paladin 5; replacement/release needs its separate lifecycle".into());
        }
        if d.animal_companion
            .as_ref()
            .and_then(|selection| selection.actor_id.as_deref())
            == Some(target)
        {
            return Err(
                "The special mount cannot reuse the animal companion's actor identity".into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the sourced mount scene profile first")?;
        let hp = d
            .class_play
            .scene
            .health
            .get(target)
            .ok_or("Register the mount's encounter HP first")?;
        if !actor.allied
            || actor.dead
            || actor.body != pcgen_core::class_play::TargetBody::Living
            || hp.maximum <= 0
        {
            return Err("Bind a living allied mount profile with positive maximum HP".into());
        }
        let mut state = d.class_play.clone();
        let actor = state
            .scene
            .actors
            .remove(target)
            .ok_or("Mount profile unavailable")?;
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
        crate::feature_resolution::finish(state,true,vec!["Special mount bound to its sourced profile and recorded gear in the celestial reserve. Registration is not a free calling or a replacement ritual; the absent mount is removed from scene targets.".into()])
    }
    pub fn call_paladin_mount(
        &self,
        d: &CharacterDraft,
        x: i32,
        y: i32,
        arrival_clear: bool,
    ) -> Result<PlayResult, String> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        require_mount_recall_eligibility(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        if !active(d)
            || d.level_in_class("Paladin") < 5
            || !arrival_clear
            || x.unsigned_abs() > 10000
            || y.unsigned_abs() > 10000
        {
            return Err(
                "An active Paladin 5 and an explicitly clear adjacent arrival are required".into(),
            );
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if origin.dead || origin.unconscious || crate::bard::fascinated(d, "self") {
            return Err("The Paladin cannot call the mount".into());
        }
        let mount = d
            .class_play
            .companions
            .paladin_mount
            .as_ref()
            .ok_or("Bind a sourced special mount first")?;
        let mut actor = mount
            .absent_actor
            .clone()
            .ok_or("The mount is already in the scene")?;
        if actor.dead || d.class_play.scene.actors.contains_key(&mount.actor_id) {
            return Err("Calling cannot resurrect a dead mount or overwrite a scene actor".into());
        }
        actor.x = x;
        actor.y = y;
        if crate::targeting::distance(origin, &actor) != 5 {
            return Err("The mount must appear adjacent without overlapping the Paladin".into());
        }
        if d.class_play
            .scene
            .resources
            .daily
            .get("paladin_call_mount")
            .copied()
            .unwrap_or(0)
            > 0
        {
            return Err("The special mount has already been called today".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state)?;
        let hp = state
            .scene
            .health
            .get_mut(&mount.actor_id)
            .ok_or("Mount HP profile unavailable")?;
        hp.current = hp.maximum;
        hp.stable = true;
        actor.unconscious = false;
        actor.creature_type = "magical_beast".into();
        state.scene.actors.insert(mount.actor_id.clone(), actor);
        state.scene.actor_planes.insert(
            mount.actor_id.clone(),
            crate::monk_actions::actor_plane(&d.class_play, "self"),
        );
        state
            .scene
            .resources
            .daily
            .insert("paladin_call_mount".into(), 1);
        let until = state
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(d.level_in_class("Paladin")) * 7200)
            .ok_or("Mount duration overflow")?;
        let record = state
            .companions
            .paladin_mount
            .as_mut()
            .ok_or("Mount unavailable")?;
        record.absent_actor = None;
        record.called_until = Some(until);
        crate::feature_resolution::finish(state,true,vec![format!("Special mount called adjacent with a full-round action; one daily call spent, full current maximum HP restored, recorded gear retained, duration until second {until}. Conjuration (calling), equivalent spell level {}. No automatic mounting or gear transfer.",d.level_in_class("Paladin")/3)])
    }
    pub fn dismiss_paladin_mount(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if !active(d) || actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("A capable active Paladin is required for voluntary dismissal".into());
        }
        if d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| !turn.own_turn_open)
        {
            return Err("Voluntary free-action dismissal requires the Paladin's own turn".into());
        }
        let mut state = d.class_play.clone();
        return_mount_to_reserve(&mut state)?;
        crate::feature_resolution::finish(state,true,vec!["Special mount dismissed as a free action; scene presence and riding link end, recorded identity/gear and daily expenditure persist.".into()])
    }
    pub fn record_paladin_fall(
        &self,
        d: &CharacterDraft,
        reason: pcgen_core::tactics::PaladinFallReason,
        note: &str,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Paladin") == 0
            || d.class_play.divine.paladin_fall.is_some()
            || note.trim().is_empty()
            || note.len() > 4000
        {
            return Err(
                "Record a sourced fall for a Paladin without an existing unresolved fall".into(),
            );
        }
        if reason == pcgen_core::tactics::PaladinFallReason::LostLawfulGoodAlignment
            && ["lg", "lawful good"].contains(&d.alignment.trim().to_ascii_lowercase().as_str())
        {
            return Err(
                "Update the actual alignment before recording loss of lawful-good alignment".into(),
            );
        }
        let mut state = d.class_play.clone();
        state.divine.paladin_fall = Some(pcgen_core::tactics::PaladinFall {
            reason,
            source_note: note.into(),
            recorded_at: state.scene.encounter.seconds,
        });
        state.divine.pending_smite_target = None;
        state.combat.tactics.devoted_inquisitor_save = None;
        crate::feature_resolution::finish(state,true,vec!["Paladin fall recorded. Returning to lawful-good alignment alone does not clear this record; record appropriate completed atonement. Pending Smite Evil declaration cancelled without refunding previously spent uses.".into()])
    }
    pub fn record_paladin_atonement(
        &self,
        d: &CharacterDraft,
        note: &str,
        completed: bool,
    ) -> Result<PlayResult, String> {
        if !completed
            || note.trim().is_empty()
            || note.len() > 4000
            || !["lg", "lawful good"].contains(&d.alignment.trim().to_ascii_lowercase().as_str())
        {
            return Err("Restore lawful-good alignment and record the GM-resolved appropriate atonement before restoring class eligibility".into());
        }
        let mut state = d.class_play.clone();
        let fall = state
            .divine
            .paladin_fall
            .take()
            .ok_or("No recorded fall awaits atonement")?;
        state
            .divine
            .paladin_atonements
            .push(pcgen_core::tactics::PaladinAtonement {
                fall,
                resolution_note: note.into(),
                recorded_at: state.scene.encounter.seconds,
            });
        crate::feature_resolution::finish(state,true,vec!["Completed atonement recorded; native Paladin eligibility restored. Daily/weekly expenditures are unchanged. This records the resolved ritual, not a free casting of Atonement.".into()])
    }
    /// Compatibility entry points require explicit activation evidence through
    /// the extended path. Existing ability damage/drain are not healed.
    pub fn record_disease_cure_minimum(
        &self,
        d: &CharacterDraft,
        index: usize,
        caster_level: u32,
        source: &str,
        actual_rule: bool,
    ) -> Result<PlayResult, String> {
        if !actual_rule
            || caster_level == 0
            || caster_level > 1000
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Record the actual Remove Disease minimum caster level with its rule source; class-level, time-limit and other prerequisites need separate restrictions".into());
        }
        let mut state = d.class_play.clone();
        let case = state
            .divine
            .necromancy
            .diseases
            .get_mut(index)
            .ok_or("Select a current disease case")?;
        case.remove_disease_minimum = Some(pcgen_core::necromancy::DiseaseCureMinimum {
            caster_level,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Recorded Remove Disease minimum CL {caster_level} on disease case {index}. This does not clear any separate cure block, alter disease origin, spend an action or cure disease. Source: {source}")])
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
            target,
            resistance_lowered,
            defensive_die,
            threats_resolved,
            suppressed,
            &[],
        )
    }
    pub fn paladin_remove_disease_with_injuries(
        &self,
        d: &CharacterDraft,
        target: &str,
        resistance_lowered: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        suppressed: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_with_resistance(
            d,
            target,
            resistance_lowered,
            defensive_die,
            threats_resolved,
            suppressed,
            injuries,
            None,
        )
    }
    pub fn paladin_remove_disease_with_resistance(
        &self,
        d: &CharacterDraft,
        target: &str,
        resistance_lowered: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        suppressed: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        sr_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_with_save(
            d,
            target,
            resistance_lowered,
            defensive_die,
            threats_resolved,
            suppressed,
            injuries,
            sr_die,
            false,
            None,
        )
    }
    pub fn paladin_remove_disease_with_save(
        &self,
        d: &CharacterDraft,
        target: &str,
        resistance_lowered: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        suppressed: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        sr_die: Option<u32>,
        save_waived: bool,
        fortitude_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.paladin_remove_disease_with_environment(
            d,
            target,
            resistance_lowered,
            defensive_die,
            threats_resolved,
            suppressed,
            injuries,
            sr_die,
            save_waived,
            fortitude_die,
            &[],
        )
    }
    pub fn paladin_remove_disease_with_environment(
        &self,
        d: &CharacterDraft,
        target: &str,
        resistance_lowered: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        suppressed: bool,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        sr_die: Option<u32>,
        save_waived: bool,
        fortitude_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        crate::combat::require_confusion_spell_allowed(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        let level = d.level_in_class("Paladin");
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if level < 6 || !active(d) {
            return Err("Remove Disease requires an active Paladin of level 6 or higher".into());
        }
        if suppressed
            || d.class_play.scene.encounter.rage.is_some()
            || ["paralyzed", "fascinated", "panicked", "cowering"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("Remove Disease requires an unsuppressed spell-like ability and a capable caster outside Rage".into());
        }
        let caster = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self first")?;
        let recipient = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Unknown recipient")?;
        if caster.dead || caster.unconscious || recipient.dead {
            return Err("A conscious living caster and living recipient are required".into());
        }
        if target != "self"
            && (!recipient.willing
                || crate::targeting::distance(caster, recipient) > caster.touch_reach_feet
                || !matches!(recipient.path, TargetPath::Clear | TargetPath::Obscured))
        {
            return Err(
                "Remove Disease requires a willing recipient within touch reach and line of effect"
                    .into(),
            );
        }
        let caster_level = crate::concentration::default_sla_caster_level(d)?;
        let allowance = level / 3 - 1;
        let key = "paladin_remove_disease";
        let spent = d
            .class_play
            .scene
            .resources
            .weekly
            .get(key)
            .copied()
            .unwrap_or(0);
        if spent >= allowance {
            return Err("No weekly Remove Disease uses remain".into());
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err("Resolve ordinary spell-like activation threats or supply defensive Concentration before Remove Disease".into());
        }
        let mut facts = Vec::new();
        let mut state = d.class_play.clone();
        let mut passed = if let Some(die) = defensive_die {
            let total = self.actual_concentration_total(
                d,
                &mut state,
                die,
                &format!("remove-disease-defensive:{}", d.class_play.revision),
                "Actual defensive Remove Disease activation",
                true,
                &mut facts,
            )?;
            facts.push(format!("Defensive Remove Disease: Concentration {total} vs DC 18; passed {}. Spell level three and eligible Combat Casting included.",total>=18));
            total >= 18
        } else {
            true
        };
        if passed {
            passed =
                self.resolve_sla_activation_injuries(d, &mut state, 3, injuries, &mut facts)?;
        }
        if passed {
            passed =
                self.resolve_sla_environment_checks(d, &mut state, 3, environment, &mut facts)?;
        }
        let before = state.divine.necromancy.diseases.len();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.scene.resources.weekly.insert(key.into(), spent + 1);
        if passed {
            passed = self.resolve_grappled_casting_check(d, &mut state, 3, &mut facts)?;
        }
        if !passed {
            facts.push(format!("Remove Disease activation failed; standard action and weekly use {}/{allowance} remain spent. No disease or condition was cured.",spent+1));
            return crate::feature_resolution::finish(state, false, facts);
        }
        if target != "self" && !resistance_lowered {
            let defense = self.encounter_spell_defenses(d, target)?;
            if self.encounter_protections(d, target)?.spell_immunity {
                facts.push("Remove Disease was blocked by active SR-style spell immunity; standard action and weekly use remain spent. No cure occurred.".into());
                return crate::feature_resolution::finish(state, false, facts);
            }
            if defense.spell_resistance > 0 {
                let die = sr_die.filter(|die| (1..=20).contains(die)).ok_or(
                    "Supply the actual caster-level d20 against nonwaived spell resistance",
                )?;
                let has = |name: &str| {
                    self.pack().entities.iter().any(|entity| {
                        entity.name.eq_ignore_ascii_case(name)
                            && (crate::effects::ability_matches_draft(self.pack(), d, entity)
                                || snapshot.active_abilities.contains(&entity.id.key))
                    })
                };
                let penetration = 2 * i32::from(has("Spell Penetration"))
                    + 2 * i32::from(has("Greater Spell Penetration"));
                let total = i64::from(die) + i64::from(caster_level) + i64::from(penetration);
                facts.push(format!("Remove Disease SR: {die} + SLA caster level {caster_level} + penetration {penetration} = {total} vs {}. Natural 1/20 are not automatic; caster level uses actual HD, negative levels and Hamper Magic, not half Paladin spellcasting level.",defense.spell_resistance));
                if total < i64::from(defense.spell_resistance) {
                    facts.push("Spell resistance prevented every cure; standard action and weekly use remain spent.".into());
                    return crate::feature_resolution::finish(state, false, facts);
                }
            }
        }
        if save_waived {
            if fortitude_die.is_some() {
                return Err(
                    "Choose either voluntary save waiver or an actual Fortitude roll, not both"
                        .into(),
                );
            }
            facts.push("Recipient explicitly forgoes the harmless Fortitude save; willingness to be touched alone did not waive it.".into());
        } else {
            let die = fortitude_die.filter(|die| (1..=20).contains(die)).ok_or(
                "Confirm voluntary save waiver or supply the recipient's actual Fortitude d20",
            )?;
            let charisma = crate::necromancy::score(&d.class_play, "self", "CHA")?;
            let dc = 13i64 + i64::from((charisma - 10).div_euclid(2));
            let spirit = self.spirit_shaman_target_eligibility(d, "self", None)?;
            let bonus = self
                .effective_save_bonus(d, target, pcgen_core::magic::SaveKind::Fortitude)?
                .checked_add(self.spirit_blessing_save_delta(
                    d,
                    target,
                    pcgen_core::magic::SaveKind::Fortitude,
                    Some(spirit),
                )?)
                .ok_or("Remove Disease save bonus overflow")?;
            let saved = crate::feature_resolution::saving_throw_succeeds(d, target, die, bonus, dc);
            facts.push(format!("Remove Disease harmless Fortitude: {die} + {bonus} vs DC {dc}; saved {saved}. SLA DC uses spell level 3 and current Charisma, not Paladin spellcasting Wisdom. Actual spirit-source ward adjustment included when applicable."));
            if saved {
                facts.push("Recipient negated the cure; standard action and weekly use remain spent. Disease and condition records are unchanged.".into());
                return crate::feature_resolution::finish(state, false, facts);
            }
        }
        // Special disease cure restrictions are retained until their separate
        // prerequisite has been resolved and removed from the scene record.
        let blocked = state
            .scene
            .disease_cure_blocks
            .get(target)
            .cloned()
            .unwrap_or_default();
        for case in state
            .divine
            .necromancy
            .diseases
            .iter()
            .filter(|case| case.target == target)
        {
            if let Some(minimum) = &case.remove_disease_minimum {
                if minimum.caster_level == 0 || minimum.source.trim().is_empty() {
                    return Err("Disease cure minimum lacks valid source evidence".into());
                }
                facts.push(format!(
                    "{}: Remove Disease requires CL {}; actual CL {caster_level}; source {}",
                    case.rule.name, minimum.caster_level, minimum.source
                ));
            }
        }
        state.divine.necromancy.diseases.retain(|case| {
            case.target != target
                || blocked
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
                || case.remove_disease_minimum.as_ref().is_some_and(|minimum| {
                    i64::from(caster_level) < i64::from(minimum.caster_level)
                })
        });
        let removed = before - state.divine.necromancy.diseases.len();
        let remaining = state
            .divine
            .necromancy
            .diseases
            .iter()
            .filter(|case| case.target == target)
            .count();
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
        facts.push(format!("Remove Disease: cured {removed} recorded diseases; {remaining} cure-restricted cases remain; weekly uses {}/{allowance}",spent+1));
        facts.push("Existing damage and drain remain; special cure restrictions and reinfection remain possible. A generic diseased marker is cleared only after a recorded cure leaves no disease cases; source-less markers need source-specific resolution. Parasites, unregistered source-spell distractions and source-specific save rerolls remain outside this component path.".into());
        crate::feature_resolution::finish(state, true, facts)
    }
}

pub(crate) fn mount_death_penalty(d: &CharacterDraft) -> i32 {
    if d.class_play
        .companions
        .paladin_mount_deaths
        .iter()
        .any(|death| {
            death.seconds <= d.class_play.scene.encounter.seconds
                && d.class_play.scene.encounter.seconds - death.seconds < 30 * 86400
        })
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

fn return_mount_to_reserve(state: &mut pcgen_core::class_play::ClassPlay) -> Result<(), String> {
    let mount = state
        .companions
        .paladin_mount
        .as_mut()
        .ok_or("No special mount is bound")?;
    if mount.absent_actor.is_some() {
        return Err("The mount is already absent".into());
    }
    let actor = state
        .scene
        .actors
        .remove(&mount.actor_id)
        .ok_or("Active mount actor unavailable")?;
    mount.absent_actor = Some(actor);
    mount.called_until = None;
    if state.combat.tactics.riding_mount.as_deref() == Some(mount.actor_id.as_str()) {
        state.combat.tactics.riding_mount = None;
    }
    Ok(())
}
pub(crate) fn refresh_mount(state: &mut pcgen_core::class_play::ClassPlay) {
    if let Some(mount) = state.companions.paladin_mount.as_ref().filter(|mount| {
        mount.absent_actor.is_none()
            && mount
                .called_until
                .is_some_and(|until| until > state.scene.encounter.seconds)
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
                    .is_some_and(|until| until <= state.scene.encounter.seconds)
                    || state.divine.paladin_fall.is_some()
                    || state
                        .scene
                        .actors
                        .get(&mount.actor_id)
                        .is_some_and(|actor| actor.dead))
        })
    {
        let _ = return_mount_to_reserve(state);
    }
}

impl Engine {
    pub fn declare_smite_evil(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<PlayResult, String> {
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Paladin");
        if level == 0 || !active(d) {
            return Err("Smite Evil requires an active Paladin".into());
        }
        if !d.class_play.scene.actors.contains_key(target)
            || !d.class_play.scene.actor_evil.contains_key(target)
        {
            return Err("Record the target and its evil alignment fact first".into());
        }
        let total = (1 + level / 5).min(5);
        if d.class_play
            .scene
            .resources
            .daily
            .get("paladin_smite_evil")
            .copied()
            .unwrap_or(0)
            >= total
        {
            return Err("No Smite Evil uses remain".into());
        }
        if d.class_play.divine.pending_smite_target.is_some() {
            return Err("A smite is already declared".into());
        }
        let mut state = d.class_play.clone();
        state.divine.pending_smite_target = Some(target.into());
        state.combat.tactics.devoted_inquisitor_save = None;
        state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
        Ok(PlayResult {state,success:true,facts:vec!["Smite Evil declared for the next melee attack against this target; that attack consumes the daily use even on a miss or a non-evil target.".into()]})
    }
}
