//! Original external spell and SLA resources shared by theft and aura workflows.
use super::forms::{begin, checked, input};
use super::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn spells(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(out, id, d.class_play.revision, "spelltheft_register");
    input(out, "External caster actor ID", "target", "", "text");
    input(
        out,
        "Published/current resource source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "Spontaneous caster (entries are known spells; otherwise each entry is one prepared copy)",
        "spontaneous",
        false,
    );
    for index in 0..8 {
        out.push_str(&format!(
            "<details><summary>Spell resource {}</summary>",
            index + 1
        ));
        for (label, suffix, default, kind) in [
            ("Unique resource identity", "id", "", "text"),
            ("Catalog spell name or ID", "spell", "", "text"),
            ("Actual prepared/slot level", "level", "1", "number"),
            ("Original casting class, if known", "class", "", "text"),
            ("Original caster level", "cl", "1", "number"),
            ("Original save DC", "dc", "11", "number"),
            (
                "Prepared metamagic variant names, comma-separated; blank for spontaneous",
                "metamagic",
                "",
                "text",
            ),
        ] {
            input(out, label, &format!("s{index}_{suffix}"), default, kind);
        }
        checked(
            out,
            "This spell is arcane",
            &format!("s{index}_arcane"),
            false,
        );
        out.push_str("</details>");
    }
    for level in 0..=9 {
        input(
            out,
            &format!("Spontaneous remaining level {level} slots"),
            &format!("slots_{level}"),
            "0",
            "number",
        );
    }
    checked(
        out,
        "This is a completed recovery for an existing caster",
        "external_recovery",
        false,
    );
    checked(
        out,
        "Required external rest/preparation was completed",
        "completed_recovery",
        false,
    );
    input(out, "Unique recovery event ID", "recovery_id", "", "text");
    out.push_str("<label>Prepared-copy capacity loss choices after recovery, one identity per line<textarea name=external_recovery_choices></textarea></label><button>Register or recover caster resources</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "spelltheft_external_attempt",
    );
    for (label, key) in [
        ("External caster actor ID", "target"),
        ("Unique adjudicated casting-attempt ID", "attempt_id"),
        (
            "Prepared copy / spontaneous known-spell resource ID",
            "resource",
        ),
    ] {
        input(out, label, key, "", "text");
    }
    checked(
        out,
        "Casting attempt committed; action and failure conditions adjudicated externally",
        "committed",
        false,
    );
    checked(
        out,
        "Casting succeeded (leave unchecked for a committed failed attempt)",
        "succeeded",
        false,
    );
    out.push_str(
        "<button>Consume external caster resource once; enforce theft lockout</button></form>",
    );
    for (actor, ledger) in &d.class_play.combat.tactics.spelltheft_casters {
        out.push_str(&format!(
            "<details><summary>GM caster ledger: {}</summary>",
            escape(actor)
        ));
        match &ledger.resources {
            pcgen_core::spelltheft::SpellResources::Prepared { spells } => {
                for (resource, spell) in spells {
                    out.push_str(&format!(
                        "<p>Prepared {}: {} (level {}).</p>",
                        escape(resource),
                        escape(&spell.spell),
                        spell.level
                    ));
                }
            }
            pcgen_core::spelltheft::SpellResources::Spontaneous {
                known,
                slots,
                blocked_until,
            } => {
                for (resource, spell) in known {
                    out.push_str(&format!("<p>Known {}: {} (level {}), remaining slots {}, blocked until second {}.</p>",escape(resource),escape(&spell.spell),spell.level,slots.get(&spell.level).copied().unwrap_or(0),blocked_until.get(resource).copied().unwrap_or(0)));
                }
            }
        }
        out.push_str("</details>");
    }
}

pub(super) fn sla_registration(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(out, id, d.class_play.revision, "spelltheft_sla_register");
    for (label, key) in [
        ("Original owner actor ID", "target"),
        ("Unique source ability ID", "ability_id"),
        ("Original source/rule locator", "source"),
        ("Spell-backed ability name", "spell"),
    ] {
        input(out, label, key, "", "text");
    }
    for (label, key, default) in [
        ("Original SLA spell level", "level", "1"),
        ("Original caster level", "cl", "1"),
        ("Original save DC", "dc", "11"),
        ("Remaining daily source uses", "remaining", "1"),
    ] {
        input(out, label, key, default, "number");
    }
    checked(out, "At will (no daily charge count)", "at_will", false);
    checked(out, "Source ability currently usable", "usable", true);
    out.push_str("<label>Original activation action<select name=action><option value=standard>Standard</option><option value=swift>Swift</option><option value=immediate>Immediate</option><option value=full_round>Full round</option></select></label><button>Register original SLA once</button></form>");
}

pub(super) fn sla_attempt(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(out, id, d.class_play.revision, "spelltheft_sla_source_use");
    for (label, key) in [
        ("Source owner actor ID", "target"),
        ("Source ability ID", "ability_id"),
        ("Unique external activation-attempt ID", "attempt_id"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(
        out,
        "External source activation attempt committed",
        "committed",
        false,
    );
    out.push_str("<button>Consume source use subject to theft lockout</button></form>");
}
