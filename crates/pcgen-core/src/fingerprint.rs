//! Deterministic fingerprints.
//!
//! The fingerprint is a stable, dependency-free FNV-1a 64-bit hash over an
//! explicitly structured, domain-separated canonical byte stream.  It is
//! intended for cache invalidation and provenance, not for security.
//!
//! Every enum is encoded via an exhaustive `match` and every semantic struct
//! via explicit field destructuring — zero `Debug` (`{:?}`) formatting is used
//! anywhere in this module — so rule-pack fingerprints are immune to Rust
//! toolchain `Debug` output changes or struct layout churn, and adding a new
//! enum variant or semantic field triggers a compile error instead of silently
//! dropping data from the digest.
//!
//! [`rules_fingerprint`] hashes the *semantic* content of a compiled rule
//! pack (entities, typed definitions, progressions, variants) in a
//! deterministic order.  Import coverage statistics and reporting-only tags
//! (`legacy_tags`, `unsupported_tags`) are deliberately excluded: changing
//! them must not invalidate a character cache.

use crate::build::{CoverageState, FeatureCoverage};
use crate::class_grant::{ClassGrant, GrantMode};
use crate::domain::{
    AttackProgression, BonusFeatTrack, ClassDefinition, ClassProgression, CompanionBonus,
    CompanionModDefinition, CreatureTraits, SpellPowerType,
};
use crate::identity::EntityId;
use crate::incarnum::{IncarnumClass, IncarnumLevel};
use crate::magic::{
    ArmorWeight, ArmoredCasting, BonusFeatGrant, BreathRule, ClassAbilityClassification,
    ClassAbilityKind, ClassChoiceOption, ClassChoiceRule, ClassMagic, DailyUseTier,
    DescriptorBonus, DetectionFeature, DomainAccess, Energy, FeatureFormula, FeatureLevel,
    FeatureResolution, LearningRule, LimitedSpellFeature, ListAccess, MetamagicCost,
    MetamagicFeature, MetamagicMode, ProficiencyGrant, SaveKind, SchoolChoice, ShieldWeight,
    SpellRule, SuddenGrant, TurningModeRule, VitalityEnergy, WingsFeature,
};
use crate::martial::{MartialClass, MartialLevel};
use crate::necromancy::DiseaseRule;
use crate::pact_binding::PactBindingClass;
use crate::psionics::{PsionicClass, PsionicRepertoireMode};
use crate::rational::Rational;
use crate::rules::{
    AbilityRef, AddedDomain, AlternateWeaponProfile, CampaignSpec, ClassSpec, CompiledEntity,
    DamageReduction, DamageReductionSpec, Effect, EffectAction, EffectPhase, EntityMetadata,
    ExchangeLevel, FactSpec, ItemSpec, Modifier, ModifierOperation, MovementSpec, NaturalAttack,
    Predicate, Provenance, RaceSpec, SaveSpec, SkillRequirement, SkillSpec, SpellDescriptorSpec,
    SpellSchoolSpec, SpellSchoolSubSpec, SpellTypeSpec, TemporaryValue, VisionSpec,
};
use crate::shadow_magic::ShadowMagicClass;
use crate::tactics::ChallengeMode;
use crate::truenaming::TruenamingClass;
use crate::variants::VariantDefinition;
use crate::vocab::EntityCategory;
use crate::warlock::{InvocationClass, InvocationGrade};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Streaming FNV-1a 64-bit hasher with explicit length-prefixed, domain-separated
/// canonical framing.
#[derive(Debug, Clone)]
pub struct FingerprintHasher {
    state: u64,
}

impl Default for FingerprintHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl FingerprintHasher {
    pub fn new() -> Self {
        Self { state: FNV_OFFSET }
    }

    /// Write a length-prefixed string part in the legacy decimal-prefixed format
    /// (`"<len>:<bytes>"`), preserving exact compatibility for [`hash_parts`] and
    /// [`stable_fingerprint`].
    pub fn write(&mut self, part: &str) {
        // Length-prefix each part so that ("ab", "c") and ("a", "bc") differ.
        self.write_decimal_len_prefix(part.len());
        self.write_raw(part.as_bytes());
    }

    fn write_decimal_len_prefix(&mut self, mut len: usize) {
        // Format decimal digits + ':' onto a stack buffer (no heap allocation).
        let mut buf = [0u8; 24];
        let mut idx = buf.len() - 1;
        buf[idx] = b':';
        if len == 0 {
            idx -= 1;
            buf[idx] = b'0';
        } else {
            while len > 0 {
                idx -= 1;
                buf[idx] = b'0' + (len % 10) as u8;
                len /= 10;
            }
        }
        self.write_raw(&buf[idx..]);
    }

    fn write_raw(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_byte(&mut self, byte: u8) {
        self.state ^= u64::from(byte);
        self.state = self.state.wrapping_mul(FNV_PRIME);
    }

    fn write_len(&mut self, len: usize) {
        // Cast to u64 little-endian so 32-bit and 64-bit targets agree byte-for-byte.
        self.write_raw(&(len as u64).to_le_bytes());
    }

    fn write_bytes_prefixed(&mut self, bytes: &[u8]) {
        self.write_len(bytes.len());
        self.write_raw(bytes);
    }

    /// Write a domain-separation tag.
    pub fn write_tag(&mut self, tag: &str) {
        self.write_byte(b'T');
        self.write_bytes_prefixed(tag.as_bytes());
    }

    /// Write a canonical UTF-8 string value.
    pub fn write_str(&mut self, value: &str) {
        self.write_byte(b'S');
        self.write_bytes_prefixed(value.as_bytes());
    }

    /// Write a canonical boolean value.
    pub fn write_bool(&mut self, value: bool) {
        self.write_byte(b'B');
        self.write_byte(u8::from(value));
    }

    /// Write a canonical `u32` (little-endian).
    pub fn write_u32(&mut self, value: u32) {
        self.write_byte(b'U');
        self.write_raw(&value.to_le_bytes());
    }

    /// Write a canonical `u64` (little-endian).
    pub fn write_u64(&mut self, value: u64) {
        self.write_byte(b'W');
        self.write_raw(&value.to_le_bytes());
    }

    /// Write a canonical `i32` (little-endian).
    pub fn write_i32(&mut self, value: i32) {
        self.write_byte(b'I');
        self.write_raw(&value.to_le_bytes());
    }

    /// Write a canonical `i64` (little-endian).
    pub fn write_i64(&mut self, value: i64) {
        self.write_byte(b'J');
        self.write_raw(&value.to_le_bytes());
    }

    /// Write a canonical normalized [`Rational`] (numerator and denominator as `i64` LE).
    pub fn write_rational(&mut self, value: Rational) {
        self.write_byte(b'Q');
        self.write_raw(&value.numerator().to_le_bytes());
        self.write_raw(&value.denominator().to_le_bytes());
    }

    fn begin_struct(&mut self, name: &str) {
        self.write_byte(b'<');
        self.write_bytes_prefixed(name.as_bytes());
    }

    fn end_struct(&mut self) {
        self.write_byte(b'>');
    }

    fn write_field(&mut self, name: &str) {
        self.write_byte(b'F');
        self.write_bytes_prefixed(name.as_bytes());
    }

    fn write_variant(&mut self, enum_name: &str, variant: &str) {
        self.write_byte(b'V');
        self.write_bytes_prefixed(enum_name.as_bytes());
        self.write_bytes_prefixed(variant.as_bytes());
    }

    fn write_option<T>(&mut self, opt: Option<&T>, encode: impl FnOnce(&mut Self, &T)) {
        match opt {
            None => self.write_byte(b'N'),
            Some(value) => {
                self.write_byte(b'P');
                encode(self, value);
            }
        }
    }

    fn write_slice<T>(&mut self, items: &[T], mut encode: impl FnMut(&mut Self, &T)) {
        self.write_byte(b'[');
        self.write_len(items.len());
        for item in items {
            encode(self, item);
        }
        self.write_byte(b']');
    }

    fn write_set<T>(&mut self, items: &BTreeSet<T>, mut encode: impl FnMut(&mut Self, &T)) {
        self.write_byte(b'{');
        self.write_len(items.len());
        for item in items {
            encode(self, item);
        }
        self.write_byte(b'}');
    }

    fn write_map<K, V>(
        &mut self,
        map: &BTreeMap<K, V>,
        mut encode_key: impl FnMut(&mut Self, &K),
        mut encode_value: impl FnMut(&mut Self, &V),
    ) {
        self.write_byte(b'M');
        self.write_len(map.len());
        for (key, value) in map {
            encode_key(self, key);
            encode_value(self, value);
        }
        self.write_byte(b'E');
    }

    fn write_str_slice(&mut self, items: &[String]) {
        self.write_slice(items, |h, s| h.write_str(s));
    }

    fn write_opt_str(&mut self, value: Option<&String>) {
        self.write_option(value, |h, s| h.write_str(s));
    }

    fn write_opt_u32(&mut self, value: Option<u32>) {
        self.write_option(value.as_ref(), |h, &v| h.write_u32(v));
    }

    fn write_opt_i32(&mut self, value: Option<i32>) {
        self.write_option(value.as_ref(), |h, &v| h.write_i32(v));
    }

    fn write_str_map(&mut self, map: &BTreeMap<String, String>) {
        self.write_map(map, |h, k| h.write_str(k), |h, v| h.write_str(v));
    }

    fn write_str_u32_map(&mut self, map: &BTreeMap<String, u32>) {
        self.write_map(map, |h, k| h.write_str(k), |h, &v| h.write_u32(v));
    }

    fn finish_u64(self) -> u64 {
        self.state
    }

    pub fn finish(self) -> String {
        format!("fnv1a64:{:016x}", self.state)
    }
}

/// Hash an ordered list of string parts into a stable fingerprint string.
pub fn hash_parts(parts: &[String]) -> String {
    let mut hasher = FingerprintHasher::new();
    for part in parts {
        hasher.write(part);
    }
    hasher.finish()
}

/// Hash an ordered list of string slices into a stable fingerprint string.
pub fn stable_fingerprint<I, S>(parts: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut hasher = FingerprintHasher::new();
    for part in parts {
        hasher.write(part.as_ref());
    }
    hasher.finish()
}

/// Canonical, `Debug`-free fingerprint of a single [`CompanionModDefinition`] row.
///
/// Used by `pcgen-ir` when computing the typed definitions digest so companion
/// modifier rows never depend on Rust `Debug` formatting.
pub fn companion_mod_fingerprint(row: &CompanionModDefinition) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/companion-mod/v1");
    write_companion_mod(&mut hasher, row);
    hasher.finish()
}

// ---------------------------------------------------------------------------
// Core identity & vocabulary encoders
// ---------------------------------------------------------------------------

fn write_entity_id(hasher: &mut FingerprintHasher, id: &EntityId) {
    let EntityId {
        ruleset,
        source,
        entity_type,
        key,
    } = id;
    hasher.begin_struct("EntityId");
    hasher.write_field("ruleset");
    hasher.write_str(ruleset);
    hasher.write_field("source");
    hasher.write_str(source);
    hasher.write_field("entity_type");
    hasher.write_str(entity_type);
    hasher.write_field("key");
    hasher.write_str(key);
    hasher.end_struct();
}

fn write_entity_category(hasher: &mut FingerprintHasher, category: &EntityCategory) {
    match category {
        EntityCategory::Race => hasher.write_variant("EntityCategory", "Race"),
        EntityCategory::Class => hasher.write_variant("EntityCategory", "Class"),
        EntityCategory::ClassLevel => hasher.write_variant("EntityCategory", "ClassLevel"),
        EntityCategory::Skill => hasher.write_variant("EntityCategory", "Skill"),
        EntityCategory::Spell => hasher.write_variant("EntityCategory", "Spell"),
        EntityCategory::Equipment => hasher.write_variant("EntityCategory", "Equipment"),
        EntityCategory::EquipmentModifier => {
            hasher.write_variant("EntityCategory", "EquipmentModifier")
        }
        EntityCategory::Ability => hasher.write_variant("EntityCategory", "Ability"),
        EntityCategory::AbilityCategory => {
            hasher.write_variant("EntityCategory", "AbilityCategory")
        }
        EntityCategory::Feat => hasher.write_variant("EntityCategory", "Feat"),
        EntityCategory::Template => hasher.write_variant("EntityCategory", "Template"),
        EntityCategory::Deity => hasher.write_variant("EntityCategory", "Deity"),
        EntityCategory::Domain => hasher.write_variant("EntityCategory", "Domain"),
        EntityCategory::CompanionMod => hasher.write_variant("EntityCategory", "CompanionMod"),
        EntityCategory::Kit => hasher.write_variant("EntityCategory", "Kit"),
        EntityCategory::Language => hasher.write_variant("EntityCategory", "Language"),
        EntityCategory::Alignment => hasher.write_variant("EntityCategory", "Alignment"),
        EntityCategory::Size => hasher.write_variant("EntityCategory", "Size"),
        EntityCategory::Stat => hasher.write_variant("EntityCategory", "Stat"),
        EntityCategory::Save => hasher.write_variant("EntityCategory", "Save"),
        EntityCategory::WeaponProf => hasher.write_variant("EntityCategory", "WeaponProf"),
        EntityCategory::ArmorProf => hasher.write_variant("EntityCategory", "ArmorProf"),
        EntityCategory::ShieldProf => hasher.write_variant("EntityCategory", "ShieldProf"),
        EntityCategory::DataControl => hasher.write_variant("EntityCategory", "DataControl"),
        EntityCategory::GlobalModifier => hasher.write_variant("EntityCategory", "GlobalModifier"),
        EntityCategory::Dynamic => hasher.write_variant("EntityCategory", "Dynamic"),
        EntityCategory::DataTable => hasher.write_variant("EntityCategory", "DataTable"),
        EntityCategory::BioSet => hasher.write_variant("EntityCategory", "BioSet"),
        EntityCategory::Other(value) => {
            hasher.write_variant("EntityCategory", "Other");
            hasher.write_str(value);
        }
    }
}

