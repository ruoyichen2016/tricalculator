//! Martial advancement and bounded action replay. No final attack count is accepted as input.
pub use crate::combat::{
    active_evil_eye_penalty, apply_condition_suppression, apply_mark_of_justice,
    apply_pf1_smite_evil, apply_witch_hex, build_pf1_smite_evil_mechanism, cackle_extend_hexes,
    effective_attack_condition_penalty, effective_condition_active,
    effective_negative_level_penalty, evaluate_smite_combat_bonus, parse_dr_rule_formula,
    pf1_smite_evil_daily_uses, physical_reduction_to_dr_rule, pre_roll_pool_for_actor,
    resolve_physical_damage_six_stage, resolve_weapon_and_precision_six_stage,
    weapon_traits_to_bypass_atoms, CackleOutcome, ConditionSuppressionPreset, DrEditionClosure,
    EffectiveSizeSnapshot, EvilEyeFacet, MarkOfJusticeOutcome, MarkOfJusticeRequest,
    Pf1SmiteEvilOutcome, Pf1SmiteEvilRequest, PolymorphSizeTracker, SizeEffectKind,
    SmiteCombatEvaluation, TimedSizeEffect, WeaponPrecisionPipelineRequest, WitchHexKind,
    WitchHexOutcome, WitchHexRequest,
};
pub use crate::swashbuckler::{
    evaluate_flying_blade_throw, resolve_opportune_parry_and_riposte, FlyingBladeThrowEvaluation,
    FlyingBladeThrowRequest, OpportuneParryRequest, OpportuneParryResolution,
    POOL_SWASHBUCKLER_PANACHE,
};
pub use crate::warlock_blast::{
    apply_blast_essence_condition_to_ledger, resolve_eldritch_blast_six_stage,
    start_eldritch_blast_vm, warlock_blast_damage_kind, WarlockBlastPipelineRequest,
    WarlockBlastVmRequest,
};
pub use crate::weapon_finesse::{
    evaluate_two_hand_power_attack, weapon_spec_from_equipment, TwoHandPowerEvaluation,
};
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::actions::{ActionCost, TurnBudget};
use pcgen_core::martial::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Default, Serialize)]
pub struct TrainingAudit {
    pub tracks: BTreeMap<String, Track>,
    pub errors: Vec<String>,
}
#[derive(Debug, Default, Serialize)]
pub struct Track {
    pub initiator_level: u32,
    pub known_capacity: u32,
    pub readied_capacity: u32,
    pub stance_capacity: u32,
    pub granted: u32,
    pub known: BTreeSet<String>,
    pub stances: BTreeSet<String>,
}
fn find_maneuver<'a>(pack: &'a pcgen_core::CompiledRulePack, name: &str) -> Option<&'a Maneuver> {
    pack.maneuvers.get(name).or_else(|| {
        pack.maneuvers
            .iter()
            .find(|(k, m)| k.eq_ignore_ascii_case(name) || m.name.eq_ignore_ascii_case(name))
            .map(|(_, m)| m)
    })
}
fn levels(d: &CharacterDraft, through: u32) -> BTreeMap<String, u32> {
    let mut result = BTreeMap::new();
    for frame in d
        .advancement
        .iter()
        .filter(|f| f.character_level <= through)
    {
        for lane in &frame.lanes {
            result.insert(lane.class_id.clone(), lane.class_level);
        }
    }
    result
}
impl Engine {
    fn martial_class(&self, name: &str) -> Option<&MartialClass> {
        self.class_magic(name)?.martial.as_ref()
    }
    pub fn initiator_level(
        &self,
        d: &CharacterDraft,
        track: &str,
        through: u32,
    ) -> EngineResult<u32> {
        let ls = levels(d, through);
        let own = *ls
            .get(track)
            .ok_or_else(|| EngineError::rule_failure("Initiator track has not been acquired"))?;
        if self.martial_class(track).is_none_or(|m| m.prestige) {
            return Err(EngineError::invalid_input("Select a base martial class"));
        }
        let prestige: u32 = ls
            .iter()
            .filter(|(c, _)| self.martial_class(c).is_some_and(|m| m.prestige))
            .map(|(_, n)| n)
            .sum();
        let total: u32 = ls.values().sum();
        if d.is_gestalt() {
            return Err(EngineError::needs_ruling(
                "Martial initiator levels require an explicit gestalt ruling",
            ));
        }
        Ok(own + prestige + (total - own - prestige) / 2)
    }

