//! English ordinary forms for the bounded Warforged case; all calculations live in the engine.
use super::form_spec::{
    paragraph, DetailsSpec, FieldBuilder, FormSpec, SectionSpec, SelectOption, StatusList,
    TableSpec,
};
use super::*;
use axum::Form;
use pcgen_engine::incarnum::*;
use pcgen_engine_cases::{
    incarnum_case::{IncarnumCase, IncarnumCaseReport},
    EngineCasesExt,
};
use std::{collections::BTreeMap, fmt::Write};

const INVESTMENTS: [(&str, &str); 11] = [
    ("kiss", "Kiss of the Shadows"),
    ("shadow", "Embrace of Shadow"),
    ("sight", "Sight of the Eyeless"),
    ("chill", "Soulchilling Strike"),
    ("strike", "Incandescent Strike"),
    ("healing", "Fast Healing"),
    ("step", "Step of the Bodiless"),
    ("blink", "Blink Shirt"),
    ("worm", "Wormtail Belt"),
    ("avatar", "Totem Avatar"),
    ("girallon", "Girallon Arms"),
];

const TOTEM_BINDS: &[(&str, &str)] = &[
    ("Blink Shirt", "Blink Shirt: move-action teleport"),
    ("Totem Avatar", "Totem Avatar: natural damage"),
    ("Wormtail Belt", "Wormtail Belt: exclusive stinger"),
    (
        "Girallon Arms",
        "Girallon Arms: two free claws with two held weapons",
    ),
];

const TARGET_CHECKS: &[(&str, &str, bool)] = &[
    ("denied", "Target denied Dexterity", true),
    (
        "flank",
        "Target flanked under Kiss adjacent-square rule",
        false,
    ),
    ("immune", "Target immune to sneak attack", false),
    ("concealment", "Target has concealment", false),
    ("gloves", "Gloves of the Balanced Hand equipped", true),
    (
        "slam",
        "Allow body slam with both weapon hands occupied (explicit assumption)",
        true,
    ),
    (
        "chill_used",
        "Soulchilling already triggered this round",
        false,
    ),
];

const ACTION_SEQUENCES: &[(&str, &str)] = &[
    ("charge", "Pouncing Charge"),
    ("full", "Ordinary full attack"),
    ("blink_attack", "Blink Shirt then full attack"),
    ("leap_attack", "Sudden Leap then full attack"),
    (
        "mongoose",
        "Dancing Mongoose then full attack (not in repaired training)",
    ),
    ("reallocate_leap", "Reallocate then Sudden Leap"),
    ("heal", "Fast Healing tick at turn start (already active)"),
    ("wrt", "White Raven Tactics on another ally at 10 feet"),
];

fn field_val(f: &BTreeMap<String, String>, key: &str, default: &str) -> String {
    f.get(key).cloned().unwrap_or_else(|| default.to_string())
}

fn select_pairs(pairs: &[(&str, &str)], current: &str) -> Vec<SelectOption> {
    pairs
        .iter()
        .map(|&(k, l)| SelectOption::new(k, l).selected(k == current))
        .collect()
}

fn render_allocation_form(
    out: &mut String,
    id: &str,
    c: &IncarnumCase,
    f: &BTreeMap<String, String>,
) {
    let bind = field_val(f, "bind", "Blink Shirt");
    let action = field_val(f, "action", "charge");
    SectionSpec::new("incarnum-allocation", "Allocation and target").render(out, |out| {
        FormSpec::new("incarnum_replay", "Recalculate case")
            .action("/incarnum")
            .hidden("submitted", "1")
            .select("Totem bind", "bind", select_pairs(TOTEM_BINDS, &bind))
            .for_each(INVESTMENTS, |form, (key, name)| {
                let default = c
                    .loadout
                    .investments
                    .get(name)
                    .copied()
                    .unwrap_or(0)
                    .to_string();
                form.number(name, key, field_val(f, key, &default))
            })
            .number(
                "Target distance at attack (feet)",
                "distance",
                field_val(f, "distance", "20"),
            )
            .number(
                "Fast Healing rounds already spent today",
                "spent",
                field_val(f, "spent", "0"),
            )
            .for_each(TARGET_CHECKS, |form, &(key, label, default)| {
                let checked = if f.is_empty() {
                    default
                } else {
                    f.contains_key(key)
                };
                form.checked(label, key, checked)
            })
            .select(
                "Action sequence",
                "action",
                select_pairs(ACTION_SEQUENCES, &action),
            )
            .render(out, id, 0);
    });
}

