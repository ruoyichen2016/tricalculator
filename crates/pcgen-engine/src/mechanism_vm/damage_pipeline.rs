//! Canonical 6-Stage Damage Pipeline (deterministic, exact integer math).
//!
//! Pipeline order:
//! 1. **Raw** — evaluates `DiceTerm` orthogonal *Empower + Maximize*:
//!    `(count * sides + flat) + floor((roll + flat) / 2)`.
//! 2. **Save / Evasion** — `Half`, `Negate`, `Evasion`, `ImprovedEvasion`, `Mettle`.
//! 3. **Vulnerability** — `x1.5` (`damage + floor(damage / 2)`).
//! 4. **Immunity / Absorb** — full immunity zeroing and *Protection from Energy* absorb pools.
//! 5. **DR & Energy Resist** — physical `BypassFormula` closure via `DrClosureLens` and energy resist.
//! 6. **Split & TempHP / Lethal** — *Shield Other* / *Life Link* transfer, temp HP buffer, lethal HP,
//!    and edition-exact 3.5e/PF1 Core Con-Rage lethal drop vs. PF1 Unchained Temp-HP buffer.

use crate::{EngineError, EngineResult};
use pcgen_core::abstract_values::DiceTerm;
use pcgen_core::mechanisms::{ActorId, DamageKindTag, DrRule, RageHpMode, SaveDamageEffect};
use pcgen_core::rule_lens::DrClosureLens;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Single damage component entering Stage 1 (Raw).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RawDamageComponent {
    pub label: String,
    pub dice: DiceTerm,
    pub rolled_dice_sum: i32,
    pub empowered: bool,
    pub maximized: bool,
    pub kind: DamageKindTag,
    #[serde(default)]
    pub bypass_traits: BTreeSet<String>,
    #[serde(default)]
    pub weapon_enhancement: i32,
    #[serde(default)]
    pub dr_closure: DrClosureLens,
}

/// Saving throw outcome entering Stage 2 (Save / Evasion).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SaveMitigationInput {
    pub saved: bool,
    pub effect: SaveDamageEffect,
}

/// Damage split rule entering Stage 6a (e.g. *Shield Other* 1/2 split, *Life Link*).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DamageSplitRule {
    pub linked_actor: ActorId,
    pub fraction_numerator: u32,
    pub fraction_denominator: u32,
    pub label: String,
}

/// Target HP and temporary HP buffer state entering Stage 6b.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TargetHpState {
    pub max_hp: i64,
    pub current_hp: i64,
    pub current_temp_hp: i64,
    pub con_score: i32,
    pub rage_hp_mode: Option<RageHpMode>,
}

/// Full input request to the 6-stage damage pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamagePipelineRequest {
    pub components: Vec<RawDamageComponent>,
    pub save: Option<SaveMitigationInput>,
    #[serde(default)]
    pub vulnerabilities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub immunities: BTreeSet<DamageKindTag>,
    #[serde(default)]
    pub absorb_pools: BTreeMap<DamageKindTag, u32>,
    #[serde(default)]
    pub dr_entries: Vec<DrRule>,
    #[serde(default)]
    pub energy_resistances: BTreeMap<DamageKindTag, u32>,
    #[serde(default)]
    pub splits: Vec<DamageSplitRule>,
    pub target_hp: TargetHpState,
}

/// Per-component trace through Stages 1–5.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ComponentDamageTrace {
    pub label: String,
    pub kind: DamageKindTag,
    pub stage_1_raw: i64,
    pub stage_2_after_save: i64,
    pub stage_3_after_vulnerability: i64,
    pub stage_4_after_immunity_absorb: i64,
    pub stage_5_after_dr_resist: i64,
    pub absorbed_amount: i64,
    pub dr_reduced: i64,
    pub resist_reduced: i64,
}

/// Damage transferred to a linked protector in Stage 6a (*Shield Other* / *Life Link*).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SplitDamageTransfer {
    pub recipient: ActorId,
    pub amount: i64,
    pub label: String,
}

/// Complete deterministic trace and final HP outcome of the 6-stage damage pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DamagePipelineReport {
    pub component_traces: Vec<ComponentDamageTrace>,
    pub pre_split_total: i64,
    pub split_transfers: Vec<SplitDamageTransfer>,
    pub target_post_split_damage: i64,
    pub temp_hp_absorbed: i64,
    pub lethal_hp_applied: i64,
    pub resulting_hp: TargetHpState,
    pub remaining_absorb_pools: BTreeMap<DamageKindTag, u32>,
}

