//! Delayed Rogue defense actions.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use pcgen_engine::CharacterDraft;

const DAMAGE_SOURCES: &[(&str, &str)] = &[
    ("weapon_or_blow", "Weapon or ordinary blow"),
    ("spell", "Spell"),
    ("special_ability", "Special ability"),
];

const TRAP_ACTIONS: &[(&str, &str)] = &[
    ("search", "search"),
    ("disable", "disable"),
    ("bypass", "bypass"),
];

const TRAP_TOOLS: &[(&str, &str)] = &[
    ("improvised", "Improvised (-2)"),
    ("ordinary", "Ordinary thieves' tools"),
    ("masterwork", "Masterwork thieves' tools (+2)"),
];

const TRAP_COMPLEXITIES: &[(&str, &str)] = &[
    ("difficult", "Difficult (2d4 rounds)"),
    ("wicked", "Wicked (2d4 rounds)"),
    ("tricky", "Tricky (1d4 rounds)"),
    ("simple", "Simple (1 round)"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_traps(&mut ui, d);
    render_ability_recovery(&mut ui, d);
    render_trap_weapon_attack(&mut ui, d);
    render_uncanny_and_trap_sense(&mut ui, d);
    render_mastery_and_skills(&mut ui, d);
    render_defensive_roll(&mut ui);
    render_slippery_mind(&mut ui, d);
}

fn render_ability_recovery(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Natural temporary ability-damage recovery",
        "Advance one actual day: one point per damaged ability, or two with complete bed rest. Resolve intervening hazards and source-specific recovery restrictions first. Existing native clock boundaries remain required.",
        |ui| {
            ui.form(
                FormSpec::new("ability_recovery_day", "Complete one recovery day")
                    .defs(&[
                        F::AreaVal(
                            "Actual recovering actor IDs (one per line, up to six)",
                            "recovery_target",
                            "self",
                        ),
                        F::Text(
                            "Recovery eligibility and actual interval source",
                            "recovery_source",
                        ),
                        F::Check("Complete bed rest throughout this day", "recovery_bed_rest"),
                        F::Check(
                            "Ordinary recovery permitted and intervening effects resolved",
                            "recovery_allowed",
                        ),
                        F::Check(
                            "Self provides full-day long-term care to these separate patients",
                            "recovery_care",
                        ),
                        F::Check(
                            "Suitable supplies/access and eight hours of healer light activity confirmed",
                            "recovery_care_conditions",
                        ),
                        F::AreaVal(
                            "Actual Heal d20 by patient ID (JSON; required only for care)",
                            "recovery_care_rolls",
                            "{}",
                        ),
                    ])
                    .footer("Successful DC 15 care doubles complete-bed-rest recovery. Each patient has its own check; failed care retains ordinary recovery. The healer cannot be a patient. This path advances one day for the whole group."),
            );
            ui.status_items(d.class_play.scene.ability_recovery_days.iter().map(|day| {
                format!(
                    "{}: seconds {}–{}, complete bed rest {}, restored {:?}, care {:?}.",
                    day.target,
                    day.started,
                    day.completed,
                    day.complete_bed_rest,
                    day.restored,
                    day.care
                )
            }));
        },
    );
}

fn render_trap_weapon_attack(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.class_play.martial_stealth.traps.is_empty()
        && d.class_play.martial_stealth.trap_weapon_attacks.is_empty()
    {
        return;
    }
    ui.details_intro(
        "Mechanical trap weapon attack",
        "Record the actual enabled mechanical trap and its registered scene-object launcher. Supply current AC after all other situational effects, excluding Trap Sense. This resolves the attack; use its event ID for native incoming-weapon damage if it hits.",
        |ui| {
            ui.status_items(
                d.class_play
                    .martial_stealth
                    .trap_weapon_attacks
                    .iter()
                    .map(|(event, attack)| {
                        format!(
                            "{event}: trap {}, attack {} vs AC {} (Trap Sense dodge +{}), hit {}; second {}.",
                            attack.request.trap,
                            attack.attack_total,
                            attack.armor_class,
                            attack.trap_sense_dodge,
                            attack.hit,
                            attack.seconds
                        )
                    }),
            );
            ui.form_defs(
                "trap_weapon_attack",
                "Resolve trap attack",
                &[
                    F::Text("Unique actual attack event", "trap_attack_event"),
                    F::Text("Registered trap ID", "trap"),
                    F::Text("Registered object launcher ID", "trap_source_actor"),
                    F::Text("Actual attack and AC source", "trap_attack_source"),
                    F::Num("Attack d20", "trap_attack_die"),
                    F::NumVal("Trap attack modifier", "trap_attack_modifier", "0"),
                    F::NumVal(
                        "Current baseline AC excluding Trap Sense",
                        "trap_baseline_ac",
                        "10",
                    ),
                    F::Check("Denied Dexterity against this attack", "denied_dexterity"),
                    F::CheckVal("Ranged weapon delivery", "trap_attack_ranged", true),
                    F::AreaVal(
                        "Actual weapon traits (JSON)",
                        "trap_weapon_traits",
                        r#"["piercing"]"#,
                    ),
                ],
            );
        },
    );
}

