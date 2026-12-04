//! Complete Psionic p.70: the Light and Darkness mantle acquisition choice.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::magic::{LightDarknessSense, MantleSenseChoice};

#[derive(Clone, Copy, Default)]
struct Senses {
    low_light: u32,
    darkvision: u32,
}

enum Sense {
    LowLight(u32),
    Darkvision(u32),
}

/// Interpret only numeric sense labels already projected by the native trait
/// accumulator. A formula or an unknown qualifier is not a numeric range.
fn sense(mode: &str) -> Result<Option<Sense>, String> {
    let normalized = mode.to_ascii_lowercase().replace([' ', '-'], "");
    let numeric = |text: &str| text.parse::<u32>().ok().filter(|value| *value > 0);
    if let Some(rest) = normalized.strip_prefix("darkvision") {
        let range = rest
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix(')'))
            .map(|rest| {
                rest.strip_suffix("feet")
                    .or_else(|| rest.strip_suffix("ft."))
                    .or_else(|| rest.strip_suffix("ft"))
                    .unwrap_or(rest)
            })
            .and_then(numeric);
        return range
            .map(|value| Some(Sense::Darkvision(value)))
            .ok_or_else(|| {
                format!("Light and Darkness cannot derive a numeric darkvision range from {mode:?}")
            });
    }
    let rest = normalized
        .strip_prefix("lowlightvision")
        .or_else(|| normalized.strip_prefix("lowlight"));
    if let Some(rest) = rest {
        if rest.is_empty() {
            return Ok(Some(Sense::LowLight(2)));
        }
        let multiplier = rest
            .strip_prefix('(')
            .and_then(|rest| rest.strip_suffix(')'))
            .and_then(|rest| {
                rest.strip_suffix("timesordinaryilluminationrange")
                    .and_then(numeric)
                    .or_else(|| rest.strip_prefix('x').and_then(numeric))
            })
            .filter(|value| *value >= 2);
        return multiplier
            .map(|value| Some(Sense::LowLight(value)))
            .ok_or_else(|| {
                format!("Light and Darkness cannot derive a low-light multiplier from {mode:?}")
            });
    }
    Ok(None)
}

fn senses(modes: &[String]) -> Result<Senses, String> {
    let mut result = Senses::default();
    for mode in modes {
        match sense(mode)? {
            Some(Sense::LowLight(value)) => result.low_light = result.low_light.max(value),
            Some(Sense::Darkvision(value)) => result.darkvision = result.darkvision.max(value),
            None => {}
        }
    }
    Ok(result)
}

fn available_record(d: &CharacterDraft) -> Result<Option<&LightDarknessSense>, String> {
    let divine = d
        .class_play
        .psionics
        .divine_mind_sense
        .as_ref()
        .filter(|sense| {
            let Some((slot, mantle)) =
                crate::divine_mind::granted_mantle_acquisition(d, "Light and Darkness")
            else {
                return false;
            };
            sense.character_level <= d.total_level()
                && d.class_play
                    .psionics
                    .divine_mind_sense_acquisition
                    .as_ref()
                    .is_none_or(|record| {
                        record.slot == slot
                            && record.mantle == *mantle
                            && sense.character_level == mantle.character_level
                    })
        });
    let ardent = d
        .class_play
        .psionics
        .ardent_sense
        .as_ref()
        .filter(|record| {
            crate::ardent::granted_mantle_acquisition(d, "Light and Darkness").is_some_and(
                |(slot, mantle)| {
                    slot == record.mantle_slot
                        && mantle.acquisition_class_level == record.acquisition_class_level
                        && mantle.character_level == record.sense.character_level
                        && mantle.source == record.mantle_source
                },
            )
        });
    if divine.is_some() && ardent.is_some() {
        return Err("Two source-class Light and Darkness decisions require explicit shared-ability acquisition ordering; their enhancements are not automatically doubled".into());
    }
    Ok(divine.or_else(|| ardent.map(|record| &record.sense)))
}
pub(crate) fn apply_light_darkness_vision(
    d: &CharacterDraft,
    modes: &mut Vec<String>,
) -> Result<(), String> {
    let Some(record) = available_record(d)? else {
        return Ok(());
    };
    if record.character_level > d.total_level() {
        return Ok(());
    }
    let mut current = senses(modes)?;
    match record.choice {
        MantleSenseChoice::LowLightVision => current.low_light = current.low_light.max(2),
        MantleSenseChoice::Darkvision => current.darkvision = current.darkvision.max(60),
        MantleSenseChoice::DoubleLowLightVision => {
            if record.low_light_multiplier < 2 || record.darkvision_feet == 0 {
                return Err(
                    "The recorded low-light enhancement lacks both acquisition-time senses".into(),
                );
            }
            current.low_light = current
                .low_light
                .checked_mul(2)
                .ok_or("Low-light range overflow")?;
        }
        MantleSenseChoice::ExtendDarkvision => {
            if record.low_light_multiplier < 2 || record.darkvision_feet == 0 {
                return Err(
                    "The recorded darkvision enhancement lacks both acquisition-time senses".into(),
                );
            }
            // Enhancement does not preserve a base sense that has expired.
            if current.darkvision > 0 {
                current.darkvision = current
                    .darkvision
                    .checked_add(30)
                    .ok_or("Darkvision range overflow")?;
            }
        }
    }
    modes.retain(|mode| matches!(sense(mode), Ok(None)));
    if current.low_light > 0 {
        modes.push(format!(
            "Low-light vision ({} times ordinary illumination range)",
            current.low_light
        ));
    }
    if current.darkvision > 0 {
        modes.push(format!("Darkvision ({} feet)", current.darkvision));
    }
    Ok(())
}

