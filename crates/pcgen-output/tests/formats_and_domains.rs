use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
use pcgen_core::class_play::PactQuality;
use pcgen_core::coords::CutId;
use pcgen_core::domain::EquipmentDefinition;
use pcgen_core::facet_mask::{CutSkillEntry, CutSpec, FacetMask};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::{RuleLens, SkillRankModel};
use pcgen_core::shadow_magic::MysteryGrade;
use pcgen_core::truenaming::UtteranceLexicon;
use pcgen_core::weapon_modes::{
    CreatureSize, DoubleWeaponEnd, DrawAction, PostThrowState, WeaponSpec, WeaponUsageMode,
};
use pcgen_core::{BuildProvenance, DomainSpell};
use pcgen_engine_core::lens_eval::{project_cut, LeafSkillState, SkillEvalContext, SkillModifier};
use pcgen_engine_core::{
    BoundVestigeSnapshot, CharacterSnapshot, CompanionSnapshot, IncarnumSnapshot,
    MartialAdeptSnapshot, MartialTrackSnapshot, PactBindingSnapshot, ShadowMagicSnapshot,
    SnapshotDomain, TruenamingSnapshot, TurningMode, TurningSnapshot,
};
use pcgen_output::{
    build_foundry_vtt_actor, render, render_csv, render_foundry_vtt, render_html, render_json,
    render_markdown, render_statblock, render_template_snapshot, render_text, snapshot_context,
    OutputFormat,
};
use std::collections::BTreeMap;

fn rich_character_snapshot() -> CharacterSnapshot {
    let mut longsword = EquipmentDefinition::new("Longsword", "Longsword");
    longsword.cost_gp = 15.0;
    longsword.weight_lb = 4.0;
    longsword.damage = Some("1d8".into());
    longsword.crit_mult = Some("x2".into());
    longsword.crit_range = Some(2);
    longsword.location = Some("Equipped".into());
    longsword.type_tags = vec!["Weapon".into(), "Melee".into()];

    let mut chain_shirt = EquipmentDefinition::new("Chain Shirt", "Chain Shirt");
    chain_shirt.cost_gp = 100.0;
    chain_shirt.weight_lb = 25.0;
    chain_shirt.armor_bonus = 4;
    chain_shirt.max_dex_bonus = Some(4);
    chain_shirt.armor_check_penalty = -2;
    chain_shirt.location = Some("Equipped".into());
    chain_shirt.type_tags = vec!["Armor".into(), "Light".into()];

    CharacterSnapshot {
        draft_id: "draft-aria-001".into(),
        name: "Aria Starweaver".into(),
        race_id: "Elf".into(),
        creature_type: Some("Humanoid (Elf)".into()),
        total_level: 7,
        size_rank: 4,
        stats: BTreeMap::from([
            ("STR".into(), 18),
            ("DEX".into(), 14),
            ("CON".into(), 12),
            ("INT".into(), 16),
            ("WIS".into(), 10),
            ("CHA".into(), 9),
        ]),
        hit_points: 52,
        skill_points: 40,
        feat_slots: 3,
        base_attack_bonus: 5,
        melee_attack: 9,
        ranged_attack: 7,
        grapple_attack: 9,
        initiative: 6,
        armor_class: 18,
        armor_bonus: 4,
        shield_bonus: 2,
        touch_ac: 12,
        flat_footed_ac: 16,
        saves: BTreeMap::from([
            ("Fortitude".into(), 6),
            ("Reflex".into(), 5),
            ("Will".into(), 7),
        ]),
        skills: BTreeMap::from([
            ("Concentration".into(), 11),
            ("Knowledge (Arcana)".into(), 13),
            ("Spot".into(), 9),
        ]),
        caster_levels: BTreeMap::from([("Wizard".into(), 5)]),
        spell_slots: BTreeMap::from([("Wizard|3".into(), 2)]),
        spell_dcs: BTreeMap::from([("Fireball".into(), 16), ("Magic Missile".into(), 14)]),
        prepared_spells: BTreeMap::from([("Wizard|Fireball".into(), 2)]),
        has_spellbook: true,
        domain_spells: BTreeMap::from([(
            "Sun".into(),
            vec![DomainSpell {
                name: "Searing Light".into(),
                level: 3,
            }],
        )]),
        manifester_levels: BTreeMap::from([("Psychic Warrior".into(), 2)]),
        power_points: BTreeMap::from([("Psychic Warrior".into(), 5)]),
        powers_known: BTreeMap::from([("Psychic Warrior".into(), vec!["Expansion".into()])]),
        ability_pools: BTreeMap::from([("FEAT".into(), 3)]),
        active_abilities: vec!["Improved Initiative".into(), "Power Attack".into()],
        languages: vec!["Common".into(), "Elven".into()],
        vision: vec!["Low-Light Vision".into()],
        damage_reduction: vec!["5/cold iron".into()],
        spell_resistance: Some(15),
        natural_attacks: vec!["Claw (1d4)".into()],
        movement: BTreeMap::from([("walk".into(), 30)]),
        equipment: vec![longsword, chain_shirt],
        companions: vec![CompanionSnapshot {
            companion_type: "Animal Companion".into(),
            master_level: 5,
            race_id: Some("Wolf".into()),
            hit_dice_bonus: 2,
            armor_class_bonus: 2,
            abilities: vec!["Link".into(), "Share Spells".into()],
            ..Default::default()
        }],
        variables: BTreeMap::from([
            ("ClassLevel_wizard".into(), 5),
            ("ClassLevel_psychic_20warrior".into(), 2),
            ("ClassLevel_psychic_warrior".into(), 2),
        ]),
        provenance: BuildProvenance {
            rules_fingerprint: "sha256:abc123".into(),
            ..Default::default()
        },
        turning: Some(TurningSnapshot {
            level: 5,
            mode: TurningMode::Turn,
            times_per_day: 2,
            damage_bonus: 4,
            note: None,
        }),
        pact_binding: Some(PactBindingSnapshot {
            effective_binder_level: 3,
            binding_check_bonus: 5,
            max_vestige_level: 2,
            max_simultaneous_vestiges: 1,
            pact_augmentations: 1,
            soul_guardian_immunities: vec![],
            bound_vestiges: vec![BoundVestigeSnapshot {
                vestige_id: "Naberius".into(),
                name: "Naberius".into(),
                level: 1,
                binding_dc: 15,
                binding_check: 18,
                pact_quality: PactQuality::Good,
                sign_shown: true,
                sign: "Grinning skull".into(),
                influence: String::new(),
                granted_abilities: vec!["Faster Ability Healing".into()],
                ability_cooldowns: BTreeMap::new(),
            }],
        }),
        shadow_magic: Some(ShadowMagicSnapshot {
            effective_shadowcaster_level: 4,
            casting_ability: "INT".into(),
            save_dc_ability: "CHA".into(),
            save_dc_base: 10,
            max_mystery_level: 2,
            max_mystery_grade: MysteryGrade::Apprentice,
            fundamentals_known_limit: 3,
            mysteries_known_limit: 4,
            fundamentals_at_will: false,
            casting_classes: vec!["Shadowcaster".into()],
            uses_per_mystery_by_grade: BTreeMap::new(),
            cast_mode_by_grade: BTreeMap::new(),
            mysteries_cast_today: BTreeMap::new(),
            mystery_uses_remaining: BTreeMap::new(),
        }),
        truenaming: Some(TruenamingSnapshot {
            effective_truenamer_level: 3,
            truespeak_bonus: 11,
            save_dc_ability: "CHA".into(),
            save_dc_base: 10,
            evolving_mind_known_limit: 3,
            crafted_tool_known_limit: 0,
            perfected_map_known_limit: 0,
            max_level_by_lexicon: BTreeMap::from([(UtteranceLexicon::EvolvingMind, 1)]),
            law_of_resistance: true,
            law_of_sequence: true,
            utterances_spoken_today: BTreeMap::new(),
            law_of_resistance_modifiers: BTreeMap::new(),
        }),
        martial_adept: Some(MartialAdeptSnapshot {
            tracks: vec![MartialTrackSnapshot {
                class_id: "Warblade".into(),
                initiator_level: 4,
                max_maneuver_level: 2,
                disciplines: vec!["Iron Heart".into()],
                maneuvers_known_limit: 5,
                maneuvers_readied_limit: 3,
                stances_known_limit: 2,
                granted_maneuvers: 0,
                known_maneuvers: vec![],
                known_stances: vec![],
            }],
            disciplines: vec!["Iron Heart".into()],
            highest_initiator_level: 4,
            max_maneuver_level: 2,
            total_readied_limit: 3,
            readied_maneuvers: vec!["Steel Wind".into()],
            expended_maneuvers: vec![],
            available_maneuvers: vec!["Steel Wind".into()],
            active_stance: Some("Blood in the Water".into()),
        }),
        incarnum: Some(IncarnumSnapshot {
            meldshaper_level: 3,
            essentia_pool: 2,
            invested_essentia_total: 1,
            uninvested_essentia: 1,
            max_soulmelds: 3,
            max_chakra_binds: 1,
            unlocked_chakras: vec!["Crown".into()],
            base_essentia_capacity: 1,
            soulmeld_capacity_bonus: 0,
            totem_capacity_bonus: 0,
            meldshaping_classes: vec!["Incarnate".into()],
            receptacle_capacities: BTreeMap::from([("Crystal Helm".into(), 1)]),
            shaped_soulmelds: vec!["Crystal Helm".into()],
            chakra_binds: BTreeMap::new(),
            invested_essentia: BTreeMap::from([("Crystal Helm".into(), 1)]),
        }),
        ..Default::default()
    }
}

