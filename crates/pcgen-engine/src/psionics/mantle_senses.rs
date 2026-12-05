//! Complete Psionic p.70: the Light and Darkness mantle acquisition choice.
use crate::divine_mind::aura_engine::{
    reject_input, reject_rule, reject_ruling, reject_unimpl, AuraContext, MantleAuraEngine,
    MantleGate, OptionExt,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineResult};
use pcgen_core::magic::{LightDarknessSense, MantleSenseChoice};
use pcgen_engine_core::play_queries::mantle_senses::{available_record, sense, senses, Sense};

const BLIND_OR_INCAPACITATED: &[&str] = &["unconscious", "sleeping", "asleep", "blind", "blinded"];

#[derive(Debug, Clone, Copy)]
pub struct MantleSenseVisibilityRequest<'a> {
    pub target: &'a str,
    pub light_source: Option<&'a str>,
    pub bright: u32,
    pub shadowy: u32,
    pub magical_darkness: bool,
    pub invisible: bool,
    pub otherwise_visible: bool,
    pub source: &'a str,
}

impl Engine {
    fn resolve_acquisition_sense(
        &self,
        d: &CharacterDraft,
        choice: MantleSenseChoice,
        source: &str,
        unavailable_msg: Option<&str>,
        enhance_msg: &str,
    ) -> EngineResult<LightDarknessSense> {
        let snapshot = MantleGate::evaluate_available(self, d, unavailable_msg)?;
        let baseline = senses(&snapshot.vision)?;
        reject_rule(
            matches!(
                choice,
                MantleSenseChoice::DoubleLowLightVision | MantleSenseChoice::ExtendDarkvision
            ) && (baseline.low_light < 2 || baseline.darkvision == 0),
            enhance_msg,
        )?;
        Ok(LightDarknessSense {
            choice,
            low_light_multiplier: baseline.low_light,
            darkvision_feet: baseline.darkvision,
            character_level: d.total_level(),
            source: source.trim().into(),
        })
    }

    pub fn select_ardent_sense_checked(
        &self,
        d: &CharacterDraft,
        choice: MantleSenseChoice,
        source: &str,
    ) -> EngineResult<PlayResult> {
        reject_rule(
            !crate::ardent::mantle_granted(d, "Light and Darkness")
                || d.class_play.psionics.ardent_sense.is_some(),
            "Acquire Ardent Light and Darkness and record its fixed sense choice once",
        )?;
        reject_ruling(
            d.class_play.psionics.divine_mind_sense.is_some()
                || d.class_play.psionics.divine_mind_sense_acquisition.is_some(),
            "A second source-class sense choice requires shared acquisition-order support; the existing choice cannot be silently overwritten or doubled",
        )?;
        MantleGate::require_source(
            source,
            true,
            4000,
            "Record the actual acquisition-time sense choice and source",
        )?;
        let (slot, mantle) = crate::ardent::granted_mantle_acquisition(d, "Light and Darkness")
            .or_missing("Original qualified Ardent mantle acquisition unavailable")?;
        let learning = d
            .ardent_learning
            .get(&mantle.acquisition_class_level)
            .or_missing("Original Ardent learning context unavailable")?;
        reject_rule(
            learning.historical
                || mantle.character_level != d.total_level()
                || learning.character_level != d.total_level()
                || mantle.acquisition_class_level != d.level_in_class("Ardent"),
            "Choose the sense in its actual live mantle-acquisition context; current senses cannot reconstruct a historical baseline",
        )?;
        let record = self.resolve_acquisition_sense(
            d,
            choice,
            source,
            None,
            "Enhancing either sense requires both actual low-light vision and darkvision at acquisition",
        )?;
        let mut state = d.class_play.clone();
        state.psionics.ardent_sense = Some(pcgen_core::ardent::ArdentSense {
            sense: record,
            mantle_slot: slot,
            acquisition_class_level: mantle.acquisition_class_level,
            mantle_source: mantle.source.clone(),
        });
        MantleAuraEngine::finish(state, true, vec![format!("Ardent Light and Darkness fixed sense choice {choice:?} recorded with original mantle slot {slot} and acquisition-time senses. No focus, aura, power manifestation or action granted. Source: {source}")])
    }
    pub fn select_ardent_sense(
        &self,
        d: &CharacterDraft,
        choice: MantleSenseChoice,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.select_ardent_sense_checked(d, choice, source)
            .map_err(Into::into)
    }

