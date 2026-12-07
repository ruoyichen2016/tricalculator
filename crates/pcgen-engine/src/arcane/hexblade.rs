//! Complete Warrior pp.5–8: source-conditional resistance, not a blanket save bonus.
use crate::{
    class_play::PlayResult,
    primitives::{
        ledger_error_to_engine_error,
        pool::{spend_daily_use, sync_ledger_pool, DailyCounter},
        timed::{
            is_lockout_active, sync_ledger_clock_from_seconds, SECONDS_PER_HOUR, SECONDS_PER_ROUND,
        },
    },
    CharacterDraft, Engine, EngineError, EngineResult,
};
use pcgen_core::{
    class_play::ClassPlay,
    encounter_ledger::{ApplyMarkRequest, EncounterLedger, LockoutKey, StartClockRequest},
    mechanisms::{ActorId, ChannelDelta, MechanismId, PoolId, PoolResetCadence},
};
use std::collections::BTreeMap;

pub(crate) use pcgen_engine_core::play_queries::hexblade::{active, curse_penalty};

/// Canonical `EncounterLedger` Table 2 daily pool ID for Hexblade's Curse.
pub(crate) const HEXBLADE_CURSE_POOL_ID: &str = "hexblade_curse";
/// Canonical `EncounterLedger` Table 2 daily pool ID for Hexblade Aura of Unluck.
pub(crate) const HEXBLADE_UNLUCK_POOL_ID: &str = "hexblade_unluck";
/// Canonical `EncounterLedger` Table 4 relational mark kind and Table 7 24h lockout kind.
pub(crate) const HEXBLADE_CURSE_MARK_KIND: &str = "hexblade_curse";
/// Canonical `EncounterLedger` Table 3 sustained clock ID for Aura of Unluck.
pub(crate) const HEXBLADE_UNLUCK_CLOCK_ID: &str = "hexblade:aura_of_unluck";
/// Prefix for per-target Hexblade Curse duration clocks in Table 3 (`sustained_clocks`).
pub(crate) const HEXBLADE_CURSE_CLOCK_PREFIX: &str = "hexblade:curse:";

pub(crate) fn hexblade_curse_daily_capacity(level: u32) -> u32 {
    if level == 0 {
        0
    } else {
        1 + (level.min(20).saturating_sub(1)) / 4
    }
}

pub(crate) fn hexblade_unluck_daily_capacity(level: u32) -> u32 {
    if level >= 20 {
        3
    } else if level >= 16 {
        2
    } else if level >= 12 {
        1
    } else {
        0
    }
}

pub(crate) fn hexblade_curse_clock_id(target: &str) -> String {
    format!("{HEXBLADE_CURSE_CLOCK_PREFIX}{target}")
}

