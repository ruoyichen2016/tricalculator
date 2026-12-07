use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
use pcgen_core::coords::{ClassFamilyId, CutId, FcbOptionId, LensId};
use pcgen_core::creature_body::{AbilityRule, HitDieTransform};
use pcgen_core::decisions::FcbChoice;
use pcgen_core::domain::{
    ClassDefinition, ClassProgression, EquipmentDefinition, RaceDefinition, SkillDefinition,
    TemplateDefinition, TemplateKind,
};
use pcgen_core::equipment::EquipSlot;
use pcgen_core::facet_mask::{CutSkillEntry, CutSpec, FacetMask};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::{
    AggLens, ConcentrationLens, ContestLens, CritStackLens, DrClosureLens, FavoredClassLens,
    FeatCadence, FrameLens, HorizonLens, PrCSaveLens, RuleLens, SkillCutLens, SkillRankModel,
};
use pcgen_core::weapon_modes::DieSizeChart;
use pcgen_core::{AttackProgression, CompiledRulePack, SaveProgression};
use pcgen_engine_core::{compare_draft_across_lenses, CharacterDraft};
use std::collections::BTreeMap;

fn make_cut_entry(
    id: &str,
    name: &str,
    facets: FacetMask,
    key_ability: &str,
    acp: bool,
) -> CutSkillEntry {
    CutSkillEntry {
        id: id.to_string(),
        name: name.to_string(),
        mask: facets,
        key_ability: key_ability.to_string(),
        armor_check_penalty: acp,
        trained_only: false,
        sub_track: None,
    }
}

fn build_test_pack() -> CompiledRulePack {
    let mut pack = CompiledRulePack::default();
    register_race_and_classes(&mut pack);
    register_skills_gear_and_templates(&mut pack);
    register_cuts_and_lenses(&mut pack);
    pack
}

fn register_race_and_classes(pack: &mut CompiledRulePack) {
    let mut human = RaceDefinition::new("Human", "Human");
    human.size = "Medium".to_string();
    human.speed_feet = 30;
    human.traits.race_type = Some("Humanoid".to_string());
    human.traits.subtypes = vec!["Human".to_string()];
    pack.races.insert("Human".to_string(), human);

    let mut rogue = ClassDefinition::new("Rogue", "Rogue");
    rogue.hit_die = "d8".to_string();
    rogue.attack_progression = AttackProgression::ThreeQuarter;
    rogue.fortitude = SaveProgression::Poor;
    rogue.reflex = SaveProgression::Good;
    rogue.will = SaveProgression::Poor;
    rogue.skill_points_per_level = 8;
    rogue.class_skills = vec![
        "Spot".to_string(),
        "Listen".to_string(),
        "Hide".to_string(),
        "Move Silently".to_string(),
        "Climb".to_string(),
    ];
    pack.classes.insert("Rogue".to_string(), rogue);

    let mut cleric = ClassDefinition::new("Cleric", "Cleric");
    cleric.hit_die = "d8".to_string();
    cleric.attack_progression = AttackProgression::ThreeQuarter;
    cleric.fortitude = SaveProgression::Good;
    cleric.reflex = SaveProgression::Poor;
    cleric.will = SaveProgression::Good;
    cleric.skill_points_per_level = 2;
    cleric.class_skills = vec!["Concentration".to_string(), "Spellcraft".to_string()];
    pack.classes.insert("Cleric".to_string(), cleric);

    let mut wizard = ClassDefinition::new("Wizard", "Wizard");
    wizard.hit_die = "d4".to_string();
    wizard.attack_progression = AttackProgression::Half;
    wizard.fortitude = SaveProgression::Poor;
    wizard.reflex = SaveProgression::Poor;
    wizard.will = SaveProgression::Good;
    wizard.skill_points_per_level = 2;
    wizard.class_skills = vec!["Concentration".to_string(), "Spellcraft".to_string()];
    pack.classes.insert("Wizard".to_string(), wizard);

    let mut loremaster = ClassDefinition::new("Loremaster", "Loremaster");
    loremaster.hit_die = "d4".to_string();
    loremaster.attack_progression = AttackProgression::Half;
    loremaster.fortitude = SaveProgression::Poor;
    loremaster.reflex = SaveProgression::Poor;
    loremaster.will = SaveProgression::Good;
    loremaster.is_prestige = true;
    loremaster.skill_points_per_level = 4;
    pack.classes.insert("Loremaster".to_string(), loremaster);

    pack.progressions.insert(
        "Rogue".to_string(),
        ClassProgression {
            base_attack_bonus: vec![0, 1, 2, 3, 3],
            fortitude: vec![0, 0, 1, 1, 1],
            reflex: vec![2, 3, 3, 4, 4],
            will: vec![0, 0, 1, 1, 1],
            skill_points_per_level: 8,
            first_level_skill_points: 32,
            levels_per_feat: 3,
            class_skills: vec!["Spot".to_string(), "Listen".to_string(), "Hide".to_string()],
            ..ClassProgression::default()
        },
    );
    pack.progressions.insert(
        "Cleric".to_string(),
        ClassProgression {
            base_attack_bonus: vec![0, 1, 2, 3, 3],
            fortitude: vec![2, 3, 3, 4, 4],
            reflex: vec![0, 0, 1, 1, 1],
            will: vec![2, 3, 3, 4, 4],
            skill_points_per_level: 2,
            first_level_skill_points: 8,
            levels_per_feat: 3,
            class_skills: vec!["Concentration".to_string(), "Spellcraft".to_string()],
            ..ClassProgression::default()
        },
    );
    pack.progressions.insert(
        "Wizard".to_string(),
        ClassProgression {
            base_attack_bonus: vec![0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5],
            fortitude: vec![0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3],
            reflex: vec![0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3],
            will: vec![2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7],
            skill_points_per_level: 2,
            first_level_skill_points: 8,
            levels_per_feat: 3,
            class_skills: vec!["Concentration".to_string(), "Spellcraft".to_string()],
            ..ClassProgression::default()
        },
    );
    pack.progressions.insert(
        "Loremaster".to_string(),
        ClassProgression {
            base_attack_bonus: vec![0, 1, 1],
            fortitude: vec![0, 0, 1],
            reflex: vec![0, 0, 1],
            will: vec![2, 3, 3],
            skill_points_per_level: 4,
            first_level_skill_points: 4,
            levels_per_feat: 3,
            ..ClassProgression::default()
        },
    );
}