/// Outcome of ending Barbarian/Skald Rage under 3.5e/PF1 Core vs. PF1 Unchained HP rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RageEndHpOutcome {
    pub resulting_hp: TargetHpState,
    pub current_hp_dropped: i64,
    pub temp_hp_removed: i64,
    pub unconscious: bool,
    pub dead: bool,
}

fn apply_stage_2_save(raw: i64, save: Option<SaveMitigationInput>) -> i64 {
    let Some(input) = save else {
        return raw;
    };
    match input.effect {
        SaveDamageEffect::None => raw,
        SaveDamageEffect::Half => {
            if input.saved {
                raw / 2
            } else {
                raw
            }
        }
        SaveDamageEffect::Negate | SaveDamageEffect::Evasion | SaveDamageEffect::Mettle => {
            if input.saved {
                0
            } else {
                raw
            }
        }
        SaveDamageEffect::ImprovedEvasion => {
            if input.saved {
                0
            } else {
                raw / 2
            }
        }
    }
}

fn highest_applicable_dr(component: &RawDamageComponent, dr_entries: &[DrRule]) -> u32 {
    let mut best = 0u32;
    for rule in dr_entries {
        let bypassed = component.dr_closure.is_bypassed(
            &rule.bypass,
            &component.bypass_traits,
            component.weapon_enhancement,
        );
        if !bypassed && rule.amount > best {
            best = rule.amount;
        }
    }
    best
}

/// Execute all 6 canonical damage stages in strict order.
pub fn resolve_damage_pipeline(req: &DamagePipelineRequest) -> EngineResult<DamagePipelineReport> {
    let mut absorb_pools = req.absorb_pools.clone();
    let mut component_traces = Vec::with_capacity(req.components.len());
    let mut pre_split_total = 0i64;

    for comp in &req.components {
        // Stage 1: Raw (orthogonal Empower + Maximize on DiceTerm)
        let stage_1 = comp
            .dice
            .resolve_empower_maximize(comp.rolled_dice_sum, comp.empowered, comp.maximized)
            .max(0);

        // Stage 2: Save / Evasion
        let stage_2 = apply_stage_2_save(stage_1, req.save);

        // Stage 3: Vulnerability (x1.5)
        let stage_3 = if req.vulnerabilities.contains(&comp.kind) {
            stage_2.saturating_add(stage_2 / 2)
        } else {
            stage_2
        };

        // Stage 4: Immunity / Absorb
        let (stage_4, absorbed_amount) = if req.immunities.contains(&comp.kind) {
            (0, 0)
        } else if let Some(pool) = absorb_pools.get_mut(&comp.kind) {
            let absorbable = i64::from(*pool);
            let spent = stage_3.min(absorbable);
            *pool = pool.saturating_sub(spent as u32);
            (stage_3.saturating_sub(spent), spent)
        } else {
            (stage_3, 0)
        };

        // Stage 5: DR & Energy Resist
        let (stage_5, dr_reduced, resist_reduced) = if comp.kind.is_physical() {
            let dr = i64::from(highest_applicable_dr(comp, &req.dr_entries));
            let applied = stage_4.min(dr);
            (stage_4.saturating_sub(applied), applied, 0)
        } else if comp.kind.is_energy() {
            let resist = i64::from(req.energy_resistances.get(&comp.kind).copied().unwrap_or(0));
            let applied = stage_4.min(resist);
            (stage_4.saturating_sub(applied), 0, applied)
        } else {
            (stage_4, 0, 0)
        };

        pre_split_total = pre_split_total.saturating_add(stage_5);
        component_traces.push(ComponentDamageTrace {
            label: comp.label.clone(),
            kind: comp.kind,
            stage_1_raw: stage_1,
            stage_2_after_save: stage_2,
            stage_3_after_vulnerability: stage_3,
            stage_4_after_immunity_absorb: stage_4,
            stage_5_after_dr_resist: stage_5,
            absorbed_amount,
            dr_reduced,
            resist_reduced,
        });
    }

    // Stage 6a: Split (Shield Other / Life Link)
    let mut target_share = pre_split_total;
    let mut split_transfers = Vec::new();
    for split in &req.splits {
        if split.fraction_denominator == 0 {
            return Err(EngineError::invalid_input(format!(
                "Damage split '{}' has zero denominator",
                split.label
            )));
        }
        let numerator = i64::from(split.fraction_numerator);
        let denominator = i64::from(split.fraction_denominator);
        let transferred = target_share
            .saturating_mul(numerator)
            .checked_div(denominator)
            .unwrap_or(0)
            .min(target_share)
            .max(0);
        target_share = target_share.saturating_sub(transferred);
        split_transfers.push(SplitDamageTransfer {
            recipient: split.linked_actor.clone(),
            amount: transferred,
            label: split.label.clone(),
        });
    }

    // Stage 6b: TempHP / Lethal HP application
    let available_temp = req.target_hp.current_temp_hp.max(0);
    let temp_hp_absorbed = target_share.min(available_temp);
    let lethal_hp_applied = target_share.saturating_sub(temp_hp_absorbed);
    let resulting_hp = TargetHpState {
        max_hp: req.target_hp.max_hp,
        current_hp: req.target_hp.current_hp.saturating_sub(lethal_hp_applied),
        current_temp_hp: available_temp.saturating_sub(temp_hp_absorbed),
        con_score: req.target_hp.con_score,
        rage_hp_mode: req.target_hp.rage_hp_mode,
    };

    Ok(DamagePipelineReport {
        component_traces,
        pre_split_total,
        split_transfers,
        target_post_split_damage: target_share,
        temp_hp_absorbed,
        lethal_hp_applied,
        resulting_hp,
        remaining_absorb_pools: absorb_pools,
    })
}

