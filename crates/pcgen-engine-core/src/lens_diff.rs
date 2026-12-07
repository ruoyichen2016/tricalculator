//! Cross-lens character comparison (`Lens Diff View`).
//!
//! Evaluates a single [`CharacterDraft`] across multiple [`RuleLens`] projections
//! without mutating the draft, highlighting numeric and structural deltas across
//! BAB, saves, HP (including PF1e Undead CHA-to-HP/Fort vs 3.5e 0-CON-HP),
//! AC/Touch/FF, PF1 CMB/CMD vs 3.5e Grapple, `FacetMask` projected skill cuts,
//! FCB progress, feat cadence, template cost model (LA vs CR), and multi-modal
//! `WieldTopology` weapons.

use crate::draft::CharacterDraft;
use crate::engine::Engine;
use crate::error::{EngineError, EngineResult};
use crate::lens_eval::{
    evaluate_crit_profile, evaluate_fcbs, evaluate_maneuver_defense, evaluate_progression,
    special_size_modifier, FcbSelection, FcbTarget, FrameTrack, ManeuverDefenseInput,
    ProgressionFrame,
};
use crate::snapshot::CharacterSnapshot;
use crate::wield_eval::{evaluate_weapon_modes, WeaponEvalContext};
use pcgen_core::abstract_values::{BabGrade, ContainerKind, ManeuverMod, SaveGrade};
use pcgen_core::coords::ClassFamilyId;
use pcgen_core::creature_body::TemplateCostModel;
use pcgen_core::decisions::{FcbChoice, FcbChoiceTarget};
use pcgen_core::rule_lens::{
    AggLens, ConcentrationLens, ContestLens, CritStackLens, DrClosureLens, FavoredClassLens,
    FeatCadence, PrCSaveLens, RuleLens,
};
use pcgen_core::weapon_modes::{
    step_damage_die_by_delta, CreatureSize, DieSizeChart, WeaponSpec, WeaponUsageMode,
};
use pcgen_core::{AttackProgression, CompiledRulePack, SaveProgression};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One evaluated lens column in a [`LensDiffReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LensDiffColumn {
    pub lens_id: String,
    pub label: String,
    pub bab: i32,
    pub fort: i32,
    pub ref_save: i32,
    pub will: i32,
    pub hp: i32,
    pub ac: i32,
    pub touch_ac: i32,
    pub flat_footed_ac: i32,
    pub maneuver_label: String,
    pub cmb_or_grapple: i32,
    pub cmd: Option<i32>,
    pub flat_footed_cmd: Option<i32>,
    pub feat_slot_count: usize,
    pub feat_cadence: String,
    pub fcb_summary: Option<String>,
    pub skill_cut_id: String,
    pub projected_skill_count: usize,
    pub projected_skills: BTreeMap<String, i32>,
    pub creature_type_summary: String,
    pub nonabilities: Vec<String>,
    pub hp_ability: String,
    pub template_cost_model: String,
    pub aggregation_model: String,
    pub weapon_modes: Vec<String>,
    pub concentration_model: String,
    pub dr_closure_model: String,
    pub die_size_chart: String,
}

/// One aligned comparison row across every lens column in a [`LensDiffReport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LensDiffRow {
    pub metric: String,
    pub category: String,
    pub values: Vec<String>,
    pub changed: bool,
}

/// Structured side-by-side comparison of one character evaluated under multiple [`RuleLens`]es.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LensDiffReport {
    pub character_id: String,
    pub character_name: String,
    pub columns: Vec<LensDiffColumn>,
    pub rows: Vec<LensDiffRow>,
    pub skill_rows: Vec<LensDiffRow>,
    pub changed_count: usize,
}

/// Human-friendly column heading for a [`RuleLens`].
pub fn lens_display_label(lens: &RuleLens) -> String {
    match lens.id.as_str() {
        "dnd30" => "D&D 3.0e".to_string(),
        "dnd35" => "D&D 3.5e".to_string(),
        "pf1_core" => "PF1 Core".to_string(),
        "pf1_unchained" => "PF1 Unchained".to_string(),
        other => other.to_string(),
    }
}

