//! Age transition, physical tracking, and trail presence forms and execution.
use super::ops::{choice, non_empty_field};
use crate::forms::{begin, checked, input, number, value};
use crate::ui::escape;
use pcgen_core::class_play::ClassPlay;
use pcgen_core::tracking::{TrackingRequest, TrailConditions};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render_age_and_tracking(out: &mut String, id: &str, d: &CharacterDraft) {
    render_age_transition(out, id, d);
    render_tracking(out, id, d);
}

fn render_age_transition(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Age transition</summary><p>Use only for new age transitions. Existing age adjustments already included in base scores must not be entered again. Timeless Body preserves earlier penalties and does not extend maximum lifespan.</p>");
    begin(out, id, d.class_play.revision, "age_transition");
    out.push_str("<label>Next age stage<select name=age_stage><option>middle</option><option>old</option><option>venerable</option></select></label>");
    checked(out, "Magical aging", "magical_aging", false);
    out.push_str("<button>Apply age transition</button></form></details>");
}

fn render_tracking(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Tracking</summary><p>Resolve finding tracks or following one mile. Recheck when conditions change. Travel time and retry search time are accounted for separately.</p>");
    begin(out, id, d.class_play.revision, "tracking");
    out.push_str("<label>Tracked creature (optional)<select name=tracked_target><option value=''>Unspecified</option>");
    for target in d.class_play.scene.actors.keys() {
        let escaped = escape(target);
        out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
    }
    out.push_str("</select></label>");

    for (name, label, options) in [
        ("surface", "Surface", "very_soft,soft,firm,hard"),
        (
            "largest_size",
            "Largest tracked creature",
            "fine,diminutive,tiny,small,medium,large,huge,gargantuan,colossal",
        ),
        ("pace", "Following speed", "half,normal,double"),
        (
            "presence",
            "Trail presence",
            "present,trackless_step,pass_without_trace",
        ),
    ] {
        out.push_str(&format!("<label>{label}<select name={name}>"));
        for option in options.split(',') {
            out.push_str(&format!("<option>{option}</option>"));
        }
        out.push_str("</select></label>");
    }
    out.push_str("<p>This entry reads visual physical tracks. Blindness cannot be bypassed with a Survival total; scent or other nonvisual tracking requires a separately sourced resolver.</p>");
    for (trail, attempts) in &d.class_play.martial_stealth.tracking_attempts {
        out.push_str(&format!(
            "<details><summary>Actual tracking history: {}</summary>",
            escape(trail)
        ));
        for attempt in attempts {
            out.push_str(&format!("<p>{}: second {}, total {} vs DC {}, success {}; active retry search completed {} seconds, next requirement {} seconds.</p>",escape(&attempt.event),attempt.seconds,attempt.total,attempt.difficulty,attempt.success,attempt.completed_retry_search_seconds,attempt.retry_search_seconds));
            if let Some(roll) = &attempt.roll {
                out.push_str(&format!("<p>D20 {}, Survival {:+}, favored enemy {:+}, pace {:?} {:+}; original Ranger level {}, Track {}, Swift Tracker {}.</p>",roll.die,roll.survival_bonus,roll.favored_enemy_bonus,roll.pace,roll.pace_penalty,roll.ranger_level,roll.track_granted,roll.swift_tracker_granted));
            }
        }
        out.push_str("</details>");
    }
    input(
        out,
        "Recorded Woodland Stride event (optional; uses original trail presence, size and age)",
        "recorded_woodland_event",
        "",
        "text",
    );
    input(
        out,
        "Actual tracking event (blank calculates only)",
        "tracking_event",
        "",
        "text",
    );
    input(
        out,
        "Stable external trail identity (not needed for a recorded woodland route)",
        "tracking_trail",
        "",
        "text",
    );
    input(
        out,
        "Actual task, travel and completed-search source",
        "tracking_source",
        "",
        "text",
    );
    checked(
        out,
        "Actual finding/following circumstances and uninterrupted work confirmed",
        "tracking_context",
        false,
    );
    checked(
        out,
        "Perform required active retry search now",
        "tracking_retry_search",
        false,
    );
    for (label, name, default) in [
        ("D20", "die", "10"),
        ("Tracked creatures", "creatures", "1"),
        ("Trail age in hours", "age_hours", "0"),
        ("Hours of rain", "rain_hours", "0"),
    ] {
        input(out, label, name, default, "number");
    }
    for (label, name) in [
        ("Follow tracks", "following"),
        ("Indoors", "indoors"),
        ("Fresh snow", "fresh_snow"),
        ("Overcast or moonless night", "moonless_or_overcast_night"),
        ("Moonlight", "moonlight"),
        ("Fog or precipitation", "fog_or_precipitation"),
        ("Party hides trail at half speed", "hidden_trail"),
    ] {
        checked(out, label, name, false);
    }
    out.push_str("<button>Resolve tracking</button></form>");
    begin(out, id, d.class_play.revision, "trail_presence");
    checked(out, "Natural surroundings", "natural", true);
    checked(out, "Deliberately leave a trail", "leave_trail", false);
    checked(
        out,
        "Active pass without trace",
        "pass_without_trace",
        false,
    );
    out.push_str("<button>Determine my trail</button></form></details>");
}

