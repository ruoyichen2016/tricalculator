//! Native SRD animal companion qualification and advancement.
//! Sources: SRD Druid / Animal Companion and Ranger / Animal Companion.
#[path = "subordinates.rs"]
pub mod subordinates;

use self::subordinates::bond_lifecycle::{self as bond, LegacyResultExt, OptionErrExt};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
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
    bond::close_subordinate_burning_links(
        state,
        target,
        &["Druid", "Ranger"],
        "animal companion died during native HP resolution",
    );
}

pub(crate) fn refresh_shared_spells(state: &mut pcgen_core::class_play::ClassPlay) {
    bond::refresh_shared_deliveries(state);
}

impl Engine {
    /// Record an already adjudicated end of one recipient's shared delivery.
    pub fn record_shared_delivery_ended(
        &self,
        d: &CharacterDraft,
        casting: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let trimmed = bond::require_bounded_text(
            source,
            2000,
            "Record the adjudicated source ending this shared delivery",
        )?;
        let link = d
            .class_play
            .companions
            .companion_shared_spells
            .get(casting)
            .ok_input("Select a recorded companion or mount delivery")?;
        bond::reject_rule(link.ended, "This shared delivery has already ended")?;
        let target = link.companion.clone();
        let mut state = d.class_play.clone();
        crate::spellthief_effect::end_source_target_effects(&mut state, casting, &target);
        state
            .companions
            .companion_shared_end_reasons
            .insert(casting.into(), trimmed.into());
        bond::finish_checked(state, true, vec![format!("Shared delivery {casting} for {target} ended: {source}. Only this recipient copy and its borrowed effects end; no master/other-recipient effect is erased, casting cost refunded, or action spent for recording this external resolution.")])
    }

