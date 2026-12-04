//! Native SRD animal companion qualification and advancement.
//! Sources: SRD Druid / Animal Companion and Ranger / Animal Companion.
use crate::{CharacterDraft, Engine};
use pcgen_core::druid::{AnimalCompanionGrowth, AnimalCompanionSelection};

pub(crate) fn companion_master_level(d: &CharacterDraft) -> u32 {
    let druid = if crate::druid_actions::druid_abilities_available(d) {
        d.level_in_class("Druid")
    } else {
        0
    };
    let ranger = d.level_in_class("Ranger");
    druid + if ranger >= 4 { ranger / 2 } else { 0 }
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

/// Species, effective-level deduction, aquatic restriction, Ranger-only option.
pub const CORE_ANIMAL_COMPANIONS: &[(&str, u32, bool, bool)] = &[
    ("Badger", 0, false, false),
    ("Camel", 0, false, false),
    ("Dire Rat", 0, false, false),
    ("Dog", 0, false, false),
    ("Riding Dog", 0, false, false),
    ("Eagle", 0, false, false),
    ("Hawk", 0, false, false),
    ("Light Horse", 0, false, false),
    ("Heavy Horse", 0, false, false),
    ("Owl", 0, false, false),
    ("Pony", 0, false, false),
    ("Small Viper", 0, false, false),
    ("Medium Viper", 0, false, false),
    ("Wolf", 0, false, false),
    ("Porpoise", 0, true, false),
    ("Medium Shark", 0, true, false),
    ("Squid", 0, true, false),
    ("Manta Ray", 0, true, true),
    ("Ape", 3, false, false),
    ("Black Bear", 3, false, false),
    ("Bison", 3, false, false),
    ("Boar", 3, false, false),
    ("Cheetah", 3, false, false),
    ("Crocodile", 3, true, false),
    ("Dire Badger", 3, false, false),
    ("Dire Bat", 3, false, false),
    ("Dire Weasel", 3, false, false),
    ("Leopard", 3, false, false),
    ("Monitor Lizard", 3, false, false),
    ("Large Shark", 3, true, false),
    ("Constrictor Snake", 3, false, false),
    ("Large Viper", 3, false, false),
    ("Wolverine", 3, false, false),
    ("Brown Bear", 6, false, false),
    ("Dire Wolverine", 6, false, false),
    ("Giant Crocodile", 6, false, false),
    ("Deinonychus", 6, false, false),
    ("Dire Ape", 6, false, false),
    ("Dire Boar", 6, false, false),
    ("Dire Wolf", 6, false, false),
    ("Elasmosaurus", 6, true, false),
    ("Lion", 6, false, false),
    ("Rhinoceros", 6, false, false),
    ("Huge Viper", 6, false, false),
    ("Tiger", 6, false, false),
    ("Polar Bear", 9, false, false),
    ("Dire Lion", 9, false, false),
    ("Megaraptor", 9, false, false),
    ("Huge Shark", 9, true, false),
    ("Giant Constrictor Snake", 9, false, false),
    ("Orca", 9, true, false),
    ("Dire Bear", 12, false, false),
    ("Elephant", 12, false, false),
    ("Giant Octopus", 12, true, false),
    ("Dire Shark", 15, true, false),
    ("Dire Tiger", 15, false, false),
    ("Giant Squid", 15, true, false),
    ("Triceratops", 15, false, false),
    ("Tyrannosaurus", 15, false, false),
];

/// A broken continuing share is terminal, even if the companion returns later.
pub(crate) fn shared_delivery_active(
    state: &pcgen_core::class_play::ClassPlay,
    casting: &str,
) -> bool {
    let Some(link) = state.companions.companion_shared_spells.get(casting) else {
        return true;
    };
    if link.ended {
        return false;
    }
    if !link.range_limited {
        return true;
    }
    if link.familiar && !crate::hexblade_familiar::ordinary_profile_active(state, &link.companion) {
        return false;
    }
    if state
        .companions
        .paladin_mount
        .as_ref()
        .is_some_and(|mount| {
            mount.actor_id == link.companion
                && (mount.absent_actor.is_some()
                    || mount
                        .called_until
                        .is_none_or(|until| until <= state.scene.encounter.seconds))
        })
    {
        return false;
    }
    match (
        state.scene.actors.get("self"),
        state.scene.actors.get(&link.companion),
    ) {
        (Some(master), Some(companion)) => {
            crate::targeting::distance(master, companion) <= 5
                && crate::monk_actions::actor_plane(state, "self")
                    == crate::monk_actions::actor_plane(state, &link.companion)
        }
        _ => false,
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

    /// Advance a sourced base animal, preserving its existing feats, racial
    /// modifiers and published save totals. Bonus HD do not resize a companion.
    pub fn animal_companion_statistics(
        &self,
        d: &CharacterDraft,
        selection: &AnimalCompanionSelection,
    ) -> Result<Option<pcgen_core::druid::AnimalCompanionStatistics>, String> {
        self.companion_statistics_at_hd(d, selection, None)
    }

    pub(crate) fn companion_statistics_at_hd(
        &self,
        d: &CharacterDraft,
        selection: &AnimalCompanionSelection,
        at_hd: Option<u32>,
    ) -> Result<Option<pcgen_core::druid::AnimalCompanionStatistics>, String> {
        let Some(base) = selection.base_profile.as_ref() else {
            return Ok(None);
        };
        let mut growth = self.animal_companion_growth(d, selection)?;
        if base.source.trim().is_empty()
            || !(1..=100).contains(&base.hit_dice)
            || base.hit_points < 1
            || base.hit_points > 100000
            || base.natural_armor > 100
        {
            return Err("Supply a sourced animal profile with positive HD and HP".into());
        }
        if [
            base.base_attack_bonus,
            base.fortitude,
            base.reflex,
            base.will,
        ]
        .iter()
        .any(|value| !(-100..=1000).contains(value))
        {
            return Err("Base attack and save values must be between -100 and 1000".into());
        }
        if base
            .armor_class
            .into_iter()
            .chain(base.touch_armor_class)
            .any(|value| !(-100..=1000).contains(&value))
        {
            return Err("Base AC values must be between -100 and 1000".into());
        }
        for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            if !base
                .scores
                .get(key)
                .is_some_and(|score| (1..=100).contains(score))
            {
                return Err(format!("Companion base {key} must be between 1 and 100"));
            }
        }
        if base.bonus_hit_die_rolls.len() != growth.bonus_hit_dice as usize
            || base
                .bonus_hit_die_rolls
                .iter()
                .any(|roll| !(1..=8).contains(roll))
        {
            return Err(format!(
                "Record {} individual bonus d8 rolls",
                growth.bonus_hit_dice
            ));
        }
        if let Some(hd) = at_hd {
            if hd <= base.hit_dice || hd > base.hit_dice + growth.bonus_hit_dice {
                return Err("Historical HD is outside current acquired growth".into());
            }
            growth.bonus_hit_dice = hd - base.hit_dice;
            growth.strength_dexterity_bonus = growth.bonus_hit_dice.div_ceil(2);
            growth.natural_armor_bonus = growth.strength_dexterity_bonus * 2;
        }
        let total_hit_dice = base.hit_dice + growth.bonus_hit_dice;
        if base
            .ability_increases
            .keys()
            .any(|hd| *hd <= base.hit_dice || *hd > base.hit_dice + 12 || hd % 4 != 0)
        {
            return Err("Companion ability history must use four-HD thresholds acquired after the base creature's HD".into());
        }
        let modifier = |score: i32| (score - 10).div_euclid(2);
        let mut scores = base.scores.clone();
        for (_, ability) in base.ability_increases.range(..=total_hit_dice) {
            *scores
                .get_mut(ability.key())
                .ok_or("Missing ability score")? += 1;
        }
        for key in ["STR", "DEX"] {
            *scores.get_mut(key).ok_or("Missing physical score")? +=
                growth.strength_dexterity_bonus as i32;
        }
        let constitution = modifier(scores["CON"]);
        let con_delta = constitution - modifier(base.scores["CON"]);
        let mut hit_points = (base.hit_points + i64::from(con_delta) * i64::from(base.hit_dice))
            .max(i64::from(base.hit_dice))
            + base
                .bonus_hit_die_rolls
                .iter()
                .take(growth.bonus_hit_dice as usize)
                .map(|roll| i64::from((*roll as i32 + constitution).max(1)))
                .sum::<i64>();
        // Intelligence increases affect skill points at that HD and later,
        // without retroactively changing earlier levels' skill-point awards.
        let mut intelligence = base.scores["INT"];
        let mut additional_skill_points = 0;
        let mut unallocated_skill_points = 0;
        let mut class_skills = std::collections::BTreeSet::new();
        for name in &base.class_skills {
            let skill = self
                .pack()
                .skills
                .values()
                .find(|skill| {
                    skill.name.eq_ignore_ascii_case(name) || skill.id.eq_ignore_ascii_case(name)
                })
                .ok_or("Unknown companion class skill")?;
            class_skills.insert(skill.name.clone());
        }
        let mut skill_ranks_half = std::collections::BTreeMap::new();
        for (name, ranks) in &base.base_skill_ranks_half {
            let skill = self
                .pack()
                .skills
                .values()
                .find(|skill| {
                    skill.name.eq_ignore_ascii_case(name) || skill.id.eq_ignore_ascii_case(name)
                })
                .ok_or("Unknown base companion skill")?;
            let cap = (base.hit_dice + 3)
                * if class_skills.contains(&skill.name) {
                    2
                } else {
                    1
                };
            if *ranks > cap
                || skill_ranks_half
                    .insert(skill.name.clone(), *ranks)
                    .is_some()
            {
                return Err("Invalid base companion ranks or duplicate skill identity".into());
            }
        }
        if base
            .skill_allocations
            .keys()
            .any(|hd| *hd <= base.hit_dice || *hd > base.hit_dice + 12)
        {
            return Err("Skill allocations must belong to acquired bonus Hit Dice".into());
        }
        for hd in base.hit_dice + 1..=total_hit_dice {
            if base.ability_increases.get(&hd) == Some(&pcgen_core::druid::CompanionAbility::Int) {
                intelligence += 1;
            }
            let budget = (2 + modifier(intelligence)).max(1) as u32;
            additional_skill_points += budget;
            if let Some(purchases) = base.skill_allocations.get(&hd) {
                let spent = purchases
                    .values()
                    .try_fold(0u32, |sum, points| sum.checked_add(*points))
                    .ok_or("Skill-point overflow")?;
                if spent != budget {
                    return Err(format!("HD {hd} requires exactly {budget} skill points"));
                }
                for (name, points) in purchases {
                    if *points == 0
                        || *points > 1000
                        || !self.pack().skills.values().any(|skill| skill.name == *name)
                    {
                        return Err(
                            "Skill purchases require canonical skills and positive point amounts"
                                .into(),
                        );
                    }
                    let scale = if class_skills.contains(name) { 2 } else { 1 };
                    let ranks = skill_ranks_half.entry(name.clone()).or_insert(0);
                    *ranks = ranks
                        .checked_add(points * scale)
                        .ok_or("Skill rank overflow")?;
                    if *ranks > (hd + 3) * scale {
                        return Err(format!("{name} exceeds its rank cap at HD {hd}"));
                    }
                }
            } else {
                unallocated_skill_points += budget;
            }
        }
        let good_delta = (2 + total_hit_dice / 2) as i32 - (2 + base.hit_dice / 2) as i32;
        let poor_delta = (total_hit_dice / 3) as i32 - (base.hit_dice / 3) as i32;
        if base.feat_acquisitions.iter().any(|(hd, choice)| {
            *hd <= base.hit_dice
                || *hd > base.hit_dice + 12
                || hd % 3 != 0
                || choice.context.hit_dice != *hd
        }) {
            return Err("Feat acquisition history must match three-HD thresholds above the base creature's HD".into());
        }
        let acquired_feats = base
            .feat_acquisitions
            .range(..=total_hit_dice)
            .map(|(_, choice)| choice.feat_id.as_str())
            .collect::<Vec<_>>();
        let feat_count = |name: &str| {
            acquired_feats
                .iter()
                .filter(|held| self.companion_feat_matches(held, name))
                .count() as i32
        };
        hit_points += i64::from(feat_count("Toughness")) * 3;
        Ok(Some(pcgen_core::druid::AnimalCompanionStatistics {
            armor_class: base.armor_class.map(|ac| {
                ac + growth.natural_armor_bonus as i32 + modifier(scores["DEX"])
                    - modifier(base.scores["DEX"])
            }),
            touch_armor_class: base
                .touch_armor_class
                .map(|ac| ac + modifier(scores["DEX"]) - modifier(base.scores["DEX"])),
            skill_ranks_half,
            unallocated_skill_points,
            total_hit_dice,
            hit_points,
            base_attack_bonus: base.base_attack_bonus + (total_hit_dice * 3 / 4) as i32
                - (base.hit_dice * 3 / 4) as i32,
            fortitude: base.fortitude
                + good_delta
                + con_delta
                + if feat_count("Great Fortitude") > 0 {
                    2
                } else {
                    0
                },
            reflex: base.reflex + good_delta + modifier(scores["DEX"])
                - modifier(base.scores["DEX"])
                + if feat_count("Lightning Reflexes") > 0 {
                    2
                } else {
                    0
                },
            will: base.will + poor_delta + modifier(scores["WIS"]) - modifier(base.scores["WIS"])
                + if feat_count("Iron Will") > 0 { 2 } else { 0 },
            natural_armor: base.natural_armor + growth.natural_armor_bonus,
            additional_skill_points,
            additional_feat_slots: total_hit_dice / 3 - base.hit_dice / 3,
            unassigned_feat_slots: total_hit_dice / 3
                - base.hit_dice / 3
                - acquired_feats.len() as u32,
            unassigned_ability_increases: total_hit_dice / 4
                - base.hit_dice / 4
                - base.ability_increases.range(..=total_hit_dice).count() as u32,
            scores,
        }))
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
        trick: pcgen_core::druid::CompanionTrick,
        roll: u32,
        push: bool,
        known_normally: bool,
        command_received: bool,
        physically_capable: bool,
        injured: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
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

    pub fn animal_companion_growth(
        &self,
        d: &CharacterDraft,
        selection: &AnimalCompanionSelection,
    ) -> Result<AnimalCompanionGrowth, String> {
        let (_, deduction, aquatic, ranger_only) = CORE_ANIMAL_COMPANIONS
            .iter()
            .find(|(name, _, _, _)| name.eq_ignore_ascii_case(selection.species.trim()))
            .ok_or("Unknown Core I animal companion species")?;
        let ranger = d.level_in_class("Ranger");
        let master_level = companion_master_level(d);
        if master_level <= *deduction {
            return Err("This companion would have an effective Druid level below 1".into());
        }
        if *aquatic && !selection.aquatic_campaign {
            return Err("This companion requires a wholly or partly aquatic campaign".into());
        }
        if *ranger_only && ranger < 4 {
            return Err("This species is an additional Ranger companion option".into());
        }
        let unmodified = master_level - *deduction;
        let natural_bond_bonus = if self.selected_class_pair_feat(d, "Natural Bond") {
            3.min(d.total_level().saturating_sub(unmodified))
        } else {
            0
        };
        let effective_level = unmodified.saturating_add(natural_bond_bonus);
        let tier = (effective_level / 3).min(6);
        Ok(AnimalCompanionGrowth {
            natural_bond_bonus,
            master_level,
            effective_level,
            level_adjustment: *deduction,
            bonus_hit_dice: tier * 2,
            natural_armor_bonus: tier * 2,
            strength_dexterity_bonus: tier,
            bonus_tricks: tier + 1,
            evasion: effective_level >= 3,
            devotion: effective_level >= 6,
            multiattack: effective_level >= 9,
            improved_evasion: effective_level >= 15,
        })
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
