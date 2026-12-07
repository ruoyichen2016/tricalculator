//! Physical damage reduction (DR) parsing, native class DR aggregation,
//! encounter DR mitigation, and melee weapon setup / nonlethal mode selection.

use crate::mechanism_vm::{resolve_damage_pipeline, DamagePipelineReport, DamagePipelineRequest};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::BypassFormula;
use pcgen_core::combat::*;
use pcgen_core::mechanisms::DrRule;
use pcgen_core::rule_lens::{DrClosureLens, HorizonLens};
pub(crate) use pcgen_engine_core::play_queries::combat::native_class_reductions;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Edition-exact physical Damage Reduction closure mode across 3.0e, 3.5e, and PF1.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum DrEditionClosure {
    /// D&D 3.0e: `DR X/+N` bypassed by weapon enhancement bonus `>= N` (plus `+1` magic, `+6` epic).
    Dnd30Enhancement,
    /// D&D 3.5e strict: `+1` bypasses `magic`, `+6` bypasses `epic` (no material/alignment closure).
    #[default]
    Dnd35Strict,
    /// PF1 enhancement closure: `+1` magic, `+3` cold_iron/silver, `+4` adamantine,
    /// `+5` good/evil/lawful/chaotic, `+6` epic.
    Pf1EnhancementClosure,
}

impl DrEditionClosure {
    /// Derive the active DR closure mode from a resolved [`HorizonLens`].
    pub fn from_horizon_lens(lens: &HorizonLens) -> Self {
        match lens.dr_closure {
            DrClosureLens::Pf1EnhancementClosure => Self::Pf1EnhancementClosure,
            DrClosureLens::Dnd35Strict => {
                if lens.skill_cut.cut_id.as_str().eq_ignore_ascii_case("dnd30") {
                    Self::Dnd30Enhancement
                } else {
                    Self::Dnd35Strict
                }
            }
        }
    }

    /// Project into `(enriched_traits, DrClosureLens)` for the canonical 6-stage damage pipeline.
    pub fn enrich_traits_for_pipeline(
        self,
        base_traits: &BTreeSet<String>,
        weapon_enhancement: i32,
    ) -> (BTreeSet<String>, DrClosureLens) {
        let mut effective: BTreeSet<String> =
            base_traits.iter().map(|t| t.to_ascii_lowercase()).collect();
        match self {
            Self::Dnd30Enhancement => {
                let cap = weapon_enhancement.clamp(0, 20);
                for tier in 1..=cap {
                    effective.insert(format!("+{tier}"));
                }
                (effective, DrClosureLens::Dnd35Strict)
            }
            Self::Dnd35Strict => (effective, DrClosureLens::Dnd35Strict),
            Self::Pf1EnhancementClosure => (effective, DrClosureLens::Pf1EnhancementClosure),
        }
    }

    /// True if a weapon with `base_traits` and `weapon_enhancement` bypasses `formula`.
    pub fn is_bypassed(
        self,
        formula: &BypassFormula,
        base_traits: &BTreeSet<String>,
        weapon_enhancement: i32,
    ) -> bool {
        let (effective, core_lens) =
            self.enrich_traits_for_pipeline(base_traits, weapon_enhancement);
        core_lens.is_bypassed(formula, &effective, weapon_enhancement)
    }
}

/// Canonical lowercase atom token for a legacy [`WeaponTrait`].
pub const fn weapon_trait_atom(trait_kind: WeaponTrait) -> &'static str {
    match trait_kind {
        WeaponTrait::Magic => "magic",
        WeaponTrait::Epic => "epic",
        WeaponTrait::Silver => "silver",
        WeaponTrait::ColdIron => "cold_iron",
        WeaponTrait::Adamantine => "adamantine",
        WeaponTrait::Good => "good",
        WeaponTrait::Evil => "evil",
        WeaponTrait::Lawful => "lawful",
        WeaponTrait::Chaotic => "chaotic",
        WeaponTrait::Bludgeoning => "bludgeoning",
        WeaponTrait::Piercing => "piercing",
        WeaponTrait::Slashing => "slashing",
    }
}

