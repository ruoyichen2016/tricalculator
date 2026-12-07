use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption},
    forms::{number, value, FormError, FormResult},
};
use pcgen_core::{class_play::*, magic::SpellRule};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const CLERIC_POLARITIES: &[(&str, &str)] =
    &[("cure", "Cure / turn"), ("inflict", "Inflict / rebuke")];

const TRIGGER_KINDS: &[(&str, &str)] = &[("staff", "Staff"), ("wand", "Wand")];

const METAMAGIC_RULES: [&str; 9] = [
    "empower",
    "maximize",
    "extend",
    "enlarge",
    "widen",
    "quicken",
    "silent",
    "still",
    "persistent",
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let track = super::character_context::first_casting_track(engine, d);
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.section(
        "items",
        "Spell-trigger inventory",
        "One item, one charge pool. Each power has its own base cost. Select a power and any acquired Incantatrix metamagic; normal activation needs no crafting feat.",
        |ui| {
            render_reading_and_wizard(ui, d);
            render_spontaneous_cleric_and_literacy(ui, d, engine);
            render_magic_domain_and_scrolls(ui, d, engine);
            render_trigger_items(ui, d, &track);
        },
    );
}

fn render_reading_and_wizard(ui: &mut FormCtx<'_>, d: &CharacterDraft) {
    ui.details_form(
        "Read ordinary text",
        "For plain text in a known language. Physical access, illumination and actual reading time require source evidence; magical writing uses its separate decipher workflow.",
        FormSpec::new("ordinary_reading", "Record ordinary reading").defs(&[
            F::Text("Unique reading event", "event"),
            F::Text("Actual physical document or section", "document"),
            F::Text("Written language", "language"),
            F::Text(
                "Actual ordinary text, access, time and illumination source",
                "source",
            ),
            F::Check(
                "Actual ordinary text read under the recorded conditions",
                "actual_reading",
            ),
        ]),
    );
    if d.level_in_class("Wizard") == 1 && d.class_play.arcane.wizard_specialization.is_none() {
        ui.form_defs(
            "wizard_specialization",
            "Record permanent Wizard school choice",
            &[
                F::Text("Specialty school (blank for generalist)", "school"),
                F::Text("Prohibited schools separated by semicolons", "prohibited"),
                F::Text("Actual permanent Wizard-1 selection source", "source"),
                F::Check(
                    "Actual initial generalist/specialist choice before book spells",
                    "actual_acquisition",
                ),
            ],
        );
    }
    if d.level_in_class("Wizard") >= 2
        && !d
            .class_play
            .arcane
            .wizard_level_books
            .contains_key(&d.level_in_class("Wizard"))
    {
        ui.form_defs(
            "wizard_level_book",
            "Acquire two Wizard-level book spells",
            &[
                F::Text("Actual receiving physical spellbook", "book"),
                F::Text("Two new Wizard spells separated by a semicolon", "spells"),
                F::Text(
                    "Actual Wizard-level acquisition and book-access source",
                    "source",
                ),
                F::Check(
                    "Actual new Wizard-level acquisition with receiving-book access",
                    "actual_acquisition",
                ),
            ],
        );
    }
    if d.level_in_class("Wizard") == 1 && d.class_play.arcane.wizard_initial_book.is_none() {
        ui.form(
            FormSpec::new("wizard_initial_book", "Acquire initial Wizard spellbook")
                .defs(&[
                    F::Text("Actual initial physical spellbook", "book"),
                    F::Text("First-level spell choices separated by semicolons", "spells"),
                    F::Text("Actual Wizard-1 acquisition source", "source"),
                    F::Check(
                        "Actual initial Wizard spellbook acquisition",
                        "actual_acquisition",
                    ),
                ])
                .footer("Includes accessible native cantrips and three plus Intelligence-bonus first-level choices. All entries begin unprepared."),
        );
    }
}

