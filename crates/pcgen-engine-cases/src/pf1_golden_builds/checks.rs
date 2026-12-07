//! Snapshot, CMB/CMD, `FacetMask` projected skill, spell slot, weapon mode, and build-audit checks.

use super::{Pf1GoldenBuildCase, Pf1GoldenCheckResult};
use pcgen_core::abstract_values::ManeuverMod;
use pcgen_core::rule_lens::{CombatManeuverKind, ContestLens};
use pcgen_core::weapon_modes::{CreatureSize, WeaponUsageMode};
use pcgen_engine::build::BuildAudit;
use pcgen_engine::{CharacterDraft, CharacterSnapshot};
use pcgen_engine_core::lens_eval::combat::{
    evaluate_maneuver_check, evaluate_maneuver_defense, ActionSlotQuery, ManeuverCheckInput,
    ManeuverDefenseInput, TargetConditionState,
};

fn ability_mod(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

fn creature_size_from_rank(rank: usize) -> CreatureSize {
    match rank {
        0 => CreatureSize::Fine,
        1 => CreatureSize::Diminutive,
        2 => CreatureSize::Tiny,
        3 => CreatureSize::Small,
        4 => CreatureSize::Medium,
        5 => CreatureSize::Large,
        6 => CreatureSize::Huge,
        7 => CreatureSize::Gargantuan,
        _ => CreatureSize::Colossal,
    }
}

fn check_exact<T: PartialEq + std::fmt::Display>(
    check: impl Into<String>,
    expected: T,
    actual: T,
    label: &str,
) -> Pf1GoldenCheckResult {
    let passed = expected == actual;
    Pf1GoldenCheckResult {
        check: check.into(),
        expected: expected.to_string(),
        actual: actual.to_string(),
        passed,
        diagnostic: (!passed).then(|| format!("{label} expected {expected}, got {actual}")),
    }
}

fn weapon_mode_tag(mode: &WeaponUsageMode) -> &'static str {
    match mode {
        WeaponUsageMode::MeleeOneHanded => "melee_one_handed",
        WeaponUsageMode::MeleeTwoHanded { .. } => "melee_two_handed",
        WeaponUsageMode::Thrown { .. } => "thrown",
        WeaponUsageMode::Projectile { .. } => "projectile",
        WeaponUsageMode::MeleeDouble { .. } => "double_weapon",
    }
}

fn compute_pf1_cmb_and_cmd(snap: &CharacterSnapshot) -> (i32, i32) {
    let str_mod = ability_mod(snap.stats.get("STR").copied().unwrap_or(10));
    let dex_mod = ability_mod(snap.stats.get("DEX").copied().unwrap_or(10));
    let size = creature_size_from_rank(snap.size_rank);
    let size_ac = match size {
        CreatureSize::Fine => 8,
        CreatureSize::Diminutive => 4,
        CreatureSize::Tiny => 2,
        CreatureSize::Small => 1,
        CreatureSize::Medium => 0,
        CreatureSize::Large => -1,
        CreatureSize::Huge => -2,
        CreatureSize::Gargantuan => -4,
        CreatureSize::Colossal => -8,
    };
    let touch_extras = snap.touch_ac - (10 + dex_mod + size_ac);

    let cmb_eval = evaluate_maneuver_check(
        ContestLens::Pf1CmbCmd,
        &ManeuverCheckInput {
            maneuver: CombatManeuverKind::BullRush,
            requested_slot: ActionSlotQuery::StandardAction,
            bab: snap.base_attack_bonus,
            ability_mod: str_mod,
            size,
            maneuver_mod: ManeuverMod::default(),
            weapon_attack_delta: 0,
            misc_bonus: 0,
            target_conditions: TargetConditionState::default(),
        },
    );
    let cmd_eval = evaluate_maneuver_defense(
        ContestLens::Pf1CmbCmd,
        ManeuverDefenseInput {
            bab: snap.base_attack_bonus,
            str_mod,
            dex_mod,
            size,
            deflection_bonus: 0,
            dodge_bonus: 0,
            misc_ac_cmd_bonus: touch_extras.max(0),
            maneuver_defense_mod: ManeuverMod::default(),
        },
    );
    (cmb_eval.total_check_bonus, cmd_eval.defense)
}

fn check_core_combat_and_saves(
    snap: &CharacterSnapshot,
    case: &Pf1GoldenBuildCase,
    out: &mut Vec<Pf1GoldenCheckResult>,
) {
    let exp = &case.expected;
    out.push(check_exact(
        "total_level",
        exp.total_level,
        snap.total_level,
        "Total level",
    ));
    out.push(check_exact(
        "base_attack_bonus",
        exp.base_attack_bonus,
        snap.base_attack_bonus,
        "BAB",
    ));
    for (save, &expected_val) in &exp.saves {
        let actual_val = snap.saves.get(save).copied().unwrap_or(0);
        out.push(check_exact(
            format!("save.{save}"),
            expected_val,
            actual_val,
            &format!("{save} save"),
        ));
    }
    out.push(check_exact(
        "hit_points",
        exp.hit_points,
        snap.hit_points,
        "Hit Points",
    ));
    out.push(check_exact(
        "armor_class",
        exp.armor_class,
        snap.armor_class,
        "Armor Class",
    ));
    out.push(check_exact(
        "touch_ac",
        exp.touch_ac,
        snap.touch_ac,
        "Touch AC",
    ));
    out.push(check_exact(
        "flat_footed_ac",
        exp.flat_footed_ac,
        snap.flat_footed_ac,
        "Flat-Footed AC",
    ));

    let (actual_cmb, actual_cmd) = compute_pf1_cmb_and_cmd(snap);
    out.push(check_exact("cmb", exp.cmb, actual_cmb, "PF1 CMB"));
    out.push(check_exact("cmd", exp.cmd, actual_cmd, "PF1 CMD"));
}