#[test]
fn all_seven_output_formats_parse_extensions_and_render() {
    assert_eq!(OutputFormat::ALL.len(), 7);
    let cases = [
        ("text", OutputFormat::Text, "txt"),
        ("TXT", OutputFormat::Text, "txt"),
        ("plain", OutputFormat::Text, "txt"),
        ("markdown", OutputFormat::Markdown, "md"),
        ("md", OutputFormat::Markdown, "md"),
        ("csv", OutputFormat::Csv, "csv"),
        ("json", OutputFormat::Json, "json"),
        ("html", OutputFormat::Html, "html"),
        ("htm", OutputFormat::Html, "html"),
        ("statblock", OutputFormat::Statblock, "txt"),
        ("sb", OutputFormat::Statblock, "txt"),
        ("STATBLOCK", OutputFormat::Statblock, "txt"),
        ("foundry-vtt", OutputFormat::FoundryVtt, "json"),
        ("foundry", OutputFormat::FoundryVtt, "json"),
        ("foundry_vtt", OutputFormat::FoundryVtt, "json"),
        ("d35e", OutputFormat::FoundryVtt, "json"),
        ("D35E", OutputFormat::FoundryVtt, "json"),
    ];
    for (name, expected_format, expected_ext) in cases {
        assert_eq!(
            OutputFormat::from_name(name),
            Some(expected_format),
            "{name}"
        );
        assert_eq!(expected_format.extension(), expected_ext, "{name}");
    }
    assert_eq!(OutputFormat::from_name("pdf"), None);

    let snapshot = rich_character_snapshot();
    for &format in OutputFormat::ALL {
        let rendered = render(&snapshot, format).expect("render should succeed");
        assert!(!rendered.is_empty(), "{format:?} produced empty output");
        assert!(
            rendered.contains("Aria Starweaver"),
            "{format:?} missing character name"
        );
    }
}

#[test]
fn partial_domain_companions_unavailable_preserves_available_domains() {
    let mut snapshot = rich_character_snapshot();
    snapshot.record_diagnostic(
        SnapshotDomain::Companions,
        "companion Wolf progression formula <bad>",
    );

    assert!(!snapshot.is_available());
    assert!(snapshot.any_domain_available());
    assert!(snapshot.is_domain_available(SnapshotDomain::CoreStats));
    assert!(snapshot.is_domain_available(SnapshotDomain::Combat));
    assert!(snapshot.is_domain_available(SnapshotDomain::Skills));
    assert!(snapshot.is_domain_available(SnapshotDomain::Spellcasting));
    assert!(!snapshot.is_domain_available(SnapshotDomain::Companions));

    // Plain text
    let text = render_text(&snapshot);
    assert!(!text.contains("Derived values: unavailable"));
    assert!(text.contains("HP:         52"));
    assert!(text.contains("Spot"));
    assert!(text.contains("Fireball"));
    assert!(text.contains("Companions (unavailable)"));
    assert!(text.contains("companion Wolf progression formula <bad>"));
    assert!(!text.contains("Share Spells"));

    // Markdown
    let md = render_markdown(&snapshot);
    assert!(!md.contains("Derived values: unavailable"));
    assert!(md.contains("**HP:** 52"));
    assert!(md.contains("- Spot: +9"));
    assert!(md.contains("- Fireball: DC 16"));
    assert!(md.contains("## Companions (Unavailable)"));
    assert!(md.contains("companion Wolf progression formula <bad>"));
    assert!(!md.contains("Share Spells"));

    // CSV
    let csv = render_csv(&snapshot);
    assert!(!csv.starts_with("Status,Reason"));
    assert!(csv.contains("combat,hp,52"));
    assert!(csv.contains("skill,Spot,9"));
    assert!(csv.contains("spell_dc,Fireball,16"));
    assert!(csv.contains("domain_unavailable,companions,companion Wolf progression formula <bad>"));
    assert!(!csv.contains("companion,Animal Companion"));

    // HTML
    let html = render_html(&snapshot);
    assert!(!html.contains("Derived values: unavailable"));
    assert!(html.contains("<h2>Combat</h2>"));
    assert!(html.contains("52"));
    assert!(html.contains("<h2>Skills</h2>"));
    assert!(html.contains("<h2>Spellcasting</h2>"));
    assert!(html.contains("<h2>Companions</h2>"));
    assert!(html.contains("domain-alert"));
    assert!(html.contains("companion Wolf progression formula &lt;bad&gt;"));
    assert!(!html.contains("<bad>"));
    assert!(!html.contains("Share Spells"));

    // JSON
    let json: serde_json::Value = serde_json::from_str(&render_json(&snapshot).unwrap()).unwrap();
    assert_eq!(json["validity"]["status"], "unavailable");
    assert_eq!(json["domain_validity"]["combat"]["status"], "available");
    assert_eq!(
        json["domain_validity"]["companions"]["status"],
        "unavailable"
    );
    assert_eq!(json["hit_points"], 52);
    assert_eq!(json["skills"]["Spot"], 9);
    assert!(json["companions"].is_null());

    // Statblock
    let sb = render_statblock(&snapshot);
    assert!(!sb.contains("Derived values: unavailable"));
    assert!(sb.contains("hp 52"));
    assert!(sb.contains("Spot +9"));
    assert!(sb.contains("Fireball (DC 16)"));
    assert!(sb.contains("Companions: unavailable (companion Wolf progression formula <bad>)"));
    assert!(sb.contains("DOMAIN VALIDITY WARNINGS"));
    assert!(!sb.contains("Share Spells"));

    // Foundry VTT
    let actor = build_foundry_vtt_actor(&snapshot);
    assert_eq!(actor["system"]["attributes"]["hp"]["value"], 52);
    assert_eq!(actor["system"]["skills"]["spot"]["total"], 9);
    assert_eq!(
        actor["system"]["resources"]["spellcasting"]["casterLevels"]["Wizard"],
        5
    );
    assert!(actor["system"]["resources"]["companions"].is_null());
    assert_eq!(
        actor["flags"]["gladius"]["domain_validity"]["companions"]["status"],
        "unavailable"
    );

    // Template context
    let ctx = snapshot_context(&snapshot);
    assert_eq!(ctx["hp"], 52);
    assert_eq!(ctx["skills"][2]["name"], "Spot");
}

#[test]
fn isolated_skills_spellcasting_and_non_vancian_failures_never_leak_values_or_fabricate_zeros() {
    let mut snapshot = rich_character_snapshot();
    snapshot.skills.insert("Stealth".into(), 88888);
    snapshot.spell_dcs.insert("Meteor Swarm".into(), 88888);
    if let Some(inc) = snapshot.incarnum.as_mut() {
        inc.essentia_pool = 88888;
    }
    snapshot.record_diagnostic(SnapshotDomain::Skills, "broken skill rank formula");
    snapshot.record_diagnostic(SnapshotDomain::Spellcasting, "broken spell DC formula");
    snapshot.record_diagnostic(SnapshotDomain::NonVancian, "broken essentia formula");

    for format in OutputFormat::ALL {
        let rendered = render(&snapshot, *format).expect("render should succeed");
        assert!(
            !rendered.contains("88888"),
            "{format:?} leaked unavailable domain value"
        );
        assert!(
            rendered.contains("52"),
            "{format:?} should still render available Combat HP"
        );
        assert!(
            rendered.contains("broken skill rank formula"),
            "{format:?} missing Skills diagnostic"
        );
        assert!(
            rendered.contains("broken spell DC formula"),
            "{format:?} missing Spellcasting diagnostic"
        );
        assert!(
            rendered.contains("broken essentia formula"),
            "{format:?} missing NonVancian diagnostic"
        );
    }

    let actor = build_foundry_vtt_actor(&snapshot);
    assert!(actor["system"]["skills"].is_null());
    assert!(actor["system"]["resources"]["spellcasting"].is_null());
    assert!(actor["system"]["resources"]["nonVancian"].is_null());
    let items = actor["items"].as_array().expect("items array");
    assert!(
        !items.iter().any(|item| item["type"] == "spell"),
        "Foundry VTT must omit spell items when Spellcasting is unavailable"
    );
    assert!(
        items.iter().any(|item| item["type"] == "equipment"),
        "Foundry VTT should still emit equipment items when Combat is available"
    );

    let ctx = snapshot_context(&snapshot);
    assert_eq!(ctx["hp"], 52);
    assert!(ctx["skills"].is_null());
    assert!(ctx["spells"].is_null());
}

