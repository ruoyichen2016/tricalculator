//! Sourced ammunition quantities; external throw records are not native attacks.
use super::forms::{begin, checked, input, value};
use super::ui::escape;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Five-foot land step</summary>");
    begin(out, id, d.class_play.revision, "five_foot_step");
    for (label, key) in [
        ("Unique movement event", "event"),
        ("Adjacent destination grid x", "x"),
        ("Adjacent destination grid y", "y"),
        ("Actual route and terrain source", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(out, "No other movement this turn", "no_other", false);
    checked(
        out,
        "Ordinary unhampered land route, including visibility",
        "unhampered",
        false,
    );
    checked(out, "Destination actually clear", "clear", false);
    out.push_str("<button>Take five-foot step (no action)</button></form></details>");
    out.push_str("<details><summary>Source-bound attack wards on other actors</summary><p>Record an already active external Entropic Shield or Aura of Unluck. This records its remaining duration and source; it does not cast or activate an ability.</p>");
    begin(out, id, d.class_play.revision, "attack_ward_record");
    for (label, key) in [
        ("Unique effect ID", "ward"),
        ("External recipient actor", "target"),
        ("Effect: entropic_shield or aura_of_unluck", "kind"),
        ("Actual remaining seconds", "seconds"),
        ("Original effect source", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(
        out,
        "Actual effect already active on this actor",
        "actual",
        false,
    );
    out.push_str("<button>Record active ward</button></form>");
    begin(out, id, d.class_play.revision, "attack_ward_end");
    input(out, "Effect ID", "ward", "", "text");
    input(
        out,
        "Actual ending or suppression source",
        "source",
        "",
        "text",
    );
    out.push_str("<button>End recorded ward</button></form>");
    for ward in &d.class_play.combat.external_attack_wards {
        out.push_str(&format!(
            "<p>Ward {}: {:?} on {}, expires {}, ended {:?}; source {}.</p>",
            escape(&ward.id),
            ward.kind,
            escape(&ward.target),
            ward.expires,
            ward.ended,
            escape(&ward.source)
        ));
    }
    out.push_str("</details>");
    out.push_str("<details><summary>Shuriken attacks and ammunition</summary><p>Record actual quantities. A native throw resolves one standard attack and its projectile. Flurry of Throws uses one full-round action with sourced penalty and Rapid Shot rulings. External recording only imports an already resolved throw.</p>");
    begin(out, id, d.class_play.revision, "flurry_of_throws");
    input(
        out,
        "Full attack, individual throws/ordinary melee attacks and sourced rulings (JSON)",
        "request",
        "{}",
        "text",
    );
    out.push_str("<p>Declare before the first attack of the turn: ordinary iterative attacks first, then Rapid Shot, then the extra feat attacks. Use {\"kind\":\"forfeit\"} to leave a slot unused. Each extra target needs actual vulnerability facts and complete Sudden Strike dice. Actual own-turn tracking is required.</p><button>Execute Flurry of Throws (full-round action)</button></form>");
    begin(out, id, d.class_play.revision, "shuriken_attack");
    for (label, key, default) in [
        ("Stock ID", "stock", ""),
        ("Unique attack event ID", "event", ""),
        ("Shuriken equipment ID", "equipment", ""),
        ("Target actor", "target", ""),
        ("Attack d20", "die", ""),
        ("Weapon damage dice total", "damage", ""),
        ("Critical confirmation d20 (if needed)", "confirmation", ""),
        (
            "Multiplied weapon dice total (if critical)",
            "critical_damage",
            "",
        ),
        ("Enhancement bonus", "enhancement", "0"),
        (
            "Material: ordinary, silver, cold_iron, adamantine",
            "material",
            "ordinary",
        ),
        ("Cover AC bonus", "cover", "0"),
        ("Visual concealment percent", "visual", "0"),
        ("Other concealment percent", "nonvisual", "0"),
        ("Concealment d100 (if needed)", "concealment_die", ""),
        (
            "Separate incorporeal d100 (if needed)",
            "incorporeal_die",
            "",
        ),
        ("Miss loss d100 (1-50 lost)", "loss_die", ""),
        (
            "Target massive-damage Fortitude d20 (if needed)",
            "massive_die",
            "",
        ),
        ("Actual projectile setup and scene source", "source", ""),
    ] {
        input(out, label, key, default, "text");
    }
    checked(out, "Masterwork projectile", "masterwork", false);
    checked(out, "Target engaged in melee", "in_melee", false);
    checked(
        out,
        "Throwing opportunity attacks resolved",
        "opportunities",
        false,
    );
    out.push_str("<button>Throw one shuriken (standard action)</button></form>");
    begin(out, id, d.class_play.revision, "shuriken_stock");
    for (label, key) in [
        ("Unique stock ID", "stock"),
        ("Owned shuriken equipment ID", "equipment"),
        ("Actual projectile quantity", "quantity"),
        ("Quantity source", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    out.push_str("<button>Register actual stock</button></form>");
    begin(out, id, d.class_play.revision, "shuriken_external_throw");
    for (label, key) in [
        ("Stock ID", "stock"),
        ("Unique resolved attack event ID", "event"),
        ("Actual target actor", "target"),
        ("Miss loss d100 (blank for hit; 1-50 lost)", "loss_die"),
        (
            "Resolved attack and projectile disposition source",
            "source",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    checked(out, "Attack actually hit", "hit", false);
    checked(
        out,
        "Attack, action payment and consequences already resolved externally",
        "resolved",
        false,
    );
    out.push_str("<button>Record external throw quantity</button></form>");
    begin(out, id, d.class_play.revision, "shuriken_recover");
    for (label, key) in [
        ("Stock ID", "stock"),
        ("Surviving missed throw event ID", "event"),
        ("Actual retrieval source", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(
        out,
        "Surviving projectile reached and reachable",
        "reachable",
        false,
    );
    checked(
        out,
        "Retrieval opportunity attacks resolved",
        "opportunities",
        false,
    );
    out.push_str("<button>Retrieve surviving projectile (move action)</button></form>");
    for round in &d.class_play.martial_stealth.throws_rounds {
        let forfeited = round
            .forfeited_slots
            .iter()
            .map(|index| index + 1)
            .collect::<Vec<_>>();
        out.push_str(&format!("<p>Flurry of Throws {}: own turn {}, attack penalty -{}, forfeited attack slots {:?}, sacrificed dice {:?}, penalty reading {:?}, Rapid Shot precision {:?}, Rapid Shot distinct {:?}; source {}.</p>",escape(&round.sequence),round.turn,round.penalty,forfeited,round.sacrificed,round.penalty_reading,round.rapid_shot_precision,round.rapid_shot_distinct,escape(&round.source)));
    }
    for (stock, record) in &d.class_play.martial_stealth.shuriken_stocks {
        out.push_str(&format!(
            "<p>Stock {}: {} available; equipment {}; source {}.</p>",
            escape(stock),
            record.available,
            escape(&record.equipment),
            escape(&record.source)
        ));
        for event in &record.uses {
            out.push_str(&format!("<p>Event {}: target {}, hit {}, destroyed/lost {}, recovered {}, second {}; source {}.</p>",escape(&event.event),escape(&event.target),event.hit,event.destroyed_or_lost,event.recovered,event.seconds,escape(&event.source)));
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
        "five_foot_step" => engine.five_foot_step(
            d,
            &pcgen_core::movement::FiveFootStepRequest {
                event: value(f, "event")?.into(),
                x: value(f, "x")?.parse().map_err(|_| "Invalid grid x")?,
                y: value(f, "y")?.parse().map_err(|_| "Invalid grid y")?,
                no_other_movement: f.contains_key("no_other"),
                unhampered_land: f.contains_key("unhampered"),
                destination_clear: f.contains_key("clear"),
                source: value(f, "source")?.into(),
            },
        ),
        "attack_ward_record" => engine.record_external_attack_ward(
            d,
            value(f, "ward")?,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "kind")?.into()))
                .map_err(|_| "Invalid attack ward kind")?,
            value(f, "seconds")?
                .parse()
                .map_err(|_| "Invalid remaining duration")?,
            value(f, "source")?,
            f.contains_key("actual"),
        ),
        "attack_ward_end" => {
            engine.end_external_attack_ward(d, value(f, "ward")?, value(f, "source")?)
        }
        "flurry_of_throws" => engine.flurry_of_throws(
            d,
            &serde_json::from_str::<pcgen_core::ambush::FlurryThrowsRequest>(value(f, "request")?)
                .map_err(|error| format!("Invalid Flurry of Throws request: {error}"))?,
        ),
        "shuriken_attack" => {
            let number = |key: &str| -> Result<u32, String> {
                value(f, key)?.parse().map_err(|_| format!("Invalid {key}"))
            };
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|text| !text.trim().is_empty())
                    .map(|text| text.parse().map_err(|_| format!("Invalid {key}")))
                    .transpose()
            };
            let target = value(f, "target")?.to_string();
            engine.throw_shuriken(
                d,
                &pcgen_core::ambush::ShurikenAttack {
                    stock: value(f, "stock")?.into(),
                    event: value(f, "event")?.into(),
                    setup: pcgen_core::combat::WeaponSetup {
                        equipment: value(f, "equipment")?.into(),
                        enhancement: number("enhancement")?,
                        material: serde_json::from_value(serde_json::Value::String(
                            value(f, "material")?.into(),
                        ))
                        .map_err(|_| "Invalid projectile material")?,
                        masterwork: f.contains_key("masterwork"),
                        two_handed: false,
                        alignments: Vec::new(),
                    },
                    strike: pcgen_core::tactics::MeleeStrike {
                        target: target.clone(),
                        roll: number("die")?,
                        weapon_dice_roll: value(f, "damage")?
                            .parse()
                            .map_err(|_| "Invalid weapon dice total")?,
                        confirmation_roll: optional("confirmation")?,
                        critical_dice_roll: f
                            .get("critical_damage")
                            .filter(|text| !text.trim().is_empty())
                            .map(|text| text.parse().map_err(|_| "Invalid critical dice total"))
                            .transpose()?,
                        spell: pcgen_core::class_play::DefenseRequest {
                            target,
                            massive_roll: optional("massive_die")?,
                            ..Default::default()
                        },
                    },
                    terms: pcgen_core::combat::RangedWeaponTerms {
                        sudden_strike_cost: 0,
                        range_increment: 10,
                        maximum_increments: 5,
                        target_in_melee: f.contains_key("in_melee"),
                        cover_bonus: number("cover")?,
                        visual_concealment: number("visual")?,
                        nonvisual_concealment: number("nonvisual")?,
                        concealment_die: optional("concealment_die")?,
                        incorporeal_die: optional("incorporeal_die")?,
                    },
                    loss_die: optional("loss_die")?,
                    opportunities_resolved: f.contains_key("opportunities"),
                    source: value(f, "source")?.into(),
                },
            )
        }
        "shuriken_stock" => engine.register_shuriken_stock(
            d,
            value(f, "stock")?,
            value(f, "equipment")?,
            value(f, "quantity")?
                .parse()
                .map_err(|_| "Invalid projectile quantity")?,
            value(f, "source")?,
        ),
        "shuriken_external_throw" => {
            let hit = f.contains_key("hit");
            let loss_die = f
                .get("loss_die")
                .filter(|text| !text.trim().is_empty())
                .map(|text| text.parse::<u32>().map_err(|_| "Invalid miss loss d100"))
                .transpose()?;
            engine.record_external_shuriken_throw(
                d,
                value(f, "stock")?,
                pcgen_core::ambush::ShurikenUse {
                    event: value(f, "event")?.into(),
                    target: value(f, "target")?.into(),
                    hit,
                    loss_die,
                    destroyed_or_lost: hit || loss_die.is_some_and(|die| die <= 50),
                    recovered: false,
                    seconds: d.class_play.scene.encounter.seconds,
                    source: value(f, "source")?.into(),
                },
                f.contains_key("resolved"),
            )
        }
        "shuriken_recover" => engine.recover_shuriken_miss(
            d,
            value(f, "stock")?,
            value(f, "event")?,
            f.contains_key("reachable"),
            f.contains_key("opportunities"),
            value(f, "source")?,
        ),
        _ => Err("Unknown shuriken ammunition operation".into()),
    }
}
