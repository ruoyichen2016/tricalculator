//! Core class resources, cast-and-record, native illumination, Sacred Exorcist,
//! Incantatrix metamagic, Eldritch Tapestry, and scroll/reading forms.

use super::super::form_spec::{
    FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption, StatusList, TableSpec,
};
use super::super::forms::{number, value, FormError, FormResult};
use super::serde_form::{
    append_tapestry_targets, checkbox, deserialize_form, from_str, opt_from_str, parse_enum,
    parse_targets, roll,
};
use pcgen_core::magic::{
    CastRequest, ClassActionRequest, FeatureResolution, MetamagicRequest, SpellRule,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::de::{self, IntoDeserializer};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const REFRESH_PERIODS: &[(&str, &str)] = &[
    ("day", "New daily ability period"),
    ("week", "New weekly ability period"),
    (
        "spells",
        "Spells recovered after required rest / preparation",
    ),
];
const ILLUMINATION_MODES: &[(&str, &str)] = &[
    ("", "Ordinary spell delivery"),
    ("establish", "Establish illumination on an object"),
    ("dispel", "Dispel one opposing illumination effect"),
];
const CLERIC_PREPARED_ORIGINS: &[(&str, &str)] = &[
    (
        "",
        "Ordinary casting (uses recorded ordinary origin when available)",
    ),
    ("ordinary", "Recorded ordinary slot"),
    ("domain", "Recorded domain slot"),
];
const DOMAIN_SUDDEN_TIMINGS: &[(&str, &str)] = &[
    ("", "No Sudden application"),
    ("no_delay", "No additional spontaneous delay"),
    ("delay", "Apply spontaneous delay"),
];
const FAMILIAR_SPELL_DELIVERY: &[(&str, &str)] = &[
    ("", "Ordinary casting"),
    ("share_self", "Cast on self and share within five feet"),
    (
        "personal_instead",
        "Cast Personal spell on familiar by touch instead",
    ),
];
const COMPANION_SPELL_DELIVERY: &[(&str, &str)] = &[
    ("", "Ordinary casting"),
    ("share_self", "Cast on self and share within five feet"),
    (
        "personal_instead",
        "Cast Personal spell on companion by touch instead",
    ),
];
const MOUNT_SPELL_DELIVERY: &[(&str, &str)] = &[
    ("", "Ordinary casting"),
    (
        "share_self",
        "Cast on self and share with called mount within five feet",
    ),
    (
        "personal_instead",
        "Cast Personal spell on called mount by touch instead",
    ),
];
const CAST_METAMAGIC_RULES: &[&str] = &[
    "empower", "enlarge", "extend", "maximize", "silent", "still", "widen", "quicken",
];
const INSTANT_METAMAGIC_OPTIONS: &[(&str, &str)] = &[
    ("", "None"),
    ("empower", "Empower"),
    ("enlarge", "Enlarge"),
    ("extend", "Extend"),
    ("maximize", "Maximize"),
    ("silent", "Silent"),
    ("still", "Still"),
    ("widen", "Widen"),
    ("quicken", "Quicken"),
];
const EXORCIST_TARGET_KINDS: &[(&str, &str)] = &[
    ("other", "Other"),
    ("undead", "Undead"),
    ("evil_outsider", "Evil outsider"),
];
const INCANTATRIX_MODES: &[(&str, &str)] = &[
    ("cooperative", "Cooperative Metamagic"),
    ("effect", "Metamagic Effect"),
];
const INCANTATRIX_APPLY_RULES: &[(&str, &str)] = &[
    ("extend", "Extend"),
    ("empower", "Empower"),
    ("maximize", "Maximize"),
    ("enlarge", "Enlarge"),
    ("widen", "Widen"),
    ("persistent", "Persistent"),
];
const INCANTATRIX_EXISTING_RULES: &[&str] = &[
    "extend",
    "empower",
    "maximize",
    "enlarge",
    "widen",
    "persistent",
    "silent",
    "still",
    "quicken",
];

const ILLUMINATION_FIELDS: &[F<'static>] = &[
    F::Sel("Use", "illumination_mode", ILLUMINATION_MODES),
    F::Text(
        "Illumination object actor ID (establish mode)",
        "illumination_anchor",
    ),
    F::Text(
        "Opposing illumination casting ID (dispel mode)",
        "opposing_illumination",
    ),
    F::Text(
        "Actual object contact and illumination circumstances",
        "illumination_source",
    ),
    F::Note("Supports Light, Daylight, Darkness and Deeper Darkness. The source object must be accessible within touch reach. A dispel attempt spends the casting even if the opposing spell is too powerful. Choose ordinary delivery for familiar or companion sharing."),
];
const CLERIC_ORIGIN_FIELDS: &[F<'static>] = &[
    F::Sel(
        "Prepared slot origin",
        "cleric_prepared_origin",
        CLERIC_PREPARED_ORIGINS,
    ),
    F::Text(
        "Actual prepared-slot spending source",
        "cleric_prepared_source",
    ),
];
const CLERIC_CONVERSION_FIELDS: &[F<'static>] = &[
    F::Note("Choose the resulting cure/inflict spell, or the selected domain spell if Spontaneous Domain Casting replaced that ability. Supply a prepared ordinary-slot spell of the same or higher level below; record preparation origins first. Leave blank for normal prepared casting. The selected domain's level is used even if this spell has another ordinary Cleric level. Ordinary metamagic requires a sufficiently high sacrifice and spontaneous casting time; sharing and alternate payment/delivery combinations remain unsupported."),
    F::Text("Ordinary prepared spell to surrender", "domain_sacrifice"),
    F::Text(
        "Actual conversion and payment source",
        "domain_conversion_source",
    ),
    F::Sel(
        "Sudden conversion timing ruling",
        "domain_sudden_timing",
        DOMAIN_SUDDEN_TIMINGS,
    ),
    F::Text(
        "Source of Sudden conversion-time ruling",
        "domain_sudden_source",
    ),
];
const FAMILIAR_DELIVERY_FIELDS: &[F<'static>] = &[
    F::Text(
        "Designate familiar as toucher at casting (optional actor ID)",
        "familiar_toucher",
    ),
    F::Check(
        "Master and familiar are actually in contact at the time of casting",
        "familiar_touch_contact",
    ),
    F::Note("Familiar touch delivery uses the held-touch form with actual external standard-action evidence. Ordinary corporeal unwilling targets use the familiar attack fields; exceptional defenses remain incomplete. Do not combine designation with Share Spells modes. Another master spell dissipates the assigned charge."),
    F::Sel(
        "Ordinary familiar spell delivery",
        "familiar_spell",
        FAMILIAR_SPELL_DELIVERY,
    ),
    F::Note("Share Self can include distinct animal companion and mount recipients in the same casting. Personal Instead selects one recipient."),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum CastingTapestryOp {
    DismissNativeIllumination,
    CastRecord,
    Refresh,
    AdvanceClass,
    Ability,
    MetamagicUse,
    StoreWeaving,
    ReleaseWeaving,
    CastDeafnessRoll,
    CastArcaneFailureRoll,
    GrappledCastingCheck,
    OrdinaryReading,
    ScrollCreatorDecipher,
    ScrollSpellcraftDecipher,
    MagicDomainScrollRegister,
}

/// Strongly-typed sub-dispatch for `op = "ability"`, tagged by the `"ability"` form field.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "ability", rename_all = "snake_case")]
pub(super) enum ClassAbilityForm {
    Wings {
        #[serde(deserialize_with = "from_str")]
        seconds: u32,
        #[serde(default, deserialize_with = "checkbox")]
        restricted: bool,
        #[serde(default, deserialize_with = "checkbox")]
        grappling: bool,
    },
    SacredSpell {
        spell: String,
    },
    Exorcism {
        #[serde(deserialize_with = "from_str")]
        roll: u32,
        #[serde(deserialize_with = "from_str")]
        hd: u32,
        #[serde(deserialize_with = "from_str")]
        cha: i32,
        #[serde(default)]
        victim: String,
        #[serde(default)]
        possessor: String,
    },
    Defense {
        target_kind: String,
        #[serde(default, deserialize_with = "checkbox")]
        desecrated: bool,
    },
    Tapestry {
        track: String,
        #[serde(deserialize_with = "opt_from_str")]
        roll: Option<u32>,
        #[serde(default, deserialize_with = "checkbox")]
        threatened: bool,
        #[serde(default, deserialize_with = "checkbox")]
        distracted: bool,
    },
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct RefreshForm {
    pub(super) period: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct AdvanceClassForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) seconds: u32,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct DismissIlluminationForm {
    pub(super) casting: String,
    pub(super) source: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct GrappledCastingForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) die: u32,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) components_in_hand: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) spend_repose_focus: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct MagicDomainScrollRegisterForm {
    pub(super) scroll_id: String,
    pub(super) inscription: String,
    pub(super) scroll_spell: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) scroll_cl: u32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_scroll: bool,
}

