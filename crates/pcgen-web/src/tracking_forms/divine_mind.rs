//! Divine Mind patron, fall/grace, basic auras, meditations, and mantle selection forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Divine Mind") > 0 {
        out.push_str("<details><summary>Divine Mind patron</summary>");
        let class_level = d.level_in_class("Divine Mind");
        render_patron_fall_and_powers(out, id, d, class_level);
        render_basic_auras_and_meditations(out, id, d);
        super::divine_mind_mantles::render(out, id, d);
        render_mantle_slots(out, id, d, class_level);
        out.push_str("</details>");
    }
}

fn render_patron_fall_and_powers(out: &mut String, id: &str, d: &CharacterDraft, class_level: u32) {
    if let Some(fall) = &d.class_play.psionics.divine_mind_fall {
        out.push_str(&format!("<p>Ex-Divine Mind since {}: {}. Class powers and advancement are unavailable pending appropriate atonement.</p>",fall.seconds,escape(&fall.source)));
        begin(out, id, d.class_play.revision, "divine_mind_atonement");
        input(
            out,
            "Completed appropriate atonement source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Appropriate atonement was actually completed",
            "actual_completed_atonement",
            false,
        );
        out.push_str("<button>Record completed Divine Mind atonement</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "divine_mind_fall");
        input(
            out,
            "Actual gross violation of the deity's ethics",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "This was an actual gross violation",
            "actual_gross_violation",
            false,
        );
        out.push_str("<button>Record loss of Divine Mind abilities</button></form>");
    }
    if class_level >= 4 {
        begin(out, id, d.class_play.revision, "divine_mind_grace_baseline");
        input(
            out,
            "Divine Grace already included in each registered self save",
            "included",
            "0",
            "number",
        );
        input(
            out,
            "Actual registered complete-save source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "All three entered self saves include this same Divine Grace contribution once",
            "actual_total",
            false,
        );
        out.push_str("<button>Record Divine Grace save provenance</button></form>");
    }
    let (manifester, known, maximum) = pcgen_core::psionics::divine_mind_power_limits(class_level);
    out.push_str(&format!("<p>Base class power points: {}; Wild Talent reserve: 2. Base manifester level: {}; known-power capacity: {}; maximum power level: {}. Wisdom bonus points apply from class level 5 using the reduced manifester level. These capacities do not grant learned powers or represent remaining spendable points.</p>",pcgen_core::base_power_points("Divine Mind",class_level),manifester,known,maximum));
    if let Some(patron) = &d.divine_mind_patron {
        begin(out, id, d.class_play.revision, "divine_mind_power");
        input(
            out,
            "Acquired known-power slot (1–9)",
            "slot",
            "1",
            "number",
        );
        input(
            out,
            "Acquired mantle with a transcribed native power list",
            "mantle",
            "",
            "text",
        );
        input(
            out,
            "Native psionic power ID or exact name",
            "power",
            "",
            "text",
        );
        input(out, "Actual power acquisition source", "source", "", "text");
        out.push_str("<p>Fill acquired slots in order. Each slot uses the maximum power level available at its acquisition level, not the current higher-level maximum. Historical builds require advancement integration.</p><button>Record Divine Mind known power</button></form>");
        for (slot, power) in &d.divine_mind_powers {
            out.push_str(&format!(
                "<p>Power slot {}: {} ({} level {}), acquisition class level {}. {}</p>",
                slot,
                escape(&power.power),
                escape(&power.mantle),
                power.power_level,
                power.acquisition_class_level,
                escape(&power.source)
            ));
        }
        out.push_str(&format!("<p>Patron: {}; deity alignment {}; character alignment at selection {}; character level {}. Source: {}</p>",escape(&patron.deity),escape(&patron.deity_alignment),escape(&patron.character_alignment),patron.character_level,escape(&patron.source)));
    } else {
        begin(out, id, d.class_play.revision, "divine_mind_patron");
        input(out, "Native deity ID or name", "deity", "", "text");
        input(out, "Actual patron selection source", "source", "", "text");
        out.push_str("<p>Neither alignment axis may oppose the deity. This records a patron only; mantles and powers require separate acquisitions.</p><button>Record Divine Mind patron</button></form>");
    }
}

fn render_basic_auras_and_meditations(out: &mut String, id: &str, d: &CharacterDraft) {
    if let Some(state) = &d.class_play.psionics.divine_mind_auras {
        out.push_str(&format!(
            "<p>Basic auras: {:?}; changed at {}; suppressed {}. {}</p>",
            state.active,
            state.seconds,
            d.class_play.psionics.divine_mind_aura_suppression.is_some(),
            escape(&state.source)
        ));
    }
    begin(out, id, d.class_play.revision, "divine_mind_basic_auras");
    checked(
        out,
        "Elements aura (requires Elements mantle; emitter focus enables DR bypass)",
        "elements",
        false,
    );
    checked(
        out,
        "Light and Darkness aura (requires matching mantle)",
        "light_and_darkness",
        false,
    );
    checked(
        out,
        "Corruption and Madness aura (requires matching mantle)",
        "corruption_and_madness",
        false,
    );
    checked(
        out,
        "Destruction aura (requires matching mantle)",
        "destruction",
        false,
    );
    checked(out, "Fate aura (requires matching mantle)", "fate", false);
    checked(
        out,
        "Consumption aura (requires matching mantle)",
        "consumption",
        false,
    );
    for (label, key) in [
        ("Attack aura", "attack"),
        ("Defense aura", "defense"),
        ("Perception aura", "perception"),
        (
            "Conflict aura (requires acquired Conflict mantle)",
            "conflict",
        ),
        ("Time aura (requires acquired Time mantle)", "time"),
        ("Good aura (allied weapons; requires Good mantle)", "good"),
        ("Evil aura (allied weapons; requires Evil mantle)", "evil"),
        ("Magic aura (requires Magic mantle)", "magic"),
        ("Law aura (requires Law mantle)", "law"),
        ("Chaos aura (requires Chaos mantle)", "chaos"),
        (
            "Guardian aura (allies; requires Guardian mantle and native focus)",
            "guardian",
        ),
        ("Knowledge aura (requires Knowledge mantle)", "knowledge"),
        ("Deception aura (requires Deception mantle)", "deception"),
        (
            "Pain and Suffering aura (requires matching mantle)",
            "pain_and_suffering",
        ),
        (
            "Physical Power aura (requires matching mantle)",
            "physical_power",
        ),
        ("Freedom aura (requires Freedom mantle)", "freedom"),
        ("Life aura (allies; requires Life mantle)", "life"),
        (
            "Mental Power aura (requires matching mantle)",
            "mental_power",
        ),
        (
            "Communication aura (requires matching mantle)",
            "communication",
        ),
        ("Death aura (requires Death mantle)", "death"),
        ("The Planes aura (requires matching mantle)", "the_planes"),
        ("Justice aura (requires Justice mantle)", "justice"),
        ("Energy aura (requires Energy mantle)", "energy"),
        (
            "Creation aura (all constructs; requires Creation mantle)",
            "creation",
        ),
        (
            "Natural World aura (all animals, plants and fey; requires matching mantle)",
            "natural_world",
        ),
        ("Repose aura (requires Repose mantle and focus)", "repose"),
        ("Force aura (requires Force mantle)", "force"),
    ] {
        checked(out, label, key, false);
    }
    out.push_str("<label>Actual change method<select name=method><option value=begin_meditation>Begin a native meditation hour</option><option value=meditation>Complete the ongoing native meditation</option><option value=standard>Standard action (level 8)</option><option value=move>Move action (level 14)</option><option value=swift>Swift action (level 18)</option></select></label>");
    out.push_str("<p>Meditation completion uses its recorded start and original aura choices. Re-select those same choices and confirm actual uninterrupted meditation; a manually supplied past timestamp cannot replace a native session.</p>");
    input(
        out,
        "Actual action or uninterrupted meditation source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "Actual uninterrupted meditation or available action and circumstances are confirmed",
        "actual_context",
        false,
    );
    out.push_str("<label>Energy type when Energy aura takes effect<select name=activation_energy><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option></select></label><p>This choice is saved together with activation. Beginning meditation does not activate or change the energy type.</p>");
    out.push_str("<label>Elements subtype when Elements aura takes effect<select name=activation_element><option value=air>Air</option><option value=earth>Earth</option><option value=fire>Fire</option><option value=water>Water</option></select></label><p>This aura alignment is independent of the granted ability's element chosen when gaining focus.</p>");
    out.push_str("<button>Change supported psychic auras</button></form>");
    if let Some(aura) = &d.class_play.psionics.divine_mind_auras {
        if let Some(element) = aura.element {
            out.push_str(&format!("<p>Elements aura alignment: {element:?}. Current emitter focus is required for attack DR bypass. {}</p>",escape(aura.element_source.as_deref().unwrap_or(""))));
        }
    }
    begin(out, id, d.class_play.revision, "divine_mind_energy");
    out.push_str("<label>Energy type at aura activation<select name=energy_type><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option></select></label>");
    input(out, "Actual energy choice source", "source", "", "text");
    checked(
        out,
        "This choice occurs at the current Energy aura's activation",
        "actual_activation",
        false,
    );
    out.push_str("<p>Select once at the activation second. A new type requires another legal aura activation.</p><button>Select Energy aura type</button></form>");
    if let Some(aura) = &d.class_play.psionics.divine_mind_auras {
        if let Some(energy) = aura.energy {
            out.push_str(&format!(
                "<p>Energy aura choice: {:?}. {}</p>",
                energy,
                escape(
                    aura.energy_source
                        .as_deref()
                        .unwrap_or("Legacy choice without source")
                )
            ));
        }
    }
    for session in &d.class_play.psionics.divine_mind_aura_meditations {
        // Session history is separate from continuous recipient exposure.
        out.push_str(&format!(
            "<p>Aura meditation {:?}: started {}, ready {}, completed {:?}; {}. Source: {}</p>",
            session.auras,
            session.started,
            session.ready,
            session.completed,
            session
                .interrupted
                .as_ref()
                .map(|(seconds, source)| format!("Interrupted at {seconds}: {}", escape(source)))
                .unwrap_or_else(|| "Not interrupted".into()),
            escape(&session.source)
        ));
    }
    if d.class_play
        .psionics
        .divine_mind_aura_meditations
        .last()
        .is_some_and(|session| session.completed.is_none() && session.interrupted.is_none())
    {
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_aura_meditation_abandon",
        );
        input(out, "Actual abandonment source", "source", "", "text");
        out.push_str("<button>Abandon aura meditation</button></form>");
    }
}

