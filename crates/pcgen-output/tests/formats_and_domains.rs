use pcgen_core::class_play::PactQuality;
use pcgen_core::domain::EquipmentDefinition;
use pcgen_core::shadow_magic::MysteryGrade;
use pcgen_core::truenaming::UtteranceLexicon;
use pcgen_core::{BuildProvenance, DomainSpell};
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
