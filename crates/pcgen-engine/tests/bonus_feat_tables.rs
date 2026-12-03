//! Regression tests for data-driven class bonus feat slot tables.
//!
//! Proves:
//! 1. Official RAW TOML profiles (`wotc_official.toml` and `bahamut_inclusive.toml`)
//!    expose the exact RAW bonus feat slot tables for all migrated classes.
//! 2. Minimal / synthetic `CompiledRulePack`s and legacy JSON without
//!    `bonus_feat_tracks` deserialize and query safely with serde defaults.
//! 3. Mutating a class's `bonus_feat_tracks` on a `CompiledRulePack` genuinely
//!    alters which levels grant, validate, bind, and evaluate bonus feats in
//!    `Engine` (proving zero hidden hardcoded fallback).

use pcgen_core::{
    character::MonkBonusFeat, tactics::KnightBonusFeat, AdvancementFrame, ClassDefinition,
    CompiledRulePack,
};
use pcgen_engine::{
    bonus_feats::{
        DRAGON_SHAMAN_SKILL_FOCUS_TRACK, FAVORED_SOUL_WEAPON_FOCUS_TRACK,
        FAVORED_SOUL_WEAPON_SPECIALIZATION_TRACK, HEXBLADE_BONUS_FEAT_TRACK,
        KNIGHT_BONUS_FEAT_TRACK, SCOUT_BONUS_FEAT_TRACK, WU_JEN_BONUS_METAMAGIC_TRACK,
    },
    CharacterDraft, Engine,
};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

fn wotc_pack() -> &'static CompiledRulePack {
    static PACK: OnceLock<CompiledRulePack> = OnceLock::new();
    PACK.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        pcgen_import::compile_toml_source(&root.join("data/profiles/wotc_official.toml"))
            .expect("compile wotc_official.toml")
    })
}

fn draft_with_class(class_id: &str, levels: u32) -> CharacterDraft {
    let mut draft = CharacterDraft {
        race_id: "Human".into(),
        alignment: "LN".into(),
        stats: BTreeMap::from([
            ("STR".into(), 14),
            ("DEX".into(), 16),
            ("CON".into(), 14),
            ("INT".into(), 14),
            ("WIS".into(), 14),
            ("CHA".into(), 14),
        ]),
        ..Default::default()
    };
    for level in 1..=levels {
        draft
            .advancement
            .push(AdvancementFrame::single(level, class_id, level, 8, 0));
    }
    draft
}

fn has_active_ability(abilities: &[String], key: &str) -> bool {
    abilities.iter().any(|ability| ability == key)
}

fn set_track_levels(pack: &mut CompiledRulePack, class_id: &str, track_id: &str, levels: Vec<u32>) {
    let class = pack
        .classes
        .get_mut(class_id)
        .unwrap_or_else(|| panic!("missing class `{class_id}` in pack"));
    let track = class
        .bonus_feat_tracks
        .iter_mut()
        .find(|track| track.id.eq_ignore_ascii_case(track_id))
        .unwrap_or_else(|| panic!("missing track `{track_id}` on class `{class_id}`"));
    track.levels = levels;
}

