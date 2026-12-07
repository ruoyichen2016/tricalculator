use pcgen_core::advancement::AdvancementFrame;
use pcgen_core::coords::ChannelId;
use pcgen_core::decisions::DecisionRecord;
use pcgen_core::domain::{
    ClassDefinition, ClassProgression, EquipmentDefinition, RaceDefinition, SkillDefinition,
    SpellDefinition,
};
use pcgen_core::equipment::EquipSlot;
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::stat_dag::{AmplifyBonusType, BonusType, CHANNEL_AC, CHANNEL_WILL};
use pcgen_core::{
    AttackProgression, CompiledEntity, CompiledRulePack, Effect, EffectAction, EffectPhase,
    EntityCategory, EntityId, Modifier, ModifierOperation, Provenance, SaveProgression,
};
use pcgen_engine_core::engine::provenance::{
    resolve_channel_provenance, CandidateModifier, ProvenanceTerm,
};
use pcgen_engine_core::{CharacterDraft, DraftSpell, Engine, SnapshotDomain};
use std::collections::BTreeMap;

fn make_ability_modifier_entity(
    key: &str,
    name: &str,
    target: &str,
    value: i32,
    bonus_type: Option<&str>,
    stack_key: Option<&str>,
) -> CompiledEntity {
    let id = EntityId::new("test", "test", "ability", key);
    let mut entity = CompiledEntity {
        id,
        category: EntityCategory::Ability,
        name: name.to_string(),
        type_tags: Vec::new(),
        effects: Vec::new(),
        requirements: Vec::new(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: "test".to_string(),
        ability_category: Some("Special Ability".to_string()),
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: Default::default(),
        metadata: Default::default(),
    };
    entity.effects.push(Effect {
        phase: EffectPhase::Ability,
        action: EffectAction::Modify {
            modifier: Modifier {
                target: target.to_string(),
                value: Rational::from_integer(i64::from(value)),
                operation: ModifierOperation::Add,
                bonus_type: bonus_type.map(str::to_string),
                stack_key: stack_key.map(str::to_string),
                condition: None,
                source: Provenance::new(name, "test modifier"),
            },
        },
        condition: None,
        source: Provenance::new(name, "test effect"),
    });
    entity
}

fn build_provenance_pack() -> CompiledRulePack {
    let mut pack = CompiledRulePack::default();

    let mut human = RaceDefinition::new("Human", "Human");
    human.size = "Medium".to_string();
    human.speed_feet = 30;
    pack.races.insert("Human".to_string(), human);

    let mut fighter = ClassDefinition::new("Fighter", "Fighter");
    fighter.hit_die = "d10".to_string();
    fighter.attack_progression = AttackProgression::Full;
    fighter.fortitude = SaveProgression::Good;
    fighter.reflex = SaveProgression::Poor;
    fighter.will = SaveProgression::Poor;
    fighter.skill_points_per_level = 2;
    fighter.class_skills = vec!["Climb".to_string(), "Perception".to_string()];
    pack.classes.insert("Fighter".to_string(), fighter);
    pack.progressions.insert(
        "Fighter".to_string(),
        ClassProgression {
            base_attack_bonus: vec![1, 2, 3, 4],
            fortitude: vec![2, 3, 3, 4],
            reflex: vec![0, 0, 1, 1],
            will: vec![0, 0, 1, 1],
            ..ClassProgression::default()
        },
    );

    let mut wizard = ClassDefinition::new("Wizard", "Wizard");
    wizard.hit_die = "d4".to_string();
    wizard.attack_progression = AttackProgression::Half;
    wizard.fortitude = SaveProgression::Poor;
    wizard.reflex = SaveProgression::Poor;
    wizard.will = SaveProgression::Good;
    wizard.spellcasting_ability = Some("INT".to_string());
    pack.classes.insert("Wizard".to_string(), wizard);
    pack.progressions.insert(
        "Wizard".to_string(),
        ClassProgression {
            base_attack_bonus: vec![0, 1, 1, 2],
            fortitude: vec![0, 0, 1, 1],
            reflex: vec![0, 0, 1, 1],
            will: vec![2, 3, 3, 4],
            ..ClassProgression::default()
        },
    );

    let mut fireball = SpellDefinition::new("Fireball", "Fireball");
    fireball.class_levels.insert("Wizard".to_string(), 3);
    pack.spells.insert("Fireball".to_string(), fireball);

    let mut climb = SkillDefinition::new("Climb", "Climb");
    climb.key_stat = Some("STR".to_string());
    climb.armor_check = true;
    pack.skills.insert("Climb".to_string(), climb);

    let mut breastplate = EquipmentDefinition::new("Breastplate", "Breastplate");
    breastplate.armor_bonus = 6;
    breastplate.max_dex_bonus = Some(3);
    breastplate.armor_check_penalty = -4;
    breastplate.slot = EquipSlot::Body;
    breastplate.type_tags = vec!["Armor".to_string(), "Medium".to_string()];
    pack.equipment
        .insert("Breastplate".to_string(), breastplate);

    // Competing Deflection bonuses (+1 vs +2 -> +1 must be marked suppressed!)
    pack.entities.push(make_ability_modifier_entity(
        "Ring of Protection +1",
        "Ring of Protection +1",
        "COMBAT.AC",
        1,
        Some("Deflection"),
        None,
    ));
    pack.entities.push(make_ability_modifier_entity(
        "Ring of Protection +2",
        "Ring of Protection +2",
        "COMBAT.AC",
        2,
        Some("Deflection"),
        None,
    ));

    // Natural Armor (+1) + Dodge (+1)
    pack.entities.push(make_ability_modifier_entity(
        "Amulet of Natural Armor +1",
        "Amulet of Natural Armor +1",
        "COMBAT.AC",
        1,
        Some("NaturalArmor"),
        None,
    ));
    pack.entities.push(make_ability_modifier_entity(
        "Dodge",
        "Dodge",
        "COMBAT.AC",
        1,
        Some("Dodge"),
        None,
    ));

    // Competing Resistance bonuses on saves (+1 vs +3)
    pack.entities.push(make_ability_modifier_entity(
        "Cloak of Resistance +1",
        "Cloak of Resistance +1",
        "SAVE.Fortitude,Reflex,Will",
        1,
        Some("Resistance"),
        None,
    ));
    pack.entities.push(make_ability_modifier_entity(
        "Cloak of Resistance +3",
        "Cloak of Resistance +3",
        "SAVE.Fortitude,Reflex,Will",
        3,
        Some("Resistance"),
        None,
    ));

    // Initiative +4 untyped
    pack.entities.push(make_ability_modifier_entity(
        "Improved Initiative",
        "Improved Initiative",
        "INITIATIVE",
        4,
        None,
        None,
    ));

    // Register PF1 lens so CMB / CMD provenance is evaluated under PF1 rules
    let pf1_lens = RuleLens::pf1_core();
    pack.rule_lenses.insert(pf1_lens.id.clone(), pf1_lens);

    pack
}

fn build_provenance_draft() -> CharacterDraft {
    let mut draft = CharacterDraft {
        id: "prov-hero".into(),
        name: "Valeros".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 16),
            ("DEX".into(), 16),
            ("CON".into(), 14),
            ("INT".into(), 16),
            ("WIS".into(), 12),
            ("CHA".into(), 10),
        ]),
        advancement: vec![
            AdvancementFrame::single(1, "Fighter", 1, 10, 0),
            AdvancementFrame::single(2, "Fighter", 2, 6, 0),
            AdvancementFrame::single(3, "Wizard", 1, 4, 0),
        ],
        equipment: vec!["Breastplate".into()],
        abilities: vec![
            ("Special Ability".into(), "Ring of Protection +1".into()),
            ("Special Ability".into(), "Ring of Protection +2".into()),
            (
                "Special Ability".into(),
                "Amulet of Natural Armor +1".into(),
            ),
            ("Special Ability".into(), "Dodge".into()),
            ("Special Ability".into(), "Cloak of Resistance +1".into()),
            ("Special Ability".into(), "Cloak of Resistance +3".into()),
            ("Special Ability".into(), "Improved Initiative".into()),
        ],
        skills: BTreeMap::from([("Climb".into(), 2.0)]),
        spells: vec![DraftSpell {
            name: "Fireball".into(),
            class_id: Some("Wizard".into()),
            level: 3,
            book: Some("Prepared".into()),
            times_memorized: 1,
        }],
        active_lens_id: Some(RuleLens::pf1_core().id),
        ..CharacterDraft::default()
    };
    draft.decisions.push(DecisionRecord::permanent(
        "traits.faith",
        1,
        "trait:fates_favored",
    ));
    draft
}