pub(super) fn render_core_casting(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    engine: &Engine,
    show_all: bool,
) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_class_resources(&mut ui, d, engine);
    render_cast_section(&mut ui, d, engine, show_all);
    if d.level_in_class("Sacred Exorcist") > 0 {
        render_sacred_exorcist(&mut ui, d);
    }
    if d.level_in_class("Incantatrix") >= 2 {
        render_incantatrix(&mut ui);
    }
}

fn render_class_resources(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine) {
    ui.section(
        "resources",
        "Class resources",
        "Saved expenditure. Daily refresh does not restore weekly abilities or end ongoing effects.",
        |ui| {
            let proficiencies = engine.class_proficiencies(d);
            if !proficiencies.is_empty() {
                ui.details("Class-granted proficiencies", |ui| {
                    StatusList::from_items(proficiencies.into_iter().map(|g| {
                        format!(
                            "Weapon groups: {} · Armor: {:?} · Shields: {:?}",
                            g.weapon_groups.join(", "),
                            g.armor,
                            g.shields
                        )
                    }))
                    .render_list(ui.out);
                });
            }
            match engine.class_resources(d) {
                Ok(resources) => {
                    let mut tbl = TableSpec::new([
                        "Ability",
                        "Period",
                        "Allowance",
                        "Spent",
                        "Remaining",
                    ])
                    .empty_message("No limited-use class abilities at this level.");
                    for r in &resources {
                        tbl = tbl.row([
                            r.key.clone(),
                            r.period.clone(),
                            r.allowance.to_string(),
                            r.spent.to_string(),
                            r.remaining.to_string(),
                        ]);
                    }
                    tbl.render(ui.out);
                    for r in resources
                        .iter()
                        .filter(|r| r.key == "Dispel Evil" || r.key == "Holy Aura")
                    {
                        ui.action_hidden(
                            "ability",
                            &format!("Use {}", r.key),
                            &[("ability", "sacred_spell"), ("spell", &r.key)],
                        );
                    }
                    if resources.iter().any(|r| r.key == "Grow Wings") {
                        ui.form(
                            FormSpec::new("ability", "Record flight time")
                                .hidden("ability", "wings")
                                .heading("Grow Wings")
                                .note("Record a completed flight interval; growing and dismissing each take a standard action.")
                                .defs(&[
                                    F::NumVal("Flight duration (seconds)", "seconds", "60"),
                                    F::Check("Wearing armor or restrictive clothing", "restricted"),
                                    F::Check("Grappling when growing wings", "grappling"),
                                ]),
                        );
                    }
                }
                Err(e) => ui.err(e.to_string()),
            }
            match engine.class_feature_values(d) {
                Ok(features) => {
                    for f in features {
                        ui.details(format!("{} · {}", f.class_id, f.name), |ui| {
                            let mut list = StatusList::new();
                            if let Some(classification) = &f.classification {
                                list.push_labeled(
                                    "Ability classification",
                                    classification.kind.label(),
                                );
                                list.push_labeled("Classification source", &classification.source);
                            } else {
                                list.push_labeled("Ability classification", "Not yet transcribed");
                            }
                            for (key, n) in f.values {
                                list.push_labeled(key.replace('_', " "), n.to_string());
                            }
                            list.render_list(ui.out);
                        });
                    }
                }
                Err(e) => ui.err(e.to_string()),
            }
            ui.form_defs(
                "refresh",
                "Refresh resources",
                &[F::Sel("Refresh period", "period", REFRESH_PERIODS)],
            );
            ui.form_defs(
                "advance_class",
                "Advance durations",
                &[F::NumVal(
                    "Seconds elapsed for tapestry and exorcism protection",
                    "seconds",
                    "60",
                )],
            );
        },
    );
}