    /// The original mantle choice is fixed; this is acquisition, not a combat
    /// mode switch. Legacy choices require an explicit source at the same level.
    pub fn select_divine_mind_sense_checked(
        &self,
        d: &CharacterDraft,
        choice: MantleSenseChoice,
        source: &str,
    ) -> EngineResult<PlayResult> {
        reject_ruling(
            d.class_play.psionics.ardent_sense.is_some(),
            "A second source-class sense choice requires explicit shared acquisition-order support",
        )?;
        reject_rule(
            !crate::divine_mind::mantle_granted(d, "Light and Darkness"),
            "Acquire an available Light and Darkness mantle first",
        )?;
        reject_rule(
            d.class_play.psionics.divine_mind_sense.is_some()
                || d.class_play
                    .psionics
                    .divine_mind_sense_acquisition
                    .is_some(),
            "The Light and Darkness acquisition choice or its source is already recorded",
        )?;
        reject_unimpl(
            d.build_history.is_some(),
            "Light and Darkness sense acquisition requires historical sense replay before it can be added to a build-history character",
        )?;
        let (slot, mantle) =
            crate::divine_mind::granted_mantle_acquisition(d, "Light and Darkness")
                .or_missing("Qualified Light and Darkness acquisition missing")?;
        reject_rule(
            mantle.character_level != d.total_level(),
            "Record the Light and Darkness sense choice at its acquisition level; current senses cannot establish an earlier baseline",
        )?;
        MantleGate::require_source(
            source,
            true,
            4000,
            "Record the source and acquisition circumstances for the fixed sense choice",
        )?;
        let record = self.resolve_acquisition_sense(
            d,
            choice,
            source,
            Some("Resolve unavailable character traits before deriving the mantle's prior senses"),
            "Enhancing a sense requires both native low-light vision and native darkvision at mantle acquisition",
        )?;
        let (low_light, darkvision) = (record.low_light_multiplier, record.darkvision_feet);
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_sense = Some(record);
        state.psionics.divine_mind_sense_acquisition =
            Some(pcgen_core::magic::DivineMindSenseAcquisition {
                slot,
                mantle: mantle.clone(),
            });
        MantleAuraEngine::finish(state, true, vec![format!("Light and Darkness fixed acquisition choice {choice:?}: previous low-light multiplier {low_light}, previous darkvision {darkvision} feet. No focus expenditure or aura activation is required. Acquisition source: {source}")])
    }
    pub fn select_divine_mind_sense(
        &self,
        d: &CharacterDraft,
        choice: MantleSenseChoice,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.select_divine_mind_sense_checked(d, choice, source)
            .map_err(Into::into)
    }

    pub(crate) fn native_darkvision_range_checked(&self, d: &CharacterDraft) -> EngineResult<u32> {
        let snapshot = MantleGate::evaluate_available(
            self,
            d,
            Some("Native vision is unavailable until character trait diagnostics are resolved"),
        )?;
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
    pub(crate) fn native_darkvision_range(&self, d: &CharacterDraft) -> Result<u32, String> {
        self.native_darkvision_range_checked(d).map_err(Into::into)
    }

    /// Resolve one sourced radial light contribution. Light is measured from
    /// its registered source to the target, not from the observer to the target.
    pub fn divine_mind_sense_visibility_checked(
        &self,
        d: &CharacterDraft,
        req: MantleSenseVisibilityRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let MantleSenseVisibilityRequest {
            target,
            light_source,
            bright,
            shadowy,
            magical_darkness,
            invisible,
            otherwise_visible,
            source,
        } = req;
        use pcgen_core::class_play::TargetPath;
        reject_rule(
            available_record(d)?.is_none(),
            "Record an available Light and Darkness sense choice before resolving its vision",
        )?;
        let target_msg = "Choose another target and record current illumination, light path and visibility evidence";
        reject_input(target == "self", target_msg)?;
        MantleGate::require_source(source, true, 4000, target_msg)?;
        reject_unimpl(
            magical_darkness,
            "Magical darkness needs its specific effect and illumination rules; ordinary darkvision and low-light vision do not by themselves remove its concealment",
        )?;
        reject_input(
            bright > shadowy || light_source.is_none() && (bright > 0 || shadowy > 0),
            "Use ordered radial illumination ranges, or zero ranges when no light source is present",
        )?;
        let ctx = MantleAuraEngine::aura_context(d);
        let observer = ctx.actor("self", "Register self")?;
        let seen = ctx.actor(target, "Register the observed target")?;
        let snapshot = MantleGate::evaluate_available(
            self,
            d,
            Some("Native vision is unavailable until character trait diagnostics are resolved"),
        )?;
        let profile = senses(&snapshot.vision)?;
        let multiplier = profile.low_light.max(1);
        let bright = bright
            .checked_mul(multiplier)
            .or_overflow("Bright illumination range overflow")?;
        let shadowy = shadowy
            .checked_mul(multiplier)
            .or_overflow("Shadowy illumination range overflow")?;
        let observer_distance = crate::targeting::distance(observer, seen);
        let plane = crate::monk_actions::actor_plane(&d.class_play, target);
        let light_distance = light_source
            .map(|id| -> EngineResult<u32> {
                let light = ctx.actor(id, "Register the radial light source")?;
                reject_rule(
                    crate::monk_actions::actor_plane(&d.class_play, id) != plane,
                    "The selected light source is on a different plane from the target",
                )?;
                Ok(crate::targeting::distance(light, seen))
            })
            .transpose()?;
        let ordinary_bright = light_distance.is_some_and(|dist| bright > 0 && dist <= bright);
        let ordinary_shadowy = light_distance.is_some_and(|dist| shadowy > 0 && dist <= shadowy);
        let darkvision = profile.darkvision > 0 && observer_distance <= profile.darkvision;
        let lighting = !magical_darkness && (ordinary_bright || ordinary_shadowy || darkvision);
        let alive = !AuraContext::is_incapacitated(&d.class_play, "self", BLIND_OR_INCAPACITATED);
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
        MantleAuraEngine::finish(d.class_play.clone(), visible, vec![format!("Light and Darkness vision of {target}: observer distance {observer_distance} feet, light-source distance {light_distance:?}, effective bright/shadowy radii {bright}/{shadowy} feet, low-light multiplier {multiplier}, darkvision {} feet, visibility {visible}, illumination concealment {illumination_concealment}%. Ordinary light and darkvision do not bypass magical darkness, invisibility, opaque obstructions, hidden targets or another plane. This observation does not set an attack's concealment, identify a hidden creature, or establish a light source's duration/cone/path. Scene source: {source}", profile.darkvision)])
    }
    pub fn divine_mind_sense_visibility(
        &self,
        d: &CharacterDraft,
        req: MantleSenseVisibilityRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.divine_mind_sense_visibility_checked(d, req)
            .map_err(Into::into)
    }
}