impl Engine {
    pub fn select_ardent_sense(
        &self,
        d: &CharacterDraft,
        choice: MantleSenseChoice,
        source: &str,
    ) -> Result<PlayResult, String> {
        if !crate::ardent::mantle_granted(d, "Light and Darkness")
            || d.class_play.psionics.ardent_sense.is_some()
        {
            return Err(
                "Acquire Ardent Light and Darkness and record its fixed sense choice once".into(),
            );
        }
        if d.class_play.psionics.divine_mind_sense.is_some()
            || d.class_play
                .psionics
                .divine_mind_sense_acquisition
                .is_some()
        {
            return Err("A second source-class sense choice requires shared acquisition-order support; the existing choice cannot be silently overwritten or doubled".into());
        }
        if source.trim().is_empty() || source.len() > 4000 {
            return Err("Record the actual acquisition-time sense choice and source".into());
        }
        let (slot, mantle) = crate::ardent::granted_mantle_acquisition(d, "Light and Darkness")
            .ok_or("Original qualified Ardent mantle acquisition unavailable")?;
        let learning = d
            .ardent_learning
            .get(&mantle.acquisition_class_level)
            .ok_or("Original Ardent learning context unavailable")?;
        if learning.historical
            || mantle.character_level != d.total_level()
            || learning.character_level != d.total_level()
            || mantle.acquisition_class_level != d.level_in_class("Ardent")
        {
            return Err("Choose the sense in its actual live mantle-acquisition context; current senses cannot reconstruct a historical baseline".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let baseline = senses(&snapshot.vision)?;
        if matches!(
            choice,
            MantleSenseChoice::DoubleLowLightVision | MantleSenseChoice::ExtendDarkvision
        ) && (baseline.low_light < 2 || baseline.darkvision == 0)
        {
            return Err("Enhancing either sense requires both actual low-light vision and darkvision at acquisition".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.ardent_sense = Some(pcgen_core::ardent::ArdentSense {
            sense: LightDarknessSense {
                choice,
                low_light_multiplier: baseline.low_light,
                darkvision_feet: baseline.darkvision,
                character_level: d.total_level(),
                source: source.trim().into(),
            },
            mantle_slot: slot,
            acquisition_class_level: mantle.acquisition_class_level,
            mantle_source: mantle.source.clone(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Ardent Light and Darkness fixed sense choice {choice:?} recorded with original mantle slot {slot} and acquisition-time senses. No focus, aura, power manifestation or action granted. Source: {source}")])
    }
    /// The original mantle choice is fixed; this is acquisition, not a combat
    /// mode switch. Legacy choices require an explicit source at the same level.
    pub fn select_divine_mind_sense(
        &self,
        d: &CharacterDraft,
        choice: MantleSenseChoice,
        source: &str,
    ) -> Result<PlayResult, String> {
        if d.class_play.psionics.ardent_sense.is_some() {
            return Err("A second source-class sense choice requires explicit shared acquisition-order support".into());
        }
        if !crate::divine_mind::mantle_granted(d, "Light and Darkness") {
            return Err("Acquire an available Light and Darkness mantle first".into());
        }
        if d.class_play.psionics.divine_mind_sense.is_some()
            || d.class_play
                .psionics
                .divine_mind_sense_acquisition
                .is_some()
        {
            return Err(
                "The Light and Darkness acquisition choice or its source is already recorded"
                    .into(),
            );
        }
        if d.build_history.is_some() {
            return Err("Light and Darkness sense acquisition requires historical sense replay before it can be added to a build-history character".into());
        }
        let (slot, mantle) =
            crate::divine_mind::granted_mantle_acquisition(d, "Light and Darkness")
                .ok_or("Qualified Light and Darkness acquisition missing")?;
        if mantle.character_level != d.total_level() {
            return Err("Record the Light and Darkness sense choice at its acquisition level; current senses cannot establish an earlier baseline".into());
        }
        if source.trim().is_empty() || source.len() > 4000 {
            return Err(
                "Record the source and acquisition circumstances for the fixed sense choice".into(),
            );
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(
                "Resolve unavailable character traits before deriving the mantle's prior senses"
                    .into(),
            );
        }
        let baseline = senses(&snapshot.vision)?;
        if matches!(
            choice,
            MantleSenseChoice::DoubleLowLightVision | MantleSenseChoice::ExtendDarkvision
        ) && (baseline.low_light < 2 || baseline.darkvision == 0)
        {
            return Err("Enhancing a sense requires both native low-light vision and native darkvision at mantle acquisition".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_sense = Some(LightDarknessSense {
            choice,
            low_light_multiplier: baseline.low_light,
            darkvision_feet: baseline.darkvision,
            character_level: d.total_level(),
            source: source.trim().into(),
        });
        state.psionics.divine_mind_sense_acquisition =
            Some(pcgen_core::magic::DivineMindSenseAcquisition {
                slot,
                mantle: mantle.clone(),
            });
        crate::feature_resolution::finish(state,true,vec![format!("Light and Darkness fixed acquisition choice {choice:?}: previous low-light multiplier {}, previous darkvision {} feet. No focus expenditure or aura activation is required. Acquisition source: {source}",baseline.low_light,baseline.darkvision)])
    }

    pub(crate) fn native_darkvision_range(&self, d: &CharacterDraft) -> Result<u32, String> {
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(
                "Native vision is unavailable until character trait diagnostics are resolved"
                    .into(),
            );
        }
        let mut range = 0;
        for mode in &snapshot.vision {
            if mode
                .trim_start()
                .to_ascii_lowercase()
                .starts_with("darkvision")
            {
                if let Some(Sense::Darkvision(value)) = sense(mode)? {
                    range = range.max(value);
                }
            }
        }
        Ok(range)
    }

    /// Resolve one sourced radial light contribution. Light is measured from
    /// its registered source to the target, not from the observer to the target.
    pub fn divine_mind_sense_visibility(
        &self,
        d: &CharacterDraft,
        target: &str,
        light_source: Option<&str>,
        bright: u32,
        shadowy: u32,
        magical_darkness: bool,
        invisible: bool,
        otherwise_visible: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        use pcgen_core::class_play::TargetPath;
        if available_record(d)?.is_none() {
            return Err(
                "Record an available Light and Darkness sense choice before resolving its vision"
                    .into(),
            );
        }
        if target == "self" || source.trim().is_empty() || source.len() > 4000 {
            return Err("Choose another target and record current illumination, light path and visibility evidence".into());
        }
        if magical_darkness {
            return Err("Magical darkness needs its specific effect and illumination rules; ordinary darkvision and low-light vision do not by themselves remove its concealment".into());
        }
        if bright > shadowy || light_source.is_none() && (bright > 0 || shadowy > 0) {
            return Err("Use ordered radial illumination ranges, or zero ranges when no light source is present".into());
        }
        let observer = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let seen = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the observed target")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(
                "Native vision is unavailable until character trait diagnostics are resolved"
                    .into(),
            );
        }
        let profile = senses(&snapshot.vision)?;
        let multiplier = profile.low_light.max(1);
        let bright = bright
            .checked_mul(multiplier)
            .ok_or("Bright illumination range overflow")?;
        let shadowy = shadowy
            .checked_mul(multiplier)
            .ok_or("Shadowy illumination range overflow")?;
        let observer_distance = crate::targeting::distance(observer, seen);
        let plane = crate::monk_actions::actor_plane(&d.class_play, target);
        let light_distance = light_source
            .map(|id| -> Result<u32, String> {
                let light = d
                    .class_play
                    .scene
                    .actors
                    .get(id)
                    .ok_or("Register the radial light source")?;
                if crate::monk_actions::actor_plane(&d.class_play, id) != plane {
                    return Err(
                        "The selected light source is on a different plane from the target".into(),
                    );
                }
                Ok(crate::targeting::distance(light, seen))
            })
            .transpose()?;
        let ordinary_bright =
            light_distance.is_some_and(|distance| bright > 0 && distance <= bright);
        let ordinary_shadowy =
            light_distance.is_some_and(|distance| shadowy > 0 && distance <= shadowy);
        let darkvision = profile.darkvision > 0 && observer_distance <= profile.darkvision;
        let lighting = !magical_darkness && (ordinary_bright || ordinary_shadowy || darkvision);
        let alive = !observer.dead
            && !observer.unconscious
            && !["unconscious", "sleeping", "asleep", "blind", "blinded"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name));
        let invisible = invisible || crate::combat::condition(&d.class_play, target, "invisible");
        let visible = alive
            && otherwise_visible
            && !invisible
            && lighting
            && crate::monk_actions::actor_plane(&d.class_play, "self") == plane
            && matches!(
                seen.path,
                TargetPath::Clear | TargetPath::Obscured | TargetPath::TransparentSolid
            );
        let illumination_concealment = if !lighting {
            50
        } else if !ordinary_bright && !darkvision {
            20
        } else {
            0
        };
        crate::feature_resolution::finish(d.class_play.clone(),visible,vec![format!("Light and Darkness vision of {target}: observer distance {observer_distance} feet, light-source distance {light_distance:?}, effective bright/shadowy radii {bright}/{shadowy} feet, low-light multiplier {multiplier}, darkvision {} feet, visibility {visible}, illumination concealment {illumination_concealment}%. Ordinary light and darkvision do not bypass magical darkness, invisibility, opaque obstructions, hidden targets or another plane. This observation does not set an attack's concealment, identify a hidden creature, or establish a light source's duration/cone/path. Scene source: {source}",profile.darkvision)])
    }
}