    fn apply_martial_acquisition(
        &self,
        d: &CharacterDraft,
        a: &ManeuverAcquisition,
        out: &mut TrainingAudit,
        taken: &mut BTreeMap<(u32, String, bool), u32>,
        swaps: &mut BTreeSet<(u32, String)>,
    ) -> EngineResult<()> {
        let frame = d
            .advancement
            .iter()
            .find(|f| f.character_level == a.character_level)
            .ok_or_else(|| EngineError::missing_evidence("No acquisition frame"))?;
        let lane = frame
            .lanes
            .iter()
            .find(|l| l.class_id == a.source_class)
            .ok_or_else(|| {
                EngineError::rule_failure("Acquisition source did not advance at this level")
            })?;
        let rule = self
            .martial_class(&a.source_class)
            .ok_or_else(|| EngineError::rule_failure("Source cannot grant maneuvers"))?;
        let row = rule
            .at_level(lane.class_level)
            .ok_or_else(|| EngineError::rule_data("Missing martial class row"))?;
        let m = find_maneuver(self.pack(), &a.maneuver)
            .ok_or_else(|| EngineError::invalid_input("Unknown maneuver"))?;
        if !rule.disciplines.contains(&m.discipline) {
            return Err(EngineError::rule_failure(
                "Discipline not offered by acquisition source",
            ));
        }
        if !rule.prestige && a.track != a.source_class {
            return Err(EngineError::rule_failure(
                "Base class grants cannot be assigned to another class",
            ));
        }
        let il = self.initiator_level(d, &a.track, a.character_level)?;
        if m.level > il.div_ceil(2) {
            return Err(EngineError::rule_failure(format!(
                "Maneuver level {} needs IL {}; current IL {il}",
                m.level,
                2 * m.level - 1
            )));
        }
        if !rule.prestige && lane.class_level == 1 && m.stance && m.level != 1 {
            return Err(EngineError::rule_failure(
                "First base-class stance must be level 1",
            ));
        }
        let count = out
            .tracks
            .values()
            .flat_map(|t| t.known.iter().chain(&t.stances))
            .collect::<BTreeSet<_>>()
            .iter()
            .filter(|n| find_maneuver(self.pack(), n).is_some_and(|p| p.discipline == m.discipline))
            .count();
        if count < m.prerequisite_count as usize {
            return Err(EngineError::rule_failure(format!(
                "Requires {} prior {} maneuvers/stances",
                m.prerequisite_count, m.discipline
            )));
        }
        let t = out
            .tracks
            .get_mut(&a.track)
            .ok_or_else(|| EngineError::invalid_input("Unknown receiving track"))?;
        if t.known.contains(&a.maneuver) || t.stances.contains(&a.maneuver) {
            return Err(EngineError::rule_failure(
                "Duplicate acquisition in this track",
            ));
        }
        if let Some(old) = &a.replaces {
            if rule.prestige
                || m.stance
                || lane.class_level < 4
                || lane.class_level % 2 != 0
                || !t.known.contains(old)
                || !swaps.insert((a.character_level, a.track.clone()))
            {
                return Err(EngineError::rule_failure("Illegal maneuver exchange"));
            }
            t.known.remove(old);
        } else {
            let prior = rule.at_level(lane.class_level - 1);
            let award = if m.stance { row.stances } else { row.known }
                - if rule.prestige {
                    0
                } else {
                    prior.map_or(0, |p| if m.stance { p.stances } else { p.known })
                };
            let used = taken
                .entry((a.character_level, a.source_class.clone(), m.stance))
                .or_default();
            if *used >= award {
                return Err(EngineError::rule_failure(
                    "No remaining acquisition award at this level",
                ));
            }
            *used += 1;
            if rule.prestige {
                if m.stance {
                    t.stance_capacity += 1;
                } else {
                    t.known_capacity += 1;
                }
            }
        }
        if m.stance {
            t.stances.insert(a.maneuver.clone());
        } else {
            t.known.insert(a.maneuver.clone());
        }
        Ok(())
    }

