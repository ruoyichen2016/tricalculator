//! Phase 4 (critical hit confirmation, Strength damage, weapon DR-bypass
//! traits, favored enemy) and Phase 6 (Planar Attack, final physical damage
//! assembly, DR mitigation, poison hit, mantle energy packets, and HP
//! application).

use super::conditions::{condition, immune};
use super::reductions::{
    physical_after_dr_with_closure, physical_reduction_to_dr_rule, weapon_traits_to_bypass_atoms,
    DrEditionClosure,
};
use super::weapon_attack::{PreparedWeaponAttack, WeaponDeliveryContext, WeaponHitResolution};
use super::weapon_roll::{AttackCommitOutcome, AttackModifiers, HitResolution};
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, combat::*, tactics::LuckyAttackPhase};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct CriticalOutcome {
    pub critical: bool,
    pub multiplier: i64,
    pub rolled: i64,
}

pub(super) struct WeaponTraitsOutcome {
    pub traits: BTreeSet<WeaponTrait>,
    pub silver_penalty: i64,
    pub favored_enemy: i32,
}

fn parse_crit_multiplier(eq: &pcgen_core::EquipmentDefinition) -> EngineResult<i64> {
    eq.crit_mult
        .as_deref()
        .ok_or_else(|| EngineError::rule_data("Critical multiplier unavailable"))?
        .trim_start_matches('x')
        .parse::<i64>()
        .map_err(|_| EngineError::rule_data("Invalid critical multiplier"))
}

fn checked_add_energy_damage(base: i64, extra: i64) -> EngineResult<i64> {
    base.checked_add(extra)
        .ok_or_else(|| EngineError::overflow("Combined weapon and mantle energy damage overflow"))
}

fn compute_str_damage(
    ctx: &WeaponDeliveryContext<'_>,
    prepared: &PreparedWeaponAttack,
) -> EngineResult<i32> {
    let strength = (*prepared
        .snap
        .stats
        .get("STR")
        .ok_or_else(|| EngineError::missing_evidence("STR unavailable"))?
        - 10)
        .div_euclid(2);
    let str_damage = if let Some((primary, sole_weapon)) = ctx.natural {
        if strength <= 0 {
            strength
        } else if !primary {
            strength / 2
        } else if sole_weapon {
            strength * 3 / 2
        } else {
            strength
        }
    } else if ctx.manufactured_off_hand && strength > 0 {
        strength / 2
    } else if ctx.setup.two_handed
        && !prepared.unarmed
        && !ctx.flurry_attack
        && strength > 0
        && !crate::weapon_finesse::is_two_hand_power_ineligible_equipment(ctx.eq)
    {
        strength * 3 / 2
    } else {
        strength
    };
    Ok(str_damage)
}

fn resolve_lurk_planar_damage(
    lurk_planar: Option<LurkPlanarAttack>,
    state: &ClassPlay,
    target: &str,
    facts: &mut Vec<String>,
) -> EngineResult<i64> {
    let Some(augment) = lurk_planar else {
        return Ok(0);
    };
    let roll = augment.roll.as_ref().ok_or_else(|| {
        EngineError::missing_evidence(
            "Record Planar Attack target alignment and actual dice before resolving a qualifying hit",
        )
    })?;
    if roll.target != target
        || roll.seconds != state.scene.encounter.seconds
        || roll.source.trim().is_empty()
        || !matches!(roll.alignment.as_str(), "good" | "evil" | "neutral")
    {
        return Err(EngineError::rule_failure(
            "Planar Attack target/alignment evidence is stale or belongs to another target",
        ));
    }
    if state
        .scene
        .actor_evil
        .get(target)
        .is_some_and(|evil| *evil != (roll.alignment == "evil"))
    {
        return Err(EngineError::rule_failure(
            "Reconcile changed Planar Attack target alignment",
        ));
    }
    let count = if augment.alignment == roll.alignment {
        2 + augment.power_points
    } else {
        0
    };
    if roll.dice.len() != count as usize || roll.dice.iter().any(|die| !(1..=6).contains(die)) {
        return Err(EngineError::invalid_input(
            "Planar Attack requires its actual source-allocated d6 results",
        ));
    }
    let amount = roll.dice.iter().map(|die| i64::from(*die)).sum::<i64>();
    facts.push(format!(
        "Planar Attack: selected {} creatures, actual target {}; {count}d6 totals {amount}. Extra dice do not multiply on a critical; physical DR still applies. Source: {}",
        augment.alignment, roll.alignment, roll.source
    ));
    Ok(amount)
}

