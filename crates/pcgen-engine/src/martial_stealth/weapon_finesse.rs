//! SRD Weapon Finesse, Complete Warrior's unconditional Swashbuckler grant,
//! and multi-modal `WeaponSpec` / `wield_eval` two-handed grip eligibility.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
use pcgen_core::rational::Rational;
use pcgen_core::weapon_modes::{
    CreatureSize, DrawAction, PostThrowState, WeaponSpec, WeaponUsageMode,
};
use pcgen_engine_core::wield_eval::{
    evaluate_weapon_modes, scale_ability_damage, MultiModalWeaponEvaluation, WeaponEvalContext,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// True if an equipment definition is ineligible for two-handed `1.5x STR` and `+50%` Power Attack
/// even when gripped with two hands (Light weapons, Rapier, Whip, Unarmed, Natural).
pub(crate) fn is_two_hand_power_ineligible_equipment(
    weapon: &pcgen_core::EquipmentDefinition,
) -> bool {
    let is_light = weapon
        .wield
        .as_deref()
        .is_some_and(|wield| wield.eq_ignore_ascii_case("Light"));
    let is_unarmed_or_natural = weapon
        .type_tags
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case("Unarmed") || tag.eq_ignore_ascii_case("Natural"));
    let is_rapier_or_whip = [
        weapon.name.as_str(),
        weapon.proficiency.as_deref().unwrap_or(""),
    ]
    .iter()
    .any(|name| {
        ["Rapier", "Whip"]
            .iter()
            .any(|denied| name.eq_ignore_ascii_case(denied))
    });
    is_light || is_unarmed_or_natural || is_rapier_or_whip
}

fn parse_equipment_dice_term(raw: Option<&str>) -> DiceTerm {
    let Some(text) = raw else {
        return DiceTerm::dice_only(1, 4);
    };
    let Some((n_str, s_str)) = text.split_once('d') else {
        return DiceTerm::dice_only(1, 4);
    };
    let count = n_str.trim().parse::<u32>().unwrap_or(1);
    let sides = s_str.trim().parse::<u32>().unwrap_or(4);
    DiceTerm::dice_only(count, sides)
}

fn parse_equipment_crit_mult(raw: Option<&str>) -> D20Mult {
    let parsed = raw
        .and_then(|t| t.trim().trim_start_matches(['x', 'X']).parse::<u32>().ok())
        .unwrap_or(2);
    D20Mult::new(parsed)
}

/// Construct a multi-modal [`WeaponSpec`] directly from an [`pcgen_core::EquipmentDefinition`]
/// with zero blueprint cloning, faithfully marking `two_hand_power_eligible: false` for Light
/// weapons, Rapier, and Whip and exposing `Thrown` alongside `MeleeOneHanded` for thrown melee weapons.
pub fn weapon_spec_from_equipment(
    weapon: &pcgen_core::EquipmentDefinition,
    post_throw_state: Option<PostThrowState>,
    thrown_range_increment: Option<u32>,
) -> WeaponSpec {
    let is_light = weapon
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("Light"));
    let is_two_handed_only = weapon
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("TwoHanded"));
    let is_finesseable = eligible(weapon, false);
    let is_melee = weapon
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Melee"))
        || !weapon
            .type_tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Ranged"));
    let is_thrown = thrown_range_increment.is_some()
        || weapon
            .type_tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Thrown"))
        || [
            "Dagger",
            "Starknife",
            "Shortspear",
            "Spear",
            "Club",
            "Javelin",
            "Shuriken",
            "Dart",
            "Light Hammer",
            "Throwing Axe",
            "Trident",
        ]
        .iter()
        .any(|name| weapon.name.eq_ignore_ascii_case(name));
    let is_projectile = weapon
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Ranged"))
        && !is_thrown;

    let mut modes = Vec::new();
    if is_melee {
        if !is_two_handed_only {
            modes.push(WeaponUsageMode::MeleeOneHanded);
        }
        modes.push(WeaponUsageMode::MeleeTwoHanded {
            two_hand_power_eligible: !is_two_hand_power_ineligible_equipment(weapon),
        });
    }
    if is_thrown {
        let draw_action = if weapon.name.eq_ignore_ascii_case("Shuriken") {
            DrawAction::FreeLikeAmmo
        } else {
            DrawAction::MoveUnlessQuickDraw
        };
        modes.push(WeaponUsageMode::Thrown {
            range_increment: thrown_range_increment.unwrap_or(10),
            draw_action,
            post_throw_state: post_throw_state.unwrap_or(PostThrowState::DroppedAtTarget),
        });
    }
    if is_projectile {
        modes.push(WeaponUsageMode::Projectile {
            range_increment: 60,
            composite_cap: None,
        });
    }

    let damage_types: Vec<String> = ["Bludgeoning", "Piercing", "Slashing"]
        .into_iter()
        .filter(|tag| weapon.type_tags.iter().any(|t| t.eq_ignore_ascii_case(tag)))
        .map(|tag| tag.to_ascii_lowercase())
        .collect();

    WeaponSpec {
        id: weapon.id.clone(),
        name: weapon.name.clone(),
        base_damage: parse_equipment_dice_term(weapon.damage.as_deref()),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(weapon.crit_range.unwrap_or(1).max(1) as u32, 0, 0),
        crit_multiplier: parse_equipment_crit_mult(weapon.crit_mult.as_deref()),
        is_light,
        is_finesseable,
        damage_types,
        modes,
    }
}

