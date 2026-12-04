//! Original Dragon #344 Painful Strike: physiology, declaration and timed effect.
use super::forms::{begin, checked, input, value};
use super::ui::escape;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    for stun in &d.class_play.martial_stealth.stunning_fist_stuns {
        out.push_str(&format!("<p>Stunning Fist on {}: applied own turn {}, ends before own turn {}, ended at {:?}; source {}.</p>",escape(&stun.target),stun.applied_turn,stun.ends_on_turn,stun.ended,escape(&stun.source)));
    }
    for drop in &d.class_play.martial_stealth.stunned_held_drops {
        out.push_str(&format!("<p>Stunned held-object drop: actor {}, second {}, hands/items {}; unresolved hand facts {}. Source {}.</p>",escape(&drop.target),drop.seconds,escape(&format!("{:?}",drop.items)),drop.unresolved_hands,escape(&drop.source)));
    }
    out.push_str("<details><summary>Burning Link (Dragon 344)</summary><p>Only remaining precision damage transfers to a source-bound class-linked creature after a distinct two-die cost. Record recipient HP and DR; base weapon, Strength, poison and energy packets stay on the attacked master.</p>");
    begin(out, id, d.class_play.revision, "burning_link_record");
    for (label, key) in [
        ("Unique connection ID", "connection"),
        ("Attacked class master", "master"),
        ("Linked recipient actor", "recipient"),
        ("Source class", "class_id"),
        ("Actual source class level", "level"),
        (
            "Granted benefit: hit_dice, hit_points or abilities",
            "benefit",
        ),
        ("Actual class-level grant evidence", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(
        out,
        "Actual class-level connection, not merely allied status",
        "actual",
        false,
    );
    out.push_str("<button>Record directed connection</button></form>");
    begin(out, id, d.class_play.revision, "burning_link_queue");
    for (label, key) in [
        ("Attacked master", "target"),
        ("Actual connection ID", "connection"),
        (
            "Precision: sneak_attack, sudden_strike or skirmish",
            "precision",
        ),
        (
            "Linked recipient massive-damage Fortitude d20 (if needed)",
            "massive_roll",
        ),
        (
            "Actual pre-roll declaration and packet interpretation source",
            "source",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    checked(out, "Declared before attack roll", "before_roll", false);
    out.push_str("<button>Declare Burning Link</button></form>");
    begin(out, id, d.class_play.revision, "burning_link_end");
    input(out, "Actual connection ID", "connection", "", "text");
    input(out, "Actual termination evidence", "source", "", "text");
    out.push_str("<button>End class connection</button></form>");
    begin(out, id, d.class_play.revision, "burning_link_clear");
    out.push_str("<button>Clear unused Burning Link declaration</button></form>");
    for effect in &d.class_play.martial_stealth.burning_link_outcomes {
        out.push_str(&format!("<p>Burning Link {} to {}: paid {:?}, precision {}, applied {}, nonlethal {} at {}.</p>",escape(&effect.attack.target),escape(&effect.recipient),effect.forgone_dice,effect.transferred_precision,effect.applied_damage,effect.nonlethal,effect.seconds));
    }
    out.push_str("</details>");
    if ["Rogue", "Spellthief", "Ninja", "Scout"]
        .iter()
        .all(|class| d.level_in_class(class) == 0)
        && d.class_play
            .martial_stealth
            .painful_strike_effects
            .is_empty()
        && d.class_play.martial_stealth.lacerate_outcomes.is_empty()
    {
        return;
    }
    out.push_str("<details><summary>Painful Strike and Lacerate (Dragon 344)</summary><p>Painful Strike requires Strength 13, Power Attack and precision +3d6; pays two distinct dice. Lacerate additionally requires Intelligence 13, Combat Expertise, Improved Disarm and precision +4d6; pays three distinct dice, retaining one. Record actual pain physiology before either attack.</p>");
    begin(out, id, d.class_play.revision, "lacerate_hands");
    input(out, "Actual hand owner actor", "target", "", "text");
    input(
        out,
        "Two hand names and held identities (JSON object, null for empty)",
        "hands",
        "{\"left\":null,\"right\":null}",
        "text",
    );
    input(
        out,
        "Actual anatomy and held-object evidence",
        "source",
        "",
        "text",
    );
    checked(out, "Actual current hand facts", "actual", false);
    out.push_str("<button>Register Lacerate hand profile</button></form>");
    begin(out, id, d.class_play.revision, "lacerate_queue");
    for (label, key) in [
        ("Target", "target"),
        ("Chosen actual hand", "hand"),
        (
            "Precision: sneak_attack, sudden_strike or skirmish",
            "precision",
        ),
        ("Fortitude d20", "die"),
        (
            "Character-level and post-mitigation attack-damage DC interpretation evidence",
            "dc_source",
        ),
        ("Before-roll declaration evidence", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(out, "Declared before attack roll", "before_roll", false);
    out.push_str("<button>Declare Lacerate</button></form>");
    begin(out, id, d.class_play.revision, "lacerate_clear");
    out.push_str("<button>Clear unused Lacerate declaration</button></form>");
    begin(out, id, d.class_play.revision, "lacerate_pickup");
    for (label, key) in [
        ("Usable self hand", "hand"),
        ("Actual dropped object identity", "item"),
        ("Resolved reach and pickup opportunities evidence", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(
        out,
        "Object reachable and opportunities resolved",
        "reachable",
        false,
    );
    out.push_str("<button>Pick up actual dropped object (move action)</button></form>");
    for effect in &d.class_play.martial_stealth.lacerate_outcomes {
        out.push_str(&format!(
            "<p>Lacerate {} hand {}: DC {}, damage {}, saved {}, expires {}, dropped {:?}.</p>",
            escape(&effect.target),
            escape(&effect.hand),
            effect.dc,
            effect.damage,
            effect.saved,
            effect.expires,
            effect.dropped.as_ref().map(|item| escape(item))
        ));
    }
    begin(out, id, d.class_play.revision, "painful_strike_target");
    input(out, "Registered target actor ID", "target", "", "text");
    input(
        out,
        "Actual physiology, pain susceptibility and immunity source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This actual living creature can feel pain",
        "can_feel_pain",
        false,
    );
    checked(
        out,
        "These are the creature's actual current physiology facts",
        "actual_physiology",
        false,
    );
    out.push_str("<button>Record pain susceptibility</button></form>");
    for (target, profile) in &d.class_play.martial_stealth.painful_strike_targets {
        out.push_str(&format!(
            "<p>{}: {:?}, {}, pain-capable {}; recorded {}. {}</p>",
            escape(target),
            profile.body,
            escape(&profile.creature_type),
            profile.can_feel_pain,
            profile.recorded,
            escape(&profile.source)
        ));
    }
    begin(out, id, d.class_play.revision, "painful_strike_queue");
    input(
        out,
        "Target of the already queued precision attack",
        "target",
        "",
        "text",
    );
    out.push_str("<label>Precision pool<select name=precision><option value=sneak_attack>Sneak Attack</option><option value=sudden_strike>Sudden Strike</option><option value=skirmish>Skirmish</option></select></label>");
    input(out, "Actual declaration source", "source", "", "text");
    checked(
        out,
        "The feat and two-die payment were declared before this attack roll",
        "declared_before_attack_roll",
        false,
    );
    out.push_str("<button>Declare Painful Strike on the next melee attempt</button></form>");
    if let Some(pending) = &d.class_play.martial_stealth.painful_strike_attack {
        out.push_str(&format!(
            "<p>Pending against {}, paying two {:?} dice. {}</p>",
            escape(&pending.target),
            pending.precision,
            escape(&pending.source)
        ));
        begin(out, id, d.class_play.revision, "painful_strike_clear");
        out.push_str("<button>Clear unused Painful Strike declaration</button></form>");
    }
    for effect in &d.class_play.martial_stealth.painful_strike_effects {
        out.push_str(&format!("<p>{}: paid {:?} {:?} dice, started {}, expires {}, active {}. Physiology: {}. Declaration: {}</p>",escape(&effect.target),effect.forgone_dice,effect.precision,effect.started,effect.expires,effect.started<=d.class_play.scene.encounter.seconds && effect.expires>d.class_play.scene.encounter.seconds,escape(&effect.pain_source.source),escape(&effect.source)));
    }
    out.push_str("<p>Repeated hits retain separate durations without multiplying the penalty. The magazine specifies no cure; ordinary HP healing and Heal do not remove this effect. Changed physiology or exceptional pain-removal rules need separate resolution. Lacerate now has native paid melee delivery and a two-hand ledger; imported enemy delivery, other anatomies and complete equipment/hand-action coverage remain incomplete.</p></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "burning_link_record" => engine.record_burning_link_connection(
            d,
            value(f, "connection")?,
            value(f, "master")?,
            value(f, "recipient")?,
            value(f, "class_id")?,
            value(f, "level")?
                .parse()
                .map_err(|_| "Invalid source class level")?,
            serde_json::from_value(serde_json::Value::String(value(f, "benefit")?.into()))
                .map_err(|_| "Invalid class-linked benefit")?,
            value(f, "source")?,
            f.contains_key("actual"),
        ),
        "burning_link_end" => {
            engine.end_burning_link_connection(d, value(f, "connection")?, value(f, "source")?)
        }
        "burning_link_clear" => engine.clear_burning_link(d),
        "burning_link_queue" => {
            let massive_roll = f
                .get("massive_roll")
                .filter(|value| !value.trim().is_empty())
                .map(|value| {
                    value
                        .parse::<u32>()
                        .map_err(|_| "Invalid linked-recipient massive-damage d20")
                })
                .transpose()?;
            engine.queue_burning_link(
                d,
                pcgen_core::ambush::BurningLinkAttack {
                    target: value(f, "target")?.into(),
                    connection: value(f, "connection")?.into(),
                    precision: serde_json::from_value(serde_json::Value::String(
                        value(f, "precision")?.into(),
                    ))
                    .map_err(|_| "Invalid Burning Link precision pool")?,
                    massive_roll,
                    declared: d.class_play.scene.encounter.seconds,
                    source: value(f, "source")?.into(),
                },
                f.contains_key("before_roll"),
            )
        }
        "lacerate_hands" => engine.record_lacerate_hands(
            d,
            value(f, "target")?,
            serde_json::from_str(value(f, "hands")?)
                .map_err(|error| format!("Invalid hand profile: {error}"))?,
            value(f, "source")?,
            f.contains_key("actual"),
        ),
        "lacerate_queue" => engine.queue_lacerate(
            d,
            pcgen_core::painful_strike::LacerateAttack {
                target: value(f, "target")?.into(),
                hand: value(f, "hand")?.into(),
                precision: serde_json::from_value(serde_json::Value::String(
                    value(f, "precision")?.into(),
                ))
                .map_err(|_| "Invalid Lacerate precision pool")?,
                fortitude_die: value(f, "die")?
                    .parse()
                    .map_err(|_| "Invalid Fortitude d20")?,
                dc_source: value(f, "dc_source")?.into(),
                declared: d.class_play.scene.encounter.seconds,
                source: value(f, "source")?.into(),
            },
            f.contains_key("before_roll"),
        ),
        "lacerate_clear" => engine.clear_lacerate(d),
        "lacerate_pickup" => engine.pick_up_lacerate_object(
            d,
            value(f, "hand")?,
            value(f, "item")?,
            value(f, "source")?,
            f.contains_key("reachable"),
        ),
        "painful_strike_target" => engine.record_painful_strike_target(
            d,
            value(f, "target")?,
            f.contains_key("can_feel_pain"),
            value(f, "source")?,
            f.contains_key("actual_physiology"),
        ),
        "painful_strike_queue" => engine.queue_painful_strike_attack(
            d,
            value(f, "target")?,
            serde_json::from_value(serde_json::Value::String(value(f, "precision")?.into()))
                .map_err(|_| "Invalid Painful Strike precision pool")?,
            value(f, "source")?,
            f.contains_key("declared_before_attack_roll"),
        ),
        "painful_strike_clear" => engine.clear_painful_strike_attack(d),
        _ => Err("Unknown Painful Strike action".into()),
    }
}