impl Engine {
    pub(super) fn resolve_critical_hit(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
        modifiers: &AttackModifiers,
        hit: &HitResolution,
        commit: &mut AttackCommitOutcome,
    ) -> EngineResult<CriticalOutcome> {
        let target = &ctx.strike.target;
        let threat = 21
            - ctx
                .eq
                .crit_range
                .ok_or_else(|| EngineError::rule_data("Weapon critical range unavailable"))?;
        let mult = parse_crit_multiplier(ctx.eq)?;
        let critical = if commit.attack_roll as i32 >= threat
            && !immune(&commit.state, target, BodyImmunity::CriticalHits)
            && (!hit.target_incorporeal || hit.ghost_strike)
        {
            let die = ctx
                .strike
                .confirmation_roll
                .filter(|n| (1..=20).contains(n))
                .ok_or_else(|| {
                    EngineError::missing_evidence("Weapon threat requires confirmation d20")
                })?;
            let fate_confirmation = if ctx.ranged.is_none() {
                self.consume_divine_mind_fate(
                    d,
                    &mut commit.state,
                    crate::mantle_fate::DivineMindFateCheck {
                        recipient: "self",
                        roll: pcgen_core::magic::FateAuraRoll::MeleeConfirmation,
                        subject: target,
                        die,
                        event: &format!("melee-confirmation:{}:{target}", d.class_play.revision),
                        save: None,
                    },
                    &mut commit.facts,
                )?
            } else {
                0
            };
            let confirmation_bonus = commit.bonus - commit.fate_attack - prepared.granted_fate
                + fate_confirmation
                + crate::divine_mind::critical_confirmation_bonus(d, "self", &mut commit.facts);
            let die = crate::swashbuckler::lucky_attack_roll(
                d,
                &mut commit.state,
                crate::swashbuckler::LuckyAttackRoll {
                    queued: commit.lucky.as_ref(),
                    target,
                    phase: LuckyAttackPhase::Confirmation,
                    original: die,
                    bonus: confirmation_bonus,
                    ac: modifiers.ac,
                },
                &mut commit.facts,
            )?;
            die == 20
                || die != 1
                    && i64::from(die) + i64::from(confirmation_bonus) >= i64::from(modifiers.ac)
        } else {
            false
        };
        let n = prepared.dice_count;
        let sides = prepared.dice_sides;
        let rolled = if critical {
            ctx.strike
                .critical_dice_roll
                .filter(|r| (n * mult..=n * sides * mult).contains(r))
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Confirmed critical requires the full multiplied weapon dice total",
                    )
                })?
        } else {
            ctx.strike.weapon_dice_roll
        };
        let multiplier = if critical { mult } else { 1 };
        Ok(CriticalOutcome {
            critical,
            multiplier,
            rolled,
        })
    }

    pub(super) fn build_weapon_traits_and_favored_enemy(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
        commit: &mut AttackCommitOutcome,
    ) -> EngineResult<WeaponTraitsOutcome> {
        let mut traits = BTreeSet::new();
        if let Some(augment) = commit.lurk.aligned.take() {
            let alignment = match augment.alignment.as_str() {
                "good" => WeaponTrait::Good,
                "evil" => WeaponTrait::Evil,
                _ => {
                    return Err(EngineError::invalid_input(
                        "Invalid imported Lurk Aligned Attack choice",
                    ))
                }
            };
            traits.insert(alignment);
            commit.facts.push(format!(
                "Lurk Aligned Attack: {alignment:?} for this attack's damage reduction only; activation alignment {}, source {}.",
                augment.owner_alignment, augment.source
            ));
        }
        for (tag, kind) in [
            ("Bludgeoning", WeaponTrait::Bludgeoning),
            ("Piercing", WeaponTrait::Piercing),
            ("Slashing", WeaponTrait::Slashing),
        ] {
            if ctx.eq.type_tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                traits.insert(kind);
            }
        }
        if traits.is_empty() {
            return Err(EngineError::rule_data(
                "RAW physical weapon damage types unavailable",
            ));
        }
        let aura_traits = crate::divine_mind::weapon_aura_traits(d, "self");
        if !aura_traits.is_empty() {
            commit.facts.push(format!(
                "Divine Mind weapon aura: DR bypass traits {aura_traits:?}; no item enhancement, attack bonus or extra damage granted."
            ));
            traits.extend(aura_traits);
        }
        if ctx.setup.enhancement >= 1 {
            traits.insert(WeaponTrait::Magic);
        }
        if ctx.setup.enhancement >= 6 {
            traits.insert(WeaponTrait::Epic);
        }
        if prepared.unarmed {
            if prepared.monk_dice.is_some() {
                commit.facts.push(format!(
                    "Monk unarmed damage: {}d{}, full Strength modifier",
                    prepared.dice_count, prepared.dice_sides
                ));
            }
            let ki = self.monk_ki_strike_traits(d);
            if !ki.is_empty() {
                traits.extend(ki);
                commit.facts.push(
                    "Ki Strike applies to this unarmed attack's damage-reduction bypass.".into(),
                );
            }
        }
        traits.extend(ctx.setup.alignments.iter().copied());
        match ctx.setup.material {
            WeaponMaterial::Silver => {
                traits.insert(WeaponTrait::Silver);
            }
            WeaponMaterial::ColdIron => {
                traits.insert(WeaponTrait::ColdIron);
            }
            WeaponMaterial::Adamantine => {
                traits.insert(WeaponTrait::Adamantine);
            }
            _ => {}
        }
        let silver_penalty = i64::from(
            ctx.setup.material == WeaponMaterial::Silver
                && (traits.contains(&WeaponTrait::Slashing)
                    || traits.contains(&WeaponTrait::Piercing)),
        );
        let favored_enemy = self.favored_enemy_weapon_damage_bonus(
            d,
            &pcgen_core::favored_enemy::EnemyIdentity {
                creature_type: prepared.target_creature_type.clone(),
                subtypes: d
                    .class_play
                    .scene
                    .actor_subtypes
                    .get(&ctx.strike.target)
                    .cloned()
                    .unwrap_or_default(),
            },
        )?;
        if favored_enemy != 0 {
            commit
                .facts
                .push(format!("Favored enemy weapon damage +{favored_enemy}"));
        }
        Ok(WeaponTraitsOutcome {
            traits,
            silver_penalty,
            favored_enemy,
        })
    }

    fn apply_mantle_energy_packets(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        prepared: &PreparedWeaponAttack,
        mut amount: i64,
        facts: &mut Vec<String>,
    ) -> EngineResult<i64> {
        let mut energy_packets = BTreeMap::new();
        if ctx.natural.is_none() && !prepared.unarmed {
            if let Some((energy, extra)) = crate::divine_mind::weapon_energy(d, "self")? {
                energy_packets.insert(energy, extra);
            }
        }
        if crate::divine_mind::focused_mantle_element(d)
            == Some(pcgen_core::magic::MantleElement::Fire)
        {
            *energy_packets
                .entry(pcgen_core::magic::Energy::Fire)
                .or_insert(0) += 1;
        }
        for (energy, extra) in energy_packets {
            if prepared.nonlethal_weapon {
                return Err(EngineError::not_implemented("Lethal mantle energy on a nonlethal weapon strike still requires mixed-damage event integration"));
            }
            let protections = self.encounter_protections(d, &ctx.strike.target)?;
            let extra = crate::encounter_health::energy_after_resistance(
                &protections,
                energy,
                extra,
                facts,
            );
            facts.push(format!(
                "Native mantle {energy:?} packet after resistance {extra}, added after physical DR without critical multiplication; same-type mantle contributions aggregated before resistance"
            ));
            amount = checked_add_energy_damage(amount, extra)?;
        }
        Ok(amount)
    }

    pub(super) fn resolve_and_apply_weapon_damage(
        &self,
        d: &CharacterDraft,
        ctx: &WeaponDeliveryContext<'_>,
        hit: &WeaponHitResolution<'_>,
        commit: &mut AttackCommitOutcome,
    ) -> EngineResult<i64> {
        let prepared = hit.prepared;
        let modifiers = hit.modifiers;
        let crit = hit.crit;
        let traits_outcome = hit.traits_outcome;
        let precision = hit.precision;
        let target = &ctx.strike.target;
        let str_damage = compute_str_damage(ctx, prepared)?;
        let insightful = crate::swashbuckler::insightful_strike(
            d,
            &prepared.snap,
            ctx.eq,
            ctx.natural.is_some(),
            target,
        )?;
        let draconic_power = if ctx.ranged.is_none() {
            i64::from(crate::dragon_aura::bonus(
                self.pack(),
                d,
                "self",
                pcgen_core::dragon_aura::DraconicAura::Power,
            ))
        } else {
            0
        };
        if insightful > 0 {
            commit.facts.push(format!(
                "Insightful Strike: +{insightful} Intelligence damage with this finesse-eligible weapon, in addition to Strength; ordinary flat-damage critical multiplication applies"
            ));
        }
        let pain_bonus = crate::divine_mind::wounded_weapon_bonus(d, "self", target)?;
        if pain_bonus > 0 {
            commit.facts.push("Pain and Suffering aura: +1 weapon damage against a foe already below maximum HP before this hit; ordinary flat critical multiplication applies.".into());
        }
        let planar_damage = resolve_lurk_planar_damage(
            commit.lurk.planar.take(),
            &commit.state,
            target,
            &mut commit.facts,
        )?;
        let weapon_spec = if ctx.natural.is_none() {
            self.favored_soul_weapon_specialization_bonus(
                d,
                ctx.eq,
                prepared.snap.base_attack_bonus,
            )
        } else {
            0
        };
        let flat_damage = i64::from(str_damage)
            + i64::from(modifiers.power_damage)
            + i64::from(ctx.setup.enhancement)
            + i64::from(modifiers.target_damage)
            + i64::from(modifiers.point_blank)
            + i64::from(traits_outcome.favored_enemy)
            + i64::from(modifiers.smite.damage)
            + i64::from(modifiers.ascetic_bonus)
            + i64::from(weapon_spec)
            + i64::from(commit.lurk.solid_damage)
            + i64::from(pain_bonus)
            + draconic_power
            + i64::from(insightful)
            + i64::from(modifiers.kiai_bonus)
            - i64::from(crate::hexblade::curse_penalty(&d.class_play, "self"))
            + i64::from(crate::paladin::mount_death_penalty(d))
            - traits_outcome.silver_penalty;
        let sickened_penalty = if condition(&commit.state, "self", "sickened") {
            2 * crit.multiplier
        } else {
            0
        };
        let damage = (crit.rolled + flat_damage * crit.multiplier - sickened_penalty)
            .saturating_add(precision.skirmish)
            .saturating_add(precision.sudden_strike)
            .saturating_add(precision.sneak_attack)
            .saturating_add(planar_damage)
            .max(1);
        let mut rules = self.encounter_physical_reductions(d, target)?;
        let elements = crate::mantle_elements_aura::capture(d, "self", target)?;
        crate::mantle_elements_aura::apply(
            elements.as_ref(),
            target,
            &mut rules,
            &mut commit.facts,
        )?;
        let dr_rules: Vec<_> = rules.iter().map(physical_reduction_to_dr_rule).collect();
        let bypass_atoms = weapon_traits_to_bypass_atoms(&traits_outcome.traits);
        let closure = resolve_draft_dr_closure(self.pack(), d);
        let after_dr = physical_after_dr_with_closure(
            &dr_rules,
            &bypass_atoms,
            ctx.setup.enhancement as i32,
            closure,
            modifiers.smite.bypass_dr,
            damage,
            &mut commit.facts,
        );
        let amount = if prepared.nonlethal_weapon
            && immune(&commit.state, target, BodyImmunity::NonlethalDamage)
        {
            commit.facts.push("Target nonlethal immunity prevents the physical damage event and damage-dependent riders; the weapon hit itself remains a hit.".into());
            0
        } else {
            after_dr
        };
        if ctx.natural.is_none() {
            self.resolve_poisoned_hit(
                &mut commit.state,
                &ctx.setup.equipment,
                target,
                amount,
                &mut commit.facts,
            );
        }
        let amount =
            self.apply_mantle_energy_packets(d, ctx, prepared, amount, &mut commit.facts)?;
        if amount > 0 {
            if ctx.ranged.is_none() {
                commit
                    .state
                    .combat
                    .tactics
                    .wounded_in_melee
                    .insert(target.clone());
            }
            if prepared.nonlethal_weapon {
                crate::encounter_health::apply_nonlethal_damage(
                    &mut commit.state,
                    target,
                    u32::try_from(amount)
                        .map_err(|_| EngineError::overflow("Nonlethal weapon damage overflow"))?,
                    &ctx.setup.equipment,
                    &mut commit.facts,
                )?;
            } else {
                let fort =
                    self.effective_save_bonus(d, target, pcgen_core::magic::SaveKind::Fortitude)?;
                crate::encounter_health::apply_damage(
                    self,
                    d,
                    &mut commit.state,
                    crate::encounter_health::DamagePacket {
                        target,
                        damage: amount,
                        massive: ctx.strike.spell.massive_roll,
                        fort,
                    },
                    &mut commit.facts,
                )?;
            }
        }
        Ok(amount)
    }
}