/// Evaluate `draft` independently under every [`RuleLens`] in `lenses` without
/// mutating `draft`, returning a side-by-side [`LensDiffReport`].
pub fn compare_draft_across_lenses(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    lenses: &[RuleLens],
) -> EngineResult<LensDiffReport> {
    if lenses.is_empty() {
        return Err(EngineError::invalid_input(
            "at least one RuleLens is required to build a LensDiffReport",
        ));
    }

    let mut columns = Vec::with_capacity(lenses.len());
    for lens in lenses {
        columns.push(evaluate_column_for_lens(pack, draft, lens));
    }

    let rows = build_metric_rows(&columns);
    let skill_rows = build_skill_rows(&columns);
    let changed_count = rows.iter().filter(|row| row.changed).count()
        + skill_rows.iter().filter(|row| row.changed).count();

    Ok(LensDiffReport {
        character_id: draft.id.clone(),
        character_name: draft.name.clone(),
        columns,
        rows,
        skill_rows,
        changed_count,
    })
}

fn evaluate_column_for_lens(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    lens: &RuleLens,
) -> LensDiffColumn {
    let mut lens_pack = pack.clone();
    lens_pack.rule_lenses.insert(lens.id.clone(), lens.clone());
    lens_pack.default_lens_id = Some(lens.id.clone());

    let mut lens_draft = draft.clone();
    lens_draft.active_lens_id = Some(lens.id.clone());
    lens_draft.horizon_lens = Some(lens.horizon.clone());
    for frame in &mut lens_draft.advancement {
        frame.frame_lens = None;
    }

    let engine = Engine::new(lens_pack);
    let snapshot = engine.evaluate(&lens_draft);
    let (bab_delta, fort_delta, ref_delta, will_delta) =
        progression_lens_deltas(engine.pack(), &lens_draft, lens);

    let bab = snapshot.base_attack_bonus.saturating_add(bab_delta);
    let fort = find_save(&snapshot.saves, &["Fortitude", "Fort"]).saturating_add(fort_delta);
    let ref_save = find_save(&snapshot.saves, &["Reflex", "Ref"]).saturating_add(ref_delta);
    let will = find_save(&snapshot.saves, &["Will"]).saturating_add(will_delta);

    let size = creature_size_from_rank(snapshot.size_rank);
    let stat_mods = snapshot_stat_mods(&snapshot);
    let str_mod = stat_mods.get("STR").copied().unwrap_or(0);
    let dex_mod = stat_mods.get("DEX").copied().unwrap_or(0);

    let (maneuver_label, cmb_or_grapple, cmd, flat_footed_cmd) =
        compute_maneuver_metrics(lens, &snapshot, bab, str_mod, dex_mod, size);

    let (projected_skills, projected_skill_count) = extract_projected_skills(&snapshot);
    let (creature_type_summary, nonabilities, hp_ability, template_cost_model) =
        extract_body_summary(&snapshot, lens);
    let fcb_summary = summarize_fcbs(lens.frame.favored_class, &draft.fcb_choices);
    let weapon_modes = summarize_weapon_modes(&snapshot, lens, &stat_mods, size);

    LensDiffColumn {
        lens_id: lens.id.as_str().to_string(),
        label: lens_display_label(lens),
        bab,
        fort,
        ref_save,
        will,
        hp: snapshot.hit_points,
        ac: snapshot.armor_class,
        touch_ac: snapshot.touch_ac,
        flat_footed_ac: snapshot.flat_footed_ac,
        maneuver_label,
        cmb_or_grapple,
        cmd,
        flat_footed_cmd,
        feat_slot_count: snapshot.feat_slots as usize,
        feat_cadence: feat_cadence_label(lens.horizon.feat_cadence).to_string(),
        fcb_summary,
        skill_cut_id: lens.horizon.skill_cut.cut_id.as_str().to_string(),
        projected_skill_count,
        projected_skills,
        creature_type_summary,
        nonabilities,
        hp_ability,
        template_cost_model,
        aggregation_model: aggregation_label(lens.horizon.aggregation).to_string(),
        weapon_modes,
        concentration_model: concentration_label(lens.horizon.concentration).to_string(),
        dr_closure_model: dr_closure_label(lens.horizon.dr_closure).to_string(),
        die_size_chart: die_size_chart_label(lens.horizon.die_size_chart).to_string(),
    }
}

