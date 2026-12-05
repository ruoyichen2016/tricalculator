//! Magus *Spellstrike* & *Spell Combat* (`WeaponChannelAdapter`), supporting
//! melee *Spellstrike*, *Eldritch Archer* ranged spellstrike, *Eldritch Scion*
//! spontaneous CHA tracks, weapon critical threat inheritance with `x2` spell
//! crit multiplier, held charges on miss, and `WieldTopology` hand-legality checks.

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::{D20Mult, DiceTerm};
use pcgen_core::magic::SpellRule;
use pcgen_core::magic_track::WeaponChannelAdapter;
use pcgen_core::mechanisms::ActionEconomyCost;
use pcgen_core::rule_lens::ConcentrationLens;
use pcgen_core::weapon_modes::{AttackDelivery, WeaponSpec, WieldTopology};
use serde::{Deserialize, Serialize};

/// Request to resolve a weapon-channeled spell delivery via [`WeaponChannelAdapter`]
/// (Magus *Spellstrike*, *Eldritch Archer* *Ranged Spellstrike*, Duskblade *Arcane Channeling*).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellstrikeRequest {
    pub adapter: WeaponChannelAdapter,
    pub weapon: WeaponSpec,
    pub delivery: AttackDelivery,
    pub class_level: u32,
    pub is_touch_spell: bool,
    pub attack_d20: u32,
    pub attack_bonus: i32,
    pub target_ac: i32,
    #[serde(default)]
    pub confirm_d20: Option<u32>,
    pub weapon_rolled_dice: i32,
    pub weapon_flat_bonus: i32,
    pub spell_name: String,
    pub spell_dice: DiceTerm,
    pub spell_rolled_dice: i32,
    #[serde(default)]
    pub spell_metamagic: Vec<SpellRule>,
}

/// Deterministic outcome of a [`SpellstrikeRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellstrikeResolution {
    pub adapter_id: String,
    pub weapon_name: String,
    pub spell_name: String,
    pub delivery: AttackDelivery,
    pub attack_total: i32,
    pub weapon_hit: bool,
    pub threat_min_roll: u32,
    pub critical_threatened: bool,
    pub critical_confirmed: bool,
    pub weapon_crit_multiplier: D20Mult,
    pub spell_crit_multiplier: D20Mult,
    pub weapon_damage: i64,
    pub spell_damage: i64,
    pub total_damage: i64,
    pub spell_discharged: bool,
    pub charge_held: bool,
}

/// Request to declare and validate Magus *Spell Combat* (full-round combined
/// weapon full attack + spellcasting with `-2` attack penalty and optional
/// defensive-casting attack-to-Concentration trade-off).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellCombatRequest {
    pub weapon: WeaponSpec,
    pub delivery: AttackDelivery,
    pub wield_topology: WieldTopology,
    pub magus_level: u32,
    pub spell_name: String,
    pub spell_level: u32,
    pub is_touch_spell: bool,
    pub caster_level: i32,
    pub casting_ability_mod: i32,
    /// Additional voluntary attack penalty (up to `casting_ability_mod.max(0)`)
    /// converted 1:1 into a circumstance bonus on Concentration to cast defensively.
    #[serde(default)]
    pub defensive_casting_penalty: i32,
    #[serde(default)]
    pub has_combat_casting: bool,
    /// 3.5e Concentration skill bonus (used only under `ConcentrationLens::SkillOnDemand`).
    #[serde(default)]
    pub skill_concentration_bonus: i32,
    #[serde(default)]
    pub defensive_d20: Option<u32>,
    pub base_iterative_attacks: u32,
    #[serde(default)]
    pub spellstrike_adapter: Option<WeaponChannelAdapter>,
}

/// Deterministic resolution of Magus *Spell Combat* legality, penalties,
/// defensive casting check, and attack count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellCombatResolution {
    pub action_cost: ActionEconomyCost,
    pub total_attack_penalty: i32,
    pub spell_combat_base_penalty: i32,
    pub defensive_concentration_bonus: i32,
    pub defensive_dc: i32,
    pub concentration_bonus: i32,
    pub defensive_check_total: Option<i32>,
    pub spell_cast_succeeded: bool,
    pub total_weapon_attacks: u32,
    pub includes_spellstrike_attack: bool,
}