#[test]
fn core_stats_diagnostic_cascades_to_global_unavailable() {
    let mut snapshot = rich_character_snapshot();
    snapshot.hit_points = 77777;
    snapshot.skills.insert("Jump".into(), 77777);
    snapshot.record_diagnostic(SnapshotDomain::CoreStats, "invalid base STR");

    assert!(!snapshot.any_domain_available());
    assert!(!snapshot.is_domain_available(SnapshotDomain::CoreStats));

    for rendered in [
        render_text(&snapshot),
        render_markdown(&snapshot),
        render_html(&snapshot),
        render_statblock(&snapshot),
        render_template_snapshot("${hp}", &snapshot),
    ] {
        assert!(rendered.contains("Derived values: unavailable"));
        assert!(rendered.contains("invalid base STR"));
        assert!(!rendered.contains("77777"));
    }

    let csv = render_csv(&snapshot);
    assert!(csv.starts_with("Status,Reason\nUnavailable,"));
    assert!(!csv.contains("77777"));

    let actor = build_foundry_vtt_actor(&snapshot);
    assert!(actor["system"]["abilities"].is_null());
    assert!(actor["system"]["attributes"].is_null());
    assert!(actor["system"]["skills"].is_null());
    assert!(actor["system"]["saves"].is_null());
    assert!(actor["system"]["resources"].is_null());
    assert_eq!(actor["items"].as_array().unwrap().len(), 0);
    assert_eq!(
        actor["flags"]["gladius"]["validity"]["status"],
        "unavailable"
    );
    assert!(!render_foundry_vtt(&snapshot).unwrap().contains("77777"));
}

#[test]
fn statblock_layout_includes_standard_35e_blocks_and_deduplicates_classes() {
    let snapshot = rich_character_snapshot();
    let sb = render_statblock(&snapshot);

    for expected in [
        "Aria Starweaver",
        "Elf — Psychic Warrior 2 / Wizard 5 (Level 7)",
        "Medium Humanoid (Elf)",
        "Init +6; Senses Low-Light Vision",
        "DEFENSE",
        "AC 18, touch 12, flat-footed 16 (+4 armor, +2 shield)",
        "hp 52 (7 HD); DR 5/cold iron; SR 15",
        "Fort +6, Ref +5, Will +7",
        "OFFENSE",
        "Speed walk 30 ft.",
        "BAB +5; Melee +9; Ranged +7; Grp +9",
        "Natural Attacks Claw (1d4)",
        "Special Attacks Turn Undead 2/day (level 5, 2d6+4 damage)",
        "STATISTICS",
        "Abilities STR 18 (+4), DEX 14 (+2), CON 12 (+1), INT 16 (+3), WIS 10 (+0), CHA 9 (-1)",
        "Skills Concentration +11, Knowledge (Arcana) +13, Spot +9",
        "SPELLCASTING",
        "Caster Levels: Wizard CL 5",
        "Prepared: Wizard|Fireball (x2)",
        "Spell DCs: Fireball (DC 16), Magic Missile (DC 14)",
        "Domain (Sun): Searing Light",
        "PSIONICS",
        "Manifester Levels: Psychic Warrior ML 2",
        "Power Points: Psychic Warrior 5 PP",
        "Powers Known (Psychic Warrior): Expansion",
        "NON-VANCIAN SYSTEMS",
        "Pact Binding:",
        "Shadow Magic:",
        "Truenaming:",
        "Martial Adepts:",
        "Incarnum:",
        "COMPANIONS",
        "Animal Companion (Wolf, master level 5, HD +2, AC +2)",
        "Feats & Features: Improved Initiative, Power Attack",
        "Languages: Common, Elven",
        "Gear: Longsword, Chain Shirt",
    ] {
        assert!(
            sb.contains(expected),
            "statblock missing `{expected}`:\n{sb}"
        );
    }
    assert!(
        !sb.contains("DOMAIN VALIDITY WARNINGS"),
        "clean statblock should not emit partial warnings"
    );
    assert_eq!(
        sb.matches("Psychic Warrior 2").count(),
        1,
        "duplicate ClassLevel_* aliases must be deduplicated"
    );
}

#[test]
fn foundry_vtt_export_schema_is_deterministic_and_complete() {
    let snapshot = rich_character_snapshot();
    let first = render_foundry_vtt(&snapshot).expect("first render");
    let second = render_foundry_vtt(&snapshot).expect("second render");
    assert_eq!(first, second, "Foundry VTT JSON must be deterministic");

    let actor: serde_json::Value = serde_json::from_str(&first).expect("valid JSON");
    assert_eq!(actor["name"], "Aria Starweaver");
    assert_eq!(actor["type"], "character");

    // Abilities
    assert_eq!(actor["system"]["abilities"]["str"]["value"], 18);
    assert_eq!(actor["system"]["abilities"]["str"]["mod"], 4);
    assert_eq!(actor["system"]["abilities"]["cha"]["value"], 9);
    assert_eq!(actor["system"]["abilities"]["cha"]["mod"], -1);

    // Attributes
    assert_eq!(actor["system"]["attributes"]["hp"]["value"], 52);
    assert_eq!(actor["system"]["attributes"]["hp"]["max"], 52);
    assert_eq!(actor["system"]["attributes"]["ac"]["normal"]["total"], 18);
    assert_eq!(actor["system"]["attributes"]["ac"]["touch"]["total"], 12);
    assert_eq!(
        actor["system"]["attributes"]["ac"]["flatFooted"]["total"],
        16
    );
    assert_eq!(actor["system"]["attributes"]["bab"]["total"], 5);
    assert_eq!(actor["system"]["attributes"]["init"]["total"], 6);
    assert_eq!(actor["system"]["attributes"]["speed"]["walk"]["total"], 30);
    assert_eq!(actor["system"]["attributes"]["sr"]["total"], 15);

    // Details
    assert_eq!(actor["system"]["details"]["race"], "Elf");
    assert_eq!(actor["system"]["details"]["level"]["value"], 7);
    assert_eq!(actor["system"]["details"]["size"], "med");
    assert_eq!(actor["system"]["details"]["creatureType"], "Humanoid (Elf)");

    // Skills & Saves
    assert_eq!(actor["system"]["skills"]["spot"]["total"], 9);
    assert_eq!(
        actor["system"]["skills"]["knowledge_arcana"]["label"],
        "Knowledge (Arcana)"
    );
    assert_eq!(actor["system"]["saves"]["fort"]["total"], 6);
    assert_eq!(actor["system"]["saves"]["ref"]["total"], 5);
    assert_eq!(actor["system"]["saves"]["will"]["total"], 7);

    // Resources
    assert_eq!(actor["system"]["resources"]["skillPoints"], 40);
    assert_eq!(actor["system"]["resources"]["featSlots"], 3);
    assert_eq!(
        actor["system"]["resources"]["spellcasting"]["casterLevels"]["Wizard"],
        5
    );
    assert_eq!(
        actor["system"]["resources"]["psionics"]["powerPoints"]["Psychic Warrior"],
        5
    );
    assert_eq!(
        actor["system"]["resources"]["nonVancian"]["incarnum"]["meldshaper_level"],
        3
    );

    // Items (classes, feats, spells, equipment)
    let items = actor["items"].as_array().expect("items must be array");
    for item in items {
        let id = item["_id"].as_str().expect("item _id");
        assert_eq!(id.len(), 16, "Foundry _id must be 16 hex chars: {id}");
    }
    let class_names: Vec<&str> = items
        .iter()
        .filter(|i| i["type"] == "class")
        .filter_map(|i| i["name"].as_str())
        .collect();
    assert_eq!(class_names, vec!["Psychic Warrior", "Wizard"]);

    let feat_names: Vec<&str> = items
        .iter()
        .filter(|i| i["type"] == "feat")
        .filter_map(|i| i["name"].as_str())
        .collect();
    assert_eq!(feat_names, vec!["Improved Initiative", "Power Attack"]);

    let fireball = items
        .iter()
        .find(|i| i["type"] == "spell" && i["name"] == "Fireball")
        .expect("Fireball spell item");
    assert_eq!(fireball["system"]["saveDc"], 16);
    assert_eq!(fireball["system"]["preparation"]["preparedAmount"], 2);
    assert_eq!(fireball["system"]["source"], "Wizard");

    let longsword = items
        .iter()
        .find(|i| i["type"] == "equipment" && i["name"] == "Longsword")
        .expect("Longsword equipment item");
    assert_eq!(longsword["system"]["subType"], "weapon");
    assert_eq!(longsword["system"]["equipped"], true);
    assert_eq!(longsword["system"]["damage"], "1d8");

    let chain_shirt = items
        .iter()
        .find(|i| i["type"] == "equipment" && i["name"] == "Chain Shirt")
        .expect("Chain Shirt equipment item");
    assert_eq!(chain_shirt["system"]["subType"], "armor");
    assert_eq!(chain_shirt["system"]["armor"]["value"], 4);

    // Flags provenance & domain_validity
    assert_eq!(actor["flags"]["gladius"]["draftId"], "draft-aria-001");
    assert_eq!(
        actor["flags"]["gladius"]["provenance"]["rules_fingerprint"],
        "sha256:abc123"
    );
    assert_eq!(actor["flags"]["gladius"]["validity"]["status"], "available");
    assert_eq!(
        actor["flags"]["gladius"]["domain_validity"]["core_stats"]["status"],
        "available"
    );
    assert_eq!(
        actor["flags"]["gladius"]["domain_validity"]["companions"]["status"],
        "available"
    );
}

