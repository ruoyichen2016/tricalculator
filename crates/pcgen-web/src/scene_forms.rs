//! Scene facts entered through static forms; legality is computed by the engine.
use super::{
    form_spec::{FieldBuilder, FormCtx, FormSpec, SelectOption, TableSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::class_play::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const BODY_OPTIONS: &[&str] = &[
    "living",
    "living_construct",
    "construct",
    "undead",
    "object",
];

const CREATURE_TYPES: &[&str] = &[
    "aberration",
    "animal",
    "construct",
    "dragon",
    "elemental",
    "fey",
    "giant",
    "humanoid",
    "magical_beast",
    "monstrous_humanoid",
    "ooze",
    "outsider",
    "plant",
    "undead",
    "vermin",
    "object",
];

const PATH_OPTIONS: &[&str] = &["clear", "obscured", "solid", "transparent_solid"];

fn spaced_options(options: &[&str], current: &str) -> Vec<SelectOption> {
    options
        .iter()
        .map(|&v| SelectOption::new(v, v.replace('_', " ")).selected(v == current))
        .collect()
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.section(
        "scene",
        "Scene & recipients",
        "Use actor ID self for the caster. Positions are five-foot squares on a flat grid; every second diagonal costs ten feet. Footprint is the side length in squares. Path describes the environment from the caster, not a legality verdict. Update it after movement. Saves and spell resistance resolve separately.",
        |ui| {
            render_actor_table(ui, d);
            render_actor_forms(ui, d);
        },
    );
}

fn render_actor_table(ui: &mut FormCtx, d: &CharacterDraft) {
    let Some(caster) = d.class_play.scene.actors.get("self") else {
        return;
    };
    let mut table = TableSpec::new(["Actor", "Type", "Distance", "Path", "Tapestry"]);
    for (key, a) in &d.class_play.scene.actors {
        let connected = key == "self"
            || d.class_play
                .scene
                .resources
                .tapestry
                .as_ref()
                .is_some_and(|t| t.members.contains(key));
        table = table.row([
            key.clone(),
            a.creature_type.clone(),
            format!("{} ft", pcgen_engine::targeting::distance(caster, a)),
            format!("{:?}", a.path),
            String::from(if connected {
                "Connected"
            } else {
                "Not connected"
            }),
        ]);
    }
    table.render(ui.out);
}

fn render_actor_forms(ui: &mut FormCtx, d: &CharacterDraft) {
    let blank = SceneActor {
        body: TargetBody::Living,
        creature_type: "humanoid".into(),
        dead: false,
        allied: true,
        willing: true,
        unconscious: false,
        x: 0,
        y: 0,
        space: 1,
        touch_reach_feet: 5,
        path: TargetPath::Clear,
    };
    let enum_text = |v: Result<serde_json::Value, _>| {
        v.ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default()
    };
    for (key, a) in d
        .class_play
        .scene
        .actors
        .iter()
        .map(|(k, v)| (k.as_str(), v))
        .chain(std::iter::once((
            if d.class_play.scene.actors.contains_key("self") {
                ""
            } else {
                "self"
            },
            &blank,
        )))
    {
        let summary = if key.is_empty() { "Add actor" } else { key };
        let body = enum_text(serde_json::to_value(a.body));
        let path = enum_text(serde_json::to_value(a.path));
        ui.details_form(
            summary,
            "",
            FormSpec::new("scene_actor", "Save scene actor")
                .text("Actor ID", "actor", key)
                .select("Body", "body", spaced_options(BODY_OPTIONS, &body))
                .select(
                    "Creature type",
                    "creature_type",
                    spaced_options(CREATURE_TYPES, &a.creature_type),
                )
                .number("X (squares)", "x", a.x.to_string())
                .number("Y (squares)", "y", a.y.to_string())
                .number("Footprint (squares)", "space", a.space.to_string())
                .number(
                    "Touch reach (feet)",
                    "reach",
                    a.touch_reach_feet.to_string(),
                )
                .select(
                    "Path from caster",
                    "path",
                    spaced_options(PATH_OPTIONS, &path),
                )
                .checked("Allied", "allied", a.allied)
                .checked("Willing", "willing", a.willing)
                .checked("Unconscious", "unconscious", a.unconscious)
                .checked("Dead", "dead", a.dead),
        );
    }
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    Ok(engine.save_scene_actor(
        d,
        value(f, "actor")?,
        SceneActor {
            body: serde_json::from_value(serde_json::Value::String(value(f, "body")?.into()))
                .map_err(|_| FormError::invalid_field("Unknown body"))?,
            creature_type: value(f, "creature_type")?.into(),
            path: serde_json::from_value(serde_json::Value::String(value(f, "path")?.into()))
                .map_err(|_| FormError::invalid_field("Unknown path"))?,
            x: value(f, "x")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid X coordinate"))?,
            y: value(f, "y")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid Y coordinate"))?,
            space: number(f, "space")?,
            touch_reach_feet: number(f, "reach")?,
            dead: f.contains_key("dead"),
            allied: f.contains_key("allied"),
            willing: f.contains_key("willing"),
            unconscious: f.contains_key("unconscious"),
        },
    )?)
}
