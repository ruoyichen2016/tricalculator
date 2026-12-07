//! Native Druid form selection and resource transitions.
use super::{
    form_spec::{
        FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList, SubmitSpec, ABILITIES,
    },
    forms::{number, value, FormError, FormResult},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const DRUID_FALL_REASONS: &[(&str, &str)] = &[
    ("abandoned_nature", "Abandoned reverence for nature"),
    ("prohibited_alignment", "Changed to a prohibited alignment"),
    ("taught_druidic", "Taught Druidic to a nondruid"),
];
const ITEM_KINDS: &[(&str, &str)] = &[("", "Choose"), ("armor", "Armor"), ("shield", "Shield")];
const ITEM_MATERIALS: &[(&str, &str)] = &[
    ("", "Choose"),
    ("metal", "Metal"),
    ("wood", "Wood (including functioning ironwood)"),
    ("other_nonmetal", "Other nonmetal"),
];
const MANEUVERABILITY: &[(&str, &str)] = &[
    ("", "No flight"),
    ("clumsy", "Clumsy"),
    ("poor", "Poor"),
    ("average", "Average"),
    ("good", "Good"),
    ("perfect", "Perfect"),
];
const SHAPE_KINDS: &[(&str, &str)] = &[
    ("animal", "Animal"),
    ("plant", "Plant creature"),
    ("air_elemental", "Air elemental"),
    ("earth_elemental", "Earth elemental"),
    ("fire_elemental", "Fire elemental"),
    ("water_elemental", "Water elemental"),
];
const SHAPE_SIZES: &[(&str, &str)] = &[
    ("tiny", "Tiny"),
    ("small", "Small"),
    ("medium", "Medium"),
    ("large", "Large"),
    ("huge", "Huge"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, e: &Engine) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    if e.ascetic_mage_available(d) {
        ui.details_form(
            "Ascetic Mage spell sacrifice",
            "",
            FormSpec::new("ascetic_mage_empower", "Sacrifice spell (swift action)").defs(&[
                F::Text("Daily casting track", "track"),
                F::Text("Known/prepared spell to sacrifice", "spell"),
            ]),
        );
    }
    if d.class_play.divine.wild_shape.is_some() {
        ui.details_form(
            "Adjudicated forced Wild Shape return",
            "",
            FormSpec::new("wild_shape_forced_return", "Record forced return")
                .defs(&[
                    F::Text("Forced-return event/source", "source"),
                    F::Check("The natural form has clear space and the return has been adjudicated", "natural_space_clear"),
                ])
                .footer("Record an externally resolved ending; this does not use the voluntary standard-action return."),
        );
    }
    if !d.class_play.companions.companion_shared_spells.is_empty() {
        ui.details("Companion and mount shared deliveries", |ui| {
            for (casting, link) in &d.class_play.companions.companion_shared_spells {
                ui.p(format!(
                    "{casting}: recipient {}; ended {}.",
                    link.companion, link.ended
                ));
                if let Some(reason) = d
                    .class_play
                    .companions
                    .companion_shared_end_reasons
                    .get(casting)
                {
                    ui.p(reason);
                }
                if !link.ended {
                    ui.form(
                        FormSpec::new(
                            "companion_shared_end",
                            "Record this recipient delivery ended",
                        )
                        .hidden("casting", casting)
                        .text(
                            "Adjudicated ending event/source",
                            "source",
                            "",
                        ),
                    );
                }
            }
        });
    }
    let druid = d.level_in_class("Druid");
    if druid > 0 {
        render_druid_standing_and_taboo(&mut ui, d);
    }
    if druid >= 1 || d.level_in_class("Ranger") >= 4 {
        render_animal_companion(&mut ui, d, e);
    }
    if druid >= 13 {
        render_thousand_faces(&mut ui, d);
    }
    if druid >= 5 {
        render_wild_shape(&mut ui, d);
    }
}

fn render_druid_standing_and_taboo(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details("Druid standing", |ui| {
        if let Some(fall) = &d.class_play.divine.druid_fall {
            ui.p(format!(
                "Recorded loss: {:?}; {}",
                fall.reason, fall.source_note
            ));
            ui.form_defs(
                "druid_atonement",
                "Record completed atonement",
                &[
                    F::Text("Completed atonement source and resolution", "note"),
                    F::Check("Appropriate atonement has been completed", "completed"),
                ],
            );
        } else {
            ui.form_defs(
                "druid_fall",
                "Record loss of Druid abilities",
                &[
                    F::Sel("Adjudicated cause", "reason", DRUID_FALL_REASONS),
                    F::Text("Source and adjudication note", "note"),
                ],
            );
        }
    });
    ui.details_intro(
        "Druid prohibited armor and shield use",
        "Record an already resolved equipment event. Material, wooden/ironwood exceptions and actual donning/removal actions are scene facts. Stop recording prohibited use only after all offending armor and shields are removed; a 24-hour power lockout then remains.",
        |ui| {
            let ongoing = d.encounter_ledger.is_druid_prohibited_equipment_worn()
                || d.class_play.divine.druid_equipment_uses.values().any(|i| i.prohibited());
            ui.p(format!(
                "Prohibited use ongoing: {ongoing}. Recorded lockout end: {:?}; current encounter second {}.",
                d.encounter_ledger.druid_equipment_lockout_until(), d.class_play.scene.encounter.seconds
            ));
            ui.form_defs("druid_equipment_violation", "Record aggregate equipment transition", &[
                F::CheckVal(
                    "Independent aggregate violation is ongoing (does not clear per-item evidence)",
                    "prohibited_worn",
                    d.encounter_ledger.is_druid_prohibited_equipment_worn(),
                ),
            ]);
            ui.p("Independent per-item evidence:");
            StatusList::from_items(d.class_play.divine.druid_equipment_uses.iter().map(|(item, ev)| {
                format!("{item}: {:?}, {:?}, in use {}, prohibited {}. Source: {}", ev.kind, ev.material, ev.in_use, ev.prohibited(), ev.source)
            }))
            .render_list(ui.out);
            ui.form(
                FormSpec::new("druid_equipment_use", "Record item evidence")
                    .defs(&[
                        F::Text("Stable item identity (reuse to update/remove from use)", "druid_item"),
                        F::Text("Source for actual material and use", "druid_item_source"),
                        F::Sel("Kind", "druid_item_kind", ITEM_KINDS),
                        F::Sel("Actual material", "druid_item_material", ITEM_MATERIALS),
                        F::Check("Actually wearing this armor or carrying this shield in use", "druid_item_in_use"),
                    ])
                    .footer("Wood classification covers only the Druid material taboo; it does not grant armor/shield proficiency. Expiry of ironwood or another material change requires updated evidence."),
            );
        },
    );
}

fn render_animal_companion(ui: &mut FormCtx, d: &CharacterDraft, e: &Engine) {
    ui.details_intro(
        "Animal companion configuration",
        "Record the character's current companion. Replacing a companion during play requires its own ceremony.",
        |ui| {
            if let Some(sel) = &d.animal_companion {
                ui.p(format!(
                    "{} companion record: {}.",
                    if d.class_play.companions.animal_companion_retired { "Retired" } else { "Current" },
                    sel.species
                ));
                ui.p(format!("Chosen bonus tricks: {:?}.", sel.bonus_tricks));
                if !d.class_play.companions.animal_companion_retired {
                    render_companion_growth(ui, d, e, sel);
                    ui.form(
                        FormSpec::new("animal_companion_synchronize", "Synchronize companion scene statistics")
                            .note("Replace the bound actor's base statistics with derived companion growth. Existing damage, temporary HP and afflictions are retained."),
                    );
                    ui.form_defs("animal_companion_trick", "Add permanent bonus trick", &[
                        F::Sel("Trick", "trick", pcgen_core::druid::COMPANION_TRICKS),
                        F::Check("Companion has scent (required for Track)", "scent"),
                    ]);
                    ui.form_defs("animal_companion_handle", "Command animal companion", &[
                        F::Sel("Trick", "trick", pcgen_core::druid::COMPANION_TRICKS),
                        F::Num("Handle Animal d20", "roll"),
                        F::Check("Push rather than handle", "push"),
                        F::Check("This trick is known from ordinary training", "trained"),
                        F::Check("Companion receives the command", "received"),
                        F::Check("Companion is physically capable of this task", "capable"),
                        F::Check("Companion has unrecorded injury or nonlethal damage", "injured"),
                    ]);
                    if let Some(actor) = sel.actor_id.as_deref() {
                        ui.form(
                            FormSpec::new("animal_companion_enchantment_save", "Resolve companion enchantment save")
                                .hidden("companion_target", actor)
                                .defs(&[F::Num("Nonspell enchantment Will save DC", "dc"), F::Num("Companion save d20", "roll")]),
                        );
                    }
                }
            }
            if let Some(c) = &d.class_play.companions.companion_ceremony {
                ui.p(format!("Prayer for {} began at second {}. Earliest completion: {}.", c.selection.species, c.started, c.completes_at));
                ui.form_defs("animal_companion_ceremony_complete", "Complete companion ceremony", &[
                    F::Check("Prayer has continued uninterrupted for the entire ceremony", "uninterrupted"),
                ]);
                ui.action("animal_companion_ceremony_interrupt", "Record interruption of prayer");
            }
            let species = pcgen_engine::animal_companion::CORE_ANIMAL_COMPANIONS.iter().map(|(n, _, _, _)| *n);
            let sel = d.animal_companion.as_ref();
            ui.form(
                FormSpec::with_submits(
                    "animal_companion_configure",
                    vec![
                        SubmitSpec::named("companion_mode", "configure", "Save existing companion configuration"),
                        SubmitSpec::named("companion_mode", "ceremony", "Release old companion and begin replacement prayer"),
                    ],
                )
                .select_values("Species", "species", species, sel.map(|s| s.species.as_str()))
                .defs(&[
                    F::TextVal("Creature race key (optional)", "companion_race", sel.and_then(|s| s.race_id.as_deref()).unwrap_or("")),
                    F::TextVal("Companion scene actor ID (optional)", "companion_actor", sel.and_then(|s| s.actor_id.as_deref()).unwrap_or("")),
                    F::CheckVal("Campaign is wholly or partly aquatic", "aquatic_campaign", sel.is_some_and(|s| s.aquatic_campaign)),
                ]),
            );
        },
    );
}

fn render_companion_growth(
    ui: &mut FormCtx,
    d: &CharacterDraft,
    e: &Engine,
    selection: &pcgen_core::druid::AnimalCompanionSelection,
) {
    let base = selection.base_profile.as_ref();
    let rolls = base
        .map(|p| {
            p.bonus_hit_die_rolls
                .iter()
                .map(|r| r.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_default();
    let ranks = base
        .map(|p| {
            p.base_skill_ranks_half
                .iter()
                .map(|(n, h)| format!("{n}={}.{}", h / 2, if h % 2 == 0 { 0 } else { 5 }))
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default();
    let feats = base.map(|p| p.base_feats.join("\n")).unwrap_or_default();
    let skills = base.map(|p| p.class_skills.join("\n")).unwrap_or_default();
    ui.details_intro(
        "Companion base creature and bonus Hit Dice",
        "Enter the ordinary creature's statistics before companion adjustments.",
        |ui| {
            ui.form(
                FormSpec::new("animal_companion_base_profile", "Save base profile and derive growth")
                    .text("Creature source (book/page or URL)", "base_source", base.map(|p| p.source.as_str()).unwrap_or(""))
                    .for_each(
                        [
                            ("Base Hit Dice", "base_hd", base.map(|p| p.hit_dice.to_string())),
                            ("Base hit points", "base_hp", base.map(|p| p.hit_points.to_string())),
                            ("Base attack bonus", "base_bab", base.map(|p| p.base_attack_bonus.to_string())),
                            ("Base Fortitude total", "base_fortitude", base.map(|p| p.fortitude.to_string())),
                            ("Base Reflex total", "base_reflex", base.map(|p| p.reflex.to_string())),
                            ("Base Will total", "base_will", base.map(|p| p.will.to_string())),
                            ("Base natural armor", "base_natural_armor", base.map(|p| p.natural_armor.to_string())),
                            ("Base normal AC", "base_ac", base.and_then(|p| p.armor_class).map(|v| v.to_string())),
                            ("Base touch AC", "base_touch_ac", base.and_then(|p| p.touch_armor_class).map(|v| v.to_string())),
                        ],
                        |f, (l, k, v)| f.number(l, k, v.unwrap_or_default()),
                    )
                    .for_each(ABILITIES, |f, s| {
                        let v = base.and_then(|p| p.scores.get(s)).map(|v| v.to_string()).unwrap_or_default();
                        f.number(format!("Base {s}"), format!("base_{s}"), v)
                    })
                    .defs(&[
                        F::TextVal("Individual bonus d8 rolls, separated by spaces", "bonus_d8", &rolls),
                        F::AreaVal("Base creature feats, one name per line", "base_feats", &feats),
                        F::AreaVal("Creature class skills, one name per line", "base_class_skills", &skills),
                        F::AreaVal("Base skill ranks, one Skill=rank per line (half ranks allowed)", "base_skill_ranks", &ranks),
                    ]),
            );
            if let (Some(base), Ok(growth)) = (base, e.animal_companion_growth(d, selection)) {
                ui.p(format!("Acquired ability increases: {:?}.", base.ability_increases));
                let range = base.hit_dice + 1..=base.hit_dice + growth.bonus_hit_dice;
                for hd in range.clone().filter(|hd| hd % 4 == 0 && !base.ability_increases.contains_key(hd)) {
                    ui.form(
                        FormSpec::new("animal_companion_ability_increase", "Record acquired +1 ability increase")
                            .hidden("hit_dice", hd.to_string())
                            .select_values(format!("Ability increase at total HD {hd}"), "ability", ABILITIES, None),
                    );
                }
                if let Some(hd) = range.clone().find(|hd| !base.skill_allocations.contains_key(hd)) {
                    ui.form(
                        FormSpec::new("animal_companion_skills", "Record skill-point purchases")
                            .hidden("hit_dice", hd.to_string())
                            .note(format!("Allocate skill points gained at total HD {hd}."))
                            .defs(&[F::Area("Purchases, one Skill=points per line", "purchases")]),
                    );
                }
                let feat_str = base
                    .feat_acquisitions
                    .iter()
                    .map(|(hd, c)| format!("HD {hd}: {}", c.feat_id))
                    .collect::<Vec<_>>()
                    .join(", ");
                ui.p(format!("Acquired feats: {feat_str}."));
                if let Some(hd) = range.filter(|hd| hd % 3 == 0).find(|hd| !base.feat_acquisitions.contains_key(hd)) {
                    ui.form(
                        FormSpec::new("animal_companion_feat", "Record acquired companion feat")
                            .hidden("hit_dice", hd.to_string())
                            .note(format!("Select the feat acquired at total HD {hd}."))
                            .text("Feat name or key", "feat", ""),
                    );
                }
            }
            match e.animal_companion_statistics(d, selection) {
                Ok(Some(st)) => {
                    ui.p(format!(
                        "Before unassigned advancement choices: HD {}, HP {}, BAB {}, Fort {}, Ref {}, Will {}, natural armor {}. Additional skill points {} ({} unallocated), feat slots {} ({} unassigned), unassigned ability increases {}.",
                        st.total_hit_dice, st.hit_points, st.base_attack_bonus, st.fortitude, st.reflex, st.will, st.natural_armor, st.additional_skill_points, st.unallocated_skill_points, st.additional_feat_slots, st.unassigned_feat_slots, st.unassigned_ability_increases
                    ));
                    let skill_ranks = st
                        .skill_ranks_half
                        .iter()
                        .map(|(n, h)| format!("{n} {}.{}", h / 2, if h % 2 == 0 { 0 } else { 5 }))
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.p(format!("Skill ranks: {skill_ranks}."));
                }
                Ok(None) => {}
                Err(error) => ui.p(error.to_string()),
            }
        },
    );
}

fn render_thousand_faces(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "A Thousand Faces",
        "Minor physical alteration of the body in natural form. Possessions and voice do not change. Changing or voluntarily restoring appearance spends a standard action on the tracked actual own turn; automatic expiration spends no action.",
        |ui| {
            if let Some(fx) = &d.class_play.divine.thousand_faces {
                ui.p(format!("{} — expires at encounter second {}.", fx.appearance.description, fx.expires));
                ui.action("thousand_faces_end", "Restore natural appearance");
            }
            ui.form_defs("thousand_faces_change", "Change body appearance", &[
                F::Text("Body appearance description", "appearance"),
                F::NumVal("Height change in inches (-12 to 12)", "height_change", "0"),
                F::Check("The body's general type remains the same", "same_body_type"),
                F::Check("Using this appearance to create a disguise", "disguise"),
            ]);
        },
    );
}

fn render_wild_shape(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.details_intro(
        "Wild Shape",
        "Assuming a form, changing forms and voluntarily returning to natural form each spend a standard action without provoking. Automatic expiration or death reversion spends no action. A new transformation also spends its own daily-pool use.",
        |ui| {
            if let Some(shape) = &d.class_play.divine.wild_shape {
                ui.p(format!("Current form: {}. Expires at encounter second {}.", shape.form.name, shape.expires));
                ui.action("wild_shape_end", "Return to natural form");
                if !shape.form.natural_attacks.is_empty() {
                    let slots: Vec<_> = shape
                        .form
                        .natural_attacks
                        .iter()
                        .enumerate()
                        .flat_map(|(i, atk)| (0..atk.count).map(move |ord| (i, ord, atk.name.as_str())))
                        .collect();
                    ui.form(
                        FormSpec::new("wild_shape_attacks", "Resolve natural attacks")
                            .check("Use a full attack (otherwise exactly one attack)", "full_attack")
                            .for_each(slots, |f, (i, ord, name)| {
                                f.fieldset(format!("{name} {}", ord + 1), |g| {
                                    g.prefixed(&format!("attack_{i}_{ord}_"), &[
                                        F::Text("Target ID (blank to skip)", "target"),
                                        F::Num("Attack d20", "roll"),
                                        F::Num("Damage dice total", "damage"),
                                        F::Num("Confirmation d20", "confirm"),
                                        F::Num("Full critical dice total", "critical"),
                                        F::Num("Target massive-damage save d20", "massive"),
                                    ])
                                })
                            }),
                    );
                }
            }
            ui.form(
                FormSpec::new("wild_shape_start", "Record Wild Shape use")
                    .defs(&[
                        F::Text("Creature form name", "name"),
                        F::Text("Creature source (book/page or URL)", "source"),
                        F::Num("Creature Hit Dice", "hit_dice"),
                        F::NumVal("Form natural armor bonus", "natural_armor", "0"),
                        F::NumVal("Form natural reach in feet", "reach", "5"),
                        F::Num("Walk speed in feet (0 if immobile)", "walk"),
                        F::Num("Fly speed in feet (optional)", "fly"),
                        F::Num("Swim speed in feet (optional)", "swim"),
                        F::Num("Climb speed in feet (optional)", "climb"),
                        F::Num("Burrow speed in feet (optional)", "burrow"),
                        F::Sel("Flight maneuverability", "maneuverability", MANEUVERABILITY),
                        F::Check("Form can speak intelligibly (animal forms cannot)", "speech"),
                        F::Check("Form has humanlike hands", "hands"),
                        F::Check("Form has the aquatic subtype", "aquatic"),
                        F::Check("Form can physically use a spell-trigger device", "trigger_items"),
                        F::Num("Form Strength", "strength"),
                        F::Num("Form Dexterity", "dexterity"),
                        F::Num("Form Constitution", "constitution"),
                        F::Sel("Form kind", "kind", SHAPE_KINDS),
                        F::SelAt("Size", "size", SHAPE_SIZES, Some("medium")),
                        F::Check("Familiar with this creature form", "familiar"),
                        F::Check("Creature has a template", "templated"),
                    ])
                    .for_each(0..4, |f, i| {
                        f.fieldset(format!("Natural attack profile {}", i + 1), |g| {
                            g.prefixed(&format!("natural_{i}_"), &[
                                F::Text("Attack name (blank if absent)", "name"),
                                F::Check("Primary natural weapon", "primary"),
                                F::NumVal("Number of attacks", "count", "1"),
                                F::NumVal("Damage dice count", "dice", "1"),
                                F::NumVal("Die sides", "sides", "6"),
                                F::NumVal("Critical threat range width (1 means 20)", "range", "1"),
                                F::NumVal("Critical multiplier", "multiplier", "2"),
                                F::Check("Bludgeoning", "bludgeoning"),
                                F::Check("Piercing", "piercing"),
                                F::Check("Slashing", "slashing"),
                            ])
                        })
                    }),
            );
        },
    );
}

pub(super) fn configure_base(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<CharacterDraft> {
    let mut scores = BTreeMap::new();
    for score in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        scores.insert(
            score.into(),
            value(f, &format!("base_{score}"))?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid base ability score"))?,
        );
    }
    let class_skills = value(f, "base_class_skills")?
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();
    let mut base_skill_ranks_half = BTreeMap::new();
    for line in value(f, "base_skill_ranks")?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let (name, rank) = line
            .split_once('=')
            .ok_or_else(|| FormError::invalid_field("Use Skill=rank for each base rank"))?;
        let (whole, fraction) = rank.trim().split_once('.').unwrap_or((rank.trim(), "0"));
        let half = whole
            .parse::<u32>()
            .map_err(|_| FormError::invalid_field("Invalid base rank"))?
            .checked_mul(2)
            .ok_or_else(|| FormError::invalid_field("Base rank overflow"))?
            .checked_add(match fraction {
                "0" => 0,
                "5" => 1,
                _ => {
                    return Err(FormError::invalid_field(
                        "Skill ranks must use whole or half ranks",
                    ))
                }
            })
            .ok_or_else(|| FormError::invalid_field("Base rank overflow"))?;
        if base_skill_ranks_half
            .insert(name.trim().into(), half)
            .is_some()
        {
            return Err(FormError::invalid_field("Duplicate base skill rank"));
        }
    }
    Ok(e.configure_companion_base_profile(
        d,
        pcgen_core::druid::CompanionBaseProfile {
            armor_class: f
                .get("base_ac")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid base AC"))
                })
                .transpose()?,
            touch_armor_class: f
                .get("base_touch_ac")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid base touch AC"))
                })
                .transpose()?,
            base_feats: value(f, "base_feats")?
                .lines()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect(),
            feat_acquisitions: BTreeMap::new(),
            class_skills,
            base_skill_ranks_half,
            skill_allocations: BTreeMap::new(),
            ability_increases: BTreeMap::new(),
            source: value(f, "base_source")?.trim().into(),
            hit_dice: number(f, "base_hd")?,
            hit_points: value(f, "base_hp")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid base hit points"))?,
            scores,
            base_attack_bonus: value(f, "base_bab")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid base attack bonus"))?,
            fortitude: value(f, "base_fortitude")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid Fortitude total"))?,
            reflex: value(f, "base_reflex")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid Reflex total"))?,
            will: value(f, "base_will")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid Will total"))?,
            natural_armor: number(f, "base_natural_armor")?,
            bonus_hit_die_rolls: value(f, "bonus_d8")?
                .split_whitespace()
                .map(|value| {
                    value
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid bonus d8 roll"))
                })
                .collect::<FormResult<Vec<_>>>()?,
        },
    )?)
}