fn write_provenance(hasher: &mut FingerprintHasher, provenance: &Provenance) {
    let Provenance {
        source,
        line,
        rule_id,
        reason,
    } = provenance;
    hasher.begin_struct("Provenance");
    hasher.write_field("source");
    hasher.write_str(source);
    hasher.write_field("line");
    hasher.write_opt_u32(*line);
    hasher.write_field("rule_id");
    hasher.write_opt_str(rule_id.as_ref());
    hasher.write_field("reason");
    hasher.write_str(reason);
    hasher.end_struct();
}

// ---------------------------------------------------------------------------
// Predicate & prerequisite spec encoders
// ---------------------------------------------------------------------------

fn write_skill_requirement(hasher: &mut FingerprintHasher, req: &SkillRequirement) {
    let SkillRequirement {
        name,
        is_type,
        min_ranks,
    } = req;
    hasher.begin_struct("SkillRequirement");
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("is_type");
    hasher.write_bool(*is_type);
    hasher.write_field("min_ranks");
    hasher.write_u32(*min_ranks);
    hasher.end_struct();
}

fn write_skill_spec(hasher: &mut FingerprintHasher, spec: &SkillSpec) {
    let SkillSpec { name, is_type } = spec;
    hasher.begin_struct("SkillSpec");
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("is_type");
    hasher.write_bool(*is_type);
    hasher.end_struct();
}

fn write_save_spec(hasher: &mut FingerprintHasher, spec: &SaveSpec) {
    let SaveSpec { save, min } = spec;
    hasher.begin_struct("SaveSpec");
    hasher.write_field("save");
    hasher.write_str(save);
    hasher.write_field("min");
    hasher.write_i32(*min);
    hasher.end_struct();
}

fn write_item_spec(hasher: &mut FingerprintHasher, spec: &ItemSpec) {
    match spec {
        ItemSpec::Name(name) => {
            hasher.write_variant("ItemSpec", "Name");
            hasher.write_str(name);
        }
        ItemSpec::Types(types) => {
            hasher.write_variant("ItemSpec", "Types");
            hasher.write_str_slice(types);
        }
        ItemSpec::BaseItem(name) => {
            hasher.write_variant("ItemSpec", "BaseItem");
            hasher.write_str(name);
        }
        ItemSpec::WieldCategory(category) => {
            hasher.write_variant("ItemSpec", "WieldCategory");
            hasher.write_str(category);
        }
    }
}

fn write_vision_spec(hasher: &mut FingerprintHasher, spec: &VisionSpec) {
    let VisionSpec { kind, min_distance } = spec;
    hasher.begin_struct("VisionSpec");
    hasher.write_field("kind");
    hasher.write_str(kind);
    hasher.write_field("min_distance");
    hasher.write_opt_u32(*min_distance);
    hasher.end_struct();
}

fn write_class_spec(hasher: &mut FingerprintHasher, spec: &ClassSpec) {
    match spec {
        ClassSpec::Class {
            class_id,
            min_level,
        } => {
            hasher.write_variant("ClassSpec", "Class");
            hasher.write_field("class_id");
            hasher.write_str(class_id);
            hasher.write_field("min_level");
            hasher.write_u32(*min_level);
        }
        ClassSpec::Type {
            type_tag,
            min_level,
        } => {
            hasher.write_variant("ClassSpec", "Type");
            hasher.write_field("type_tag");
            hasher.write_str(type_tag);
            hasher.write_field("min_level");
            hasher.write_u32(*min_level);
        }
        ClassSpec::Spellcaster { kind, min_level } => {
            hasher.write_variant("ClassSpec", "Spellcaster");
            hasher.write_field("kind");
            hasher.write_opt_str(kind.as_ref());
            hasher.write_field("min_level");
            hasher.write_u32(*min_level);
        }
        ClassSpec::Any { min_level } => {
            hasher.write_variant("ClassSpec", "Any");
            hasher.write_field("min_level");
            hasher.write_u32(*min_level);
        }
    }
}

fn write_ability_ref(hasher: &mut FingerprintHasher, ability_ref: &AbilityRef) {
    match ability_ref {
        AbilityRef::Name(name) => {
            hasher.write_variant("AbilityRef", "Name");
            hasher.write_str(name);
        }
        AbilityRef::Type(type_tag) => {
            hasher.write_variant("AbilityRef", "Type");
            hasher.write_str(type_tag);
        }
    }
}

fn write_race_spec(hasher: &mut FingerprintHasher, spec: &RaceSpec) {
    match spec {
        RaceSpec::Name(value) => {
            hasher.write_variant("RaceSpec", "Name");
            hasher.write_str(value);
        }
        RaceSpec::Pattern(value) => {
            hasher.write_variant("RaceSpec", "Pattern");
            hasher.write_str(value);
        }
        RaceSpec::TypeTag(value) => {
            hasher.write_variant("RaceSpec", "TypeTag");
            hasher.write_str(value);
        }
        RaceSpec::CreatureType(value) => {
            hasher.write_variant("RaceSpec", "CreatureType");
            hasher.write_str(value);
        }
        RaceSpec::Subtype(value) => {
            hasher.write_variant("RaceSpec", "Subtype");
            hasher.write_str(value);
        }
    }
}

fn write_spell_type_spec(hasher: &mut FingerprintHasher, spec: &SpellTypeSpec) {
    let SpellTypeSpec {
        spell_type,
        min_level,
    } = spec;
    hasher.begin_struct("SpellTypeSpec");
    hasher.write_field("spell_type");
    hasher.write_opt_str(spell_type.as_ref());
    hasher.write_field("min_level");
    hasher.write_u32(*min_level);
    hasher.end_struct();
}

fn write_spell_descriptor_spec(hasher: &mut FingerprintHasher, spec: &SpellDescriptorSpec) {
    let SpellDescriptorSpec {
        descriptor,
        min_level,
    } = spec;
    hasher.begin_struct("SpellDescriptorSpec");
    hasher.write_field("descriptor");
    hasher.write_str(descriptor);
    hasher.write_field("min_level");
    hasher.write_u32(*min_level);
    hasher.end_struct();
}

fn write_spell_school_sub_spec(hasher: &mut FingerprintHasher, spec: &SpellSchoolSubSpec) {
    let SpellSchoolSubSpec {
        subschool,
        min_level,
    } = spec;
    hasher.begin_struct("SpellSchoolSubSpec");
    hasher.write_field("subschool");
    hasher.write_str(subschool);
    hasher.write_field("min_level");
    hasher.write_u32(*min_level);
    hasher.end_struct();
}

fn write_movement_spec(hasher: &mut FingerprintHasher, spec: &MovementSpec) {
    let MovementSpec { mode, feet } = spec;
    hasher.begin_struct("MovementSpec");
    hasher.write_field("mode");
    hasher.write_str(mode);
    hasher.write_field("feet");
    hasher.write_u32(*feet);
    hasher.end_struct();
}

fn write_spell_school_spec(hasher: &mut FingerprintHasher, spec: &SpellSchoolSpec) {
    let SpellSchoolSpec { school, min_level } = spec;
    hasher.begin_struct("SpellSchoolSpec");
    hasher.write_field("school");
    hasher.write_str(school);
    hasher.write_field("min_level");
    hasher.write_u32(*min_level);
    hasher.end_struct();
}

fn write_damage_reduction_spec(hasher: &mut FingerprintHasher, spec: &DamageReductionSpec) {
    let DamageReductionSpec { kind, min } = spec;
    hasher.begin_struct("DamageReductionSpec");
    hasher.write_field("kind");
    hasher.write_str(kind);
    hasher.write_field("min");
    hasher.write_i32(*min);
    hasher.end_struct();
}

fn write_fact_spec(hasher: &mut FingerprintHasher, spec: &FactSpec) {
    let FactSpec { name, value } = spec;
    hasher.begin_struct("FactSpec");
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("value");
    hasher.write_str(value);
    hasher.end_struct();
}

fn write_campaign_spec(hasher: &mut FingerprintHasher, spec: &CampaignSpec) {
    match spec {
        CampaignSpec::Key(value) => {
            hasher.write_variant("CampaignSpec", "Key");
            hasher.write_str(value);
        }
        CampaignSpec::BookType(value) => {
            hasher.write_variant("CampaignSpec", "BookType");
            hasher.write_str(value);
        }
        CampaignSpec::Includes(value) => {
            hasher.write_variant("CampaignSpec", "Includes");
            hasher.write_str(value);
        }
        CampaignSpec::IncludesBookType(value) => {
            hasher.write_variant("CampaignSpec", "IncludesBookType");
            hasher.write_str(value);
        }
    }
}