fn render_cast_section(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine, show_all: bool) {
    let castable_tracks: Vec<String> = d
        .advancement
        .iter()
        .flat_map(|f| f.lanes.iter().map(|l| l.class_id.clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|track| engine.spell_catalog(d, track).is_ok())
        .collect();
    let has_cast_history = !d.class_play.scene.native_illumination.is_empty()
        || !d.class_play.scene.resources.slots_spent.is_empty()
        || !d.encounter_ledger.sudden_metamagic_spent_map().is_empty()
        || d.encounter_ledger.instant_metamagic_spent() > 0;
    if castable_tracks.is_empty() && !has_cast_history && show_all {
        return;
    }
    ui.section(
        "cast",
        "Cast & record",
        "Spell slots, Sudden feats and Instant Metamagic are spent from saved resources. Workbench previews do not spend resources.",
        |ui| {
            if castable_tracks.is_empty() {
                ui.empty("No spellcasting tracks are active on this character.");
            }
            for track in &castable_tracks {
                render_cast_track_form(ui, d, engine, track);
            }
            if !d.class_play.scene.native_illumination.is_empty() {
                render_native_illumination(ui, d);
            }
            render_saved_spell_expenditure(ui, d);
        },
    );
}

fn render_cast_track_form(ui: &mut FormCtx, d: &CharacterDraft, engine: &Engine, track: &str) {
    let Ok(catalog) = engine.spell_catalog(d, track) else {
        return;
    };
    let is_cleric = track.eq_ignore_ascii_case("Cleric");
    let has_familiar = d
        .class_play
        .companions
        .ordinary_familiar_health
        .keys()
        .any(|target| {
            d.class_play
                .combat
                .tactics
                .encounter_familiars
                .get(target)
                .is_some_and(|(master, _)| master == "self")
        });
    let has_companion =
        d.animal_companion.is_some() && !d.class_play.companions.animal_companion_retired;
    let has_mount = d.class_play.companions.paladin_mount.is_some();
    let has_quick_cast = engine.class_feature_values(d).is_ok_and(|fs| {
        fs.iter().any(|f| {
            f.class_id.eq_ignore_ascii_case("Duskblade")
                && f.resolution == Some(FeatureResolution::QuickCast)
        })
    });
    let has_cloaked = engine
        .class_magic_entity(track)
        .and_then(|e| e.metadata.class_magic.as_ref())
        .is_some_and(|m| m.cloaked_casting);

    let mut spell_opts: Vec<SelectOption> = catalog
        .iter()
        .filter(|s| s.known && !s.prohibited)
        .map(|s| SelectOption::new(&s.spell, format!("{} · level {}", s.spell, s.level)))
        .collect();
    if is_cleric {
        for record in d
            .class_play
            .divine
            .cleric_preparation_kinds
            .values()
            .filter(|record| {
                record.domain > 0
                    && !catalog.iter().any(|spell| {
                        spell.known
                            && !spell.prohibited
                            && spell.spell.eq_ignore_ascii_case(&record.spell)
                    })
            })
        {
            spell_opts.push(SelectOption::new(
                &record.spell,
                format!(
                    "{} · domain preparation level {} · choose recorded domain slot",
                    record.spell, record.level
                ),
            ));
        }
    }
    let mut target_opts = vec![SelectOption::new("", "No specific target")];
    target_opts.extend(d.class_play.scene.actors.keys().map(SelectOption::same));

    ui.form(
        FormSpec::new("cast_record", "Cast & spend resources")
            .hidden("track", track)
            .heading(track)
            .details("Light and darkness on an object", |g| {
                g.defs(ILLUMINATION_FIELDS)
            })
            .check(
                "Completed non-touch spell targets/includes a perceived foe (ends Walk Unseen)",
                "invisibility_attack",
            )
            .when(
                is_cleric && !d.class_play.divine.cleric_preparation_kinds.is_empty(),
                |f| f.defs(CLERIC_ORIGIN_FIELDS),
            )
            .when(is_cleric, |f| {
                f.details("Cleric spontaneous conversion payment", |g| {
                    g.defs(CLERIC_CONVERSION_FIELDS)
                })
            })
            .when(has_familiar, |f| f.defs(FAMILIAR_DELIVERY_FIELDS))
            .when(has_companion, |f| {
                f.defs(&[F::Sel(
                    "Animal companion spell delivery",
                    "companion_spell",
                    COMPANION_SPELL_DELIVERY,
                )])
            })
            .when(has_mount, |f| {
                f.defs(&[F::Sel(
                    "Special mount spell delivery",
                    "mount_spell",
                    MOUNT_SPELL_DELIVERY,
                )])
                .when(has_companion, |f| {
                    f.paragraph("Select Share Self for both recipients to pay for one casting and share independently with each. Personal Instead selects one recipient.")
                })
            })
            .select("Spell", "spell", spell_opts)
            .select("Target for Surprise Casting", "cast_target", target_opts)
            .details("Metamagic payment", |g| {
                g.for_each(CAST_METAMAGIC_RULES, |g, &rule| {
                    g.fieldset(rule, |fg| {
                        fg.check("Apply feat", format!("apply_{rule}"))
                            .check("Use Sudden feat", format!("sudden_{rule}"))
                    })
                })
                .defs(&[F::Sel(
                    "Instant Metamagic (if acquired)",
                    "instant",
                    INSTANT_METAMAGIC_OPTIONS,
                )])
            })
            .when(has_quick_cast, |f| {
                f.check("Use Quick Cast (swift action)", "quick_cast")
            })
            .when(has_cloaked, |f| {
                f.defs(&[
                    F::Check(
                        "Affected foe is denied its Dexterity bonus (Cloaked Casting)",
                        "target_denied_dex",
                    ),
                    F::Text(
                        "Additional qualifying affected foes: actor=source; actor=source",
                        "cloaked_target_sources",
                    ),
                ])
            }),
    );
}

fn render_native_illumination(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Illumination sources and dispel outcomes", |ui| {
        for record in d.class_play.scene.native_illumination.values() {
            let active =
                record.ended.is_none() && record.expires > d.class_play.scene.encounter.seconds;
            ui.p(format!(
                "{}: object {}, active {}, seconds {} through {}. {}",
                record.casting,
                record.anchor,
                active,
                record.started,
                record.expires,
                record.source
            ));
            if let Some((seconds, reason)) = &record.ended {
                ui.p(format!("Ended at {seconds}: {reason}"));
            }
            if active {
                ui.form(
                    FormSpec::new(
                        "dismiss_native_illumination",
                        "Dismiss illumination · standard action",
                    )
                    .text(
                        "Illumination casting to dismiss",
                        "casting",
                        &record.casting,
                    )
                    .text("Actual dismissal circumstances", "source", ""),
                );
            }
        }
        for record in d.class_play.scene.light_dispels.values() {
            ui.p(format!(
                "{} against {}: spell level {} + aura {} versus {}; dispelled {}. {}",
                record.counter_casting,
                record.target_casting,
                record.effective_level,
                record.aura_bonus,
                record.target_level,
                record.dispelled,
                record.source
            ));
        }
    });
}