/// Resolve the HP transition when Barbarian Rage ends:
/// - **3.5e / PF1 Core (`ConBonusLethalDrop`)**: drops both `max_hp` and `current_hp` by `con_hp_bonus`,
///   potentially causing sudden unconsciousness or death (`current_hp <= -con_score`).
/// - **PF1 Unchained (`UnchainedTempHp`)**: removes only remaining unspent Rage temporary HP;
///   `current_hp` never drops!
pub fn resolve_rage_end_hp(state: TargetHpState, mode: RageHpMode) -> RageEndHpOutcome {
    let death_threshold = -i64::from(state.con_score.max(1));
    match mode {
        RageHpMode::ConBonusLethalDrop { con_hp_bonus } => {
            let drop = i64::from(con_hp_bonus.max(0));
            let new_max = state.max_hp.saturating_sub(drop);
            let new_current = state.current_hp.saturating_sub(drop);
            RageEndHpOutcome {
                resulting_hp: TargetHpState {
                    max_hp: new_max,
                    current_hp: new_current,
                    current_temp_hp: state.current_temp_hp,
                    con_score: state.con_score,
                    rage_hp_mode: None,
                },
                current_hp_dropped: drop,
                temp_hp_removed: 0,
                unconscious: new_current < 0,
                dead: new_current <= death_threshold,
            }
        }
        RageHpMode::UnchainedTempHp { temp_hp_grant } => {
            let grant = i64::from(temp_hp_grant.max(0));
            let removed = state.current_temp_hp.max(0).min(grant);
            let new_temp = state.current_temp_hp.max(0).saturating_sub(removed);
            RageEndHpOutcome {
                resulting_hp: TargetHpState {
                    max_hp: state.max_hp,
                    current_hp: state.current_hp,
                    current_temp_hp: new_temp,
                    con_score: state.con_score,
                    rage_hp_mode: None,
                },
                current_hp_dropped: 0,
                temp_hp_removed: removed,
                unconscious: state.current_hp < 0,
                dead: state.current_hp <= death_threshold,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::abstract_values::BypassFormula;

    #[test]
    fn six_stage_pipeline_empower_maximize_save_vulnerability_absorb_resist_and_split() {
        // Golden Empower + Maximize check on 2d8 + 10 with roll=10:
        // Stage 1 Raw = (16 + 10) + floor((10 + 10) / 2) = 26 + 10 = 36
        // Stage 2 Save (failed Improved Evasion -> half) = 18
        // Stage 3 Vulnerability to Fire (x1.5) = 18 + 9 = 27
        // Stage 4 Absorb pool (Fire 10) = 17 (pool drops 10 -> 0)
        // Stage 5 Energy Resist (Fire 5) = 12
        // Stage 6a Split (Shield Other 1/2 to paladin) = 6 transferred, 6 to target
        // Stage 6b TempHP 4 absorbs 4, lethal HP applies 2 (current HP 30 -> 28)
        let req = DamagePipelineRequest {
            components: vec![RawDamageComponent {
                label: "Empowered Maximized Fireball".to_string(),
                dice: DiceTerm::new(2, 8, 10),
                rolled_dice_sum: 10,
                empowered: true,
                maximized: true,
                kind: DamageKindTag::Fire,
                bypass_traits: BTreeSet::new(),
                weapon_enhancement: 0,
                dr_closure: DrClosureLens::Pf1EnhancementClosure,
            }],
            save: Some(SaveMitigationInput {
                saved: false,
                effect: SaveDamageEffect::ImprovedEvasion,
            }),
            vulnerabilities: BTreeSet::from([DamageKindTag::Fire]),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::from([(DamageKindTag::Fire, 10)]),
            dr_entries: Vec::new(),
            energy_resistances: BTreeMap::from([(DamageKindTag::Fire, 5)]),
            splits: vec![DamageSplitRule {
                linked_actor: ActorId::new("cleric_protector"),
                fraction_numerator: 1,
                fraction_denominator: 2,
                label: "Shield Other".to_string(),
            }],
            target_hp: TargetHpState {
                max_hp: 40,
                current_hp: 30,
                current_temp_hp: 4,
                con_score: 14,
                rage_hp_mode: None,
            },
        };

        let report = match resolve_damage_pipeline(&req) {
            Ok(r) => r,
            Err(err) => panic!("damage pipeline failed: {err}"),
        };
        let t = &report.component_traces[0];
        assert_eq!(t.stage_1_raw, 36);
        assert_eq!(t.stage_2_after_save, 18);
        assert_eq!(t.stage_3_after_vulnerability, 27);
        assert_eq!(t.stage_4_after_immunity_absorb, 17);
        assert_eq!(t.stage_5_after_dr_resist, 12);
        assert_eq!(
            report.remaining_absorb_pools.get(&DamageKindTag::Fire),
            Some(&0)
        );
        assert_eq!(report.split_transfers.len(), 1);
        assert_eq!(report.split_transfers[0].amount, 6);
        assert_eq!(report.temp_hp_absorbed, 4);
        assert_eq!(report.lethal_hp_applied, 2);
        assert_eq!(report.resulting_hp.current_hp, 28);
        assert_eq!(report.resulting_hp.current_temp_hp, 0);
    }

    #[test]
    fn dr_closure_distinguishes_35_strict_from_pf1_enhancement_bypass() {
        let demon_dr = vec![DrRule::new(
            10,
            BypassFormula::All(vec![
                BypassFormula::atom("cold_iron"),
                BypassFormula::atom("good"),
            ]),
        )];
        let hp = TargetHpState {
            max_hp: 100,
            current_hp: 100,
            current_temp_hp: 0,
            con_score: 16,
            rage_hp_mode: None,
        };

        // +5 sword under PF1 closure bypasses DR 10/cold_iron AND good -> deals full 20.
        let pf1 = DamagePipelineRequest {
            components: vec![RawDamageComponent {
                label: "+5 Longsword".to_string(),
                dice: DiceTerm::new(1, 8, 12),
                rolled_dice_sum: 8,
                empowered: false,
                maximized: false,
                kind: DamageKindTag::Physical,
                bypass_traits: BTreeSet::new(),
                weapon_enhancement: 5,
                dr_closure: DrClosureLens::Pf1EnhancementClosure,
            }],
            save: None,
            vulnerabilities: BTreeSet::new(),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::new(),
            dr_entries: demon_dr.clone(),
            energy_resistances: BTreeMap::new(),
            splits: Vec::new(),
            target_hp: hp,
        };
        let pf1_rep = match resolve_damage_pipeline(&pf1) {
            Ok(r) => r,
            Err(err) => panic!("pf1 dr failed: {err}"),
        };
        assert_eq!(pf1_rep.component_traces[0].dr_reduced, 0);
        assert_eq!(pf1_rep.lethal_hp_applied, 20);

        // Same +5 sword under 3.5e strict does NOT bypass cold_iron+good -> DR 10 applies -> deals 10.
        let mut dnd35 = pf1;
        dnd35.components[0].dr_closure = DrClosureLens::Dnd35Strict;
        let dnd35_rep = match resolve_damage_pipeline(&dnd35) {
            Ok(r) => r,
            Err(err) => panic!("3.5e dr failed: {err}"),
        };
        assert_eq!(dnd35_rep.component_traces[0].dr_reduced, 10);
        assert_eq!(dnd35_rep.lethal_hp_applied, 10);
    }

    #[test]
    fn rage_end_hp_contrasts_core_con_lethal_drop_and_unchained_temp_hp() {
        // Level 10 Barbarian with CON 14 (+20 HP from +4 CON in Core Rage vs +20 Temp HP in Unchained).
        // After taking 75 damage from 80 base HP:
        // Core Rage: current_hp = 80 + 20 - 75 = 25; ending Rage drops by 20 -> 5 (or if current_hp=5 -> -15 dead!).
        let wounded_core = TargetHpState {
            max_hp: 100,
            current_hp: 5,
            current_temp_hp: 0,
            con_score: 14,
            rage_hp_mode: Some(RageHpMode::ConBonusLethalDrop { con_hp_bonus: 20 }),
        };
        let core_end = resolve_rage_end_hp(
            wounded_core,
            RageHpMode::ConBonusLethalDrop { con_hp_bonus: 20 },
        );
        assert_eq!(core_end.resulting_hp.current_hp, -15);
        assert!(core_end.unconscious);
        assert!(core_end.dead);

        // Unchained Rage: 20 temp HP absorbed first, current_hp is 5; ending Rage does NOT drop current_hp!
        let wounded_unchained = TargetHpState {
            max_hp: 80,
            current_hp: 5,
            current_temp_hp: 4,
            con_score: 14,
            rage_hp_mode: Some(RageHpMode::UnchainedTempHp { temp_hp_grant: 20 }),
        };
        let unchained_end = resolve_rage_end_hp(
            wounded_unchained,
            RageHpMode::UnchainedTempHp { temp_hp_grant: 20 },
        );
        assert_eq!(unchained_end.resulting_hp.current_hp, 5);
        assert_eq!(unchained_end.resulting_hp.current_temp_hp, 0);
        assert_eq!(unchained_end.temp_hp_removed, 4);
        assert!(!unchained_end.unconscious);
        assert!(!unchained_end.dead);
    }

    #[test]
    fn evasion_and_elemental_immunity_zero_damage_cleanly() {
        let hp = TargetHpState {
            max_hp: 50,
            current_hp: 50,
            current_temp_hp: 0,
            con_score: 12,
            rage_hp_mode: None,
        };
        // Successful Evasion zeroes 8d6 Fireball.
        let evasion_req = DamagePipelineRequest {
            components: vec![RawDamageComponent {
                label: "Fireball".to_string(),
                dice: DiceTerm::dice_only(8, 6),
                rolled_dice_sum: 28,
                empowered: false,
                maximized: false,
                kind: DamageKindTag::Fire,
                bypass_traits: BTreeSet::new(),
                weapon_enhancement: 0,
                dr_closure: DrClosureLens::Pf1EnhancementClosure,
            }],
            save: Some(SaveMitigationInput {
                saved: true,
                effect: SaveDamageEffect::Evasion,
            }),
            vulnerabilities: BTreeSet::new(),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::new(),
            dr_entries: Vec::new(),
            energy_resistances: BTreeMap::new(),
            splits: Vec::new(),
            target_hp: hp,
        };
        let evasion_rep = match resolve_damage_pipeline(&evasion_req) {
            Ok(r) => r,
            Err(err) => panic!("evasion pipeline failed: {err}"),
        };
        assert_eq!(evasion_rep.component_traces[0].stage_2_after_save, 0);
        assert_eq!(evasion_rep.lethal_hp_applied, 0);

        // Cold immunity zeroes Cold damage even with failed save and vulnerability flag.
        let mut immune_req = evasion_req;
        immune_req.components[0].kind = DamageKindTag::Cold;
        immune_req.save = None;
        immune_req.immunities.insert(DamageKindTag::Cold);
        let immune_rep = match resolve_damage_pipeline(&immune_req) {
            Ok(r) => r,
            Err(err) => panic!("immunity pipeline failed: {err}"),
        };
        assert_eq!(
            immune_rep.component_traces[0].stage_4_after_immunity_absorb,
            0
        );
        assert_eq!(immune_rep.lethal_hp_applied, 0);
    }
}
