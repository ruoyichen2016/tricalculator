//! Runtime state types and key-normalization helpers for effect evaluation.

use crate::snapshot::SnapshotDomain;
use pcgen_core::progression::SaveKind;
use pcgen_core::{CastingType, SpellPowerType};
use pcgen_formula::{Value as FormulaValue, VariableResolver};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypedBonus {
    pub target: String,
    pub value: i32,
    pub bonus_type: Option<String>,
    pub stack_key: Option<String>,
    pub source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PendingFormula {
    pub(super) target: String,
    pub(super) expression: String,
    pub(super) bonus_type: Option<String>,
    pub(super) stack_key: Option<String>,
    pub(super) source_key: Option<String>,
}

/// What a `PRECLASS` needs to know about a class.
#[derive(Debug, Clone, Default)]
pub struct ClassTraits {
    pub type_tags: Vec<String>,
    pub is_prestige: bool,
    pub is_monster: bool,
    pub is_psionic: bool,
    pub is_spellcaster: bool,
    pub spell_power: SpellPowerType,
}

/// What a `PREABILITY` needs to know about an ability.
#[derive(Debug, Clone, Default)]
pub struct AbilityTraits {
    pub name: String,
    pub category: String,
    pub types: Vec<String>,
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
    /// Diagnostics attributed to their originating [`SnapshotDomain`].
    pub domain_diagnostics: BTreeMap<SnapshotDomain, Vec<String>>,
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
    /// Lower-cased ancestry eligibility closure (`race_id`, `name`, `serves_as`, `species_family`, `counts_as`).
    pub race_counts_as: BTreeSet<String>,
    /// Resolved unified [`pcgen_core::creature_body::CreatureBody`] carrier.
    pub creature_body: Option<pcgen_core::creature_body::CreatureBody>,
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

impl EffectState {
    pub(crate) fn push_diagnostic(&mut self, domain: SnapshotDomain, message: impl Into<String>) {
        let message = message.into();
        if !self.diagnostics.contains(&message) {
            self.diagnostics.push(message.clone());
        }
        let bucket = self.domain_diagnostics.entry(domain).or_default();
        if !bucket.contains(&message) {
            bucket.push(message);
        }
    }

    pub(crate) fn extend_diagnostics(
        &mut self,
        domain: SnapshotDomain,
        messages: impl IntoIterator<Item = String>,
    ) {
        for message in messages {
            self.push_diagnostic(domain, message);
        }
    }

    pub(crate) fn report_formula<T>(
        &mut self,
        domain: SnapshotDomain,
        result: Result<T, pcgen_formula::FormulaError>,
    ) -> Option<T> {
        let mut local = Vec::new();
        let output = crate::derived::report(result, &mut local);
        self.extend_diagnostics(domain, local);
        output
    }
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

pub fn normalized(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace(' ', "_")
}

/// Fold a label for comparison: the data and the reference's category key names
/// disagree on case, spaces, underscores and hyphens.
pub(super) fn fold_key(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !matches!(ch, ' ' | '_' | '-'))
        .flat_map(char::to_lowercase)
        .collect()
}
