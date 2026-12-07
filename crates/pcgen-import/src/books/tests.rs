//! Unit and regression tests for modular TOML book compilation, supersession, and fingerprints.

use super::compile::{compile_books_into_pack, empty_d20_pack};
use super::supersede::{SupersessionIndex, SupersessionOutcome, SupersessionRequest};
use super::*;
use pcgen_core::magic::BonusFeatGrant;
use pcgen_core::{AttackProgression, LegacyPolicy, SaveProgression, SourceTier};
use std::collections::BTreeMap;
use std::path::Path;

fn minimal_book(id: &str, title: &str, edition: &str, tier: SourceTier) -> BookManifestFile {
    BookManifestFile {
        format: "gladius.book".into(),
        id: id.into(),
        title: title.into(),
        zh_title: None,
        publisher: "Wizards of the Coast".into(),
        edition: edition.into(),
        tier,
        setting: None,
        errata: None,
        bahamut_pcc: None,
        stage: None,
        ruleset: "dnd35".into(),
        dialect: None,
        includes: Vec::new(),
        skills: Vec::new(),
        races: Vec::new(),
        true_dragons: Vec::new(),
        tiered_species: Vec::new(),
        parametric_species: Vec::new(),
        feats: Vec::new(),
        spells: Vec::new(),
        spell_list_extensions: Vec::new(),
        powers: Vec::new(),
        soulmelds: Vec::new(),
        invocations: Vec::new(),
        vestiges: Vec::new(),
        mysteries: Vec::new(),
        utterances: Vec::new(),
        maneuvers: Vec::new(),
        classes: Vec::new(),
        variants: Vec::new(),
        templates: Vec::new(),
        domains: Vec::new(),
        deities: Vec::new(),
        equipment: Vec::new(),
        equipment_modifiers: Vec::new(),
        companion_mods: Vec::new(),
    }
}

fn sample_skill(id: &str, key_stat: &str, page: u32, supersedes: Vec<String>) -> TomlSkill {
    TomlSkill {
        id: id.into(),
        name: id.into(),
        key_stat: key_stat.into(),
        trained_only: false,
        armor_check: false,
        type_tags: Vec::new(),
        page: Some(page),
        supersedes,
    }
}

fn sample_race(id: &str, size: &str, speed: i32, page: u32, supersedes: Vec<String>) -> TomlRace {
    TomlRace {
        id: id.into(),
        name: id.into(),
        size: size.into(),
        speed_feet: speed,
        creature_type: "Humanoid".into(),
        subtypes: Vec::new(),
        ability_adjustments: BTreeMap::new(),
        favored_class: None,
        extra_skill_points_per_level: None,
        skill_multiplier: None,
        bonus_first_level_feat: false,
        vision: Vec::new(),
        playable: Some(true),
        playability: None,
        level_adjustment: Some(0),
        racial_hd: None,
        racial_hit_die: None,
        damage_reduction: Vec::new(),
        requirements: Vec::new(),
        effects: Vec::new(),
        summary: format!("{id} summary"),
        page: Some(page),
        supersedes,
        species_family: None,
        branch_axis: pcgen_core::RaceBranchAxis::Base,
        counts_as: Vec::new(),
        ability_rules: BTreeMap::new(),
        racial_traits: Vec::new(),
        alternate_racial_traits: Vec::new(),
    }
}

fn sample_equipment(id: &str, cost_gp: f64, page: u32, supersedes: Vec<String>) -> TomlEquipment {
    TomlEquipment {
        id: id.into(),
        name: id.into(),
        cost_gp,
        weight_lb: 1.0,
        armor_bonus: 0,
        max_dex_bonus: None,
        armor_check_penalty: 0,
        arcane_failure_percent: None,
        type_tags: Vec::new(),
        damage: None,
        crit_mult: None,
        crit_range: None,
        wield: None,
        base_item: None,
        slots: None,
        slot: Default::default(),
        proficiency: None,
        material: None,
        composition: None,
        equipment_mods: Vec::new(),
        alternate_equipment_mods: Vec::new(),
        effects: Vec::new(),
        summary: format!("{id} summary"),
        page: Some(page),
        supersedes,
    }
}

fn sample_equipmod(id: &str, plus: i32, page: u32, supersedes: Vec<String>) -> TomlEquipMod {
    TomlEquipMod {
        id: id.into(),
        name: id.into(),
        cost_gp: 100.0 * f64::from(plus),
        weight_lb: 0.0,
        armor_bonus: 0,
        plus: Some(plus),
        max_dex_bonus_delta: None,
        armor_check_penalty_delta: None,
        arcane_failure_delta: None,
        type_tags: Vec::new(),
        item_types: Vec::new(),
        armor_types: Vec::new(),
        replaces: Vec::new(),
        charges: None,
        damage_reduction: Vec::new(),
        spell_resistance: None,
        requirements: Vec::new(),
        effects: Vec::new(),
        summary: format!("{id} summary"),
        page: Some(page),
        supersedes,
    }
}

