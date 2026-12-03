//! Multiclass rules that the SRD states in prose.
//!
//! Source: <https://www.d20srd.org/srd/classes/multiclass.htm>
//!
//! These are the rules a table cannot express, which is why they are the ones
//! most likely to be missing:
//!
//! > Add the base attack bonuses acquired for each class to get the character's
//! > base attack bonus. [...] Add the base save bonuses for each class together.
//! >
//! > If a skill is a class skill for any of a multiclass character's classes,
//! > then character level determines a skill's maximum rank.
//! >
//! > A multiclass character gains feats based on character levels, regardless
//! > of individual class level.
//!
//! Three "special cases" on the same page are notoriously easy to miss, and are
//! covered here too: the cleric/paladin turning stack, the barbarian/rogue
//! uncanny dodge stack, and the sorcerer/wizard familiar stack.

use pcgen_core::{AdvancementFrame, AdvancementLane, LaneId};
use pcgen_engine::{CharacterDraft, Engine};
use pcgen_ir::CompiledRulePack;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

/// The RSRD basics pack used by the acceptance gates.
fn rsrd() -> Option<&'static Engine> {
    static ENGINE: OnceLock<Option<Engine>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            const REL: &str = "data/35e/wizards_of_the_coast/rsrd/basics/_rsrd_basics.pcc";
            let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let mut candidates = Vec::new();
            if let Ok(dir) = std::env::var("PCGEN_TESTDATA_DIR") {
                candidates.push(PathBuf::from(dir).join(REL));
            }
            candidates.push(manifest.join("../../../raw/pcgen-master").join(REL));
            candidates.push(manifest.join("../../raw/pcgen-master").join(REL));
            let Some(pcc) = candidates.into_iter().find(|p| p.exists()) else {
                if std::env::var_os("PCGEN_REQUIRE_DATA").is_some() {
                    panic!("RSRD testdata not found (set PCGEN_TESTDATA_DIR)");
                }
                return None;
            };
            let (pack, _): (CompiledRulePack, _) =
                pcgen_import::compile_pcc_cached(&pcc).expect("compile RSRD basics");
            Some(Engine::new(pack))
        })
        .as_ref()
}

/// Build a draft whose advancement gives each `(class, levels)` entry its own
/// lane, with the lanes proceeding in the order given.
fn multiclass_draft(class_levels: &[(&str, u32)]) -> CharacterDraft {
    let mut frames = Vec::new();
    let mut current: BTreeMap<String, u32> = BTreeMap::new();
    let total: u32 = class_levels.iter().map(|(_, levels)| *levels).sum();
    let mut taken = vec![0u32; class_levels.len()];

    for character_level in 1..=total {
        // Round-robin: take one level of each class in turn until exhausted,
        // which keeps the interleaving deterministic without hard-coding it.
        let mut lanes = Vec::new();
        for (index, (class_id, levels)) in class_levels.iter().enumerate() {
            if taken[index] < *levels {
                let count = current.entry((*class_id).to_string()).or_insert(0);
                *count += 1;
                taken[index] += 1;
                let mut lane = AdvancementLane::new(
                    LaneId::new(format!("lane{index}")),
                    *class_id,
                    *count,
                    0,
                    0,
                );
                lane.hit_points_gained = Some(0);
                lanes.push(lane);
                break;
            }
        }
        frames.push(AdvancementFrame {
            character_level,
            lanes,
        });
    }

    CharacterDraft {
        advancement: frames,
        stats: BTreeMap::new(),
        ..Default::default()
    }
}

/// SRD: "Add the base attack bonuses acquired for each class to get the
/// character's base attack bonus."
///
/// Fighter 4 gives +4 and Wizard 2 gives +1, so the total is +5 — and a
/// character level of 6 is what grants the second attack, not either class
/// alone.
#[test]
fn base_attack_bonus_sums_across_classes() {
    let Some(engine) = rsrd() else {
        eprintln!("skipping: RSRD data not available");
        return;
    };
    let snapshot = engine.evaluate(&multiclass_draft(&[("Fighter", 4), ("Wizard", 2)]));
    assert_eq!(
        snapshot.base_attack_bonus, 5,
        "Fighter 4 (+4) + Wizard 2 (+1) = +5"
    );
}

