//! Own-character learned powers with explicit class ownership and real effects.
use crate::divine_mind::aura_engine::{
    reject_rule, ActionCost, AuraContext, MantleAuraEngine, MantleGate, OptionExt,
    QueuedTriggerLedger, TimedSuppressionStep,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::ClassPlay, native_powers::*};
pub(crate) use pcgen_engine_core::play_queries::native_powers::{force_screen_bonus, suppressed};
use std::sync::OnceLock;
const VIGOR_POOL: &str = "native-power:vigor:self";
const EFFECT_PREFIX: &str = "native-power:";

fn parse_definitions(json: &str) -> EngineResult<NativePowerDatabase> {
    let data: NativePowerDatabase = serde_json::from_str(json).map_err(|error| {
        EngineError::rule_data(format!("Native power mechanics unavailable: {error}"))
    })?;
    if data.format != "gladius.powers/1" {
        return Err(EngineError::rule_data(
            "Unsupported native power mechanics format",
        ));
    }
    Ok(data)
}

fn definitions() -> EngineResult<&'static NativePowerDatabase> {
    static DEFINITIONS: OnceLock<EngineResult<NativePowerDatabase>> = OnceLock::new();
    DEFINITIONS
        .get_or_init(|| {
            parse_definitions(include_str!(
                "../../../../data/powers/divine-mind-foundation.json"
            ))
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn remove_vigor_pool(state: &mut ClassPlay) -> i64 {
    let removed = state
        .combat
        .combat_state
        .temporary
        .get_mut("self")
        .and_then(|entries| entries.remove(VIGOR_POOL))
        .map_or(0, |entry| entry.remaining);
    if let Some(hp) = state.scene.health.get_mut("self") {
        hp.temporary = (hp.temporary - removed).max(0);
    }
    removed
}

/// Source suppression withholds only remaining HP; it never heals spent HP or
/// pauses expiry. This also follows the existing sourced magic-suppression API.
pub(crate) fn refresh(state: &mut ClassPlay, facts: &mut Vec<String>) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    let is_suppressed = suppressed(state);
    let keys = state
        .psionics
        .native_power_effects
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    for key in keys {
        let effect = state
            .psionics
            .native_power_effects
            .get(&key)
            .or_rule("Native power effect unavailable")?
            .clone();
        if effect.ended.is_some() {
            continue;
        }
        match AuraContext::evaluate_timed_suppression(
            effect.expires,
            now,
            is_suppressed && effect.power == NativePower::Vigor,
            effect.power == NativePower::Vigor && effect.suppressed_temporary_hp.is_some(),
        ) {
            TimedSuppressionStep::Expired => {
                if effect.power == NativePower::Vigor {
                    remove_vigor_pool(state);
                }
                let stored = state
                    .psionics
                    .native_power_effects
                    .get_mut(&key)
                    .or_rule("Native power effect unavailable")?;
                stored.ended = Some((now, "Original duration expired".into()));
                stored.suppressed_temporary_hp = None;
                facts.push(format!(
                    "Native power {key} expired; no payment or duration was refunded."
                ));
            }
            TimedSuppressionStep::Suppress => {
                let remaining = remove_vigor_pool(state);
                state
                    .psionics
                    .native_power_effects
                    .get_mut(&key)
                    .or_rule("Native Vigor unavailable")?
                    .suppressed_temporary_hp = Some(remaining);
                facts.push(format!("Vigor {key} suppressed; {remaining} remaining temporary HP withheld until resumption or original expiry."));
            }
            TimedSuppressionStep::Restore => {
                if let Some(remaining) = effect.suppressed_temporary_hp {
                    crate::combat::apply_temporary(
                        state,
                        "self",
                        VIGOR_POOL,
                        remaining,
                        effect.expires,
                        facts,
                    )?;
                    state
                        .psionics
                        .native_power_effects
                        .get_mut(&key)
                        .or_rule("Native Vigor unavailable")?
                        .suppressed_temporary_hp = None;
                    facts.push(format!("Vigor {key} resumed with only its {remaining} unspent temporary HP and original expiry {}.", effect.expires));
                }
            }
            TimedSuppressionStep::NoChange => {}
        }
    }
    Ok(())
}

pub(crate) fn dispel_candidates(state: &ClassPlay, target: &str) -> Vec<(i32, String)> {
    if target != "self" {
        return Vec::new();
    }
    state
        .psionics
        .native_power_effects
        .iter()
        .filter(|(_, effect)| {
            effect.ended.is_none() && effect.expires > state.scene.encounter.seconds
        })
        .map(|(id, effect)| (effect.manifester_level as i32, id.clone()))
        .collect()
}

pub(crate) fn own_dispel_candidate(state: &ClassPlay, target: &str, id: &str) -> bool {
    target == "self"
        && id.starts_with(EFFECT_PREFIX)
        && state.psionics.native_power_effects.contains_key(id)
}

pub(crate) fn remove_dispelled(state: &mut ClassPlay, target: &str, id: &str) -> bool {
    if target != "self" {
        return false;
    }
    let Some(effect) = state.psionics.native_power_effects.get(id) else {
        return false;
    };
    if effect.ended.is_some() || effect.expires <= state.scene.encounter.seconds {
        return false;
    }
    let vigor = effect.power == NativePower::Vigor;
    if vigor {
        remove_vigor_pool(state);
    }
    if let Some(effect) = state.psionics.native_power_effects.get_mut(id) {
        effect.ended = Some((
            state.scene.encounter.seconds,
            "Native targeted dispel succeeded".into(),
        ));
        effect.suppressed_temporary_hp = None;
    }
    true
}

impl Engine {
    pub fn dismiss_native_power(
        &self,
        d: &CharacterDraft,
        effect_id: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        let trimmed_source = MantleGate::require_source(
            source,
            true,
            4000,
            "Record the actual native power dismissal source",
        )?;
        let effect = d
            .class_play
            .psionics
            .native_power_effects
            .get(effect_id)
            .filter(|effect| {
                effect.ended.is_none() && effect.expires > d.class_play.scene.encounter.seconds
            })
            .or_rule("Select an unexpired ongoing native power")?;
        reject_rule(
            !matches!(
                effect.power,
                NativePower::Chameleon | NativePower::OffensivePrecognition
            ),
            "This power has no implemented printed dismissible duration; ending or suppressing it requires its own source rule",
        )?;
        gate.require_action_available()?;
        gate.require_attention()?;
        gate.require_own_turn(
            "Track the actual own turn before spending the dismissal standard action",
        )?;
        reject_rule(
            suppressed(&d.class_play),
            "Dismissal while this power is suppressed needs source-specific handling; suppression does not itself end its duration",
        )?;
        let mut state = d.class_play.clone();
        MantleGate::spend_action(&mut state, &d.encounter_ledger, ActionCost::Standard)?;
        state
            .psionics
            .native_power_effects
            .get_mut(effect_id)
            .or_rule("Native power unavailable")?
            .ended = Some((
            state.scene.encounter.seconds,
            format!("Dismissed by manifester: {trimmed_source}"),
        ));
        MantleAuraEngine::finish(state, true, vec![format!("Native power {effect_id} dismissed with one actual standard action and its ordinary source-defined display; no opportunity attack, additional PP, focus expenditure or refund. Independent effects remain. Source: {source}")])
    }

    pub fn native_power_definitions(&self) -> EngineResult<&'static [NativePowerDefinition]> {
        Ok(definitions()?.powers.as_slice())
    }
    pub fn native_divine_mind_power_definitions(
        &self,
    ) -> EngineResult<&'static [NativePowerDefinition]> {
        self.native_power_definitions()
    }

    fn native_power_acquisition(
        &self,
        d: &CharacterDraft,
        class: NativePowerClass,
        definition: &NativePowerDefinition,
    ) -> EngineResult<(NativePowerAcquisition, u32)> {
        match class {
            NativePowerClass::Lurk => {
                let errors = crate::rogue_strike::lurk_learning_errors(d);
                if !errors.is_empty() {
                    return Err(EngineError::rule_failure(errors.join("; ")));
                }
                let level = d.level_in_class("Lurk");
                let listed = pcgen_core::lurk::power_level(&definition.name)
                    .filter(|listed| *listed == definition.level)
                    .or_rule("This native effect is not on the transcribed Lurk class list at the required level")?;
                let (slot, learned) = d
                    .class_play
                    .psionics
                    .lurk_powers
                    .iter()
                    .find(|(_, record)| {
                        record.power.eq_ignore_ascii_case(&definition.name)
                            && record.power_level == listed
                            && record.class_level <= level
                            && record.character_level <= d.total_level()
                    })
                    .or_rule("Actually learn this power through the Lurk class; another class's knowledge does not grant Lurk manifestation")?;
                Ok((
                    NativePowerAcquisition {
                        native_power_id: format!(
                            "cpsi_lurk:{}",
                            learned.power.to_ascii_lowercase().replace(' ', "_")
                        ),
                        learned_slot: *slot,
                        mantle: String::new(),
                        acquisition_class_level: learned.class_level,
                        character_level: learned.character_level,
                        source: learned.source.clone(),
                        mantle_source: String::new(),
                        learning_source: Some(learned.source.clone()),
                    },
                    level,
                ))
            }
            NativePowerClass::DivineMind => {
                reject_rule(
                    !crate::divine_mind::active(d),
                    "The selected Divine Mind class is not currently available",
                )?;
                let (native_id, _) = self.find_psionic_power(&definition.name).or_missing(
                    "The original native Divine Mind psionic power definition is unavailable",
                )?;
                let level = d.level_in_class("Divine Mind");
                let (slot, learned) = d
                    .divine_mind_powers
                    .iter()
                    .find(|(slot, known)| {
                        let acquisition = slot.checked_sub(1).and_then(|index| {
                            [5, 6, 8, 10, 12, 14, 16, 18, 20]
                                .get(index as usize)
                                .copied()
                        });
                        known.power == native_id
                            && known.power_level == definition.level
                            && known.mantle.eq_ignore_ascii_case(&definition.mantle)
                            && known.character_level <= d.total_level()
                            && known.acquisition_class_level <= level
                            && acquisition == Some(known.acquisition_class_level)
                            && !known.source.trim().is_empty()
                    })
                    .or_rule("Actually learn this power in an acquired Divine Mind known-power slot; another class's knowledge or mantle access is insufficient")?;
                reject_rule(
                    !crate::divine_mind::mantle_granted(d, &learned.mantle),
                    "The learned Divine Mind power's mantle is not currently acquired and available",
                )?;
                let mantle = d
                    .divine_mind_mantles
                    .iter()
                    .find(|(level, record)| {
                        **level <= learned.acquisition_class_level
                            && record.mantle.eq_ignore_ascii_case(&learned.mantle)
                    })
                    .or_rule("The Divine Mind mantle must precede this known-power acquisition")?;
                Ok((
                    NativePowerAcquisition {
                        native_power_id: native_id,
                        learned_slot: *slot,
                        mantle: learned.mantle.clone(),
                        acquisition_class_level: learned.acquisition_class_level,
                        character_level: learned.character_level,
                        source: learned.source.clone(),
                        mantle_source: mantle.1.source.clone(),
                        learning_source: None,
                    },
                    level.saturating_sub(4),
                ))
            }
            NativePowerClass::Ardent => {
                let level = d.level_in_class("Ardent");
                reject_rule(
                    !(1..=20).contains(&level),
                    "Require an acquired baseline Ardent class level from one through twenty",
                )?;
                let key = format!(
                    "cpsi_mantle:{}",
                    definition
                        .name
                        .trim()
                        .to_ascii_lowercase()
                        .replace(' ', "_")
                );
                let (slot, learned) = d
                    .ardent_powers
                    .iter()
                    .find(|(slot, known)| {
                        known.power == key
                            && known.power_name.eq_ignore_ascii_case(&definition.name)
                            && known.mantle.eq_ignore_ascii_case(&definition.mantle)
                            && known.power_level == definition.level
                            && known.minimum_power_points == definition.base_cost
                            && pcgen_core::ardent::power_acquisition_level(**slot)
                                == Some(known.acquisition_class_level)
                            && known.acquisition_class_level <= level
                            && known.character_level <= d.total_level()
                            && !known.source.trim().is_empty()
                    })
                    .or_rule("Actually learn this power through the selected Ardent track, with its recorded mantle, level and minimum PP cost; another class's knowledge is insufficient")?;
                reject_rule(
                    !crate::ardent::mantle_granted(d, &learned.mantle),
                    "The learned Ardent power's mantle is not currently acquired",
                )?;
                let context = d
                    .ardent_learning
                    .get(&learned.acquisition_class_level)
                    .filter(|context| {
                        context.class_level == learned.acquisition_class_level
                            && context.character_level == learned.character_level
                            && context.manifester_level == context.class_level
                            && context.manifester_level >= definition.base_cost
                            && context.wisdom >= 10 + definition.level as i32
                            && !context.source.trim().is_empty()
                    })
                    .or_missing("This Ardent power needs its original qualified acquisition-level Wisdom, baseline ML and learning source")?;
                let mantle = d
                    .ardent_mantles
                    .values()
                    .find(|record| {
                        record.mantle.eq_ignore_ascii_case(&learned.mantle)
                            && record.acquisition_class_level <= learned.acquisition_class_level
                            && record.character_level <= learned.character_level
                            && !record.source.trim().is_empty()
                    })
                    .or_rule(
                        "The Ardent mantle must have been acquired before the selected power",
                    )?;
                Ok((
                    NativePowerAcquisition {
                        native_power_id: learned.power.clone(),
                        learned_slot: *slot,
                        mantle: learned.mantle.clone(),
                        acquisition_class_level: learned.acquisition_class_level,
                        character_level: learned.character_level,
                        source: learned.source.clone(),
                        mantle_source: mantle.source.clone(),
                        learning_source: Some(context.source.clone()),
                    },
                    level,
                ))
            }
        }
    }

    pub fn record_native_power_suppression(
        &self,
        d: &CharacterDraft,
        event: &str,
        suppressed: bool,
        source: &str,
        actual_context: bool,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Identify the actual psionic suppression source and its current start or end; this records an established field, not a free dispel";
        let trimmed_source = MantleGate::require_source(source, actual_context, 4000, req_msg)?;
        MantleGate::require_bounded_text(event, 200, req_msg)?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        if suppressed {
            QueuedTriggerLedger::queue_keyed(
                &mut state.psionics.native_power_suppressions,
                event,
                NativePowerSuppression {
                    started: now,
                    ended: None,
                    source: trimmed_source.into(),
                },
                "This suppression event already exists; use its actual ending or a new actual source event",
            )?;
        } else {
            let existing = state
                .psionics
                .native_power_suppressions
                .get_mut(event)
                .filter(|entry| entry.ended.is_none())
                .or_rule("Select an ongoing native psionic suppression source")?;
            existing.ended = Some(now);
            existing
                .source
                .push_str(&format!("; ended: {trimmed_source}"));
        }
        let mut facts = vec![format!("Native psionic suppression {event}: {suppressed}. Independent sources remain active; no duration pause, restored spent HP, free manifestation or refund. Source: {source}")];
        refresh(&mut state, &mut facts)?;
        MantleAuraEngine::finish(state, true, facts)
    }

    pub fn manifest_divine_mind_power(
        &self,
        d: &CharacterDraft,
        request: &PowerManifestRequest,
    ) -> EngineResult<PlayResult> {
        self.manifest_native_power(
            d,
            &ClassPowerManifestRequest {
                class: NativePowerClass::DivineMind,
                manifestation: request.clone(),
            },
        )
    }

    pub fn manifest_native_power(
        &self,
        d: &CharacterDraft,
        class_request: &ClassPowerManifestRequest,
    ) -> EngineResult<PlayResult> {
        self.manifest_native_power_with_swift(d, class_request, false)
    }

    pub fn manifest_native_power_with_swift(
        &self,
        d: &CharacterDraft,
        class_request: &ClassPowerManifestRequest,
        swift_augmentation: bool,
    ) -> EngineResult<PlayResult> {
        validate_manifestation_context(d, class_request, swift_augmentation)?;
        let plan = self.prepare_manifestation_plan(d, class_request, swift_augmentation)?;
        let request = &class_request.manifestation;
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        refresh(&mut state, &mut facts)?;
        let (outcomes, passed) = self.resolve_manifestation_checks(
            d,
            &mut state,
            &mut ledger,
            request,
            &plan,
            &mut facts,
        )?;
        let effect_id = commit_manifestation_effect(
            &mut state,
            &ledger,
            class_request,
            &plan,
            passed,
            &mut facts,
        )?;
        let now = state.scene.encounter.seconds;
        let after = plan.reserve_before - plan.cost;
        let save_dc = 10 + plan.definition.level as i32 + (plan.wisdom - 10).div_euclid(2);
        state.psionics.native_power_attempts.insert(
            request.attempt.clone(),
            NativePowerAttempt {
                swift_action: request.power == NativePower::Burst || swift_augmentation,
                class: class_request.class,
                acquisition: Some(plan.acquisition.clone()),
                request: request.clone(),
                native_power_id: plan.acquisition.native_power_id.clone(),
                learned_slot: plan.acquisition.learned_slot,
                seconds: now,
                manifester_level: plan.manifester_level,
                wisdom: plan.wisdom,
                save_dc,
                cost: plan.cost,
                reserve_before: plan.reserve_before,
                reserve_after: after,
                checks: outcomes,
                manifested: passed,
                effect: effect_id,
            },
        );
        facts.push(format!(
            "{} {}: native manifestation action and {} PP spent; reserve {} -> {after}; ML {}, {} {}, derived power DC {save_dc} (these personal powers allow no save). Manifested {passed}. Zero PP ends focus; otherwise manifesting alone does not spend focus. Ordinary display: {}. Learned through {} slot {}, source: {}. Power rules: {}",
            class_request.class.name(),
            plan.definition.name,
            plan.cost,
            plan.reserve_before,
            plan.manifester_level,
            plan.ability,
            plan.wisdom,
            plan.definition.display,
            plan.acquisition.mantle,
            plan.acquisition.learned_slot,
            plan.acquisition.source,
            plan.definition.source
        ));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }

    fn prepare_manifestation_plan(
        &self,
        d: &CharacterDraft,
        class_request: &ClassPowerManifestRequest,
        swift_augmentation: bool,
    ) -> EngineResult<ManifestationPlan<'static>> {
        let class = class_request.class;
        let request = &class_request.manifestation;
        let definition = definitions()?
            .powers
            .iter()
            .find(|entry| entry.power == request.power)
            .or_unimpl("This power has no native mechanics")?;
        let (acquisition, mut manifester_level) =
            self.native_power_acquisition(d, class, definition)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::missing_evidence(
                snapshot.diagnostics.join("; "),
            ));
        }
        let ability = if class == NativePowerClass::Lurk {
            "INT"
        } else {
            "WIS"
        };
        let wisdom = *snapshot.stats.get(ability).ok_or_else(|| {
            EngineError::missing_evidence("Native manifesting ability unavailable")
        })?;
        if wisdom < 10 + definition.level as i32 {
            return Err(EngineError::rule_failure(format!(
                "Current {ability} does not meet 10 + power level"
            )));
        }
        manifester_level = reconcile_negative_level_access(
            d,
            &snapshot,
            class,
            definition,
            &acquisition,
            manifester_level,
        )?;
        let cost = definition
            .base_cost
            .checked_add(request.additional_points)
            .ok_or_else(|| EngineError::overflow("Power-point cost overflow"))?;
        if manifester_level == 0 || cost > manifester_level {
            return Err(EngineError::rule_failure(format!(
                "The chosen total PP cost exceeds {}'s current baseline manifester level {manifester_level}; another class's level cannot augment this manifestation",
                class.name()
            )));
        }
        let amount = compute_augmented_power_amount(
            definition,
            request.additional_points,
            swift_augmentation,
        )?;
        let reserve_before = validate_power_reserve_and_preconditions(d, &snapshot, request, cost)?;
        let grappled = crate::concentration::grappled(&d.class_play);
        let entangled = crate::combat::condition(&d.class_play, "self", "entangled");
        if grappled
            && !request
                .checks
                .iter()
                .any(|check| check.distraction == PowerDistraction::Grappled)
            || entangled
                && !request
                    .checks
                    .iter()
                    .any(|check| check.distraction == PowerDistraction::Entangled)
        {
            return Err(EngineError::rule_failure(
                "Current grappling/pinning and entanglement each require their own native manifestation Concentration check",
            ));
        }
        Ok(ManifestationPlan {
            definition,
            acquisition,
            manifester_level,
            ability,
            wisdom,
            cost,
            amount,
            reserve_before,
            grappled,
            entangled,
            swift_action: request.power == NativePower::Burst || swift_augmentation,
        })
    }

    fn resolve_manifestation_checks(
        &self,
        d: &CharacterDraft,
        state: &mut ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        request: &PowerManifestRequest,
        plan: &ManifestationPlan<'_>,
        facts: &mut Vec<String>,
    ) -> EngineResult<(Vec<PowerConcentrationOutcome>, bool)> {
        let mut outcomes = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut passed = true;
        let has_combat_manifestation = self.pack().entities.iter().any(|entity| {
            entity.name.eq_ignore_ascii_case("Combat Manifestation")
                && crate::effects::ability_matches_draft(self.pack(), d, entity)
        });
        for (check_index, input) in request.checks.iter().enumerate() {
            if !seen.insert(format!("{:?}", input.distraction)) {
                return Err(EngineError::invalid_input(
                    "A manifestation distraction cannot be checked twice",
                ));
            }
            let base = distraction_base_dc(
                state,
                &d.encounter_ledger,
                &input.distraction,
                plan.grappled,
                plan.entangled,
                &mut seen,
            )?;
            let dc = base
                .checked_add(if input.distraction == PowerDistraction::Entangled {
                    0
                } else {
                    i64::from(plan.definition.level)
                })
                .ok_or_else(|| EngineError::overflow("Concentration DC overflow"))?;
            let die = resolve_concentration_die(state, &input.roll)?;
            let combat_bonus = if has_combat_manifestation
                && matches!(
                    input.distraction,
                    PowerDistraction::Defensive | PowerDistraction::Grappled
                ) {
                4
            } else {
                0
            };
            let event_tag = format!("power:{}:concentration:{check_index}", request.attempt);
            facts.extend(crate::weaken_heart::trigger_attempt(
                state,
                "self",
                &event_tag,
                &request.source,
            )?);
            let repose = crate::repose::consume(d, state, ledger, &event_tag, facts)?;
            let fate = crate::fate_granted::consume_concentration(
                d, state, ledger, &event_tag, die, facts,
            )?;
            let context = MantleAuraEngine::draft_with_state(d, state);
            let total = self.skill_check_total(&context, "Concentration", Some(die), true)?
                + i64::from(combat_bonus)
                + i64::from(repose)
                + i64::from(fate);
            let check_passed = total >= dc;
            if input.distraction != PowerDistraction::SuppressDisplay {
                passed &= check_passed;
            }
            facts.push(format!(
                "Power Concentration {:?}: {total} vs DC {dc}, passed {check_passed}; Combat Manifestation +{combat_bonus}. A failed display-suppression check only preserves the ordinary display; other failures lose the power and its PP. No natural-1/20 automatic result or Combat Casting bonus.",
                input.distraction
            ));
            outcomes.push(PowerConcentrationOutcome {
                input: input.clone(),
                dc,
                total,
                passed: check_passed,
                combat_manifestation_bonus: combat_bonus,
            });
        }
        Ok((outcomes, passed))
    }
}