fn sample_template(id: &str, la: i32, page: u32, supersedes: Vec<String>) -> TomlTemplate {
    TomlTemplate {
        id: id.into(),
        name: id.into(),
        kind: Default::default(),
        playable: Some(true),
        playability: None,
        level_adjustment: Some(la),
        cr_adjustment: None,
        ability_adjustments: BTreeMap::new(),
        stat_minimums: BTreeMap::new(),
        hit_die_override: None,
        racial_hd: None,
        type_override: None,
        type_rewrite: None,
        ability_rules: BTreeMap::new(),
        size_transform: Default::default(),
        hit_die_transform: Default::default(),
        movement_transforms: Vec::new(),
        cr_formula_hint: None,
        requires_living: false,
        allowed_base_types: Vec::new(),
        subtypes: Vec::new(),
        vision: Vec::new(),
        damage_reduction: Vec::new(),
        spell_resistance: None,
        natural_attacks: Vec::new(),
        add_levels: BTreeMap::new(),
        type_tags: Vec::new(),
        requirements: Vec::new(),
        effects: Vec::new(),
        summary: format!("{id} summary"),
        page: Some(page),
        supersedes,
    }
}

fn sample_class(id: &str, name: &str, hit_die: u32, page: u32) -> TomlClass {
    TomlClass {
        id: id.into(),
        name: name.into(),
        zh_name: None,
        description: format!("{name} description"),
        kind: TomlClassKind::Base,
        hit_die,
        max_level: 20,
        psionic: false,
        requires_spellbook: false,
        spell_resistance: None,
        attack: AttackProgression::Full,
        fortitude: SaveProgression::Good,
        reflex: SaveProgression::Good,
        will: SaveProgression::Poor,
        skill_points: 6,
        class_skills: vec!["Climb".into()],
        requirements: Vec::new(),
        effects: Vec::new(),
        feat_pools: Vec::new(),
        bonus_feat_tracks: vec![TomlBonusFeatTrack {
            id: "combat_style".into(),
            name: "Combat Style".into(),
            levels: vec![2, 6],
            allowed_types: vec!["Fighter".into()],
            allowed_feats: Vec::new(),
        }],
        casting: None,
        advancement: Vec::new(),
        magic: Default::default(),
        features: vec![TomlClassFeature {
            level: 1,
            anchor: None,
            name: "Track".into(),
            summary: "Bonus feat.".into(),
            data: pcgen_core::build::CoverageState::Recorded,
            qualification: Default::default(),
            execution: Default::default(),
            note: String::new(),
            slot_tree_group: None,
        }],
        pending: Vec::new(),
        page: Some(page),
        supersedes: Vec::new(),
        class_family: None,
    }
}

fn sample_spell(id: &str, name: &str, page: u32, supersedes: Vec<String>) -> TomlSpell {
    let mut class_levels = BTreeMap::new();
    class_levels.insert("Wizard".into(), 3);
    TomlSpell {
        id: id.into(),
        name: name.into(),
        school: "Evocation".into(),
        subschool: None,
        descriptors: vec!["Fire".into()],
        class_levels,
        domains: Vec::new(),
        is_psionic: false,
        summary: format!("{name} summary"),
        profile: Default::default(),
        page: Some(page),
        supersedes,
    }
}

fn sample_feat(id: &str, name: &str, page: u32, supersedes: Vec<String>) -> TomlFeat {
    TomlFeat {
        id: id.into(),
        name: name.into(),
        feat_types: vec!["General".into()],
        repeatable: false,
        summary: format!("{name} feat"),
        requirements: Vec::new(),
        effects: Vec::new(),
        choice: None,
        spell_rule: None,
        metamagic_cost: None,
        sudden_rule: None,
        pending: Vec::new(),
        page: Some(page),
        supersedes,
    }
}

