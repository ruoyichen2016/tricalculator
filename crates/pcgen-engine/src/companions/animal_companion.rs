//! Native SRD animal companion qualification and advancement.
//! Sources: SRD Druid / Animal Companion and Ranger / Animal Companion.
#[path = "subordinates.rs"]
pub mod subordinates;

use crate::{CharacterDraft, Engine};
use pcgen_core::druid::{AnimalCompanionGrowth, AnimalCompanionSelection};
pub use pcgen_engine_core::play_queries::animal_companion::CORE_ANIMAL_COMPANIONS;
pub(crate) use pcgen_engine_core::play_queries::animal_companion::{
    companion_master_level, shared_delivery_active,
};

#[derive(Debug, Clone, Copy)]
pub struct HandleAnimalCompanionRequest {
    pub trick: pcgen_core::druid::CompanionTrick,
    pub roll: u32,
    pub push: bool,
    pub known_normally: bool,
    pub command_received: bool,
    pub physically_capable: bool,
    pub injured: bool,
}

/// Close the damage-transfer evidence at an actual native death event. This
/// does not release the companion, start replacement or change its selection.
pub(crate) fn capture_companion_link_death(
    d: &CharacterDraft,
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
) {
    if !d
        .animal_companion
        .as_ref()
        .is_some_and(|selection| selection.actor_id.as_deref() == Some(target))
        || !state
            .scene
            .actors
            .get(target)
            .is_some_and(|actor| actor.dead)
    {
        return;
    }
    for class_id in ["Druid", "Ranger"] {
        crate::ambush::end_native_burning_links(
            state,
            "self",
            target,
            class_id,
            "animal companion died during native HP resolution",
        );
    }
}

pub(crate) fn refresh_shared_spells(state: &mut pcgen_core::class_play::ClassPlay) {
    let broken = state
        .companions
        .companion_shared_spells
        .iter()
        .filter(|(_, link)| !link.ended && link.range_limited)
        .filter(|(casting, _)| !shared_delivery_active(state, casting))
        .map(|(casting, link)| (casting.clone(), link.companion.clone()))
        .collect::<Vec<_>>();
    for (casting, target) in broken {
        if let Some(link) = state.companions.companion_shared_spells.get_mut(&casting) {
            link.ended = true;
        }
        if let Some(effect) = state.scene.cast_effects.get_mut(&casting) {
            effect.ended = true;
        }
        crate::spellthief_effect::end_source_target_effects(state, &casting, &target);
    }
}

impl Engine {
    /// Record an already adjudicated end of one recipient's shared delivery.
    pub fn record_shared_delivery_ended(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        if source.trim().is_empty() || source.len() > 2000 {
            return Err("Record the adjudicated source ending this shared delivery".into());
        }
        let link = d
            .class_play
            .companions
            .companion_shared_spells
            .get(casting)
            .ok_or("Select a recorded companion or mount delivery")?;
        if link.ended {
            return Err("This shared delivery has already ended".into());
        }
        let target = link.companion.clone();
        let mut state = d.class_play.clone();
        crate::spellthief_effect::end_source_target_effects(&mut state, casting, &target);
        state
            .companions
            .companion_shared_end_reasons
            .insert(casting.into(), source.trim().into());
        crate::feature_resolution::finish(state,true,vec![format!("Shared delivery {casting} for {target} ended: {source}. Only this recipient copy and its borrowed effects end; no master/other-recipient effect is erased, casting cost refunded, or action spent for recording this external resolution.")])
    }