fn render_mantle_slots(out: &mut String, id: &str, d: &CharacterDraft, class_level: u32) {
    for (event, result) in &d.class_play.psionics.physical_power_checks {
        if result.request.spend_freedom_focus {
            out.push_str(&format!(
                "<p>Freedom mantle focus spent: +{} to this check.</p>",
                result.freedom_mantle
            ));
        }
        out.push_str(&format!("<p>{}: {} vs {}, Escape Artist {}, total {} vs {}, passed {}; Physical Power {}, Freedom {}. {}</p>",escape(event),escape(&result.request.actor),escape(&result.request.opponent),result.request.escape_artist,result.total,result.opposed,result.passed,result.aura,result.freedom,escape(&result.request.source)));
    }
    for (slot, record) in &d.divine_mind_mantles {
        out.push_str(&format!(
            "<p>Class-level {} mantle: {}; patron {}; recorded at character level {}. {}</p>",
            slot,
            escape(&record.mantle),
            escape(&record.deity),
            record.character_level,
            escape(&record.source)
        ));
    }
    if d.divine_mind_patron.is_some() {
        begin(out, id, d.class_play.revision, "divine_mind_mantle");
        out.push_str("<label>Acquired mantle slot<select name=slot>");
        for slot in [1, 6, 12] {
            if class_level >= slot && !d.divine_mind_mantles.contains_key(&slot) {
                out.push_str(&format!("<option value={slot}>{slot}</option>"));
            }
        }
        out.push_str("</select></label>");
        input(
            out,
            "Mantle assigned to this deity in CPsi Table 1–4",
            "mantle",
            "",
            "text",
        );
        input(
            out,
            "Actual mantle acquisition source",
            "source",
            "",
            "text",
        );
        out.push_str("<p>A mantle selection does not itself learn powers or activate an aura.</p><button>Record distinct mantle</button></form>");
    }
}