fn progression_lens_deltas(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    lens: &RuleLens,
) -> (i32, i32, i32, i32) {
    if draft.is_gestalt() || draft.advancement.is_empty() {
        return (0, 0, 0, 0);
    }
    if lens.horizon.aggregation == AggLens::TabularPerClass
        && lens.frame.prc_save == PrCSaveLens::SameAsBase
    {
        return (0, 0, 0, 0);
    }

    let mut frames = Vec::with_capacity(draft.advancement.len());
    for frame in &draft.advancement {
        let Some(lane) = frame.lanes.first() else {
            continue;
        };
        let Some(class_def) = find_class_def(pack, &lane.class_id) else {
            return (0, 0, 0, 0);
        };
        let container = if class_def.is_prestige {
            ContainerKind::PrestigeClass
        } else if class_def.is_monster {
            ContainerKind::RacialHd
        } else {
            ContainerKind::BaseClass
        };
        let Some(bab_grade) = map_attack_progression(class_def.attack_progression) else {
            return (0, 0, 0, 0);
        };
        let track = FrameTrack::new(
            lane.class_id.to_ascii_lowercase(),
            container,
            bab_grade,
            map_save_progression(class_def.fortitude),
            map_save_progression(class_def.reflex),
            map_save_progression(class_def.will),
            lens.frame.prc_save,
        );
        frames.push(ProgressionFrame::single(
            frame.character_level,
            track,
            lens.horizon.feat_cadence,
        ));
    }

    if frames.is_empty() {
        return (0, 0, 0, 0);
    }

    let baseline = evaluate_progression(
        &frames,
        AggLens::TabularPerClass,
        Some(PrCSaveLens::SameAsBase),
    );
    let projected =
        evaluate_progression(&frames, lens.horizon.aggregation, Some(lens.frame.prc_save));

    (
        projected.bab.saturating_sub(baseline.bab),
        projected.fortitude.saturating_sub(baseline.fortitude),
        projected.reflex.saturating_sub(baseline.reflex),
        projected.will.saturating_sub(baseline.will),
    )
}

fn find_class_def<'a>(
    pack: &'a CompiledRulePack,
    class_id: &str,
) -> Option<&'a pcgen_core::ClassDefinition> {
    pack.classes.get(class_id).or_else(|| {
        pack.classes
            .values()
            .find(|c| c.id.eq_ignore_ascii_case(class_id) || c.name.eq_ignore_ascii_case(class_id))
    })
}

const fn map_attack_progression(progression: AttackProgression) -> Option<BabGrade> {
    match progression {
        AttackProgression::Full => Some(BabGrade::Full),
        AttackProgression::ThreeQuarter => Some(BabGrade::Medium),
        AttackProgression::Half => Some(BabGrade::Poor),
        AttackProgression::Custom | AttackProgression::None => None,
    }
}

const fn map_save_progression(progression: SaveProgression) -> SaveGrade {
    match progression {
        SaveProgression::Good => SaveGrade::Good,
        SaveProgression::Poor | SaveProgression::None => SaveGrade::Poor,
    }
}

fn find_save(saves: &BTreeMap<String, i32>, keys: &[&str]) -> i32 {
    for key in keys {
        if let Some(&val) = saves.get(*key) {
            return val;
        }
        if let Some((_, &val)) = saves.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
            return val;
        }
    }
    0
}