#[test]
fn html_sheet_has_print_ready_css_and_card_classes() {
    let snapshot = rich_character_snapshot();
    let html = render_html(&snapshot);

    for needle in [
        "@page{size:letter;margin:.5in}",
        "@media print{",
        "break-inside:avoid;page-break-inside:avoid",
        ".stat-card",
        ".spell-card",
        ".non-vancian-card",
        ".print-page-break",
        "break-before:page;page-break-before:always",
        "border:1px solid #000",
        "<section class=\"sheet-card stat-card\"><h2>Ability Scores</h2>",
        "<section class=\"sheet-card stat-card\"><h2>Combat</h2>",
        "<section class=\"sheet-card spell-card\"><h2>Spellcasting</h2>",
        "<section class=\"sheet-card spell-card\"><h2>Psionics</h2>",
        "<section class=\"sheet-card non-vancian-card\"><h2>Pact Binding</h2>",
        "<section class=\"sheet-card non-vancian-card\"><h2>Incarnum</h2>",
        "<hr class=\"print-page-break\">",
    ] {
        assert!(
            html.contains(needle),
            "HTML missing print/card token `{needle}`"
        );
    }
    assert!(
        !html.to_lowercase().contains("unavailable"),
        "available HTML sheet must not contain the word unavailable"
    );
}

#[test]
fn csv_escapes_commas_and_quotes_cleanly() {
    let mut snapshot = CharacterSnapshot {
        name: "Alder, \"The Bold\"".into(),
        race_id: "Human".into(),
        total_level: 1,
        ..Default::default()
    };
    snapshot.record_diagnostic(
        SnapshotDomain::Companions,
        "error: bad \"wolf\", missing HD",
    );
    let csv = render_csv(&snapshot);
    assert!(csv.contains("identity,name,\"Alder, \"\"The Bold\"\"\""));
    assert!(csv.contains("domain_unavailable,companions,\"error: bad \"\"wolf\"\", missing HD\""));
}

#[test]
fn isolated_combat_psionics_and_general_failures_gate_only_affected_domains() {
    let mut snapshot = rich_character_snapshot();
    snapshot.hit_points = 66666;
    snapshot
        .power_points
        .insert("Psychic Warrior".into(), 66666);
    snapshot.active_abilities.push("SecretFeat66666".into());
    snapshot.record_diagnostic(SnapshotDomain::Combat, "armor slot conflict");
    snapshot.record_diagnostic(SnapshotDomain::Psionics, "missing manifester table");
    snapshot.record_diagnostic(SnapshotDomain::General, "unbounded exotic pool");

    assert!(snapshot.is_domain_available(SnapshotDomain::CoreStats));
    assert!(snapshot.is_domain_available(SnapshotDomain::Skills));
    assert!(snapshot.is_domain_available(SnapshotDomain::Spellcasting));
    assert!(!snapshot.is_domain_available(SnapshotDomain::Combat));
    assert!(!snapshot.is_domain_available(SnapshotDomain::Psionics));
    assert!(!snapshot.is_domain_available(SnapshotDomain::General));

    for format in OutputFormat::ALL {
        let rendered = render(&snapshot, *format).expect("render should succeed");
        assert!(
            !rendered.contains("66666"),
            "{format:?} leaked Combat/Psionics/General sentinel value"
        );
        assert!(
            rendered.contains("Spot") || rendered.contains("spot"),
            "{format:?} should still render available Skills"
        );
        assert!(
            rendered.contains("Fireball"),
            "{format:?} should still render available Spellcasting"
        );
        assert!(
            rendered.contains("armor slot conflict"),
            "{format:?} missing Combat diagnostic"
        );
        assert!(
            rendered.contains("missing manifester table"),
            "{format:?} missing Psionics diagnostic"
        );
        assert!(
            rendered.contains("unbounded exotic pool"),
            "{format:?} missing General diagnostic"
        );
    }

    let actor = build_foundry_vtt_actor(&snapshot);
    assert!(actor["system"]["attributes"].is_null());
    assert!(actor["system"]["saves"].is_null());
    assert!(actor["system"]["resources"]["psionics"].is_null());
    assert!(actor["system"]["resources"]["abilityPools"].is_null());
    assert!(actor["flags"]["gladius"]["provenance"].is_null());
    assert_eq!(actor["system"]["abilities"]["str"]["value"], 18);
    assert_eq!(actor["system"]["skills"]["spot"]["total"], 9);

    let items = actor["items"].as_array().expect("items array");
    assert!(!items.iter().any(|item| item["type"] == "equipment"));
    assert!(!items.iter().any(|item| item["type"] == "feat"));
    assert!(items.iter().any(|item| item["type"] == "spell"));

    // Template rendering honors partial availability without fabricating zeros.
    let tmpl = render_template_snapshot(
        "Name=${name};HP=[${hp}];Skills=[<#list skills as s>${s.name}</#list>];Spells=[<#list spells as sp>${sp.name}</#list>]",
        &snapshot,
    );
    assert!(tmpl.contains("Name=Aria Starweaver"));
    assert!(
        tmpl.contains("HP=[]"),
        "unavailable HP must not emit 0 or stale value: {tmpl}"
    );
    assert!(tmpl.contains("Spot"));
    assert!(tmpl.contains("Fireball"));
}

fn pf1_core_cut_fixture() -> CutSpec {
    CutSpec {
        id: CutId::new("pf1_core"),
        name: "PF1 Core (35 Skills)".to_string(),
        skills: vec![
            CutSkillEntry {
                id: "acrobatics".to_string(),
                name: "Acrobatics".to_string(),
                mask: FacetMask::ACROBATICS,
                key_ability: "DEX".to_string(),
                armor_check_penalty: true,
                trained_only: false,
                sub_track: None,
            },
            CutSkillEntry {
                id: "perception".to_string(),
                name: "Perception".to_string(),
                mask: FacetMask::PERCEPTION,
                key_ability: "WIS".to_string(),
                armor_check_penalty: false,
                trained_only: false,
                sub_track: None,
            },
            CutSkillEntry {
                id: "stealth".to_string(),
                name: "Stealth".to_string(),
                mask: FacetMask::STEALTH,
                key_ability: "DEX".to_string(),
                armor_check_penalty: true,
                trained_only: false,
                sub_track: None,
            },
            CutSkillEntry {
                id: "spellcraft".to_string(),
                name: "Spellcraft".to_string(),
                mask: FacetMask::SPELLCRAFT,
                key_ability: "INT".to_string(),
                armor_check_penalty: false,
                trained_only: true,
                sub_track: None,
            },
            CutSkillEntry {
                id: "knowledge_arcana".to_string(),
                name: "Knowledge (Arcana)".to_string(),
                mask: FacetMask::KNOWLEDGE_ARCANA,
                key_ability: "INT".to_string(),
                armor_check_penalty: false,
                trained_only: true,
                sub_track: None,
            },
        ],
    }
}

fn pf1_unchained_cut_fixture() -> CutSpec {
    CutSpec {
        id: CutId::new("pf1_unchained"),
        name: "PF1 Unchained Consolidated".to_string(),
        skills: vec![
            CutSkillEntry {
                id: "athletics".to_string(),
                name: "Athletics".to_string(),
                mask: FacetMask::ACROBATICS | FacetMask::CLIMB | FacetMask::SWIM,
                key_ability: "STR".to_string(),
                armor_check_penalty: true,
                trained_only: false,
                sub_track: None,
            },
            CutSkillEntry {
                id: "perception".to_string(),
                name: "Perception".to_string(),
                mask: FacetMask::PERCEPTION,
                key_ability: "WIS".to_string(),
                armor_check_penalty: false,
                trained_only: false,
                sub_track: None,
            },
            CutSkillEntry {
                id: "stealth".to_string(),
                name: "Stealth".to_string(),
                mask: FacetMask::STEALTH,
                key_ability: "DEX".to_string(),
                armor_check_penalty: true,
                trained_only: false,
                sub_track: None,
            },
        ],
    }
}

