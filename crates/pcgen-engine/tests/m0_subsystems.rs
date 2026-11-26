use pcgen_core::domain::{AttackProgression, EquipmentDefinition, EquipmentModifierDefinition, RaceDefinition, RacePlayability, SaveProgression, TemplateDefinition, TemplateKind};
use pcgen_core::incarnum::{IncarnumClass, IncarnumLevel, SoulmeldDefinition};
use pcgen_core::magic::ClassMagic;
use pcgen_core::pact_binding::{PactBindingClass, VestigeDefinition};
use pcgen_core::psionics::{PowerDefinition, PsionicClass, PsionicRepertoireMode};
use pcgen_core::shadow_magic::{MysteryDefinition, MysteryGrade, ShadowMagicClass};
use pcgen_core::truenaming::{TruenamingClass, UtteranceDefinition, UtteranceLexicon};
use pcgen_core::warlock::{InvocationClass, InvocationDefinition, InvocationGrade};
use pcgen_core::{
    AdvancementFrame, AdvancementLane, ClassDefinition, ClassProgression, CompanionBonus,
    CompanionModDefinition, CompiledEntity, Effect, EffectAction, EffectPhase, EntityCategory,
    EntityId, LaneId, Modifier, Provenance,
};
use pcgen_engine::incarnum::IncarnumLoadout;
use pcgen_engine::{CharacterDraft, DraftCompanion, Engine};
use pcgen_import::load_or_compile_rule_source;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn official_engine() -> Engine {
    let profile = workspace_root().join("data/profiles/wotc_official.toml");
    let loaded = load_or_compile_rule_source(&profile, None).expect("compile wotc_official");
    Engine::new(loaded.pack)
}

fn base_stats(val: i32) -> BTreeMap<String, i32> {
    ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
        .into_iter()
        .map(|s| (s.to_string(), val))
        .collect()
}

#[test]
fn cloistered_cleric_and_thug_variant_overrides_apply_in_engine() {
    let engine = official_engine();

    // Level 4 Cloistered Cleric (Human with +1 extra skill pt/lvl, 10 INT, 10 CON -> +0 mods):
    // Hit die d6 -> avg 4 HP/lvl -> 16 HP
    // Attack Half -> L4 BAB = 2
    // Skill points: (6 + 0) + 1 (Human) = 7 * 4 at L1 = 28, + 7 * 3 = 21 -> total 49
    let mut cleric_frames = Vec::new();
    for lvl in 1..=4 {
        let mut lane = AdvancementLane::new(LaneId::primary(), "Cleric", lvl, 0, 0)
            .with_archetype("ua:variant:cloistered_cleric");
        lane.hit_points_gained = None;
        cleric_frames.push(AdvancementFrame {
            character_level: lvl,
            lanes: vec![lane],
        });
    }
    let cleric_draft = CharacterDraft {
        id: "cloistered".into(),
        name: "Scholar".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: base_stats(10),
        advancement: cleric_frames,
        ..Default::default()
    };
    let cleric_snap = engine.evaluate(&cleric_draft);
    assert!(cleric_snap.is_available(), "{:?}", cleric_snap.diagnostics);
    assert_eq!(cleric_snap.hit_points, 16, "Cloistered Cleric uses d6 HD (avg 4)");
    assert_eq!(cleric_snap.base_attack_bonus, 2, "Cloistered Cleric uses Half BAB");
    assert_eq!(cleric_snap.skill_points, 49, "Cloistered Cleric uses 6 skill pts/lvl");

    // Level 1 Elf Thug Fighter (10 INT, 10 CON):
    // Hit die d10 -> avg 6 HP
    // Attack Full -> BAB 1
    // Skill points: 4 * 4 = 16
    let thug_lane = AdvancementLane::new(LaneId::primary(), "Fighter", 1, 6, 0)
        .with_archetype("ua:variant:thug");
    let thug_draft = CharacterDraft {
        id: "thug".into(),
        name: "Street Fighter".into(),
        race_id: "Elf".into(),
        alignment: "CN".into(),
        stats: base_stats(10),
        advancement: vec![AdvancementFrame {
            character_level: 1,
            lanes: vec![thug_lane],
        }],
        ..Default::default()
    };
    let thug_snap = engine.evaluate(&thug_draft);
    assert!(thug_snap.is_available(), "{:?}", thug_snap.diagnostics);
    assert_eq!(thug_snap.hit_points, 5, "Elf -2 CON gives 6 - 1 = 5 HP");
    assert_eq!(thug_snap.base_attack_bonus, 1);
    assert_eq!(thug_snap.skill_points, 16, "Thug overrides Fighter 2 -> 4 skill pts/lvl");
}