    pub fn martial_training(&self, d: &CharacterDraft) -> TrainingAudit {
        let mut out = TrainingAudit::default();
        let ls = levels(d, d.total_level());
        for (c, n) in &ls {
            if let Some(m) = self.martial_class(c).filter(|m| !m.prestige) {
                if let Some(row) = m.at_level(*n) {
                    out.tracks.insert(
                        c.clone(),
                        Track {
                            initiator_level: self
                                .initiator_level(d, c, d.total_level())
                                .unwrap_or(0),
                            known_capacity: row.known,
                            readied_capacity: row.readied,
                            stance_capacity: row.stances,
                            granted: row.granted,
                            ..Default::default()
                        },
                    );
                } else {
                    out.errors
                        .push(format!("{c}: class level {n} has no progression"));
                }
            }
        }
        if d.is_gestalt() && !out.tracks.is_empty() {
            out.errors
                .push("Martial gestalt advancement needs an explicit ruling".into());
        }
        let mut taken: BTreeMap<(u32, String, bool), u32> = BTreeMap::new();
        let mut swaps = BTreeSet::new();
        let mut rows = d
            .martial_training
            .acquisitions
            .iter()
            .enumerate()
            .collect::<Vec<_>>();
        rows.sort_by_key(|(i, a)| (a.character_level, *i));
        for (_, a) in rows {
            if let Err(e) = self.apply_martial_acquisition(d, a, &mut out, &mut taken, &mut swaps) {
                out.errors.push(format!(
                    "Level {} / {}: {}",
                    a.character_level,
                    a.maneuver,
                    e.message()
                ));
            }
        }
        for (level, track) in &d.martial_training.readied_advances {
            let valid = d
                .advancement
                .iter()
                .find(|f| f.character_level == *level)
                .is_some_and(|f| {
                    f.lanes.iter().any(|l| {
                        self.martial_class(&l.class_id)
                            .filter(|m| m.prestige)
                            .and_then(|m| m.at_level(l.class_level))
                            .is_some_and(|r| r.readied == 1)
                    })
                });
            if valid {
                if let Some(t) = out.tracks.get_mut(track) {
                    t.readied_capacity += 1;
                    if track == "Crusader" {
                        t.granted += 1;
                    }
                    continue;
                }
            }
            out.errors.push(format!(
                "Level {level}: invalid additional readied maneuver assignment"
            ));
        }
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum MartialAction {
    Impetus,
    Recovery { track: String, maneuver: String },
    Initiate { track: String, maneuver: String },
    Belt { charges: u32 },
    FullAttack,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TurnPlan {
    pub readied: BTreeMap<String, BTreeSet<String>>,
    pub granted: BTreeSet<String>,
    pub stance: String,
    pub actions: Vec<MartialAction>,
    pub nightstick: bool,
    pub haste: bool,
    pub denied_dex: bool,
    pub flanking: bool,
    pub precision_immune: bool,
    pub fire_resistance: u32,
    pub fire_immune: bool,
    pub deadly_precision_mic: bool,
    pub weapon_enhancement: u32,
    pub teleport_destination_clear: bool,
    pub teleport_distance_feet: u32,
    pub destination_visible: bool,
    pub destination_line_of_effect: bool,
    pub target_visible_before: bool,
    pub target_in_reach_after: bool,
    /// Empty means the ordinary supernatural standard-action rule.
    pub free_impetus_ruling: Option<String>,
}
#[derive(Debug, Default, Serialize)]
pub struct TurnReplay {
    pub errors: Vec<String>,
    pub log: Vec<String>,
    pub turning_remaining: u32,
    pub full_attacks: u32,
    pub main_attacks: u32,
    pub off_attacks: u32,
    pub conditional: bool,
    pub main_attack_bonuses: Vec<i32>,
    pub off_attack_bonuses: Vec<i32>,
    pub hit_damage_min: u64,
    pub hit_damage_max: u64,
    pub all_hit_average: Option<f64>,
    pub damage_notes: Vec<String>,
}
struct MartialReplayCtx<'a> {
    d: &'a CharacterDraft,
    p: &'a TurnPlan,
    ls: &'a BTreeMap<String, u32>,
    audit: &'a TrainingAudit,
    active_abilities: &'a [String],
    budget: TurnBudget,
    belt: u32,
    inferno_level: u32,
    expended: BTreeSet<(String, String)>,
    granted: BTreeSet<String>,
    rkv: u32,
    main: u32,
    off: u32,
    expected: f64,
    out: TurnReplay,
}

fn has_martial_ability(d: &CharacterDraft, active_abilities: &[String], name: &str) -> bool {
    d.abilities
        .iter()
        .any(|(_, n)| n.eq_ignore_ascii_case(name))
        || active_abilities
            .iter()
            .any(|id| id == &name.to_ascii_lowercase().replace(' ', "_"))
}

fn validate_martial_turn_plan(
    d: &CharacterDraft,
    p: &TurnPlan,
    ls: &BTreeMap<String, u32>,
    audit: &TrainingAudit,
    out: &mut TurnReplay,
) {
    let cha = (d.stats.get("CHA").copied().unwrap_or(10) - 10).div_euclid(2);
    let extra = d
        .abilities
        .iter()
        .filter(|(_, n)| n.eq_ignore_ascii_case("Extra Turning"))
        .count() as i32;
    let domain = u32::from(d.domains.iter().any(|n| n.eq_ignore_ascii_case("Undeath")));
    let total = if ls.get("Cleric").copied().unwrap_or(0) > 0 {
        (3 + cha + 4 * extra).max(0) as u32 + 4 * domain + if p.nightstick { 4 } else { 0 }
    } else {
        0
    };
    out.turning_remaining = total.saturating_sub(d.class_play.scene.resources.turning_spent);
    if d.class_play.scene.resources.turning_spent > total {
        out.errors
            .push("Spent turning attempts exceed daily capacity".into());
    }
    for (track, names) in &p.readied {
        match audit.tracks.get(track) {
            Some(t) if names.len() <= t.readied_capacity as usize && names.is_subset(&t.known) => {}
            _ => out
                .errors
                .push(format!("{track}: invalid readied selection")),
        }
    }
    if let Some(t) = audit.tracks.get("Crusader") {
        if p.granted.len() != t.granted as usize
            || !p
                .granted
                .is_subset(p.readied.get("Crusader").unwrap_or(&BTreeSet::new()))
        {
            out.errors.push(
                "Crusader requires a supplied random granted subset of the correct size".into(),
            );
        }
    } else if !p.granted.is_empty() {
        out.errors.push("No Crusader track grants maneuvers".into());
    }
    if !audit.tracks.values().any(|t| t.stances.contains(&p.stance)) {
        out.errors.push("Starting stance is not known".into());
    }
    out.conditional = p
        .free_impetus_ruling
        .as_ref()
        .is_some_and(|s| !s.trim().is_empty());
    if p.free_impetus_ruling
        .as_ref()
        .is_some_and(|s| s.trim().is_empty())
    {
        out.errors
            .push("A free-action Impetus ruling needs a reason".into());
    }
    if p.weapon_enhancement > 5 {
        out.errors
            .push("Non-epic weapon enhancement must be at most +5".into());
    }
    if p.actions.len() > 256 {
        out.errors.push("Turn plan exceeds 256 actions".into());
    }
}

fn execute_martial_initiate(
    engine: &Engine,
    ctx: &mut MartialReplayCtx<'_>,
    track: &str,
    maneuver: &str,
) -> EngineResult<u32> {
    let m = find_maneuver(engine.pack(), maneuver)
        .ok_or_else(|| EngineError::invalid_input("Unknown maneuver"))?;
    if !ctx
        .p
        .readied
        .get(track)
        .is_some_and(|s| s.contains(maneuver))
        || ctx
            .expended
            .contains(&(track.to_string(), maneuver.to_string()))
    {
        return Err(EngineError::rule_failure(
            "Maneuver is not ready or is already expended",
        ));
    }
    if track == "Crusader" && !ctx.granted.contains(maneuver) {
        return Err(EngineError::rule_failure("Crusader maneuver is withheld"));
    }
    let cost = if m.action.contains("swift") {
        ActionCost::Swift
    } else if m.action.contains("standard") {
        ActionCost::Standard
    } else if m.action.contains("move") {
        ActionCost::Move
    } else {
        return Err(EngineError::not_implemented(
            "This maneuver action is not supported by the turn replay",
        ));
    };
    if !ctx.budget.available(cost) {
        return Err(EngineError::rule_failure(format!(
            "No {} available",
            m.action
        )));
    }
    if m.teleportation && !["Shadow Jaunt", "Shadow Stride", "Shadow Blink"].contains(&maneuver) {
        return Err(EngineError::not_implemented(
            "Teleport effect requires its own resolver",
        ));
    }
    if m.teleportation && ctx.p.teleport_distance_feet > 50 {
        return Err(EngineError::rule_failure(
            "Shadow teleport range is 50 feet",
        ));
    }
    if !m.teleportation && maneuver != "Inferno Blade" {
        return Err(EngineError::not_implemented(
            "Turn replay supports teleport maneuvers and Inferno Blade; other effects need their own resolver",
        ));
    }
    if m.teleportation && (!ctx.p.destination_visible || !ctx.p.destination_line_of_effect) {
        return Err(EngineError::rule_failure(
            "Teleport destination requires line of sight and line of effect",
        ));
    }
    if maneuver == "Inferno Blade" {
        ctx.inferno_level = ctx
            .audit
            .tracks
            .get(track)
            .ok_or_else(|| EngineError::invalid_input("Unknown Inferno Blade track"))?
            .initiator_level;
    }
    ctx.budget.spend(cost).map_err(EngineError::from_legacy)?;
    ctx.expended
        .insert((track.to_string(), maneuver.to_string()));
    if m.teleportation
        && ctx.p.teleport_destination_clear
        && ctx.p.target_visible_before
        && ctx.p.target_in_reach_after
        && ctx.ls.get("Crinti Shadow Marauder").copied().unwrap_or(0) >= 5
    {
        Ok(1)
    } else {
        Ok(0)
    }
}

fn execute_martial_action(
    engine: &Engine,
    ctx: &mut MartialReplayCtx<'_>,
    index: usize,
    action: &MartialAction,
) -> EngineResult<u32> {
    match action {
        MartialAction::Impetus => {
            if ctx.rkv < 7 {
                return Err(EngineError::rule_failure("Divine Impetus requires RKV 7"));
            }
            if ctx.out.turning_remaining == 0 {
                return Err(EngineError::rule_failure("No turning attempts remain"));
            }
            if !ctx.out.conditional {
                if !ctx.budget.available(ActionCost::Standard) {
                    return Err(EngineError::needs_ruling(
                        "Divine Impetus requires a standard action; free activation is a house ruling",
                    ));
                }
                ctx.budget
                    .spend(ActionCost::Standard)
                    .map_err(EngineError::from_legacy)?;
            }
            ctx.out.turning_remaining -= 1;
            ctx.budget
                .grant(ActionCost::Swift)
                .map_err(EngineError::from_legacy)?;
            Ok(0)
        }
        MartialAction::Recovery { track, maneuver } => {
            if ctx.rkv < 2 {
                return Err(EngineError::rule_failure("Divine Recovery requires RKV 2"));
            }
            if !ctx.budget.available(ActionCost::Swift) || ctx.out.turning_remaining == 0 {
                return Err(EngineError::rule_failure(
                    "Recovery needs one swift action and one turning attempt",
                ));
            }
            if !ctx.expended.remove(&(track.clone(), maneuver.clone())) {
                return Err(EngineError::rule_failure(
                    "Maneuver is not expended in this track",
                ));
            }
            ctx.budget
                .spend(ActionCost::Swift)
                .map_err(EngineError::from_legacy)?;
            ctx.out.turning_remaining -= 1;
            if track == "Crusader" {
                ctx.granted.insert(maneuver.clone());
            }
            Ok(0)
        }
        MartialAction::Belt { charges } => {
            if !(1..=3).contains(charges)
                || *charges > ctx.belt
                || !ctx.budget.available(ActionCost::Swift)
            {
                return Err(EngineError::rule_failure(
                    "Belt requires a swift action and sufficient charges (1-3)",
                ));
            }
            if *charges == 3
                && !matches!(
                    ctx.p.actions.get(index + 1),
                    Some(MartialAction::FullAttack)
                )
            {
                return Err(EngineError::rule_failure(
                    "Belt full-round award must be used immediately",
                ));
            }
            ctx.budget
                .spend(ActionCost::Swift)
                .map_err(EngineError::from_legacy)?;
            ctx.belt -= charges;
            match charges {
                1 => ctx
                    .budget
                    .grant(ActionCost::Move)
                    .map_err(EngineError::from_legacy)?,
                2 => ctx
                    .budget
                    .grant(ActionCost::Standard)
                    .map_err(EngineError::from_legacy)?,
                _ => ctx
                    .budget
                    .grant(ActionCost::FullRound)
                    .map_err(EngineError::from_legacy)?,
            }
            Ok(0)
        }
        MartialAction::FullAttack => {
            ctx.budget
                .spend(ActionCost::FullRound)
                .map_err(EngineError::from_legacy)?;
            Ok(1)
        }
        MartialAction::Initiate { track, maneuver } => {
            execute_martial_initiate(engine, ctx, track, maneuver)
        }
    }
}

fn accumulate_martial_damage(engine: &Engine, ctx: &mut MartialReplayCtx<'_>, full_attacks: u32) {
    let str_mod = (ctx.d.stats.get("STR").copied().unwrap_or(10) - 10).div_euclid(2);
    let dex_mod = (ctx.d.stats.get("DEX").copied().unwrap_or(10) - 10).div_euclid(2);
    let shadow =
        find_maneuver(engine.pack(), &ctx.p.stance).is_some_and(|s| s.discipline == "Shadow Hand");
    let sneak = ctx.p.stance == "Assassin's Stance"
        && (ctx.p.denied_dex || ctx.p.flanking)
        && !ctx.p.precision_immune;
    let sudden = ctx.p.denied_dex
        && !ctx.p.precision_immune
        && ctx.ls.get("Crinti Shadow Marauder").copied().unwrap_or(0) >= 2;
    let dice = 1
        + if sneak { 2 } else { 0 }
        + if sudden {
            ctx.ls["Crinti Shadow Marauder"] / 2
        } else {
            0
        }
        + if ctx.p.deadly_precision_mic {
            u32::from(sneak || sudden)
        } else if sneak {
            2
        } else {
            0
        };
    let common = ctx.p.weapon_enhancement as i32
        + if shadow && has_martial_ability(ctx.d, ctx.active_abilities, "Shadow Blade") {
            dex_mod
        } else {
            0
        }
        + if sneak && has_martial_ability(ctx.d, ctx.active_abilities, "Craven") {
            ctx.d.total_level() as i32
        } else {
            0
        };
    let inferno_level = ctx.inferno_level;
    let fire_resistance = ctx.p.fire_resistance;
    let fire = if inferno_level == 0 || ctx.p.fire_immune {
        (0, 0, 0.0)
    } else {
        let min = (3 + inferno_level).saturating_sub(fire_resistance);
        let max = (18 + inferno_level).saturating_sub(fire_resistance);
        let mean = (1..=6)
            .flat_map(|a| {
                (1..=6).flat_map(move |b| {
                    (1..=6).map(move |c| {
                        (a + b + c + inferno_level).saturating_sub(fire_resistance) as f64
                    })
                })
            })
            .sum::<f64>()
            / 216.0;
        (min, max, mean)
    };
    for (count, strength) in [
        (full_attacks * (ctx.main + u32::from(ctx.p.haste)), str_mod),
        (
            full_attacks * ctx.off,
            if str_mod > 0 { str_mod / 2 } else { str_mod },
        ),
    ] {
        let flat = common + strength;
        ctx.out.hit_damage_min +=
            count as u64 * (dice as i32 + flat).max(1) as u64 + count as u64 * fire.0 as u64;
        ctx.out.hit_damage_max +=
            count as u64 * (6 * dice as i32 + flat).max(1) as u64 + count as u64 * fire.1 as u64;
        ctx.expected += count as f64 * (3.5 * dice as f64 + flat as f64 + fire.2);
    }
}

impl Engine {
    pub fn replay_martial_turn(&self, d: &CharacterDraft, p: &TurnPlan) -> TurnReplay {
        let audit = self.martial_training(d);
        let mut out = TurnReplay {
            errors: audit.errors.clone(),
            ..Default::default()
        };
        let ls = levels(d, d.total_level());
        let active_abilities = self.evaluate(d).active_abilities;
        validate_martial_turn_plan(d, p, &ls, &audit, &mut out);
        if !out.errors.is_empty() {
            return out;
        }
        let bab: i32 = ls
            .iter()
            .map(|(c, n)| self.pack().progressions.get(c).map_or(0, |r| r.bab(*n)))
            .sum();
        let main = if bab > 0 {
            ((bab - 1) / 5 + 1).min(4) as u32
        } else {
            1
        };
        let off = if has_martial_ability(d, &active_abilities, "Greater Two-Weapon Fighting")
            && bab >= 11
        {
            3
        } else if has_martial_ability(d, &active_abilities, "Improved Two-Weapon Fighting")
            && bab >= 6
        {
            2
        } else if has_martial_ability(d, &active_abilities, "Two-Weapon Fighting") {
            1
        } else {
            0
        };
        let dex = (d.stats.get("DEX").copied().unwrap_or(10) - 10).div_euclid(2);
        let strength = (d.stats.get("STR").copied().unwrap_or(10) - 10).div_euclid(2);
        let shadow_stance =
            find_maneuver(self.pack(), &p.stance).is_some_and(|s| s.discipline == "Shadow Hand");
        let discipline = if shadow_stance {
            3
        } else if audit.tracks.values().any(|t| {
            t.known.iter().any(|n| {
                find_maneuver(self.pack(), n).is_some_and(|m| m.discipline == "Shadow Hand")
            })
        }) {
            1
        } else {
            0
        };
        let attack =
            bab + if has_martial_ability(d, &active_abilities, "Weapon Finesse") {
                dex
            } else {
                strength
            } + p.weapon_enhancement as i32
                + discipline
                + i32::from(has_martial_ability(
                    d,
                    &active_abilities,
                    "Weapon Focus (Short Sword)",
                ))
                + i32::from(p.haste)
                - if off > 0 { 2 } else { 0 };
        out.main_attack_bonuses = (0..main).map(|i| attack - 5 * i as i32).collect();
        if p.haste {
            out.main_attack_bonuses.insert(0, attack);
        }
        out.off_attack_bonuses = (0..off).map(|i| attack - 5 * i as i32).collect();
        let mut ctx = MartialReplayCtx {
            d,
            p,
            ls: &ls,
            audit: &audit,
            active_abilities: &active_abilities,
            budget: TurnBudget::default(),
            belt: 3,
            inferno_level: 0,
            expended: BTreeSet::new(),
            granted: p.granted.clone(),
            rkv: ls.get("Ruby Knight Vindicator").copied().unwrap_or(0),
            main,
            off,
            expected: 0.0,
            out,
        };
        for (i, a) in p.actions.iter().enumerate() {
            match execute_martial_action(self, &mut ctx, i, a) {
                Ok(n) => {
                    ctx.out.full_attacks += n;
                    ctx.out.main_attacks += n * (main + u32::from(p.haste));
                    ctx.out.off_attacks += n * off;
                    if n > 0 {
                        accumulate_martial_damage(self, &mut ctx, n);
                    }
                    ctx.out.log.push(format!(
                        "{}: {:?}; full attacks +{n}; turn attempts {}",
                        i + 1,
                        a,
                        ctx.out.turning_remaining
                    ));
                }
                Err(e) => {
                    ctx.out
                        .errors
                        .push(format!("Action {}: {}", i + 1, e.message()));
                    break;
                }
            }
        }
        if ctx.out.errors.is_empty() {
            ctx.out.all_hit_average = Some(ctx.expected);
        }
        ctx.out.damage_notes.push("Every attack assumed to hit; no criticals or physical DR. Precision assumes visible, reachable vitals. Teleportation does not itself deny Dexterity. Gear: two +5 martial-discipline short swords.".into());
        ctx.out
    }
}
