//! CAr pp.132-134: duration-bound skill and selected luck-save invocations.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{magic::ArmorWeight, warlock::*};
pub(crate) fn effective_invocation_level(d: &CharacterDraft) -> u32 {
    d.level_in_class("Warlock")
        .saturating_sub(crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32)
}
fn skills(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "Beguiling Influence" => Some(&["Bluff", "Diplomacy", "Intimidate"]),
        "Leaps and Bounds" => Some(&["Balance", "Jump", "Tumble"]),
        _ => None,
    }
}
fn equivalent_level(name: &str) -> Option<u32> {
    if name == "Eldritch Blast" {
        return Some(1);
    }
    if name == "Voidsense" {
        Some(4)
    } else if name == "Fell Flight" {
        Some(3)
    } else if skills(name).is_some()
        || [
            "Dark One's Own Luck",
            "Devil's Sight",
            "See the Unseen",
            "Spiderwalk",
            "Walk Unseen",
            "Entropic Warding",
        ]
        .contains(&name)
    {
        Some(2)
    } else {
        None
    }
}
fn supported(name: &str) -> bool {
    equivalent_level(name).is_some()
}
pub(crate) fn active(d: &CharacterDraft, name: &str) -> bool {
    !d.class_play.combat.tactics.warlock_invocations_suppressed
        && d.class_play
            .combat
            .tactics
            .warlock_skill_invocations
            .get(name)
            .is_some_and(|effect| effect.expires > d.class_play.scene.encounter.seconds)
}
pub(crate) fn entropic_shield_active(d: &CharacterDraft) -> bool {
    active(d, "Entropic Warding")
        && d.class_play
            .combat
            .tactics
            .warlock_skill_invocations
            .get("Entropic Warding")
            .is_some_and(|effect| {
                effect
                    .expires
                    .saturating_sub(u64::from(effect.caster_level) * 3540)
                    > d.class_play.scene.encounter.seconds
            })
}
pub(crate) fn walk_unseen_active(state: &pcgen_core::class_play::ClassPlay) -> bool {
    !state.combat.tactics.warlock_invocations_suppressed
        && state
            .combat
            .tactics
            .warlock_skill_invocations
            .get("Walk Unseen")
            .is_some_and(|effect| effect.expires > state.scene.encounter.seconds)
}
pub(crate) fn break_walk_unseen(
    state: &mut pcgen_core::class_play::ClassPlay,
    facts: &mut Vec<String>,
) {
    if state
        .combat
        .tactics
        .warlock_skill_invocations
        .remove("Walk Unseen")
        .is_some()
    {
        facts.push("Walk Unseen ends because its subject directly attacked a creature, including on a miss. Other invisibility sources are unchanged.".into());
    }
}
pub(crate) fn vision_modes(d: &CharacterDraft) -> Vec<String> {
    let mut modes = vec![];
    if active(d, "Devil's Sight") {
        modes.push("Devil's Sight (normal sight in ordinary and magical darkness, 30 feet)".into());
    }
    if active(d, "See the Unseen") {
        modes.extend([
            "See Invisibility (See the Unseen)".into(),
            "Darkvision (60 feet)".into(),
        ]);
    }
    if active(d, "Voidsense") {
        modes.push("Blindsense (30 feet)".into());
    }
    modes
}
pub(crate) fn dispel_candidates(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
) -> Vec<(i32, String)> {
    let mut candidates = Vec::new();
    if target == "self" {
        candidates.extend(
            state
                .combat
                .tactics
                .warlock_skill_invocations
                .iter()
                .filter(|(name, effect)| {
                    supported(name) && effect.expires > state.scene.encounter.seconds
                })
                .map(|(name, effect)| {
                    (
                        effect.caster_level.min(i32::MAX as u32) as i32,
                        format!("warlock-invocation:{name}"),
                    )
                }),
        );
    }
    candidates.extend(
        state
            .combat
            .tactics
            .brimstone_burns
            .iter()
            .filter(|(_, burn)| {
                burn.target == target && burn.expires >= state.scene.encounter.seconds
            })
            .filter_map(|(key, _)| {
                state
                    .scene
                    .cast_effects
                    .get(key)
                    .map(|cast| (cast.caster_level, key.clone()))
            }),
    );
    candidates.extend(
        state
            .combat
            .tactics
            .vitriolic_acid
            .iter()
            .filter(|(_, acid)| {
                acid.target == target && acid.expires >= state.scene.encounter.seconds
            })
            .filter_map(|(key, _)| {
                state
                    .scene
                    .cast_effects
                    .get(key)
                    .map(|cast| (cast.caster_level, key.clone()))
            }),
    );
    candidates
}
pub(crate) fn remove_dispelled(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    id: &str,
) -> bool {
    if state
        .combat
        .tactics
        .vitriolic_acid
        .get(id)
        .is_some_and(|acid| acid.target == target)
    {
        state.combat.tactics.vitriolic_acid.remove(id);
        return true;
    }
    if state
        .combat
        .tactics
        .brimstone_burns
        .get(id)
        .is_some_and(|burn| burn.target == target)
    {
        state.combat.tactics.brimstone_burns.remove(id);
        state.combat.tactics.suppressed_brimstone.remove(id);
        return true;
    }
    if target != "self" {
        return false;
    }
    id.strip_prefix("warlock-invocation:").is_some_and(|name| {
        state
            .combat
            .tactics
            .warlock_skill_invocations
            .remove(name)
            .is_some()
    })
}
pub(crate) fn bonuses(d: &CharacterDraft, charisma: i32) -> Vec<crate::effects::TypedBonus> {
    if d.class_play.combat.tactics.warlock_invocations_suppressed {
        return vec![];
    }
    let mut result = vec![];
    for (name, effect) in &d.class_play.combat.tactics.warlock_skill_invocations {
        if effect.expires <= d.class_play.scene.encounter.seconds {
            continue;
        }
        if name == "Spiderwalk" {
            result.push(crate::effects::TypedBonus {
                target: "SKILL.Climb".into(),
                value: 8,
                bonus_type: Some("Racial".into()),
                stack_key: None,
            });
        }
        if name == "Dark One's Own Luck" {
            let save = match effect.save {
                Some(pcgen_core::magic::SaveKind::Fortitude) => Some("Fortitude"),
                Some(pcgen_core::magic::SaveKind::Reflex) => Some("Reflex"),
                Some(pcgen_core::magic::SaveKind::Will) => Some("Will"),
                _ => None,
            };
            if let Some(save) = save {
                let value = (charisma - 10)
                    .div_euclid(2)
                    .max(0)
                    .min(effective_invocation_level(d).min(i32::MAX as u32) as i32);
                result.push(crate::effects::TypedBonus {
                    target: format!("SAVE.{save}"),
                    value,
                    bonus_type: Some("Luck".into()),
                    stack_key: None,
                });
            }
        }
        for skill in skills(name).unwrap_or(&[]) {
            result.push(crate::effects::TypedBonus {
                target: format!("SKILL.{skill}"),
                value: 6,
                bonus_type: None,
                stack_key: Some(format!("native_invocation_{name}")),
            });
        }
    }
    result
}
impl Engine {
    pub fn record_walk_unseen_hostile_action(
        &self,
        d: &CharacterDraft,
        source: &str,
        direct_attack_or_foe_spell: bool,
    ) -> Result<PlayResult, String> {
        if source.trim().is_empty() || source.len() > 2000 || !direct_attack_or_foe_spell {
            return Err("Record an actual direct creature attack or spell targeting/including a perceived foe; indirect harm and unattended objects do not end invisibility".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = vec![format!("External invisibility-breaking action: {source}")];
        break_walk_unseen(&mut state, &mut facts);
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn warlock_spiderwalk_profile(
        &self,
        d: &CharacterDraft,
        hands_free: bool,
    ) -> Result<PlayResult, String> {
        let active = active(d, "Spiderwalk");
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let capable = !actor.dead
            && !actor.unconscious
            && !crate::combat::condition(&d.class_play, "self", "unconscious")
            && !crate::bard::fascinated(d, "self")
            && !["paralyzed", "stunned", "bound"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition));
        let traverse = active && hands_free && capable;
        crate::feature_resolution::finish(d.class_play.clone(),active,vec![format!("Spiderwalk active {active}: source climb speed {} feet, can traverse vertical/ceiling surfaces now {traverse}, hands free {hands_free}. While the source is active, mundane and magical webs do not affect the subject. Spider Climb traversal needs no Climb check on those surfaces, retains Dexterity to AC and grants opponents no special climbing attack bonus; running while climbing is prohibited. Other climbing checks use the derived +8 racial contribution and climb-speed take-10 exception. This query does not move the actor or clear unrelated entanglement.",if active {20} else {0})])
    }
    pub fn warlock_fell_flight_profile(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let active = active(d, "Fell Flight");
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let land = snapshot
            .movement
            .get("walk")
            .copied()
            .ok_or("Current land speed unavailable")?;
        let source_speed = if active { land } else { 0 };
        crate::feature_resolution::finish(d.class_play.clone(),active,vec![format!("Fell Flight active {active}: source fly speed {source_speed} feet, good maneuverability. The source follows current land speed {land}; another flight source can independently provide a different speed/maneuverability. Altitude, flight maneuvers, load restrictions and falling must be resolved by the flight movement consumer.")])
    }
    pub fn warlock_voidsense_location(
        &self,
        d: &CharacterDraft,
        target: &str,
        nonvisual_conditions_allow: bool,
    ) -> Result<PlayResult, String> {
        let observer = d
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
            .ok_or("Register the observed target")?;
        if target == "self" {
            return Err("Choose another target for blindsense location".into());
        }
        let distance = crate::targeting::distance(observer, actor);
        let located = active(d, "Voidsense")
            && !observer.dead
            && !observer.unconscious
            && !crate::combat::condition(&d.class_play, "self", "unconscious")
            && nonvisual_conditions_allow
            && distance <= 30
            && crate::monk_actions::actor_plane(&d.class_play, "self")
                == crate::monk_actions::actor_plane(&d.class_play, target)
            && matches!(
                actor.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            );
        let location = if located {
            format!("({}, {})", actor.x, actor.y)
        } else {
            "not located".into()
        };
        crate::feature_resolution::finish(d.class_play.clone(),located,vec![format!("Voidsense of {target}: distance {distance} feet, location {location}. Blindsense locates a qualifying creature without a Spot/Listen check; it does not grant visual sight, remove concealment miss chance or remove denied Dexterity against unseen attacks. Nonvisual sensory conditions remain an explicit scene fact.")])
    }
    pub fn warlock_invocation_vision(
        &self,
        d: &CharacterDraft,
        r: &InvocationVisionRequest,
    ) -> Result<PlayResult, String> {
        use pcgen_core::class_play::{EncounterPlane, TargetPath};
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.target)
            .ok_or("Register the observed target")?;
        if r.target == "self" {
            return Err("Choose another observed target".into());
        }
        let distance = crate::targeting::distance(observer, target);
        let devil = active(d, "Devil's Sight");
        let unseen = active(d, "See the Unseen");
        let origin_plane = crate::monk_actions::actor_plane(&d.class_play, "self");
        let plane = crate::monk_actions::actor_plane(&d.class_play, &r.target);
        let plane_visible = origin_plane == plane
            || unseen
                && origin_plane == EncounterPlane::Material
                && plane == EncounterPlane::Ethereal
            || origin_plane == EncounterPlane::Ethereal
                && plane == EncounterPlane::Material
                && distance <= 60;
        let darkvision = if r.unlit && !r.magical_darkness {
            self.native_darkvision_range(d)?
        } else {
            0
        };
        let lighting = if r.magical_darkness {
            devil && distance <= 30
        } else if r.unlit {
            devil && distance <= 30 || darkvision > 0 && distance <= darkvision
        } else {
            true
        };
        let invisibility = !r.invisible || unseen;
        let ethereal_range = origin_plane != EncounterPlane::Ethereal
            || plane == EncounterPlane::Ethereal
            || distance <= 60;
        let visible = !observer.dead
            && !observer.unconscious
            && !crate::combat::condition(&d.class_play, "self", "unconscious")
            && !["blind", "blinded"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
            && r.otherwise_visible
            && matches!(
                target.path,
                TargetPath::Clear | TargetPath::Obscured | TargetPath::TransparentSolid
            )
            && plane_visible
            && ethereal_range
            && lighting
            && invisibility;
        crate::feature_resolution::finish(d.class_play.clone(),visible,vec![format!("Invocation vision of {} at {distance} feet: Devil's Sight {devil}, See the Unseen {unseen}, native darkvision for ordinary darkness {darkvision} feet; lighting satisfied {lighting}, invisibility satisfied {invisibility}, plane visible {plane_visible}, final visibility {visible}. Geometry, hiding and non-darkness visual obstructions remain supplied facts. Perception alone grants no cross-plane attack permission.",r.target)])
    }
    fn adjusted_warlock_luck_saves(
        &self,
        d: &CharacterDraft,
        initial_values_exclude_invocation: bool,
    ) -> Result<pcgen_core::class_play::ClassPlay, String> {
        let included=match d.class_play.combat.tactics.warlock_luck_saves_included {
            Some(included)=>included,
            None if initial_values_exclude_invocation=>[0;3],
            None=>return Err("For the first synchronization, confirm registered self saves exclude Dark One's Own Luck and other Luck sources are represented in the character".into()),
        };
        let current = self.evaluate(d);
        let mut without = d.clone();
        without
            .class_play
            .combat
            .tactics
            .warlock_skill_invocations
            .remove("Dark One's Own Luck");
        let baseline = self.evaluate(&without);
        if !current.is_available() || !baseline.is_available() {
            return Err("Character save contributions unavailable; resolve character diagnostics before synchronization".into());
        }
        let mut applied = [0; 3];
        for (index, key) in ["Fortitude", "Reflex", "Will"].iter().enumerate() {
            applied[index] = current
                .saves
                .get(*key)
                .copied()
                .ok_or("Derived saving throw unavailable")?
                .checked_sub(
                    baseline
                        .saves
                        .get(*key)
                        .copied()
                        .ok_or("Baseline saving throw unavailable")?,
                )
                .ok_or("Luck contribution overflow")?;
        }
        let mut state = d.class_play.clone();
        let saves = state
            .scene
            .defenses
            .get_mut("self")
            .ok_or("Register self saving throws first")?;
        for (index, value) in [&mut saves.fortitude, &mut saves.reflex, &mut saves.will]
            .into_iter()
            .enumerate()
        {
            *value = value
                .checked_sub(included[index])
                .and_then(|base| base.checked_add(applied[index]))
                .ok_or("Encounter save synchronization overflow")?;
            if value.unsigned_abs() > 10000 {
                return Err("Synchronized encounter saves exceed supported range".into());
            }
        }
        state.combat.tactics.warlock_luck_saves_included = Some(applied);
        Ok(state)
    }
    pub fn synchronize_warlock_luck_saves(
        &self,
        d: &CharacterDraft,
        initial_values_exclude_invocation: bool,
    ) -> Result<PlayResult, String> {
        let state = self.adjusted_warlock_luck_saves(d, initial_values_exclude_invocation)?;
        let applied = state.combat.tactics.warlock_luck_saves_included;
        crate::feature_resolution::finish(state,true,vec![format!("Dark One's Own Luck synchronized into registered self saves: current increments {applied:?} in Fortitude/Reflex/Will order. Only this invocation's stacked contribution changed; no repeated addition. Supported live save consumers now refresh this contribution without modifying stored totals. Re-entered manual saves reset the required initial provenance.")])
    }
    pub(crate) fn warlock_luck_save_context(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<Option<CharacterDraft>, String> {
        if target != "self" {
            return Ok(None);
        }
        if d.class_play
            .combat
            .tactics
            .warlock_luck_saves_included
            .is_none()
        {
            if d.class_play
                .combat
                .tactics
                .warlock_skill_invocations
                .get("Dark One's Own Luck")
                .is_some_and(|effect| effect.expires > d.class_play.scene.encounter.seconds)
            {
                return Err("Initialize Dark One's Own Luck encounter-save provenance before resolving self saves".into());
            }
            return Ok(None);
        }
        let mut effective = d.clone();
        effective.class_play = self.adjusted_warlock_luck_saves(d, false)?;
        Ok(Some(effective))
    }
    pub fn warlock_skill_invocation_dispel_candidates(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Vec<(i32, String)> {
        dispel_candidates(&d.class_play, target)
    }
    pub fn record_warlock_invocation_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.warlock_invocations_suppressed = suppressed;
        crate::feature_resolution::finish(state,true,vec![format!("Warlock invocation suppression: {suppressed}; durations continue. This spell-like suppression is independent of supernatural-only feature suppression.")])
    }
    pub fn activate_warlock_skill_invocation(
        &self,
        d: &CharacterDraft,
        r: &SkillInvocationActivation,
    ) -> Result<PlayResult, String> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        let name =
            if r.name.eq_ignore_ascii_case("Eldritch Blast") && d.level_in_class("Warlock") >= 1 {
                "Eldritch Blast".into()
            } else {
                self.warlock_known_invocations(d)?
                    .into_iter()
                    .find(|name| name.eq_ignore_ascii_case(&r.name))
                    .ok_or("Learn this invocation first")?
            };
        if !supported(&name) {
            return Err("This native activation supports the recorded skill, luck-save and vision invocations".into());
        }
        let mut spell_level =
            equivalent_level(&name).ok_or("Invocation equivalent level unavailable")?;
        let mut blast_range = 60;
        if let Some(essence) = r.blast_essence {
            if name != "Eldritch Blast" {
                return Err(
                    "A blast essence modifies Eldritch Blast, not a sustained invocation".into(),
                );
            }
            match essence {
                BlastEssence::SickeningBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Sickening Blast")
                    {
                        return Err("Learn Sickening Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(2);
                }
                BlastEssence::FrightfulBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Frightful Blast")
                    {
                        return Err("Learn Frightful Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(2);
                }
                BlastEssence::RepellingBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Repelling Blast")
                    {
                        return Err("Learn Repelling Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(6);
                }
                BlastEssence::UtterdarkBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Utterdark Blast")
                    {
                        return Err("Learn Utterdark Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(8);
                }
                BlastEssence::VitriolicBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Vitriolic Blast")
                    {
                        return Err("Learn Vitriolic Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(6);
                }
                BlastEssence::NoxiousBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Noxious Blast")
                    {
                        return Err("Learn Noxious Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(6);
                }
                BlastEssence::BewitchingBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Bewitching Blast")
                    {
                        return Err("Learn Bewitching Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(4);
                }
                BlastEssence::BrimstoneBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Brimstone Blast")
                    {
                        return Err("Learn Brimstone Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(3);
                }
                BlastEssence::BeshadowedBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Beshadowed Blast")
                    {
                        return Err("Learn Beshadowed Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(4);
                }
                BlastEssence::HellrimeBlast => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Hellrime Blast")
                    {
                        return Err("Learn Hellrime Blast before applying this essence".into());
                    }
                    spell_level = spell_level.max(4);
                }
            }
        }
        if let Some(shape) = r.blast_shape {
            if name != "Eldritch Blast" {
                return Err(
                    "A blast shape modifies Eldritch Blast, not a sustained invocation".into(),
                );
            }
            match shape {
                BlastShape::EldritchSpear => {
                    if !self
                        .warlock_known_invocations(d)?
                        .iter()
                        .any(|name| name == "Eldritch Spear")
                    {
                        return Err("Learn Eldritch Spear before applying this blast shape".into());
                    }
                    blast_range = 250;
                    spell_level = spell_level.max(2);
                }
            }
        }
        if name == "Dark One's Own Luck" {
            if !matches!(
                r.save,
                Some(
                    pcgen_core::magic::SaveKind::Fortitude
                        | pcgen_core::magic::SaveKind::Reflex
                        | pcgen_core::magic::SaveKind::Will
                )
            ) {
                return Err("Choose exactly one saving throw for Dark One's Own Luck".into());
            }
        } else if r.save.is_some() {
            return Err("Only Dark One's Own Luck selects a saving throw".into());
        }
        if !r.standard_available
            || !r.somatic_available
            || d.class_play.combat.tactics.warlock_invocations_suppressed
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err("Require an available standard action, somatic components, unsuppressed invocation and concentration".into());
        }
        if ["grappling", "grappled", "pinned"]
            .iter()
            .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
        {
            return Err("Warlock invocations require somatic components and cannot be activated while grappling or pinned; a defensive Concentration check does not remove that restriction".into());
        }
        if let Some(shape) = crate::druid_actions::active_shape(d) {
            let anatomy = shape
                .form
                .anatomy
                .as_ref()
                .ok_or("Record the current Wild Shape's anatomy before invoking")?;
            if !anatomy.humanlike_hands {
                return Err("The current Wild Shape cannot supply the invocation's somatic component; Natural Spell's spellcasting exception does not remove invocation components".into());
            }
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || ["paralyzed", "bound"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, "self", condition))
        {
            return Err("The Warlock cannot perform the invocation's somatic activation".into());
        }
        if r.armor.armor_failure > 100 || r.armor.shield_failure > 100 {
            return Err("Armor and shield failure percentages must be 0-100".into());
        }
        // CAr pp.7,75: Battle Caster extends Warlock's light-armor
        // invocation exemption by one category; it never exempts shields.
        let ignores_armor = matches!(r.armor.armor, ArmorWeight::None | ArmorWeight::Light)
            || r.armor.armor == ArmorWeight::Medium
                && crate::magic::has_battle_caster(self.pack(), d);
        let armor_failure = if ignores_armor {
            0
        } else {
            r.armor.armor_failure
        };
        let failure = (armor_failure + r.armor.shield_failure).min(100);
        let armor_passed = if failure == 0 {
            true
        } else {
            r.failure_die
                .filter(|die| (1..=100).contains(die))
                .ok_or("Supply the invocation's arcane failure percentile")?
                > failure
        };
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        let defensive_passed = if let Some(die) = r.defensive_die {
            self.actual_concentration_total(
                d,
                &mut state,
                die,
                &format!("invocation-defensive:{}", d.class_play.revision),
                &format!("Actual defensive {name} invocation"),
                true,
                &mut facts,
            )? >= 15 + i64::from(spell_level)
        } else {
            true
        };
        let mut passed = armor_passed && defensive_passed;
        if r.injuries.len() > 100 {
            return Err("Supply at most 100 separate invocation injury checks".into());
        }
        let mut injury_ids = std::collections::BTreeSet::new();
        for injury in &r.injuries {
            if !injury_ids.insert(&injury.hit_id) {
                return Err("An invocation injury hit cannot be checked twice".into());
            }
            let hit = d
                .class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(&injury.hit_id)
                .ok_or("Resolve the interrupting hit before invocation activation")?;
            let damage = hit
                .resolved_damage
                .filter(|damage| *damage > 0)
                .ok_or("Invocation injury requires resolved positive damage")?;
            if hit.target != "self"
                || hit.cancelled
                || hit.resolved_at != Some(d.class_play.scene.encounter.seconds)
            {
                return Err("Use a current resolved activation injury on self".into());
            }
            let dc = damage
                .checked_add(10 + i64::from(spell_level))
                .ok_or("Invocation Concentration DC overflow")?;
            let total = self.actual_concentration_total(
                d,
                &mut state,
                injury.die,
                &format!(
                    "invocation-injury:{}:{}",
                    d.class_play.revision, injury.hit_id
                ),
                &format!("Actual {name} invocation injury {}", injury.hit_id),
                false,
                &mut facts,
            )?;
            let injury_passed = total >= dc;
            passed &= injury_passed;
            facts.push(format!("Invocation injury {}: Concentration {total} vs DC {dc}; passed {injury_passed}. Existing injury damage is not applied again.",injury.hit_id));
        }
        crate::reactive_actions::spend_standard_action(&mut state)?;
        facts.push("The invocation attempt spends one standard action on the tracked actual own turn, including ASF or Concentration failure; later blast delivery does not spend it again.".into());
        crate::concentration::end_detection_concentration(&mut state);
        crate::touch_charges::discharge(&mut state, "A Warlock invocation was activated");
        if passed {
            if name == "Eldritch Blast" {
                let level = effective_invocation_level(d).min(20);
                if level == 0 {
                    return Err("Nonpositive effective invocation level requires a source-specific zero-level rule; this native blast delivery currently requires positive CL".into());
                }
                let dice = match level {
                    0..=2 => 1,
                    3..=4 => 2,
                    5..=6 => 3,
                    7..=8 => 4,
                    9..=10 => 5,
                    11..=13 => 6,
                    14..=16 => 7,
                    17..=19 => 8,
                    _ => 9,
                };
                let profile = pcgen_core::magic::DamageProfile {
                    dice: dice.to_string(),
                    die_sides: 6,
                    flat: "0".into(),
                    packets: "1".into(),
                    area: false,
                };
                let damage = crate::class_actions::damage_range(&profile, level as i32, 0, &[])?;
                let snapshot = self.evaluate(d);
                if !snapshot.is_available() {
                    return Err(snapshot.diagnostics.join("; "));
                }
                let charisma =
                    (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
                let key = self.record_spell_like_effect(
                    d,
                    &mut state,
                    "self",
                    "Eldritch Blast",
                    level as i32,
                    10 + spell_level as i32 + charisma,
                )?;
                let event = state
                    .scene
                    .cast_effects
                    .get_mut(&key)
                    .ok_or("Eldritch Blast event unavailable")?;
                event.damage_bounds = Some((damage.packets[0].minimum, damage.packets[0].maximum));
                event.native_ranged_attack_required = true;
                event.source_class = Some("Warlock".into());
                event.native_blast = Some(BlastParameters {
                    range_feet: blast_range,
                    equivalent_level: spell_level,
                    shape: r.blast_shape,
                    essence: r.blast_essence,
                });
                if r.blast_essence == Some(BlastEssence::HellrimeBlast) {
                    event.energy = Some(pcgen_core::magic::Energy::Cold);
                    event.damage_kind = Some(pcgen_core::combat::DamageKind::Energy(
                        pcgen_core::magic::Energy::Cold,
                    ));
                }
                if r.blast_essence == Some(BlastEssence::BrimstoneBlast) {
                    event.energy = Some(pcgen_core::magic::Energy::Fire);
                    event.damage_kind = Some(pcgen_core::combat::DamageKind::Energy(
                        pcgen_core::magic::Energy::Fire,
                    ));
                }
                if r.blast_essence == Some(BlastEssence::VitriolicBlast) {
                    event.energy = Some(pcgen_core::magic::Energy::Acid);
                    event.damage_kind = Some(pcgen_core::combat::DamageKind::Energy(
                        pcgen_core::magic::Energy::Acid,
                    ));
                    event.bypass_sr = true;
                }
                if r.blast_essence == Some(BlastEssence::UtterdarkBlast) {
                    event.energy = None;
                    event.damage_kind = Some(pcgen_core::combat::DamageKind::NegativeEnergy);
                }
                if r.blast_essence.is_some()
                    && self.pack().entities.iter().any(|entity| {
                        entity
                            .name
                            .eq_ignore_ascii_case("Ability Focus (Eldritch Blast)")
                            && crate::effects::ability_matches_draft(self.pack(), d, entity)
                    })
                {
                    event.save_dc += 2;
                }
                event.penetration_bonus = 2 * ["Spell Penetration", "Greater Spell Penetration"]
                    .iter()
                    .filter(|name| {
                        self.pack().entities.iter().any(|entity| {
                            entity.name.eq_ignore_ascii_case(name)
                                && crate::effects::ability_matches_draft(self.pack(), d, entity)
                        })
                    })
                    .count() as i32;
                state
                    .combat
                    .tactics
                    .pending_eldritch_blasts
                    .retain(|_, at| *at == state.scene.encounter.seconds);
                state
                    .combat
                    .tactics
                    .pending_eldritch_blasts
                    .insert(key.clone(), state.scene.encounter.seconds);
                let damage_kind = if r.blast_essence == Some(BlastEssence::HellrimeBlast) {
                    "cold"
                } else if r.blast_essence == Some(BlastEssence::BrimstoneBlast) {
                    "fire"
                } else if r.blast_essence == Some(BlastEssence::VitriolicBlast) {
                    "acid"
                } else if r.blast_essence == Some(BlastEssence::UtterdarkBlast) {
                    "negative energy"
                } else {
                    "untyped"
                };
                facts.push(format!("Eldritch Blast {key}: frozen {dice}d6 {damage_kind} damage, CL {level}, equivalent spell level {spell_level}, range {blast_range} feet, shape {:?}; native ranged-touch delivery is required before SR/damage. The blast itself spends no learned invocation slot; any shape must be known.",r.blast_shape));
                return crate::feature_resolution::finish(state, true, facts);
            }
            let effective_level = effective_invocation_level(d);
            let duration = if name == "Entropic Warding" {
                u64::from(effective_level) * 3600
            } else {
                86400
            };
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(duration)
                .ok_or("Invocation duration overflow")?;
            state.combat.tactics.warlock_skill_invocations.insert(
                name.clone(),
                ActiveSkillInvocation {
                    caster_level: effective_level,
                    expires,
                    save: r.save,
                },
            );
        }
        facts.push(format!("{name}: standard invocation attempt, armor failure {failure}%, armor passed {armor_passed}, defensive Concentration passed {defensive_passed}, overall success {passed}. Success grants its native skill, selected luck-save or vision effect for 24 hours, replacing any previous activation of this invocation; failure leaves the prior choice and expiration unchanged. No spell slot, verbal component, material cost or daily use is charged. Ordinary provocation and the association of supplied injuries with activation remain scene facts."));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn dismiss_warlock_skill_invocation(
        &self,
        d: &CharacterDraft,
        name: &str,
        standard_available: bool,
    ) -> Result<PlayResult, String> {
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if !standard_available
            || actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
        {
            return Err(
                "Require an available standard action while able to dismiss the invocation".into(),
            );
        }
        let key = d
            .class_play
            .combat
            .tactics
            .warlock_skill_invocations
            .keys()
            .find(|key| key.eq_ignore_ascii_case(name))
            .cloned()
            .ok_or("No matching invocation effect")?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.combat.tactics.warlock_skill_invocations.remove(&key);
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "{key} dismissed as a standard action; its native skill contribution ends."
            )],
        )
    }
}
