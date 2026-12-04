use super::metadata::{find_class, native_prohibited_schools_checked};
use super::progression::casting_levels;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::{DomainAccess, ListAccess};
use pcgen_core::{ClassDefinition, SpellDefinition, SpellPowerType};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccessibleSpell {
    pub spell: String,
    pub level: u32,
    pub power: SpellPowerType,
    pub known: bool,
    pub prohibited: bool,
    pub source_list: String,
}

struct TrackAccessContext<'a> {
    class: &'a ClassDefinition,
    trickster: bool,
    minimum: u32,
    max_level: u32,
    all_known: bool,
    access: Vec<&'a ListAccess>,
    learned: Vec<(String, u32)>,
    domain_access: Vec<&'a DomainAccess>,
    prohibited: Vec<String>,
}

fn evaluate_catalog_spell(
    draft: &CharacterDraft,
    ctx: &TrackAccessContext<'_>,
    spell: &SpellDefinition,
) -> EngineResult<Option<AccessibleSpell>> {
    let native = spell
        .class_levels
        .iter()
        .find(|(id, _)| id.eq_ignore_ascii_case(&ctx.class.id))
        .map(|(_, l)| *l);
    let bard = if ctx.trickster {
        spell
            .class_levels
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case("Bard"))
            .map(|(_, level)| *level)
    } else {
        None
    };
    // Keep differing list levels explicit until a source-backed choice
    // policy exists; never silently replace the Spellthief list level.
    let own = native.or(bard);
    let extra = ctx.access.iter().find_map(|a| {
        if !a.schools.is_empty()
            && !a
                .schools
                .iter()
                .any(|school| school.eq_ignore_ascii_case(&spell.school))
        {
            return None;
        }
        spell
            .class_levels
            .iter()
            .find(|(id, level)| {
                id.eq_ignore_ascii_case(&a.list)
                    && a.max_spell_level.is_none_or(|max| **level <= max)
            })
            .map(|(_, l)| (*l, *a))
    });
    let learned_level = ctx
        .learned
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&spell.name))
        .map(|(_, l)| *l);
    let domain = ctx.domain_access.iter().find_map(|d| {
        d.spells
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&spell.name))
            .map(|(_, l)| (*l, d.domain.clone()))
    });
    let Some(mut level) = own
        .or(learned_level)
        .or_else(|| extra.map(|(l, _)| l))
        .or_else(|| domain.as_ref().map(|(l, _)| *l))
    else {
        return Ok(None);
    };
    if ctx.trickster {
        if let Some(chosen) = draft.spells.iter().find(|known| {
            known.name.eq_ignore_ascii_case(&spell.name)
                && known
                    .class_id
                    .as_deref()
                    .is_some_and(|id| id.eq_ignore_ascii_case(&ctx.class.id))
        }) {
            if chosen.level != level
                && bard != Some(chosen.level)
                && native != Some(chosen.level)
                && extra.map(|(level, _)| level) != Some(chosen.level)
            {
                return Err(EngineError::rule_failure(format!(
                    "{}: recorded Trickster spell level is absent from both accessible source lists",
                    spell.name
                )));
            }
            level = chosen.level;
        }
    }
    // Even a spell already on the warmage list can become divine under
    // the Cleric Spell Access rule; Wizard/Sorcerer/Bard overlap decides.
    let power = if let Some((_, a)) = extra {
        if !a.divine_unless_on.is_empty()
            && !a.divine_unless_on.iter().any(|id| {
                spell
                    .class_levels
                    .keys()
                    .any(|k| k.eq_ignore_ascii_case(id))
            })
        {
            SpellPowerType::Divine
        } else {
            ctx.class.spell_power
        }
    } else {
        ctx.class.spell_power
    };
    let known = level >= ctx.minimum
        && level <= ctx.max_level
        && ((ctx.all_known && (own.is_some() || learned_level.is_some() || extra.is_some()))
            // CAr p.16: Wu Jen can prepare Read Magic from memory;
            // no fictitious spellbook entry or prepared copy is added.
            || ctx.class.id.eq_ignore_ascii_case("Wu Jen")
                && spell.name.eq_ignore_ascii_case("Read Magic")
            || draft.spells.iter().any(|s| {
                s.name.eq_ignore_ascii_case(&spell.name)
                    && s.class_id
                        .as_deref()
                        .is_some_and(|id| id.eq_ignore_ascii_case(&ctx.class.id))
            }));
    let source_list = if ctx.trickster && bard == Some(level) && native != Some(level) {
        "Bard (Trickster)".into()
    } else if own.is_some() {
        if ctx.trickster && native.is_none() {
            "Bard (Trickster)".into()
        } else {
            ctx.class.id.clone()
        }
    } else {
        extra
            .map(|(_, a)| a.list.clone())
            .or_else(|| domain.map(|(_, n)| format!("Domain: {n}")))
            .unwrap_or_else(|| "Advanced Learning".into())
    };
    Ok(Some(AccessibleSpell {
        spell: spell.name.clone(),
        level,
        power,
        known,
        prohibited: ctx
            .prohibited
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&spell.school)),
        source_list,
    }))
}

