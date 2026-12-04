//! Arcane/divine spellcasting progression, domain slots, prohibitions, and buff bonuses.

use super::stats::{effective_class_levels, normalized_name};
use super::validation::collect_divine_tracks;
use super::Engine;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use pcgen_core::domain::ClassDefinition;
use std::collections::{BTreeMap, BTreeSet};

pub(super) type SpellcastingMaps = (
    BTreeMap<String, i32>,
    BTreeMap<String, i32>,
    BTreeMap<String, u32>,
    BTreeMap<String, u32>,
    BTreeMap<String, u32>,
);

impl Engine {
    /// Schools and alignment descriptors this character may not cast.
    ///
    /// The prohibitions sit on the class and carry their own gate, e.g.
    /// `SCHOOL.Abjuration|PREVARGTEQ:ProhibitAbjuration,1`, where the variable
    /// is set by a `TYPE:WizardProhibitSchool` ability.
    pub(super) fn prohibited_spells(
        &self,
        draft: &CharacterDraft,
        state: &crate::effects::EffectState,
    ) -> Vec<pcgen_core::ProhibitedSpell> {
        let mut prohibitions = Vec::new();
        for entry in effective_class_levels(&self.pack, draft) {
            let Some(class) = self.class(&entry.class_id) else {
                continue;
            };
            for prohibition in &class.prohibited_spells {
                if !crate::effects::predicate_holds(prohibition.condition.as_ref(), draft, state) {
                    continue;
                }
                if !prohibitions.contains(prohibition) {
                    prohibitions.push(prohibition.clone());
                }
            }
        }
        prohibitions
    }

    pub(crate) fn class_added_domains(
        &self,
        class_id: &str,
        draft: &CharacterDraft,
        state: &crate::effects::EffectState,
    ) -> Vec<String> {
        let entries = self
            .class(class_id)
            .map(|class| class.added_domains.clone())
            .or_else(|| {
                self.pack
                    .entities
                    .iter()
                    .find(|entity| {
                        entity.category == pcgen_core::EntityCategory::Class
                            && (normalized_name(&entity.id.key) == normalized_name(class_id)
                                || normalized_name(&entity.name) == normalized_name(class_id))
                    })
                    .map(|entity| entity.metadata.added_domains.clone())
            })
            .unwrap_or_default();
        // The condition is a `Predicate` now, evaluated by the same code that
        // evaluates every other condition.  This used to parse PCGen's
        // `[PRETEMPLATE:...]` syntax here.
        entries
            .into_iter()
            .filter(|entry| crate::effects::predicate_holds(entry.condition.as_ref(), draft, state))
            .map(|entry| entry.domain)
            .collect()
    }

    /// Max caster-level contribution from active domain grants.
    ///
    /// PCGen encodes this as free text in `DOMAINGRANTS`; this first step
    /// only exposes the max contribution needed by the deep-field oracle.
    pub(super) fn domain_caster_level_bonus(&self, draft: &CharacterDraft) -> i32 {
        for domain in &draft.domains {
            if !crate::play_queries::cleric_faith::domain_available(&self.pack, draft, domain) {
                continue;
            }
            if let Some(definition) = self.pack.domains.get(domain) {
                if definition
                    .granted_power
                    .as_deref()
                    .is_some_and(|grant| grant.to_ascii_lowercase().contains("caster level"))
                {
                    return 1;
                }
            }
        }
        0
    }

    /// True when `class_id` grants divine domain spell slots.
    ///
    /// SRD, Cleric: a cleric "gains one domain spell slot for each spell level
    /// she can cast", which is the `+1` in the class table's Spells per Day
    /// column.  The base `CAST:` progression does not include it, so it is
    /// added on top.  Druids and similar divine casters have no domain slots.
    fn has_domain_slots(&self, draft: &CharacterDraft, class_id: &str) -> bool {
        let has_domains = collect_divine_tracks(draft).iter().any(|track| {
            track.class_id.eq_ignore_ascii_case(class_id) && !track.domains.is_empty()
        });
        if has_domains {
            return true;
        }
        // Domains can also come from the draft directly (deity_domains), which
        // is how the Web wizard writes them.
        !draft.deity_domains.is_empty()
            && self
                .class(class_id)
                .is_some_and(|class| class.spellcasting_ability.is_some())
            && draft
                .class_levels()
                .iter()
                .any(|entry| entry.class_id.eq_ignore_ascii_case(class_id))
    }