/// Convert legacy [`WeaponTrait`] set into normalized lowercase [`BypassFormula`] atom strings.
pub fn weapon_traits_to_bypass_atoms(traits: &BTreeSet<WeaponTrait>) -> BTreeSet<String> {
    traits
        .iter()
        .map(|t| weapon_trait_atom(*t).to_string())
        .collect()
}

/// Convert a legacy DNF [`PhysicalReduction`] into a canonical [`DrRule`] with [`BypassFormula`].
pub fn physical_reduction_to_dr_rule(rule: &PhysicalReduction) -> DrRule {
    let clauses: Vec<BypassFormula> = rule
        .bypass
        .iter()
        .filter(|alt| !alt.is_empty())
        .map(|alt| {
            if alt.len() == 1 {
                BypassFormula::atom(weapon_trait_atom(alt[0]))
            } else {
                BypassFormula::All(
                    alt.iter()
                        .map(|t| BypassFormula::atom(weapon_trait_atom(*t)))
                        .collect(),
                )
            }
        })
        .collect();
    let bypass = match clauses.len() {
        0 => BypassFormula::Untyped,
        1 => clauses.into_iter().next().unwrap_or(BypassFormula::Untyped),
        _ => BypassFormula::Any(clauses),
    };
    DrRule::new(rule.amount, bypass)
}

/// Parse a tabletop 3.0e / 3.5e / PF1 DR string (e.g. `"5/-"`, `"15/+3"`,
/// `"10/cold iron and good"`, `"10/silver and good or adamantine"`) into a [`DrRule`].
pub fn parse_dr_rule_formula(raw: &str) -> EngineResult<DrRule> {
    let (amount_raw, bypass_raw) = raw
        .split_once('/')
        .ok_or_else(|| EngineError::invalid_input("DR must contain amount/bypass"))?;
    let amount = amount_raw
        .trim()
        .parse::<u32>()
        .map_err(|_| EngineError::invalid_input("Invalid DR amount"))?;
    let bypass = bypass_raw.trim().to_ascii_lowercase();
    if bypass.is_empty() || matches!(bypass.as_str(), "-" | "—" | "–" | "none") {
        return Ok(DrRule::new(amount, BypassFormula::Untyped));
    }
    let mut alternatives = Vec::new();
    for alt in bypass.split(" or ") {
        let mut conj = Vec::new();
        for atom_raw in alt.split(" and ") {
            let trimmed = atom_raw.trim();
            let atom = if let Some(digits) = trimmed.strip_prefix('+') {
                let tier = digits.parse::<u32>().map_err(|_| {
                    EngineError::invalid_input(format!("Unsupported DR bypass: {trimmed}"))
                })?;
                if tier == 0 || tier > 20 {
                    return Err(EngineError::invalid_input(format!(
                        "Unsupported DR enhancement tier: {trimmed}"
                    )));
                }
                format!("+{tier}")
            } else {
                match trimmed {
                    "magic" => "magic".to_string(),
                    "epic" => "epic".to_string(),
                    "silver" => "silver".to_string(),
                    "cold iron" | "cold_iron" => "cold_iron".to_string(),
                    "adamantine" => "adamantine".to_string(),
                    "good" => "good".to_string(),
                    "evil" => "evil".to_string(),
                    "law" | "lawful" => "lawful".to_string(),
                    "chaos" | "chaotic" => "chaotic".to_string(),
                    "bludgeoning" => "bludgeoning".to_string(),
                    "piercing" => "piercing".to_string(),
                    "slashing" => "slashing".to_string(),
                    other => {
                        return Err(EngineError::invalid_input(format!(
                            "Unsupported DR bypass: {other}"
                        )));
                    }
                }
            };
            conj.push(BypassFormula::atom(atom));
        }
        if conj.len() == 1 {
            if let Some(single) = conj.into_iter().next() {
                alternatives.push(single);
            }
        } else if !conj.is_empty() {
            alternatives.push(BypassFormula::All(conj));
        }
    }
    let formula = match alternatives.len() {
        0 => BypassFormula::Untyped,
        1 => alternatives
            .into_iter()
            .next()
            .unwrap_or(BypassFormula::Untyped),
        _ => BypassFormula::Any(alternatives),
    };
    Ok(DrRule::new(amount, formula))
}