fn apply_form_inputs(c: &mut IncarnumCase, f: &BTreeMap<String, String>) -> forms::FormResult<()> {
    if f.is_empty() {
        return Ok(());
    }
    c.loadout.investments.clear();
    for (key, name) in INVESTMENTS {
        let n = field_val(f, key, "0").parse::<u32>().map_err(|_| {
            forms::FormError::invalid_field(format!("{name}: enter a nonnegative integer"))
        })?;
        if n > 0 {
            c.loadout.investments.insert(name.into(), n);
        }
    }
    let bind = field_val(f, "bind", "Blink Shirt");
    if !CASE_SOULMELDS.contains(&bind.as_str()) {
        return Err(forms::FormError::invalid_field("Unknown totem bind"));
    }
    c.loadout.binds = BTreeMap::from([(bind.clone(), "Totem".into())]);
    if bind == "Girallon Arms" {
        c.loadout.shaped[2] = bind;
    }
    c.turn.target_feet = field_val(f, "distance", "20")
        .parse()
        .map_err(|_| forms::FormError::invalid_field("Invalid target distance"))?;
    c.turn.healing_rounds_spent = field_val(f, "spent", "0")
        .parse()
        .map_err(|_| forms::FormError::invalid_field("Invalid spent rounds"))?;
    c.turn.denied_dex = f.contains_key("denied");
    c.turn.flanking = f.contains_key("flank");
    c.turn.precision_immune = f.contains_key("immune");
    c.turn.target_concealment = f.contains_key("concealment");
    c.turn.gloves = f.contains_key("gloves");
    c.turn.slam_available = f.contains_key("slam");
    c.turn.soulchilling_used_this_round = f.contains_key("chill_used");
    c.turn.actions = match field_val(f, "action", "charge").as_str() {
        "charge" => vec![IncarnumAction::PouncingCharge {
            feet: 20,
            path_clear: true,
        }],
        "full" => vec![IncarnumAction::FullAttack],
        "blink_attack" => vec![
            IncarnumAction::Blink { feet: 10 },
            IncarnumAction::FullAttack,
        ],
        "leap_attack" => vec![
            IncarnumAction::SuddenLeap {
                feet: 5,
                jump_check: 10,
                running_start: false,
            },
            IncarnumAction::FullAttack,
        ],
        "mongoose" => vec![IncarnumAction::DancingMongoose, IncarnumAction::FullAttack],
        "reallocate_leap" => vec![
            IncarnumAction::Reallocate {
                investments: c.loadout.investments.clone(),
            },
            IncarnumAction::SuddenLeap {
                feet: 5,
                jump_check: 10,
                running_start: false,
            },
        ],
        "heal" => vec![IncarnumAction::FastHealingTick],
        "wrt" => vec![IncarnumAction::WhiteRavenTactics {
            target_is_self: false,
            feet: 10,
            actor_initiative: 15,
            ally_initiative: 20,
        }],
        _ => return Err(forms::FormError::invalid_field("Unknown action sequence")),
    };
    Ok(())
}