fn assert_raw_tables(pack: &CompiledRulePack, label: &str) {
    let engine = Engine::new(pack.clone());

    assert_eq!(
        engine.scout_bonus_feat_levels(),
        &[4, 8, 12, 16, 20],
        "{label}: Scout bonus feats"
    );
    assert_eq!(
        pack.bonus_feat_track_levels("Scout", SCOUT_BONUS_FEAT_TRACK),
        &[4, 8, 12, 16, 20],
        "{label}: Scout pack track"
    );

    assert_eq!(
        engine.dragon_shaman_skill_focus_levels(),
        &[2, 8, 16],
        "{label}: Dragon Shaman Skill Focus"
    );
    assert_eq!(
        pack.bonus_feat_track_levels("Dragon Shaman", DRAGON_SHAMAN_SKILL_FOCUS_TRACK),
        &[2, 8, 16],
        "{label}: Dragon Shaman pack track"
    );

    assert_eq!(
        engine.favored_soul_weapon_focus_levels(),
        &[3],
        "{label}: Favored Soul Weapon Focus"
    );
    assert_eq!(
        engine.favored_soul_weapon_specialization_levels(),
        &[12],
        "{label}: Favored Soul Weapon Specialization"
    );
    assert_eq!(
        engine.favored_soul_deity_weapon_levels(),
        vec![3, 12],
        "{label}: Favored Soul combined deity weapon levels"
    );

    assert_eq!(
        engine.hexblade_bonus_feat_levels(),
        &[5, 10, 15, 20],
        "{label}: Hexblade bonus feats"
    );
    assert_eq!(
        pack.bonus_feat_track_levels("Hexblade", HEXBLADE_BONUS_FEAT_TRACK),
        &[5, 10, 15, 20],
        "{label}: Hexblade pack track"
    );

    assert_eq!(
        engine.knight_bonus_feat_levels(),
        &[5, 10, 15],
        "{label}: Knight bonus feats"
    );
    assert_eq!(
        pack.bonus_feat_track_levels("Knight", KNIGHT_BONUS_FEAT_TRACK),
        &[5, 10, 15],
        "{label}: Knight pack track"
    );

    assert_eq!(
        engine.monk_bonus_feat_levels(),
        vec![1, 2, 6],
        "{label}: Monk bonus feat levels"
    );
    assert_eq!(
        engine.monk_bonus_feat_tiers(),
        vec![
            (
                1,
                vec![MonkBonusFeat::ImprovedGrapple, MonkBonusFeat::StunningFist],
            ),
            (
                2,
                vec![MonkBonusFeat::CombatReflexes, MonkBonusFeat::DeflectArrows],
            ),
            (
                6,
                vec![MonkBonusFeat::ImprovedDisarm, MonkBonusFeat::ImprovedTrip],
            ),
        ],
        "{label}: Monk bonus feat tiers"
    );

    assert_eq!(
        engine.class_bonus_feat_levels("Fighter"),
        vec![1, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20],
        "{label}: Fighter bonus feats"
    );
    assert_eq!(
        engine.class_bonus_feat_levels("Wizard"),
        vec![5, 10, 15, 20],
        "{label}: Wizard bonus feats"
    );
    assert_eq!(
        engine.class_bonus_feat_levels("Psychic Warrior"),
        vec![1, 2, 5, 8, 11, 14, 17, 20],
        "{label}: Psychic Warrior bonus feats"
    );
    assert_eq!(
        engine.class_bonus_feat_levels("Psion"),
        vec![1, 5, 10, 15, 20],
        "{label}: Psion bonus feats"
    );
    assert_eq!(
        engine.wu_jen_bonus_metamagic_levels(),
        &[1],
        "{label}: Wu Jen bonus metamagic"
    );
    assert_eq!(
        pack.bonus_feat_track_levels("Wu Jen", WU_JEN_BONUS_METAMAGIC_TRACK),
        &[1],
        "{label}: Wu Jen pack track"
    );
    assert_eq!(
        engine.class_bonus_feat_levels("Rogue"),
        vec![10, 13, 16, 19],
        "{label}: Rogue special abilities"
    );
}

#[test]
fn official_and_inclusive_profiles_expose_exact_raw_bonus_feat_tables() {
    assert_raw_tables(wotc_pack(), "wotc_official");

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let inclusive =
        pcgen_import::compile_toml_source(&root.join("data/profiles/bahamut_inclusive.toml"))
            .expect("compile bahamut_inclusive.toml");
    assert_raw_tables(&inclusive, "bahamut_inclusive");
}

