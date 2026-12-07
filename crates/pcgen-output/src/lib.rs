//! Snapshot renderers for Gladius (`pcgen-output`).
//!
//! Provides deterministic, domain-validity-aware, lens-aware rendering of
//! [`pcgen_engine_core::CharacterSnapshot`] into plain text, Markdown, CSV,
//! JSON, print-ready HTML, D&D 3.5e / PF1 statblocks, Foundry VTT D35E & PF1
//! actor JSON, and minimal FreeMarker-style templates.

mod csv;
mod foundry_vtt;
mod helpers;
mod html;
mod json;
mod markdown;
mod statblock;
mod template;
mod text;

pub use csv::render_csv;
pub use foundry_vtt::{build_foundry_vtt_actor, render_foundry_vtt};
pub use html::render_html;
pub use json::render_json;
pub use markdown::render_markdown;
pub use statblock::render_statblock;
pub use template::{render_template_file_snapshot, render_template_snapshot, snapshot_context};
pub use text::render_text;

use pcgen_engine_core::CharacterSnapshot;

/// Supported snapshot export formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Text,
    Markdown,
    Csv,
    Json,
    Html,
    Statblock,
    FoundryVtt,
}

impl OutputFormat {
    /// All supported output formats in canonical order.
    pub const ALL: &'static [OutputFormat] = &[
        Self::Text,
        Self::Markdown,
        Self::Csv,
        Self::Json,
        Self::Html,
        Self::Statblock,
        Self::FoundryVtt,
    ];

    /// Resolve a CLI or user-supplied format name (case-insensitive).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "text" | "txt" | "plain" => Some(Self::Text),
            "markdown" | "md" => Some(Self::Markdown),
            "csv" => Some(Self::Csv),
            "json" => Some(Self::Json),
            "html" | "htm" => Some(Self::Html),
            "statblock" | "sb" => Some(Self::Statblock),
            "foundry-vtt" | "foundry" | "foundry_vtt" | "d35e" => Some(Self::FoundryVtt),
            _ => None,
        }
    }

    /// Default file extension (without leading dot) for this output format.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Text | Self::Statblock => "txt",
            Self::Markdown => "md",
            Self::Csv => "csv",
            Self::Json | Self::FoundryVtt => "json",
            Self::Html => "html",
        }
    }
}

/// Render a [`CharacterSnapshot`] in the requested [`OutputFormat`].
pub fn render(
    snapshot: &CharacterSnapshot,
    format: OutputFormat,
) -> Result<String, serde_json::Error> {
    Ok(match format {
        OutputFormat::Text => render_text(snapshot),
        OutputFormat::Markdown => render_markdown(snapshot),
        OutputFormat::Csv => render_csv(snapshot),
        OutputFormat::Json => render_json(snapshot)?,
        OutputFormat::Html => render_html(snapshot),
        OutputFormat::Statblock => render_statblock(snapshot),
        OutputFormat::FoundryVtt => render_foundry_vtt(snapshot)?,
    })
}

#[cfg(test)]
mod validity_tests {
    use super::*;
    use pcgen_core::class_play::PactQuality;
    use pcgen_core::shadow_magic::MysteryGrade;
    use pcgen_core::truenaming::UtteranceLexicon;

