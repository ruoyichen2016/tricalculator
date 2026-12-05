//! Companion state derivation: animal companions, familiars, and `FOLLOWER:` rows.

use super::stats::normalized_name;
use super::Engine;
use crate::draft::{CharacterDraft, DraftCompanion};
use crate::lens_eval::progression::{
    evaluate_progression, FrameTrack, ProgressionFrame, ProgressionProjection,
};
use crate::snapshot::CompanionSnapshot;
use crate::subordinate_eval::evaluate_character_subordinates;
use pcgen_core::abstract_values::{BabGrade, ContainerKind, SaveGrade};
use pcgen_core::coords::ScalingTrackId;
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::{AggLens, FeatCadence, PrCSaveLens};
use pcgen_core::slot_algebra::SlotPayload;
use pcgen_core::stat_dag::{ScalingTrackSnapshot, ScalingTrackSpec, StatDagOverlay, TrackBoost};
use pcgen_core::subordinates::{
    SubordinateEntity, SubordinateError, SubordinateKind, ThreeStratumEvaluation,
};
use std::collections::{BTreeMap, BTreeSet};

/// Canonical `ScalingTrackId` strings for tabletop subordinate progressions.
pub(crate) const TRACK_ANIMAL_COMPANION: &str = "track.animal_companion";
pub(crate) const TRACK_FAMILIAR: &str = "track.familiar";
pub(crate) const TRACK_EIDOLON: &str = "track.eidolon";
pub(crate) const TRACK_MOUNT: &str = "track.mount";
pub(crate) const TRACK_PHANTOM: &str = "track.phantom";

impl Engine {
    /// Derive companion states from the master's companions and the typed
    /// `FOLLOWER:` companion modifiers.
    /// The variable that supplies a companion type's effective master level.
    ///
    /// `FOLLOWER:FamiliarLVL=3` means "this row applies once the familiar's
    /// master level reaches 3", so the variable names the level, and the
    /// numbers are thresholds rather than multipliers.
    fn companion_master_variable(&self, companion_type: &str) -> Option<String> {
        self.pack
            .companion_mods
            .values()
            .flatten()
            .find(|definition| {
                definition
                    .companion_type
                    .eq_ignore_ascii_case(companion_type)
                    && !definition.master_variable.is_empty()
            })
            .map(|definition| definition.master_variable.clone())
    }