fn execute_wild_shape_attacks(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    let shape = d
        .class_play
        .divine
        .wild_shape
        .as_ref()
        .ok_or_else(|| FormError::not_found("No Wild Shape"))?;
    let mut attacks = Vec::new();
    for (index, profile) in shape.form.natural_attacks.iter().enumerate() {
        for ordinal in 0..profile.count {
            let prefix = format!("attack_{index}_{ordinal}");
            let Some(target) = f
                .get(&format!("{prefix}_target"))
                .filter(|text| !text.trim().is_empty())
            else {
                continue;
            };
            let optional = |key: &str| -> FormResult<Option<u32>> {
                f.get(&format!("{prefix}_{key}"))
                    .filter(|text| !text.trim().is_empty())
                    .map(|text| {
                        text.parse()
                            .map_err(|_| FormError::invalid_field("Invalid attack die"))
                    })
                    .transpose()
            };
            attacks.push(pcgen_core::druid::ShapeStrike {
                attack_index: index,
                strike: pcgen_core::tactics::MeleeStrike {
                    target: target.trim().into(),
                    roll: number(f, &format!("{prefix}_roll"))?,
                    weapon_dice_roll: value(f, &format!("{prefix}_damage"))?
                        .parse()
                        .map_err(|_| FormError::invalid_field("Invalid damage total"))?,
                    confirmation_roll: optional("confirm")?,
                    critical_dice_roll: f
                        .get(&format!("{prefix}_critical"))
                        .filter(|text| !text.trim().is_empty())
                        .map(|text| {
                            text.parse()
                                .map_err(|_| FormError::invalid_field("Invalid critical damage"))
                        })
                        .transpose()?,
                    spell: pcgen_core::class_play::DefenseRequest {
                        massive_roll: optional("massive")?,
                        ..Default::default()
                    },
                },
            });
        }
    }
    Ok(e.wild_shape_attacks(d, &attacks, f.contains_key("full_attack"))?)
}