pub(crate) fn resolve_draft_dr_closure(
    pack: &pcgen_core::CompiledRulePack,
    d: &CharacterDraft,
) -> DrEditionClosure {
    let base_lens = d
        .active_lens_id
        .as_ref()
        .and_then(|id| pack.rule_lenses.get(id))
        .cloned()
        .unwrap_or_else(|| pack.active_rule_lens());
    DrEditionClosure::from_horizon_lens(d.effective_horizon_lens(&base_lens.horizon))
}

#[cfg(test)]
mod weapon_damage_tests {
    use super::*;
    use crate::CharacterSnapshot;
    use pcgen_core::coords::LensId;
    use pcgen_core::rule_lens::{HorizonLens, RuleLens};
    use pcgen_core::tactics::MeleeStrike;
    use pcgen_core::{CompiledRulePack, EquipmentDefinition};

    fn sample_prepared_with_str(str_score: i32) -> PreparedWeaponAttack {
        let mut snap = CharacterSnapshot::default();
        snap.stats.insert("STR".to_string(), str_score);
        PreparedWeaponAttack {
            granted_fate: 0,
            snap,
            unarmed: false,
            monk_unarmed: false,
            default_nonlethal: false,
            nonlethal_weapon: false,
            mode_penalty: 0,
            monk_dice: None,
            dice_count: 1,
            dice_sides: 8,
            distance_feet: 5,
            target_body: TargetBody::Living,
            target_creature_type: "Humanoid".to_string(),
        }
    }