fn render_spontaneous_cleric_and_literacy(
    ui: &mut FormCtx<'_>,
    d: &CharacterDraft,
    engine: &Engine,
) {
    for class in ["Bard", "Sorcerer"]
        .into_iter()
        .filter(|class| d.level_in_class(class) > 0)
    {
        ui.form(
            FormSpec::new(
                "core_spontaneous_learn",
                format!("Record {class} known-spell choice"),
            )
            .hidden("track", class)
            .defs(&[
                F::Text("Actual new class-list spell", "spell"),
                F::Text("Known same-track spell to exchange (optional)", "replace"),
                F::Text("Actual class-level acquisition source", "source"),
                F::Check(
                    "Choice made at actual class-level acquisition with new spells known",
                    "at_acquisition",
                ),
            ]),
        );
    }
    if !d.class_play.arcane.core_spontaneous_acquisitions.is_empty() {
        ui.details("Bard and Sorcerer known-spell acquisition history", |ui| {
            ui.status_items(
                d.class_play
                    .arcane
                    .core_spontaneous_acquisitions
                    .iter()
                    .map(|record| {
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
                        format!(
                            "{} level {}: learned {} (spell level {}); previous spell: {}. At acquisition: Charisma {}, known quota {}, highest castable spell level {}. Encounter second {}. Source: {}",
                            record.class_id,
                            record.class_level,
                            record.spell,
                            record.spell_level,
                            old,
                            charisma,
                            quota,
                            highest,
                            record.seconds,
                            record.source
                        )
                    }),
            );
            ui.p("Missing historical values remain unknown. These records do not refresh daily slots or grant another exchange.");
        });
    }
    if d.level_in_class("Cleric") > 0 && d.class_play.divine.cleric_polarity.is_none() {
        ui.form_defs(
            "cleric_conversion_polarity",
            "Record original Cleric polarity",
            &[
                F::Sel(
                    "Original permanent Cleric polarity",
                    "conversion_polarity",
                    CLERIC_POLARITIES,
                ),
                F::Text("Actual original acquisition source", "source"),
                F::Check(
                    "Actual original permanent polarity established",
                    "actual_polarity",
                ),
            ],
        );
    }
    if d.level_in_class("Barbarian") > 0 {
        match engine.ordinary_language_literacy(d) {
            Ok(true) => ui.p("Ordinary-language literacy: available for languages actually spoken. This does not decipher magical writing."),
            Ok(false) => ui.details_form(
                "Barbarian literacy purchase",
                "Requires two actually paid skill points. Per-level budget accounting remains external.",
                FormSpec::new("barbarian_literacy", "Record literacy acquisition").defs(&[
                    F::Text("Actual acquisition and skill-point payment source", "source"),
                    F::Check(
                        "Two actual skill points paid and reserved outside skill-rank allocations",
                        "actual_payment",
                    ),
                ]),
            ),
            Err(error) => ui.p(format!("Literacy unavailable: {error}")),
        }
    }
}

fn render_magic_domain_and_scrolls(ui: &mut FormCtx<'_>, d: &CharacterDraft, engine: &Engine) {
    if let Err(error) = engine.magic_domain_device_wizard_level_checked(d) {
        ui.p(format!(
            "Magic-domain device role unavailable: {error}. Record its explicit effective-level ruling in the character editor."
        ));
    }
    if let Some(level) = engine.magic_domain_device_wizard_level(d) {
        ui.p(format!(
            "Magic domain: effective Wizard device-use level {level}. For ordinary Wizard-list wand or staff use, enter Wizard as the user casting track. This grants no Wizard spells or slots; scroll equivalence and special modifier combinations remain unfinished."
        ));
    }
    ui.details_wrap(
        "Magic-domain arcane scroll registration and eligibility",
        "Registration and qualification only; activation, disruption and mishaps are not yet implemented.",
        "Retries use encounter-clock days of 86400 seconds. Read Magic remains a separate method. This does not activate the scroll.",
        |ui| {
            ui.form_defs(
                "magic_domain_scroll_register",
                "Register one physical scroll spell",
                &[
                    F::Text("Unique scroll identity", "scroll_id"),
                    F::Text("Registered exact inscription ID", "inscription"),
                    F::Text("Actual unmodified Wizard scroll spell", "scroll_spell"),
                    F::Text("Actual physical scroll source", "source"),
                    F::NumVal("Actual scroll caster level", "scroll_cl", "1"),
                    F::Check(
                        "Actual arcane scroll identity and contents established",
                        "actual_scroll",
                    ),
                ],
            );
            ui.status_items(
                d.class_play
                    .arcane
                    .magic_domain_scrolls
                    .iter()
                    .map(|(scroll_id, scroll)| {
                        let status = match engine.magic_domain_scroll_eligibility(d, scroll_id) {
                            Ok(check) => format!(
                                "effective Wizard level {}, required Intelligence {}, activation caster-level check DC {:?}",
                                check.effective_wizard_level,
                                check.required_intelligence,
                                check.caster_level_check_dc
                            ),
                            Err(error) => error.to_string(),
                        };
                        format!(
                            "{scroll_id}: {} (CL {}). {status}. This is not activation.",
                            scroll.spell, scroll.caster_level
                        )
                    }),
            );
            ui.form_defs(
                "scroll_creator_decipher",
                "Decipher with creator · full-round reading",
                &[
                    F::Text("Registered scroll identity", "scroll_id"),
                    F::Text("Actual creator of this physical writing", "creator"),
                    F::Text("Creator identity, presence and assistance source", "source"),
                    F::Check(
                        "Actual creator on hand helping with visible accessible writing",
                        "actual_creator",
                    ),
                ],
            );
            ui.form_defs(
                "scroll_spellcraft_decipher",
                "Spend full-round Spellcraft decipher attempt",
                &[
                    F::Text("Registered scroll identity", "scroll_id"),
                    F::NumVal(
                        "Actual Spellcraft d20 (ignored when taking 10)",
                        "die",
                        "1",
                    ),
                    F::Check(
                        "Source confirms skill total already includes scroll-specific Use Magic Device synergy",
                        "included_scroll_synergy",
                    ),
                    F::Check(
                        "Take 10 using ordinary ranks; no rolled Bardic Knack substitution",
                        "take_ten",
                    ),
                    F::Check(
                        "Source confirms no threats or distractions outside tracked combat",
                        "actual_quiet",
                    ),
                    F::NumVal(
                        "Legacy school modifier (-5, 0 or +2; native choice calculates automatically)",
                        "school_modifier",
                        "0",
                    ),
                    F::Check(
                        "Source confirms specialist school adjustment already included in skill total",
                        "included_school_modifier",
                    ),
                    F::Text("Actual access, illumination and school-modifier source", "source"),
                    F::Check(
                        "Actual visible writing and uninterrupted full-round reading",
                        "actual_reading",
                    ),
                ],
            );
        },
    );
}