#[test]
fn supersession_index_handles_explicit_implicit_strict_and_legacy_primary() {
    let mut core = minimal_book("phb", "Player's Handbook", "3.5e", SourceTier::WotcCore);
    core.spells.push(sample_spell(
        "Haste",
        "Haste",
        239,
        vec!["PHB_30E:SPELL:HASTE".into()],
    ));

    // Normal mode collects case-insensitive explicit targets.
    let index = SupersessionIndex::collect(&[core.clone()], LegacyPolicy::SupersedeToVariant);
    assert_eq!(
        index.lookup("phb_30e:spell:Haste").map(String::as_str),
        Some("phb:spell:Haste")
    );

    // LegacyPrimary disables explicit supersession targets.
    let legacy_index = SupersessionIndex::collect(&[core], LegacyPolicy::LegacyPrimary);
    assert_eq!(legacy_index.lookup("phb_30e:spell:Haste"), None);

    // Canonical when not superseded.
    let mut pack = empty_d20_pack("Test", LegacyPolicy::SupersedeToVariant, vec![]);
    let out = index.resolve(
        &mut pack,
        LegacyPolicy::SupersedeToVariant,
        SupersessionRequest {
            book_id: "phb",
            edition_badge: "3.5e",
            kind: "spell",
            id: "Haste",
            name: "Haste",
            citation: "Player's Handbook, p.239",
            already_present: false,
        },
        || "canonical".into(),
    );
    assert_eq!(
        out,
        SupersessionOutcome::Canonical {
            qualified: "phb:spell:Haste".into(),
            effective_id: "Haste".into(),
            effective_name: "Haste".into(),
        }
    );
    assert!(pack.edition_variants.is_empty());

    // Explicit match preserves original-case variant_id and records explicit canonical_id.
    let out = index.resolve(
        &mut pack,
        LegacyPolicy::SupersedeToVariant,
        SupersessionRequest {
            book_id: "phb_30e",
            edition_badge: "3.0e",
            kind: "spell",
            id: "Haste",
            name: "Haste",
            citation: "Player's Handbook (3.0e), p.212",
            already_present: false,
        },
        || "3.0e haste".into(),
    );
    assert_eq!(
        out,
        SupersessionOutcome::Variant {
            qualified: "phb_30e:spell:Haste".into(),
            canonical_id: "phb:spell:Haste".into(),
            effective_id: "Haste (3.0e)".into(),
            effective_name: "Haste (3.0e)".into(),
        }
    );
    assert_eq!(pack.edition_variants.len(), 1);
    assert_eq!(pack.edition_variants[0].variant_id, "phb_30e:spell:Haste");
    assert_eq!(pack.edition_variants[0].canonical_id, "phb:spell:Haste");
    assert_eq!(pack.edition_variants[0].book_id, "phb_30e");
    assert_eq!(
        pack.edition_variants[0].citation,
        "Player's Handbook (3.0e), p.212"
    );

    // Implicit collision falls back to `canonical:<kind>:<id>`.
    let out = index.resolve(
        &mut pack,
        LegacyPolicy::SupersedeToVariant,
        SupersessionRequest {
            book_id: "supp_b",
            edition_badge: "3.5e",
            kind: "spell",
            id: "Fireball",
            name: "Fireball",
            citation: "Supplement B, p.10",
            already_present: true,
        },
        || "duplicate".into(),
    );
    assert_eq!(
        out,
        SupersessionOutcome::Variant {
            qualified: "supp_b:spell:Fireball".into(),
            canonical_id: "canonical:spell:Fireball".into(),
            effective_id: "Fireball (3.5e)".into(),
            effective_name: "Fireball (3.5e)".into(),
        }
    );

    // StrictCanonical omits superseded entries without evaluating summary_fn or pushing variants.
    let before = pack.edition_variants.len();
    let out = index.resolve(
        &mut pack,
        LegacyPolicy::StrictCanonical,
        SupersessionRequest {
            book_id: "phb_30e",
            edition_badge: "3.0e",
            kind: "spell",
            id: "Haste",
            name: "Haste",
            citation: "Player's Handbook (3.0e), p.212",
            already_present: true,
        },
        || panic!("summary closure should not be evaluated when skipped"),
    );
    assert_eq!(out, SupersessionOutcome::Skipped);
    assert_eq!(pack.edition_variants.len(), before);
}