fn render_saved_spell_expenditure(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Saved spell expenditure", |ui| {
        let mut list = StatusList::new();
        for (track, slots) in &d.class_play.scene.resources.slots_spent {
            for (level, spent) in slots {
                list.push_item(format!("{track}: level {level} · {spent} slots spent"));
            }
        }
        for (feat, spent) in d.encounter_ledger.sudden_metamagic_spent_map() {
            list.push_item(format!("Sudden {feat}: {spent} uses spent today"));
        }
        list.push_item(format!(
            "Instant Metamagic: {} uses spent today",
            d.encounter_ledger.instant_metamagic_spent()
        ));
        list.render_list(ui.out);
    });
}

fn render_sacred_exorcist(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.section("sacred-exorcist", "Sacred Exorcist", "", |ui| {
        ui.form(
            FormSpec::new("ability", "Resolve full-round exorcism")
                .hidden("ability", "exorcism")
                .heading("Exorcism")
                .defs(&[
                    F::Text("Victim ID", "victim"),
                    F::Text("Possessor ID", "possessor"),
                    F::NumVal("Your d20", "roll", "10"),
                    F::NumVal("Possessor Hit Dice", "hd", "1"),
                    F::NumVal("Possessor Charisma score", "cha", "10"),
                ]),
        );
        ui.article("Protected victims", |ui| {
            let mut list = StatusList::new();
            for (victim, possessors) in &d.class_play.scene.resources.exorcised {
                for (possessor, time) in possessors {
                    list.push_item(format!(
                        "{victim} protected from {possessor} for {time} seconds"
                    ));
                }
            }
            list.render_list(ui.out);
        });
        ui.form(
            FormSpec::new("ability", "Resolve modifiers")
                .hidden("ability", "defense")
                .heading("Situational modifiers")
                .defs(&[
                    F::Sel("Target kind", "target_kind", EXORCIST_TARGET_KINDS),
                    F::Check("Consecrated Presence suppressed by Desecrate", "desecrated"),
                ]),
        );
    });
}