    pub fn allocate_companion_skills(
        &self,
        d: &CharacterDraft,
        hit_dice: u32,
        purchases: std::collections::BTreeMap<String, u32>,
    ) -> Result<CharacterDraft, String> {
        let selection = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .ok_or("No active companion")?;
        let base = selection
            .base_profile
            .as_ref()
            .ok_or("Record the base creature profile first")?;
        let total = base.hit_dice + self.animal_companion_growth(d, selection)?.bonus_hit_dice;
        let next = (base.hit_dice + 1..=total).find(|hd| !base.skill_allocations.contains_key(hd));
        if next != Some(hit_dice) {
            return Err(
                "Allocate the next unrecorded bonus Hit Die's skill points in order".into(),
            );
        }
        if (base.hit_dice + 1..=hit_dice)
            .any(|hd| hd % 4 == 0 && !base.ability_increases.contains_key(&hd))
        {
            return Err(
                "Record acquired ability increases before allocating this HD's skills".into(),
            );
        }
        let mut canonical = std::collections::BTreeMap::new();
        for (name, points) in purchases {
            let definition = self
                .pack()
                .skills
                .values()
                .find(|skill| {
                    skill.name.eq_ignore_ascii_case(name.trim())
                        || skill.id.eq_ignore_ascii_case(name.trim())
                })
                .ok_or("Unknown companion skill")?;
            if points == 0
                || points > 1000
                || canonical.insert(definition.name.clone(), points).is_some()
            {
                return Err(
                    "Each purchased skill must occur once with positive point expenditure".into(),
                );
            }
        }
        let mut result = d.clone();
        result
            .animal_companion
            .as_mut()
            .and_then(|selection| selection.base_profile.as_mut())
            .ok_or("No companion profile")?
            .skill_allocations
            .insert(hit_dice, canonical);
        self.animal_companion_statistics(
            &result,
            result.animal_companion.as_ref().ok_or("No companion")?,
        )?;
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(result)
    }

    pub fn select_companion_ability_increase(
        &self,
        d: &CharacterDraft,
        hit_dice: u32,
        ability: pcgen_core::druid::CompanionAbility,
    ) -> Result<CharacterDraft, String> {
        let selection = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .ok_or("No active companion")?;
        let growth = self.animal_companion_growth(d, selection)?;
        let base = selection
            .base_profile
            .as_ref()
            .ok_or("Record the companion's base profile first")?;
        if !hit_dice.is_multiple_of(4)
            || hit_dice <= base.hit_dice
            || hit_dice > base.hit_dice + growth.bonus_hit_dice
        {
            return Err(
                "Select an acquired four-HD ability increase beyond the base creature's HD".into(),
            );
        }
        if base.ability_increases.contains_key(&hit_dice) {
            return Err("This acquired ability increase is already recorded".into());
        }
        let mut result = d.clone();
        result
            .animal_companion
            .as_mut()
            .and_then(|selection| selection.base_profile.as_mut())
            .ok_or("No companion profile")?
            .ability_increases
            .insert(hit_dice, ability);
        self.animal_companion_statistics(
            &result,
            result.animal_companion.as_ref().ok_or("No companion")?,
        )?;
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(result)
    }

    pub fn configure_companion_base_profile(
        &self,
        d: &CharacterDraft,
        mut base: pcgen_core::druid::CompanionBaseProfile,
    ) -> Result<CharacterDraft, String> {
        let mut result = d.clone();
        let selection = result
            .animal_companion
            .as_mut()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .ok_or("No active companion")?;
        if let Some(existing) = &selection.base_profile {
            if existing.hit_dice != base.hit_dice
                && (!existing.ability_increases.is_empty()
                    || !existing.skill_allocations.is_empty())
            {
                return Err("Changing base HD would invalidate acquired ability history".into());
            }
            base.ability_increases = existing.ability_increases.clone();
            base.skill_allocations = existing.skill_allocations.clone();
            base.feat_acquisitions = existing.feat_acquisitions.clone();
        }
        selection.base_profile = Some(base);
        self.animal_companion_statistics(
            &result,
            result.animal_companion.as_ref().ok_or("No companion")?,
        )?;
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(result)
    }

