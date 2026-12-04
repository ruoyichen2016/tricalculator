//! Native Samurai actions and source-bound encounter facts.
use super::forms::{begin, checked, input, number, value};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let level = d.level_in_class("Samurai");
    if level == 0 {
        return;
    }
    out.push_str("<details><summary>Complete Warrior: Samurai</summary>");
    out.push_str("<details><summary>Blade readiness and Iaijutsu Master</summary><p>Initialize actual scene readiness once. This does not create a draw event. Confirm actual daisho identity from its source; a renamed ordinary sword does not qualify. Native drawing tracks this blade, while complete hand occupancy remains a separate fact.</p>");
    begin(out, id, d.class_play.revision, "samurai_blade_initialize");
    input(out, "Current equipment weapon ID", "equipment", "", "text");
    input(
        out,
        "Source for actual readiness and daisho identity",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "Blade already drawn in the initial scene",
        "drawn",
        false,
    );
    checked(
        out,
        "Actual masterwork katana or wakizashi identity confirmed",
        "daisho_confirmed",
        false,
    );
    out.push_str("<button>Initialize blade readiness</button></form>");
    for (equipment, blade) in &d.class_play.combat.samurai_blade_readiness {
        out.push_str(&format!(
            "<p>{}: {}; daisho identity confirmed {}. Source: {}</p>",
            super::ui::escape(equipment),
            if blade.drawn { "drawn" } else { "sheathed" },
            blade.daisho_confirmed,
            super::ui::escape(&blade.source)
        ));
        begin(
            out,
            id,
            d.class_play.revision,
            if blade.drawn {
                "samurai_sheathe"
            } else {
                "samurai_draw"
            },
        );
        out.push_str(&format!(
            "<input type=hidden name=equipment value=\"{}\">",
            super::ui::escape(equipment)
        ));
        if blade.drawn {
            out.push_str("<button>Sheathe blade: move action</button></form>");
        } else {
            input(out, "Unique native draw event", "event", "", "text");
            input(
                out,
                "Actual free-hand and blade source",
                "source",
                "",
                "text",
            );
            checked(out, "Actual free hand available", "free_hand", false);
            if level >= 5 {
                checked(
                    out,
                    "Use Iaijutsu Master free draw for confirmed daisho",
                    "free_draw",
                    false,
                );
            }
            out.push_str("<button>Draw blade and spend its action</button></form>");
        }
    }
    out.push_str("</details>");
    out.push_str("<p>Charisma-dependent powers require lawful alignment and honorable standing. Historical advancement reconstruction, full feat prerequisite identity and native atonement ritual casting remain incomplete.</p>");
    if let Some(source) = &d.class_play.combat.samurai_dishonor {
        out.push_str(&format!(
            "<p>Unresolved grave dishonor: {}</p>",
            super::ui::escape(source)
        ));
        begin(out, id, d.class_play.revision, "samurai_atonement");
        input(
            out,
            "Source for completed appropriate atonement",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Appropriate atonement actually completed",
            "completed",
            false,
        );
        checked(
            out,
            "Feudal lord offered this chance of redemption",
            "lord_redemption",
            false,
        );
        out.push_str("<button>Record completed Samurai atonement</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "samurai_dishonor");
        input(
            out,
            "Actual grave breach of bushido and source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Record grave dishonor</button></form>");
    }
    if let Some(source) = &d.class_play.combat.samurai_advancement_lock {
        out.push_str(&format!("<p>Permanent Samurai multiclass advancement lock: {}. Atonement does not remove this restriction.</p>",super::ui::escape(source)));
    }
    begin(
        out,
        id,
        d.class_play.revision,
        "samurai_prestige_permission",
    );
    input(
        out,
        "Additional DM-approved prestige class ID",
        "prestige_class",
        "",
        "text",
    );
    input(out, "Source for the DM's approval", "source", "", "text");
    checked(
        out,
        "DM explicitly approved this prestige class for Samurai advancement",
        "dm_approved",
        false,
    );
    out.push_str("<button>Record future prestige-class exception</button></form>");
    for (class, permission) in &d.class_play.combat.samurai_prestige_permissions {
        out.push_str(&format!("<p>Approved prestige exception: {} — {}. Existing locks and class prerequisites remain.</p>",super::ui::escape(class),super::ui::escape(&permission.source)));
    }
    if level >= 2 {
        out.push_str("<details><summary>Daisho full attack</summary><p>Use a masterwork katana and wakizashi, already drawn with one in each hand. Only trailing attacks may be omitted. Extra attacks from other effects and separate per-strike precision declarations remain incomplete.</p>");
        begin(out, id, d.class_play.revision, "samurai_daisho");
        for (prefix, label) in [
            ("katana", "Main-hand katana"),
            ("wakizashi", "Off-hand wakizashi"),
        ] {
            out.push_str(&format!("<fieldset><legend>{label}</legend>"));
            input(
                out,
                "Native equipment ID",
                &format!("{prefix}_equipment"),
                "",
                "text",
            );
            input(
                out,
                "Enhancement bonus",
                &format!("{prefix}_enhancement"),
                "0",
                "number",
            );
            input(
                out,
                "Material: ordinary, silver, cold_iron, adamantine",
                &format!("{prefix}_material"),
                "ordinary",
                "text",
            );
            checked(
                out,
                "Masterwork weapon",
                &format!("{prefix}_masterwork"),
                false,
            );
            for alignment in ["good", "evil", "lawful", "chaotic"] {
                checked(
                    out,
                    &format!("Weapon is {alignment}"),
                    &format!("{prefix}_{alignment}"),
                    false,
                );
            }
            out.push_str("</fieldset>");
        }
        checked(
            out,
            "Both blades already drawn and actual hand availability resolved",
            "draws_and_hands",
            false,
        );
        for index in 0..7 {
            out.push_str(&format!("<details><summary>Attack {}</summary>", index + 1));
            input(
                out,
                "Target actor ID (blank to omit remaining attacks)",
                &format!("daisho_{index}_target"),
                "",
                "text",
            );
            checked(
                out,
                "Use off-hand wakizashi",
                &format!("daisho_{index}_off"),
                false,
            );
            for (suffix, label) in [
                ("roll", "Attack d20"),
                ("damage", "Weapon dice total"),
                ("confirm", "Critical confirmation d20, if needed"),
                (
                    "critical",
                    "Full multiplied weapon dice total, if confirmed",
                ),
                ("massive", "Target massive-damage Fortitude d20, if needed"),
            ] {
                input(
                    out,
                    label,
                    &format!("daisho_{index}_{suffix}"),
                    "",
                    "number",
                );
            }
            out.push_str("</details>");
        }
        out.push_str("<button>Resolve daisho full attack</button></form></details>");
    }
    if level >= 3 {
        out.push_str("<p>Kiai Smite spends a daily use when shouting, at most once per round under Complete Warrior errata. Its next-attack benefit supports native melee, touch, ray and shuriken delivery; other physical ranged weapons remain incomplete.</p>");
        let capacity = if level >= 17 {
            4
        } else if level >= 12 {
            3
        } else if level >= 7 {
            2
        } else {
            1
        };
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get("samurai_kiai_smite")
            .copied()
            .unwrap_or(0);
        let turn = d.class_play.combat.tactics.reactive_actions.as_ref();
        let round_used =
            turn.is_some_and(|turn| d.class_play.combat.samurai_kiai_turn == Some(turn.turn));
        let available = turn.is_some_and(|turn| turn.own_turn_open)
            && !round_used
            && used < capacity
            && d.class_play.combat.samurai_kiai_bonus.is_none();
        out.push_str(&format!("<p>Kiai uses spent today: {used}/{capacity}; already used in the current recorded round: {round_used}. An open actual own turn is required. Consuming the pending attack benefit does not refresh the round limit.</p>"));
        if let Some(bonus) = d.class_play.combat.samurai_kiai_bonus {
            out.push_str(&format!("<p>Pending Kiai next attack: +{bonus} attack and HP damage; a miss consumes it.</p>"));
        }
        begin(out, id, d.class_play.revision, "samurai_kiai");
        out.push_str(if available {
            "<button>Shout Kiai Smite as a free action</button></form>"
        } else {
            "<button disabled>Shout Kiai Smite as a free action</button></form>"
        });
    }
    if level >= 6 {
        begin(out, id, d.class_play.revision, "samurai_staredown");
        input(out, "Shared Intimidate d20", "intimidate_die", "", "number");
        if level >= 10 {
            checked(
                out,
                "Mass Staredown: include all opponents within 30 feet",
                "mass",
                false,
            );
        }
        if level >= 14 {
            checked(
                out,
                "Use Improved Staredown as a move action",
                "use_move",
                false,
            );
        }
        out.push_str("<p>Ordinary use requires one threatened opponent who can see the Samurai. Record HD, Wisdom and actual size through scene controls. Enter fear-specific modifiers only, excluding ordinary Will base bonuses. Different recorded fear sources use native cumulative escalation; identical sources do not add stages.</p>");
        for (index, (target, _)) in d
            .class_play
            .scene
            .actors
            .iter()
            .filter(|(target, actor)| target.as_str() != "self" && !actor.allied && !actor.dead)
            .enumerate()
        {
            let key = |suffix: &str| format!("samurai_{index}_{suffix}");
            out.push_str(&format!(
                "<fieldset><legend>{}</legend><input type=hidden name=\"{}\" value=\"{}\">",
                super::ui::escape(target),
                key("target"),
                super::ui::escape(target)
            ));
            checked(out, "Include opponent", &key("include"), false);
            checked(out, "Can currently see the Samurai", &key("sees"), false);
            checked(
                out,
                "Actually threatened in melee",
                &key("threatened"),
                false,
            );
            input(out, "Opposed level-check d20", &key("die"), "10", "number");
            input(
                out,
                "Fear-specific save modifiers",
                &key("fear"),
                "0",
                "number",
            );
            input(
                out,
                "Source for visibility, threat and fear modifiers",
                &key("source"),
                "",
                "text",
            );
            out.push_str("</fieldset>");
        }
        out.push_str("<button>Resolve Staredown and spend its action</button></form>");
    }
    if level >= 20 {
        out.push_str("<p>Frightful Presence: record an actual completed blade draw, then resolve its frozen recipients consecutively. This control does not draw equipment or grant an action.</p>");
        begin(out, id, d.class_play.revision, "samurai_blade_draw");
        input(out, "Unique completed draw event", "event", "", "text");
        input(
            out,
            "Native equipment ID of drawn blade",
            "equipment",
            "",
            "text",
        );
        input(
            out,
            "Source for blade identity, hands and completed draw action",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Actual blade draw and its action cost already resolved",
            "draw_completed",
            false,
        );
        out.push_str("<button>Record completed blade draw</button></form>");
        for (event, draw) in d
            .class_play
            .combat
            .samurai_blade_draws
            .iter()
            .filter(|(_, draw)| {
                draw.seconds == d.class_play.scene.encounter.seconds
                    && draw.next_resolution_revision == Some(d.class_play.revision)
            })
        {
            for (target, hd) in &draw.recipients {
                if d.class_play
                    .scene
                    .frightful_presence_events
                    .get(event)
                    .is_some_and(|effect| effect.recipients.contains(target))
                {
                    continue;
                }
                begin(out, id, d.class_play.revision, "samurai_presence");
                out.push_str(&format!("<p>{}: frozen {} HD, DC {}.</p><input type=hidden name=event value=\"{}\"><input type=hidden name=target value=\"{}\">",super::ui::escape(target),hd,draw.dc,super::ui::escape(event),super::ui::escape(target)));
                input(out, "Will d20 (blank if immune)", "save_die", "", "number");
                for index in 0..4 {
                    input(
                        out,
                        &format!("Duration d6 {}", index + 1),
                        &format!("duration_{index}"),
                        "1",
                        "number",
                    );
                }
                out.push_str("<button>Resolve this recipient</button></form>");
            }
        }
    }
    out.push_str("</details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "samurai_kiai" => engine.activate_samurai_kiai(d),
        "samurai_blade_initialize" => engine.initialize_samurai_blade(
            d,
            value(f, "equipment")?,
            f.contains_key("drawn"),
            f.contains_key("daisho_confirmed"),
            value(f, "source")?,
        ),
        "samurai_draw" => engine.draw_samurai_blade(
            d,
            value(f, "event")?,
            value(f, "equipment")?,
            f.contains_key("free_draw"),
            f.contains_key("free_hand"),
            value(f, "source")?,
        ),
        "samurai_sheathe" => engine.sheathe_samurai_blade(d, value(f, "equipment")?),
        "samurai_daisho" => {
            let weapon = |prefix: &str| -> Result<pcgen_core::combat::WeaponSetup, String> {
                let alignments = [
                    ("good", pcgen_core::combat::WeaponTrait::Good),
                    ("evil", pcgen_core::combat::WeaponTrait::Evil),
                    ("lawful", pcgen_core::combat::WeaponTrait::Lawful),
                    ("chaotic", pcgen_core::combat::WeaponTrait::Chaotic),
                ]
                .into_iter()
                .filter(|(name, _)| f.contains_key(&format!("{prefix}_{name}")))
                .map(|(_, kind)| kind)
                .collect();
                Ok(pcgen_core::combat::WeaponSetup {
                    equipment: value(f, &format!("{prefix}_equipment"))?.into(),
                    enhancement: number(f, &format!("{prefix}_enhancement"))?,
                    material: serde_json::from_value(serde_json::Value::String(
                        value(f, &format!("{prefix}_material"))?.into(),
                    ))
                    .map_err(|_| "Invalid daisho material")?,
                    masterwork: f.contains_key(&format!("{prefix}_masterwork")),
                    two_handed: false,
                    alignments,
                })
            };
            let mut strikes = vec![];
            let mut gap = false;
            for index in 0..7 {
                let key = |suffix: &str| format!("daisho_{index}_{suffix}");
                let target = f
                    .get(&key("target"))
                    .map(|value| value.trim())
                    .unwrap_or("");
                if target.is_empty() {
                    gap = true;
                    continue;
                }
                if gap {
                    return Err("Only trailing daisho attacks may be omitted".into());
                }
                let optional = |suffix: &str| -> Result<Option<u32>, String> {
                    f.get(&key(suffix))
                        .filter(|value| !value.trim().is_empty())
                        .map(|value| value.parse().map_err(|_| format!("Invalid {suffix} d20")))
                        .transpose()
                };
                let critical = f
                    .get(&key("critical"))
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| "Invalid critical dice total"))
                    .transpose()?;
                let defense = pcgen_core::class_play::DefenseRequest {
                    massive_roll: optional("massive")?,
                    ..pcgen_core::class_play::DefenseRequest::default()
                };
                strikes.push(pcgen_core::samurai::DaishoStrike {
                    off_hand: f.contains_key(&key("off")),
                    strike: pcgen_core::tactics::MeleeStrike {
                        target: target.into(),
                        roll: number(f, &key("roll"))?,
                        weapon_dice_roll: value(f, &key("damage"))?
                            .parse()
                            .map_err(|_| "Invalid daisho damage dice")?,
                        confirmation_roll: optional("confirm")?,
                        critical_dice_roll: critical,
                        spell: defense,
                    },
                });
            }
            engine.samurai_daisho_full_attack(
                d,
                &weapon("katana")?,
                &weapon("wakizashi")?,
                &strikes,
                f.contains_key("draws_and_hands"),
            )
        }
        "samurai_dishonor" => engine.record_samurai_dishonor(d, value(f, "source")?),
        "samurai_atonement" => engine.record_samurai_atonement(
            d,
            value(f, "source")?,
            f.contains_key("completed"),
            f.contains_key("lord_redemption"),
        ),
        "samurai_prestige_permission" => engine.record_samurai_prestige_permission(
            d,
            value(f, "prestige_class")?,
            value(f, "source")?,
            f.contains_key("dm_approved"),
        ),
        "samurai_blade_draw" => engine.record_samurai_blade_draw(
            d,
            value(f, "event")?,
            value(f, "equipment")?,
            value(f, "source")?,
            f.contains_key("draw_completed"),
        ),
        "samurai_presence" => {
            let save_die = f
                .get("save_die")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid Will d20"))
                .transpose()?;
            let dice = [
                number(f, "duration_0")?,
                number(f, "duration_1")?,
                number(f, "duration_2")?,
                number(f, "duration_3")?,
            ];
            engine.resolve_samurai_frightful_presence(
                d,
                value(f, "event")?,
                value(f, "target")?,
                save_die,
                dice,
            )
        }
        "samurai_staredown" => {
            let mut opponents = vec![];
            for index in 0..d.class_play.scene.actors.len() {
                let key = |suffix: &str| format!("samurai_{index}_{suffix}");
                if !f.contains_key(&key("include")) {
                    continue;
                }
                opponents.push(pcgen_core::samurai::StaredownOpponent {
                    target: value(f, &key("target"))?.into(),
                    level_die: number(f, &key("die"))?,
                    fear_save_modifier: value(f, &key("fear"))?
                        .parse()
                        .map_err(|_| "Invalid fear-specific modifier")?,
                    can_see_samurai: f.contains_key(&key("sees")),
                    threatened_in_melee: f.contains_key(&key("threatened")),
                    source: value(f, &key("source"))?.into(),
                });
            }
            engine.resolve_samurai_staredown(
                d,
                number(f, "intimidate_die")?,
                f.contains_key("mass"),
                f.contains_key("use_move"),
                &opponents,
            )
        }
        _ => Err("Unknown Samurai action".into()),
    }
}
