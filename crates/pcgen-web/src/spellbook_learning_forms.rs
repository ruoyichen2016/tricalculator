//! English magical-writing and comprehension controls; inscription is separate.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use super::forms::{number, value};
use pcgen_core::magic::{SpellbookReconstructionMode, WuJenWriting};
use pcgen_engine::{
    class_play::PlayResult,
    spellbook_learning::{WuJenDecipherCheck, WuJenSpellStudyCheck, WuJenWritingRegistration},
    spellbook_reconstruction::WuJenBookReconstructionRequest,
    CharacterDraft, Engine,
};
use std::collections::BTreeMap;

const DECIPHER_METHODS: &[(&str, &str)] = &[
    ("spellcraft", "Spellcraft"),
    ("read_magic", "Already-resolved Read Magic"),
    ("creator_assistance", "Actual creator assistance"),
];

fn material_value(value: &str) -> Result<u64, String> {
    let value = value.trim();
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty() && fraction.is_empty()
        || fraction.len() > 2
        || !whole.bytes().all(|byte| byte.is_ascii_digit())
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(
            "Enter a nonnegative material value in gp with at most two decimal places".into(),
        );
    }
    let whole = if whole.is_empty() {
        0
    } else {
        whole
            .parse::<u64>()
            .map_err(|_| "Material value overflow")?
    };
    let fraction = if fraction.is_empty() {
        0
    } else {
        fraction
            .parse::<u64>()
            .map_err(|_| "Invalid material value")?
            * if fraction.len() == 1 { 10 } else { 1 }
    };
    whole
        .checked_mul(100)
        .and_then(|whole| whole.checked_add(fraction))
        .ok_or("Material value overflow".into())
}

fn writing_form(op: &str, submit: &str, writing: &str) -> FormSpec {
    FormSpec::new(op, submit).hidden("writing_id", writing)
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Wu Jen") == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_wrap(
        "Wu Jen magical writing and study",
        "Decipher the source, then spend a study day before comprehension. A separate inscription reserves materials and physical book pages for 24 hours. Understanding or beginning inscription does not add a spellbook entry.",
        "Failed deciphering retries use the actual next-day resource reset and follow the physical document, even under another registration ID. Successful deciphering is shared by registrations of that same writing. Failed learning requires another full Spellcraft rank, not a temporary skill bonus. Automatic deciphering records external resolution; it does not cast Read Magic for free.",
        |ui| {
            render_supply_and_register(ui, d);
            render_writings(ui, d);
            render_reconstructions(ui, d);
        },
    );
}

fn render_supply_and_register(ui: &mut FormCtx, d: &CharacterDraft) {
    let available = d.class_play.arcane.spellbook_ink.available_value_cp();
    ui.p(format!(
        "Actual writing materials available: {}.{:02} gp in usable materials. Each ordinary new-spell page requires materials worth 100 gp. This is not your coin balance.",
        available / 100,
        available % 100
    ));
    ui.form_defs(
        "writing_ink_supply",
        "Record actual writing materials",
        &[
            F::Text("Unique actual supply event", "event"),
            F::Text("Actual materials supplied, value in gp", "value_gp"),
            F::Text("Actual source evidence", "source"),
            F::Check(
                "These actual materials already exist; any payment was resolved separately",
                "actual_materials",
            ),
        ],
    );
    ui.form_defs(
        "writing_register",
        "Register source writing",
        &[
            F::Text(
                "Unique writing ID (letters, digits, hyphens, underscores)",
                "writing_id",
            ),
            F::Text("Wu Jen spell name", "spell"),
            F::Text("Actual source book or scroll identity", "document"),
            F::Check("The source is a magic scroll", "scroll"),
            F::Text("Actual source evidence", "source"),
            F::Check(
                "This is an actual accessible source document",
                "actual_document",
            ),
        ],
    );
}

