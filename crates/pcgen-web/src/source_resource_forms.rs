//! Original external spell and SLA resources shared by theft and aura workflows.
use super::form_spec::{FieldBuilder, FieldDef as F, FormCtx, FormSpec};
use pcgen_engine::CharacterDraft;

const SPELL_RESOURCE_FIELDS: &[FieldDefEntry] = &[
    F::Text("Unique resource identity", "id"),
    F::Text("Catalog spell name or ID", "spell"),
    F::NumVal("Actual prepared/slot level", "level", "1"),
    F::Text("Original casting class, if known", "class"),
    F::NumVal("Original caster level", "cl", "1"),
    F::NumVal("Original save DC", "dc", "11"),
    F::Text(
        "Prepared metamagic variant names, comma-separated; blank for spontaneous",
        "metamagic",
    ),
    F::Check("This spell is arcane", "arcane"),
];
type FieldDefEntry = F<'static>;

const SLA_ACTIONS: &[(&str, &str)] = &[
    ("standard", "Standard"),
    ("swift", "Swift"),
    ("immediate", "Immediate"),
    ("full_round", "Full round"),
];

pub(super) fn spells(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    ui.form(
        FormSpec::new(
            "spelltheft_register",
            "Register or recover caster resources",
        )
        .defs(&[
            F::Text("External caster actor ID", "target"),
            F::Text("Published/current resource source", "source"),
            F::Check(
                "Spontaneous caster (entries are known spells; otherwise each entry is one prepared copy)",
                "spontaneous",
            ),
        ])
        .for_each(0..8, |f, index| {
            f.details(format!("Spell resource {}", index + 1), |g| {
                g.prefixed(&format!("s{index}_"), SPELL_RESOURCE_FIELDS)
            })
        })
        .for_each(0..=9, |f, level| {
            f.number(
                format!("Spontaneous remaining level {level} slots"),
                format!("slots_{level}"),
                "0",
            )
        })
        .defs(&[
            F::Check(
                "This is a completed recovery for an existing caster",
                "external_recovery",
            ),
            F::Check(
                "Required external rest/preparation was completed",
                "completed_recovery",
            ),
            F::Text("Unique recovery event ID", "recovery_id"),
            F::Area(
                "Prepared-copy capacity loss choices after recovery, one identity per line",
                "external_recovery_choices",
            ),
        ]),
    );
    ui.form_defs(
        "spelltheft_external_attempt",
        "Consume external caster resource once; enforce theft lockout",
        &[
            F::Text("External caster actor ID", "target"),
            F::Text("Unique adjudicated casting-attempt ID", "attempt_id"),
            F::Text(
                "Prepared copy / spontaneous known-spell resource ID",
                "resource",
            ),
            F::Check(
                "Casting attempt committed; action and failure conditions adjudicated externally",
                "committed",
            ),
            F::Check(
                "Casting succeeded (leave unchecked for a committed failed attempt)",
                "succeeded",
            ),
        ],
    );
    for (actor, ledger) in &d.class_play.combat.tactics.spelltheft_casters {
        ui.details(format!("GM caster ledger: {actor}"), |ui| {
            match &ledger.resources {
                pcgen_core::spelltheft::SpellResources::Prepared { spells } => {
                    ui.status_items(spells.iter().map(|(resource, spell)| {
                        format!(
                            "Prepared {resource}: {} (level {}).",
                            spell.spell, spell.level
                        )
                    }));
                }
                pcgen_core::spelltheft::SpellResources::Spontaneous {
                    known,
                    slots,
                    blocked_until,
                } => {
                    ui.status_items(known.iter().map(|(resource, spell)| {
                        format!(
                            "Known {resource}: {} (level {}), remaining slots {}, blocked until second {}.",
                            spell.spell,
                            spell.level,
                            slots.get(&spell.level).copied().unwrap_or(0),
                            blocked_until.get(resource).copied().unwrap_or(0)
                        )
                    }));
                }
            }
        });
    }
}

pub(super) fn sla_registration(out: &mut String, id: &str, d: &CharacterDraft) {
    FormCtx::new(out, id, d.class_play.revision).form_defs(
        "spelltheft_sla_register",
        "Register original SLA once",
        &[
            F::Text("Original owner actor ID", "target"),
            F::Text("Unique source ability ID", "ability_id"),
            F::Text("Original source/rule locator", "source"),
            F::Text("Spell-backed ability name", "spell"),
            F::NumVal("Original SLA spell level", "level", "1"),
            F::NumVal("Original caster level", "cl", "1"),
            F::NumVal("Original save DC", "dc", "11"),
            F::NumVal("Remaining daily source uses", "remaining", "1"),
            F::Check("At will (no daily charge count)", "at_will"),
            F::CheckVal("Source ability currently usable", "usable", true),
            F::Sel("Original activation action", "action", SLA_ACTIONS),
        ],
    );
}

pub(super) fn sla_attempt(out: &mut String, id: &str, d: &CharacterDraft) {
    FormCtx::new(out, id, d.class_play.revision).form_defs(
        "spelltheft_sla_source_use",
        "Consume source use subject to theft lockout",
        &[
            F::Text("Source owner actor ID", "target"),
            F::Text("Source ability ID", "ability_id"),
            F::Text("Unique external activation-attempt ID", "attempt_id"),
            F::Check("External source activation attempt committed", "committed"),
        ],
    );
}