#[test]
fn supersession_priority_override_and_legacy_primary_inversion() {
    let mut core_35 = minimal_book("phb", "PHB 3.5e", "3.5e", SourceTier::WotcCore);
    let mut ranger_35 = sample_class("Ranger", "Ranger", 8, 46);
    ranger_35.supersedes = vec!["phb_30e:class:Ranger".into()];
    core_35.classes.push(ranger_35);

    let mut legacy_30 = minimal_book("phb_30e", "PHB 3.0e", "3.0e", SourceTier::WotcLegacy);
    legacy_30
        .classes
        .push(sample_class("Ranger", "Ranger", 10, 44));

    // 1. SupersedeToVariant: WotC Core 3.5e wins; Legacy 3.0e becomes variant + serves_as.
    let mut pack = empty_d20_pack(
        "SupersedeToVariant",
        LegacyPolicy::SupersedeToVariant,
        vec![SourceTier::WotcCore, SourceTier::WotcLegacy],
    );
    compile_books_into_pack(
        &mut pack,
        "dnd35",
        LegacyPolicy::SupersedeToVariant,
        &ConversionTableFile::default(),
        vec![legacy_30.clone(), core_35.clone()],
        Vec::new(),
    )
    .expect("compile supersede_to_variant");

    assert_eq!(pack.classes["Ranger"].hit_die, "d8");
    assert_eq!(pack.classes["Ranger"].serves_as, None);
    assert_eq!(pack.classes["Ranger (3.0e)"].hit_die, "d10");
    assert_eq!(
        pack.classes["Ranger (3.0e)"].serves_as.as_deref(),
        Some("Ranger")
    );
    assert_eq!(
        pack.classes["Ranger (3.0e)"].bonus_feat_tracks[0].id,
        "combat_style_30e"
    );
    assert_eq!(
        pack.entity_books.get("class:Ranger").map(String::as_str),
        Some("phb")
    );
    assert_eq!(
        pack.entity_books
            .get("class:Ranger (3.0e)")
            .map(String::as_str),
        Some("phb_30e")
    );
    assert_eq!(
        pack.entity_citations
            .get("class:Ranger (3.0e)")
            .map(String::as_str),
        Some("PHB 3.0e, p.44")
    );
    assert!(pack.variants.contains_key("phb_30e:edition_variant:ranger"));
    assert_eq!(pack.edition_variants.len(), 1);
    assert_eq!(pack.edition_variants[0].canonical_id, "phb:class:Ranger");

    // 2. LegacyPrimary: WotC Legacy sorts BEFORE WotC Core and disables explicit supersedes.
    let mut legacy_pack = empty_d20_pack(
        "LegacyPrimary",
        LegacyPolicy::LegacyPrimary,
        vec![SourceTier::WotcCore, SourceTier::WotcLegacy],
    );
    compile_books_into_pack(
        &mut legacy_pack,
        "dnd35",
        LegacyPolicy::LegacyPrimary,
        &ConversionTableFile::default(),
        vec![core_35.clone(), legacy_30.clone()],
        Vec::new(),
    )
    .expect("compile legacy_primary");

    assert_eq!(legacy_pack.classes["Ranger"].hit_die, "d10");
    assert_eq!(
        legacy_pack
            .entity_books
            .get("class:Ranger")
            .map(String::as_str),
        Some("phb_30e")
    );
    assert_eq!(legacy_pack.classes["Ranger (3.5e)"].hit_die, "d8");
    assert_eq!(
        legacy_pack
            .entity_books
            .get("class:Ranger (3.5e)")
            .map(String::as_str),
        Some("phb")
    );
    assert_eq!(
        legacy_pack.edition_variants[0].canonical_id,
        "canonical:class:Ranger"
    );

    // 3. StrictCanonical: drops superseded 3.0e class completely and leaves authored_entities = 0.
    let mut strict_pack = empty_d20_pack(
        "StrictCanonical",
        LegacyPolicy::StrictCanonical,
        vec![SourceTier::WotcCore, SourceTier::WotcLegacy],
    );
    compile_books_into_pack(
        &mut strict_pack,
        "dnd35",
        LegacyPolicy::StrictCanonical,
        &ConversionTableFile::default(),
        vec![legacy_30, core_35],
        Vec::new(),
    )
    .expect("compile strict_canonical");

    assert!(strict_pack.classes.contains_key("Ranger"));
    assert!(!strict_pack.classes.contains_key("Ranger (3.0e)"));
    assert!(strict_pack.edition_variants.is_empty());
    let legacy_summary = strict_pack
        .books
        .iter()
        .find(|b| b.id == "phb_30e")
        .unwrap();
    assert_eq!(legacy_summary.authored_entities, 0);
}