    /// Cast once and record a separate companion delivery. Only ordinary spells
    /// enter here; the item and spell-like-ability paths are intentionally separate.
    pub fn cast_companion_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        mode: pcgen_core::druid::CompanionSpellMode,
    ) -> Result<crate::class_play::PlayResult, String> {
        let selection = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .ok_or("No active animal companion")?;
        self.animal_companion_growth(d, selection)?;
        let target = selection
            .actor_id
            .as_deref()
            .ok_or("Bind the companion to a scene actor first")?;
        self.cast_bound_shared_spell(d, request, mode, target, "animal-companion")
    }
    pub(crate) fn cast_bound_shared_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        mode: pcgen_core::druid::CompanionSpellMode,
        target: &str,
        identity_suffix: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        use pcgen_core::{
            druid::{CompanionSharedSpell, CompanionSpellMode},
            magic::SpellRange,
        };
        if request.tapestry || request.quiescent {
            return Err("Native companion/mount Share Spells does not combine with tapestry or dormant storage".into());
        }
        let companion = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Companion actor unavailable")?;
        let master = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        let limit = if mode == CompanionSpellMode::ShareSelf {
            5
        } else {
            master.touch_reach_feet
        };
        if companion.dead
            || !companion.willing()
            || crate::targeting::distance(master, companion) > limit
            || !matches!(
                companion.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err("A willing companion must be within sharing/touch range with a clear path of effect".into());
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|definition| {
                definition.name.eq_ignore_ascii_case(&request.spell)
                    || definition.id.eq_ignore_ascii_case(&request.spell)
            })
            .ok_or("Unknown shared spell")?;
        if definition
            .profile
            .damage
            .as_ref()
            .is_some_and(|damage| damage.area)
        {
            return Err("An area-damage spell that merely includes the master is not a spell cast on the master for Share Spells".into());
        }
        if mode == CompanionSpellMode::PersonalInstead
            && !matches!(&definition.profile.range, SpellRange::Personal)
        {
            return Err(
                "Casting on the companion instead requires a Personal spell targeting the caster"
                    .into(),
            );
        }
        let duration = definition
            .profile
            .duration
            .as_deref()
            .ok_or("Shared spell duration data is required")?;
        let range_limited = mode == CompanionSpellMode::ShareSelf
            && !duration.eq_ignore_ascii_case("Instantaneous");
        let mut own = request.clone();
        own.target = Some("self".into());
        let mut result = self.cast_and_record(d, &own)?;
        if !result.success {
            return Ok(result);
        }
        let original = result
            .state
            .scene
            .cast_effects
            .keys()
            .find(|id| !d.class_play.scene.cast_effects.contains_key(*id))
            .cloned()
            .ok_or("New casting record unavailable")?;
        let companion_casting = if mode == CompanionSpellMode::ShareSelf {
            let key = format!("{original}:{identity_suffix}");
            let mut copy = result
                .state
                .scene
                .cast_effects
                .get(&original)
                .ok_or("Casting unavailable")?
                .clone();
            copy.bound_target = Some(target.into());
            copy.requires_touch = false;
            copy.resolved.clear();
            if let Some(targeting) = &mut copy.targeting {
                targeting.creature_types.clear();
            }
            result.state.scene.cast_effects.insert(key.clone(), copy);
            result
                .state
                .scene
                .cast_effects
                .get_mut(&original)
                .ok_or("Casting unavailable")?
                .bound_target = Some("self".into());
            if let Some(plane) = result.state.scene.casting_planes.get(&original).copied() {
                result.state.scene.casting_planes.insert(key.clone(), plane);
            }
            key
        } else {
            let effect = result
                .state
                .scene
                .cast_effects
                .get_mut(&original)
                .ok_or("Casting unavailable")?;
            effect.bound_target = Some(target.into());
            if let Some(targeting) = &mut effect.targeting {
                targeting.creature_types.clear();
            }
            original.clone()
        };
        result.state.companions.companion_shared_spells.insert(
            companion_casting.clone(),
            CompanionSharedSpell {
                familiar: false,
                companion: target.into(),
                master_casting: original,
                range_limited,
                ended: false,
            },
        );
        result.facts.push(format!("Share Spells: companion delivery {companion_casting}; one spell's costs paid. Five-foot continuing range limit: {range_limited}. Companion defenses remain to be resolved."));
        Ok(result)
    }

    pub(crate) fn bound_companion_growth(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<Option<AnimalCompanionGrowth>, String> {
        let Some(selection) = d.animal_companion.as_ref().filter(|selection| {
            !d.class_play.companions.animal_companion_retired
                && selection.actor_id.as_deref() == Some(target)
        }) else {
            return Ok(None);
        };
        let (_, deduction, _, _) = CORE_ANIMAL_COMPANIONS
            .iter()
            .find(|(name, _, _, _)| name.eq_ignore_ascii_case(selection.species.trim()))
            .ok_or("Unknown Core I animal companion species")?;
        if companion_master_level(d) <= *deduction {
            return Ok(None);
        }
        self.animal_companion_growth(d, selection).map(Some)
    }

    /// Additional morale only, after unconditional morale already in the save.
    pub fn companion_devotion_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        enchantment: bool,
    ) -> Result<i32, String> {
        if !enchantment
            || !self
                .bound_companion_growth(d, target)?
                .is_some_and(|growth| growth.devotion)
        {
            return Ok(0);
        }
        Ok((4 - crate::feature_resolution::save_morale_component(
            d,
            target,
            pcgen_core::magic::SaveKind::Will,
        ))
        .max(0))
    }

    pub(crate) fn companion_spell_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: pcgen_core::magic::SaveKind,
    ) -> Result<i32, String> {
        if save != pcgen_core::magic::SaveKind::Will
            || self.bound_companion_growth(d, target)?.is_none()
        {
            return Ok(0);
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|definition| {
                definition.name.eq_ignore_ascii_case(spell)
                    || definition.id.eq_ignore_ascii_case(spell)
            })
            .ok_or("Unknown companion save spell")?;
        self.companion_devotion_save_bonus(
            d,
            target,
            definition.school.eq_ignore_ascii_case("Enchantment"),
        )
    }

    /// Explicit nonspell enchantment save. Applying the source effect after the
    /// result remains the caller's responsibility.
    pub fn companion_enchantment_save(
        &self,
        d: &CharacterDraft,
        target: &str,
        dc: i32,
        roll: u32,
    ) -> Result<crate::class_play::PlayResult, String> {
        if self.bound_companion_growth(d, target)?.is_none() || !(1..=20).contains(&roll) || dc < 0
        {
            return Err(
                "Choose the bound companion, a nonnegative DC and a d20 from 1 to 20".into(),
            );
        }
        let extra = self.companion_devotion_save_bonus(d, target, true)?;
        let bonus =
            crate::feature_resolution::save_bonus(d, target, pcgen_core::magic::SaveKind::Will)?
                + extra;
        let saved =
            crate::feature_resolution::saving_throw_succeeds(d, target, roll, bonus, i64::from(dc));
        crate::feature_resolution::finish(d.class_play.clone(),saved,vec![format!(
            "Companion enchantment Will save: {roll} + {bonus} vs DC {dc}; saved {saved}. Devotion additional morale +{extra}.")])
    }

    pub fn learn_companion_bonus_trick(
        &self,
        d: &CharacterDraft,
        trick: pcgen_core::druid::CompanionTrick,
        has_scent: bool,
    ) -> Result<CharacterDraft, String> {
        use pcgen_core::druid::CompanionTrick;
        if d.class_play.companions.animal_companion_retired {
            return Err("No active animal companion".into());
        }
        let selected = d
            .animal_companion
            .as_ref()
            .ok_or("Configure an animal companion first")?;
        let growth = self.animal_companion_growth(d, selected)?;
        if selected.bonus_tricks.len() >= growth.bonus_tricks as usize
            || selected.bonus_tricks.contains(&trick)
        {
            return Err("No unused bonus trick slot, or this trick is already selected".into());
        }
        if trick == CompanionTrick::AttackAllCreatures
            && !selected.bonus_tricks.contains(&CompanionTrick::Attack)
        {
            return Err(
                "Select Attack first; attacking all creatures consumes a second trick slot".into(),
            );
        }
        if trick == CompanionTrick::Track && !has_scent {
            return Err("Track requires the companion to have scent".into());
        }
        let mut result = d.clone();
        result
            .animal_companion
            .as_mut()
            .ok_or("No animal companion")?
            .bonus_tricks
            .push(trick);
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(result)
    }

    pub fn handle_animal_companion(
        &self,
        d: &CharacterDraft,
        request: HandleAnimalCompanionRequest,
    ) -> Result<crate::class_play::PlayResult, String> {
        let HandleAnimalCompanionRequest {
            trick,
            roll,
            push,
            known_normally,
            command_received,
            physically_capable,
            injured,
        } = request;
        crate::monk_actions::require_action_available(d)?;
        let selected = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .ok_or("No active companion")?;
        self.animal_companion_growth(d, selected)?;
        let actor_id = selected
            .actor_id
            .as_deref()
            .ok_or("Bind the companion to a scene actor first")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(actor_id)
            .ok_or("Companion scene actor is unavailable")?;
        let master = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if master.dead
            || master.unconscious
            || crate::bard::fascinated(d, "self")
            || actor.dead
            || actor.unconscious
            || !command_received
            || !physically_capable
            || !(1..=20).contains(&roll)
        {
            return Err("The companion must be conscious, receive a feasible command, and have a valid check die".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", actor_id)?;
        let known = known_normally || selected.bonus_tricks.contains(&trick);
        if !push && !known {
            return Err("An unknown trick requires pushing the companion".into());
        }
        let total = self.skill_check_total(d, "Handle Animal", Some(roll), false)? + 4;
        let bonus = total - i64::from(roll);
        let hurt = injured
            || d.class_play
                .scene
                .health
                .get(actor_id)
                .is_some_and(|hp| hp.current < hp.maximum)
            || d.class_play
                .divine
                .necromancy
                .actors
                .get(actor_id)
                .is_some_and(|facts| facts.damage.values().any(|damage| *damage > 0));
        let dc = (if push { 25 } else { 10 }) + if hurt { 2 } else { 0 };
        let success = total >= i64::from(dc);
        crate::feature_resolution::finish(d.class_play.clone(),success,vec![format!(
            "Link: Handle Animal {roll} + {bonus} vs DC {dc}; success {success}. {} spent. On success the companion performs the command on its next action.",
            if push {"Move action"} else {"Free action"})])
    }

    pub fn begin_companion_ceremony(
        &self,
        d: &CharacterDraft,
        selection: AnimalCompanionSelection,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        self.animal_companion_growth(d, &selection)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("A conscious, unfascinated character is required to begin prayer".into());
        }
        if d.class_play.companions.companion_ceremony.is_some() {
            return Err("A companion ceremony is already in progress".into());
        }
        let mut state = d.class_play.clone();
        let started = state.scene.encounter.seconds;
        let completes_at = started.checked_add(86400).ok_or("Time overflow")?;
        if let Some(old) = d
            .animal_companion
            .as_ref()
            .and_then(|selection| selection.actor_id.as_deref())
        {
            for class_id in ["Druid", "Ranger"] {
                crate::ambush::end_native_burning_links(
                    &mut state,
                    "self",
                    old,
                    class_id,
                    "animal companion released before replacement ceremony",
                );
            }
        }
        state.companions.animal_companion_retired = true;
        state.companions.companion_ceremony = Some(pcgen_core::druid::CompanionCeremony {
            selection,
            started,
            completes_at,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Old companion released or recorded deceased; uninterrupted prayer must continue until encounter second {completes_at}.")])
    }

    pub fn interrupt_companion_ceremony(
        &self,
        d: &CharacterDraft,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        state
            .companions
            .companion_ceremony
            .take()
            .ok_or("No companion ceremony is in progress")?;
        crate::feature_resolution::finish(state,false,vec!["Companion prayer interrupted; a fresh 24-hour ceremony is required. The released companion remains inactive.".into()])
    }

    pub fn complete_companion_ceremony(
        &self,
        d: &CharacterDraft,
        uninterrupted: bool,
    ) -> Result<CharacterDraft, String> {
        crate::monk_actions::require_action_available(d)?;
        let ceremony = d
            .class_play
            .companions
            .companion_ceremony
            .as_ref()
            .ok_or("No companion ceremony is in progress")?;
        if !uninterrupted || d.class_play.scene.encounter.seconds < ceremony.completes_at {
            return Err(
                "Completion requires 24 elapsed hours and confirmation of uninterrupted prayer"
                    .into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious {
            return Err("An incapacitated character cannot complete the ceremony".into());
        }
        self.configure_animal_companion(d, ceremony.selection.clone())
    }

    /// Character configuration, not an in-world replacement ceremony.
    pub fn configure_animal_companion(
        &self,
        d: &CharacterDraft,
        selection: AnimalCompanionSelection,
    ) -> Result<CharacterDraft, String> {
        self.animal_companion_growth(d, &selection)?;
        let mut result = d.clone();
        let mut selection = selection;
        if let Some(existing) = d
            .animal_companion
            .as_ref()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
        {
            if existing.species.eq_ignore_ascii_case(&selection.species) {
                selection.bonus_tricks = existing.bonus_tricks.clone();
                selection.base_profile = existing.base_profile.clone();
            }
        }
        if selection
            .actor_id
            .as_deref()
            .is_some_and(|id| id == "self" || !d.class_play.scene.actors.contains_key(id))
        {
            return Err("Choose a registered companion actor other than self".into());
        }
        result.animal_companion = Some(selection);
        result.class_play.companions.companion_ceremony = None;
        result.class_play.companions.animal_companion_retired = false;
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(result)
    }
}