fn register_skills_gear_and_templates(pack: &mut CompiledRulePack) {
    for (name, stat, acp) in [
        ("Spot", "WIS", false),
        ("Listen", "WIS", false),
        ("Hide", "DEX", true),
        ("Move Silently", "DEX", true),
        ("Climb", "STR", true),
        ("Concentration", "CON", false),
        ("Spellcraft", "INT", false),
    ] {
        let mut skill = SkillDefinition::new(name, name);
        skill.key_stat = Some(stat.to_string());
        skill.armor_check = acp;
        pack.skills.insert(name.to_string(), skill);
    }

    let mut longsword = EquipmentDefinition::new("Longsword", "Longsword");
    longsword.type_tags = vec!["Weapon".to_string(), "Melee".to_string()];
    longsword.wield = Some("OneHanded".to_string());
    longsword.damage = Some("1d8".to_string());
    longsword.crit_range = Some(2);
    longsword.crit_mult = Some("2".to_string());
    longsword.slot = EquipSlot::Weapon;
    pack.equipment.insert("Longsword".to_string(), longsword);

    let mut dagger = EquipmentDefinition::new("Dagger", "Dagger");
    dagger.type_tags = vec!["Weapon".to_string(), "Thrown".to_string()];
    dagger.wield = Some("Light".to_string());
    dagger.damage = Some("1d4".to_string());
    dagger.crit_range = Some(2);
    dagger.crit_mult = Some("2".to_string());
    dagger.slot = EquipSlot::OffHand;
    pack.equipment.insert("Dagger".to_string(), dagger);

    let mut lich = TemplateDefinition::new("Lich", "Lich");
    lich.kind = TemplateKind::Acquired;
    lich.level_adjustment = Some(4);
    lich.cr_adjustment = Some(2);
    lich.type_rewrite = Some("Undead".to_string());
    lich.hit_die_transform = HitDieTransform::OverrideAll(12);
    lich.ability_rules
        .insert("CON".to_string(), AbilityRule::Nonability);
    lich.ability_rules
        .insert("INT".to_string(), AbilityRule::Delta(2));
    lich.ability_rules
        .insert("WIS".to_string(), AbilityRule::Delta(2));
    lich.ability_rules
        .insert("CHA".to_string(), AbilityRule::Delta(2));
    lich.ability_adjustments.insert("INT".to_string(), 2);
    lich.ability_adjustments.insert("WIS".to_string(), 2);
    lich.ability_adjustments.insert("CHA".to_string(), 2);
    pack.templates.insert("Lich".to_string(), lich);
}