#[test]
fn supersession_same_tier_replacement_and_provenance_across_all_entity_kinds() {
    let mut alpha = minimal_book(
        "alpha_supp",
        "Alpha Supplement",
        "3.5e",
        SourceTier::WotcSupplement,
    );
    alpha
        .skills
        .push(sample_skill("TestSkill", "INT", 11, Vec::new()));
    alpha
        .races
        .push(sample_race("TestRace", "M", 30, 12, Vec::new()));
    alpha
        .equipment
        .push(sample_equipment("TestItem", 10.0, 13, Vec::new()));
    alpha
        .equipment_modifiers
        .push(sample_equipmod("TestMod", 1, 14, Vec::new()));
    alpha
        .templates
        .push(sample_template("TestTemplate", 1, 15, Vec::new()));
    alpha.spells.push(sample_spell(
        "ImplicitSpell",
        "Implicit Spell",
        16,
        Vec::new(),
    ));
    alpha.spells.push(sample_spell(
        "ExplicitSpell",
        "Explicit Spell",
        17,
        Vec::new(),
    ));
    alpha.feats.push(sample_feat(
        "alpha_same_name",
        "Shared Display Name",
        18,
        Vec::new(),
    ));
    alpha
        .feats
        .push(sample_feat("ExplicitFeat", "Explicit Feat", 19, Vec::new()));

    let mut beta = minimal_book(
        "beta_supp",
        "Beta Compendium",
        "3.5e",
        SourceTier::WotcSupplement,
    );
    beta.skills.push(sample_skill(
        "TestSkill",
        "WIS",
        21,
        vec!["alpha_supp:skill:TestSkill".into()],
    ));
    beta.races.push(sample_race(
        "TestRace",
        "S",
        20,
        22,
        vec!["alpha_supp:race:TestRace".into()],
    ));
    beta.equipment.push(sample_equipment(
        "TestItem",
        25.0,
        23,
        vec!["alpha_supp:equipment:TestItem".into()],
    ));
    beta.equipment_modifiers.push(sample_equipmod(
        "TestMod",
        2,
        24,
        vec!["alpha_supp:equipmod:TestMod".into()],
    ));
    beta.templates.push(sample_template(
        "TestTemplate",
        2,
        25,
        vec!["alpha_supp:template:TestTemplate".into()],
    ));
    beta.spells.push(sample_spell(
        "ImplicitSpell",
        "Implicit Spell",
        26,
        Vec::new(),
    ));
    beta.spells.push(sample_spell(
        "ExplicitSpell",
        "Explicit Spell",
        27,
        vec!["alpha_supp:spell:ExplicitSpell".into()],
    ));
    // Different ID, same case-insensitive display name triggers feat supersession.
    beta.feats.push(sample_feat(
        "beta_same_name",
        "shared display name",
        28,
        Vec::new(),
    ));
    beta.feats.push(sample_feat(
        "ExplicitFeat",
        "Explicit Feat",
        29,
        vec!["alpha_supp:feat:ExplicitFeat".into()],
    ));

    let mut pack = empty_d20_pack(
        "SameTier",
        LegacyPolicy::SupersedeToVariant,
        vec![SourceTier::WotcSupplement],
    );
    compile_books_into_pack(
        &mut pack,
        "dnd35",
        LegacyPolicy::SupersedeToVariant,
        &ConversionTableFile::default(),
        vec![beta, alpha],
        Vec::new(),
    )
    .expect("compile same-tier");

    // Skill: beta is canonical, alpha was demoted ONLY to edition_variants (not pack.skills).
    assert_eq!(pack.skills["TestSkill"].key_stat.as_deref(), Some("WIS"));
    assert!(!pack.skills.contains_key("TestSkill (3.5e)"));
    assert_eq!(pack.entity_books["skill:TestSkill"], "beta_supp");
    assert_eq!(
        pack.entity_citations["skill:TestSkill"],
        "Beta Compendium, p.21"
    );

    // Explicit same-tier overrides let beta claim the canonical slot despite sorting after alpha!
    assert_eq!(pack.races["TestRace"].size, "S");
    assert_eq!(pack.races["TestRace (3.5e)"].size, "M");
    assert_eq!(pack.entity_books["race:TestRace"], "beta_supp");
    assert_eq!(pack.entity_books["race:TestRace (3.5e)"], "alpha_supp");

    assert_eq!(pack.equipment["TestItem"].cost_gp, 25.0);
    assert_eq!(pack.equipment["TestItem (3.5e)"].cost_gp, 10.0);
    assert_eq!(pack.entity_books["equipment:TestItem"], "beta_supp");
    assert_eq!(pack.entity_books["equipment:TestItem (3.5e)"], "alpha_supp");

    assert_eq!(pack.equipment_modifiers["TestMod"].plus, Some(2));
    assert_eq!(pack.equipment_modifiers["TestMod (3.5e)"].plus, Some(1));
    assert_eq!(pack.entity_books["equipmod:TestMod"], "beta_supp");
    assert_eq!(pack.entity_books["equipmod:TestMod (3.5e)"], "alpha_supp");

    assert_eq!(pack.templates["TestTemplate"].level_adjustment, Some(2));
    assert_eq!(
        pack.templates["TestTemplate (3.5e)"].level_adjustment,
        Some(1)
    );
    assert_eq!(pack.entity_books["template:TestTemplate"], "beta_supp");
    assert_eq!(
        pack.entity_books["template:TestTemplate (3.5e)"],
        "alpha_supp"
    );

    // Implicit same-tier collision: alpha (alphabetically first) stays canonical, beta is variant.
    assert_eq!(pack.entity_books["spell:ImplicitSpell"], "alpha_supp");
    assert_eq!(pack.entity_books["spell:ImplicitSpell (3.5e)"], "beta_supp");
    assert_eq!(
        pack.entity_citations["spell:ImplicitSpell (3.5e)"],
        "Beta Compendium, p.26"
    );

    // Explicit same-tier spell override: beta is canonical, alpha is variant.
    assert_eq!(pack.entity_books["spell:ExplicitSpell"], "beta_supp");
    assert_eq!(
        pack.entity_books["spell:ExplicitSpell (3.5e)"],
        "alpha_supp"
    );

    // Feats: name-collision demotes beta_same_name; explicit supersedes demotes alpha ExplicitFeat.
    assert_eq!(pack.entity_books["feat:alpha_same_name"], "alpha_supp");
    assert_eq!(pack.entity_books["feat:beta_same_name (3.5e)"], "beta_supp");
    assert_eq!(pack.entity_books["feat:ExplicitFeat"], "beta_supp");
    assert_eq!(pack.entity_books["feat:ExplicitFeat (3.5e)"], "alpha_supp");

    assert_eq!(pack.edition_variants.len(), 9);
    assert!(pack.edition_variants.iter().any(|v| {
        v.variant_id == "alpha_supp:skill:TestSkill"
            && v.canonical_id == "beta_supp:skill:TestSkill"
    }));
    assert!(pack.edition_variants.iter().any(|v| {
        v.variant_id == "beta_supp:spell:ImplicitSpell"
            && v.canonical_id == "canonical:spell:ImplicitSpell"
    }));

    let alpha_sum = pack.books.iter().find(|b| b.id == "alpha_supp").unwrap();
    let beta_sum = pack.books.iter().find(|b| b.id == "beta_supp").unwrap();
    assert_eq!(alpha_sum.authored_entities, 9);
    assert_eq!(beta_sum.authored_entities, 9);
}