    #[test]
    fn energy_damage_overflow_maps_to_arithmetic_overflow_error() {
        assert!(matches!(
            checked_add_energy_damage(i64::MAX, 1),
            Err(EngineError::ArithmeticOverflow(_))
        ));
    }

    #[test]
    fn compute_str_damage_denies_1_5x_str_for_rapier_and_light_weapons_in_two_handed_grip() {
        let prepared = sample_prepared_with_str(18); // STR +4 (1H = +4, 2H = +6)
        let strike = MeleeStrike {
            target: "ogre".to_string(),
            roll: 12,
            confirmation_roll: None,
            weapon_dice_roll: 5,
            critical_dice_roll: None,
            spell: Default::default(),
        };
        let setup_2h = WeaponSetup {
            equipment: "weapon".to_string(),
            enhancement: 0,
            masterwork: false,
            two_handed: true,
            material: WeaponMaterial::Ordinary,
            alignments: Vec::new(),
        };

        // Longsword 2H -> 1.5x STR (+6)
        let mut longsword = EquipmentDefinition::new("longsword", "Longsword");
        longsword.wield = Some("OneHanded".to_string());
        longsword.type_tags = vec![
            "Weapon".to_string(),
            "Melee".to_string(),
            "Slashing".to_string(),
        ];
        let ctx_ls = WeaponDeliveryContext {
            strike: &strike,
            iterative: 0,
            flurry_attack: false,
            setup: &setup_2h,
            eq: &longsword,
            manufactured_off_hand: false,
            natural: None,
            ranged: None,
        };
        assert_eq!(compute_str_damage(&ctx_ls, &prepared), Ok(6));

        // Rapier 2H -> DENIED 1.5x STR -> stays 1x STR (+4)!
        let mut rapier = EquipmentDefinition::new("rapier", "Rapier");
        rapier.wield = Some("OneHanded".to_string());
        rapier.type_tags = vec![
            "Weapon".to_string(),
            "Melee".to_string(),
            "Piercing".to_string(),
        ];
        let ctx_rapier = WeaponDeliveryContext {
            eq: &rapier,
            ..ctx_ls
        };
        assert_eq!(compute_str_damage(&ctx_rapier, &prepared), Ok(4));

        // Light Dagger 2H -> DENIED 1.5x STR -> stays 1x STR (+4)!
        let mut dagger = EquipmentDefinition::new("dagger", "Dagger");
        dagger.wield = Some("Light".to_string());
        dagger.type_tags = vec![
            "Weapon".to_string(),
            "Melee".to_string(),
            "Piercing".to_string(),
        ];
        let ctx_dagger = WeaponDeliveryContext {
            eq: &dagger,
            ..ctx_ls
        };
        assert_eq!(compute_str_damage(&ctx_dagger, &prepared), Ok(4));
    }