fn render_incantatrix(ui: &mut FormCtx) {
    ui.section(
        "incantatrix",
        "Incantatrix metamagic",
        "Each legal attempt spends one use, even on failure. The two abilities have independent daily pools.",
        |ui| {
            ui.form(
                FormSpec::new("metamagic_use", "Resolve & spend an attempt")
                    .defs(&[
                        F::Sel("Ability", "mode", INCANTATRIX_MODES),
                        F::Text("Spell name", "spell"),
                        F::TextVal("Original caster's spell list", "spell_list", "Wizard"),
                        F::Sel("Apply metamagic", "apply", INCANTATRIX_APPLY_RULES),
                    ])
                    .fieldset("Already applied metamagic", |g| {
                        g.for_each(INCANTATRIX_EXISTING_RULES, |g, &rule| {
                            g.check(rule, format!("existing_{rule}"))
                        })
                    })
                    .defs(&[
                        F::Num("Spellcraft d20 (blank = take 10)", "roll"),
                        F::Check("Threatened", "threatened"),
                        F::Check("Distracted", "distracted"),
                        F::Check("Adjacent to caster or effect", "adjacent"),
                        F::Check("Within the existing effect", "within"),
                        F::Check("Willing allied caster", "willing"),
                        F::Check("Action readied for ally's casting", "readied"),
                        F::Check("Spell effect already ongoing", "ongoing"),
                    ]),
            );
        },
    );
}

pub(super) fn render_tapestry(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("War Weaver") == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.section("eldritch-tapestry", "Eldritch Tapestry", "", |ui| {
        let default_track = d
            .class_play
            .scene
            .resources
            .tapestry
            .as_ref()
            .map(|t| t.casting_track.as_str())
            .unwrap_or("Warmage");
        ui.form(
            append_tapestry_targets(
                FormSpec::new("ability", "Weave tapestry · 10 minutes")
                    .hidden("ability", "tapestry")
                    .note("A successful new weave replaces the old tapestry and its dormant spells. Failure leaves the existing tapestry intact.")
                    .text("Arcane casting track", "track", default_track),
                "members_",
                d,
                &[],
                None,
            )
            .defs(&[
                F::Num("Craft (Weaving) d20 (blank = take 10)", "roll"),
                F::Check("Threatened", "threatened"),
                F::Check("Distracted", "distracted"),
            ]),
        );
        if let Some(t) = &d.class_play.scene.resources.tapestry {
            ui.p(format!(
                "{} allies connected; {} seconds remain; {} dormant spells.",
                t.members.len(),
                t.remaining_seconds,
                t.stored.len()
            ));
            if d.level_in_class("War Weaver") >= 2 {
                ui.form(
                    append_tapestry_targets(
                        FormSpec::new("store_weaving", "Cast into quiescent weaving")
                            .defs(&[
                                F::Text("Spell to store", "spell"),
                                F::Check(
                                    "Spellguard defensive personal arcane spell",
                                    "spellguard_touch",
                                ),
                            ]),
                        "",
                        d,
                        &t.members,
                        None,
                    )
                    .footer("Recipient range is checked at release. Components and XP are paid now for the selected recipients."),
                );
            }
            if !t.stored.is_empty() {
                ui.form(
                    FormSpec::new("release_weaving", "Release ALL stored spells · move action")
                        .for_each(t.stored.iter().enumerate(), |f, (i, s)| {
                            f.fieldset(format!("{}: {}", i + 1, s.spell), |g| {
                                let g = g.paragraph(format!(
                                    "CL {}; DC {}; range {:?}, {} feet; duration {}",
                                    s.caster_level,
                                    s.save_dc,
                                    s.range,
                                    s.range_feet
                                        .map(|n| n.to_string())
                                        .unwrap_or_else(|| "unavailable".into()),
                                    s.duration.as_deref().unwrap_or("Unavailable")
                                ));
                                append_tapestry_targets(
                                    g,
                                    &format!("s{i}_"),
                                    d,
                                    &s.targets.recipients,
                                    s.targets.choice.as_deref(),
                                )
                            })
                        }),
                );
            }
        }
    });
}

