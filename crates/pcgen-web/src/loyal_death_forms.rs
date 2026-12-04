//! PHB II p.27: intact-body injury choice and explicit survival settlement.
use super::{
    forms::{begin, checked, input, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Knight") < 20
        && d.class_play.combat.loyal_death_uses.is_empty()
        && d.class_play
            .combat
            .loyal_death_closed_declarations
            .is_empty()
    {
        return;
    }
    out.push_str("<details><summary>Loyal Beyond Death</summary><p>Declare the actual intact-body survival choice before a supported direct weapon or native spell injury. If final HP reaches zero or below, spend one shared Knight's Challenge use for one more round. Damage is not reduced and no extra action is granted.</p>");
    for closed in &d.class_play.combat.loyal_death_closed_declarations {
        out.push_str(&format!("<p>Unused survival declaration {} closed at {}: {}. Original source {}. No survival challenge use spent.</p>",escape(&closed.declaration.hit),closed.closed,escape(&closed.reason),escape(&closed.declaration.source)));
    }
    if let Some(declaration) = &d.class_play.combat.loyal_death_declaration {
        out.push_str(&format!(
            "<p>Declared injury {}, second {}. {}</p>",
            escape(&declaration.hit),
            declaration.seconds,
            escape(&declaration.source)
        ));
        if let Some(spell) = &declaration.spell {
            out.push_str(&format!(
                "<p>Original casting {}, spell {}, resolution {}, CL {}, save DC {}.</p>",
                escape(&spell.casting),
                escape(&spell.spell),
                escape(&spell.event),
                spell.caster_level,
                spell.save_dc
            ));
        }
        if let Some(redirect) = &declaration.redirect {
            out.push_str(&format!("<p>Original Shield Ally hit {}, attacker {}, ally {}, split {:?}, DR ordering {:?}.</p>",escape(&redirect.hit),escape(&redirect.attacker),escape(&redirect.ally),redirect.absorption.share,redirect.absorption.mitigation));
        }
        if let Some(order) = declaration.challenge_order {
            out.push_str(&format!(
                "<p>Pre-damage simultaneous-effect order {order:?}: {}</p>",
                escape(
                    declaration
                        .order_source
                        .as_deref()
                        .unwrap_or("Missing source")
                )
            ));
        } else {
            begin(out, id, d.class_play.revision, "loyal_death_order");
            out.push_str("<label>Actual table ruling for simultaneous challenge defeat and survival<select name=order required><option value=\"\">Choose the original pre-damage ruling</option><option value=defeat_first>Challenge loss/reward before survival payment</option><option value=survival_first>Survival payment before challenge loss/reward</option></select></label>");
            input(
                out,
                "Original simultaneous-effect ruling source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "This ruling is established before this injury's damage is rolled/resolved",
                "before_damage",
                false,
            );
            out.push_str("<p>Required when this injury also triggers Fighting Challenge loss or Test of Mettle reward. No official ordering is inferred.</p><button>Record pre-damage ordering ruling</button></form>");
        }
        begin(out, id, d.class_play.revision, "loyal_death_clear");
        out.push_str("<button>Clear unused injury declaration</button></form>");
    } else if !d
        .class_play
        .combat
        .loyal_death_uses
        .iter()
        .any(|record| record.ended.is_none())
    {
        begin(out, id, d.class_play.revision, "loyal_death_declare");
        input(
            out,
            "Current direct incoming weapon hit ID on self",
            "hit",
            "",
            "text",
        );
        input(
            out,
            "Actual injury choice and intact-body evidence",
            "source",
            "",
            "text",
        );
        checked(out,"This actual injury leaves the body intact; survival is chosen before its damage resolves","body_intact",false);
        out.push_str("<button>Declare intact-body survival choice</button></form>");
        begin(out, id, d.class_play.revision, "loyal_death_spell");
        input(
            out,
            "Actual native HP-damaging casting ID",
            "casting",
            "",
            "text",
        );
        input(
            out,
            "Original spell injury choice and intact-body evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "This actual spell injury leaves the body intact; survival is chosen before damage",
            "body_intact",
            false,
        );
        out.push_str("<p>Binds the current self-target resolution, including its round/contact identity and original CL/DC. Disintegration and other unsupported body/death regimes cannot use this route.</p><button>Declare survival for this spell injury</button></form>");
        begin(out, id, d.class_play.revision, "loyal_death_redirect");
        input(
            out,
            "Current original weapon hit with Shield Ally absorption already committed",
            "hit",
            "",
            "text",
        );
        input(
            out,
            "Actual absorbed injury and intact-body evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "The committed absorbed injury leaves my body intact; survival is chosen before damage",
            "body_intact",
            false,
        );
        out.push_str("<p>Protects only the knight's actual absorbed packet. The original ally, attacker, split and DR ordering remain captured.</p><button>Declare survival for Shield Ally absorption</button></form>");
    }
    for record in &d.class_play.combat.loyal_death_uses {
        out.push_str(&format!(
            "<p>Hit {}, activated {}, current deadline {}, paid rounds {}, ended {:?}. {}</p>",
            escape(&record.hit),
            record.activated,
            record.expires,
            record.payments.len(),
            record
                .ended
                .as_ref()
                .map(|(seconds, reason)| (*seconds, escape(reason))),
            escape(&record.source)
        ));
        if let Some(spell) = &record.spell {
            out.push_str(&format!(
                "<p>Original spell trigger: {} / {}, spell {}, CL {}, DC {}.</p>",
                escape(&spell.casting),
                escape(&spell.event),
                escape(&spell.spell),
                spell.caster_level,
                spell.save_dc
            ));
        }
        if let Some(redirect) = &record.redirect {
            out.push_str(&format!("<p>Original absorbed injury: hit {}, attacker {}, ally {}, split {:?}, DR ordering {:?}.</p>",escape(&redirect.hit),escape(&redirect.attacker),escape(&redirect.ally),redirect.absorption.share,redirect.absorption.mitigation));
        }
        if let Some(order) = record.challenge_order {
            out.push_str(&format!(
                "<p>Captured challenge/survival order {order:?}: {}</p>",
                escape(record.order_source.as_deref().unwrap_or("Missing source"))
            ));
        }
        for (seconds, source) in &record.payments {
            out.push_str(&format!(
                "<p>Challenge use spent at {seconds}: {}</p>",
                escape(source)
            ));
        }
        if record.ended.is_none() {
            begin(out, id, d.class_play.revision, "loyal_death_settle");
            out.push_str("<label>Actual survival transition<select name=transition><option value=continue>Continue at deadline: intact body, spend one challenge use</option><option value=stop>Stop with intact body: settle current HP</option><option value=destroy>Actual body destroyed: end survival and mark death</option></select></label>");
            input(
                out,
                "Actual continuation, cessation or body-destruction evidence",
                "source",
                "",
                "text",
            );
            out.push_str("<button>Apply selected survival transition</button></form>");
        }
    }
    out.push_str("<p>At the deadline, advance no further until continuing or settling. Stopping at HP -10 or below causes death; HP above -10 preserves survival unless another death cause applies, with appropriate unconsciousness. No resurrection, HP recovery, immunity to independent death effects or ignored nonlethal/sleep conditions is granted. Other initial damage channels and body regimes remain incomplete.</p></details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "loyal_death_declare" => engine.declare_loyal_death(
            d,
            value(f, "hit")?,
            value(f, "source")?,
            f.contains_key("body_intact"),
        ),
        "loyal_death_spell" => engine.declare_loyal_death_spell(
            d,
            value(f, "casting")?,
            value(f, "source")?,
            f.contains_key("body_intact"),
        ),
        "loyal_death_redirect" => engine.declare_loyal_death_redirect(
            d,
            value(f, "hit")?,
            value(f, "source")?,
            f.contains_key("body_intact"),
        ),
        "loyal_death_order" => engine.set_loyal_death_order(
            d,
            match value(f, "order")? {
                "defeat_first" => pcgen_core::loyal_death::KnightSurvivalOrder::DefeatFirst,
                "survival_first" => pcgen_core::loyal_death::KnightSurvivalOrder::SurvivalFirst,
                _ => {
                    return Err(
                        "Choose the actual original challenge/survival ordering ruling".into(),
                    )
                }
            },
            value(f, "source")?,
            f.contains_key("before_damage"),
        ),
        "loyal_death_clear" => engine.clear_loyal_death_declaration(d),
        "loyal_death_settle" => match value(f, "transition")? {
            "continue" => engine.settle_loyal_death(d, true, value(f, "source")?, true),
            "stop" => engine.settle_loyal_death(d, false, value(f, "source")?, true),
            "destroy" => engine.settle_loyal_death(d, false, value(f, "source")?, false),
            _ => Err("Choose the actual survival transition".into()),
        },
        _ => Err("Unknown Loyal Beyond Death operation".into()),
    }
}