struct ManifestationPlan<'a> {
    definition: &'a NativePowerDefinition,
    acquisition: NativePowerAcquisition,
    manifester_level: u32,
    ability: &'static str,
    wisdom: i32,
    cost: u32,
    amount: u32,
    reserve_before: u32,
    grappled: bool,
    entangled: bool,
    swift_action: bool,
}

fn validate_manifestation_context(
    d: &CharacterDraft,
    class_request: &ClassPowerManifestRequest,
    swift_augmentation: bool,
) -> EngineResult<()> {
    crate::rogue_strike::require_synaptic_access(d, "self")?;
    let request = &class_request.manifestation;
    if swift_augmentation && request.power != NativePower::OffensivePrecognition {
        return Err(EngineError::not_implemented(
            "This power has no implemented optional swift augmentation",
        ));
    }
    if request.attempt.trim().is_empty()
        || request.attempt.len() > 200
        || request.source.trim().is_empty()
        || request.source.len() > 4000
        || !request.actual_opportunities_and_other_distractions_resolved
        || request.checks.len() > 100
    {
        return Err(EngineError::invalid_input(
            "Supply a unique actual power attempt, native check inputs and source-confirmed opportunity attacks and other manifestation circumstances",
        ));
    }
    if d.class_play
        .psionics
        .native_power_attempts
        .contains_key(&request.attempt)
        || d.class_play
            .psionics
            .paid_power_attempts
            .contains_key(&request.attempt)
    {
        return Err(EngineError::rule_failure(
            "This actual power attempt was already committed; failure cannot be rerolled or refunded",
        ));
    }
    let gate = MantleAuraEngine::gate(d);
    crate::native_charge::require_ordinary_action(d)?;
    gate.require_action_available()?;
    gate.require_attention()?;
    if suppressed(&d.class_play) || d.class_play.scene.encounter.rage.is_some() {
        return Err(EngineError::rule_failure(
            "Require unsuppressed psionics with concentration possible outside Rage",
        ));
    }
    let actor = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Register the actual manifester"))?;
    if actor.dead
        || actor.unconscious
        || ["sleeping", "asleep", "panicked"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        || crate::bard::fascinated(d, "self")
    {
        return Err(EngineError::rule_failure(
            "A conscious actor able to concentrate and act is required",
        ));
    }
    if crate::mantle_confusion::confused(d, "self")
        && !d
            .class_play
            .combat
            .tactics
            .confusion_turn
            .is_some_and(|(_, behavior)| {
                behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
            })
    {
        return Err(EngineError::rule_failure(
            "A personal beneficial power while confused requires the current Act Normally behavior",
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
            "Track the actual open own turn before spending this standard action",
        ));
    }
    Ok(())
}

fn reconcile_negative_level_access(
    d: &CharacterDraft,
    snapshot: &crate::CharacterSnapshot,
    class: NativePowerClass,
    definition: &NativePowerDefinition,
    acquisition: &NativePowerAcquisition,
    manifester_level: u32,
) -> EngineResult<u32> {
    let negative = crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32;
    if class == NativePowerClass::Lurk {
        let learned = d
            .class_play
            .psionics
            .lurk_powers
            .values()
            .find(|known| known.power.eq_ignore_ascii_case(&definition.name))
            .ok_or_else(|| EngineError::missing_evidence("Lurk learning record unavailable"))?;
        if crate::psionic_drain::blocked(&d.class_play, "self", &learned.power) {
            return Err(EngineError::rule_failure(
                "This learned Lurk power is temporarily inaccessible through a negative level",
            ));
        }
    }
    if matches!(
        class,
        NativePowerClass::Ardent | NativePowerClass::DivineMind
    ) && crate::psionic_drain::blocked(&d.class_play, "self", &acquisition.native_power_id)
    {
        return Err(EngineError::rule_failure(
            "This learned mantle power is temporarily inaccessible through a negative level",
        ));
    }
    if negative == 0 {
        return Ok(manifester_level);
    }
    let reconciled = d
        .class_play
        .psionics
        .psionic_level_losses
        .iter()
        .filter(|loss| {
            loss.target == "self"
                && loss.ended.is_none()
                && loss.expires > d.class_play.scene.encounter.seconds
        })
        .count();
    if !matches!(
        class,
        NativePowerClass::Lurk | NativePowerClass::Ardent | NativePowerClass::DivineMind
    ) || snapshot.manifester_levels.len() != 1
        || reconciled != negative as usize
    {
        return Err(EngineError::missing_evidence(
            "Resolve each actual negative level's power access and PP loss before manifesting; unsupported tracks and historical losses are not inferred",
        ));
    }
    u32::try_from(
        *snapshot
            .manifester_levels
            .get(class.name())
            .ok_or_else(|| EngineError::missing_evidence("Effective class ML unavailable"))?,
    )
    .map_err(|_| EngineError::rule_failure("Negative effective ML"))
}

fn compute_augmented_power_amount(
    definition: &NativePowerDefinition,
    additional_points: u32,
    swift_augmentation: bool,
) -> EngineResult<u32> {
    match definition.effect {
        NativePowerMechanics::ForceShield {
            base_bonus,
            additional_points_per_bonus,
        } => {
            if additional_points_per_bonus == 0
                || !additional_points.is_multiple_of(additional_points_per_bonus)
            {
                return Err(EngineError::invalid_input(
                    "Force Screen augmentation requires complete increments of four additional power points",
                ));
            }
            base_bonus
                .checked_add(additional_points / additional_points_per_bonus)
                .ok_or_else(|| EngineError::overflow("Force Screen bonus overflow"))
        }
        NativePowerMechanics::Vigor {
            base_temporary_hp,
            temporary_hp_per_additional_point,
        } => base_temporary_hp
            .checked_add(
                additional_points
                    .checked_mul(temporary_hp_per_additional_point)
                    .ok_or_else(|| EngineError::overflow("Vigor amount overflow"))?,
            )
            .ok_or_else(|| EngineError::overflow("Vigor amount overflow")),
        NativePowerMechanics::LandSpeed { feet } => {
            if additional_points != 0 {
                return Err(EngineError::invalid_input(
                    "Burst has no printed augmentation; do not spend additional PP",
                ));
            }
            Ok(feet)
        }
        NativePowerMechanics::HideEnhancement { bonus } => {
            if additional_points != 0 {
                return Err(EngineError::invalid_input(
                    "Chameleon has no printed augmentation; do not spend additional PP",
                ));
            }
            Ok(bonus)
        }
        NativePowerMechanics::AttackInsight {
            base_bonus,
            points_per_bonus,
        } => {
            let bonus_points = additional_points
                .checked_sub(if swift_augmentation { 6 } else { 0 })
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Swift Offensive Precognition requires six additional PP, separate from bonus augmentation",
                    )
                })?;
            if points_per_bonus == 0 || bonus_points % points_per_bonus != 0 {
                return Err(EngineError::invalid_input(
                    "Offensive Precognition attack augmentation needs complete three-PP increments after any six-PP swift cost",
                ));
            }
            base_bonus
                .checked_add(bonus_points / points_per_bonus)
                .ok_or_else(|| EngineError::overflow("Attack insight overflow"))
        }
    }
}

