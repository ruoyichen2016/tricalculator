//! English magical-writing and comprehension controls; inscription is separate.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
fn source(out: &mut String) {
    input(out, "Actual source evidence", "source", "", "text");
}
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
fn writing_form(out: &mut String, id: &str, d: &CharacterDraft, op: &str, writing: &str) {
    begin(out, id, d.class_play.revision, op);
    out.push_str(&format!(
        "<input type=hidden name=writing_id value=\"{}\">",
        escape(writing)
    ));
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Wu Jen") == 0 {
        return;
    }
    out.push_str("<details><summary>Wu Jen magical writing and study</summary><p>Decipher the source, then spend a study day before comprehension. A separate inscription reserves materials and physical book pages for 24 hours. Understanding or beginning inscription does not add a spellbook entry.</p>");
    let available = d.class_play.arcane.spellbook_ink.available_value_cp();
    out.push_str(&format!("<p>Actual writing materials available: {}.{:02} gp in usable materials. Each ordinary new-spell page requires materials worth 100 gp. This is not your coin balance.</p>",available/100,available%100));
    begin(out, id, d.class_play.revision, "writing_ink_supply");
    input(out, "Unique actual supply event", "event", "", "text");
    input(
        out,
        "Actual materials supplied, value in gp",
        "value_gp",
        "",
        "text",
    );
    source(out);
    checked(
        out,
        "These actual materials already exist; any payment was resolved separately",
        "actual_materials",
        false,
    );
    out.push_str("<button>Record actual writing materials</button></form>");
    begin(out, id, d.class_play.revision, "writing_register");
    for (label, key) in [
        (
            "Unique writing ID (letters, digits, hyphens, underscores)",
            "writing_id",
        ),
        ("Wu Jen spell name", "spell"),
        ("Actual source book or scroll identity", "document"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(out, "The source is a magic scroll", "scroll", false);
    source(out);
    checked(
        out,
        "This is an actual accessible source document",
        "actual_document",
        false,
    );
    out.push_str("<button>Register source writing</button></form>");
    for (key, writing) in &d.class_play.arcane.wu_jen_writings {
        out.push_str(&format!(
            "<p>{}: {} (level {}), document {}; deciphered {}. Source: {}</p>",
            escape(key),
            escape(&writing.spell),
            writing.level,
            escape(&writing.document),
            writing.deciphered,
            escape(&writing.source)
        ));
        if writing.scroll_consumed.is_some() {
            out.push_str("<p>This physical source scroll spell has been consumed by successful copying. A new writing ID cannot restore it; other spells on the scroll are independent.</p>");
        } else if !writing.deciphered {
            writing_form(out, id, d, "writing_decipher", key);
            out.push_str("<label>Actual method<select name=method><option value=spellcraft>Spellcraft</option><option value=read_magic>Already-resolved Read Magic</option><option value=creator_assistance>Actual creator assistance</option></select></label>");
            input(
                out,
                "Spellcraft d20 (blank for automatic methods or explicit take 10)",
                "die",
                "",
                "number",
            );
            source(out);
            checked(out,"Source confirms skill total already includes scroll-specific Use Magic Device synergy","included_scroll_synergy",false);
            input(out,"Sourced specialist Wizard modifier (-5, 0 or +2; 0 for automatic native school calculation)","school_modifier","0","number");
            checked(
                out,
                "Source confirms the specialist school adjustment is already in the skill total",
                "included_school_modifier",
                false,
            );
            checked(
                out,
                "Take 10 for Spellcraft; ignore d20 input",
                "take_ten",
                false,
            );
            checked(
                out,
                "Actual source confirms no threats or distractions outside tracked combat",
                "actual_quiet",
                false,
            );
            checked(
                out,
                "Actual access and selected automatic effect/assistance, if any, are established",
                "actual_access",
                false,
            );
            out.push_str("<button>Resolve deciphering</button></form>");
        } else if writing
            .studies
            .last()
            .is_some_and(|study| study.result.is_none() && study.abandoned.is_none())
        {
            let study = writing.studies.last().unwrap();
            out.push_str(&format!(
                "<p>Study began at {}; ready at {}; current encounter second {}.</p>",
                study.started, study.ready, d.class_play.scene.encounter.seconds
            ));
            writing_form(out, id, d, "writing_study_complete", key);
            input(
                out,
                "Comprehension Spellcraft d20 (ignored for take 10)",
                "die",
                "",
                "number",
            );
            source(out);
            checked(out, "Take 10 for comprehension", "take_ten", false);
            checked(
                out,
                "Source confirms no threats or distractions outside tracked combat",
                "actual_quiet",
                false,
            );
            input(out,"Sourced specialist modifier (-5, 0 or +2; 0 for automatic native school calculation)","school_modifier","0","number");
            checked(
                out,
                "Source confirms the specialist school adjustment is already in the skill total",
                "included_school_modifier",
                false,
            );
            checked(
                out,
                "An actual study day with source access has been completed",
                "actual_day_study",
                false,
            );
            out.push_str("<button>Resolve comprehension</button></form>");
            writing_form(out, id, d, "writing_study_abandon", key);
            source(out);
            out.push_str("<button>Abandon study without a failed skill check</button></form>");
        } else if !writing.studies.iter().any(|study| {
            study
                .result
                .as_ref()
                .is_some_and(|result| result.understood)
        }) {
            writing_form(out, id, d, "writing_study_begin", key);
            source(out);
            checked(
                out,
                "Actual source access is established",
                "actual_access",
                false,
            );
            out.push_str("<button>Begin actual study day</button></form>");
        } else if let Some(copy) = writing
            .inscriptions
            .last()
            .filter(|copy| copy.completed.is_none() && copy.abandoned.is_none())
        {
            let reserved = copy.reserved_material_value_cp();
            out.push_str(&format!("<p>Inscription in {}: began {}, ready {}; {} book pages and materials worth {}.{:02} gp reserved.</p>",escape(&copy.book),copy.started,copy.ready,copy.pages,reserved/100,reserved%100));
            writing_form(out, id, d, "writing_inscription_complete", key);
            source(out);
            checked(out,"The separate 24-hour inscription was actually completed with source and receiving-book access","actual_writing_and_access",false);
            out.push_str(
                "<button>Complete inscription and record the unprepared spell</button></form>",
            );
            writing_form(out, id, d, "writing_inscription_abandon", key);
            input(
                out,
                "Actual materials already consumed, value in gp",
                "consumed_gp",
                "",
                "text",
            );
            input(
                out,
                "Actual physical book pages spoiled",
                "spoiled_pages",
                "",
                "number",
            );
            source(out);
            checked(
                out,
                "These are actual consumed materials and spoiled pages",
                "actual_consumption",
                false,
            );
            out.push_str(
                "<button>Abandon inscription and return unused reservation</button></form>",
            );
        } else if writing
            .inscriptions
            .iter()
            .any(|copy| copy.completed.is_some())
        {
            out.push_str("<p>Native inscription completed. The copied spell is recorded unprepared; consumed materials are not charged again. This source spellbook remains intact.</p>");
        } else {
            out.push_str("<p>Comprehension succeeded. New-spell inscription uses a separate 24-hour period and actual standard materials. Use the separate reconstruction controls below for already-known spells. Special cost waivers remain unsupported.</p>");
            writing_form(out, id, d, "writing_inscription_begin", key);
            input(out, "Receiving physical book identity", "book", "", "text");
            source(out);
            checked(
                out,
                "Actual access to the source and receiving physical book is established",
                "actual_access",
                false,
            );
            out.push_str("<button>Begin inscription and reserve materials/pages</button></form>");
        }
        if writing.deciphered && !writing.scroll {
            writing_form(out, id, d, "writing_borrowed_prepare", key);
            input(
                out,
                "Preparation Spellcraft d20 (ignored for take 10)",
                "die",
                "",
                "number",
            );
            source(out);
            checked(out, "Take 10 for this preparation check", "take_ten", false);
            checked(
                out,
                "Source confirms no threats or distractions outside tracked combat",
                "actual_quiet",
                false,
            );
            input(out,"Sourced specialist modifier (-5, 0 or +2; 0 for automatic native school calculation)","school_modifier","0","number");
            checked(
                out,
                "Source confirms the specialist school adjustment is already in the skill total",
                "included_school_modifier",
                false,
            );
            checked(out,"Actual rest, preparation time, readable borrowed-book access and preparation conditions are established","actual_preparation",false);
            out.push_str("<button>Attempt one additional prepared copy from this borrowed book</button></form>");
        }
        for study in &writing.studies {
            if let Some(result) = &study.result {
                out.push_str(&format!(
                    "<p>Study result: {} vs DC {}, understood {}; actual ranks {}. {}</p>",
                    result.total,
                    result.dc,
                    result.understood,
                    result.ranks,
                    escape(&result.source)
                ));
            }
        }
    }
    for attempt in &d.class_play.arcane.wu_jen_borrowed_preparations {
        out.push_str(&format!(
            "<p>Borrowed preparation: {} from {}, at {}; Spellcraft {} vs DC {}, passed {}. {}</p>",
            escape(&attempt.spell),
            escape(&attempt.document),
            attempt.seconds,
            attempt.total,
            attempt.dc,
            attempt.passed,
            escape(&attempt.source)
        ));
    }
    out.push_str("<h4>Reconstruct or duplicate an existing spellbook entry</h4><p>Prepared-memory reconstruction takes 24 hours per spell and materials worth 100 gp per page. Duplicating your own accessible book takes 12 hours per spell and 50 gp per page. Both procedures require an ordinary unspent prepared copy at completion and consume that copy without casting it. Cantrips occupy one page.</p>");
    begin(
        out,
        id,
        d.class_play.revision,
        "writing_reconstruction_begin",
    );
    for (label, key) in [
        ("Unique reconstruction ID", "writing_id"),
        ("Already-known Wu Jen spell", "spell"),
        ("Receiving physical book identity", "book"),
        (
            "Original own book identity (blank for prepared-memory reconstruction)",
            "original_book",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    source(out);
    checked(
        out,
        "Actual receiving-book and required source access are established",
        "actual_access",
        false,
    );
    out.push_str("<button>Begin reconstruction and reserve materials/pages</button></form>");
    for (key, work) in &d.class_play.arcane.wu_jen_book_reconstructions {
        let mode = match &work.mode {
            pcgen_core::magic::SpellbookReconstructionMode::PreparedMemory => {
                "Prepared memory".to_owned()
            }
            pcgen_core::magic::SpellbookReconstructionMode::DuplicateBook { source_book } => {
                format!("Duplicate own book: {source_book}")
            }
        };
        out.push_str(&format!("<p>{}: {} into {}; {}; ready at {}; {} pages, materials worth {}.{:02} gp. Source: {}</p>",escape(key),escape(&work.spell.name),escape(work.spell.book.as_deref().unwrap_or("Missing book")),escape(&mode),work.ready,work.pages,work.material_cp/100,work.material_cp%100,escape(&work.source)));
        if let Some(done) = &work.completed {
            out.push_str(&format!(
                "<p>Completed at {}; one prepared copy consumed. {}</p>",
                done.seconds,
                escape(&done.source)
            ));
        } else if let Some((seconds, evidence, consumed, spoiled)) = &work.abandoned {
            out.push_str(&format!(
                "<p>Abandoned at {}; materials consumed {}.{:02} gp; {} pages spoiled. {}</p>",
                seconds,
                consumed / 100,
                consumed % 100,
                spoiled,
                escape(evidence)
            ));
        } else {
            writing_form(out, id, d, "writing_reconstruction_complete", key);
            source(out);
            checked(
                out,
                "The actual writing period and required source/receiving-book access are complete",
                "actual_work_and_access",
                false,
            );
            out.push_str("<button>Complete writing and consume one prepared copy</button></form>");
            writing_form(out, id, d, "writing_reconstruction_abandon", key);
            input(
                out,
                "Actual materials consumed, value in gp",
                "consumed_gp",
                "",
                "text",
            );
            input(
                out,
                "Actual physical pages spoiled",
                "spoiled_pages",
                "",
                "number",
            );
            source(out);
            checked(
                out,
                "These material and page losses actually occurred",
                "actual_loss",
                false,
            );
            out.push_str("<button>Abandon and return unused materials</button></form>");
        }
    }
    out.push_str("<p>Failed deciphering retries use the actual next-day resource reset and follow the physical document, even under another registration ID. Successful deciphering is shared by registrations of that same writing. Failed learning requires another full Spellcraft rank, not a temporary skill bonus. Automatic deciphering records external resolution; it does not cast Read Magic for free.</p></details>");
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    if value(f, "op")? == "writing_ink_supply" {
        return e.supply_spellbook_material_value(
            d,
            value(f, "event")?,
            material_value(value(f, "value_gp")?)?,
            value(f, "source")?,
            f.contains_key("actual_materials"),
        );
    }
    let id = value(f, "writing_id")?;
    let source = value(f, "source")?;
    match value(f, "op")? {
        "writing_reconstruction_begin" => e.begin_wu_jen_book_reconstruction(
            d,
            id,
            value(f, "spell")?,
            value(f, "book")?,
            f.get("original_book")
                .map(String::as_str)
                .filter(|book| !book.trim().is_empty()),
            source,
            f.contains_key("actual_access"),
        ),
        "writing_reconstruction_abandon" => e.abandon_wu_jen_book_reconstruction(
            d,
            id,
            material_value(value(f, "consumed_gp")?)?,
            number(f, "spoiled_pages")?,
            source,
            f.contains_key("actual_loss"),
        ),
        "writing_register" => e.register_wu_jen_writing(
            d,
            id,
            value(f, "spell")?,
            value(f, "document")?,
            f.contains_key("scroll"),
            source,
            f.contains_key("actual_document"),
        ),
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
                id,
                die,
                if method == "spellcraft" {
                    None
                } else {
                    Some(method)
                },
                !f.contains_key("actual_quiet"),
                f.contains_key("included_scroll_synergy"),
                f.get("school_modifier")
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| {
                        value
                            .parse::<i32>()
                            .map_err(|_| "Invalid specialist modifier")
                    })
                    .transpose()?
                    .unwrap_or(0),
                f.contains_key("included_school_modifier"),
                source,
                f.contains_key("actual_access"),
            )
        }
        "writing_study_begin" => {
            e.begin_wu_jen_spell_study(d, id, source, f.contains_key("actual_access"))
        }
        "writing_study_complete" => e.complete_wu_jen_spell_study_check(
            d,
            id,
            if f.contains_key("take_ten") {
                None
            } else {
                Some(number(f, "die")?)
            },
            !f.contains_key("actual_quiet"),
            f.get("school_modifier")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse::<i32>()
                        .map_err(|_| "Invalid specialist modifier")
                })
                .transpose()?
                .unwrap_or(0),
            f.contains_key("included_school_modifier"),
            source,
            f.contains_key("actual_day_study"),
        ),
        "writing_study_abandon" => e.abandon_wu_jen_spell_study(d, id, source),
        "writing_inscription_begin" => e.begin_wu_jen_inscription(
            d,
            id,
            value(f, "book")?,
            source,
            f.contains_key("actual_access"),
        ),
        "writing_inscription_abandon" => e.abandon_wu_jen_inscription_value(
            d,
            id,
            material_value(value(f, "consumed_gp")?)?,
            number(f, "spoiled_pages")?,
            source,
            f.contains_key("actual_consumption"),
        ),
        _ => Err("Unknown magical-writing operation".into()),
    }
}