fn sample_multi_modal_weapons() -> Vec<WeaponSpec> {
    let shortspear = WeaponSpec {
        id: "wpn_shortspear".to_string(),
        name: "Shortspear".to_string(),
        base_damage: DiceTerm::new(1, 6, 0),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(1, 0, 0),
        crit_multiplier: D20Mult::DOUBLE,
        is_light: false,
        is_finesseable: false,
        damage_types: vec!["Piercing".to_string()],
        modes: vec![
            WeaponUsageMode::MeleeOneHanded,
            WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: true,
            },
            WeaponUsageMode::Thrown {
                range_increment: 20,
                draw_action: DrawAction::MoveUnlessQuickDraw,
                post_throw_state: PostThrowState::ReturnNextTurnStart,
            },
        ],
    };
    let quarterstaff = WeaponSpec {
        id: "wpn_quarterstaff".to_string(),
        name: "Quarterstaff".to_string(),
        base_damage: DiceTerm::new(1, 6, 0),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(1, 0, 0),
        crit_multiplier: D20Mult::DOUBLE,
        is_light: false,
        is_finesseable: false,
        damage_types: vec!["Bludgeoning".to_string()],
        modes: vec![WeaponUsageMode::MeleeDouble {
            end_a: DoubleWeaponEnd {
                label: "Main End".to_string(),
                base_damage: DiceTerm::new(1, 6, 0),
                crit_profile: CritProfile::new(1, 0, 0),
                crit_multiplier: D20Mult::DOUBLE,
                damage_types: vec!["Bludgeoning".to_string()],
                counts_as_light: false,
            },
            end_b: DoubleWeaponEnd {
                label: "Off End".to_string(),
                base_damage: DiceTerm::new(1, 6, 0),
                crit_profile: CritProfile::new(1, 0, 0),
                crit_multiplier: D20Mult::DOUBLE,
                damage_types: vec!["Bludgeoning".to_string()],
                counts_as_light: true,
            },
        }],
    };
    vec![shortspear, quarterstaff]
}

fn pf1_rich_snapshot(lens: RuleLens, cut: &CutSpec) -> CharacterSnapshot {
    let mut snapshot = rich_character_snapshot();
    snapshot.name = "Valeros of Andoran".to_string();
    snapshot.active_rule_lens = lens;
    snapshot.size_rank = 4; // Medium
    snapshot.base_attack_bonus = 6;
    snapshot.melee_attack = 10;
    snapshot.ranged_attack = 8;
    snapshot.stats.insert("STR".to_string(), 18); // +4
    snapshot.stats.insert("DEX".to_string(), 14); // +2
    snapshot.stats.insert("WIS".to_string(), 12); // +1
    snapshot.stats.insert("INT".to_string(), 14); // +2
    snapshot
        .choices
        .insert("fcb_fighter".to_string(), "+6 HP".to_string());

    let mut leaf_state = LeafSkillState::new();
    leaf_state.grant_class_skills(FacetMask::ACROBATICS | FacetMask::PERCEPTION);
    leaf_state.set_lifted_rank(
        FacetMask::ACROBATICS,
        Rational::from_integer(4),
        SkillRankModel::Pf1ClassBonus,
    );
    leaf_state.set_lifted_rank(
        FacetMask::PERCEPTION,
        Rational::from_integer(5),
        SkillRankModel::Pf1ClassBonus,
    );
    leaf_state.set_lifted_rank(
        FacetMask::STEALTH,
        Rational::from_integer(2),
        SkillRankModel::Pf1ClassBonus,
    );

    let modifiers = vec![SkillModifier::new(
        "Ring of Jumping",
        FacetMask::JUMP,
        Some("competence".to_string()),
        5,
    )];
    let eval_ctx = SkillEvalContext {
        rank_model: SkillRankModel::Pf1ClassBonus,
        ability_mods: BTreeMap::from([
            ("STR".to_string(), 4),
            ("DEX".to_string(), 2),
            ("WIS".to_string(), 1),
            ("INT".to_string(), 2),
        ]),
        armor_check_penalty: -1,
    };
    snapshot.projected_skills = Some(project_cut(cut, &leaf_state, &modifiers, &eval_ctx));
    snapshot.multi_modal_weapons = sample_multi_modal_weapons();

    // Include Shortspear in equipment too so Foundry VTT deduplication is verified.
    let mut spear_eq = EquipmentDefinition::new("Shortspear", "Shortspear");
    spear_eq.type_tags = vec!["Weapon".to_string(), "Melee".to_string()];
    spear_eq.location = Some("Equipped".to_string());
    snapshot.equipment.push(spear_eq);
    snapshot
}

#[test]
fn pf1_core_lens_renders_badge_fcb_projected_skills_cmb_cmd_and_multimodal_weapons_across_all_seven_formats(
) {
    let cut = pf1_core_cut_fixture();
    let snapshot = pf1_rich_snapshot(RuleLens::pf1_core(), &cut);
    // Medium size: BAB +6, STR +4, DEX +2 => CMB +10, CMD 22, flat-footed CMD 20.

    for &format in OutputFormat::ALL {
        let rendered = match render(&snapshot, format) {
            Ok(text) => text,
            Err(err) => panic!("{format:?} render failed: {err}"),
        };
        assert!(
            rendered.contains("pf1_core"),
            "{format:?} missing active PF1 rule lens badge:\n{rendered}"
        );
        assert!(
            rendered.contains("PF1 Favored Class Bonus"),
            "{format:?} missing FCB summary:\n{rendered}"
        );
        assert!(
            rendered.contains("Shortspear"),
            "{format:?} missing multi-modal weapon Shortspear:\n{rendered}"
        );
        assert!(
            rendered.contains("Quarterstaff"),
            "{format:?} missing multi-modal double weapon Quarterstaff:\n{rendered}"
        );
    }

    // Text
    let text = render_text(&snapshot);
    for needle in [
        "Rule Lens:  pf1_core",
        "FCB:        PF1 Favored Class Bonus (1 favored class; fcb_fighter=+6 HP)",
        "CMB:        +10",
        "CMD:        22 (flat-footed 20)",
        "Melee (1H): +10 (1d6+4, 20/x2; Piercing)",
        "Melee (2H): +10 (1d6+6, 20/x2; Piercing, 1.5x STR)",
        "Thrown (20 ft): +8 (1d6+4, 20/x2; Piercing, Returning)",
        "Double (Main End):",
        "Double (Off End):",
        "Skills (PF1 Core (35 Skills))",
        "Acrobatics [Jump +5]",
    ] {
        assert!(text.contains(needle), "text missing `{needle}`:\n{text}");
    }
    assert!(!text.contains("Grapple:"));

    // Markdown
    let md = render_markdown(&snapshot);
    for needle in [
        "**Rule Lens:** pf1_core",
        "**Favored Class Bonus:** PF1 Favored Class Bonus",
        "**CMB:** +10 / **CMD:** 22 (flat-footed 20)",
        "## Attacks",
        "Melee (1H): +10",
        "Melee (2H): +10",
        "Thrown (20 ft): +8",
        "Double (Main End):",
        "## Skills (PF1 Core (35 Skills))",
        "- Acrobatics [Jump +5]: +8",
    ] {
        assert!(md.contains(needle), "markdown missing `{needle}`:\n{md}");
    }
    assert!(!md.contains("**Grapple:**"));

    // CSV
    let csv = render_csv(&snapshot);
    for needle in [
        "identity,rule_lens,pf1_core",
        "identity,skill_cut,pf1_core",
        "identity,fcb,PF1 Favored Class Bonus (1 favored class; fcb_fighter=+6 HP)",
        "combat,cmb,10",
        "combat,cmd,22",
        "combat,flat_footed_cmd,20",
        "attack,Shortspear: Melee (1H),",
        "attack,Shortspear: Thrown (20 ft),",
        "skill,Acrobatics [Jump +5],8",
    ] {
        assert!(csv.contains(needle), "csv missing `{needle}`:\n{csv}");
    }
    assert!(!csv.contains("combat,grapple,"));

    // JSON
    let json_raw = match render_json(&snapshot) {
        Ok(s) => s,
        Err(err) => panic!("render_json failed: {err}"),
    };
    let json: serde_json::Value = match serde_json::from_str(&json_raw) {
        Ok(v) => v,
        Err(err) => panic!("invalid JSON: {err}"),
    };
    assert_eq!(json["active_lens_id"], "pf1_core");
    assert_eq!(json["cmb"], 10);
    assert_eq!(json["cmd"], 22);
    assert_eq!(json["flat_footed_cmd"], 20);
    assert!(json["fcb_summary"]
        .as_str()
        .is_some_and(|s| s.contains("PF1 Favored Class Bonus")));
    assert_eq!(json["projected_skills"]["cut_id"], "pf1_core");
    assert_eq!(json["weapon_attacks"][0]["name"], "Shortspear");
    assert_eq!(json["weapon_attacks"][0]["modes"][0]["mode"], "Melee (1H)");
    assert_eq!(json["weapon_attacks"][0]["modes"][1]["mode"], "Melee (2H)");
    assert_eq!(
        json["weapon_attacks"][0]["modes"][2]["mode"],
        "Thrown (20 ft)"
    );

    // HTML
    let html = render_html(&snapshot);
    for needle in [
        "lens-badge",
        "Rule Lens: pf1_core",
        "Favored Class Bonus:",
        "<tr><th>CMB</th><td>+10</td>",
        "<tr><th>CMD</th><td>22</td><th>Flat-footed CMD</th><td>20</td></tr>",
        "<h2>Attacks</h2>",
        "<td>Shortspear</td><td>Melee (1H)</td>",
        "<td>Shortspear</td><td>Melee (2H)</td>",
        "<td>Shortspear</td><td>Thrown (20 ft)</td>",
        "<td>Quarterstaff</td><td>Double (Main End)</td>",
        "<td>Acrobatics [Jump +5]</td><td>+8</td>",
    ] {
        assert!(html.contains(needle), "html missing `{needle}`:\n{html}");
    }
    assert!(!html.contains("<th>Grapple</th>"));

    // Statblock
    let sb = render_statblock(&snapshot);
    for needle in [
        "Rule Lens: pf1_core",
        "Favored Class Bonus: PF1 Favored Class Bonus",
        "BAB +6; Melee +10; Ranged +8; CMB +10; CMD 22 (flat-footed 20)",
        "Attack Shortspear: Melee (1H): +10 (1d6+4, 20/x2; Piercing) | Melee (2H): +10 (1d6+6, 20/x2; Piercing, 1.5x STR) | Thrown (20 ft): +8 (1d6+4, 20/x2; Piercing, Returning)",
        "Attack Quarterstaff: Double (Main End):",
        "Acrobatics [Jump +5] +8",
    ] {
        assert!(sb.contains(needle), "statblock missing `{needle}`:\n{sb}");
    }
    assert!(!sb.contains("Grp +"));
}

