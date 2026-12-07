//! Warlock, Dragon Shaman / Draconic, and Spellthief progression commit handlers.

use super::ops::{opt_raw_nonempty, opt_scalar, opt_str, parse_enum, parse_required_scalar};
use crate::forms::{value, FormError, FormResult};
use pcgen_core::magic::Energy;
use pcgen_core::warlock::{ImbueSpellRequest, InvocationReplacement};
use pcgen_engine::{CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Warlock, Dragon Shaman / Draconic Aura, and Spellthief progression operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum ArcaneDraconicOp {
    WarlockInvocationLearn,
    WarlockImbueSpell,
    WarlockEnergySelect,
    DragonTotemBegin,
    DragonTotemDay,
    DragonTotemEnd,
    DragonTotemComplete,
    DragonSkillFocusSelect,
    DraconicAuraLearn,
    HamperMagicSelect,
    TricksterSelect,
    SpellskillSelect,
    SpelleaterSelect,
    CursedBlowSelect,
    SpellthiefLearn,
}

pub(super) fn parse_invocation_replacement(
    f: &BTreeMap<String, String>,
) -> FormResult<Option<InvocationReplacement>> {
    match (opt_str(f, "replace_old"), opt_str(f, "replace_new")) {
        (None, None) => Ok(None),
        (Some(old), Some(new)) => Ok(Some(InvocationReplacement {
            old: old.into(),
            new: new.into(),
        })),
        _ => Err(FormError::invalid_field(
            "Supply both old and new invocations for an optional replacement",
        )),
    }
}

pub(super) fn parse_imbue_spell_request(
    f: &BTreeMap<String, String>,
) -> FormResult<ImbueSpellRequest> {
    let die = opt_scalar(f, "imbue_die", "Invalid Imbue Item d20")?;
    Ok(ImbueSpellRequest {
        project: value(f, "project")?.into(),
        creation_feat: value(f, "creation_feat")?.into(),
        spell: value(f, "required_spell")?.into(),
        spell_level: parse_required_scalar(f, "required_level", "Invalid crafting spell level")?,
        divine: f.contains_key("divine"),
        die,
    })
}

pub(super) fn execute(
    op: ArcaneDraconicOp,
    engine: &Engine,
    character: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<Vec<String>> {
    use ArcaneDraconicOp as Op;
    match op {
        Op::WarlockInvocationLearn => {
            let replacement = parse_invocation_replacement(f)?;
            *character = engine.learn_warlock_invocation(
                character,
                value(f, "learned_invocation")?,
                replacement,
            )?;
            Ok(vec!["Warlock invocation learning and optional replacement recorded at the next acquisition level; selection does not activate an effect".into()])
        }
        Op::WarlockImbueSpell => {
            let request = parse_imbue_spell_request(f)?;
            *character = engine.attempt_warlock_imbue_spell(character, &request)?;
            let attempt = character
                .warlock_imbue_item
                .attempts
                .last()
                .ok_or_else(|| FormError::rule_data("Imbue Item attempt unavailable"))?;
            Ok(vec![format!(
                "Imbue Item {} vs DC {}; success {}. Only the spell prerequisite is adjudicated; no item, gp or XP transaction is created.",
                attempt.total, attempt.dc, attempt.succeeded
            )])
        }
        Op::WarlockEnergySelect => {
            let first: Energy = parse_enum(f, "first_energy", "Invalid Warlock energy type")?;
            let second: Energy = parse_enum(f, "second_energy", "Invalid Warlock energy type")?;
            *character = engine.select_warlock_energy_resistance(character, [first, second])?;
            Ok(vec![
                "Permanent Warlock energy resistance types recorded".into()
            ])
        }
        Op::DragonTotemBegin => {
            *character = engine.begin_dragon_totem_ritual(
                character,
                value(f, "new_totem")?,
                value(f, "mentor")?,
                parse_required_scalar(f, "mentor_level", "Invalid mentor class level")?,
                value(f, "mentor_totem")?,
                value(f, "mentor_source")?,
            )?;
            Ok(vec!["Totem-change ritual begun. Record seven distinct daily mentor expenditures; current totem is unchanged until completion.".into()])
        }
        Op::DragonTotemDay => {
            *character = engine.record_dragon_totem_ritual_day(
                character,
                f.contains_key("all_vitality_expended"),
                value(f, "expenditure_source")?,
            )?;
            Ok(vec!["Completed mentor expenditure recorded for this ritual day. No self resource or duplicate healing was applied.".into()])
        }
        Op::DragonTotemEnd => {
            *character = engine.end_dragon_totem_ritual(character, value(f, "end_reason")?)?;
            Ok(vec![
                "Ritual ended; expenditure history retained without refund.".into(),
            ])
        }
        Op::DragonTotemComplete => {
            let mut focus = BTreeMap::new();
            for &slot in engine.dragon_shaman_skill_focus_levels() {
                if character.level_in_class("Dragon Shaman") >= slot {
                    focus.insert(slot, value(f, &format!("focus_{slot}"))?.into());
                }
            }
            *character = engine.complete_dragon_totem_ritual(character, &focus)?;
            Ok(vec!["Week-long totem ritual completed. New totem and class Skill Focus choices applied together; existing spell durations and resource expenditure remain.".into()])
        }
        Op::DragonSkillFocusSelect => {
            let slot = parse_required_scalar(f, "slot", "Invalid Dragon Shaman Skill Focus slot")?;
            *character = engine.select_dragon_skill_focus(
                character,
                slot,
                value(f, "skill")?,
                f.contains_key("at_acquisition"),
            )?;
            Ok(vec![
                "Dragon Shaman Skill Focus acquired without spending an ordinary feat slot.".into(),
            ])
        }
        Op::DraconicAuraLearn => {
            let aura = parse_enum(f, "aura", "Invalid Draconic Aura")?;
            *character =
                engine.learn_draconic_aura(character, aura, f.contains_key("at_acquisition"))?;
            Ok(vec![
                "Draconic Aura acquired. Known-aura capacity is enforced.".into(),
            ])
        }
        Op::HamperMagicSelect => {
            *character = engine
                .select_spellthief_hamper_magic(character, f.contains_key("replace_at_three"))?;
            Ok(vec![
                "Hamper Magic selected; energy-resistance and SLA theft are replaced.".into(),
            ])
        }
        Op::TricksterSelect => {
            *character = engine.select_spellthief_trickster(
                character,
                f.contains_key("replace_trickster_features"),
            )?;
            Ok(vec!["Trickster selected at character creation: reduced skill budget/list, no Spellthief Trapfinding, initial Sneak Attack die only, Bard daily/known casting progression and combined spell lists. Historical acquisition remains unsupported.".into()])
        }
        Op::SpellskillSelect => {
            *character = engine.select_spellthief_spellskill(
                character,
                f.contains_key("replace_casting_at_four"),
            )?;
            Ok(vec!["Spellskill selected in place of native Spellthief spells known and daily casting; stolen-spell casting is retained.".into()])
        }
        Op::SpelleaterSelect => {
            *character =
                engine.select_spellthief_spelleater(character, f.contains_key("replace_absorb"))?;
            Ok(vec!["Spelleater selected in place of Absorb Spell. Stored-energy healing and level-12 remedies are available, including supported Restoration recovery components. Historical experience-level restoration remains incomplete.".into()])
        }
        Op::CursedBlowSelect => {
            *character = engine.select_spellthief_cursed_blow(
                character,
                f.contains_key("replace_sneak_at_five"),
            )?;
            Ok(vec!["Cursed Blow selected: the level-5 Sneak Attack increase is surrendered. Curse execution and the printed save/duration ambiguities remain unresolved.".into()])
        }
        Op::SpellthiefLearn => {
            let old = opt_raw_nonempty(f, "replace");
            let list_level =
                opt_scalar::<u32>(f, "list_level", "Invalid combined-list spell level")?;
            *character = engine.learn_spellthief_spell_at_list_level(
                character,
                value(f, "spell")?,
                old,
                f.contains_key("at_acquisition"),
                list_level,
            )?;
            Ok(vec![
                "Spellthief own-spell acquisition/replacement recorded".into(),
            ])
        }
    }
}