#[test]
fn non_playable_race_and_racial_hd_and_template_type_override() {
    let mut pack = official_engine().pack;

    let mut non_playable = RaceDefinition::new("Ogre", "Ogre");
    non_playable.playability = RacePlayability::NonPlayable;
    non_playable.level_adjustment = None;
    non_playable.racial_hd = 4;
    non_playable.racial_hit_die = Some(8);
    pack.races.insert("Ogre".into(), non_playable);

    let mut playable_mon = RaceDefinition::new("Lizardfolk", "Lizardfolk");
    playable_mon.playability = RacePlayability::Playable;
    playable_mon.level_adjustment = Some(1);
    playable_mon.racial_hd = 2;
    playable_mon.racial_hit_die = Some(8);
    pack.races.insert("Lizardfolk".into(), playable_mon);

    let mut ghost = TemplateDefinition::new("Ghost", "Ghost");
    ghost.kind = TemplateKind::Acquired;
    ghost.level_adjustment = Some(5);
    ghost.type_override = Some("Undead".into());
    ghost.traits.race_type = Some("Undead".into());
    ghost.traits.subtypes = vec!["Incorporeal".into()];
    ghost.ability_adjustments.insert("CHA".into(), 4);
    pack.templates.insert("Ghost".into(), ghost);
    pack.entities.push(CompiledEntity {
        id: EntityId::new("dnd35", "dmg", "template", "Ghost"),
        category: EntityCategory::Template,
        name: "Ghost".into(),
        type_tags: vec!["Undead".into()],
        effects: vec![Effect {
            phase: EffectPhase::Template,
            condition: None,
            action: EffectAction::Modify {
                modifier: Modifier::add("STAT.CHA", 4),
            },
            source: Provenance::new("DMG", "Ghost ability adjustment"),
        }],
        requirements: Vec::new(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: "DMG".into(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: Default::default(),
        metadata: Default::default(),
    });

    let engine = Engine::new(pack);

    // NonPlayable race on PC must be flagged unavailable
    let ogre_draft = CharacterDraft {
        id: "ogre".into(),
        name: "Ogre PC".into(),
        race_id: "Ogre".into(),
        character_type: "PC".into(),
        stats: base_stats(10),
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 6, 0)],
        ..Default::default()
    };
    let ogre_snap = engine.evaluate(&ogre_draft);
    assert!(!ogre_snap.is_available());
    assert!(ogre_snap
        .diagnostics
        .iter()
        .any(|d| d.contains("non-playable")));

    // Playable Lizardfolk (2d8 RHD = 10 HP, LA +1) + Ghost (+4 CHA, Undead, LA +5) + Fighter 1 (d10 = 6 HP)
    let mut liz_draft = CharacterDraft {
        id: "liz".into(),
        name: "Ghost Lizardfolk".into(),
        race_id: "Lizardfolk".into(),
        character_type: "PC".into(),
        stats: base_stats(10),
        templates: vec!["Ghost".into()],
        advancement: vec![AdvancementFrame::single(1, "Fighter", 1, 6, 0)],
        ..Default::default()
    };
    let liz_snap = engine.evaluate(&liz_draft);
    assert!(liz_snap.is_available(), "{:?}", liz_snap.diagnostics);
    assert_eq!(liz_snap.creature_type.as_deref(), Some("undead"));
    assert_eq!(liz_snap.stats.get("CHA").copied(), Some(14));
    assert_eq!(liz_snap.hit_points, 16, "2 RHD (2*5=10) + Fighter 1 (6) = 16 HP");
    assert_eq!(engine.effective_character_level(&liz_draft), 9, "1 + 2 RHD + 1 race LA + 5 template LA");

    liz_draft.templates.clear();
    assert_eq!(engine.effective_character_level(&liz_draft), 4);
}