#[test]
fn minimal_and_legacy_packs_without_bonus_feat_tracks_behave_safely() {
    // Legacy serialized ClassDefinition JSON without `bonus_feat_tracks` must deserialize cleanly.
    let raw_class = serde_json::json!({
        "id": "Scout",
        "name": "Scout",
        "is_prestige": false
    });
    let class: ClassDefinition =
        serde_json::from_value(raw_class).expect("deserialize legacy ClassDefinition");
    assert!(class.bonus_feat_tracks.is_empty());

    let mut pack = CompiledRulePack::default();
    pack.classes.insert(class.id.clone(), class);
    let engine = Engine::new(pack);

    assert!(engine.scout_bonus_feat_levels().is_empty());
    assert!(engine.dragon_shaman_skill_focus_levels().is_empty());
    assert!(engine.favored_soul_deity_weapon_levels().is_empty());
    assert!(engine.hexblade_bonus_feat_levels().is_empty());
    assert!(engine.knight_bonus_feat_levels().is_empty());
    assert!(engine.monk_bonus_feat_levels().is_empty());
    assert!(engine.monk_bonus_feat_tiers().is_empty());

    let scout_draft = draft_with_class("Scout", 4);
    assert!(engine
        .select_scout_bonus_feat(&scout_draft, 4, "Alertness")
        .is_err());
    let dragon_draft = draft_with_class("Dragon Shaman", 2);
    assert!(engine
        .select_dragon_skill_focus(&dragon_draft, 2, "Hide", true)
        .is_err());
    let fs_draft = draft_with_class("Favored Soul", 3);
    assert!(engine
        .acquire_favored_soul_weapon_feat(&fs_draft, 3, "test", false)
        .is_err());
    let hex_draft = draft_with_class("Hexblade", 5);
    assert!(engine
        .select_hexblade_bonus_feat(&hex_draft, 5, "Combat Casting")
        .is_err());
    let knight_draft = draft_with_class("Knight", 5);
    assert!(engine
        .select_knight_bonus_feat(&knight_draft, 5, KnightBonusFeat::IronWill)
        .is_err());
    let monk_draft = draft_with_class("Monk", 2);
    assert!(engine
        .select_monk_bonus_feat(&monk_draft, MonkBonusFeat::CombatReflexes)
        .is_err());
}

#[test]
fn mutating_scout_bonus_feat_table_changes_engine_validation_and_effects() {
    let mut pack = wotc_pack().clone();
    set_track_levels(&mut pack, "Scout", SCOUT_BONUS_FEAT_TRACK, vec![5, 10]);
    let engine = Engine::new(pack);
    assert_eq!(engine.scout_bonus_feat_levels(), &[5, 10]);

    let mut draft_lvl_5 = draft_with_class("Scout", 5);
    draft_lvl_5.skills.insert("Spot".into(), 1.0);

    // RAW level 4 is rejected under the mutated table.
    assert!(
        engine
            .select_scout_bonus_feat(&draft_lvl_5, 4, "Alertness")
            .is_err(),
        "old RAW Scout level 4 must be rejected when pack sets levels=[5, 10]"
    );

    // Mutated level 5 is accepted and its Skill Focus (+3 Spot) evaluates through Engine, effects, and native_overrides.
    let base_spot = engine.evaluate(&draft_lvl_5).skills["Spot"];
    let with_focus = engine
        .select_scout_bonus_feat_with_skill(&draft_lvl_5, 5, "Skill Focus", Some("Spot"))
        .expect("mutated Scout level 5 must accept Skill Focus (Spot)");
    assert_eq!(
        engine.evaluate(&with_focus).skills["Spot"],
        base_spot + 3,
        "mutated Scout level 5 Skill Focus must add +3 Spot"
    );

    // Also verify Rapid Reload at mutated slot 5 drives scout_crossbow_reload (and a stale slot 4 does not).
    let mut reload_draft = draft_lvl_5.clone();
    reload_draft
        .abilities
        .push(("FEAT".into(), "Simple Weapon Proficiency".into()));
    let with_reload = engine
        .select_scout_bonus_feat_with_target(&reload_draft, 5, "Rapid Reload", Some("light"))
        .expect("mutated Scout level 5 must accept Rapid Reload (light)");
    let reload_ok = engine
        .scout_crossbow_reload(&with_reload, pcgen_core::tactics::CrossbowKind::Light)
        .expect("crossbow reload query");
    assert!(
        reload_ok.success,
        "mutated Scout slot 5 Rapid Reload must apply free-action light crossbow reload"
    );

    // Manually moving that record to old RAW slot 4 must NOT apply under the mutated pack.
    let mut stale_slot_4 = with_reload.clone();
    let rec = stale_slot_4.scout_bonus_feats.remove(&5).unwrap();
    stale_slot_4.scout_bonus_feats.insert(4, rec);
    let reload_stale = engine
        .scout_crossbow_reload(&stale_slot_4, pcgen_core::tactics::CrossbowKind::Light)
        .expect("crossbow reload query on stale slot 4");
    assert!(
        !reload_stale.success,
        "stale Scout slot 4 must NOT apply when pack defines levels=[5, 10]"
    );
}