/// Canonical Magus *Spellstrike* adapter (unlocks at Magus level 2, Melee touch spells,
/// inherits weapon crit threat range, spell critical multiplier fixed at `x2`).
pub fn magus_spellstrike_adapter() -> WeaponChannelAdapter {
    WeaponChannelAdapter::melee_spellstrike("magus_spellstrike", "Magus Spellstrike", 2)
}

/// Canonical *Eldritch Archer* *Ranged Spellstrike* adapter (`Thrown` + `Projectile`,
/// unlocks at level 2, inherits weapon crit threat range, spell crit multiplier `x2`).
pub fn eldritch_archer_spellstrike_adapter() -> WeaponChannelAdapter {
    WeaponChannelAdapter::ranged_spellstrike(
        "eldritch_archer_ranged_spellstrike",
        "Eldritch Archer Ranged Spellstrike",
        2,
    )
}

fn validate_spell_combat_topology(
    delivery: AttackDelivery,
    topology: WieldTopology,
    weapon: &WeaponSpec,
) -> EngineResult<()> {
    if !weapon.supports_delivery(delivery) {
        return Err(EngineError::rule_failure(format!(
            "Weapon '{}' does not support {:?} delivery for Spell Combat",
            weapon.name, delivery
        )));
    }
    if delivery == AttackDelivery::Melee {
        let free_hand_ok = match topology {
            WieldTopology::OneHanded => true,
            WieldTopology::BucklerSharedHand { unhindering, .. } => unhindering,
            WieldTopology::TwoHanded
            | WieldTopology::TwoWeaponFighting
            | WieldTopology::DoubleWeaponTwf
            | WieldTopology::ShieldBashOffHand { .. } => false,
        };
        if !free_hand_ok {
            return Err(EngineError::rule_failure(
                "Melee Spell Combat requires a light or one-handed weapon with the other hand free (TwoHanded/TWF/Shield topologies are disallowed)",
            ));
        }
    }
    Ok(())
}