    pub(super) fn companions(
        &self,
        draft: &CharacterDraft,
        variables: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> Vec<CompanionSnapshot> {
        let mut models = Vec::new();
        if let Some(model) = self.animal_companion_snapshot(draft, diagnostics) {
            models.push(model);
        }
        for companion in &draft.companions {
            if let Some(model) =
                self.evaluate_draft_companion(draft, companion, variables, diagnostics)
            {
                models.push(model);
            }
        }
        models
    }

    fn animal_companion_snapshot(
        &self,
        draft: &CharacterDraft,
        diagnostics: &mut Vec<String>,
    ) -> Option<CompanionSnapshot> {
        let selection = draft
            .animal_companion
            .as_ref()
            .filter(|_| !draft.class_play.companions.animal_companion_retired)?;
        match self.animal_companion_growth_checked(draft, selection) {
            Ok(growth) => {
                let mut abilities = vec!["Link".into(), "Share Spells".into()];
                if growth.improved_evasion {
                    abilities.push("Improved Evasion".into());
                } else if growth.evasion {
                    abilities.push("Evasion".into());
                }
                if growth.devotion {
                    abilities.push("Devotion".into());
                }
                if growth.multiattack {
                    abilities.push("Multiattack or an extra primary natural attack at -5, depending on the creature profile".into());
                }
                Some(CompanionSnapshot {
                    animal_statistics: match self
                        .animal_companion_statistics_checked(draft, selection)
                    {
                        Ok(statistics) => statistics,
                        Err(error) => {
                            diagnostics.push(format!("Animal companion profile: {error}"));
                            None
                        }
                    },
                    companion_type: "Animal Companion".into(),
                    master_level: growth.effective_level,
                    race_id: selection.race_id.clone(),
                    hit_dice_bonus: growth.bonus_hit_dice as i32,
                    armor_class_bonus: growth.natural_armor_bonus as i32,
                    bonus_tricks: growth.bonus_tricks,
                    stat_adjustments: BTreeMap::from([
                        ("STR".into(), growth.strength_dexterity_bonus as i32),
                        ("DEX".into(), growth.strength_dexterity_bonus as i32),
                    ]),
                    abilities,
                    ..CompanionSnapshot::default()
                })
            }
            Err(error) => {
                diagnostics.push(format!("Animal companion: {error}"));
                None
            }
        }
    }

    fn evaluate_draft_companion(
        &self,
        draft: &CharacterDraft,
        companion: &DraftCompanion,
        variables: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> Option<CompanionSnapshot> {
        if companion.companion_type.eq_ignore_ascii_case("Familiar") {
            if draft
                .companions
                .iter()
                .filter(|entry| entry.companion_type.eq_ignore_ascii_case("Familiar"))
                .count()
                > 1
            {
                diagnostics.push("Only one familiar is permitted across familiar-granting classes; duplicate familiar projections omitted".into());
                return None;
            }
            // CW p.7: good alignment removes the Hexblade familiar. A
            // multiclass familiar's acquisition owner is not represented
            // by this legacy selection; do not silently retire another
            // class's familiar here.
            if draft.level_in_class("Hexblade") >= 4
                && (!crate::play_queries::hexblade::active(draft)
                    || draft.class_play.companions.dark_companion.is_some())
                && draft.level_in_class("Sorcerer") == 0
                && draft.level_in_class("Wizard") == 0
            {
                diagnostics.push("Hexblade familiar grant unavailable after alignment loss or Dark Companion replacement; acquisition ownership requires the familiar lifecycle path".into());
                return None;
            }
        }
        if (draft.animal_companion.is_some()
            || draft.class_play.companions.animal_companion_retired)
            && companion
                .companion_type
                .eq_ignore_ascii_case("Animal Companion")
        {
            return None;
        }
        let effective_master_level =
            self.resolve_companion_master_level(draft, companion, variables, diagnostics)?;
        let mut companion_variables = variables.clone();
        if companion.companion_type.eq_ignore_ascii_case("Familiar") {
            if let Some(name) = self.companion_master_variable("Familiar") {
                companion_variables.insert(name, effective_master_level as i32);
            }
        }
        let mut model = CompanionSnapshot {
            companion_type: companion.companion_type.clone(),
            master_level: effective_master_level,
            race_id: companion.race_id.clone(),
            ..CompanionSnapshot::default()
        };
        for rows in self.pack.companion_mods.values() {
            for definition in rows {
                apply_companion_mod_row(
                    definition,
                    companion,
                    effective_master_level,
                    &companion_variables,
                    &mut model,
                    diagnostics,
                );
            }
        }
        normalize_companion_snapshot(&mut model);
        Some(model)
    }

    fn resolve_companion_master_level(
        &self,
        draft: &CharacterDraft,
        companion: &DraftCompanion,
        variables: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> Option<u32> {
        // SRD, Multiclass Characters: "A sorcerer/wizard stacks his
        // sorcerer and wizard levels to determine the familiar's natural
        // armor, Intelligence score, and special abilities."
        //
        // The data names that stacked value: the RSRD's familiar rows are
        // `FOLLOWER:FamiliarLVL=<threshold>`, so the companion's effective
        // master level is the variable, not whatever the caller passed.
        // `FamiliarLVL` is set from `SorcererLVL` and `WizardLVL`, and
        // those accumulate, which is what makes the two classes stack.
        let mut effective_master_level = match self
            .companion_master_variable(&companion.companion_type)
        {
            Some(name) => match variables.get(&name).copied() {
                Some(level) if level >= 0 => level as u32,
                None if companion.companion_type.eq_ignore_ascii_case("Familiar")
                    && crate::play_queries::hexblade::active(draft)
                    && draft.class_play.companions.dark_companion.is_none()
                    && draft.level_in_class("Hexblade") >= 4
                    && draft.level_in_class("Sorcerer") == 0
                    && draft.level_in_class("Wizard") == 0 =>
                {
                    0
                }
                None if companion.master_level > 0 => companion.master_level,
                _ => {
                    diagnostics.push(format!("companion `{}` master-level variable `{name}` unavailable; companion omitted", companion.companion_type));
                    return None;
                }
            },
            None => companion.master_level,
        };
        if companion.companion_type.eq_ignore_ascii_case("Familiar")
            && crate::play_queries::hexblade::active(draft)
            && draft.class_play.companions.dark_companion.is_none()
        {
            // CW p.7 treats this contribution as a sorcerer three levels
            // lower. It stacks with the existing Sorcerer/Wizard familiar
            // variable; it is not the half-level spell caster level.
            let contribution = draft.level_in_class("Hexblade").saturating_sub(3);
            if contribution > 0 {
                // A caller-supplied master level is not proof of another
                // class's familiar progression when no variable exists.
                if self.companion_master_variable("Familiar").is_none() {
                    effective_master_level = 0;
                }
                effective_master_level = effective_master_level.saturating_add(contribution);
            }
        }
        Some(effective_master_level)
    }
}

fn apply_companion_mod_row(
    definition: &pcgen_core::CompanionModDefinition,
    companion: &DraftCompanion,
    effective_master_level: u32,
    companion_variables: &BTreeMap<String, i32>,
    model: &mut CompanionSnapshot,
    diagnostics: &mut Vec<String>,
) {
    if !definition
        .companion_type
        .eq_ignore_ascii_case(&companion.companion_type)
    {
        return;
    }
    if !companion_row_matches(definition, companion) {
        return;
    }
    if definition.master_level > effective_master_level {
        return;
    }
    if let Some(raw) = &definition.spell_resistance {
        if let Some(value) = crate::derived::report(
            evaluate_companion_formula(raw, effective_master_level, companion_variables).map_err(
                |error| {
                    crate::derived::context(
                        error,
                        &format!(
                            "companion `{}` row `{}` SR",
                            companion.companion_type, definition.id
                        ),
                        raw,
                    )
                },
            ),
            diagnostics,
        ) {
            model.spell_resistance = Some(
                model
                    .spell_resistance
                    .map_or(value, |current| current.max(value)),
            );
        }
    }
    model.hit_dice_bonus += definition.hit_dice_bonus;
    for ability in &definition.abilities {
        if !model.abilities.iter().any(|existing| existing == ability) {
            model.abilities.push(ability.clone());
        }
    }
    merge_companion_traits(&definition.traits, &mut model.traits);
    for bonus in &definition.bonuses {
        let Some(value) = crate::derived::report(
            evaluate_companion_formula(&bonus.formula, effective_master_level, companion_variables)
                .map_err(|error| {
                    crate::derived::context(
                        error,
                        &format!(
                            "companion `{}` row `{}` target `{}`",
                            companion.companion_type, definition.id, bonus.target
                        ),
                        &bonus.formula,
                    )
                }),
            diagnostics,
        ) else {
            continue;
        };
        let target = bonus.target.to_ascii_uppercase();
        if target == "COMBAT.AC" || target == "AC" {
            model.armor_class_bonus += value;
        } else if let Some(stat) = target.strip_prefix("STAT.") {
            *model.stat_adjustments.entry(stat.to_string()).or_insert(0) += value;
        }
    }
}

fn normalize_companion_snapshot(model: &mut CompanionSnapshot) {
    model.abilities.sort();
    model.abilities.dedup();
    model.traits.vision.sort();
    model.traits.vision.dedup();
    // Sort on the value; `DamageReductionEntry` is not `Ord`.
    model
        .traits
        .damage_reduction
        .sort_by(|a, b| a.value.cmp(&b.value));
    model
        .traits
        .damage_reduction
        .dedup_by(|a, b| a.value == b.value);
    model.traits.natural_attacks.sort();
    model.traits.natural_attacks.dedup();
    model.traits.unarmed_damage.sort();
    model.traits.unarmed_damage.dedup();
}

fn evaluate_companion_formula(
    formula: &str,
    master_level: u32,
    variables: &BTreeMap<String, i32>,
) -> Result<i32, pcgen_formula::FormulaError> {
    pcgen_formula::evaluate_scoped_floor_i32(
        formula,
        variables,
        &[(
            pcgen_core::formula_vocab::MASTER_LEVEL.to_string(),
            master_level as i32,
        )],
    )
}

fn companion_row_matches(
    definition: &pcgen_core::CompanionModDefinition,
    companion: &DraftCompanion,
) -> bool {
    if !definition.race_names.is_empty() {
        let Some(race_id) = companion.race_id.as_deref() else {
            return false;
        };
        let wanted = normalized_name(race_id);
        let race_ok = definition.race_names.iter().any(|value| {
            let candidate = normalized_name(value);
            candidate == wanted || value.eq_ignore_ascii_case(race_id)
        });
        if !race_ok {
            return false;
        }
    }
    definition
        .requirements
        .iter()
        .all(|requirement| companion_requirement_matches(requirement, companion))
}

fn companion_requirement_matches(requirement: &str, companion: &DraftCompanion) -> bool {
    let Some((tag, body)) = requirement.split_once(':') else {
        return false;
    };
    match tag.trim().to_ascii_uppercase().as_str() {
        "PRERACE" => {
            let Some(race_id) = companion.race_id.as_deref() else {
                return false;
            };
            let wanted = normalized_name(race_id);
            body.split(',')
                .skip(1)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .any(|value| {
                    let candidate = normalized_name(value);
                    candidate == wanted
                        || candidate.contains(&wanted)
                        || wanted.contains(&candidate)
                })
        }
        // Only PRERACE appears on RSRD `FOLLOWER` rows.  Unknown predicate
        // forms must not be applied blindly.
        _ => false,
    }
}

fn merge_companion_traits(
    traits: &pcgen_core::CreatureTraits,
    merged: &mut pcgen_core::CreatureTraits,
) {
    merged.vision.extend(traits.vision.iter().cloned());
    merged
        .damage_reduction
        .extend(traits.damage_reduction.iter().cloned());
    merged
        .natural_attacks
        .extend(traits.natural_attacks.iter().cloned());
    merged
        .unarmed_damage
        .extend(traits.unarmed_damage.iter().cloned());
    merged
        .attack_cycle
        .extend(traits.attack_cycle.iter().cloned());
    merged.move_clone.extend(traits.move_clone.iter().cloned());
    if let Some(value) = traits.reach_feet {
        merged.reach_feet = Some(
            merged
                .reach_feet
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(value) = traits.reach_mult {
        merged.reach_mult = Some(
            merged
                .reach_mult
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(value) = traits.unarmed_mult {
        merged.unarmed_mult = Some(
            merged
                .unarmed_mult
                .map_or(value, |current| current.max(value)),
        );
    }
    if let Some(raw) = &traits.spell_resistance {
        if merged.spell_resistance.is_none() {
            merged.spell_resistance = Some(raw.clone());
        }
    }
}

/// Canonical semantic [`ScalingTrackId`] for a tabletop [`SubordinateKind`].
pub fn canonical_subordinate_track(kind: SubordinateKind) -> ScalingTrackId {
    match kind {
        SubordinateKind::AnimalCompanion => ScalingTrackId::new(TRACK_ANIMAL_COMPANION),
        SubordinateKind::Familiar => ScalingTrackId::new(TRACK_FAMILIAR),
        SubordinateKind::Eidolon => ScalingTrackId::new(TRACK_EIDOLON),
        SubordinateKind::Mount => ScalingTrackId::new(TRACK_MOUNT),
        SubordinateKind::Phantom => ScalingTrackId::new(TRACK_PHANTOM),
        SubordinateKind::Cohort => ScalingTrackId::new("track.cohort"),
        SubordinateKind::BondedWeapon => ScalingTrackId::new("track.bonded_weapon"),
    }
}

fn fold_token(raw: &str) -> String {
    raw.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn draft_has_feat_name(draft: &CharacterDraft, target_name: &str) -> bool {
    let wanted = fold_token(target_name);
    let in_abilities = draft.abilities.iter().any(|(cat, key)| {
        (cat.eq_ignore_ascii_case("FEAT") || cat.eq_ignore_ascii_case("ABILITY"))
            && (key.eq_ignore_ascii_case(target_name) || fold_token(key) == wanted)
    });
    if in_abilities {
        return true;
    }
    draft.decisions.iter().any(|rec| {
        rec.binding
            .values()
            .into_iter()
            .any(|val| val.eq_ignore_ascii_case(target_name) || fold_token(val) == wanted)
    })
}

fn variant_grants_companion_track(variant_id: &str, variant_name: &str, track_id: &str) -> bool {
    let id_norm = fold_token(variant_id);
    let name_norm = fold_token(variant_name);
    match track_id {
        TRACK_ANIMAL_COMPANION => {
            id_norm.contains("sacredhuntsmaster")
                || name_norm.contains("sacredhuntsmaster")
                || id_norm.contains("ravenerhunter")
                || name_norm.contains("ravenerhunter")
                || id_norm.contains("maddog")
                || name_norm.contains("maddog")
                || id_norm.contains("sylvan")
                || name_norm.contains("sylvan")
        }
        TRACK_MOUNT => id_norm.contains("beastmaster") || name_norm.contains("beastmaster"),
        TRACK_FAMILIAR => id_norm.contains("eldritchguardian") || name_norm.contains("familiar"),
        _ => false,
    }
}

fn class_frame_rate_for_track(
    class_id: &str,
    class_level: u32,
    total_class_level: u32,
    track_id: &str,
) -> Option<Rational> {
    let key = fold_token(class_id);
    match track_id {
        TRACK_ANIMAL_COMPANION => match key.as_str() {
            "druid" | "hunter" | "beastmaster" => Some(Rational::ONE),
            "ranger" if class_level >= 4 => Some(Rational::ONE),
            _ => None,
        },
        TRACK_FAMILIAR => match key.as_str() {
            "wizard" | "sorcerer" | "witch" | "arcanist" | "shaman" | "bloodrager" => {
                Some(Rational::ONE)
            }
            "hexblade" if class_level >= 4 => Some(Rational::ONE),
            _ => None,
        },
        TRACK_EIDOLON => match key.as_str() {
            "summoner" | "unchainedsummoner" | "summonerunchained" => Some(Rational::ONE),
            _ => None,
        },
        TRACK_MOUNT => match key.as_str() {
            "cavalier" | "samurai" => Some(Rational::ONE),
            // PF1 CRB p. 63: Divine Bond Mount unlocks at Paladin 5 and scales at full Paladin level.
            "paladin" if total_class_level >= 5 => Some(Rational::ONE),
            _ => None,
        },
        TRACK_PHANTOM => match key.as_str() {
            "spiritualist" => Some(Rational::ONE),
            _ => None,
        },
        _ => None,
    }
}

impl Engine {
    /// Derive a semantic companion [`ScalingTrackSpec`] with `per_frame_rate_cap = Some(1)`.
    ///
    /// Multiple grants on the same advancement frame (e.g. *Sacred Huntsmaster* +
    /// *Ravener Hunter* stacking on the same Inquisitor levels) coalesce via per-frame `max`
    /// capped at `1`, eliminating `2xLvl` double-scaling bugs. *Boon Companion* adds a `+4`
    /// `HdCapped` boost satisfying `max(raw, min(character_hd, raw + 4))`.
    pub fn derive_companion_scaling_track(
        &self,
        draft: &CharacterDraft,
        track_id: &ScalingTrackId,
        extra_boosts: &[TrackBoost],
    ) -> ScalingTrackSpec {
        let mut spec =
            ScalingTrackSpec::new(track_id.clone()).with_per_frame_cap(Some(Rational::ONE));
        let mut total_class_levels: BTreeMap<String, u32> = BTreeMap::new();
        for frame in &draft.advancement {
            for lane in &frame.lanes {
                let entry = total_class_levels
                    .entry(fold_token(&lane.class_id))
                    .or_insert(0);
                *entry = entry.saturating_add(1);
            }
        }
        let mut class_level_counts: BTreeMap<String, u32> = BTreeMap::new();
        let track_key = track_id.as_str();

        for (idx, frame) in draft.advancement.iter().enumerate() {
            let char_level = if frame.character_level > 0 {
                frame.character_level
            } else {
                (idx + 1) as u32
            };
            for lane in &frame.lanes {
                let class_key = lane.class_id.to_ascii_lowercase();
                let class_level = {
                    let entry = class_level_counts.entry(class_key).or_insert(0);
                    *entry = entry.saturating_add(1);
                    *entry
                };

                if let Some(tree) = self.pack.slot_tree_for_class(&lane.class_id) {
                    for node in tree.nodes.values() {
                        if node.unlock_level > class_level {
                            continue;
                        }
                        if let SlotPayload::ScalingTrackGrant(grant) = &node.payload {
                            if &grant.track_id == track_id {
                                if grant.startup != Rational::ZERO && spec.startup == Rational::ZERO
                                {
                                    spec.startup = grant.startup;
                                }
                                let src = format!("class:{}:{}", lane.class_id, node.path.as_str());
                                spec.add_frame_rate(char_level, src, grant.rate);
                            }
                        }
                    }
                }

                let total_class_level = total_class_levels
                    .get(&fold_token(&lane.class_id))
                    .copied()
                    .unwrap_or(class_level);
                if let Some(rate) = class_frame_rate_for_track(
                    &lane.class_id,
                    class_level,
                    total_class_level,
                    track_key,
                ) {
                    let src = format!("class:{}", lane.class_id);
                    spec.add_frame_rate(char_level, src, rate);
                }

                for variant in self.variants_for(lane, &lane.class_id) {
                    if variant_grants_companion_track(&variant.id, &variant.name, track_key) {
                        let src = format!("archetype:{}", variant.id);
                        spec.add_frame_rate(char_level, src, Rational::ONE);
                    }
                }
                for raw_tag in lane
                    .archetype
                    .iter()
                    .chain(lane.substitution_level.iter())
                    .chain(lane.subclass.iter())
                    .chain(lane.domains.iter())
                {
                    for piece in raw_tag.split([',', '+', '/']) {
                        let trimmed = piece.trim();
                        if !trimmed.is_empty()
                            && variant_grants_companion_track(trimmed, trimmed, track_key)
                        {
                            let src = format!("archetype_lane:{trimmed}");
                            spec.add_frame_rate(char_level, src, Rational::ONE);
                        }
                    }
                }
                for rec in &draft.decisions {
                    if rec.acquired_at_level > char_level {
                        continue;
                    }
                    let matches_class = rec
                        .owner_class_id
                        .as_deref()
                        .is_none_or(|cid| cid.eq_ignore_ascii_case(&lane.class_id));
                    if !matches_class {
                        continue;
                    }
                    for val in rec.binding.values() {
                        if variant_grants_companion_track(val, val, track_key) {
                            let src = format!("archetype_decision:{}:{}", rec.slot_path, val);
                            spec.add_frame_rate(char_level, src, Rational::ONE);
                        }
                    }
                }
            }
        }

        if matches!(
            track_key,
            TRACK_ANIMAL_COMPANION | TRACK_FAMILIAR | TRACK_MOUNT
        ) && draft_has_feat_name(draft, "Boon Companion")
        {
            spec.add_boost(TrackBoost::hd_capped(
                "feat:boon_companion",
                "Boon Companion",
                Rational::from_integer(4),
            ));
        }

        for boost in extra_boosts {
            spec.add_boost(boost.clone());
        }

        spec
    }

    /// Evaluate a semantic companion scaling track against `draft`'s total character HD.
    pub fn evaluate_companion_scaling_track(
        &self,
        draft: &CharacterDraft,
        track_id: &ScalingTrackId,
        extra_boosts: &[TrackBoost],
    ) -> ScalingTrackSnapshot {
        let spec = self.derive_companion_scaling_track(draft, track_id, extra_boosts);
        let hd = Rational::from_integer(i64::from(draft.total_level()));
        spec.evaluate(&[], hd, &BTreeSet::new())
    }

    /// Evaluate a `ContainerKind::RacialHd` subordinate chassis progression (Animal Companion,
    /// Eidolon, Mount, or Phantom) using symbolic `BabGrade` and `SaveGrade` tables.
    pub fn evaluate_racial_hd_progression(
        racial_hd: u32,
        bab_grade: BabGrade,
        fort: SaveGrade,
        reflex: SaveGrade,
        will: SaveGrade,
    ) -> ProgressionProjection {
        let frames: Vec<ProgressionFrame> = (1..=racial_hd)
            .map(|hd| {
                let track = FrameTrack::new(
                    "racial_hd",
                    ContainerKind::RacialHd,
                    bab_grade,
                    fort,
                    reflex,
                    will,
                    PrCSaveLens::SameAsBase,
                );
                ProgressionFrame::single(hd, track, FeatCadence::Every2Levels)
            })
            .collect();
        evaluate_progression(&frames, AggLens::TabularPerClass, None)
    }

    /// Execute full 3-stratum acyclic evaluation for `subordinates`, automatically injecting
    /// coalesced companion `ScalingTrackSpec`s (`PerFrameRateCap = 1` + *Boon Companion* clamp)
    /// into Stratum 1 resting master inputs.
    pub fn evaluate_subordinates_with_tracks(
        &self,
        draft: &CharacterDraft,
        subordinates: &[SubordinateEntity],
        encounter_overlay: &StatDagOverlay,
        extra_boosts: &BTreeMap<ScalingTrackId, Vec<TrackBoost>>,
    ) -> Result<ThreeStratumEvaluation, SubordinateError> {
        let mut inputs = self.master_stratum1_inputs(draft);
        let mut track_ids: BTreeSet<ScalingTrackId> = [
            ScalingTrackId::new(TRACK_ANIMAL_COMPANION),
            ScalingTrackId::new(TRACK_FAMILIAR),
            ScalingTrackId::new(TRACK_EIDOLON),
            ScalingTrackId::new(TRACK_MOUNT),
            ScalingTrackId::new(TRACK_PHANTOM),
        ]
        .into_iter()
        .collect();

        for sub in subordinates {
            let tid = sub
                .scaling_track
                .clone()
                .unwrap_or_else(|| canonical_subordinate_track(sub.kind));
            track_ids.insert(tid);
        }
        for tid in extra_boosts.keys() {
            track_ids.insert(tid.clone());
        }

        inputs
            .scaling_tracks
            .retain(|existing| !track_ids.contains(&existing.track_id));
        for tid in track_ids {
            let boosts = extra_boosts.get(&tid).map(Vec::as_slice).unwrap_or(&[]);
            let spec = self.derive_companion_scaling_track(draft, &tid, boosts);
            inputs.scaling_tracks.push(spec);
        }

        evaluate_character_subordinates(&inputs, subordinates, encounter_overlay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::domain::ClassDefinition;
    use pcgen_core::stat_dag::{
        AbilityBlock, AbilityKind, BonusType, ChannelModifier, StatDag, CHANNEL_HP_TEMP,
    };
    use pcgen_core::subordinates::SubordinateHpRule;
    use pcgen_core::CompiledRulePack;

    fn make_class(id: &str, hd: &str, sp: u32) -> ClassDefinition {
        let mut cls = ClassDefinition::new(id, id);
        cls.hit_die = hd.to_string();
        cls.skill_points_per_level = sp;
        cls
    }

    #[test]
    fn sacred_huntsmaster_plus_ravener_hunter_coalesces_to_one_x_lvl_and_boon_companion_clamps() {
        let mut pack = CompiledRulePack::default();
        pack.classes
            .insert("Inquisitor".into(), make_class("Inquisitor", "8", 6));
        pack.classes
            .insert("Ranger".into(), make_class("Ranger", "10", 6));
        pack.classes
            .insert("Druid".into(), make_class("Druid", "8", 4));
        pack.classes
            .insert("Fighter".into(), make_class("Fighter", "10", 2));
        let engine = Engine::new(pack);

        // 1. Inquisitor 5 with BOTH Sacred Huntsmaster AND Ravener Hunter on every frame:
        // PerFrameRateCap = 1 coalesces dual rate=1 grants to 5 (NEVER 10!).
        let mut inq = CharacterDraft::default();
        inq.decisions.push(
            pcgen_core::decisions::DecisionRecord::permanent(
                "features.inquisitor.archetype.primary",
                1,
                "pf1_crb:archetype:sacred_huntsmaster",
            )
            .with_owner_class("Inquisitor"),
        );
        inq.decisions.push(
            pcgen_core::decisions::DecisionRecord::permanent(
                "features.inquisitor.archetype.secondary",
                1,
                "pf1_crb:archetype:ravener_hunter",
            )
            .with_owner_class("Inquisitor"),
        );
        for lvl in 1..=5 {
            let mut lane = AdvancementLane::primary("Inquisitor", lvl, 6, 0);
            lane.archetype = Some("Sacred Huntsmaster + Ravener Hunter".into());
            inq.advancement.push(AdvancementFrame::new(lvl, vec![lane]));
        }
        let pet_track = ScalingTrackId::new(TRACK_ANIMAL_COMPANION);
        let inq_snap = engine.evaluate_companion_scaling_track(&inq, &pet_track, &[]);
        assert_eq!(inq_snap.raw_level, Rational::from_integer(5));
        assert_eq!(inq_snap.effective_floor, 5);

        // 2. Ranger 6 (raw = 3) + Boon Companion (+4 HD-capped) -> max(3, min(6, 7)) = 6!
        let mut ranger = CharacterDraft::default();
        for lvl in 1..=6 {
            ranger.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Ranger", lvl, 7, 0)],
            ));
        }
        let ranger_base = engine.evaluate_companion_scaling_track(&ranger, &pet_track, &[]);
        assert_eq!(ranger_base.effective_floor, 3);
        ranger
            .abilities
            .push(("FEAT".into(), "Boon Companion".into()));
        let ranger_boon = engine.evaluate_companion_scaling_track(&ranger, &pet_track, &[]);
        assert_eq!(ranger_boon.raw_level, Rational::from_integer(3));
        assert_eq!(ranger_boon.effective_floor, 6);

        // 3. Druid 4 / Fighter 4 (HD 8, raw = 4) + Boon Companion -> max(4, min(8, 8)) = 8!
        let mut multiclass = CharacterDraft::default();
        for lvl in 1..=4 {
            multiclass.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Druid", lvl, 6, 0)],
            ));
        }
        for idx in 1..=4 {
            multiclass.advancement.push(AdvancementFrame::new(
                4 + idx,
                vec![AdvancementLane::primary("Fighter", idx, 8, 0)],
            ));
        }
        multiclass
            .abilities
            .push(("FEAT".into(), "Boon Companion".into()));
        let mc_snap = engine.evaluate_companion_scaling_track(&multiclass, &pet_track, &[]);
        assert_eq!(mc_snap.raw_level, Rational::from_integer(4));
        assert_eq!(mc_snap.effective_floor, 8);

        // 4. Ur-Priest / innate raw > HD safety: startup raw = 10 at HD 6 + Boon Companion stays 10!
        let mut innate_spec =
            ScalingTrackSpec::new(pet_track).with_startup(Rational::from_integer(10));
        innate_spec.add_boost(TrackBoost::hd_capped(
            "feat:boon_companion",
            "Boon Companion",
            Rational::from_integer(4),
        ));
        let innate_snap = innate_spec.evaluate(&[], Rational::from_integer(6), &BTreeSet::new());
        assert_eq!(innate_snap.raw_level, Rational::from_integer(10));
        assert_eq!(innate_snap.effective_floor, 10);

        // 5. Paladin Divine Bond Mount: 0 at L4, full Paladin level once unlocked at L5 and L11!
        let mount_track = ScalingTrackId::new(TRACK_MOUNT);
        let mut paladin = CharacterDraft::default();
        for lvl in 1..=4 {
            paladin.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Paladin", lvl, 7, 0)],
            ));
        }
        assert_eq!(
            engine
                .evaluate_companion_scaling_track(&paladin, &mount_track, &[])
                .effective_floor,
            0
        );
        paladin.advancement.push(AdvancementFrame::new(
            5,
            vec![AdvancementLane::primary("Paladin", 5, 7, 0)],
        ));
        assert_eq!(
            engine
                .evaluate_companion_scaling_track(&paladin, &mount_track, &[])
                .effective_floor,
            5
        );
        for lvl in 6..=11 {
            paladin.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Paladin", lvl, 7, 0)],
            ));
        }
        assert_eq!(
            engine
                .evaluate_companion_scaling_track(&paladin, &mount_track, &[])
                .effective_floor,
            11
        );
    }

    #[test]
    fn racial_hd_progressions_and_three_stratum_toad_rage_acyclicity() {
        // Animal Companion 6 RHD: Medium BAB (+4), Good Fort (+5), Good Ref (+5), Poor Will (+2)
        let animal = Engine::evaluate_racial_hd_progression(
            6,
            BabGrade::Medium,
            SaveGrade::Good,
            SaveGrade::Good,
            SaveGrade::Poor,
        );
        assert_eq!(animal.bab, 4);
        assert_eq!(animal.fortitude, 5);
        assert_eq!(animal.reflex, 5);
        assert_eq!(animal.will, 2);

        // Eidolon 6 RHD (Biped): Full BAB (+6), Good Fort (+5), Poor Ref (+2), Good Will (+5)
        let eidolon = Engine::evaluate_racial_hd_progression(
            6,
            BabGrade::Full,
            SaveGrade::Good,
            SaveGrade::Poor,
            SaveGrade::Good,
        );
        assert_eq!(eidolon.bab, 6);
        assert_eq!(eidolon.fortitude, 5);
        assert_eq!(eidolon.reflex, 2);
        assert_eq!(eidolon.will, 5);

        // Three-stratum Toad Familiar + Barbarian Rage acyclicity via evaluate_subordinates_with_tracks
        let mut pack = CompiledRulePack::default();
        pack.classes
            .insert("Barbarian".into(), make_class("Barbarian", "12", 4));
        let mut draft = CharacterDraft {
            name: "Krag".into(),
            stats: BTreeMap::from([
                ("STR".into(), 18),
                ("DEX".into(), 14),
                ("CON".into(), 14),
                ("INT".into(), 10),
                ("WIS".into(), 10),
                ("CHA".into(), 10),
            ]),
            ..CharacterDraft::default()
        };
        for lvl in 1..=4 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Barbarian", lvl, 8, 0)],
            ));
        }