#[test]
fn mutating_dragon_shaman_skill_focus_table_changes_validation_ordering_and_bonuses() {
    let mut pack = wotc_pack().clone();
    set_track_levels(
        &mut pack,
        "Dragon Shaman",
        DRAGON_SHAMAN_SKILL_FOCUS_TRACK,
        vec![3, 9],
    );
    let engine = Engine::new(pack);
    assert_eq!(engine.dragon_shaman_skill_focus_levels(), &[3, 9]);

    let mut draft = draft_with_class("Dragon Shaman", 9);
    draft.alignment = "CG".into();
    draft.skills.insert("Hide".into(), 1.0);
    draft
        .choices
        .insert("Dragon Shaman.Totem".into(), "Copper".into());

    // Old RAW slot 2 is rejected.
    assert!(
        engine
            .select_dragon_skill_focus(&draft, 2, "Hide", true)
            .is_err(),
        "old RAW Dragon Shaman slot 2 must be rejected when pack sets levels=[3, 9]"
    );
    // Earlier mutated slot 3 must be resolved before mutated slot 9.
    assert!(
        engine
            .select_dragon_skill_focus(&draft, 9, "Hide", true)
            .is_err(),
        "later mutated slot 9 must require earlier mutated slot 3 first"
    );

    let base_hide = engine.evaluate(&draft).skills["Hide"];
    let with_slot_3 = engine
        .select_dragon_skill_focus(&draft, 3, "Hide", true)
        .expect("mutated Dragon Shaman slot 3 must succeed");
    let snap = engine.evaluate(&with_slot_3);
    assert_eq!(
        snap.skills["Hide"],
        base_hide + 3,
        "mutated slot 3 must grant +3 Hide"
    );
    assert!(
        snap.choice_bindings
            .get("skill_focus")
            .is_some_and(|skills| skills.iter().any(|s| s.eq_ignore_ascii_case("Hide"))),
        "mutated slot 3 must seed skill_focus choice binding"
    );

    // Manually placing the choice on old RAW slot 2 must grant zero bonus under mutated pack.
    let mut stale_slot_2 = draft.clone();
    stale_slot_2.dragon_skill_focus.insert(2, "Hide".into());
    assert_eq!(
        engine.evaluate(&stale_slot_2).skills["Hide"],
        base_hide,
        "stale slot 2 must grant zero bonus when pack sets levels=[3, 9]"
    );
}