fn render_report(out: &mut String, r: &IncarnumCaseReport) {
    SectionSpec::new("incarnum-audit", "Original build audit").render(out, |out| {
        for e in &r.build_errors {
            super::ui::notice(out, e, true);
        }
        paragraph(
            out,
            "Standard multiclass BAB is 15, not 16. Bonus Essentia contributes once: the corrected pool is 14. Warblade IL 11 does not grant a new stance at Warblade 2.",
        );
        let mut milestones = TableSpec::new([
            "Level",
            "BAB",
            "Essentia (one Bonus Essentia)",
            "Sneak dice",
            "IL",
            "Ordinary attacks",
        ]);
        for row in &r.milestones {
            milestones = milestones.row([
                row.level.to_string(),
                row.bab.to_string(),
                row.essentia.to_string(),
                format!("{}d6", row.sneak_dice),
                row.warblade_il
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "—".into()),
                row.ordinary_attacks.to_string(),
            ]);
        }
        milestones.render(out);
        paragraph(
            out,
            "Milestones assume the stated gloves from level 12 and an available body slam; no soulmeld attacks or boosts included.",
        );
    });
    SectionSpec::new("incarnum-probe", "Repair probe").render(out, |out| {
        for e in &r.repaired_training.errors {
            super::ui::notice(out, e, true);
        }
        let s = &r.allocation_probe;
        paragraph(
            out,
            &format!(
                "Pool {}; allocated {}; capacity {} per ordinary target. Meldshaper level {}; {} soulmelds; {} chakra bind.",
                s.pool, s.allocated, s.capacity, s.meldshaper_level, s.soulmeld_limit, s.bind_limit
            ),
        );
        for e in &s.errors {
            super::ui::notice(out, e, true);
        }
        if s.errors.is_empty() {
            paragraph(
                out,
                &format!(
                    "Own-turn reach: {} feet; threatened reach outside your turn: {} feet. Miss chance: {}%; blindsight: {} feet. Fast Healing {} for at most {} rounds/day.",
                    s.effects.own_turn_reach_feet,
                    s.effects.threatened_reach_feet,
                    s.effects.miss_chance,
                    s.effects.blindsight_feet,
                    s.effects.fast_healing,
                    s.effects.healing_rounds_per_day
                ),
            );
        }
        let p = &r.turn_probe;
        for e in &p.errors {
            super::ui::notice(out, e, true);
        }
        paragraph(
            out,
            &format!(
                "{} attack opportunities; at most {} Soulchilling trigger this round. Healing this turn: {}; healing rounds remaining: {}.",
                p.attacks.len(),
                p.soulchilling_triggers_max,
                p.healing_this_turn,
                p.healing_rounds_remaining
            ),
        );
        paragraph(
            out,
            "Bonuses below exclude ability, equipment and situational bonuses except charge and Girallon claw enhancement. Damage columns are additions per qualifying hit; no attack or damage rolls are assumed.",
        );
        let mut attacks = TableSpec::new([
            "Attack",
            "Base bonus",
            "Sneak",
            "Craven",
            "Incarnum damage",
        ]);
        for a in &p.attacks {
            attacks = attacks.row([
                a.weapon.clone(),
                format!("{:+}", a.base_bonus),
                format!("{}d6", a.sneak_dice),
                a.craven_damage.to_string(),
                a.incarnum_damage.to_string(),
            ]);
        }
        attacks.render(out);
        DetailsSpec::new("Action ledger and assumptions").render(out, |out| {
            StatusList::from_items(p.log.iter().chain(r.assumptions.iter()).cloned())
                .render_list(out);
        });
    });
}

fn render(state: &AppState, id: &str, f: &BTreeMap<String, String>) -> String {
    let mut out = super::ui::start(
        super::ui::Page::Cases,
        id,
        "Incarnum stress replay",
        "Complete class progressions first; original build errors and a separate repair probe.",
        &[],
    );
    let q = super::ui::id_query(id);
    let _ = write!(
        out,
        "<p class=\"sub-nav\"><a href=\"/cases{q}\">← All cases</a> <a href=\"/classes{q}\">Full class tables</a> <a href=\"/martial{q}\">Shadow Pounce case</a> <a href=\"/joker{q}\">Joker case</a></p>"
    );
    paragraph(
        &mut out,
        "Read-only case study. The original post omits abilities, alignment and skill history. This probe assumes NG, CON 14, medium size, speed 30 and two light weapons. It removes the duplicate Bonus Essentia and replaces Dancing Mongoose with Wolf Fang Strike. These changes do not certify the original character.",
    );
    let result = (|| -> forms::FormResult<()> {
        let mut c = pcgen_engine_cases::cases::warforged_umbral_case()?.clone();
        render_allocation_form(&mut out, id, &c, f);
        apply_form_inputs(&mut c, f)?;
        let engine = cached_engine(
            state,
            &state
                .config
                .cohort_root
                .join(super::DEFAULT_RULE_PROFILE_REL),
        )?;
        let report = engine.audit_incarnum_case(&c);
        render_report(&mut out, &report);
        Ok(())
    })();
    if let Err(e) = result {
        super::ui::notice_form_error(&mut out, &e);
    }
    super::ui::finish(
        &mut out,
        "ECS supernatural healing is halved for Warforged. Read-only probe; saved resources and HP are not changed",
    );
    out
}

pub(super) async fn page(
    State(state): State<AppState>,
    Query(q): Query<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = q.get("id").cloned().unwrap_or_default();
    super::ui::render_blocking(
        super::ui::Page::Cases,
        id.clone(),
        "Incarnum stress replay",
        move || {
            let empty = BTreeMap::new();
            let active = if q.contains_key("submitted") {
                &q
            } else {
                &empty
            };
            render(&state, &id, active)
        },
    )
    .await
}

pub(super) async fn replay(
    Form(mut f): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    f.remove("revision");
    f.remove("op");
    super::flash::redirect_form_map("/incarnum", f)
}