fn validate_power_reserve_and_preconditions(
    d: &CharacterDraft,
    snapshot: &crate::CharacterSnapshot,
    request: &PowerManifestRequest,
    cost: u32,
) -> EngineResult<u32> {
    let maximum = MantleGate::total_psionic_capacity(snapshot)?;
    let ordinary = d
        .class_play
        .psionics
        .psionic_reserve
        .as_ref()
        .or_missing("Record the actual native shared power-point reserve first")?
        .available;
    let before = ordinary
        .checked_add(crate::lurk_drain::temporary_available(&d.class_play)?)
        .or_overflow("Available power points overflow")?;
    if ordinary > maximum || before < cost {
        return Err(EngineError::rule_failure(
            "Reconcile an ordinary reserve above its current native maximum, or provide enough actual ordinary/drained PP; no recovery is granted",
        ));
    }
    if request.power == NativePower::Vigor && !d.class_play.scene.health.contains_key("self") {
        return Err(EngineError::missing_evidence(
            "Register actual self HP before Vigor can supply its temporary HP",
        ));
    }
    Ok(before)
}

fn distraction_base_dc(
    state: &ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
    distraction: &PowerDistraction,
    grappled: bool,
    entangled: bool,
    seen: &mut std::collections::BTreeSet<String>,
) -> EngineResult<i64> {
    match distraction {
        PowerDistraction::Defensive | PowerDistraction::SuppressDisplay => Ok(15),
        PowerDistraction::Grappled => {
            if !grappled {
                return Err(EngineError::rule_failure(
                    "No current grapple or pin requires this check",
                ));
            }
            Ok(20)
        }
        PowerDistraction::Entangled => {
            if !entangled {
                return Err(EngineError::rule_failure(
                    "No current entangled condition requires this check",
                ));
            }
            Ok(15)
        }
        PowerDistraction::VigorousMotion | PowerDistraction::WindDrivenDebris => Ok(10),
        PowerDistraction::ViolentMotion => Ok(15),
        PowerDistraction::ExtraordinaryMotion => Ok(20),
        PowerDistraction::BlindingWindRain => Ok(5),
        PowerDistraction::Injury { damage_event } => {
            let event = state
                .combat
                .native_damage_events
                .get(*damage_event)
                .filter(|event| {
                    event.target == "self"
                        && event.seconds == state.scene.encounter.seconds
                        && event.damage > 0
                })
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Select actual current native damage to self during this manifestation",
                    )
                })?;
            if event
                .source_hit
                .as_ref()
                .is_some_and(|hit| !seen.insert(format!("injury:{hit}")))
            {
                return Err(EngineError::invalid_input(
                    "The same weapon injury cannot be counted twice through native aliases",
                ));
            }
            Ok(10
                + if event.continuous {
                    event.damage / 2
                } else {
                    event.damage
                })
        }
        PowerDistraction::NondamagingSpell { casting, round } => {
            let cast =
                state.scene.cast_effects.get(casting).ok_or_else(|| {
                    EngineError::invalid_input("Unknown distracting source effect")
                })?;
            let key = format!("{round}:self");
            let outcome = cast.resolved.get(&key).ok_or_else(|| {
                EngineError::missing_evidence("Resolve the actual nondamaging effect on self first")
            })?;
            if cast.hit_point_damage != Some(false)
                || outcome.resisted
                || outcome.effect != "full"
                || ledger.spell_defense_time(casting, &key) != Some(state.scene.encounter.seconds)
            {
                return Err(EngineError::rule_failure(
                    "Only an actual current nonresisted nondamaging effect supplies this distraction DC",
                ));
            }
            Ok(i64::from(cast.save_dc))
        }
    }
}