impl Engine {
    /// Resolve a weapon-channeled spell delivery via [`WeaponChannelAdapter`]
    /// (Magus *Spellstrike*, *Eldritch Archer*, Duskblade *Arcane Channeling*).
    pub fn resolve_spellstrike(
        &self,
        draft: &CharacterDraft,
        req: &SpellstrikeRequest,
    ) -> EngineResult<SpellstrikeResolution> {
        if !(1..=20).contains(&req.attack_d20) {
            return Err(EngineError::invalid_input(
                "Spellstrike attack d20 must be between 1 and 20",
            ));
        }
        if !req
            .adapter
            .can_channel(req.delivery, req.is_touch_spell, req.class_level)
        {
            return Err(EngineError::rule_failure(format!(
                "Adapter '{}' cannot channel '{}' via {:?} at class level {} (touch={})",
                req.adapter.label,
                req.spell_name,
                req.delivery,
                req.class_level,
                req.is_touch_spell
            )));
        }
        if !req.weapon.supports_delivery(req.delivery) {
            return Err(EngineError::rule_failure(format!(
                "Weapon '{}' does not support {:?} delivery",
                req.weapon.name, req.delivery
            )));
        }

        let lens = self.as_core().effective_casting_rule_lens(draft);
        let stack_doublers = lens.horizon.crit_stack.allows_stacking();
        let weapon_threat_min = req
            .weapon
            .crit_profile
            .min_threat_roll(stack_doublers)
            .unwrap_or(20);
        let threat_min_roll = if req.adapter.inherits_weapon_crit_threat {
            weapon_threat_min
        } else {
            20
        };

        let attack_total = (req.attack_d20 as i32).saturating_add(req.attack_bonus);
        let weapon_hit =
            req.attack_d20 != 1 && (req.attack_d20 == 20 || attack_total >= req.target_ac);
        if !weapon_hit {
            let charge_held = req.delivery == AttackDelivery::Melee && req.is_touch_spell;
            return Ok(SpellstrikeResolution {
                adapter_id: req.adapter.id.clone(),
                weapon_name: req.weapon.name.clone(),
                spell_name: req.spell_name.clone(),
                delivery: req.delivery,
                attack_total,
                weapon_hit: false,
                threat_min_roll,
                critical_threatened: false,
                critical_confirmed: false,
                weapon_crit_multiplier: req.weapon.crit_multiplier,
                spell_crit_multiplier: req.adapter.spell_crit_multiplier,
                weapon_damage: 0,
                spell_damage: 0,
                total_damage: 0,
                spell_discharged: !charge_held,
                charge_held,
            });
        }

        let weapon_critical_threatened = req.attack_d20 >= weapon_threat_min;
        let critical_threatened = req.attack_d20 >= threat_min_roll;
        let weapon_critical_confirmed = if weapon_critical_threatened {
            let confirm = req.confirm_d20.ok_or_else(|| {
                EngineError::missing_evidence(
                    "Critical threat on Spellstrike requires a confirmation d20 roll",
                )
            })?;
            if !(1..=20).contains(&confirm) {
                return Err(EngineError::invalid_input(
                    "Spellstrike confirmation d20 must be between 1 and 20",
                ));
            }
            confirm != 1
                && (confirm == 20
                    || (confirm as i32).saturating_add(req.attack_bonus) >= req.target_ac)
        } else {
            false
        };
        let critical_confirmed = critical_threatened && weapon_critical_confirmed;

        let base_weapon = i64::from(req.weapon_rolled_dice)
            .saturating_add(i64::from(req.weapon.base_damage.flat_attached))
            .saturating_add(i64::from(req.weapon_flat_bonus))
            .max(1);
        let weapon_damage = if weapon_critical_confirmed {
            base_weapon.saturating_mul(i64::from(req.weapon.crit_multiplier.factor()))
        } else {
            base_weapon
        };

        // Spell damage uses orthogonal Empower + Maximize on DiceTerm.
        // On a confirmed Spellstrike critical hit, spell damage uses ONLY
        // `adapter.spell_crit_multiplier` (x2), NEVER inheriting a x3/x4 weapon multiplier!
        let base_spell = crate::metamagic::resolve_orthogonal_empower_maximize(
            req.spell_dice,
            req.spell_rolled_dice,
            &req.spell_metamagic,
        )
        .max(0);
        let spell_damage = if critical_confirmed {
            base_spell.saturating_mul(i64::from(req.adapter.spell_crit_multiplier.factor()))
        } else {
            base_spell
        };

        Ok(SpellstrikeResolution {
            adapter_id: req.adapter.id.clone(),
            weapon_name: req.weapon.name.clone(),
            spell_name: req.spell_name.clone(),
            delivery: req.delivery,
            attack_total,
            weapon_hit: true,
            threat_min_roll,
            critical_threatened,
            critical_confirmed,
            weapon_crit_multiplier: req.weapon.crit_multiplier,
            spell_crit_multiplier: req.adapter.spell_crit_multiplier,
            weapon_damage,
            spell_damage,
            total_damage: weapon_damage.saturating_add(spell_damage),
            spell_discharged: true,
            charge_held: false,
        })
    }