fn parse_cast_request(f: &BTreeMap<String, String>) -> FormResult<CastRequest> {
    let mut cloaked_target_sources = BTreeMap::new();
    for entry in f
        .get("cloaked_target_sources")
        .map(String::as_str)
        .unwrap_or("")
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let (target, source) = entry.split_once('=').ok_or_else(|| {
            FormError::invalid_field(
                "Cloaked target evidence must use actor=source entries separated by semicolons",
            )
        })?;
        if cloaked_target_sources
            .insert(target.trim().to_owned(), source.trim().to_owned())
            .is_some()
        {
            return Err(FormError::invalid_field(
                "Duplicate Cloaked Casting actor evidence",
            ));
        }
    }
    let mut request = CastRequest {
        cloaked_target_sources,
        quick_cast: f.contains_key("quick_cast"),
        target: f.get("cast_target").filter(|s| !s.is_empty()).cloned(),
        target_denied_dex: f.contains_key("target_denied_dex"),
        class_id: value(f, "track")?.into(),
        spell: value(f, "spell")?.into(),
        ..Default::default()
    };
    for name in CAST_METAMAGIC_RULES {
        if f.contains_key(&format!("apply_{name}")) || f.contains_key(&format!("sudden_{name}")) {
            let rule = SpellRule::deserialize(name.into_deserializer())
                .map_err(|_: de::value::Error| FormError::invalid_field("Unknown metamagic"))?;
            request.metamagic.push(rule);
            if f.contains_key(&format!("sudden_{name}")) {
                request.sudden.push(rule);
            }
        }
    }
    let instant = value(f, "instant")?;
    if !instant.is_empty() {
        let rule = SpellRule::deserialize(instant.into_deserializer())
            .map_err(|_: de::value::Error| FormError::invalid_field("Unknown metamagic"))?;
        request.instant_metamagic = Some(rule);
        if !request.metamagic.contains(&rule) {
            request.metamagic.push(rule);
        }
    }
    Ok(request)
}

fn has_nonempty_key(f: &BTreeMap<String, String>, keys: &[&str]) -> bool {
    keys.iter()
        .any(|key| f.get(*key).is_some_and(|value| !value.trim().is_empty()))
}

fn validate_cast_delivery_exclusivity(f: &BTreeMap<String, String>) -> FormResult<()> {
    if f.get("domain_sacrifice")
        .is_some_and(|name| !name.trim().is_empty())
        && (has_nonempty_key(
            f,
            &[
                "illumination_mode",
                "familiar_toucher",
                "familiar_spell",
                "companion_spell",
                "mount_spell",
            ],
        ) || f.contains_key("familiar_touch_contact"))
    {
        return Err(FormError::invalid_field("Domain conversion cannot be combined with another delivery path; its preparation payment must not be silently ignored"));
    }
    if f.get("cleric_prepared_origin")
        .is_some_and(|value| !value.is_empty())
        && (has_nonempty_key(
            f,
            &[
                "domain_sacrifice",
                "illumination_mode",
                "familiar_toucher",
                "familiar_spell",
                "companion_spell",
                "mount_spell",
            ],
        ) || f.contains_key("familiar_touch_contact")
            || f.contains_key("invisibility_attack"))
    {
        return Err(FormError::invalid_field("Prepared-origin casting requires its own delivery path; do not combine it with conversion, sharing or alternate delivery"));
    }
    Ok(())
}

fn execute_cast_record(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let request = parse_cast_request(f)?;
    validate_cast_delivery_exclusivity(f)?;
    if let Some(mode) = f.get("illumination_mode").filter(|value| !value.is_empty()) {
        if has_nonempty_key(
            f,
            &[
                "familiar_toucher",
                "familiar_spell",
                "companion_spell",
                "mount_spell",
            ],
        ) || f.contains_key("familiar_touch_contact")
            || f.contains_key("invisibility_attack")
        {
            return Err(FormError::invalid_field("Choose one delivery: direct illumination object touch or familiar/companion/mount delivery; the direct object operation is not a completed foe attack"));
        }
        return match mode.as_str() {
            "establish" => Ok(engine.cast_native_illumination(
                d,
                &request,
                value(f, "illumination_anchor")?,
                value(f, "illumination_source")?,
            )?),
            "dispel" => Ok(engine.cast_light_to_dispel(
                d,
                &request,
                value(f, "opposing_illumination")?,
                value(f, "illumination_source")?,
            )?),
            _ => Err(FormError::invalid_field("Invalid illumination use")),
        };
    }
    if let Some(familiar) = f
        .get("familiar_toucher")
        .filter(|value| !value.trim().is_empty())
    {
        if ["familiar_spell", "companion_spell", "mount_spell"]
            .iter()
            .any(|key| f.get(*key).is_some_and(|value| !value.is_empty()))
            || f.contains_key("invisibility_attack")
        {
            return Err(FormError::invalid_field("Familiar touch designation uses its own casting path; simultaneous sharing and completed foe-attack classification are not implemented for this path"));
        }
        return Ok(engine.cast_familiar_touch_spell(
            d,
            &request,
            familiar.trim(),
            f.contains_key("familiar_touch_contact"),
        )?);
    }
    execute_cast_shared_or_ordinary(engine, d, f, &request)
}