/// Evaluate physical damage after DR using edition-exact [`DrEditionClosure`]
/// (3.0e `+N`, 3.5e strict, or PF1 enhancement closure) and optional `bypass_all_dr`
/// (e.g. active Paladin *Smite Evil* / *Mark of Justice* mark).
pub(crate) fn physical_after_dr_with_closure(
    rules: &[DrRule],
    bypass_traits: &BTreeSet<String>,
    weapon_enhancement: i32,
    closure: DrEditionClosure,
    bypass_all_dr: bool,
    damage: i64,
    facts: &mut Vec<String>,
) -> i64 {
    let dr = if bypass_all_dr {
        0
    } else {
        rules
            .iter()
            .filter(|rule| !closure.is_bypassed(&rule.bypass, bypass_traits, weapon_enhancement))
            .map(|rule| rule.amount)
            .max()
            .unwrap_or(0)
    };
    let result = (damage - i64::from(dr)).max(0);
    facts.push(format!(
        "Weapon damage {damage}; highest applicable DR {dr}; final weapon damage {result}"
    ));
    result
}

/// Execute the canonical 6-stage damage pipeline (`Raw -> Save/Evasion -> Vulnerability ->
/// Immunity/Absorb -> DR/Resist -> Split -> TempHP/Lethal`) applying [`DrEditionClosure`]
/// across 3.0e, 3.5e, and PF1 rulesets and honoring `bypass_all_dr` (e.g. Smite Evil).
pub fn resolve_physical_damage_six_stage(
    req: &DamagePipelineRequest,
    edition_closure: DrEditionClosure,
    bypass_all_dr: bool,
) -> EngineResult<DamagePipelineReport> {
    let mut normalized = req.clone();
    if bypass_all_dr {
        normalized.dr_entries.clear();
    }
    for comp in &mut normalized.components {
        if comp.kind.is_physical() {
            let (enriched, lens) = edition_closure
                .enrich_traits_for_pipeline(&comp.bypass_traits, comp.weapon_enhancement);
            comp.bypass_traits = enriched;
            comp.dr_closure = lens;
        }
    }
    resolve_damage_pipeline(&normalized)
}

pub(crate) fn physical_after_dr(
    rules: &[PhysicalReduction],
    traits: &BTreeSet<WeaponTrait>,
    damage: i64,
    facts: &mut Vec<String>,
) -> i64 {
    let dr_rules: Vec<DrRule> = rules.iter().map(physical_reduction_to_dr_rule).collect();
    let atoms = weapon_traits_to_bypass_atoms(traits);
    physical_after_dr_with_closure(
        &dr_rules,
        &atoms,
        0,
        DrEditionClosure::Dnd35Strict,
        false,
        damage,
        facts,
    )
}

pub(super) fn parse_reduction(raw: &str) -> EngineResult<PhysicalReduction> {
    let (amount, bypass) = raw
        .split_once('/')
        .ok_or_else(|| EngineError::invalid_input("DR must contain amount/bypass"))?;
    let amount = amount
        .trim()
        .parse::<u32>()
        .map_err(|_| EngineError::invalid_input("Invalid DR amount"))?;
    let bypass = bypass.trim().to_ascii_lowercase();
    let mut alternatives = Vec::new();
    if !bypass.is_empty() && !matches!(bypass.as_str(), "-" | "—" | "–" | "none") {
        for alternative in bypass.split(" or ") {
            let mut requirements = Vec::new();
            for kind in alternative.split(" and ") {
                requirements.push(match kind.trim() {
                    "magic" => WeaponTrait::Magic,
                    "epic" => WeaponTrait::Epic,
                    "silver" => WeaponTrait::Silver,
                    "cold iron" | "cold_iron" => WeaponTrait::ColdIron,
                    "adamantine" => WeaponTrait::Adamantine,
                    "good" => WeaponTrait::Good,
                    "evil" => WeaponTrait::Evil,
                    "law" | "lawful" => WeaponTrait::Lawful,
                    "chaos" | "chaotic" => WeaponTrait::Chaotic,
                    "bludgeoning" => WeaponTrait::Bludgeoning,
                    "piercing" => WeaponTrait::Piercing,
                    "slashing" => WeaponTrait::Slashing,
                    other => {
                        return Err(EngineError::invalid_input(format!(
                            "Unsupported DR bypass: {other}"
                        )));
                    }
                });
            }
            alternatives.push(requirements);
        }
    }
    Ok(PhysicalReduction {
        amount,
        bypass: alternatives,
    })
}