    /// Resolve Magus *Spell Combat* (full-round attack + spellcast, `-2` attack penalty,
    /// optional defensive-casting trade-off, lens-aware Concentration DC, and optional
    /// combined *Spellstrike* bonus weapon attack).
    pub fn resolve_spell_combat(
        &self,
        draft: &CharacterDraft,
        req: &SpellCombatRequest,
    ) -> EngineResult<SpellCombatResolution> {
        if req.magus_level == 0 {
            return Err(EngineError::rule_failure(
                "Spell Combat requires at least 1 Magus level",
            ));
        }
        validate_spell_combat_topology(req.delivery, req.wield_topology, &req.weapon)?;

        let max_tradeoff = req.casting_ability_mod.max(0);
        if req.defensive_casting_penalty < 0 || req.defensive_casting_penalty > max_tradeoff {
            return Err(EngineError::rule_failure(format!(
                "Spell Combat defensive-casting penalty ({}) must be between 0 and casting ability mod ({max_tradeoff})",
                req.defensive_casting_penalty
            )));
        }

        let spell_combat_base_penalty: i32 = 2;
        let total_attack_penalty =
            spell_combat_base_penalty.saturating_add(req.defensive_casting_penalty);
        let combat_casting_bonus = if req.has_combat_casting { 4 } else { 0 };
        let lens = self.as_core().effective_casting_rule_lens(draft);

        let (defensive_dc, concentration_bonus) = match lens.horizon.concentration {
            ConcentrationLens::CasterCheck => (
                15i32.saturating_add((req.spell_level as i32).saturating_mul(2)),
                req.caster_level
                    .saturating_add(req.casting_ability_mod)
                    .saturating_add(combat_casting_bonus)
                    .saturating_add(req.defensive_casting_penalty),
            ),
            ConcentrationLens::SkillOnDemand => (
                15i32.saturating_add(req.spell_level as i32),
                req.skill_concentration_bonus
                    .saturating_add(combat_casting_bonus)
                    .saturating_add(req.defensive_casting_penalty),
            ),
        };

        let (defensive_check_total, spell_cast_succeeded) = match req.defensive_d20 {
            Some(die) => {
                if !(1..=20).contains(&die) {
                    return Err(EngineError::invalid_input(
                        "Spell Combat defensive Concentration d20 must be between 1 and 20",
                    ));
                }
                let total = (die as i32).saturating_add(concentration_bonus);
                (Some(total), total >= defensive_dc)
            }
            None => (None, true),
        };

        let includes_spellstrike_attack = spell_cast_succeeded
            && req.spellstrike_adapter.as_ref().is_some_and(|adapter| {
                adapter.can_channel(req.delivery, req.is_touch_spell, req.magus_level)
            });
        let total_weapon_attacks = req
            .base_iterative_attacks
            .saturating_add(u32::from(includes_spellstrike_attack));

        Ok(SpellCombatResolution {
            action_cost: ActionEconomyCost::FullRound,
            total_attack_penalty,
            spell_combat_base_penalty,
            defensive_concentration_bonus: req.defensive_casting_penalty,
            defensive_dc,
            concentration_bonus,
            defensive_check_total,
            spell_cast_succeeded,
            total_weapon_attacks,
            includes_spellstrike_attack,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::abstract_values::CritProfile;
    use pcgen_core::coords::LensId;
    use pcgen_core::rule_lens::RuleLens;
    use pcgen_core::weapon_modes::{CreatureSize, WeaponUsageMode};
    use pcgen_core::CompiledRulePack;

    fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>, ctx: &str) -> T {
        match res {
            Ok(v) => v,
            Err(err) => panic!("{ctx}: {err}"),
        }
    }

    fn pf1_engine() -> (Engine, CharacterDraft) {
        let mut pack = CompiledRulePack::default();
        pack.rule_lenses
            .insert(LensId::new("pf1_core"), RuleLens::pf1_core());
        pack.default_lens_id = Some(LensId::new("pf1_core"));
        let draft = CharacterDraft {
            active_lens_id: Some(LensId::new("pf1_core")),
            ..Default::default()
        };
        (Engine::new(pack), draft)
    }

    fn keen_scimitar() -> WeaponSpec {
        WeaponSpec {
            id: "keen_scimitar".to_string(),
            name: "Keen Scimitar".to_string(),
            base_damage: DiceTerm::dice_only(1, 6),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(3, 1, 0), // 15-20 under non-stacking
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: true,
                },
            ],
        }
    }

    fn heavy_pick() -> WeaponSpec {
        WeaponSpec {
            id: "heavy_pick".to_string(),
            name: "Heavy Pick".to_string(),
            base_damage: DiceTerm::dice_only(1, 6),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::QUADRUPLE, // x4 weapon crit!
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["piercing".to_string()],
            modes: vec![WeaponUsageMode::MeleeOneHanded],
        }
    }