fn render_writings(ui: &mut FormCtx, d: &CharacterDraft) {
    for (key, writing) in &d.class_play.arcane.wu_jen_writings {
        ui.p(format!(
            "{key}: {} (level {}), document {}; deciphered {}. Source: {}",
            writing.spell, writing.level, writing.document, writing.deciphered, writing.source
        ));
        render_writing_stage(ui, d, key, writing);
        if writing.deciphered && !writing.scroll {
            ui.form(
                writing_form(
                    "writing_borrowed_prepare",
                    "Attempt one additional prepared copy from this borrowed book",
                    key,
                )
                .defs(&[
                    F::Num("Preparation Spellcraft d20 (ignored for take 10)", "die"),
                    F::Text("Actual source evidence", "source"),
                    F::Check("Take 10 for this preparation check", "take_ten"),
                    F::Check(
                        "Source confirms no threats or distractions outside tracked combat",
                        "actual_quiet",
                    ),
                    F::NumVal(
                        "Sourced specialist modifier (-5, 0 or +2; 0 for automatic native school calculation)",
                        "school_modifier",
                        "0",
                    ),
                    F::Check(
                        "Source confirms the specialist school adjustment is already in the skill total",
                        "included_school_modifier",
                    ),
                    F::Check(
                        "Actual rest, preparation time, readable borrowed-book access and preparation conditions are established",
                        "actual_preparation",
                    ),
                ]),
            );
        }
        ui.status_items(writing.studies.iter().filter_map(|study| {
            study.result.as_ref().map(|result| {
                format!(
                    "Study result: {} vs DC {}, understood {}; actual ranks {}. {}",
                    result.total, result.dc, result.understood, result.ranks, result.source
                )
            })
        }));
    }
    ui.status_items(
        d.class_play
            .arcane
            .wu_jen_borrowed_preparations
            .iter()
            .map(|attempt| {
                format!(
                    "Borrowed preparation: {} from {}, at {}; Spellcraft {} vs DC {}, passed {}. {}",
                    attempt.spell,
                    attempt.document,
                    attempt.seconds,
                    attempt.total,
                    attempt.dc,
                    attempt.passed,
                    attempt.source
                )
            }),
    );
}

fn render_writing_stage(ui: &mut FormCtx, d: &CharacterDraft, key: &str, writing: &WuJenWriting) {
    if writing.scroll_consumed.is_some() {
        ui.p("This physical source scroll spell has been consumed by successful copying. A new writing ID cannot restore it; other spells on the scroll are independent.");
    } else if !writing.deciphered {
        ui.form(
            writing_form("writing_decipher", "Resolve deciphering", key).defs(&[
                F::Sel("Actual method", "method", DECIPHER_METHODS),
                F::Num(
                    "Spellcraft d20 (blank for automatic methods or explicit take 10)",
                    "die",
                ),
                F::Text("Actual source evidence", "source"),
                F::Check(
                    "Source confirms skill total already includes scroll-specific Use Magic Device synergy",
                    "included_scroll_synergy",
                ),
                F::NumVal(
                    "Sourced specialist Wizard modifier (-5, 0 or +2; 0 for automatic native school calculation)",
                    "school_modifier",
                    "0",
                ),
                F::Check(
                    "Source confirms the specialist school adjustment is already in the skill total",
                    "included_school_modifier",
                ),
                F::Check("Take 10 for Spellcraft; ignore d20 input", "take_ten"),
                F::Check(
                    "Actual source confirms no threats or distractions outside tracked combat",
                    "actual_quiet",
                ),
                F::Check(
                    "Actual access and selected automatic effect/assistance, if any, are established",
                    "actual_access",
                ),
            ]),
        );
    } else if let Some(study) = writing
        .studies
        .last()
        .filter(|study| study.result.is_none() && study.abandoned.is_none())
    {
        ui.p(format!(
            "Study began at {}; ready at {}; current encounter second {}.",
            study.started, study.ready, d.class_play.scene.encounter.seconds
        ));
        ui.form(
            writing_form("writing_study_complete", "Resolve comprehension", key).defs(&[
                F::Num("Comprehension Spellcraft d20 (ignored for take 10)", "die"),
                F::Text("Actual source evidence", "source"),
                F::Check("Take 10 for comprehension", "take_ten"),
                F::Check(
                    "Source confirms no threats or distractions outside tracked combat",
                    "actual_quiet",
                ),
                F::NumVal(
                    "Sourced specialist modifier (-5, 0 or +2; 0 for automatic native school calculation)",
                    "school_modifier",
                    "0",
                ),
                F::Check(
                    "Source confirms the specialist school adjustment is already in the skill total",
                    "included_school_modifier",
                ),
                F::Check(
                    "An actual study day with source access has been completed",
                    "actual_day_study",
                ),
            ]),
        );
        ui.form(
            writing_form(
                "writing_study_abandon",
                "Abandon study without a failed skill check",
                key,
            )
            .defs(&[F::Text("Actual source evidence", "source")]),
        );
    } else if !writing.studies.iter().any(|study| {
        study
            .result
            .as_ref()
            .is_some_and(|result| result.understood)
    }) {
        ui.form(
            writing_form("writing_study_begin", "Begin actual study day", key).defs(&[
                F::Text("Actual source evidence", "source"),
                F::Check("Actual source access is established", "actual_access"),
            ]),
        );
    } else if let Some(copy) = writing
        .inscriptions
        .last()
        .filter(|copy| copy.completed.is_none() && copy.abandoned.is_none())
    {
        let reserved = copy.reserved_material_value_cp();
        ui.p(format!(
            "Inscription in {}: began {}, ready {}; {} book pages and materials worth {}.{:02} gp reserved.",
            copy.book,
            copy.started,
            copy.ready,
            copy.pages,
            reserved / 100,
            reserved % 100
        ));
        ui.form(
            writing_form(
                "writing_inscription_complete",
                "Complete inscription and record the unprepared spell",
                key,
            )
            .defs(&[
                F::Text("Actual source evidence", "source"),
                F::Check(
                    "The separate 24-hour inscription was actually completed with source and receiving-book access",
                    "actual_writing_and_access",
                ),
            ]),
        );
        ui.form(
            writing_form(
                "writing_inscription_abandon",
                "Abandon inscription and return unused reservation",
                key,
            )
            .defs(&[
                F::Text(
                    "Actual materials already consumed, value in gp",
                    "consumed_gp",
                ),
                F::Num("Actual physical book pages spoiled", "spoiled_pages"),
                F::Text("Actual source evidence", "source"),
                F::Check(
                    "These are actual consumed materials and spoiled pages",
                    "actual_consumption",
                ),
            ]),
        );
    } else if writing
        .inscriptions
        .iter()
        .any(|copy| copy.completed.is_some())
    {
        ui.p("Native inscription completed. The copied spell is recorded unprepared; consumed materials are not charged again. This source spellbook remains intact.");
    } else {
        ui.p("Comprehension succeeded. New-spell inscription uses a separate 24-hour period and actual standard materials. Use the separate reconstruction controls below for already-known spells. Special cost waivers remain unsupported.");
        ui.form(
            writing_form(
                "writing_inscription_begin",
                "Begin inscription and reserve materials/pages",
                key,
            )
            .defs(&[
                F::Text("Receiving physical book identity", "book"),
                F::Text("Actual source evidence", "source"),
                F::Check(
                    "Actual access to the source and receiving physical book is established",
                    "actual_access",
                ),
            ]),
        );
    }
}