    pub(super) fn spellcasting(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> SpellcastingMaps {
        let mut caster_levels = BTreeMap::new();
        let mut spell_slots = BTreeMap::new();
        let mut known_limits = BTreeMap::new();

        let tracks = crate::magic::casting_levels(&self.pack, draft, diagnostics);

        for entry in class_levels {
            let Some(class) = self.class(&entry.class_id) else {
                continue;
            };
            let projected = match self.spellthief_casting_projection(draft, class) {
                Ok(projected) => projected,
                Err(error) => {
                    diagnostics.push(error.to_string());
                    continue;
                }
            };
            let class = projected.as_ref().unwrap_or(class);
            if class.spellcasting_ability.is_none() || class.is_psionic {
                // Psionic classes are handled by `psionics`; keep them out of
                // the arcane/divine caster-level map.
                continue;
            }
            if class.is_prestige && prestige_advances_spellcaster(class) {
                continue;
            }
            let Some(&effective_level) = tracks.get(&class.id) else {
                continue;
            };
            let Some(cl) = self.resolve_class_caster_level(
                draft,
                class,
                effective_level,
                tracks.len(),
                diagnostics,
            ) else {
                continue;
            };
            caster_levels.insert(class.id.clone(), cl);
            self.populate_class_spell_tables(
                draft,
                class,
                effective_level,
                &mut spell_slots,
                &mut known_limits,
            );
        }

        let (spell_dcs, prepared_spells) =
            self.resolve_spell_dcs_and_preparations(draft, class_levels, stat_mods);
        (
            caster_levels,
            spell_dcs,
            spell_slots,
            known_limits,
            prepared_spells,
        )
    }

    fn resolve_class_caster_level(
        &self,
        draft: &CharacterDraft,
        class: &ClassDefinition,
        effective_level: u32,
        track_count: usize,
        diagnostics: &mut Vec<String>,
    ) -> Option<i32> {
        let mut cl = if class.id.eq_ignore_ascii_case("Spellthief")
            && draft
                .spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
        {
            effective_level as i32
        } else if let Some(formula) = self
            .class_magic(&class.id)
            .and_then(|m| m.caster_level_formula.as_ref())
        {
            let vars =
                std::collections::HashMap::from([("CASTINGLEVEL".into(), effective_level as i32)]);
            match pcgen_formula::Formula::parse(formula).and_then(|f| f.eval_i32(&vars)) {
                Ok(n) if n >= 0 => n,
                Ok(_) => {
                    diagnostics.push(format!("{}: negative caster level", class.id));
                    return None;
                }
                Err(e) => {
                    diagnostics.push(format!("{} caster level: {e}", class.id));
                    return None;
                }
            }
        } else {
            effective_level as i32
        };
        let practiced_for_class = draft.abilities.iter().any(|(_, feat)| {
            feat.eq_ignore_ascii_case(&format!("Practiced Spellcaster ({})", class.id))
                || (feat.eq_ignore_ascii_case("Practiced Spellcaster")
                    && (track_count == 1
                        || draft
                            .choices
                            .get("Practiced Spellcaster")
                            .is_some_and(|c| c.eq_ignore_ascii_case(&class.id))))
        });
        if practiced_for_class && cl > 0 {
            cl = (cl + 4).min(draft.total_level() as i32).max(cl);
        }
        if class.spell_power == pcgen_core::SpellPowerType::Arcane {
            let um_level = draft.level_in_class("Ultimate Magus");
            if um_level > 0 {
                cl += (1 + (um_level - 1) / 3) as i32;
            }
            let ms_level = draft.level_in_class("Master Specialist");
            if ms_level >= 9 {
                cl += 2;
            } else if ms_level >= 6 {
                cl += 1;
            }
        }
        Some(cl)
    }

    fn populate_class_spell_tables(
        &self,
        draft: &CharacterDraft,
        class: &ClassDefinition,
        effective_level: u32,
        spell_slots: &mut BTreeMap<String, u32>,
        known_limits: &mut BTreeMap<String, u32>,
    ) {
        if let Some(slots) = class.spell_slots.get(&effective_level) {
            for (level, count) in slots.iter().enumerate() {
                spell_slots.insert(format!("{}|{}", class.id, level), *count);
            }
        }
        // SRD, Cleric: "A cleric [...] gains one domain spell slot for each
        // spell level she can cast" — the `+1` in the Cleric table's
        // "Spells per Day" column.  It is a slot the cleric must fill from
        // one of her domains, and it is absent from the base `CAST:` table,
        // so it has to be added here.
        //
        // https://www.d20srd.org/srd/classes/cleric.htm
        if self.has_domain_slots(draft, &class.id) {
            if let Some(slots) = class.spell_slots.get(&effective_level) {
                for (level, count) in slots.iter().enumerate() {
                    if level == 0 || *count == 0 {
                        continue;
                    }
                    let key = format!("{}|{}", class.id, level);
                    let entry = spell_slots.entry(key).or_insert(*count);
                    *entry = (*entry).max(*count + 1);
                }
            }
        }
        if let Some(known) = class.spells_known.get(&effective_level) {
            for (level, count) in known.iter().enumerate() {
                known_limits.insert(format!("{}|{}", class.id, level), *count);
            }
        }
    }

    fn resolve_spell_dcs_and_preparations(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
    ) -> (BTreeMap<String, i32>, BTreeMap<String, u32>) {
        let mut spell_dcs = BTreeMap::new();
        let mut prepared_spells = BTreeMap::new();
        for spell in draft.spells.iter().chain(&draft.preparations) {
            let class_id = spell.class_id.clone().or_else(|| {
                class_levels.iter().find_map(|entry| {
                    self.class(&entry.class_id)
                        .filter(|class| class.spellcasting_ability.is_some())
                        .map(|class| class.id.clone())
                })
            });
            let Some(class_id) = class_id else {
                continue;
            };
            let class = self.class(&class_id);
            let stat = crate::magic::policy_dc_ability(&self.pack, &class_id)
                .cloned()
                .or_else(|| class.and_then(|class| class.spellcasting_ability.clone()))
                .unwrap_or_else(|| "CHA".to_string());
            let level = if spell.level > 0 {
                spell.level
            } else {
                self.pack
                    .spells
                    .iter()
                    .find(|(key, candidate)| {
                        key.eq_ignore_ascii_case(&spell.name)
                            || candidate.name.eq_ignore_ascii_case(&spell.name)
                    })
                    .and_then(|(_, candidate)| candidate.class_levels.get(&class_id).copied())
                    .unwrap_or(0)
            };
            let dc = 10 + level as i32 + stat_mods.get(&stat).copied().unwrap_or(0);
            spell_dcs.insert(format!("{}|{}", spell.name, class_id), dc);
            let copies = draft.prepared_copies(&class_id, &spell.name).unwrap_or(0);
            if copies > 0 {
                prepared_spells.insert(format!("{}|{}", class_id, spell.name), copies);
            }
        }
        (spell_dcs, prepared_spells)
    }

    /// Numeric spell effects applied to the character's derived values.
    ///
    /// v1 covers the small but deterministic subset of RSRD spells whose
    /// bonuses are unconditional (`BONUS:*` on the spell record): these are
    /// folded into the snapshot as typed bonuses and reported back so the
    /// Java differential can compare them.
    /// Numeric prepared/domain spell bonuses that should be folded into
    /// derived AC / save / stat / skill values (P5-7/P5-8).
    pub(super) fn spell_numeric_bonuses(
        &self,
        draft: &CharacterDraft,
        domain_spells: &BTreeMap<String, Vec<pcgen_core::DomainSpell>>,
    ) -> Vec<crate::snapshot::SpellEffectApplication> {
        let mut bonus_values: BTreeMap<String, crate::snapshot::SpellEffectApplication> =
            BTreeMap::new();
        // P5-8: v1 only folds *prepared* spells.  Domain spell lists and
        // spellbook-known lists are catalogs, not active buffs; applying them
        // would inflate AC/saves for ordinary characters.
        // P5-8 v2: numeric spell effects are gated to a small, explicit set
        // of unconditional buff spells.  PCGen test fixtures list many
        // prepared spells whose effects are instantaneous or situational;
        // folding those blindly would break Java agreement.
        const ACTIVE_BUFFS: &[&str] = &[
            "mage armor",
            "shield",
            "shield of faith",
            "bull's strength",
            "bear's endurance",
            "cat's grace",
            "eagle's splendor",
            "fox's cunning",
            "owl's wisdom",
            "bless",
            "bull's strength skill",
        ];
        let prepared: BTreeSet<String> = draft
            .spells
            .iter()
            .filter(|spell| spell.times_memorized > 0)
            .map(|spell| spell.name.to_ascii_lowercase())
            .collect();
        // `.pcg` `CANCASTPERDAY`/known spellbook entries do not mean the buff
        // is active; only an explicit prepared/memorized count does.  When the
        // draft has no prepared spell at all, keep the allowlist disabled so
        // existing characters are not inflated.
        let _ = domain_spells;
        for (spell_id, spell) in &self.pack.spells {
            let name_key = spell.name.to_ascii_lowercase();
            let active = ACTIVE_BUFFS.contains(&name_key.as_str()) && prepared.contains(&name_key);
            if !active {
                continue;
            }
            let effects = self
                .pack
                .entities
                .iter()
                .find(|entity| {
                    entity.category == pcgen_core::EntityCategory::Spell
                        && (normalized_name(&entity.id.key) == normalized_name(spell_id)
                            || normalized_name(&entity.name) == normalized_name(&spell.name))
                })
                .map(|entity| entity.effects.clone())
                .unwrap_or_default();
            for effect in effects {
                let (target, value) = match &effect.action {
                    pcgen_core::EffectAction::Modify { modifier } => {
                        (modifier.target.clone(), modifier.value)
                    }
                    _ => continue,
                };
                let upper = target.to_ascii_uppercase();
                let applies = upper == "AC"
                    || upper == "COMBAT.AC"
                    || upper.starts_with("SAVE")
                    || upper.starts_with("STAT.")
                    || upper.starts_with("SKILL")
                    || upper.contains("TOHIT");
                if !applies {
                    continue;
                }
                let key = format!("{}:{}", upper, spell.name);
                let entry =
                    bonus_values
                        .entry(key)
                        .or_insert(crate::snapshot::SpellEffectApplication {
                            spell: spell.name.clone(),
                            class_id: spell.class_levels.keys().next().cloned(),
                            target: target.clone(),
                            value: 0,
                        });
                entry.value += value.floor() as i32;
            }
        }
        bonus_values.into_values().collect()
    }
}

fn prestige_advances_spellcaster(class: &ClassDefinition) -> bool {
    class
        .level_spellcaster_advance
        .values()
        .flatten()
        .any(|value| {
            let upper = value.to_ascii_uppercase();
            !upper.contains("PSIONIC")
                && (upper.contains("ARCANE")
                    || upper.contains("DIVINE")
                    || upper.contains("SPELLCASTER"))
        })
}

pub(super) fn is_prepared_book(book: &Option<String>) -> bool {
    match book.as_deref() {
        // Manual drafts (no BOOK value) keep the previous prepared meaning.
        None => true,
        Some(value) => value.to_ascii_lowercase().contains("prepared"),
    }
}