fn render_uncanny_and_trap_sense(ui: &mut FormCtx, d: &CharacterDraft) {
    if d.level_in_class("Barbarian") >= 2
        || d.level_in_class("Rogue") >= 4
        || d.level_in_class("Scout") >= 2
    {
        ui.details_form(
            "PHB/CAd Improved Uncanny Dodge",
            "Determine the flanking restriction from Barbarian, Rogue and Scout grants. Other causes of denied Dexterity can still permit sneak attack.",
            FormSpec::new(
                "core_uncanny_flanking",
                "Determine PHB/CAd flanking restriction",
            )
            .defs(&[F::Num(
                "Attacker's actual Rogue class levels",
                "rogue_levels",
            )]),
        );
    }
    if d.level_in_class("Barbarian") >= 3 || d.level_in_class("Rogue") >= 3 {
        ui.details_form(
            "Trap Sense defense",
            "Core I Barbarian and Rogue bonuses stack separately. This resolves a defense result; apply the trap's consequences separately.",
            FormSpec::new("trap_sense_defense", "Resolve Trap Sense defense").defs(&[
                F::Text("Registered trap ID", "trap"),
                F::Check(
                    "Denied Dexterity to AC against this trap attack",
                    "denied_dexterity",
                ),
                F::Num(
                    "Reflex d20 (optional; leave both fields blank for AC bonus only)",
                    "roll",
                ),
                F::Num("Trap Reflex DC (optional)", "dc"),
            ]),
        );
    }
}

fn render_mastery_and_skills(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Skill Mastery choices",
        "Record each acquired selection once, at acquisition. Enter one skill per line; the required count uses current Intelligence when recorded. Existing selections cannot be overwritten and later Intelligence changes do not change their skills.",
        |ui| {
            ui.status_items(d.skill_mastery.iter().map(|(slot, selection)| {
                format!("Selection {slot}: {}", selection.skills.join(", "))
            }));
            ui.form(
                FormSpec::new("skill_mastery_select", "Record mastery selection")
                    .defs(&[F::NumVal("Acquired selection number", "selection", "1")])
                    .when(d.build_history.is_some(), |f| {
                        f.defs(&[
                            F::NumVal(
                                "Original character level of the Rogue special-ability acquisition",
                                "mastery_level",
                                "10",
                            ),
                            F::Note("Historical capacity uses the recorded original level and ability choices. Current equipment and future Intelligence do not establish original capacity."),
                        ])
                    })
                    .defs(&[F::Area("Skills", "skills")]),
            );
        },
    );
    ui.details_form(
        "Skill check total",
        "This calculates the skill total. Task-specific prerequisites and results still apply.",
        FormSpec::new("skill_total", "Calculate total").defs(&[
            F::Text("Skill", "skill"),
            F::Num("D20 (leave blank to take 10)", "die"),
            F::Check("Threatened or distracted", "distracted"),
        ]),
    );
}

fn render_defensive_roll(ui: &mut FormCtx) {
    ui.details_form(
        "Defensive Roll",
        "Use before applying an incoming weapon hit or ordinary blow that would reduce HP to zero or less. Enter damage after other mitigation. This action applies damage once.",
        FormSpec::new("defensive_roll", "Roll with the blow").defs(&[
            F::Num("Incoming damage", "damage"),
            F::Num("Reflex d20", "reflex"),
            F::Num("Massive damage Fortitude d20, if needed", "massive"),
            F::Check("Aware of the blow", "aware"),
            F::Check("Denied Dexterity bonus", "denied_dexterity"),
            F::Sel("Damage source", "damage_source", DAMAGE_SOURCES),
        ]),
    );
}

fn render_slippery_mind(ui: &mut FormCtx, d: &CharacterDraft) {
    for (key, r) in d
        .class_play
        .martial_stealth
        .slippery_mind
        .iter()
        .filter(|(_, r)| !r.resolved)
    {
        ui.details_intro(
            format!("Slippery Mind: {}", r.casting),
            format!(
                "Retry due at encounter second {}; original DC {}.",
                r.due_seconds, r.dc
            ),
            |ui| {
                ui.p("Resolve at the one-round boundary or explicitly forgo this optional chance; it cannot be saved for a later turn.");
                ui.action_hidden(
                    "slippery_mind_forgo",
                    "Forgo this Slippery Mind retry",
                    &[("retry", key)],
                );
                if d.level_in_class("Swashbuckler") >= 11 {
                    ui.form(
                        FormSpec::new(
                            "swashbuckler_lucky_slippery",
                            "Queue conditional Lucky for this due retry",
                        )
                        .hidden("retry", key)
                        .defs(&[F::Num(
                            "Optional Lucky replacement d20 for a failed retry (shared daily use)",
                            "lucky_reroll",
                        )]),
                    );
                }
                ui.form(
                    FormSpec::new("slippery_mind", "Use the one retry")
                        .hidden("retry", key)
                        .defs(&[F::Num("Saving throw d20", "roll")]),
                );
            },
        );
    }
}

