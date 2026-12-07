//! Movement speed calculation: base speeds, fast movement, clones, mantles, flight, and encumbrance.

use super::Engine;
use crate::bonuses::stacked_components;
use crate::draft::CharacterDraft;
use pcgen_core::domain::EquipmentDefinition;
use std::collections::BTreeMap;

impl Engine {
    /// Resolve all movement modes including fast movement, `MOVECLONE`, mantle speeds,
    /// land movement encumbrance, Ambush Hinder, flight/climb features, and condition halving.
    pub(super) fn evaluate_movement(
        &self,
        draft: &CharacterDraft,
        effect_state: &crate::effects::EffectState,
        equipment: &[EquipmentDefinition],
        move_clone: &[String],
        stats: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> BTreeMap<String, u32> {
        let mut movement = resolve_movement(
            &practiced_movement(draft, effect_state, equipment),
            move_clone,
        );
        apply_mantle_movement(draft, &mut movement);
        let hindered_walk = self.apply_land_movement_and_hinder(
            draft,
            effect_state,
            equipment,
            &mut movement,
            diagnostics,
        );
        self.apply_flight_and_climb_modes(draft, stats, &mut movement, diagnostics);
        if let Some(speed) = hindered_walk {
            movement.insert("walk".into(), speed);
        }
        apply_movement_condition_halving(draft, &mut movement);
        movement
    }

    fn apply_land_movement_and_hinder(
        &self,
        draft: &CharacterDraft,
        effect_state: &crate::effects::EffectState,
        equipment: &[EquipmentDefinition],
        movement: &mut BTreeMap<String, u32>,
        diagnostics: &mut Vec<String>,
    ) -> Option<u32> {
        let has_run = effect_state
            .active_abilities
            .iter()
            .any(|key| key.eq_ignore_ascii_case("run"));
        // Hinder changes land speed only. Keep the original map while deriving
        // other modes, including movement clones and Fell Flight, then replace
        // walk with its separately encumbered reduced value.
        let mut hindered_walk = movement
            .get("walk")
            .copied()
            .filter(|_| crate::play_queries::ambush_hinder::active(&draft.class_play, "self"))
            .map(|speed| {
                crate::play_queries::ambush_hinder::land_speed(&draft.class_play, "self", speed)
            });
        if let (Some(speed), Some(context)) =
            (hindered_walk, &draft.class_play.combat.land_movement)
        {
            match crate::play_queries::knight_defense::land_movement(
                draft, equipment, speed, context, has_run,
            ) {
                Ok(result) => hindered_walk = Some(result.speed),
                Err(error) => diagnostics.push(format!("Hinder land movement: {error}")),
            }
        }
        if let Some(context) = &draft.class_play.combat.land_movement {
            let normal = movement.get("walk").copied().unwrap_or(0);
            match crate::play_queries::knight_defense::land_movement(
                draft, equipment, normal, context, has_run,
            ) {
                Ok(result) => {
                    if movement.contains_key("walk") {
                        movement.insert("walk".into(), result.speed);
                    }
                }
                Err(error) => diagnostics.push(format!("Land movement: {error}")),
            }
        }
        hindered_walk
    }

    fn apply_flight_and_climb_modes(
        &self,
        draft: &CharacterDraft,
        stats: &BTreeMap<String, i32>,
        movement: &mut BTreeMap<String, u32>,
        diagnostics: &mut Vec<String>,
    ) {
        if draft.level_in_class("Dragon Shaman") >= 19
            && crate::play_queries::dragon_aura::compatible_totem(&self.pack, draft)
            && draft.class_play.combat.land_movement.is_some()
        {
            match crate::play_queries::class_features::resolve_feature_values_checked(
                &self.pack, draft, stats,
            )
            .and_then(|features| {
                crate::play_queries::dragon_vitality::flight_from_features_checked(draft, &features)
            }) {
                Ok(flight) if flight.speed_feet > 0 => {
                    let speed = movement.entry("fly".into()).or_insert(0);
                    *speed = (*speed).max(flight.speed_feet);
                }
                Ok(_) => {}
                Err(error) => diagnostics.push(format!("Draconic Wings movement: {error}")),
            }
        }
        if draft.class_play.combat.land_movement.is_some()
            || draft.class_play.divine.favored_soul_wing_choice.is_some()
        {
            match crate::play_queries::favored_soul::flight(draft) {
                Ok(Some(flight)) if flight.speed_feet > 0 => {
                    let speed = movement.entry("fly".into()).or_insert(0);
                    *speed = (*speed).max(flight.speed_feet);
                }
                Ok(_) => {}
                Err(error) => diagnostics.push(error.to_string()),
            }
        }
        if crate::play_queries::warlock_skill_invocations::active(draft, "Fell Flight") {
            if let Some(speed) = movement.get("walk").copied() {
                let flight = movement.entry("fly".into()).or_insert(0);
                *flight = (*flight).max(speed);
            }
        }
        if crate::play_queries::warlock_skill_invocations::active(draft, "Spiderwalk") {
            let climb = movement.entry("climb".into()).or_insert(0);
            *climb = (*climb).max(20);
        }
        if crate::play_queries::dragon_adaptation::active(
            draft,
            pcgen_core::dragon_aura::DraconicAdaptation::SpiderClimb,
        ) {
            let climb = movement.entry("climb".into()).or_insert(0);
            *climb = (*climb).max(20);
        }
    }
}

fn apply_mantle_movement(draft: &CharacterDraft, movement: &mut BTreeMap<String, u32>) {
    if crate::play_queries::divine_mind::focused_mantle_element(draft)
        == Some(pcgen_core::magic::MantleElement::Water)
    {
        if let Some(land) = movement.get("walk").copied() {
            let swim = movement.entry("swim".into()).or_default();
            *swim = (*swim).max(land);
        }
    }
    let freedom_speed = crate::play_queries::divine_mind::freedom_mantle_speed(draft);
    if freedom_speed > 0 {
        if let Some(speed) = movement.get_mut("walk") {
            *speed = speed.saturating_add(freedom_speed);
        }
    }
}

fn apply_movement_condition_halving(draft: &CharacterDraft, movement: &mut BTreeMap<String, u32>) {
    if crate::play_queries::divine_mind::fatigue_severity(draft, "self") == 2 {
        for speed in movement.values_mut() {
            *speed /= 2;
        }
    }
    if crate::play_queries::combat::blinded(&draft.class_play, "self") {
        for speed in movement.values_mut() {
            *speed /= 2;
        }
    }
}

/// Base movement modes for the draft: race movement plus `MOVEADD` modifiers
/// applied by the effect pipeline and native fast-movement rules.
pub(super) fn practiced_movement(
    draft: &CharacterDraft,
    effect_state: &crate::effects::EffectState,
    equipment: &[EquipmentDefinition],
) -> BTreeMap<String, u32> {
    let mut movement: BTreeMap<String, u32> = effect_state.movement.clone();
    let mut bonuses = effect_state.typed_bonuses.clone();
    let scout_speed = crate::play_queries::scout::fast_movement(draft, equipment);
    let burst_speed = crate::play_queries::native_powers::burst_speed(&draft.class_play);
    if burst_speed > 0 {
        bonuses.push(crate::effects::TypedBonus {
            target: "MOVEADD.walk".into(),
            value: burst_speed,
            bonus_type: Some("Enhancement".into()),
            stack_key: None,
            source: Some("Power: Burst".into()),
        });
    }
    if scout_speed > 0 {
        bonuses.push(crate::effects::TypedBonus {
            target: "MOVEADD.walk".into(),
            value: scout_speed,
            bonus_type: Some("Enhancement".into()),
            stack_key: None,
            source: Some("Scout: Fast Movement".into()),
        });
    }
    let light_load = draft
        .class_play
        .combat
        .land_movement
        .as_ref()
        .is_none_or(|context| context.load == pcgen_core::movement::LoadCategory::Light);
    let armored = equipment.iter().any(|item| {
        item.type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Armor") || tag.eq_ignore_ascii_case("Shield"))
            && !item.location.as_deref().is_some_and(|location| {
                location.eq_ignore_ascii_case("Carried")
                    || location.eq_ignore_ascii_case("Not Carried")
            })
    });
    let monk = draft.level_in_class("Monk");
    if monk >= 3 && light_load && !armored {
        bonuses.push(crate::effects::TypedBonus {
            target: "MOVEADD.walk".into(),
            value: ((monk.min(20) / 3) * 10) as i32,
            bonus_type: Some("Enhancement".into()),
            stack_key: None,
            source: Some("Monk: Fast Movement".into()),
        });
    }
    let heavy_load = draft
        .class_play
        .combat
        .land_movement
        .as_ref()
        .is_some_and(|context| {
            matches!(
                context.load,
                pcgen_core::movement::LoadCategory::Heavy
                    | pcgen_core::movement::LoadCategory::Overloaded
            )
        });
    let heavy_armor = if let Some(weight) = draft
        .class_play
        .combat
        .land_movement
        .as_ref()
        .and_then(|context| context.effective_armor_override)
    {
        weight == pcgen_core::movement::ArmorWeight::Heavy
    } else {
        equipment.iter().any(|item| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Armor"))
                && item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Heavy"))
                && !item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Shield"))
                && !item.location.as_deref().is_some_and(|location| {
                    location.eq_ignore_ascii_case("Carried")
                        || location.eq_ignore_ascii_case("Not Carried")
                })
        })
    };
    if draft.level_in_class("Barbarian") > 0 && !heavy_load && !heavy_armor {
        bonuses.push(crate::effects::TypedBonus {
            target: "MOVEADD.walk".into(),
            value: 10,
            bonus_type: None,
            stack_key: Some("native_barbarian_fast_movement".into()),
            source: Some("Barbarian: Fast Movement".into()),
        });
    }
    let additions = stacked_components(&bonuses, |bonus| {
        let upper = bonus.target.to_ascii_uppercase();
        if upper == "MOVEADD" {
            vec!["walk".into()]
        } else if let Some(mode) = upper.strip_prefix("MOVEADD.") {
            vec![mode
                .trim_start_matches("TYPE=")
                .trim_start_matches("TYPE.")
                .to_ascii_lowercase()]
        } else {
            vec![]
        }
    });
    for (mode, value) in additions {
        let current = movement.get(&mode).copied().unwrap_or(0);
        movement.insert(
            mode,
            (i64::from(current) + i64::from(value)).clamp(0, i64::from(u32::MAX)) as u32,
        );
    }
    for (target, value) in &effect_state.external_modifiers {
        let upper = target.to_ascii_uppercase();
        if let Some(mode) = upper.strip_prefix("MOVEADD.") {
            let mode = mode.to_ascii_lowercase();
            let current = movement.get(&mode).copied().unwrap_or(0) as i32;
            if *value != 0 {
                movement.insert(mode, (current + value).max(0) as u32);
            }
        } else if upper == "MOVEADD" {
            let current = movement.get("walk").copied().unwrap_or(0) as i32;
            movement.insert("walk".to_string(), (current + value).max(0) as u32);
        }
    }
    movement
}

/// Apply PCGen `MOVECLONE:Source,Target,*N` entries.
///
/// Each entry clones the `Source` movement rate into `Target`, multiplied by
/// `N` (default 1).  `*N` scaling is applied to the current source rate; a
/// leading `+`/`-` offset style is not used by the RSRD data.
pub(super) fn resolve_movement(
    base: &BTreeMap<String, u32>,
    move_clone: &[String],
) -> BTreeMap<String, u32> {
    let mut movement = base.clone();
    for entry in move_clone {
        for part in entry.split('|') {
            let fields: Vec<&str> = part.split(',').map(str::trim).collect();
            if fields.len() < 2 {
                continue;
            }
            let source = fields[0].to_ascii_lowercase();
            let target = fields[1].to_ascii_lowercase();
            let factor = fields
                .get(2)
                .and_then(|raw| raw.strip_prefix('*'))
                .and_then(|raw| raw.parse::<f64>().ok())
                .unwrap_or(1.0);
            let Some(rate) = movement.get(&source).copied() else {
                continue;
            };
            movement.insert(target, (f64::from(rate) * factor) as u32);
        }
    }
    movement
}