fn register_cuts_and_lenses(pack: &mut CompiledRulePack) {
    let cut_35 = CutSpec {
        id: CutId::new("dnd35"),
        name: "3.5e Core".to_string(),
        skills: vec![
            make_cut_entry("spot", "Spot", FacetMask::SPOT, "WIS", false),
            make_cut_entry("listen", "Listen", FacetMask::LISTEN, "WIS", false),
            make_cut_entry("hide", "Hide", FacetMask::HIDE, "DEX", true),
            make_cut_entry(
                "move_silently",
                "Move Silently",
                FacetMask::MOVE_SILENTLY,
                "DEX",
                true,
            ),
            make_cut_entry("climb", "Climb", FacetMask::CLIMB, "STR", true),
            make_cut_entry(
                "concentration",
                "Concentration",
                FacetMask::CONCENTRATION,
                "CON",
                false,
            ),
            make_cut_entry(
                "spellcraft",
                "Spellcraft",
                FacetMask::SPELLCRAFT,
                "INT",
                false,
            ),
        ],
    };
    let cut_pf1 = CutSpec {
        id: CutId::new("pf1_core"),
        name: "PF1 Core".to_string(),
        skills: vec![
            make_cut_entry(
                "perception",
                "Perception",
                FacetMask::PERCEPTION,
                "WIS",
                false,
            ),
            make_cut_entry("stealth", "Stealth", FacetMask::STEALTH, "DEX", true),
            make_cut_entry("climb", "Climb", FacetMask::CLIMB, "STR", true),
            make_cut_entry(
                "spellcraft",
                "Spellcraft",
                FacetMask::SPELLCRAFT,
                "INT",
                false,
            ),
        ],
    };
    let cut_unchained = CutSpec {
        id: CutId::new("pf1_unchained"),
        name: "PF1 Unchained 12-Skill".to_string(),
        skills: vec![
            make_cut_entry(
                "perception",
                "Perception",
                FacetMask::PERCEPTION,
                "WIS",
                false,
            ),
            make_cut_entry("stealth", "Stealth", FacetMask::STEALTH, "DEX", true),
            make_cut_entry(
                "athletics",
                "Athletics",
                FacetMask::CLIMB.union(FacetMask::SWIM),
                "STR",
                true,
            ),
        ],
    };

    pack.skill_cuts.insert(cut_35.id.clone(), cut_35);
    pack.skill_cuts.insert(cut_pf1.id.clone(), cut_pf1);
    pack.skill_cuts
        .insert(cut_unchained.id.clone(), cut_unchained);

    for lens in [
        RuleLens::dnd35(),
        RuleLens::pf1_core(),
        RuleLens::pf1_unchained(),
    ] {
        pack.rule_lenses.insert(lens.id.clone(), lens);
    }
    pack.default_lens_id = Some(LensId::new("dnd35"));
}