#[test]
fn mutating_favored_soul_deity_weapon_tables_changes_slots_grants_and_alternatives() {
    let mut pack = wotc_pack().clone();
    set_track_levels(
        &mut pack,
        "Favored Soul",
        FAVORED_SOUL_WEAPON_FOCUS_TRACK,
        vec![4],
    );
    set_track_levels(
        &mut pack,
        "Favored Soul",
        FAVORED_SOUL_WEAPON_SPECIALIZATION_TRACK,
        vec![14],
    );
    // Attach a Choose effect to Weapon Focus so native_overrides's
    // `favored_soul.deity_weapon_feats` choice provider is also exercised end-to-end.
    if let Some(wf) = pack
        .entities
        .iter_mut()
        .find(|e| e.name.eq_ignore_ascii_case("Weapon Focus"))
    {
        wf.effects.push(pcgen_core::Effect {
            phase: pcgen_core::EffectPhase::Feat,
            condition: None,
            action: pcgen_core::EffectAction::Choose {
                spec: "WEAPONPROF|PC".into(),
            },
            source: pcgen_core::Provenance::new("test", "weapon focus choice"),
        });
    }
    let engine = Engine::new(pack);
    assert_eq!(engine.favored_soul_deity_weapon_levels(), vec![4, 14]);

    let mut draft_lvl_14 = draft_with_class("Favored Soul", 14);
    draft_lvl_14.alignment = "LG".into();
    draft_lvl_14.deity = Some("Heironeous".into());
    draft_lvl_14.domains = vec!["Good".into()];

    // Old RAW slots 3 and 12 must be rejected.
    assert!(
        engine
            .acquire_favored_soul_weapon_feat(&draft_lvl_14, 3, "test", true)
            .is_err(),
        "old RAW Favored Soul level 3 must be rejected when pack sets focus=[4]"
    );
    assert!(
        engine
            .acquire_favored_soul_weapon_feat(&draft_lvl_14, 12, "test", true)
            .is_err(),
        "old RAW Favored Soul level 12 must be rejected when pack sets spec=[14]"
    );

    // Mutated slot 4 grants Weapon Focus and binds the deity's favored weapon.
    let res_4 = engine
        .acquire_favored_soul_weapon_feat(&draft_lvl_14, 4, "PHB/CDiv", true)
        .expect("mutated Favored Soul level 4 must grant Weapon Focus");
    let mut after_4 = draft_lvl_14.clone();
    after_4.class_play = res_4.state;
    assert_eq!(
        after_4.class_play.favored_soul_weapon_feats[&4].feat_name,
        "Weapon Focus"
    );
    let snap_4 = engine.evaluate(&after_4);
    assert!(
        has_active_ability(&snap_4.active_abilities, "weapon_focus"),
        "mutated slot 4 must activate weapon_focus"
    );
    assert!(
        snap_4
            .choice_bindings
            .get("weapon_focus")
            .is_some_and(|weapons| weapons.iter().any(|w| w.eq_ignore_ascii_case("Longsword"))),
        "mutated slot 4 must bind Heironeous's favored weapon (Longsword)"
    );

    // Mutated slot 14 grants Weapon Specialization.
    let res_14 = engine
        .acquire_favored_soul_weapon_feat(&after_4, 14, "PHB/CDiv", false)
        .expect("mutated Favored Soul level 14 must grant Weapon Specialization");
    let mut after_14 = after_4.clone();
    after_14.class_play = res_14.state;
    assert_eq!(
        after_14.class_play.favored_soul_weapon_feats[&14].feat_name,
        "Weapon Specialization"
    );
    assert!(
        has_active_ability(
            &engine.evaluate(&after_14).active_abilities,
            "weapon_specialization"
        ),
        "mutated slot 14 must activate weapon_specialization"
    );

    // Verify alternative feat branch also honors mutated slot 4 (and rejects old RAW slot 3).
    let mut alt_draft = draft_with_class("Favored Soul", 4);
    alt_draft.alignment = "LG".into();
    alt_draft.deity = Some("Heironeous".into());
    alt_draft.domains = vec!["Good".into()];
    alt_draft.skills.insert("Concentration".into(), 1.0);
    alt_draft
        .abilities
        .push(("FEAT".into(), "Weapon Focus".into()));
    alt_draft
        .choices
        .insert("weapon_focus".into(), "Longsword".into());
    assert!(
        engine
            .acquire_favored_soul_alternative_feat_with_skill(
                &alt_draft,
                3,
                "Skill Focus",
                Some("Concentration"),
                "test"
            )
            .is_err(),
        "alternative feat at old RAW slot 3 must be rejected"
    );
    let base_conc = engine.evaluate(&alt_draft).skills["Concentration"];
    let alt_res = engine
        .acquire_favored_soul_alternative_feat_with_skill(
            &alt_draft,
            4,
            "Skill Focus",
            Some("Concentration"),
            "test",
        )
        .expect("alternative feat at mutated slot 4 must succeed");
    let mut with_alt = alt_draft.clone();
    with_alt.class_play = alt_res.state;
    assert_eq!(
        engine.evaluate(&with_alt).skills["Concentration"],
        base_conc + 3,
        "mutated Favored Soul slot 4 alternative Skill Focus must grant +3 Concentration"
    );
}

