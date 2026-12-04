//! Source-specific Dragon #344 sensory ambush declarations and outcomes.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_core::{ambush::AmbushPrecisionPool, sensory_ambush::DazzlingIllumination};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

fn common(out: &mut String) {
    input(
        out,
        "Target of the queued precision attack",
        "target",
        "",
        "text",
    );
    out.push_str("<label>Precision pool to pay from<select name=precision><option value=sneak_attack>Sneak Attack</option><option value=sudden_strike>Sudden Strike</option><option value=skirmish>Skirmish</option></select></label>");
    input(out, "Actual feat declaration source", "source", "", "text");
    checked(
        out,
        "This feat and its cost were declared before the attack roll",
        "declared_before_attack_roll",
        false,
    );
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if ["Rogue", "Spellthief", "Ninja", "Scout"]
        .iter()
        .all(|class| d.level_in_class(class) == 0)
        && d.class_play
            .martial_stealth
            .sensory_ambush_effects
            .is_empty()
    {
        return;
    }
    out.push_str("<details><summary>Dazzling Strike and Ring the Ear (Dragon 344)</summary><p>Original magazine rules, pp.102–103. Acquire the exact magazine feat and queue the actual precision attack first. Each declared feat pays distinct dice from its selected pool; at least one die must remain after all ambush costs. The next native melee attempt consumes these declarations even on a miss or a different target.</p>");
    begin(out, id, d.class_play.revision, "dazzling_strike_queue");
    common(out);
    input(
        out,
        "Precision dice to sacrifice; also the number of dazzled rounds",
        "dice_forgone",
        "1",
        "number",
    );
    input(
        out,
        "Current illumination, uncovered sources and light paths evidence",
        "illumination_source",
        "",
        "text",
    );
    checked(
        out,
        "Current native light and darkness paths are clear and their sources uncovered",
        "native_paths_uncovered",
        false,
    );
    checked(out,"Self's current position has sourced ambient bright light if native light does not establish it","ambient_bright_self",false);
    checked(out,"The target's current position has sourced ambient bright light if native light does not establish it","ambient_bright_target",false);
    out.push_str("<p>Both actual positions must be brightly illuminated. Light and Daylight use their live source positions and bright radii. Darkvision and low-light vision do not make the area bright. Refresh the declaration after time, positions or light sources change. Unresolved magical-darkness overlap is not overridden by ambient evidence.</p><button>Declare Dazzling Strike</button></form>");
    if let Some(pending) = &d.class_play.martial_stealth.dazzling_strike_attack {
        out.push_str(&format!("<p>Dazzling Strike pending against {}, paying {} {:?} dice; {} rounds on a qualified hit. {}</p>",escape(&pending.target),pending.dice_forgone,pending.precision,pending.dice_forgone,escape(&pending.source)));
        begin(out, id, d.class_play.revision, "dazzling_strike_clear");
        out.push_str("<button>Clear unused Dazzling Strike</button></form>");
    }
    begin(out, id, d.class_play.revision, "ring_the_ear_queue");
    common(out);
    input(
        out,
        "Target's actual Fortitude d20",
        "fortitude_die",
        "",
        "number",
    );
    input(
        out,
        "Actual class selected for the printed class-level DC",
        "dc_class",
        "",
        "text",
    );
    input(
        out,
        "Source resolving which class level applies",
        "dc_class_source",
        "",
        "text",
    );
    out.push_str("<p>Requires Improved Unarmed Strike and an actual unarmed strike setup. Sacrifice one die; Fortitude DC is 10 + half the selected actual class level + Strength modifier. The magazine does not settle which class to use for a multiclass character. The die is paid on either save result; failure prevents hearing for one minute.</p><button>Declare Ring the Ear</button></form>");
    if let Some(pending) = &d.class_play.martial_stealth.ring_the_ear_attack {
        out.push_str(&format!(
            "<p>Ring the Ear pending against {}, paying one {:?} die; DC class {}. {}</p>",
            escape(&pending.target),
            pending.precision,
            escape(&pending.dc_class),
            escape(&pending.dc_class_source)
        ));
        begin(out, id, d.class_play.revision, "ring_the_ear_clear");
        out.push_str("<button>Clear unused Ring the Ear</button></form>");
    }
    for effect in &d.class_play.martial_stealth.sensory_ambush_effects {
        let active = effect.started <= d.class_play.scene.encounter.seconds
            && effect.expires > d.class_play.scene.encounter.seconds
            && effect.ended.is_none()
            && effect.save.as_ref().is_none_or(|save| !save.passed);
        out.push_str(&format!(
            "<p>{:?} against {}: paid {:?} {:?} dice; started {}, expires {}, active {}. {}</p>",
            effect.kind,
            escape(&effect.target),
            effect.forgone_dice,
            effect.precision,
            effect.started,
            effect.expires,
            active,
            escape(&effect.source)
        ));
        if let Some(save) = &effect.save {
            out.push_str(&format!("<p>Fortitude {} + {} vs {}, passed {}; actual {} level {}, Strength modifier {}. {}</p>",save.die,save.bonus,save.dc,save.passed,escape(&save.dc_class),save.class_level,save.strength_modifier,escape(&save.source)));
        }
        if let Some((at, reason)) = &effect.ended {
            out.push_str(&format!(
                "<p>Effect ended at {}: {}</p>",
                at,
                escape(reason)
            ));
        }
    }
    out.push_str("</details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let pool = || -> Result<AmbushPrecisionPool, String> {
        serde_json::from_value(serde_json::Value::String(value(f, "precision")?.into()))
            .map_err(|_| "Invalid ambush precision pool".into())
    };
    match value(f, "op")? {
        "dazzling_strike_queue" => engine.queue_dazzling_strike_attack(
            d,
            value(f, "target")?,
            pool()?,
            number(f, "dice_forgone")?,
            DazzlingIllumination {
                ambient_bright_self: f.contains_key("ambient_bright_self"),
                ambient_bright_target: f.contains_key("ambient_bright_target"),
                native_paths_uncovered: f.contains_key("native_paths_uncovered"),
                source: value(f, "illumination_source")?.into(),
            },
            value(f, "source")?,
            f.contains_key("declared_before_attack_roll"),
        ),
        "ring_the_ear_queue" => engine.queue_ring_the_ear_attack(
            d,
            value(f, "target")?,
            pool()?,
            number(f, "fortitude_die")?,
            value(f, "dc_class")?,
            value(f, "dc_class_source")?,
            value(f, "source")?,
            f.contains_key("declared_before_attack_roll"),
        ),
        "dazzling_strike_clear" => engine.clear_dazzling_strike_attack(d),
        "ring_the_ear_clear" => engine.clear_ring_the_ear_attack(d),
        _ => Err("Unknown Dragon 344 sensory ambush action".into()),
    }
}