        let toad = SubordinateEntity::toad_familiar("fam:toad", "Warty");
        let eidolon_entity = SubordinateEntity {
            id: "eid:biped".into(),
            name: "Astra".into(),
            kind: SubordinateKind::Eidolon,
            is_active: true,
            within_master_reach: true,
            scaling_track: Some(canonical_subordinate_track(SubordinateKind::Eidolon)),
            level_offset: 0,
            hp_rule: SubordinateHpRule::OwnHitDice {
                racial_hd_count: 6,
                hit_die_sides: 10,
                rolled_hp: 34,
                flat_bonus_hp: 0,
            },
            share_master_bab: false,
            share_master_base_saves: false,
            stat_dag: StatDag {
                character_hd: 6,
                abilities: AbilityBlock::from_scores(16, 12, 14, 7, 10, 11),
                ..StatDag::default()
            },
            master_grants: Vec::new(),
            nested_subordinates: Vec::new(),
        };

        let mut rage = StatDagOverlay::default();
        rage.add_modifier(
            AbilityKind::Con.score_channel_id(),
            ChannelModifier::new("rage:con", "Barbarian Rage", BonusType::Morale, 4),
        );
        rage.add_modifier(
            pcgen_core::coords::ChannelId::new(CHANNEL_HP_TEMP),
            ChannelModifier::new("rage:temp", "Unchained Temp HP", BonusType::Untyped, 6),
        );

        let engine = Engine::new(pack);
        let eval = match engine.evaluate_subordinates_with_tracks(
            &draft,
            &[toad, eidolon_entity],
            &rage,
            &BTreeMap::new(),
        ) {
            Ok(v) => v,
            Err(err) => panic!("evaluate_subordinates_with_tracks failed: {err}"),
        };

        assert_eq!(eval.stratum_1_master_base.master_base_hp, 40);
        let toad_snap = match eval.stratum_2_subordinates.get("fam:toad") {
            Some(s) => s,
            None => panic!("expected toad snapshot"),
        };
        assert_eq!(toad_snap.effective_hp, 20);
        assert_eq!(eval.stratum_3_master_effective_hp, 51);
        assert_eq!(eval.stratum_3_master_temp_hp, 6);

        let eid_snap = match eval.stratum_2_subordinates.get("eid:biped") {
            Some(s) => s,
            None => panic!("expected eidolon snapshot"),
        };
        // 34 rolled + 6 * (+2 CON) = 46 HP
        assert_eq!(eid_snap.effective_hp, 46);
    }
}