#[test]
fn pf1_core_unchained_and_external_cut_emit_foundry_vtt_pf1_schema_and_preserve_d35e() {
    // 1. PF1 Core Foundry VTT schema
    let pf1_snap = pf1_rich_snapshot(RuleLens::pf1_core(), &pf1_core_cut_fixture());
    let first_json = match render_foundry_vtt(&pf1_snap) {
        Ok(s) => s,
        Err(err) => panic!("render_foundry_vtt PF1 failed: {err}"),
    };
    let second_json = match render_foundry_vtt(&pf1_snap) {
        Ok(s) => s,
        Err(err) => panic!("render_foundry_vtt PF1 second failed: {err}"),
    };
    assert_eq!(
        first_json, second_json,
        "PF1 Foundry JSON must be deterministic"
    );

    let actor = build_foundry_vtt_actor(&pf1_snap);
    assert_eq!(
        actor["flags"]["gladius"]["exporter"],
        "pcgen-output/foundry-vtt-pf1"
    );
    assert_eq!(actor["flags"]["gladius"]["system"], "pf1");
    assert_eq!(actor["flags"]["gladius"]["ruleLens"], "pf1_core");
    assert_eq!(actor["flags"]["gladius"]["skillCut"], "pf1_core");
    assert_eq!(actor["system"]["attributes"]["cmb"]["total"], 10);
    assert_eq!(actor["system"]["attributes"]["cmd"]["total"], 22);
    assert_eq!(actor["system"]["attributes"]["cmd"]["flatFootedTotal"], 20);
    assert_eq!(
        actor["system"]["attributes"]["savingThrows"]["fort"]["total"],
        6
    );
    assert_eq!(actor["system"]["attributes"]["speed"]["land"]["total"], 30);
    assert_eq!(actor["system"]["traits"]["size"], "med");

    // PF1 3-letter skill keys with situational sub-facet tags
    assert_eq!(
        actor["system"]["skills"]["acr"]["label"],
        "Acrobatics [Jump +5]"
    );
    assert_eq!(actor["system"]["skills"]["acr"]["ability"], "dex");
    assert_eq!(actor["system"]["skills"]["acr"]["cs"], true);
    assert_eq!(actor["system"]["skills"]["acr"]["total"], 8);
    assert_eq!(
        actor["system"]["skills"]["acr"]["situational"][0],
        "Jump +5"
    );
    assert_eq!(actor["system"]["skills"]["per"]["total"], 9);
    assert_eq!(actor["system"]["skills"]["ste"]["ability"], "dex");
    assert_eq!(actor["system"]["skills"]["spl"]["ability"], "int");
    assert_eq!(actor["system"]["skills"]["kar"]["ability"], "int");

    // Multi-modal weapon items with PF1 actions & zero duplicate equipment rows
    let items = match actor["items"].as_array() {
        Some(arr) => arr,
        None => panic!("PF1 actor items must be array"),
    };
    let shortspear = match items
        .iter()
        .find(|i| i["type"] == "weapon" && i["name"] == "Shortspear")
    {
        Some(item) => item,
        None => panic!("expected Shortspear weapon item in PF1 actor"),
    };
    let actions = match shortspear["system"]["actions"].as_array() {
        Some(arr) => arr,
        None => panic!("weapon item must carry system.actions"),
    };
    assert_eq!(actions.len(), 3);
    assert_eq!(actions[0]["name"], "Melee (1H)");
    assert_eq!(actions[0]["actionType"], "mwak");
    assert_eq!(actions[0]["attackBonus"], 10);
    assert_eq!(actions[1]["name"], "Melee (2H)");
    assert_eq!(actions[1]["actionType"], "mwak");
    assert_eq!(actions[2]["name"], "Thrown (20 ft)");
    assert_eq!(actions[2]["actionType"], "rwak");
    assert_eq!(actions[2]["attackBonus"], 8);

    // Ensure Shortspear was NOT duplicated as generic equipment
    assert!(
        !items
            .iter()
            .any(|i| i["type"] == "equipment" && i["name"] == "Shortspear"),
        "multi-modal weapon must not be duplicated as equipment"
    );
    assert!(
        items
            .iter()
            .any(|i| i["type"] == "equipment" && i["name"] == "Chain Shirt"),
        "armor equipment item must remain exported"
    );

    // 2. PF1 Unchained consolidated cut
    let unchained_snap = pf1_rich_snapshot(RuleLens::pf1_unchained(), &pf1_unchained_cut_fixture());
    let unchained_actor = build_foundry_vtt_actor(&unchained_snap);
    assert_eq!(
        unchained_actor["flags"]["gladius"]["exporter"],
        "pcgen-output/foundry-vtt-pf1"
    );
    assert_eq!(
        unchained_actor["flags"]["gladius"]["ruleLens"],
        "pf1_unchained"
    );
    assert_eq!(
        unchained_actor["flags"]["gladius"]["skillCut"],
        "pf1_unchained"
    );
    assert_eq!(
        unchained_actor["system"]["skills"]["athletics"]["label"],
        "Athletics [Jump +5]"
    );
    let unchained_text = render_text(&unchained_snap);
    assert!(unchained_text.contains("Rule Lens:  pf1_unchained"));
    assert!(unchained_text.contains("Athletics [Jump +5]"));

    // 3. External custom cut on PF1 lens
    let external_cut = CutSpec {
        id: CutId::new("custom_house_cut"),
        name: "House Consolidated Cut".to_string(),
        skills: vec![CutSkillEntry {
            id: "fieldcraft".to_string(),
            name: "Fieldcraft".to_string(),
            mask: FacetMask::JUMP | FacetMask::PERCEPTION,
            key_ability: "WIS".to_string(),
            armor_check_penalty: false,
            trained_only: false,
            sub_track: None,
        }],
    };
    let mut external_lens = RuleLens::pf1_core();
    external_lens.horizon.skill_cut.cut_id = CutId::new("custom_house_cut");
    let external_snap = pf1_rich_snapshot(external_lens, &external_cut);
    let ext_sb = render_statblock(&external_snap);
    assert!(ext_sb.contains("cut: custom_house_cut"));
    assert!(ext_sb.contains("Fieldcraft [Jump +5]"));

    // 4. 3.5e lens continues emitting D35E Foundry schema without PF1 CMB/CMD fields
    let d35_snap = rich_character_snapshot();
    let d35_actor = build_foundry_vtt_actor(&d35_snap);
    assert_eq!(
        d35_actor["flags"]["gladius"]["exporter"],
        "pcgen-output/foundry-vtt-d35e"
    );
    assert_eq!(d35_actor["flags"]["gladius"]["ruleLens"], "dnd35");
    assert_eq!(d35_actor["system"]["attributes"]["attack"]["grapple"], 9);
    assert!(d35_actor["system"]["attributes"]["cmb"].is_null());
}