fn render_trigger_items(ui: &mut FormCtx<'_>, d: &CharacterDraft, track: &str) {
    if let Ok(presets) = pcgen_engine::item_casting::item_templates() {
        ui.details_form(
            "Add a standard wand or staff",
            "",
            FormSpec::new("register_preset", "Register SRD item · 50 charges")
                .text("Item ID", "item", "")
                .text("User casting track", "item_track", track)
                .select_values("SRD item", "preset", presets.keys(), None),
        );
    }
    ui.details_form(
        "Custom wand or staff",
        "",
        FormSpec::new("register_trigger", "Register item")
            .defs(&[
                F::Text("Item ID", "item"),
                F::Sel("Item type", "kind", TRIGGER_KINDS),
                F::NumVal("Item caster level", "item_cl", "8"),
            ])
            .text("User casting track", "item_track", track)
            .number("Shared remaining charges", "charges", "50")
            .for_each(0..8, |f, i| {
                f.fieldset(format!("Power {} · blank spell ignores row", i + 1), |g| {
                    g.suffixed(
                        &format!("_{i}"),
                        &[
                            F::Text("Spell", "spell"),
                            F::TextVal("Creation list", "list", "Wizard"),
                            F::NumVal("Base charges", "cost", "1"),
                            F::Num("Stored Heighten level (optional)", "heighten"),
                        ],
                    )
                })
            }),
    );
    for (key, item) in &d.class_play.scene.resources.trigger_items {
        ui.form(
            FormSpec::new("use_trigger", "Activate selected power")
                .class("effect-card")
                .heading(key)
                .hidden("item", key)
                .note(format!(
                    "{:?} · CL {} · {} shared charges",
                    item.kind, item.caster_level, item.charges
                ))
                .select(
                    "Power",
                    "power",
                    item.powers.iter().map(|(power, p)| {
                        SelectOption::new(
                            power,
                            format!("{} · {} base charge(s)", p.spell, p.base_charges),
                        )
                    }),
                )
                .details("Incantatrix metamagic", |g| {
                    g.fieldset("Applied together; leave empty for normal activation", |g| {
                        g.for_each(METAMAGIC_RULES, |g, rule| {
                            g.check(rule, format!("meta_{rule}"))
                        })
                    })
                }),
        );
    }
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "register_preset" => {
            let mut item = pcgen_engine::item_casting::item_templates()?
                .get(value(f, "preset")?)
                .cloned()
                .ok_or_else(|| FormError::invalid_field("Unknown item template"))?;
            item.casting_track = value(f, "item_track")?.into();
            Ok(e.register_trigger_item(d, value(f, "item")?, item)?)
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
                            Some(h.parse().map_err(|_| {
                                FormError::invalid_field("Invalid stored Heighten level")
                            })?)
                        },
                    },
                );
            }
            Ok(e.register_trigger_item(
                d,
                value(f, "item")?,
                TriggerItem {
                    powers,
                    kind: serde_json::from_value(serde_json::Value::String(
                        value(f, "kind")?.into(),
                    ))
                    .map_err(|_| FormError::invalid_field("Unknown item kind"))?,
                    caster_level: number(f, "item_cl")?,
                    casting_track: value(f, "item_track")?.into(),
                    charges: number(f, "charges")?,
                },
            )?)
        }
        "use_trigger" => {
            let meta = f
                .keys()
                .filter_map(|k| k.strip_prefix("meta_"))
                .map(|s| {
                    serde_json::from_value::<SpellRule>(serde_json::Value::String(s.into()))
                        .map_err(|_| FormError::invalid_field("Invalid metamagic"))
                })
                .collect::<FormResult<Vec<_>>>()?;
            Ok(e.use_trigger_item(d, value(f, "item")?, value(f, "power")?, meta)?)
        }
        _ => Err(FormError::invalid_field("Unknown item action")),
    }
}