    #[test]
    fn resolve_draft_dr_closure_honors_active_lens_id_and_horizon_override() {
        let mut pack = CompiledRulePack {
            default_lens_id: Some(LensId::new("dnd35")),
            ..Default::default()
        };
        pack.rule_lenses
            .insert(LensId::new("dnd30"), RuleLens::dnd30());
        pack.rule_lenses
            .insert(LensId::new("dnd35"), RuleLens::dnd35());
        pack.rule_lenses
            .insert(LensId::new("pf1_core"), RuleLens::pf1_core());

        let mut draft = CharacterDraft::default();
        assert_eq!(
            resolve_draft_dr_closure(&pack, &draft),
            DrEditionClosure::Dnd35Strict
        );

        // Character selects PF1 core lens on a default 3.5e pack (with horizon_lens == None).
        draft.active_lens_id = Some(LensId::new("pf1_core"));
        assert_eq!(
            resolve_draft_dr_closure(&pack, &draft),
            DrEditionClosure::Pf1EnhancementClosure
        );

        // Character selects D&D 3.0e lens on a default 3.5e pack (with horizon_lens == None).
        draft.active_lens_id = Some(LensId::new("dnd30"));
        assert_eq!(
            resolve_draft_dr_closure(&pack, &draft),
            DrEditionClosure::Dnd30Enhancement
        );

        // Explicit per-character horizon_lens override takes highest precedence over active_lens_id.
        draft.horizon_lens = Some(HorizonLens::pf1_core());
        assert_eq!(
            resolve_draft_dr_closure(&pack, &draft),
            DrEditionClosure::Pf1EnhancementClosure
        );
    }
}
