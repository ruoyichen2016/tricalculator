//! Divine Mind patron, fall/grace, basic auras, meditations, and mantle selection forms.
use crate::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList};
use pcgen_engine::CharacterDraft;

const AURA_CHANGE_METHODS: &[(&str, &str)] = &[
    ("begin_meditation", "Begin a native meditation hour"),
    ("meditation", "Complete the ongoing native meditation"),
    ("standard", "Standard action (level 8)"),
    ("move", "Move action (level 14)"),
    ("swift", "Swift action (level 18)"),
];
const AURA_ENERGY_TYPES: &[(&str, &str)] = &[
    ("cold", "Cold"),
    ("electricity", "Electricity"),
    ("fire", "Fire"),
];
const AURA_ELEMENTS: &[(&str, &str)] = &[
    ("air", "Air"),
    ("earth", "Earth"),
    ("fire", "Fire"),
    ("water", "Water"),
];
const BASIC_AURA_CHECKS: &[F<'static>] = &[
    F::Check(
        "Elements aura (requires Elements mantle; emitter focus enables DR bypass)",
        "elements",
    ),
    F::Check(
        "Light and Darkness aura (requires matching mantle)",
        "light_and_darkness",
    ),
    F::Check(
        "Corruption and Madness aura (requires matching mantle)",
        "corruption_and_madness",
    ),
    F::Check("Destruction aura (requires matching mantle)", "destruction"),
    F::Check("Fate aura (requires matching mantle)", "fate"),
    F::Check("Consumption aura (requires matching mantle)", "consumption"),
    F::Check("Attack aura", "attack"),
    F::Check("Defense aura", "defense"),
    F::Check("Perception aura", "perception"),
    F::Check(
        "Conflict aura (requires acquired Conflict mantle)",
        "conflict",
    ),
    F::Check("Time aura (requires acquired Time mantle)", "time"),
    F::Check("Good aura (allied weapons; requires Good mantle)", "good"),
    F::Check("Evil aura (allied weapons; requires Evil mantle)", "evil"),
    F::Check("Magic aura (requires Magic mantle)", "magic"),
    F::Check("Law aura (requires Law mantle)", "law"),
    F::Check("Chaos aura (requires Chaos mantle)", "chaos"),
    F::Check(
        "Guardian aura (allies; requires Guardian mantle and native focus)",
        "guardian",
    ),
    F::Check("Knowledge aura (requires Knowledge mantle)", "knowledge"),
    F::Check("Deception aura (requires Deception mantle)", "deception"),
    F::Check(
        "Pain and Suffering aura (requires matching mantle)",
        "pain_and_suffering",
    ),
    F::Check(
        "Physical Power aura (requires matching mantle)",
        "physical_power",
    ),
    F::Check("Freedom aura (requires Freedom mantle)", "freedom"),
    F::Check("Life aura (allies; requires Life mantle)", "life"),
    F::Check(
        "Mental Power aura (requires matching mantle)",
        "mental_power",
    ),
    F::Check(
        "Communication aura (requires matching mantle)",
        "communication",
    ),
    F::Check("Death aura (requires Death mantle)", "death"),
    F::Check("The Planes aura (requires matching mantle)", "the_planes"),
    F::Check("Justice aura (requires Justice mantle)", "justice"),
    F::Check("Energy aura (requires Energy mantle)", "energy"),
    F::Check(
        "Creation aura (all constructs; requires Creation mantle)",
        "creation",
    ),
    F::Check(
        "Natural World aura (all animals, plants and fey; requires matching mantle)",
        "natural_world",
    ),
    F::Check("Repose aura (requires Repose mantle and focus)", "repose"),
    F::Check("Force aura (requires Force mantle)", "force"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let class_level = d.level_in_class("Divine Mind");
    if class_level == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details("Divine Mind patron", |ui| {
        render_patron_fall_and_powers(ui, d, class_level);
        render_basic_auras_and_meditations(ui, d);
        super::divine_mind_mantles::render(ui.out, ui.id, d);
        render_mantle_slots(ui, d, class_level);
    });
}

fn render_patron_fall_and_powers(ui: &mut FormCtx, d: &CharacterDraft, class_level: u32) {
    if let Some(fall) = &d.class_play.psionics.divine_mind_fall {
        ui.p(format!(
            "Ex-Divine Mind since {}: {}. Class powers and advancement are unavailable pending appropriate atonement.",
            fall.seconds, fall.source
        ));
        ui.form_defs(
            "divine_mind_atonement",
            "Record completed Divine Mind atonement",
            &[
                F::Text("Completed appropriate atonement source", "source"),
                F::Check(
                    "Appropriate atonement was actually completed",
                    "actual_completed_atonement",
                ),
            ],
        );
    } else {
        ui.form_defs(
            "divine_mind_fall",
            "Record loss of Divine Mind abilities",
            &[
                F::Text("Actual gross violation of the deity's ethics", "source"),
                F::Check(
                    "This was an actual gross violation",
                    "actual_gross_violation",
                ),
            ],
        );
    }
    if class_level >= 4 {
        ui.form_defs(
            "divine_mind_grace_baseline",
            "Record Divine Grace save provenance",
            &[
                F::NumVal(
                    "Divine Grace already included in each registered self save",
                    "included",
                    "0",
                ),
                F::Text("Actual registered complete-save source", "source"),
                F::Check(
                    "All three entered self saves include this same Divine Grace contribution once",
                    "actual_total",
                ),
            ],
        );
    }
    let (manifester, known, maximum) = pcgen_core::psionics::divine_mind_power_limits(class_level);
    ui.p(format!(
        "Base class power points: {}; Wild Talent reserve: 2. Base manifester level: {}; known-power capacity: {}; maximum power level: {}. Wisdom bonus points apply from class level 5 using the reduced manifester level. These capacities do not grant learned powers or represent remaining spendable points.",
        pcgen_core::base_power_points("Divine Mind", class_level),
        manifester,
        known,
        maximum
    ));
    if let Some(patron) = &d.divine_mind_patron {
        ui.form(
            FormSpec::new("divine_mind_power", "Record Divine Mind known power")
                .defs(&[
                    F::NumVal("Acquired known-power slot (1–9)", "slot", "1"),
                    F::Text(
                        "Acquired mantle with a transcribed native power list",
                        "mantle",
                    ),
                    F::Text("Native psionic power ID or exact name", "power"),
                    F::Text("Actual power acquisition source", "source"),
                ])
                .footer(
                    "Fill acquired slots in order. Each slot uses the maximum power level available at its acquisition level, not the current higher-level maximum. Historical builds require advancement integration.",
                ),
        );
        ui.status_items(d.divine_mind_powers.iter().map(|(slot, power)| {
            format!(
                "Power slot {slot}: {} ({} level {}), acquisition class level {}. {}",
                power.power,
                power.mantle,
                power.power_level,
                power.acquisition_class_level,
                power.source
            )
        }));
        ui.p(format!(
            "Patron: {}; deity alignment {}; character alignment at selection {}; character level {}. Source: {}",
            patron.deity,
            patron.deity_alignment,
            patron.character_alignment,
            patron.character_level,
            patron.source
        ));
    } else {
        ui.form(
            FormSpec::new("divine_mind_patron", "Record Divine Mind patron")
                .defs(&[
                    F::Text("Native deity ID or name", "deity"),
                    F::Text("Actual patron selection source", "source"),
                ])
                .footer(
                    "Neither alignment axis may oppose the deity. This records a patron only; mantles and powers require separate acquisitions.",
                ),
        );
    }
}

fn render_basic_auras_and_meditations(ui: &mut FormCtx, d: &CharacterDraft) {
    if let Some(state) = &d.class_play.psionics.divine_mind_auras {
        ui.p(format!(
            "Basic auras: {:?}; changed at {}; suppressed {}. {}",
            state.active,
            state.seconds,
            d.class_play.psionics.divine_mind_aura_suppression.is_some(),
            state.source
        ));
    }
    ui.form(
        FormSpec::new("divine_mind_basic_auras", "Change supported psychic auras")
            .defs(BASIC_AURA_CHECKS)
            .defs(&[
                F::Sel("Actual change method", "method", AURA_CHANGE_METHODS),
                F::Note(
                    "Meditation completion uses its recorded start and original aura choices. Re-select those same choices and confirm actual uninterrupted meditation; a manually supplied past timestamp cannot replace a native session.",
                ),
                F::Text("Actual action or uninterrupted meditation source", "source"),
                F::Check(
                    "Actual uninterrupted meditation or available action and circumstances are confirmed",
                    "actual_context",
                ),
                F::Sel(
                    "Energy type when Energy aura takes effect",
                    "activation_energy",
                    AURA_ENERGY_TYPES,
                ),
                F::Note(
                    "This choice is saved together with activation. Beginning meditation does not activate or change the energy type.",
                ),
                F::Sel(
                    "Elements subtype when Elements aura takes effect",
                    "activation_element",
                    AURA_ELEMENTS,
                ),
                F::Note(
                    "This aura alignment is independent of the granted ability's element chosen when gaining focus.",
                ),
            ]),
    );
    if let Some(aura) = &d.class_play.psionics.divine_mind_auras {
        if let Some(element) = aura.element {
            ui.p(format!(
                "Elements aura alignment: {element:?}. Current emitter focus is required for attack DR bypass. {}",
                aura.element_source.as_deref().unwrap_or("")
            ));
        }
    }
    ui.form(
        FormSpec::new("divine_mind_energy", "Select Energy aura type")
            .defs(&[
                F::Sel(
                    "Energy type at aura activation",
                    "energy_type",
                    AURA_ENERGY_TYPES,
                ),
                F::Text("Actual energy choice source", "source"),
                F::Check(
                    "This choice occurs at the current Energy aura's activation",
                    "actual_activation",
                ),
            ])
            .footer(
                "Select once at the activation second. A new type requires another legal aura activation.",
            ),
    );
    if let Some(aura) = &d.class_play.psionics.divine_mind_auras {
        if let Some(energy) = aura.energy {
            ui.p(format!(
                "Energy aura choice: {energy:?}. {}",
                aura.energy_source
                    .as_deref()
                    .unwrap_or("Legacy choice without source")
            ));
        }
    }
    ui.status_items(
        d.class_play
            .psionics
            .divine_mind_aura_meditations
            .iter()
            .map(|session| {
                // Session history is separate from continuous recipient exposure.
                format!(
                    "Aura meditation {:?}: started {}, ready {}, completed {:?}; {}. Source: {}",
                    session.auras,
                    session.started,
                    session.ready,
                    session.completed,
                    session
                        .interrupted
                        .as_ref()
                        .map(|(seconds, source)| format!("Interrupted at {seconds}: {source}"))
                        .unwrap_or_else(|| "Not interrupted".into()),
                    session.source
                )
            }),
    );
    if d.class_play
        .psionics
        .divine_mind_aura_meditations
        .last()
        .is_some_and(|session| session.completed.is_none() && session.interrupted.is_none())
    {
        ui.form_defs(
            "divine_mind_aura_meditation_abandon",
            "Abandon aura meditation",
            &[F::Text("Actual abandonment source", "source")],
        );
    }
}

fn render_mantle_slots(ui: &mut FormCtx, d: &CharacterDraft, class_level: u32) {
    let mut checks = StatusList::new();
    for (event, result) in &d.class_play.psionics.physical_power_checks {
        if result.request.spend_freedom_focus {
            checks.push_item(format!(
                "Freedom mantle focus spent: +{} to this check.",
                result.freedom_mantle
            ));
        }
        checks.push_item(format!(
            "{event}: {} vs {}, Escape Artist {}, total {} vs {}, passed {}; Physical Power {}, Freedom {}. {}",
            result.request.actor,
            result.request.opponent,
            result.request.escape_artist,
            result.total,
            result.opposed,
            result.passed,
            result.aura,
            result.freedom,
            result.request.source
        ));
    }
    checks.render_paragraphs(ui.out);
    ui.status_items(d.divine_mind_mantles.iter().map(|(slot, record)| {
        format!(
            "Class-level {slot} mantle: {}; patron {}; recorded at character level {}. {}",
            record.mantle, record.deity, record.character_level, record.source
        )
    }));
    if d.divine_mind_patron.is_some() {
        let slots = [1, 6, 12]
            .into_iter()
            .filter(|slot| class_level >= *slot && !d.divine_mind_mantles.contains_key(slot))
            .map(|slot| slot.to_string());
        ui.form(
            FormSpec::new("divine_mind_mantle", "Record distinct mantle")
                .select_values("Acquired mantle slot", "slot", slots, None)
                .defs(&[
                    F::Text("Mantle assigned to this deity in CPsi Table 1–4", "mantle"),
                    F::Text("Actual mantle acquisition source", "source"),
                ])
                .footer("A mantle selection does not itself learn powers or activate an aura."),
        );
    }
}