fn execute_wild_shape_start(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    use pcgen_core::druid::{ShapeMovement, ShapeMovementMode};
    let mut speeds = BTreeMap::new();
    for mode in [
        ShapeMovementMode::Walk,
        ShapeMovementMode::Fly,
        ShapeMovementMode::Swim,
        ShapeMovementMode::Climb,
        ShapeMovementMode::Burrow,
    ] {
        if let Some(speed) = f.get(mode.key()).filter(|value| !value.trim().is_empty()) {
            speeds.insert(
                mode,
                speed
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid movement speed"))?,
            );
        }
    }
    let flight_maneuverability = f
        .get("maneuverability")
        .filter(|value| !value.is_empty())
        .map(|value| {
            serde_json::from_value(serde_json::Value::String(value.clone()))
                .map_err(|_| FormError::invalid_field("Invalid flight maneuverability"))
        })
        .transpose()?;
    let mut natural_attacks = Vec::new();
    for index in 0..4 {
        let Some(name) = f
            .get(&format!("natural_{index}_name"))
            .filter(|text| !text.trim().is_empty())
        else {
            continue;
        };
        use pcgen_core::combat::WeaponTrait;
        let damage_types = [
            ("bludgeoning", WeaponTrait::Bludgeoning),
            ("piercing", WeaponTrait::Piercing),
            ("slashing", WeaponTrait::Slashing),
        ]
        .into_iter()
        .filter(|(key, _)| f.contains_key(&format!("natural_{index}_{key}")))
        .map(|(_, kind)| kind)
        .collect();
        natural_attacks.push(pcgen_core::druid::ShapeNaturalAttack {
            name: name.trim().into(),
            primary: f.contains_key(&format!("natural_{index}_primary")),
            count: number(f, &format!("natural_{index}_count"))?,
            dice_count: number(f, &format!("natural_{index}_dice"))?,
            die_sides: number(f, &format!("natural_{index}_sides"))?,
            critical_range: number(f, &format!("natural_{index}_range"))?,
            critical_multiplier: number(f, &format!("natural_{index}_multiplier"))?,
            damage_types,
        });
    }
    Ok(e.start_wild_shape(
        d,
        pcgen_core::druid::WildShapeForm {
            natural_attacks,
            movement: Some(ShapeMovement {
                speeds,
                flight_maneuverability,
            }),
            anatomy: Some(pcgen_core::druid::ShapeAnatomy {
                natural_armor: number(f, "natural_armor")?,
                reach_feet: number(f, "reach")?,
                aquatic: f.contains_key("aquatic"),
                intelligible_speech: f.contains_key("speech"),
                humanlike_hands: f.contains_key("hands"),
                can_use_trigger_items: f.contains_key("trigger_items"),
            }),
            physical: Some(pcgen_core::druid::ShapePhysicalScores {
                strength: value(f, "strength")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid form Strength"))?,
                dexterity: value(f, "dexterity")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid form Dexterity"))?,
                constitution: value(f, "constitution")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid form Constitution"))?,
            }),
            name: value(f, "name")?.trim().into(),
            source: value(f, "source")?.trim().into(),
            hit_dice: number(f, "hit_dice")?,
            familiar: f.contains_key("familiar"),
            templated: f.contains_key("templated"),
            kind: serde_json::from_value(serde_json::Value::String(value(f, "kind")?.into()))
                .map_err(|_| FormError::invalid_field("Invalid shape kind"))?,
            size: serde_json::from_value(serde_json::Value::String(value(f, "size")?.into()))
                .map_err(|_| FormError::invalid_field("Invalid shape size"))?,
        },
    )?)
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    match value(f, "op")? {
        "ascetic_mage_empower" => {
            Ok(e.empower_ascetic_mage(d, value(f, "track")?, value(f, "spell")?)?)
        }
        "wild_shape_forced_return" => Ok(e.record_wild_shape_forced_return(
            d,
            value(f, "source")?,
            f.contains_key("natural_space_clear"),
        )?),
        "companion_shared_end" => {
            Ok(e.record_shared_delivery_ended(d, value(f, "casting")?, value(f, "source")?)?)
        }
        "druid_fall" => Ok(e.record_druid_fall(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "reason")?.into()))
                .map_err(|_| FormError::invalid_field("Invalid Druid loss reason"))?,
            value(f, "note")?,
        )?),
        "druid_atonement" => {
            Ok(e.record_druid_atonement(d, value(f, "note")?, f.contains_key("completed"))?)
        }
        "druid_equipment_use" => Ok(e.record_druid_equipment_use(
            d,
            value(f, "druid_item")?,
            pcgen_core::druid::DruidEquipmentUse {
                source: value(f, "druid_item_source")?.trim().into(),
                kind: serde_json::from_value(serde_json::Value::String(
                    value(f, "druid_item_kind")?.into(),
                ))
                .map_err(|_| FormError::invalid_field("Choose armor or shield"))?,
                material: serde_json::from_value(serde_json::Value::String(
                    value(f, "druid_item_material")?.into(),
                ))
                .map_err(|_| FormError::invalid_field("Choose the actual material"))?,
                in_use: f.contains_key("druid_item_in_use"),
            },
        )?),
        "druid_equipment_violation" => {
            Ok(e.record_druid_prohibited_equipment(d, f.contains_key("prohibited_worn"))?)
        }
        "animal_companion_synchronize" => Ok(e.synchronize_animal_companion(d)?),
        "animal_companion_enchantment_save" => Ok(e.companion_enchantment_save(
            d,
            value(f, "companion_target")?,
            value(f, "dc")?
                .parse()
                .map_err(|_| FormError::invalid_field("Invalid save DC"))?,
            number(f, "roll")?,
        )?),
        "animal_companion_handle" => Ok(e.handle_animal_companion(
            d,
            pcgen_engine::animal_companion::HandleAnimalCompanionRequest {
                trick: serde_json::from_value(serde_json::Value::String(value(f, "trick")?.into()))
                    .map_err(|_| FormError::invalid_field("Invalid companion trick"))?,
                roll: number(f, "roll")?,
                push: f.contains_key("push"),
                known_normally: f.contains_key("trained"),
                command_received: f.contains_key("received"),
                physically_capable: f.contains_key("capable"),
                injured: f.contains_key("injured"),
            },
        )?),
        "animal_companion_ceremony_interrupt" => Ok(e.interrupt_companion_ceremony(d)?),
        "thousand_faces_end" => Ok(e.end_thousand_faces(d)?),
        "thousand_faces_change" => Ok(e.change_thousand_faces(
            d,
            pcgen_core::druid::ThousandFacesAppearance {
                description: value(f, "appearance")?.trim().into(),
                height_change_inches: value(f, "height_change")?
                    .parse()
                    .map_err(|_| FormError::invalid_field("Invalid height change"))?,
                same_body_type: f.contains_key("same_body_type"),
                used_as_disguise: f.contains_key("disguise"),
            },
        )?),
        "wild_shape_attacks" => execute_wild_shape_attacks(e, d, f),
        "wild_shape_end" => Ok(e.end_wild_shape(d)?),
        "wild_shape_start" => execute_wild_shape_start(e, d, f),
        _ => Err(FormError::invalid_field("Unknown Druid action")),
    }
}
