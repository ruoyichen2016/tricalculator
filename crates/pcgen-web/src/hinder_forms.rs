//! Dragon #344 Hinder declarations and ordinary affected-actor movement.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Scout") == 0 && d.class_play.martial_stealth.hinder_effects.is_empty() {
        return;
    }
    out.push_str("<details><summary>Hinder (Dragon 344): Skirmish ambush</summary><p>Dragon #344 pp.102–103. Requires Improved Initiative and Skirmish +2d6. Declare before the attack and sacrifice one qualified Skirmish die while retaining at least one. A hit reduces base land speed by the chosen amount, up to ten feet, for one minute. Separate hits stack to a five-foot floor and expire independently. Other movement modes are unaffected.</p>");
    begin(out, id, d.class_play.revision, "hinder_land_profile");
    input(out, "Registered target actor ID", "target", "", "text");
    input(
        out,
        "Actual unhindered base land speed, in feet",
        "base_land_speed",
        "30",
        "number",
    );
    input(
        out,
        "Actual form and base land speed source",
        "source",
        "",
        "text",
    );
    out.push_str("<button>Record target land-speed baseline</button></form>");
    for (target, profile) in &d.class_play.martial_stealth.hinder_land_profiles {
        out.push_str(&format!(
            "<p>{}: unhindered base land speed {} feet, recorded at second {}. {}</p>",
            escape(target),
            profile.base_land_speed,
            profile.seconds,
            escape(&profile.source)
        ));
    }
    begin(out, id, d.class_play.revision, "hinder_queue");
    input(
        out,
        "Target of the queued Skirmish attack",
        "target",
        "",
        "text",
    );
    input(
        out,
        "Chosen reduction, 1 through 10 feet",
        "reduction_feet",
        "10",
        "number",
    );
    input(out, "Actual declaration source", "source", "", "text");
    checked(
        out,
        "Hinder was declared before this attack roll",
        "declared_before_attack_roll",
        false,
    );
    out.push_str("<p>Queue actual Skirmish first. Hinder specifically spends Skirmish. Combining it with Eldritch Erosion paid from the same pool requires four dice: two for Erosion, one for Hinder and one retained.</p><button>Declare Hinder on the next native melee attack</button></form>");
    if let Some(pending) = &d.class_play.martial_stealth.hinder_attack {
        out.push_str(&format!(
            "<p>Pending target {}, reduction {} feet, declared at {}. {}</p>",
            escape(&pending.target),
            pending.reduction_feet,
            pending.declared,
            escape(&pending.source)
        ));
        begin(out, id, d.class_play.revision, "hinder_clear");
        out.push_str("<button>Clear unused Hinder declaration</button></form>");
    }
    for effect in &d.class_play.martial_stealth.hinder_effects {
        out.push_str(&format!("<p>{}: {}-foot reduction, paid Skirmish die {}, started {}, expires {}, currently active {}. {}</p>",escape(&effect.target),effect.reduction_feet,effect.forgone_die,effect.started,effect.expires,effect.started<=d.class_play.scene.encounter.seconds && effect.expires>d.class_play.scene.encounter.seconds,escape(&effect.source)));
    }
    begin(out, id, d.class_play.revision, "hinder_land_move");
    for (label, key, default, kind) in [
        ("Registered external moving actor ID", "target", "", "text"),
        ("Unique actual move-action event ID", "event", "", "text"),
        ("Destination grid x", "x", "0", "number"),
        ("Destination grid y", "y", "0", "number"),
        (
            "Actual complete route length in feet",
            "path_feet",
            "5",
            "number",
        ),
        (
            "Actual move action, route, speed conditions and reactions source",
            "source",
            "",
            "text",
        ),
    ] {
        input(out, label, key, default, kind);
    }
    checked(
        out,
        "This external actor has the actual move action available",
        "move_action_available",
        false,
    );
    checked(
        out,
        "This is ordinary unobstructed land movement without armor/load or other speed changes",
        "ordinary_land_conditions",
        false,
    );
    checked(
        out,
        "All required opportunities and reactions are absent or resolved",
        "opportunities_resolved",
        false,
    );
    out.push_str("<p>The route is bounded by the actor's Hinder-adjusted land speed and changes its actual position. The external actor's action availability is sourced; this does not spend self's action or implement a full external turn. Self uses its existing native movement consumers.</p><button>Move actor within current land-speed budget</button></form>");
    for (event, movement) in &d.class_play.martial_stealth.hinder_moves {
        out.push_str(&format!("<p>{}: {} moved {} feet from {:?} to {:?}; speed {}/{} feet after Hinder, second {}. {}</p>",escape(event),escape(&movement.target),movement.path_feet,movement.from,movement.to,movement.effective_land_speed,movement.base_land_speed,movement.seconds,escape(&movement.source)));
    }
    out.push_str("</details>");
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "hinder_land_profile" => engine.record_hinder_land_profile(
            d,
            value(f, "target")?,
            number(f, "base_land_speed")?,
            value(f, "source")?,
        ),
        "hinder_queue" => engine.queue_hinder_attack(
            d,
            value(f, "target")?,
            pcgen_core::ambush::AmbushPrecisionPool::Skirmish,
            number(f, "reduction_feet")?,
            value(f, "source")?,
            f.contains_key("declared_before_attack_roll"),
        ),
        "hinder_clear" => engine.clear_hinder_attack(d),
        "hinder_land_move" => engine.move_hindered_actor(
            d,
            &pcgen_core::ambush_hinder::HinderLandMoveRequest {
                target: value(f, "target")?.into(),
                event: value(f, "event")?.into(),
                x: value(f, "x")?
                    .parse()
                    .map_err(|_| "Invalid destination x")?,
                y: value(f, "y")?
                    .parse()
                    .map_err(|_| "Invalid destination y")?,
                path_feet: number(f, "path_feet")?,
                move_action_available: f.contains_key("move_action_available"),
                ordinary_land_conditions: f.contains_key("ordinary_land_conditions"),
                opportunities_resolved: f.contains_key("opportunities_resolved"),
                source: value(f, "source")?.into(),
            },
        ),
        _ => Err("Unknown Hinder action".into()),
    }
}