    #[test]
    fn unavailable_snapshot_hides_partial_values_in_every_output() {
        let snapshot = CharacterSnapshot {
            name: "Invalid <character>".into(),
            hit_points: 98765,
            base_attack_bonus: 98765,
            diagnostics: vec!["class Test: Missing+1 failed <unsafe>".into()],
            ..Default::default()
        };
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&snapshot).unwrap()).unwrap();
        assert_eq!(json["validity"]["status"], "unavailable");
        for field in [
            "hit_points",
            "base_attack_bonus",
            "saves",
            "stats",
            "ability_pools",
            "companions",
            "gestalt",
            "variables",
        ] {
            assert!(json[field].is_null(), "{field}");
        }
        for rendered in [
            render_text(&snapshot),
            render_markdown(&snapshot),
            render_csv(&snapshot),
            render_html(&snapshot),
            render_statblock(&snapshot),
            render_foundry_vtt(&snapshot).unwrap(),
            render_template_snapshot("${hp}", &snapshot),
        ] {
            assert!(rendered.to_lowercase().contains("unavailable"));
            assert!(!rendered.contains("98765"));
        }
        assert!(!render_html(&snapshot).contains("<unsafe>"));
        assert!(snapshot_context(&snapshot)["hp"].is_null());
    }

    #[test]
    fn available_zero_remains_a_number_not_unavailable() {
        let snapshot = CharacterSnapshot::default();
        let json: serde_json::Value =
            serde_json::from_str(&render_json(&snapshot).unwrap()).unwrap();
        assert_eq!(json["validity"]["status"], "available");
        assert_eq!(json["hit_points"], 0);
        assert!(!render_html(&snapshot).contains("Unavailable"));
        assert!(!render_html(&snapshot)
            .to_lowercase()
            .contains("unavailable"));
    }

    #[test]
    fn non_vancian_sections_render_when_present_and_omit_cleanly_when_none() {
        use pcgen_engine_core::{
            BoundVestigeSnapshot, IncarnumSnapshot, MartialAdeptSnapshot, MartialTrackSnapshot,
            PactBindingSnapshot, ShadowMagicSnapshot, TruenamingSnapshot,
        };
        use std::collections::BTreeMap;

        let standard = CharacterSnapshot {
            name: "Standard Fighter".into(),
            race_id: "Human".into(),
            total_level: 5,
            ..Default::default()
        };
        for heading in [
            "Pact Binding",
            "Shadow Magic",
            "Truenaming",
            "Martial Adepts",
            "Incarnum",
        ] {
            assert!(!render_text(&standard).contains(heading));
            assert!(!render_markdown(&standard).contains(heading));
            assert!(!render_html(&standard).contains(heading));
            assert!(!render_statblock(&standard).contains(heading));
        }
        let standard_json: serde_json::Value =
            serde_json::from_str(&render_json(&standard).unwrap()).unwrap();
        let obj = standard_json.as_object().unwrap();
        for key in [
            "pact_binding",
            "shadow_magic",
            "truenaming",
            "martial_adept",
            "incarnum",
        ] {
            assert!(
                !obj.contains_key(key),
                "non-user JSON should omit `{key}` when None"
            );
        }

        let rich = CharacterSnapshot {
            name: "Omnibus <Adept>".into(),
            race_id: "Human".into(),
            total_level: 10,
            pact_binding: Some(PactBindingSnapshot {
                effective_binder_level: 5,
                binding_check_bonus: 8,
                max_vestige_level: 3,
                max_simultaneous_vestiges: 1,
                pact_augmentations: 2,
                soul_guardian_immunities: vec!["fear".into()],
                bound_vestiges: vec![BoundVestigeSnapshot {
                    vestige_id: "Amon".into(),
                    name: "Amon, <Void>".into(),
                    level: 1,
                    binding_dc: 20,
                    binding_check: 22,
                    pact_quality: PactQuality::Good,
                    sign_shown: false,
                    sign: "Ram horns".into(),
                    influence: String::new(),
                    granted_abilities: vec!["Fire Breath".into(), "Ram Attack".into()],
                    ability_cooldowns: BTreeMap::new(),
                }],
            }),
            shadow_magic: Some(ShadowMagicSnapshot {
                effective_shadowcaster_level: 7,
                casting_ability: "INT".into(),
                save_dc_ability: "CHA".into(),
                save_dc_base: 13,
                max_mystery_level: 4,
                max_mystery_grade: MysteryGrade::Initiate,
                fundamentals_known_limit: 4,
                mysteries_known_limit: 7,
                fundamentals_at_will: false,
                casting_classes: vec!["Shadowcaster".into()],
                uses_per_mystery_by_grade: BTreeMap::from([
                    (MysteryGrade::Fundamental, 3),
                    (MysteryGrade::Apprentice, 2),
                    (MysteryGrade::Initiate, 1),
                ]),
                cast_mode_by_grade: BTreeMap::from([
                    (MysteryGrade::Fundamental, "supernatural".into()),
                    (MysteryGrade::Apprentice, "spell_like".into()),
                    (MysteryGrade::Initiate, "arcane_spell".into()),
                ]),
                mysteries_cast_today: BTreeMap::from([("Steel Shadows".into(), 1)]),
                mystery_uses_remaining: BTreeMap::from([("Steel Shadows".into(), 1)]),
            }),
            truenaming: Some(TruenamingSnapshot {
                effective_truenamer_level: 5,
                truespeak_bonus: 14,
                save_dc_ability: "CHA".into(),
                save_dc_base: 12,
                evolving_mind_known_limit: 5,
                crafted_tool_known_limit: 1,
                perfected_map_known_limit: 0,
                max_level_by_lexicon: BTreeMap::from([
                    (UtteranceLexicon::EvolvingMind, 2),
                    (UtteranceLexicon::CraftedTool, 1),
                    (UtteranceLexicon::PerfectedMap, 0),
                ]),
                law_of_resistance: true,
                law_of_sequence: true,
                utterances_spoken_today: BTreeMap::from([("Universal Aptitude".into(), 2)]),
                law_of_resistance_modifiers: BTreeMap::from([("Universal Aptitude".into(), 4)]),
            }),
            martial_adept: Some(MartialAdeptSnapshot {
                tracks: vec![MartialTrackSnapshot {
                    class_id: "Warblade".into(),
                    initiator_level: 5,
                    max_maneuver_level: 3,
                    disciplines: vec!["Diamond Mind".into(), "Iron Heart".into()],
                    maneuvers_known_limit: 6,
                    maneuvers_readied_limit: 4,
                    stances_known_limit: 2,
                    granted_maneuvers: 0,
                    known_maneuvers: vec![],
                    known_stances: vec![],
                }],
                disciplines: vec!["Diamond Mind".into(), "Iron Heart".into()],
                highest_initiator_level: 5,
                max_maneuver_level: 3,
                total_readied_limit: 4,
                readied_maneuvers: vec!["Steel Wind".into(), "Wall of Blades".into()],
                expended_maneuvers: vec!["Steel Wind".into()],
                available_maneuvers: vec!["Wall of Blades".into()],
                active_stance: Some("Punishing Stance".into()),
            }),
            incarnum: Some(IncarnumSnapshot {
                meldshaper_level: 4,
                essentia_pool: 3,
                invested_essentia_total: 2,
                uninvested_essentia: 1,
                max_soulmelds: 4,
                max_chakra_binds: 1,
                unlocked_chakras: vec!["Totem".into()],
                base_essentia_capacity: 1,
                soulmeld_capacity_bonus: 0,
                totem_capacity_bonus: 1,
                meldshaping_classes: vec!["Totemist".into()],
                receptacle_capacities: BTreeMap::from([("Blink Shirt".into(), 2)]),
                shaped_soulmelds: vec!["Blink Shirt".into()],
                chakra_binds: BTreeMap::from([("Totem".into(), "Blink Shirt".into())]),
                invested_essentia: BTreeMap::from([("Blink Shirt".into(), 2)]),
            }),
            ..Default::default()
        };

        let text = render_text(&rich);
        let md = render_markdown(&rich);
        let html = render_html(&rich);

        for needle in [
            "Pact Binding",
            "Fire Breath",
            "Shadow Magic",
            "Steel Shadows",
            "Truenaming",
            "Universal Aptitude",
            "+4 DC",
            "Martial Adepts",
            "Punishing Stance",
            "Steel Wind",
            "Incarnum",
            "Blink Shirt",
        ] {
            assert!(text.contains(needle), "text missing `{needle}`:\n{text}");
            assert!(md.contains(needle), "markdown missing `{needle}`:\n{md}");
            assert!(html.contains(needle), "html missing `{needle}`:\n{html}");
        }
        assert!(html.contains("Amon, &lt;Void&gt;"));
        assert!(!html.contains("Amon, <Void>"));

        let rich_json: serde_json::Value =
            serde_json::from_str(&render_json(&rich).unwrap()).unwrap();
        assert_eq!(rich_json["pact_binding"]["effective_binder_level"], 5);
        assert_eq!(rich_json["shadow_magic"]["effective_shadowcaster_level"], 7);
        assert_eq!(rich_json["truenaming"]["truespeak_bonus"], 14);
        assert_eq!(
            rich_json["martial_adept"]["active_stance"],
            "Punishing Stance"
        );
        assert_eq!(rich_json["incarnum"]["essentia_pool"], 3);

        let mut invalid = rich;
        invalid.diagnostics.push("test diagnostic".into());
        let invalid_json: serde_json::Value =
            serde_json::from_str(&render_json(&invalid).unwrap()).unwrap();
        for key in [
            "pact_binding",
            "shadow_magic",
            "truenaming",
            "martial_adept",
            "incarnum",
        ] {
            assert!(
                invalid_json[key].is_null(),
                "unavailable JSON leaked `{key}`"
            );
        }
        assert!(!render_html(&invalid).contains("Blink Shirt"));
    }
}