#[test]
fn pf1_domain_suppression_gates_cmb_cmd_projected_skills_weapons_and_fcb_without_leaks() {
    let cut = pf1_core_cut_fixture();
    let mut snapshot = pf1_rich_snapshot(RuleLens::pf1_core(), &cut);
    snapshot.base_attack_bonus = 99999;
    snapshot
        .choices
        .insert("fcb_secret".to_string(), "SECRET_FCB_99999".to_string());
    snapshot.record_diagnostic(SnapshotDomain::Combat, "pf1 weapon topology error");
    snapshot.record_diagnostic(SnapshotDomain::Skills, "pf1 cut rank mismatch");
    snapshot.record_diagnostic(SnapshotDomain::General, "pf1 favored class conflict");

    for &format in OutputFormat::ALL {
        let rendered = match render(&snapshot, format) {
            Ok(s) => s,
            Err(err) => panic!("{format:?} render failed: {err}"),
        };
        assert!(
            !rendered.contains("99999"),
            "{format:?} leaked suppressed PF1 value:\n{rendered}"
        );
        assert!(
            !rendered.contains("SECRET_FCB_99999"),
            "{format:?} leaked suppressed General FCB detail:\n{rendered}"
        );
        assert!(
            !rendered.contains("Shortspear"),
            "{format:?} leaked suppressed Combat weapon:\n{rendered}"
        );
        assert!(
            !rendered.contains("Acrobatics [Jump +5]"),
            "{format:?} leaked suppressed Skills projection:\n{rendered}"
        );
    }

    let json_raw = match render_json(&snapshot) {
        Ok(s) => s,
        Err(err) => panic!("render_json failed: {err}"),
    };
    let json: serde_json::Value = match serde_json::from_str(&json_raw) {
        Ok(v) => v,
        Err(err) => panic!("invalid JSON: {err}"),
    };
    assert!(json["cmb"].is_null());
    assert!(json["cmd"].is_null());
    assert!(json["flat_footed_cmd"].is_null());
    assert!(json.get("fcb_summary").is_none());
    assert!(json.get("weapon_attacks").is_none());

    let actor = build_foundry_vtt_actor(&snapshot);
    assert_eq!(
        actor["flags"]["gladius"]["exporter"],
        "pcgen-output/foundry-vtt-pf1"
    );
    assert!(actor["system"]["attributes"].is_null());
    assert!(actor["system"]["skills"].is_null());
    assert!(actor["flags"]["gladius"]["skillCut"].is_null());
    assert!(actor["flags"]["gladius"]["fcbSummary"].is_null());
    let items = match actor["items"].as_array() {
        Some(arr) => arr,
        None => panic!("items must be array"),
    };
    assert!(!items.iter().any(|i| i["type"] == "weapon"));
}

#[test]
fn all_seven_formats_surface_creature_body_nonabilities_arts_and_augmented_subtypes() {
    use pcgen_core::coords::SlotPath;
    use pcgen_core::creature_body::{
        resolve_creature_body, resolve_race_art_patches, AbilityRule, AlternateRacialTrait,
        HitDieTransform, RaceBranchAxis, RacialTraitSlot,
    };
    use pcgen_core::domain::{RaceDefinition, TemplateDefinition, TemplateKind};

    let mut race = RaceDefinition::new("Sun Elf", "Sun Elf");
    race.species_family = Some("Elf".to_string());
    race.branch_axis = RaceBranchAxis::Subrace;
    race.counts_as = vec!["Elf".to_string(), "Sun Elf".to_string()];
    race.racial_traits = vec![
        RacialTraitSlot {
            slot: SlotPath::new("traits.keen_senses"),
            name: "Keen Senses".to_string(),
            summary: "+2 Perception".to_string(),
            ui_series_group: None,
        },
        RacialTraitSlot {
            slot: SlotPath::new("traits.elven_magic"),
            name: "Elven Magic".to_string(),
            summary: "+2 vs SR".to_string(),
            ui_series_group: None,
        },
    ];
    race.alternate_racial_traits = vec![AlternateRacialTrait {
        id: "envoy".to_string(),
        name: "Envoy".to_string(),
        replaces: vec![SlotPath::new("traits.elven_magic")],
        target_slot: None,
        summary: "1/day divination SLAs".to_string(),
    }];

    let mut half_dragon = TemplateDefinition::new("Half-Dragon (Red)", "Half-Dragon (Red)");
    half_dragon.kind = TemplateKind::Inherited;
    half_dragon.level_adjustment = Some(3);
    half_dragon.cr_adjustment = Some(2);
    half_dragon.type_rewrite = Some("Dragon".to_string());
    half_dragon.requires_living = true;

    let mut lich = TemplateDefinition::new("Lich", "Lich");
    lich.kind = TemplateKind::Acquired;
    lich.level_adjustment = Some(4);
    lich.cr_adjustment = Some(2);
    lich.type_rewrite = Some("Undead".to_string());
    lich.requires_living = true;
    lich.ability_rules
        .insert("CON".to_string(), AbilityRule::Nonability);
    lich.hit_die_transform = HitDieTransform::OverrideAll(12);

    let art_patches = match resolve_race_art_patches(&race, &["envoy".to_string()]) {
        Ok(p) => p,
        Err(err) => panic!("resolve_race_art_patches failed: {err}"),
    };

    // 1. PF1 lens Undead: CON = —, CHA-to-HP/Fort, Augmented subtypes, Envoy ART, Sun Elf (Elf family).
    let pf1_body = match resolve_creature_body(
        &race,
        &[&half_dragon],
        &[(&lich, 11)],
        &art_patches,
        &RuleLens::pf1_core(),
    ) {
        Ok(b) => b,
        Err(err) => panic!("resolve_creature_body PF1 failed: {err}"),
    };
    let mut pf1_snap = rich_character_snapshot();
    pf1_snap.name = "Aelindra Lich".to_string();
    pf1_snap.race_id = "Sun Elf".to_string();
    pf1_snap.creature_type = Some("Undead".to_string());
    pf1_snap.active_rule_lens = RuleLens::pf1_core();
    pf1_snap.stats.insert("CON".to_string(), 0);
    pf1_snap.stats.insert("CHA".to_string(), 20);
    pf1_snap.creature_body = Some(pf1_body);

    for &format in OutputFormat::ALL {
        let rendered = match render(&pf1_snap, format) {
            Ok(s) => s,
            Err(err) => panic!("{format:?} render failed: {err}"),
        };
        assert!(
            rendered.contains("Augmented Humanoid") && rendered.contains("Augmented Dragon"),
            "{format:?} missing Augmented subtypes:\n{rendered}"
        );
        assert!(
            rendered.contains("Envoy"),
            "{format:?} missing active ART 'Envoy':\n{rendered}"
        );
        assert!(
            rendered.contains("Elf"),
            "{format:?} missing species_family / counts_as 'Elf':\n{rendered}"
        );
        assert!(
            rendered.contains("—"),
            "{format:?} must render '—' for Undead CON nonability:\n{rendered}"
        );
        assert!(
            !rendered.contains("CON 0 (-5)"),
            "{format:?} must never render bogus numeric CON 0 (-5):\n{rendered}"
        );
    }

    let pf1_text = render_text(&pf1_snap);
    assert!(pf1_text.contains("Abilities:  STR 18 (+4), DEX 14 (+2), CON —"));
    assert!(pf1_text.contains("CHA to HP/Fort (CON —)"));

    let pf1_csv = render_csv(&pf1_snap);
    assert!(pf1_csv.contains("ability,CON,—"));
    assert!(pf1_csv.contains("ancestry,species_family,Elf"));

    let pf1_sb = render_statblock(&pf1_snap);
    assert!(pf1_sb.contains("Medium Undead (Augmented Humanoid, Augmented Dragon)"));
    assert!(pf1_sb.contains("CON —"));
    assert!(pf1_sb.contains("CHA to HP/Fort"));

    // Verify Foundry VTT PF1 schema preserves nonability CON = null & mod = 0.
    let pf1_actor = build_foundry_vtt_actor(&pf1_snap);
    assert_eq!(
        pf1_actor["flags"]["gladius"]["exporter"],
        "pcgen-output/foundry-vtt-pf1"
    );
    assert!(pf1_actor["system"]["abilities"]["con"]["value"].is_null());
    assert!(pf1_actor["system"]["abilities"]["con"]["total"].is_null());
    assert_eq!(pf1_actor["system"]["abilities"]["con"]["mod"], 0);
    assert_eq!(pf1_actor["system"]["abilities"]["con"]["nonability"], true);
    assert_eq!(pf1_actor["system"]["abilities"]["con"]["display"], "—");
    assert_eq!(pf1_actor["system"]["details"]["speciesFamily"], "Elf");
    assert_eq!(pf1_actor["system"]["details"]["hpAbility"], "CHA");

    // 2. 3.5e lens Undead: preserves D35E Foundry schema + 0 CON bonus HP (no CHA override).
    let d35_body = match resolve_creature_body(
        &race,
        &[&half_dragon],
        &[(&lich, 11)],
        &art_patches,
        &RuleLens::dnd35(),
    ) {
        Ok(b) => b,
        Err(err) => panic!("resolve_creature_body 3.5e failed: {err}"),
    };
    let mut d35_snap = pf1_snap.clone();
    d35_snap.active_rule_lens = RuleLens::dnd35();
    d35_snap.creature_body = Some(d35_body);

    let d35_text = render_text(&d35_snap);
    assert!(d35_text.contains("0 CON bonus HP (CON —)"));
    let d35_actor = build_foundry_vtt_actor(&d35_snap);
    assert_eq!(
        d35_actor["flags"]["gladius"]["exporter"],
        "pcgen-output/foundry-vtt-d35e"
    );
    assert!(d35_actor["system"]["abilities"]["con"]["value"].is_null());
    assert!(d35_actor["system"]["details"].get("hpAbility").is_none());
}

