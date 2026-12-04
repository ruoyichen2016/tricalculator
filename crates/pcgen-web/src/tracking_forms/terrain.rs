//! Terrain, tactical encounter forms, hiding, undergrowth, and Woodland Stride execution.
use super::ops::{hide_context, non_empty_field, parse_woodland_steps};
use crate::forms::{begin, checked, input, number, value};
use crate::ui::escape;
use pcgen_core::class_play::ClassPlay;
use pcgen_core::tracking::{UndergrowthPassage, WoodlandTrailChoice};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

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
    out.push_str("<details><summary>Hiding and woodland passage</summary>");
    begin(out, id, d.class_play.revision, "hide_eligibility");
    for (label, name) in [
        ("Natural terrain", "natural"),
        ("Cover or concealment", "cover"),
        ("Observed", "observed"),
        ("Successful diversion", "diversion"),
        ("Hiding place reachable", "reachable"),
    ] {
        checked(out, label, name, false);
    }
    out.push_str("<button>Determine Hide eligibility</button></form>");
    begin(out, id, d.class_play.revision, "hide_opposed");
    for (label, name) in [
        ("Natural terrain", "natural"),
        ("Cover or concealment", "cover"),
        ("Observed", "observed"),
        ("Successful diversion", "diversion"),
        ("Hiding place reachable", "reachable"),
    ] {
        checked(out, label, name, false);
    }
    out.push_str("<p>This opposed entry covers same-plane visual observation. Blind, unconscious or dead observers cannot make visual Spot checks; nonvisual and cross-plane senses need separate resolution.</p>");
    input(out, "Observer actor ID", "observer", "", "text");
    input(out, "Hide d20", "hide_die", "", "number");
    input(out, "Observer Spot d20", "spot_die", "", "number");
    input(out,"Observer Spot baseline including distance/senses; exclude native Wisdom changes, negative levels, fear, sickened, dazzled, fascinated and curses","spot_bonus","0","number");
    out.push_str("<label>Hide movement modifier<select name=movement_penalty><option value=0>Up to half speed: 0</option><option value=-5>Above half, below normal speed: -5</option><option value=-20>Attacking, running or charging: -20</option></select></label><button>Resolve one observer's Hide check</button></form>");
    begin(out, id, d.class_play.revision, "undergrowth");
    checked(out, "Undergrowth", "undergrowth", true);
    checked(
        out,
        "Magically manipulated to impede movement",
        "magical",
        false,
    );
    input(
        out,
        "Normal movement cost multiplier",
        "cost",
        "2",
        "number",
    );
    input(out, "Damage from this undergrowth", "damage", "0", "number");
    out.push_str("<button>Resolve woodland passage</button></form>");
    out.push_str("<p>Actual Woodland Stride move: use one tracked move action along adjacent grid squares. Confirm all other terrain, occupants and interruptions separately. This route grants no charge, run or five-foot step.</p>");
    for (event, movement) in &d.class_play.martial_stealth.woodland_stride_moves {
        out.push_str(&format!(
            "<p>{}: turn {}, cost {} feet, {} route squares; source {}.</p>",
            escape(event),
            movement.own_turn,
            movement.movement_cost,
            movement.steps.len(),
            escape(&movement.source)
        ));
        if let Some(trail) = &movement.trail {
            out.push_str(&format!("<p>Original trail {:?}, size {:?}; natural surroundings {}, deliberate trail {}, Druid {}, Scout {}.</p>",trail.presence,trail.size,trail.choice.natural_surroundings,trail.choice.deliberately_leave_trail,trail.druid_level,trail.scout_level));
        }
    }
    begin(out, id, d.class_play.revision, "woodland_stride_move");
    input(
        out,
        "Unique actual move event",
        "woodland_event",
        "",
        "text",
    );
    input(
        out,
        "Actual route and terrain source",
        "woodland_source",
        "",
        "text",
    );
    out.push_str("<label>Adjacent grid route (JSON coordinates)<textarea name=woodland_steps rows=3>[[1,0]]</textarea></label>");
    checked(
        out,
        "This entire route is in natural surroundings",
        "woodland_natural",
        false,
    );
    checked(
        out,
        "Deliberately leave a physical trail when Trackless Step would apply",
        "woodland_leave_trail",
        false,
    );
    checked(
        out,
        "Conceal an actual physical trail: half speed, +5 tracking DC",
        "woodland_conceal_trail",
        false,
    );
    input(
        out,
        "Actual external Pass Without Trace source, if any",
        "woodland_trace_source",
        "",
        "text",
    );
    checked(
        out,
        "Vegetation magically impedes movement (Woodland Stride will not waive it)",
        "woodland_magical",
        false,
    );
    checked(out,"Actual undergrowth route, other obstacles/terrain, occupied spaces and opportunities resolved","woodland_route_resolved",false);
    out.push_str("<button>Execute Woodland Stride move</button></form></details>");
}

pub(super) fn execute_hide_opposed(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let ctx = hide_context(f);
    e.resolve_hide_opposed(
        d,
        value(f, "observer")?,
        &ctx,
        number(f, "hide_die")?,
        number(f, "spot_die")?,
        value(f, "spot_bonus")?
            .parse()
            .map_err(|_| "Invalid observer Spot modifier")?,
        value(f, "movement_penalty")?
            .parse()
            .map_err(|_| "Invalid Hide movement penalty")?,
    )
}

pub(super) fn execute_hide_eligibility(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    state: ClassPlay,
) -> Result<PlayResult, String> {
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
        success: r.allowed,
        facts,
    })
}

pub(super) fn execute_woodland_stride_move(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let steps = parse_woodland_steps(f)?;
    let trail = WoodlandTrailChoice {
        conceal_trail: Some(f.contains_key("woodland_conceal_trail")),
        natural_surroundings: f.contains_key("woodland_natural"),
        deliberately_leave_trail: f.contains_key("woodland_leave_trail"),
        pass_without_trace_source: non_empty_field(f, "woodland_trace_source").map(str::to_owned),
    };
    e.traverse_woodland_stride_with_trail(
        d,
        value(f, "woodland_event")?,
        &steps,
        &UndergrowthPassage {
            undergrowth: true,
            magically_impedes_movement: f.contains_key("woodland_magical"),
            ordinary_movement_cost: 2,
            ordinary_damage: 0,
            ordinary_impairments: Vec::new(),
        },
        f.contains_key("woodland_route_resolved"),
        value(f, "woodland_source")?,
        Some(&trail),
    )
}

pub(super) fn execute_undergrowth(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    state: ClassPlay,
) -> Result<PlayResult, String> {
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
        success: true,
        facts: vec![format!(
            "Woodland stride applies: {}; movement cost multiplier {}; undergrowth damage {}. Apply movement and damage to the journey separately.",
            r.woodland_stride, r.movement_cost, r.damage
        )],
    })
}
