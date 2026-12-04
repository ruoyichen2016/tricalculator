//! Committed single-class abilities. Preview and commit share the same resolver;
//! callers cannot supply their own remaining-resource counters.
use crate::class_play::PlayResult;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, magic::*};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ResourceAllowance {
    pub key: String,
    pub period: String,
    pub allowance: u32,
    pub spent: u32,
    pub remaining: u32,
}

fn finish(mut state: ClassPlay, success: bool, facts: Vec<String>) -> EngineResult<PlayResult> {
    state.revision = state
        .revision
        .checked_add(1)
        .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
    Ok(PlayResult {
        state,
        success,
        facts,
    })
}

impl Engine {
    pub fn queue_grappled_casting_check(
        &self,
        d: &CharacterDraft,
        die: u32,
        components_in_hand: bool,
    ) -> EngineResult<PlayResult> {
        self.queue_grappled_casting_check_with_repose_checked(d, die, components_in_hand, false)
    }

    pub fn queue_grappled_casting_check_with_repose_checked(
        &self,
        d: &CharacterDraft,
        die: u32,
        components_in_hand: bool,
        spend_repose_focus: bool,
    ) -> EngineResult<PlayResult> {
        if spend_repose_focus {
            crate::divine_mind::require_repose_focus(d).map_err(EngineError::rule_failure)?;
        }
        if !(1..=20).contains(&die) {
            return Err(EngineError::invalid_input(
                "Queue one grapple casting d20 while grappled, with any required components already in hand",
            ));
        }
        if !crate::concentration::grappled(&d.class_play)
            || !components_in_hand
            || d.class_play
                .combat
                .tactics
                .next_grappled_casting_check
                .is_some()
        {
            return Err(EngineError::rule_failure(
                "Queue one grapple casting d20 while grappled, with any required components already in hand",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_grappled_casting_check =
            Some(pcgen_core::tactics::GrappledCastingCheck {
                spend_repose_focus,
                die,
                components_in_hand,
            });
        finish(
            state,
            true,
            vec![
                "Grapple casting Concentration queued; actual spell must have no somatic component and take at most one standard action. This does not replace defensive casting.".into(),
            ],
        )
    }

    pub fn queue_grappled_casting_check_with_repose(
        &self,
        d: &CharacterDraft,
        die: u32,
        components_in_hand: bool,
        spend_repose_focus: bool,
    ) -> Result<PlayResult, String> {
        self.queue_grappled_casting_check_with_repose_checked(
            d,
            die,
            components_in_hand,
            spend_repose_focus,
        )
        .map_err(Into::into)
    }

    fn committed_grapple_check(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        cast: &crate::magic::CastResolution,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        self.resolve_grappled_casting_check(d, state, i64::from(cast.effective_level), facts)
            .map_err(EngineError::from_legacy)
    }

    fn committed_arcane_failure_check(
        &self,
        state: &mut ClassPlay,
        cast: &crate::magic::CastResolution,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let die = state.combat.tactics.next_cast_arcane_failure_roll.take();
        let chance = cast.arcane_failure_percent.ok_or_else(|| {
            EngineError::missing_evidence(
                "Verify armor/shield context before committing a casting with unknown arcane failure chance",
            )
        })?;
        if chance == 0 {
            return Ok(true);
        }
        let die = die.filter(|die| (1..=100).contains(die)).ok_or_else(|| {
            EngineError::missing_evidence(
                "Queue an arcane spell failure percentile before committing this armored casting",
            )
        })?;
        facts.push(format!(
            "Arcane spell failure percentile {die} vs {chance}%; committed casting costs remain spent."
        ));
        Ok(die > chance)
    }

    pub fn queue_cast_arcane_failure_roll_checked(
        &self,
        d: &CharacterDraft,
        die: u32,
    ) -> EngineResult<PlayResult> {
        if !(1..=100).contains(&die) {
            return Err(EngineError::invalid_input(
                "Supply a percentile from 1 to 100 with no previous ordinary arcane failure roll pending",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .next_cast_arcane_failure_roll
            .is_some()
        {
            return Err(EngineError::rule_failure(
                "Supply a percentile from 1 to 100 with no previous ordinary arcane failure roll pending",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_cast_arcane_failure_roll = Some(die);
        finish(
            state,
            true,
            vec![
                "Arcane failure percentile queued for the next ordinary casting or quiescent storage attempt. One-round casting retains its separate completion check.".into(),
            ],
        )
    }

    pub fn queue_cast_arcane_failure_roll(
        &self,
        d: &CharacterDraft,
        die: u32,
    ) -> Result<PlayResult, String> {
        self.queue_cast_arcane_failure_roll_checked(d, die)
            .map_err(Into::into)
    }

    fn committed_deafness_check(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        cast: &crate::magic::CastResolution,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let die = state.combat.tactics.next_cast_deafness_roll.take();
        let verbal = cast.class_id.eq_ignore_ascii_case("Bard")
            || self
                .pack()
                .spells
                .values()
                .find(|spell| spell.name.eq_ignore_ascii_case(&cast.spell))
                .is_some_and(|spell| spell.profile.verbal == Some(true));
        if !verbal
            || cast.applied_metamagic.contains(&SpellRule::Silent)
            || !crate::combat::condition(&d.class_play, "self", "deafened")
        {
            return Ok(true);
        }
        let die = die.filter(|die| (1..=100).contains(die)).ok_or_else(|| {
            EngineError::missing_evidence(
                "Queue an ordinary casting deafness percentile before committing",
            )
        })?;
        facts.push(format!(
            "Deaf verbal casting percentile {die}: 20% failure chance; casting resources and preparation spent once."
        ));
        Ok(die > 20)
    }

    pub fn queue_cast_deafness_roll_checked(
        &self,
        d: &CharacterDraft,
        die: u32,
    ) -> EngineResult<PlayResult> {
        if !(1..=100).contains(&die) {
            return Err(EngineError::invalid_input(
                "Supply a deafness casting percentile from 1 to 100",
            ));
        }
        if d.class_play
            .combat
            .tactics
            .next_cast_deafness_roll
            .is_some()
        {
            return Err(EngineError::rule_failure(
                "A deafness casting roll is already queued",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.next_cast_deafness_roll = Some(die);
        finish(
            state,
            true,
            vec![
                "Deafness percentile queued for the next committed ordinary casting attempt; preview does not consume it.".into(),
            ],
        )
    }

    pub fn queue_cast_deafness_roll(
        &self,
        d: &CharacterDraft,
        die: u32,
    ) -> Result<PlayResult, String> {
        self.queue_cast_deafness_roll_checked(d, die)
            .map_err(Into::into)
    }

    pub fn class_resources_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<Vec<ResourceAllowance>> {
        let s = self.evaluate(d);
        if !s.is_available() {
            return Err(EngineError::missing_evidence(s.diagnostics.join("; ")));
        }
        let mut out = vec![];
        let mut add = |key: String, period: &str, allowance: u32, spent: u32| {
            out.push(ResourceAllowance {
                key,
                period: period.into(),
                allowance,
                spent,
                remaining: allowance.saturating_sub(spent),
            });
        };
        for l in crate::engine::effective_class_levels(self.pack(), d) {
            let Some(m) = self.class_magic(&l.class_id) else {
                continue;
            };
            if let Some(w) = m.wings.as_ref().filter(|w| l.level >= w.at_level) {
                add(
                    "Grow Wings".into(),
                    "day (seconds)",
                    l.level
                        .checked_mul(w.minutes_per_level)
                        .and_then(|v| v.checked_mul(60))
                        .ok_or_else(|| EngineError::overflow("Wing allowance overflow"))?,
                    d.class_play.scene.resources.wings_seconds,
                );
            }
            for f in &m.sacred_spells {
                if let Some(t) = f
                    .tiers
                    .iter()
                    .filter(|t| t.level <= l.level)
                    .max_by_key(|t| t.level)
                {
                    let ledger = if f.period == "week" {
                        &d.class_play.scene.resources.weekly
                    } else {
                        &d.class_play.scene.resources.daily
                    };
                    add(
                        f.spell.clone(),
                        &f.period,
                        t.uses,
                        *ledger.get(&f.spell).unwrap_or(&0),
                    );
                }
            }
            for f in m
                .metamagic_features
                .iter()
                .filter(|f| f.at_level <= l.level)
            {
                let stat = s.stats.get(&f.uses_ability).ok_or_else(|| {
                    EngineError::missing_evidence("Resource ability score unavailable")
                })?;
                let allowance =
                    (i64::from(f.uses_base) + (i64::from(*stat) - 10).div_euclid(2)).max(0);
                let key = match f.mode {
                    MetamagicMode::Cooperative => "Cooperative Metamagic",
                    MetamagicMode::Effect => "Metamagic Effect",
                };
                add(
                    key.into(),
                    "day",
                    u32::try_from(allowance)
                        .map_err(|_| EngineError::overflow("Resource allowance overflow"))?,
                    *d.class_play.scene.resources.daily.get(key).unwrap_or(&0),
                );
            }
        }
        for feature in crate::class_features::resolve_feature_values(self.pack(), d, &s.stats)
            .map_err(EngineError::from_legacy)?
        {
            if let Some(allowance) = feature.daily_uses {
                let key = format!("{}: {}", feature.class_id, feature.name);
                let spent = *d.class_play.scene.resources.daily.get(&key).unwrap_or(&0);
                add(key, "day", allowance, spent);
            }
        }
        Ok(out)
    }

    pub fn class_resources(&self, d: &CharacterDraft) -> Result<Vec<ResourceAllowance>, String> {
        self.class_resources_checked(d).map_err(Into::into)
    }

    pub fn use_class_ability_checked(
        &self,
        d: &CharacterDraft,
        request: &ClassActionRequest,
        victim: &str,
        possessor: &str,
    ) -> EngineResult<PlayResult> {
        let mut request = request.clone();
        let mut state = d.class_play.clone();
        match &mut request {
            ClassActionRequest::SacredSpell { spell, spent } => {
                let allowance = self
                    .class_resources_checked(d)?
                    .into_iter()
                    .find(|r| r.key.eq_ignore_ascii_case(spell))
                    .ok_or_else(|| EngineError::rule_failure("Ability not acquired"))?;
                *spell = allowance.key;
                *spent = allowance.spent;
            }
            ClassActionRequest::GrowWings { spent_seconds, .. } => {
                *spent_seconds = state.scene.resources.wings_seconds
            }
            ClassActionRequest::Exorcism { .. } => {
                if victim.trim().is_empty() || possessor.trim().is_empty() {
                    return Err(EngineError::invalid_input(
                        "Victim and possessor IDs are required",
                    ));
                }
                if state
                    .scene
                    .resources
                    .exorcised
                    .get(victim)
                    .is_some_and(|p| p.contains_key(possessor))
                {
                    return Err(EngineError::rule_failure(
                        "This possessor is already barred from this victim for the recorded protection period",
                    ));
                }
            }
            ClassActionRequest::MetamagicTrigger { .. } => {
                return Err(EngineError::rule_failure(
                    "Use the item charge ledger for a spell-trigger item",
                ));
            }
            _ => {}
        }
        let result = self
            .class_action(d, &request)
            .map_err(EngineError::from_legacy)?;
        match &request {
            ClassActionRequest::SacredSpell { spell, spent } => {
                let allowance = self
                    .class_resources_checked(d)?
                    .into_iter()
                    .find(|r| &r.key == spell)
                    .ok_or_else(|| EngineError::rule_failure("Ability unavailable"))?;
                let ledger = if allowance.period == "week" {
                    &mut state.scene.resources.weekly
                } else {
                    &mut state.scene.resources.daily
                };
                ledger.insert(
                    spell.clone(),
                    spent
                        .checked_add(1)
                        .ok_or_else(|| EngineError::overflow("Resource overflow"))?,
                );
            }
            ClassActionRequest::GrowWings { use_seconds, .. } => {
                state.scene.resources.wings_seconds = state
                    .scene
                    .resources
                    .wings_seconds
                    .checked_add(*use_seconds)
                    .ok_or_else(|| EngineError::overflow("Wing expenditure overflow"))?;
            }
            ClassActionRequest::Exorcism { .. } if result.success => {
                state
                    .scene
                    .resources
                    .exorcised
                    .entry(victim.into())
                    .or_default()
                    .insert(possessor.into(), 86400);
            }
            ClassActionRequest::WeaveTapestry {
                class_id, members, ..
            } if result.success => {
                state.scene.resources.tapestry = Some(TapestryState {
                    casting_track: class_id.clone(),
                    members: members.clone(),
                    remaining_seconds: 86400,
                    stored: vec![],
                });
            }
            _ => {}
        }
        let mut facts = result.facts;
        for (key, value) in result.modifiers {
            facts.push(format!("{key}: {value:+}"));
        }
        finish(state, result.success, facts)
    }

    pub fn use_class_ability(
        &self,
        d: &CharacterDraft,
        request: &ClassActionRequest,
        victim: &str,
        possessor: &str,
    ) -> Result<PlayResult, String> {
        self.use_class_ability_checked(d, request, victim, possessor)
            .map_err(Into::into)
    }

    pub fn use_metamagic_feature_checked(
        &self,
        d: &CharacterDraft,
        request: &MetamagicRequest,
    ) -> EngineResult<PlayResult> {
        let mut request = request.clone();
        let key = match request.mode {
            MetamagicMode::Cooperative => "Cooperative Metamagic",
            MetamagicMode::Effect => "Metamagic Effect",
        };
        request.spent = *d.class_play.scene.resources.daily.get(key).unwrap_or(&0);
        let r = self
            .metamagic_preview(d, &request)
            .map_err(EngineError::from_legacy)?;
        let mut state = d.class_play.clone();
        state.scene.resources.daily.insert(
            key.into(),
            request
                .spent
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Resource overflow"))?,
        );
        finish(
            state,
            r.success,
            vec![
                format!(
                    "{key}: {} vs DC {}; {}; {} uses remain",
                    r.check_total,
                    r.spellcraft_dc,
                    if r.success {
                        "effect modified"
                    } else {
                        "attempt failed; use spent"
                    },
                    r.uses_remaining_after_attempt
                ),
                format!(
                    "Action: {}; duration: {}",
                    r.action,
                    r.resulting_duration.as_deref().unwrap_or("Unavailable")
                ),
            ],
        )
    }

    pub fn use_metamagic_feature(
        &self,
        d: &CharacterDraft,
        request: &MetamagicRequest,
    ) -> Result<PlayResult, String> {
        self.use_metamagic_feature_checked(d, request)
            .map_err(Into::into)
    }

    /// Calendar refresh does not erase ongoing commands, spells, tapestry or exorcism protection.
    pub fn refresh_class_resources_checked(
        &self,
        d: &CharacterDraft,
        period: &str,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        match period {
            "day" => {
                state.arcane.guardian_spirit_save = None;
                for breach in state
                    .arcane
                    .wu_jen_taboo_breaches
                    .values_mut()
                    .filter(|breach| breach.cleared_at.is_none())
                {
                    breach.cleared_at = Some(state.scene.encounter.seconds);
                }
                state.scene.resources.daily.clear();
                state.combat.tactics.knight_code_events.clear();
                state.combat.tactics.mettle_used.clear();
                state.combat.tactics.daunting_used.clear();
                state.combat.tactics.mettle_reward = false;
                state.combat.tactics.extra_challenge = 0;
                state.scene.resources.wings_seconds = 0;
                state.divine.air_spent = 0;
                state.scene.resources.turning_spent = 0;
                state.scene.resources.instant_spent = 0;
                state.scene.resources.sudden_spent.clear();
            }
            "week" => state.scene.resources.weekly.clear(),
            "spells" => {
                self.apply_spell_recovery_refresh(d, &mut state)?;
            }
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose day, week, or spells (after the required spell recovery)",
                ));
            }
        }
        finish(
            state,
            true,
            vec![format!(
                "New {period}: only resources with this refresh period were reset. Advance elapsed time separately."
            )],
        )
    }

    fn apply_spell_recovery_refresh(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
    ) -> EngineResult<()> {
        let mut recovery = d.clone();
        for loss in &mut recovery.class_play.divine.necromancy.timed_negative_levels {
            loss.slot_loss_after_refresh = false;
        }
        let snapshot = self.evaluate(&recovery);
        if !snapshot.is_available() {
            return Err(EngineError::missing_evidence(
                snapshot.diagnostics.join("; "),
            ));
        }
        let available = snapshot
            .spell_slots
            .iter()
            .filter(|(_, capacity)| **capacity > 0)
            .filter_map(|(key, _)| {
                key.rsplit_once('|')
                    .and_then(|(_, level)| level.parse::<u32>().ok())
                    .map(|level| (level, key.clone()))
            })
            .collect::<Vec<_>>();
        let highest = available.iter().map(|(level, _)| *level).max();
        let tracks = available
            .iter()
            .filter(|(level, _)| Some(*level) == highest)
            .map(|(_, key)| key.clone())
            .collect::<Vec<_>>();
        let mut choices =
            std::mem::take(&mut state.combat.tactics.drain_recovery_choices).into_iter();
        for loss in state
            .divine
            .necromancy
            .timed_negative_levels
            .iter_mut()
            .filter(|loss| loss.target == "self" && loss.expires > state.scene.encounter.seconds)
        {
            let chosen = if tracks.is_empty() {
                None
            } else if let Some(choice) = choices.next() {
                Some(
                    tracks
                        .iter()
                        .find(|track| track.eq_ignore_ascii_case(&choice))
                        .cloned()
                        .ok_or_else(|| {
                            EngineError::invalid_input(
                                "Recovery loss must use a highest-level native class|level track",
                            )
                        })?,
                )
            } else if tracks.len() == 1 {
                tracks.first().cloned()
            } else {
                return Err(EngineError::missing_evidence(
                    "Choose the highest-level class track lost for each active timed negative level before spell recovery",
                ));
            };
            loss.slot_loss_after_refresh = true;
            loss.lost_slot = chosen;
        }
        if choices.next().is_some() {
            return Err(EngineError::invalid_input(
                "Unused negative-level recovery choices; no spell resources refreshed",
            ));
        }
        state
            .scene
            .resources
            .slots_spent
            .retain(|class, _| class.eq_ignore_ascii_case("Spirit Shaman"));
        state.scene.resources.prepared_spent.clear();
        state.divine.cleric_preparation_kinds.clear();
        state.divine.cleric_domain_slots_spent.clear();
        Ok(())
    }

    pub fn refresh_class_resources(
        &self,
        d: &CharacterDraft,
        period: &str,
    ) -> Result<PlayResult, String> {
        self.refresh_class_resources_checked(d, period)
            .map_err(Into::into)
    }

    pub fn advance_class_time_checked(
        &self,
        d: &CharacterDraft,
        seconds: u32,
    ) -> EngineResult<PlayResult> {
        if seconds == 0 {
            return Err(EngineError::invalid_input("Elapsed time must be positive"));
        }
        let mut state = d.class_play.clone();
        for victims in state.scene.resources.exorcised.values_mut() {
            for remaining in victims.values_mut() {
                *remaining = remaining.saturating_sub(seconds);
            }
            victims.retain(|_, v| *v > 0);
        }
        state.scene.resources.exorcised.retain(|_, v| !v.is_empty());
        if let Some(t) = &mut state.scene.resources.tapestry {
            t.remaining_seconds = t.remaining_seconds.saturating_sub(seconds);
            if t.remaining_seconds == 0 {
                state.scene.resources.tapestry = None;
            }
        }
        finish(
            state,
            true,
            vec![format!(
                "Advanced tapestry and exorcism protections by {seconds} seconds. Spell control and Air effects retain their own encounter clock."
            )],
        )
    }

    pub fn advance_class_time(
        &self,
        d: &CharacterDraft,
        seconds: u32,
    ) -> Result<PlayResult, String> {
        self.advance_class_time_checked(d, seconds)
            .map_err(Into::into)
    }
}

impl Engine {
    pub fn store_weaving_checked(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
    ) -> EngineResult<PlayResult> {
        let t = d
            .class_play
            .scene
            .resources
            .tapestry
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Weave a tapestry first"))?;
        let targets = request
            .tapestry_targets
            .as_ref()
            .ok_or_else(|| EngineError::missing_evidence("Supply planned recipients"))?;
        if !request.class_id.eq_ignore_ascii_case(&t.casting_track) {
            return Err(EngineError::rule_failure(
                "Use the tapestry's selected casting track",
            ));
        }
        let mut request = request.clone();
        request.tapestry = true;
        request.quiescent = true;
        request.stored_spells = t.stored.len() as u32;
        fund_request(d, &mut request);
        let cast = self.cast_preview(d, &request)?;
        let mut state = d.class_play.clone();
        record_cast_costs(d, &mut state, &request, &cast, false)?;
        crate::feature_resolution::consume_spell_feints(&mut state);
        if self
            .pack()
            .classes
            .get(&cast.class_id)
            .is_some_and(|c| c.casting_type == pcgen_core::CastingType::Prepared)
        {
            let key = format!(
                "{}|{}",
                request.class_id.to_ascii_lowercase(),
                cast.spell.to_ascii_lowercase()
            );
            let aggregate = state
                .scene
                .resources
                .prepared_spent
                .entry(key.clone())
                .or_default();
            *aggregate = aggregate
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Prepared expenditure overflow"))?;
            let aggregate = *aggregate;
            if let Some(record) = state.divine.cleric_preparation_kinds.get_mut(&key) {
                record.ordinary_spent = record.ordinary_spent.checked_add(1).ok_or_else(|| {
                    EngineError::overflow("Ordinary preparation spending overflow")
                })?;
                record
                    .spending_history
                    .push(pcgen_core::class_play::ClericPreparationSpending {
                    seconds: state.scene.encounter.seconds,
                    ordinary: record.ordinary_spent,
                    domain: record.domain_spent,
                    aggregate,
                    source:
                        "Native stored casting; shared preview established ordinary-copy payment"
                            .into(),
                });
            }
        }
        let mut failure_facts = vec![];
        let defensive_passed = self
            .committed_ordinary_defensive_casting(d, &mut state, &cast, &mut failure_facts)
            .map_err(EngineError::from_legacy)?;
        let injuries_passed = self
            .committed_ordinary_casting_injuries(d, &mut state, &cast, &mut failure_facts)
            .map_err(EngineError::from_legacy)?;
        let environment_passed = self
            .committed_ordinary_distractions(d, &mut state, &cast, &mut failure_facts)
            .map_err(EngineError::from_legacy)?;
        let deafness_passed =
            self.committed_deafness_check(d, &mut state, &cast, &mut failure_facts)?;
        let armor_passed =
            self.committed_arcane_failure_check(&mut state, &cast, &mut failure_facts)?;
        let grapple_passed =
            self.committed_grapple_check(d, &mut state, &cast, &mut failure_facts)?;
        if !environment_passed
            || !injuries_passed
            || !defensive_passed
            || !deafness_passed
            || !armor_passed
            || !grapple_passed
        {
            failure_facts.push(format!(
                "Quiescent casting {} failed; {} slot(s) of level {} and the committed casting costs remain spent. No stored weaving created; existing stored spells remain.",
                cast.spell, cast.paid_slots, cast.paid_slot_level
            ));
            return finish(state, false, failure_facts);
        }
        let stored = StoredWeaving {
            source_class: Some(cast.class_id.clone()),
            penetration_bonus: cast.penetration_bonus,
            bypass_sr: cast.bypass_sr,
            cloaked_casting: cast.cloaked_casting.clone(),
            spell: cast.spell.clone(),
            caster_level: cast.caster_level,
            save_dc: cast.save_dc,
            effective_level: cast.effective_level,
            duration: cast.duration,
            range: cast.range,
            range_feet: cast.range_feet,
            metamagic: cast.applied_metamagic,
            targets: targets.clone(),
            material_cost_gp: cast
                .material_cost_gp
                .ok_or_else(|| EngineError::missing_evidence("Material costs unavailable"))?,
            xp_cost: cast
                .xp_cost
                .ok_or_else(|| EngineError::missing_evidence("XP costs unavailable"))?,
        };
        let mut facts = vec![format!(
            "Stored {}. Paid {} slot(s) of level {}, {} gp in components and {} XP for the planned recipients. Duration remains dormant.",
            stored.spell,
            cast.paid_slots,
            cast.paid_slot_level,
            stored.material_cost_gp,
            stored.xp_cost
        )];
        facts.extend(failure_facts);
        state
            .scene
            .resources
            .tapestry
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Tapestry unavailable"))?
            .stored
            .push(stored);
        finish(state, true, facts)
    }

    pub fn store_weaving(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
    ) -> Result<PlayResult, String> {
        self.store_weaving_checked(d, request).map_err(Into::into)
    }

    pub fn release_weaving_checked(
        &self,
        d: &CharacterDraft,
        recipients: &[TapestryTargets],
    ) -> EngineResult<PlayResult> {
        let t = d
            .class_play
            .scene
            .resources
            .tapestry
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No active tapestry"))?;
        if t.stored.is_empty() || recipients.len() != t.stored.len() {
            return Err(EngineError::invalid_input(
                "Supply recipients for every stored spell; all spells release together",
            ));
        }
        let mut facts = vec![
            "Move action: release all stored spells in their original casting order; no additional spell slots are spent.".into(),
        ];
        for (spell, targets) in t.stored.iter().zip(recipients) {
            if (spell.material_cost_gp > 0 || spell.xp_cost > 0)
                && targets.recipients.len() > spell.targets.recipients.len()
            {
                return Err(EngineError::rule_failure(
                    "Not enough prepaid material components / XP for this recipient count",
                ));
            }
            if targets.choice != spell.targets.choice {
                return Err(EngineError::rule_failure(
                    "The shared spell choice was fixed at storage",
                ));
            }
            let resolved = self
                .tapestry_targets(
                    d,
                    &spell.spell,
                    targets,
                    spell.range,
                    spell.range_feet,
                    false,
                )
                .map_err(EngineError::from_legacy)?;
            let count = resolved.eligible.len();
            facts.extend(
                resolved
                    .rejected
                    .into_iter()
                    .map(|r| format!("Excluded {r}")),
            );
            facts.push(format!("Recipients: {}", resolved.eligible.join(", ")));
            for recipient in &resolved.eligible {
                let qualified = spell.cloaked_casting.as_ref().is_none_or(|context| {
                    context.target == *recipient || context.targets.contains_key(recipient)
                });
                let penetration = spell.penetration_bonus
                    - if qualified {
                        0
                    } else {
                        spell
                            .cloaked_casting
                            .as_ref()
                            .map_or(0, |context| context.penetration_bonus)
                    };
                let bypass = spell.bypass_sr
                    && (qualified
                        || !spell
                            .cloaked_casting
                            .as_ref()
                            .is_some_and(|context| context.bypass_sr));
                facts.push(format!(
                    "{recipient}: stored original penetration {penetration}, automatic SR bypass {bypass}; source class {}. Cloaked qualification is captured at storage and is not newly granted at release. This release still reports parameters rather than resolving target defenses.",
                    spell
                        .source_class
                        .as_deref()
                        .unwrap_or("historical source unavailable")
                ));
            }
            facts.push(format!(
                "{}: {count} recipients; original CL {}, DC {}; duration starts now: {}; range {:?}, {} ft. Original metamagic retained.",
                spell.spell,
                spell.caster_level,
                spell.save_dc,
                spell.duration.as_deref().unwrap_or("Unspecified"),
                spell.range,
                spell
                    .range_feet
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "unavailable".into())
            ));
        }
        let mut state = d.class_play.clone();
        state
            .scene
            .resources
            .tapestry
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Tapestry unavailable"))?
            .stored
            .clear();
        finish(state, true, facts)
    }

    pub fn release_weaving(
        &self,
        d: &CharacterDraft,
        recipients: &[TapestryTargets],
    ) -> Result<PlayResult, String> {
        self.release_weaving_checked(d, recipients)
            .map_err(Into::into)
    }
}

impl Engine {
    pub fn register_trigger_item_checked(
        &self,
        d: &CharacterDraft,
        id: &str,
        item: TriggerItem,
    ) -> EngineResult<PlayResult> {
        if id.trim().is_empty() || d.class_play.scene.resources.trigger_items.contains_key(id) {
            return Err(EngineError::invalid_input("Choose a new item ID"));
        }
        self.validate_trigger_item(&item)?;
        let mut state = d.class_play.clone();
        state.scene.resources.trigger_items.insert(id.into(), item);
        finish(
            state,
            true,
            vec![format!(
                "Registered spell-trigger item {id}; charges do not refresh with daily abilities"
            )],
        )
    }

    pub fn register_trigger_item(
        &self,
        d: &CharacterDraft,
        id: &str,
        item: TriggerItem,
    ) -> Result<PlayResult, String> {
        self.register_trigger_item_checked(d, id, item)
            .map_err(Into::into)
    }

    pub fn use_trigger_item_checked(
        &self,
        d: &CharacterDraft,
        id: &str,
        power: &str,
        metamagic: Vec<SpellRule>,
    ) -> EngineResult<PlayResult> {
        let item = d
            .class_play
            .scene
            .resources
            .trigger_items
            .get(id)
            .ok_or_else(|| EngineError::invalid_input("Unknown spell-trigger item"))?;
        let r = self
            .item_cast_preview(d, item, power, &metamagic)
            .map_err(EngineError::from_legacy)?;
        let cost = r.charges_spent;
        let power_spell = &item
            .powers
            .get(power)
            .ok_or_else(|| EngineError::invalid_input("Unknown item power"))?
            .spell;
        let mut state = d.class_play.clone();
        state
            .scene
            .resources
            .trigger_items
            .get_mut(id)
            .ok_or_else(|| EngineError::invalid_input("Unknown item"))?
            .charges = item
            .charges
            .checked_sub(cost)
            .ok_or_else(|| EngineError::rule_failure("Not enough charges"))?;
        let mut facts = r.facts;
        let effect = self
            .record_spell_effect(
                d,
                &mut state,
                crate::spell_defenses::recording::SpellEffectRecord {
                    spell: power_spell,
                    cl: r.caster_level,
                    dc: r.save_dc,
                    damage: r.damage.as_ref(),
                    use_feats: item.kind == TriggerKind::Staff,
                    metamagic: &metamagic,
                },
            )
            .map_err(EngineError::from_legacy)?;
        facts.push(format!(
            "Recorded casting {effect}; resolve each target's defenses once"
        ));
        finish(state, true, facts)
    }

    pub fn use_trigger_item(
        &self,
        d: &CharacterDraft,
        id: &str,
        power: &str,
        metamagic: Vec<SpellRule>,
    ) -> Result<PlayResult, String> {
        self.use_trigger_item_checked(d, id, power, metamagic)
            .map_err(Into::into)
    }
}

pub(crate) fn fund_request(d: &CharacterDraft, request: &mut CastRequest) {
    let key = request.class_id.to_ascii_lowercase();
    request.slots_spent = d
        .class_play
        .scene
        .resources
        .slots_spent
        .get(&key)
        .cloned()
        .unwrap_or_default();
    request.stored_spells = d
        .class_play
        .scene
        .resources
        .tapestry
        .as_ref()
        .map(|t| t.stored.len() as u32)
        .unwrap_or(0);
    request.turning_spent = d.class_play.scene.resources.turning_spent;
    request.instant_spent = d.class_play.scene.resources.instant_spent;
    request.sudden_spent = d.class_play.scene.resources.sudden_spent.clone();
}

fn record_cast_costs(
    d: &CharacterDraft,
    state: &mut ClassPlay,
    request: &CastRequest,
    cast: &crate::magic::CastResolution,
    domain_slot: bool,
) -> EngineResult<()> {
    let xp = cast.xp_cost.ok_or_else(|| {
        EngineError::missing_evidence(
            "Native casting XP cost is unknown; verify source components before paying/committing the spell",
        )
    })?;
    let xp_event = format!("native-cast:{}:{}", state.revision, cast.spell);
    crate::native_experience::spend(
        d,
        state,
        xp,
        &xp_event,
        &format!("Native casting {}", cast.spell),
    )
    .map_err(EngineError::from_legacy)?;
    if !cast.immediate_action && cast.action_cost.is_none() {
        return Err(EngineError::not_implemented(
            "This spell's casting time requires a native start/completion workflow or verified action cost; immediate effect recording cannot bypass that time",
        ));
    }
    if cast.immediate_action {
        crate::reactive_actions::spend_immediate(state).map_err(EngineError::rule_failure)?;
    } else if cast.action_cost == Some(pcgen_core::actions::ActionCost::Swift)
        && state.combat.tactics.reactive_actions.is_some()
    {
        crate::reactive_actions::spend_swift(state).map_err(EngineError::rule_failure)?;
    } else if cast.action_cost == Some(pcgen_core::actions::ActionCost::Standard) {
        crate::reactive_actions::spend_standard_action(state).map_err(EngineError::rule_failure)?;
    } else if cast.action_cost == Some(pcgen_core::actions::ActionCost::FullRound) {
        crate::reactive_actions::spend_full_round_action(state)
            .map_err(EngineError::rule_failure)?;
    }
    if !crate::spirit_detection::detection_is_guided(state, "detect_magic") {
        state.combat.tactics.spellthief_detect_magic = None;
    }
    if !crate::spirit_detection::detection_is_guided(state, "detect_evil") {
        state.combat.tactics.paladin_evil_detection = None;
    }
    if state
        .spirit
        .spirit_detection
        .as_ref()
        .is_none_or(|session| session.guide_source.is_none())
    {
        state.spirit.spirit_detection = None;
    }
    crate::spirit_shaman::interrupt_meditation(
        state,
        "Casting a spell interrupted quiet meditation",
    );
    crate::spirit_shaman::interrupt_blessing_rite(
        state,
        "Casting a spell interrupted the meditative blessing rite",
    );
    crate::augment_familiar::end_self_concentration(state);
    crate::touch_charges::discharge(state, "Another spell was cast");
    for (key, cost) in &cast.feature_costs {
        let n = state.scene.resources.daily.entry(key.clone()).or_default();
        *n = n
            .checked_add(*cost)
            .ok_or_else(|| EngineError::overflow("Feature resource overflow"))?;
    }
    let slots = if domain_slot {
        state
            .divine
            .cleric_domain_slots_spent
            .entry(cast.paid_slot_level)
            .or_default()
    } else {
        state
            .scene
            .resources
            .slots_spent
            .entry(request.class_id.to_ascii_lowercase())
            .or_default()
            .entry(cast.paid_slot_level)
            .or_default()
    };
    *slots = slots
        .checked_add(cast.paid_slots)
        .ok_or_else(|| EngineError::overflow("Slot expenditure overflow"))?;
    if request.class_id.eq_ignore_ascii_case("Spirit Shaman") {
        let record = state.spirit.spirit_meditation.as_mut().ok_or_else(|| {
            EngineError::missing_evidence(
                "Spirit Shaman casting requires native meditation/retrieval records",
            )
        })?;
        record
            .expenditures
            .push(pcgen_core::spirit_shaman::SpiritSlotExpenditure {
                seconds: state.scene.encounter.seconds,
                level: cast.paid_slot_level,
                count: cast.paid_slots,
            });
    }
    state.scene.resources.turning_spent = state
        .scene
        .resources
        .turning_spent
        .checked_add(cast.turning_cost)
        .ok_or_else(|| EngineError::overflow("Turning expenditure overflow"))?;
    if request.instant_metamagic.is_some() {
        state.scene.resources.instant_spent += 1;
    }
    for rule in &request.sudden {
        let key = crate::magic::serde_rule_name(*rule).to_owned();
        *state.scene.resources.sudden_spent.entry(key).or_default() += 1;
    }
    Ok(())
}

impl Engine {
    pub fn cast_and_record(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
    ) -> EngineResult<PlayResult> {
        self.cast_and_record_action(d, request, None)
    }

    pub(crate) fn cast_and_record_action(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        action_override: Option<pcgen_core::actions::ActionCost>,
    ) -> EngineResult<PlayResult> {
        self.cast_and_record_action_payment(d, request, action_override, None, None)
    }

    pub(crate) fn cast_and_record_domain_payment(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        payment: Option<&crate::spontaneous_domain::DomainConversionPayment>,
    ) -> Result<PlayResult, String> {
        self.cast_and_record_action_payment(d, request, None, payment, None)
            .map_err(Into::into)
    }

    pub(crate) fn cast_and_record_preparation_origin(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        domain: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.cast_and_record_action_payment(d, request, None, None, Some((domain, source)))
            .map_err(Into::into)
    }

    fn record_prepared_cast_expenditure(
        &self,
        state: &mut ClassPlay,
        request: &CastRequest,
        cast: &crate::magic::CastResolution,
        domain_payment: Option<&crate::spontaneous_domain::DomainConversionPayment>,
        preparation_origin: Option<(bool, &str)>,
    ) -> EngineResult<()> {
        if !self
            .pack()
            .classes
            .get(&cast.class_id)
            .is_some_and(|c| c.casting_type == pcgen_core::CastingType::Prepared)
        {
            return Ok(());
        }
        let key = format!(
            "{}|{}",
            request.class_id.to_ascii_lowercase(),
            domain_payment
                .map(|payment| payment.preparation.spell.as_str())
                .unwrap_or(&cast.spell)
                .to_ascii_lowercase()
        );
        let aggregate = state
            .scene
            .resources
            .prepared_spent
            .entry(key.clone())
            .or_default();
        *aggregate = aggregate
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Prepared expenditure overflow"))?;
        let aggregate = *aggregate;
        if let Some(payment) = domain_payment {
            let record = state
                .divine
                .cleric_preparation_kinds
                .get_mut(&key)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Domain payment preparation provenance disappeared",
                    )
                })?;
            record.ordinary_spent = record
                .ordinary_spent
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Ordinary prepared expenditure overflow"))?;
            record
                .spending_history
                .push(pcgen_core::class_play::ClericPreparationSpending {
                    seconds: state.scene.encounter.seconds,
                    ordinary: record.ordinary_spent,
                    domain: record.domain_spent,
                    aggregate,
                    source: format!(
                        "Native {}: {}; Divine Metamagic {:?}, turning cost {}",
                        payment.kind, payment.source, request.divine_metamagic, cast.turning_cost
                    ),
                });
        } else if let Some((domain, source)) = preparation_origin {
            let record = state
                .divine
                .cleric_preparation_kinds
                .get_mut(&key)
                .ok_or_else(|| EngineError::missing_evidence("Prepared origin disappeared"))?;
            let count = if domain {
                &mut record.domain_spent
            } else {
                &mut record.ordinary_spent
            };
            *count = count
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Prepared origin expenditure overflow"))?;
            record
                .spending_history
                .push(pcgen_core::class_play::ClericPreparationSpending {
                    seconds: state.scene.encounter.seconds,
                    ordinary: record.ordinary_spent,
                    domain: record.domain_spent,
                    aggregate,
                    source: format!("Native prepared Cleric casting: {source}"),
                });
        } else if let Some(record) = state.divine.cleric_preparation_kinds.get_mut(&key) {
            record.ordinary_spent = record
                .ordinary_spent
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Ordinary preparation spending overflow"))?;
            record
                .spending_history
                .push(pcgen_core::class_play::ClericPreparationSpending {
                    seconds: state.scene.encounter.seconds,
                    ordinary: record.ordinary_spent,
                    domain: record.domain_spent,
                    aggregate,
                    source: "Native ordinary Cleric casting; current preparation provenance and shared preview established ordinary-copy payment".into(),
                });
        }
        Ok(())
    }

    fn run_committed_cast_checks(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        cast: &crate::magic::CastResolution,
        action_override: Option<pcgen_core::actions::ActionCost>,
        domain_payment: Option<&crate::spontaneous_domain::DomainConversionPayment>,
        facts: &mut Vec<String>,
    ) -> EngineResult<bool> {
        let deafness_passed = self.committed_deafness_check(d, state, cast, facts)?;
        if let Some(payment) = domain_payment {
            facts.push(format!(
                "{} surrendered one ordinary {} preparation of level {}; resulting spell uses its own level {} and normal Cleric parameters. Payment remains committed on casting failure. Source: {}",
                payment.kind,
                payment.preparation.spell,
                payment.preparation.level,
                payment.spell_level,
                payment.source
            ));
        }
        let defensive_passed = self
            .committed_ordinary_defensive_casting(d, state, cast, facts)
            .map_err(EngineError::from_legacy)?;
        let injuries_passed = self
            .committed_ordinary_casting_injuries(d, state, cast, facts)
            .map_err(EngineError::from_legacy)?;
        let environment_passed = if action_override.is_none() {
            self.committed_ordinary_distractions(d, state, cast, facts)
                .map_err(EngineError::from_legacy)?
        } else {
            true
        };
        let armor_passed = if action_override.is_none() {
            self.committed_arcane_failure_check(state, cast, facts)?
        } else {
            true
        };
        let grapple_passed = self.committed_grapple_check(d, state, cast, facts)?;
        Ok(environment_passed
            && injuries_passed
            && defensive_passed
            && deafness_passed
            && armor_passed
            && grapple_passed)
    }

    fn cast_and_record_action_payment(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        action_override: Option<pcgen_core::actions::ActionCost>,
        domain_payment: Option<&crate::spontaneous_domain::DomainConversionPayment>,
        preparation_origin: Option<(bool, &str)>,
    ) -> EngineResult<PlayResult> {
        if action_override.is_some()
            && (d.class_play.arcane.ordinary_defensive_casting.is_some()
                || !d.class_play.arcane.ordinary_casting_injuries.is_empty()
                || !d.class_play.arcane.ordinary_distractions.is_empty())
        {
            return Err(EngineError::rule_failure(
                "This alternate casting workflow has its own checks; clear the ordinary casting declarations first",
            ));
        }
        if request.quiescent {
            return Err(EngineError::rule_failure(
                "Use quiescent storage to preserve the dormant spell",
            ));
        }
        let mut request = request.clone();
        fund_request(d, &mut request);
        let cast = self.cast_preview_domain_payment(
            d,
            &request,
            crate::magic::CastPreviewOptions {
                stolen_energy: None,
                immediate_override: false,
                action_override,
                domain_payment,
                domain_slot: preparation_origin.is_some_and(|(domain, _)| domain),
            },
        )?;
        let mut state = d.class_play.clone();
        record_cast_costs(
            d,
            &mut state,
            &request,
            &cast,
            preparation_origin.is_some_and(|(domain, _)| domain),
        )?;
        crate::feature_resolution::consume_spell_feints(&mut state);
        self.record_prepared_cast_expenditure(
            &mut state,
            &request,
            &cast,
            domain_payment,
            preparation_origin,
        )?;
        let mut facts = vec![format!(
            "Cast {}: CL {}, DC {}; {} slot(s) of level {} spent; duration {}; {}",
            cast.spell,
            cast.caster_level,
            cast.save_dc,
            cast.paid_slots,
            cast.paid_slot_level,
            cast.duration.as_deref().unwrap_or("Unspecified"),
            cast.casting_time_note
        )];
        if !self.run_committed_cast_checks(
            d,
            &mut state,
            &cast,
            action_override,
            domain_payment,
            &mut facts,
        )? {
            return finish(state, false, facts);
        }
        let effect = self
            .record_spell_effect(
                d,
                &mut state,
                crate::spell_defenses::recording::SpellEffectRecord {
                    spell: &cast.spell,
                    cl: cast.caster_level,
                    dc: cast.save_dc,
                    damage: cast.damage.as_ref(),
                    use_feats: true,
                    metamagic: &cast.applied_metamagic,
                },
            )
            .map_err(EngineError::from_legacy)?;
        self.arm_touch_charge(&mut state, &effect)
            .map_err(EngineError::from_legacy)?;
        let recorded = state
            .scene
            .cast_effects
            .get_mut(&effect)
            .ok_or_else(|| EngineError::rule_failure("Casting record unavailable"))?;
        recorded.source_class = Some(request.class_id.clone());
        recorded.original_arcane = match cast.power {
            pcgen_core::SpellPowerType::Arcane => Some(true),
            pcgen_core::SpellPowerType::Divine => Some(false),
            _ => None,
        };
        recorded.original_base_spell_level = Some(cast.base_level);
        recorded.original_effective_spell_level = Some(
            u32::try_from(cast.effective_level)
                .map_err(|_| EngineError::invalid_input("Negative effective spell level"))?,
        );
        recorded.original_resource_spell_level = Some(cast.required_slot_level);
        recorded.cloaked_casting = cast.cloaked_casting.clone();
        recorded.penetration_bonus += cast.penetration_bonus;
        recorded.bypass_sr = cast.bypass_sr;
        facts.push(format!(
            "Recorded casting {effect}; target defenses pending"
        ));
        if let Some(damage) = cast.damage {
            for (i, p) in damage.packets.iter().enumerate() {
                facts.push(format!(
                    "Damage packet {}: {}–{} before defenses (Edge {})",
                    i + 1,
                    p.minimum,
                    p.maximum,
                    p.edge
                ));
            }
        }
        finish(state, true, facts)
    }

    /// Explicit perceived-foe classification for spells whose effects start now.
    /// Dormant weaving and held touch delivery retain their separate timing.
    pub fn cast_and_record_with_invisibility_attack_checked(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        includes_perceived_foe: bool,
    ) -> EngineResult<PlayResult> {
        if includes_perceived_foe
            && self
                .pack()
                .spells
                .values()
                .find(|spell| {
                    spell.name.eq_ignore_ascii_case(&request.spell)
                        || spell.id.eq_ignore_ascii_case(&request.spell)
                })
                .is_some_and(|spell| spell.profile.range == pcgen_core::magic::SpellRange::Touch)
        {
            return Err(EngineError::rule_failure(
                "For held touch spells, resolve actual hostile touch delivery before ending Walk Unseen",
            ));
        }
        let mut result = self.cast_and_record(d, request)?;
        if includes_perceived_foe {
            crate::warlock_skill_invocations::break_walk_unseen(
                &mut result.state,
                &mut result.facts,
            );
            result.facts.push(
                "Completed spell targets or includes a perceived foe; Walk Unseen ends before target saving throws, SR or damage are resolved. The foe classification is an explicit scene fact.".into(),
            );
        }
        Ok(result)
    }

    pub fn cast_and_record_with_invisibility_attack(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        includes_perceived_foe: bool,
    ) -> Result<PlayResult, String> {
        self.cast_and_record_with_invisibility_attack_checked(d, request, includes_perceived_foe)
            .map_err(Into::into)
    }
}

impl Engine {
    pub fn queue_drain_recovery_choices_checked(
        &self,
        d: &CharacterDraft,
        choices: Vec<String>,
    ) -> EngineResult<PlayResult> {
        if choices.len() > 1000
            || choices
                .iter()
                .any(|choice| choice.trim().is_empty() || choice.len() > 500)
        {
            return Err(EngineError::invalid_input(
                "Supply bounded ordered class|level identities for spell recovery losses",
            ));
        }
        let mut state = d.class_play.clone();
        state.combat.tactics.drain_recovery_choices = choices;
        finish(
            state,
            true,
            vec![
                "Negative-level spell recovery track choices queued in order. Highest-level eligibility is checked during actual spell recovery; no resources have refreshed yet.".into(),
            ],
        )
    }

    pub fn queue_drain_recovery_choices(
        &self,
        d: &CharacterDraft,
        choices: Vec<String>,
    ) -> Result<PlayResult, String> {
        self.queue_drain_recovery_choices_checked(d, choices)
            .map_err(Into::into)
    }
}