    #[test]
    fn magus_spellstrike_inherits_weapon_threat_fixes_spell_crit_x2_and_holds_on_miss() {
        let (engine, draft) = pf1_engine();
        let adapter = magus_spellstrike_adapter();

        // 1. Keen Scimitar rolls natural 15 -> threatens crit via weapon profile (15-20)!
        // Shocking Grasp (5d6, rolled 18) crits at x2 -> 36; Scimitar (5+4=9) crits at x2 -> 18.
        let crit_hit = must_ok(
            engine.resolve_spellstrike(
                &draft,
                &SpellstrikeRequest {
                    adapter: adapter.clone(),
                    weapon: keen_scimitar(),
                    delivery: AttackDelivery::Melee,
                    class_level: 5,
                    is_touch_spell: true,
                    attack_d20: 15,
                    attack_bonus: 10,
                    target_ac: 20,
                    confirm_d20: Some(14),
                    weapon_rolled_dice: 5,
                    weapon_flat_bonus: 4,
                    spell_name: "Shocking Grasp".to_string(),
                    spell_dice: DiceTerm::dice_only(5, 6),
                    spell_rolled_dice: 18,
                    spell_metamagic: Vec::new(),
                },
            ),
            "scimitar spellstrike crit",
        );
        assert!(crit_hit.weapon_hit);
        assert_eq!(crit_hit.threat_min_roll, 15);
        assert!(crit_hit.critical_threatened);
        assert!(crit_hit.critical_confirmed);
        assert_eq!(crit_hit.weapon_damage, 18);
        assert_eq!(crit_hit.spell_damage, 36);
        assert_eq!(crit_hit.total_damage, 54);
        assert!(crit_hit.spell_discharged);
        assert!(!crit_hit.charge_held);

        // 2. Heavy Pick (x4 crit): weapon damage multiplies x4, spell damage STILL multiplies x2!
        let pick_crit = must_ok(
            engine.resolve_spellstrike(
                &draft,
                &SpellstrikeRequest {
                    adapter: adapter.clone(),
                    weapon: heavy_pick(),
                    delivery: AttackDelivery::Melee,
                    class_level: 5,
                    is_touch_spell: true,
                    attack_d20: 20,
                    attack_bonus: 10,
                    target_ac: 20,
                    confirm_d20: Some(15),
                    weapon_rolled_dice: 5,
                    weapon_flat_bonus: 3,
                    spell_name: "Shocking Grasp".to_string(),
                    spell_dice: DiceTerm::dice_only(5, 6),
                    spell_rolled_dice: 15,
                    spell_metamagic: Vec::new(),
                },
            ),
            "heavy pick spellstrike crit",
        );
        assert_eq!(pick_crit.weapon_damage, 32); // 8 * 4
        assert_eq!(pick_crit.spell_damage, 30); // 15 * 2 (NEVER x4!)

        // 3. Miss holds the touch charge without discharging!
        let miss = must_ok(
            engine.resolve_spellstrike(
                &draft,
                &SpellstrikeRequest {
                    adapter: adapter.clone(),
                    weapon: keen_scimitar(),
                    delivery: AttackDelivery::Melee,
                    class_level: 5,
                    is_touch_spell: true,
                    attack_d20: 2,
                    attack_bonus: 8,
                    target_ac: 25,
                    confirm_d20: None,
                    weapon_rolled_dice: 4,
                    weapon_flat_bonus: 4,
                    spell_name: "Shocking Grasp".to_string(),
                    spell_dice: DiceTerm::dice_only(5, 6),
                    spell_rolled_dice: 15,
                    spell_metamagic: Vec::new(),
                },
            ),
            "spellstrike miss holds charge",
        );
        assert!(!miss.weapon_hit);
        assert!(!miss.spell_discharged);
        assert!(miss.charge_held);
        assert_eq!(miss.total_damage, 0);

        // 3b. Eldritch Archer ranged Spellstrike miss expends the spell (never holds a touch charge).
        let longbow = WeaponSpec {
            id: "longbow".to_string(),
            name: "Composite Longbow".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::TRIPLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["piercing".to_string()],
            modes: vec![WeaponUsageMode::Projectile {
                range_increment: 110,
                composite_cap: Some(2),
            }],
        };
        let ranged_miss = must_ok(
            engine.resolve_spellstrike(
                &draft,
                &SpellstrikeRequest {
                    adapter: eldritch_archer_spellstrike_adapter(),
                    weapon: longbow,
                    delivery: AttackDelivery::Projectile,
                    class_level: 2,
                    is_touch_spell: true,
                    attack_d20: 3,
                    attack_bonus: 5,
                    target_ac: 20,
                    confirm_d20: None,
                    weapon_rolled_dice: 5,
                    weapon_flat_bonus: 2,
                    spell_name: "Scorching Ray".to_string(),
                    spell_dice: DiceTerm::dice_only(4, 6),
                    spell_rolled_dice: 14,
                    spell_metamagic: Vec::new(),
                },
            ),
            "ranged spellstrike miss expends spell",
        );
        assert!(!ranged_miss.weapon_hit);
        assert!(!ranged_miss.charge_held);
        assert!(ranged_miss.spell_discharged);
        assert_eq!(ranged_miss.total_damage, 0);

        // 4. Magus level 1 cannot Spellstrike (unlocks at level 2); non-touch spell rejected.
        assert!(engine
            .resolve_spellstrike(
                &draft,
                &SpellstrikeRequest {
                    adapter,
                    weapon: keen_scimitar(),
                    delivery: AttackDelivery::Melee,
                    class_level: 1,
                    is_touch_spell: true,
                    attack_d20: 15,
                    attack_bonus: 5,
                    target_ac: 15,
                    confirm_d20: None,
                    weapon_rolled_dice: 4,
                    weapon_flat_bonus: 2,
                    spell_name: "Shocking Grasp".to_string(),
                    spell_dice: DiceTerm::dice_only(1, 6),
                    spell_rolled_dice: 4,
                    spell_metamagic: Vec::new(),
                },
            )
            .is_err());
    }