fn resolve_concentration_die(
    state: &mut ClassPlay,
    roll: &PowerConcentrationRoll,
) -> EngineResult<u32> {
    match roll {
        PowerConcentrationRoll::Die { die } => {
            if !(1..=20).contains(die) {
                return Err(EngineError::invalid_input(
                    "A Concentration d20 must be 1–20",
                ));
            }
            Ok(*die)
        }
        PowerConcentrationRoll::ExpendFocus => {
            if !crate::psionic_focus::focused(state) {
                return Err(EngineError::rule_failure(
                    "This Concentration check cannot expend an absent or already spent focus",
                ));
            }
            state.psionics.psionic_focus = None;
            Ok(15)
        }
    }
}

fn commit_manifestation_effect(
    state: &mut ClassPlay,
    ledger: &pcgen_core::encounter_ledger::EncounterLedger,
    class_request: &ClassPowerManifestRequest,
    plan: &ManifestationPlan<'_>,
    passed: bool,
    facts: &mut Vec<String>,
) -> EngineResult<Option<String>> {
    let class = class_request.class;
    let request = &class_request.manifestation;
    MantleGate::spend_action(
        state,
        ledger,
        if plan.swift_action {
            ActionCost::Swift
        } else {
            ActionCost::Standard
        },
    )?;
    crate::divine_mind::interrupt_aura_meditation(
        state,
        "Manifesting a power interrupted aura meditation",
    );
    let now = state.scene.encounter.seconds;
    crate::lurk_drain::spend(
        state,
        plan.cost,
        &format!(
            "Native power attempt {}: {}",
            request.attempt, request.source
        ),
    )?;
    let reserve = state
        .psionics
        .psionic_reserve
        .as_mut()
        .ok_or_else(|| EngineError::missing_evidence("Actual shared PP reserve unavailable"))?;
    reserve.seconds = now;
    reserve.source = format!(
        "Native {} {} attempt {}; {}",
        class.name(),
        plan.definition.name,
        request.attempt,
        request.source
    );
    crate::psionic_focus::refresh(state);
    if !passed {
        return Ok(None);
    }
    let duration = if let Some(seconds) = plan.definition.fixed_duration_seconds {
        u64::from(seconds)
    } else {
        u64::from(plan.definition.duration_seconds_per_level)
            .checked_mul(u64::from(plan.manifester_level))
            .ok_or_else(|| EngineError::overflow("Power duration overflow"))?
    };
    let expires = now
        .checked_add(duration)
        .ok_or_else(|| EngineError::overflow("Power expiry overflow"))?;
    let id = format!("{EFFECT_PREFIX}{}", request.attempt);
    if request.power == NativePower::Burst {
        let turn = state
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .ok_or_else(|| {
                EngineError::missing_evidence("Burst requires actual own-turn tracking")
            })?
            .turn;
        state.psionics.native_power_turns.insert(id.clone(), turn);
    }
    if request.power == NativePower::Vigor {
        // Vigor explicitly replaces even a larger remaining pool.
        remove_vigor_pool(state);
        for effect in state
            .psionics
            .native_power_effects
            .values_mut()
            .filter(|effect| effect.power == NativePower::Vigor && effect.ended.is_none())
        {
            effect.ended = Some((now, "Replaced by a later Vigor manifestation".into()));
            effect.suppressed_temporary_hp = None;
        }
        crate::combat::apply_temporary(
            state,
            "self",
            VIGOR_POOL,
            i64::from(plan.amount),
            expires,
            facts,
        )?;
    }
    state.psionics.native_power_effects.insert(
        id.clone(),
        NativePowerEffect {
            class,
            acquisition: Some(plan.acquisition.clone()),
            manifestation_source: Some(request.source.clone()),
            power: request.power,
            amount: plan.amount,
            manifester_level: plan.manifester_level,
            started: now,
            expires,
            source: plan.definition.source.clone(),
            ended: None,
            suppressed_temporary_hp: None,
        },
    );
    facts.push(format!(
        "{} materialized as {id}, amount {}, through second {expires}. Force Screen supplies a force shield bonus with same-type maximum stacking, including incorporeal touch; Vigor supplies damage-consumable temporary HP, replacing prior Vigor. These powers grant no Magic Missile immunity.",
        plan.definition.name, plan.amount
    ));
    Ok(Some(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_power_definitions_return_stable_static_references() {
        let db_a = definitions().expect("embedded native power database should parse");
        let db_b = definitions().expect("cached native power database should resolve");
        assert!(std::ptr::eq(db_a, db_b));
        assert_eq!(db_a.format, "gladius.powers/1");

        let (pack, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
        let engine = Engine::new(pack);
        let slice_a = engine
            .native_power_definitions()
            .expect("engine native_power_definitions should resolve");
        let slice_b = engine
            .native_divine_mind_power_definitions()
            .expect("engine native_divine_mind_power_definitions should resolve");
        assert!(std::ptr::eq(slice_a, slice_b));
        assert!(std::ptr::eq(slice_a, db_a.powers.as_slice()));

        let force_screen = slice_a
            .iter()
            .find(|p| p.power == NativePower::ForceScreen)
            .expect("Force Screen definition should exist");
        assert_eq!(force_screen.name, "Force Screen");
        assert_eq!(force_screen.level, 1);
        assert_eq!(force_screen.base_cost, 1);
        assert!(slice_a.iter().any(|p| p.power == NativePower::Vigor));
        assert!(slice_a.iter().any(|p| p.power == NativePower::Burst));
        assert!(slice_a.iter().any(|p| p.power == NativePower::Chameleon));
        assert!(slice_a
            .iter()
            .any(|p| p.power == NativePower::OffensivePrecognition));
    }

    #[test]
    fn parse_definitions_rejects_malformed_json_and_unknown_format_as_rule_data() {
        let malformed =
            parse_definitions("{not valid json").expect_err("malformed JSON must return RuleData");
        assert!(matches!(malformed, EngineError::RuleData(_)));
        assert_eq!(
            malformed.decision_status(),
            pcgen_core::build::DecisionStatus::Failed
        );

        let wrong_format = parse_definitions(r#"{"format":"gladius.powers/99","powers":[]}"#)
            .expect_err("unsupported format must return RuleData");
        assert!(matches!(wrong_format, EngineError::RuleData(_)));
        assert!(wrong_format
            .to_string()
            .contains("Unsupported native power mechanics format"));
    }
}
