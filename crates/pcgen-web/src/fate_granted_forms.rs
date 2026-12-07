//! Fate mantle's granted check bonus, without psychic aura eligibility.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FieldGroup, FormCtx, FormSpec},
    forms::{number, value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const KNOWLEDGE_FATE_CHOICES: &[(&str, &str)] = &[
    ("", "Do not expend"),
    ("Ardent", "Ardent Fate mantle"),
    ("Divine Mind", "Divine Mind Fate mantle"),
];

const FATE_CLASSES: &[(&str, &str)] = &[("Ardent", "Ardent"), ("Divine Mind", "Divine Mind")];

const PHYSICAL_ABILITIES: &[(&str, &str)] = &[
    ("", "Use skill"),
    ("STR", "Strength"),
    ("DEX", "Dexterity"),
    ("CON", "Constitution"),
];

const MENTAL_ABILITIES: &[(&str, &str)] = &[
    ("", "Use skill"),
    ("INT", "Intelligence"),
    ("WIS", "Wisdom"),
    ("CHA", "Charisma"),
];

pub(super) fn knowledge_choice(out: &mut String) {
    let group = FieldGroup::new().defs(&[
        F::Sel(
            "Optional pre-roll Fate granted ability",
            "fate_mantle_class",
            KNOWLEDGE_FATE_CHOICES,
        ),
        F::Note(
            "Requires today's unused granted benefit and actual focus. The same focus cannot pay Knowledge's +5; spending it removes focused training before this check.",
        ),
    ]);
    for field in &group.fields {
        field.render(out);
    }
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let acquired = d
        .ardent_mantles
        .values()
        .any(|record| record.mantle.eq_ignore_ascii_case("Fate"))
        || d.divine_mind_mantles
            .values()
            .any(|record| record.mantle.eq_ignore_ascii_case("Fate"));
    if !acquired && d.class_play.psionics.fate_mantle_uses.is_empty() {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Fate granted ability: daily class-level d20 bonus",
        "This is separate from the Fate psychic aura. Spend actual focus on one supported self physical check per campaign day. Add the explicitly selected granting class's actual level; source classes do not stack.",
        |ui| {
            render_day_and_skill_checks(ui, d);
            render_concentration_and_melee(ui, d);
            render_knowledge_question(ui, d);
        },
    );
}

fn render_day_and_skill_checks(ui: &mut FormCtx<'_>, d: &CharacterDraft) {
    if let Some(day) = d.class_play.psionics.fate_aura_days.last() {
        ui.p(format!("Current campaign day: {}.", day.id));
    }
    ui.form_defs(
        "fate_campaign_day",
        "Record actual campaign day",
        &[
            F::Text("Actual calendar day ID", "day"),
            F::Text("Calendar boundary evidence", "source"),
            F::Check(
                "Initial actual day or actual later calendar boundary",
                "actual_new_day",
            ),
        ],
    );
    ui.form_defs(
        "fate_mantle_check",
        "Spend daily Fate and focus on this physical check",
        &[
            F::Text("Unique actual check event", "event"),
            F::Sel("Granting class", "fate_class", FATE_CLASSES),
            F::Text("Native physical skill (blank for an ability check)", "skill"),
            F::Sel("Ability (blank for skill)", "ability", PHYSICAL_ABILITIES),
            F::Num("Actual d20", "die"),
            F::NumVal("Actual task difficulty", "difficulty", "10"),
            F::Text(
                "Actual task, paid action and pre-roll Fate choice source",
                "source",
            ),
            F::Check(
                "This is the actual check and Fate was chosen before rolling; task/action eligibility is resolved",
                "actual_context",
            ),
        ],
    );
    ui.p("The check grants no task action or movement. Failure still spends the use and focus. Attacks, saves, mental skills and other d20 consumers remain to be connected.");
    ui.form(
        FormSpec::new(
            "fate_mental_check",
            "Spend daily Fate and focus on the actual mental check",
        )
        .heading("Actual mental skill or ability check")
        .defs(&[
            F::Text("Unique actual check event", "event"),
            F::Text(
                "Native mental skill (blank for ability check; Knowledge uses the separate form)",
                "skill",
            ),
            F::Sel("Ability (blank for skill)", "ability", MENTAL_ABILITIES),
            F::Sel("Granting class", "fate_class", FATE_CLASSES),
            F::Num("Actual d20", "die"),
            F::NumVal("Actual difficulty", "difficulty", "10"),
            F::Text(
                "Task eligibility, paid action and prior Fate choice source",
                "source",
            ),
            F::Check(
                "The check is actually attempted; Fate was chosen before rolling and task/action circumstances are resolved",
                "actual_context",
            ),
        ]),
    );
    ui.p("Native skill training, sensory restrictions and modifiers still apply. Task-specific eligibility, retries and social or other consequences require their own source context; this form grants no free task action or automatic outcome.");
    ui.status_items(
        d.class_play
            .psionics
            .fate_mental_checks
            .iter()
            .map(|check| {
                format!(
                    "{}: {} ({}) with Fate +{}, final total {} vs DC {}, passed {}. {}",
                    check.event,
                    check.check,
                    check.ability,
                    check.bonus,
                    check.total,
                    check.difficulty,
                    check.passed,
                    check.source
                )
            }),
    );
    ui.status_items(d.class_play.psionics.fate_mantle_uses.iter().map(|record| {
        format!(
            "Day {}, event {}, d20 {}, +{} from {} at second {}. Mantle: {}. Check: {}",
            record.day,
            record.event,
            record.die,
            record.class_level,
            record.class_id,
            record.seconds,
            record.mantle_source,
            record.source
        )
    }));
}

fn render_concentration_and_melee(ui: &mut FormCtx<'_>, d: &CharacterDraft) {
    if let Some(declaration) = &d.class_play.psionics.fate_mantle_concentration {
        ui.form(
            FormSpec::new(
                "fate_concentration_clear",
                "Clear unused Concentration choice",
            )
            .heading("Next actual Concentration check")
            .note(format!(
                "Pending {} Concentration choice at second {}. {}",
                declaration.class_id, declaration.seconds, declaration.source
            )),
        );
    } else {
        ui.form(
            FormSpec::new(
                "fate_concentration_queue",
                "Declare Fate for next supported Concentration check",
            )
            .heading("Next actual Concentration check")
            .defs(&[
                F::Sel("Granting class", "fate_class", FATE_CLASSES),
                F::Text(
                    "Actual next-check choice and circumstances source",
                    "source",
                ),
                F::Check("Chosen before the actual Concentration roll", "before_roll"),
            ]),
        );
    }
    ui.p("The next connected actual Concentration check consumes the choice at this scene time. Clear Repose first. No focus, die or daily use is spent by declaring.");
    if let Some(declaration) = &d.class_play.psionics.fate_mantle_melee {
        ui.form(
            FormSpec::new("fate_mantle_melee_clear", "Clear unused melee choice")
                .heading("Melee attack choice")
                .note(format!(
                    "Pending {} against {}, scene second {}. {}",
                    declaration.class_id,
                    declaration.target,
                    declaration.seconds,
                    declaration.source
                )),
        );
    } else {
        ui.form(
            FormSpec::new(
                "fate_mantle_melee_queue",
                "Declare Fate for the next matching melee attack",
            )
            .heading("Melee attack choice")
            .defs(&[
                F::Text("Actual melee target actor", "target"),
                F::Sel("Granting class", "fate_class", FATE_CLASSES),
                F::Text("Actual pre-roll choice and attack context source", "source"),
                F::Check("Chosen before the actual attack roll", "before_roll"),
            ]),
        );
    }
    ui.p("Declaration spends nothing. The actual matching melee attack consumes focus and the daily use before deriving modifiers, even on a miss. Confirmation is a separate d20 and does not inherit this bonus.");
}

fn render_knowledge_question(ui: &mut FormCtx<'_>, d: &CharacterDraft) {
    ui.form(
        FormSpec::new("divine_mind_knowledge", "Resolve Knowledge question")
            .heading("Knowledge question")
            .hiddens(&[
                ("actor", "self"),
                ("actual_ranks", "0"),
                ("modifier", "0"),
                ("included_aura", "0"),
            ])
            .defs(&[
                F::Text("Stable actual lore question", "question"),
                F::Text("Native Knowledge subskill", "skill"),
                F::Num("Actual d20", "die"),
                F::NumVal("Actual difficulty", "dc", "10"),
                F::Text("Question, task and pre-roll choice source", "source"),
            ])
            .custom(knowledge_choice)
            .check(
                "This is the actual question and check with resolved task circumstances",
                "actual_context",
            ),
    );
    ui.p("Fate does not grant ranks or training. After focus expenditure, an untrained Knowledge check remains limited to DC 10. The same question cannot be retried.");
    ui.status_items(
        d.class_play
            .psionics
            .divine_mind_knowledge_checks
            .values()
            .filter(|result| result.fate_mantle_bonus > 0)
            .map(|result| {
                format!(
                    "{}: {} with Fate +{}, final total {} vs DC {}, passed {}. {}",
                    result.question,
                    result.skill,
                    result.fate_mantle_bonus,
                    result.total,
                    result.dc,
                    result.passed,
                    result.source
                )
            }),
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "fate_mental_check" => {
            return Ok(engine.resolve_fate_mental_check(
                d,
                pcgen_engine::fate_granted::FateMentalCheckRequest {
                    event: value(f, "event")?,
                    skill: f
                        .get("skill")
                        .map(|value| value.trim())
                        .filter(|value| !value.is_empty()),
                    ability: f
                        .get("ability")
                        .map(|value| value.trim())
                        .filter(|value| !value.is_empty()),
                    class: value(f, "fate_class")?,
                    die: number(f, "die")?,
                    difficulty: number(f, "difficulty")?,
                    source: value(f, "source")?,
                    actual_pre_roll_choice: f.contains_key("actual_context"),
                },
            )?)
        }
        "fate_concentration_queue" => {
            return Ok(engine.queue_fate_concentration(
                d,
                value(f, "fate_class")?,
                value(f, "source")?,
                f.contains_key("before_roll"),
            )?)
        }
        "fate_concentration_clear" => return Ok(engine.clear_fate_concentration(d)?),
        "fate_mantle_melee_queue" => {
            return Ok(engine.queue_fate_mantle_melee(
                d,
                value(f, "target")?,
                value(f, "fate_class")?,
                value(f, "source")?,
                f.contains_key("before_roll"),
            )?)
        }
        "fate_mantle_melee_clear" => return Ok(engine.clear_fate_mantle_melee(d)?),
        "fate_mantle_check" => {}
        _ => return Err(FormError::invalid_field("Unknown Fate granted operation")),
    }
    Ok(engine.resolve_physical_check_with_fate(
        d,
        pcgen_engine::weaken_heart::PhysicalCheckRequest {
            event: value(f, "event")?,
            target: "self",
            skill: f
                .get("skill")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
            ability: f
                .get("ability")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
            die: number(f, "die")?,
            difficulty: number(f, "difficulty")?,
            source: value(f, "source")?,
            actual_context: f.contains_key("actual_context"),
        },
        Some(value(f, "fate_class")?),
    )?)
}