fn check_projected_skills(
    snap: &CharacterSnapshot,
    case: &Pf1GoldenBuildCase,
    out: &mut Vec<Pf1GoldenCheckResult>,
) {
    let exp = &case.expected;
    let skill_count = snap
        .projected_skills
        .as_ref()
        .map_or(0, |table| table.skills.len());
    let count_ok = skill_count >= exp.projected_skill_count_min;
    out.push(Pf1GoldenCheckResult {
        check: "projected_skills.count".to_string(),
        expected: format!(">= {}", exp.projected_skill_count_min),
        actual: skill_count.to_string(),
        passed: count_ok,
        diagnostic: (!count_ok).then(|| {
            format!(
                "Projected skill count expected >= {}, got {skill_count}",
                exp.projected_skill_count_min
            )
        }),
    });

    for (skill_name, &expected_total) in &exp.projected_skills {
        let actual_total = snap
            .projected_skills
            .as_ref()
            .and_then(|table| {
                table
                    .skills
                    .iter()
                    .find(|entry| entry.name.eq_ignore_ascii_case(skill_name))
            })
            .map(|entry| entry.total_check_bonus as i32);
        let passed = actual_total == Some(expected_total);
        out.push(Pf1GoldenCheckResult {
            check: format!("projected_skill.{skill_name}"),
            expected: expected_total.to_string(),
            actual: actual_total.map_or_else(|| "missing".to_string(), |v| v.to_string()),
            passed,
            diagnostic: (!passed).then(|| {
                format!(
                    "Projected skill `{skill_name}` expected {expected_total}, got {:?}",
                    actual_total
                )
            }),
        });
    }
}

fn check_casting_weapons_and_audit(
    snap: &CharacterSnapshot,
    acquisition: &BuildAudit,
    case: &Pf1GoldenBuildCase,
    out: &mut Vec<Pf1GoldenCheckResult>,
) {
    let exp = &case.expected;
    for (slot_key, &expected_slots) in &exp.spell_slots {
        let actual_slots = snap.spell_slots.get(slot_key).copied().unwrap_or(0);
        out.push(check_exact(
            format!("spell_slots.{slot_key}"),
            expected_slots,
            actual_slots,
            &format!("Spell slots `{slot_key}`"),
        ));
    }
    for (class_id, &expected_cl) in &exp.caster_levels {
        let actual_cl = snap.caster_levels.get(class_id).copied().unwrap_or(0);
        out.push(check_exact(
            format!("caster_level.{class_id}"),
            expected_cl,
            actual_cl,
            &format!("Caster level `{class_id}`"),
        ));
    }
    for weapon_exp in &exp.multi_modal_weapons {
        let found = snap
            .multi_modal_weapons
            .iter()
            .find(|w| w.id.eq_ignore_ascii_case(&weapon_exp.weapon_id));
        let actual_modes: Vec<String> = found
            .map(|w| {
                w.modes
                    .iter()
                    .map(|m| weapon_mode_tag(m).to_string())
                    .collect()
            })
            .unwrap_or_default();
        let all_present = found.is_some()
            && weapon_exp
                .expected_modes
                .iter()
                .all(|wanted| actual_modes.iter().any(|m| m == wanted));
        out.push(Pf1GoldenCheckResult {
            check: format!("multi_modal_weapon.{}", weapon_exp.weapon_id),
            expected: weapon_exp.expected_modes.join(", "),
            actual: if found.is_some() {
                actual_modes.join(", ")
            } else {
                "missing".to_string()
            },
            passed: all_present,
            diagnostic: (!all_present).then(|| {
                format!(
                    "Weapon `{}` expected modes [{}], got [{}]",
                    weapon_exp.weapon_id,
                    weapon_exp.expected_modes.join(", "),
                    actual_modes.join(", ")
                )
            }),
        });
    }

    let audit_errors = acquisition.errors();
    let audit_clean = audit_errors.is_empty();
    let passed = audit_clean == exp.build_audit_clean;
    out.push(Pf1GoldenCheckResult {
        check: "build_audit.clean".to_string(),
        expected: exp.build_audit_clean.to_string(),
        actual: if audit_clean {
            "true".to_string()
        } else {
            format!("false ({})", audit_errors.join("; "))
        },
        passed,
        diagnostic: (!passed).then(|| {
            format!(
                "Build audit clean expected {}, got {} (errors: {:?})",
                exp.build_audit_clean, audit_clean, audit_errors
            )
        }),
    });
}

/// Evaluates all core snapshot, CMB/CMD, skill projection, spellcasting, multi-modal weapon,
/// and chronology build-audit checks for `case`.
pub(super) fn evaluate_snapshot_checks(
    _draft: &CharacterDraft,
    snap: &CharacterSnapshot,
    acquisition: &BuildAudit,
    case: &Pf1GoldenBuildCase,
) -> Vec<Pf1GoldenCheckResult> {
    let mut out = Vec::new();
    check_core_combat_and_saves(snap, case, &mut out);
    check_projected_skills(snap, case, &mut out);
    check_casting_weapons_and_audit(snap, acquisition, case, &mut out);
    out
}
