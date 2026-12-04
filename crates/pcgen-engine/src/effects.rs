//! Rule IR execution.
//!
//! Collects active entities, expands `Grant` / `AUTO` closures, evaluates
//! `DefineVariable` and `ModifyFormula`, applies modifiers to a runtime
//! variable table, and records `CHOOSE` resolution.

use crate::draft::{CharacterDraft, ClassLevelSummary};
use pcgen_core::progression::SaveKind;
use pcgen_core::CompiledRulePack;
use pcgen_core::{CastingType, SpellPowerType};
use pcgen_core::{ChoiceKind, EntityCategory};
use pcgen_core::{CompiledEntity, EffectAction, EntityId, ModifierOperation, Predicate};
use pcgen_formula::{Value as FormulaValue, VariableResolver};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

pub(crate) struct PackEffectIndex {
    pub class_traits: Arc<BTreeMap<String, ClassTraits>>,
    pub ability_traits: Arc<BTreeMap<String, AbilityTraits>>,
    pub skill_types: Arc<BTreeMap<String, Vec<String>>>,
    pub normalized_keys: Vec<String>,
    pub normalized_names: Vec<String>,
    pub internal_race_selectors: Vec<usize>,
    pub flaw_entities: Vec<usize>,
    pub by_key: HashMap<String, Vec<usize>>,
    pub by_name: HashMap<String, Vec<usize>>,
    pub mod_name_entities: Vec<usize>,
    pub declared_variables: HashSet<String>,
    pub grant_by_type_candidates: HashMap<(String, String), Vec<usize>>,
    pub prohibited_costs: BTreeMap<String, i32>,
    pub pending_rule_entities: Vec<usize>,
    pub weapon_prof_by_type: HashMap<String, Vec<String>>,
    pub trait_bearing_entities: Vec<usize>,
    pub dr_bearing_entities: Vec<usize>,
    pub ability_lists: BTreeMap<String, Vec<String>>,
    pub repeatable_abilities: Vec<String>,
    pub multi_ability_names: HashSet<String>,
    pub class_choices: BTreeMap<String, String>,
    pub class_magic_by_name: HashMap<String, usize>,
    pub class_entities: Vec<usize>,
    pub class_level_entities: Vec<(usize, String, u32)>,
}

