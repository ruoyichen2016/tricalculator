//! SRD psionic negative levels: chosen power access and actual resource loss.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::class_play::{ClassPlay, PsionicDrainChoices, PsionicLevelLoss};
pub(crate) fn blocked(state: &ClassPlay, target: &str, resource: &str) -> bool {
    let power = state
        .psionics
        .power_manifester_resources
        .get(target)
        .and_then(|ledger| ledger.known.get(resource))
        .map(|entry| entry.power.as_str());
    state.psionics.psionic_level_losses.iter().any(|loss| {
        loss.target == target
            && (loss.resource == resource || power == Some(loss.power.as_str()))
            && loss.ended.is_none()
            && loss.expires > state.scene.encounter.seconds
    })
}
fn apply_self_track(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    source: &str,
    expires: u64,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let snapshot = engine.evaluate(d);
    if snapshot.manifester_levels.len() != 1 {
        return Ok(());
    }
    let lurk = snapshot.manifester_levels.contains_key("Lurk");
    let ardent = snapshot.manifester_levels.contains_key("Ardent");
    let divine_mind = snapshot.manifester_levels.contains_key("Divine Mind");
    if !lurk && !ardent && !divine_mind {
        return Ok(());
    }
    let mut accessible = std::collections::BTreeMap::new();
    if lurk {
        for known in state.psionics.lurk_powers.values().filter(|known| {
            known.class_level <= d.level_in_class("Lurk") && !blocked(state, "self", &known.power)
        }) {
            accessible.insert(
                known.power.clone(),
                (
                    known.power_level,
                    state
                        .psionics
                        .lurk_power_costs
                        .get(&known.power)
                        .map(|cost| cost.points),
                ),
            );
        }
    } else if ardent {
        for known in d.ardent_powers.values().filter(|known| {
            known.acquisition_class_level <= d.level_in_class("Ardent")
                && known.character_level <= d.total_level()
                && !known.source.trim().is_empty()
                && known.minimum_power_points > 0
                && !blocked(state, "self", &known.power)
        }) {
            accessible.insert(
                known.power.clone(),
                (known.power_level, Some(known.minimum_power_points)),
            );
        }
    }
    if divine_mind {
        let definitions = engine.native_power_definitions()?;
        for known in d.divine_mind_powers.values().filter(|known| {
            known.acquisition_class_level <= d.level_in_class("Divine Mind")
                && known.character_level <= d.total_level()
                && !known.source.trim().is_empty()
                && !blocked(state, "self", &known.power)
        }) {
            let native_name = engine
                .find_psionic_power(&known.power)
                .map(|(_, name)| name);
            let cost = definitions
                .iter()
                .find(|definition| native_name.as_deref() == Some(definition.name.as_str()))
                .map(|definition| definition.base_cost)
                .or_else(|| {
                    state
                        .psionics
                        .divine_mind_power_costs
                        .get(&known.power)
                        .map(|cost| cost.points)
                });
            accessible.insert(known.power.clone(), (known.power_level, cost));
        }
    }
    let highest = accessible.values().map(|(level, _)| *level).max();
    let Some(highest) = highest else {
        state.psionics.psionic_level_losses.push(PsionicLevelLoss {
            target: "self".into(),
            resource: String::new(),
            power: String::new(),
            power_level: 0,
            points_lost: 0,
            expires,
            source: source.into(),
            choice_source: "No accessible learned power remains on the sole supported track".into(),
            ended: None,
        });
        return Ok(());
    };
    let candidates = accessible
        .iter()
        .filter(|(_, entry)| entry.0 == highest)
        .map(|(key, _)| key.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let now = state.scene.encounter.seconds;
    let queued = state
        .psionics
        .psionic_drain_choices
        .get_mut("self")
        .map(|choices| {
            if choices.seconds != now {
                return Err("Self psionic loss choice is stale".to_owned());
            }
            if choices.resources.is_empty() {
                Ok(None)
            } else {
                Ok(Some((choices.resources.remove(0), choices.source.clone())))
            }
        })
        .transpose()?
        .flatten();
    let (power, choice_source) = if let Some(choice) = queued {
        choice
    } else if candidates.len() == 1 {
        (
            candidates
                .iter()
                .next()
                .ok_or("No learned power candidate")?
                .clone(),
            "Unique highest accessible learned power".into(),
        )
    } else {
        return Err(
            "Choose a highest-level learned power before resolving this negative level".into(),
        );
    };
    if !candidates.contains(&power) {
        return Err("Self drain choice must be a highest accessible learned power".into());
    }
    let cost=accessible.get(&power).and_then(|(_,cost)|*cost).ok_or("Record the selected learned power's actual base cost and source before negative-level resource loss")?;
    let reserve = state
        .psionics
        .psionic_reserve
        .as_mut()
        .ok_or("Record actual shared PP before self energy drain")?;
    let lost = reserve.available.min(cost);
    reserve.available -= lost;
    reserve.seconds = now;
    state.psionics.psionic_level_losses.push(PsionicLevelLoss {
        target: "self".into(),
        resource: power.clone(),
        power: power.clone(),
        power_level: highest,
        points_lost: lost,
        expires,
        source: source.into(),
        choice_source,
        ended: None,
    });
    crate::psionic_focus::refresh(state);
    facts.push(format!("Self negative level: learned power {power} inaccessible until {expires}; {lost} actual ordinary PP lost, without point refund on access recovery"));
    Ok(())
}
pub(crate) fn apply_one(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    target: &str,
    source: &str,
    expires: u64,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    if target == "self" {
        return apply_self_track(engine, d, state, source, expires, facts);
    }
    if !state
        .psionics
        .power_manifester_resources
        .contains_key(target)
    {
        return Ok(());
    }
    let ledger = state
        .psionics
        .power_manifester_resources
        .get(target)
        .ok_or("Actual manifester unavailable")?;
    let highest = ledger
        .known
        .iter()
        .filter(|(key, _)| !blocked(state, target, key))
        .map(|(_, power)| power.power_level)
        .max();
    let Some(highest) = highest else {
        facts.push(format!(
            "{target}: no further registered accessible powers to lose"
        ));
        return Ok(());
    };
    let candidates = ledger
        .known
        .iter()
        .filter(|(key, power)| power.power_level == highest && !blocked(state, target, key))
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    let queued = state
        .psionics
        .psionic_drain_choices
        .get_mut(target)
        .map(|choices| {
            if choices.seconds != state.scene.encounter.seconds {
                return Err("Psionic drain choice is stale".to_owned());
            }
            if choices.resources.is_empty() {
                Ok(None)
            } else {
                Ok(Some((choices.resources.remove(0), choices.source.clone())))
            }
        })
        .transpose()?
        .flatten();
    let (resource, choice_source) = if let Some(choice) = queued {
        choice
    } else if candidates.len() == 1 {
        (
            candidates[0].clone(),
            "Unique highest accessible registered power".into(),
        )
    } else {
        return Err("Choose one highest-level accessible power resource for each negative level before resolving the drain".into());
    };
    if !candidates.contains(&resource) {
        return Err("Negative-level power choice must be a currently accessible highest-level registered power".into());
    }
    let ledger = state
        .psionics
        .power_manifester_resources
        .get_mut(target)
        .ok_or("Actual manifester unavailable")?;
    let power = ledger
        .known
        .get(&resource)
        .ok_or("Chosen power unavailable")?
        .clone();
    let lost = ledger.available.min(power.base_cost);
    ledger.available -= lost;
    let after = ledger.available;
    state.psionics.psionic_level_losses.push(PsionicLevelLoss {
        target: target.into(),
        resource: resource.clone(),
        power: power.power,
        power_level: power.power_level,
        points_lost: lost,
        expires,
        source: source.into(),
        choice_source,
        ended: None,
    });
    if let Some(focus) = state.psionics.external_psionic_focus.get_mut(target) {
        focus.available = Some(after);
        focus.seconds = state.scene.encounter.seconds;
    }
    crate::psionic_focus::refresh(state);
    facts.push(format!("{target}: negative level blocks power resource {resource} until second {expires}; {lost} actual PP lost, reserve now {after}. Expiry/restoration restores access without refunding points"));
    Ok(())
}
impl Engine {
    pub fn record_divine_mind_power_cost(
        &self,
        d: &CharacterDraft,
        power: &str,
        points: u32,
        source: &str,
    ) -> Result<PlayResult, String> {
        if !(1..=1000).contains(&points)
            || source.trim().is_empty()
            || source.len() > 1000
            || !d
                .divine_mind_powers
                .values()
                .any(|known| known.power == power)
        {
            return Err("Record an actually learned Divine Mind power ID, bounded base PP cost and primary source".into());
        }
        let (_, def_name) = self
            .find_psionic_power(power)
            .ok_or("Native learned power definition unavailable")?;
        if self
            .native_power_definitions()?
            .iter()
            .any(|native| native.name.eq_ignore_ascii_case(&def_name) && native.base_cost != points)
        {
            return Err("Recorded cost contradicts the existing native power definition".into());
        }
        if d.class_play
            .psionics
            .divine_mind_power_costs
            .contains_key(power)
        {
            return Err(
                "Cost already recorded; source corrections require separate history handling"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_power_costs.insert(
            power.into(),
            pcgen_core::class_play::LurkPowerCost {
                points,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Divine Mind learned power {power}: base {points} PP recorded; no access or recovery granted. Source: {source}")])
    }
    pub fn record_lurk_power_cost(
        &self,
        d: &CharacterDraft,
        power: &str,
        points: u32,
        source: &str,
    ) -> Result<PlayResult, String> {
        if !(1..=1000).contains(&points)
            || source.trim().is_empty()
            || source.len() > 1000
            || !d
                .class_play
                .psionics
                .lurk_powers
                .values()
                .any(|known| known.power == power)
        {
            return Err("Record an actually learned Lurk power's bounded printed base PP cost and primary source".into());
        }
        if self.native_power_definitions()?.iter().any(|definition| {
            definition.name.eq_ignore_ascii_case(power) && definition.base_cost != points
        }) {
            return Err(
                "Recorded base cost contradicts the existing native power definition".into(),
            );
        }
        let mut state = d.class_play.clone();
        if state.psionics.lurk_power_costs.contains_key(power) {
            return Err(
                "Power cost already recorded; corrections need a separate source-history operation"
                    .into(),
            );
        }
        state.psionics.lurk_power_costs.insert(
            power.into(),
            pcgen_core::class_play::LurkPowerCost {
                points,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Learned power {power}: sourced base cost {points}; no access, PP recovery or manifestation granted. Source: {source}")])
    }
    pub fn record_psionic_drain_choices(
        &self,
        d: &CharacterDraft,
        target: &str,
        resources: Vec<String>,
        source: &str,
    ) -> Result<PlayResult, String> {
        if (target != "self"
            && !d
                .class_play
                .psionics
                .power_manifester_resources
                .contains_key(target))
            || resources.is_empty()
            || resources.len() > 20
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record an external native manifester, one to twenty ordered power resources and a bounded choice source".into());
        }
        let mut seen = std::collections::BTreeSet::new();
        let known = |resource: &String| {
            if target == "self" {
                d.class_play
                    .psionics
                    .lurk_powers
                    .values()
                    .any(|power| &power.power == resource)
                    || d.ardent_powers
                        .values()
                        .any(|power| &power.power == resource)
                    || d.divine_mind_powers
                        .values()
                        .any(|power| &power.power == resource)
            } else {
                d.class_play
                    .psionics
                    .power_manifester_resources
                    .get(target)
                    .is_some_and(|ledger| ledger.known.contains_key(resource))
            }
        };
        if resources.iter().any(|resource| {
            !known(resource)
                || !seen.insert(resource.clone())
                || blocked(&d.class_play, target, resource)
        }) {
            return Err("Choose distinct known currently accessible power resources".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.psionic_drain_choices.insert(
            target.into(),
            PsionicDrainChoices {
                resources,
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec!["Ordered power-loss choices recorded; no negative levels, point loss or action applied".into()])
    }
}
