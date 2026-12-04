use super::{
    forms::{begin, check, input, number, value},
    ui::escape,
};
use pcgen_core::{class_play::*, magic::SpellRule};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::{collections::BTreeMap, fmt::Write};
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let track = super::character_context::first_casting_track(engine, d);
    out.push_str("<section id=\"items\"><h2>Spell-trigger inventory</h2><p>One item, one charge pool. Each power has its own base cost. Select a power and any acquired Incantatrix metamagic; normal activation needs no crafting feat.</p>");
    out.push_str("<details><summary>Read ordinary text</summary><p>For plain text in a known language. Physical access, illumination and actual reading time require source evidence; magical writing uses its separate decipher workflow.</p>");
    begin(out, id, d.class_play.revision, "ordinary_reading");
    for (label, key) in [
        ("Unique reading event", "event"),
        ("Actual physical document or section", "document"),
        ("Written language", "language"),
        (
            "Actual ordinary text, access, time and illumination source",
            "source",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    check(
        out,
        "Actual ordinary text read under the recorded conditions",
        "actual_reading",
    );
    out.push_str("<button>Record ordinary reading</button></form></details>");
    if d.level_in_class("Wizard") == 1 && d.class_play.arcane.wizard_specialization.is_none() {
        begin(out, id, d.class_play.revision, "wizard_specialization");
        input(
            out,
            "Specialty school (blank for generalist)",
            "school",
            "",
            "text",
        );
        input(
            out,
            "Prohibited schools separated by semicolons",
            "prohibited",
            "",
            "text",
        );
        input(
            out,
            "Actual permanent Wizard-1 selection source",
            "source",
            "",
            "text",
        );
        check(
            out,
            "Actual initial generalist/specialist choice before book spells",
            "actual_acquisition",
        );
        out.push_str("<button>Record permanent Wizard school choice</button></form>");
    }
    if d.level_in_class("Wizard") >= 2
        && !d
            .class_play
            .arcane
            .wizard_level_books
            .contains_key(&d.level_in_class("Wizard"))
    {
        begin(out, id, d.class_play.revision, "wizard_level_book");
        input(
            out,
            "Actual receiving physical spellbook",
            "book",
            "",
            "text",
        );
        input(
            out,
            "Two new Wizard spells separated by a semicolon",
            "spells",
            "",
            "text",
        );
        input(
            out,
            "Actual Wizard-level acquisition and book-access source",
            "source",
            "",
            "text",
        );
        check(
            out,
            "Actual new Wizard-level acquisition with receiving-book access",
            "actual_acquisition",
        );
        out.push_str("<button>Acquire two Wizard-level book spells</button></form>");
    }
    if d.level_in_class("Wizard") == 1 && d.class_play.arcane.wizard_initial_book.is_none() {
        begin(out, id, d.class_play.revision, "wizard_initial_book");
        input(out, "Actual initial physical spellbook", "book", "", "text");
        input(
            out,
            "First-level spell choices separated by semicolons",
            "spells",
            "",
            "text",
        );
        input(
            out,
            "Actual Wizard-1 acquisition source",
            "source",
            "",
            "text",
        );
        check(
            out,
            "Actual initial Wizard spellbook acquisition",
            "actual_acquisition",
        );
        out.push_str("<p>Includes accessible native cantrips and three plus Intelligence-bonus first-level choices. All entries begin unprepared.</p><button>Acquire initial Wizard spellbook</button></form>");
    }
    for class in ["Bard", "Sorcerer"]
        .into_iter()
        .filter(|class| d.level_in_class(class) > 0)
    {
        begin(out, id, d.class_play.revision, "core_spontaneous_learn");
        input(out, "Class acquisition track", "track", class, "hidden");
        input(out, "Actual new class-list spell", "spell", "", "text");
        input(
            out,
            "Known same-track spell to exchange (optional)",
            "replace",
            "",
            "text",
        );
        input(
            out,
            "Actual class-level acquisition source",
            "source",
            "",
            "text",
        );
        check(
            out,
            "Choice made at actual class-level acquisition with new spells known",
            "at_acquisition",
        );
        let _ = write!(
            out,
            "<button>Record {} known-spell choice</button></form>",
            escape(class)
        );
    }
    if !d.class_play.arcane.core_spontaneous_acquisitions.is_empty() {
        out.push_str(
            "<details><summary>Bard and Sorcerer known-spell acquisition history</summary>",
        );
        for record in &d.class_play.arcane.core_spontaneous_acquisitions {
            let old = record
                .replaced
                .as_deref()
                .unwrap_or("No exchange; additional known spell");
            let charisma = record
                .charisma
                .map(|value| value.to_string())
                .unwrap_or_else(|| "Not recorded".into());
            let quota = record
                .known_limit
                .map(|value| value.to_string())
                .unwrap_or_else(|| "Not recorded".into());
            let highest = record
                .highest_castable
                .map(|value| value.to_string())
                .unwrap_or_else(|| "Not recorded".into());
            let _=write!(out,"<p>{} level {}: learned {} (spell level {}); previous spell: {}. At acquisition: Charisma {}, known quota {}, highest castable spell level {}. Encounter second {}. Source: {}</p>",escape(&record.class_id),record.class_level,escape(&record.spell),record.spell_level,escape(old),escape(&charisma),escape(&quota),escape(&highest),record.seconds,escape(&record.source));
        }
        out.push_str("<p>Missing historical values remain unknown. These records do not refresh daily slots or grant another exchange.</p></details>");
    }
    if d.level_in_class("Cleric") > 0 && d.class_play.divine.cleric_polarity.is_none() {
        begin(out, id, d.class_play.revision, "cleric_conversion_polarity");
        out.push_str("<label>Original permanent Cleric polarity<select name=conversion_polarity><option value=cure>Cure / turn</option><option value=inflict>Inflict / rebuke</option></select></label>");
        input(
            out,
            "Actual original acquisition source",
            "source",
            "",
            "text",
        );
        check(
            out,
            "Actual original permanent polarity established",
            "actual_polarity",
        );
        out.push_str("<button>Record original Cleric polarity</button></form>");
    }
    if d.level_in_class("Barbarian") > 0 {
        match engine.ordinary_language_literacy(d) {
            Ok(true)=>out.push_str("<p>Ordinary-language literacy: available for languages actually spoken. This does not decipher magical writing.</p>"),
            Ok(false)=>{
                out.push_str("<details><summary>Barbarian literacy purchase</summary><p>Requires two actually paid skill points. Per-level budget accounting remains external.</p>");
                begin(out,id,d.class_play.revision,"barbarian_literacy");
                input(out,"Actual acquisition and skill-point payment source","source","","text");
                check(out,"Two actual skill points paid and reserved outside skill-rank allocations","actual_payment");
                out.push_str("<button>Record literacy acquisition</button></form></details>");
            },
            Err(error)=>{let _=write!(out,"<p>Literacy unavailable: {}</p>",escape(&error));},
        }
    }
    if let Err(error) = engine.magic_domain_device_wizard_level_checked(d) {
        let _=write!(out,"<p>Magic-domain device role unavailable: {}. Record its explicit effective-level ruling in the character editor.</p>",escape(&error));
    }
    if let Some(level) = engine.magic_domain_device_wizard_level(d) {
        let _=write!(out,"<p>Magic domain: effective Wizard device-use level {level}. For ordinary Wizard-list wand or staff use, enter Wizard as the user casting track. This grants no Wizard spells or slots; scroll equivalence and special modifier combinations remain unfinished.</p>");
    }
    out.push_str("<details><summary>Magic-domain arcane scroll registration and eligibility</summary><p>Registration and qualification only; activation, disruption and mishaps are not yet implemented.</p>");
    begin(
        out,
        id,
        d.class_play.revision,
        "magic_domain_scroll_register",
    );
    for (label, key) in [
        ("Unique scroll identity", "scroll_id"),
        ("Registered exact inscription ID", "inscription"),
        ("Actual unmodified Wizard scroll spell", "scroll_spell"),
        ("Actual physical scroll source", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    input(
        out,
        "Actual scroll caster level",
        "scroll_cl",
        "1",
        "number",
    );
    check(
        out,
        "Actual arcane scroll identity and contents established",
        "actual_scroll",
    );
    out.push_str("<button>Register one physical scroll spell</button></form>");
    for (scroll_id, scroll) in &d.class_play.arcane.magic_domain_scrolls {
        let status=match engine.magic_domain_scroll_eligibility(d,scroll_id) {Ok(check)=>format!("effective Wizard level {}, required Intelligence {}, activation caster-level check DC {:?}",check.effective_wizard_level,check.required_intelligence,check.caster_level_check_dc),Err(error)=>error};
        let _ = write!(
            out,
            "<p>{}: {} (CL {}). {}. This is not activation.</p>",
            escape(scroll_id),
            escape(&scroll.spell),
            scroll.caster_level,
            escape(&status)
        );
    }
    begin(out, id, d.class_play.revision, "scroll_creator_decipher");
    input(out, "Registered scroll identity", "scroll_id", "", "text");
    input(
        out,
        "Actual creator of this physical writing",
        "creator",
        "",
        "text",
    );
    input(
        out,
        "Creator identity, presence and assistance source",
        "source",
        "",
        "text",
    );
    check(
        out,
        "Actual creator on hand helping with visible accessible writing",
        "actual_creator",
    );
    out.push_str("<button>Decipher with creator · full-round reading</button></form>");
    begin(out, id, d.class_play.revision, "scroll_spellcraft_decipher");
    input(out, "Registered scroll identity", "scroll_id", "", "text");
    input(
        out,
        "Actual Spellcraft d20 (ignored when taking 10)",
        "die",
        "1",
        "number",
    );
    check(
        out,
        "Source confirms skill total already includes scroll-specific Use Magic Device synergy",
        "included_scroll_synergy",
    );
    check(
        out,
        "Take 10 using ordinary ranks; no rolled Bardic Knack substitution",
        "take_ten",
    );
    check(
        out,
        "Source confirms no threats or distractions outside tracked combat",
        "actual_quiet",
    );
    input(
        out,
        "Legacy school modifier (-5, 0 or +2; native choice calculates automatically)",
        "school_modifier",
        "0",
        "number",
    );
    check(
        out,
        "Source confirms specialist school adjustment already included in skill total",
        "included_school_modifier",
    );
    input(
        out,
        "Actual access, illumination and school-modifier source",
        "source",
        "",
        "text",
    );
    check(
        out,
        "Actual visible writing and uninterrupted full-round reading",
        "actual_reading",
    );
    out.push_str("<button>Spend full-round Spellcraft decipher attempt</button></form><p>Retries use encounter-clock days of 86400 seconds. Read Magic remains a separate method. This does not activate the scroll.</p>");
    out.push_str("</details>");
    if let Ok(presets) = pcgen_engine::item_casting::item_templates() {
        out.push_str("<details><summary>Add a standard wand or staff</summary>");
        begin(out, id, d.class_play.revision, "register_preset");
        input(out, "Item ID", "item", "", "text");
        input(out, "User casting track", "item_track", &track, "text");
        out.push_str("<label>SRD item<select name=\"preset\">");
        for key in presets.keys() {
            let _ = write!(out, "<option>{}</option>", escape(key));
        }
        out.push_str(
            "</select></label><button>Register SRD item · 50 charges</button></form></details>",
        );
    }
    out.push_str("<details><summary>Custom wand or staff</summary>");
    begin(out, id, d.class_play.revision, "register_trigger");
    input(out, "Item ID", "item", "", "text");
    out.push_str("<label>Item type<select name=\"kind\"><option value=\"staff\">Staff</option><option value=\"wand\">Wand</option></select></label>");
    input(out, "Item caster level", "item_cl", "8", "number");
    input(out, "User casting track", "item_track", &track, "text");
    input(out, "Shared remaining charges", "charges", "50", "number");
    for i in 0..8 {
        let _ = write!(
            out,
            "<fieldset><legend>Power {} · blank spell ignores row</legend>",
            i + 1
        );
        input(out, "Spell", &format!("spell_{i}"), "", "text");
        input(out, "Creation list", &format!("list_{i}"), "Wizard", "text");
        input(out, "Base charges", &format!("cost_{i}"), "1", "number");
        input(
            out,
            "Stored Heighten level (optional)",
            &format!("heighten_{i}"),
            "",
            "number",
        );
        out.push_str("</fieldset>");
    }
    out.push_str("<button>Register item</button></form></details>");
    for (key, item) in &d.class_play.scene.resources.trigger_items {
        begin(out, id, d.class_play.revision, "use_trigger");
        let _=write!(out,"<div class=\"effect-card\"><h3>{}</h3><p>{:?} · CL {} · <strong>{} shared charges</strong></p><input type=\"hidden\" name=\"item\" value=\"{}\"><label>Power<select name=\"power\">",escape(key),item.kind,item.caster_level,item.charges,escape(key));
        for (power, p) in &item.powers {
            let _ = write!(
                out,
                "<option value=\"{}\">{} · {} base charge(s)</option>",
                escape(power),
                escape(&p.spell),
                p.base_charges
            );
        }
        out.push_str("</select></label><details><summary>Incantatrix metamagic</summary><fieldset><legend>Applied together; leave empty for normal activation</legend>");
        for rule in [
            "empower",
            "maximize",
            "extend",
            "enlarge",
            "widen",
            "quicken",
            "silent",
            "still",
            "persistent",
        ] {
            check(out, rule, &format!("meta_{rule}"));
        }
        out.push_str("</fieldset></details><button>Activate selected power</button></div></form>");
    }
    out.push_str("</section>");
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "register_preset" => {
            let mut item = pcgen_engine::item_casting::item_templates()?
                .get(value(f, "preset")?)
                .cloned()
                .ok_or("Unknown item template")?;
            item.casting_track = value(f, "item_track")?.into();
            e.register_trigger_item(d, value(f, "item")?, item)
        }
        "register_trigger" => {
            let mut powers = BTreeMap::new();
            for i in 0..8 {
                let spell = value(f, &format!("spell_{i}"))?;
                if spell.trim().is_empty() {
                    continue;
                }
                let h = value(f, &format!("heighten_{i}"))?;
                powers.insert(
                    format!("power-{}", i + 1),
                    TriggerPower {
                        spell: spell.into(),
                        spell_list: value(f, &format!("list_{i}"))?.into(),
                        base_charges: number(f, &format!("cost_{i}"))?,
                        heightened_level: if h.is_empty() {
                            None
                        } else {
                            Some(h.parse().map_err(|_| "Invalid stored Heighten level")?)
                        },
                    },
                );
            }
            e.register_trigger_item(
                d,
                value(f, "item")?,
                TriggerItem {
                    powers,
                    kind: serde_json::from_value(serde_json::Value::String(
                        value(f, "kind")?.into(),
                    ))
                    .map_err(|_| "Unknown item kind")?,
                    caster_level: number(f, "item_cl")?,
                    casting_track: value(f, "item_track")?.into(),
                    charges: number(f, "charges")?,
                },
            )
        }
        "use_trigger" => {
            let meta = f
                .keys()
                .filter_map(|k| k.strip_prefix("meta_"))
                .map(|s| {
                    serde_json::from_value::<SpellRule>(serde_json::Value::String(s.into()))
                        .map_err(|_| "Invalid metamagic".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            e.use_trigger_item(d, value(f, "item")?, value(f, "power")?, meta)
        }
        _ => Err("Unknown item action".into()),
    }
}