impl PackEffectIndex {
    pub(crate) fn build(pack: &CompiledRulePack) -> Self {
        let class_traits: BTreeMap<String, ClassTraits> = pack
            .classes
            .iter()
            .map(|(id, class)| {
                (
                    id.clone(),
                    ClassTraits {
                        type_tags: class
                            .type_tags
                            .iter()
                            .map(|tag| tag.to_ascii_lowercase())
                            .collect(),
                        is_prestige: class.is_prestige,
                        is_monster: class.is_monster,
                        is_psionic: class.is_psionic,
                        is_spellcaster: class.spellcasting_ability.is_some(),
                        spell_power: class.spell_power,
                    },
                )
            })
            .collect();
        let ability_traits: BTreeMap<String, AbilityTraits> = pack
            .entities
            .iter()
            .filter(|entity| entity.category.is_ability_like())
            .map(|entity| {
                (
                    normalized(&entity.id.key),
                    AbilityTraits {
                        name: entity.name.clone(),
                        category: entity.ability_category.clone().unwrap_or_default(),
                        types: entity
                            .type_tags
                            .iter()
                            .map(|tag| tag.to_ascii_lowercase())
                            .collect(),
                    },
                )
            })
            .collect();
        let skill_types = skill_type_index(pack);
        let mut normalized_keys = Vec::with_capacity(pack.entities.len());
        let mut normalized_names = Vec::with_capacity(pack.entities.len());
        let mut internal_race_selectors = Vec::new();
        let mut flaw_entities = Vec::new();
        let mut by_key: HashMap<String, Vec<usize>> = HashMap::with_capacity(pack.entities.len());
        let mut by_name: HashMap<String, Vec<usize>> = HashMap::with_capacity(pack.entities.len());
        let mut mod_name_entities = Vec::new();
        let mut declared_variables = HashSet::new();
        let mut grant_by_type_candidates: HashMap<(String, String), Vec<usize>> = HashMap::new();
        let mut prohibited_costs = BTreeMap::new();
        let mut pending_rule_entities = Vec::new();
        let mut trait_bearing_entities = Vec::new();
        let mut dr_bearing_entities = Vec::new();
        let mut class_magic_by_name: HashMap<String, usize> = HashMap::new();
        let mut class_entities = Vec::new();
        let mut class_level_entities = Vec::new();
        let default_traits = pcgen_core::CreatureTraits::default();

        for (index, entity) in pack.entities.iter().enumerate() {
            let nkey = normalized(&entity.id.key);
            let nname = normalized(&entity.name);
            by_key.entry(nkey.clone()).or_default().push(index);
            by_name.entry(nname.clone()).or_default().push(index);
            if nname.ends_with(".mod") {
                mod_name_entities.push(index);
            }
            if entity.category == EntityCategory::Class {
                class_entities.push(index);
            } else if entity.category == EntityCategory::ClassLevel {
                if let Some((cid, lvl)) = entity.id.key.split_once('#') {
                    class_level_entities.push((
                        index,
                        normalized(cid),
                        lvl.parse::<u32>().unwrap_or(0),
                    ));
                }
            }
            if entity.metadata.class_magic.is_some() {
                class_magic_by_name.insert(entity.name.to_ascii_lowercase(), index);
                class_magic_by_name
                    .entry(entity.id.key.to_ascii_lowercase())
                    .or_insert(index);
                class_magic_by_name.entry(nkey.clone()).or_insert(index);
            }
            if !entity.traits.damage_reduction.is_empty() {
                dr_bearing_entities.push(index);
            }
            if entity.traits != default_traits {
                trait_bearing_entities.push(index);
            }
            if let Some(pool) = entity.ability_category.as_deref() {
                let pool_lower = pool.to_ascii_lowercase();
                for tag in &entity.type_tags {
                    grant_by_type_candidates
                        .entry((pool_lower.clone(), tag.to_ascii_lowercase()))
                        .or_default()
                        .push(index);
                }
            }
            if let Some(cost) = entity.metadata.prohibited_cost {
                prohibited_costs.insert(entity.id.key.clone(), cost);
            }
            if entity.facts.contains_key("NativeRulePending") {
                pending_rule_entities.push(index);
            }
            if entity.category.is_ability_like() {
                if internal_race_selector(entity) {
                    internal_race_selectors.push(index);
                }
                if entity
                    .type_tags
                    .iter()
                    .any(|t| t.eq_ignore_ascii_case("Flaw"))
                {
                    flaw_entities.push(index);
                }
            }
            for effect in &entity.effects {
                if let EffectAction::DefineVariable { name, .. }
                | EffectAction::DeclareVariable { name, .. } = &effect.action
                {
                    declared_variables.insert(name.clone());
                }
            }
            normalized_keys.push(nkey);
            normalized_names.push(nname);
        }

        let mut weapon_prof_by_type: HashMap<String, Vec<String>> = HashMap::new();
        for definition in pack.equipment.values() {
            let nname = normalized(&definition.name);
            let nid = normalized(&definition.id);
            for tag in &definition.type_tags {
                let ntag = normalized(tag);
                let list = weapon_prof_by_type.entry(ntag).or_default();
                list.push(nname.clone());
                list.push(nid.clone());
            }
        }

        let ability_lists: BTreeMap<String, Vec<String>> = pack
            .ability_categories
            .iter()
            .map(|(id, category)| (id.clone(), category.ability_list.clone()))
            .collect();
        let mut repeatable_abilities: Vec<String> = pack
            .abilities
            .iter()
            .filter(|(_, ability)| ability.stack == Some(true) || ability.multi == Some(true))
            .map(|(id, _)| id.clone())
            .collect();
        if pack
            .abilities
            .contains_key("rogue_special_ability_~_skill_mastery")
        {
            repeatable_abilities.push("rogue_special_ability_~_skill_mastery".into());
        }
        repeatable_abilities.sort();
        repeatable_abilities.dedup();
        let multi_ability_names: HashSet<String> = pack
            .abilities
            .values()
            .filter(|ability| ability.multi == Some(true))
            .map(|ability| ability.name.to_ascii_lowercase())
            .collect();
        let class_choices: BTreeMap<String, String> = pack
            .classes
            .iter()
            .filter_map(|(id, class)| {
                class
                    .subclass_choice
                    .as_ref()
                    .map(|choice| (id.clone(), choice.clone()))
            })
            .collect();

        Self {
            class_traits: Arc::new(class_traits),
            ability_traits: Arc::new(ability_traits),
            skill_types: Arc::new(skill_types),
            normalized_keys,
            normalized_names,
            internal_race_selectors,
            flaw_entities,
            by_key,
            by_name,
            mod_name_entities,
            declared_variables,
            grant_by_type_candidates,
            prohibited_costs,
            pending_rule_entities,
            weapon_prof_by_type,
            trait_bearing_entities,
            dr_bearing_entities,
            ability_lists,
            repeatable_abilities,
            multi_ability_names,
            class_choices,
            class_magic_by_name,
            class_entities,
            class_level_entities,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypedBonus {
    pub target: String,
    pub value: i32,
    pub bonus_type: Option<String>,
    pub stack_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingFormula {
    target: String,
    expression: String,
    bonus_type: Option<String>,
    stack_key: Option<String>,
    source_key: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EffectState {
    pub variables: BTreeMap<String, i32>,
    /// Failed active definitions are unknown, distinct from absent raw variables.
    pub unresolved_variables: BTreeSet<String>,
    pub unresolved_derived: BTreeSet<String>,
    /// Ability modifiers (`STR`..`CHA`) available to PCGen formulas.
    pub ability_modifiers: BTreeMap<String, i32>,
    pub external_modifiers: BTreeMap<String, i32>,
    /// Typed numeric bonuses.  Kept separate from `external_modifiers` so
    /// target-specific stacking (AC, saves, attack, skills) can be applied
    /// with bonus type / stack key semantics.
    pub typed_bonuses: Vec<TypedBonus>,
    pub granted_entity_indices: BTreeSet<usize>,
    pub active_abilities: BTreeSet<String>,
    pub choices: BTreeMap<String, String>,
    /// The chosen deity's alignment, for `PREDEITYALIGN` (PCGen).
    pub deity_alignment: Option<String>,
    /// Choice values bound to the entity that owned the `CHOOSE`.
    pub choice_bindings: BTreeMap<String, Vec<String>>,
    pub unresolved_choices: Vec<String>,
    pub diagnostics: Vec<String>,
    pub applied_effects: usize,
    pub structural_effects_skipped: usize,
    /// Base creature size (from the draft's race), used by size predicates.
    pub size: String,
    /// Number of legs, when known; defaults to biped (2).
    pub legs: u32,
    /// Race type tags (lower-cased), for `PRERACETYPE` predicates.
    pub race_types: Vec<String>,
    /// The race's `RACETYPE:` and `RACESUBTYPE:` values, for `PRERACE`.
    pub race_creature_type: Option<String>,
    pub race_subtypes: Vec<String>,
    /// Skill type tag (lowercased) to the skills carrying it, for
    /// `PRESKILL:1,TYPE.Perform=5`.  `predicate_holds` has no pack, so the map
    /// is built once here.
    pub skill_types: Arc<BTreeMap<String, Vec<String>>>,
    /// Skills that are class skills for this character (lowercased), for
    /// `PRECSKILL`.  Built from the character's classes, including any class
    /// skills an archetype or substitution level swaps in.
    pub class_skills: BTreeSet<String>,
    /// Spell descriptor (lowercased) to the levels of the draft's known spells
    /// that carry it, for `PRESPELLDESCRIPTOR`.
    ///
    /// `predicate_holds` has no pack, so each known spell's descriptors are
    /// resolved here once, from `pack.spells`.
    pub spell_descriptors: BTreeMap<String, Vec<u32>>,
    /// Sub-school (lowercased) to the levels of the draft's known spells that
    /// carry it, for `PRESPELLSCHOOLSUB`.  Same shape and same reason as
    /// [`Self::spell_descriptors`].
    pub spell_subschools: BTreeMap<String, Vec<u32>>,
    /// School of magic (lowercased) to the levels of the draft's known spells
    /// that belong to it, for `PRESPELLSCHOOL`.  Same shape and same reason as
    /// [`Self::spell_descriptors`].
    pub spell_schools: BTreeMap<String, Vec<u32>>,
    /// Possessed item name (normalised) to its `TYPE:` tags, for `PREITEM`.
    ///
    /// The types are resolved the way the rest of the engine resolves an equipment
    /// name — the display name first, then a customised item's base item, then the
    /// name as written — so a `+2 scale mail` still counts as armour.
    pub item_types: BTreeMap<String, Vec<String>>,
    /// The character's reach in feet, for `PREREACH`.
    ///
    /// `ReachFacet.getReach` reads the *race's* `REACH` — whose key default is 5 —
    /// then lets any template override it, and finally adds
    /// `BONUS:COMBAT|REACH`.  Abilities are deliberately not consulted: the facet
    /// does not read them, and the wild-shape rows that carry `REACH:` in the data
    /// are templates.
    /// `None` means the character has no reach of its own, which PCGen reads as
    /// the key's default of 5 feet rather than as zero.
    pub reach_feet: Option<i32>,
    /// The largest base attack bonus any single class contributes, for `PREUATT`.
    ///
    /// Distinct from `total_bab`, which sums the classes: a Fighter 4 / Wizard 4
    /// has 6 there and 4 here, which is what `PreUnarmedAttackTester` asks for
    /// despite its name.
    pub highest_class_bab: i32,
    /// The `FACT:SpellType` strings of the character's own classes, for
    /// `PRESPELLCAST:TYPE=`.
    ///
    /// A string set rather than the typed `spell_powers`, because
    /// `PCClass.getSpellType` returns the fact verbatim and the tester compares it
    /// as text.
    pub spell_types: BTreeSet<String>,
    /// Each item's wield category, keyed by the normalised item name, for
    /// `PREEQUIP*`'s `WIELDCATEGORY=` keys.
    pub item_wields: BTreeMap<String, String>,
    /// The character's own damage reduction by type (lower-cased), for `PREDR`.
    ///
    /// This is PCGen's *non-bonus* half: `BONUS:DR|<type>` arrives as an ordinary
    /// modifier on the target `DR.<type>` and is added at evaluation time, which
    /// is what `DamageReductionFacet.getDR` does.
    pub damage_reduction: BTreeMap<String, i32>,
    /// The character's objects per `OutputDB` location, by their `FACT` maps, for
    /// `PREFACT`.
    ///
    /// Only `abilities` and `race` are modelled — the two locations the data uses
    /// and the two the lowering accepts; see `Predicate::Fact`.
    pub location_facts: BTreeMap<String, Vec<BTreeMap<String, String>>>,
    /// The character's special abilities (`SA:`/`SAB:`), by key name, for
    /// `PRESA`.
    ///
    /// Collected from the initially-active entities before the effect loop, so a
    /// prerequisite anywhere in the pack sees the whole set rather than whichever
    /// entity happened to be processed first; entities granted during the loop add
    /// theirs as they are applied.
    pub special_abilities: BTreeSet<String>,
    /// The campaigns the pack was compiled from, for `PRECAMPAIGN`.
    ///
    /// `PRECAMPAIGN` asks about the *loaded sources*, not about the character, so
    /// this is a constant for a given pack — but `predicate_holds` has no pack, so
    /// it is carried here like the other precomputed facts.
    pub campaigns: Vec<pcgen_core::CampaignSource>,
    /// Ability key (normalised) to its name, category and `TYPE:` tags, for
    /// `PREABILITY`.  Built once because `predicate_holds` has no pack.
    pub ability_traits: Arc<BTreeMap<String, AbilityTraits>>,
    /// Class id to what `PRECLASS` needs to know about it, built for the same
    /// reason.
    pub class_traits: Arc<BTreeMap<String, ClassTraits>>,
    /// Vision entries from the race and the active templates (`VISION`), as
    /// written, e.g. `Darkvision (DarkvisionRange)`.
    pub vision: Vec<String>,
    /// Spell resistance from the race and the active templates, the highest
    /// winning.
    pub spell_resistance: Option<i32>,
    /// The character's home region, as `PREREGION` tests it: the active
    /// templates' `REGION`, followed by ` (SUBREGION)` when one is set.  PCGen's
    /// `Region.NONE` (`"None"`) stands in when no template declares a region.
    pub region: String,
    /// Total character class levels, excluding Monster (Racial) HD.
    pub character_class_levels: u32,
    /// Stable total BAB used by `PRETOTALAB` during predicate evaluation.
    pub total_bab: i32,
    /// Class progression base saves used by `PRECHECKBASE`.
    pub base_saves: BTreeMap<SaveKind, i32>,
    /// Base saves plus the save's ability modifier, used by `PRECHECK`.
    ///
    /// PCGen's `getTotalCheck` is `getBaseCheck + getTotalBonusTo("SAVE", kind)`,
    /// and the ability modifier reaches the save through a `BONUS:SAVE|Fortitude|CON`
    /// on the save's own definition (`rsrd__saves.lst`).  Bonuses applied by
    /// effects are deliberately excluded, exactly as `total_bab` excludes them:
    /// this value has to be answerable before the effect loop runs.
    pub total_saves: BTreeMap<SaveKind, i32>,
    /// Spell power types the character can cast (stage-A derived).
    pub spell_powers: BTreeSet<SpellPowerType>,
    /// Highest spell level with a slot per power type.
    pub max_spell_level: BTreeMap<SpellPowerType, u32>,
    /// Total spell slots keyed by `(power, spell level)`.
    /// Spell slots by (spell type text, level), for `PRESPELLTYPE`.
    ///
    /// Keyed by the class's `FACT:SpellType` text rather than the typed power,
    /// because `countSpellCastTypeLevel` matches that text — and because a class
    /// may carry one this codebase has no [`SpellPowerType`] for.
    pub spell_slots_by_type: BTreeMap<(String, u32), u32>,
    /// Character has a class that casts from a spellbook.
    pub has_spellbook: bool,
    /// Casting mode per class id.
    pub class_casting: BTreeMap<String, CastingType>,
    /// Inherent (race) plus applied (draft) templates, lower-cased.
    pub templates: BTreeSet<String>,
    /// Number of hands.
    pub hands: u32,
    /// Movement modes in feet (lower-cased mode -> rate).
    pub movement: BTreeMap<String, u32>,
    /// Equipped item names, type tags and wielding categories (lower-cased).
    pub equipment_values: BTreeSet<String>,
    /// Items in the two-weapons location (`PREEQUIPTWOWEAPON`), which the `.pcg`'s
    /// `Two Weapons` and `Double Weapon` equip slots assign.
    pub equipped_two_hands: BTreeSet<String>,
    /// Items occupying the primary hand (`PREEQUIPPRIMARY`).
    pub equipped_primary: BTreeSet<String>,
    /// Items occupying the secondary hand (`PREEQUIPSECONDARY`).
    pub equipped_secondary: BTreeSet<String>,
    /// Items equipped in both hands (`PREEQUIPBOTH`).
    pub equipped_both: BTreeSet<String>,
    /// Known weapon proficiencies (lower-cased), when derivable.
    pub weapon_proficiencies: BTreeSet<String>,
    /// Known languages (lower-cased).
    pub languages: BTreeSet<String>,
    /// Character domains (lower-cased).
    pub domains: BTreeSet<String>,
    /// Total Hit Dice for `PREHD`.
    pub hit_dice: u32,
}

impl VariableResolver for EffectState {
    fn resolve(&self, name: &str) -> Option<FormulaValue> {
        if let Some((category, kind)) = pcgen_core::formula_vocab::ability_count_selectors(name) {
            let count = self
                .active_abilities
                .iter()
                .filter(|key| {
                    self.ability_traits.get(&normalized(key)).is_some_and(|a| {
                        a.category.eq_ignore_ascii_case(&category)
                            && a.types.iter().any(|t| t.eq_ignore_ascii_case(&kind))
                    })
                })
                .count();
            return Some(FormulaValue::Int(count as i64));
        }
        self.variables
            .get(name)
            .copied()
            .or_else(|| {
                self.ability_modifiers
                    .get(&name.to_ascii_uppercase())
                    .copied()
            })
            .map(|value| FormulaValue::Int(value as i64))
    }
}

/// Apply all effects reachable from the draft.
fn unavailable_cleric_grant(
    draft: &CharacterDraft,
    source: Option<&pcgen_core::EntityId>,
    target: &pcgen_core::EntityId,
) -> bool {
    crate::native_overrides::grant_edge_retracted(draft, source, target)
}

fn unavailable_class_source(pack: &CompiledRulePack, draft: &CharacterDraft, key: &str) -> bool {
    crate::native_overrides::source_retracted(pack, draft, key)
}

/// Apply all effects reachable from the draft.
///
/// Standalone calls build a fresh `PackEffectIndex` from `pack` so in-place
/// mutations to an unowned `CompiledRulePack` can never observe stale cached
/// index data. Callers holding an [`crate::Engine`] should prefer
/// [`crate::Engine::apply_effects`] to reuse the engine's immutable index cache.
pub fn apply_effects(pack: &CompiledRulePack, draft: &CharacterDraft) -> EffectState {
    let pack_index = PackEffectIndex::build(pack);
    apply_effects_with_index(pack, draft, &pack_index)
}

pub(crate) fn apply_effects_with_index(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    pack_index: &PackEffectIndex,
) -> EffectState {
    if draft
        .equipment
        .iter()
        .any(|item| crate::druid_actions::equipment_is_melded(draft, item))
    {
        let mut available = draft.clone();
        available
            .equipment
            .retain(|item| !crate::druid_actions::equipment_is_melded(draft, item));
        available
            .equip_slots
            .retain(|item, _| !crate::druid_actions::equipment_is_melded(draft, item));
        return apply_effects_with_index(pack, &available, pack_index);
    }
    if draft.build_history.is_some() {
        return match draft.materialized() {
            Ok(d) => apply_effects_with_index(pack, &d, pack_index),
            Err(error) => EffectState {
                diagnostics: vec![error],
                ..Default::default()
            },
        };
    }
    // Retract only this class source before seeding identity and prerequisites.
    // Independent general/Scout Skill Focus acquisitions remain in the draft.
    if !draft.dragon_skill_focus.is_empty() && !crate::dragon_aura::compatible_totem(pack, draft) {
        let mut available = draft.clone();
        available.dragon_skill_focus.clear();
        return apply_effects_with_index(pack, &available, pack_index);
    }
    // Resolve base size from the draft's race so PREBASESIZE* predicates work.
    let base_size = pack
        .races
        .get(&draft.race_id)
        .map(|race| race.size.clone())
        .filter(|size| !size.trim().is_empty())
        .unwrap_or_else(|| "Medium".to_string());
    let race_types = pack
        .races
        .get(&draft.race_id)
        .map(|race| {
            race.type_tags
                .iter()
                .map(|tag| tag.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    let class_traits = pack_index.class_traits.clone();
    let ability_traits = pack_index.ability_traits.clone();
    let skill_types = pack_index.skill_types.clone();
    // `PRECSKILL` asks whether a skill is a *class skill*, which is a property of
    // the character's classes rather than of anything spent.  It has to be known
    // before the effect loop, like vision and the base saves.
    let class_skills = character_class_skills(pack, draft, &skill_types, Some(pack_index));
    // `PRESPELLDESCRIPTOR` counts the character's known spells per descriptor, so
    // each draft spell has to be joined to its `DESCRIPTOR:` list here.
    let mut spell_descriptors: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut spell_subschools: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    let mut spell_schools: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for spell in &draft.spells {
        let Some(definition) = find_spell(pack, &spell.name) else {
            continue;
        };
        for descriptor in &definition.descriptors {
            spell_descriptors
                .entry(descriptor.to_ascii_lowercase())
                .or_default()
                .push(spell.level);
        }
        if let Some(subschool) = definition.subschool.as_deref() {
            spell_subschools
                .entry(subschool.to_ascii_lowercase())
                .or_default()
                .push(spell.level);
        }
        if !definition.school.trim().is_empty() {
            spell_schools
                .entry(definition.school.to_ascii_lowercase())
                .or_default()
                .push(spell.level);
        }
    }
    let race = pack.races.get(&draft.race_id);
    let mut templates: BTreeSet<String> = race
        .map(|race| race.templates.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|name| name.to_ascii_lowercase())
        .collect();
    templates.extend(draft.templates.iter().map(|name| name.to_ascii_lowercase()));

    let find_template = |name: &str| {
        pack.templates.get(name).or_else(|| {
            pack.templates
                .values()
                .find(|template| template.id.eq_ignore_ascii_case(name))
        })
    };

    let mut race_creature_type = if draft.class_play.divine.necromancy.lich {
        Some("undead".into())
    } else {
        race.and_then(|race| race.traits.race_type.clone())
            .map(|kind| kind.to_ascii_lowercase())
    };
    let mut race_subtypes: Vec<String> = race
        .map(|race| {
            race.traits
                .subtypes
                .iter()
                .map(|kind| kind.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    if !draft.class_play.divine.necromancy.lich {
        for name in race
            .map(|race| race.templates.as_slice())
            .unwrap_or_default()
            .iter()
            .chain(draft.templates.iter())
        {
            if let Some(template) = find_template(name) {
                if let Some(kind) = template
                    .type_override
                    .as_deref()
                    .or(template.traits.race_type.as_deref())
                {
                    race_creature_type = Some(kind.to_ascii_lowercase());
                }
                for sub in &template.traits.subtypes {
                    let sub_lower = sub.to_ascii_lowercase();
                    if !race_subtypes.contains(&sub_lower) {
                        race_subtypes.push(sub_lower);
                    }
                }
            }
        }
    }
    let class_levels = character_class_levels(pack, draft);
    // `PRESPELLCAST:TYPE=` asks about the character's own classes' `SpellType`
    // facts, so it cannot be answered from `class_traits`, which holds every class
    // in the pack.
    let spell_types: BTreeSet<String> = crate::engine::effective_class_levels(pack, draft)
        .iter()
        .filter_map(|entry| {
            pack.classes
                .get(&entry.class_id)
                .or_else(|| {
                    pack.classes
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(&entry.class_id))
                        .map(|(_, class)| class)
                })
                .map(|class| class.spell_type.clone())
        })
        // `getSpellType` answers `None` when the class declares no spell type,
        // which is what `PRESPELLCAST:TYPE=None` asks about.
        .map(|spell_type| {
            if spell_type.is_empty() {
                "None".to_string()
            } else {
                spell_type
            }
        })
        .collect();
    let initial = initial_entities(pack, pack_index, draft);

    let (
        spell_powers,
        mut max_spell_level,
        spell_slots_by_type,
        has_spellbook,
        class_casting,
        casting_errors,
    ) = derive_spellcasting_prereq(pack, draft);
    for (name, level) in crate::magic::psionic_levels(pack, draft) {
        let class = &pack.classes[&name];
        let psionic_meta = crate::magic::class_magic_with_index(pack, pack_index, &name)
            .and_then(|m| m.psionic.as_ref());
        let grade = if let Some(meta) = psionic_meta {
            if let Some(&max_lvl) = meta.max_power_level_by_level.get(&level.to_string()) {
                max_lvl
            } else {
                let effective = level.saturating_sub(meta.manifester_level_offset);
                let key = name.to_ascii_lowercase();
                match key.as_str() {
                    "psion" | "wilder" | "erudite" | "ardent" => ((level + 1) / 2).min(9),
                    "psychic warrior" | "lurk" => ((level + 2) / 3).min(6),
                    "divine mind" => pcgen_core::psionics::divine_mind_power_limits(level).2,
                    _ => ((effective + 1) / 2).min(9),
                }
            }
        } else {
            let key = name.to_ascii_lowercase();
            match key.as_str() {
                "psion" | "wilder" | "erudite" | "ardent" => ((level + 1) / 2).min(9),
                "psychic warrior" | "lurk" => ((level + 2) / 3).min(6),
                "divine mind" => pcgen_core::psionics::divine_mind_power_limits(level).2,
                _ => 0,
            }
        };
        let stat = psionic_meta
            .map(|m| m.ability.as_str())
            .filter(|s| !s.is_empty())
            .or(class.spellcasting_ability.as_deref())
            .unwrap_or("INT");
        let grade = grade.min(
            draft
                .stats
                .get(stat)
                .copied()
                .unwrap_or(10)
                .saturating_sub(10)
                .max(0) as u32,
        );
        let maximum = max_spell_level.entry(SpellPowerType::Psionic).or_insert(0);
        *maximum = (*maximum).max(grade);
    }

    // Vision and spell resistance come from the race *and* the templates
    // together.  `merge_creature_traits` does this in the engine layer, but it
    // runs after `apply_effects` and `predicate_holds` cannot reach it — so
    // `PREVISION` and `PRESRGTEQ` could not be answered at all.  Neither merge
    // needs a gate evaluated, so both can be done here, before the effect loop.
    let mut vision: Vec<String> = Vec::new();
    let mut absorb = |traits: &pcgen_core::CreatureTraits| {
        vision.extend(traits.vision.iter().cloned());
    };
    if let Some(race) = pack.races.get(&draft.race_id) {
        absorb(&race.traits);
    }
    // Region is template-only, unlike vision and spell resistance: PCGen's
    // `RegionFacet.getTemplateRegion` walks `PCTemplate` objects and a `REGION:`
    // on a race row is an unrecognized token there.  The third-party data does
    // put one on races, so honouring it from the race would invent a region the
    // reference does not have.  Templates are reduced keeping the last, with the
    // region and subregion tracked independently.
    let mut region: Option<String> = None;
    let mut subregion: Option<String> = None;
    for name in &templates {
        if let Some(template) = pack.templates.get(name).or_else(|| {
            pack.templates
                .values()
                .find(|t| t.id.eq_ignore_ascii_case(name))
        }) {
            absorb(&template.traits);
            if template.traits.region.is_some() {
                region = template.traits.region.clone();
            }
            if template.traits.subregion.is_some() {
                subregion = template.traits.subregion.clone();
            }
        }
    }
    // `LegsFacet.getLegs` starts from the race's `LEGS` — `IntegerKey.LEGS`
    // defaults to 2 — and then walks the character's templates in order, the last
    // one stating a value winning.  A character with no race has none at all.
    let mut legs = race.map(|race| race.traits.legs.unwrap_or(2)).unwrap_or(0);
    for name in race
        .map(|race| race.templates.as_slice())
        .unwrap_or_default()
        .iter()
        .chain(draft.templates.iter())
    {
        if let Some(value) = find_template(name).and_then(|template| template.traits.legs) {
            legs = value;
        }
    }
    let hands = race.map(|race| race.hands).unwrap_or(2);
    let movement = crate::druid_actions::shape_movement(draft)
        .unwrap_or_else(|| race.map(|race| race.movement.clone()).unwrap_or_default());
    let mut equipment_values = BTreeSet::new();
    let mut equipped_primary = BTreeSet::new();
    let mut equipped_secondary = BTreeSet::new();
    let mut equipped_both = BTreeSet::new();
    // `PreEquipTwoWeaponTester` asks about `EquipmentLocation.EQUIPPED_TWO_HANDS`,
    // which comes from the character's equip *slots* rather than from the items'
    // `WIELD` tags — that is what the `.pcg`'s `EQUIPSET:` rows are for.
    let equipped_two_hands: BTreeSet<String> = draft
        .equip_slots
        .iter()
        .filter(|(_, location)| location.as_str() == "two_hands")
        .map(|(item, _)| normalized(item))
        .collect();
    for item in &draft.equipment {
        let normalized_item = normalized(item);
        equipment_values.insert(normalized_item.clone());
        for (id, definition) in &pack.equipment {
            if normalized(id) == normalized_item || normalized(&definition.name) == normalized_item
            {
                equipment_values.extend(definition.type_tags.iter().map(|tag| normalized(tag)));
                if let Some(wield) = &definition.wield {
                    equipment_values.insert(normalized(wield));
                }
                if definition.slot == pcgen_core::equipment::EquipSlot::Weapon
                    || definition.slot == pcgen_core::equipment::EquipSlot::Shield
                {
                    match definition
                        .wield
                        .as_deref()
                        .map(|wield| wield.to_ascii_lowercase())
                        .as_deref()
                    {
                        Some("twohanded") | Some("two-handed") | Some("both") => {
                            equipped_both.insert(normalized_item.clone());
                        }
                        Some("offhand") | Some("off-hand") | Some("secondary") => {
                            equipped_secondary.insert(normalized_item.clone());
                        }
                        _ => {
                            equipped_primary.insert(normalized_item.clone());
                        }
                    }
                }
            }
        }
    }
    // `PREITEM` matches possessed items by name and by type.  The name test reads
    // the draft's own list; the type test needs the definition, resolved the way
    // `Engine::resolve_equipment` does.
    let mut item_types: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut item_wields: BTreeMap<String, String> = BTreeMap::new();
    for item in &draft.equipment {
        let customised = draft
            .equipment_base_items
            .get(&item.to_ascii_lowercase())
            .cloned();
        let display = draft
            .equipment_display_names
            .get(&item.to_ascii_lowercase())
            .cloned();
        let lookup = normalized(
            display
                .as_deref()
                .or(customised.as_deref())
                .unwrap_or(item.as_str())
                .trim(),
        );
        for (id, definition) in &pack.equipment {
            if normalized(id) == lookup || normalized(&definition.name) == lookup {
                item_types.insert(normalized(item), definition.type_tags.clone());
                if let Some(wield) = &definition.wield {
                    item_wields.insert(normalized(item), normalized(wield));
                }
            }
        }
    }
    let mut weapon_proficiencies: BTreeSet<String> = draft
        .abilities
        .iter()
        .map(|(_, key)| normalized(key))
        .collect();
    for class in crate::engine::effective_class_levels(pack, draft) {
        if let Some(magic) = crate::magic::class_magic_with_index(pack, pack_index, &class.class_id)
        {
            for grant in magic
                .proficiencies
                .iter()
                .filter(|g| g.level <= class.level)
            {
                for group in &grant.weapon_groups {
                    seed_weapon_bonus(
                        pack_index,
                        &mut weapon_proficiencies,
                        &format!("TYPE.{group}"),
                    );
                }
                for weapon in &grant.weapons {
                    seed_weapon_bonus(pack_index, &mut weapon_proficiencies, weapon);
                }
            }
        }
    }
    if let Some(record) =
        crate::cleric_war::active_grant(draft).filter(|record| record.martial_feat.is_some())
    {
        seed_weapon_bonus(pack_index, &mut weapon_proficiencies, &record.weapon);
    }
    let favored_soul_weapon = crate::favored_soul::favored_weapon(pack, draft);
    if let Ok(Some(weapon)) = &favored_soul_weapon {
        seed_weapon_bonus(pack_index, &mut weapon_proficiencies, weapon);
    }
    let mut languages: BTreeSet<String> = BTreeSet::new();
    for (slot, selection) in &draft.creation_bonus_languages {
        if *slot > 0 && *slot <= selection.capacity && !selection.language.trim().is_empty() {
            languages.insert(normalized(&selection.language));
        }
    }
    for &index in &initial {
        if let Some(entity) = pack.entities.get(index) {
            if crate::native_overrides::domain_entity_retracted(pack, draft, &entity.id) {
                continue;
            }
            for bonus in &entity.metadata.weapon_bonus {
                seed_weapon_bonus(pack_index, &mut weapon_proficiencies, bonus);
            }
            for (from, to) in &entity.metadata.changed_proficiencies {
                weapon_proficiencies.insert(normalized(from));
                weapon_proficiencies.insert(normalized(to));
            }
            for language in &entity.metadata.language_bonus {
                languages.insert(normalized(language));
            }
        }
    }
    let mut domains = BTreeSet::new();
    if draft.level_in_class("Cleric") == 0 || crate::cleric_faith::active(draft) {
        domains.extend(draft.domains.iter().map(|domain| normalized(domain)));
    }
    for frame in &draft.advancement {
        for lane in &frame.lanes {
            if lane.class_id.eq_ignore_ascii_case("Cleric") && !crate::cleric_faith::active(draft) {
                continue;
            }
            domains.extend(lane.domains.iter().map(|domain| normalized(domain)));
        }
    }
    let mut ability_modifiers = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let has_fs_deity = draft.deity.is_some()
        || draft.advancement.iter().any(|frame| {
            frame.lanes.iter().any(|lane| {
                lane.class_id.eq_ignore_ascii_case("Favored Soul") && lane.deity.is_some()
            })
        });
    if has_fs_deity {
        if let Err(error) = favored_soul_weapon {
            diagnostics.push(error);
        }
    }
    let mut unresolved_variables = BTreeSet::new();
    {
        let mut stats = crate::feature_resolution::encounter_stats(draft);
        if let Some(race) = pack.races.get(&draft.race_id) {
            for (stat, adjustment) in &race.ability_adjustments {
                if crate::druid_actions::replaces_physical(draft, stat) {
                    continue;
                }
                *stats.entry(stat.clone()).or_insert(10) += adjustment;
            }
        }
        for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            let score = stats.get(stat).copied().unwrap_or(10);
            match crate::derived::report(
                crate::engine::stat_modifier_for_pack(pack, stat, score),
                &mut diagnostics,
            ) {
                Some(value) => {
                    ability_modifiers.insert(stat.to_string(), value);
                }
                None => {
                    unresolved_variables.insert(stat.to_string());
                }
            }
        }
    }
    let mut state = EffectState {
        diagnostics,
        unresolved_variables,
        size: base_size,
        legs,
        race_types,
        race_creature_type,
        race_subtypes,
        skill_types,
        class_skills,
        spell_descriptors,
        spell_subschools,
        spell_schools,
        campaigns: pack.header.campaigns.clone(),
        ability_traits,
        class_traits,
        vision,
        region: match (region.as_deref(), subregion.as_deref()) {
            (Some(region), Some(subregion)) => format!("{region} ({subregion})"),
            (Some(region), None) => region.to_string(),
            // PCGen's `Region.NONE`, which is what `getFullRegion` returns when
            // no template sets one.
            (None, None) => "None".to_string(),
            (None, Some(subregion)) => format!("None ({subregion})"),
        },
        character_class_levels: class_levels,
        ability_modifiers,
        spell_powers,
        max_spell_level,
        spell_slots_by_type,
        has_spellbook,
        class_casting,
        spell_types,
        templates,
        hands,
        movement,
        equipment_values,
        item_types,
        item_wields,
        equipped_primary,
        equipped_secondary,
        equipped_two_hands,
        equipped_both,
        weapon_proficiencies,
        languages,
        domains,
        deity_alignment: draft
            .deity
            .as_deref()
            .and_then(|deity| pack.deities.get(deity))
            .and_then(|definition| definition.alignment.clone()),
        hit_dice: draft.total_level()
            + if draft.class_levels().iter().any(|entry| {
                pack.classes
                    .get(&entry.class_id)
                    .is_some_and(|c| c.is_monster)
            }) {
                0
            } else {
                pack.races.get(&draft.race_id).map_or(0, |r| r.racial_hd)
            },
        ..EffectState::default()
    };
    state.diagnostics.extend(casting_errors);
    for class in crate::engine::effective_class_levels(pack, draft) {
        if let Some(m) = crate::magic::class_magic_with_index(pack, pack_index, &class.class_id) {
            for g in m.sudden_grants.iter().filter(|g| g.level <= class.level) {
                if let Some(feat) = pack
                    .entities
                    .iter()
                    .find(|e| e.name.eq_ignore_ascii_case(&g.feat))
                {
                    state.active_abilities.insert(feat.id.key.clone());
                }
            }
        }
    }

    // Selected abilities and granted abilities use the same identity set.
    if draft_has_ability_sources(draft) {
        for (idx, e) in pack.entities.iter().enumerate() {
            if e.category.is_ability_like()
                && ability_matches_draft(pack, draft, e)
                && !unavailable_class_source(pack, draft, &e.id.key)
            {
                state.active_abilities.insert(e.id.key.clone());
                state.granted_entity_indices.insert(idx);
            }
        }
    }
    let flaws_count = if draft.abilities.is_empty() {
        0
    } else {
        pack_index
            .flaw_entities
            .iter()
            .filter(|&&idx| ability_matches_draft(pack, draft, &pack.entities[idx]))
            .count()
    };
    if flaws_count > 2 {
        state
            .diagnostics
            .push("At most two creation flaws are permitted".into());
    }
    // The runtime formula vocabulary.  PCGen's `CL` / `TL` / `classlevel(...)`
    // are translated at lowering time (see `pcgen_core::formula_vocab`), so the
    // engine only has to publish the values those names refer to.  Doing it
    // here also means `CL` is resolved from the *class* rather than guessed
    // from whichever record happened to carry the formula.
    // The core 3.5 skill synergy amount is a ruleset constant. Imported
    // references are normalized at the compiler boundary, not parsed here.
    if pack
        .header
        .game_mode
        .as_deref()
        .is_some_and(|mode| mode.eq_ignore_ascii_case("35e"))
    {
        state
            .variables
            .insert(pcgen_core::formula_vocab::SKILL_SYNERGY_BONUS.into(), 2);
    }
    state.variables.insert(
        pcgen_core::formula_vocab::CHARACTER_LEVEL.to_string(),
        draft.total_level() as i32,
    );
    state
        .variables
        .insert("TotalCharacterLevel".into(), draft.total_level() as i32);
    state.variables.insert(
        "CHA_MOD".into(),
        state.ability_modifiers.get("CHA").copied().unwrap_or(0),
    );
    state.variables.insert(
        "ExpandedKnowledgeSelections".into(),
        draft
            .abilities
            .iter()
            .filter(|(category, name)| {
                category.eq_ignore_ascii_case("FEAT")
                    && (name
                        .split_once(" (")
                        .map_or(name.as_str(), |(base, _)| base)
                        .eq_ignore_ascii_case("Expanded Knowledge")
                        || name.eq_ignore_ascii_case("expanded_knowledge"))
            })
            .count() as i32,
    );
    state.variables.insert(
        "FontOfInspirationSelections".into(),
        draft
            .abilities
            .iter()
            .filter(|(category, name)| {
                category.eq_ignore_ascii_case("FEAT")
                    && (name
                        .split_once(" (")
                        .map_or(name.as_str(), |(base, _)| base)
                        .eq_ignore_ascii_case("Font of Inspiration")
                        || name.eq_ignore_ascii_case("font_of_inspiration"))
            })
            .count() as i32,
    );
    state.variables.insert(
        pcgen_core::formula_vocab::HIT_DICE.to_string(),
        state.hit_dice as i32,
    );
    // Dragon #344 explicitly includes class precision-damage dice in ambush
    // prerequisites. This native quantity does not reuse imported formulas.
    state.variables.insert(
        "NativeAmbushPrecisionDice".into(),
        crate::ambush::native_precision_dice(draft) as i32,
    );
    let native_ninja_level = draft.level_in_class("Ninja").min(20);
    state.variables.insert(
        "NativeNinjaSuddenStrikeDice".into(),
        if native_ninja_level == 0 {
            0
        } else {
            (1 + (native_ninja_level - 1) / 2) as i32
        },
    );
    state.variables.insert(
        "NativeNinjaAcrobatics".into(),
        i32::from(native_ninja_level >= 6),
    );
    let scout_level = crate::scout::effective_skirmish_level(draft).min(20);
    let improved_skirmish = draft
        .abilities
        .iter()
        .any(|(_, feat)| feat.eq_ignore_ascii_case("Improved Skirmish"));
    state.variables.insert(
        "NativeScoutSkirmishDice".into(),
        if scout_level == 0 {
            0
        } else {
            (1 + (scout_level - 1) / 4
                + if improved_skirmish && scout_level >= 5 {
                    2
                } else {
                    0
                }) as i32
        },
    );
    state.variables.insert(
        "SwiftHunterFavoredEnemyLevel".into(),
        if draft
            .abilities
            .iter()
            .any(|(_, feat)| feat.eq_ignore_ascii_case("Swift Hunter"))
            && draft.level_in_class("Scout") >= 3
            && draft.level_in_class("Ranger") >= 1
        {
            (draft.level_in_class("Scout") + draft.level_in_class("Ranger")) as i32
        } else {
            draft.level_in_class("Ranger") as i32
        },
    );
    state.variables.insert(
        "DaringOutlawSneakAttackDice".into(),
        if draft
            .abilities
            .iter()
            .any(|(_, feat)| feat.eq_ignore_ascii_case("Daring Outlaw"))
            && draft.level_in_class("Rogue") >= 3
            && draft.level_in_class("Swashbuckler") >= 2
        {
            ((draft.level_in_class("Rogue") + draft.level_in_class("Swashbuckler") + 1) / 2) as i32
        } else {
            ((draft.level_in_class("Rogue") + 1) / 2) as i32
        },
    );
    for entry in crate::engine::effective_class_levels(pack, draft) {
        let lvl = entry.level as i32;
        state.variables.insert(
            pcgen_core::formula_vocab::class_level_variable(&entry.class_id),
            lvl,
        );
        // Also expose plain snake_case and apostrophe-free class-level aliases
        // used by authored RAW TOML formulas (e.g. `ClassLevel_frost_mage`,
        // `ClassLevel_psychic_warrior`, `ClassLevel_natures_20warrior`).
        let snake: String = entry
            .class_id
            .trim()
            .chars()
            .filter(|c| *c != '\'')
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        if !snake.is_empty() {
            state
                .variables
                .entry(format!("ClassLevel_{snake}"))
                .or_insert(lvl);
        }
        if entry.class_id.contains('\'') {
            state
                .variables
                .entry(pcgen_core::formula_vocab::class_level_variable(
                    &entry.class_id.replace('\'', ""),
                ))
                .or_insert(lvl);
        }
    }
    state
        .diagnostics
        .extend(crate::bab::bab_cycle_diagnostics(pack, &initial));
    // Conditions read the previous complete result; every round is rebuilt
    // from the same seed, so an invalidated gate retracts its effects. The
    // activation signature is finite: recurrence is a rule cycle, not a reason
    // to keep adding bonuses or impose an arbitrary iteration limit.
    crate::native_overrides::seed_skill_focus_bindings(pack, draft, &mut state.choice_bindings);
    let seed = state;
    let mut previous = seed.clone();
    let mut seen = BTreeSet::new();
    let mut last = None;
    loop {
        let (mut next, signature) =
            execute_effects(pack, pack_index, draft, &initial, seed.clone(), &previous);
        if last.as_ref() == Some(&signature) {
            return next;
        }
        if !seen.insert(signature.clone()) {
            next.diagnostics.push(
                "effect activation dependency cycle; conditional effects have no stable result"
                    .into(),
            );
            return next;
        }
        last = Some(signature);
        previous = next;
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Activation {
    entities: BTreeSet<usize>,
    effects: BTreeSet<(usize, usize)>,
    variants: BTreeSet<(String, usize)>,
    damage_reduction: BTreeMap<String, i32>,
    grants: BTreeSet<String>,
    choices: BTreeMap<String, String>,
    bindings: BTreeMap<String, Vec<String>>,
}

fn execute_effects(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
    initial: &[usize],
    mut state: EffectState,
    condition_state: &EffectState,
) -> (EffectState, Activation) {
    let mut applied = BTreeSet::new();
    let mut active: BTreeSet<usize> = BTreeSet::new();
    let mut queued: BTreeSet<usize> = BTreeSet::new();
    let mut processed_variant_effects: BTreeSet<(String, usize)> = BTreeSet::new();

    // Formula consumers such as PowerAttackMax use the same stable BAB as
    // prerequisite predicates. Each fixed-point round reads the prior result.
    state
        .variables
        .insert("BAB".into(), condition_state.total_bab);

    let mut variables = crate::variables::VariableProgram::default();

    // The same reasoning applies to `PREFACT`: it counts objects in an
    // `OutputDB` location, so the locations are filled before the loop rather
    // than as entities are reached.
    let mut location_facts: BTreeMap<String, Vec<BTreeMap<String, String>>> = BTreeMap::new();
    for index in initial {
        let Some(entity) = pack.entities.get(*index) else {
            continue;
        };
        if entity.facts.is_empty() {
            continue;
        }
        if let Some(location) = fact_location(&entity.category) {
            location_facts
                .entry(location.to_string())
                .or_default()
                .push(entity.facts.clone());
        }
    }
    state.location_facts = location_facts;

    // `PREDR` reads the same kind of pre-loop snapshot: the character's own DR,
    // with each entry's own gate evaluated.
    let mut damage_reduction: BTreeMap<String, i32> = BTreeMap::new();
    for &index in &pack_index.dr_bearing_entities {
        let entity = &pack.entities[index];
        if !initial.contains(&index) && !condition_state.active_abilities.contains(&entity.id.key) {
            continue;
        }
        for entry in &entity.traits.damage_reduction {
            if !predicate_holds(entry.condition.as_ref(), draft, condition_state) {
                continue;
            }
            let Some((amount, kind)) = split_damage_reduction(&entry.value, condition_state) else {
                continue;
            };
            // Several `DR:` rows can name the same type; PCGen keeps one value per
            // type and the import already collapses them the same way.
            let slot = damage_reduction.entry(kind).or_insert(amount);
            *slot = (*slot).max(amount);
        }
    }
    state.damage_reduction = damage_reduction;

    // `ReachFacet.getReach`, in the same pre-loop pass: the race's `REACH` (the
    // key's default is 5) with templates overriding it.  `BONUS:COMBAT|REACH` is
    // added at evaluation time, where it is order-independent.
    let mut reach_feet = None;
    for index in initial {
        let Some(entity) = pack.entities.get(*index) else {
            continue;
        };
        // The race sets the base — `None` here means the key's default — and a
        // template overrides it only when it carries a `REACH` of its own.
        if entity.category == pcgen_core::EntityCategory::Race
            || (entity.category == pcgen_core::EntityCategory::Template
                && entity.traits.reach_feet.is_some())
        {
            reach_feet = entity.traits.reach_feet;
        }
    }
    state.reach_feet = reach_feet;

    for index in initial {
        queued.insert(*index);
    }

    let mut pending_formulas: Vec<PendingFormula> = Vec::new();

    // Fixed-point closure over granted entities and variant effects.
    loop {
        let current: Vec<usize> = queued.iter().copied().collect();
        queued.clear();
        let mut changed = false;
        for index in current {
            if !active.insert(index) {
                continue;
            }
            let Some(entity) = pack.entities.get(index) else {
                continue;
            };
            if unavailable_class_source(pack, draft, &entity.id.key) {
                continue;
            }
            for (effect_index, effect) in entity.effects.iter().enumerate() {
                if !effect_condition_holds(effect, draft, condition_state, &mut state) {
                    continue;
                }
                applied.insert((index, effect_index));
                state.applied_effects += 1;
                apply_action(
                    effect,
                    entity.category.clone(),
                    Some(&entity.id),
                    pack,
                    pack_index,
                    draft,
                    &mut state,
                    condition_state,
                    &mut variables,
                    &mut pending_formulas,
                    &mut active,
                    &mut queued,
                    &mut changed,
                );
            }
        }

        for frame in &draft.advancement {
            for lane in &frame.lanes {
                let mut variant_ids: Vec<&str> = Vec::new();
                if let Some(id) = lane.archetype.as_deref() {
                    variant_ids.push(id);
                }
                if let Some(id) = lane.substitution_level.as_deref() {
                    if !variant_ids
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(id))
                    {
                        variant_ids.push(id);
                    }
                }
                for variant_id in variant_ids {
                    let Some(variant) = pack.variants.get(variant_id).or_else(|| {
                        pack.variants
                            .iter()
                            .find(|(key, _)| key.eq_ignore_ascii_case(variant_id))
                            .map(|(_, variant)| variant)
                    }) else {
                        continue;
                    };
                    for (index, effect) in variant.effects.iter().enumerate() {
                        if processed_variant_effects.contains(&(variant.id.clone(), index)) {
                            continue;
                        }
                        if !effect_condition_holds(effect, draft, condition_state, &mut state) {
                            continue;
                        }
                        processed_variant_effects.insert((variant.id.clone(), index));
                        state.applied_effects += 1;
                        apply_action(
                            effect,
                            EntityCategory::Class,
                            None,
                            pack,
                            pack_index,
                            draft,
                            &mut state,
                            condition_state,
                            &mut variables,
                            &mut pending_formulas,
                            &mut active,
                            &mut queued,
                            &mut changed,
                        );
                    }
                }
            }
        }

        if !changed {
            break;
        }
    }

    variables.evaluate(&mut state);
    for index in &active {
        let entity = &pack.entities[*index];
        if let Some(raw) = &entity.traits.spell_resistance {
            let result = pcgen_formula::Formula::parse(raw)
                .and_then(|formula| formula.eval_i32(&state))
                .map_err(|error| {
                    crate::derived::context(error, &format!("creature `{}` SR", entity.id.key), raw)
                });
            match crate::derived::report(result, &mut state.diagnostics) {
                Some(value) => {
                    state.spell_resistance =
                        Some(state.spell_resistance.map_or(value, |old| old.max(value)))
                }
                None => {
                    state.unresolved_derived.insert("SR".into());
                }
            }
        }
    }

    for (key, result) in [
        (
            "BAB",
            crate::bab::derive_prereq_bab(pack, draft, initial, &state.variables),
        ),
        (
            "MAX_BAB",
            crate::bab::max_class_bab(pack, draft, &state.variables),
        ),
    ] {
        match crate::derived::report(result, &mut state.diagnostics) {
            Some(value) if key == "BAB" => state.total_bab = value,
            Some(value) => state.highest_class_bab = value,
            None => {
                state.unresolved_derived.insert(key.into());
            }
        }
    }
    match crate::derived::report(
        crate::bab::derive_base_saves(pack, draft, &state.variables),
        &mut state.diagnostics,
    ) {
        Some(saves) => {
            state.base_saves = saves;
            state.total_saves = state
                .base_saves
                .iter()
                .map(|(kind, value)| {
                    (
                        *kind,
                        value
                            + crate::engine::save_ability_modifier(&state.ability_modifiers, *kind),
                    )
                })
                .collect();
        }
        None => {
            state.unresolved_derived.insert("SAVES".into());
        }
    }

    for pending in pending_formulas {
        let normalized = bind_choices(&pending.expression, &state, pending.source_key.as_deref());
        match pcgen_formula::Formula::parse(&normalized)
            .and_then(|formula| formula.eval_i32(&state))
        {
            Ok(value) => {
                let targets =
                    if pending.target.contains("%LIST") || pending.target.contains("%CHOICE") {
                        pending
                            .source_key
                            .as_ref()
                            .and_then(|key| state.choice_bindings.get(key))
                            .map(|choices| {
                                choices
                                    .iter()
                                    .map(|choice| {
                                        pending
                                            .target
                                            .replace("%LIST%", choice)
                                            .replace("%LIST", choice)
                                            .replace("%CHOICE%", choice)
                                            .replace("%CHOICE", choice)
                                    })
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default()
                    } else {
                        vec![pending.target.clone()]
                    };
                if targets.is_empty() {
                    state.diagnostics.push(format!(
                        "Unresolved bonus target choice: {}",
                        pending.target
                    ));
                }
                for target in targets {
                    let resolved = PendingFormula {
                        target,
                        ..pending.clone()
                    };
                    add_formula_target(&mut state, &resolved, value);
                }
            }
            Err(error) => state.diagnostics.push(format!(
                "unresolved formula `{}` for target `{}`: {}",
                pending.expression, pending.target, error.message
            )),
        }
    }
    let signature = Activation {
        entities: active,
        effects: applied,
        variants: processed_variant_effects,
        damage_reduction: state.damage_reduction.clone(),
        grants: state.active_abilities.clone(),
        choices: state.choices.clone(),
        bindings: state.choice_bindings.clone(),
    };
    (state, signature)
}

#[allow(clippy::too_many_arguments)]
fn apply_action(
    effect: &pcgen_core::Effect,
    source_category: EntityCategory,
    source_entity: Option<&pcgen_core::EntityId>,
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
    state: &mut EffectState,
    condition_state: &EffectState,
    variables: &mut crate::variables::VariableProgram,
    pending_formulas: &mut Vec<PendingFormula>,
    active: &mut BTreeSet<usize>,
    queued: &mut BTreeSet<usize>,
    changed: &mut bool,
) {
    if source_entity.is_some_and(|source| unavailable_class_source(pack, draft, &source.key)) {
        return;
    }
    if source_entity
        .is_some_and(|source| crate::native_overrides::domain_entity_retracted(pack, draft, source))
    {
        return;
    }
    if crate::native_overrides::action_suppressed(pack, draft, source_entity, &effect.action) {
        return;
    }
    match &effect.action {
        EffectAction::DefineVariable { name, expression } => {
            variables.define(
                name,
                expression.clone(),
                source_entity.map(|e| normalized(&e.key)),
            );
        }
        EffectAction::DeclareVariable { name, initial } => {
            variables.declare(name, initial.floor() as i32);
        }
        EffectAction::SetVariable { name, value } => {
            variables.set(name, value.floor() as i32);
        }
        EffectAction::Modify { modifier } => {
            if modifier.operation == ModifierOperation::Add {
                if structural_effect_skipped(
                    source_category.clone(),
                    source_entity,
                    pack,
                    &modifier.target,
                ) {
                    state.structural_effects_skipped += 1;
                } else if modifier.target.to_ascii_uppercase().starts_with("DC.")
                    || modifier.target.contains("%LIST")
                    || modifier.target.contains("%CHOICE")
                {
                    pending_formulas.push(PendingFormula {
                        target: modifier.target.clone(),
                        expression: modifier.value.to_string(),
                        bonus_type: modifier.bonus_type.clone(),
                        stack_key: modifier.stack_key.clone(),
                        source_key: source_entity.map(|entity| normalized(&entity.key)),
                    });
                } else if is_typed_bonus_target(&modifier.target) {
                    state.typed_bonuses.push(TypedBonus {
                        target: modifier.target.clone(),
                        value: modifier.value.floor() as i32,
                        bonus_type: modifier.bonus_type.clone(),
                        stack_key: modifier.stack_key.clone(),
                    });
                } else {
                    add_target(state, &modifier.target, modifier.value.floor() as i32);
                }
            }
        }
        EffectAction::ModifyVariable {
            names,
            expression,
            bonus_type,
            stack_key,
            ..
        } => {
            for name in names {
                if crate::native_overrides::variable_target_suppressed(
                    pack,
                    draft,
                    source_entity,
                    name,
                ) {
                    continue;
                }
                variables.bonus(
                    name,
                    expression.clone(),
                    source_entity.map(|e| normalized(&e.key)),
                    bonus_type.clone(),
                    stack_key.clone(),
                );
            }
        }
        EffectAction::ModifyFormula {
            target,
            expression,
            bonus_type,
            stack_key,
            ..
        } => {
            if structural_effect_skipped(source_category.clone(), source_entity, pack, target) {
                state.structural_effects_skipped += 1;
            } else {
                pending_formulas.push(PendingFormula {
                    target: target.clone(),
                    expression: expression.clone(),
                    bonus_type: bonus_type.clone(),
                    stack_key: stack_key.clone(),
                    source_key: source_entity.map(|entity| normalized(&entity.key)),
                });
            }
        }
        EffectAction::Grant {
            entity,
            ignore_prerequisites,
        } => {
            let source_key = source_entity.map(|entity| normalized(&entity.key));
            let resolved = EntityId {
                key: bind_choices(&entity.key, condition_state, source_key.as_deref()),
                ..entity.clone()
            };
            if resolved.key.contains("%CHOICE%")
                || resolved.key.contains("%choice%")
                || resolved.key.contains("%LIST%")
                || resolved.key.contains("%list%")
            {
                state
                    .diagnostics
                    .push(format!("unresolved grant choice `{}`", resolved.key));
                return;
            }
            if unavailable_cleric_grant(draft, source_entity, &resolved) {
                return;
            }
            if unavailable_class_source(pack, draft, &resolved.key) {
                return;
            }
            if resolved.entity_type.eq_ignore_ascii_case("weaponprof") {
                seed_weapon_bonus(pack_index, &mut state.weapon_proficiencies, &resolved.key);
            } else if resolved.entity_type.eq_ignore_ascii_case("lang")
                || resolved.entity_type.eq_ignore_ascii_case("language")
            {
                state.languages.insert(normalized(&resolved.key));
            }
            if let Some(target) = find_entity(pack, pack_index, &resolved) {
                if !ignore_prerequisites
                    && !grant_allowed(&pack.entities[target], draft, condition_state)
                {
                    state.diagnostics.push(format!(
                        "grant `{}` failed embedded prerequisites",
                        resolved.key
                    ));
                    return;
                }
                if !active.contains(&target) && queued.insert(target) {
                    *changed = true;
                }
                state.granted_entity_indices.insert(target);
                state.active_abilities.insert(resolved.key.clone());
            } else {
                state.active_abilities.insert(resolved.key.clone());
            }
        }
        EffectAction::GrantByType { category, type_tag } => {
            if !type_tag.is_empty() {
                let key = (category.to_ascii_lowercase(), type_tag.to_ascii_lowercase());
                if let Some(indices) = pack_index.grant_by_type_candidates.get(&key) {
                    for &index in indices {
                        let candidate = &pack.entities[index];
                        if unavailable_cleric_grant(draft, source_entity, &candidate.id) {
                            continue;
                        }
                        if unavailable_class_source(pack, draft, &candidate.id.key) {
                            continue;
                        }
                        if grant_allowed(candidate, draft, condition_state) {
                            if !active.contains(&index) && queued.insert(index) {
                                *changed = true;
                            }
                            state.granted_entity_indices.insert(index);
                            state.active_abilities.insert(candidate.id.key.clone());
                        }
                    }
                }
            }
        }
        EffectAction::GrantTag { tag } => {
            state.active_abilities.insert(tag.clone());
            let mut parts = tag.split('|');
            let category = parts.next().unwrap_or_default();
            if category.eq_ignore_ascii_case("WEAPONPROF") {
                for value in parts {
                    seed_weapon_bonus(pack_index, &mut state.weapon_proficiencies, value);
                }
            } else if category.eq_ignore_ascii_case("LANG")
                || category.eq_ignore_ascii_case("LANGBONUS")
            {
                for value in parts {
                    state.languages.insert(normalized(value));
                }
            }
        }
        EffectAction::Choose { spec } => {
            apply_choose(spec, draft, state, source_entity, pack);
        }
        // Special abilities share the same activation pass as every effect.
        EffectAction::GrantSpecialAbility { name } => {
            state.special_abilities.insert(name.clone());
        }
    }
}

fn apply_choose(
    spec: &str,
    draft: &CharacterDraft,
    state: &mut EffectState,
    source_entity: Option<&pcgen_core::EntityId>,
    pack: &CompiledRulePack,
) {
    if crate::native_overrides::apply_native_slot_choices(pack, draft, source_entity, |choice| {
        record_choice(state, spec, choice, source_entity);
    }) {
        return;
    }
    let spec = spec.trim();
    if let Some(choice) = draft.choices.get(spec).cloned().or_else(|| {
        draft
            .choices
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(spec))
            .map(|(_, value)| value.clone())
    }) {
        record_choice(state, spec, choice, source_entity);
        return;
    }
    if let Some(entity) = source_entity {
        let wanted = normalized(&entity.key);
        if let Some(choice) = draft.choices.iter().find_map(|(key, value)| {
            let candidate = normalized(key);
            (candidate == wanted
                || candidate == entity.key.to_ascii_lowercase()
                || candidate.ends_with(&format!("::{wanted}")))
            .then_some(value.clone())
        }) {
            record_choice(state, spec, choice, source_entity);
            return;
        }
    }
    if crate::native_overrides::additive_choice_satisfied(
        draft,
        source_entity,
        &state.choice_bindings,
    ) {
        return;
    }
    if spec.eq_ignore_ascii_case("NOCHOICE") {
        record_choice(state, spec, String::new(), source_entity);
        return;
    }
    if let Some(candidate) = resolve_dynamic_choice(spec, draft, pack) {
        record_choice(state, spec, candidate, source_entity);
        return;
    }
    if let Some(candidate) = concrete_choice_candidate(spec) {
        record_choice(state, spec, candidate, source_entity);
        return;
    }
    state.unresolved_choices.push(spec.to_string());
    state
        .diagnostics
        .push(format!("unresolved choice `{spec}`"));
}

fn record_choice(
    state: &mut EffectState,
    spec: &str,
    choice: String,
    source_entity: Option<&pcgen_core::EntityId>,
) {
    state.choices.insert(spec.to_string(), choice.clone());
    if let Some(entity) = source_entity {
        let key = normalized(&entity.key);
        let single_weapon_benefit = key == "weapon_focus" || key == "martial_weapon_proficiency";
        let bindings = state.choice_bindings.entry(key).or_default();
        if !single_weapon_benefit
            || !bindings
                .iter()
                .any(|known| known.trim().eq_ignore_ascii_case(choice.trim()))
        {
            bindings.push(choice);
        }
    }
}

fn resolve_dynamic_choice(
    spec: &str,
    draft: &CharacterDraft,
    pack: &CompiledRulePack,
) -> Option<String> {
    let upper = spec.trim().to_ascii_uppercase();
    if !upper.starts_with("CLASS|") {
        return None;
    }
    let filters: Vec<String> = spec
        .split('|')
        .skip(1)
        .flat_map(|part| part.split(','))
        .map(|part| part.trim().to_ascii_uppercase())
        .filter(|part| !part.is_empty())
        .collect();
    let all_classes = filters.iter().any(|filter| filter == "ALL");
    let mut candidates: Vec<String> = if all_classes {
        pack.classes
            .values()
            .map(|class| class.id.clone())
            .collect()
    } else {
        draft
            .class_levels()
            .iter()
            .map(|entry| entry.class_id.clone())
            .chain(
                draft
                    .advancement
                    .iter()
                    .flat_map(|frame| frame.lanes.iter().map(|lane| lane.class_id.clone())),
            )
            .collect()
    };
    candidates.sort();
    candidates.dedup();
    candidates.retain(|class_id| {
        let Some(class) = pack.classes.get(class_id) else {
            return false;
        };
        filters.iter().all(|filter| match filter.as_str() {
            "ALL" | "PC" | "ANY" => true,
            "SPELLCASTER" => class.spellcasting_ability.is_some(),
            "SPELLCASTER.ARCANE" | "SPELLTYPE=ARCANE" => {
                matches!(class.spell_power, pcgen_core::SpellPowerType::Arcane)
            }
            "SPELLCASTER.DIVINE" | "SPELLTYPE=DIVINE" => {
                matches!(class.spell_power, pcgen_core::SpellPowerType::Divine)
            }
            "SPELLCASTER.PSIONIC" | "SPELLTYPE=PSIONIC" => {
                matches!(class.spell_power, pcgen_core::SpellPowerType::Psionic)
            }
            "TYPE=BASE" | "TYPE.BASE" => !class.is_prestige,
            "TYPE=PRESTIGE" | "TYPE.PRESTIGE" => class.is_prestige,
            "TYPE=MONSTER" | "TYPE.MONSTER" => class.is_monster,
            "TYPE=PSIONIC" | "TYPE.PSIONIC" => class.is_psionic,
            _ => true,
        })
    });
    if candidates.is_empty() {
        None
    } else {
        Some(candidates.join(","))
    }
}

fn concrete_choice_candidate(spec: &str) -> Option<String> {
    let tokens: Vec<&str> = spec
        .split('|')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.len() == 1 {
        let token = tokens[0];
        if token.eq_ignore_ascii_case("NOCHOICE") || ChoiceKind::is_keyword(token) {
            return None;
        }
        return Some(token.to_string());
    }
    for token in tokens.iter().skip(1) {
        let upper = token.to_ascii_uppercase();
        if ChoiceKind::is_keyword(token)
            || matches!(upper.as_str(), "LIST" | "%LIST" | "%CHOICE" | "SPELLCASTER")
            || upper.starts_with("TYPE=")
            || upper.starts_with("TYPE.")
            || upper.starts_with("PRE")
            || token.contains('[')
        {
            continue;
        }
        return Some((*token).to_string());
    }
    None
}

/// Internal ability-category `.MOD` records that select racial defaults.
///
/// PCGen expresses racial traits as `CATEGORY=Internal|Select Racial Traits`
/// records whose grants are gated by `PRERACE`.  Activate those selector
/// records automatically; the normal grant closure then pulls in the
/// race-specific default ability, whose own grants stay gated by `PREABILITY`.
fn internal_race_selector(entity: &CompiledEntity) -> bool {
    // PCGen models racial defaults as ability-category records whose grants
    // are gated by PRERACE.  After `.MOD` merging the selector may live on the
    // base ability entity, so key/name prefixes are not reliable here.
    entity.effects.iter().any(|effect| {
        matches!(
            effect.action,
            EffectAction::Grant { .. } | EffectAction::GrantByType { .. }
        ) && effect
            .condition
            .as_ref()
            .is_some_and(contains_race_predicate)
    })
}

fn contains_race_predicate(predicate: &Predicate) -> bool {
    match predicate {
        Predicate::HasEntity { entity } => entity.entity_type.eq_ignore_ascii_case("race"),
        // `PRERACE` now lowers to this. Missing it here made
        // `internal_race_selector` return false, so the racial-defaults entity
        // was never activated and a Gnome lost every racial trait — the gate
        // was correct but nothing ever reached it.
        Predicate::RaceMatches { .. } => true,
        Predicate::All(items) | Predicate::Any(items) => items.iter().any(contains_race_predicate),
        Predicate::Not(item) => contains_race_predicate(item),
        Predicate::AtLeast { items, .. } => items.iter().any(contains_race_predicate),
        _ => false,
    }
}

pub fn ability_matches_draft(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    entity: &CompiledEntity,
) -> bool {
    let is_feat = entity.category == pcgen_core::EntityCategory::Feat;
    let cleric_war = is_feat
        && crate::cleric_war::active_grant(draft).is_some_and(|record| {
            entity.id.key == record.focus_feat
                || record.martial_feat.as_ref() == Some(&entity.id.key)
        });
    let familiar_alertness = is_feat
        && entity.name.eq_ignore_ascii_case("Alertness")
        && crate::hexblade_familiar::alertness_active(&draft.class_play, "self");
    let knight_grant = is_feat
        && ((entity.name.eq_ignore_ascii_case("Mounted Combat")
            && draft.level_in_class("Knight") > 0
            && crate::bonus_feats::class_auto_bonus_feat_level(pack, "Knight", "Mounted Combat")
                .is_some_and(|lvl| draft.level_in_class("Knight") >= lvl))
            || (!draft.knight_bonus_feats.is_empty() && {
                let knight_slots = crate::bonus_feats::knight_bonus_feat_levels(pack);
                let knight_level = draft.level_in_class("Knight");
                draft.knight_bonus_feats.iter().any(|(level, choice)| {
                    knight_slots.contains(level)
                        && knight_level >= *level
                        && entity.name.eq_ignore_ascii_case(choice.feat.name())
                })
            }));
    let monk_grant = !draft.monk_bonus_feats.is_empty() && {
        let monk_level = draft.level_in_class("Monk");
        draft.monk_bonus_feats.iter().any(|(level, feat)| {
            monk_level >= *level
                && entity.name.eq_ignore_ascii_case(feat.name())
                && crate::bonus_feats::monk_bonus_feat_levels_for(pack, *feat).contains(level)
        })
    };
    let scout_grant = is_feat && !draft.scout_bonus_feats.is_empty() && {
        let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(pack);
        let scout_level = draft.level_in_class("Scout");
        draft.scout_bonus_feats.iter().any(|(level, choice)| {
            scout_slots.contains(level) && scout_level >= *level && entity.id.key == choice.feat_id
        })
    };
    let hexblade_grant = is_feat && !draft.hexblade_bonus_feats.is_empty() && {
        let hexblade_slots = crate::bonus_feats::hexblade_bonus_feat_levels(pack);
        let hexblade_level = draft.level_in_class("Hexblade");
        draft.hexblade_bonus_feats.iter().any(|(level, choice)| {
            hexblade_slots.contains(level)
                && hexblade_level >= *level
                && entity.id.key == choice.feat_id
        })
    };
    let dragon_focus = is_feat
        && !draft.dragon_skill_focus.is_empty()
        && entity.name.eq_ignore_ascii_case("Skill Focus")
        && {
            let dragon_slots = crate::bonus_feats::dragon_shaman_skill_focus_levels(pack);
            let dragon_level = draft.level_in_class("Dragon Shaman");
            draft
                .dragon_skill_focus
                .iter()
                .any(|(level, _)| dragon_slots.contains(level) && dragon_level >= *level)
        };
    let favored_soul_grant = is_feat
        && !draft.class_play.divine.favored_soul_weapon_feats.is_empty()
        && draft.class_play.divine.favored_soul_deitys_favor.is_none()
        && {
            let fs_level = draft.level_in_class("Favored Soul");
            draft
                .class_play
                .divine
                .favored_soul_weapon_feats
                .iter()
                .any(|(level, record)| {
                    fs_level >= *level
                        && entity.id.key == record.feat_id
                        && !record.weapon.trim().is_empty()
                        && !record.source.trim().is_empty()
                        && crate::bonus_feats::favored_soul_deity_weapon_feat_for_level(
                            pack, *level,
                        )
                        .is_some_and(|(expected, _)| entity.name.eq_ignore_ascii_case(expected))
                })
        };
    let favored_soul_alternative = is_feat
        && !draft
            .class_play
            .divine
            .favored_soul_alternative_feats
            .is_empty()
        && draft.class_play.divine.favored_soul_deitys_favor.is_none()
        && {
            let favored_soul_slots = crate::bonus_feats::favored_soul_deity_weapon_levels(pack);
            let fs_level = draft.level_in_class("Favored Soul");
            draft
                .class_play
                .divine
                .favored_soul_alternative_feats
                .iter()
                .any(|(level, record)| {
                    favored_soul_slots.contains(level)
                        && fs_level >= *level
                        && entity.id.key == record.acquisition.feat_id
                        && !record.weapon.trim().is_empty()
                        && !record.source.trim().is_empty()
                })
        };
    cleric_war
        || familiar_alertness
        || favored_soul_alternative
        || favored_soul_grant
        || knight_grant
        || monk_grant
        || scout_grant
        || hexblade_grant
        || dragon_focus
        || draft.abilities.iter().any(|(_, ability)| {
            ability.eq_ignore_ascii_case(&entity.id.key)
                || ability.eq_ignore_ascii_case(&entity.name)
        })
}

pub(crate) fn equipment_matches_draft(draft: &CharacterDraft, entity: &CompiledEntity) -> bool {
    draft.equipment.iter().any(|item| {
        !crate::druid_actions::equipment_is_melded(draft, item)
            && (normalized(item) == normalized(&entity.id.key)
                || normalized(item) == normalized(&entity.name))
    })
}

pub(crate) fn class_level_is_active(
    class_levels: &[ClassLevelSummary],
    class_id: &str,
    level: u32,
) -> bool {
    class_levels.iter().any(|entry| {
        entry.level >= level
            && (entry.class_id.eq_ignore_ascii_case(class_id)
                || normalized(&entry.class_id) == normalized(class_id))
    })
}

fn draft_has_ability_sources(draft: &CharacterDraft) -> bool {
    !draft.abilities.is_empty()
        || !draft.monk_bonus_feats.is_empty()
        || !draft.scout_bonus_feats.is_empty()
        || !draft.hexblade_bonus_feats.is_empty()
        || !draft.dragon_skill_focus.is_empty()
        || !draft.knight_bonus_feats.is_empty()
        || !draft.class_play.divine.favored_soul_weapon_feats.is_empty()
        || !draft
            .class_play
            .divine
            .favored_soul_alternative_feats
            .is_empty()
        || draft.level_in_class("Knight") > 0
        || crate::cleric_war::active_grant(draft).is_some()
        || crate::hexblade_familiar::alertness_active(&draft.class_play, "self")
}

fn initial_entities(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    draft: &CharacterDraft,
) -> Vec<usize> {
    let mut indexes = BTreeSet::new();
    let class_levels = crate::engine::effective_class_levels(pack, draft);
    let norm_race = normalized(&draft.race_id);
    if let Some(race_indices) = pack_index.by_key.get(&norm_race) {
        for &idx in race_indices {
            if pack.entities[idx].category == EntityCategory::Race {
                indexes.insert(idx);
            }
        }
    }
    for &idx in &pack_index.internal_race_selectors {
        indexes.insert(idx);
    }
    for &idx in &pack_index.class_entities {
        let entity = &pack.entities[idx];
        if draft.level_in_class(&entity.id.key) > 0 || draft.level_in_class(&entity.name) > 0 {
            indexes.insert(idx);
        }
    }
    if !class_levels.is_empty() {
        let active_class_map: HashMap<String, u32> = class_levels
            .iter()
            .map(|entry| (normalized(&entry.class_id), entry.level))
            .collect();
        for &(idx, ref norm_cid, level) in &pack_index.class_level_entities {
            if active_class_map
                .get(norm_cid)
                .is_some_and(|&cl| cl >= level)
            {
                indexes.insert(idx);
            }
        }
    }
    let has_abilities = draft_has_ability_sources(draft);
    let has_extra = !draft.equipment.is_empty()
        || !draft.active_states.is_empty()
        || !draft.templates.is_empty()
        || has_abilities;
    if has_extra {
        for (index, entity) in pack.entities.iter().enumerate() {
            let key = &pack_index.normalized_keys[index];
            let active = match &entity.category {
                EntityCategory::Equipment => {
                    !draft.equipment.is_empty() && equipment_matches_draft(draft, entity)
                }
                EntityCategory::Spell | EntityCategory::Skill => {
                    !draft.active_states.is_empty()
                        && draft.active_states.iter().any(|state| {
                            let ns = normalized(state);
                            ns == *key || ns == pack_index.normalized_names[index]
                        })
                }
                EntityCategory::Template => {
                    !draft.templates.is_empty()
                        && draft.templates.iter().any(|template| {
                            let nt = normalized(template);
                            nt == *key || nt == pack_index.normalized_names[index]
                        })
                }
                category if category.is_ability_like() => {
                    has_abilities && ability_matches_draft(pack, draft, entity)
                }
                _ => false,
            };
            if active {
                indexes.insert(index);
            }
        }
    }
    indexes.into_iter().collect()
}

fn find_entity(
    pack: &CompiledRulePack,
    pack_index: &PackEffectIndex,
    entity: &pcgen_core::EntityId,
) -> Option<usize> {
    let target_key = normalized(&entity.key);
    let mut candidate_indices: Vec<usize> = Vec::new();
    if let Some(indices) = pack_index.by_key.get(&target_key) {
        candidate_indices.extend(indices.iter().copied());
    }
    if let Some(indices) = pack_index.by_name.get(&target_key) {
        candidate_indices.extend(indices.iter().copied());
    }
    for &idx in &pack_index.mod_name_entities {
        let cname = &pack_index.normalized_names[idx];
        if cname
            .strip_suffix(".mod")
            .is_some_and(|base| base == target_key || base.ends_with(&target_key))
        {
            candidate_indices.push(idx);
        }
    }
    candidate_indices.sort_unstable();
    candidate_indices.dedup();
    if let Some(&exact) = candidate_indices
        .iter()
        .find(|&&idx| pack.entities[idx].id == *entity)
    {
        return Some(exact);
    }
    let mut key_fallback: Option<usize> = None;
    let mut name_fallback: Option<usize> = None;
    let mut effect_fallback: Option<usize> = None;
    for index in candidate_indices {
        let candidate = &pack.entities[index];
        let candidate_key = &pack_index.normalized_keys[index];
        let candidate_name = &pack_index.normalized_names[index];
        let name_match = *candidate_name == target_key
            || candidate_name
                .strip_suffix(".mod")
                .is_some_and(|base| base == target_key || base.ends_with(&target_key));
        let key_match = *candidate_key == target_key;
        if !key_match && !name_match {
            continue;
        }
        if key_match
            && candidate
                .ability_category
                .as_deref()
                .is_some_and(|pool| pool.eq_ignore_ascii_case(&entity.entity_type))
        {
            return Some(index);
        }
        if name_match && !candidate.effects.is_empty() {
            return Some(index);
        }
        if key_match {
            key_fallback.get_or_insert(index);
        } else {
            name_fallback.get_or_insert(index);
        }
        if !candidate.effects.is_empty() {
            effect_fallback.get_or_insert(index);
        }
    }
    key_fallback.or(name_fallback).or(effect_fallback)
}

fn is_typed_bonus_target(target: &str) -> bool {
    let upper = target.to_ascii_uppercase();
    upper == "AC"
        || ["INIT", "INITIATIVE", "COMBAT.INITIATIVE"].contains(&upper.as_str())
        || upper == "MOVEADD"
        || upper.starts_with("MOVEADD.")
        || upper.starts_with("DC.")
        || upper == "COMBAT.AC"
        || upper.starts_with("SAVE")
        || upper.starts_with("SKILL")
        || upper.contains("TOHIT")
        || upper.starts_with("WEAPON")
        || upper.starts_with("COMBAT.ATTACK")
        || upper.starts_with("ATTACK")
}

fn add_target(state: &mut EffectState, target: &str, value: i32) {
    *state
        .external_modifiers
        .entry(target.to_string())
        .or_insert(0) += value;
}

fn add_formula_target(state: &mut EffectState, pending: &PendingFormula, value: i32) {
    if is_typed_bonus_target(&pending.target) {
        state.typed_bonuses.push(TypedBonus {
            target: pending.target.clone(),
            value,
            bonus_type: pending.bonus_type.clone(),
            stack_key: pending.stack_key.clone(),
        });
    } else {
        add_target(state, &pending.target, value);
    }
}

/// Count character class levels, excluding Monster (Racial) classes.
///
/// When the draft only has advancement frames (no explicit class_levels), fall
/// back to `total_level()` rather than guessing which lanes are racial HD.
fn character_class_levels(pack: &CompiledRulePack, draft: &CharacterDraft) -> u32 {
    let levels = crate::engine::effective_class_levels(pack, draft);
    if levels.is_empty() {
        return draft.total_level();
    }
    levels
        .iter()
        .filter_map(|entry| {
            let class = pack.classes.get(&entry.class_id).or_else(|| {
                pack.classes
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(&entry.class_id))
                    .map(|(_, class)| class)
            });
            match class {
                Some(class) if class.is_monster => None,
                _ => Some(entry.level),
            }
        })
        .sum()
}

/// Stage-A spellcasting state: derived only from class levels and static
/// class definitions, never from effects, so `PRESPELL*` predicates can be
/// evaluated without a fixed-point loop.
#[allow(clippy::type_complexity)]
fn derive_spellcasting_prereq(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> (
    BTreeSet<SpellPowerType>,
    BTreeMap<SpellPowerType, u32>,
    BTreeMap<(String, u32), u32>,
    bool,
    BTreeMap<String, CastingType>,
    Vec<String>,
) {
    let mut powers = BTreeSet::new();
    let mut max_spell_level: BTreeMap<SpellPowerType, u32> = BTreeMap::new();
    let mut slots: BTreeMap<(String, u32), u32> = BTreeMap::new();
    let mut has_spellbook = false;
    let mut class_casting = BTreeMap::new();
    let mut casting_errors = Vec::new();
    let tracks = crate::magic::casting_levels(pack, draft, &mut casting_errors);
    for entry in crate::engine::effective_class_levels(pack, draft) {
        let Some(class) = pack.classes.get(&entry.class_id).or_else(|| {
            pack.classes
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(&entry.class_id))
                .map(|(_, class)| class)
        }) else {
            continue;
        };
        class_casting.insert(class.id.clone(), class.casting_type);
        if class.requires_spellbook {
            has_spellbook = true;
        }
        // `countSpellCastTypeLevel` walks every class and matches the
        // `FACT:SpellType` text with no spellcasting-ability filter — and skips a
        // class whose fact is unset, which is why an empty text contributes
        // nothing here.
        if !class.spell_type.is_empty() {
            if let Some(table) = class
                .spell_slots
                .get(tracks.get(&class.id).unwrap_or(&entry.level))
            {
                for (level, count) in table.iter().enumerate() {
                    if *count == 0 {
                        continue;
                    }
                    *slots
                        .entry((class.spell_type.to_ascii_lowercase(), level as u32))
                        .or_insert(0) += *count;
                }
            }
        }
        if class.spellcasting_ability.is_none() && !class.is_psionic {
            continue;
        }
        // Psionic classes often carry `FACT:SpellType|Psionic` without
        // `SPELLSTAT`; treat `is_psionic` as authoritative and default to INT.
        let power = if class.spell_power != SpellPowerType::Unknown {
            class.spell_power
        } else if class.is_psionic {
            SpellPowerType::Psionic
        } else {
            SpellPowerType::Unknown
        };
        if power != SpellPowerType::Unknown {
            powers.insert(power);
        }
        if let Some(table) = class
            .spell_slots
            .get(tracks.get(&class.id).unwrap_or(&entry.level))
        {
            for (level, count) in table.iter().enumerate() {
                if *count == 0 {
                    continue;
                }
                let level = level as u32;
                max_spell_level
                    .entry(power)
                    .and_modify(|current| *current = (*current).max(level))
                    .or_insert(level);
            }
        }
    }
    (
        powers,
        max_spell_level,
        slots,
        has_spellbook,
        class_casting,
        casting_errors,
    )
}

fn variable_value(state: &EffectState, expression: &str) -> Option<i32> {
    if expression.eq_ignore_ascii_case("NativeShurikenWeaponFocus") {
        // Only resolved choices bound to the actual Weapon Focus entity count.
        // An unrelated free-form choice mentioning shuriken is insufficient.
        return Some(i32::from(
            state
                .choice_bindings
                .get("weapon_focus")
                .is_some_and(|choices| {
                    choices
                        .iter()
                        .any(|choice| choice.trim().eq_ignore_ascii_case("shuriken"))
                }),
        ));
    }
    struct PredicateScope<'a>(&'a EffectState);
    impl VariableResolver for PredicateScope<'_> {
        fn resolve(&self, name: &str) -> Option<FormulaValue> {
            if self.0.unresolved_variables.contains(name) {
                None
            } else {
                // raw PREVAR treats an absent (inactive) variable as zero.
                self.0.resolve(name).or(Some(FormulaValue::Int(0)))
            }
        }
    }
    let expression = bind_choices(expression, state, None);
    pcgen_formula::Formula::parse(&expression)
        .ok()?
        .eval_i32(&PredicateScope(state))
        .ok()
}

/// Does one `PREVISION` requirement hold?
///
/// A vision entry is `Kind` or `Kind (RangeVariable)`, and the distance lives in
/// that variable.  The two sides do not always spell the kind the same way — the
/// data has `VISION:Low-Light` but `PREVISION:1,Low-Light Vision=1` — so the
/// comparison ignores case, spaces and hyphens and accepts a containment either
/// way.
fn vision_spec_holds(spec: &pcgen_core::VisionSpec, state: &EffectState) -> bool {
    let fold = |value: &str| -> String {
        value
            .chars()
            .filter(|ch| ch.is_ascii_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let wanted = fold(&spec.kind);
    state.vision.iter().any(|entry| {
        let (kind, range) = match entry.split_once('(') {
            Some((kind, rest)) => (kind.trim(), rest.trim_end_matches(')').trim()),
            None => (entry.trim(), ""),
        };
        let kind = fold(kind);
        if kind.is_empty() || !(kind.contains(&wanted) || wanted.contains(&kind)) {
            return false;
        }
        let Some(min) = spec.min_distance else {
            return true;
        };
        // The distance is the value of the variable named in the parentheses.
        let distance = state
            .variables
            .get(range)
            .copied()
            .or_else(|| {
                state
                    .variables
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(range))
                    .map(|(_, value)| *value)
            })
            .unwrap_or(0);
        distance >= min as i32
    })
}

/// What a `PRECLASS` needs to know about a class.
#[derive(Debug, Clone, Default)]
pub struct ClassTraits {
    pub type_tags: Vec<String>,
    pub is_prestige: bool,
    pub is_monster: bool,
    pub is_psionic: bool,
    pub is_spellcaster: bool,
    pub spell_power: pcgen_core::SpellPowerType,
}

/// Does one `PRECLASS` requirement hold?
///
/// `SPELLCASTER` sums the levels of every matching class, which is how PCGen
/// treats a multiclass caster: a Sorcerer 6 / Wizard 6 has twelve spellcaster
/// levels.
fn class_spec_holds(
    spec: &pcgen_core::ClassSpec,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let levels_in = |predicate: &dyn Fn(&ClassTraits) -> bool| -> u32 {
        state
            .class_traits
            .iter()
            .filter(|(_, traits)| predicate(traits))
            .map(|(id, _)| draft.level_in_class(id))
            .sum()
    };
    match spec {
        pcgen_core::ClassSpec::Class {
            class_id,
            min_level,
        } => draft.level_in_class(class_id) >= *min_level,
        pcgen_core::ClassSpec::Any { min_level } => draft.total_level() >= *min_level,
        pcgen_core::ClassSpec::Type {
            type_tag,
            min_level,
        } => {
            let wanted = type_tag.to_ascii_lowercase();
            levels_in(&|traits| traits.type_tags.contains(&wanted)) >= *min_level
        }
        pcgen_core::ClassSpec::Spellcaster { kind, min_level } => {
            let kind = kind.as_deref().map(str::to_ascii_uppercase);
            levels_in(&|traits| match kind.as_deref() {
                None => traits.is_spellcaster,
                Some("ARCANE") => {
                    matches!(traits.spell_power, pcgen_core::SpellPowerType::Arcane)
                }
                Some("DIVINE") => {
                    matches!(traits.spell_power, pcgen_core::SpellPowerType::Divine)
                }
                Some("PSIONIC") => {
                    matches!(traits.spell_power, pcgen_core::SpellPowerType::Psionic)
                }
                Some(_) => false,
            }) >= *min_level
        }
    }
}

/// Maximum possible rank of a real candidate for a named or typed skill prerequisite.
pub(crate) fn skill_requirement_rank_cap(
    spec: &pcgen_core::SkillRequirement,
    draft: &CharacterDraft,
    state: &EffectState,
) -> f64 {
    let cap = |name: &str| {
        pcgen_core::skill_rules::max_rank(
            draft.total_level(),
            state.class_skills.contains(&name.to_ascii_lowercase()),
        )
    };
    if spec.is_type {
        state
            .skill_types
            .get(&spec.name.to_ascii_lowercase())
            .map(|skills| skills.iter().map(|name| cap(name)).fold(0.0, f64::max))
            .unwrap_or(0.0)
    } else {
        cap(&spec.name)
    }
}

/// What a `PREABILITY` needs to know about an ability.
#[derive(Debug, Clone, Default)]
pub struct AbilityTraits {
    pub name: String,
    pub category: String,
    pub types: Vec<String>,
}

/// Does one `PRESKILL` requirement hold?
///
/// A `TYPE.Text` requirement is met by any skill carrying that type, which is
/// what makes `PRESKILL:2,TYPE.Spy=2,TYPE.Spy=2` mean "two Spy skills", not "the
/// skill named TYPE.Spy".
fn skill_requirement_holds(
    spec: &pcgen_core::SkillRequirement,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    if !spec.is_type {
        return skill_ranks(draft, &spec.name) >= f64::from(spec.min_ranks);
    }
    let wanted = spec.name.to_ascii_lowercase();
    state.skill_types.get(&wanted).is_some_and(|skills| {
        skills
            .iter()
            .any(|skill| skill_ranks(draft, skill) >= f64::from(spec.min_ranks))
    })
}

/// The character's ranks in one named skill, compared case-insensitively.
fn skill_ranks(draft: &CharacterDraft, skill: &str) -> f64 {
    draft
        .skills
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(skill))
        .map(|(_, ranks)| *ranks)
        .unwrap_or(0.0)
}

/// The character's ranks summed over the skills one `PRESKILLTOT` entry names.
///
/// `PreSkillTester` marks those sub-requirements `totalValues`, which both makes
/// it add `getTotalRank` instead of counting and stops it breaking at the first
/// match — so a `TYPE.Text` entry sums every skill of that type rather than
/// asking whether one of them reaches a threshold.
fn skill_total_ranks(
    spec: &pcgen_core::SkillSpec,
    state: &EffectState,
    draft: &CharacterDraft,
) -> f64 {
    if !spec.is_type {
        return skill_ranks(draft, &spec.name);
    }
    let Some(skills) = state.skill_types.get(&spec.name.to_ascii_lowercase()) else {
        return 0.0;
    };
    // `skill_types` records a skill's id *and* its name for every type tag it
    // carries, so a skill whose key and name agree appears twice.  A count of
    // matching skills does not care; a sum would double them.
    let mut seen = BTreeSet::new();
    let mut total = 0.0;
    for skill in skills {
        if seen.insert(skill.to_ascii_lowercase()) {
            total += skill_ranks(draft, skill);
        }
    }
    total
}

/// How many known spells carry one trait at or above `min_level`?
///
/// The window is the reference's own `aggregateSpellList(..., minLevel, 20)`, so
/// a spell known above 20th level would not count; that is kept rather than
/// simplified to an open-ended `>=`.
fn spell_trait_count(levels: Option<&Vec<u32>>, min_level: u32) -> u32 {
    levels
        .map(|levels| {
            levels
                .iter()
                .filter(|level| **level >= min_level && **level <= 20)
                .count() as u32
        })
        .unwrap_or(0)
}

/// `PreItemTester`'s name test: an exact match, or a prefix match when the pattern
/// carries a `%` wildcard — everything from the first `%` on is ignored, so
/// `Sword%` finds any sword and `%` finds the first item of any name.
fn item_name_matches(item: &str, pattern: &str) -> bool {
    let name = normalized(item);
    match pattern.find('%') {
        Some(index) => name.starts_with(&normalized(&pattern[..index])),
        None => name == normalized(pattern),
    }
}

/// Does one `PREEQUIP*` key match this item?
///
/// Both `PreEquippedTester` and `PreEquipTester` branch on the key's prefix, and
/// the branches are what the typed [`pcgen_core::ItemSpec`] keeps: `TYPE=` against
/// the item's types (all of them, dot-separated), `BASEITEM=` against its base
/// item name, `WIELDCATEGORY=` against its wield category, and anything else
/// against its name.  Names and base item names take a `%` wildcard.
fn equip_spec_matches(
    spec: &pcgen_core::ItemSpec,
    item: &str,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let lookup = normalized(item);
    match spec {
        pcgen_core::ItemSpec::Name(pattern) => item_name_matches(item, pattern),
        pcgen_core::ItemSpec::Types(types) => state.item_types.get(&lookup).is_some_and(|tags| {
            types
                .iter()
                .all(|kind| tags.iter().any(|tag| tag.eq_ignore_ascii_case(kind.trim())))
        }),
        pcgen_core::ItemSpec::BaseItem(pattern) => draft
            .equipment_base_items
            .get(&item.to_ascii_lowercase())
            .is_some_and(|base| item_name_matches(base, pattern)),
        pcgen_core::ItemSpec::WieldCategory(wanted) => state
            .item_wields
            .get(&lookup)
            .is_some_and(|wield| fold_key(wield) == fold_key(wanted)),
    }
}

/// Fold a label for comparison: the data and the reference's category key names
/// disagree on case, spaces, underscores and hyphens.
fn fold_key(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !matches!(ch, ' ' | '_' | '-'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// `ReachFacet.getReach`: the base reach plus `BONUS:COMBAT|REACH`.
fn reach_value(state: &EffectState) -> i32 {
    let bonus: i32 = state
        .external_modifiers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case("COMBAT.REACH"))
        .map(|(_, value)| *value)
        .sum();
    // `IntegerKey.REACH` is declared with a default of 5, and `getSafe` returns
    // that default when the race never set the key.
    state.reach_feet.unwrap_or(5) + bonus
}

/// Split a `DR:` value such as `5/Magic` into its amount and its type.
///
/// Evaluate against the preceding fixed-point state, just like the row's gate.
/// This permits class-granted formula DR without granting an unknown formula.
fn split_damage_reduction(value: &str, state: &EffectState) -> Option<(i32, String)> {
    let (amount, kind) = value.rsplit_once('/')?;
    let amount = pcgen_formula::Formula::parse(amount.trim())
        .ok()?
        .eval_i32(state)
        .ok()?;
    let kind = kind.trim().to_ascii_lowercase();
    if kind.is_empty() || amount < 0 {
        return None;
    }
    Some((amount, kind))
}

/// `DamageReductionFacet.getDR`: the object's own reduction plus `BONUS:DR`.
fn damage_reduction_value(state: &EffectState, kind: &str) -> i32 {
    let key = kind.trim().to_ascii_lowercase();
    let base = state.damage_reduction.get(&key).copied().unwrap_or(0);
    let target = format!("DR.{}", kind.trim());
    let bonus: i32 = state
        .external_modifiers
        .iter()
        .filter(|(name, _)| name.eq_ignore_ascii_case(&target))
        .map(|(_, value)| *value)
        .sum();
    base + bonus
}

/// Which `OutputDB` location an entity's facts are visible in, if any.
///
/// `PreFactParser` validates the location against `OutputDB`, whose names are the
/// facet-backed iterables: `abilities` is `GrantedAbilityFacet` and `race` is
/// `RaceFacet`.  These are the two the third-party data uses and the two the
/// lowering accepts, so an entity outside them contributes nowhere.
fn fact_location(category: &pcgen_core::EntityCategory) -> Option<&'static str> {
    match category {
        pcgen_core::EntityCategory::Race => Some("race"),
        category if category.is_ability_like() => Some("abilities"),
        _ => None,
    }
}

/// How many of the loaded campaigns match one `PRECAMPAIGN` selector?
fn campaign_matches(
    campaigns: &[pcgen_core::CampaignSource],
    spec: &pcgen_core::CampaignSpec,
) -> u32 {
    let key_matches = |campaign: &pcgen_core::CampaignSource, key: &str| {
        campaign.identifier().eq_ignore_ascii_case(key.trim())
    };
    campaigns
        .iter()
        .filter(|campaign| match spec {
            pcgen_core::CampaignSpec::Key(key) => campaign.is_root && key_matches(campaign, key),
            pcgen_core::CampaignSpec::BookType(book_type) => {
                campaign.is_root && campaign.has_book_type(book_type)
            }
            pcgen_core::CampaignSpec::Includes(key) => key_matches(campaign, key),
            pcgen_core::CampaignSpec::IncludesBookType(book_type) => {
                campaign.has_book_type(book_type)
            }
        })
        .count() as u32
}

/// Resolve a known spell's definition by key or by display name.
fn find_spell<'a>(
    pack: &'a CompiledRulePack,
    name: &str,
) -> Option<&'a pcgen_core::SpellDefinition> {
    pack.spells.get(name).or_else(|| {
        pack.spells
            .iter()
            .find(|(key, spell)| {
                key.eq_ignore_ascii_case(name) || spell.name.eq_ignore_ascii_case(name)
            })
            .map(|(_, spell)| spell)
    })
}

/// Map a PCGen save name to its kind.  The abbreviations are what the data
/// uses in `PRECHECK`-style gates as well as the full names.
fn save_kind(name: &str) -> Option<SaveKind> {
    match name.trim().to_ascii_lowercase().as_str() {
        "fort" | "fortitude" => Some(SaveKind::Fortitude),
        "ref" | "reflex" => Some(SaveKind::Reflex),
        "will" => Some(SaveKind::Will),
        _ => None,
    }
}

/// Does one `PRECSKILL` selector name a class skill for this character?
fn class_skill_spec_holds(spec: &pcgen_core::SkillSpec, state: &EffectState) -> bool {
    let wanted = spec.name.trim().to_ascii_lowercase();
    if wanted.is_empty() {
        return false;
    }
    if !spec.is_type {
        return state.class_skills.contains(&wanted);
    }
    state.skill_types.get(&wanted).is_some_and(|skills| {
        skills
            .iter()
            .any(|skill| state.class_skills.contains(&skill.to_ascii_lowercase()))
    })
}

/// Does one `PRERACE` value describe this character's race?
fn race_spec_matches(
    spec: &pcgen_core::RaceSpec,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    let race = draft.race_id.as_str();
    let lower = |value: &str| value.trim().to_ascii_lowercase();
    match spec {
        pcgen_core::RaceSpec::Name(name) => lower(race) == lower(name),
        // `Elf%` is a prefix match; a bare `%` matches any race.
        pcgen_core::RaceSpec::Pattern(pattern) => {
            let prefix = lower(pattern).trim_end_matches('%').to_string();
            prefix.is_empty() || lower(race).starts_with(&prefix)
        }
        pcgen_core::RaceSpec::TypeTag(tag) => state
            .race_types
            .iter()
            .any(|candidate| candidate == &lower(tag)),
        pcgen_core::RaceSpec::CreatureType(kind) => state
            .race_creature_type
            .as_deref()
            .is_some_and(|candidate| candidate == lower(kind)),
        pcgen_core::RaceSpec::Subtype(kind) => state
            .race_subtypes
            .iter()
            .any(|candidate| candidate == &lower(kind)),
    }
}

fn entity_is_active(state: &EffectState, draft: &CharacterDraft, entity: &EntityId) -> bool {
    match entity.entity_type.to_ascii_lowercase().as_str() {
        "race" => normalized(&draft.race_id) == normalized(&entity.key),
        "class" => draft.level_in_class(&entity.key) > 0,
        _ => state
            .active_abilities
            .iter()
            .any(|ability| ability.eq_ignore_ascii_case(&entity.key)),
    }
}

/// Three-valued conditions prevent `Not(unsupported)` from silently succeeding.
pub(crate) fn predicate_result(
    predicate: Option<&Predicate>,
    draft: &CharacterDraft,
    state: &EffectState,
) -> Option<bool> {
    let Some(predicate) = predicate else {
        return Some(true);
    };
    match predicate {
        Predicate::TotalBab { .. } if state.unresolved_derived.contains("BAB") => None,
        Predicate::SpellResistance { .. } if state.unresolved_derived.contains("SR") => None,
        Predicate::Check { base: false, .. }
            if ["CON", "DEX", "WIS"]
                .iter()
                .any(|stat| state.unresolved_variables.contains(*stat)) =>
        {
            None
        }

        Predicate::HighestClassBab { .. } if state.unresolved_derived.contains("MAX_BAB") => None,
        Predicate::BaseSave { .. } | Predicate::Check { .. }
            if state.unresolved_derived.contains("SAVES") =>
        {
            None
        }

        Predicate::Variable { name, min, max } => {
            let value = variable_value(state, name)?;
            Some(min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max))
        }
        Predicate::VariableCompare {
            left,
            right,
            greater,
            strict,
        } => {
            let left = variable_value(state, left)?;
            let right = variable_value(state, right)?;
            Some(match (*greater, *strict) {
                (true, true) => left > right,
                (true, false) => left >= right,
                (false, true) => left < right,
                (false, false) => left <= right,
            })
        }
        Predicate::VariableEquals {
            left,
            right,
            equals,
        } => Some((variable_value(state, left)? == variable_value(state, right)?) == *equals),
        Predicate::AtLeast { n, items } => {
            let values: Vec<_> = items
                .iter()
                .map(|item| predicate_result(Some(item), draft, state))
                .collect();
            let yes = values.iter().filter(|value| **value == Some(true)).count() as u32;
            let unknown = values.iter().filter(|value| value.is_none()).count() as u32;
            if yes >= *n {
                Some(true)
            } else if yes + unknown < *n {
                Some(false)
            } else {
                None
            }
        }

        Predicate::Unsupported { .. } => None,
        Predicate::Not(inner) => predicate_result(Some(inner), draft, state).map(|value| !value),
        Predicate::All(parts) => {
            let values: Vec<_> = parts
                .iter()
                .map(|part| predicate_result(Some(part), draft, state))
                .collect();
            if values.contains(&Some(false)) {
                Some(false)
            } else if values.contains(&None) {
                None
            } else {
                Some(true)
            }
        }
        Predicate::Any(parts) => {
            let values: Vec<_> = parts
                .iter()
                .map(|part| predicate_result(Some(part), draft, state))
                .collect();
            if values.contains(&Some(true)) {
                Some(true)
            } else if values.contains(&None) {
                None
            } else {
                Some(false)
            }
        }
        _ => Some(predicate_leaf_holds(Some(predicate), draft, state)),
    }
}

pub(crate) fn predicate_holds(
    predicate: Option<&Predicate>,
    draft: &CharacterDraft,
    state: &EffectState,
) -> bool {
    predicate_result(predicate, draft, state) == Some(true)
}

fn effect_condition_holds(
    effect: &pcgen_core::Effect,
    draft: &CharacterDraft,
    condition_state: &EffectState,
    state: &mut EffectState,
) -> bool {
    match predicate_result(effect.condition.as_ref(), draft, condition_state) {
        Some(value) => value,
        None => {
            let message = format!(
                "unresolved condition {:?} at {}",
                effect.condition, effect.source.source
            );
            if !state.diagnostics.contains(&message) {
                state.diagnostics.push(message);
            }
            false
        }
    }
}

fn predicate_leaf_holds(
    predicate: Option<&Predicate>,
    draft: &CharacterDraft,
    state: &EffectState,
) -> bool {
    let Some(predicate) = predicate else {
        return true;
    };
    match predicate {
        Predicate::Always => true,
        Predicate::Unsupported { .. } => false,
        Predicate::ActiveState { states } => states.iter().any(|state| {
            draft
                .active_states
                .iter()
                .any(|active| normalized(active) == normalized(state))
        }),
        Predicate::All(items) => items
            .iter()
            .all(|item| predicate_holds(Some(item), draft, state)),
        Predicate::Any(items) => items
            .iter()
            .any(|item| predicate_holds(Some(item), draft, state)),
        Predicate::Not(item) => !predicate_holds(Some(item), draft, state),
        Predicate::Stat { stat, min, max } => {
            let value = draft.stats.get(stat).copied().unwrap_or(10);
            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
        }
        Predicate::HasEntity { entity } => entity_is_active(state, draft, entity),
        Predicate::Variable { .. }
        | Predicate::VariableCompare { .. }
        | Predicate::VariableEquals { .. } => {
            predicate_result(Some(predicate), draft, state) == Some(true)
        }
        Predicate::SkillRanks { specs, min_count } => {
            let matches = specs
                .iter()
                .filter(|spec| skill_requirement_holds(spec, state, draft))
                .count() as u32;
            matches >= (*min_count).max(1)
        }
        // `PreCSkillTester` asks `character.isClassSkill(skill)` per listed
        // selector and compares the count.  A `TYPE.` selector is satisfied when
        // any skill of that type is a class skill.
        Predicate::ClassSkill { specs, min_count } => {
            let matches = specs
                .iter()
                .filter(|spec| class_skill_spec_holds(spec, state))
                .count() as u32;
            matches >= (*min_count).max(1)
        }
        // `PreAlignTester.alignMatches` first compares the character's alignment
        // with the named one, and then has one special case: the key `Deity`
        // matches when the character's alignment equals their *deity's*.  Both
        // halves matter — every game mode also defines a real alignment whose
        // key is `Deity` (`Deity's`), so the literal comparison comes first.
        Predicate::Alignment { allowed } => allowed.iter().any(|alignment| {
            if alignment.eq_ignore_ascii_case(&draft.alignment) {
                return true;
            }
            alignment.eq_ignore_ascii_case("Deity")
                && state
                    .deity_alignment
                    .as_deref()
                    .is_some_and(|deity| deity.eq_ignore_ascii_case(&draft.alignment))
        }),
        Predicate::DeityAlignment { allowed } => {
            state.deity_alignment.as_deref().is_some_and(|deity| {
                allowed
                    .iter()
                    .any(|alignment| alignment.eq_ignore_ascii_case(deity))
            })
        }
        Predicate::CharacterLevel { min, max } => {
            let level = draft.total_level();
            min.is_none_or(|min| level >= min) && max.is_none_or(|max| level <= max)
        }
        Predicate::CharacterClassLevel { min, max } => {
            let value = state.character_class_levels;
            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
        }
        Predicate::TotalBab { min } => state.total_bab >= *min as i32,
        // `PreUnarmedAttackTester` compares the largest per-class base attack
        // bonus, not the summed one — see `HighestClassBab`.
        Predicate::HighestClassBab { min } => state.highest_class_bab >= *min,
        Predicate::BaseSave { save, min } => save_kind(save)
            .is_some_and(|kind| state.base_saves.get(&kind).copied().unwrap_or(0) >= *min),
        // `PreCheckTester` counts how many of the listed saves clear their
        // minimum and compares that count with the operand.
        Predicate::Check {
            base,
            specs,
            min_count,
        } => {
            let saves = if *base {
                &state.base_saves
            } else {
                &state.total_saves
            };
            let met = specs
                .iter()
                .filter(|spec| {
                    save_kind(&spec.save)
                        .is_some_and(|kind| saves.get(&kind).copied().unwrap_or(0) >= spec.min)
                })
                .count() as u32;
            met >= (*min_count).max(1)
        }
        Predicate::Gender { prefix } => draft.gender.starts_with(prefix.as_str()),
        // `PreItemTester` counts, per listed entry, how many of the character's
        // possessed items match, and the list wrapper sums those counts.  A name
        // entry breaks at its first match, so it contributes at most one; a `TYPE`
        // entry has no such break and contributes every matching item.
        Predicate::Item { specs, min_count } => {
            let available: u32 = specs
                .iter()
                .map(|spec| match spec {
                    pcgen_core::ItemSpec::Name(pattern) => u32::from(
                        draft
                            .equipment
                            .iter()
                            .any(|item| item_name_matches(item, pattern)),
                    ),
                    pcgen_core::ItemSpec::Types(types) => draft
                        .equipment
                        .iter()
                        .filter(|item| {
                            let found = state.item_types.get(&normalized(item));
                            types.iter().all(|kind| {
                                found.is_some_and(|tags| {
                                    tags.iter().any(|tag| tag.eq_ignore_ascii_case(kind.trim()))
                                })
                            })
                        })
                        .count() as u32,
                    // `PreItemTester` itself has no branch for these two, so the
                    // `PREITEM` lowering never emits them; they are answered the
                    // way its `TYPE` branch counts, because that is the branch
                    // that does not stop at the first matching item.
                    pcgen_core::ItemSpec::BaseItem(_) | pcgen_core::ItemSpec::WieldCategory(_) => {
                        draft
                            .equipment
                            .iter()
                            .filter(|item| equip_spec_matches(spec, item, state, draft))
                            .count() as u32
                    }
                })
                .sum();
            available >= (*min_count).max(1)
        }
        Predicate::ReachAtLeast { feet } => reach_value(state) >= *feet,
        Predicate::ReachAtMost { feet } => reach_value(state) <= *feet,
        // `PreSkillTotalParser` marks every listed skill `totalValues`, so
        // `PreSkillTester` adds each matching skill's ranks and the group compares
        // that total with the operand.  A formula with no `=` leaves the operand at
        // 0, which is why `PRESKILLTOT:Spot,Listen` always holds.
        Predicate::SkillTotal { specs, total } => {
            let ranks: f64 = specs
                .iter()
                .map(|spec| skill_total_ranks(spec, state, draft))
                .sum();
            ranks >= f64::from(*total)
        }
        // `PreDamageReductionTester` compares the character's reduction for one
        // type with the pair's value; its sub-prerequisites are not
        // `countMultiples`, so each contributes 0 or 1 and the wrapper counts how
        // many of the listed reductions hold.
        Predicate::DamageReduction { specs, min_count } => {
            let matched = specs
                .iter()
                .filter(|spec| damage_reduction_value(state, &spec.kind) >= spec.min)
                .count() as u32;
            matched >= (*min_count).max(1)
        }
        // `PreFactTester` walks the objects in one `OutputDB` location and counts
        // those whose fact equals the target value; the list wrapper sums the
        // counts.  Values are compared case-insensitively: 215 of the 217 fact
        // names the third-party data tests are declared `DATAFORMAT:BOOLEAN`,
        // where PCGen's typed parse makes `true` and `True` the same value.
        Predicate::Fact {
            location,
            specs,
            min_count,
        } => {
            let objects = state.location_facts.get(location).map(Vec::as_slice);
            let matched = specs
                .iter()
                .map(|spec| {
                    objects
                        .unwrap_or_default()
                        .iter()
                        .filter(|facts| {
                            facts
                                .get(&spec.name)
                                .is_some_and(|value| value.eq_ignore_ascii_case(spec.value.trim()))
                        })
                        .count() as u32
                })
                .sum::<u32>();
            matched >= (*min_count).max(1)
        }
        // `PreSpecialAbilityTester` counts, for each listed text, the character's
        // abilities whose key name *starts with* it, and the list wrapper sums the
        // counts.  `startsWith` is load-bearing: an `SAB`'s key name is its first
        // `|`-separated token, so `Sneak Attack +%d%` is found by `Sneak Attack`.
        Predicate::SpecialAbility {
            prefixes,
            min_count,
        } => {
            let matched = prefixes
                .iter()
                .map(|prefix| {
                    let prefix = prefix.trim().to_ascii_lowercase();
                    state
                        .special_abilities
                        .iter()
                        .filter(|ability| ability.to_ascii_lowercase().starts_with(&prefix))
                        .count() as u32
                })
                .sum::<u32>();
            matched >= (*min_count).max(1)
        }
        // `PreCharactertypeTester` compares the character's type with each listed
        // key; the list wrapper sums the matches, and a character has exactly one
        // type.
        Predicate::CharacterType { types, min_count } => {
            let matched = types
                .iter()
                .filter(|kind| {
                    kind.trim()
                        .eq_ignore_ascii_case(draft.character_type.trim())
                })
                .count() as u32;
            matched >= (*min_count).max(1)
        }
        // `PreRegionTester` upper-cases both sides and asks `startsWith`.  The
        // region is a prefix rather than an equality because the publishers
        // write `PREREGION:Varisia` for a region named `Varisia (Magnimar)`.
        Predicate::Region { prefix } => state
            .region
            .to_ascii_uppercase()
            .starts_with(&prefix.to_ascii_uppercase()),
        Predicate::SpellResistance { min, max } => {
            let value = state.spell_resistance.unwrap_or(0);
            min.is_none_or(|min| value >= min) && max.is_none_or(|max| value <= max)
        }
        Predicate::Vision { specs, min_count } => {
            let met = specs
                .iter()
                .filter(|spec| vision_spec_holds(spec, state))
                .count() as u32;
            met >= (*min_count).max(1)
        }
        Predicate::ClassRequirement { specs, min_count } => {
            let met = specs
                .iter()
                .filter(|spec| class_spec_holds(spec, state, draft))
                .count() as u32;
            met >= (*min_count).max(1)
        }
        Predicate::AbilityRequirement {
            category,
            wanted,
            excluded,
            min_count,
        } => {
            // The active abilities in the required category, with whatever the
            // pack knows about each.
            let mut in_category: Vec<(&String, Option<&AbilityTraits>)> = state
                .active_abilities
                .iter()
                .filter(|key| {
                    category.eq_ignore_ascii_case("Ability")
                        || state
                            .ability_traits
                            .get(&normalized(key))
                            .is_some_and(|traits| traits.category.eq_ignore_ascii_case(category))
                })
                .map(|key| (key, state.ability_traits.get(&normalized(key))))
                .collect();
            // Parameterized repeatable feats retain distinct selections while
            // using their base definition's category and type tags.
            for (_, name) in &draft.abilities {
                let Some((base, _)) = name.split_once(" (") else {
                    continue;
                };
                if in_category
                    .iter()
                    .any(|(key, _)| key.eq_ignore_ascii_case(name))
                {
                    continue;
                }
                let traits = state.ability_traits.get(&normalized(base));
                if traits.is_some_and(|t| {
                    category.eq_ignore_ascii_case("Ability")
                        || t.category.eq_ignore_ascii_case(category)
                }) {
                    in_category.push((name, traits));
                }
            }
            let named = |name: &str| {
                in_category.iter().any(|(key, traits)| {
                    key.eq_ignore_ascii_case(name)
                        || traits.is_some_and(|traits| traits.name.eq_ignore_ascii_case(name))
                })
            };
            // `[Name]` is an exclusion: every one of them must be absent.
            if excluded.iter().any(|name| named(name)) {
                return false;
            }
            // Nothing wanted means only the exclusions mattered.
            if wanted.is_empty() {
                return true;
            }
            // The count is the number of *held abilities* that match any of the
            // wanted refs, not the number of refs satisfied: the reference's
            // `PREABILITY:3,Category=Feat,TYPE.Metamagic` lists one type and
            // asks for three feats carrying it.
            let matches = in_category
                .iter()
                .filter(|(key, traits)| {
                    wanted.iter().any(|wanted| match wanted {
                        pcgen_core::AbilityRef::Name(name) => {
                            key.eq_ignore_ascii_case(name)
                                || traits
                                    .is_some_and(|traits| traits.name.eq_ignore_ascii_case(name))
                        }
                        pcgen_core::AbilityRef::Type(kind) => {
                            let kind = kind.to_ascii_lowercase();
                            traits.is_some_and(|traits| traits.types.contains(&kind))
                        }
                    })
                })
                .count() as u32;
            matches >= (*min_count).max(1)
        }
        Predicate::HasTag { tag } => state
            .active_abilities
            .iter()
            .any(|ability| ability.eq_ignore_ascii_case(tag)),
        Predicate::SizeAtLeast { size } => pcgen_core::size_at_least(&state.size, size),
        Predicate::SizeAtMost { size } => pcgen_core::size_at_most(&state.size, size),
        Predicate::LegsAtLeast { count } => state.legs >= *count,
        Predicate::LegsAtMost { count } => state.legs <= *count,
        Predicate::RuleEnabled { rule } => rule_enabled(rule, draft),
        Predicate::AtLeast { n, items } => {
            items
                .iter()
                .filter(|item| predicate_holds(Some(item), draft, state))
                .count() as u32
                >= *n
        }
        Predicate::RaceType { type_tag } => state
            .race_types
            .iter()
            .any(|candidate| candidate == &type_tag.to_ascii_lowercase()),
        Predicate::RaceMatches { specs, min_count } => {
            let matches = specs
                .iter()
                .filter(|spec| race_spec_matches(spec, state, draft))
                .count() as u32;
            matches >= (*min_count).max(1)
        }
        Predicate::AgeCategory { category } => draft
            .choices
            .get("AGE.CATEGORY")
            .is_some_and(|value| value.eq_ignore_ascii_case(category)),
        // `PreSpellTypeTester` asks `countSpellCastTypeLevel` for the listed type
        // at the listed level and compares the answer with 1; the list's
        // sub-requirements count multiples, so the wrapper sums those counts and
        // compares them with the operand.  Each pair is therefore counted on its
        // own — two pairs naming the same type count its slots twice, which is
        // what the reference does.
        Predicate::SpellcastingLevel { level, scope } => {
            state.max_spell_level.iter().any(|(power, maximum)| {
                *maximum >= *level
                    && (scope.eq_ignore_ascii_case("any")
                        || scope.eq_ignore_ascii_case(&format!("{power:?}")))
            })
        }
        Predicate::SpellType { specs, count } => {
            let available: u32 = specs
                .iter()
                .map(|spec| {
                    state
                        .spell_slots_by_type
                        .iter()
                        .filter(|((spell_type, level), _)| {
                            spec.spell_type.as_deref().is_none_or(|wanted| {
                                // `countSpellCastTypeLevel` treats `Any` as the
                                // wildcard and compares case-insensitively.
                                wanted.eq_ignore_ascii_case("any")
                                    || wanted.eq_ignore_ascii_case(spell_type)
                            }) && *level >= spec.min_level
                        })
                        .map(|(_, slots)| *slots)
                        .sum::<u32>()
                })
                .sum();
            available >= (*count).max(1)
        }
        // `PreSpellDescriptorTester` counts the known spells matching its one
        // descriptor at or above the required level, and the list wrapper adds
        // those counts up before comparing with the operand.  The level window
        // is the reference's: `aggregateSpellList(..., requiredLevel, 20)`.
        Predicate::SpellDescriptor { specs, count } => {
            let available: u32 = specs
                .iter()
                .map(|spec| {
                    spell_trait_count(
                        state
                            .spell_descriptors
                            .get(&spec.descriptor.to_ascii_lowercase()),
                        spec.min_level,
                    )
                })
                .sum();
            available >= (*count).max(1)
        }
        // `PreSpellSchoolSubTester` is the descriptor tester with the
        // sub-school slot of `aggregateSpellList` filled in, so the pairs sum
        // here as well.
        Predicate::SpellSchoolSub { specs, count } => {
            let available: u32 = specs
                .iter()
                .map(|spec| {
                    spell_trait_count(
                        state
                            .spell_subschools
                            .get(&spec.subschool.to_ascii_lowercase()),
                        spec.min_level,
                    )
                })
                .sum();
            available >= (*count).max(1)
        }
        Predicate::HasSpellbook => state.has_spellbook,
        // `PreSpellCastTester` counts the classes whose `getSpellType` equals the
        // value, case-insensitively, and compares the count with the default
        // operand of 1 — so this is "some class has this spell type".
        Predicate::HasSpellType { spell_type } => state
            .spell_types
            .iter()
            .any(|known| known.eq_ignore_ascii_case(spell_type.trim())),
        // `PreCampaignTester` counts matching *campaigns* and compares the count
        // with the operand, summing across the listed selectors.  A plain name
        // and `BOOKTYPE=` count only the selected (root) source; `INCLUDES=` and
        // `INCLUDESBOOKTYPE=` also count what it includes.
        Predicate::Campaign { specs, min_count } => {
            let available: u32 = specs
                .iter()
                .map(|spec| campaign_matches(&state.campaigns, spec))
                .sum();
            available >= (*min_count).max(1)
        }
        Predicate::TemplateCount { names, min_count } => {
            names
                .iter()
                .filter(|name| state.templates.contains(*name))
                .count() as u32
                >= *min_count
        }
        Predicate::HandsAtLeast { count } => state.hands >= *count,
        Predicate::HandsAtMost { count } => state.hands <= *count,
        Predicate::MovementAtLeast { mode, feet } => {
            state.movement.get(mode).is_some_and(|rate| *rate >= *feet)
        }
        Predicate::MovementCount { min_count, specs } => {
            specs
                .iter()
                .filter(|spec| {
                    state
                        .movement
                        .get(&spec.mode)
                        .is_some_and(|rate| *rate >= spec.feet)
                })
                .count() as u32
                >= *min_count
        }
        Predicate::Equipped {
            slot,
            values,
            specs,
            min_count,
        } => {
            if specs.is_empty() {
                // The loose shape, kept for packs written before the keys were
                // typed and for the `BONUS` qualifier path that still builds it.
                let matches = |item: &String, value: &str| item == value || item.contains(value);
                let in_scope = |set: &BTreeSet<String>| {
                    values
                        .iter()
                        .any(|value| set.iter().any(|item| matches(item, value)))
                };
                // The hand slots are a partition, as the reference's locations
                // are: a two-handed weapon is `EQUIPPED_BOTH` and is *not* in the
                // primary or secondary hand, so `PREEQUIPPRIMARY` does not match a
                // greatsword.  The old `primary | both` union made it match one.
                return match slot.as_str() {
                    "primary" => in_scope(&state.equipped_primary),
                    "secondary" => in_scope(&state.equipped_secondary),
                    "both" => in_scope(&state.equipped_both),
                    "two_hands" => in_scope(&state.equipped_two_hands),
                    _ => in_scope(&state.equipment_values),
                };
            }
            let in_slot = |item: &String| {
                let key = normalized(item);
                // The hand slots are a partition, as the reference's locations
                // are: a two-handed weapon is `EQUIPPED_BOTH`, not a primary or
                // secondary one.  The union this used to be made a greatsword
                // answer `PREEQUIPPRIMARY` — invisible until `TYPE=` keys started
                // matching, because a name key only ever matched its own item.
                match slot.as_str() {
                    "primary" => state.equipped_primary.contains(&key),
                    "secondary" => state.equipped_secondary.contains(&key),
                    "both" => state.equipped_both.contains(&key),
                    "two_hands" => state.equipped_two_hands.contains(&key),
                    _ => true,
                }
            };
            // One count per key, as the reference's list wrapper counts one per
            // sub-requirement: `PREEQUIP:2,Chain,Sword` needs both keys to match
            // and `PREEQUIP:2,Chain` can never be satisfied.
            let matched = specs
                .iter()
                .filter(|spec| {
                    draft
                        .equipment
                        .iter()
                        .any(|item| in_slot(item) && equip_spec_matches(spec, item, state, draft))
                })
                .count() as u32;
            matched >= *min_count
        }
        Predicate::WeaponProf { names } => names.iter().any(|name| {
            state
                .weapon_proficiencies
                .iter()
                .any(|prof| prof == name || prof.contains(name))
        }),
        Predicate::Wield { categories } => categories.iter().any(|category| {
            state
                .equipment_values
                .iter()
                .any(|item| item == category || item.contains(category))
        }),
        Predicate::Deity { .. } => {
            // Temporary: deity prerequisites are disabled until the deity
            // selection/faith pipeline is fully adapted to the new UI.
            true
        }
        Predicate::Domain { names } => names.iter().any(|name| {
            let wanted = normalized(name);
            state
                .domains
                .iter()
                .any(|domain| domain == &wanted || domain.contains(&wanted))
        }),
        Predicate::HitDice { min, max } => {
            min.is_none_or(|min| state.hit_dice >= min)
                && max.is_none_or(|max| state.hit_dice <= max)
        }
        Predicate::ArmorType { types } => types.iter().any(|armor_type| {
            state
                .equipment_values
                .iter()
                .any(|item| item.contains(armor_type))
        }),
        Predicate::ArmorProf { categories } => categories.iter().any(|category| {
            state
                .equipment_values
                .iter()
                .any(|item| item.contains(category))
        }),
        Predicate::ShieldProf { categories } => categories.iter().any(|category| {
            state
                .equipment_values
                .iter()
                .any(|item| item.contains(category))
        }),
        Predicate::KnownSpell { names } => names.iter().any(|name| {
            draft
                .spells
                .iter()
                .any(|spell| spell.name.eq_ignore_ascii_case(name))
        }),
        Predicate::Subclass { names } => names.iter().any(|name| {
            draft
                .advancement
                .iter()
                .flat_map(|frame| frame.lanes.iter())
                .any(|lane| {
                    lane.subclass
                        .as_deref()
                        .or(lane.substitution_level.as_deref())
                        .is_some_and(|subclass| subclass.eq_ignore_ascii_case(name))
                })
                || draft
                    .class_subclasses
                    .values()
                    .any(|subclass| subclass.eq_ignore_ascii_case(name))
        }),
        Predicate::Language { names } => names.iter().any(|name| {
            state
                .languages
                .iter()
                .any(|language| language == &normalized(name))
        }),
        // `PreSpellSchoolTester` fills the school slot of `aggregateSpellList`,
        // so this is the sub-school tester one field over: the pairs sum and the
        // count is a total.
        Predicate::SpellSchool { specs, count } => {
            let available: u32 = specs
                .iter()
                .map(|spec| {
                    spell_trait_count(
                        state.spell_schools.get(&spec.school.to_ascii_lowercase()),
                        spec.min_level,
                    )
                })
                .sum();
            available >= (*count).max(1)
        }
        // The pre-`SpellSchool` shape, still read from old packs.  It never
        // stored the count, so its entries stay "all of them" — but the matching
        // is the corrected one, against the spell's `SCHOOL:`.  The old test
        // compared the school name with the spell's *name*, which no spell but a
        // handful happens to contain; preserving that would be preserving a bug.
        Predicate::SpellSchoolLevel { entries } => entries.iter().all(|(school, level)| {
            spell_trait_count(
                state.spell_schools.get(&school.to_ascii_lowercase()),
                *level,
            ) > 0
        }),
        Predicate::CastingTypeIs { prepared } => state.class_casting.values().any(|mode| {
            if *prepared {
                *mode == CastingType::Prepared
            } else {
                matches!(mode, CastingType::Spontaneous | CastingType::Innate)
            }
        }),
    }
}

/// PCGen game-mode rules (`PRERULE`) default to *on*; characters may disable
/// them explicitly via the draft's choice map (`RULE:<name> = off`).
fn rule_enabled(rule: &str, draft: &CharacterDraft) -> bool {
    !matches!(
        draft
            .choices
            .get(&format!("RULE:{rule}"))
            .map(String::as_str),
        Some("off") | Some("false") | Some("0") | Some("no")
    )
}

/// Prepare an expression for evaluation.
///
/// PCGen's dialect is translated at lowering time
/// ([`pcgen_core::formula_vocab`]), so `CL`, `TL`, `classlevel(...)` and
/// `var(...)` no longer appear here.  What remains is the choice placeholders,
/// which depend on what the player selected at this character's own table.
pub(crate) fn bind_choices(
    expression: &str,
    state: &EffectState,
    source_key: Option<&str>,
) -> String {
    let mut normalized = expression.to_string();
    let bound = source_key
        .and_then(|key| state.choice_bindings.get(key))
        .filter(|values| !values.is_empty());
    if let Some(first) = bound
        .and_then(|values| values.first().cloned())
        .or_else(|| {
            source_key
                .is_none()
                .then(|| state.choices.values().next().cloned())
                .flatten()
        })
    {
        normalized = normalized
            .replace("%CHOICE%", &first)
            .replace("%choice%", &first);
    }
    if let Some(list) = bound.map(|values| values.join(",")).or_else(|| {
        (source_key.is_none() && !state.choices.is_empty()).then(|| {
            state
                .choices
                .values()
                .cloned()
                .collect::<Vec<_>>()
                .join(",")
        })
    }) {
        normalized = normalized.replace("%LIST%", &list).replace("%list%", &list);
    }
    normalized
}

fn seed_weapon_bonus(
    pack_index: &PackEffectIndex,
    proficiencies: &mut BTreeSet<String>,
    value: &str,
) {
    let token = normalized(value);
    if token.is_empty() {
        return;
    }
    if let Some(kind) = token
        .strip_prefix("type=")
        .or_else(|| token.strip_prefix("type."))
    {
        let kind = kind.trim().to_string();
        proficiencies.insert(format!("type.{kind}"));
        if let Some(items) = pack_index.weapon_prof_by_type.get(&kind) {
            proficiencies.extend(items.iter().cloned());
        }
    } else {
        proficiencies.insert(token);
    }
}

pub(crate) fn normalized(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace(' ', "_")
}

fn grant_allowed(entity: &CompiledEntity, draft: &CharacterDraft, state: &EffectState) -> bool {
    entity
        .requirements
        .iter()
        .all(|predicate| predicate_holds(Some(predicate), draft, state))
}

fn structural_effect_skipped(
    category: EntityCategory,
    source_entity: Option<&pcgen_core::EntityId>,
    pack: &CompiledRulePack,
    target: &str,
) -> bool {
    if crate::native_overrides::structural_target_suppressed(source_entity, target) {
        return true;
    }
    let target = target.to_ascii_uppercase();
    match category {
        EntityCategory::Race => target.starts_with("STAT."),
        EntityCategory::Class | EntityCategory::ClassLevel => {
            if target.starts_with("STAT.") || target == "HP" {
                return true;
            }
            // Class BASEAB/BASE.SAVE is normally represented by the typed
            // progression table, so skip the raw BONUS to avoid double
            // counting.  Monster classes (Giant, Monstrous humanoid, ...)
            // have *no* progression table: their BAB/saves come only from
            // these formula BONUS tags, so they must be applied.
            let has_progression = source_entity
                .and_then(|id| class_progression_for(pack, &id.key))
                .is_some_and(class_progression_is_populated);
            (target.contains("BASEAB") || target.contains("BASE.")) && has_progression
        }
        // Equipment armor/shield AC is already represented by
        // EquipmentDefinition.armor_bonus; do not apply the raw BONUS twice.
        EntityCategory::Equipment => target.contains("AC") || target.contains("ARMOR"),
        _ => false,
    }
}

/// A progression is "populated" when it actually has table data.  Monster
/// classes can have an entry with empty vectors, which must be treated as
/// absent so their formula BONUS tags are applied instead.
fn class_progression_for<'a>(
    pack: &'a CompiledRulePack,
    entity_key: &str,
) -> Option<&'a pcgen_core::ClassProgression> {
    // Class-level entities carry keys such as `charlie_class#1`; the
    // progression is keyed by the class id only.
    let class_key = entity_key.split('#').next().unwrap_or(entity_key);
    let wanted = normalized(class_key);
    pack.progressions.get(class_key).or_else(|| {
        pack.progressions
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(class_key) || normalized(key) == wanted)
            .map(|(_, progression)| progression)
    })
}

/// The skills that count as class skills for this character (lowercased).
///
/// PCGen's `PlayerCharacter.isClassSkill(Skill)` returns true when *any* of the
/// character's classes lists the skill, and `SkillCostFacet` fills those lists
/// from the class `CSKILL:` tags — which is why this walks the effective class
/// levels rather than the character's spent ranks.
///
/// `CSKILL:TYPE=Craft` was lowered to the bare text `Craft`, losing the marker
/// that said "this is a type", so an entry that names a known skill type also
/// stands for every skill of that type.  Keeping the bare entry as well is
/// correct: a skill really can be named `Craft`.
///
/// Not modelled: the *global* `CSKILL:` / `CCSKILL:` that PCGen also accepts on
/// templates, races and abilities, and the `SERVESAS` skill imitators.
fn skill_type_index(pack: &CompiledRulePack) -> BTreeMap<String, Vec<String>> {
    let mut skill_types: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for definition in pack.skills.values() {
        // Universal selector for prerequisites such as Exemplar's any skill.
        skill_types
            .entry("all".into())
            .or_default()
            .extend([definition.id.clone(), definition.name.clone()]);
        for tag in &definition.type_tags {
            let entry = skill_types.entry(tag.to_ascii_lowercase()).or_default();
            entry.push(definition.id.clone());
            if !definition.name.is_empty() {
                entry.push(definition.name.clone());
            }
        }
    }
    skill_types
}
/// Shared class-skill expansion for prerequisites and character creation.
pub fn class_skill_names(pack: &CompiledRulePack, draft: &CharacterDraft) -> BTreeSet<String> {
    character_class_skills(pack, draft, &skill_type_index(pack), None)
}
/// Purchase cost belongs to the class whose level supplied the skill points;
/// the union across all classes instead governs the ordinary rank ceiling.
pub(crate) fn class_skill_names_for_class(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    class_id: &str,
) -> BTreeSet<String> {
    let mut isolated = draft.clone();
    for frame in &mut isolated.advancement {
        frame
            .lanes
            .retain(|lane| lane.class_id.eq_ignore_ascii_case(class_id));
    }
    isolated.advancement.retain(|frame| !frame.lanes.is_empty());
    character_class_skills(pack, &isolated, &skill_type_index(pack), None)
}
fn character_class_skills(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    skill_types: &BTreeMap<String, Vec<String>>,
    pack_index: Option<&PackEffectIndex>,
) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    let add = |entry: &str, names: &mut BTreeSet<String>| {
        // Class rows arrive with `TYPE=` already stripped, variant rows without,
        // so normalise both spellings here.
        let lowered = entry.trim().to_ascii_lowercase();
        let lower = lowered
            .strip_prefix("type=")
            .or_else(|| lowered.strip_prefix("type."))
            .unwrap_or(&lowered)
            .trim()
            .to_string();
        if lower.is_empty() {
            return;
        }
        if let Some(skills) = skill_types.get(&lower) {
            names.extend(skills.iter().map(|skill| skill.to_ascii_lowercase()));
        }
        names.insert(lower);
    };
    // Complete Champion p.60: choose one Knowledge skill as a permanent class skill.
    if draft.abilities.iter().any(|(category, name)| {
        category.eq_ignore_ascii_case("FEAT") && name.eq_ignore_ascii_case("Knowledge Devotion")
    }) {
        if let Some(skill) = draft.choices.get("knowledge_devotion_skill") {
            if skill.starts_with("Knowledge (")
                && pack
                    .skills
                    .keys()
                    .any(|known| known.eq_ignore_ascii_case(skill))
            {
                add(skill, &mut names);
            }
        }
    }
    if crate::divine_mind::magic_mantle_class_skill(draft) {
        add("Use Magic Device", &mut names);
    }
    for level in crate::engine::effective_class_levels(pack, draft) {
        let class_magic = match pack_index {
            Some(index) => crate::magic::class_magic_with_index(pack, index, &level.class_id),
            None => crate::magic::class_magic(pack, &level.class_id),
        };
        if let Some(m) = class_magic {
            for rule in m.choices.iter().filter(|r| r.at_level <= level.level) {
                if let Some(option) = draft
                    .choices
                    .get(&rule.key)
                    .and_then(|v| rule.options.iter().find(|o| &o.value == v))
                {
                    for skill in &option.class_skills {
                        add(skill, &mut names);
                    }
                }
            }
        }
        match class_progression_for(pack, &level.class_id) {
            Some(progression) => {
                for skill in &progression.class_skills {
                    if crate::spellthief::trickster_removes_class_skill(
                        draft,
                        &level.class_id,
                        skill,
                    ) {
                        continue;
                    }
                    add(skill, &mut names);
                }
            }
            None => {
                if let Some(class) = pack.classes.get(&level.class_id).or_else(|| {
                    pack.classes
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(&level.class_id))
                        .map(|(_, class)| class)
                }) {
                    for skill in &class.class_skills {
                        if crate::spellthief::trickster_removes_class_skill(
                            draft,
                            &level.class_id,
                            skill,
                        ) {
                            continue;
                        }
                        add(skill, &mut names);
                    }
                }
            }
        }
    }
    // An archetype or substitution level can swap a class skill in; PCGen's
    // `class_skills_for_lane` does the same, and only for variants that apply to
    // the lane's own class.
    for frame in &draft.advancement {
        for lane in &frame.lanes {
            for id in [
                lane.archetype.as_deref(),
                lane.substitution_level.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                let Some(variant) = find_variant(pack, id) else {
                    continue;
                };
                if variant
                    .applies_to
                    .as_deref()
                    .is_none_or(|applies| applies.eq_ignore_ascii_case(&lane.class_id))
                {
                    for skill in &variant.class_skills {
                        add(skill, &mut names);
                    }
                }
            }
        }
    }
    if draft.level_in_class("Cleric") > 0 && crate::cleric_faith::active(draft) {
        let mut domains = draft
            .domains
            .iter()
            .map(|domain| domain.to_ascii_lowercase())
            .collect::<BTreeSet<_>>();
        domains.extend(
            draft
                .advancement
                .iter()
                .flat_map(|frame| frame.lanes.iter())
                .filter(|lane| lane.class_id.eq_ignore_ascii_case("Cleric"))
                .flat_map(|lane| lane.domains.iter())
                .map(|domain| domain.to_ascii_lowercase()),
        );
        let has = |name: &str| {
            domains.iter().any(|id| {
                id.eq_ignore_ascii_case(name)
                    || pack
                        .domains
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(id))
                        .is_some_and(|(_, domain)| domain.name.eq_ignore_ascii_case(name))
            })
        };
        if has("Animal") || has("Plant") {
            add("Knowledge (nature)", &mut names);
        }
        if has("Travel") {
            add("Survival", &mut names);
        }
        if has("Trickery") {
            for skill in ["Bluff", "Disguise", "Hide"] {
                add(skill, &mut names);
            }
        }
        if has("Knowledge") {
            for skill in pack.skills.values().filter(|skill| {
                skill
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Knowledge"))
                    || skill.name.to_ascii_lowercase().starts_with("knowledge (")
            }) {
                add(&skill.name, &mut names);
            }
        }
    }
    names
}