impl Engine {
    /// Add current character-sheet DR to explicit encounter facts; distinct
    /// reductions remain separate so the damage resolver takes the best one.
    pub fn encounter_physical_reductions(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> EngineResult<Vec<PhysicalReduction>> {
        let mut rules = d
            .class_play
            .combat
            .combat_state
            .reductions
            .get(target)
            .cloned()
            .or_else(|| (target == "self").then(Vec::new))
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record target DR (an explicit empty list means no DR)",
                )
            })?;
        let guardian = crate::divine_mind::guardian_reduction(d, target);
        if guardian > 0 {
            rules.push(PhysicalReduction {
                amount: guardian,
                bypass: Vec::new(),
            });
        }
        let aura_dr = crate::dragon_aura::bonus(
            self.pack(),
            d,
            target,
            pcgen_core::dragon_aura::DraconicAura::Toughness,
        );
        if d.class_play
            .companions
            .augment_familiar_sessions
            .keys()
            .any(|casting| crate::augment_familiar::active(&d.class_play, casting, target))
        {
            rules.push(PhysicalReduction {
                amount: 5,
                bypass: vec![vec![WeaponTrait::Magic]],
            });
        }
        if aura_dr > 0 {
            rules.push(PhysicalReduction {
                amount: aura_dr,
                bypass: vec![vec![WeaponTrait::Magic]],
            });
        }
        if target == "self" {
            rules.extend(native_class_reductions(d));
            if let Some(rule) = crate::favored_soul::damage_reduction(d)? {
                rules.push(rule);
            }
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err(EngineError::missing_evidence("Character DR unavailable"));
            }
            for raw in &snapshot.damage_reduction {
                rules.push(parse_reduction(raw)?);
            }
        }
        if crate::spirit_shaman::weakened(&d.class_play, target) {
            rules.retain(|rule| !crate::spirit_shaman::weakening_removes_reduction(rule));
        }
        Ok(rules)
    }

    pub fn save_weapon_setup(
        &self,
        d: &CharacterDraft,
        setup: WeaponSetup,
    ) -> EngineResult<PlayResult> {
        let setup = self.validated_melee_weapon_setup(d, setup)?;
        let mut s = d.class_play.clone();
        if let Some(binding) = s
            .spirit
            .ghost_warrior_weapon
            .as_mut()
            .filter(|binding| binding.equipment != setup.equipment)
        {
            binding.held = false;
            binding.source.push_str(
                "; selected weapon changed: refresh actual holding evidence before reuse",
            );
        }
        s.combat.combat_state.weapon = Some(setup);
        crate::feature_resolution::finish(
            s,
            true,
            vec![
                "Weapon setup saved; dice, damage type and critical profile come from RAW equipment"
                    .into(),
            ],
        )
    }

    pub(crate) fn validated_melee_weapon_setup(
        &self,
        d: &CharacterDraft,
        mut setup: WeaponSetup,
    ) -> EngineResult<WeaponSetup> {
        let eq = self
            .pack()
            .equipment
            .get(&setup.equipment)
            .ok_or_else(|| EngineError::invalid_input("Choose a known RAW weapon"))?;
        if eq.damage.is_none()
            || !eq.type_tags.iter().any(|t| t.eq_ignore_ascii_case("Melee"))
            || setup.enhancement > 10
            || setup.alignments.iter().any(|a| {
                !matches!(
                    a,
                    WeaponTrait::Good
                        | WeaponTrait::Evil
                        | WeaponTrait::Lawful
                        | WeaponTrait::Chaotic
                )
            })
        {
            return Err(EngineError::invalid_input(
                "Invalid melee weapon properties",
            ));
        }
        if eq
            .wield
            .as_deref()
            .is_some_and(|w| w.eq_ignore_ascii_case("TwoHanded"))
            && !crate::samurai::daisho_one_handed(d, eq)
        {
            setup.two_handed = true;
        }
        crate::painful_strike::require_lacerate_weapon(&d.class_play, eq, setup.two_handed)?;
        Ok(setup)
    }

    pub fn save_physical_reduction(
        &self,
        d: &CharacterDraft,
        target: &str,
        rules: Vec<PhysicalReduction>,
    ) -> EngineResult<PlayResult> {
        if !d.class_play.scene.actors.contains_key(target) {
            return Err(EngineError::missing_evidence("Invalid DR facts"));
        }
        if rules.len() > 100
            || rules
                .iter()
                .any(|r| r.amount > 1000 || r.bypass.iter().any(|a| a.is_empty()))
        {
            return Err(EngineError::invalid_input("Invalid DR facts"));
        }
        let mut s = d.class_play.clone();
        s.combat
            .combat_state
            .reductions
            .insert(target.into(), rules);
        crate::feature_resolution::finish(
            s,
            true,
            vec![format!(
                "{target}: physical DR facts saved; alternatives and combined requirements are distinct"
            )],
        )
    }

    pub fn select_melee_nonlethal_mode(
        &self,
        d: &CharacterDraft,
        nonlethal: bool,
    ) -> EngineResult<PlayResult> {
        let weapon = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or_else(|| EngineError::missing_evidence("Save the selected melee weapon first"))?;
        if !self.pack().equipment.contains_key(&weapon.equipment) {
            return Err(EngineError::rule_data(
                "Selected weapon definition unavailable",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .weapon_nonlethal_modes
            .insert(weapon.equipment.clone(), nonlethal);
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Selected {} physical damage for {}. This records an attack choice, not a free attack or action refresh. The actual attack applies any conversion penalty; select again before a later attack to change mode.",
                if nonlethal { "nonlethal" } else { "lethal" },
                weapon.equipment
            )],
        )
    }

    /// Resolve a physical/mixed damage packet through the canonical 6-stage damage pipeline
    /// using the active [`DrEditionClosure`] (3.0e `+N`, 3.5e strict, or PF1 enhancement closure).
    pub fn resolve_physical_damage_six_stage(
        &self,
        req: &DamagePipelineRequest,
        edition_closure: DrEditionClosure,
        bypass_all_dr: bool,
    ) -> EngineResult<DamagePipelineReport> {
        resolve_physical_damage_six_stage(req, edition_closure, bypass_all_dr)
    }
}