#[test]
fn synthetic_multibook_second_passes_and_order_independent_fingerprint() {
    let mut core = minimal_book("core_35", "Core 3.5e", "3.5e", SourceTier::WotcCore);
    core.spells
        .push(sample_spell("Fireball", "Fireball", 231, Vec::new()));
    let mut hunter = sample_class("Hunter", "Hunter", 8, 10);
    hunter.magic.bonus_feats.push(BonusFeatGrant {
        level: 1,
        feat: "Track".into(),
    });
    core.classes.push(hunter);

    let mut supp = minimal_book(
        "supp_35",
        "Supplement 3.5e",
        "3.5e",
        SourceTier::WotcSupplement,
    );
    supp.feats
        .push(sample_feat("Track", "Track", 50, Vec::new()));
    let mut ext_levels = BTreeMap::new();
    ext_levels.insert("Warmage".into(), 3);
    supp.spell_list_extensions.push(TomlSpellListExtension {
        spell: "Fireball".into(),
        source_book: Some("core_35".into()),
        class_levels: ext_levels,
        domains: vec!["Fire".into()],
        page: Some(51),
    });

    let compile_order = |books: Vec<BookManifestFile>| {
        let mut pack = empty_d20_pack(
            "SecondPassTest",
            LegacyPolicy::SupersedeToVariant,
            vec![SourceTier::WotcCore, SourceTier::WotcSupplement],
        );
        compile_books_into_pack(
            &mut pack,
            "dnd35",
            LegacyPolicy::SupersedeToVariant,
            &ConversionTableFile::default(),
            books,
            Vec::new(),
        )
        .expect("compile synthetic");
        pack
    };

    let pack_ab = compile_order(vec![core.clone(), supp.clone()]);
    let pack_ba = compile_order(vec![supp, core]);

    assert_eq!(
        pack_ab.header.rules_fingerprint,
        pack_ba.header.rules_fingerprint
    );
    assert_eq!(pack_ab, pack_ba);
    assert_eq!(
        pack_ab.spells["Fireball"].class_levels.get("Warmage"),
        Some(&3)
    );
    assert_eq!(pack_ab.spells["Fireball"].domains, vec!["Fire".to_string()]);
    let hunter_entity = pack_ab
        .entities
        .iter()
        .find(|e| e.name == "Hunter")
        .expect("Hunter entity");
    assert!(hunter_entity.effects.iter().any(|eff| matches!(
        &eff.action,
        pcgen_core::EffectAction::Grant {
            ignore_prerequisites: true,
            ..
        }
    )));
}