fn find_variant<'a>(
    pack: &'a CompiledRulePack,
    id: &str,
) -> Option<&'a pcgen_core::VariantDefinition> {
    pack.variants.get(id).or_else(|| {
        pack.variants
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(id))
            .map(|(_, variant)| variant)
    })
}

fn class_progression_is_populated(progression: &pcgen_core::ClassProgression) -> bool {
    !progression.base_attack_bonus.is_empty()
        || !progression.fortitude.is_empty()
        || !progression.reflex.is_empty()
        || !progression.will.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_base_save_predicate_still_evaluates() {
        // `PRECHECKBASE` used to lower to `BaseSave`.  Packs written then still
        // have to answer, so the variant is kept alongside `Check`.
        let mut state = EffectState::default();
        state.base_saves.insert(SaveKind::Will, 3);
        let draft = CharacterDraft::default();
        assert!(predicate_holds(
            Some(&Predicate::BaseSave {
                save: "Will".to_string(),
                min: 2,
            }),
            &draft,
            &state
        ));
        assert!(!predicate_holds(
            Some(&Predicate::BaseSave {
                save: "Will".to_string(),
                min: 4,
            }),
            &draft,
            &state
        ));
    }

    #[test]
    fn pack_effect_index_never_returns_stale_data_across_clone_or_inplace_mutation() {
        let (mut pack_a, _) = pcgen_ir::lower_records(Some("35e".into()), Vec::new(), &[]);
        pack_a.classes.insert(
            "Fighter".into(),
            pcgen_core::domain::ClassDefinition::new("Fighter", "Fighter"),
        );

        let engine_a = crate::Engine::new(pack_a.clone());
        let first_idx = Arc::clone(engine_a.effect_index());
        assert!(Arc::ptr_eq(&first_idx, engine_a.effect_index()));

        // Cloning a warmed Engine shares the immutable Arc<PackEffectIndex>.
        let engine_a_clone = engine_a.clone();
        assert!(Arc::ptr_eq(&first_idx, engine_a_clone.effect_index()));

        // Extract pack, mutate class type_tags in-place without changing collection lengths
        // or first/last entity keys, and build a fresh Engine: must rebuild index cleanly.
        let mut pack_b = engine_a_clone.into_pack();
        if let Some(class_def) = pack_b.classes.get_mut("Fighter") {
            class_def.type_tags.push("ReloadProbeTag".to_string());
        }
        let engine_b = crate::Engine::new(pack_b);
        let idx_b = engine_b.effect_index();
        assert!(!Arc::ptr_eq(&first_idx, idx_b));
        assert!(idx_b
            .class_traits
            .values()
            .any(|t| t.type_tags.iter().any(|tag| tag == "reloadprobetag")));
        // Original engine_a remains completely unaffected.
        assert!(!engine_a
            .effect_index()
            .class_traits
            .values()
            .any(|t| t.type_tags.iter().any(|tag| tag == "reloadprobetag")));

        // Standalone apply_effects on a mutable CompiledRulePack also never sees stale data,
        // even when mutated in-place without changing collection lengths or entity keys.
        let draft = CharacterDraft::default();
        let before = apply_effects(&pack_a, &draft);
        assert!(!before
            .class_traits
            .values()
            .any(|t| t.type_tags.iter().any(|tag| tag == "inplacetag")));
        if let Some(class_def) = pack_a.classes.get_mut("Fighter") {
            class_def.type_tags.push("InPlaceTag".to_string());
        }
        let after = apply_effects(&pack_a, &draft);
        assert!(after
            .class_traits
            .values()
            .any(|t| t.type_tags.iter().any(|tag| tag == "inplacetag")));
    }
}
