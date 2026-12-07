//! Age transition, physical tracking, and trail presence forms and execution.
use super::ops::{choice, non_empty_field};
use crate::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption};
use crate::forms::{number, value};
use pcgen_core::class_play::ClassPlay;
use pcgen_core::tracking::{TrackingRequest, TrailConditions};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const TRACK_SURFACES: &[(&str, &str)] = &[
    ("very_soft", "very_soft"),
    ("soft", "soft"),
    ("firm", "firm"),
    ("hard", "hard"),
];
const TRACK_SIZES: &[(&str, &str)] = &[
    ("fine", "fine"),
    ("diminutive", "diminutive"),
    ("tiny", "tiny"),
    ("small", "small"),
    ("medium", "medium"),
    ("large", "large"),
    ("huge", "huge"),
    ("gargantuan", "gargantuan"),
    ("colossal", "colossal"),
];
const TRACK_PACES: &[(&str, &str)] =
    &[("half", "half"), ("normal", "normal"), ("double", "double")];
const TRAIL_PRESENCES: &[(&str, &str)] = &[
    ("present", "present"),
    ("trackless_step", "trackless_step"),
    ("pass_without_trace", "pass_without_trace"),
];

pub(super) fn render_age_and_tracking(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_age_transition(&mut ui);
    render_tracking(&mut ui, d);
}

fn render_age_transition(ui: &mut FormCtx) {
    ui.details_form(
        "Age transition",
        "Use only for new age transitions. Existing age adjustments already included in base scores must not be entered again. Timeless Body preserves earlier penalties and does not extend maximum lifespan.",
        FormSpec::new("age_transition", "Apply age transition")
            .select_values("Next age stage", "age_stage", ["middle", "old", "venerable"], None)
            .check("Magical aging", "magical_aging"),
    );
}

fn render_tracking(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Tracking",
        "Resolve finding tracks or following one mile. Recheck when conditions change. Travel time and retry search time are accounted for separately.",
        |ui| {
            let tracked_targets = std::iter::once(SelectOption::new("", "Unspecified"))
                .chain(d.class_play.scene.actors.keys().map(SelectOption::same));
            ui.form(
                FormSpec::new("tracking", "Resolve tracking")
                    .select("Tracked creature (optional)", "tracked_target", tracked_targets)
                    .defs(&[
                        F::Sel("Surface", "surface", TRACK_SURFACES),
                        F::Sel("Largest tracked creature", "largest_size", TRACK_SIZES),
                        F::Sel("Following speed", "pace", TRACK_PACES),
                        F::Sel("Trail presence", "presence", TRAIL_PRESENCES),
                        F::Note(
                            "This entry reads visual physical tracks. Blindness cannot be bypassed with a Survival total; scent or other nonvisual tracking requires a separately sourced resolver.",
                        ),
                    ])
                    .for_each(
                        &d.class_play.martial_stealth.tracking_attempts,
                        |f, (trail, attempts)| {
                            f.details(format!("Actual tracking history: {trail}"), |g| {
                                g.for_each(attempts, |g, attempt| {
                                    g.paragraph(format!(
                                        "{}: second {}, total {} vs DC {}, success {}; active retry search completed {} seconds, next requirement {} seconds.",
                                        attempt.event,
                                        attempt.seconds,
                                        attempt.total,
                                        attempt.difficulty,
                                        attempt.success,
                                        attempt.completed_retry_search_seconds,
                                        attempt.retry_search_seconds
                                    ))
                                    .when_some(attempt.roll.as_ref(), |g, roll| {
                                        g.paragraph(format!(
                                            "D20 {}, Survival {:+}, favored enemy {:+}, pace {:?} {:+}; original Ranger level {}, Track {}, Swift Tracker {}.",
                                            roll.die,
                                            roll.survival_bonus,
                                            roll.favored_enemy_bonus,
                                            roll.pace,
                                            roll.pace_penalty,
                                            roll.ranger_level,
                                            roll.track_granted,
                                            roll.swift_tracker_granted
                                        ))
                                    })
                                })
                            })
                        },
                    )
                    .defs(&[
                        F::Text(
                            "Recorded Woodland Stride event (optional; uses original trail presence, size and age)",
                            "recorded_woodland_event",
                        ),
                        F::Text(
                            "Actual tracking event (blank calculates only)",
                            "tracking_event",
                        ),
                        F::Text(
                            "Stable external trail identity (not needed for a recorded woodland route)",
                            "tracking_trail",
                        ),
                        F::Text(
                            "Actual task, travel and completed-search source",
                            "tracking_source",
                        ),
                        F::Check(
                            "Actual finding/following circumstances and uninterrupted work confirmed",
                            "tracking_context",
                        ),
                        F::Check("Perform required active retry search now", "tracking_retry_search"),
                        F::NumVal("D20", "die", "10"),
                        F::NumVal("Tracked creatures", "creatures", "1"),
                        F::NumVal("Trail age in hours", "age_hours", "0"),
                        F::NumVal("Hours of rain", "rain_hours", "0"),
                        F::Check("Follow tracks", "following"),
                        F::Check("Indoors", "indoors"),
                        F::Check("Fresh snow", "fresh_snow"),
                        F::Check("Overcast or moonless night", "moonless_or_overcast_night"),
                        F::Check("Moonlight", "moonlight"),
                        F::Check("Fog or precipitation", "fog_or_precipitation"),
                        F::Check("Party hides trail at half speed", "hidden_trail"),
                    ]),
            );
            ui.form_defs(
                "trail_presence",
                "Determine my trail",
                &[
                    F::CheckVal("Natural surroundings", "natural", true),
                    F::Check("Deliberately leave a trail", "leave_trail"),
                    F::Check("Active pass without trace", "pass_without_trace"),
                ],
            );
        },
    );
}

pub(super) fn execute_age_transition(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let stage = serde_json::from_value(serde_json::Value::String(value(f, "age_stage")?.into()))
        .map_err(|_| "Invalid age stage")?;
    e.advance_age_stage(d, stage, f.contains_key("magical_aging"))
        .map_err(Into::into)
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
        return e
            .perform_tracking_attempt(
                d,
                pcgen_engine::tracking::TrackingAttemptRequest {
                    trail_id: &trail,
                    event,
                    request: &request,
                    recorded_event: recorded,
                    completed_context: f.contains_key("tracking_context"),
                    do_retry_search: f.contains_key("tracking_retry_search"),
                    source: value(f, "tracking_source")?,
                },
            )
            .map_err(Into::into);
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