fn execute_cast_shared_or_ordinary(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
    request: &CastRequest,
) -> FormResult<PlayResult> {
    if let Some(mode) = f.get("familiar_spell").filter(|value| !value.is_empty()) {
        if f.contains_key("invisibility_attack") {
            return Err(FormError::invalid_field("Familiar sharing is a self/companion delivery path; do not classify it as a completed foe-targeting spell"));
        }
        let animal = f.get("companion_spell").filter(|value| !value.is_empty());
        let mount = f.get("mount_spell").filter(|value| !value.is_empty());
        if (animal.is_some() || mount.is_some())
            && (mode != "share_self"
                || animal.is_some_and(|value| value != "share_self")
                || mount.is_some_and(|value| value != "share_self"))
        {
            return Err(FormError::invalid_field(
                "Simultaneous sharing requires Share Self for every selected recipient",
            ));
        }
        let mode = parse_enum(f, "familiar_spell", "Invalid familiar spell mode")?;
        Ok(engine.cast_familiar_spell(d, request, mode, animal.is_some(), mount.is_some())?)
    } else if let Some(mode) = f.get("mount_spell").filter(|value| !value.is_empty()) {
        if f.contains_key("invisibility_attack") {
            return Err(FormError::invalid_field("Mount sharing is a separate delivery path; do not classify its casting as a completed foe-targeting spell"));
        }
        if let Some(companion_mode) = f.get("companion_spell").filter(|value| !value.is_empty()) {
            if mode != "share_self" || companion_mode != "share_self" {
                return Err(FormError::invalid_field("Simultaneous native sharing requires Share Self for both recipients; Personal Instead selects one recipient"));
            }
            return Ok(engine.cast_companion_and_mount_spell(d, request)?);
        }
        let mode = parse_enum(f, "mount_spell", "Invalid mount spell mode")?;
        Ok(engine.cast_paladin_mount_spell(d, request, mode)?)
    } else if f
        .get("companion_spell")
        .is_some_and(|value| !value.is_empty())
    {
        if f.contains_key("invisibility_attack") {
            return Err(FormError::invalid_field("Companion sharing is a separate delivery path; do not classify its casting as a completed foe-targeting spell"));
        }
        let mode = parse_enum(f, "companion_spell", "Invalid companion spell mode")?;
        Ok(engine.cast_companion_spell(d, request, mode)?)
    } else if let Some(origin) = f
        .get("cleric_prepared_origin")
        .filter(|value| !value.is_empty())
    {
        let domain = match origin.as_str() {
            "ordinary" => false,
            "domain" => true,
            _ => {
                return Err(FormError::invalid_field(
                    "Choose ordinary or domain prepared origin",
                ))
            }
        };
        Ok(engine.cast_cleric_prepared_origin(
            d,
            request,
            domain,
            value(f, "cleric_prepared_source")?,
        )?)
    } else if let Some(sacrifice) = f
        .get("domain_sacrifice")
        .filter(|name| !name.trim().is_empty())
    {
        if f.contains_key("invisibility_attack") {
            return Err(FormError::invalid_field("Domain conversion requires its own invisibility ordering integration; do not classify it through this ordinary-cast shortcut"));
        }
        let timing = match f
            .get("domain_sudden_timing")
            .map(String::as_str)
            .unwrap_or("")
        {
            "" => None,
            "no_delay" => Some((true, value(f, "domain_sudden_source")?)),
            "delay" => Some((false, value(f, "domain_sudden_source")?)),
            _ => {
                return Err(FormError::invalid_field(
                    "Invalid Sudden conversion timing ruling",
                ))
            }
        };
        if d.class_play.divine.spontaneous_domain_casting.is_some() {
            Ok(engine.cast_spontaneous_domain_with_sudden_timing(
                d,
                request,
                sacrifice,
                value(f, "domain_conversion_source")?,
                timing,
            )?)
        } else {
            Ok(engine.cast_spontaneous_cleric_with_sudden_timing(
                d,
                request,
                sacrifice,
                value(f, "domain_conversion_source")?,
                timing,
            )?)
        }
    } else {
        Ok(engine.cast_and_record_with_invisibility_attack(
            d,
            request,
            f.contains_key("invisibility_attack"),
        )?)
    }
}

fn execute_class_ability(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let form: ClassAbilityForm = deserialize_form(f)?;
    let (request, victim, possessor) = match form {
        ClassAbilityForm::Wings {
            seconds,
            restricted,
            grappling,
        } => (
            ClassActionRequest::GrowWings {
                spent_seconds: 0,
                use_seconds: seconds,
                armor_or_restrictive_clothing: restricted,
                grappling,
            },
            String::new(),
            String::new(),
        ),
        ClassAbilityForm::SacredSpell { spell } => (
            ClassActionRequest::SacredSpell { spell, spent: 0 },
            String::new(),
            String::new(),
        ),
        ClassAbilityForm::Exorcism {
            roll,
            hd,
            cha,
            victim,
            possessor,
        } => (
            ClassActionRequest::Exorcism {
                roll,
                possessor_hit_dice: hd,
                possessor_charisma: cha,
            },
            victim,
            possessor,
        ),
        ClassAbilityForm::Defense {
            target_kind,
            desecrated,
        } => (
            ClassActionRequest::SacredDefense {
                target_kind,
                desecrated,
            },
            String::new(),
            String::new(),
        ),
        ClassAbilityForm::Tapestry {
            track,
            roll,
            threatened,
            distracted,
        } => (
            ClassActionRequest::WeaveTapestry {
                class_id: track,
                roll,
                threatened,
                distracted,
                members: parse_targets(f, "members_")?.recipients,
            },
            String::new(),
            String::new(),
        ),
    };
    Ok(engine.use_class_ability(d, &request, &victim, &possessor)?)
}