/// Evaluation of two-handed `1.5x STR` and Power Attack `+50%` (PF1) / `2x` (3.5e) eligibility
/// for a multi-modal [`WeaponSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TwoHandPowerEvaluation {
    pub weapon_id: String,
    pub requested_two_handed_grip: bool,
    pub two_hand_power_eligible: bool,
    pub str_damage_multiplier: Rational,
    pub str_damage_bonus: i32,
    pub power_attack_penalty: i32,
    pub power_attack_damage: i32,
}

/// Evaluate two-handed Strength damage and Power Attack bonus for `weapon`.
///
/// Enforces that Light weapons, Rapiers, and Whips (`two_hand_power_eligible: false`)
/// NEVER gain `1.5x STR` or `+50%` (PF1) / `2x` (3.5e) Power Attack damage even when held
/// in two hands!
pub fn evaluate_two_hand_power_attack(
    weapon: &WeaponSpec,
    str_mod: i32,
    bab: i32,
    two_handed_grip: bool,
    pf1_power_attack: bool,
) -> TwoHandPowerEvaluation {
    let ctx = WeaponEvalContext {
        ability_mods: BTreeMap::from([("STR".to_string(), str_mod)]),
        ..WeaponEvalContext::default()
    };
    let eval = evaluate_weapon_modes(weapon, &ctx);
    let two_hand_mode = eval.melee_two_handed();
    let eligible = two_handed_grip
        && !weapon.is_light
        && two_hand_mode.is_some_and(|m| m.two_hand_power_eligible);

    let (str_mult, str_bonus) = if eligible {
        let mult = Rational::new(3, 2).unwrap_or(Rational::ONE);
        (mult, scale_ability_damage(str_mod, mult))
    } else {
        (Rational::ONE, str_mod)
    };

    let (pa_penalty, pa_damage) = if pf1_power_attack {
        if bab <= 0 {
            (0, 0)
        } else {
            let tier = 1i32.saturating_add(bab / 4);
            let dmg = if eligible {
                tier.saturating_mul(3)
            } else {
                tier.saturating_mul(2)
            };
            (tier, dmg)
        }
    } else {
        let pen = bab.max(0);
        let dmg = if weapon.is_light {
            0
        } else if eligible {
            pen.saturating_mul(2)
        } else {
            pen
        };
        (pen, dmg)
    };

    TwoHandPowerEvaluation {
        weapon_id: weapon.id.clone(),
        requested_two_handed_grip: two_handed_grip,
        two_hand_power_eligible: eligible,
        str_damage_multiplier: str_mult,
        str_damage_bonus: str_bonus,
        power_attack_penalty: pa_penalty,
        power_attack_damage: pa_damage,
    }
}
pub(crate) fn eligible(weapon: &pcgen_core::EquipmentDefinition, natural: bool) -> bool {
    natural
        || weapon
            .wield
            .as_deref()
            .is_some_and(|wield| wield.eq_ignore_ascii_case("Light"))
        || [
            weapon.name.as_str(),
            weapon.proficiency.as_deref().unwrap_or(""),
        ]
        .iter()
        .any(|name| {
            ["Unarmed Strike", "Rapier", "Whip", "Spiked Chain"]
                .iter()
                .any(|allowed| name.eq_ignore_ascii_case(allowed))
        })
}
pub(crate) fn active(d: &CharacterDraft, snapshot: &crate::CharacterSnapshot) -> bool {
    d.level_in_class("Swashbuckler") > 0
        || snapshot
            .active_abilities
            .iter()
            .any(|id| id.eq_ignore_ascii_case("weapon_finesse"))
}
pub(crate) fn attack_delta(
    d: &CharacterDraft,
    snapshot: &crate::CharacterSnapshot,
    weapon: &pcgen_core::EquipmentDefinition,
    natural: bool,
) -> EngineResult<i32> {
    let choice = match d
        .class_play
        .combat
        .tactics
        .weapon_finesse_sequences
        .get(&weapon.id)
        .and_then(|sequence| sequence.first())
    {
        Some(choice) => choice.as_ref(),
        None => d
            .class_play
            .combat
            .tactics
            .next_weapon_finesse
            .get(&weapon.id),
    };
    let Some(choice) = choice else {
        return Ok(0);
    };
    if !active(d, snapshot)
        || !eligible(weapon, natural)
        || choice.shield_check_penalty > 100
        || choice.source.trim().is_empty()
    {
        return Err(EngineError::rule_failure(
            "Queued Weapon Finesse no longer has an active feat, eligible weapon or actual sourced shield penalty; clear or update it",
        ));
    }
    let strength = (*snapshot
        .stats
        .get("STR")
        .ok_or_else(|| EngineError::missing_evidence("Strength unavailable"))?
        - 10)
        .div_euclid(2);
    let dexterity = (*snapshot
        .stats
        .get("DEX")
        .ok_or_else(|| EngineError::missing_evidence("Dexterity unavailable"))?
        - 10)
        .div_euclid(2);
    Ok(dexterity - strength - choice.shield_check_penalty as i32)
}
pub(crate) fn close_sequence(
    state: &mut pcgen_core::class_play::ClassPlay,
    equipment: &str,
    facts: &mut Vec<String>,
) {
    if let Some(sequence) = state
        .combat
        .tactics
        .weapon_finesse_sequences
        .remove(equipment)
    {
        if !sequence.is_empty() {
            facts.push(format!("Weapon {equipment}: {} unused ordered ability choices cleared at the end of the attack routine; omitted attacks were not granted or rolled.",sequence.len()));
        }
    }
}
impl Engine {
    /// Each entry is one matching actual attack, including a miss; confirmation
    /// is part of that attack and does not consume another entry.
    pub fn queue_weapon_finesse_sequence(
        &self,
        d: &CharacterDraft,
        equipment: &str,
        modes: &[bool],
        shield_check_penalty: u32,
        source: &str,
        actual_context: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if modes.is_empty() || modes.len() > 32 {
            return Err(EngineError::invalid_input(
                "Record between one and 32 ordered Strength/Dexterity choices for this weapon's actual upcoming attacks",
            ));
        }
        let mut result = self.queue_weapon_finesse(
            d,
            equipment,
            true,
            shield_check_penalty,
            source,
            actual_context,
        )?;
        let choice = result
            .state
            .combat
            .tactics
            .next_weapon_finesse
            .remove(equipment)
            .ok_or_else(|| EngineError::missing_evidence("Validated finesse choice disappeared"))?;
        result.state.combat.tactics.weapon_finesse_sequences.insert(
            equipment.into(),
            modes
                .iter()
                .map(|mode| mode.then(|| choice.clone()))
                .collect(),
        );
        result.facts = vec![format!(
            "Weapon {equipment}: {} actual upcoming attacks have ordered ability choices [{}]. Each matching attack, hit or miss, consumes one entry; confirmation and Lucky consume no extra entry. No attacks, hands, actions or iterative bonuses are granted. Supported routine and own-turn endings clear unused sequence entries; update changed shield/weapon facts before attacks. Source: {source}",
            modes.len(),
            modes
                .iter()
                .map(|mode| if *mode { "DEX" } else { "STR" })
                .collect::<Vec<_>>()
                .join(", ")
        )];
        Ok(result)
    }
    pub fn queue_weapon_finesse(
        &self,
        d: &CharacterDraft,
        equipment: &str,
        use_finesse: bool,
        shield_check_penalty: u32,
        source: &str,
        actual_context: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .weapon_finesse_sequences
            .remove(equipment);
        if !use_finesse {
            state.combat.tactics.next_weapon_finesse.remove(equipment);
            return crate::feature_resolution::finish(
                state,
                true,
                vec![format!(
                    "Pending Weapon Finesse cleared for {equipment}; ordinary Strength remains in use."
                )],
            );
        }
        if !actual_context
            || shield_check_penalty > 100
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err(EngineError::invalid_input(
                "Confirm actual appropriately sized weapon and current shield-check penalty with bounded source evidence",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let weapon = snapshot
            .equipment
            .iter()
            .find(|weapon| weapon.id == equipment)
            .ok_or_else(|| {
                EngineError::invalid_input("Select current actual equipment for Weapon Finesse")
            })?;
        if !active(d, &snapshot)
            || !eligible(weapon, false)
            || crate::druid_actions::equipment_is_melded(d, equipment)
        {
            return Err(EngineError::rule_failure(
                "Require active Weapon Finesse and an available eligible light weapon, unarmed strike, rapier, whip or spiked chain",
            ));
        }
        state.combat.tactics.next_weapon_finesse.insert(
            equipment.into(),
            pcgen_core::tactics::WeaponFinesseChoice {
                shield_check_penalty,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Weapon Finesse queued for the next native attack using {equipment}, including its confirmation; actual shield penalty -{shield_check_penalty}. The declaration is consumed by that attack even on a miss. No action, attack or damage bonus is granted. Source: {source}"
            )],
        )
    }

    /// Evaluate all simultaneous usage modes of a multi-modal [`WeaponSpec`] via `wield_eval`.
    pub fn evaluate_multimodal_weapon(
        &self,
        weapon: &WeaponSpec,
        ctx: &WeaponEvalContext,
    ) -> MultiModalWeaponEvaluation {
        evaluate_weapon_modes(weapon, ctx)
    }

    /// Evaluate two-handed `1.5x STR` and Power Attack `+50%` eligibility for `weapon`,
    /// denying both for Light weapons, Rapier, and Whip (`two_hand_power_eligible: false`).
    pub fn evaluate_two_hand_power_attack(
        &self,
        weapon: &WeaponSpec,
        str_mod: i32,
        bab: i32,
        two_handed_grip: bool,
        pf1_power_attack: bool,
    ) -> TwoHandPowerEvaluation {
        evaluate_two_hand_power_attack(weapon, str_mod, bab, two_handed_grip, pf1_power_attack)
    }
}

#[cfg(test)]
mod multimodal_finesse_tests {
    use super::*;
    use pcgen_core::EquipmentDefinition;

