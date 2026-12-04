//! Companion state derivation: animal companions, familiars, and `FOLLOWER:` rows.

use super::stats::normalized_name;
use super::Engine;
use crate::draft::{CharacterDraft, DraftCompanion};
use crate::snapshot::CompanionSnapshot;
use std::collections::BTreeMap;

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