#[cfg(test)]
mod reduction_tests {
    use super::*;
    use crate::mechanism_vm::{DamageSplitRule, RawDamageComponent, TargetHpState};
    use pcgen_core::abstract_values::DiceTerm;
    use pcgen_core::mechanisms::{ActorId, DamageKindTag};
    use std::collections::BTreeMap;

    #[test]
    fn reductions_use_best_applicable_rule_and_never_negative_damage() {
        let r1 = match parse_reduction("5/-") {
            Ok(v) => v,
            Err(err) => panic!("parse 5/- failed: {err}"),
        };
        let r2 = match parse_reduction("10/magic") {
            Ok(v) => v,
            Err(err) => panic!("parse 10/magic failed: {err}"),
        };
        let rules = vec![r1, r2];
        let mut facts = Vec::new();
        assert_eq!(
            physical_after_dr(&rules, &BTreeSet::new(), 12, &mut facts),
            2
        );
        assert_eq!(
            physical_after_dr(&rules, &[WeaponTrait::Magic].into(), 12, &mut facts),
            7
        );
        assert_eq!(
            physical_after_dr(&rules, &BTreeSet::new(), 2, &mut facts),
            0
        );
        let both_rule = match parse_reduction("10/silver and good or adamantine") {
            Ok(v) => v,
            Err(err) => panic!("parse combined DR failed: {err}"),
        };
        let both = vec![both_rule];
        assert_eq!(
            physical_after_dr(&both, &[WeaponTrait::Silver].into(), 12, &mut facts),
            2
        );
        assert_eq!(
            physical_after_dr(
                &both,
                &[WeaponTrait::Silver, WeaponTrait::Good].into(),
                12,
                &mut facts
            ),
            12
        );
        assert_eq!(
            physical_after_dr(&both, &[WeaponTrait::Adamantine].into(), 12, &mut facts),
            12
        );
        assert!(matches!(
            parse_reduction("5/unknown"),
            Err(EngineError::InvalidInput(_))
        ));
    }

