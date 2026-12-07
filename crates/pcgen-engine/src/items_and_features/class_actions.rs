//! Situational class abilities use class levels, never advanced spellcasting levels.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::*;
use serde::Serialize;
pub(crate) fn end_devoted_dazes(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    source: &str,
) {
    for effect in state
        .martial_stealth
        .devoted_inquisitor_dazes
        .iter_mut()
        .filter(|effect| effect.target == target && effect.ended.is_none())
    {
        effect.ended = Some(state.scene.encounter.seconds);
        effect.source.push_str(&format!("; ended: {source}"));
    }
}
pub(crate) fn expire_devoted_dazes(
    state: &mut pcgen_core::class_play::ClassPlay,
    facts: &mut Vec<String>,
) {
    let Some(turn) = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .map(|turn| turn.turn)
    else {
        return;
    };
    for effect in state
        .martial_stealth
        .devoted_inquisitor_dazes
        .iter_mut()
        .filter(|effect| effect.ended.is_none() && turn >= effect.ends_on_turn)
    {
        effect.ended = Some(state.scene.encounter.seconds);
        facts.push(format!("Devoted Inquisitor daze on {} ended before actual own turn {turn}; other daze/stun sources retain their own durations.",effect.target));
    }
}

#[derive(Debug, Serialize)]
pub struct TriggerEffect {
    pub duration: Option<String>,
    pub range_multiplier: u32,
}
#[derive(Debug, Serialize)]
pub struct ClassActionResolution {
    pub trigger_effect: Option<TriggerEffect>,
    pub feature: String,
    pub action: String,
    pub success: bool,
    pub facts: Vec<String>,
    /// Situational values, never silently added to unrelated character totals.
    pub modifiers: std::collections::BTreeMap<String, i32>,
    pub charges_spent: Option<u32>,
}
impl Engine {
    pub(crate) fn bardic_music_linger_seconds(&self, d: &CharacterDraft) -> u64 {
        if self.selected_class_pair_feat(d, "Lingering Song") {
            60
        } else {
            30
        }
    }
    pub fn bardic_music_progression_level(&self, d: &CharacterDraft) -> u32 {
        [
            "Bard",
            "Sublime Chord",
            "Seeker of the Song",
            "Lyric Thaumaturge",
            "Fochlucan Lyrist",
            "Virtuoso",
        ]
        .iter()
        .map(|class| d.level_in_class(class))
        .sum()
    }
    pub fn bardic_music_daily_limit(&self, d: &CharacterDraft) -> u32 {
        let bard = self.bardic_music_progression_level(d);
        if bard == 0 {
            return 0;
        }
        let extra_music = if self.selected_class_pair_feat(d, "Extra Music") {
            self.pack()
                .entities
                .iter()
                .find(|entity| {
                    entity.category == pcgen_core::EntityCategory::Feat
                        && entity.name.eq_ignore_ascii_case("Extra Music")
                })
                .map_or(0, |entity| {
                    u32::try_from(
                        d.abilities
                            .iter()
                            .filter(|(category, key)| {
                                category.eq_ignore_ascii_case("FEAT")
                                    && (key.eq_ignore_ascii_case(&entity.id.key)
                                        || key.eq_ignore_ascii_case(&entity.name))
                            })
                            .count(),
                    )
                    .unwrap_or(u32::MAX)
                })
        } else {
            0
        };
        bard.saturating_add(if self.selected_class_pair_feat(d, "Devoted Performer") {
            d.level_in_class("Paladin")
        } else {
            0
        })
        .saturating_add(extra_music.saturating_mul(4))
    }
    pub(crate) fn ascetic_unarmed_level(&self, d: &CharacterDraft) -> u32 {
        let monk = d.level_in_class("Monk");
        if monk == 0 {
            return 0;
        }
        [
            ("Ascetic Hunter", "Ranger"),
            ("Ascetic Knight", "Paladin"),
            ("Ascetic Rogue", "Rogue"),
        ]
        .iter()
        .filter(|(feat, _)| self.selected_class_pair_feat(d, feat))
        .fold(monk, |level, (_, class)| {
            level.saturating_add(d.level_in_class(class))
        })
    }
    pub(crate) fn devoted_smite_damage_level(&self, d: &CharacterDraft) -> u32 {
        let paladin = d.level_in_class("Paladin");
        if paladin == 0 {
            return 0;
        }
        [
            ("Ascetic Knight", "Monk"),
            ("Devoted Performer", "Bard"),
            ("Devoted Tracker", "Ranger"),
        ]
        .iter()
        .filter(|(feat, _)| self.selected_class_pair_feat(d, feat))
        .fold(paladin, |level, (_, class)| {
            level.saturating_add(d.level_in_class(class))
        })
    }
    pub fn ascetic_mage_available(&self, d: &CharacterDraft) -> bool {
        self.selected_class_pair_feat(d, "Ascetic Mage")
    }
    pub(crate) fn ascetic_mage_strike_bonus(&self, d: &CharacterDraft) -> i32 {
        if !self.selected_class_pair_feat(d, "Ascetic Mage") {
            return 0;
        }
        d.class_play
            .martial_stealth
            .ascetic_mage_empowerment
            .as_ref()
            .filter(|effect| {
                effect.expires > d.class_play.scene.encounter.seconds
                    && d.class_play
                        .combat
                        .tactics
                        .reactive_actions
                        .as_ref()
                        .is_some_and(|turn| turn.turn < effect.ends_at_turn)
            })
            .map_or(0, |effect| effect.bonus as i32)
    }
    fn validate_ascetic_mage_sacrifice(
        &self,
        d: &CharacterDraft,
        track: &str,
        spell: &str,
    ) -> EngineResult<(String, String, u32, u32, pcgen_core::CastingType)> {
        let class = self
            .pack()
            .classes
            .get(track)
            .ok_or_else(|| EngineError::invalid_input("Unknown daily spellcasting track"))?;
        if class.id.eq_ignore_ascii_case("Druid")
            && !crate::druid_actions::druid_abilities_available(d)
            || class.id.eq_ignore_ascii_case("Paladin") && !crate::paladin::active(d)
        {
            return Err(EngineError::rule_failure(
                "That class's daily spells are unavailable through lost standing",
            ));
        }
        if !matches!(
            class.casting_type,
            pcgen_core::CastingType::Prepared | pcgen_core::CastingType::Spontaneous
        ) {
            return Err(EngineError::rule_failure(
                "Sacrifice requires a supported daily prepared or spontaneous spell allotment",
            ));
        }
        let catalog = self.spell_catalog_checked(d, &class.id)?;
        let selected = catalog
            .iter()
            .find(|entry| {
                entry.spell.eq_ignore_ascii_case(spell) && entry.known && !entry.prohibited
            })
            .ok_or_else(|| {
                EngineError::rule_failure("Choose an available spell on this daily casting track")
            })?;
        let level = selected.level;
        let mut errors = Vec::new();
        let levels = crate::magic::casting_levels(self.pack(), d, &mut errors);
        if !errors.is_empty() {
            return Err(EngineError::rule_failure(errors.join("; ")));
        }
        let progression = levels
            .get(&class.id)
            .ok_or_else(|| EngineError::rule_data("Casting progression unavailable"))?;
        let base = *class
            .spell_slots
            .get(progression)
            .and_then(|row| row.get(level as usize))
            .ok_or_else(|| {
                EngineError::rule_failure("That daily spell level has not been acquired")
            })?;
        let minimum = self
            .class_magic(&class.id)
            .map_or(0, |magic| magic.first_spell_level);
        if level < minimum || level > 9 {
            return Err(EngineError::invalid_input("Unsupported daily spell level"));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let score = *snapshot
            .stats
            .get(
                class
                    .spellcasting_ability
                    .as_ref()
                    .ok_or_else(|| EngineError::rule_data("Casting ability unavailable"))?,
            )
            .ok_or_else(|| EngineError::rule_data("Casting score unavailable"))?;
        let modifier = (score - 10).div_euclid(2);
        let extra = if level > 0 && modifier >= level as i32 {
            1 + (modifier - level as i32) as u32 / 4
        } else {
            0
        };
        let track_key = class.id.to_ascii_lowercase();
        let spent = d
            .class_play
            .scene
            .resources
            .slots_spent
            .get(&track_key)
            .and_then(|row| row.get(&level))
            .copied()
            .unwrap_or(0);
        if spent
            >= base
                .checked_add(extra)
                .ok_or_else(|| EngineError::overflow("Daily slot allowance overflow"))?
        {
            return Err(EngineError::rule_failure(
                "No unspent daily slot of this level",
            ));
        }
        let prepared_key = format!("{}|{}", track_key, selected.spell.to_ascii_lowercase());
        if class.casting_type == pcgen_core::CastingType::Prepared
            && d.prepared_copies(&class.id, &selected.spell)
                .map_err(EngineError::from_legacy)?
                <= d.class_play
                    .scene
                    .resources
                    .prepared_spent
                    .get(&prepared_key)
                    .copied()
                    .unwrap_or(0)
        {
            return Err(EngineError::rule_failure(
                "No unspent prepared copy of this spell",
            ));
        }
        Ok((
            class.id.clone(),
            selected.spell.clone(),
            level,
            spent,
            class.casting_type,
        ))
    }

    pub fn empower_ascetic_mage(
        &self,
        d: &CharacterDraft,
        track: &str,
        spell: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::monk_actions::require_action_available(d).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(d).map_err(EngineError::from_legacy)?;
        if !self.selected_class_pair_feat(d, "Ascetic Mage") {
            return Err(EngineError::rule_failure("Acquire Ascetic Mage first"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead
            || actor.unconscious
            || ["dazed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "The actor cannot activate Ascetic Mage",
            ));
        }
        let (class_id, spell_name, level, spent, casting_type) =
            self.validate_ascetic_mage_sacrifice(d, track, spell)?;
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or_else(|| {
                EngineError::rule_failure("Open the actual own turn for this swift action")
            })?
            .turn;
        let track_key = class_id.to_ascii_lowercase();
        let prepared_key = format!("{}|{}", track_key, spell_name.to_ascii_lowercase());
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_swift(&mut state).map_err(EngineError::from_legacy)?;
        state
            .scene
            .resources
            .slots_spent
            .entry(track_key)
            .or_default()
            .insert(
                level,
                spent
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Slot expenditure overflow"))?,
            );
        if casting_type == pcgen_core::CastingType::Prepared {
            let used = state
                .scene
                .resources
                .prepared_spent
                .entry(prepared_key)
                .or_default();
            *used = used
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Prepared expenditure overflow"))?;
        }
        state.martial_stealth.ascetic_mage_empowerment =
            Some(pcgen_core::class_play::AsceticMageEmpowerment {
                bonus: level,
                expires: state
                    .scene
                    .encounter
                    .seconds
                    .checked_add(6)
                    .ok_or_else(|| EngineError::overflow("Empowerment expiry overflow"))?,
                ends_at_turn: turn
                    .checked_add(1)
                    .ok_or_else(|| EngineError::overflow("Turn overflow"))?,
            });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Ascetic Mage sacrificed {spell_name} from {class_id} at spell level {level}: one daily spell and swift action spent; unarmed attack and damage +{level} for one round. No spell is cast, component/XP cost charged, held charge discharged, or spell effect created.")])
    }
    pub fn devoted_inquisitor_available(&self, d: &CharacterDraft) -> bool {
        self.selected_class_pair_feat(d, "Devoted Inquisitor")
    }
    pub fn record_devoted_inquisitor_save(
        &self,
        d: &CharacterDraft,
        die: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !self.devoted_inquisitor_available(d) {
            return Err(EngineError::rule_failure(
                "Acquire Devoted Inquisitor and supply its target Will d20",
            ));
        }
        if !(1..=20).contains(&die) {
            return Err(EngineError::invalid_input(
                "Acquire Devoted Inquisitor and supply its target Will d20",
            ));
        }
        let target = d
            .class_play
            .divine
            .pending_smite_target
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Declare the Smite Evil target first"))?;
        let mut state = d.class_play.clone();
        state.combat.tactics.devoted_inquisitor_save =
            Some(pcgen_core::tactics::DevotedInquisitorSave {
                target: target.clone(),
                die,
            });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Devoted Inquisitor Will d20 recorded for {target}; it is used only if this smiting attack also qualifies for Sneak Attack. No extra action or daily use spent.")])
    }
    pub(crate) fn resolve_devoted_inquisitor(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        target: &str,
        save: Option<&pcgen_core::tactics::DevotedInquisitorSave>,
        facts: &mut Vec<String>,
    ) -> EngineResult<()> {
        if state
            .scene
            .actors
            .get(target)
            .is_none_or(|actor| actor.dead)
        {
            return Ok(());
        }
        if crate::combat::immune(state, target, pcgen_core::class_play::BodyImmunity::Dazed) {
            facts.push(format!(
                "{target}: immune to dazing; Devoted Inquisitor has no effect"
            ));
            return Ok(());
        }
        let die = save
            .filter(|save| save.target == target)
            .map(|save| save.die)
            .ok_or_else(|| {
                EngineError::missing_evidence("Record the Devoted Inquisitor target's Will d20 before resolving this qualifying smiting Sneak Attack")
            })?;
        let stats = crate::feature_resolution::encounter_stats(d);
        let charisma = (*stats
            .get("CHA")
            .ok_or_else(|| EngineError::rule_data("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let dc = 10 + i64::from(d.total_level() / 2) + i64::from(charisma);
        let bonus = self.effective_save_bonus(d, target, pcgen_core::magic::SaveKind::Will)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(d, target, die, bonus, dc);
        if !saved {
            if let Some(turn) = state
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .filter(|turn| turn.own_turn_open)
                .map(|turn| turn.turn)
            {
                state.martial_stealth.devoted_inquisitor_dazes.push(
                    pcgen_core::class_play::DevotedInquisitorDaze {
                        target: target.into(),
                        applied_turn: turn,
                        ends_on_turn: turn
                            .checked_add(1)
                            .ok_or_else(|| EngineError::overflow("Daze turn overflow"))?,
                        started: state.scene.encounter.seconds,
                        ended: None,
                        dc,
                        die,
                        save_bonus: bonus,
                        source: "Native Devoted Inquisitor smiting Sneak Attack".into(),
                    },
                );
            } else {
                let until = state
                    .scene
                    .encounter
                    .seconds
                    .checked_add(6)
                    .ok_or_else(|| EngineError::overflow("Daze expiry overflow"))?;
                state
                    .combat
                    .tactics
                    .dazed_until
                    .entry(target.into())
                    .and_modify(|old| *old = (*old).max(until))
                    .or_insert(until);
            }
        }
        facts.push(format!("Devoted Inquisitor: {target} Will {die} + {bonus} vs DC {dc}; saved {saved}. Failure dazes for one round without the AC penalties of stunning."));
        Ok(())
    }
    /// Class-specific standing for a genuinely added level, not old history.
    pub fn require_class_advancement(&self, d: &CharacterDraft, class: &str) -> EngineResult<()> {
        let current = d.materialized().map_err(EngineError::from_legacy)?;
        if class.eq_ignore_ascii_case("Cleric") {
            crate::cleric_faith::require(&current)?;
        }
        if class.eq_ignore_ascii_case("Wu Jen") {
            let level = current.level_in_class("Wu Jen");
            if level == 1
                && !current
                    .abilities
                    .iter()
                    .any(|(pool, _)| pool.eq_ignore_ascii_case("wu_jen_bonus_metamagic_1"))
            {
                return Err(EngineError::rule_failure("Choose the first-level Wu Jen bonus metamagic feat before gaining another Wu Jen level"));
            }
            if level == 6 && current.wu_jen_elemental_mastery.is_none() {
                return Err(EngineError::rule_failure(
                    "Choose Wu Jen Elemental Mastery before gaining another Wu Jen level",
                ));
            }
            if level == 1
                && current
                    .wu_jen_taboos
                    .get(&1)
                    .is_none_or(|taboo| taboo.trim().is_empty())
            {
                return Err(EngineError::rule_failure(
                    "Choose the first-level Wu Jen taboo before gaining another Wu Jen level",
                ));
            }
            if [3, 9, 12, 15, 18].contains(&level) {
                if !current.wu_jen_spell_secrets.contains_key(&level) {
                    return Err(EngineError::rule_failure(format!("Choose the Wu Jen level {level} Spell Secret before gaining another Wu Jen level")));
                }
                if current
                    .wu_jen_taboos
                    .get(&level)
                    .is_none_or(|taboo| taboo.trim().is_empty())
                {
                    return Err(EngineError::rule_failure(format!("Record the additional taboo for the Wu Jen level {level} Spell Secret before gaining another Wu Jen level")));
                }
            }
        }
        if class.eq_ignore_ascii_case("Druid") {
            return self
                .require_druid_advancement(&current, class)
                .map_err(EngineError::from_legacy);
        }
        if class.eq_ignore_ascii_case("Bard") || class.eq_ignore_ascii_case("Barbarian") {
            crate::spontaneous_domain::cleric_alignment_axes(&current.alignment).map_err(|_| {
                EngineError::missing_evidence(format!("Record a recognized actual alignment before {class} advancement; blank or unknown alignment does not establish nonlawful eligibility"))
            })?;
        }
        let lawful = crate::knight_defense::lawful(&current);
        if class.eq_ignore_ascii_case("Wu Jen") && lawful {
            return Err(EngineError::rule_failure(
                "Wu Jen advancement requires a nonlawful alignment",
            ));
        }
        let has_feat = |name: &str| self.selected_class_pair_feat(&current, name);
        let pair_exception = |restricted: &str, other: &str| {
            let feat = match (
                restricted.to_ascii_lowercase().as_str(),
                other.to_ascii_lowercase().as_str(),
            ) {
                ("monk", "ranger") => "Ascetic Hunter",
                ("monk", "paladin") | ("paladin", "monk") => "Ascetic Knight",
                ("monk", "sorcerer") => "Ascetic Mage",
                ("monk", "rogue") => "Ascetic Rogue",
                ("paladin", "rogue") => "Devoted Inquisitor",
                ("paladin", "bard") => "Devoted Performer",
                ("paladin", "ranger") => "Devoted Tracker",
                _ => return false,
            };
            has_feat(feat)
        };
        if (class.eq_ignore_ascii_case("Bard") && !has_feat("Devoted Performer")
            || class.eq_ignore_ascii_case("Barbarian"))
            && lawful
        {
            return Err(EngineError::rule_failure(format!("A lawful character cannot gain another {class} level; retained abilities follow that class's own rules")));
        }
        if class.eq_ignore_ascii_case("Monk") && !lawful {
            return Err(EngineError::rule_failure("A nonlawful ex-Monk cannot gain another Monk level; existing Monk abilities are retained"));
        }
        if class.eq_ignore_ascii_case("Paladin") && !crate::paladin::standing_allows(&current) {
            return Err(EngineError::rule_failure("Paladin advancement requires lawful-good alignment and no unresolved recorded fall"));
        }
        if class.eq_ignore_ascii_case("Monk") || class.eq_ignore_ascii_case("Paladin") {
            if let Some(first) = current
                .advancement
                .iter()
                .filter(|frame| {
                    frame
                        .lanes
                        .iter()
                        .any(|lane| lane.class_id.eq_ignore_ascii_case(class))
                })
                .map(|frame| frame.character_level)
                .min()
            {
                let departure = current
                    .advancement
                    .iter()
                    .filter(|frame| frame.character_level > first)
                    .filter(|frame| {
                        frame.lanes.iter().any(|lane| {
                            !lane.class_id.eq_ignore_ascii_case(class)
                                && !pair_exception(class, &lane.class_id)
                        })
                    })
                    .min_by_key(|frame| frame.character_level);
                if let Some(frame) = departure {
                    return Err(EngineError::rule_failure(format!("Core {class} multiclass return is barred after another class was raised at character level {}. A feat, prestige-class or campaign exception requires its source-specific handling; this core path cannot assume one.",frame.character_level)));
                }
                if current
                    .advancement
                    .iter()
                    .any(|frame| frame.character_level >= first && frame.lanes.len() > 1)
                {
                    return Err(EngineError::needs_ruling(format!("{class} continuation in simultaneous multi-lane advancement needs an explicit applicable multiclass ruling; the single-class core rule cannot infer it")));
                }
            }
        }
        Ok(())
    }

    fn snapshot_ability_mod(snapshot: &crate::CharacterSnapshot, key: &str) -> EngineResult<i32> {
        snapshot
            .stats
            .get(key)
            .map(|v| (v - 10).div_euclid(2))
            .ok_or_else(|| EngineError::rule_data(format!("{key} is unavailable")))
    }

    fn resolve_class_action_grow_wings(
        &self,
        levels: &[crate::ClassLevelSummary],
        spent_seconds: u32,
        use_seconds: u32,
        armor_or_restrictive_clothing: bool,
        grappling: bool,
        result: &mut ClassActionResolution,
    ) -> EngineResult<()> {
        let (level, wings) = levels
            .iter()
            .find_map(|l| {
                self.class_magic(&l.class_id)?
                    .wings
                    .as_ref()
                    .filter(|w| l.level >= w.at_level)
                    .map(|w| (l.level, w))
            })
            .ok_or_else(|| EngineError::rule_failure("Grow Wings is not acquired"))?;
        if armor_or_restrictive_clothing || grappling {
            return Err(EngineError::rule_failure(
                "Wings cannot grow in armor, restrictive clothing, or a grapple",
            ));
        }
        let total = level
            .checked_mul(wings.minutes_per_level)
            .and_then(|n| n.checked_mul(60))
            .ok_or_else(|| EngineError::overflow("Wing duration overflow"))?;
        if use_seconds == 0
            || spent_seconds
                .checked_add(use_seconds)
                .is_none_or(|n| n > total)
        {
            return Err(EngineError::rule_failure(
                "Requested flight exceeds the remaining daily duration",
            ));
        }
        result.feature = "Grow Wings".into();
        result.action = "Standard action to grow or dismiss".into();
        result.facts = vec![
            format!(
                "Flight: {} feet, {} maneuverability",
                wings.speed_feet, wings.maneuverability
            ),
            format!(
                "Daily duration: {total} seconds; {} seconds remain after this use",
                total - spent_seconds - use_seconds
            ),
            "Supernatural ability; ordinary spell metamagic does not apply".into(),
        ];
        Ok(())
    }

    fn resolve_class_action_exorcism(
        &self,
        snapshot: &crate::CharacterSnapshot,
        levels: &[crate::ClassLevelSummary],
        roll: u32,
        possessor_hit_dice: u32,
        possessor_charisma: i32,
        result: &mut ClassActionResolution,
    ) -> EngineResult<()> {
        let level = levels
            .iter()
            .find(|l| {
                self.class_magic(&l.class_id)
                    .is_some_and(|m| m.exorcism_from_level.is_some_and(|n| l.level >= n))
            })
            .ok_or_else(|| EngineError::rule_failure("Exorcism is not acquired"))?
            .level;
        if !(1..=20).contains(&roll)
            || possessor_hit_dice == 0
            || possessor_hit_dice > 10000
            || !(1..=10000).contains(&possessor_charisma)
        {
            return Err(EngineError::invalid_input(
                "Supply a d20 roll, positive possessor HD, and positive Charisma score",
            ));
        }
        let cha_mod = Self::snapshot_ability_mod(snapshot, "CHA")?;
        let check = roll as i64 + level as i64 + cha_mod as i64;
        let dc = 10 + possessor_hit_dice as i64 + (possessor_charisma as i64 - 10).div_euclid(2);
        result.feature = "Exorcism".into();
        result.action = "Full-round action".into();
        result.success = check >= dc;
        result.facts = vec![
            format!("Class-level check: {roll} + {level} + {cha_mod} = {check}; DC {dc}"),
            if result.success {
                "Possessor expelled; it cannot possess this victim again for 24 hours".into()
            } else {
                "Possession continues; natural 20 is not automatic success".into()
            },
            "No turning attempts or spell slots spent; supernatural ability".into(),
        ];
        Ok(())
    }

    fn resolve_class_action_weave_tapestry(
        &self,
        draft: &CharacterDraft,
        snapshot: &crate::CharacterSnapshot,
        levels: &[crate::ClassLevelSummary],
        request: &ClassActionRequest,
        result: &mut ClassActionResolution,
    ) -> EngineResult<()> {
        let ClassActionRequest::WeaveTapestry {
            class_id,
            roll,
            threatened,
            distracted,
            members,
        } = request
        else {
            return Err(EngineError::invalid_input("Expected WeaveTapestry request"));
        };
        if !levels.iter().any(|l| {
            self.class_magic(&l.class_id)
                .is_some_and(|m| m.tapestry_from_level.is_some_and(|n| l.level >= n))
        }) {
            return Err(EngineError::rule_failure(
                "Eldritch Tapestry is not acquired",
            ));
        }
        let class = self
            .pack()
            .classes
            .values()
            .find(|c| {
                c.id.eq_ignore_ascii_case(class_id)
                    && c.spell_power == pcgen_core::SpellPowerType::Arcane
            })
            .ok_or_else(|| EngineError::invalid_input("Choose an acquired arcane casting track"))?;
        self.spell_catalog_checked(draft, class_id)?;
        let maximum = Self::snapshot_ability_mod(
            snapshot,
            class
                .spellcasting_ability
                .as_deref()
                .ok_or_else(|| EngineError::rule_data("Casting ability unavailable"))?,
        )?
        .max(0) as u32;
        self.weave_members(draft, members)?;
        if members.len() as u32 > maximum {
            return Err(EngineError::rule_failure(
                "Too many allies for the casting ability modifier",
            ));
        }
        let allies = members.len();
        let check = self
            .skill_check_total(draft, "Craft (Weaving)", *roll, *threatened || *distracted)
            .map_err(EngineError::from_legacy)?;
        let die = (*roll).unwrap_or(10);
        let skill = check - i64::from(die);
        result.feature = "Eldritch Tapestry".into();
        result.action = "10 minutes".into();
        result.success = check >= 15;
        result.facts = vec![
            format!("Craft (Weaving): {die} + {skill} = {check}; DC 15"),
            format!(
                "{allies} allies, maximum {maximum}; caster connected without using an ally place"
            ),
            if result.success {
                "Lasts 24 hours or until replaced by a new tapestry".into()
            } else {
                "No tapestry created".into()
            },
        ];
        Ok(())
    }

    fn resolve_class_action_metamagic_trigger(
        &self,
        draft: &CharacterDraft,
        levels: &[crate::ClassLevelSummary],
        request: &ClassActionRequest,
        result: &mut ClassActionResolution,
    ) -> EngineResult<()> {
        let ClassActionRequest::MetamagicTrigger {
            spell,
            item_creation_feat,
            metamagic,
            charges,
            base_charges,
        } = request
        else {
            return Err(EngineError::invalid_input(
                "Expected MetamagicTrigger request",
            ));
        };
        if !levels.iter().any(|l| {
            self.class_magic(&l.class_id)
                .is_some_and(|m| m.trigger_from_level.is_some_and(|n| l.level >= n))
        }) {
            return Err(EngineError::rule_failure(
                "Metamagic Spell Trigger is not acquired",
            ));
        }
        if !["Craft Wand", "Craft Staff"].contains(&item_creation_feat.as_str())
            || !draft
                .abilities
                .iter()
                .any(|(_, name)| name.eq_ignore_ascii_case(item_creation_feat))
        {
            return Err(EngineError::rule_failure(
                "The corresponding Craft Wand or Craft Staff feat is required",
            ));
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell))
            .ok_or_else(|| EngineError::invalid_input("Unknown trigger spell"))?;
        let state = self.apply_effects(draft);
        let mut effective = 0;
        let mut duration = spell.profile.duration.clone();
        let mut multiplier = 1;
        if *base_charges == 0 {
            return Err(EngineError::invalid_input(
                "Metamagic Spell Trigger requires a charge-consuming item",
            ));
        }
        let mut cost = *base_charges;
        for (i, rule) in metamagic.iter().enumerate() {
            if metamagic[..i].contains(rule) {
                return Err(EngineError::invalid_input(
                    "A metamagic feat cannot be applied twice",
                ));
            }
            let feat = self
                .pack()
                .entities
                .iter()
                .find(|e| {
                    e.metadata.spell_rule == Some(*rule)
                        && crate::effects::ability_matches_draft(self.pack(), draft, e)
                })
                .ok_or_else(|| {
                    EngineError::rule_failure("The applied metamagic feat is not possessed")
                })?;
            if feat
                .requirements
                .iter()
                .any(|p| crate::effects::predicate_result(Some(p), draft, &state) != Some(true))
            {
                return Err(EngineError::rule_failure(
                    "Metamagic prerequisites are unmet or unavailable",
                ));
            }
            if *rule == SpellRule::Still {
                result
                    .facts
                    .push("Still Spell has no benefit on spell-trigger items".into());
            }
            let delta = crate::metamagic::transform(
                self.pack(),
                spell,
                *rule,
                false,
                crate::metamagic::MetamagicState {
                    effective: &mut effective,
                    duration: &mut duration,
                    range: spell.profile.range,
                    multiplier: &mut multiplier,
                },
            )?;
            cost = cost
                .checked_add(crate::class_features::improved_cost(
                    self.pack(),
                    draft,
                    delta,
                ))
                .ok_or_else(|| EngineError::overflow("Charge cost overflow"))?;
        }
        if *charges < cost {
            return Err(EngineError::rule_failure(format!(
                "Requires {cost} charges"
            )));
        }
        result.trigger_effect = Some(TriggerEffect {
            duration: duration.clone(),
            range_multiplier: multiplier,
        });
        result.charges_spent = Some(cost);
        result.feature = "Metamagic Spell Trigger".into();
        result.action = if metamagic.contains(&SpellRule::Quicken) {
            "Swift action"
        } else {
            "Use the item's activation time"
        }
        .into();
        result.facts.push(format!("{cost} charges consumed; {} remain. Duration: {}; range multiplier {multiplier}; area multiplier {}",charges-cost,duration.unwrap_or("Unspecified".into()),if metamagic.contains(&SpellRule::Widen){2}else{1}));
        Ok(())
    }

    fn resolve_class_action_sacred_defense(
        &self,
        draft: &CharacterDraft,
        levels: &[crate::ClassLevelSummary],
        target_kind: &str,
        desecrated: bool,
        result: &mut ClassActionResolution,
    ) -> EngineResult<()> {
        let level = levels
            .iter()
            .find(|l| {
                self.class_magic(&l.class_id)
                    .is_some_and(|m| m.sacred_features)
            })
            .ok_or_else(|| EngineError::rule_failure("Sacred Exorcist is not acquired"))?
            .level;
        result.feature = "Sacred defenses".into();
        result.action = "Passive; situational bonuses do not alter unrelated checks".into();
        if level >= 2 {
            result.modifiers.insert("possession_save_sacred".into(), 4);
            result
                .modifiers
                .insert("possession_dispel_sacred".into(), 2);
            result.modifiers.insert(
                "evil_outsider_or_undead_charm_compulsion_save_sacred".into(),
                2,
            );
            result.facts.push("Resist Possession: +4 sacred on possession saves; +2 sacred on dispel checks against possession; +2 sacred on saves against charms and compulsions from evil outsiders or undead".into());
        }
        if level >= 3 {
            let chosen_foe = draft
                .choices
                .get("Sacred Exorcist.ChosenFoe")
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Choose a permanent Chosen Foe in the character editor",
                    )
                })?;
            if !["undead", "evil_outsider"].contains(&chosen_foe.as_str()) {
                return Err(EngineError::invalid_input(
                    "Choose undead or evil_outsider as Chosen Foe",
                ));
            }
            let bonus = if level >= 9 {
                3
            } else if level >= 6 {
                2
            } else {
                1
            };
            let applied = if chosen_foe == target_kind { bonus } else { 0 };
            for skill in ["Bluff", "Intimidate", "Listen", "Sense Motive", "Spot"] {
                result
                    .modifiers
                    .insert(format!("{skill}_competence"), applied);
            }
            result
                .modifiers
                .insert("spell_resistance_check".into(), applied);
            result.facts.push(format!("Chosen Foe: +{applied} competence to Bluff, Intimidate, Listen, Sense Motive and Spot; +{applied} on caster-level checks to overcome spell resistance against this target"));
        }
        if level >= 5 {
            result.facts.push(if desecrated {"Consecrated Presence: suppressed by Desecrate; no aura bonuses while suppressed".into()}else{"Consecrated Presence: 20-foot moving Consecrate aura; +3 sacred on turning Charisma checks, undead -1 on attacks, damage and saves, no undead creation or summoning. A dedicated altar doubles these modifiers; an altar to another deity instead loses its connection.".into()});
        }
        Ok(())
    }

    fn resolve_class_action_sacred_spell(
        &self,
        snapshot: &crate::CharacterSnapshot,
        levels: &[crate::ClassLevelSummary],
        spell: &str,
        spent: u32,
        result: &mut ClassActionResolution,
    ) -> EngineResult<()> {
        let level = levels
            .iter()
            .find(|l| {
                self.class_magic(&l.class_id)
                    .is_some_and(|m| m.sacred_features)
            })
            .ok_or_else(|| EngineError::rule_failure("Sacred Exorcist is not acquired"))?
            .level;
        let feature = levels
            .iter()
            .find_map(|l| {
                self.class_magic(&l.class_id)?
                    .sacred_spells
                    .iter()
                    .find(|s| s.spell.eq_ignore_ascii_case(spell))
            })
            .ok_or_else(|| {
                EngineError::invalid_input("This Sacred Exorcist spell-like ability is not defined")
            })?;
        let uses = feature
            .tiers
            .iter()
            .filter(|t| t.level <= level)
            .max_by_key(|t| t.level)
            .map(|t| t.uses)
            .ok_or_else(|| {
                EngineError::rule_failure("This Sacred Exorcist spell-like ability is not acquired")
            })?;
        let period = &feature.period;
        if spent >= uses {
            return Err(EngineError::rule_failure(format!(
                "No {spell} uses remain this {period}"
            )));
        }
        result.feature = spell.into();
        result.action = "Standard action; spell-like ability".into();
        result.facts = vec![
            format!(
                "{} uses remaining this {period}; caster level {} (total Hit Dice)",
                uses - spent - 1,
                snapshot.total_level
            ),
            format!(
                "Save DC {} (Charisma-based)",
                10 + feature.spell_level as i32 + Self::snapshot_ability_mod(snapshot, "CHA")?
            ),
            "Spell-like abilities use neither spell slots nor ordinary metamagic feats".into(),
        ];
        Ok(())
    }

    pub fn class_action(
        &self,
        draft: &CharacterDraft,
        request: &ClassActionRequest,
    ) -> EngineResult<ClassActionResolution> {
        crate::monk_actions::require_action_available(draft).map_err(EngineError::from_legacy)?;
        crate::combat::require_attention(draft).map_err(EngineError::from_legacy)?;
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let levels = crate::engine::effective_class_levels(self.pack(), draft);
        let mut result = ClassActionResolution {
            trigger_effect: None,
            feature: String::new(),
            action: String::new(),
            success: true,
            facts: vec![],
            modifiers: Default::default(),
            charges_spent: None,
        };
        match request {
            ClassActionRequest::GrowWings {
                spent_seconds,
                use_seconds,
                armor_or_restrictive_clothing,
                grappling,
            } => self.resolve_class_action_grow_wings(
                &levels,
                *spent_seconds,
                *use_seconds,
                *armor_or_restrictive_clothing,
                *grappling,
                &mut result,
            )?,
            ClassActionRequest::Exorcism {
                roll,
                possessor_hit_dice,
                possessor_charisma,
            } => self.resolve_class_action_exorcism(
                &snapshot,
                &levels,
                *roll,
                *possessor_hit_dice,
                *possessor_charisma,
                &mut result,
            )?,
            ClassActionRequest::Detect { spell } => {
                let feature = levels
                    .iter()
                    .find_map(|l| {
                        self.class_magic(&l.class_id)?
                            .detections
                            .iter()
                            .find(|f| l.level >= f.at_level && f.spell.eq_ignore_ascii_case(spell))
                    })
                    .ok_or_else(|| {
                        EngineError::rule_failure("This detection ability is not acquired")
                    })?;
                // SRD: an unspecified SLA caster level defaults to the creature's HD.
                let hd = snapshot.total_level;
                result.feature = feature.spell.clone();
                result.action = "Standard action; maintain concentration".into();
                result.facts = vec![
                    format!("At will; spell-like ability caster level {hd}"),
                    format!(
                        "Save DC {} where the spell allows a save",
                        10 + feature.spell_level as i32
                            + Self::snapshot_ability_mod(&snapshot, "CHA")?
                    ),
                    "No spell slots or turning attempts spent; ordinary spell metamagic does not apply".into(),
                ];
            }
            ClassActionRequest::WeaveTapestry { .. } => {
                self.resolve_class_action_weave_tapestry(
                    draft,
                    &snapshot,
                    &levels,
                    request,
                    &mut result,
                )?;
            }
            ClassActionRequest::MetamagicTrigger { .. } => {
                self.resolve_class_action_metamagic_trigger(draft, &levels, request, &mut result)?;
            }
            ClassActionRequest::SacredDefense {
                target_kind,
                desecrated,
            } => self.resolve_class_action_sacred_defense(
                draft,
                &levels,
                target_kind,
                *desecrated,
                &mut result,
            )?,
            ClassActionRequest::SacredSpell { spell, spent } => {
                self.resolve_class_action_sacred_spell(
                    &snapshot,
                    &levels,
                    spell,
                    *spent,
                    &mut result,
                )?;
            }
        }
        Ok(result)
    }
}

#[derive(Debug, Serialize)]
pub struct QuiescentResolution {
    pub release_action: String,
    pub release_order: Vec<crate::magic::CastResolution>,
    pub slots_used: std::collections::BTreeMap<String, std::collections::BTreeMap<u32, u32>>,
    pub turning_used: u32,
}
impl Engine {
    /// Plan creation and release together. Stored effects consume their slots at
    /// preparation, not again at release; no duration elapses while dormant.
    pub fn quiescent_preview(
        &self,
        draft: &CharacterDraft,
        spells: &[CastRequest],
    ) -> EngineResult<QuiescentResolution> {
        if spells.is_empty() {
            return Err(EngineError::invalid_input(
                "Supply at least one spell to store",
            ));
        }
        let mut result=QuiescentResolution{release_action:"Move action; release ALL stored spells in casting order. Durations start now; supplied targets and ranges describe the release moment.".into(),release_order:vec![],slots_used:Default::default(),turning_used:0};
        for (index, spell) in spells.iter().enumerate() {
            let mut request = spell.clone();
            request.tapestry = true;
            request.quiescent = true;
            request.stored_spells = request
                .stored_spells
                .checked_add(index as u32)
                .ok_or_else(|| EngineError::overflow("Stored spell count overflow"))?;
            let key = request.class_id.to_ascii_lowercase();
            if let Some(spent) = result.slots_used.get(&key) {
                for (level, count) in spent {
                    let old = request.slots_spent.entry(*level).or_default();
                    *old = old
                        .checked_add(*count)
                        .ok_or_else(|| EngineError::overflow("Spent slots overflow"))?;
                }
            }
            request.turning_spent = request
                .turning_spent
                .checked_add(result.turning_used)
                .ok_or_else(|| EngineError::overflow("Turning use overflow"))?;
            let mut cast = self.cast_preview(draft, &request)?;
            cast.effect_timing="Duration starts on move-action release; no additional slots or turning attempts spent at release".into();
            *result
                .slots_used
                .entry(key)
                .or_default()
                .entry(cast.paid_slot_level)
                .or_default() += cast.paid_slots;
            result.turning_used += cast.turning_cost;
            result.release_order.push(cast);
        }
        Ok(result)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct DamagePacket {
    pub dice: u32,
    pub die_sides: u32,
    pub flat: i32,
    pub edge: i32,
    pub minimum: i64,
    pub maximum: i64,
}
#[derive(Debug, Clone, Serialize)]
pub struct DamageResolution {
    pub packets: Vec<DamagePacket>,
    pub area: bool,
    pub note: String,
}
pub(crate) fn damage_range(
    profile: &DamageProfile,
    caster_level: i32,
    edge: i32,
    metamagic: &[SpellRule],
) -> EngineResult<DamageResolution> {
    let bindings = std::collections::HashMap::from([("CASTERLEVEL".into(), caster_level)]);
    let eval = |expression: &str| {
        pcgen_formula::Formula::parse(expression)
            .and_then(|f| f.eval_i32(&bindings))
            .map_err(|e| EngineError::formula(format!("Damage formula: {e}")))
    };
    let dice = eval(&profile.dice)?;
    let count = eval(&profile.packets)?;
    let flat = eval(&profile.flat)?;
    if !(1..=1000).contains(&dice)
        || !(1..=1000).contains(&count)
        || !(2..=1000).contains(&profile.die_sides)
    {
        return Err(EngineError::invalid_input(
            "Damage dice/packet count is outside the supported positive range",
        ));
    }
    let empower = metamagic.contains(&SpellRule::Empower);
    let maximize = metamagic.contains(&SpellRule::Maximize);
    let mut packets = vec![];
    for index in 0..count {
        let bonus = if index == 0 { edge } else { 0 };
        let term = pcgen_core::abstract_values::DiceTerm::new(
            dice as u32,
            profile.die_sides,
            flat.saturating_add(bonus),
        );
        // Orthogonal Maximize + Empower via DiceTerm:
        // (count * sides + flat_attached) + floor((roll + flat_attached) / 2).
        let min_roll = dice;
        let max_roll = dice.saturating_mul(profile.die_sides as i32);
        let minimum = term.resolve_empower_maximize(min_roll, empower, maximize);
        let maximum = term.resolve_empower_maximize(max_roll, empower, maximize);
        packets.push(DamagePacket {
            dice: dice as u32,
            die_sides: profile.die_sides,
            flat,
            edge: bonus,
            minimum,
            maximum,
        });
    }
    Ok(DamageResolution{packets,area:profile.area,note:"Before saves, criticals, resistance and immunity. The first packet receives Edge (choose which missile gets it); area damage applies to each affected creature. Empower includes the additive damage subtotal; Maximize + Empower adds half the normally rolled result separately.".into()})
}