#[test]
fn compares_multiclass_draft_across_35e_pf1_core_and_pf1_unchained_without_mutation() {
    let pack = build_test_pack();
    let sixth = match Rational::new(1, 6) {
        Ok(r) => r,
        Err(err) => panic!("1/6 must be valid rational: {err}"),
    };
    let draft = CharacterDraft {
        id: "valeros-hybrid".to_string(),
        name: "Valeros Hybrid".to_string(),
        race_id: "Human".to_string(),
        stats: BTreeMap::from([
            ("STR".to_string(), 16),
            ("DEX".to_string(), 14),
            ("CON".to_string(), 12),
            ("INT".to_string(), 12),
            ("WIS".to_string(), 14),
            ("CHA".to_string(), 10),
        ]),
        advancement: vec![
            AdvancementFrame::new(1, vec![AdvancementLane::new("a", "Rogue", 1, 8, 0)]),
            AdvancementFrame::new(2, vec![AdvancementLane::new("a", "Cleric", 1, 6, 0)]),
            AdvancementFrame::new(3, vec![AdvancementLane::new("a", "Rogue", 2, 5, 0)]),
            AdvancementFrame::new(4, vec![AdvancementLane::new("a", "Cleric", 2, 5, 0)]),
            AdvancementFrame::new(5, vec![AdvancementLane::new("a", "Loremaster", 1, 3, 0)]),
        ],
        skills: BTreeMap::from([
            ("Spot".to_string(), 5.0),
            ("Hide".to_string(), 5.0),
            ("Climb".to_string(), 4.0),
            ("Spellcraft".to_string(), 5.0),
        ]),
        equipment: vec!["Longsword".to_string(), "Dagger".to_string()],
        fcb_choices: vec![
            FcbChoice {
                character_level: 1,
                class_family: ClassFamilyId::new("rogue"),
                option_id: FcbOptionId::new("talent"),
                slope: sixth,
                target: None,
            },
            FcbChoice {
                character_level: 3,
                class_family: ClassFamilyId::new("rogue"),
                option_id: FcbOptionId::new("talent"),
                slope: sixth,
                target: None,
            },
        ],
        ..CharacterDraft::default()
    };
    let draft_before = draft.clone();

    let lenses = vec![
        RuleLens::dnd35(),
        RuleLens::pf1_core(),
        RuleLens::pf1_unchained(),
    ];
    let report = match compare_draft_across_lenses(&pack, &draft, &lenses) {
        Ok(r) => r,
        Err(err) => panic!("compare_draft_across_lenses failed: {err}"),
    };

    assert_eq!(draft, draft_before, "draft must never be mutated");
    assert_eq!(report.columns.len(), 3);
    assert!(report.changed_count > 0);

    let col_35 = &report.columns[0];
    let col_pf1 = &report.columns[1];
    let col_unchained = &report.columns[2];

    // Tabular BAB (Rogue 2 = 1, Cleric 2 = 1, Loremaster 1 = 0 => 2)
    // vs Fractional Unified BAB (3/4*2 + 3/4*2 + 1/2*1 = 3.5 => 3)
    assert_eq!(col_35.bab, 2);
    assert_eq!(col_pf1.bab, 2);
    assert_eq!(col_unchained.bab, 3);

    // Prestige Class Will save startup: 3.5e (+2) vs PF1 ReducedStartup (+1)
    assert!(col_35.will > col_pf1.will);

    // Feat cadence at level 5: 3.5e = 2 feats (L1, L3) vs PF1 = 3 feats (L1, L3, L5)
    assert_eq!(col_35.feat_slot_count, 2);
    assert_eq!(col_pf1.feat_slot_count, 3);
    assert_eq!(col_unchained.feat_slot_count, 3);

    // Maneuvers: 3.5e Grapple (cmd=None) vs PF1 CMB/CMD (cmd=Some)
    assert_eq!(col_35.maneuver_label, "Grapple");
    assert!(col_35.cmd.is_none());
    assert_eq!(col_pf1.maneuver_label, "CMB / CMD");
    assert!(col_pf1.cmd.is_some());
    assert!(col_pf1.flat_footed_cmd.is_some());
    assert_eq!(col_unchained.cmb_or_grapple, col_pf1.cmb_or_grapple + 1);

    // FCB summary delta
    assert!(col_35
        .fcb_summary
        .as_deref()
        .is_some_and(|s| s.contains("Disallowed")));
    assert!(col_pf1
        .fcb_summary
        .as_deref()
        .is_some_and(|s| s.contains("rogue:talent")));

    // FacetMask skill cut counts & consolidation
    assert_eq!(col_35.projected_skill_count, 7);
    assert_eq!(col_pf1.projected_skill_count, 4);
    assert_eq!(col_unchained.projected_skill_count, 3);
    assert!(col_35.projected_skills.contains_key("Spot"));
    assert!(col_pf1.projected_skills.contains_key("Perception"));
    assert!(col_unchained.projected_skills.contains_key("Athletics"));

    // Multi-modal weapons surfaced across columns
    assert_eq!(col_35.weapon_modes.len(), 2);
    assert!(col_35
        .weapon_modes
        .iter()
        .any(|m| m.contains("Longsword") && m.contains("1H") && m.contains("2H")));
    assert!(col_35
        .weapon_modes
        .iter()
        .any(|m| m.contains("Dagger") && m.contains("Thrown")));
}