fn write_predicate(hasher: &mut FingerprintHasher, predicate: &Predicate) {
    match predicate {
        Predicate::Always => hasher.write_variant("Predicate", "Always"),
        Predicate::Unsupported { raw } => {
            hasher.write_variant("Predicate", "Unsupported");
            hasher.write_field("raw");
            hasher.write_str(raw);
        }
        Predicate::ActiveState { states } => {
            hasher.write_variant("Predicate", "ActiveState");
            hasher.write_field("states");
            hasher.write_str_slice(states);
        }
        Predicate::All(items) => {
            hasher.write_variant("Predicate", "All");
            hasher.write_slice(items, write_predicate);
        }
        Predicate::Any(items) => {
            hasher.write_variant("Predicate", "Any");
            hasher.write_slice(items, write_predicate);
        }
        Predicate::Not(inner) => {
            hasher.write_variant("Predicate", "Not");
            write_predicate(hasher, inner);
        }
        Predicate::Stat { stat, min, max } => {
            hasher.write_variant("Predicate", "Stat");
            hasher.write_field("stat");
            hasher.write_str(stat);
            hasher.write_field("min");
            hasher.write_opt_i32(*min);
            hasher.write_field("max");
            hasher.write_opt_i32(*max);
        }
        Predicate::HasEntity { entity } => {
            hasher.write_variant("Predicate", "HasEntity");
            hasher.write_field("entity");
            write_entity_id(hasher, entity);
        }
        Predicate::Variable { name, min, max } => {
            hasher.write_variant("Predicate", "Variable");
            hasher.write_field("name");
            hasher.write_str(name);
            hasher.write_field("min");
            hasher.write_opt_i32(*min);
            hasher.write_field("max");
            hasher.write_opt_i32(*max);
        }
        Predicate::SkillRanks { specs, min_count } => {
            hasher.write_variant("Predicate", "SkillRanks");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_skill_requirement);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::HighestClassBab { min } => {
            hasher.write_variant("Predicate", "HighestClassBab");
            hasher.write_field("min");
            hasher.write_i32(*min);
        }
        Predicate::SkillTotal { specs, total } => {
            hasher.write_variant("Predicate", "SkillTotal");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_skill_spec);
            hasher.write_field("total");
            hasher.write_i32(*total);
        }
        Predicate::ClassSkill { specs, min_count } => {
            hasher.write_variant("Predicate", "ClassSkill");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_skill_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::Alignment { allowed } => {
            hasher.write_variant("Predicate", "Alignment");
            hasher.write_field("allowed");
            hasher.write_str_slice(allowed);
        }
        Predicate::DeityAlignment { allowed } => {
            hasher.write_variant("Predicate", "DeityAlignment");
            hasher.write_field("allowed");
            hasher.write_str_slice(allowed);
        }
        Predicate::CharacterLevel { min, max } => {
            hasher.write_variant("Predicate", "CharacterLevel");
            hasher.write_field("min");
            hasher.write_opt_u32(*min);
            hasher.write_field("max");
            hasher.write_opt_u32(*max);
        }
        Predicate::CharacterClassLevel { min, max } => {
            hasher.write_variant("Predicate", "CharacterClassLevel");
            hasher.write_field("min");
            hasher.write_opt_u32(*min);
            hasher.write_field("max");
            hasher.write_opt_u32(*max);
        }
        Predicate::TotalBab { min } => {
            hasher.write_variant("Predicate", "TotalBab");
            hasher.write_field("min");
            hasher.write_u32(*min);
        }
        Predicate::BaseSave { save, min } => {
            hasher.write_variant("Predicate", "BaseSave");
            hasher.write_field("save");
            hasher.write_str(save);
            hasher.write_field("min");
            hasher.write_i32(*min);
        }
        Predicate::Check {
            base,
            specs,
            min_count,
        } => {
            hasher.write_variant("Predicate", "Check");
            hasher.write_field("base");
            hasher.write_bool(*base);
            hasher.write_field("specs");
            hasher.write_slice(specs, write_save_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::HasTag { tag } => {
            hasher.write_variant("Predicate", "HasTag");
            hasher.write_field("tag");
            hasher.write_str(tag);
        }
        Predicate::SizeAtLeast { size } => {
            hasher.write_variant("Predicate", "SizeAtLeast");
            hasher.write_field("size");
            hasher.write_str(size);
        }
        Predicate::SizeAtMost { size } => {
            hasher.write_variant("Predicate", "SizeAtMost");
            hasher.write_field("size");
            hasher.write_str(size);
        }
        Predicate::Item { specs, min_count } => {
            hasher.write_variant("Predicate", "Item");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_item_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::ReachAtLeast { feet } => {
            hasher.write_variant("Predicate", "ReachAtLeast");
            hasher.write_field("feet");
            hasher.write_i32(*feet);
        }
        Predicate::ReachAtMost { feet } => {
            hasher.write_variant("Predicate", "ReachAtMost");
            hasher.write_field("feet");
            hasher.write_i32(*feet);
        }
        Predicate::LegsAtLeast { count } => {
            hasher.write_variant("Predicate", "LegsAtLeast");
            hasher.write_field("count");
            hasher.write_u32(*count);
        }
        Predicate::LegsAtMost { count } => {
            hasher.write_variant("Predicate", "LegsAtMost");
            hasher.write_field("count");
            hasher.write_u32(*count);
        }
        Predicate::RuleEnabled { rule } => {
            hasher.write_variant("Predicate", "RuleEnabled");
            hasher.write_field("rule");
            hasher.write_str(rule);
        }
        Predicate::AtLeast { n, items } => {
            hasher.write_variant("Predicate", "AtLeast");
            hasher.write_field("n");
            hasher.write_u32(*n);
            hasher.write_field("items");
            hasher.write_slice(items, write_predicate);
        }
        Predicate::RaceType { type_tag } => {
            hasher.write_variant("Predicate", "RaceType");
            hasher.write_field("type_tag");
            hasher.write_str(type_tag);
        }
        Predicate::SpellResistance { min, max } => {
            hasher.write_variant("Predicate", "SpellResistance");
            hasher.write_field("min");
            hasher.write_opt_i32(*min);
            hasher.write_field("max");
            hasher.write_opt_i32(*max);
        }
        Predicate::Vision { specs, min_count } => {
            hasher.write_variant("Predicate", "Vision");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_vision_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::Gender { prefix } => {
            hasher.write_variant("Predicate", "Gender");
            hasher.write_field("prefix");
            hasher.write_str(prefix);
        }
        Predicate::Region { prefix } => {
            hasher.write_variant("Predicate", "Region");
            hasher.write_field("prefix");
            hasher.write_str(prefix);
        }
        Predicate::ClassRequirement { specs, min_count } => {
            hasher.write_variant("Predicate", "ClassRequirement");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_class_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::AbilityRequirement {
            category,
            wanted,
            excluded,
            min_count,
        } => {
            hasher.write_variant("Predicate", "AbilityRequirement");
            hasher.write_field("category");
            hasher.write_str(category);
            hasher.write_field("wanted");
            hasher.write_slice(wanted, write_ability_ref);
            hasher.write_field("excluded");
            hasher.write_str_slice(excluded);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::RaceMatches { specs, min_count } => {
            hasher.write_variant("Predicate", "RaceMatches");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_race_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::AgeCategory { category } => {
            hasher.write_variant("Predicate", "AgeCategory");
            hasher.write_field("category");
            hasher.write_str(category);
        }
        Predicate::SpellcastingLevel { level, scope } => {
            hasher.write_variant("Predicate", "SpellcastingLevel");
            hasher.write_field("level");
            hasher.write_u32(*level);
            hasher.write_field("scope");
            hasher.write_str(scope);
        }
        Predicate::SpellType { specs, count } => {
            hasher.write_variant("Predicate", "SpellType");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_spell_type_spec);
            hasher.write_field("count");
            hasher.write_u32(*count);
        }
        Predicate::HasSpellbook => hasher.write_variant("Predicate", "HasSpellbook"),
        Predicate::SpellDescriptor { specs, count } => {
            hasher.write_variant("Predicate", "SpellDescriptor");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_spell_descriptor_spec);
            hasher.write_field("count");
            hasher.write_u32(*count);
        }
        Predicate::SpellSchoolSub { specs, count } => {
            hasher.write_variant("Predicate", "SpellSchoolSub");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_spell_school_sub_spec);
            hasher.write_field("count");
            hasher.write_u32(*count);
        }
        Predicate::HasSpellType { spell_type } => {
            hasher.write_variant("Predicate", "HasSpellType");
            hasher.write_field("spell_type");
            hasher.write_str(spell_type);
        }
        Predicate::CastingTypeIs { prepared } => {
            hasher.write_variant("Predicate", "CastingTypeIs");
            hasher.write_field("prepared");
            hasher.write_bool(*prepared);
        }
        Predicate::TemplateCount { names, min_count } => {
            hasher.write_variant("Predicate", "TemplateCount");
            hasher.write_field("names");
            hasher.write_set(names, |h, s| h.write_str(s));
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::HandsAtLeast { count } => {
            hasher.write_variant("Predicate", "HandsAtLeast");
            hasher.write_field("count");
            hasher.write_u32(*count);
        }
        Predicate::HandsAtMost { count } => {
            hasher.write_variant("Predicate", "HandsAtMost");
            hasher.write_field("count");
            hasher.write_u32(*count);
        }
        Predicate::MovementAtLeast { mode, feet } => {
            hasher.write_variant("Predicate", "MovementAtLeast");
            hasher.write_field("mode");
            hasher.write_str(mode);
            hasher.write_field("feet");
            hasher.write_u32(*feet);
        }
        Predicate::MovementCount { min_count, specs } => {
            hasher.write_variant("Predicate", "MovementCount");
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
            hasher.write_field("specs");
            hasher.write_slice(specs, write_movement_spec);
        }
        Predicate::Equipped {
            slot,
            values,
            specs,
            min_count,
        } => {
            hasher.write_variant("Predicate", "Equipped");
            hasher.write_field("slot");
            hasher.write_str(slot);
            hasher.write_field("values");
            hasher.write_str_slice(values);
            hasher.write_field("specs");
            hasher.write_slice(specs, write_item_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::WeaponProf { names } => {
            hasher.write_variant("Predicate", "WeaponProf");
            hasher.write_field("names");
            hasher.write_str_slice(names);
        }
        Predicate::Wield { categories } => {
            hasher.write_variant("Predicate", "Wield");
            hasher.write_field("categories");
            hasher.write_str_slice(categories);
        }
        Predicate::Domain { names } => {
            hasher.write_variant("Predicate", "Domain");
            hasher.write_field("names");
            hasher.write_str_slice(names);
        }
        Predicate::Deity { names, min_count } => {
            hasher.write_variant("Predicate", "Deity");
            hasher.write_field("names");
            hasher.write_set(names, |h, s| h.write_str(s));
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::HitDice { min, max } => {
            hasher.write_variant("Predicate", "HitDice");
            hasher.write_field("min");
            hasher.write_opt_u32(*min);
            hasher.write_field("max");
            hasher.write_opt_u32(*max);
        }
        Predicate::VariableCompare {
            left,
            right,
            greater,
            strict,
        } => {
            hasher.write_variant("Predicate", "VariableCompare");
            hasher.write_field("left");
            hasher.write_str(left);
            hasher.write_field("right");
            hasher.write_str(right);
            hasher.write_field("greater");
            hasher.write_bool(*greater);
            hasher.write_field("strict");
            hasher.write_bool(*strict);
        }
        Predicate::VariableEquals {
            left,
            right,
            equals,
        } => {
            hasher.write_variant("Predicate", "VariableEquals");
            hasher.write_field("left");
            hasher.write_str(left);
            hasher.write_field("right");
            hasher.write_str(right);
            hasher.write_field("equals");
            hasher.write_bool(*equals);
        }
        Predicate::ArmorType { types } => {
            hasher.write_variant("Predicate", "ArmorType");
            hasher.write_field("types");
            hasher.write_str_slice(types);
        }
        Predicate::ArmorProf { categories } => {
            hasher.write_variant("Predicate", "ArmorProf");
            hasher.write_field("categories");
            hasher.write_str_slice(categories);
        }
        Predicate::ShieldProf { categories } => {
            hasher.write_variant("Predicate", "ShieldProf");
            hasher.write_field("categories");
            hasher.write_str_slice(categories);
        }
        Predicate::KnownSpell { names } => {
            hasher.write_variant("Predicate", "KnownSpell");
            hasher.write_field("names");
            hasher.write_str_slice(names);
        }
        Predicate::SpellSchoolLevel { entries } => {
            hasher.write_variant("Predicate", "SpellSchoolLevel");
            hasher.write_field("entries");
            hasher.write_slice(entries, |h, (school, level)| {
                h.write_str(school);
                h.write_u32(*level);
            });
        }
        Predicate::SpellSchool { specs, count } => {
            hasher.write_variant("Predicate", "SpellSchool");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_spell_school_spec);
            hasher.write_field("count");
            hasher.write_u32(*count);
        }
        Predicate::DamageReduction { specs, min_count } => {
            hasher.write_variant("Predicate", "DamageReduction");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_damage_reduction_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::Fact {
            location,
            specs,
            min_count,
        } => {
            hasher.write_variant("Predicate", "Fact");
            hasher.write_field("location");
            hasher.write_str(location);
            hasher.write_field("specs");
            hasher.write_slice(specs, write_fact_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::SpecialAbility {
            prefixes,
            min_count,
        } => {
            hasher.write_variant("Predicate", "SpecialAbility");
            hasher.write_field("prefixes");
            hasher.write_str_slice(prefixes);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::CharacterType { types, min_count } => {
            hasher.write_variant("Predicate", "CharacterType");
            hasher.write_field("types");
            hasher.write_str_slice(types);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::Campaign { specs, min_count } => {
            hasher.write_variant("Predicate", "Campaign");
            hasher.write_field("specs");
            hasher.write_slice(specs, write_campaign_spec);
            hasher.write_field("min_count");
            hasher.write_u32(*min_count);
        }
        Predicate::Subclass { names } => {
            hasher.write_variant("Predicate", "Subclass");
            hasher.write_field("names");
            hasher.write_str_slice(names);
        }
        Predicate::Language { names } => {
            hasher.write_variant("Predicate", "Language");
            hasher.write_field("names");
            hasher.write_str_slice(names);
        }
    }
}

// ---------------------------------------------------------------------------
// Effect, modifier & action encoders
// ---------------------------------------------------------------------------

fn write_effect_phase(hasher: &mut FingerprintHasher, phase: EffectPhase) {
    match phase {
        EffectPhase::Base => hasher.write_variant("EffectPhase", "Base"),
        EffectPhase::Race => hasher.write_variant("EffectPhase", "Race"),
        EffectPhase::Class => hasher.write_variant("EffectPhase", "Class"),
        EffectPhase::Template => hasher.write_variant("EffectPhase", "Template"),
        EffectPhase::Feat => hasher.write_variant("EffectPhase", "Feat"),
        EffectPhase::Ability => hasher.write_variant("EffectPhase", "Ability"),
        EffectPhase::Equipment => hasher.write_variant("EffectPhase", "Equipment"),
        EffectPhase::Faith => hasher.write_variant("EffectPhase", "Faith"),
        EffectPhase::Global => hasher.write_variant("EffectPhase", "Global"),
        EffectPhase::Final => hasher.write_variant("EffectPhase", "Final"),
    }
}

fn write_modifier_operation(hasher: &mut FingerprintHasher, op: &ModifierOperation) {
    match op {
        ModifierOperation::Add => hasher.write_variant("ModifierOperation", "Add"),
        ModifierOperation::Set => hasher.write_variant("ModifierOperation", "Set"),
        ModifierOperation::Replace => hasher.write_variant("ModifierOperation", "Replace"),
        ModifierOperation::Min => hasher.write_variant("ModifierOperation", "Min"),
        ModifierOperation::Max => hasher.write_variant("ModifierOperation", "Max"),
        ModifierOperation::Multiply => hasher.write_variant("ModifierOperation", "Multiply"),
    }
}

fn write_modifier(hasher: &mut FingerprintHasher, modifier: &Modifier) {
    let Modifier {
        target,
        operation,
        value,
        bonus_type,
        stack_key,
        condition,
        source,
    } = modifier;
    hasher.begin_struct("Modifier");
    hasher.write_field("target");
    hasher.write_str(target);
    hasher.write_field("operation");
    write_modifier_operation(hasher, operation);
    hasher.write_field("value");
    hasher.write_rational(*value);
    hasher.write_field("bonus_type");
    hasher.write_opt_str(bonus_type.as_ref());
    hasher.write_field("stack_key");
    hasher.write_opt_str(stack_key.as_ref());
    hasher.write_field("condition");
    hasher.write_option(condition.as_ref(), write_predicate);
    hasher.write_field("source");
    write_provenance(hasher, source);
    hasher.end_struct();
}

fn write_effect_action(hasher: &mut FingerprintHasher, action: &EffectAction) {
    match action {
        EffectAction::Modify { modifier } => {
            hasher.write_variant("EffectAction", "Modify");
            hasher.write_field("modifier");
            write_modifier(hasher, modifier);
        }
        EffectAction::ModifyFormula {
            target,
            expression,
            bonus_type,
            stack_key,
            condition,
            source,
        } => {
            hasher.write_variant("EffectAction", "ModifyFormula");
            hasher.write_field("target");
            hasher.write_str(target);
            hasher.write_field("expression");
            hasher.write_str(expression);
            hasher.write_field("bonus_type");
            hasher.write_opt_str(bonus_type.as_ref());
            hasher.write_field("stack_key");
            hasher.write_opt_str(stack_key.as_ref());
            hasher.write_field("condition");
            hasher.write_option(condition.as_ref(), write_predicate);
            hasher.write_field("source");
            write_provenance(hasher, source);
        }
        EffectAction::ModifyVariable {
            names,
            expression,
            bonus_type,
            stack_key,
            condition,
            source,
        } => {
            hasher.write_variant("EffectAction", "ModifyVariable");
            hasher.write_field("names");
            hasher.write_str_slice(names);
            hasher.write_field("expression");
            hasher.write_str(expression);
            hasher.write_field("bonus_type");
            hasher.write_opt_str(bonus_type.as_ref());
            hasher.write_field("stack_key");
            hasher.write_opt_str(stack_key.as_ref());
            hasher.write_field("condition");
            hasher.write_option(condition.as_ref(), write_predicate);
            hasher.write_field("source");
            write_provenance(hasher, source);
        }
        EffectAction::Grant {
            entity,
            ignore_prerequisites,
        } => {
            hasher.write_variant("EffectAction", "Grant");
            hasher.write_field("entity");
            write_entity_id(hasher, entity);
            hasher.write_field("ignore_prerequisites");
            hasher.write_bool(*ignore_prerequisites);
        }
        EffectAction::GrantByType { category, type_tag } => {
            hasher.write_variant("EffectAction", "GrantByType");
            hasher.write_field("category");
            hasher.write_str(category);
            hasher.write_field("type_tag");
            hasher.write_str(type_tag);
        }
        EffectAction::GrantTag { tag } => {
            hasher.write_variant("EffectAction", "GrantTag");
            hasher.write_field("tag");
            hasher.write_str(tag);
        }
        EffectAction::Choose { spec } => {
            hasher.write_variant("EffectAction", "Choose");
            hasher.write_field("spec");
            hasher.write_str(spec);
        }
        EffectAction::GrantSpecialAbility { name } => {
            hasher.write_variant("EffectAction", "GrantSpecialAbility");
            hasher.write_field("name");
            hasher.write_str(name);
        }
        EffectAction::DeclareVariable { name, initial } => {
            hasher.write_variant("EffectAction", "DeclareVariable");
            hasher.write_field("name");
            hasher.write_str(name);
            hasher.write_field("initial");
            hasher.write_rational(*initial);
        }
        EffectAction::DefineVariable { name, expression } => {
            hasher.write_variant("EffectAction", "DefineVariable");
            hasher.write_field("name");
            hasher.write_str(name);
            hasher.write_field("expression");
            hasher.write_str(expression);
        }
        EffectAction::SetVariable { name, value } => {
            hasher.write_variant("EffectAction", "SetVariable");
            hasher.write_field("name");
            hasher.write_str(name);
            hasher.write_field("value");
            hasher.write_rational(*value);
        }
    }
}

fn write_effect(hasher: &mut FingerprintHasher, effect: &Effect) {
    let Effect {
        phase,
        condition,
        action,
        source,
    } = effect;
    hasher.begin_struct("Effect");
    hasher.write_field("phase");
    write_effect_phase(hasher, *phase);
    hasher.write_field("condition");
    hasher.write_option(condition.as_ref(), write_predicate);
    hasher.write_field("action");
    write_effect_action(hasher, action);
    hasher.write_field("source");
    write_provenance(hasher, source);
    hasher.end_struct();
}

// ---------------------------------------------------------------------------
// CreatureTraits, TemporaryValue & CompanionModDefinition encoders
// ---------------------------------------------------------------------------

fn write_natural_attack(hasher: &mut FingerprintHasher, attack: &NaturalAttack) {
    let NaturalAttack {
        name,
        count,
        damage,
        types,
        special_property,
    } = attack;
    hasher.begin_struct("NaturalAttack");
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("count");
    hasher.write_u32(*count);
    hasher.write_field("damage");
    hasher.write_str(damage);
    hasher.write_field("types");
    hasher.write_str_slice(types);
    hasher.write_field("special_property");
    hasher.write_opt_str(special_property.as_ref());
    hasher.end_struct();
}

fn write_damage_reduction(hasher: &mut FingerprintHasher, dr: &DamageReduction) {
    let DamageReduction { value, condition } = dr;
    hasher.begin_struct("DamageReduction");
    hasher.write_field("value");
    hasher.write_str(value);
    hasher.write_field("condition");
    hasher.write_option(condition.as_ref(), write_predicate);
    hasher.end_struct();
}

fn write_creature_traits(hasher: &mut FingerprintHasher, traits: &CreatureTraits) {
    let CreatureTraits {
        reach_feet,
        reach_mult,
        legs,
        face,
        subtypes,
        race_type,
        natural_attacks,
        unarmed_damage,
        unarmed_mult,
        damage_reduction,
        spell_resistance,
        challenge_rating,
        vision,
        move_clone,
        unencumbered_move,
        attack_cycle,
        region,
        subregion,
    } = traits;
    hasher.begin_struct("CreatureTraits");
    hasher.write_field("reach_feet");
    hasher.write_opt_i32(*reach_feet);
    hasher.write_field("reach_mult");
    hasher.write_opt_i32(*reach_mult);
    hasher.write_field("legs");
    hasher.write_opt_u32(*legs);
    hasher.write_field("face");
    hasher.write_opt_str(face.as_ref());
    hasher.write_field("subtypes");
    hasher.write_str_slice(subtypes);
    hasher.write_field("race_type");
    hasher.write_opt_str(race_type.as_ref());
    hasher.write_field("natural_attacks");
    hasher.write_slice(natural_attacks, write_natural_attack);
    hasher.write_field("unarmed_damage");
    hasher.write_str_slice(unarmed_damage);
    hasher.write_field("unarmed_mult");
    hasher.write_opt_i32(*unarmed_mult);
    hasher.write_field("damage_reduction");
    hasher.write_slice(damage_reduction, write_damage_reduction);
    hasher.write_field("spell_resistance");
    hasher.write_opt_str(spell_resistance.as_ref());
    hasher.write_field("challenge_rating");
    hasher.write_opt_str(challenge_rating.as_ref());
    hasher.write_field("vision");
    hasher.write_str_slice(vision);
    hasher.write_field("move_clone");
    hasher.write_str_slice(move_clone);
    hasher.write_field("unencumbered_move");
    hasher.write_str_slice(unencumbered_move);
    hasher.write_field("attack_cycle");
    hasher.write_str_slice(attack_cycle);
    hasher.write_field("region");
    hasher.write_opt_str(region.as_ref());
    hasher.write_field("subregion");
    hasher.write_opt_str(subregion.as_ref());
    hasher.end_struct();
}

fn write_temporary_value(hasher: &mut FingerprintHasher, tv: &TemporaryValue) {
    let TemporaryValue { min, max, title } = tv;
    hasher.begin_struct("TemporaryValue");
    hasher.write_field("min");
    hasher.write_opt_i32(*min);
    hasher.write_field("max");
    hasher.write_opt_i32(*max);
    hasher.write_field("title");
    hasher.write_opt_str(title.as_ref());
    hasher.end_struct();
}

fn write_companion_bonus(hasher: &mut FingerprintHasher, bonus: &CompanionBonus) {
    let CompanionBonus {
        target,
        formula,
        bonus_type,
        stack_key,
    } = bonus;
    hasher.begin_struct("CompanionBonus");
    hasher.write_field("target");
    hasher.write_str(target);
    hasher.write_field("formula");
    hasher.write_str(formula);
    hasher.write_field("bonus_type");
    hasher.write_opt_str(bonus_type.as_ref());
    hasher.write_field("stack_key");
    hasher.write_opt_str(stack_key.as_ref());
    hasher.end_struct();
}

fn write_companion_mod(hasher: &mut FingerprintHasher, row: &CompanionModDefinition) {
    let CompanionModDefinition {
        id,
        companion_type,
        master_variable,
        master_level,
        hit_dice_bonus,
        spell_resistance,
        traits,
        abilities,
        requirements,
        bonuses,
        race_names,
    } = row;
    hasher.begin_struct("CompanionModDefinition");
    hasher.write_field("id");
    hasher.write_str(id);
    hasher.write_field("companion_type");
    hasher.write_str(companion_type);
    hasher.write_field("master_variable");
    hasher.write_str(master_variable);
    hasher.write_field("master_level");
    hasher.write_u32(*master_level);
    hasher.write_field("hit_dice_bonus");
    hasher.write_i32(*hit_dice_bonus);
    hasher.write_field("spell_resistance");
    hasher.write_opt_str(spell_resistance.as_ref());
    hasher.write_field("traits");
    write_creature_traits(hasher, traits);
    hasher.write_field("abilities");
    hasher.write_str_slice(abilities);
    hasher.write_field("requirements");
    hasher.write_str_slice(requirements);
    hasher.write_field("bonuses");
    hasher.write_slice(bonuses, write_companion_bonus);
    hasher.write_field("race_names");
    hasher.write_str_slice(race_names);
    hasher.end_struct();
}

// ---------------------------------------------------------------------------
// EntityMetadata & ClassMagic encoders
// ---------------------------------------------------------------------------

fn write_spell_rule(hasher: &mut FingerprintHasher, rule: SpellRule) {
    match rule {
        SpellRule::Heighten => hasher.write_variant("SpellRule", "Heighten"),
        SpellRule::Earth => hasher.write_variant("SpellRule", "Earth"),
        SpellRule::Versatile => hasher.write_variant("SpellRule", "Versatile"),
        SpellRule::Sanctum => hasher.write_variant("SpellRule", "Sanctum"),
        SpellRule::Persistent => hasher.write_variant("SpellRule", "Persistent"),
        SpellRule::Extend => hasher.write_variant("SpellRule", "Extend"),
        SpellRule::Enlarge => hasher.write_variant("SpellRule", "Enlarge"),
        SpellRule::DivineMetamagic => hasher.write_variant("SpellRule", "DivineMetamagic"),
        SpellRule::Empower => hasher.write_variant("SpellRule", "Empower"),
        SpellRule::Maximize => hasher.write_variant("SpellRule", "Maximize"),
        SpellRule::Silent => hasher.write_variant("SpellRule", "Silent"),
        SpellRule::Still => hasher.write_variant("SpellRule", "Still"),
        SpellRule::Quicken => hasher.write_variant("SpellRule", "Quicken"),
        SpellRule::Widen => hasher.write_variant("SpellRule", "Widen"),
    }
}

fn write_metamagic_cost(hasher: &mut FingerprintHasher, cost: &MetamagicCost) {
    let MetamagicCost {
        slot_increase,
        casting_only,
    } = cost;
    hasher.begin_struct("MetamagicCost");
    hasher.write_field("slot_increase");
    hasher.write_u32(*slot_increase);
    hasher.write_field("casting_only");
    hasher.write_bool(*casting_only);
    hasher.end_struct();
}

fn write_alternate_weapon_profile(
    hasher: &mut FingerprintHasher,
    profile: &AlternateWeaponProfile,
) {
    let AlternateWeaponProfile {
        damage,
        crit_mult,
        crit_range,
        types,
        equipment_mods,
        base_quantity,
    } = profile;
    hasher.begin_struct("AlternateWeaponProfile");
    hasher.write_field("damage");
    hasher.write_opt_str(damage.as_ref());
    hasher.write_field("crit_mult");
    hasher.write_opt_str(crit_mult.as_ref());
    hasher.write_field("crit_range");
    hasher.write_opt_i32(*crit_range);
    hasher.write_field("types");
    hasher.write_str_slice(types);
    hasher.write_field("equipment_mods");
    hasher.write_str_slice(equipment_mods);
    hasher.write_field("base_quantity");
    hasher.write_opt_str(base_quantity.as_ref());
    hasher.end_struct();
}

fn write_added_domain(hasher: &mut FingerprintHasher, added: &AddedDomain) {
    let AddedDomain { domain, condition } = added;
    hasher.begin_struct("AddedDomain");
    hasher.write_field("domain");
    hasher.write_str(domain);
    hasher.write_field("condition");
    hasher.write_option(condition.as_ref(), write_predicate);
    hasher.end_struct();
}

fn write_incarnum_level(hasher: &mut FingerprintHasher, level: &IncarnumLevel) {
    let IncarnumLevel {
        essentia,
        soulmelds,
        binds,
        chakras,
        totem_capacity_bonus,
    } = level;
    hasher.begin_struct("IncarnumLevel");
    hasher.write_field("essentia");
    hasher.write_u32(*essentia);
    hasher.write_field("soulmelds");
    hasher.write_u32(*soulmelds);
    hasher.write_field("binds");
    hasher.write_u32(*binds);
    hasher.write_field("chakras");
    hasher.write_str_slice(chakras);
    hasher.write_field("totem_capacity_bonus");
    hasher.write_u32(*totem_capacity_bonus);
    hasher.end_struct();
}

fn write_incarnum_class(hasher: &mut FingerprintHasher, incarnum: &IncarnumClass) {
    let IncarnumClass {
        entry_essentia,
        levels,
        investments,
    } = incarnum;
    hasher.begin_struct("IncarnumClass");
    hasher.write_field("entry_essentia");
    hasher.write_u32(*entry_essentia);
    hasher.write_field("levels");
    hasher.write_map(levels, |h, k| h.write_str(k), write_incarnum_level);
    hasher.write_field("investments");
    hasher.write_str_u32_map(investments);
    hasher.end_struct();
}

fn write_martial_level(hasher: &mut FingerprintHasher, level: &MartialLevel) {
    let MartialLevel {
        known,
        readied,
        stances,
        granted,
    } = level;
    hasher.begin_struct("MartialLevel");
    hasher.write_field("known");
    hasher.write_u32(*known);
    hasher.write_field("readied");
    hasher.write_u32(*readied);
    hasher.write_field("stances");
    hasher.write_u32(*stances);
    hasher.write_field("granted");
    hasher.write_u32(*granted);
    hasher.end_struct();
}

fn write_martial_class(hasher: &mut FingerprintHasher, martial: &MartialClass) {
    let MartialClass {
        disciplines,
        prestige,
        levels,
    } = martial;
    hasher.begin_struct("MartialClass");
    hasher.write_field("disciplines");
    hasher.write_str_slice(disciplines);
    hasher.write_field("prestige");
    hasher.write_bool(*prestige);
    hasher.write_field("levels");
    hasher.write_map(levels, |h, k| h.write_str(k), write_martial_level);
    hasher.end_struct();
}

fn write_disease_rule(hasher: &mut FingerprintHasher, disease: &DiseaseRule) {
    let DiseaseRule {
        name,
        dc,
        damage,
        blindness,
        drain,
    } = disease;
    hasher.begin_struct("DiseaseRule");
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("dc");
    hasher.write_i32(*dc);
    hasher.write_field("damage");
    hasher.write_str_u32_map(damage);
    hasher.write_field("blindness");
    hasher.write_bool(*blindness);
    hasher.write_field("drain");
    hasher.write_bool(*drain);
    hasher.end_struct();
}

fn write_energy(hasher: &mut FingerprintHasher, energy: Energy) {
    match energy {
        Energy::Acid => hasher.write_variant("Energy", "Acid"),
        Energy::Cold => hasher.write_variant("Energy", "Cold"),
        Energy::Electricity => hasher.write_variant("Energy", "Electricity"),
        Energy::Fire => hasher.write_variant("Energy", "Fire"),
        Energy::Sonic => hasher.write_variant("Energy", "Sonic"),
    }
}

fn write_breath_rule(hasher: &mut FingerprintHasher, breath: &BreathRule) {
    let BreathRule { energy, cone } = breath;
    hasher.begin_struct("BreathRule");
    hasher.write_field("energy");
    write_energy(hasher, *energy);
    hasher.write_field("cone");
    hasher.write_bool(*cone);
    hasher.end_struct();
}

fn write_class_choice_option(hasher: &mut FingerprintHasher, option: &ClassChoiceOption) {
    let ClassChoiceOption {
        breath,
        value,
        alignments,
        class_skills,
    } = option;
    hasher.begin_struct("ClassChoiceOption");
    hasher.write_field("breath");
    hasher.write_option(breath.as_ref(), write_breath_rule);
    hasher.write_field("value");
    hasher.write_str(value);
    hasher.write_field("alignments");
    hasher.write_str_slice(alignments);
    hasher.write_field("class_skills");
    hasher.write_str_slice(class_skills);
    hasher.end_struct();
}

fn write_class_choice_rule(hasher: &mut FingerprintHasher, choice: &ClassChoiceRule) {
    let ClassChoiceRule {
        key,
        label,
        at_level,
        options,
    } = choice;
    hasher.begin_struct("ClassChoiceRule");
    hasher.write_field("key");
    hasher.write_str(key);
    hasher.write_field("label");
    hasher.write_str(label);
    hasher.write_field("at_level");
    hasher.write_u32(*at_level);
    hasher.write_field("options");
    hasher.write_slice(options, write_class_choice_option);
    hasher.end_struct();
}

fn write_coverage_state(hasher: &mut FingerprintHasher, state: CoverageState) {
    match state {
        CoverageState::Recorded => hasher.write_variant("CoverageState", "Recorded"),
        CoverageState::Implemented => hasher.write_variant("CoverageState", "Implemented"),
        CoverageState::Partial => hasher.write_variant("CoverageState", "Partial"),
        CoverageState::NotImplemented => hasher.write_variant("CoverageState", "NotImplemented"),
        CoverageState::NotAssessed => hasher.write_variant("CoverageState", "NotAssessed"),
    }
}

fn write_feature_coverage(hasher: &mut FingerprintHasher, coverage: &FeatureCoverage) {
    let FeatureCoverage {
        data,
        qualification,
        execution,
        note,
    } = coverage;
    hasher.begin_struct("FeatureCoverage");
    hasher.write_field("data");
    write_coverage_state(hasher, *data);
    hasher.write_field("qualification");
    write_coverage_state(hasher, *qualification);
    hasher.write_field("execution");
    write_coverage_state(hasher, *execution);
    hasher.write_field("note");
    hasher.write_str(note);
    hasher.end_struct();
}

fn write_feature_level(hasher: &mut FingerprintHasher, fl: &FeatureLevel) {
    let FeatureLevel {
        coverage,
        level,
        name,
        summary,
    } = fl;
    hasher.begin_struct("FeatureLevel");
    hasher.write_field("coverage");
    write_feature_coverage(hasher, coverage);
    hasher.write_field("level");
    hasher.write_u32(*level);
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("summary");
    hasher.write_str(summary);
    hasher.end_struct();
}

fn write_armor_weight(hasher: &mut FingerprintHasher, weight: &ArmorWeight) {
    match weight {
        ArmorWeight::None => hasher.write_variant("ArmorWeight", "None"),
        ArmorWeight::Light => hasher.write_variant("ArmorWeight", "Light"),
        ArmorWeight::Medium => hasher.write_variant("ArmorWeight", "Medium"),
        ArmorWeight::Heavy => hasher.write_variant("ArmorWeight", "Heavy"),
    }
}

fn write_shield_weight(hasher: &mut FingerprintHasher, weight: &ShieldWeight) {
    match weight {
        ShieldWeight::None => hasher.write_variant("ShieldWeight", "None"),
        ShieldWeight::Buckler => hasher.write_variant("ShieldWeight", "Buckler"),
        ShieldWeight::Light => hasher.write_variant("ShieldWeight", "Light"),
        ShieldWeight::Heavy => hasher.write_variant("ShieldWeight", "Heavy"),
        ShieldWeight::Tower => hasher.write_variant("ShieldWeight", "Tower"),
    }
}

fn write_proficiency_grant(hasher: &mut FingerprintHasher, grant: &ProficiencyGrant) {
    let ProficiencyGrant {
        level,
        weapon_groups,
        weapons,
        armor,
        shields,
    } = grant;
    hasher.begin_struct("ProficiencyGrant");
    hasher.write_field("level");
    hasher.write_u32(*level);
    hasher.write_field("weapon_groups");
    hasher.write_str_slice(weapon_groups);
    hasher.write_field("weapons");
    hasher.write_str_slice(weapons);
    hasher.write_field("armor");
    hasher.write_slice(armor, write_armor_weight);
    hasher.write_field("shields");
    hasher.write_slice(shields, write_shield_weight);
    hasher.end_struct();
}

fn write_learning_rule(hasher: &mut FingerprintHasher, rule: &LearningRule) {
    let LearningRule {
        levels,
        lists,
        schools,
    } = rule;
    hasher.begin_struct("LearningRule");
    hasher.write_field("levels");
    hasher.write_slice(levels, |h, &v| h.write_u32(v));
    hasher.write_field("lists");
    hasher.write_str_slice(lists);
    hasher.write_field("schools");
    hasher.write_str_slice(schools);
    hasher.end_struct();
}

fn write_class_ability_kind(hasher: &mut FingerprintHasher, kind: ClassAbilityKind) {
    match kind {
        ClassAbilityKind::Extraordinary => {
            hasher.write_variant("ClassAbilityKind", "Extraordinary")
        }
        ClassAbilityKind::Supernatural => hasher.write_variant("ClassAbilityKind", "Supernatural"),
        ClassAbilityKind::SpellLike => hasher.write_variant("ClassAbilityKind", "SpellLike"),
        ClassAbilityKind::PsiLike => hasher.write_variant("ClassAbilityKind", "PsiLike"),
    }
}

fn write_class_ability_classification(
    hasher: &mut FingerprintHasher,
    classification: &ClassAbilityClassification,
) {
    let ClassAbilityClassification { kind, source } = classification;
    hasher.begin_struct("ClassAbilityClassification");
    hasher.write_field("kind");
    write_class_ability_kind(hasher, *kind);
    hasher.write_field("source");
    hasher.write_str(source);
    hasher.end_struct();
}

fn write_challenge_mode(hasher: &mut FingerprintHasher, mode: ChallengeMode) {
    match mode {
        ChallengeMode::Fighting => hasher.write_variant("ChallengeMode", "Fighting"),
        ChallengeMode::Mettle => hasher.write_variant("ChallengeMode", "Mettle"),
        ChallengeMode::Daunting => hasher.write_variant("ChallengeMode", "Daunting"),
    }
}

fn write_vitality_energy(hasher: &mut FingerprintHasher, energy: VitalityEnergy) {
    match energy {
        VitalityEnergy::Positive => hasher.write_variant("VitalityEnergy", "Positive"),
        VitalityEnergy::Negative => hasher.write_variant("VitalityEnergy", "Negative"),
        VitalityEnergy::Healing => hasher.write_variant("VitalityEnergy", "Healing"),
        VitalityEnergy::LivingHealing => hasher.write_variant("VitalityEnergy", "LivingHealing"),
    }
}

fn write_magic_save_kind(hasher: &mut FingerprintHasher, save: SaveKind) {
    match save {
        SaveKind::None => hasher.write_variant("SaveKind", "None"),
        SaveKind::Fortitude => hasher.write_variant("SaveKind", "Fortitude"),
        SaveKind::Reflex => hasher.write_variant("SaveKind", "Reflex"),
        SaveKind::Will => hasher.write_variant("SaveKind", "Will"),
    }
}

fn write_feature_resolution(hasher: &mut FingerprintHasher, resolution: &FeatureResolution) {
    match resolution {
        FeatureResolution::KnightChallenge { mode } => {
            hasher.write_variant("FeatureResolution", "KnightChallenge");
            hasher.write_field("mode");
            write_challenge_mode(hasher, *mode);
        }
        FeatureResolution::BreathWeapon => {
            hasher.write_variant("FeatureResolution", "BreathWeapon")
        }
        FeatureResolution::QuickCast => hasher.write_variant("FeatureResolution", "QuickCast"),
        FeatureResolution::Vitality {
            energy,
            self_only,
            touch,
            radius_feet,
            dice_sides,
            save,
            points,
            cap_half,
        } => {
            hasher.write_variant("FeatureResolution", "Vitality");
            hasher.write_field("energy");
            write_vitality_energy(hasher, *energy);
            hasher.write_field("self_only");
            hasher.write_bool(*self_only);
            hasher.write_field("touch");
            hasher.write_bool(*touch);
            hasher.write_field("radius_feet");
            hasher.write_opt_u32(*radius_feet);
            hasher.write_field("dice_sides");
            hasher.write_opt_u32(*dice_sides);
            hasher.write_field("save");
            write_magic_save_kind(hasher, *save);
            hasher.write_field("points");
            hasher.write_bool(*points);
            hasher.write_field("cap_half");
            hasher.write_bool(*cap_half);
        }
        FeatureResolution::FearAura { radius_feet } => {
            hasher.write_variant("FeatureResolution", "FearAura");
            hasher.write_field("radius_feet");
            hasher.write_u32(*radius_feet);
        }
        FeatureResolution::SurpriseFeint => {
            hasher.write_variant("FeatureResolution", "SurpriseFeint")
        }
        FeatureResolution::Rage => hasher.write_variant("FeatureResolution", "Rage"),
    }
}

fn write_feature_formula(hasher: &mut FingerprintHasher, formula: &FeatureFormula) {
    let FeatureFormula {
        classification,
        at_level,
        name,
        values,
        daily_uses,
        resolution,
    } = formula;
    hasher.begin_struct("FeatureFormula");
    hasher.write_field("classification");
    hasher.write_option(classification.as_ref(), write_class_ability_classification);
    hasher.write_field("at_level");
    hasher.write_u32(*at_level);
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("values");
    hasher.write_str_map(values);
    hasher.write_field("daily_uses");
    hasher.write_opt_str(daily_uses.as_ref());
    hasher.write_field("resolution");
    hasher.write_option(resolution.as_ref(), write_feature_resolution);
    hasher.end_struct();
}

fn write_bonus_feat_grant(hasher: &mut FingerprintHasher, grant: &BonusFeatGrant) {
    let BonusFeatGrant { level, feat } = grant;
    hasher.begin_struct("BonusFeatGrant");
    hasher.write_field("level");
    hasher.write_u32(*level);
    hasher.write_field("feat");
    hasher.write_str(feat);
    hasher.end_struct();
}

fn write_sudden_grant(hasher: &mut FingerprintHasher, grant: &SuddenGrant) {
    let SuddenGrant { level, feat, rule } = grant;
    hasher.begin_struct("SuddenGrant");
    hasher.write_field("level");
    hasher.write_u32(*level);
    hasher.write_field("feat");
    hasher.write_str(feat);
    hasher.write_field("rule");
    write_spell_rule(hasher, *rule);
    hasher.end_struct();
}

fn write_daily_use_tier(hasher: &mut FingerprintHasher, tier: &DailyUseTier) {
    let DailyUseTier { level, uses } = tier;
    hasher.begin_struct("DailyUseTier");
    hasher.write_field("level");
    hasher.write_u32(*level);
    hasher.write_field("uses");
    hasher.write_u32(*uses);
    hasher.end_struct();
}

fn write_limited_spell_feature(hasher: &mut FingerprintHasher, feature: &LimitedSpellFeature) {
    let LimitedSpellFeature {
        spell,
        spell_level,
        period,
        tiers,
    } = feature;
    hasher.begin_struct("LimitedSpellFeature");
    hasher.write_field("spell");
    hasher.write_str(spell);
    hasher.write_field("spell_level");
    hasher.write_u32(*spell_level);
    hasher.write_field("period");
    hasher.write_str(period);
    hasher.write_field("tiers");
    hasher.write_slice(tiers, write_daily_use_tier);
    hasher.end_struct();
}

fn write_domain_access(hasher: &mut FingerprintHasher, access: &DomainAccess) {
    let DomainAccess {
        level,
        domain,
        spells,
    } = access;
    hasher.begin_struct("DomainAccess");
    hasher.write_field("level");
    hasher.write_u32(*level);
    hasher.write_field("domain");
    hasher.write_str(domain);
    hasher.write_field("spells");
    hasher.write_str_u32_map(spells);
    hasher.end_struct();
}

fn write_armored_casting(hasher: &mut FingerprintHasher, ac: &ArmoredCasting) {
    let ArmoredCasting {
        light_from_level,
        medium_from_level,
        light_shield,
        heavy_shield_from_level,
    } = ac;
    hasher.begin_struct("ArmoredCasting");
    hasher.write_field("light_from_level");
    hasher.write_u32(*light_from_level);
    hasher.write_field("medium_from_level");
    hasher.write_u32(*medium_from_level);
    hasher.write_field("light_shield");
    hasher.write_bool(*light_shield);
    hasher.write_field("heavy_shield_from_level");
    hasher.write_opt_u32(*heavy_shield_from_level);
    hasher.end_struct();
}

fn write_wings_feature(hasher: &mut FingerprintHasher, wings: &WingsFeature) {
    let WingsFeature {
        at_level,
        speed_feet,
        minutes_per_level,
        maneuverability,
    } = wings;
    hasher.begin_struct("WingsFeature");
    hasher.write_field("at_level");
    hasher.write_u32(*at_level);
    hasher.write_field("speed_feet");
    hasher.write_u32(*speed_feet);
    hasher.write_field("minutes_per_level");
    hasher.write_u32(*minutes_per_level);
    hasher.write_field("maneuverability");
    hasher.write_str(maneuverability);
    hasher.end_struct();
}

fn write_detection_feature(hasher: &mut FingerprintHasher, det: &DetectionFeature) {
    let DetectionFeature {
        at_level,
        spell,
        spell_level,
    } = det;
    hasher.begin_struct("DetectionFeature");
    hasher.write_field("at_level");
    hasher.write_u32(*at_level);
    hasher.write_field("spell");
    hasher.write_str(spell);
    hasher.write_field("spell_level");
    hasher.write_u32(*spell_level);
    hasher.end_struct();
}

fn write_descriptor_bonus(hasher: &mut FingerprintHasher, bonus: &DescriptorBonus) {
    let DescriptorBonus {
        at_level,
        descriptor,
        caster_level,
    } = bonus;
    hasher.begin_struct("DescriptorBonus");
    hasher.write_field("at_level");
    hasher.write_u32(*at_level);
    hasher.write_field("descriptor");
    hasher.write_str(descriptor);
    hasher.write_field("caster_level");
    hasher.write_i32(*caster_level);
    hasher.end_struct();
}

fn write_metamagic_mode(hasher: &mut FingerprintHasher, mode: MetamagicMode) {
    match mode {
        MetamagicMode::Cooperative => hasher.write_variant("MetamagicMode", "Cooperative"),
        MetamagicMode::Effect => hasher.write_variant("MetamagicMode", "Effect"),
    }
}

fn write_metamagic_feature(hasher: &mut FingerprintHasher, feature: &MetamagicFeature) {
    let MetamagicFeature {
        mode,
        at_level,
        dc_base,
        dc_per_spell_level,
        uses_base,
        uses_ability,
        action,
        excluded,
        source,
    } = feature;
    hasher.begin_struct("MetamagicFeature");
    hasher.write_field("mode");
    write_metamagic_mode(hasher, *mode);
    hasher.write_field("at_level");
    hasher.write_u32(*at_level);
    hasher.write_field("dc_base");
    hasher.write_u32(*dc_base);
    hasher.write_field("dc_per_spell_level");
    hasher.write_u32(*dc_per_spell_level);
    hasher.write_field("uses_base");
    hasher.write_u32(*uses_base);
    hasher.write_field("uses_ability");
    hasher.write_str(uses_ability);
    hasher.write_field("action");
    hasher.write_str(action);
    hasher.write_field("excluded");
    hasher.write_slice(excluded, |h, &r| write_spell_rule(h, r));
    hasher.write_field("source");
    hasher.write_str(source);
    hasher.end_struct();
}

fn write_school_choice(hasher: &mut FingerprintHasher, choice: &SchoolChoice) {
    let SchoolChoice {
        at_level,
        choice_key,
        allowed,
    } = choice;
    hasher.begin_struct("SchoolChoice");
    hasher.write_field("at_level");
    hasher.write_u32(*at_level);
    hasher.write_field("choice_key");
    hasher.write_str(choice_key);
    hasher.write_field("allowed");
    hasher.write_str_slice(allowed);
    hasher.end_struct();
}

fn write_spell_power_type(hasher: &mut FingerprintHasher, power: SpellPowerType) {
    match power {
        SpellPowerType::Arcane => hasher.write_variant("SpellPowerType", "Arcane"),
        SpellPowerType::Divine => hasher.write_variant("SpellPowerType", "Divine"),
        SpellPowerType::Psionic => hasher.write_variant("SpellPowerType", "Psionic"),
        SpellPowerType::Unknown => hasher.write_variant("SpellPowerType", "Unknown"),
    }
}

fn write_list_access(hasher: &mut FingerprintHasher, access: &ListAccess) {
    let ListAccess {
        schools,
        target_class,
        power,
        max_spell_level,
        at_level,
        list,
        divine_unless_on,
    } = access;
    hasher.begin_struct("ListAccess");
    hasher.write_field("schools");
    hasher.write_str_slice(schools);
    hasher.write_field("target_class");
    hasher.write_opt_str(target_class.as_ref());
    hasher.write_field("power");
    hasher.write_option(power.as_ref(), |h, &p| write_spell_power_type(h, p));
    hasher.write_field("max_spell_level");
    hasher.write_opt_u32(*max_spell_level);
    hasher.write_field("at_level");
    hasher.write_u32(*at_level);
    hasher.write_field("list");
    hasher.write_str(list);
    hasher.write_field("divine_unless_on");
    hasher.write_str_slice(divine_unless_on);
    hasher.end_struct();
}

fn write_turning_mode_rule(hasher: &mut FingerprintHasher, mode: TurningModeRule) {
    match mode {
        TurningModeRule::Turn => hasher.write_variant("TurningModeRule", "Turn"),
        TurningModeRule::Rebuke => hasher.write_variant("TurningModeRule", "Rebuke"),
    }
}

fn write_psionic_repertoire_mode(hasher: &mut FingerprintHasher, mode: PsionicRepertoireMode) {
    match mode {
        PsionicRepertoireMode::ClassList => {
            hasher.write_variant("PsionicRepertoireMode", "ClassList")
        }
        PsionicRepertoireMode::KnownList => {
            hasher.write_variant("PsionicRepertoireMode", "KnownList")
        }
        PsionicRepertoireMode::Discipline => {
            hasher.write_variant("PsionicRepertoireMode", "Discipline")
        }
        PsionicRepertoireMode::Mantle => hasher.write_variant("PsionicRepertoireMode", "Mantle"),
    }
}

fn write_psionic_class(hasher: &mut FingerprintHasher, psionic: &PsionicClass) {
    let PsionicClass {
        ability,
        power_points_by_level,
        powers_known_by_level,
        max_power_level_by_level,
        manifester_level_offset,
        bonus_pp_wild_talent,
        repertoire_mode,
    } = psionic;
    hasher.begin_struct("PsionicClass");
    hasher.write_field("ability");
    hasher.write_str(ability);
    hasher.write_field("power_points_by_level");
    hasher.write_str_u32_map(power_points_by_level);
    hasher.write_field("powers_known_by_level");
    hasher.write_str_u32_map(powers_known_by_level);
    hasher.write_field("max_power_level_by_level");
    hasher.write_str_u32_map(max_power_level_by_level);
    hasher.write_field("manifester_level_offset");
    hasher.write_u32(*manifester_level_offset);
    hasher.write_field("bonus_pp_wild_talent");
    hasher.write_bool(*bonus_pp_wild_talent);
    hasher.write_field("repertoire_mode");
    write_psionic_repertoire_mode(hasher, *repertoire_mode);
    hasher.end_struct();
}

fn write_invocation_grade(hasher: &mut FingerprintHasher, grade: InvocationGrade) {
    match grade {
        InvocationGrade::Least => hasher.write_variant("InvocationGrade", "Least"),
        InvocationGrade::Lesser => hasher.write_variant("InvocationGrade", "Lesser"),
        InvocationGrade::Greater => hasher.write_variant("InvocationGrade", "Greater"),
        InvocationGrade::Dark => hasher.write_variant("InvocationGrade", "Dark"),
    }
}

fn write_invocation_class(hasher: &mut FingerprintHasher, inv: &InvocationClass) {
    let InvocationClass {
        ability,
        known_by_level,
        max_grade_by_level,
        eldritch_blast_dice_by_level,
        breath_weapon_dice_by_level,
    } = inv;
    hasher.begin_struct("InvocationClass");
    hasher.write_field("ability");
    hasher.write_opt_str(ability.as_ref());
    hasher.write_field("known_by_level");
    hasher.write_str_u32_map(known_by_level);
    hasher.write_field("max_grade_by_level");
    hasher.write_map(
        max_grade_by_level,
        |h, k| h.write_str(k),
        |h, &v| write_invocation_grade(h, v),
    );
    hasher.write_field("eldritch_blast_dice_by_level");
    hasher.write_str_u32_map(eldritch_blast_dice_by_level);
    hasher.write_field("breath_weapon_dice_by_level");
    hasher.write_str_u32_map(breath_weapon_dice_by_level);
    hasher.end_struct();
}

fn write_pact_binding_class(hasher: &mut FingerprintHasher, pact: &PactBindingClass) {
    let PactBindingClass {
        max_vestige_level_by_level,
        simultaneous_vestiges_by_level,
        pact_augmentations_by_level,
        soul_guardian_immunities,
    } = pact;
    hasher.begin_struct("PactBindingClass");
    hasher.write_field("max_vestige_level_by_level");
    hasher.write_str_u32_map(max_vestige_level_by_level);
    hasher.write_field("simultaneous_vestiges_by_level");
    hasher.write_str_u32_map(simultaneous_vestiges_by_level);
    hasher.write_field("pact_augmentations_by_level");
    hasher.write_str_u32_map(pact_augmentations_by_level);
    hasher.write_field("soul_guardian_immunities");
    hasher.write_map(
        soul_guardian_immunities,
        |h, k| h.write_str(k),
        |h, v| h.write_str_slice(v),
    );
    hasher.end_struct();
}

fn write_shadow_magic_class(hasher: &mut FingerprintHasher, shadow: &ShadowMagicClass) {
    let ShadowMagicClass {
        ability,
        fundamentals_known_by_level,
        mysteries_known_by_level,
        uses_per_mystery_by_level,
        max_mystery_level_by_level,
        grade_cast_mode,
    } = shadow;
    hasher.begin_struct("ShadowMagicClass");
    hasher.write_field("ability");
    hasher.write_str(ability);
    hasher.write_field("fundamentals_known_by_level");
    hasher.write_str_u32_map(fundamentals_known_by_level);
    hasher.write_field("mysteries_known_by_level");
    hasher.write_str_u32_map(mysteries_known_by_level);
    hasher.write_field("uses_per_mystery_by_level");
    hasher.write_str_u32_map(uses_per_mystery_by_level);
    hasher.write_field("max_mystery_level_by_level");
    hasher.write_str_u32_map(max_mystery_level_by_level);
    hasher.write_field("grade_cast_mode");
    hasher.write_str_map(grade_cast_mode);
    hasher.end_struct();
}

fn write_truenaming_class(hasher: &mut FingerprintHasher, truenaming: &TruenamingClass) {
    let TruenamingClass {
        ability,
        evolving_mind_known_by_level,
        crafted_tool_known_by_level,
        perfected_map_known_by_level,
        max_level_by_lexicon_and_level,
        law_of_resistance,
        law_of_sequence,
    } = truenaming;
    hasher.begin_struct("TruenamingClass");
    hasher.write_field("ability");
    hasher.write_str(ability);
    hasher.write_field("evolving_mind_known_by_level");
    hasher.write_str_u32_map(evolving_mind_known_by_level);
    hasher.write_field("crafted_tool_known_by_level");
    hasher.write_str_u32_map(crafted_tool_known_by_level);
    hasher.write_field("perfected_map_known_by_level");
    hasher.write_str_u32_map(perfected_map_known_by_level);
    hasher.write_field("max_level_by_lexicon_and_level");
    hasher.write_map(
        max_level_by_lexicon_and_level,
        |h, k| h.write_str(k),
        |h, inner| h.write_str_u32_map(inner),
    );
    hasher.write_field("law_of_resistance");
    hasher.write_bool(*law_of_resistance);
    hasher.write_field("law_of_sequence");
    hasher.write_bool(*law_of_sequence);
    hasher.end_struct();
}

fn write_class_magic(hasher: &mut FingerprintHasher, magic: &ClassMagic) {
    let ClassMagic {
        save_dc_ability,
        incarnum,
        martial,
        diseases,
        choices,
        progression,
        proficiencies,
        advanced_learning,
        prepared_entire_list,
        caster_level_formula,
        first_spell_level,
        feature_values,
        bonus_feats,
        cloaked_casting,
        sudden_grants,
        improved_metamagic,
        instant_metamagic,
        trigger_from_level,
        seize_from_level,
        snatch_from_level,
        sacred_features,
        sacred_spells,
        domains,
        edge_ability,
        armored_casting,
        wings,
        exorcism_from_level,
        detections,
        descriptor_bonuses,
        metamagic_features,
        school_choice,
        entry_forbidden_schools,
        knows_entire_list,
        list_access,
        turning_from_level,
        turning_mode,
        tapestry_from_level,
        enlarged_tapestry_level,
        entry_spells_any,
        entry_states,
        psionic,
        invocations,
        pact_binding,
        shadow_magic,
        truenaming,
    } = magic;
    hasher.begin_struct("ClassMagic");
    hasher.write_field("save_dc_ability");
    hasher.write_opt_str(save_dc_ability.as_ref());
    hasher.write_field("incarnum");
    hasher.write_option(incarnum.as_ref(), write_incarnum_class);
    hasher.write_field("martial");
    hasher.write_option(martial.as_ref(), write_martial_class);
    hasher.write_field("diseases");
    hasher.write_slice(diseases, write_disease_rule);
    hasher.write_field("choices");
    hasher.write_slice(choices, write_class_choice_rule);
    hasher.write_field("progression");
    hasher.write_slice(progression, write_feature_level);
    hasher.write_field("proficiencies");
    hasher.write_slice(proficiencies, write_proficiency_grant);
    hasher.write_field("advanced_learning");
    hasher.write_option(advanced_learning.as_ref(), write_learning_rule);
    hasher.write_field("prepared_entire_list");
    hasher.write_bool(*prepared_entire_list);
    hasher.write_field("caster_level_formula");
    hasher.write_opt_str(caster_level_formula.as_ref());
    hasher.write_field("first_spell_level");
    hasher.write_u32(*first_spell_level);
    hasher.write_field("feature_values");
    hasher.write_slice(feature_values, write_feature_formula);
    hasher.write_field("bonus_feats");
    hasher.write_slice(bonus_feats, write_bonus_feat_grant);
    hasher.write_field("cloaked_casting");
    hasher.write_bool(*cloaked_casting);
    hasher.write_field("sudden_grants");
    hasher.write_slice(sudden_grants, write_sudden_grant);
    hasher.write_field("improved_metamagic");
    hasher.write_opt_u32(*improved_metamagic);
    hasher.write_field("instant_metamagic");
    hasher.write_slice(instant_metamagic, write_daily_use_tier);
    hasher.write_field("trigger_from_level");
    hasher.write_opt_u32(*trigger_from_level);
    hasher.write_field("seize_from_level");
    hasher.write_opt_u32(*seize_from_level);
    hasher.write_field("snatch_from_level");
    hasher.write_opt_u32(*snatch_from_level);
    hasher.write_field("sacred_features");
    hasher.write_bool(*sacred_features);
    hasher.write_field("sacred_spells");
    hasher.write_slice(sacred_spells, write_limited_spell_feature);
    hasher.write_field("domains");
    hasher.write_slice(domains, write_domain_access);
    hasher.write_field("edge_ability");
    hasher.write_opt_str(edge_ability.as_ref());
    hasher.write_field("armored_casting");
    hasher.write_option(armored_casting.as_ref(), write_armored_casting);
    hasher.write_field("wings");
    hasher.write_option(wings.as_ref(), write_wings_feature);
    hasher.write_field("exorcism_from_level");
    hasher.write_opt_u32(*exorcism_from_level);
    hasher.write_field("detections");
    hasher.write_slice(detections, write_detection_feature);
    hasher.write_field("descriptor_bonuses");
    hasher.write_slice(descriptor_bonuses, write_descriptor_bonus);
    hasher.write_field("metamagic_features");
    hasher.write_slice(metamagic_features, write_metamagic_feature);
    hasher.write_field("school_choice");
    hasher.write_option(school_choice.as_ref(), write_school_choice);
    hasher.write_field("entry_forbidden_schools");
    hasher.write_str_slice(entry_forbidden_schools);
    hasher.write_field("knows_entire_list");
    hasher.write_bool(*knows_entire_list);
    hasher.write_field("list_access");
    hasher.write_slice(list_access, write_list_access);
    hasher.write_field("turning_from_level");
    hasher.write_opt_u32(*turning_from_level);
    hasher.write_field("turning_mode");
    hasher.write_option(turning_mode.as_ref(), |h, &m| write_turning_mode_rule(h, m));
    hasher.write_field("tapestry_from_level");
    hasher.write_opt_u32(*tapestry_from_level);
    hasher.write_field("enlarged_tapestry_level");
    hasher.write_opt_u32(*enlarged_tapestry_level);
    hasher.write_field("entry_spells_any");
    hasher.write_str_slice(entry_spells_any);
    hasher.write_field("entry_states");
    hasher.write_str_slice(entry_states);
    hasher.write_field("psionic");
    hasher.write_option(psionic.as_ref(), write_psionic_class);
    hasher.write_field("invocations");
    hasher.write_option(invocations.as_ref(), write_invocation_class);
    hasher.write_field("pact_binding");
    hasher.write_option(pact_binding.as_ref(), write_pact_binding_class);
    hasher.write_field("shadow_magic");
    hasher.write_option(shadow_magic.as_ref(), write_shadow_magic_class);
    hasher.write_field("truenaming");
    hasher.write_option(truenaming.as_ref(), write_truenaming_class);
    hasher.end_struct();
}

fn write_entity_metadata(hasher: &mut FingerprintHasher, metadata: &EntityMetadata) {
    let EntityMetadata {
        sudden_rule,
        class_magic,
        spell_rule,
        metamagic_cost,
        alternate_weapon,
        weapon_bonus,
        changed_proficiencies,
        armor_types,
        added_domains,
        prohibited_cost,
        do_not_add,
        spell_variants,
        language_bonus,
    } = metadata;
    hasher.begin_struct("EntityMetadata");
    hasher.write_field("sudden_rule");
    hasher.write_option(sudden_rule.as_ref(), |h, &r| write_spell_rule(h, r));
    hasher.write_field("class_magic");
    hasher.write_option(class_magic.as_ref(), write_class_magic);
    hasher.write_field("spell_rule");
    hasher.write_option(spell_rule.as_ref(), |h, &r| write_spell_rule(h, r));
    hasher.write_field("metamagic_cost");
    hasher.write_option(metamagic_cost.as_ref(), write_metamagic_cost);
    hasher.write_field("alternate_weapon");
    write_alternate_weapon_profile(hasher, alternate_weapon);
    hasher.write_field("weapon_bonus");
    hasher.write_str_slice(weapon_bonus);
    hasher.write_field("changed_proficiencies");
    hasher.write_str_map(changed_proficiencies);
    hasher.write_field("armor_types");
    hasher.write_str_slice(armor_types);
    hasher.write_field("added_domains");
    hasher.write_slice(added_domains, write_added_domain);
    hasher.write_field("prohibited_cost");
    hasher.write_opt_i32(*prohibited_cost);
    hasher.write_field("do_not_add");
    hasher.write_str_slice(do_not_add);
    hasher.write_field("spell_variants");
    hasher.write_str_slice(spell_variants);
    hasher.write_field("language_bonus");
    hasher.write_str_slice(language_bonus);
    hasher.end_struct();
}

// ---------------------------------------------------------------------------
// Top-level entity, progression, class grants & variant encoders
// ---------------------------------------------------------------------------

fn write_entity(hasher: &mut FingerprintHasher, entity: &CompiledEntity) {
    let CompiledEntity {
        id,
        category,
        name,
        type_tags,
        effects,
        requirements,
        // `legacy_tags`, `unsupported_tags`, and file `source` are reporting /
        // provenance metadata rather than runtime semantics.
        legacy_tags: _,
        unsupported_tags: _,
        source: _,
        ability_category,
        temporary_value,
        facts,
        traits,
        metadata,
    } = entity;
    hasher.begin_struct("CompiledEntity");
    hasher.write_field("id");
    write_entity_id(hasher, id);
    hasher.write_field("category");
    write_entity_category(hasher, category);
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("type_tags");
    hasher.write_str_slice(type_tags);
    hasher.write_field("ability_category");
    hasher.write_opt_str(ability_category.as_ref());
    hasher.write_field("facts");
    hasher.write_str_map(facts);
    // Creature traits are runtime semantics now that the engine consumes
    // them for snapshot fields such as vision / DR / SR / natural attacks.
    hasher.write_field("traits");
    write_creature_traits(hasher, traits);
    hasher.write_field("temporary_value");
    hasher.write_option(temporary_value.as_ref(), write_temporary_value);
    hasher.write_field("metadata");
    write_entity_metadata(hasher, metadata);
    hasher.write_field("effects");
    hasher.write_slice(effects, write_effect);
    hasher.write_field("requirements");
    hasher.write_slice(requirements, write_predicate);
    hasher.end_struct();
}

fn entity_tiebreak_hash(entity: &CompiledEntity) -> u64 {
    let mut hasher = FingerprintHasher::new();
    write_entity(&mut hasher, entity);
    hasher.finish_u64()
}

fn write_exchange_level(hasher: &mut FingerprintHasher, exchange: &ExchangeLevel) {
    let ExchangeLevel {
        donating_class,
        minimum_level,
        maximum_levels,
        floor_level,
    } = exchange;
    hasher.begin_struct("ExchangeLevel");
    hasher.write_field("donating_class");
    hasher.write_str(donating_class);
    hasher.write_field("minimum_level");
    hasher.write_u32(*minimum_level);
    hasher.write_field("maximum_levels");
    hasher.write_u32(*maximum_levels);
    hasher.write_field("floor_level");
    hasher.write_u32(*floor_level);
    hasher.end_struct();
}

fn write_progression(hasher: &mut FingerprintHasher, progression: &ClassProgression) {
    let ClassProgression {
        base_attack_bonus,
        fortitude,
        reflex,
        will,
        skill_points_per_level,
        first_level_skill_points,
        hit_die,
        skill_multiplier,
        levels_per_feat,
        add_levels,
        excluded_class,
        exchange_level,
        class_skills,
    } = progression;
    hasher.begin_struct("ClassProgression");
    hasher.write_field("base_attack_bonus");
    hasher.write_slice(base_attack_bonus, |h, &v| h.write_i32(v));
    hasher.write_field("fortitude");
    hasher.write_slice(fortitude, |h, &v| h.write_i32(v));
    hasher.write_field("reflex");
    hasher.write_slice(reflex, |h, &v| h.write_i32(v));
    hasher.write_field("will");
    hasher.write_slice(will, |h, &v| h.write_i32(v));
    hasher.write_field("skill_points_per_level");
    hasher.write_u32(*skill_points_per_level);
    hasher.write_field("first_level_skill_points");
    hasher.write_u32(*first_level_skill_points);
    hasher.write_field("hit_die");
    hasher.write_str(hit_die);
    hasher.write_field("skill_multiplier");
    hasher.write_u32(*skill_multiplier);
    hasher.write_field("levels_per_feat");
    hasher.write_u32(*levels_per_feat);
    hasher.write_field("add_levels");
    hasher.write_str_u32_map(add_levels);
    hasher.write_field("excluded_class");
    hasher.write_opt_str(excluded_class.as_ref());
    hasher.write_field("exchange_level");
    hasher.write_option(exchange_level.as_ref(), write_exchange_level);
    hasher.write_field("class_skills");
    hasher.write_str_slice(class_skills);
    hasher.end_struct();
}

fn write_grant_mode(hasher: &mut FingerprintHasher, mode: GrantMode) {
    match mode {
        GrantMode::Automatic => hasher.write_variant("GrantMode", "Automatic"),
        GrantMode::Selectable => hasher.write_variant("GrantMode", "Selectable"),
    }
}

fn write_class_grant(hasher: &mut FingerprintHasher, grant: &ClassGrant) {
    let ClassGrant {
        pool,
        feature,
        mode,
        unless_replaced,
        unless_category,
        guards,
    } = grant;
    hasher.begin_struct("ClassGrant");
    hasher.write_field("pool");
    hasher.write_opt_str(pool.as_ref());
    hasher.write_field("feature");
    hasher.write_str(feature);
    hasher.write_field("mode");
    write_grant_mode(hasher, *mode);
    hasher.write_field("unless_replaced");
    hasher.write_str_slice(unless_replaced);
    hasher.write_field("unless_category");
    hasher.write_opt_str(unless_category.as_ref());
    hasher.write_field("guards");
    hasher.write_str_slice(guards);
    hasher.end_struct();
}

fn write_bonus_feat_track(hasher: &mut FingerprintHasher, track: &BonusFeatTrack) {
    let BonusFeatTrack {
        id,
        name,
        levels,
        allowed_types,
        allowed_feats,
    } = track;
    hasher.begin_struct("BonusFeatTrack");
    hasher.write_field("id");
    hasher.write_str(id);
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("levels");
    hasher.write_slice(levels, |h, &level| h.write_u32(level));
    hasher.write_field("allowed_types");
    hasher.write_str_slice(allowed_types);
    hasher.write_field("allowed_feats");
    hasher.write_str_slice(allowed_feats);
    hasher.end_struct();
}

/// Hash what each class level grants, including data-driven bonus feat tracks.
///
/// This used to hash `ClassProgression::features_by_level`, a copy of the same
/// rows.  Hashing the class directly keeps the coverage now that the copy is
/// gone, and also covers `ClassDefinition::bonus_feat_tracks`.
fn write_class_grants(hasher: &mut FingerprintHasher, class: &ClassDefinition) {
    hasher.begin_struct("ClassGrants");
    hasher.write_field("level_abilities");
    hasher.write_map(
        &class.level_abilities,
        |h, &level| h.write_u32(level),
        |h, grants| h.write_slice(grants, write_class_grant),
    );
    hasher.write_field("bonus_feat_tracks");
    hasher.write_slice(&class.bonus_feat_tracks, write_bonus_feat_track);
    hasher.end_struct();
}

fn write_attack_progression(hasher: &mut FingerprintHasher, prog: AttackProgression) {
    match prog {
        AttackProgression::Full => hasher.write_variant("AttackProgression", "Full"),
        AttackProgression::ThreeQuarter => {
            hasher.write_variant("AttackProgression", "ThreeQuarter")
        }
        AttackProgression::Half => hasher.write_variant("AttackProgression", "Half"),
        AttackProgression::Custom => hasher.write_variant("AttackProgression", "Custom"),
        AttackProgression::None => hasher.write_variant("AttackProgression", "None"),
    }
}

fn write_variant(hasher: &mut FingerprintHasher, variant: &VariantDefinition) {
    let VariantDefinition {
        id,
        name,
        applies_to,
        replaces,
        grants,
        class_skills,
        bonus_tags,
        effects,
        spellcaster_advance,
        kind,
        // `summary` is descriptive presentation text, not runtime semantics.
        summary: _,
        override_hit_die,
        override_attack,
        override_skill_points,
    } = variant;
    hasher.begin_struct("VariantDefinition");
    hasher.write_field("id");
    hasher.write_str(id);
    hasher.write_field("name");
    hasher.write_str(name);
    hasher.write_field("applies_to");
    hasher.write_opt_str(applies_to.as_ref());
    hasher.write_field("replaces");
    hasher.write_str_slice(replaces);
    hasher.write_field("grants");
    hasher.write_str_slice(grants);
    hasher.write_field("class_skills");
    hasher.write_str_slice(class_skills);
    hasher.write_field("bonus_tags");
    hasher.write_str_slice(bonus_tags);
    hasher.write_field("effects");
    hasher.write_slice(effects, write_effect);
    hasher.write_field("spellcaster_advance");
    hasher.write_bool(*spellcaster_advance);
    hasher.write_field("kind");
    hasher.write_opt_str(kind.as_ref());
    hasher.write_field("override_hit_die");
    hasher.write_opt_u32(*override_hit_die);
    hasher.write_field("override_attack");
    hasher.write_option(override_attack.as_ref(), |h, &a| {
        write_attack_progression(h, a)
    });
    hasher.write_field("override_skill_points");
    hasher.write_opt_u32(*override_skill_points);
    hasher.end_struct();
}

/// Inputs needed to fingerprint a compiled rule pack.
///
/// `pcgen-import::CompiledRulePack` deserializes into this shape; keeping the
/// fingerprint function generic over borrowed maps avoids a dependency cycle
/// between `pcgen-core` and `pcgen-import`.
pub struct RuleFingerprintInput<'a> {
    pub game_mode: &'a str,
    pub sources: &'a [String],
    pub entities: &'a [CompiledEntity],
    pub progressions: &'a BTreeMap<String, ClassProgression>,
    /// Class definitions, hashed for their per-level grants and bonus feat tracks.
    pub classes: &'a BTreeMap<String, ClassDefinition>,
    pub variants: &'a BTreeMap<String, VariantDefinition>,
    /// Optional digest of typed definitions that are not (yet) expressible as
    /// entities/progressions, so that adding definitions still invalidates.
    pub typed_digest: &'a str,
}

/// Deterministic fingerprint of a compiled rule pack's runtime semantics.
pub fn rules_fingerprint(input: &RuleFingerprintInput<'_>) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/rules/v2");

    hasher.write_field("game_mode");
    hasher.write_str(input.game_mode);

    let mut sources: Vec<&str> = input.sources.iter().map(String::as_str).collect();
    sources.sort_unstable();
    hasher.write_field("sources");
    hasher.write_slice(&sources, |h, s| h.write_str(s));

    // Entities are keyed by stable IDs and sorted, so graph load order does
    // not change the fingerprint (tie-broken by canonical entity hash in case
    // two records share the same identity tuple).
    let mut entities: Vec<&CompiledEntity> = input.entities.iter().collect();
    entities.sort_by(|a, b| {
        (&a.id, &a.category, &a.name)
            .cmp(&(&b.id, &b.category, &b.name))
            .then_with(|| entity_tiebreak_hash(a).cmp(&entity_tiebreak_hash(b)))
    });
    hasher.write_field("entities");
    hasher.write_slice(&entities, |h, entity| write_entity(h, entity));

    hasher.write_field("progressions");
    hasher.write_map(
        input.progressions,
        |h, name| h.write_str(name),
        write_progression,
    );

    hasher.write_field("classes");
    hasher.write_map(
        input.classes,
        |h, name| h.write_str(name),
        write_class_grants,
    );

    hasher.write_field("variants");
    hasher.write_map(input.variants, |h, name| h.write_str(name), write_variant);

    hasher.write_field("typed");
    hasher.write_str(input.typed_digest);
    hasher.finish()
}

/// Human-readable build provenance attached to snapshots and reports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildProvenance {
    /// Fingerprint of the compiled rule pack semantics.
    #[serde(default)]
    pub rules_fingerprint: String,
    /// Upstream PCGen data revision (e.g. a commit SHA), when known.
    #[serde(default)]
    pub data_ref: Option<String>,
    /// Game mode of the compiled pack.
    #[serde(default)]
    pub game_mode: Option<String>,
}

impl BuildProvenance {
    pub fn new(
        rules_fingerprint: impl Into<String>,
        data_ref: Option<String>,
        game_mode: Option<String>,
    ) -> Self {
        Self {
            rules_fingerprint: rules_fingerprint.into(),
            data_ref,
            game_mode,
        }
    }

    /// Compact one-line rendering for CLI/output layers.
    pub fn render(&self) -> String {
        let mut out = self.rules_fingerprint.clone();
        if let Some(data_ref) = &self.data_ref {
            let _ = write!(out, " data={data_ref}");
        }
        if let Some(game_mode) = &self.game_mode {
            let _ = write!(out, " mode={game_mode}");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::EntityId;
    use crate::rules::{
        CompiledEntity, Effect, EffectAction, EffectPhase, Provenance as EffectSource,
    };
    use crate::vocab::EntityCategory;

    fn entity(key: &str, effects: Vec<Effect>) -> CompiledEntity {
        CompiledEntity {
            id: EntityId::from_pcgen("3e", "srd", "CLASS", key),
            category: EntityCategory::Class,
            name: key.to_string(),
            type_tags: Vec::new(),
            effects,
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "test.lst".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: Default::default(),
            traits: Default::default(),
            metadata: Default::default(),
        }
    }

    fn effect(value: &str) -> Effect {
        Effect {
            phase: EffectPhase::Class,
            condition: None,
            action: EffectAction::GrantTag {
                tag: value.to_string(),
            },
            source: EffectSource::new("test.lst", "test"),
        }
    }

    #[test]
    fn fingerprint_is_stable_and_order_independent() {
        let a = entity("Fighter", vec![effect("A")]);
        let b = entity("Wizard", vec![effect("B")]);
        let progressions = BTreeMap::new();
        let variants = BTreeMap::new();

        let first = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &["a.pcc".to_string(), "b.pcc".to_string()],
            entities: &[a.clone(), b.clone()],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        let second = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &["b.pcc".to_string(), "a.pcc".to_string()],
            entities: &[b, a],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        assert_eq!(first, second);
        assert!(first.starts_with("fnv1a64:"));
    }

    #[test]
    fn fingerprint_changes_with_creature_traits() {
        let progressions = BTreeMap::new();
        let variants = BTreeMap::new();
        let mut with_traits = entity("Fighter", vec![]);
        with_traits.traits.vision.push("Darkvision".to_string());

        let base = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &[],
            entities: &[entity("Fighter", vec![])],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        let changed = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &[],
            entities: &[with_traits],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        assert_ne!(base, changed);
    }

    #[test]
    fn fingerprint_changes_with_semantics() {
        let progressions = BTreeMap::new();
        let variants = BTreeMap::new();
        let base = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &[],
            entities: &[entity("Fighter", vec![effect("A")])],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        let changed = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &[],
            entities: &[entity("Fighter", vec![effect("B")])],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        assert_ne!(base, changed);
    }

    #[test]
    fn hash_parts_is_separator_safe() {
        let ab = hash_parts(&["ab".to_string(), "c".to_string()]);
        let bc = hash_parts(&["a".to_string(), "bc".to_string()]);
        assert_ne!(ab, bc);
    }

    #[test]
    fn decimal_len_prefix_matches_legacy_format_bytes() {
        // Verify zero-alloc decimal length prefix matches `format!("{}:", s.len())` exactly.
        for sample in ["", "a", "hello", "0123456789abcdef"] {
            let mut h1 = FingerprintHasher::new();
            h1.write(sample);

            let mut h2 = FingerprintHasher::new();
            let prefix = format!("{}:", sample.len());
            h2.write_raw(prefix.as_bytes());
            h2.write_raw(sample.as_bytes());

            assert_eq!(h1.finish(), h2.finish(), "mismatch on sample '{sample}'");
        }
    }
}