    pub fn allocate_companion_skills(
        &self,
        d: &CharacterDraft,
        hit_dice: u32,
        purchases: std::collections::BTreeMap<String, u32>,
    ) -> EngineResult<CharacterDraft> {
        let selection = bond::require_active_animal_companion(d, "No active companion")?;
        let base = selection
            .base_profile
            .as_ref()
            .ok_evidence("Record the base creature profile first")?;
        let total = base.hit_dice
            + self
                .animal_companion_growth_checked(d, selection)?
                .bonus_hit_dice;
        let next = (base.hit_dice + 1..=total).find(|hd| !base.skill_allocations.contains_key(hd));
        bond::reject_rule(
            next != Some(hit_dice),
            "Allocate the next unrecorded bonus Hit Die's skill points in order",
        )?;
        bond::reject_rule(
            (base.hit_dice + 1..=hit_dice)
                .any(|hd| hd % 4 == 0 && !base.ability_increases.contains_key(&hd)),
            "Record acquired ability increases before allocating this HD's skills",
        )?;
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
                .ok_input("Unknown companion skill")?;
            bond::reject_input(
                points == 0
                    || points > 1000
                    || canonical.insert(definition.name.clone(), points).is_some(),
                "Each purchased skill must occur once with positive point expenditure",
            )?;
        }
        let mut result = d.clone();
        result
            .animal_companion
            .as_mut()
            .and_then(|selection| selection.base_profile.as_mut())
            .ok_rule("No companion profile")?
            .skill_allocations
            .insert(hit_dice, canonical);
        self.animal_companion_statistics_checked(
            &result,
            result.animal_companion.as_ref().ok_rule("No companion")?,
        )?;
        bond::bump_revision(&mut result.class_play)?;
        Ok(result)
    }

    pub fn select_companion_ability_increase(
        &self,
        d: &CharacterDraft,
        hit_dice: u32,
        ability: pcgen_core::druid::CompanionAbility,
    ) -> EngineResult<CharacterDraft> {
        let selection = bond::require_active_animal_companion(d, "No active companion")?;
        let growth = self.animal_companion_growth_checked(d, selection)?;
        let base = selection
            .base_profile
            .as_ref()
            .ok_evidence("Record the companion's base profile first")?;
        bond::reject_rule(
            !hit_dice.is_multiple_of(4)
                || hit_dice <= base.hit_dice
                || hit_dice > base.hit_dice + growth.bonus_hit_dice,
            "Select an acquired four-HD ability increase beyond the base creature's HD",
        )?;
        bond::reject_rule(
            base.ability_increases.contains_key(&hit_dice),
            "This acquired ability increase is already recorded",
        )?;
        let mut result = d.clone();
        result
            .animal_companion
            .as_mut()
            .and_then(|selection| selection.base_profile.as_mut())
            .ok_rule("No companion profile")?
            .ability_increases
            .insert(hit_dice, ability);
        self.animal_companion_statistics_checked(
            &result,
            result.animal_companion.as_ref().ok_rule("No companion")?,
        )?;
        bond::bump_revision(&mut result.class_play)?;
        Ok(result)
    }

    pub fn configure_companion_base_profile(
        &self,
        d: &CharacterDraft,
        mut base: pcgen_core::druid::CompanionBaseProfile,
    ) -> EngineResult<CharacterDraft> {
        let mut result = d.clone();
        let selection = result
            .animal_companion
            .as_mut()
            .filter(|_| !d.class_play.companions.animal_companion_retired)
            .ok_rule("No active companion")?;
        if let Some(existing) = &selection.base_profile {
            bond::reject_rule(
                existing.hit_dice != base.hit_dice
                    && (!existing.ability_increases.is_empty()
                        || !existing.skill_allocations.is_empty()),
                "Changing base HD would invalidate acquired ability history",
            )?;
            base.ability_increases = existing.ability_increases.clone();
            base.skill_allocations = existing.skill_allocations.clone();
            base.feat_acquisitions = existing.feat_acquisitions.clone();
        }
        selection.base_profile = Some(base);
        self.animal_companion_statistics_checked(
            &result,
            result.animal_companion.as_ref().ok_rule("No companion")?,
        )?;
        bond::bump_revision(&mut result.class_play)?;
        Ok(result)
    }

    /// Cast once and record a separate companion delivery. Only ordinary spells
    /// enter here; the item and spell-like-ability paths are intentionally separate.
    pub fn cast_companion_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        mode: pcgen_core::druid::CompanionSpellMode,
    ) -> EngineResult<PlayResult> {
        let selection = bond::require_active_animal_companion(d, "No active animal companion")?;
        self.animal_companion_growth_checked(d, selection)?;
        let target = selection
            .actor_id
            .as_deref()
            .ok_evidence("Bind the companion to a scene actor first")?;
        self.cast_bound_shared_spell(d, request, mode, target, "animal-companion")
    }

    pub(crate) fn cast_bound_shared_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        mode: pcgen_core::druid::CompanionSpellMode,
        target: &str,
        identity_suffix: &str,
    ) -> EngineResult<PlayResult> {
        let range_limited = bond::validate_share_spell_request(self, d, request, mode, target)?;
        let mut own = request.clone();
        own.target = Some("self".into());
        let mut result = self.cast_and_record(d, &own).into_engine()?;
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
            .ok_rule("New casting record unavailable")?;
        let companion_casting = bond::attach_shared_delivery(
            &mut result.state,
            &original,
            target,
            identity_suffix,
            false,
            range_limited,
            mode,
        )?;
        result.facts.push(format!(
            "Share Spells: companion delivery {companion_casting}; one spell's costs paid. Five-foot continuing range limit: {range_limited}. Companion defenses remain to be resolved."
        ));
        Ok(result)
    }

    pub(crate) fn bound_companion_growth(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<Option<AnimalCompanionGrowth>> {
        let Some(selection) = d.animal_companion.as_ref().filter(|selection| {
            !d.class_play.companions.animal_companion_retired
                && selection.actor_id.as_deref() == Some(target)
        }) else {
            return Ok(None);
        };
        let (_, deduction, _, _) = CORE_ANIMAL_COMPANIONS
            .iter()
            .find(|(name, _, _, _)| name.eq_ignore_ascii_case(selection.species.trim()))
            .ok_input("Unknown Core I animal companion species")?;
        if companion_master_level(d) <= *deduction {
            return Ok(None);
        }
        self.animal_companion_growth_checked(d, selection).map(Some)
    }

    /// Additional morale only, after unconditional morale already in the save.
    pub fn companion_devotion_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        enchantment: bool,
    ) -> EngineResult<i32> {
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
    ) -> EngineResult<i32> {
        if save != pcgen_core::magic::SaveKind::Will
            || self.bound_companion_growth(d, target)?.is_none()
        {
            return Ok(0);
        }
        let definition = bond::find_spell(self, spell, "Unknown companion save spell")?;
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
    ) -> EngineResult<PlayResult> {
        bond::reject_input(
            self.bound_companion_growth(d, target)?.is_none()
                || !(1..=20).contains(&roll)
                || dc < 0,
            "Choose the bound companion, a nonnegative DC and a d20 from 1 to 20",
        )?;
        let extra = self.companion_devotion_save_bonus(d, target, true)?;
        let bonus =
            crate::feature_resolution::save_bonus(d, target, pcgen_core::magic::SaveKind::Will)
                .into_engine()?
                + extra;
        let saved =
            crate::feature_resolution::saving_throw_succeeds(d, target, roll, bonus, i64::from(dc));
        bond::finish_checked(d.class_play.clone(), saved, vec![format!(
            "Companion enchantment Will save: {roll} + {bonus} vs DC {dc}; saved {saved}. Devotion additional morale +{extra}."
        )])
    }

    pub fn learn_companion_bonus_trick(
        &self,
        d: &CharacterDraft,
        trick: pcgen_core::druid::CompanionTrick,
        has_scent: bool,
    ) -> EngineResult<CharacterDraft> {
        use pcgen_core::druid::CompanionTrick;
        bond::reject_rule(
            d.class_play.companions.animal_companion_retired,
            "No active animal companion",
        )?;
        let selected = d
            .animal_companion
            .as_ref()
            .ok_rule("Configure an animal companion first")?;
        let growth = self.animal_companion_growth_checked(d, selected)?;
        bond::reject_rule(
            selected.bonus_tricks.len() >= growth.bonus_tricks as usize
                || selected.bonus_tricks.contains(&trick),
            "No unused bonus trick slot, or this trick is already selected",
        )?;
        bond::reject_rule(
            trick == CompanionTrick::AttackAllCreatures
                && !selected.bonus_tricks.contains(&CompanionTrick::Attack),
            "Select Attack first; attacking all creatures consumes a second trick slot",
        )?;
        bond::reject_rule(
            trick == CompanionTrick::Track && !has_scent,
            "Track requires the companion to have scent",
        )?;
        let mut result = d.clone();
        result
            .animal_companion
            .as_mut()
            .ok_rule("No animal companion")?
            .bonus_tricks
            .push(trick);
        bond::bump_revision(&mut result.class_play)?;
        Ok(result)
    }

    pub fn handle_animal_companion(
        &self,
        d: &CharacterDraft,
        request: HandleAnimalCompanionRequest,
    ) -> EngineResult<PlayResult> {
        let HandleAnimalCompanionRequest {
            trick,
            roll,
            push,
            known_normally,
            command_received,
            physically_capable,
            injured,
        } = request;
        crate::monk_actions::require_action_available(d).into_engine()?;
        let selected = bond::require_active_animal_companion(d, "No active companion")?;
        self.animal_companion_growth_checked(d, selected)?;
        let actor_id = selected
            .actor_id
            .as_deref()
            .ok_evidence("Bind the companion to a scene actor first")?;
        let actor = bond::scene_actor(
            &d.class_play,
            actor_id,
            "Companion scene actor is unavailable",
        )?;
        let master = bond::scene_actor(&d.class_play, "self", "Register self")?;
        bond::reject_rule(
            master.dead
                || master.unconscious
                || crate::bard::fascinated(d, "self")
                || actor.dead
                || actor.unconscious
                || !command_received
                || !physically_capable
                || !(1..=20).contains(&roll),
            "The companion must be conscious, receive a feasible command, and have a valid check die",
        )?;
        bond::require_same_plane(&d.class_play, "self", actor_id)?;
        let known = known_normally || selected.bonus_tricks.contains(&trick);
        bond::reject_rule(
            !push && !known,
            "An unknown trick requires pushing the companion",
        )?;
        let total = self
            .skill_check_total(d, "Handle Animal", Some(roll), false)
            .into_engine()?
            + 4;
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
        bond::finish_checked(d.class_play.clone(), success, vec![format!(
            "Link: Handle Animal {roll} + {bonus} vs DC {dc}; success {success}. {} spent. On success the companion performs the command on its next action.",
            if push { "Move action" } else { "Free action" }
        )])
    }

    pub fn begin_companion_ceremony(
        &self,
        d: &CharacterDraft,
        selection: AnimalCompanionSelection,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).into_engine()?;
        self.animal_companion_growth_checked(d, &selection)?;
        bond::require_capable_actor(
            d,
            "self",
            true,
            "Register self",
            "A conscious, unfascinated character is required to begin prayer",
        )?;
        bond::reject_rule(
            d.class_play.companions.companion_ceremony.is_some(),
            "A companion ceremony is already in progress",
        )?;
        let mut state = d.class_play.clone();
        let started = state.scene.encounter.seconds;
        let completes_at = bond::day_window_deadline(started, "Time overflow")?;
        if let Some(old) = d
            .animal_companion
            .as_ref()
            .and_then(|selection| selection.actor_id.as_deref())
        {
            bond::close_subordinate_burning_links(
                &mut state,
                old,
                &["Druid", "Ranger"],
                "animal companion released before replacement ceremony",
            );
        }
        state.companions.animal_companion_retired = true;
        state.companions.companion_ceremony = Some(pcgen_core::druid::CompanionCeremony {
            selection,
            started,
            completes_at,
        });
        bond::finish_checked(state, true, vec![format!(
            "Old companion released or recorded deceased; uninterrupted prayer must continue until encounter second {completes_at}."
        )])
    }

    pub fn interrupt_companion_ceremony(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state
            .companions
            .companion_ceremony
            .take()
            .ok_rule("No companion ceremony is in progress")?;
        bond::finish_checked(state, false, vec![
            "Companion prayer interrupted; a fresh 24-hour ceremony is required. The released companion remains inactive.".into(),
        ])
    }

    pub fn complete_companion_ceremony(
        &self,
        d: &CharacterDraft,
        uninterrupted: bool,
    ) -> EngineResult<CharacterDraft> {
        crate::monk_actions::require_action_available(d).into_engine()?;
        let ceremony = d
            .class_play
            .companions
            .companion_ceremony
            .as_ref()
            .ok_rule("No companion ceremony is in progress")?;
        bond::require_window_elapsed(
            d.class_play.scene.encounter.seconds,
            ceremony.completes_at,
            uninterrupted,
            "Completion requires 24 elapsed hours and confirmation of uninterrupted prayer",
        )?;
        bond::require_capable_actor(
            d,
            "self",
            false,
            "Register self",
            "An incapacitated character cannot complete the ceremony",
        )?;
        self.configure_animal_companion(d, ceremony.selection.clone())
    }

    /// Character configuration, not an in-world replacement ceremony.
    pub fn configure_animal_companion(
        &self,
        d: &CharacterDraft,
        selection: AnimalCompanionSelection,
    ) -> EngineResult<CharacterDraft> {
        self.animal_companion_growth_checked(d, &selection)?;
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
            return Err(EngineError::invalid_input(
                "Choose a registered companion actor other than self",
            ));
        }
        result.animal_companion = Some(selection);
        result.class_play.companions.companion_ceremony = None;
        result.class_play.companions.animal_companion_retired = false;
        bond::bump_revision(&mut result.class_play)?;
        Ok(result)
    }
}