fn snapshot_stat_mods(snapshot: &CharacterSnapshot) -> BTreeMap<String, i32> {
    let mut mods = BTreeMap::new();
    let nonabilities = snapshot.creature_body.as_ref().map(|b| &b.nonabilities);
    for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        let is_nonability = nonabilities
            .is_some_and(|set| set.iter().any(|entry| entry.eq_ignore_ascii_case(stat)));
        let modifier = if is_nonability {
            0
        } else {
            let score = snapshot
                .stats
                .get(stat)
                .copied()
                .or_else(|| {
                    snapshot
                        .stats
                        .iter()
                        .find(|(k, _)| k.eq_ignore_ascii_case(stat))
                        .map(|(_, &v)| v)
                })
                .unwrap_or(10);
            (score - 10).div_euclid(2)
        };
        mods.insert(stat.to_string(), modifier);
    }
    mods
}

const fn creature_size_from_rank(rank: usize) -> CreatureSize {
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

fn compute_maneuver_metrics(
    lens: &RuleLens,
    snapshot: &CharacterSnapshot,
    bab: i32,
    str_mod: i32,
    dex_mod: i32,
    size: CreatureSize,
) -> (String, i32, Option<i32>, Option<i32>) {
    match lens.horizon.contest {
        ContestLens::Pf1CmbCmd => {
            let sz = special_size_modifier(size, ContestLens::Pf1CmbCmd);
            let cmb = bab.saturating_add(str_mod).saturating_add(sz);
            let def = evaluate_maneuver_defense(
                ContestLens::Pf1CmbCmd,
                ManeuverDefenseInput {
                    bab,
                    str_mod,
                    dex_mod,
                    size,
                    deflection_bonus: 0,
                    dodge_bonus: 0,
                    misc_ac_cmd_bonus: 0,
                    maneuver_defense_mod: ManeuverMod::default(),
                },
            );
            (
                "CMB / CMD".to_string(),
                cmb,
                Some(def.defense),
                Some(def.flat_footed_defense),
            )
        }
        ContestLens::Dnd35Opposed => {
            let bab_delta = bab.saturating_sub(snapshot.base_attack_bonus);
            let grapple = snapshot.grapple_attack.saturating_add(bab_delta);
            ("Grapple".to_string(), grapple, None, None)
        }
    }
}

fn extract_projected_skills(snapshot: &CharacterSnapshot) -> (BTreeMap<String, i32>, usize) {
    if let Some(projected) = &snapshot.projected_skills {
        let mut map = BTreeMap::new();
        for skill in &projected.skills {
            let bonus = skill
                .total_check_bonus
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            map.insert(skill.name.clone(), bonus);
        }
        let count = map.len();
        return (map, count);
    }
    let count = snapshot.skills.len();
    (snapshot.skills.clone(), count)
}

fn extract_body_summary(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
) -> (String, Vec<String>, String, String) {
    if let Some(body) = &snapshot.creature_body {
        let type_summary = if body.subtypes.is_empty() {
            body.creature_type.clone()
        } else {
            format!("{} ({})", body.creature_type, body.subtypes.join(", "))
        };
        let nonabilities: Vec<String> = body.nonabilities.iter().cloned().collect();
        let hp_ability = match (
            body.effective_hp_ability(),
            body.nonabilities.contains("CON"),
        ) {
            (Some(stat), true) => format!("{stat} (CON —)"),
            (Some(stat), false) => stat.to_string(),
            (None, true) => "None / 0 (CON —)".to_string(),
            (None, false) => "None / 0".to_string(),
        };
        let cost_model = match body.cost_model {
            TemplateCostModel::LevelAdjustment => match body.level_adjustment {
                Some(la) if la != 0 => format!("LA {la:+}"),
                _ => "Level Adjustment (LA)".to_string(),
            },
            TemplateCostModel::CrAdjustment => match body.cr_adjustment {
                Some(cr) if cr != 0 => format!("CR {cr:+}"),
                _ => "Challenge Rating (CR)".to_string(),
            },
        };
        (type_summary, nonabilities, hp_ability, cost_model)
    } else {
        let fallback_type = snapshot
            .creature_type
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Humanoid".to_string());
        let cost_model = match lens.horizon.contest {
            ContestLens::Pf1CmbCmd => "Challenge Rating (CR)".to_string(),
            ContestLens::Dnd35Opposed => "Level Adjustment (LA)".to_string(),
        };
        (fallback_type, Vec::new(), "CON".to_string(), cost_model)
    }
}

fn summarize_fcbs(lens: FavoredClassLens, choices: &[FcbChoice]) -> Option<String> {
    if choices.is_empty() {
        return None;
    }
    let mut designated: Vec<ClassFamilyId> = Vec::new();
    let mut selections = Vec::with_capacity(choices.len());
    for choice in choices {
        let family = ClassFamilyId::new(choice.class_family.as_str().to_ascii_lowercase());
        if !designated.contains(&family) {
            designated.push(family.clone());
        }
        let target = choice.target.as_ref().map(|t| match t {
            FcbChoiceTarget::Channel(ch) => FcbTarget::Channel(ch.clone()),
            FcbChoiceTarget::DecisionBudget(path) => FcbTarget::DecisionBudget(path.clone()),
        });
        selections.push(FcbSelection::new(
            choice.character_level,
            family,
            choice.option_id.clone(),
            choice.slope,
            target,
        ));
    }

    let eval = evaluate_fcbs(lens, &designated, &selections);
    match lens {
        FavoredClassLens::Dnd35XpPenalty => Some(format!(
            "Disallowed (3.5e XP-penalty; {} choice(s) inactive)",
            choices.len()
        )),
        FavoredClassLens::Pf1Bonus { .. } => {
            if eval.by_key.is_empty() {
                return Some("0 active FCB grants".to_string());
            }
            let parts: Vec<String> = eval
                .by_key
                .values()
                .map(|summary| {
                    format!(
                        "{}:{} {} (+{} granted)",
                        summary.key.class_family,
                        summary.key.option_id,
                        summary.exact_total,
                        summary.granted
                    )
                })
                .collect();
            Some(parts.join("; "))
        }
    }
}

fn summarize_weapon_modes(
    snapshot: &CharacterSnapshot,
    lens: &RuleLens,
    stat_mods: &BTreeMap<String, i32>,
    size: CreatureSize,
) -> Vec<String> {
    if snapshot.multi_modal_weapons.is_empty() {
        return Vec::new();
    }
    let ctx = WeaponEvalContext {
        ability_mods: stat_mods.clone(),
        ..WeaponEvalContext::default()
    };
    let size_steps = size.step_index() - CreatureSize::Medium.step_index();
    let mut out = Vec::new();
    for weapon in &snapshot.multi_modal_weapons {
        out.push(format_single_weapon_summary(weapon, lens, &ctx, size_steps));
    }
    out
}

fn format_single_weapon_summary(
    weapon: &WeaponSpec,
    lens: &RuleLens,
    ctx: &WeaponEvalContext,
    size_steps: i32,
) -> String {
    let eval = evaluate_weapon_modes(weapon, ctx);
    let scaled_die = if size_steps == 0 {
        weapon.base_damage
    } else {
        step_damage_die_by_delta(
            weapon.base_damage,
            CreatureSize::Medium,
            size_steps,
            lens.horizon.die_size_chart,
        )
    };
    let crit = evaluate_crit_profile(
        weapon.crit_profile,
        weapon.crit_multiplier,
        lens.horizon.crit_stack,
    );
    let crit_str = match crit.min_threat_roll {
        Some(min_roll) if min_roll < 20 => {
            format!("{min_roll}-20/x{}", crit.crit_multiplier.factor())
        }
        _ => format!("x{}", crit.crit_multiplier.factor()),
    };
    let modes: Vec<String> = eval
        .modes
        .iter()
        .map(|entry| {
            let label = match &entry.mode {
                WeaponUsageMode::MeleeOneHanded => "1H".to_string(),
                WeaponUsageMode::MeleeTwoHanded { .. } => "2H".to_string(),
                WeaponUsageMode::Thrown {
                    range_increment, ..
                } => format!("Thrown {range_increment}ft"),
                WeaponUsageMode::Projectile {
                    range_increment, ..
                } => format!("Proj {range_increment}ft"),
                WeaponUsageMode::MeleeDouble { .. } => "Double".to_string(),
            };
            format!(
                "{label} ({} {:+})",
                entry.attack_ability, entry.attack_ability_mod
            )
        })
        .collect();
    let die_str = if scaled_die.flat_attached == 0 {
        format!("{}d{}", scaled_die.count, scaled_die.sides)
    } else {
        format!(
            "{}d{}{:+}",
            scaled_die.count, scaled_die.sides, scaled_die.flat_attached
        )
    };
    format!(
        "{}: {} ({}) [{}]",
        weapon.name,
        die_str,
        crit_str,
        modes.join(" / ")
    )
}

fn build_metric_rows(columns: &[LensDiffColumn]) -> Vec<LensDiffRow> {
    let mut rows = Vec::new();

    push_row(&mut rows, "Combat", "BAB", columns, |c| {
        format_signed(c.bab)
    });
    push_row(&mut rows, "Combat", "Fortitude", columns, |c| {
        format_signed(c.fort)
    });
    push_row(&mut rows, "Combat", "Reflex", columns, |c| {
        format_signed(c.ref_save)
    });
    push_row(&mut rows, "Combat", "Will", columns, |c| {
        format_signed(c.will)
    });
    push_row(&mut rows, "Combat", "Maneuver System", columns, |c| {
        c.maneuver_label.clone()
    });
    push_row(&mut rows, "Combat", "CMB / Grapple", columns, |c| {
        format_signed(c.cmb_or_grapple)
    });
    push_row(&mut rows, "Combat", "CMD (FF-CMD)", columns, |c| {
        match (c.cmd, c.flat_footed_cmd) {
            (Some(cmd), Some(ff)) => format!("{cmd} (FF {ff})"),
            (Some(cmd), None) => cmd.to_string(),
            _ => "— (Opposed)".to_string(),
        }
    });

    push_row(&mut rows, "Defenses", "Hit Points", columns, |c| {
        c.hp.to_string()
    });
    push_row(&mut rows, "Defenses", "HP Ability", columns, |c| {
        c.hp_ability.clone()
    });
    push_row(&mut rows, "Defenses", "Armor Class", columns, |c| {
        format!("{} (T {} / FF {})", c.ac, c.touch_ac, c.flat_footed_ac)
    });

    push_row(&mut rows, "Progression", "Feat Slots", columns, |c| {
        c.feat_slot_count.to_string()
    });
    push_row(&mut rows, "Progression", "Feat Cadence", columns, |c| {
        c.feat_cadence.clone()
    });
    push_row(
        &mut rows,
        "Progression",
        "BAB / Save Aggregation",
        columns,
        |c| c.aggregation_model.clone(),
    );
    push_row(
        &mut rows,
        "Progression",
        "Favored Class Bonus",
        columns,
        |c| c.fcb_summary.clone().unwrap_or_else(|| "—".to_string()),
    );

    push_row(&mut rows, "Creature Body", "Creature Type", columns, |c| {
        c.creature_type_summary.clone()
    });
    push_row(&mut rows, "Creature Body", "Nonabilities", columns, |c| {
        if c.nonabilities.is_empty() {
            "—".to_string()
        } else {
            c.nonabilities.join(", ")
        }
    });
    push_row(
        &mut rows,
        "Creature Body",
        "Template Cost Model",
        columns,
        |c| c.template_cost_model.clone(),
    );

    push_row(&mut rows, "Skills & Gear", "Skill Cut", columns, |c| {
        format!("{} ({} skills)", c.skill_cut_id, c.projected_skill_count)
    });
    push_row(
        &mut rows,
        "Skills & Gear",
        "Multi-Modal Weapons",
        columns,
        |c| {
            if c.weapon_modes.is_empty() {
                "—".to_string()
            } else {
                c.weapon_modes.join(" | ")
            }
        },
    );

    push_row(&mut rows, "Rules Axes", "Concentration", columns, |c| {
        c.concentration_model.clone()
    });
    push_row(&mut rows, "Rules Axes", "DR Closure", columns, |c| {
        c.dr_closure_model.clone()
    });
    push_row(&mut rows, "Rules Axes", "Die Size Chart", columns, |c| {
        c.die_size_chart.clone()
    });

    rows
}

fn push_row(
    rows: &mut Vec<LensDiffRow>,
    category: &str,
    metric: &str,
    columns: &[LensDiffColumn],
    extract: impl Fn(&LensDiffColumn) -> String,
) {
    let values: Vec<String> = columns.iter().map(extract).collect();
    let changed = values_differ(&values);
    rows.push(LensDiffRow {
        metric: metric.to_string(),
        category: category.to_string(),
        values,
        changed,
    });
}

fn build_skill_rows(columns: &[LensDiffColumn]) -> Vec<LensDiffRow> {
    let mut all_skills = BTreeSet::new();
    for col in columns {
        for name in col.projected_skills.keys() {
            all_skills.insert(name.clone());
        }
    }

    let mut rows = Vec::with_capacity(all_skills.len());
    for skill_name in all_skills {
        let values: Vec<String> = columns
            .iter()
            .map(|col| {
                col.projected_skills
                    .get(&skill_name)
                    .map_or_else(|| "—".to_string(), |&v| format_signed(v))
            })
            .collect();
        let changed = values_differ(&values);
        rows.push(LensDiffRow {
            metric: skill_name,
            category: "Skills".to_string(),
            values,
            changed,
        });
    }
    rows
}

fn values_differ(values: &[String]) -> bool {
    let Some(first) = values.first() else {
        return false;
    };
    values.iter().skip(1).any(|other| other != first)
}

fn format_signed(value: i32) -> String {
    if value >= 0 {
        format!("+{value}")
    } else {
        format!("{value}")
    }
}

const fn feat_cadence_label(cadence: FeatCadence) -> &'static str {
    match cadence {
        FeatCadence::Every3Levels => "Every 3 levels (1, 3, 6, ...)",
        FeatCadence::Every2Levels => "Odd levels (1, 3, 5, ...)",
    }
}