#[test]
fn snapshot_stat_provenance_tracks_ac_saves_init_maneuvers_skills_dcs_and_suppression() {
    let pack = build_provenance_pack();
    let engine = Engine::new(pack);
    let draft = build_provenance_draft();

    let snap = engine.evaluate(&draft);
    assert!(
        snap.is_available(),
        "expected clean snapshot, got diagnostics: {:?}",
        snap.diagnostics
    );

    // 1. AC = 10 Base + 6 Armor + 3 Dex + 2 Deflection + 1 Dodge + 1 NaturalArmor = 23
    assert_eq!(snap.armor_class, 23);
    let ac_prov = match snap.stat_provenance.get("AC") {
        Some(p) => p,
        None => panic!("expected AC provenance"),
    };
    assert_eq!(ac_prov.total, 23);
    assert_eq!(ac_prov.active_sum(), 23);
    let suppressed_ac: Vec<_> = ac_prov.suppressed_terms().collect();
    assert_eq!(suppressed_ac.len(), 1);
    assert_eq!(suppressed_ac[0].bonus_type, "Deflection");
    assert_eq!(suppressed_ac[0].value, 1);
    assert_eq!(suppressed_ac[0].source, "Ring of Protection +1");

    let ac_formula = ac_prov.format_formula();
    assert!(
        ac_formula.starts_with("AC 23 = 10 Base + 6 Armor + 3 Dex"),
        "unexpected AC formula: {ac_formula}"
    );
    assert!(ac_formula.contains("+ 2 Deflection"));
    assert!(ac_formula.contains("+ 1 NaturalArmor"));

    // 2. Touch AC = 10 Base + 3 Dex + 2 Deflection + 1 Dodge = 16
    assert_eq!(snap.touch_ac, 16);
    let touch_prov = match snap.stat_provenance.get("Touch AC") {
        Some(p) => p,
        None => panic!("expected Touch AC provenance"),
    };
    assert_eq!(touch_prov.total, 16);
    assert_eq!(touch_prov.active_sum(), 16);

    // 3. Flat-Footed AC = 10 Base + 6 Armor + 2 Deflection + 1 NaturalArmor = 19
    assert_eq!(snap.flat_footed_ac, 19);
    let ff_prov = match snap.stat_provenance.get("Flat-Footed AC") {
        Some(p) => p,
        None => panic!("expected Flat-Footed AC provenance"),
    };
    assert_eq!(ff_prov.total, 19);
    assert_eq!(ff_prov.active_sum(), 19);

    // 4. Saves: Resistance +1 must be suppressed by Resistance +3 on all 3 saves!
    for save in ["Fortitude", "Reflex", "Will"] {
        let prov = match snap.stat_provenance.get(save) {
            Some(p) => p,
            None => panic!("expected {save} provenance"),
        };
        let expected = snap.saves.get(save).copied().unwrap_or(0);
        assert_eq!(prov.total, expected);
        assert_eq!(prov.active_sum(), expected);
        assert!(
            prov.suppressed_terms()
                .any(|t| t.bonus_type == "Resistance" && t.value == 1),
            "{save} should mark +1 Resistance as suppressed: {:?}",
            prov.terms
        );
    }

    // 5. BAB, Initiative, Grapple, CMB, CMD
    let bab_prov = match snap.stat_provenance.get("BAB") {
        Some(p) => p,
        None => panic!("expected BAB provenance"),
    };
    assert_eq!(bab_prov.total, snap.base_attack_bonus);
    assert_eq!(bab_prov.active_sum(), snap.base_attack_bonus);

    let init_prov = match snap.stat_provenance.get("Initiative") {
        Some(p) => p,
        None => panic!("expected Initiative provenance"),
    };
    assert_eq!(init_prov.total, snap.initiative);
    assert_eq!(init_prov.active_sum(), snap.initiative);
    assert!(init_prov
        .active_terms()
        .any(|t| t.source == "Improved Initiative" && t.value == 4));

    let cmb_prov = match snap.stat_provenance.get("CMB") {
        Some(p) => p,
        None => panic!("expected CMB provenance under PF1 lens"),
    };
    assert_eq!(cmb_prov.total, 2 + 3);
    assert_eq!(cmb_prov.active_sum(), cmb_prov.total);

    let cmd_prov = match snap.stat_provenance.get("CMD") {
        Some(p) => p,
        None => panic!("expected CMD provenance under PF1 lens"),
    };
    // 10 + 2 BAB + 3 STR + 3 DEX + 2 Deflection + 1 Dodge = 21
    assert_eq!(cmd_prov.total, 21);
    assert_eq!(cmd_prov.active_sum(), 21);

    // 6. Skill & Spell DC provenance
    let climb_prov = match snap.stat_provenance.get("Skill: Climb") {
        Some(p) => p,
        None => panic!("expected Climb skill provenance"),
    };
    assert_eq!(
        climb_prov.total,
        snap.skills.get("Climb").copied().unwrap_or(0)
    );
    assert_eq!(climb_prov.active_sum(), climb_prov.total);

    let dc_prov = match snap.stat_provenance.get("Spell DC: Fireball|Wizard") {
        Some(p) => p,
        None => panic!("expected Fireball Spell DC provenance"),
    };
    assert_eq!(dc_prov.total, 16);
    assert_eq!(dc_prov.active_sum(), 16);

    // 7. JSON serialization includes stat_provenance when healthy, suppresses Combat when quarantined
    let json_ok = match serde_json::to_value(&snap) {
        Ok(v) => v,
        Err(err) => panic!("serialize failed: {err}"),
    };
    assert!(json_ok["stat_provenance"]["AC"]["total"] == 23);

    let mut quarantined = snap.clone();
    quarantined.record_diagnostic(SnapshotDomain::Combat, "combat quarantine test");
    let json_q = match serde_json::to_value(&quarantined) {
        Ok(v) => v,
        Err(err) => panic!("serialize quarantined failed: {err}"),
    };
    assert!(json_q["stat_provenance"].get("AC").is_none());
    assert!(json_q["stat_provenance"].get("Skill: Climb").is_some());
}