#[test]
fn all_seven_formats_surface_progression_ref_and_advanced_variant_cleanly() {
    use pcgen_core::creature_body::{resolve_creature_body, RaceBranchAxis};
    use pcgen_core::domain::{RaceDefinition, RacePlayability};
    use pcgen_core::monster_progression::{MonsterChassisKind, MonsterProgressionRef};

    // 1. Parametric monster tier (True Dragon · Adult) surfaces across all 7 formats.
    let mut dragon_race = RaceDefinition::new("Dragon (Black Adult)", "Black Dragon, Adult");
    dragon_race.species_family = Some("Dragon".to_string());
    dragon_race.branch_axis = RaceBranchAxis::MonsterAgeTier;
    dragon_race.playability = RacePlayability::NonPlayable;
    dragon_race.size = "L".to_string();
    dragon_race.racial_hd = 19;
    dragon_race.racial_hit_die = Some(12);
    dragon_race.traits.race_type = Some("Dragon".to_string());
    dragon_race.traits.subtypes = vec!["Water".to_string()];
    dragon_race.progression_ref = Some(MonsterProgressionRef {
        chassis: MonsterChassisKind::TrueDragon,
        species_id: "dragon_black".to_string(),
        tier_index: 5,
        tier_label: "Adult".to_string(),
    });
    let dragon_body = match resolve_creature_body(&dragon_race, &[], &[], &[], &RuleLens::dnd35()) {
        Ok(b) => b,
        Err(err) => panic!("resolve_creature_body dragon failed: {err}"),
    };
    let mut dragon_snap = rich_character_snapshot();
    dragon_snap.name = "Vorgath".to_string();
    dragon_snap.race_id = "Dragon (Black Adult)".to_string();
    dragon_snap.creature_type = Some("Dragon".to_string());
    dragon_snap.creature_body = Some(dragon_body);

    for &format in OutputFormat::ALL {
        let rendered = match render(&dragon_snap, format) {
            Ok(s) => s,
            Err(err) => panic!("{format:?} render dragon failed: {err}"),
        };
        assert!(
            rendered.contains("True Dragon · Adult"),
            "{format:?} missing progression summary 'True Dragon · Adult':\n{rendered}"
        );
    }

    let dragon_json_raw = match render_json(&dragon_snap) {
        Ok(s) => s,
        Err(err) => panic!("render_json dragon failed: {err}"),
    };
    let dragon_json: serde_json::Value = match serde_json::from_str(&dragon_json_raw) {
        Ok(v) => v,
        Err(err) => panic!("parse dragon json failed: {err}"),
    };
    assert_eq!(
        dragon_json["ancestry_summary"]["progression_summary"],
        "True Dragon · Adult"
    );
    assert_eq!(
        dragon_json["ancestry_summary"]["progression_ref"]["chassis"],
        "true_dragon"
    );
    assert_eq!(
        dragon_json["ancestry_summary"]["progression_ref"]["species_id"],
        "dragon_black"
    );
    assert_eq!(
        dragon_json["ancestry_summary"]["progression_ref"]["tier_index"],
        5
    );
    assert_eq!(
        dragon_json["ancestry_summary"]["progression_ref"]["tier_label"],
        "Adult"
    );

    let dragon_csv = render_csv(&dragon_snap);
    assert!(dragon_csv.contains("ancestry,progression,True Dragon · Adult"));
    assert!(dragon_csv.contains("ancestry,progression_chassis,true_dragon"));
    assert!(dragon_csv.contains("ancestry,progression_species,dragon_black"));
    assert!(dragon_csv.contains("ancestry,progression_tier,Adult"));

    let dragon_actor = build_foundry_vtt_actor(&dragon_snap);
    assert_eq!(
        dragon_actor["flags"]["gladius"]["creatureBody"]["progression"],
        "True Dragon · Adult"
    );
    assert_eq!(
        dragon_actor["flags"]["gladius"]["creatureBody"]["progressionRef"]["chassis"],
        "true_dragon"
    );
    assert_eq!(
        dragon_actor["system"]["details"]["progression"],
        "True Dragon · Adult"
    );

    // 2. Singleton AdvancedVariant surfaces cleanly across all 7 formats.
    let mut barghest_race = RaceDefinition::new("Greater Barghest", "Greater Barghest");
    barghest_race.species_family = Some("Barghest".to_string());
    barghest_race.branch_axis = RaceBranchAxis::AdvancedVariant;
    barghest_race.playability = RacePlayability::NonPlayable;
    barghest_race.size = "L".to_string();
    barghest_race.racial_hd = 9;
    barghest_race.traits.race_type = Some("Outsider".to_string());
    let barghest_body =
        match resolve_creature_body(&barghest_race, &[], &[], &[], &RuleLens::dnd35()) {
            Ok(b) => b,
            Err(err) => panic!("resolve_creature_body barghest failed: {err}"),
        };
    let mut barghest_snap = rich_character_snapshot();
    barghest_snap.name = "Maw".to_string();
    barghest_snap.race_id = "Greater Barghest".to_string();
    barghest_snap.creature_type = Some("Outsider".to_string());
    barghest_snap.creature_body = Some(barghest_body);

    for &format in OutputFormat::ALL {
        let rendered = match render(&barghest_snap, format) {
            Ok(s) => s,
            Err(err) => panic!("{format:?} render barghest failed: {err}"),
        };
        assert!(
            rendered.contains("advanced_variant"),
            "{format:?} missing advanced_variant marker:\n{rendered}"
        );
    }
    assert!(render_text(&barghest_snap).contains("Variant:    Advanced Variant [advanced_variant]"));
    assert!(
        render_statblock(&barghest_snap).contains("Variant: Advanced Variant [advanced_variant]")
    );
    assert!(render_html(&barghest_snap).contains("Advanced Variant (advanced_variant)"));
    assert!(render_csv(&barghest_snap).contains("ancestry,variant_badge,Advanced Variant"));
    let barghest_actor = build_foundry_vtt_actor(&barghest_snap);
    assert_eq!(
        barghest_actor["flags"]["gladius"]["creatureBody"]["branchAxis"],
        "advanced_variant"
    );
    assert_eq!(
        barghest_actor["flags"]["gladius"]["creatureBody"]["isAdvancedVariant"],
        true
    );

    // 3. Normal playable character emits zero progression/advanced noise.
    let base_elf = RaceDefinition::new("Elf", "Elf");
    let elf_body = match resolve_creature_body(&base_elf, &[], &[], &[], &RuleLens::dnd35()) {
        Ok(b) => b,
        Err(err) => panic!("resolve_creature_body elf failed: {err}"),
    };
    let mut elf_snap = rich_character_snapshot();
    elf_snap.creature_body = Some(elf_body);
    assert!(!render_text(&elf_snap).contains("Progression:"));
    assert!(!render_text(&elf_snap).contains("Advanced Variant"));
    let elf_actor = build_foundry_vtt_actor(&elf_snap);
    assert!(elf_actor["system"]["details"].get("progression").is_none());
    assert!(elf_actor["system"]["details"]
        .get("isAdvancedVariant")
        .is_none());
}
