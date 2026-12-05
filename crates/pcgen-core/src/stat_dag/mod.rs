//! Two-tier residual `StatDAG` domain primitives.
//!
//! Submodules:
//! - [`bonus`]: Exact `BonusType` stacking, 3-way Natural Armor, `BonusType::Trait`,
//!   `AmplifyBonusType` (*Fate's Favored*), and `ChannelSnapshot` / `AcProjection`.
//! - [`equipment`]: 3-branch equipment topology (`equip.armor`, `equip.shield`, `equip.load`).
//! - [`ability`]: `Nonability` + `AbilityRouter` with anti-double-dip enforcement.
//! - [`guards`]: Transitive `StandingGuard`s, live reactive feat suspension, and
//!   `ConditionSuppressionMask`.
//! - [`scaling`]: Staggered Weapon Training (`wt.global_delta` + AWT) and semantic
//!   `ScalingTrackId` evaluation.
//! - [`graph`]: Two-tier residual `StatDag` + `StatDagOverlay` topological evaluator.

pub mod ability;
pub mod bonus;
pub mod equipment;
pub mod graph;
pub mod guards;
pub mod scaling;

pub use ability::{
    AbilityBlock, AbilityKind, AbilityRouteKind, AbilityRouteRule, AbilityRouter,
    AbilityScoreValue, AbilityTarget, RoutedContribution, SuppressedAbilityDuplicate,
    TargetRoutingSnapshot,
};
pub use bonus::{
    AcProjection, AmplifyBonusType, BonusType, ChannelBucket, ChannelModifier, ChannelSnapshot,
    NaturalArmorBreakdown,
};
pub use equipment::{
    encumbered_land_speed, ArmorBranchSnapshot, ArmorBranchSpec, ArmorCategory, EquipmentSnapshot,
    EquipmentTopology, LoadBranchSnapshot, LoadBranchSpec, LoadCategory, ShieldBranchSnapshot,
    ShieldBranchSpec, ShieldKind,
};
pub use graph::{
    ChannelDerivation, ChannelSpec, ChannelTerm, StatDag, StatDagError, StatDagOverlay,
    StatDagSnapshot, CHANNEL_AC, CHANNEL_BAB, CHANNEL_EQUIP_ACP, CHANNEL_EQUIP_ARMOR_ACP,
    CHANNEL_EQUIP_ARMOR_MAX_DEX, CHANNEL_EQUIP_LOAD_ACP, CHANNEL_EQUIP_LOAD_MAX_DEX,
    CHANNEL_EQUIP_MAX_DEX, CHANNEL_EQUIP_SHIELD_ACP, CHANNEL_EQUIP_SHIELD_MAX_DEX,
    CHANNEL_EQUIP_SHIELD_TOWER_ATK, CHANNEL_EQUIP_SPEED, CHANNEL_FORT, CHANNEL_HP_MAX,
    CHANNEL_HP_PER_HD, CHANNEL_HP_TEMP, CHANNEL_REFLEX, CHANNEL_WILL,
};
pub use guards::{
    evaluate_guard_nodes, ActiveCondition, ConditionBits, ConditionSuppressionMask,
    GuardEvalContext, GuardEvaluation, GuardGraphError, GuardNode, NodeStatus, StandingGuard,
    SuppressionEffect, SuspensionReason,
};
pub use scaling::{
    AdvancedWeaponTrainingOption, ScalingTrackSnapshot, ScalingTrackSpec, TrackBoost,
    TrackBoostKind, TrackFrameContribution, WeaponTrainingGroup, WeaponTrainingSnapshot,
    WeaponTrainingSpec, WeaponTrainingTick, WT_GLOBAL_DELTA_CHANNEL, WT_MAX_BONUS_CHANNEL,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::{ChannelId, ScalingTrackId};
    use crate::rational::Rational;

    #[test]
    fn stat_dag_end_to_end_three_branch_equipment_ac_and_natural_armor() {
        // Fighter 7 (Armor Training 2) with DEX 18 (+4), Full Plate (+9+1, max_dex 1+2=3),
        // Tower Shield (+4+1, max_dex 2, acp -10), Medium Load (max_dex 3, acp -3),
        // plus 3-way Natural Armor (Base max(2, 4)=4, Increase 1+2=3, Enhancement max(2, 3)=3 => 10)
        // and Deflection +2 + Dodge +1.
        let mut dag = StatDag {
            character_hd: 7,
            abilities: AbilityBlock::from_scores(18, 18, 14, 10, 10, 10),
            equipment: EquipmentTopology {
                armor: ArmorBranchSpec {
                    category: ArmorCategory::Heavy,
                    base_ac: 9,
                    enhancement_bonus: 1,
                    base_acp: -6,
                    base_max_dex: Some(1),
                    acp_reduction: 2,
                    max_dex_increase: 2,
                    ignore_speed_penalty: true,
                },
                shield: ShieldBranchSpec {
                    kind: ShieldKind::Tower,
                    base_ac: 4,
                    enhancement_bonus: 1,
                    base_acp: -10,
                    base_max_dex: Some(2),
                    acp_reduction: 0,
                    max_dex_increase: 0,
                    waive_tower_attack_penalty: false,
                },
                load: LoadBranchSpec {
                    category: LoadCategory::Medium,
                    ignore_speed_penalty: false,
                },
                base_land_speed: 30,
                wield_topology: crate::weapon_modes::WieldTopology::OneHanded,
            },
            ..StatDag::default()
        };

        let ac = ChannelId::new(CHANNEL_AC);
        dag.add_modifier(
            ac.clone(),
            ChannelModifier::new("race:na", "Racial NA", BonusType::NaturalArmorBase, 2),
        );
        dag.add_modifier(
            ac.clone(),
            ChannelModifier::new("poly:na", "Form NA", BonusType::NaturalArmorBase, 4),
        );
        dag.add_modifier(
            ac.clone(),
            ChannelModifier::new("dd:na1", "DD +1", BonusType::NaturalArmorIncrease, 1),
        );
        dag.add_modifier(
            ac.clone(),
            ChannelModifier::new("dd:na2", "DD +2", BonusType::NaturalArmorIncrease, 2),
        );
        dag.add_modifier(
            ac.clone(),
            ChannelModifier::new(
                "amulet:na",
                "Amulet +2",
                BonusType::NaturalArmorEnhancement,
                2,
            ),
        );
        dag.add_modifier(
            ac.clone(),
            ChannelModifier::new(
                "spell:barkskin",
                "Barkskin +3",
                BonusType::NaturalArmorEnhancement,
                3,
            ),
        );
        dag.add_modifier(
            ac.clone(),
            ChannelModifier::new("ring:prot", "Ring +2", BonusType::Deflection, 2),
        );
        dag.add_modifier(
            ac,
            ChannelModifier::new("feat:dodge", "Dodge", BonusType::Dodge, 1),
        );

        let snap = match dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("eval failed: {err}"),
        };

        // Equipment channels reflect isolated branches
        assert_eq!(
            snap.channel_total(&ChannelId::new(CHANNEL_EQUIP_ARMOR_ACP)),
            -4
        );
        assert_eq!(
            snap.channel_total(&ChannelId::new(CHANNEL_EQUIP_SHIELD_ACP)),
            -10
        );
        assert_eq!(
            snap.channel_total(&ChannelId::new(CHANNEL_EQUIP_LOAD_ACP)),
            -3
        );
        assert_eq!(snap.channel_total(&ChannelId::new(CHANNEL_EQUIP_ACP)), -14);
        assert_eq!(
            snap.channel_total(&ChannelId::new(CHANNEL_EQUIP_MAX_DEX)),
            2
        );
        assert_eq!(snap.channel_total(&ChannelId::new(CHANNEL_EQUIP_SPEED)), 20);
        assert_eq!(
            snap.channel_total(&ChannelId::new(CHANNEL_EQUIP_SHIELD_TOWER_ATK)),
            -2
        );

        // AC: 10 + 10 (armor) + 5 (shield) + 2 (DEX capped by Tower Shield!) + 10 (3-way NA) + 2 (Defl) + 1 (Dodge) = 40
        assert_eq!(snap.ac_projection.natural_armor.base, 4);
        assert_eq!(snap.ac_projection.natural_armor.increase, 3);
        assert_eq!(snap.ac_projection.natural_armor.enhancement, 3);
        assert_eq!(snap.ac_projection.natural_armor.total, 10);
        assert_eq!(snap.ac_projection.total, 40);
        // Touch AC excludes armor (10), shield (5), and all three NA buckets (10): 10 + 2 + 2 + 1 = 15
        assert_eq!(snap.ac_projection.touch, 15);
        // Flat-footed excludes capped DEX (+2) and Dodge (+1): 40 - 3 = 37
        assert_eq!(snap.ac_projection.flat_footed, 37);
    }

    #[test]
    fn stat_dag_end_to_end_undead_nonability_and_natures_whispers_vs_scaled_fist() {
        let mut abilities = AbilityBlock::from_scores(14, 10, 10, 12, 14, 20);
        abilities.set(AbilityKind::Con, AbilityScoreValue::Nonability);

        let mut router = AbilityRouter::undead_defaults();
        router.add_rule(AbilityRouteRule::replace_primary(
            "oracle:natures_whispers",
            "Nature's Whispers",
            AbilityTarget::ArmorClass,
            AbilityKind::Cha,
            false,
        ));
        router.add_rule(
            AbilityRouteRule::add_modifier(
                "monk:scaled_fist",
                "Scaled Fist AC",
                AbilityTarget::ArmorClass,
                AbilityKind::Cha,
                BonusType::Untyped,
            )
            .with_guard("monk.unarmored"),
        );

        let mut dag = StatDag {
            character_hd: 6,
            abilities,
            ability_router: router,
            ..StatDag::default()
        };
        dag.add_guard_node(
            GuardNode::new("monk.unarmored", "Unarmored").with_standing_guard(StandingGuard::All(
                vec![
                    StandingGuard::ArmorAtMost {
                        max_category: ArmorCategory::None,
                    },
                    StandingGuard::ShieldAtMost {
                        max_kind: ShieldKind::None,
                    },
                    StandingGuard::LoadAtMost {
                        max_load: LoadCategory::Light,
                    },
                ],
            )),
        );
        // Feat requiring CON 13 must suspend on Undead CON = Nonability!
        dag.add_guard_node(GuardNode::new("feat.diehard", "Diehard").with_prereq(
            StandingGuard::AbilityAtLeast {
                ability: AbilityKind::Con,
                min_score: 13,
            },
        ));
        dag.define_channel(ChannelSpec::derived(
            ChannelId::new(CHANNEL_HP_MAX),
            30,
            ChannelDerivation::WeightedSum {
                terms: vec![ChannelTerm::scaled(ChannelId::new(CHANNEL_HP_PER_HD), 6, 1)],
            },
        ));
        dag.define_channel(ChannelSpec::constant(ChannelId::new(CHANNEL_FORT), 2));

        let snap = match dag.evaluate_base() {
            Ok(s) => s,
            Err(err) => panic!("undead eval failed: {err}"),
        };
        assert!(!snap.is_node_active("feat.diehard"));
        assert!(snap.is_node_active("monk.unarmored"));
        // Undead CON = Nonability routes HP/HD (+5 CHA), Fort (+5 CHA), Concentration (+5 CHA)
        assert_eq!(snap.channel_total(&ChannelId::new(CHANNEL_HP_PER_HD)), 5);
        assert_eq!(snap.channel_total(&ChannelId::new(CHANNEL_HP_MAX)), 60);
        assert_eq!(snap.channel_total(&ChannelId::new(CHANNEL_FORT)), 7);
        assert_eq!(
            snap.channel_total(&ChannelId::new("magic.concentration")),
            5
        );
        // AC = 10 + 5 (Nature's Whispers CHA) ONLY; Scaled Fist CHA is suppressed against double-dip!
        assert_eq!(snap.ac_projection.total, 15);
        let ac_route = match snap.ability_routing.get(&AbilityTarget::ArmorClass) {
            Some(r) => r,
            None => panic!("expected AC routing"),
        };
        assert_eq!(ac_route.suppressed_duplicates.len(), 1);
    }

    #[test]
    fn stat_dag_end_to_end_weapon_training_gloves_fates_favored_and_unbreakable_heart() {
        let mut dag = StatDag {
            character_hd: 17,
            weapon_training: WeaponTrainingSpec {
                groups: vec![
                    WeaponTrainingGroup::new("heavy_blades", 5),
                    WeaponTrainingGroup::new("bows", 9),
                    WeaponTrainingGroup::new("polearms", 13),
                    WeaponTrainingGroup::new("close", 17),
                ],
                bonus_ticks: vec![
                    WeaponTrainingTick::new(9),
                    WeaponTrainingTick::new(13),
                    WeaponTrainingTick::new(17),
                ],
                awt_options: vec![AdvancedWeaponTrainingOption::new(
                    "awt:warrior_spirit",
                    "Warrior Spirit",
                    13,
                )],
            },
            ..StatDag::default()
        };

        // Fate's Favored + Unbreakable Heart guarded stance (requires NOT effectively Confused)
        dag.add_amplifier(AmplifyBonusType::fates_favored());
        dag.add_guard_node(
            GuardNode::new("stance.clear_mind", "Clear Mind Stance")
                .with_standing_guard(StandingGuard::NotCondition {
                    mask: ConditionBits::CONFUSED,
                })
                .with_flag("clear_mind_active"),
        );

        // Scaling tracks: split wizard table_level vs caster_level + Ur-Priest raw > HD
        let mut wiz_table = ScalingTrackSpec::new(ScalingTrackId::magic_table_level("wizard"));
        let mut wiz_cl = ScalingTrackSpec::new(ScalingTrackId::magic_caster_level("wizard"));
        for lvl in 1..=10 {
            wiz_table.add_frame_rate(lvl, "class:wizard", Rational::ONE);
            wiz_cl.add_frame_rate(lvl, "class:wizard", Rational::ONE);
        }
        wiz_cl.add_boost(TrackBoost::hd_capped(
            "trait:magical_knack",
            "Magical Knack",
            Rational::from_integer(2),
        ));
        dag.add_scaling_track(wiz_table);
        dag.add_scaling_track(wiz_cl);

        // Encounter overlay: Gloves of Dueling (+2 wt.global_delta), Divine Favor (+3 Luck to save.will),
        // Enemy Prayer (-1 Luck to save.fort), Confused (5 rounds) suppressed by Unbreakable Heart (2 rounds)!
        let mut overlay = StatDagOverlay::default();
        overlay.add_modifier(
            ChannelId::new(WT_GLOBAL_DELTA_CHANNEL),
            ChannelModifier::new(
                "item:gloves_of_dueling",
                "Gloves of Dueling",
                BonusType::Untyped,
                2,
            ),
        );
        overlay.add_modifier(
            ChannelId::new(CHANNEL_WILL),
            ChannelModifier::new("spell:divine_favor", "Divine Favor", BonusType::Luck, 3),
        );
        overlay.add_modifier(
            ChannelId::new(CHANNEL_FORT),
            ChannelModifier::new("spell:prayer_foe", "Prayer Penalty", BonusType::Luck, -1),
        );
        overlay
            .conditions_overlay
            .apply_condition(ActiveCondition::new(
                "spell:confusion",
                ConditionBits::CONFUSED,
                "Confusion",
                1,
                Some(5),
            ));
        overlay
            .conditions_overlay
            .add_suppression(SuppressionEffect::unbreakable_heart(Some(2)));

        let snap = match dag.evaluate_with_overlay(&overlay) {
            Ok(s) => s,
            Err(err) => panic!("eval failed: {err}"),
        };

        // Weapon training with Gloves of Dueling: +6 / +5 / +4 / +3
        assert_eq!(
            snap.channel_total(&ChannelId::new("wt.group.heavy_blades")),
            6
        );
        assert_eq!(snap.channel_total(&ChannelId::new("wt.group.bows")), 5);
        assert_eq!(snap.channel_total(&ChannelId::new("wt.group.polearms")), 4);
        assert_eq!(snap.channel_total(&ChannelId::new("wt.group.close")), 3);
        assert_eq!(snap.channel_total(&ChannelId::new(WT_MAX_BONUS_CHANNEL)), 6);

        // Fate's Favored amplified positive Luck (+3 -> +4 on Will), did NOT soften -1 Luck on Fort!
        assert_eq!(snap.channel_total(&ChannelId::new(CHANNEL_WILL)), 4);
        assert_eq!(snap.channel_total(&ChannelId::new(CHANNEL_FORT)), -1);

        // Unbreakable Heart suppresses Confused -> Clear Mind Stance stays Active!
        assert!(snap.conditions.is_suppressed(ConditionBits::CONFUSED));
        assert!(snap.is_node_active("stance.clear_mind"));

        // Split magic tracks: table_level = 10, caster_level = 12 (Magical Knack within HD 17)
        assert_eq!(
            snap.channel_total(&ChannelId::new("track.magic.wizard.table_level")),
            10
        );
        assert_eq!(
            snap.channel_total(&ChannelId::new("track.magic.wizard.caster_level")),
            12
        );

        // Advance 2 rounds: Unbreakable Heart expires while Confusion still has 3 rounds -> stance suspends!
        overlay.conditions_overlay.advance_rounds(2);
        let snap_after = match dag.evaluate_with_overlay(&overlay) {
            Ok(s) => s,
            Err(err) => panic!("eval after rounds failed: {err}"),
        };
        assert!(snap_after
            .effective_conditions
            .intersects(ConditionBits::CONFUSED));
        assert!(!snap_after.is_node_active("stance.clear_mind"));
    }
}