#[test]
fn resolve_channel_provenance_handles_natural_armor_enhancement_and_fates_favored() {
    // Three-way Natural Armor with competing Enhancement (+2 Amulet suppressed by +3 Barkskin)
    let ac_candidates = vec![
        CandidateModifier {
            label: "NaturalArmor".into(),
            source: "Racial Scales".into(),
            bonus_type: BonusType::NaturalArmorBase,
            display_type: "NaturalArmor".into(),
            value: 2,
            stack_key: None,
            is_replace: false,
        },
        CandidateModifier {
            label: "NaturalArmor (Increase)".into(),
            source: "Dragon Disciple +1".into(),
            bonus_type: BonusType::NaturalArmorIncrease,
            display_type: "NaturalArmor (Increase)".into(),
            value: 1,
            stack_key: None,
            is_replace: false,
        },
        CandidateModifier {
            label: "NaturalArmor (Enhancement)".into(),
            source: "Amulet of Natural Armor +2".into(),
            bonus_type: BonusType::NaturalArmorEnhancement,
            display_type: "NaturalArmor (Enhancement)".into(),
            value: 2,
            stack_key: None,
            is_replace: false,
        },
        CandidateModifier {
            label: "NaturalArmor (Enhancement)".into(),
            source: "Spell: Barkskin +3".into(),
            bonus_type: BonusType::NaturalArmorEnhancement,
            display_type: "NaturalArmor (Enhancement)".into(),
            value: 3,
            stack_key: None,
            is_replace: false,
        },
    ];
    let ac_prov = resolve_channel_provenance(
        "AC",
        ChannelId::new(CHANNEL_AC),
        vec![ProvenanceTerm::active("Base", "Base", 10, "Base AC")],
        &ac_candidates,
        &[],
    );
    // 10 + 2 (Base) + 1 (Increase) + 3 (Barkskin Enhancement) = 16; Amulet +2 suppressed!
    assert_eq!(ac_prov.total, 16);
    assert_eq!(ac_prov.active_sum(), 16);
    let sup: Vec<_> = ac_prov.suppressed_terms().collect();
    assert_eq!(sup.len(), 1);
    assert_eq!(sup[0].source, "Amulet of Natural Armor +2");

    // Fate's Favored amplifies winning positive Luck (+1 suppressed, +3 wins, +1 Fate's Favored => +4)
    let will_candidates = vec![
        CandidateModifier {
            label: "Luck".into(),
            source: "Luckstone".into(),
            bonus_type: BonusType::Luck,
            display_type: "Luck".into(),
            value: 1,
            stack_key: None,
            is_replace: false,
        },
        CandidateModifier {
            label: "Luck".into(),
            source: "Divine Favor".into(),
            bonus_type: BonusType::Luck,
            display_type: "Luck".into(),
            value: 3,
            stack_key: None,
            is_replace: false,
        },
    ];
    let will_prov = resolve_channel_provenance(
        "Will",
        ChannelId::new(CHANNEL_WILL),
        vec![ProvenanceTerm::active(
            "Base",
            "Base",
            4,
            "Class Progression",
        )],
        &will_candidates,
        &[AmplifyBonusType::fates_favored()],
    );
    assert_eq!(will_prov.total, 8);
    assert_eq!(will_prov.active_sum(), 8);
    assert!(will_prov
        .suppressed_terms()
        .any(|t| t.source == "Luckstone" && t.value == 1));
    assert!(will_prov
        .active_terms()
        .any(|t| t.label == "Fate's Favored" && t.value == 1));
}