impl Engine {
    fn append_spontaneous_domain_spells(
        &self,
        draft: &CharacterDraft,
        minimum: u32,
        max_level: u32,
        prohibited: &[String],
        result: &mut Vec<AccessibleSpell>,
    ) {
        let Some(choice) = draft
            .class_play
            .divine
            .spontaneous_domain_casting
            .as_ref()
            .filter(|choice| {
                draft
                    .domains
                    .iter()
                    .any(|domain| domain.eq_ignore_ascii_case(&choice.domain))
            })
        else {
            return;
        };
        let Some(domain) = self
            .pack()
            .domains
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(&choice.domain))
            .map(|(_, domain)| domain)
        else {
            return;
        };
        for entry in domain
            .domain_spells
            .iter()
            .filter(|entry| entry.level >= minimum && entry.level <= max_level)
        {
            let Some(spell) = self
                .pack()
                .spells
                .values()
                .find(|spell| spell.name.eq_ignore_ascii_case(&entry.name))
            else {
                continue;
            };
            if !result
                .iter()
                .any(|access| access.spell.eq_ignore_ascii_case(&spell.name))
            {
                result.push(AccessibleSpell {
                    spell: spell.name.clone(),
                    level: entry.level,
                    power: SpellPowerType::Divine,
                    known: true,
                    prohibited: prohibited
                        .iter()
                        .any(|school| school.eq_ignore_ascii_case(&spell.school)),
                    source_list: format!("Domain: {} (Spontaneous Domain Casting)", choice.domain),
                });
            }
        }
    }

    /// Typed spell-catalog resolution returning structured [`EngineError`] variants.
    ///
    /// List access is independent of spell knowledge, slots and casting power.
    pub fn spell_catalog_checked(
        &self,
        draft: &CharacterDraft,
        track: &str,
    ) -> EngineResult<Vec<AccessibleSpell>> {
        if draft.build_history.is_some() {
            let materialized = draft.materialized().map_err(EngineError::from_legacy)?;
            return self.spell_catalog_checked(&materialized, track);
        }
        let mut errors = Vec::new();
        let tracks = casting_levels(self.pack(), draft, &mut errors);
        if !errors.is_empty() {
            return Err(EngineError::missing_evidence(errors.join("; ")));
        }
        let c = find_class(self.pack(), track)
            .ok_or_else(|| EngineError::invalid_input("Unknown casting class"))?;
        let projected = self
            .spellthief_casting_projection(draft, c)
            .map_err(EngineError::from_legacy)?;
        let c = projected.as_ref().unwrap_or(c);
        if c.id.eq_ignore_ascii_case("Cleric") {
            crate::play_queries::cleric_faith::require(draft).map_err(EngineError::rule_failure)?;
        }
        if c.id.eq_ignore_ascii_case("Hexblade") && !crate::play_queries::hexblade::active(draft) {
            return Err(EngineError::rule_failure(
                "Ex-Hexblade spellcasting is unavailable",
            ));
        }
        let cl = tracks.get(&c.id).ok_or_else(|| {
            EngineError::rule_failure("Character does not have this casting track")
        })?;
        let Some(table) = c.spell_slots.get(cl) else {
            return Ok(Vec::new());
        };
        let max_level = table
            .len()
            .checked_sub(1)
            .ok_or_else(|| EngineError::rule_data("Empty spell-slot progression"))?
            as u32;
        let policy = self.class_magic(&c.id);
        let trickster = c.id.eq_ignore_ascii_case("Spellthief")
            && draft
                .spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster);
        let minimum = if trickster {
            0
        } else {
            policy.map(|m| m.first_spell_level).unwrap_or(0)
        };
        let all_known = policy.is_some_and(|m| m.knows_entire_list || m.prepared_entire_list);
        let levels = crate::engine::effective_class_levels(self.pack(), draft);
        let access: Vec<_> = levels
            .iter()
            .filter(|level| {
                !level.class_id.eq_ignore_ascii_case("Cleric")
                    || crate::play_queries::cleric_faith::active(draft)
            })
            .filter_map(|l| self.class_magic(&l.class_id).map(|m| (l, m)))
            .flat_map(|(l, m)| m.list_access.iter().filter(move |a| a.at_level <= l.level))
            .filter(|a| {
                a.target_class
                    .as_ref()
                    .is_none_or(|id| id.eq_ignore_ascii_case(&c.id))
                    && a.power.is_none_or(|p| p == c.spell_power)
            })
            .collect();
        let learned = crate::play_queries::class_features::learned_spells(
            self.pack(),
            self.effect_index(),
            draft,
            &c.id,
        )
        .map_err(EngineError::from_legacy)?;
        let domain_access: Vec<_> = levels
            .iter()
            .filter(|level| {
                !level.class_id.eq_ignore_ascii_case("Cleric")
                    || crate::play_queries::cleric_faith::active(draft)
            })
            .filter_map(|l| self.class_magic(&l.class_id).map(|m| (l, m)))
            .flat_map(|(l, m)| m.domains.iter().filter(move |d| d.level <= l.level))
            .collect();
        let mut prohibited = native_prohibited_schools_checked(self.pack(), draft)?;
        if c.id.eq_ignore_ascii_case("Wizard") && draft.level_in_class("Wizard") > 0 {
            prohibited.extend(
                crate::play_queries::wizard_specialization::choices(draft)
                    .map_err(EngineError::from_legacy)?
                    .1,
            );
        }
        let ctx = TrackAccessContext {
            class: c,
            trickster,
            minimum,
            max_level,
            all_known,
            access,
            learned,
            domain_access,
            prohibited,
        };
        let mut result = Vec::new();
        for spell in self.pack().spells.values() {
            if let Some(entry) = evaluate_catalog_spell(draft, &ctx, spell)? {
                result.push(entry);
            }
        }
        if c.id.eq_ignore_ascii_case("Cleric") {
            self.append_spontaneous_domain_spells(
                draft,
                ctx.minimum,
                ctx.max_level,
                &ctx.prohibited,
                &mut result,
            );
        }
        Ok(result)
    }

    /// List access is independent of spell knowledge, slots and casting power.
    pub fn spell_catalog(
        &self,
        draft: &CharacterDraft,
        track: &str,
    ) -> Result<Vec<AccessibleSpell>, String> {
        self.spell_catalog_checked(draft, track).map_err(Into::into)
    }
}
