//! Engine-core bridge for the 3-stratum acyclic [`SubordinateEntity`] model.
//!
//! Connects [`pcgen_core::subordinates::evaluate_three_stratum`] to `Engine`
//! character evaluation so Animal Companions, Familiars, Eidolons, Mounts,
//! Cohorts, Phantoms, and Bonded Weapons evaluate strictly against Stratum 1
//! resting master statistics with zero circularity during encounter overlays
//! (such as Barbarian *Rage*).

use crate::draft::CharacterDraft;
use crate::engine::Engine;
use crate::snapshot::CompanionSnapshot;
use pcgen_core::coords::{ChannelId, ScalingTrackId};
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::rational::Rational;
use pcgen_core::slot_algebra::SlotPayload;
use pcgen_core::stat_dag::{
    AbilityBlock, ChannelDerivation, ChannelSpec, ChannelTerm, EquipmentTopology, ScalingTrackSpec,
    StatDag, StatDagOverlay, CHANNEL_BAB, CHANNEL_HP_MAX, CHANNEL_HP_PER_HD,
};
use pcgen_core::subordinates::{
    evaluate_three_stratum, MasterBaseSaves, SubordinateEntity, SubordinateError, SubordinateKind,
    SubordinateSnapshot, ThreeStratumEvaluation,
};
use pcgen_core::CompiledRulePack;
use std::collections::BTreeMap;

const CHANNEL_FORT_BASE: &str = "save.fort.base";
const CHANNEL_REFLEX_BASE: &str = "save.reflex.base";
const CHANNEL_WILL_BASE: &str = "save.will.base";

/// Resting Stratum 1 inputs extracted from a master character before applying
/// subordinate passive grants or encounter overlays (such as *Rage*).
#[derive(Debug, Clone, Default)]
pub struct MasterStratumInputs {
    pub character_hd: u32,
    pub stats: BTreeMap<String, i32>,
    pub base_hp: i32,
    pub base_bab: i32,
    pub base_saves: MasterBaseSaves,
    pub scaling_tracks: Vec<ScalingTrackSpec>,
    pub equipment: EquipmentTopology,
}

/// Construct a Stratum 1 resting master [`StatDag`] from [`MasterStratumInputs`].
///
/// When `character_hd > 0`, `combat.hp.max` is derived from `combat.hp.per_hd * HD`
/// seeded with the non-Constitution rolled base HP so Stratum 1 reproduces `base_hp`
/// exactly while Stratum 3 overlays modifying CON (e.g. *Barbarian Rage*) flow
/// cleanly into Stratum 3 without feeding back into Stratum 2 subordinates.
pub fn build_master_base_stat_dag(inputs: &MasterStratumInputs) -> StatDag {
    let str_score = inputs.stats.get("STR").copied().unwrap_or(10);
    let dex_score = inputs.stats.get("DEX").copied().unwrap_or(10);
    let con_score = inputs.stats.get("CON").copied().unwrap_or(10);
    let int_score = inputs.stats.get("INT").copied().unwrap_or(10);
    let wis_score = inputs.stats.get("WIS").copied().unwrap_or(10);
    let cha_score = inputs.stats.get("CHA").copied().unwrap_or(10);

    let mut dag = StatDag {
        character_hd: inputs.character_hd,
        abilities: AbilityBlock::from_scores(
            str_score, dex_score, con_score, int_score, wis_score, cha_score,
        ),
        equipment: inputs.equipment.clone(),
        ..StatDag::default()
    };

    dag.define_channel(ChannelSpec::constant(
        ChannelId::new(CHANNEL_BAB),
        inputs.base_bab,
    ));
    dag.define_channel(ChannelSpec::constant(
        ChannelId::new(CHANNEL_FORT_BASE),
        inputs.base_saves.fort,
    ));
    dag.define_channel(ChannelSpec::constant(
        ChannelId::new(CHANNEL_REFLEX_BASE),
        inputs.base_saves.reflex,
    ));
    dag.define_channel(ChannelSpec::constant(
        ChannelId::new(CHANNEL_WILL_BASE),
        inputs.base_saves.will,
    ));

    if inputs.character_hd > 0 {
        let resting_con_mod = (con_score - 10).div_euclid(2);
        let rolled_base = inputs
            .base_hp
            .saturating_sub((inputs.character_hd as i32).saturating_mul(resting_con_mod));
        dag.define_channel(ChannelSpec::derived(
            ChannelId::new(CHANNEL_HP_MAX),
            rolled_base,
            ChannelDerivation::WeightedSum {
                terms: vec![ChannelTerm::scaled(
                    ChannelId::new(CHANNEL_HP_PER_HD),
                    inputs.character_hd as i32,
                    1,
                )],
            },
        ));
    } else {
        dag.define_channel(ChannelSpec::constant(
            ChannelId::new(CHANNEL_HP_MAX),
            inputs.base_hp,
        ));
    }

    for track in &inputs.scaling_tracks {
        dag.add_scaling_track(track.clone());
    }
    dag
}