fn render_traps(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Traps (GM controls)",
        "Secret checks expose their result here. Resolve work time and triggered effects separately.",
        |ui| {
            ui.form_defs(
                "register_trap",
                "Register trap",
                &[
                    F::Text("Trap ID", "trap"),
                    F::NumVal("Search DC", "search_dc", "20"),
                    F::NumVal("Disable DC", "disable_dc", "20"),
                    F::Check("Magical", "magical"),
                    F::CheckVal("Can be disarmed", "disarmable", true),
                ],
            );
            for (key, t) in &d.class_play.martial_stealth.traps {
                ui.form(
                    FormSpec::new("trap_skill", "Resolve trap check")
                        .hidden("trap", key)
                        .note(format!(
                            "{key}: discovered {}; disabled {}; bypass {}; triggered {}",
                            t.discovered, t.disabled, t.party_can_bypass, t.triggered
                        ))
                        .defs(&[
                            F::Sel("Trap action", "trap_action", TRAP_ACTIONS),
                            F::Num("Secret d20 (blank declares taking 10)", "roll"),
                            F::CheckVal(
                                "Threatened or distracted (taking 10 requires matching Skill Mastery)",
                                "distracted",
                                true,
                            ),
                            F::CheckVal(
                                "Resolve tools and advance uninterrupted work time",
                                "resolve_work",
                                true,
                            ),
                            F::Check(
                                "No intervening hazard, combat event or interruption during this work",
                                "uninterrupted",
                            ),
                            F::Sel("Actual available tools", "tools", TRAP_TOOLS),
                            F::Sel("Device complexity", "complexity", TRAP_COMPLEXITIES),
                            F::NumVal(
                                "Tool modifier already included in skill total (-2 to +2)",
                                "included_tools",
                                "0",
                            ),
                            F::Text(
                                "Individual work-duration d4 results (blank for Search/simple device)",
                                "time_dice",
                            ),
                            F::Check(
                                "Leave no trace of tampering (+5 Disable Device DC)",
                                "no_trace",
                            ),
                        ]),
                );
            }
        },
    );
}

pub(super) fn defensive(
    e: &pcgen_engine::Engine,
    d: &CharacterDraft,
    f: &std::collections::BTreeMap<String, String>,
) -> super::forms::FormResult<pcgen_engine::class_play::PlayResult> {
    use super::forms::{number, value, FormError};
    let source =
        serde_json::from_value(serde_json::Value::String(value(f, "damage_source")?.into()))
            .map_err(|_| FormError::invalid_field("Invalid damage source"))?;
    Ok(e.defensive_roll(
        d,
        &pcgen_core::rogue::DefensiveRollRequest {
            damage: value(f, "damage")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid damage"))?,
            source,
            aware: f.contains_key("aware"),
            denied_dexterity: f.contains_key("denied_dexterity"),
            reflex_roll: number(f, "reflex")?,
            massive_damage_roll: f
                .get("massive")
                .filter(|s| !s.is_empty())
                .map(|s| {
                    s.parse()
                        .map_err(|_| FormError::invalid_field("Invalid massive damage roll"))
                })
                .transpose()?,
        },
    )?)
}

pub(super) fn mastery(
    e: &pcgen_engine::Engine,
    d: &CharacterDraft,
    f: &std::collections::BTreeMap<String, String>,
) -> super::forms::FormResult<CharacterDraft> {
    let skills = super::forms::value(f, "skills")?
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let selection = super::forms::number(f, "selection")?;
    let mut updated = if d.build_history.is_some() {
        e.select_historical_rogue_skill_mastery(
            d,
            super::forms::number(f, "mastery_level")?,
            selection,
            &skills,
        )?
    } else {
        e.select_rogue_skill_mastery(d, selection, &skills)?
    };
    updated.class_play.revision = updated
        .class_play
        .revision
        .checked_add(1)
        .ok_or_else(|| super::forms::FormError::rule_data("Revision overflow"))?;
    Ok(updated)
}

pub(super) fn skill_total(
    e: &pcgen_engine::Engine,
    d: &CharacterDraft,
    f: &std::collections::BTreeMap<String, String>,
) -> super::forms::FormResult<pcgen_engine::class_play::PlayResult> {
    let die = f
        .get("die")
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse()
                .map_err(|_| super::forms::FormError::invalid_field("Invalid d20"))
        })
        .transpose()?;
    let total = e.skill_check_total(
        d,
        super::forms::value(f, "skill")?,
        die,
        f.contains_key("distracted"),
    )?;
    let mut state = d.class_play.clone();
    state.revision = state
        .revision
        .checked_add(1)
        .ok_or_else(|| super::forms::FormError::rule_data("Revision overflow"))?;
    Ok(pcgen_engine::class_play::PlayResult {
        state,
        ledger: None,
        success: true,
        facts: vec![format!(
            "Skill total: {total}. Resolve the specific task using its normal requirements."
        )],
    })
}
