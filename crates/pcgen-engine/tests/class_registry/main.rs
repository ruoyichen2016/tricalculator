//! One focused cross-class matrix. Numeric substitution does not certify prestige entry legality.

use pcgen_core::{magic::CastRequest, AdvancementFrame, DraftSpell};
use pcgen_engine::{CharacterDraft, Engine};
use std::{path::Path, sync::OnceLock};

mod core_matrix;
mod core_mechanics;
mod expanded_and_minmax;
mod phb2_and_duskblade;
mod waves_10_to_11;
mod waves_12_to_13;
mod waves_4_to_7;
mod waves_8_to_9;

pub(crate) fn engine() -> &'static Engine {
    static E: OnceLock<Engine> = OnceLock::new();
    E.get_or_init(|| {
        Engine::new(
            pcgen_import::compile_toml_source(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../data/profiles/wotc_official.toml")
                    .as_path(),
            )
            .unwrap(),
        )
    })
}

pub(crate) fn assert_wave_entities_unique_and_cited(e: &Engine, classes: &[&str], feats: &[&str]) {
    for &name in classes {
        assert!(e.pack().classes.contains_key(name), "missing class {name}");
        let count = e
            .pack()
            .entities
            .iter()
            .filter(|ent| ent.category == pcgen_core::EntityCategory::Class && ent.name == name)
            .count();
        assert_eq!(count, 1, "{name} unique class registration");
        let cite = e
            .pack()
            .entity_citations
            .get(&format!("class:{name}"))
            .map(String::as_str)
            .unwrap_or("");
        assert!(!cite.trim().is_empty(), "{name} missing citation");
    }
    for &name in feats {
        let count = e
            .pack()
            .entities
            .iter()
            .filter(|ent| ent.category == pcgen_core::EntityCategory::Feat && ent.name == name)
            .count();
        assert_eq!(count, 1, "{name} unique feat registration");
        let cite = e
            .pack()
            .entity_citations
            .get(&format!("feat:{name}"))
            .map(String::as_str)
            .unwrap_or("");
        assert!(!cite.trim().is_empty(), "{name} missing citation");
    }
}

pub(crate) fn character(class: &str, level: u32) -> CharacterDraft {
    let mut d = CharacterDraft {
        race_id: "Human".into(),
        alignment: if ["Monk", "Paladin"].contains(&class) {
            "LG"
        } else {
            "TN"
        }
        .into(),
        stats: ["STR", "DEX", "CON", "INT", "WIS", "CHA"]
            .map(|s| (s.into(), 20))
            .into_iter()
            .collect(),
        ..Default::default()
    };
    for n in 1..=level {
        d.advancement
            .push(AdvancementFrame::single(n, class, n, 3, 0));
    }
    d
}

pub(crate) fn request(class: &str, spell: &str) -> CastRequest {
    CastRequest {
        class_id: class.into(),
        spell: spell.into(),
        ..Default::default()
    }
}

pub(crate) fn prepared(d: &mut CharacterDraft, class: &str, spell: &str, n: u32) {
    d.spells.push(DraftSpell {
        name: spell.into(),
        class_id: Some(class.into()),
        level: 1,
        times_memorized: n,
        book: Some("Prepared".into()),
    });
}

pub(crate) fn scene(d: &mut CharacterDraft) {
    use pcgen_core::class_play::*;
    for (id, body, x, allied) in [
        ("self", TargetBody::Living, 0, true),
        ("foe", TargetBody::Living, 1, false),
        ("undead", TargetBody::Undead, -1, true),
    ] {
        d.class_play.actors.insert(
            id.into(),
            SceneActor {
                body,
                creature_type: if body == TargetBody::Undead {
                    "undead"
                } else {
                    "humanoid"
                }
                .into(),
                dead: false,
                allied,
                willing: allied,
                unconscious: false,
                x,
                y: 0,
                space: 1,
                touch_reach_feet: 5,
                path: TargetPath::Clear,
            },
        );
        d.class_play.health.insert(
            id.into(),
            HitPoints {
                maximum: 100,
                current: 60,
                temporary: 0,
                stable: true,
            },
        );
        d.class_play.defenses.insert(
            id.into(),
            SpellDefenses {
                fortitude: 0,
                reflex: 0,
                will: 0,
                spell_resistance: 0,
            },
        );
        d.class_play.encounter.combat.insert(
            id.into(),
            CombatFacts {
                fear_immune: false,
                touch_ac: 10,
                hit_dice: 20,
                intelligence: 10,
                sense_motive: 0,
                base_attack_bonus: 0,
            },
        );
    }
}