fn execute_metamagic_use(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let rule = |s: &str| {
        SpellRule::deserialize(s.into_deserializer())
            .map_err(|_: de::value::Error| FormError::invalid_field("Unknown metamagic"))
    };
    let existing = f
        .keys()
        .filter_map(|s| s.strip_prefix("existing_"))
        .map(rule)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(engine.use_metamagic_feature(
        d,
        &MetamagicRequest {
            mode: parse_enum(f, "mode", "Unknown ability")?,
            spell: value(f, "spell")?.into(),
            spell_list: value(f, "spell_list")?.into(),
            existing,
            apply: rule(value(f, "apply")?)?,
            inside_sanctum: false,
            roll: roll(f)?,
            threatened: f.contains_key("threatened"),
            distracted: f.contains_key("distracted"),
            spent: 0,
            adjacent: f.contains_key("adjacent"),
            within_effect: f.contains_key("within"),
            willing_ally: f.contains_key("willing"),
            readied_action: f.contains_key("readied"),
            ongoing_effect: f.contains_key("ongoing"),
        },
    )?)
}

pub(super) fn execute(
    op: CastingTapestryOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use CastingTapestryOp as Op;
    match op {
        Op::DismissNativeIllumination => {
            let req: DismissIlluminationForm = deserialize_form(f)?;
            Ok(engine.dismiss_native_illumination(d, &req.casting, &req.source)?)
        }
        Op::CastRecord => execute_cast_record(engine, d, f),
        Op::Refresh => {
            let req: RefreshForm = deserialize_form(f)?;
            Ok(engine.refresh_class_resources(d, &req.period)?)
        }
        Op::AdvanceClass => {
            let req: AdvanceClassForm = deserialize_form(f)?;
            Ok(engine.advance_class_time(d, req.seconds)?)
        }
        Op::Ability => execute_class_ability(engine, d, f),
        Op::MetamagicUse => execute_metamagic_use(engine, d, f),
        Op::StoreWeaving => Ok(engine.store_weaving(
            d,
            &CastRequest {
                spellguard_touch: f.contains_key("spellguard_touch"),
                class_id: d
                    .class_play
                    .scene
                    .resources
                    .tapestry
                    .as_ref()
                    .ok_or_else(|| FormError::rejected("No tapestry"))?
                    .casting_track
                    .clone(),
                spell: value(f, "spell")?.into(),
                tapestry_targets: Some(parse_targets(f, "")?),
                ..Default::default()
            },
        )?),
        Op::ReleaseWeaving => {
            let n = d
                .class_play
                .scene
                .resources
                .tapestry
                .as_ref()
                .ok_or_else(|| FormError::rejected("No tapestry"))?
                .stored
                .len();
            let targets = (0..n)
                .map(|i| parse_targets(f, &format!("s{i}_")))
                .collect::<Result<Vec<_>, _>>()?;
            Ok(engine.release_weaving(d, &targets)?)
        }
        Op::CastDeafnessRoll => Ok(engine.queue_cast_deafness_roll(d, number(f, "die")?)?),
        Op::CastArcaneFailureRoll => {
            Ok(engine.queue_cast_arcane_failure_roll(d, number(f, "die")?)?)
        }
        Op::GrappledCastingCheck => {
            let req: GrappledCastingForm = deserialize_form(f)?;
            Ok(engine.queue_grappled_casting_check_with_repose(
                d,
                req.die,
                req.components_in_hand,
                req.spend_repose_focus,
            )?)
        }
        Op::OrdinaryReading => Ok(engine.record_ordinary_reading(
            d,
            value(f, "event")?,
            value(f, "document")?,
            value(f, "language")?,
            value(f, "source")?,
            f.contains_key("actual_reading"),
        )?),
        Op::ScrollCreatorDecipher => Ok(engine.decipher_scroll_with_creator(
            d,
            value(f, "scroll_id")?,
            value(f, "creator")?,
            value(f, "source")?,
            f.contains_key("actual_creator"),
        )?),
        Op::ScrollSpellcraftDecipher => Ok(engine.decipher_registered_scroll_check(
            d,
            pcgen_engine::magic_domain::ScrollDecipherCheck {
                id: value(f, "scroll_id")?,
                die: if f.contains_key("take_ten") {
                    None
                } else {
                    Some(number(f, "die")?)
                },
                threatened_or_distracted: !f.contains_key("actual_quiet"),
                included_scroll_synergy: f.contains_key("included_scroll_synergy"),
                requested_school_modifier: value(f, "school_modifier")?
                    .parse::<i32>()
                    .map_err(|_| FormError::invalid_field("Invalid specialist modifier"))?,
                included_school_modifier: f.contains_key("included_school_modifier"),
                source: value(f, "source")?,
                actual: f.contains_key("actual_reading"),
            },
        )?),
        Op::MagicDomainScrollRegister => {
            let req: MagicDomainScrollRegisterForm = deserialize_form(f)?;
            Ok(engine.register_magic_domain_scroll(
                d,
                pcgen_engine::magic_domain::MagicDomainScrollRegistration {
                    id: &req.scroll_id,
                    inscription: &req.inscription,
                    name: &req.scroll_spell,
                    caster_level: req.scroll_cl,
                    source: &req.source,
                    actual: req.actual_scroll,
                },
            )?)
        }
    }
}
