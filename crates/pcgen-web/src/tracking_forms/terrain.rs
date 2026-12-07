//! Terrain, tactical encounter forms, hiding, undergrowth, and Woodland Stride execution.
use super::ops::{hide_context, non_empty_field, parse_woodland_steps};
use crate::form_spec::{FieldBuilder, FieldDef as F, FieldSpec, FormCtx, FormSpec, StatusList};
use crate::forms::{number, value, FormError, FormResult};
use pcgen_core::class_play::ClassPlay;
use pcgen_core::tracking::{UndergrowthPassage, WoodlandTrailChoice};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const HIDE_CONTEXT_CHECKS: &[F<'static>] = &[
    F::Check("Natural terrain", "natural"),
    F::Check("Cover or concealment", "cover"),
    F::Check("Observed", "observed"),
    F::Check("Successful diversion", "diversion"),
    F::Check("Hiding place reachable", "reachable"),
];
const HIDE_MOVEMENT_PENALTIES: &[(&str, &str)] = &[
    ("0", "Up to half speed: 0"),
    ("-5", "Above half, below normal speed: -5"),
    ("-20", "Attacking, running or charging: -20"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    super::combat_actions::render_flanking(out, id, d);
    super::martial_and_stealth::render_swashbuckler(out, id, d);
    super::combat_actions::render_melee_modes(out, id, d);
    super::magic_and_afflictions::render_spells_and_sr(out, id, d);
    super::companions::render_encounter_familiar(out, id, d);
    super::combat_actions::render_confusion_and_brimstone(out, id, d);
    super::warlock::render(out, id, d);
    super::combat_actions::render_reactive_actions(out, id, d);
    super::spellthief::render_core(out, id, d);
    super::martial_and_stealth::render_rogue(out, id, d);
    super::magic_and_afflictions::render_casting_checks(out, id, d);
    super::magic_and_afflictions::render_poison_exposures(out, id, d);
    super::martial_and_stealth::render_ninja(out, id, d);
    super::martial_and_stealth::render_scout(out, id, d, engine);
    render_hiding_and_woodland(out, id, d);
}

fn render_hiding_and_woodland(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details("Hiding and woodland passage", |ui| {
        ui.form_defs(
            "hide_eligibility",
            "Determine Hide eligibility",
            HIDE_CONTEXT_CHECKS,
        );
        ui.form(
            FormSpec::new("hide_opposed", "Resolve one observer's Hide check")
                .defs(HIDE_CONTEXT_CHECKS)
                .defs(&[
                    F::Note(
                        "This opposed entry covers same-plane visual observation. Blind, unconscious or dead observers cannot make visual Spot checks; nonvisual and cross-plane senses need separate resolution.",
                    ),
                    F::Text("Observer actor ID", "observer"),
                    F::Num("Hide d20", "hide_die"),
                    F::Num("Observer Spot d20", "spot_die"),
                    F::NumVal(
                        "Observer Spot baseline including distance/senses; exclude native Wisdom changes, negative levels, fear, sickened, dazzled, fascinated and curses",
                        "spot_bonus",
                        "0",
                    ),
                    F::Sel(
                        "Hide movement modifier",
                        "movement_penalty",
                        HIDE_MOVEMENT_PENALTIES,
                    ),
                ]),
        );
        ui.form_defs(
            "undergrowth",
            "Resolve woodland passage",
            &[
                F::CheckVal("Undergrowth", "undergrowth", true),
                F::Check("Magically manipulated to impede movement", "magical"),
                F::NumVal("Normal movement cost multiplier", "cost", "2"),
                F::NumVal("Damage from this undergrowth", "damage", "0"),
            ],
        );
        ui.p(
            "Actual Woodland Stride move: use one tracked move action along adjacent grid squares. Confirm all other terrain, occupants and interruptions separately. This route grants no charge, run or five-foot step.",
        );
        let mut moves = StatusList::new();
        for (event, movement) in &d.class_play.martial_stealth.woodland_stride_moves {
            moves.push_item(format!(
                "{event}: turn {}, cost {} feet, {} route squares; source {}.",
                movement.own_turn,
                movement.movement_cost,
                movement.steps.len(),
                movement.source
            ));
            if let Some(trail) = &movement.trail {
                moves.push_item(format!(
                    "Original trail {:?}, size {:?}; natural surroundings {}, deliberate trail {}, Druid {}, Scout {}.",
                    trail.presence,
                    trail.size,
                    trail.choice.natural_surroundings,
                    trail.choice.deliberately_leave_trail,
                    trail.druid_level,
                    trail.scout_level
                ));
            }
        }
        moves.render_paragraphs(ui.out);
        ui.form(
            FormSpec::new("woodland_stride_move", "Execute Woodland Stride move")
                .defs(&[
                    F::Text("Unique actual move event", "woodland_event"),
                    F::Text("Actual route and terrain source", "woodland_source"),
                ])
                .field(FieldSpec::Textarea {
                    label: "Adjacent grid route (JSON coordinates)".into(),
                    name: "woodland_steps".into(),
                    value: "[[1,0]]".into(),
                    rows: Some(3),
                })
                .defs(&[
                    F::Check(
                        "This entire route is in natural surroundings",
                        "woodland_natural",
                    ),
                    F::Check(
                        "Deliberately leave a physical trail when Trackless Step would apply",
                        "woodland_leave_trail",
                    ),
                    F::Check(
                        "Conceal an actual physical trail: half speed, +5 tracking DC",
                        "woodland_conceal_trail",
                    ),
                    F::Text(
                        "Actual external Pass Without Trace source, if any",
                        "woodland_trace_source",
                    ),
                    F::Check(
                        "Vegetation magically impedes movement (Woodland Stride will not waive it)",
                        "woodland_magical",
                    ),
                    F::Check(
                        "Actual undergrowth route, other obstacles/terrain, occupied spaces and opportunities resolved",
                        "woodland_route_resolved",
                    ),
                ]),
        );
    });
}

pub(super) fn execute_hide_opposed(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let ctx = hide_context(f);
    Ok(e.resolve_hide_opposed(
        d,
        pcgen_engine::tracking::HideOpposedRequest {
            observer: value(f, "observer")?,
            context: &ctx,
            hide_die: number(f, "hide_die")?,
            spot_die: number(f, "spot_die")?,
            spot_bonus: value(f, "spot_bonus")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid observer Spot modifier"))?,
            movement_penalty: value(f, "movement_penalty")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid Hide movement penalty"))?,
        },
    )?)
}

pub(super) fn execute_hide_eligibility(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    state: ClassPlay,
) -> FormResult<PlayResult> {
    let ctx = hide_context(f);
    let r = e.hide_eligibility(d, &ctx)?;
    let mut facts = vec![format!(
        "Hide permitted: {}; diversion modifier {:+}. Resolve Hide against Spot separately.",
        r.allowed, r.diversion_penalty
    )];
    if let Some(reason) = r.reason {
        facts.push(reason);
    }
    Ok(PlayResult {
        state,
        ledger: None,
        success: r.allowed,
        facts,
    })
}

pub(super) fn execute_woodland_stride_move(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let steps = parse_woodland_steps(f)?;
    let trail = WoodlandTrailChoice {
        conceal_trail: Some(f.contains_key("woodland_conceal_trail")),
        natural_surroundings: f.contains_key("woodland_natural"),
        deliberately_leave_trail: f.contains_key("woodland_leave_trail"),
        pass_without_trace_source: non_empty_field(f, "woodland_trace_source").map(str::to_owned),
    };
    let terrain = UndergrowthPassage {
        undergrowth: true,
        magically_impedes_movement: f.contains_key("woodland_magical"),
        ordinary_movement_cost: 2,
        ordinary_damage: 0,
        ordinary_impairments: Vec::new(),
    };
    Ok(e.traverse_woodland_stride_with_trail(
        d,
        pcgen_engine::tracking::WoodlandStrideRequest {
            event: value(f, "woodland_event")?,
            steps: &steps,
            terrain: &terrain,
            route_and_interruptions_resolved: f.contains_key("woodland_route_resolved"),
            source: value(f, "woodland_source")?,
            trail: Some(&trail),
        },
    )?)
}

pub(super) fn execute_undergrowth(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    state: ClassPlay,
) -> FormResult<PlayResult> {
    let r = e.resolve_undergrowth(
        d,
        &UndergrowthPassage {
            undergrowth: f.contains_key("undergrowth"),
            magically_impedes_movement: f.contains_key("magical"),
            ordinary_movement_cost: number(f, "cost")?,
            ordinary_damage: number(f, "damage")?,
            ordinary_impairments: Vec::new(),
        },
    )?;
    Ok(PlayResult {
        state,
        ledger: None,
        success: true,
        facts: vec![format!(
            "Woodland stride applies: {}; movement cost multiplier {}; undergrowth damage {}. Apply movement and damage to the journey separately.",
            r.woodland_stride, r.movement_cost, r.damage
        )],
    })
}