const fn aggregation_label(agg: AggLens) -> &'static str {
    match agg {
        AggLens::TabularPerClass => "Tabular per-class",
        AggLens::FractionalUnified => "Fractional unified",
        AggLens::GestaltFrameMax => "Gestalt frame max",
    }
}

const fn concentration_label(conc: ConcentrationLens) -> &'static str {
    match conc {
        ConcentrationLens::SkillOnDemand => "Skill check (CON)",
        ConcentrationLens::CasterCheck => "Caster Level + Stat",
    }
}

const fn dr_closure_label(dr: DrClosureLens) -> &'static str {
    match dr {
        DrClosureLens::Dnd35Strict => "3.5e Strict (+1 magic / +6 epic)",
        DrClosureLens::Pf1EnhancementClosure => "PF1 Enhancement (+3/+4/+5 closure)",
    }
}

const fn die_size_chart_label(chart: DieSizeChart) -> &'static str {
    match chart {
        DieSizeChart::Dnd35Dmg => "3.5e DMG Table",
        DieSizeChart::Pf1Unified2015 => "PF1 2015 FAQ Chart",
    }
}

/// Also expose crit stacking label helper for callers inspecting raw axes.
pub const fn crit_stack_label(crit: CritStackLens) -> &'static str {
    match crit {
        CritStackLens::NonStacking => "Non-stacking",
        CritStackLens::AdditiveD20Mult => "Additive d20 multiplier",
    }
}
