//! Riding relationships and reactive defense against recorded weapon hits.
use super::{
    form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec, SelectOption},
    forms::{number, value},
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

const MITIGATION_RULINGS: &[(&str, &str)] = &[
    ("", "Choose an agreed ruling"),
    (
        "after_ally_dr",
        "Apply ally DR, then divide damage; no second DR",
    ),
    (
        "before_recipient_dr",
        "Divide raw damage, then apply each recipient's DR",
    ),
];
const CONTACT_OPTIONS: &[(&str, &str)] = &[
    ("natural_weapon", "Natural weapon"),
    ("nonreach_melee_weapon", "Melee weapon without reach"),
    ("reach_melee_weapon", "Reach melee weapon (no retaliation)"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spirit Shaman") < 9
        && d.level_in_class("Knight") < 2
        && d.level_in_class("Monk") < 2
        && d.level_in_class("Ninja") < 6
        && d.class_play.combat.tactics.riding_mount.is_none()
        && d.class_play.combat.tactics.incoming_weapon_hits.is_empty()
        && !d.abilities.iter().any(|(_, name)| {
            [
                "mounted_combat",
                "Mounted Combat",
                "deflect_arrows",
                "Deflect Arrows",
            ]
            .iter()
            .any(|feat| name.eq_ignore_ascii_case(feat))
        })
    {
        return;
    }
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.details_intro(
        "Incoming weapon hits and defensive reactions",
        "Record a confirmed hit before reactions and damage. Riding relationships apply only to Mounted Combat.",
        |ui| {
            if let Some(turn) = d.class_play.combat.tactics.reactive_actions.as_ref() {
                ui.p(format!(
                    "Mounted Combat attempt already spent in recorded round {}: {}. A failed Ride check also spends that round's attempt; passing seconds does not refresh it.",
                    turn.turn,
                    d.class_play.combat.mounted_combat_used_turn == Some(turn.turn)
                ));
            }
            if d.level_in_class("Knight") >= 6 {
                render_shield_ally(ui, d);
            }
            ui.form_defs("record_riding_mount", "Record riding relationship", &[F::TextVal(
                "Current mount ID (blank to record dismount)",
                "mount",
                d.class_play.combat.tactics.riding_mount.as_deref().unwrap_or(""),
            )]);
            ui.form_defs("incoming_weapon_hit", "Record confirmed weapon hit before damage", &[
                F::Text("Unique confirmed hit ID", "hit_id"),
                F::Text("Attacker ID", "attacker"),
                F::Text("Target ID", "target"),
                F::Num("Opponent's attack check total", "attack_total"),
                F::Check("Ranged weapon hit (otherwise melee)", "ranged"),
                F::Check("Bludgeoning", "bludgeoning"),
                F::Check("Piercing", "piercing"),
                F::Check("Slashing", "slashing"),
                F::Check("Magic", "magic"),
                F::Check("Epic", "epic"),
                F::Check("Silver", "silver"),
                F::Check("Cold iron", "cold_iron"),
                F::Check("Adamantine", "adamantine"),
                F::Check("Good", "good"),
                F::Check("Evil", "evil"),
                F::Check("Lawful", "lawful"),
                F::Check("Chaotic", "chaotic"),
            ]);
            for (hit_id, hit) in &d.class_play.combat.tactics.incoming_weapon_hits {
                render_hit(ui, d, hit_id, hit);
            }
        },
    );
}

fn render_shield_ally(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.fieldset("Shield Ally", |ui| {
        ui.p("Requires native own-turn tracking. Activation spends an actual immediate action and its swift-action cost/debt. New protection ends when the knight's next actual own turn begins; advancing six seconds does not refresh the action or end this turn-bound effect.");
        ui.form_defs("shield_ally_activate", "Activate Shield Ally", &[
            F::TextVal(
                "Adjacent allied actor ID",
                "ally",
                d.class_play.combat.tactics.shield_ally.as_ref().map(|p| p.ally.as_str()).unwrap_or(""),
            ),
            F::Check("This is an actual available immediate-action window", "immediate_available"),
            F::ReqSel("Table ruling for damage reduction", "mitigation", MITIGATION_RULINGS),
        ]);
        if let Some(p) = &d.class_play.combat.tactics.shield_ally {
            ui.p(format!(
                "Protected ally: {}; ends at actual own turn {:?}; legacy-only expiration fallback: {} seconds; DR ruling: {:?}.",
                p.ally, p.ends_on_own_turn, p.expires, p.mitigation
            ));
            ui.action("shield_ally_end_turn", "End protection at knight's next turn");
        }
    });
    if let Some(turn) = d.class_play.combat.tactics.shield_ally_full_turn {
        ui.p(format!(
            "Improved Shield Ally full absorption committed in tracked own-turn cycle {turn}. More half-absorption choices remain possible while protection is active."
        ));
    }
}

fn render_hit(
    ui: &mut FormCtx,
    d: &CharacterDraft,
    hit_id: &str,
    hit: &pcgen_core::tactics::IncomingWeaponHit,
) {
    if !hit.cancelled
        && hit.resolved_damage.is_some()
        && hit.energy_shield.as_ref().is_some_and(|s| !s.resolved)
    {
        ui.form(
            FormSpec::new(
                "draconic_energy_shield",
                "Resolve Energy Shield contact once",
            )
            .hidden("hit_id", hit_id)
            .note(format!("Energy Shield contact for hit {hit_id}."))
            .defs(&[F::Sel(
                "Confirmed weapon contact",
                "contact",
                CONTACT_OPTIONS,
            )]),
        );
    }
    if hit.resolved_damage.is_some() {
        return;
    }
    ui.fieldset(format!("Hit {hit_id}"), |ui| {
        ui.p(format!("{} hits {} with attack total {}. Cancelled: {}.", hit.attacker, hit.target, hit.attack_total, hit.cancelled));
        let miss_pending = !hit.ki_dodge_checked
            && (hit.ninja_invisibility || hit.ninja_ki_miss_chance > 0 || hit.entropic_ward || hit.hexblade_unluck);
        if !hit.cancelled && miss_pending {
            ui.form(
                FormSpec::new("ninja_ki_dodge_check", "Resolve recorded concealment, warding or unluck")
                    .hidden("hit_id", hit_id)
                    .defs(&[
                        F::Num("Single concealment percentile roll", "percentile"),
                        F::NumVal("Other concealment remaining after attacker senses (0-50%)", "other_concealment", "0"),
                        F::Check("Attacker has effective True Seeing against this target", "true_seeing"),
                        F::Check("Attacker otherwise defeats this invisibility (effective See Invisibility or precise sense)", "bypass_invisible"),
                        F::Check("Attacker has Blind-Fight (reroll only on melee concealment miss)", "blind_fight"),
                        F::Num("Blind-Fight percentile reroll if first melee roll misses", "reroll"),
                    ]),
            );
        }
        if !hit.cancelled && !miss_pending && hit.spirit_form_defense.as_ref().is_some_and(|s| !s.resolved) {
            ui.form_defs("spirit_form_weapon_defense", "Resolve captured Spirit Form weapon defense once", &[
                F::TextVal("Actual incoming hit", "hit_id", hit_id),
                F::Check("Actual source weapon has ghost touch", "ghost_touch"),
                F::Num("Separate incorporeal percentile, only when required", "die"),
                F::Text("Weapon/source and ghost-touch presence/absence evidence", "source"),
            ]);
        }
        if !hit.cancelled && !miss_pending && hit.spirit_form_defense.as_ref().is_some_and(|s| s.resolved && (s.immune || s.ignored)) {
            ui.form_defs("spirit_form_weapon_zero", "Close Spirit Form weapon damage at zero", &[
                F::TextVal("Resolved immune/damage-ignored weapon hit", "hit_id", hit_id),
            ]);
            return;
        }
        if !hit.cancelled && !miss_pending && hit.target == "self" && hit.source == pcgen_core::tactics::PhysicalWeaponSource::Ranged {
            ui.form(
                FormSpec::new("deflect_arrows", "Deflect this pending hit (active feat required)")
                    .hiddens(&[("attack_id", hit_id), ("attacker", &hit.attacker), ("would_hit", "on")])
                    .defs(&[
                        F::Check("At least one hand holds nothing", "free_hand"),
                        F::Check("Aware of this attack", "aware"),
                        F::Check("Currently flat-footed", "flat_footed"),
                        F::Check("Unusually massive ranged weapon", "massive"),
                        F::Check("Attack generated by a spell effect", "spell_generated"),
                    ]),
            );
        }
        if !hit.cancelled && !miss_pending && !hit.mounted_combat_attempted && d.class_play.combat.tactics.riding_mount.as_deref() == Some(hit.target.as_str()) {
            ui.form(
                FormSpec::new("mounted_combat_reaction", "Try Mounted Combat reaction")
                    .hidden("hit_id", hit_id)
                    .number("Ride d20", "ride_die", ""),
            );
        }
        if !hit.cancelled
            && !miss_pending
            && d.level_in_class("Knight") >= 6
            && hit.shield_ally_absorption.is_none()
            && d.class_play.combat.tactics.shield_ally.as_ref().is_some_and(|p| p.ally == hit.target)
        {
            let full_avail = d.class_play.combat.tactics.reactive_actions.as_ref().is_some_and(|t| d.class_play.combat.tactics.shield_ally_full_turn != Some(t.turn))
                && d.class_play.combat.tactics.shield_ally_next_full <= d.class_play.scene.encounter.seconds;
            let mut shares = vec![SelectOption::new("half", "Half")];
            if d.level_in_class("Knight") >= 14 && full_avail {
                shares.push(SelectOption::new("all", "All (once per round)"));
            }
            ui.form(
                FormSpec::new("shield_ally_commit", "Commit absorption before rolling damage")
                    .hidden("hit_id", hit_id)
                    .select("Absorption before damage dice", "share", shares),
            );
        }
        if let Some(a) = &hit.shield_ally_absorption {
            ui.p(format!("Committed absorption: {:?}; DR ruling: {:?}.", a.share, a.mitigation));
        }
        if hit.cancelled {
            ui.action_hidden("incoming_weapon_cancelled_close", "Close cancelled hit without damage", &[("hit_id", hit_id)]);
        } else {
            ui.form(
                FormSpec::new("incoming_weapon_damage", "Apply this hit's physical damage once")
                    .hidden("hit_id", hit_id)
                    .defs(&[
                        F::NumVal("Base weapon damage dice count (exclude precision extras)", "dice_count", "1"),
                        F::NumVal("Die sides", "die_sides", "6"),
                        F::Num("Base dice total, including confirmed critical dice", "dice_total"),
                        F::NumVal("Base flat damage bonus (exclude precision extras)", "flat_bonus", "0"),
                        F::Num("Target massive-damage Fortitude d20, if needed", "massive"),
                    ])
                    .when(hit.target == "self" && hit.shield_ally_absorption.is_none(), |f| {
                        f.defs(&[
                            F::Check("Attempt acquired Defensive Roll on this potentially lethal hit", "defensive_roll"),
                            F::Num("Defensive Roll Reflex d20", "defensive_die"),
                            F::Check("Aware of this attack", "defensive_aware"),
                            F::Check("Denied Dexterity against this attack", "defensive_denied"),
                        ])
                    })
                    .for_each([("sneak", "Sneak Attack"), ("sudden", "Sudden Strike"), ("favored", "Favored Enemy")], |f, (p, label)| {
                        f.check(format!("Include separately qualified {label} damage"), format!("{p}_enabled"))
                            .number(format!("{label} dice count (Favored Enemy: zero)"), format!("{p}_count"), "0")
                            .number(format!("{label} die sides"), format!("{p}_sides"), "6")
                            .number(format!("{label} dice total (never critical-multiplied)"), format!("{p}_total"), "0")
                            .number(format!("{label} flat extra damage (Favored Enemy includes confirmed critical contribution)"), format!("{p}_flat"), "0")
                    })
                    .when(hit.shield_ally_absorption.is_some(), |f| {
                        f.number("Knight massive-damage Fortitude d20, if needed", "shield_massive", "")
                    }),
            );
        }
    });
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "shield_ally_activate" => {
            let mitigation = match value(f, "mitigation")? {
                "after_ally_dr" => pcgen_core::tactics::ShieldAllyMitigation::AfterAllyDr,
                "before_recipient_dr" => {
                    pcgen_core::tactics::ShieldAllyMitigation::BeforeRecipientDr
                }
                _ => return Err("Choose the table's DR ordering ruling".into()),
            };
            e.activate_shield_ally(
                d,
                value(f, "ally")?,
                mitigation,
                f.contains_key("immediate_available"),
            )
        }
        "shield_ally_end_turn" => e.end_shield_ally_at_next_turn(d),
        "shield_ally_commit" => {
            let share = match value(f, "share")? {
                "half" => pcgen_core::tactics::ShieldAllyShare::Half,
                "all" => pcgen_core::tactics::ShieldAllyShare::All,
                _ => return Err("Choose half or all absorption".into()),
            };
            e.commit_shield_ally(d, value(f, "hit_id")?, share)
        }
        "spirit_form_weapon_zero" => {
            let hit_id = value(f, "hit_id")?;
            if !d
                .class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(hit_id)
                .and_then(|hit| hit.spirit_form_defense.as_ref())
                .is_some_and(|defense| defense.resolved && (defense.immune || defense.ignored))
            {
                return Err(
                    "Resolve actual Spirit Form immunity/damage-ignore before zero closure".into(),
                );
            }
            e.resolve_incoming_weapon_damage(
                d,
                hit_id,
                &pcgen_core::tactics::IncomingWeaponDamage {
                    defensive_roll: None,
                    precision: vec![],
                    dice_count: 0,
                    die_sides: 0,
                    dice_total: 0,
                    flat_bonus: 0,
                    massive_roll: None,
                    shield_ally_massive_roll: None,
                },
            )
        }
        "spirit_form_weapon_defense" => {
            let die = f
                .get("die")
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse::<u32>()
                        .map_err(|_| "Invalid incorporeal percentile")
                })
                .transpose()?;
            e.resolve_spirit_form_weapon_defense(
                d,
                value(f, "hit_id")?,
                f.contains_key("ghost_touch"),
                die,
                value(f, "source")?,
            )
        }
        "record_riding_mount" => e.record_riding_mount(
            d,
            f.get("mount")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
        ),
        "incoming_weapon_hit" => {
            let mut traits = vec![];
            for key in [
                "bludgeoning",
                "piercing",
                "slashing",
                "magic",
                "epic",
                "silver",
                "cold_iron",
                "adamantine",
                "good",
                "evil",
                "lawful",
                "chaotic",
            ] {
                if f.contains_key(key) {
                    traits.push(
                        serde_json::from_value(serde_json::Value::String(key.into()))
                            .map_err(|_| "Invalid weapon trait")?,
                    );
                }
            }
            e.record_incoming_weapon_hit(
                d,
                value(f, "hit_id")?,
                value(f, "attacker")?,
                value(f, "target")?,
                value(f, "attack_total")?
                    .parse()
                    .map_err(|_| "Invalid attack total")?,
                if f.contains_key("ranged") {
                    pcgen_core::tactics::PhysicalWeaponSource::Ranged
                } else {
                    pcgen_core::tactics::PhysicalWeaponSource::Melee
                },
                traits,
            )
        }
        "mounted_combat_reaction" => {
            e.mounted_combat_reaction(d, value(f, "hit_id")?, number(f, "ride_die")?)
        }
        "incoming_weapon_cancelled_close" => {
            let hit_id = value(f, "hit_id")?;
            if !d
                .class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(hit_id)
                .is_some_and(|hit| hit.cancelled)
            {
                return Err("This hit is not cancelled".into());
            }
            e.resolve_incoming_weapon_damage(
                d,
                hit_id,
                &pcgen_core::tactics::IncomingWeaponDamage {
                    defensive_roll: None,
                    precision: vec![],
                    dice_count: 0,
                    die_sides: 0,
                    dice_total: 0,
                    flat_bonus: 0,
                    massive_roll: None,
                    shield_ally_massive_roll: None,
                },
            )
        }
        "incoming_weapon_damage" => e.resolve_incoming_weapon_damage(
            d,
            value(f, "hit_id")?,
            &pcgen_core::tactics::IncomingWeaponDamage {
                defensive_roll: if f.contains_key("defensive_roll") {
                    Some(pcgen_core::tactics::IncomingDefensiveRoll {
                        reflex_roll: number(f, "defensive_die")?,
                        aware: f.contains_key("defensive_aware"),
                        denied_dexterity: f.contains_key("defensive_denied"),
                    })
                } else {
                    None
                },
                precision: {
                    use pcgen_core::tactics::{IncomingPrecisionDamage, PrecisionDamageKind};
                    let mut components = vec![];
                    for (prefix, kind) in [
                        ("sneak", PrecisionDamageKind::SneakAttack),
                        ("sudden", PrecisionDamageKind::SuddenStrike),
                        ("favored", PrecisionDamageKind::FavoredEnemy),
                    ] {
                        if f.contains_key(&format!("{prefix}_enabled")) {
                            components.push(IncomingPrecisionDamage {
                                kind,
                                dice_count: number(f, &format!("{prefix}_count"))?,
                                die_sides: number(f, &format!("{prefix}_sides"))?,
                                dice_total: value(f, &format!("{prefix}_total"))?
                                    .parse()
                                    .map_err(|_| "Invalid extra damage total")?,
                                flat_bonus: value(f, &format!("{prefix}_flat"))?
                                    .parse()
                                    .map_err(|_| "Invalid extra damage bonus")?,
                            });
                        }
                    }
                    components
                },
                dice_count: number(f, "dice_count")?,
                die_sides: number(f, "die_sides")?,
                dice_total: value(f, "dice_total")?
                    .parse()
                    .map_err(|_| "Invalid damage dice total")?,
                flat_bonus: value(f, "flat_bonus")?
                    .parse()
                    .map_err(|_| "Invalid damage bonus")?,
                massive_roll: f
                    .get("massive")
                    .filter(|value| !value.is_empty())
                    .map(|value| value.parse().map_err(|_| "Invalid massive-damage die"))
                    .transpose()?,
                shield_ally_massive_roll: f
                    .get("shield_massive")
                    .filter(|value| !value.is_empty())
                    .map(|value| {
                        value
                            .parse()
                            .map_err(|_| "Invalid knight massive-damage die")
                    })
                    .transpose()?,
            },
        ),
        _ => Err("Unknown mounted combat operation".into()),
    }
}