#[test]
fn mutating_hexblade_knight_and_monk_bonus_feat_tables_changes_engine_behavior() {
    // 1. Hexblade: [5, 10, 15, 20] -> [6, 12]
    let mut pack = wotc_pack().clone();
    set_track_levels(
        &mut pack,
        "Hexblade",
        HEXBLADE_BONUS_FEAT_TRACK,
        vec![6, 12],
    );
    let engine = Engine::new(pack);
    let hex_draft = draft_with_class("Hexblade", 6);
    assert!(
        engine
            .select_hexblade_bonus_feat(&hex_draft, 5, "Combat Casting")
            .is_err(),
        "old RAW Hexblade slot 5 must be rejected when pack sets levels=[6, 12]"
    );
    let with_hex = engine
        .select_hexblade_bonus_feat_with_school(&hex_draft, 6, "Spell Focus", Some("Enchantment"))
        .expect("mutated Hexblade slot 6 must accept Spell Focus (Enchantment)");
    let hex_snap = engine.evaluate(&with_hex);
    assert!(has_active_ability(
        &hex_snap.active_abilities,
        "spell_focus"
    ));
    assert!(hex_snap
        .choice_bindings
        .get("spell_focus")
        .is_some_and(|schools| schools
            .iter()
            .any(|s| s.eq_ignore_ascii_case("Enchantment"))));

    // 2. Knight: [5, 10, 15] -> [6, 11]
    let mut pack = wotc_pack().clone();
    set_track_levels(&mut pack, "Knight", KNIGHT_BONUS_FEAT_TRACK, vec![6, 11]);
    if let Some(wf) = pack
        .entities
        .iter_mut()
        .find(|e| e.name.eq_ignore_ascii_case("Weapon Focus"))
    {
        wf.effects.push(pcgen_core::Effect {
            phase: pcgen_core::EffectPhase::Feat,
            condition: None,
            action: pcgen_core::EffectAction::Choose {
                spec: "WEAPONPROF|PC".into(),
            },
            source: pcgen_core::Provenance::new("test", "weapon focus choice"),
        });
    }
    let engine = Engine::new(pack);
    let knight_draft = draft_with_class("Knight", 6);
    assert!(
        engine
            .select_knight_bonus_feat(&knight_draft, 5, KnightBonusFeat::WeaponFocusLance)
            .is_err(),
        "old RAW Knight slot 5 must be rejected when pack sets levels=[6, 11]"
    );
    let with_knight = engine
        .select_knight_bonus_feat(&knight_draft, 6, KnightBonusFeat::WeaponFocusLance)
        .expect("mutated Knight slot 6 must accept Weapon Focus (Lance)");
    let knight_snap = engine.evaluate(&with_knight);
    assert!(has_active_ability(
        &knight_snap.active_abilities,
        "weapon_focus"
    ));
    assert!(knight_snap
        .choice_bindings
        .get("weapon_focus")
        .is_some_and(|weapons| weapons.iter().any(|w| w.eq_ignore_ascii_case("Lance"))));

    // Stale Knight slot 5 must neither activate weapon_focus nor bind Lance under mutated pack.
    let mut stale_knight = with_knight.clone();
    let rec = stale_knight.knight_bonus_feats.remove(&6).unwrap();
    stale_knight.knight_bonus_feats.insert(5, rec);
    let stale_knight_snap = engine.evaluate(&stale_knight);
    assert!(!has_active_ability(
        &stale_knight_snap.active_abilities,
        "weapon_focus"
    ));
    assert!(stale_knight_snap
        .choice_bindings
        .get("weapon_focus")
        .is_none_or(|weapons| weapons.is_empty()));

    // 3. Monk: monk_bonus_2 [2] -> [3]
    let mut pack = wotc_pack().clone();
    set_track_levels(&mut pack, "Monk", "monk_bonus_2", vec![3]);
    let engine = Engine::new(pack);
    assert_eq!(engine.monk_bonus_feat_levels(), vec![1, 3, 6]);
    let monk_lvl_2 = draft_with_class("Monk", 2);
    assert!(
        engine
            .select_monk_bonus_feat(&monk_lvl_2, MonkBonusFeat::CombatReflexes)
            .is_err(),
        "Monk 2 must be rejected when monk_bonus_2 is moved to level 3"
    );
    let monk_lvl_3 = draft_with_class("Monk", 3);
    let with_monk = engine
        .select_monk_bonus_feat(&monk_lvl_3, MonkBonusFeat::CombatReflexes)
        .expect("Monk 3 must accept Combat Reflexes when monk_bonus_2=[3]");
    assert_eq!(
        with_monk.monk_bonus_feats.get(&3),
        Some(&MonkBonusFeat::CombatReflexes)
    );
    assert!(has_active_ability(
        &engine.evaluate(&with_monk).active_abilities,
        "combat_reflexes"
    ));

    // Manually moving it to stale slot 2 must NOT activate combat_reflexes under the mutated pack.
    let mut stale_monk = monk_lvl_3.clone();
    stale_monk
        .monk_bonus_feats
        .insert(2, MonkBonusFeat::CombatReflexes);
    assert!(
        !has_active_ability(
            &engine.evaluate(&stale_monk).active_abilities,
            "combat_reflexes"
        ),
        "stale Monk slot 2 must not activate Combat Reflexes when monk_bonus_2=[3]"
    );
}
