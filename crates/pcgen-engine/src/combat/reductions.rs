//! Physical damage reduction (DR) parsing, native class DR aggregation,
//! encounter DR mitigation, and melee weapon setup / nonlethal mode selection.

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::combat::*;
use std::collections::BTreeSet;

/// Core I class DR is native typed rule data. No equipment, load or alignment
/// restriction applies to these retained class features.
pub(crate) fn native_class_reductions(d: &CharacterDraft) -> Vec<PhysicalReduction> {
    let mut rules = vec![];
    let barbarian = d.level_in_class("Barbarian");
    if barbarian >= 7 {
        rules.push(PhysicalReduction {
            amount: 1 + (barbarian.min(20) - 7) / 3,
            bypass: vec![],
        });
    }
    if d.level_in_class("Monk") >= 20 {
        rules.push(PhysicalReduction {
            amount: 10,
            bypass: vec![vec![WeaponTrait::Magic]],
        });
    }
    if d.level_in_class("Spirit Shaman") >= 20 {
        rules.push(PhysicalReduction {
            amount: 5,
            bypass: vec![vec![WeaponTrait::ColdIron]],
        });
    }
    let warlock = d.level_in_class("Warlock");
    if warlock >= 3 && !d.class_play.combat.tactics.warlock_supernatural_suppressed {
        rules.push(PhysicalReduction {
            amount: 1 + crate::warlock_skill_invocations::effective_invocation_level(d)
                .min(20)
                .saturating_sub(3)
                / 4,
            bypass: vec![vec![WeaponTrait::ColdIron]],
        });
    }
    rules
}

pub(crate) fn physical_after_dr(
    rules: &[PhysicalReduction],
    traits: &BTreeSet<WeaponTrait>,
    damage: i64,
    facts: &mut Vec<String>,
) -> i64 {
    let dr = rules
        .iter()
        .filter(|r| {
            !r.bypass.iter().any(|alternative| {
                !alternative.is_empty() && alternative.iter().all(|t| traits.contains(t))
            })
        })
        .map(|r| r.amount)
        .max()
        .unwrap_or(0);
    let result = (damage - i64::from(dr)).max(0);
    facts.push(format!(
        "Weapon damage {damage}; highest applicable DR {dr}; final weapon damage {result}"
    ));
    result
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
    if !["-", "—"].contains(&bypass.as_str()) {
        for alternative in bypass.split(" or ") {
            let mut requirements = Vec::new();
            for kind in alternative.split(" and ") {
                requirements.push(match kind.trim() {
                    "magic" => WeaponTrait::Magic,
                    "epic" => WeaponTrait::Epic,
                    "silver" => WeaponTrait::Silver,
                    "cold iron" => WeaponTrait::ColdIron,
                    "adamantine" => WeaponTrait::Adamantine,
                    "good" => WeaponTrait::Good,
                    "evil" => WeaponTrait::Evil,
                    "lawful" => WeaponTrait::Lawful,
                    "chaotic" => WeaponTrait::Chaotic,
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
    ) -> Result<Vec<PhysicalReduction>, String> {
        let mut rules = d
            .class_play
            .combat
            .combat_state
            .reductions
            .get(target)
            .cloned()
            .or_else(|| (target == "self").then(Vec::new))
            .ok_or("Record target DR (an explicit empty list means no DR)")?;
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
                return Err("Character DR unavailable".into());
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
    ) -> Result<PlayResult, String> {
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
    ) -> Result<WeaponSetup, String> {
        let eq = self
            .pack()
            .equipment
            .get(&setup.equipment)
            .ok_or("Choose a known RAW weapon")?;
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
            return Err("Invalid melee weapon properties".into());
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
    ) -> Result<PlayResult, String> {
        if !d.class_play.scene.actors.contains_key(target)
            || rules.len() > 100
            || rules
                .iter()
                .any(|r| r.amount > 1000 || r.bypass.iter().any(|a| a.is_empty()))
        {
            return Err("Invalid DR facts".into());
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
    ) -> Result<PlayResult, String> {
        let weapon = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or("Save the selected melee weapon first")?;
        if !self.pack().equipment.contains_key(&weapon.equipment) {
            return Err("Selected weapon definition unavailable".into());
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
}

#[cfg(test)]
mod reduction_tests {
    use super::*;

    #[test]
    fn reductions_use_best_applicable_rule_and_never_negative_damage() {
        let rules = vec![
            parse_reduction("5/-").unwrap(),
            parse_reduction("10/magic").unwrap(),
        ];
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
        let both = vec![parse_reduction("10/silver and good or adamantine").unwrap()];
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
        let err = parse_reduction("5/unknown").expect_err("unknown bypass must fail");
        assert!(matches!(err, EngineError::InvalidInput(_)));
    }
}