#[test]
fn wotc_official_and_bahamut_inclusive_compile_deterministically_with_stable_fingerprints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let official_path = root.join("data/profiles/wotc_official.toml");
    let inclusive_path = root.join("data/profiles/bahamut_inclusive.toml");

    let official_first = compile_toml_source(&official_path).expect("compile wotc_official (1)");
    let official_second = compile_toml_source(&official_path).expect("compile wotc_official (2)");
    assert!(official_first
        .header
        .rules_fingerprint
        .starts_with("fnv1a64:"));
    assert_eq!(
        official_first.header.rules_fingerprint, official_second.header.rules_fingerprint,
        "wotc_official rules_fingerprint must be deterministic"
    );
    assert_eq!(
        official_first, official_second,
        "wotc_official CompiledRulePack must be deterministic"
    );

    let inclusive_first =
        compile_toml_source(&inclusive_path).expect("compile bahamut_inclusive (1)");
    let inclusive_second =
        compile_toml_source(&inclusive_path).expect("compile bahamut_inclusive (2)");
    assert!(inclusive_first
        .header
        .rules_fingerprint
        .starts_with("fnv1a64:"));
    assert_eq!(
        inclusive_first.header.rules_fingerprint, inclusive_second.header.rules_fingerprint,
        "bahamut_inclusive rules_fingerprint must be deterministic"
    );
    assert_eq!(
        inclusive_first, inclusive_second,
        "bahamut_inclusive CompiledRulePack must be deterministic"
    );

    assert_ne!(
        official_first.header.rules_fingerprint, inclusive_first.header.rules_fingerprint,
        "official and inclusive profiles must produce distinct fingerprints"
    );
    assert!(
        inclusive_first.classes.len() > official_first.classes.len(),
        "inclusive profile must include opt-in third-party/homebrew classes beyond official"
    );
}

#[test]
fn lifted_magic_track_uses_min_casting_slot_level_and_race_dr_respects_supersessions() {
    use pcgen_core::abstract_values::BypassFormula;
    use pcgen_core::slot_algebra::SlotPayload;

    let mut book_35 = minimal_book("core_35", "Core 3.5e", "3.5e", SourceTier::WotcCore);
    let mut paladin = sample_class("Paladin", "Paladin", 10, 42);
    paladin.magic.first_spell_level = 1;
    paladin.casting = Some(crate::native::NativeCasting {
        ability: "WIS".to_string(),
        mode: pcgen_core::CastingType::Prepared,
        power: pcgen_core::SpellPowerType::Divine,
        slots: vec![
            crate::native::SpellSlotRow {
                level: 4,
                slots: vec![0, 0],
            },
            crate::native::SpellSlotRow {
                level: 5,
                slots: vec![0, 1],
            },
        ],
        known: Vec::new(),
    });
    book_35.classes.push(paladin);

    let mut race_35 = sample_race("Stonechild", "Medium", 30, 90, Vec::new());
    race_35
        .damage_reduction
        .push(TomlDamageReduction::Simple("10/adamantine".to_string()));
    book_35.races.push(race_35);

    // Lower-priority 3.0e book compiles AFTER 3.5e and defines older DR for the same race ID.
    let mut book_30 = minimal_book("legacy_30", "Legacy 3.0e", "3.0e", SourceTier::WotcLegacy);
    let mut race_30 = sample_race("Stonechild", "Medium", 30, 12, Vec::new());
    race_30
        .damage_reduction
        .push(TomlDamageReduction::Simple("15/+2".to_string()));
    book_30.races.push(race_30);

    // 1. StrictCanonical skips the superseded 3.0e race completely and keeps canonical 3.5e DR.
    let mut strict_pack = empty_d20_pack(
        "StrictLiftTest",
        LegacyPolicy::StrictCanonical,
        vec![SourceTier::WotcCore, SourceTier::WotcLegacy],
    );
    if let Err(err) = compile_books_into_pack(
        &mut strict_pack,
        "dnd35",
        LegacyPolicy::StrictCanonical,
        &ConversionTableFile::default(),
        vec![book_35.clone(), book_30.clone()],
        Vec::new(),
    ) {
        panic!("strict compile failed: {err}");
    }

    // Paladin magic track unlocks at class level 4 (min row.level), NOT spell level 1!
    let paladin_tree = match strict_pack.slot_tree_for_class("Paladin") {
        Some(t) => t,
        None => panic!("expected lifted Paladin SlotTree"),
    };
    let magic_node = match paladin_tree
        .nodes
        .values()
        .find(|n| matches!(n.payload, SlotPayload::MagicTrack(_)))
    {
        Some(n) => n,
        None => panic!("expected MagicTrack SlotNode on Paladin"),
    };
    assert_eq!(magic_node.unlock_level, 4);

    // Canonical 3.5e DR is NOT overwritten by lower-priority 3.0e book; variant skipped!
    assert_eq!(
        strict_pack.lifted_race_dr.get("Stonechild"),
        Some(&vec![(10, BypassFormula::atom("adamantine"))])
    );
    assert_eq!(strict_pack.lifted_race_dr.len(), 1);

    // 2. SupersedeToVariant preserves canonical 3.5e DR under "Stonechild" and keys the 3.0e
    //    variant under its resolved effective_id ("Stonechild (3.0e)").
    let mut variant_pack = empty_d20_pack(
        "VariantLiftTest",
        LegacyPolicy::SupersedeToVariant,
        vec![SourceTier::WotcCore, SourceTier::WotcLegacy],
    );
    if let Err(err) = compile_books_into_pack(
        &mut variant_pack,
        "dnd35",
        LegacyPolicy::SupersedeToVariant,
        &ConversionTableFile::default(),
        vec![book_35, book_30],
        Vec::new(),
    ) {
        panic!("variant compile failed: {err}");
    }
    assert_eq!(
        variant_pack.lifted_race_dr.get("Stonechild"),
        Some(&vec![(10, BypassFormula::atom("adamantine"))])
    );
    assert_eq!(
        variant_pack.lifted_race_dr.get("Stonechild (3.0e)"),
        Some(&vec![(15, BypassFormula::atom("+2"))])
    );
}