/// Derive semantic master [`ScalingTrackSpec`] progressions across advancement frames
/// from lifted `SlotTree` `SlotPayload::ScalingTrackGrant` nodes in `pack`.
///
/// Multiple sources granting rates on the same frame automatically coalesce via
/// `ScalingTrackSpec::add_frame_rate` (e.g. *Sacred Huntsmaster* + *Ravener Hunter*
/// coalescing to `1xLvl` instead of `2xLvl`).
pub fn derive_scaling_tracks_from_pack_and_draft(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> Vec<ScalingTrackSpec> {
    let mut specs: BTreeMap<ScalingTrackId, ScalingTrackSpec> = BTreeMap::new();
    let mut class_level_counts: BTreeMap<String, u32> = BTreeMap::new();

    for (idx, frame) in draft.advancement.iter().enumerate() {
        let char_level = if frame.character_level > 0 {
            frame.character_level
        } else {
            (idx + 1) as u32
        };
        for lane in &frame.lanes {
            let class_key = lane.class_id.to_ascii_lowercase();
            let class_level = {
                let entry = class_level_counts.entry(class_key).or_insert(0);
                *entry = entry.saturating_add(1);
                *entry
            };
            let Some(tree) = pack.slot_tree_for_class(&lane.class_id) else {
                continue;
            };
            for node in tree.nodes.values() {
                if node.unlock_level > class_level {
                    continue;
                }
                if let SlotPayload::ScalingTrackGrant(grant) = &node.payload {
                    let spec = specs
                        .entry(grant.track_id.clone())
                        .or_insert_with(|| ScalingTrackSpec::new(grant.track_id.clone()));
                    if grant.startup != Rational::ZERO && spec.startup == Rational::ZERO {
                        spec.startup = grant.startup;
                    }
                    let source_id = format!("class:{}:{}", lane.class_id, node.path.as_str());
                    spec.add_frame_rate(char_level, source_id, grant.rate);
                }
            }
        }
    }

    specs.into_values().collect()
}

/// Execute 3-stratum acyclic evaluation for `subordinates` from `master_inputs`
/// and an optional live `encounter_overlay`.
pub fn evaluate_character_subordinates(
    master_inputs: &MasterStratumInputs,
    subordinates: &[SubordinateEntity],
    encounter_overlay: &StatDagOverlay,
) -> Result<ThreeStratumEvaluation, SubordinateError> {
    let master_dag = build_master_base_stat_dag(master_inputs);
    evaluate_three_stratum(&master_dag, subordinates, encounter_overlay)
}

/// Project an evaluated Stratum 2 [`SubordinateSnapshot`] into the sheet-facing
/// [`CompanionSnapshot`] shape without losing HP, BAB, saves, hardness, or grants.
pub fn project_subordinate_to_companion_snapshot(sub: &SubordinateSnapshot) -> CompanionSnapshot {
    let companion_type = match sub.kind {
        SubordinateKind::AnimalCompanion => "Animal Companion",
        SubordinateKind::Familiar => "Familiar",
        SubordinateKind::Eidolon => "Eidolon",
        SubordinateKind::Mount => "Mount",
        SubordinateKind::Cohort => "Cohort",
        SubordinateKind::Phantom => "Phantom",
        SubordinateKind::BondedWeapon => "Bonded Weapon",
    };

    let mut abilities = sub.active_master_grant_ids.clone();
    for flag in &sub.stat_snapshot.active_flags {
        if !abilities.contains(flag) {
            abilities.push(flag.clone());
        }
    }

    let mut stat_adjustments = BTreeMap::new();
    stat_adjustments.insert("HP".to_string(), sub.effective_hp);
    stat_adjustments.insert("BAB".to_string(), sub.effective_bab);
    stat_adjustments.insert("Fort".to_string(), sub.effective_base_saves.fort);
    stat_adjustments.insert("Reflex".to_string(), sub.effective_base_saves.reflex);
    stat_adjustments.insert("Will".to_string(), sub.effective_base_saves.will);
    if let Some(hardness) = sub.effective_hardness {
        stat_adjustments.insert("Hardness".to_string(), hardness as i32);
    }

    CompanionSnapshot {
        animal_statistics: None,
        bonus_tricks: 0,
        companion_type: companion_type.to_string(),
        master_level: sub.effective_level.max(0) as u32,
        race_id: Some(sub.name.clone()),
        hit_dice_bonus: sub.stat_snapshot.character_hd as i32,
        spell_resistance: None,
        abilities,
        armor_class_bonus: sub.stat_snapshot.ac_projection.natural_armor.total,
        stat_adjustments,
        traits: pcgen_core::CreatureTraits::default(),
    }
}

impl Engine {
    /// Extract resting Stratum 1 [`MasterStratumInputs`] for `draft` by evaluating
    /// the master without subordinate grants or encounter Rage overlays.
    pub fn master_stratum1_inputs(&self, draft: &CharacterDraft) -> MasterStratumInputs {
        let mut resting = draft.clone();
        resting.subordinates.clear();
        resting.class_play.scene.encounter.rage = None;
        resting.encounter_ledger = EncounterLedger::default();

        let snap = self.evaluate(&resting);
        let base_saves = if let Some(plan) = &snap.gestalt {
            MasterBaseSaves {
                fort: plan.frames.iter().map(|f| f.fortitude_increment).sum(),
                reflex: plan.frames.iter().map(|f| f.reflex_increment).sum(),
                will: plan.frames.iter().map(|f| f.will_increment).sum(),
            }
        } else {
            match crate::bab::derive_base_saves(self.pack(), &resting, &snap.variables) {
                Ok(base) => MasterBaseSaves {
                    fort: base
                        .get(&pcgen_core::SaveKind::Fortitude)
                        .copied()
                        .unwrap_or(0),
                    reflex: base
                        .get(&pcgen_core::SaveKind::Reflex)
                        .copied()
                        .unwrap_or(0),
                    will: base.get(&pcgen_core::SaveKind::Will).copied().unwrap_or(0),
                },
                Err(_) => MasterBaseSaves::default(),
            }
        };
        let scaling_tracks = derive_scaling_tracks_from_pack_and_draft(self.pack(), &resting);
        let equipment = self.build_equipment_topology_for_draft(&resting, &snap.equipment);

        MasterStratumInputs {
            character_hd: snap.total_level,
            stats: snap.stats,
            base_hp: snap.hit_points,
            base_bab: snap.base_attack_bonus,
            base_saves,
            scaling_tracks,
            equipment,
        }
    }

    /// Evaluate all [`SubordinateEntity`] records on `draft` under the 3-stratum
    /// acyclic law against Stratum 1 resting master statistics and `encounter_overlay`.
    pub fn evaluate_subordinates_three_stratum(
        &self,
        draft: &CharacterDraft,
        encounter_overlay: &StatDagOverlay,
    ) -> Result<ThreeStratumEvaluation, SubordinateError> {
        let inputs = self.master_stratum1_inputs(draft);
        evaluate_character_subordinates(&inputs, &draft.subordinates, encounter_overlay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::abstract_values::{BabGrade, ContainerKind, SaveGrade};
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::domain::ClassDefinition;
    use pcgen_core::facet_mask::FacetMask;
    use pcgen_core::slot_algebra::{
        ChassisSpec, SaveGrades, ScalingTrackGrant, SlotNode, SlotTree,
    };
    use pcgen_core::stat_dag::{AbilityKind, BonusType, ChannelModifier, CHANNEL_HP_TEMP};
    use pcgen_core::subordinates::SubordinateHpRule;

    fn sample_barbarian_pack_and_draft() -> (CompiledRulePack, CharacterDraft) {
        let mut pack = CompiledRulePack::default();
        let mut barb = ClassDefinition::new("Barbarian", "Barbarian");
        barb.hit_die = "12".to_string();
        barb.skill_points_per_level = 4;
        pack.classes.insert("Barbarian".to_string(), barb);
        let mut draft = CharacterDraft {
            name: "Grom".to_string(),
            stats: BTreeMap::from([
                ("STR".to_string(), 18),
                ("DEX".to_string(), 14),
                ("CON".to_string(), 14),
                ("INT".to_string(), 10),
                ("WIS".to_string(), 10),
                ("CHA".to_string(), 10),
            ]),
            ..CharacterDraft::default()
        };
        for level in 1..=4 {
            draft.advancement.push(AdvancementFrame::new(
                level,
                vec![AdvancementLane::primary("Barbarian", level, 8, 0)],
            ));
        }
        (pack, draft)
    }

    #[test]
    fn engine_three_stratum_toad_familiar_and_rage_remains_strictly_acyclic() {
        let (pack, mut draft) = sample_barbarian_pack_and_draft();
        draft
            .subordinates
            .push(SubordinateEntity::toad_familiar("fam:toad", "Ribbit"));

        let engine = Engine::new(pack);

        // Resting evaluation: 4 levels * (8 rolled + 2 CON) = 40 base HP.
        // Toad HP = floor(40 / 2) = 20; Master Final HP = 40 + 3 = 43.
        let resting =
            match engine.evaluate_subordinates_three_stratum(&draft, &StatDagOverlay::default()) {
                Ok(v) => v,
                Err(err) => panic!("resting subordinate eval failed: {err}"),
            };
        assert_eq!(resting.stratum_1_master_base.master_base_hp, 40);
        let toad_resting = match resting.stratum_2_subordinates.get("fam:toad") {
            Some(s) => s,
            None => panic!("missing toad snapshot"),
        };
        assert_eq!(toad_resting.effective_hp, 20);
        assert_eq!(resting.stratum_3_master_effective_hp, 43);

        // Rage overlay (+4 Morale CON => +2 HP/HD = +8 HP, plus +6 Temp HP):
        // Toad HP MUST stay 20 (reads Stratum 1 = 40, never Stratum 3 = 51)!
        let mut rage = StatDagOverlay::default();
        rage.add_modifier(
            AbilityKind::Con.score_channel_id(),
            ChannelModifier::new("rage:con", "Rage CON", BonusType::Morale, 4),
        );
        rage.add_modifier(
            ChannelId::new(CHANNEL_HP_TEMP),
            ChannelModifier::new("rage:temp", "Temp HP", BonusType::Untyped, 6),
        );
        let raging = match engine.evaluate_subordinates_three_stratum(&draft, &rage) {
            Ok(v) => v,
            Err(err) => panic!("raging subordinate eval failed: {err}"),
        };
        assert_eq!(raging.stratum_1_master_base.master_base_hp, 40);
        let toad_raging = match raging.stratum_2_subordinates.get("fam:toad") {
            Some(s) => s,
            None => panic!("missing raging toad snapshot"),
        };
        assert_eq!(toad_raging.effective_hp, 20);
        assert_eq!(raging.stratum_3_master_effective_hp, 51);
        assert_eq!(raging.stratum_3_master_temp_hp, 6);

        // Full Engine::evaluate projects toad into companions and applies +3 HP + Alertness!
        let snap = engine.evaluate(&draft);
        assert_eq!(snap.hit_points, 43);
        assert!(snap.active_abilities.iter().any(|a| a == "feat.alertness"));
        assert!(snap
            .companions
            .iter()
            .any(|c| c.companion_type == "Familiar"
                && c.race_id.as_deref() == Some("Ribbit")
                && c.stat_adjustments.get("HP") == Some(&20)));

        // Proximity toggle: toad out of arm's reach loses Alertness but keeps +3 HP!
        draft.subordinates[0].within_master_reach = false;
        let far_snap = engine.evaluate(&draft);
        assert_eq!(far_snap.hit_points, 43);
        assert!(!far_snap
            .active_abilities
            .iter()
            .any(|a| a == "feat.alertness"));
    }

    #[test]
    fn coalesced_pet_scaling_track_from_lifted_slot_trees_never_double_counts() {
        let mut pack = CompiledRulePack::default();
        let chassis = ChassisSpec {
            container_kind: ContainerKind::BaseClass,
            hit_die: 8,
            bab_grade: BabGrade::Medium,
            save_grades: SaveGrades::new(SaveGrade::Good, SaveGrade::Poor, SaveGrade::Good),
            skill_points: 6,
            class_skills: FacetMask::SURVIVAL,
        };
        let mut tree = SlotTree::new("Inquisitor", chassis);
        let grant_a = SlotNode::new(
            "features.sacred_huntsmaster_pet",
            1,
            SlotPayload::ScalingTrackGrant(ScalingTrackGrant::new(
                ScalingTrackId::new("track.animal_companion"),
                Rational::ONE,
                Rational::ZERO,
            )),
        );
        let grant_b = SlotNode::new(
            "features.ravener_hunter_pet",
            1,
            SlotPayload::ScalingTrackGrant(ScalingTrackGrant::new(
                ScalingTrackId::new("track.animal_companion"),
                Rational::ONE,
                Rational::ZERO,
            )),
        );
        if let Err(err) = tree.insert_node(grant_a) {
            panic!("failed inserting grant_a: {err}");
        }
        if let Err(err) = tree.insert_node(grant_b) {
            panic!("failed inserting grant_b: {err}");
        }
        pack.slot_trees.insert("Inquisitor".to_string(), tree);

        let mut draft = CharacterDraft::default();
        for level in 1..=5 {
            draft.advancement.push(AdvancementFrame::new(
                level,
                vec![AdvancementLane::primary("Inquisitor", level, 6, 0)],
            ));
        }
        let wolf = SubordinateEntity::animal_companion(
            "ac:wolf",
            "Fenris",
            ScalingTrackId::new("track.animal_companion"),
            SubordinateHpRule::OwnHitDice {
                racial_hd_count: 5,
                hit_die_sides: 8,
                rolled_hp: 26,
                flat_bonus_hp: 0,
            },
            StatDag {
                character_hd: 5,
                abilities: AbilityBlock::from_scores(15, 16, 15, 2, 12, 6),
                ..StatDag::default()
            },
        );
        draft.subordinates.push(wolf);

        let engine = Engine::new(pack);
        let eval =
            match engine.evaluate_subordinates_three_stratum(&draft, &StatDagOverlay::default()) {
                Ok(v) => v,
                Err(err) => panic!("pet eval failed: {err}"),
            };
        let wolf_snap = match eval.stratum_2_subordinates.get("ac:wolf") {
            Some(s) => s,
            None => panic!("missing wolf snapshot"),
        };
        // Dual rate=1 grants on frames 1..=5 coalesce to effective_level = 5 (never 10!)
        assert_eq!(wolf_snap.effective_level, 5);
        assert_eq!(wolf_snap.effective_hp, 36);

        let projected = project_subordinate_to_companion_snapshot(wolf_snap);
        assert_eq!(projected.companion_type, "Animal Companion");
        assert_eq!(projected.master_level, 5);
        assert_eq!(projected.stat_adjustments.get("HP"), Some(&36));
    }

    #[test]
    fn master_stratum1_base_saves_exclude_cloak_and_feat_save_bonuses() {
        let (mut pack, mut draft) = sample_barbarian_pack_and_draft();
        pack.progressions.insert(
            "Barbarian".to_string(),
            pcgen_core::domain::ClassProgression {
                base_attack_bonus: vec![1, 2, 3, 4],
                fortitude: vec![2, 3, 3, 4],
                reflex: vec![0, 0, 1, 1],
                will: vec![0, 0, 1, 1],
                skill_points_per_level: 4,
                first_level_skill_points: 16,
                hit_die: "12".to_string(),
                skill_multiplier: 4,
                ..pcgen_core::domain::ClassProgression::default()
            },
        );
        // Add a Cloak of Resistance (+3 Resistance to all saves) and Great Fortitude (+2) via entities!
        pack.entities.push(pcgen_core::CompiledEntity {
            id: pcgen_core::EntityId::new("dnd35", "phb", "feat", "Great Fortitude"),
            category: pcgen_core::EntityCategory::Feat,
            name: "Great Fortitude".to_string(),
            type_tags: Vec::new(),
            effects: vec![
                pcgen_core::Effect {
                    phase: pcgen_core::EffectPhase::Feat,
                    condition: None,
                    action: pcgen_core::EffectAction::Modify {
                        modifier: pcgen_core::Modifier::add("SAVE.Fortitude", 2),
                    },
                    source: pcgen_core::Provenance::new("phb", "Great Fortitude"),
                },
                pcgen_core::Effect {
                    phase: pcgen_core::EffectPhase::Equipment,
                    condition: None,
                    action: pcgen_core::EffectAction::Modify {
                        modifier: pcgen_core::Modifier::add("SAVE.Fortitude,Reflex,Will", 3)
                            .typed("Resistance"),
                    },
                    source: pcgen_core::Provenance::new("dmg", "Cloak of Resistance +3"),
                },
            ],
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "PHB".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: Default::default(),
            metadata: Default::default(),
        });
        draft
            .abilities
            .push(("FEAT".to_string(), "Great Fortitude".to_string()));
        draft
            .subordinates
            .push(SubordinateEntity::toad_familiar("fam:toad", "Ribbit"));

        let engine = Engine::new(pack);
        // Master total saves include CON (+2) + Great Fortitude (+2) + Resistance (+3): Fort = 4+2+2+3 = 11.
        let master_snap = engine.evaluate(&draft);
        assert_eq!(master_snap.saves.get("Fortitude").copied(), Some(11));
        assert_eq!(master_snap.saves.get("Reflex").copied(), Some(6));
        assert_eq!(master_snap.saves.get("Will").copied(), Some(4));

        // Stratum 1 master_base_saves and Familiar effective_base_saves MUST strictly equal pure
        // class base saves (Barbarian 4: Fort +4, Ref +1, Will +1) with ZERO Cloak/feat leakage!
        let eval =
            match engine.evaluate_subordinates_three_stratum(&draft, &StatDagOverlay::default()) {
                Ok(v) => v,
                Err(err) => panic!("subordinate eval failed: {err}"),
            };
        assert_eq!(eval.stratum_1_master_base.master_base_saves.fort, 4);
        assert_eq!(eval.stratum_1_master_base.master_base_saves.reflex, 1);
        assert_eq!(eval.stratum_1_master_base.master_base_saves.will, 1);

        let toad = match eval.stratum_2_subordinates.get("fam:toad") {
            Some(s) => s,
            None => panic!("missing toad snapshot"),
        };
        assert_eq!(toad.effective_base_saves.fort, 4);
        assert_eq!(toad.effective_base_saves.reflex, 1);
        assert_eq!(toad.effective_base_saves.will, 1);
    }
}
