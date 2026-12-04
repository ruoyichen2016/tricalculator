//! Complete Warrior pp.5–8: source-conditional resistance, not a blanket save bonus.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
pub(crate) fn curse_penalty(state: &pcgen_core::class_play::ClassPlay, target: &str) -> i32 {
    state
        .arcane
        .hexblade_curses
        .iter()
        .filter(|curse| curse.target == target && curse.expires > state.scene.encounter.seconds)
        .map(|curse| curse.penalty as i32)
        .max()
        .unwrap_or(0)
}
pub(crate) fn remove_curses(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    source: &str,
) -> usize {
    let now = state.scene.encounter.seconds;
    let removed = state
        .arcane
        .hexblade_curses
        .iter()
        .filter(|curse| curse.target == target && curse.expires > now)
        .cloned()
        .collect::<Vec<_>>();
    let count = removed.len();
    state
        .arcane
        .hexblade_curses
        .retain(|curse| curse.target != target);
    if count > 0 {
        state
            .arcane
            .hexblade_curse_endings
            .push(pcgen_core::hexblade::HexbladeCurseEnd {
                target: target.into(),
                seconds: now,
                removed,
                source: source.into(),
            });
    }
    count
}
pub(crate) fn unluck_active(d: &CharacterDraft) -> bool {
    active(d)
        && !d.class_play.arcane.hexblade_supernatural_suppressed
        && d.class_play
            .arcane
            .hexblade_unluck_until
            .is_some_and(|until| until > d.class_play.scene.encounter.seconds)
}
pub(crate) fn active(d: &CharacterDraft) -> bool {
    d.level_in_class("Hexblade") > 0
        && d.class_play.arcane.hexblade_fall.is_none()
        && [
            "ln",
            "le",
            "n",
            "tn",
            "ne",
            "cn",
            "ce",
            "lawful neutral",
            "lawful evil",
            "neutral",
            "true neutral",
            "neutral evil",
            "chaotic neutral",
            "chaotic evil",
        ]
        .contains(&d.alignment.trim().to_ascii_lowercase().as_str())
}
fn good_aligned(d: &CharacterDraft) -> bool {
    [
        "lg",
        "ng",
        "cg",
        "lawful good",
        "neutral good",
        "chaotic good",
    ]
    .contains(&d.alignment.trim().to_ascii_lowercase().as_str())
}
pub(crate) fn mettle_active(d: &CharacterDraft, target: &str) -> bool {
    target == "self"
        && d.level_in_class("Hexblade") >= 3
        && d.class_play
            .scene
            .actors
            .get(target)
            .is_some_and(|actor| !actor.dead && !actor.unconscious)
        && !["unconscious", "sleeping", "asleep"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, target, name))
}
impl Engine {
    pub fn record_external_hexblade_curse_removal(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        actual_removal: bool,
    ) -> Result<PlayResult, String> {
        if !actual_removal
            || source.trim().is_empty()
            || source.len() > 4000
            || !d.class_play.scene.actors.contains_key(target)
            || !d.class_play.arcane.hexblade_curses.iter().any(|curse| {
                curse.target == target && curse.expires > d.class_play.scene.encounter.seconds
            })
        {
            return Err("Record an actual completed effect that removes/dispels the registered target's native Hexblade curse, with original source evidence; this does not execute a spell".into());
        }
        let mut state = d.class_play.clone();
        let count = remove_curses(&mut state, target, source.trim());
        crate::feature_resolution::finish(state,true,vec![format!("External curse-removal effect ended {count} native Hexblade curse records on {target}; source and original curse parameters retained. Daily uses, this round's curse limit, successful-save immunity and other curse families are unchanged.")])
    }
    pub fn select_hexblade_bonus_feat(
        &self,
        d: &CharacterDraft,
        slot: u32,
        name: &str,
    ) -> Result<CharacterDraft, String> {
        self.select_hexblade_bonus_feat_with_school(d, slot, name, None)
    }
    pub fn select_hexblade_bonus_feat_with_school(
        &self,
        d: &CharacterDraft,
        slot: u32,
        name: &str,
        school: Option<&str>,
    ) -> Result<CharacterDraft, String> {
        let slot_levels = crate::bonus_feats::hexblade_bonus_feat_levels(self.pack());
        if !slot_levels.contains(&slot)
            || d.level_in_class("Hexblade") < slot
            || d.hexblade_bonus_feats.contains_key(&slot)
        {
            return Err(format!(
                "Choose an acquired unspent Hexblade bonus feat slot at {}",
                crate::bonus_feats::format_level_list(slot_levels, "or")
            ));
        }
        if d.build_history.is_some() {
            return Err("Historical Hexblade bonus feats need an ordered acquisition path".into());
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
            .ok_or("Unknown feat")?;
        let targeted = ["Spell Focus", "Greater Spell Focus"]
            .iter()
            .any(|name| feat.name.eq_ignore_ascii_case(name));
        if !targeted
            && ![
                "Combat Casting",
                "Spell Penetration",
                "Greater Spell Penetration",
            ]
            .iter()
            .any(|allowed| feat.name.eq_ignore_ascii_case(allowed))
        {
            return Err("Choose a feat from the printed Hexblade bonus list".into());
        }
        let choice = if targeted {
            let school = school.ok_or("Choose enchantment, necromancy or transmutation")?;
            let canonical=["Enchantment","Necromancy","Transmutation"].into_iter().find(|name|name.eq_ignore_ascii_case(school)).ok_or("Hexblade bonus Spell Focus is limited to enchantment, necromancy or transmutation")?;
            Some(pcgen_core::tactics::ClassFeatChoice::School {
                name: canonical.into(),
            })
        } else {
            if school.is_some() {
                return Err("This feat does not choose a school".into());
            }
            None
        };
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let native_same = d
            .hexblade_bonus_feats
            .values()
            .any(|record| record.feat_id == feat.id.key);
        let general_same = d.abilities.iter().any(|(_, id)| {
            id.eq_ignore_ascii_case(&feat.id.key) || id.eq_ignore_ascii_case(&feat.name)
        });
        if (snapshot.active_abilities.contains(&feat.id.key)
            || crate::effects::ability_matches_draft(self.pack(), d, feat))
            && (!targeted || !native_same || general_same)
        {
            return Err("The feat is already active from another source; mixed targeted acquisition needs its own binding path".into());
        }
        if targeted
            && d.hexblade_bonus_feats
                .values()
                .any(|record| record.feat_id == feat.id.key && record.choice == choice)
        {
            return Err("This school-specific feat is already acquired for that school".into());
        }
        if !targeted
            && feat
                .effects
                .iter()
                .any(|effect| matches!(&effect.action, pcgen_core::EffectAction::Choose { .. }))
        {
            return Err("This feat has an unresolved target choice".into());
        }
        let state = self.apply_effects(d);
        if feat.name.eq_ignore_ascii_case("Greater Spell Focus") {
            let Some(pcgen_core::tactics::ClassFeatChoice::School { name }) = &choice else {
                return Err("Greater Spell Focus requires a school".into());
            };
            let native = d.hexblade_bonus_feats.iter().any(|(slot, record)| {
                slot_levels.contains(slot)
                    && d.level_in_class("Hexblade") >= *slot
                    && record.feat_name.eq_ignore_ascii_case("Spell Focus")
                    && record.choice == choice
            });
            let bound = state.choice_bindings.iter().any(|(key, schools)| {
                ["spell_focus", "spell focus"].contains(&key.as_str())
                    && schools
                        .iter()
                        .any(|school| school.eq_ignore_ascii_case(name))
            });
            if !native && !bound {
                return Err(
                    "Greater Spell Focus requires actual Spell Focus in this same school".into(),
                );
            }
        }
        let mut qualified = d.clone();
        qualified.stats = snapshot.stats.clone();
        for requirement in &feat.requirements {
            match crate::effects::predicate_result(Some(requirement), &qualified, &state) {
                Some(true) => {}
                Some(false) => return Err("Hexblade bonus feat prerequisite is not met".into()),
                None => return Err("Hexblade bonus feat prerequisite data is unresolved".into()),
            }
        }
        let mut result = d.clone();
        result.hexblade_bonus_feats.insert(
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
            .ok_or("Revision overflow")?;
        Ok(result)
    }
    pub fn activate_hexblade_unluck(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        let level = d.level_in_class("Hexblade");
        if level < 12 || !active(d) || d.class_play.arcane.hexblade_supernatural_suppressed {
            return Err("Aura of Unluck requires active unsuppressed Hexblade 12".into());
        }
        if d.class_play
            .arcane
            .hexblade_unluck_until
            .is_some_and(|until| until > d.class_play.scene.encounter.seconds)
        {
            return Err("Aura of Unluck is already running".into());
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err("Track the actual own turn for this free action".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register Hexblade")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("A conscious capable Hexblade must activate the aura".into());
        }
        let capacity = if level >= 20 {
            3
        } else if level >= 16 {
            2
        } else {
            1
        };
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get("hexblade_unluck")
            .copied()
            .unwrap_or(0);
        if used >= capacity {
            return Err("No Aura of Unluck uses remain".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let charisma = (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10)
            .div_euclid(2)
            .max(0);
        let expires = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add((3 + charisma as u64) * 6)
            .ok_or("Aura expiry overflow")?;
        let mut state = d.class_play.clone();
        state.arcane.hexblade_unluck_until = Some(expires);
        state
            .scene
            .resources
            .daily
            .insert("hexblade_unluck".into(), used + 1);
        crate::feature_resolution::finish(state,true,vec![format!("Aura of Unluck: free action, use {}/{capacity}; 20% miss chance against melee/ranged attack rolls until second {expires}. No armor bonus, concealment qualification or protection against effects without attack rolls.",used+1)])
    }
    pub fn use_hexblade_curse(
        &self,
        d: &CharacterDraft,
        target: &str,
        will_die: u32,
        visible: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        let level = d.level_in_class("Hexblade");
        if !active(d)
            || d.class_play.arcane.hexblade_supernatural_suppressed
            || !(1..=20).contains(&will_die)
        {
            return Err("Require an active unsuppressed Hexblade and actual Will d20".into());
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err("Track the actual own turn for this free action".into());
        }
        let curse_turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .ok_or("Restore actual own-turn tracking")?
            .turn;
        if d.class_play.arcane.hexblade_curse_turn == Some(curse_turn) {
            return Err("Complete Warrior errata permits only one Hexblade's Curse per round, regardless of remaining daily uses or the prior target's save".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register Hexblade")?;
        let victim = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register curse target")?;
        if target == "self"
            || actor.dead
            || actor.unconscious
            || victim.dead
            || !visible
            || crate::targeting::distance(actor, victim) > 60
            || !matches!(
                victim.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err("Curse a visible accessible foe within 60 feet while conscious".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        if d.class_play
            .arcane
            .hexblade_curse_save_immunity
            .get(target)
            .is_some_and(|until| *until > d.class_play.scene.encounter.seconds)
        {
            return Err(
                "This foe's successful save grants immunity to this Hexblade's curse for 24 hours"
                    .into(),
            );
        }
        let capacity = 1 + (level.min(20) - 1) / 4;
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get("hexblade_curse")
            .copied()
            .unwrap_or(0);
        if used >= capacity {
            return Err("No Hexblade curse daily uses remain".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let charisma =
            (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
        let dc = 10 + i64::from(level / 2) + i64::from(charisma);
        let bonus = self.effective_save_bonus(d, target, pcgen_core::magic::SaveKind::Will)?;
        let saved =
            crate::feature_resolution::saving_throw_succeeds(d, target, will_die, bonus, dc);
        let penalty = if level >= 19 {
            6
        } else if level >= 7 {
            4
        } else {
            2
        };
        let mut state = d.class_play.clone();
        state
            .scene
            .resources
            .daily
            .insert("hexblade_curse".into(), used + 1);
        state.arcane.hexblade_curse_turn = Some(curse_turn);
        if saved {
            state.arcane.hexblade_curse_save_immunity.insert(
                target.into(),
                state
                    .scene
                    .encounter
                    .seconds
                    .checked_add(86400)
                    .ok_or("Curse immunity expiry overflow")?,
            );
        } else {
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(3600)
                .ok_or("Curse expiry overflow")?;
            state
                .arcane
                .hexblade_curses
                .push(pcgen_core::hexblade::HexbladeCurse {
                    target: target.into(),
                    penalty,
                    dc,
                    expires,
                });
        }
        crate::feature_resolution::finish(state,!saved,vec![format!("Hexblade curse on {target}: free action, use {}/{capacity} spent; Will {will_die}+{bonus} vs DC {dc}, saved {saved}. Failure gives -{penalty} on attacks, saves, ability/skill checks and weapon damage for one hour; curse copies do not stack. Successful save grants this source's 24-hour immunity. No spell slot or SR check.",used+1)])
    }
    pub(crate) fn hexblade_arcane_resistance(
        &self,
        d: &CharacterDraft,
        target: &str,
        save: pcgen_core::magic::SaveKind,
    ) -> Result<i32, String> {
        if target != "self"
            || save == pcgen_core::magic::SaveKind::None
            || d.level_in_class("Hexblade") < 2
            || !active(d)
            || d.class_play.arcane.hexblade_supernatural_suppressed
        {
            return Ok(0);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        Ok(((*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2)).max(1))
    }
    pub fn reconcile_hexblade_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<CharacterDraft, String> {
        let mut result = after.clone();
        if before.level_in_class("Hexblade") == 0 {
            return Ok(result);
        }
        if before
            .hexblade_bonus_feats
            .iter()
            .any(|(slot, record)| after.hexblade_bonus_feats.get(slot) != Some(record))
        {
            return Err(
                "Retain acquired Hexblade bonus feats; changes require an explicit retraining path"
                    .into(),
            );
        }
        if before
            .hexblade_spell_replacements
            .iter()
            .any(|(level, record)| after.hexblade_spell_replacements.get(level) != Some(record))
        {
            return Err("Retain acquired Hexblade spell exchange records; ordinary editing cannot reopen a spent exchange".into());
        }
        if before.hexblade_familiar_rituals != after.hexblade_familiar_rituals {
            return Err("Change familiar ritual records through their lifecycle operations, not ordinary character editing".into());
        }
        if before.hexblade_familiar_losses != after.hexblade_familiar_losses {
            return Err(
                "Change familiar loss and resurrection records through their lifecycle operations"
                    .into(),
            );
        }
        if before.hexblade_familiar_departure != after.hexblade_familiar_departure {
            return Err("Retain the ex-Hexblade familiar conversion and record departure through its lifecycle operation".into());
        }
        if before.class_play.companions.hexblade_familiar_binding
            != after.class_play.companions.hexblade_familiar_binding
        {
            return Err("Retain the native familiar actor binding and captured death; use lifecycle operations to change it".into());
        }
        if before
            .class_play
            .companions
            .hexblade_familiar_binding
            .as_ref()
            .is_some_and(|binding| !binding.retired && binding.death_pending.is_some())
            && (before.advancement != after.advancement || before.stats != after.stats)
        {
            return Err("Resolve the pending familiar-death save before changing advancement or ability scores; historical save-context replay is not implemented".into());
        }
        if before
            .hexblade_familiar_rituals
            .iter()
            .any(|ritual| ritual.completed)
        {
            let old: Vec<_> = before
                .companions
                .iter()
                .filter(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
                .collect();
            let new: Vec<_> = after
                .companions
                .iter()
                .filter(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
                .collect();
            if old != new {
                return Err("Change a natively acquired familiar through death, dismissal, resurrection or acquisition, not ordinary selection editing".into());
            }
        }
        if before.class_play.arcane.hexblade_fall.is_some() {
            result.class_play.arcane.hexblade_fall = before.class_play.arcane.hexblade_fall.clone();
        }
        if active(before) && good_aligned(after) {
            crate::hexblade_familiar::capture_bound_death(&mut result.class_play);
            result
                .class_play
                .arcane
                .hexblade_fall
                .get_or_insert_with(|| {
                    "Hexblade became good-aligned during a recorded character edit".into()
                });
            // No automatic refund or familiar from an unfinished ritual.
            if let Some(ritual) = result
                .hexblade_familiar_rituals
                .last_mut()
                .filter(|ritual| ritual.ended.is_none())
            {
                ritual.ended = Some(result.class_play.scene.encounter.seconds);
            }
            // The native acquisition proves ownership. Multiclass retention
            // and imported selections without that proof need separate rules.
            if before.level_in_class("Sorcerer") == 0
                && before.level_in_class("Wizard") == 0
                && after.level_in_class("Sorcerer") == 0
                && after.level_in_class("Wizard") == 0
                && !result
                    .class_play
                    .companions
                    .hexblade_familiar_binding
                    .as_ref()
                    .is_some_and(|binding| !binding.retired && binding.death_pending.is_some())
            {
                if let Some((index, ritual)) = before
                    .hexblade_familiar_rituals
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, ritual)| ritual.completed)
                {
                    if let Some(position) = result.companions.iter().position(|companion| {
                        companion.companion_type.eq_ignore_ascii_case("Familiar")
                            && companion
                                .race_id
                                .as_deref()
                                .is_some_and(|race| race.eq_ignore_ascii_case(&ritual.species))
                    }) {
                        result.companions.remove(position);
                        result
                            .class_play
                            .companions
                            .ordinary_familiar_health
                            .retain(|_, binding| binding.master != "self");
                        result
                            .class_play
                            .combat
                            .tactics
                            .encounter_familiars
                            .retain(|_, (master, _)| master != "self");
                        if let Some(binding) = result
                            .class_play
                            .companions
                            .hexblade_familiar_binding
                            .as_mut()
                        {
                            binding.retired = true;
                        }
                        result.hexblade_familiar_departure =
                            Some(pcgen_core::hexblade::HexbladeFamiliarDeparture {
                                ritual_index: index,
                                species: ritual.species.clone(),
                                converted_at: result.class_play.scene.encounter.seconds,
                                departed: None,
                            });
                    }
                }
            }
        }
        if after.level_in_class("Hexblade") > before.level_in_class("Hexblade")
            && (!active(before) || !active(after))
        {
            return Err("An ex-Hexblade cannot advance farther in Hexblade".into());
        }
        let class_level = result.level_in_class("Hexblade");
        if let Some(binding) = result
            .class_play
            .companions
            .hexblade_familiar_binding
            .as_mut()
            .filter(|binding| !binding.retired && binding.death_pending.is_none())
        {
            binding.class_level = class_level;
        }
        Ok(result)
    }
}