fn render_reconstructions(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.article("Reconstruct or duplicate an existing spellbook entry", |ui| {
        ui.p("Prepared-memory reconstruction takes 24 hours per spell and materials worth 100 gp per page. Duplicating your own accessible book takes 12 hours per spell and 50 gp per page. Both procedures require an ordinary unspent prepared copy at completion and consume that copy without casting it. Cantrips occupy one page.");
        ui.form_defs(
            "writing_reconstruction_begin",
            "Begin reconstruction and reserve materials/pages",
            &[
                F::Text("Unique reconstruction ID", "writing_id"),
                F::Text("Already-known Wu Jen spell", "spell"),
                F::Text("Receiving physical book identity", "book"),
                F::Text(
                    "Original own book identity (blank for prepared-memory reconstruction)",
                    "original_book",
                ),
                F::Text("Actual source evidence", "source"),
                F::Check(
                    "Actual receiving-book and required source access are established",
                    "actual_access",
                ),
            ],
        );
        for (key, work) in &d.class_play.arcane.wu_jen_book_reconstructions {
            let mode = match &work.mode {
                SpellbookReconstructionMode::PreparedMemory => "Prepared memory".to_owned(),
                SpellbookReconstructionMode::DuplicateBook { source_book } => {
                    format!("Duplicate own book: {source_book}")
                }
            };
            ui.p(format!(
                "{key}: {} into {}; {mode}; ready at {}; {} pages, materials worth {}.{:02} gp. Source: {}",
                work.spell.name,
                work.spell.book.as_deref().unwrap_or("Missing book"),
                work.ready,
                work.pages,
                work.material_cp / 100,
                work.material_cp % 100,
                work.source
            ));
            if let Some(done) = &work.completed {
                ui.p(format!(
                    "Completed at {}; one prepared copy consumed. {}",
                    done.seconds, done.source
                ));
            } else if let Some((seconds, evidence, consumed, spoiled)) = &work.abandoned {
                ui.p(format!(
                    "Abandoned at {seconds}; materials consumed {}.{:02} gp; {spoiled} pages spoiled. {evidence}",
                    consumed / 100,
                    consumed % 100
                ));
            } else {
                ui.form(
                    writing_form(
                        "writing_reconstruction_complete",
                        "Complete writing and consume one prepared copy",
                        key,
                    )
                    .defs(&[
                        F::Text("Actual source evidence", "source"),
                        F::Check(
                            "The actual writing period and required source/receiving-book access are complete",
                            "actual_work_and_access",
                        ),
                    ]),
                );
                ui.form(
                    writing_form(
                        "writing_reconstruction_abandon",
                        "Abandon and return unused materials",
                        key,
                    )
                    .defs(&[
                        F::Text("Actual materials consumed, value in gp", "consumed_gp"),
                        F::Num("Actual physical pages spoiled", "spoiled_pages"),
                        F::Text("Actual source evidence", "source"),
                        F::Check(
                            "These material and page losses actually occurred",
                            "actual_loss",
                        ),
                    ]),
                );
            }
        }
    });
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    if value(f, "op")? == "writing_ink_supply" {
        return e
            .supply_spellbook_material_value(
                d,
                value(f, "event")?,
                material_value(value(f, "value_gp")?)?,
                value(f, "source")?,
                f.contains_key("actual_materials"),
            )
            .map_err(Into::into);
    }
    let id = value(f, "writing_id")?;
    let source = value(f, "source")?;
    match value(f, "op")? {
        "writing_reconstruction_begin" => e
            .begin_wu_jen_book_reconstruction(
                d,
                WuJenBookReconstructionRequest {
                    id,
                    spell: value(f, "spell")?,
                    book: value(f, "book")?,
                    original_book: f
                        .get("original_book")
                        .map(String::as_str)
                        .filter(|book| !book.trim().is_empty()),
                    source,
                    actual_access: f.contains_key("actual_access"),
                },
            )
            .map_err(Into::into),
        "writing_reconstruction_abandon" => e
            .abandon_wu_jen_book_reconstruction(
                d,
                id,
                material_value(value(f, "consumed_gp")?)?,
                number(f, "spoiled_pages")?,
                source,
                f.contains_key("actual_loss"),
            )
            .map_err(Into::into),
        "writing_register" => e
            .register_wu_jen_writing(
                d,
                WuJenWritingRegistration {
                    id,
                    spell: value(f, "spell")?,
                    document: value(f, "document")?,
                    scroll: f.contains_key("scroll"),
                    source,
                    actual_document: f.contains_key("actual_document"),
                },
            )
            .map_err(Into::into),
        "writing_decipher" => {
            let die = if f.contains_key("take_ten") {
                None
            } else {
                f.get("die")
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| "Invalid deciphering d20"))
                    .transpose()?
            };
            let method = value(f, "method")?;
            if method == "spellcraft" && die.is_none() && !f.contains_key("take_ten") {
                return Err("Supply a d20 or explicitly choose take 10".into());
            }
            if method != "spellcraft" && f.contains_key("take_ten") {
                return Err("Automatic deciphering does not use take 10".into());
            }
            e.decipher_wu_jen_writing_check(
                d,
                WuJenDecipherCheck {
                    id,
                    die,
                    automatic: if method == "spellcraft" {
                        None
                    } else {
                        Some(method)
                    },
                    threatened_or_distracted: !f.contains_key("actual_quiet"),
                    included_scroll_synergy: f.contains_key("included_scroll_synergy"),
                    requested_school_modifier: f
                        .get("school_modifier")
                        .filter(|value| !value.trim().is_empty())
                        .map(|value| {
                            value
                                .parse::<i32>()
                                .map_err(|_| "Invalid specialist modifier")
                        })
                        .transpose()?
                        .unwrap_or(0),
                    included_school_modifier: f.contains_key("included_school_modifier"),
                    source,
                    actual_access: f.contains_key("actual_access"),
                },
            )
            .map_err(Into::into)
        }
        "writing_study_begin" => e
            .begin_wu_jen_spell_study(d, id, source, f.contains_key("actual_access"))
            .map_err(Into::into),
        "writing_study_complete" => e
            .complete_wu_jen_spell_study_check(
                d,
                WuJenSpellStudyCheck {
                    id,
                    die: if f.contains_key("take_ten") {
                        None
                    } else {
                        Some(number(f, "die")?)
                    },
                    threatened_or_distracted: !f.contains_key("actual_quiet"),
                    requested_school_modifier: f
                        .get("school_modifier")
                        .filter(|value| !value.trim().is_empty())
                        .map(|value| {
                            value
                                .parse::<i32>()
                                .map_err(|_| "Invalid specialist modifier")
                        })
                        .transpose()?
                        .unwrap_or(0),
                    included_school_modifier: f.contains_key("included_school_modifier"),
                    source,
                    actual_day_study: f.contains_key("actual_day_study"),
                },
            )
            .map_err(Into::into),
        "writing_study_abandon" => e
            .abandon_wu_jen_spell_study(d, id, source)
            .map_err(Into::into),
        "writing_inscription_begin" => e
            .begin_wu_jen_inscription(
                d,
                id,
                value(f, "book")?,
                source,
                f.contains_key("actual_access"),
            )
            .map_err(Into::into),
        "writing_inscription_abandon" => e
            .abandon_wu_jen_inscription_value(
                d,
                id,
                material_value(value(f, "consumed_gp")?)?,
                number(f, "spoiled_pages")?,
                source,
                f.contains_key("actual_consumption"),
            )
            .map_err(Into::into),
        _ => Err("Unknown magical-writing operation".into()),
    }
}