#[test]
fn equipment_modifiers_companion_mods_and_r3_subsystems_evaluate() {
    let mut pack = official_engine().pack;

    // Equipment + EquipmentModifier
    let mut breastplate = EquipmentDefinition::new("Breastplate", "Breastplate");
    breastplate.armor_bonus = 5;
    breastplate.max_dex_bonus = Some(3);
    breastplate.armor_check_penalty = -4;
    breastplate.arcane_failure_percent = Some(25);
    breastplate.type_tags = vec!["Armor".into(), "Medium".into()];
    breastplate.slot = pcgen_core::equipment::EquipSlot::Body;
    pack.equipment.insert("Breastplate".into(), breastplate);

    let mut mithral = EquipmentModifierDefinition::new("MithralArmor", "Mithral");
    mithral.max_dex_bonus_delta = Some(2);
    mithral.armor_check_penalty_delta = Some(3);
    mithral.arcane_failure_delta = Some(-10);
    pack.equipment_modifiers.insert("MithralArmor".into(), mithral);

    let mut plus1 = EquipmentModifierDefinition::new("EnhancementPlus1", "+1 Armor");
    plus1.plus = Some(1);
    pack.equipment_modifiers.insert("EnhancementPlus1".into(), plus1);

    // CompanionMod with race_names & master_level fallback
    let mut cm = CompanionModDefinition::new("Psicrystal_1", "Psicrystal");
    cm.master_variable = "PsicrystalLVL".into();
    cm.master_level = 1;
    cm.race_names = vec!["Nimble".into()];
    cm.abilities = vec!["Alertness".into()];
    cm.bonuses = vec![CompanionBonus {
        target: "COMBAT.AC".into(),
        formula: "2".into(),
        bonus_type: None,
        stack_key: None,
    }];
    pack.companion_mods.insert("Psicrystal_1".into(), vec![cm]);

    // Psionics: Psion class with declarative ClassMagic.psionic + [[powers]]
    let mut psion = ClassDefinition::new("Psion", "Psion");
    psion.hit_die = "d4".into();
    psion.max_level = 20;
    psion.is_psionic = true;
    psion.attack_progression = AttackProgression::Half;
    psion.will = SaveProgression::Good;
    psion.skill_points_per_level = 2;
    pack.progressions
        .insert("Psion".into(), ClassProgression::from_class(&psion));
    pack.classes.insert("Psion".into(), psion);
    let mut psion_magic = ClassMagic::default();
    psion_magic.psionic = Some(PsionicClass {
        ability: "INT".into(),
        power_points_by_level: BTreeMap::from([("1".into(), 2), ("2".into(), 6)]),
        powers_known_by_level: BTreeMap::from([("1".into(), 3), ("2".into(), 5)]),
        max_power_level_by_level: BTreeMap::from([("1".into(), 1), ("2".into(), 1)]),
        manifester_level_offset: 0,
        bonus_pp_wild_talent: false,
        repertoire_mode: PsionicRepertoireMode::Discipline,
    });
    pack.entities.push(CompiledEntity {
        id: EntityId::new("dnd35", "xph", "class", "Psion"),
        category: EntityCategory::Class,
        name: "Psion".into(),
        type_tags: vec!["Base".into(), "PC".into()],
        effects: Vec::new(),
        requirements: Vec::new(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: "XPH".into(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: Default::default(),
        metadata: pcgen_core::EntityMetadata {
            class_magic: Some(psion_magic),
            ..Default::default()
        },
    });
    pack.powers.insert(
        "Mind Thrust".into(),
        PowerDefinition {
            id: "Mind Thrust".into(),
            name: "Mind Thrust".into(),
            discipline: "Telepathy".into(),
            classes: BTreeMap::from([("Psion".into(), 1)]),
            power_points: 1,
            ..Default::default()
        },
    );

    // Incarnum: SoulmeldDefinition in pack.soulmelds + Incarnate class
    let mut incarnate = ClassDefinition::new("Incarnate", "Incarnate");
    incarnate.hit_die = "d6".into();
    incarnate.max_level = 20;
    pack.progressions
        .insert("Incarnate".into(), ClassProgression::from_class(&incarnate));
    pack.classes.insert("Incarnate".into(), incarnate);
    let mut inc_magic = ClassMagic::default();
    inc_magic.incarnum = Some(IncarnumClass {
        entry_essentia: 0,
        levels: BTreeMap::from([(
            "2".into(),
            IncarnumLevel {
                essentia: 2,
                soulmelds: 2,
                binds: 1,
                chakras: vec!["Crown".into(), "Totem".into()],
                totem_capacity_bonus: 0,
            },
        )]),
        investments: BTreeMap::new(),
    });
    pack.entities.push(CompiledEntity {
        id: EntityId::new("dnd35", "moi", "class", "Incarnate"),
        category: EntityCategory::Class,
        name: "Incarnate".into(),
        type_tags: vec!["Base".into(), "PC".into()],
        effects: Vec::new(),
        requirements: Vec::new(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: "MoI".into(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: Default::default(),
        metadata: pcgen_core::EntityMetadata {
            class_magic: Some(inc_magic),
            ..Default::default()
        },
    });
    pack.soulmelds.insert(
        "Crystal Helm".into(),
        SoulmeldDefinition {
            id: "Crystal Helm".into(),
            name: "Crystal Helm".into(),
            classes: vec!["Incarnate".into()],
            chakras: vec!["Crown".into(), "Totem".into()],
            essentia_effect: "+1 deflection AC per essentia".into(),
            ..Default::default()
        },
    );

    // Invocations: InvocationDefinition + Warlock
    let mut warlock = ClassDefinition::new("Warlock", "Warlock");
    warlock.hit_die = "d6".into();
    warlock.max_level = 20;
    pack.progressions
        .insert("Warlock".into(), ClassProgression::from_class(&warlock));
    pack.classes.insert("Warlock".into(), warlock);
    let mut warlock_magic = ClassMagic::default();
    warlock_magic.invocations = Some(InvocationClass {
        ability: Some("CHA".into()),
        known_by_level: BTreeMap::from([("1".into(), 1)]),
        max_grade_by_level: BTreeMap::from([("1".into(), InvocationGrade::Least)]),
        eldritch_blast_dice_by_level: BTreeMap::from([("1".into(), 1)]),
        breath_weapon_dice_by_level: BTreeMap::new(),
    });
    pack.entities.push(CompiledEntity {
        id: EntityId::new("dnd35", "car", "class", "Warlock"),
        category: EntityCategory::Class,
        name: "Warlock".into(),
        type_tags: vec!["Base".into(), "PC".into()],
        effects: Vec::new(),
        requirements: Vec::new(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: "CAr".into(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: Default::default(),
        metadata: pcgen_core::EntityMetadata {
            class_magic: Some(warlock_magic),
            ..Default::default()
        },
    });
    pack.invocations.insert(
        "Dragon Breath".into(),
        InvocationDefinition {
            id: "Dragon Breath".into(),
            name: "Dragon Breath".into(),
            classes: vec!["Warlock".into()],
            grade: InvocationGrade::Least,
            equivalent_level: 2,
            blast_shape: None,
            blast_essence: None,
            breath_effect: false,
            duration: "24 hours".into(),
            saving_throw: None,
            spell_resistance: false,
            summary: "Test custom pack invocation".into(),
            page: Some(77),
        },
    );

    // Pact Binding, Shadow Magic, Truenaming
    let mut binder_magic = ClassMagic::default();
    binder_magic.pact_binding = Some(PactBindingClass::default());
    let mut shadow_magic = ClassMagic::default();
    shadow_magic.shadow_magic = Some(ShadowMagicClass::default());
    let mut truenamer_magic = ClassMagic::default();
    truenamer_magic.truenaming = Some(TruenamingClass::default());

    pack.vestiges.insert(
        "Aym".into(),
        VestigeDefinition {
            id: "Aym".into(),
            name: "Aym".into(),
            level: 1,
            binding_dc: 15,
            ..Default::default()
        },
    );
    pack.mysteries.insert(
        "Steel Shadows".into(),
        MysteryDefinition {
            id: "Steel Shadows".into(),
            name: "Steel Shadows".into(),
            grade: MysteryGrade::Apprentice,
            level: 1,
            classes: vec!["Shadowcaster".into()],
            ..Default::default()
        },
    );
    pack.utterances.insert(
        "Universal Aptitude".into(),
        UtteranceDefinition {
            id: "Universal Aptitude".into(),
            name: "Universal Aptitude".into(),
            lexicon: UtteranceLexicon::EvolvingMind,
            level: 1,
            classes: vec!["Truenamer".into()],
            ..Default::default()
        },
    );

    let engine = Engine::new(pack);

    // Test Equipment Modifiers + Companion + Psionics
    let mut stats = base_stats(14); // +2 INT -> +2 bonus PP at ML 2 = 2*2/2 = 2 -> 6 + 2 = 8 PP
    stats.insert("DEX".into(), 20); // +5 DEX
    let draft = CharacterDraft {
        id: "psion".into(),
        name: "Psion".into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats,
        equipment: vec!["Breastplate".into()],
        equipment_modifiers: BTreeMap::from([(
            "breastplate".into(),
            vec!["MithralArmor".into(), "EnhancementPlus1".into()],
        )]),
        companions: vec![DraftCompanion {
            companion_type: "Psicrystal".into(),
            master_level: 2,
            race_id: Some("Nimble".into()),
        }],
        advancement: vec![
            AdvancementFrame::single(1, "Psion", 1, 4, 0),
            AdvancementFrame::single(2, "Psion", 2, 4, 0),
        ],
        ..Default::default()
    };
    let snap = engine.evaluate(&draft);
    assert!(snap.is_available(), "{:?}", snap.diagnostics);
    assert_eq!(snap.armor_bonus, 6, "5 base + 1 enhancement = 6");
    // Base AC 10 + armor 6 + min(DEX +5, max_dex 3+2=5) = 21
    assert_eq!(snap.armor_class, 21);
    assert_eq!(snap.equipment[0].armor_check_penalty, -1, "-4 + 3 = -1");
    assert_eq!(snap.equipment[0].arcane_failure_percent, Some(15), "25 - 10 = 15");
    assert_eq!(snap.companions.len(), 1);
    assert_eq!(snap.companions[0].armor_class_bonus, 2);
    assert_eq!(snap.power_points.get("Psion").copied(), Some(8));
    assert_eq!(snap.manifester_levels.get("Psion").copied(), Some(2));
    assert_eq!(
        snap.powers_known.get("Psion").map(|v| v.as_slice()),
        Some(&["Mind Thrust".to_string()][..])
    );

    // Test Incarnum dynamic soulmeld lookup
    let inc_draft = CharacterDraft {
        id: "inc".into(),
        name: "Incarnate".into(),
        race_id: "Human".into(),
        alignment: "NG".into(),
        stats: base_stats(14),
        advancement: vec![
            AdvancementFrame::single(1, "Incarnate", 1, 6, 0),
            AdvancementFrame::single(2, "Incarnate", 2, 6, 0),
        ],
        ..Default::default()
    };
    let inc_snap = engine.incarnum_snapshot(
        &inc_draft,
        &IncarnumLoadout {
            shaped: vec!["Crystal Helm".into()],
            binds: BTreeMap::from([("Crystal Helm".into(), "Totem".into())]),
            investments: BTreeMap::from([("Crystal Helm".into(), 1)]),
        },
    );
    assert!(inc_snap.errors.is_empty(), "{:?}", inc_snap.errors);

    // Test Invocation dynamic pack lookup
    let warlock_draft = CharacterDraft {
        id: "war".into(),
        name: "Warlock".into(),
        race_id: "Human".into(),
        alignment: "CN".into(),
        stats: base_stats(12),
        advancement: vec![AdvancementFrame::single(1, "Warlock", 1, 6, 0)],
        ..Default::default()
    };
    let learned_warlock = engine
        .learn_warlock_invocation(&warlock_draft, "Dragon Breath", None)
        .expect("learn custom pack invocation");
    assert_eq!(
        engine.warlock_known_invocations(&learned_warlock).unwrap(),
        vec!["Dragon Breath".to_string()]
    );

    // Test Vestige / Mystery / Utterance queries
    assert_eq!(engine.available_vestiges(Some(1)).len(), 1);
    assert_eq!(engine.available_mysteries(Some("Shadowcaster"), Some(1)).len(), 1);
    assert_eq!(
        engine
            .available_utterances(Some("Truenamer"), Some(UtteranceLexicon::EvolvingMind), Some(1))
            .len(),
        1
    );
}

#[test]
fn substitution_level_override_hit_die_does_not_leak_across_levels() {
    let mut pack = official_engine().pack;

    let mut fighter_sub_2 = pcgen_core::VariantDefinition::new("Fighter", "Fighter Substitution ~ level 2");
    fighter_sub_2.id = "test:fighter_sub_2".into();
    fighter_sub_2.kind = Some("substitution_level".into());
    fighter_sub_2.override_hit_die = Some(12);
    pack.variants.insert(fighter_sub_2.id.clone(), fighter_sub_2);

    let mut d10_archetype = pcgen_core::VariantDefinition::new("Fighter", "Stalwart Archetype");
    d10_archetype.id = "test:stalwart_fighter".into();
    d10_archetype.kind = Some("archetype".into());
    d10_archetype.override_hit_die = Some(10);
    pack.variants.insert(d10_archetype.id.clone(), d10_archetype);

    let engine = Engine::new(pack);

    // 1. Level 1 Fighter keeps explicit/base d10 (10 at L1, or 6 avg) while Level 2 uses substitution d12 (avg 7).
    let mut level2_sub_lane = AdvancementLane::new(LaneId::primary(), "Fighter", 2, 0, 0)
        .with_substitution_level("test:fighter_sub_2");
    level2_sub_lane.hit_points_gained = None;

    let draft_max_l1 = CharacterDraft {
        id: "sub_max_l1".into(),
        name: "Sub Max L1".into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats: base_stats(10),
        advancement: vec![
            AdvancementFrame::single(1, "Fighter", 1, 10, 0),
            AdvancementFrame {
                character_level: 2,
                lanes: vec![level2_sub_lane.clone()],
            },
        ],
        ..Default::default()
    };
    let snap_max_l1 = engine.evaluate(&draft_max_l1);
    assert!(snap_max_l1.is_available(), "{:?}", snap_max_l1.diagnostics);
    assert_eq!(snap_max_l1.hit_points, 17, "L1 (10) + L2 d12 avg (7) = 17");

    let draft_avg_l1 = CharacterDraft {
        id: "sub_avg_l1".into(),
        name: "Sub Avg L1".into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats: base_stats(10),
        advancement: vec![
            AdvancementFrame::single(1, "Fighter", 1, 6, 0),
            AdvancementFrame {
                character_level: 2,
                lanes: vec![level2_sub_lane.clone()],
            },
        ],
        ..Default::default()
    };
    let snap_avg_l1 = engine.evaluate(&draft_avg_l1);
    assert_eq!(snap_avg_l1.hit_points, 13, "L1 avg (6) + L2 d12 avg (7) = 13");

    // 2. When L1 has hit_points_gained = None and no whole-class override, L2 substitution must NOT leak d12 (7) into L1.
    let mut level1_none = AdvancementLane::new(LaneId::primary(), "Fighter", 1, 0, 0);
    level1_none.hit_points_gained = None;
    let draft_none_l1 = CharacterDraft {
        id: "sub_none_l1".into(),
        name: "Sub None L1".into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats: base_stats(10),
        advancement: vec![
            AdvancementFrame {
                character_level: 1,
                lanes: vec![level1_none],
            },
            AdvancementFrame {
                character_level: 2,
                lanes: vec![level2_sub_lane],
            },
        ],
        ..Default::default()
    };
    let snap_none_l1 = engine.evaluate(&draft_none_l1);
    assert_eq!(
        snap_none_l1.hit_points, 7,
        "L1 without roll or whole-class HD override must not inherit L2 substitution d12 (would be 14)"
    );

    // 3. Whole-class archetype override_hit_die (d10) applies across all levels, while L2 substitution (d12) applies only at L2.
    let mut l1_arch = AdvancementLane::new(LaneId::primary(), "Fighter", 1, 0, 0)
        .with_archetype("test:stalwart_fighter");
    l1_arch.hit_points_gained = None;
    let mut l2_arch_sub = AdvancementLane::new(LaneId::primary(), "Fighter", 2, 0, 0)
        .with_archetype("test:stalwart_fighter")
        .with_substitution_level("test:fighter_sub_2");
    l2_arch_sub.hit_points_gained = None;
    let draft_arch_and_sub = CharacterDraft {
        id: "arch_and_sub".into(),
        name: "Arch and Sub".into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats: base_stats(10),
        advancement: vec![
            AdvancementFrame {
                character_level: 1,
                lanes: vec![l1_arch],
            },
            AdvancementFrame {
                character_level: 2,
                lanes: vec![l2_arch_sub],
            },
        ],
        ..Default::default()
    };
    let snap_arch_and_sub = engine.evaluate(&draft_arch_and_sub);
    assert_eq!(
        snap_arch_and_sub.hit_points, 13,
        "L1 uses archetype d10 avg (6) + L2 uses substitution d12 avg (7) = 13 (not 14)"
    );

    // 4. Ordering hardening: even when a hand-crafted draft places substitution_level on lane 1
    // (archetype = None) and archetype on lane 2, substitution_level must still take precedence at L1.
    let mut l1_sub_only = AdvancementLane::new(LaneId::primary(), "Fighter", 1, 0, 0)
        .with_substitution_level("test:fighter_sub_2");
    l1_sub_only.hit_points_gained = None;
    let mut l2_arch_only = AdvancementLane::new(LaneId::primary(), "Fighter", 2, 0, 0)
        .with_archetype("test:stalwart_fighter");
    l2_arch_only.hit_points_gained = None;
    let draft_sub_l1_arch_l2 = CharacterDraft {
        id: "sub_l1_arch_l2".into(),
        name: "Sub L1 Arch L2".into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats: base_stats(10),
        advancement: vec![
            AdvancementFrame {
                character_level: 1,
                lanes: vec![l1_sub_only],
            },
            AdvancementFrame {
                character_level: 2,
                lanes: vec![l2_arch_only],
            },
        ],
        ..Default::default()
    };
    let snap_sub_l1_arch_l2 = engine.evaluate(&draft_sub_l1_arch_l2);
    assert_eq!(
        snap_sub_l1_arch_l2.hit_points, 13,
        "L1 substitution d12 avg (7) must beat L2 archetype d10 avg (6) regardless of lane order = 13 (not 12)"
    );
}

#[test]
fn class_magic_entity_and_classes_with_magic_work_when_id_differs_from_name() {
    let dir = std::env::temp_dir().join(format!(
        "gladius-m0-class-magic-id-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let books_dir = dir.join("books");
    std::fs::create_dir_all(books_dir.join("test_magic")).unwrap();

    std::fs::write(
        dir.join("profile.toml"),
        r#"
format = "gladius.profile"
id = "test_magic_profile"
title = "Test Magic Profile"
include_tiers = ["wotc_supplement"]
books_dir = "books"
"#,
    )
    .unwrap();

    std::fs::write(
        books_dir.join("test_magic/book.toml"),
        r#"
format = "gladius.book"
id = "test_magic"
title = "Test Magic Book"
publisher = "Wizards of the Coast"
edition = "3.5e"
tier = "wotc_supplement"

[[classes]]
id = "binder_id"
name = "Binder Display Name"
hit_die = 8
max_level = 20
attack = "three_quarter"
fortitude = "good"
reflex = "poor"
will = "good"
skill_points = 2
[classes.magic.pact_binding]
max_vestige_level_by_level = { 1 = 1 }
simultaneous_vestiges_by_level = { 1 = 1 }

[[classes]]
id = "Binder With Spaces"
name = "Binder Alt Display"
hit_die = 8
max_level = 20
attack = "three_quarter"
fortitude = "good"
reflex = "poor"
will = "good"
skill_points = 2
[classes.magic.pact_binding]
max_vestige_level_by_level = { 1 = 1 }
simultaneous_vestiges_by_level = { 1 = 1 }
"#,
    )
    .unwrap();

    let pack = pcgen_import::compile_toml_source(&dir.join("profile.toml"))
        .expect("compile class_magic id!=name profile");
    let engine = Engine::new(pack);

    let entity_by_id = engine
        .class_magic_entity("binder_id")
        .expect("class_magic_entity should find class by id");
    assert_eq!(entity_by_id.name, "Binder Display Name");
    assert!(entity_by_id.metadata.class_magic.is_some());

    let entity_by_name = engine
        .class_magic_entity("Binder Display Name")
        .expect("class_magic_entity should still find class by name");
    assert_eq!(entity_by_name.id, entity_by_id.id);

    let entity_spaced = engine
        .class_magic_entity("Binder With Spaces")
        .expect("class_magic_entity should find spaced class id");
    assert_eq!(entity_spaced.name, "Binder Alt Display");

    let classes_with_magic = engine.classes_with_magic();
    assert!(
        classes_with_magic.iter().any(|c| c.id == "binder_id"),
        "classes_with_magic must include binder_id: {:?}",
        classes_with_magic.iter().map(|c| &c.id).collect::<Vec<_>>()
    );
    assert!(
        classes_with_magic.iter().any(|c| c.id == "Binder With Spaces"),
        "classes_with_magic must include Binder With Spaces: {:?}",
        classes_with_magic.iter().map(|c| &c.id).collect::<Vec<_>>()
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn skill_ranks_deduplicated_30e_migration_does_not_double_count_min_count_at_runtime() {
    let dir = std::env::temp_dir().join(format!(
        "gladius-m0-skill-ranks-dedup-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let books_dir = dir.join("books");
    std::fs::create_dir_all(books_dir.join("legacy_30")).unwrap();

    std::fs::copy(
        workspace_root().join("data/conversions/edition_30_to_35.toml"),
        dir.join("conversion.toml"),
    )
    .unwrap();

    std::fs::write(
        dir.join("profile.toml"),
        r#"
format = "gladius.profile"
id = "test_skill_ranks_dedup"
title = "Test Skill Ranks Dedup"
legacy_policy = "supersede_to_variant"
include_tiers = ["wotc_core", "wotc_legacy"]
conversion = "conversion.toml"
books_dir = "books"
"#,
    )
    .unwrap();

    std::fs::write(
        books_dir.join("legacy_30/book.toml"),
        r#"
format = "gladius.book"
id = "legacy_30"
title = "Legacy 3.0e"
publisher = "Wizards of the Coast"
edition = "3.0e"
tier = "wotc_legacy"

[[races]]
id = "Human"
name = "Human"
size = "M"
speed_feet = 30
creature_type = "Humanoid"

[[classes]]
id = "Ranger"
name = "Ranger"
hit_die = 8
max_level = 20
attack = "full"
fortitude = "good"
reflex = "good"
will = "poor"
skill_points = 6
class_skills = ["Survival", "Climb"]

[[skills]]
id = "Survival"
name = "Survival"
key_stat = "WIS"

[[skills]]
id = "Climb"
name = "Climb"
key_stat = "STR"

[[feats]]
id = "DupSkillRanksFeat"
name = "Dup Skill Ranks Feat"
requirements = [
  { skill_ranks = { specs = [{ name = "Wilderness Lore", min_ranks = 4 }, { name = "Intuit Direction", min_ranks = 4 }, { name = "Climb", min_ranks = 4 }], min_count = 2 } },
]
"#,
    )
    .unwrap();

    let pack = pcgen_import::compile_toml_source(&dir.join("profile.toml"))
        .expect("compile skill_ranks dedup profile");
    let engine = Engine::new(pack);

    let mut draft = CharacterDraft {
        id: "dup_skill_ranks".into(),
        name: "Dup Skill Ranks".into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats: base_stats(10),
        advancement: vec![AdvancementFrame::single(1, "Ranger", 1, 8, 0)],
        build_history: Some(pcgen_core::build::BuildHistory {
            initial_stats: base_stats(10),
            initial_alignment: "TN".into(),
            recorded_through: 1,
            events: vec![
                pcgen_core::build::BuildEvent {
                    level: 1,
                    action: pcgen_core::build::Acquisition::Skill {
                        name: "Survival".into(),
                        ranks: 4.0,
                    },
                },
                pcgen_core::build::BuildEvent {
                    level: 1,
                    action: pcgen_core::build::Acquisition::Feat {
                        name: "Dup Skill Ranks Feat".into(),
                    },
                },
            ],
        }),
        ..Default::default()
    };
    draft.skills.insert("Survival".into(), 4.0);
    draft
        .abilities
        .push(("FEAT".into(), "Dup Skill Ranks Feat".into()));

    let audit = engine.audit_build(&draft);
    let decision = audit
        .decisions
        .iter()
        .find(|d| d.subject == "Dup Skill Ranks Feat")
        .expect("Dup Skill Ranks Feat rule decision");
    assert_eq!(
        decision.status,
        pcgen_core::build::DecisionStatus::Failed,
        "Survival 4 alone must NOT satisfy min_count = 2 after Wilderness Lore + Intuit Direction deduplicate to Survival: {:?}",
        decision
    );

    let _ = std::fs::remove_dir_all(&dir);
}