#[test]
fn campaign_profile_lenses_dir_loads_lenses_and_cuts_into_pack() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!(
        "pcgen_lenses_dir_test_{}_{}",
        std::process::id(),
        stamp
    ));
    let lenses_dir = tmp.join("lenses");
    if let Err(err) = std::fs::create_dir_all(&lenses_dir) {
        panic!("create_dir_all failed: {err}");
    }
    let custom_lens_toml = r#"
format = "gladius.lens"
id = "custom_tabletop"
name = "Custom Tabletop Test Lens"
edition = "pf1_unchained"
description = "Synthetic custom tabletop lens loaded via profile lenses_dir."

[frame]
skill_rank_model = "pf1_class_bonus"
favored_class = { mode = "pf1_bonus", allowed_count = 1 }
prc_save = "reduced_startup"

[horizon]
skill_cut = "custom_tabletop_cut"
feat_cadence = "every2_levels"
aggregation = "fractional_unified"
contest = "pf1_cmb_cmd"
crit_stack = "non_stacking"
die_size_chart = "pf1_unified2015"
concentration = "caster_check"
dr_closure = "pf1_enhancement_closure"

[cut]
id = "custom_tabletop_cut"
name = "Custom Tabletop Test Cut"

[[cut.skills]]
id = "perception"
name = "Perception"
facets = ["listen", "search", "spot"]
key_ability = "WIS"
armor_check_penalty = false
trained_only = false
"#;
    if let Err(err) = std::fs::write(lenses_dir.join("custom_tabletop.toml"), custom_lens_toml) {
        panic!("write custom lens failed: {err}");
    }

    let catalog_path = root.join("data/catalog/bahamut_sources.toml");
    let conv_path = root.join("data/conversions/edition_30_to_35.toml");
    let books_dir = root.join("data/books");
    let profile_path = tmp.join("profile.toml");
    let profile_toml = format!(
        "format = \"gladius.profile\"\n\
         id = \"lenses_dir_probe\"\n\
         title = \"Lenses Dir Probe\"\n\
         ruleset = \"dnd35\"\n\
         catalog = \"{}\"\n\
         conversion = \"{}\"\n\
         books_dir = \"{}\"\n\
         lenses_dir = \"lenses\"\n\
         default_lens = \"custom_tabletop\"\n\
         include_books = [\"phb\"]\n",
        catalog_path.display(),
        conv_path.display(),
        books_dir.display()
    );
    if let Err(err) = std::fs::write(&profile_path, profile_toml) {
        panic!("write profile failed: {err}");
    }

    let compiled = compile_toml_source(&profile_path);
    let _ = std::fs::remove_dir_all(&tmp);
    let pack = match compiled {
        Ok(p) => p,
        Err(err) => panic!("compile_toml_source with lenses_dir failed: {err}"),
    };
    assert_eq!(
        pack.default_lens_id,
        Some(pcgen_core::coords::LensId::new("custom_tabletop"))
    );
    assert!(pack
        .rule_lenses
        .contains_key(&pcgen_core::coords::LensId::new("custom_tabletop")));
    assert!(pack
        .skill_cuts
        .contains_key(&pcgen_core::coords::CutId::new("custom_tabletop_cut")));
}