pub(super) fn execute_age_transition(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let stage = serde_json::from_value(serde_json::Value::String(value(f, "age_stage")?.into()))
        .map_err(|_| "Invalid age stage")?;
    e.advance_age_stage(d, stage, f.contains_key("magical_aging"))
}

pub(super) fn execute_trail_presence(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    state: ClassPlay,
) -> Result<PlayResult, String> {
    let presence = e.character_trail_presence(
        d,
        f.contains_key("natural"),
        f.contains_key("leave_trail"),
        f.contains_key("pass_without_trace"),
    )?;
    Ok(PlayResult {
        state,
        success: true,
        facts: vec![format!("Trail presence for this journey: {presence:?}")],
    })
}

pub(super) fn execute_tracking(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    state: ClassPlay,
) -> Result<PlayResult, String> {
    let request = TrackingRequest {
        tracked_enemy: f
            .get("tracked_target")
            .filter(|s| !s.is_empty())
            .map(|target| e.scene_enemy_identity(d, target))
            .transpose()?,
        trail: TrailConditions {
            presence: choice(f, "presence")?,
            surface: choice(f, "surface")?,
            largest_size: choice(f, "largest_size")?,
            creatures: number(f, "creatures")?,
            age_hours: number(f, "age_hours")?,
            rain_hours: number(f, "rain_hours")?,
            fresh_snow: f.contains_key("fresh_snow"),
            moonless_or_overcast_night: f.contains_key("moonless_or_overcast_night"),
            moonlight: f.contains_key("moonlight"),
            fog_or_precipitation: f.contains_key("fog_or_precipitation"),
            hidden_trail: f.contains_key("hidden_trail"),
        },
        pace: choice(f, "pace")?,
        die: number(f, "die")?,
        following: f.contains_key("following"),
        indoors: f.contains_key("indoors"),
    };
    let recorded = non_empty_field(f, "recorded_woodland_event");
    if let Some(event) = non_empty_field(f, "tracking_event") {
        let trail = if let Some(recorded) = recorded {
            format!("woodland:{recorded}")
        } else {
            value(f, "tracking_trail")?.to_owned()
        };
        return e.perform_tracking_attempt(
            d,
            &trail,
            event,
            &request,
            recorded,
            f.contains_key("tracking_context"),
            f.contains_key("tracking_retry_search"),
            value(f, "tracking_source")?,
        );
    }
    let r = if let Some(event) = recorded {
        e.resolve_recorded_woodland_tracking(d, event, &request)?
    } else {
        e.resolve_tracking(d, &request)?
    };
    let mut facts = vec![format!(
        "Tracking total {} (Survival {:+}, pace {:+}), DC {}; success: {}",
        r.total, r.survival_bonus, r.pace_penalty, r.difficulty, r.success
    )];
    facts.push(format!(
        "Included favored-enemy bonus: {:+}",
        r.favored_enemy_bonus
    ));
    if let Some(reason) = r.reason {
        facts.push(reason);
    }
    if !r.success && r.retry_search_seconds > 0 {
        facts.push(format!(
            "Before retrying, search for {} seconds. A suppressed trail remains unavailable.",
            r.retry_search_seconds
        ));
    }
    Ok(PlayResult {
        state,
        success: r.success,
        facts,
    })
}