#[test]
fn undead_lich_draft_highlights_con_nonability_and_pf1_cha_to_hp_and_fort_delta() {
    let pack = build_test_pack();
    let mut advancement = Vec::new();
    for lvl in 1..=11u32 {
        advancement.push(AdvancementFrame::new(
            lvl,
            vec![AdvancementLane::new("a", "Wizard", lvl, 7, 0)],
        ));
    }
    let lich_draft = CharacterDraft {
        id: "archlich-malakor".to_string(),
        name: "Archlich Malakor".to_string(),
        race_id: "Human".to_string(),
        stats: BTreeMap::from([
            ("STR".to_string(), 10),
            ("DEX".to_string(), 14),
            ("CON".to_string(), 14),
            ("INT".to_string(), 20),
            ("WIS".to_string(), 14),
            ("CHA".to_string(), 20), // +5 CHA modifier
        ]),
        advancement,
        templates: vec!["Lich".to_string()],
        ..CharacterDraft::default()
    };

    let report = match compare_draft_across_lenses(
        &pack,
        &lich_draft,
        &[RuleLens::dnd35(), RuleLens::pf1_core()],
    ) {
        Ok(r) => r,
        Err(err) => panic!("lich comparison failed: {err}"),
    };

    let col_35 = &report.columns[0];
    let col_pf1 = &report.columns[1];

    // Both lenses recognize Undead + CON nonability
    assert!(col_35.creature_type_summary.contains("Undead"));
    assert!(col_pf1.creature_type_summary.contains("Undead"));
    assert_eq!(col_35.nonabilities, vec!["CON".to_string()]);
    assert_eq!(col_pf1.nonabilities, vec!["CON".to_string()]);

    // 3.5e: 0 CON bonus HP (11 * 7 = 77 HP), 0 CON to Fort (base 3)
    // PF1:  CHA (+5) per HD => 11 * (7 + 5) = 132 HP (+55 delta!), +5 CHA to Fort (3 + 5 = 8)
    assert_eq!(col_35.hp, 77);
    assert_eq!(col_pf1.hp, 132);
    assert_eq!(col_pf1.hp - col_35.hp, 55);
    assert_eq!(col_35.fort, 3);
    assert_eq!(col_pf1.fort, 8);

    assert!(col_35.hp_ability.contains("None / 0"));
    assert!(col_pf1.hp_ability.contains("CHA"));
    assert!(col_35.template_cost_model.contains("LA +4"));
    assert!(col_pf1.template_cost_model.contains("CR +2"));

    let hp_row = report.rows.iter().find(|r| r.metric == "Hit Points");
    assert!(hp_row.is_some_and(|r| r.changed));
    let fort_row = report.rows.iter().find(|r| r.metric == "Fortitude");
    assert!(fort_row.is_some_and(|r| r.changed));
}

#[test]
fn rejects_empty_lens_slice_and_supports_custom_mounted_lenses() {
    let pack = build_test_pack();
    let draft = CharacterDraft::default();

    assert!(compare_draft_across_lenses(&pack, &draft, &[]).is_err());

    let custom_lens = RuleLens {
        id: LensId::new("custom_house_table"),
        frame: FrameLens {
            skill_rank_model: SkillRankModel::Pf1ClassBonus,
            favored_class: FavoredClassLens::Pf1Bonus { allowed_count: 2 },
            prc_save: PrCSaveLens::SameAsBase,
        },
        horizon: HorizonLens {
            skill_cut: SkillCutLens::new("pf1_core"),
            feat_cadence: FeatCadence::Every2Levels,
            aggregation: AggLens::FractionalUnified,
            contest: ContestLens::Pf1CmbCmd,
            crit_stack: CritStackLens::AdditiveD20Mult,
            die_size_chart: DieSizeChart::Pf1Unified2015,
            concentration: ConcentrationLens::CasterCheck,
            dr_closure: DrClosureLens::Pf1EnhancementClosure,
        },
    };
    let report = match compare_draft_across_lenses(&pack, &draft, &[RuleLens::dnd35(), custom_lens])
    {
        Ok(r) => r,
        Err(err) => panic!("custom lens compare failed: {err}"),
    };
    assert_eq!(report.columns[1].lens_id, "custom_house_table");
    assert_eq!(report.columns[1].label, "custom_house_table");
}
