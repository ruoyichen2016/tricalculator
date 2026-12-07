//! Complete Warrior Hexblade curse controls and current implementation boundaries.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec},
    forms::{number, value},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const FAMILIAR_SPECIES: [&str; 10] = [
    "Bat",
    "Cat",
    "Hawk",
    "Lizard",
    "Owl",
    "Rat",
    "Raven",
    "Snake (Tiny Viper)",
    "Toad",
    "Weasel",
];

const FAMILIAR_LOSS_KINDS: &[(&str, &str)] =
    &[("death", "Death"), ("dismissal", "Dismissal by master")];

const HEXBLADE_BONUS_FEATS: [&str; 5] = [
    "Combat Casting",
    "Spell Penetration",
    "Greater Spell Penetration",
    "Spell Focus",
    "Greater Spell Focus",
];

const FOCUS_SCHOOLS: &[(&str, &str)] = &[
    ("", "No school"),
    ("Enchantment", "Enchantment"),
    ("Necromancy", "Necromancy"),
    ("Transmutation", "Transmutation"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let level = d.level_in_class("Hexblade");
    if level == 0 {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Complete Warrior: Hexblade",
        "Arcane Resistance applies only to actual spell/SLA saves. Mettle applies to successful Fortitude/Will half or partial saves while awake and conscious. Native spell acquisition enforces known capacity and the 12/15/18 exchange limits. The primary-book spell list is registered; full spell effects, historical acquisition, familiar, bonus feat history and full miss-chance/suppression coverage remain incomplete.",
        |ui| {
            if level >= 4 {
                render_familiar_and_spells(ui, d);
            }
            render_bonus_feats_and_standing(ui, d, engine, level);
            render_curse_and_unluck(ui, d, level);
        },
    );
}

fn render_familiar_and_spells(ui: &mut FormCtx<'_>, d: &CharacterDraft) {
    if let Some(binding) = &d.class_play.companions.hexblade_familiar_binding {
        ui.p(format!(
            "Native familiar actor {}: ritual {}, retired {}. Source: {}.",
            binding.actor, binding.ritual_index, binding.retired, binding.source
        ));
        if let Some(death) = binding.death_pending.as_ref().filter(|_| !binding.retired) {
            ui.p(format!(
                "Familiar death captured at {}, Hexblade level {}: {}. Resolve its Fortitude/XP transaction before advancing time or level.",
                death.seconds, death.class_level, death.source
            ));
        }
    }
    ui.form(
        FormSpec::new("hexblade_familiar_bind", "Bind native familiar actor")
            .defs(&[
                F::Text("Actual acquired familiar's encounter actor ID", "familiar"),
                F::Text(
                    "Identity source linking this actor to the completed ritual",
                    "source",
                ),
            ])
            .footer("Bind the native acquired familiar once. Actor must already be a living magical beast; this grants no free creature conversion or resurrection."),
    );
    if let Some(ritual) = d
        .hexblade_familiar_rituals
        .last()
        .filter(|ritual| ritual.ended.is_none())
    {
        ui.p(format!(
            "Familiar ritual for {}: started {}, earliest completion {}. Material payment: {}.",
            ritual.species, ritual.started, ritual.completes_at, ritual.material_payment_source
        ));
        ui.form_defs(
            "hexblade_familiar_complete",
            "Complete familiar ritual",
            &[F::Check(
                "The full 24-hour ritual was uninterrupted",
                "uninterrupted",
            )],
        );
        ui.action("hexblade_familiar_interrupt", "Record ritual interruption");
    } else {
        ui.form(
            FormSpec::new("hexblade_familiar_begin", "Begin 24-hour familiar ritual")
                .select_values("Ordinary familiar species", "species", FAMILIAR_SPECIES, None)
                .defs(&[
                    F::Text("External material-payment transaction source", "payment_source"),
                    F::Check(
                        "100 gp of magical materials were actually expended externally",
                        "materials_paid",
                    ),
                ])
                .footer("One familiar across all granting classes. This records the external expenditure; it does not debit an untracked purse. A prior completed familiar requires its loss/replacement lifecycle."),
        );
    }
    ui.form(
        FormSpec::new("hexblade_learn", "Record Hexblade spell choice")
            .defs(&[
                F::Text(
                    "Hexblade spell name from the currently accessible list",
                    "spell",
                ),
                F::Text("Known Hexblade spell to exchange (optional)", "replace"),
                F::Check(
                    "This choice occurs at the actual Hexblade class-level acquisition",
                    "at_acquisition",
                ),
            ])
            .footer("One exchange at class levels 12, 15 and 18 only; retain spell level and stay at least two spell levels below the highest currently castable level. Zero-base-slot entry levels require a Charisma bonus slot. Historical builds require ordered acquisition."),
    );
    if d.companions
        .iter()
        .any(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
        && d.hexblade_familiar_rituals
            .iter()
            .any(|ritual| ritual.completed)
    {
        ui.form(
            FormSpec::new("hexblade_familiar_loss", "Resolve familiar loss")
                .defs(&[
                    F::Sel("Actual familiar loss", "loss_kind", FAMILIAR_LOSS_KINDS),
                    F::Num("Master's Fortitude d20 against DC 15", "fortitude_die"),
                    F::Text("Actual loss event source", "event_source"),
                    F::NumVal("Campaign calendar days per year", "days_per_year", "365"),
                    F::Text("Campaign calendar source", "calendar_source"),
                ])
                .footer("Loss is 200 XP per current Hexblade level, halved on a successful save, floored at zero total XP. The year-and-day wait uses the recorded calendar. Character-level loss from reduced XP still requires advancement reconciliation."),
        );
    }
    ui.status_items(d.hexblade_familiar_losses.iter().map(|loss| {
        format!(
            "Familiar {} at {}: Fortitude save {}; {} XP lost from {}; replacement not before {}. Event: {}.",
            if loss.died { "death" } else { "dismissal" },
            loss.occurred,
            if loss.saved { "passed" } else { "failed" },
            loss.experience_lost,
            loss.experience_before,
            loss.replacement_not_before,
            loss.event_source
        )
    }));
    if let Some((index, _)) = d
        .hexblade_familiar_rituals
        .iter()
        .enumerate()
        .rev()
        .find(|(_, ritual)| ritual.completed)
    {
        if d.hexblade_familiar_losses
            .iter()
            .rev()
            .find(|loss| loss.ritual_index == index)
            .is_some_and(|loss| loss.died && loss.restored.is_none())
        {
            ui.form(
                FormSpec::new("hexblade_familiar_restore", "Record familiar's return")
                    .defs(&[
                        F::Text(
                            "Completed resurrection source for the same slain familiar",
                            "resurrection_source",
                        ),
                        F::Check(
                            "Resurrection actually completed externally",
                            "completed_resurrection",
                        ),
                    ])
                    .footer("Returning the same familiar does not require a new familiar ritual or refund the master's XP. Resurrection casting, costs and eligibility are resolved externally."),
            );
        }
    }
}

fn render_bonus_feats_and_standing(
    ui: &mut FormCtx<'_>,
    d: &CharacterDraft,
    engine: &Engine,
    level: u32,
) {
    for slot in engine
        .hexblade_bonus_feat_levels()
        .iter()
        .copied()
        .filter(|slot| level >= *slot)
    {
        if let Some(record) = d.hexblade_bonus_feats.get(&slot) {
            let suffix = match &record.choice {
                Some(pcgen_core::tactics::ClassFeatChoice::School { name }) => {
                    format!(" ({name})")
                }
                _ => String::new(),
            };
            ui.p(format!(
                "Level {slot} bonus feat: {}{suffix}.",
                record.feat_name
            ));
        } else {
            ui.form(
                FormSpec::new("hexblade_bonus_feat", "Acquire class bonus feat")
                    .hidden("slot", slot.to_string())
                    .select_values(
                        format!("Level {slot} bonus feat"),
                        "feat",
                        HEXBLADE_BONUS_FEATS,
                        None,
                    )
                    .defs(&[F::Sel("School for focus feats", "school", FOCUS_SCHOOLS)])
                    .footer("Normal prerequisites apply. Greater Spell Focus requires Spell Focus in the same school; other feats use No school."),
            );
        }
    }
    if let Some(source) = &d.class_play.arcane.hexblade_fall {
        ui.p(format!(
            "Ex-Hexblade: {source}. Spells and supernatural powers are unavailable; extraordinary benefits remain."
        ));
    }
    if let Some(departure) = &d.hexblade_familiar_departure {
        ui.p(format!(
            "The former {} familiar became an ordinary animal at {}. Familiar powers and its encounter familiar relationship have ended.",
            departure.species, departure.converted_at
        ));
        if let Some((at, source)) = &departure.departed {
            ui.p(format!("Animal departed at {at}: {source}."));
        } else {
            ui.form(
                FormSpec::new("hexblade_familiar_departure", "Record animal departure")
                    .defs(&[
                        F::Text(
                            "Actual ordinary-animal departure source",
                            "departure_source",
                        ),
                        F::Check(
                            "The animal actually left when able to do so",
                            "actually_departed",
                        ),
                    ])
                    .footer("Record departure when possible. Conversion is already effective; no familiar death/dismissal XP charge applies to this departure. Encounter animal statistics require separate reconciliation."),
            );
        }
    }
}

fn render_curse_and_unluck(ui: &mut FormCtx<'_>, d: &CharacterDraft, level: u32) {
    let used = d
        .class_play
        .scene
        .resources
        .daily
        .get("hexblade_curse")
        .copied()
        .unwrap_or(0);
    let limit = 1 + (level.min(20) - 1) / 4;
    let turn = d.class_play.combat.tactics.reactive_actions.as_ref();
    let round_used =
        turn.is_some_and(|turn| d.class_play.arcane.hexblade_curse_turn == Some(turn.turn));
    let curse_available =
        turn.is_some_and(|turn| turn.own_turn_open) && !round_used && used < limit;
    ui.p(format!(
        "Curse uses spent: {used}/{limit}. Use is spent on either save result. Same-family penalties do not stack."
    ));
    ui.p(format!(
        "Curse already attempted in the current recorded round: {round_used}. Complete Warrior errata permits one attempt per round; an open actual own turn is required."
    ));
    ui.form(
        FormSpec::new("hexblade_curse", "Unleash Hexblade curse as a free action")
            .defs(&[
                F::Text("Visible foe actor ID within 60 feet", "target"),
                F::Num("Target Will d20", "will_die"),
                F::Check("Foe actually visible to the Hexblade", "visible"),
            ])
            .submit_disabled(!curse_available),
    );
    ui.form_defs(
        "hexblade_curse_remove",
        "Record completed external curse removal",
        &[
            F::Text("Actual cursed target actor", "target"),
            F::Text("Completed external curse-removal source", "source"),
            F::Check(
                "An actual effect has already removed or dispelled this curse",
                "actual",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .arcane
            .hexblade_curse_endings
            .iter()
            .map(|ending| {
                format!(
                    "Curse removal on {} at second {}: {} native records; source {}.",
                    ending.target,
                    ending.seconds,
                    ending.removed.len(),
                    ending.source
                )
            }),
    );
    if level >= 12 {
        ui.action(
            "hexblade_unluck",
            "Activate Aura of Unluck as a free action",
        );
        if let Some(until) = d
            .class_play
            .arcane
            .hexblade_unluck_until
            .filter(|until| *until > d.class_play.scene.encounter.seconds)
        {
            ui.p(format!(
                "Aura of Unluck expires at {until}; resolve recorded incoming attack miss chances before damage."
            ));
        }
    }
    let now = d.class_play.scene.encounter.seconds;
    ui.status_items(
        d.class_play
            .arcane
            .hexblade_curses
            .iter()
            .filter(|curse| curse.expires > now)
            .map(|curse| {
                format!(
                    "{}: Hexblade curse -{}, expires at {}.",
                    curse.target, curse.penalty, curse.expires
                )
            }),
    );
    ui.status_items(
        d.class_play
            .arcane
            .hexblade_curse_save_immunity
            .iter()
            .filter(|(_, until)| **until > now)
            .map(|(target, until)| {
                format!(
                    "{target}: immune to this Hexblade's curse until {until} after a successful save."
                )
            }),
    );
}

pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "hexblade_curse_remove" => engine
            .record_external_hexblade_curse_removal(
                d,
                value(f, "target")?,
                value(f, "source")?,
                f.contains_key("actual"),
            )
            .map_err(Into::into),
        "hexblade_unluck" => engine.activate_hexblade_unluck(d).map_err(Into::into),
        "hexblade_curse" => engine
            .use_hexblade_curse(
                d,
                value(f, "target")?,
                number(f, "will_die")?,
                f.contains_key("visible"),
            )
            .map_err(Into::into),
        _ => Err("Unknown Hexblade action".into()),
    }
}