    fn make_weapon_eq(id: &str, name: &str, wield: &str, damage: &str) -> EquipmentDefinition {
        let mut eq = EquipmentDefinition::new(id, name);
        eq.wield = Some(wield.to_string());
        eq.damage = Some(damage.to_string());
        eq.crit_range = Some(if name == "Rapier" { 3 } else { 2 });
        eq.crit_mult = Some("x2".to_string());
        eq.type_tags = vec![
            "Weapon".to_string(),
            "Melee".to_string(),
            "Piercing".to_string(),
        ];
        eq
    }

    #[test]
    fn rapier_and_light_two_handed_grip_deny_1_5x_str_and_50_percent_power_attack() {
        let rapier_eq = make_weapon_eq("rapier", "Rapier", "OneHanded", "1d6");
        let dagger_eq = make_weapon_eq("dagger", "Dagger", "Light", "1d4");
        let longsword_eq = make_weapon_eq("longsword", "Longsword", "OneHanded", "1d8");

        assert!(is_two_hand_power_ineligible_equipment(&rapier_eq));
        assert!(is_two_hand_power_ineligible_equipment(&dagger_eq));
        assert!(!is_two_hand_power_ineligible_equipment(&longsword_eq));

        let rapier = weapon_spec_from_equipment(&rapier_eq, None, None);
        let dagger =
            weapon_spec_from_equipment(&dagger_eq, Some(PostThrowState::ImmediateReturn), Some(10));
        let longsword = weapon_spec_from_equipment(&longsword_eq, None, None);

        // BAB 8 (PF1 Power Attack tier = 3 -> 1H +6, 2H +9), STR +4 (1H +4, 2H +6).
        // 1. Longsword 2H: ELIGIBLE -> 1.5x STR (+6) and +50% Power Attack (+9)!
        let ls_2h = evaluate_two_hand_power_attack(&longsword, 4, 8, true, true);
        assert!(ls_2h.two_hand_power_eligible);
        assert_eq!(ls_2h.str_damage_bonus, 6);
        assert_eq!(ls_2h.power_attack_penalty, 3);
        assert_eq!(ls_2h.power_attack_damage, 9);

        // 2. Rapier 2H: DENIED (`two_hand_power_eligible: false`) -> 1x STR (+4) and 1H Power Attack (+6, NO +50%)!
        let rapier_2h = evaluate_two_hand_power_attack(&rapier, 4, 8, true, true);
        assert!(!rapier_2h.two_hand_power_eligible);
        assert_eq!(rapier_2h.str_damage_multiplier, Rational::ONE);
        assert_eq!(rapier_2h.str_damage_bonus, 4);
        assert_eq!(rapier_2h.power_attack_damage, 6);

        // 3. Light Dagger 2H: DENIED -> 1x STR (+4) and NO +50% Power Attack (and 0 in 3.5e)!
        let dagger_2h_pf1 = evaluate_two_hand_power_attack(&dagger, 4, 8, true, true);
        assert!(!dagger_2h_pf1.two_hand_power_eligible);
        assert_eq!(dagger_2h_pf1.str_damage_bonus, 4);
        assert_eq!(dagger_2h_pf1.power_attack_damage, 6);

        let dagger_2h_35 = evaluate_two_hand_power_attack(&dagger, 4, 8, true, false);
        assert!(!dagger_2h_35.two_hand_power_eligible);
        assert_eq!(dagger_2h_35.str_damage_bonus, 4);
        assert_eq!(dagger_2h_35.power_attack_damage, 0);
    }
}