    #[test]
    fn dr_closures_distinguish_30e_35e_and_pf1_and_smite_bypass_in_six_stage_pipeline() {
        let hp = TargetHpState {
            max_hp: 100,
            current_hp: 100,
            current_temp_hp: 5,
            con_score: 16,
            rage_hp_mode: None,
        };

        // 1. 3.0e DR 15/+3: +2 sword blocked by DR 15, +3 sword bypasses completely!
        let dr_30 = match parse_dr_rule_formula("15/+3") {
            Ok(v) => v,
            Err(err) => panic!("parse 15/+3 failed: {err}"),
        };
        let req_30_plus2 = DamagePipelineRequest {
            components: vec![RawDamageComponent {
                label: "+2 Longsword".to_string(),
                dice: DiceTerm::new(1, 8, 12),
                rolled_dice_sum: 8,
                empowered: false,
                maximized: false,
                kind: DamageKindTag::Physical,
                bypass_traits: BTreeSet::from(["slashing".to_string()]),
                weapon_enhancement: 2,
                dr_closure: DrClosureLens::Dnd35Strict,
            }],
            save: None,
            vulnerabilities: BTreeSet::new(),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::new(),
            dr_entries: vec![dr_30.clone()],
            energy_resistances: BTreeMap::new(),
            splits: Vec::new(),
            target_hp: hp,
        };
        let rep_30_plus2 = match resolve_physical_damage_six_stage(
            &req_30_plus2,
            DrEditionClosure::Dnd30Enhancement,
            false,
        ) {
            Ok(r) => r,
            Err(err) => panic!("3.0e +2 pipeline failed: {err}"),
        };
        assert_eq!(rep_30_plus2.component_traces[0].dr_reduced, 15);
        assert_eq!(rep_30_plus2.component_traces[0].stage_5_after_dr_resist, 5);
        assert_eq!(rep_30_plus2.temp_hp_absorbed, 5);
        assert_eq!(rep_30_plus2.lethal_hp_applied, 0);

        let mut req_30_plus3 = req_30_plus2;
        req_30_plus3.components[0].weapon_enhancement = 3;
        let rep_30_plus3 = match resolve_physical_damage_six_stage(
            &req_30_plus3,
            DrEditionClosure::Dnd30Enhancement,
            false,
        ) {
            Ok(r) => r,
            Err(err) => panic!("3.0e +3 pipeline failed: {err}"),
        };
        assert_eq!(rep_30_plus3.component_traces[0].dr_reduced, 0);
        assert_eq!(rep_30_plus3.temp_hp_absorbed, 5);
        assert_eq!(rep_30_plus3.lethal_hp_applied, 15);

        // 2. Demon DR 10/cold iron and good with a +5 Longsword:
        //    - 3.5e strict: +5 does NOT bypass cold_iron & good -> DR 10 applies.
        //    - PF1 closure: +5 implies cold_iron, silver, adamantine, good -> DR 0!
        //    - 3.5e strict WITH Smite Evil bypass_all_dr: DR 0!
        let dr_demon = match parse_dr_rule_formula("10/cold iron and good") {
            Ok(v) => v,
            Err(err) => panic!("parse demon DR failed: {err}"),
        };
        let demon_req = DamagePipelineRequest {
            components: vec![RawDamageComponent {
                label: "+5 Longsword".to_string(),
                dice: DiceTerm::new(1, 8, 12),
                rolled_dice_sum: 8,
                empowered: false,
                maximized: false,
                kind: DamageKindTag::Physical,
                bypass_traits: BTreeSet::from(["slashing".to_string()]),
                weapon_enhancement: 5,
                dr_closure: DrClosureLens::Dnd35Strict,
            }],
            save: None,
            vulnerabilities: BTreeSet::new(),
            immunities: BTreeSet::new(),
            absorb_pools: BTreeMap::new(),
            dr_entries: vec![dr_demon],
            energy_resistances: BTreeMap::new(),
            splits: vec![DamageSplitRule {
                linked_actor: ActorId::new("shield_other_cleric"),
                fraction_numerator: 1,
                fraction_denominator: 2,
                label: "Shield Other".to_string(),
            }],
            target_hp: hp,
        };

        let rep_35 = match resolve_physical_damage_six_stage(
            &demon_req,
            DrEditionClosure::Dnd35Strict,
            false,
        ) {
            Ok(r) => r,
            Err(err) => panic!("3.5e demon DR failed: {err}"),
        };
        assert_eq!(rep_35.component_traces[0].dr_reduced, 10);
        assert_eq!(rep_35.pre_split_total, 10);
        assert_eq!(rep_35.split_transfers[0].amount, 5);
        assert_eq!(rep_35.target_post_split_damage, 5);

        let rep_pf1 = match resolve_physical_damage_six_stage(
            &demon_req,
            DrEditionClosure::Pf1EnhancementClosure,
            false,
        ) {
            Ok(r) => r,
            Err(err) => panic!("PF1 demon DR failed: {err}"),
        };
        assert_eq!(rep_pf1.component_traces[0].dr_reduced, 0);
        assert_eq!(rep_pf1.pre_split_total, 20);
        assert_eq!(rep_pf1.split_transfers[0].amount, 10);
        assert_eq!(rep_pf1.target_post_split_damage, 10);

        let rep_smite = match resolve_physical_damage_six_stage(
            &demon_req,
            DrEditionClosure::Dnd35Strict,
            true,
        ) {
            Ok(r) => r,
            Err(err) => panic!("Smite DR bypass failed: {err}"),
        };
        assert_eq!(rep_smite.component_traces[0].dr_reduced, 0);
        assert_eq!(rep_smite.pre_split_total, 20);
    }

