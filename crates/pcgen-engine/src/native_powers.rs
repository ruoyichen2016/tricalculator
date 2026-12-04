//! Own-character learned powers with explicit class ownership and real effects.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::ClassPlay, native_powers::*};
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
                "../../../data/powers/divine-mind-foundation.json"
            ))
        })
        .as_ref()
        .map_err(Clone::clone)
}

pub(crate) fn suppressed(state: &ClassPlay) -> bool {
    state
        .psionics
        .native_power_suppressions
        .values()
        .any(|source| source.ended.is_none())
        || crate::dragon_adaptation::magic_suppressed(state, "self")
}

pub(crate) fn force_screen_bonus(state: &ClassPlay, target: &str) -> i32 {
    if target != "self" || suppressed(state) {
        return 0;
    }
    state
        .psionics
        .native_power_effects
        .values()
        .filter(|effect| {
            effect.power == NativePower::ForceScreen
                && effect.ended.is_none()
                && effect.expires > state.scene.encounter.seconds
        })
        .map(|effect| effect.amount as i32)
        .max()
        .unwrap_or(0)
}
pub(crate) fn burst_speed(state: &ClassPlay) -> i32 {
    if suppressed(state) {
        return 0;
    }
    state
        .psionics
        .native_power_effects
        .iter()
        .filter(|(id, effect)| {
            effect.power == NativePower::Burst
                && effect.ended.is_none()
                && effect.expires > state.scene.encounter.seconds
                && state
                    .psionics
                    .native_power_turns
                    .get(*id)
                    .is_none_or(|turn| {
                        state
                            .combat
                            .tactics
                            .reactive_actions
                            .as_ref()
                            .is_some_and(|ledger| ledger.turn == *turn)
                    })
        })
        .map(|(_, effect)| effect.amount as i32)
        .max()
        .unwrap_or(0)
}
pub(crate) fn skill_bonuses(state: &ClassPlay) -> Vec<crate::effects::TypedBonus> {
    if suppressed(state) {
        return Vec::new();
    }
    state
        .psionics
        .native_power_effects
        .values()
        .filter(|effect| {
            effect.power == NativePower::Chameleon
                && effect.ended.is_none()
                && effect.expires > state.scene.encounter.seconds
        })
        .map(|effect| crate::effects::TypedBonus {
            target: "SKILL.Hide".into(),
            value: effect.amount as i32,
            bonus_type: Some("Enhancement".into()),
            stack_key: None,
        })
        .collect()
}
pub(crate) fn attack_bonuses(state: &ClassPlay) -> Vec<crate::effects::TypedBonus> {
    if suppressed(state) {
        return Vec::new();
    }
    state
        .psionics
        .native_power_effects
        .values()
        .filter(|effect| {
            effect.power == NativePower::OffensivePrecognition
                && effect.ended.is_none()
                && effect.expires > state.scene.encounter.seconds
        })
        .map(|effect| crate::effects::TypedBonus {
            target: "TOHIT".into(),
            value: effect.amount as i32,
            bonus_type: Some("Insight".into()),
            stack_key: None,
        })
        .collect()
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
pub(crate) fn refresh(state: &mut ClassPlay, facts: &mut Vec<String>) -> Result<(), String> {
    let now = state.scene.encounter.seconds;
    let suppressed = suppressed(state);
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
            .ok_or("Native power effect unavailable")?
            .clone();
        if effect.ended.is_some() {
            continue;
        }
        if effect.expires <= now {
            if effect.power == NativePower::Vigor {
                remove_vigor_pool(state);
            }
            let stored = state
                .psionics
                .native_power_effects
                .get_mut(&key)
                .ok_or("Native power effect unavailable")?;
            stored.ended = Some((now, "Original duration expired".into()));
            stored.suppressed_temporary_hp = None;
            facts.push(format!(
                "Native power {key} expired; no payment or duration was refunded."
            ));
        } else if effect.power == NativePower::Vigor {
            if suppressed && effect.suppressed_temporary_hp.is_none() {
                let remaining = remove_vigor_pool(state);
                state
                    .psionics
                    .native_power_effects
                    .get_mut(&key)
                    .ok_or("Native Vigor unavailable")?
                    .suppressed_temporary_hp = Some(remaining);
                facts.push(format!("Vigor {key} suppressed; {remaining} remaining temporary HP withheld until resumption or original expiry."));
            } else if !suppressed {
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
                        .ok_or("Native Vigor unavailable")?
                        .suppressed_temporary_hp = None;
                    facts.push(format!("Vigor {key} resumed with only its {remaining} unspent temporary HP and original expiry {}.",effect.expires));
                }
            }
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
    ) -> Result<PlayResult, String> {
        if source.trim().is_empty() || source.len() > 4000 {
            return Err("Record the actual native power dismissal source".into());
        }
        let effect = d
            .class_play
            .psionics
            .native_power_effects
            .get(effect_id)
            .filter(|effect| {
                effect.ended.is_none() && effect.expires > d.class_play.scene.encounter.seconds
            })
            .ok_or("Select an unexpired ongoing native power")?;
        if !matches!(
            effect.power,
            NativePower::Chameleon | NativePower::OffensivePrecognition
        ) {
            return Err("This power has no implemented printed dismissible duration; ending or suppressing it requires its own source rule".into());
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(
                "Track the actual own turn before spending the dismissal standard action".into(),
            );
        }
        if suppressed(&d.class_play) {
            return Err("Dismissal while this power is suppressed needs source-specific handling; suppression does not itself end its duration".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state
            .psionics
            .native_power_effects
            .get_mut(effect_id)
            .ok_or("Native power unavailable")?
            .ended = Some((
            state.scene.encounter.seconds,
            format!("Dismissed by manifester: {}", source.trim()),
        ));
        crate::feature_resolution::finish(state,true,vec![format!("Native power {effect_id} dismissed with one actual standard action and its ordinary source-defined display; no opportunity attack, additional PP, focus expenditure or refund. Independent effects remain. Source: {source}")])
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
    ) -> Result<(NativePowerAcquisition, u32), String> {
        match class {
            NativePowerClass::Lurk => {
                let errors = crate::rogue_strike::lurk_learning_errors(d);
                if !errors.is_empty() {
                    return Err(errors.join("; "));
                }
                let level = d.level_in_class("Lurk");
                let listed=pcgen_core::lurk::power_level(&definition.name).filter(|listed|*listed==definition.level)
                    .ok_or("This native effect is not on the transcribed Lurk class list at the required level")?;
                let (slot,learned)=d.class_play.psionics.lurk_powers.iter().find(|(_,record)|record.power.eq_ignore_ascii_case(&definition.name)
                    && record.power_level==listed && record.class_level<=level && record.character_level<=d.total_level())
                    .ok_or("Actually learn this power through the Lurk class; another class's knowledge does not grant Lurk manifestation")?;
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
                if !crate::divine_mind::active(d) {
                    return Err("The selected Divine Mind class is not currently available".into());
                }
                let (native_id, _) = self.find_psionic_power(&definition.name).ok_or(
                    "The original native Divine Mind psionic power definition is unavailable",
                )?;
                let level = d.level_in_class("Divine Mind");
                let (slot,learned)=d.divine_mind_powers.iter().find(|(slot,known)| {
                    let acquisition=slot.checked_sub(1).and_then(|index|[5,6,8,10,12,14,16,18,20].get(index as usize).copied());
                    known.power==native_id && known.power_level==definition.level && known.mantle.eq_ignore_ascii_case(&definition.mantle)
                        && known.character_level<=d.total_level() && known.acquisition_class_level<=level
                        && acquisition==Some(known.acquisition_class_level) && !known.source.trim().is_empty()
                }).ok_or("Actually learn this power in an acquired Divine Mind known-power slot; another class's knowledge or mantle access is insufficient")?;
                if !crate::divine_mind::mantle_granted(d, &learned.mantle) {
                    return Err("The learned Divine Mind power's mantle is not currently acquired and available".into());
                }
                let mantle = d
                    .divine_mind_mantles
                    .iter()
                    .find(|(level, record)| {
                        **level <= learned.acquisition_class_level
                            && record.mantle.eq_ignore_ascii_case(&learned.mantle)
                    })
                    .ok_or("The Divine Mind mantle must precede this known-power acquisition")?;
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
                if !(1..=20).contains(&level) {
                    return Err(
                        "Require an acquired baseline Ardent class level from one through twenty"
                            .into(),
                    );
                }
                let key = format!(
                    "cpsi_mantle:{}",
                    definition
                        .name
                        .trim()
                        .to_ascii_lowercase()
                        .replace(' ', "_")
                );
                let (slot,learned)=d.ardent_powers.iter().find(|(slot,known)|known.power==key
                    && known.power_name.eq_ignore_ascii_case(&definition.name) && known.mantle.eq_ignore_ascii_case(&definition.mantle)
                    && known.power_level==definition.level && known.minimum_power_points==definition.base_cost
                    && pcgen_core::ardent::power_acquisition_level(**slot)==Some(known.acquisition_class_level)
                    && known.acquisition_class_level<=level && known.character_level<=d.total_level() && !known.source.trim().is_empty())
                    .ok_or("Actually learn this power through the selected Ardent track, with its recorded mantle, level and minimum PP cost; another class's knowledge is insufficient")?;
                if !crate::ardent::mantle_granted(d, &learned.mantle) {
                    return Err(
                        "The learned Ardent power's mantle is not currently acquired".into(),
                    );
                }
                let context=d.ardent_learning.get(&learned.acquisition_class_level).filter(|context|
                    context.class_level==learned.acquisition_class_level && context.character_level==learned.character_level
                        && context.manifester_level==context.class_level && context.manifester_level>=definition.base_cost
                        && context.wisdom>=10+definition.level as i32 && !context.source.trim().is_empty())
                    .ok_or("This Ardent power needs its original qualified acquisition-level Wisdom, baseline ML and learning source")?;
                let mantle = d
                    .ardent_mantles
                    .values()
                    .find(|record| {
                        record.mantle.eq_ignore_ascii_case(&learned.mantle)
                            && record.acquisition_class_level <= learned.acquisition_class_level
                            && record.character_level <= learned.character_level
                            && !record.source.trim().is_empty()
                    })
                    .ok_or("The Ardent mantle must have been acquired before the selected power")?;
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
    ) -> Result<PlayResult, String> {
        if !actual_context
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Identify the actual psionic suppression source and its current start or end; this records an established field, not a free dispel".into());
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        if suppressed {
            if state.psionics.native_power_suppressions.contains_key(event) {
                return Err("This suppression event already exists; use its actual ending or a new actual source event".into());
            }
            state.psionics.native_power_suppressions.insert(
                event.into(),
                NativePowerSuppression {
                    started: now,
                    ended: None,
                    source: source.trim().into(),
                },
            );
        } else {
            let existing = state
                .psionics
                .native_power_suppressions
                .get_mut(event)
                .filter(|entry| entry.ended.is_none())
                .ok_or("Select an ongoing native psionic suppression source")?;
            existing.ended = Some(now);
            existing
                .source
                .push_str(&format!("; ended: {}", source.trim()));
        }
        let mut facts=vec![format!("Native psionic suppression {event}: {suppressed}. Independent sources remain active; no duration pause, restored spent HP, free manifestation or refund. Source: {source}")];
        refresh(&mut state, &mut facts)?;
        crate::feature_resolution::finish(state, true, facts)
    }

    pub fn manifest_divine_mind_power(
        &self,
        d: &CharacterDraft,
        request: &PowerManifestRequest,
    ) -> Result<PlayResult, String> {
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
    ) -> Result<PlayResult, String> {
        self.manifest_native_power_with_swift(d, class_request, false)
    }
    pub fn manifest_native_power_with_swift(
        &self,
        d: &CharacterDraft,
        class_request: &ClassPowerManifestRequest,
        swift_augmentation: bool,
    ) -> Result<PlayResult, String> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        let class = class_request.class;
        let request = &class_request.manifestation;
        if swift_augmentation && request.power != NativePower::OffensivePrecognition {
            return Err("This power has no implemented optional swift augmentation".into());
        }
        if request.attempt.trim().is_empty()
            || request.attempt.len() > 200
            || request.source.trim().is_empty()
            || request.source.len() > 4000
            || !request.actual_opportunities_and_other_distractions_resolved
            || request.checks.len() > 100
        {
            return Err("Supply a unique actual power attempt, native check inputs and source-confirmed opportunity attacks and other manifestation circumstances".into());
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
            return Err("This actual power attempt was already committed; failure cannot be rerolled or refunded".into());
        }
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if suppressed(&d.class_play) || d.class_play.scene.encounter.rage.is_some() {
            return Err(
                "Require unsuppressed psionics with concentration possible outside Rage".into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the actual manifester")?;
        if actor.dead
            || actor.unconscious
            || ["sleeping", "asleep", "panicked"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
            || crate::bard::fascinated(d, "self")
        {
            return Err("A conscious actor able to concentrate and act is required".into());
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
            return Err("A personal beneficial power while confused requires the current Act Normally behavior".into());
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(
                "Track the actual open own turn before spending this standard action".into(),
            );
        }
        let definition = definitions()?
            .powers
            .iter()
            .find(|entry| entry.power == request.power)
            .ok_or("This power has no native mechanics")?;
        let (acquisition, mut manifester_level) =
            self.native_power_acquisition(d, class, definition)?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let ability = if class == NativePowerClass::Lurk {
            "INT"
        } else {
            "WIS"
        };
        let score = *snapshot
            .stats
            .get(ability)
            .ok_or("Native manifesting ability unavailable")?;
        // Existing serialized attempt field `wisdom` stores the captured
        // manifesting score; class identity determines whether it is WIS or INT.
        let wisdom = score;
        if score < 10 + definition.level as i32 {
            return Err(format!("Current {ability} does not meet 10 + power level"));
        }
        let negative = crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32;
        if class == NativePowerClass::Lurk {
            let learned = d
                .class_play
                .psionics
                .lurk_powers
                .values()
                .find(|known| known.power.eq_ignore_ascii_case(&definition.name))
                .ok_or("Lurk learning record unavailable")?;
            if crate::psionic_drain::blocked(&d.class_play, "self", &learned.power) {
                return Err(
                    "This learned Lurk power is temporarily inaccessible through a negative level"
                        .into(),
                );
            }
        }
        if matches!(
            class,
            NativePowerClass::Ardent | NativePowerClass::DivineMind
        ) && crate::psionic_drain::blocked(&d.class_play, "self", &acquisition.native_power_id)
        {
            return Err(
                "This learned mantle power is temporarily inaccessible through a negative level"
                    .into(),
            );
        }
        if negative > 0 {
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
                return Err("Resolve each actual negative level's power access and PP loss before manifesting; unsupported tracks and historical losses are not inferred".into());
            }
            manifester_level = u32::try_from(
                *snapshot
                    .manifester_levels
                    .get(class.name())
                    .ok_or("Effective class ML unavailable")?,
            )
            .map_err(|_| "Negative effective ML")?;
        }
        let cost = definition
            .base_cost
            .checked_add(request.additional_points)
            .ok_or("Power-point cost overflow")?;
        if manifester_level == 0 || cost > manifester_level {
            return Err(format!("The chosen total PP cost exceeds {}'s current baseline manifester level {manifester_level}; another class's level cannot augment this manifestation",class.name()));
        }
        let amount = match definition.effect {
            NativePowerMechanics::ForceShield {
                base_bonus,
                additional_points_per_bonus,
            } => {
                if additional_points_per_bonus == 0
                    || !request
                        .additional_points
                        .is_multiple_of(additional_points_per_bonus)
                {
                    return Err("Force Screen augmentation requires complete increments of four additional power points".into());
                }
                base_bonus
                    .checked_add(request.additional_points / additional_points_per_bonus)
                    .ok_or("Force Screen bonus overflow")?
            }
            NativePowerMechanics::Vigor {
                base_temporary_hp,
                temporary_hp_per_additional_point,
            } => base_temporary_hp
                .checked_add(
                    request
                        .additional_points
                        .checked_mul(temporary_hp_per_additional_point)
                        .ok_or("Vigor amount overflow")?,
                )
                .ok_or("Vigor amount overflow")?,
            NativePowerMechanics::LandSpeed { feet } => {
                if request.additional_points != 0 {
                    return Err(
                        "Burst has no printed augmentation; do not spend additional PP".into(),
                    );
                }
                feet
            }
            NativePowerMechanics::HideEnhancement { bonus } => {
                if request.additional_points != 0 {
                    return Err(
                        "Chameleon has no printed augmentation; do not spend additional PP".into(),
                    );
                }
                bonus
            }
            NativePowerMechanics::AttackInsight {
                base_bonus,
                points_per_bonus,
            } => {
                let bonus_points=request.additional_points.checked_sub(if swift_augmentation {6} else {0}).ok_or("Swift Offensive Precognition requires six additional PP, separate from bonus augmentation")?;
                if points_per_bonus == 0 || bonus_points % points_per_bonus != 0 {
                    return Err("Offensive Precognition attack augmentation needs complete three-PP increments after any six-PP swift cost".into());
                }
                base_bonus
                    .checked_add(bonus_points / points_per_bonus)
                    .ok_or("Attack insight overflow")?
            }
        };
        let maximum = snapshot
            .power_points
            .values()
            .try_fold(0u32, |sum, points| sum.checked_add((*points).max(0) as u32))
            .ok_or("Shared PP capacity overflow")?;
        let ordinary = d
            .class_play
            .psionics
            .psionic_reserve
            .as_ref()
            .ok_or("Record the actual native shared power-point reserve first")?
            .available;
        let before = ordinary
            .checked_add(crate::lurk_drain::temporary_available(&d.class_play)?)
            .ok_or("Available power points overflow")?;
        if ordinary > maximum || before < cost {
            return Err("Reconcile an ordinary reserve above its current native maximum, or provide enough actual ordinary/drained PP; no recovery is granted".into());
        }
        if request.power == NativePower::Vigor && !d.class_play.scene.health.contains_key("self") {
            return Err("Register actual self HP before Vigor can supply its temporary HP".into());
        }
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
            return Err("Current grappling/pinning and entanglement each require their own native manifestation Concentration check".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        refresh(&mut state, &mut facts)?;
        let mut outcomes = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut passed = true;
        let has_combat_manifestation = self.pack().entities.iter().any(|entity| {
            entity.name.eq_ignore_ascii_case("Combat Manifestation")
                && crate::effects::ability_matches_draft(self.pack(), d, entity)
        });
        for (check_index, input) in request.checks.iter().enumerate() {
            if !seen.insert(format!("{:?}", input.distraction)) {
                return Err("A manifestation distraction cannot be checked twice".into());
            }
            let base: i64 = match &input.distraction {
                PowerDistraction::Defensive | PowerDistraction::SuppressDisplay => 15,
                PowerDistraction::Grappled => {
                    if !grappled {
                        return Err("No current grapple or pin requires this check".into());
                    }
                    20
                }
                PowerDistraction::Entangled => {
                    if !entangled {
                        return Err("No current entangled condition requires this check".into());
                    }
                    15
                }
                PowerDistraction::VigorousMotion | PowerDistraction::WindDrivenDebris => 10,
                PowerDistraction::ViolentMotion => 15,
                PowerDistraction::ExtraordinaryMotion => 20,
                PowerDistraction::BlindingWindRain => 5,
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
                        .ok_or(
                            "Select actual current native damage to self during this manifestation",
                        )?;
                    if event
                        .source_hit
                        .as_ref()
                        .is_some_and(|hit| !seen.insert(format!("injury:{hit}")))
                    {
                        return Err(
                            "The same weapon injury cannot be counted twice through native aliases"
                                .into(),
                        );
                    }
                    10 + if event.continuous {
                        event.damage / 2
                    } else {
                        event.damage
                    }
                }
                PowerDistraction::NondamagingSpell { casting, round } => {
                    let cast = state
                        .scene
                        .cast_effects
                        .get(casting)
                        .ok_or("Unknown distracting source effect")?;
                    let key = format!("{round}:self");
                    let outcome = cast
                        .resolved
                        .get(&key)
                        .ok_or("Resolve the actual nondamaging effect on self first")?;
                    if cast.hit_point_damage != Some(false)
                        || outcome.resisted
                        || outcome.effect != "full"
                        || state
                            .scene
                            .spell_defense_times
                            .get(casting)
                            .and_then(|events| events.get(&key))
                            .copied()
                            != Some(state.scene.encounter.seconds)
                    {
                        return Err("Only an actual current nonresisted nondamaging effect supplies this distraction DC".into());
                    }
                    i64::from(cast.save_dc)
                }
            };
            let dc = base
                .checked_add(if input.distraction == PowerDistraction::Entangled {
                    0
                } else {
                    i64::from(definition.level)
                })
                .ok_or("Concentration DC overflow")?;
            let die = match input.roll {
                PowerConcentrationRoll::Die { die } => {
                    if !(1..=20).contains(&die) {
                        return Err("A Concentration d20 must be 1–20".into());
                    }
                    die
                }
                PowerConcentrationRoll::ExpendFocus => {
                    if !crate::psionic_focus::focused(&state) {
                        return Err("This Concentration check cannot expend an absent or already spent focus".into());
                    }
                    state.psionics.psionic_focus = None;
                    15
                }
            };
            let combat_bonus = if has_combat_manifestation
                && matches!(
                    input.distraction,
                    PowerDistraction::Defensive | PowerDistraction::Grappled
                ) {
                4
            } else {
                0
            };
            facts.extend(crate::weaken_heart::trigger_attempt(
                &mut state,
                "self",
                &format!("power:{}:concentration:{check_index}", request.attempt),
                &request.source,
            )?);
            let repose = crate::repose::consume(
                d,
                &mut state,
                &format!("power:{}:concentration:{check_index}", request.attempt),
                &mut facts,
            )?;
            let fate = crate::fate_granted::consume_concentration(
                d,
                &mut state,
                &format!("power:{}:concentration:{check_index}", request.attempt),
                die,
                &mut facts,
            )?;
            let mut context = d.clone();
            context.class_play = state.clone();
            let total = self.skill_check_total(&context, "Concentration", Some(die), true)?
                + i64::from(combat_bonus)
                + i64::from(repose)
                + i64::from(fate);
            let check_passed = total >= dc;
            if input.distraction != PowerDistraction::SuppressDisplay {
                passed &= check_passed;
            }
            facts.push(format!("Power Concentration {:?}: {total} vs DC {dc}, passed {check_passed}; Combat Manifestation +{combat_bonus}. A failed display-suppression check only preserves the ordinary display; other failures lose the power and its PP. No natural-1/20 automatic result or Combat Casting bonus.",input.distraction));
            outcomes.push(PowerConcentrationOutcome {
                input: input.clone(),
                dc,
                total,
                passed: check_passed,
                combat_manifestation_bonus: combat_bonus,
            });
        }
        if request.power == NativePower::Burst || swift_augmentation {
            crate::reactive_actions::spend_swift(&mut state)?;
        } else {
            crate::reactive_actions::spend_standard_action(&mut state)?;
        }
        crate::divine_mind::interrupt_aura_meditation(
            &mut state,
            "Manifesting a power interrupted aura meditation",
        );
        let now = state.scene.encounter.seconds;
        let after = before - cost;
        crate::lurk_drain::spend(
            &mut state,
            cost,
            &format!(
                "Native power attempt {}: {}",
                request.attempt, request.source
            ),
        )?;
        let reserve = state
            .psionics
            .psionic_reserve
            .as_mut()
            .ok_or("Actual shared PP reserve unavailable")?;
        reserve.seconds = now;
        reserve.source = format!(
            "Native {} {} attempt {}; {}",
            class.name(),
            definition.name,
            request.attempt,
            request.source
        );
        crate::psionic_focus::refresh(&mut state);
        let mut effect_id = None;
        if passed {
            let duration = if let Some(seconds) = definition.fixed_duration_seconds {
                u64::from(seconds)
            } else {
                u64::from(definition.duration_seconds_per_level)
                    .checked_mul(u64::from(manifester_level))
                    .ok_or("Power duration overflow")?
            };
            let expires = now.checked_add(duration).ok_or("Power expiry overflow")?;
            let id = format!("{EFFECT_PREFIX}{}", request.attempt);
            if request.power == NativePower::Burst {
                let turn = state
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .ok_or("Burst requires actual own-turn tracking")?
                    .turn;
                state.psionics.native_power_turns.insert(id.clone(), turn);
            }
            if request.power == NativePower::Vigor {
                // Vigor explicitly replaces even a larger remaining pool.
                remove_vigor_pool(&mut state);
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
                    &mut state,
                    "self",
                    VIGOR_POOL,
                    i64::from(amount),
                    expires,
                    &mut facts,
                )?;
            }
            state.psionics.native_power_effects.insert(
                id.clone(),
                NativePowerEffect {
                    class,
                    acquisition: Some(acquisition.clone()),
                    manifestation_source: Some(request.source.clone()),
                    power: request.power,
                    amount,
                    manifester_level,
                    started: now,
                    expires,
                    source: definition.source.clone(),
                    ended: None,
                    suppressed_temporary_hp: None,
                },
            );
            facts.push(format!("{} materialized as {id}, amount {amount}, through second {expires}. Force Screen supplies a force shield bonus with same-type maximum stacking, including incorporeal touch; Vigor supplies damage-consumable temporary HP, replacing prior Vigor. These powers grant no Magic Missile immunity.",definition.name));
            effect_id = Some(id);
        }
        let save_dc = 10 + definition.level as i32 + (wisdom - 10).div_euclid(2);
        state.psionics.native_power_attempts.insert(
            request.attempt.clone(),
            NativePowerAttempt {
                swift_action: request.power == NativePower::Burst || swift_augmentation,
                class,
                acquisition: Some(acquisition.clone()),
                request: request.clone(),
                native_power_id: acquisition.native_power_id.clone(),
                learned_slot: acquisition.learned_slot,
                seconds: now,
                manifester_level,
                wisdom,
                save_dc,
                cost,
                reserve_before: before,
                reserve_after: after,
                checks: outcomes,
                manifested: passed,
                effect: effect_id,
            },
        );
        facts.push(format!("{} {}: native manifestation action and {cost} PP spent; reserve {before} -> {after}; ML {manifester_level}, {ability} {wisdom}, derived power DC {save_dc} (these personal powers allow no save). Manifested {passed}. Zero PP ends focus; otherwise manifesting alone does not spend focus. Ordinary display: {}. Learned through {} slot {}, source: {}. Power rules: {}",class.name(),definition.name,definition.display,acquisition.mantle,acquisition.learned_slot,acquisition.source,definition.source));
        crate::feature_resolution::finish(state, passed, facts)
    }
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