/// Synchronizes Hexblade Curse & Aura of Unluck daily pools (Table 2), active curse/unluck
/// duration clocks (Table 3), active curse relational marks (Table 4), and per-target 24-hour
/// successful-save immunity lockouts (Table 7) onto `EncounterLedger`.
pub(crate) fn sync_hexblade_to_ledger(
    d: &CharacterDraft,
    state: &ClassPlay,
    ledger: &mut EncounterLedger,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    sync_ledger_clock_from_seconds(ledger, now)?;
    let self_actor = ActorId::new("self");
    let level = d.level_in_class("Hexblade");

    let curse_cap = hexblade_curse_daily_capacity(level);
    if curse_cap > 0 {
        sync_ledger_pool(
            ledger,
            &self_actor,
            &PoolId::new(HEXBLADE_CURSE_POOL_ID),
            DailyCounter::from_map(
                &state.scene.resources.daily,
                HEXBLADE_CURSE_POOL_ID,
                curse_cap,
            ),
            PoolResetCadence::Daily,
        );
    }

    let unluck_cap = hexblade_unluck_daily_capacity(level);
    if unluck_cap > 0 {
        sync_ledger_pool(
            ledger,
            &self_actor,
            &PoolId::new(HEXBLADE_UNLUCK_POOL_ID),
            DailyCounter::from_map(
                &state.scene.resources.daily,
                HEXBLADE_UNLUCK_POOL_ID,
                unluck_cap,
            ),
            PoolResetCadence::Daily,
        );
    }

    if !ledger.is_hexblade_supernatural_suppressed()
        && ledger
            .hexblade_unluck_until()
            .is_some_and(|until| until > now)
    {
        if let Some(until) = ledger.hexblade_unluck_until() {
            let rem_rounds = u32::try_from(until.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
                .unwrap_or(u32::MAX)
                .max(1);
            ledger
                .start_clock(StartClockRequest {
                    actor: self_actor.clone(),
                    clock_id: HEXBLADE_UNLUCK_CLOCK_ID.to_string(),
                    mechanism_id: MechanismId::new("hexblade:aura_of_unluck"),
                    display_name: "Aura of Unluck (20% miss chance)".to_string(),
                    concurrency: None,
                    max_duration_rounds: Some(rem_rounds),
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .map_err(ledger_error_to_engine_error)?;
        }
    } else {
        ledger
            .cease_clock(&self_actor, HEXBLADE_UNLUCK_CLOCK_ID)
            .map_err(ledger_error_to_engine_error)?;
    }

    // Prune expired Table 7 24h Hexblade save immunity lockouts while preserving active ones.
    for (target, until) in ledger.hexblade_curse_save_immunities() {
        let lockout_key = LockoutKey::per_target(
            self_actor.clone(),
            HEXBLADE_CURSE_MARK_KIND,
            target.as_str(),
        );
        if until <= now {
            ledger.cooldown_lockouts.remove(&lockout_key);
        }
    }

    // Rebuild active curse marks (Table 4) and duration clocks (Table 3) for this source.
    let stale_clocks: Vec<String> = ledger
        .sustained_clocks
        .keys()
        .filter(|k| k.actor == self_actor && k.clock_id.starts_with(HEXBLADE_CURSE_CLOCK_PREFIX))
        .map(|k| k.clock_id.clone())
        .collect();
    for clock_id in stale_clocks {
        ledger
            .cease_clock(&self_actor, &clock_id)
            .map_err(ledger_error_to_engine_error)?;
    }
    ledger
        .relational_marks
        .retain(|k, _| !(k.source == self_actor && k.kind == HEXBLADE_CURSE_MARK_KIND));

    let mut strongest: BTreeMap<String, (u32, u64)> = BTreeMap::new();
    for curse in &state.arcane.hexblade_curses {
        if curse.expires <= now {
            continue;
        }
        strongest
            .entry(curse.target.clone())
            .and_modify(|(penalty, expires)| {
                if curse.penalty > *penalty
                    || (curse.penalty == *penalty && curse.expires > *expires)
                {
                    *penalty = curse.penalty;
                    *expires = curse.expires;
                }
            })
            .or_insert((curse.penalty, curse.expires));
    }

    for (target, (penalty, expires)) in strongest {
        let delta = -i32::try_from(penalty)
            .map_err(|_| EngineError::overflow("Hexblade curse penalty overflow"))?;
        let rem_rounds = u32::try_from(expires.saturating_sub(now).div_ceil(SECONDS_PER_ROUND))
            .unwrap_or(u32::MAX)
            .max(1);
        let lockout_key = LockoutKey::per_target(
            self_actor.clone(),
            HEXBLADE_CURSE_MARK_KIND,
            target.as_str(),
        );
        if !is_lockout_active(ledger, &lockout_key) {
            ledger
                .apply_relational_mark(ApplyMarkRequest {
                    source: self_actor.clone(),
                    kind: HEXBLADE_CURSE_MARK_KIND.to_string(),
                    target: ActorId::new(target.as_str()),
                    mechanism_id: MechanismId::new("hexblade:curse"),
                    duration_rounds: Some(rem_rounds),
                    max_targets_per_source: 0,
                    replace_oldest_on_exceed: false,
                    bypass_dr: false,
                    channel_deltas: vec![
                        ChannelDelta::new("combat.attack", "untyped", delta),
                        ChannelDelta::new("save.all", "untyped", delta),
                        ChannelDelta::new("skill.all", "untyped", delta),
                        ChannelDelta::new("ability.check", "untyped", delta),
                        ChannelDelta::new("combat.damage", "untyped", delta),
                    ],
                    target_cooldown_hours: None,
                })
                .map_err(ledger_error_to_engine_error)?;
        }
        ledger
            .start_clock(StartClockRequest {
                actor: self_actor.clone(),
                clock_id: hexblade_curse_clock_id(&target),
                mechanism_id: MechanismId::new("hexblade:curse"),
                display_name: format!("Hexblade's Curse on {target} (-{penalty})"),
                concurrency: None,
                max_duration_rounds: Some(rem_rounds),
                linger_rounds: 0,
                on_cease_conditions: Vec::new(),
                evict_ids: Vec::new(),
            })
            .map_err(ledger_error_to_engine_error)?;
    }

    Ok(())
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
        && !d.encounter_ledger.is_hexblade_supernatural_suppressed()
        && d.encounter_ledger
            .hexblade_unluck_until()
            .is_some_and(|until| until > d.class_play.scene.encounter.seconds)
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

fn retire_fallen_hexblade_familiar(
    before: &CharacterDraft,
    after: &CharacterDraft,
    result: &mut CharacterDraft,
) {
    if before.level_in_class("Sorcerer") != 0
        || before.level_in_class("Wizard") != 0
        || after.level_in_class("Sorcerer") != 0
        || after.level_in_class("Wizard") != 0
        || result
            .class_play
            .companions
            .hexblade_familiar_binding
            .as_ref()
            .is_some_and(|binding| !binding.retired && binding.death_pending.is_some())
    {
        return;
    }
    let Some((index, ritual)) = before
        .hexblade_familiar_rituals
        .iter()
        .enumerate()
        .rev()
        .find(|(_, ritual)| ritual.completed)
    else {
        return;
    };
    let Some(position) = result.companions.iter().position(|companion| {
        companion.companion_type.eq_ignore_ascii_case("Familiar")
            && companion
                .race_id
                .as_deref()
                .is_some_and(|race| race.eq_ignore_ascii_case(&ritual.species))
    }) else {
        return;
    };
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
    result.hexblade_familiar_departure = Some(pcgen_core::hexblade::HexbladeFamiliarDeparture {
        ritual_index: index,
        species: ritual.species.clone(),
        converted_at: result.class_play.scene.encounter.seconds,
        departed: None,
    });
}

impl Engine {
    /// Projects active Hexblade Curse & Aura of Unluck pools, clocks, marks, and 24-hour
    /// save-immunity lockouts from `d.class_play` onto `d.encounter_ledger`.
    pub fn sync_hexblade_encounter_ledger(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<EncounterLedger> {
        let mut ledger = d.encounter_ledger.clone();
        sync_hexblade_to_ledger(d, &d.class_play, &mut ledger)?;
        Ok(ledger)
    }

    pub fn record_external_hexblade_curse_removal(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        actual_removal: bool,
    ) -> EngineResult<PlayResult> {
        if !actual_removal
            || source.trim().is_empty()
            || source.len() > 4000
            || !d.class_play.scene.actors.contains_key(target)
            || !d.class_play.arcane.hexblade_curses.iter().any(|curse| {
                curse.target == target && curse.expires > d.class_play.scene.encounter.seconds
            })
        {
            return Err(EngineError::rule_failure(
                "Record an actual completed effect that removes/dispels the registered target's native Hexblade curse, with original source evidence; this does not execute a spell",
            ));
        }
        let mut state = d.class_play.clone();
        let count = remove_curses(&mut state, target, source.trim());
        crate::primitives::sla::finish_checked(
            state,
            true,
            vec![format!(
                "External curse-removal effect ended {count} native Hexblade curse records on {target}; source and original curse parameters retained. Daily uses, this round's curse limit, successful-save immunity and other curse families are unchanged."
            )],
        )
    }

    /// Removes active Hexblade curses on `target` across both `ClassPlay` and `EncounterLedger`
    /// without altering daily pool spends or 24-hour save-immunity lockouts.
    pub fn record_external_hexblade_curse_removal_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        source: &str,
        actual_removal: bool,
    ) -> EngineResult<(PlayResult, EncounterLedger)> {
        let play =
            self.record_external_hexblade_curse_removal(d, target, source, actual_removal)?;
        let mut next_ledger = ledger.clone();
        sync_hexblade_to_ledger(d, &play.state, &mut next_ledger)?;
        Ok((play, next_ledger))
    }

    pub fn select_hexblade_bonus_feat(
        &self,
        d: &CharacterDraft,
        slot: u32,
        name: &str,
    ) -> EngineResult<CharacterDraft> {
        self.select_hexblade_bonus_feat_with_school(d, slot, name, None)
    }

    pub fn select_hexblade_bonus_feat_with_school(
        &self,
        d: &CharacterDraft,
        slot: u32,
        name: &str,
        school: Option<&str>,
    ) -> EngineResult<CharacterDraft> {
        let slot_levels = crate::bonus_feats::hexblade_bonus_feat_levels(self.pack());
        if !slot_levels.contains(&slot)
            || d.level_in_class("Hexblade") < slot
            || d.hexblade_bonus_feats.contains_key(&slot)
        {
            return Err(EngineError::rule_failure(format!(
                "Choose an acquired unspent Hexblade bonus feat slot at {}",
                crate::bonus_feats::format_level_list(slot_levels, "or")
            )));
        }
        if d.build_history.is_some() {
            return Err(EngineError::missing_evidence(
                "Historical Hexblade bonus feats need an ordered acquisition path",
            ));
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
            .ok_or_else(|| EngineError::invalid_input("Unknown feat"))?;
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
            return Err(EngineError::invalid_input(
                "Choose a feat from the printed Hexblade bonus list",
            ));
        }
        let choice = if targeted {
            let school = school.ok_or_else(|| {
                EngineError::invalid_input("Choose enchantment, necromancy or transmutation")
            })?;
            let canonical = ["Enchantment", "Necromancy", "Transmutation"]
                .into_iter()
                .find(|name| name.eq_ignore_ascii_case(school))
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Hexblade bonus Spell Focus is limited to enchantment, necromancy or transmutation",
                    )
                })?;
            Some(pcgen_core::tactics::ClassFeatChoice::School {
                name: canonical.into(),
            })
        } else {
            if school.is_some() {
                return Err(EngineError::invalid_input(
                    "This feat does not choose a school",
                ));
            }
            None
        };
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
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
            return Err(EngineError::rule_failure(
                "The feat is already active from another source; mixed targeted acquisition needs its own binding path",
            ));
        }
        if targeted
            && d.hexblade_bonus_feats
                .values()
                .any(|record| record.feat_id == feat.id.key && record.choice == choice)
        {
            return Err(EngineError::rule_failure(
                "This school-specific feat is already acquired for that school",
            ));
        }
        if !targeted
            && feat
                .effects
                .iter()
                .any(|effect| matches!(&effect.action, pcgen_core::EffectAction::Choose { .. }))
        {
            return Err(EngineError::needs_ruling(
                "This feat has an unresolved target choice",
            ));
        }
        let state = self.apply_effects(d);
        if feat.name.eq_ignore_ascii_case("Greater Spell Focus") {
            let Some(pcgen_core::tactics::ClassFeatChoice::School { name }) = &choice else {
                return Err(EngineError::invalid_input(
                    "Greater Spell Focus requires a school",
                ));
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
                return Err(EngineError::rule_failure(
                    "Greater Spell Focus requires actual Spell Focus in this same school",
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
                        "Hexblade bonus feat prerequisite is not met",
                    ));
                }
                None => {
                    return Err(EngineError::missing_evidence(
                        "Hexblade bonus feat prerequisite data is unresolved",
                    ));
                }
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
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }

    pub fn activate_hexblade_unluck(&self, d: &CharacterDraft) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        let level = d.level_in_class("Hexblade");
        if level < 12 || !active(d) || d.encounter_ledger.is_hexblade_supernatural_suppressed() {
            return Err(EngineError::rule_failure(
                "Aura of Unluck requires active unsuppressed Hexblade 12",
            ));
        }
        if d.encounter_ledger
            .hexblade_unluck_until()
            .is_some_and(|until| until > d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "Aura of Unluck is already running",
            ));
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(EngineError::rule_failure(
                "Track the actual own turn for this free action",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register Hexblade"))?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err(EngineError::rule_failure(
                "A conscious capable Hexblade must activate the aura",
            ));
        }
        let capacity = hexblade_unluck_daily_capacity(level);
        DailyCounter::from_map(
            &d.class_play.scene.resources.daily,
            HEXBLADE_UNLUCK_POOL_ID,
            capacity,
        )
        .require_available(1, "No Aura of Unluck uses remain")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2)
            .max(0);
        let expires = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add((3 + charisma as u64) * SECONDS_PER_ROUND)
            .ok_or_else(|| EngineError::overflow("Aura expiry overflow"))?;
        let mut state = d.class_play.clone();
        let after = spend_daily_use(
            &mut state.scene.resources.daily,
            HEXBLADE_UNLUCK_POOL_ID,
            capacity,
            1,
            "No Aura of Unluck uses remain",
        )?;
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_hexblade_unluck_until(Some(expires));
        crate::primitives::sla::finish_checked_with_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Aura of Unluck: free action, use {}/{capacity}; 20% miss chance against melee/ranged attack rolls until second {expires}. No armor bonus, concealment qualification or protection against effects without attack rolls.",
                after.spent
            )],
        )
    }

    /// Activates Hexblade *Aura of Unluck* while keeping Table 2 daily pool and Table 3 sustained
    /// clock synchronized on `EncounterLedger`.
    pub fn activate_hexblade_unluck_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
    ) -> EngineResult<(PlayResult, EncounterLedger)> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let pool_key = pcgen_core::encounter_ledger::PoolKey::new(
            ActorId::new("self"),
            PoolId::new(HEXBLADE_UNLUCK_POOL_ID),
        );
        if synced
            .pools
            .get(&pool_key)
            .is_some_and(|pool| pool.remaining() == 0)
        {
            return Err(EngineError::rule_failure("No Aura of Unluck uses remain"));
        }
        let mut draft = d.clone();
        draft.encounter_ledger = synced.clone();
        let play = self.activate_hexblade_unluck(&draft)?;
        if let Some(updated) = play.ledger.clone() {
            synced = updated;
        }
        sync_hexblade_to_ledger(&draft, &play.state, &mut synced)?;
        Ok((play, synced))
    }

    pub fn use_hexblade_curse(
        &self,
        d: &CharacterDraft,
        target: &str,
        will_die: u32,
        visible: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        let level = d.level_in_class("Hexblade");
        if !active(d) || d.encounter_ledger.is_hexblade_supernatural_suppressed() {
            return Err(EngineError::rule_failure(
                "Require an active unsuppressed Hexblade and actual Will d20",
            ));
        }
        if !(1..=20).contains(&will_die) {
            return Err(EngineError::invalid_input(
                "Require an active unsuppressed Hexblade and actual Will d20",
            ));
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(EngineError::rule_failure(
                "Track the actual own turn for this free action",
            ));
        }
        let curse_turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .ok_or_else(|| EngineError::missing_evidence("Restore actual own-turn tracking"))?
            .turn;
        if d.class_play.arcane.hexblade_curse_turn == Some(curse_turn) {
            return Err(EngineError::rule_failure(
                "Complete Warrior errata permits only one Hexblade's Curse per round, regardless of remaining daily uses or the prior target's save",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register Hexblade"))?;
        let victim = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register curse target"))?;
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
            return Err(EngineError::rule_failure(
                "Curse a visible accessible foe within 60 feet while conscious",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        if d.encounter_ledger
            .hexblade_curse_save_immunity_until(target)
            .is_some_and(|until| until > d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "This foe's successful save grants immunity to this Hexblade's curse for 24 hours",
            ));
        }
        let capacity = hexblade_curse_daily_capacity(level);
        DailyCounter::from_map(
            &d.class_play.scene.resources.daily,
            HEXBLADE_CURSE_POOL_ID,
            capacity,
        )
        .require_available(1, "No Hexblade curse daily uses remain")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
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
        let after = spend_daily_use(
            &mut state.scene.resources.daily,
            HEXBLADE_CURSE_POOL_ID,
            capacity,
            1,
            "No Hexblade curse daily uses remain",
        )?;
        state.arcane.hexblade_curse_turn = Some(curse_turn);
        let mut ledger = d.encounter_ledger.clone();
        if saved {
            let until = state
                .scene
                .encounter
                .seconds
                .checked_add(24 * SECONDS_PER_HOUR)
                .ok_or_else(|| EngineError::overflow("Curse immunity expiry overflow"))?;
            ledger.set_hexblade_curse_save_immunity(target, until);
        } else {
            let expires = state
                .scene
                .encounter
                .seconds
                .checked_add(SECONDS_PER_HOUR)
                .ok_or_else(|| EngineError::overflow("Curse expiry overflow"))?;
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
        crate::primitives::sla::finish_checked_with_ledger(
            state,
            ledger,
            !saved,
            vec![format!(
                "Hexblade curse on {target}: free action, use {}/{capacity} spent; Will {will_die}+{bonus} vs DC {dc}, saved {saved}. Failure gives -{penalty} on attacks, saves, ability/skill checks and weapon damage for one hour; curse copies do not stack. Successful save grants this source's 24-hour immunity. No spell slot or SR check.",
                after.spent
            )],
        )
    }

    /// Executes *Hexblade's Curse* while enforcing canonical Table 7 per-target 24h lockouts
    /// and synchronizing Table 2 daily pool, Table 3 curse duration clock, Table 4 relational mark,
    /// and Table 7 lockout onto `EncounterLedger`.
    pub fn use_hexblade_curse_with_ledger(
        &self,
        d: &CharacterDraft,
        ledger: &EncounterLedger,
        target: &str,
        will_die: u32,
        visible: bool,
    ) -> EngineResult<(PlayResult, EncounterLedger)> {
        let mut synced = ledger.clone();
        sync_ledger_clock_from_seconds(&mut synced, d.class_play.scene.encounter.seconds)?;
        let lockout_key =
            LockoutKey::per_target(ActorId::new("self"), HEXBLADE_CURSE_MARK_KIND, target);
        if is_lockout_active(&synced, &lockout_key) {
            return Err(EngineError::rule_failure(
                "This foe's successful save grants immunity to this Hexblade's curse for 24 hours",
            ));
        }
        let pool_key = pcgen_core::encounter_ledger::PoolKey::new(
            ActorId::new("self"),
            PoolId::new(HEXBLADE_CURSE_POOL_ID),
        );
        if synced
            .pools
            .get(&pool_key)
            .is_some_and(|pool| pool.remaining() == 0)
        {
            return Err(EngineError::rule_failure(
                "No Hexblade curse daily uses remain",
            ));
        }
        let mut draft = d.clone();
        draft.encounter_ledger = synced.clone();
        let play = self.use_hexblade_curse(&draft, target, will_die, visible)?;
        if let Some(updated) = play.ledger.clone() {
            synced = updated;
        }
        sync_hexblade_to_ledger(&draft, &play.state, &mut synced)?;
        Ok((play, synced))
    }

    pub(crate) fn hexblade_arcane_resistance(
        &self,
        d: &CharacterDraft,
        target: &str,
        save: pcgen_core::magic::SaveKind,
    ) -> EngineResult<i32> {
        if target != "self"
            || save == pcgen_core::magic::SaveKind::None
            || d.level_in_class("Hexblade") < 2
            || !active(d)
            || d.encounter_ledger.is_hexblade_supernatural_suppressed()
        {
            return Ok(0);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let cha = *snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?;
        Ok(((cha - 10).div_euclid(2)).max(1))
    }

    pub fn reconcile_hexblade_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<CharacterDraft> {
        let mut result = after.clone();
        if before.level_in_class("Hexblade") == 0 {
            return Ok(result);
        }
        if before
            .hexblade_bonus_feats
            .iter()
            .any(|(slot, record)| after.hexblade_bonus_feats.get(slot) != Some(record))
        {
            return Err(EngineError::rule_failure(
                "Retain acquired Hexblade bonus feats; changes require an explicit retraining path",
            ));
        }
        if before
            .hexblade_spell_replacements
            .iter()
            .any(|(level, record)| after.hexblade_spell_replacements.get(level) != Some(record))
        {
            return Err(EngineError::rule_failure(
                "Retain acquired Hexblade spell exchange records; ordinary editing cannot reopen a spent exchange",
            ));
        }
        if before.hexblade_familiar_rituals != after.hexblade_familiar_rituals {
            return Err(EngineError::rule_failure(
                "Change familiar ritual records through their lifecycle operations, not ordinary character editing",
            ));
        }
        if before.hexblade_familiar_losses != after.hexblade_familiar_losses {
            return Err(EngineError::rule_failure(
                "Change familiar loss and resurrection records through their lifecycle operations",
            ));
        }
        if before.hexblade_familiar_departure != after.hexblade_familiar_departure {
            return Err(EngineError::rule_failure(
                "Retain the ex-Hexblade familiar conversion and record departure through its lifecycle operation",
            ));
        }
        if before.class_play.companions.hexblade_familiar_binding
            != after.class_play.companions.hexblade_familiar_binding
        {
            return Err(EngineError::rule_failure(
                "Retain the native familiar actor binding and captured death; use lifecycle operations to change it",
            ));
        }
        if before
            .class_play
            .companions
            .hexblade_familiar_binding
            .as_ref()
            .is_some_and(|binding| !binding.retired && binding.death_pending.is_some())
            && (before.advancement != after.advancement || before.stats != after.stats)
        {
            return Err(EngineError::not_implemented(
                "Resolve the pending familiar-death save before changing advancement or ability scores; historical save-context replay is not implemented",
            ));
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
                return Err(EngineError::rule_failure(
                    "Change a natively acquired familiar through death, dismissal, resurrection or acquisition, not ordinary selection editing",
                ));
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
            if let Some(ritual) = result
                .hexblade_familiar_rituals
                .last_mut()
                .filter(|ritual| ritual.ended.is_none())
            {
                ritual.ended = Some(result.class_play.scene.encounter.seconds);
            }
            retire_fallen_hexblade_familiar(before, after, &mut result);
        }
        if after.level_in_class("Hexblade") > before.level_in_class("Hexblade")
            && (!active(before) || !active(after))
        {
            return Err(EngineError::rule_failure(
                "An ex-Hexblade cannot advance farther in Hexblade",
            ));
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