    #[test]
    fn magus_spell_combat_enforces_free_hand_topology_and_pf1_defensive_casting() {
        let (engine, draft) = pf1_engine();

        // TwoHanded grip MUST fail Spell Combat (no free hand to cast)!
        let two_handed_err = engine.resolve_spell_combat(
            &draft,
            &SpellCombatRequest {
                weapon: keen_scimitar(),
                delivery: AttackDelivery::Melee,
                wield_topology: WieldTopology::TwoHanded,
                magus_level: 6,
                spell_name: "Shocking Grasp".to_string(),
                spell_level: 1,
                is_touch_spell: true,
                caster_level: 6,
                casting_ability_mod: 4,
                defensive_casting_penalty: 2,
                has_combat_casting: true,
                skill_concentration_bonus: 0,
                defensive_d20: Some(5),
                base_iterative_attacks: 1,
                spellstrike_adapter: Some(magus_spellstrike_adapter()),
            },
        );
        assert!(two_handed_err.is_err());

        // OneHanded grip + Spellstrike + 2-point defensive penalty:
        // PF1 defensive DC = 15 + 2*1 = 17.
        // Concentration = CL(6) + Mod(4) + CombatCasting(4) + Tradeoff(2) = +16.
        // Roll 5 + 16 = 21 >= 17 -> succeeds! Total attacks = 1 iterative + 1 Spellstrike = 2 at -4.
        let ok = must_ok(
            engine.resolve_spell_combat(
                &draft,
                &SpellCombatRequest {
                    weapon: keen_scimitar(),
                    delivery: AttackDelivery::Melee,
                    wield_topology: WieldTopology::OneHanded,
                    magus_level: 6,
                    spell_name: "Shocking Grasp".to_string(),
                    spell_level: 1,
                    is_touch_spell: true,
                    caster_level: 6,
                    casting_ability_mod: 4,
                    defensive_casting_penalty: 2,
                    has_combat_casting: true,
                    skill_concentration_bonus: 0,
                    defensive_d20: Some(5),
                    base_iterative_attacks: 1,
                    spellstrike_adapter: Some(magus_spellstrike_adapter()),
                },
            ),
            "valid spell combat with spellstrike",
        );
        assert_eq!(ok.action_cost, ActionEconomyCost::FullRound);
        assert_eq!(ok.total_attack_penalty, 4);
        assert_eq!(ok.defensive_dc, 17);
        assert_eq!(ok.concentration_bonus, 16);
        assert_eq!(ok.defensive_check_total, Some(21));
        assert!(ok.spell_cast_succeeded);
        assert!(ok.includes_spellstrike_attack);
        assert_eq!(ok.total_weapon_attacks, 2);
    }
}