    #[test]
    fn parse_dr_rule_formula_normalizes_law_chaos_en_dash_and_none() {
        assert_eq!(
            parse_dr_rule_formula("10/law"),
            Ok(DrRule::new(10, BypassFormula::atom("lawful")))
        );
        assert_eq!(
            parse_dr_rule_formula("10/chaos"),
            Ok(DrRule::new(10, BypassFormula::atom("chaotic")))
        );
        assert_eq!(
            parse_dr_rule_formula("10/law and cold iron or chaos"),
            Ok(DrRule::new(
                10,
                BypassFormula::Any(vec![
                    BypassFormula::All(vec![
                        BypassFormula::atom("lawful"),
                        BypassFormula::atom("cold_iron"),
                    ]),
                    BypassFormula::atom("chaotic"),
                ]),
            ))
        );
        assert_eq!(
            parse_dr_rule_formula("5/–"),
            Ok(DrRule::new(5, BypassFormula::Untyped))
        );
        assert_eq!(
            parse_dr_rule_formula("5/—"),
            Ok(DrRule::new(5, BypassFormula::Untyped))
        );
        assert_eq!(
            parse_dr_rule_formula("5/none"),
            Ok(DrRule::new(5, BypassFormula::Untyped))
        );
        assert_eq!(
            parse_dr_rule_formula("5/-"),
            Ok(DrRule::new(5, BypassFormula::Untyped))
        );

        assert_eq!(
            parse_reduction("10/law"),
            Ok(PhysicalReduction {
                amount: 10,
                bypass: vec![vec![WeaponTrait::Lawful]],
            })
        );
        assert_eq!(
            parse_reduction("10/chaos"),
            Ok(PhysicalReduction {
                amount: 10,
                bypass: vec![vec![WeaponTrait::Chaotic]],
            })
        );
        assert_eq!(
            parse_reduction("5/–"),
            Ok(PhysicalReduction {
                amount: 5,
                bypass: Vec::new(),
            })
        );
        assert_eq!(
            parse_reduction("5/none"),
            Ok(PhysicalReduction {
                amount: 5,
                bypass: Vec::new(),
            })
        );
    }
}