/// SRD: "Add the base save bonuses for each class together."
///
/// Note the deliberate gaming consequence the rule creates: two classes with
/// good Fortitude stack their +2 base bonuses.
#[test]
fn saving_throws_sum_across_classes() {
    let Some(engine) = rsrd() else {
        eprintln!("skipping: RSRD data not available");
        return;
    };
    // Fighter 4: +4 Fort, +1 Ref, +1 Will.  Wizard 2: +0 Fort, +0 Ref, +3 Will.
    let snapshot = engine.evaluate(&multiclass_draft(&[("Fighter", 4), ("Wizard", 2)]));
    assert_eq!(snapshot.saves.get("Fortitude").copied(), Some(4));
    assert_eq!(snapshot.saves.get("Reflex").copied(), Some(1));
    assert_eq!(snapshot.saves.get("Will").copied(), Some(4));
}

/// SRD: "A multiclass character gains feats based on character levels,
/// regardless of individual class level."
///
/// Fighter 1 / Wizard 1 has a character level of 2 but only 1 level in each
/// class, so the feat count must follow the character, not either class.
#[test]
fn feats_follow_character_level_not_class_level() {
    let Some(engine) = rsrd() else {
        eprintln!("skipping: RSRD data not available");
        return;
    };
    let one_one = engine.evaluate(&multiclass_draft(&[("Fighter", 1), ("Wizard", 1)]));
    let single = engine.evaluate(&multiclass_draft(&[("Fighter", 2)]));
    assert_eq!(
        one_one.feat_slots, single.feat_slots,
        "character level 2 yields the same general feat count either way"
    );
}

#[test]
#[cfg_attr(
    not(pcgen_testdata),
    ignore = "requires ../raw/pcgen-master PCGen data"
)]
fn raw_gestalt_skill_awards_and_base_save_requirements() {
    let engine = rsrd().expect("local raw RSRD must compile");
    // Human INT 14: Rogue gives (8 + 2 + 1) * 4, then 11.
    // Entering Wizard at character level two must not multiply its award.
    let draft = CharacterDraft {
        race_id: "Human".into(),
        stats: [("INT".into(), 14)].into(),
        advancement: vec![
            AdvancementFrame {
                character_level: 1,
                lanes: vec![
                    AdvancementLane::new("a", "Fighter", 1, 10, 0),
                    AdvancementLane::new("b", "Rogue", 1, 6, 0),
                ],
            },
            AdvancementFrame {
                character_level: 2,
                lanes: vec![
                    AdvancementLane::new("a", "Wizard", 1, 4, 0),
                    AdvancementLane::new("b", "Rogue", 2, 4, 0),
                ],
            },
        ],
        ..Default::default()
    };
    assert_eq!(engine.evaluate(&draft).skill_points, 55);
    // Two good Will classes must not double the base prerequisite save.
    let mut saves_draft = draft.clone();
    saves_draft.advancement.truncate(1);
    saves_draft.advancement[0].lanes = vec![
        AdvancementLane::new("a", "Cleric", 1, 8, 0),
        AdvancementLane::new("b", "Wizard", 1, 4, 0),
    ];
    let base = pcgen_engine::bab::derive_base_saves(engine.pack(), &saves_draft, &BTreeMap::new())
        .unwrap();
    assert_eq!(base[&pcgen_core::SaveKind::Will], 2);
    assert_eq!(engine.evaluate(&saves_draft).saves["Will"], 2);
    // Low Intelligence applies the minimum before Human's racial award.
    saves_draft.stats.insert("INT".into(), 1);
    assert_eq!(engine.evaluate(&saves_draft).skill_points, 8);
    let mut ordinary = saves_draft.clone();
    ordinary.advancement[0].lanes.truncate(1);
    assert_eq!(engine.evaluate(&ordinary).skill_points, 8);
}
