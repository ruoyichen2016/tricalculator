//! Spell access and cast transformations. Slot cost, effective spell level and
//! caster level are separate quantities; none stands in for the others.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// CAr p.15: immutable evidence of an immediate Watchful Spirit reroll.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WatchfulSpiritInitiative {
    pub source: String,
    pub original: u32,
    pub reroll: u32,
    pub selected: u32,
    pub modifier: i32,
    pub total: i64,
    pub seconds: u64,
}

/// CAr pp.15–16: a permanent spell/modification pair acquired at a class level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WuJenSpellSecret {
    pub spell: String,
    pub modification: SpellRule,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExtraWuJenSpellSecret {
    pub secret: WuJenSpellSecret,
    pub taboo: String,
    pub acquired_at: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WuJenBookAcquisition {
    pub book: String,
    pub spells: Vec<String>,
    pub character_level: u32,
    pub intelligence_modifier: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WuJenBookAccess {
    #[serde(default)]
    pub capacity: Option<SpellbookCapacity>,
    pub available: bool,
    pub source: String,
    pub seconds: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellbookCapacity {
    pub pages: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WuJenWriting {
    pub spell: String,
    pub level: u32,
    pub document: String,
    pub source: String,
    pub scroll: bool,
    pub deciphered: bool,
    pub deciphering: Vec<WritingDecipherResult>,
    pub studies: Vec<SpellbookStudy>,
    #[serde(default)]
    pub inscriptions: Vec<SpellbookInscription>,
    #[serde(default)]
    pub scroll_consumed: Option<(u64, String)>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellbookInscription {
    pub book: String,
    pub started: u64,
    pub ready: u64,
    pub pages: u32,
    pub reserved_material_pages: u32,
    pub source: String,
    pub completed: Option<u64>,
    pub abandoned: Option<(u64, String, u32, u32)>,
    #[serde(default)]
    pub completed_character_level: Option<u32>,
    #[serde(default)]
    pub completed_source: Option<String>,
    #[serde(default)]
    pub copied_spell: Option<crate::DraftSpell>,
    #[serde(default)]
    pub reserved_material_cp: Option<u64>,
    #[serde(default)]
    pub abandoned_consumed_cp: Option<u64>,
}
impl SpellbookInscription {
    pub fn reserved_material_value_cp(&self) -> u64 {
        self.reserved_material_cp
            .unwrap_or(u64::from(self.reserved_material_pages) * 10000)
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SpellbookInkStock {
    pub available_pages: u32,
    pub events: BTreeMap<String, SpellbookInkEvent>,
    #[serde(default)]
    pub available_cp: Option<u64>,
}
impl SpellbookInkStock {
    pub fn available_value_cp(&self) -> u64 {
        self.available_cp
            .unwrap_or(u64::from(self.available_pages) * 10000)
    }
    pub fn set_available_value_cp(&mut self, value: u64) {
        self.available_cp = Some(value);
        self.available_pages = 0;
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellbookInkEvent {
    pub seconds: u64,
    pub available_change: i64,
    pub consumed_pages: u32,
    pub source: String,
    #[serde(default)]
    pub available_change_cp: Option<i64>,
    #[serde(default)]
    pub consumed_cp: Option<u64>,
}
impl SpellbookInkEvent {
    pub fn delta_value_cp(&self) -> Option<i64> {
        self.available_change_cp
            .or_else(|| self.available_change.checked_mul(10000))
    }
    pub fn consumed_value_cp(&self) -> u64 {
        self.consumed_cp
            .unwrap_or(u64::from(self.consumed_pages) * 10000)
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpellbookReconstructionMode {
    PreparedMemory,
    DuplicateBook { source_book: String },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WuJenBookReconstruction {
    pub mode: SpellbookReconstructionMode,
    pub spell: crate::DraftSpell,
    pub started: u64,
    pub ready: u64,
    pub pages: u32,
    pub material_cp: u64,
    pub prepared_key: String,
    pub source: String,
    pub completed: Option<SpellbookReconstructionCompletion>,
    pub abandoned: Option<(u64, String, u64, u32)>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellbookReconstructionCompletion {
    pub seconds: u64,
    pub character_level: u32,
    pub prepared_copies: u32,
    pub prepared_before: u32,
    pub prepared_after: u32,
    pub slot_before: u32,
    pub slot_after: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WritingDecipherResult {
    pub seconds: u64,
    pub total: Option<i64>,
    pub passed: bool,
    pub method: String,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellbookStudy {
    pub started: u64,
    pub ready: u64,
    pub ranks: f64,
    pub result: Option<SpellbookStudyResult>,
    #[serde(default)]
    pub abandoned: Option<(u64, String)>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellbookStudyResult {
    pub seconds: u64,
    pub total: i64,
    pub dc: u32,
    pub understood: bool,
    pub ranks: f64,
    pub source: String,
    #[serde(default)]
    pub die: Option<u32>,
    #[serde(default)]
    pub take_ten: bool,
    #[serde(default)]
    pub threatened_or_distracted: bool,
    #[serde(default)]
    pub school_modifier: i32,
    #[serde(default)]
    pub included_school_modifier: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CreationBonusLanguage {
    pub language: String,
    pub capacity: u32,
    pub wu_jen_substitution: bool,
    pub eligibility_source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OneRoundCasting {
    #[serde(default = "one_round_spell_level")]
    pub spell_level: u32,
    #[serde(default)]
    pub distractions: BTreeMap<String, OneRoundDistractionCheck>,
    #[serde(default)]
    pub completed_at: Option<u64>,
    #[serde(default)]
    pub arcane_failure_percent: u32,
    #[serde(default)]
    pub arcane_failure_die: Option<u32>,
    pub effect: crate::class_play::CastEffect,
    pub started_turn: u64,
    pub ready_at: u64,
    pub injuries: Vec<OneRoundCastingInjury>,
    pub ended: Option<String>,
    pub completed: bool,
}
fn one_round_spell_level() -> u32 {
    1
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OneRoundDistraction {
    VigorousMotion,
    ViolentMotion,
    ExtraordinaryMotion,
    Entangled,
    BlindingWindRain,
    WindDrivenDebris,
    DefensiveCasting,
    NondamagingSpell,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OneRoundDistractionCheck {
    pub kind: OneRoundDistraction,
    pub source: String,
    pub die: u32,
    pub total: i64,
    pub dc: i64,
    pub passed: bool,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HailOfStoneArea {
    pub x: i32,
    pub y: i32,
    pub recipients: std::collections::BTreeSet<String>,
    pub seconds: u64,
    pub geometry_source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OneRoundCastingInjury {
    #[serde(default)]
    pub source_hit: Option<String>,
    #[serde(default)]
    pub total: Option<i64>,
    pub damage: i64,
    pub continuous: bool,
    pub die: Option<u32>,
    pub passed: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WuJenElement {
    Earth,
    Fire,
    Metal,
    Water,
    Wood,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WuJenTabooBreach {
    /// Extra feat slot is authoritative when present; taboo_level is then 0.
    #[serde(default)]
    pub extra_secret_slot: Option<u32>,
    pub taboo_level: u32,
    pub taboo: String,
    pub source: String,
    pub seconds: u64,
    pub cleared_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuardianSpiritSave {
    #[serde(default)]
    pub kind: GuardianSpiritSaveKind,
    pub casting: String,
    pub round: u32,
    pub seconds: u64,
    pub reroll: u32,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GuardianSpiritSaveKind {
    #[default]
    Spell,
    Poison,
    SlipperyMind,
    Disease,
    DiseaseSecondary,
    NegativeLevel,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassMagic {
    /// Slot eligibility and bonus slots still use the class casting ability.
    #[serde(default)]
    pub save_dc_ability: Option<String>,
    #[serde(default)]
    pub incarnum: Option<crate::incarnum::IncarnumClass>,
    #[serde(default)]
    pub martial: Option<crate::martial::MartialClass>,
    #[serde(default)]
    pub diseases: Vec<crate::necromancy::DiseaseRule>,
    #[serde(default)]
    pub choices: Vec<ClassChoiceRule>,
    #[serde(default)]
    pub progression: Vec<FeatureLevel>,
    #[serde(default)]
    pub proficiencies: Vec<ProficiencyGrant>,
    #[serde(default)]
    pub advanced_learning: Option<LearningRule>,
    #[serde(default)]
    pub prepared_entire_list: bool,
    #[serde(default)]
    pub caster_level_formula: Option<String>,
    #[serde(default)]
    pub first_spell_level: u32,
    #[serde(default)]
    pub feature_values: Vec<FeatureFormula>,
    #[serde(default)]
    pub bonus_feats: Vec<BonusFeatGrant>,
    #[serde(default)]
    pub cloaked_casting: bool,
    #[serde(default)]
    pub sudden_grants: Vec<SuddenGrant>,
    #[serde(default)]
    pub improved_metamagic: Option<u32>,
    #[serde(default)]
    pub instant_metamagic: Vec<DailyUseTier>,
    #[serde(default)]
    pub trigger_from_level: Option<u32>,
    #[serde(default)]
    pub seize_from_level: Option<u32>,
    #[serde(default)]
    pub snatch_from_level: Option<u32>,
    #[serde(default)]
    pub sacred_features: bool,
    #[serde(default)]
    pub sacred_spells: Vec<LimitedSpellFeature>,
    #[serde(default)]
    pub domains: Vec<DomainAccess>,
    #[serde(default)]
    pub edge_ability: Option<String>,
    #[serde(default)]
    pub armored_casting: Option<ArmoredCasting>,
    #[serde(default)]
    pub wings: Option<WingsFeature>,
    #[serde(default)]
    pub exorcism_from_level: Option<u32>,
    #[serde(default)]
    pub detections: Vec<DetectionFeature>,
    #[serde(default)]
    pub descriptor_bonuses: Vec<DescriptorBonus>,
    #[serde(default)]
    pub metamagic_features: Vec<MetamagicFeature>,
    #[serde(default)]
    pub school_choice: Option<SchoolChoice>,
    #[serde(default)]
    pub entry_forbidden_schools: Vec<String>,
    #[serde(default)]
    pub knows_entire_list: bool,
    #[serde(default)]
    pub list_access: Vec<ListAccess>,
    #[serde(default)]
    pub turning_from_level: Option<u32>,
    #[serde(default)]
    pub turning_mode: Option<TurningModeRule>,
    #[serde(default)]
    pub tapestry_from_level: Option<u32>,
    #[serde(default)]
    pub enlarged_tapestry_level: Option<u32>,
    #[serde(default)]
    pub entry_spells_any: Vec<String>,
    #[serde(default)]
    pub entry_states: Vec<String>,
    #[serde(default)]
    pub psionic: Option<crate::psionics::PsionicClass>,
    #[serde(default)]
    pub invocations: Option<crate::warlock::InvocationClass>,
    #[serde(default)]
    pub pact_binding: Option<crate::pact_binding::PactBindingClass>,
    #[serde(default)]
    pub shadow_magic: Option<crate::shadow_magic::ShadowMagicClass>,
    #[serde(default)]
    pub truenaming: Option<crate::truenaming::TruenamingClass>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassChoiceRule {
    pub key: String,
    pub label: String,
    pub at_level: u32,
    pub options: Vec<ClassChoiceOption>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassChoiceOption {
    #[serde(default)]
    pub breath: Option<BreathRule>,
    pub value: String,
    pub alignments: Vec<String>,
    pub class_skills: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListAccess {
    #[serde(default)]
    pub schools: Vec<String>,
    #[serde(default)]
    pub target_class: Option<String>,
    #[serde(default)]
    pub power: Option<crate::SpellPowerType>,
    #[serde(default)]
    pub max_spell_level: Option<u32>,
    pub at_level: u32,
    pub list: String,
    pub divine_unless_on: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellRule {
    Heighten,
    Earth,
    Versatile,
    Sanctum,
    Persistent,
    Extend,
    Enlarge,
    DivineMetamagic,
    Empower,
    Maximize,
    Silent,
    Still,
    Quicken,
    Widen,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellRange {
    Personal,
    Touch,
    Close,
    Medium,
    Long,
    Fixed,
    #[default]
    Unknown,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellProfile {
    /// This profile requires one ranged touch attack before its target effect.
    #[serde(default)]
    pub ranged_touch: bool,
    /// Verified intrinsic AC, save, healing or temporary-hit-point benefit.
    #[serde(default)]
    pub spellguard_defensive: bool,
    #[serde(default)]
    pub touch_uses: Option<String>,
    #[serde(default)]
    pub impact: Option<crate::combat::TouchImpact>,
    #[serde(default)]
    pub damage_kind: Option<crate::combat::DamageKind>,
    #[serde(default)]
    pub affects_objects: Option<bool>,
    #[serde(default)]
    pub casting_time: Option<SpellCastingTime>,
    #[serde(default)]
    pub energy: Option<Energy>,
    /// Same-target damage every round, including the initial hit. Formula in CASTERLEVEL.
    #[serde(default)]
    pub recurring_rounds: Option<String>,
    #[serde(default)]
    pub defense: Option<SpellDefenseRule>,
    #[serde(default)]
    pub widenable: Option<bool>,
    #[serde(default)]
    pub damage: Option<DamageProfile>,
    #[serde(default)]
    pub hit_point_damage: Option<bool>,
    #[serde(default)]
    pub somatic: Option<bool>,
    #[serde(default)]
    pub verbal: Option<bool>,
    /// Whether material or focus components require physical manipulation.
    /// A zero gold cost does not establish their absence.
    #[serde(default)]
    pub material_or_focus: Option<bool>,
    #[serde(default)]
    pub material_cost_gp: Option<u32>,
    #[serde(default)]
    pub xp_cost: Option<u32>,
    #[serde(default)]
    pub variable_numeric_effect: Option<bool>,
    #[serde(default)]
    pub range: SpellRange,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub instantaneous: Option<bool>,
    #[serde(default)]
    pub discharged: Option<bool>,
    #[serde(default)]
    pub harmless_or_willing: Option<bool>,
    #[serde(default)]
    pub targets_creatures: Option<bool>,
    #[serde(default)]
    pub targeting: Option<TargetingRule>,
    #[serde(default)]
    pub fixed_range_feet: Option<u32>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CastRequest {
    #[serde(default)]
    pub spellguard_touch: bool,
    #[serde(default)]
    pub quick_cast: bool,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub target_denied_dex: bool,
    /// Actual qualifying affected foes keyed by actor ID, each with context source.
    #[serde(default)]
    pub cloaked_target_sources: BTreeMap<String, String>,
    #[serde(default)]
    pub instant_metamagic: Option<SpellRule>,
    #[serde(default)]
    pub instant_spent: u32,
    #[serde(default)]
    pub sudden: Vec<SpellRule>,
    #[serde(default)]
    pub sudden_spent: BTreeMap<String, u32>,
    /// Optional situational armor check; omission makes no armor claim.
    #[serde(default)]
    pub armor: Option<ArmorContext>,
    #[serde(default)]
    pub tapestry_targets: Option<TapestryTargets>,
    pub class_id: String,
    pub spell: String,
    /// Explicit adjudication: Earth Spell counts the slot replaced by Versatile.
    #[serde(default)]
    pub earth_uses_virtual_slot: bool,
    /// Chosen Heighten level, not a caster level or slot level.
    #[serde(default)]
    pub heighten_to: Option<u32>,
    #[serde(default)]
    pub metamagic: Vec<SpellRule>,
    #[serde(default)]
    pub versatile: bool,
    #[serde(default)]
    pub earth: bool,
    #[serde(default)]
    pub on_stone_or_unworked_earth: bool,
    #[serde(default)]
    pub inside_sanctum: bool,
    /// One selected Divine Metamagic feat application.
    #[serde(default)]
    pub divine_metamagic: Option<SpellRule>,
    #[serde(default)]
    pub turning_spent: u32,
    #[serde(default)]
    pub slots_spent: BTreeMap<u32, u32>,
    #[serde(default)]
    pub tapestry: bool,
    #[serde(default)]
    pub quiescent: bool,
    #[serde(default)]
    pub stored_spells: u32,
}

/// Rules for applying metamagic without recasting a spell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MetamagicMode {
    Cooperative,
    Effect,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetamagicFeature {
    pub mode: MetamagicMode,
    pub at_level: u32,
    pub dc_base: u32,
    pub dc_per_spell_level: u32,
    pub uses_base: u32,
    pub uses_ability: String,
    pub action: String,
    pub excluded: Vec<SpellRule>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchoolChoice {
    pub at_level: u32,
    pub choice_key: String,
    pub allowed: Vec<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetamagicCost {
    pub slot_increase: u32,
    pub casting_only: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MetamagicRequest {
    pub mode: MetamagicMode,
    pub spell: String,
    /// The ORIGINAL caster's spell list, not the incantatrix's casting track.
    pub spell_list: String,
    #[serde(default)]
    pub existing: Vec<SpellRule>,
    pub apply: SpellRule,
    #[serde(default)]
    pub inside_sanctum: bool,
    /// Raw d20 roll. None requests Take 10; this is never a total bonus override.
    pub roll: Option<u32>,
    #[serde(default)]
    pub threatened: bool,
    #[serde(default)]
    pub distracted: bool,
    #[serde(default)]
    pub spent: u32,
    #[serde(default)]
    pub adjacent: bool,
    #[serde(default)]
    pub within_effect: bool,
    #[serde(default)]
    pub willing_ally: bool,
    #[serde(default)]
    pub readied_action: bool,
    #[serde(default)]
    pub ongoing_effect: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArmoredCasting {
    pub light_from_level: u32,
    pub medium_from_level: u32,
    pub light_shield: bool,
    #[serde(default)]
    pub heavy_shield_from_level: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WingsFeature {
    pub at_level: u32,
    pub speed_feet: u32,
    pub minutes_per_level: u32,
    pub maneuverability: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectionFeature {
    pub at_level: u32,
    pub spell: String,
    pub spell_level: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DescriptorBonus {
    pub at_level: u32,
    pub descriptor: String,
    pub caster_level: i32,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArmorWeight {
    #[default]
    None,
    Light,
    Medium,
    Heavy,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShieldWeight {
    #[default]
    None,
    Buckler,
    Light,
    Heavy,
    Tower,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArmorContext {
    pub armor: ArmorWeight,
    pub shield: ShieldWeight,
    pub armor_failure: u32,
    pub shield_failure: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TapestryTargets {
    pub recipients: Vec<String>,
    /// One casting decision, shared by every recipient.
    pub choice: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum ClassActionRequest {
    MetamagicTrigger {
        spell: String,
        item_creation_feat: String,
        metamagic: Vec<SpellRule>,
        charges: u32,
        base_charges: u32,
    },
    SacredDefense {
        target_kind: String,
        desecrated: bool,
    },
    SacredSpell {
        spell: String,
        spent: u32,
    },
    GrowWings {
        spent_seconds: u32,
        use_seconds: u32,
        armor_or_restrictive_clothing: bool,
        grappling: bool,
    },
    Exorcism {
        roll: u32,
        possessor_hit_dice: u32,
        possessor_charisma: i32,
    },
    Detect {
        spell: String,
    },
    WeaveTapestry {
        class_id: String,
        roll: Option<u32>,
        threatened: bool,
        distracted: bool,
        members: Vec<String>,
    },
}

/// One independently rolled damage packet; all formulas use the resolved spell CL.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DamageProfile {
    pub dice: String,
    pub die_sides: u32,
    pub flat: String,
    pub packets: String,
    pub area: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureLevel {
    #[serde(default)]
    pub coverage: crate::build::FeatureCoverage,
    pub level: u32,
    pub name: String,
    pub summary: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuddenGrant {
    pub level: u32,
    pub feat: String,
    pub rule: SpellRule,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainAccess {
    pub level: u32,
    pub domain: String,
    pub spells: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DailyUseTier {
    pub level: u32,
    pub uses: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LimitedSpellFeature {
    pub spell: String,
    pub spell_level: u32,
    pub period: String,
    pub tiers: Vec<DailyUseTier>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProficiencyGrant {
    pub level: u32,
    pub weapon_groups: Vec<String>,
    /// Specific weapon proficiencies, independent of weapon group membership.
    #[serde(default)]
    pub weapons: Vec<String>,
    pub armor: Vec<ArmorWeight>,
    pub shields: Vec<ShieldWeight>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetingRule {
    #[serde(default)]
    pub maximum_size: Option<crate::tactics::CreatureSize>,
    #[serde(default)]
    pub requires_willing: bool,
    pub living_only: bool,
    pub allied_only: bool,
    pub creature_types: Vec<String>,
    pub max_pair_distance_feet: Option<u32>,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveKind {
    None,
    Fortitude,
    Reflex,
    Will,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveEffect {
    None,
    Negates,
    Half,
    Partial,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellDefenseRule {
    pub save: SaveKind,
    pub on_save: SaveEffect,
    pub harmless: bool,
    pub spell_resistance: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Energy {
    Acid,
    Cold,
    Electricity,
    Fire,
    Sonic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LearningRule {
    pub levels: Vec<u32>,
    pub lists: Vec<String>,
    pub schools: Vec<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureFormula {
    #[serde(default)]
    pub classification: Option<ClassAbilityClassification>,
    pub at_level: u32,
    pub name: String,
    pub values: BTreeMap<String, String>,
    #[serde(default)]
    pub daily_uses: Option<String>,
    #[serde(default)]
    pub resolution: Option<FeatureResolution>,
}

/// Source-bound classification; absence remains unknown, never inferred from effects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClassAbilityKind {
    Extraordinary,
    Supernatural,
    SpellLike,
    PsiLike,
}
impl ClassAbilityKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Extraordinary => "Extraordinary (Ex)",
            Self::Supernatural => "Supernatural (Su)",
            Self::SpellLike => "Spell-like (Sp)",
            Self::PsiLike => "Psi-like (Ps)",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassAbilityClassification {
    pub kind: ClassAbilityKind,
    pub source: String,
}
/// Executable class rules share encounter HP, saves and resource ledgers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FeatureResolution {
    KnightChallenge {
        mode: crate::tactics::ChallengeMode,
    },
    BreathWeapon,
    QuickCast,
    Vitality {
        energy: VitalityEnergy,
        self_only: bool,
        touch: bool,
        radius_feet: Option<u32>,
        dice_sides: Option<u32>,
        save: SaveKind,
        points: bool,
        cap_half: bool,
    },
    FearAura {
        radius_feet: u32,
    },
    SurpriseFeint,
    Rage,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VitalityEnergy {
    Positive,
    Negative,
    Healing,
    LivingHealing,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellCastingTime {
    Immediate,
    Swift,
    Standard,
    FullRound,
    Longer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BonusFeatGrant {
    pub level: u32,
    pub feat: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurningModeRule {
    Turn,
    Rebuke,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BreathRule {
    pub energy: Energy,
    pub cone: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SingleRayDelivery {
    pub casting: String,
    pub attack_die: u32,
    pub confirmation: Option<u32>,
    pub target_in_melee: bool,
    pub concealment: u32,
    pub concealment_die: Option<u32>,
    pub incorporeal_die: Option<u32>,
    pub defense: crate::class_play::DefenseRequest,
}
impl From<crate::warlock::EldritchBlastDelivery> for SingleRayDelivery {
    fn from(ray: crate::warlock::EldritchBlastDelivery) -> Self {
        Self {
            casting: ray.casting,
            attack_die: ray.attack_die,
            confirmation: ray.confirmation,
            target_in_melee: ray.target_in_melee,
            concealment: ray.concealment,
            concealment_die: ray.concealment_die,
            incorporeal_die: ray.incorporeal_die,
            defense: ray.defense,
        }
    }
}

/// Each attempt to prepare one copy from another caster's deciphered book.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BorrowedBookPreparation {
    pub writing: String,
    pub document: String,
    pub spell: String,
    pub seconds: u64,
    pub total: i64,
    pub dc: u32,
    pub passed: bool,
    pub source: String,
    #[serde(default)]
    pub die: Option<u32>,
    #[serde(default)]
    pub take_ten: bool,
    #[serde(default)]
    pub threatened_or_distracted: bool,
    #[serde(default)]
    pub school_modifier: i32,
    #[serde(default)]
    pub included_school_modifier: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DivineMindAura {
    Attack,
    Defense,
    Perception,
    Conflict,
    Time,
    Good,
    Evil,
    Magic,
    Law,
    Chaos,
    Guardian,
    Knowledge,
    Deception,
    PainAndSuffering,
    PhysicalPower,
    Freedom,
    Life,
    MentalPower,
    Communication,
    Death,
    ThePlanes,
    Justice,
    Energy,
    Creation,
    NaturalWorld,
    Repose,
    Force,
    Elements,
    LightAndDarkness,
    CorruptionAndMadness,
    Destruction,
    Fate,
    Consumption,
}
/// Compatibility name for callers written before mantle auras were added.
pub type DivineMindBasicAura = DivineMindAura;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindAuraState {
    #[serde(default)]
    pub element: Option<MantleElement>,
    #[serde(default)]
    pub element_source: Option<String>,
    #[serde(default)]
    pub energy: Option<Energy>,
    #[serde(default)]
    pub energy_source: Option<String>,
    pub active: Vec<DivineMindAura>,
    pub seconds: u64,
    pub source: String,
    pub meditation_started: Option<u64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementsAuraAttack {
    pub element: MantleElement,
    pub target: String,
    pub target_subtypes: Vec<String>,
    pub seconds: u64,
}
/// Sourced campaign calendar boundary; independent of encounter and rest resets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FateAuraDay {
    pub id: String,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FateAuraRoll {
    MeleeAttack,
    MeleeConfirmation,
    SpellSave,
    PsionicFocus,
    BardicKnowledge,
    PerformanceConcentration,
    Initiative,
}
/// One declared native d20. Save totals are entered scene facts, so their
/// included insight component is bound to the complete recorded defense row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FateAuraDeclaration {
    pub recipient: String,
    pub roll: FateAuraRoll,
    pub subject: String,
    pub day: String,
    pub seconds: u64,
    pub included_insight: Option<u32>,
    pub save: Option<SaveKind>,
    pub defense: Option<crate::class_play::SpellDefenses>,
    pub casting_round: Option<u32>,
    pub contact_sequence: Option<u32>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FateAuraUse {
    pub recipient: String,
    pub roll: FateAuraRoll,
    pub subject: String,
    pub day: String,
    pub seconds: u64,
    pub die: u32,
    pub bonus: i32,
    pub included_insight: i32,
    pub applied: i32,
    pub event: String,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeIllumination {
    pub casting: String,
    pub anchor: String,
    pub started: u64,
    pub expires: u64,
    pub ended: Option<(u64, String)>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightDispelOutcome {
    pub counter_casting: String,
    pub target_casting: String,
    pub seconds: u64,
    pub effective_level: u32,
    pub aura_bonus: u32,
    pub target_level: u32,
    pub dispelled: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindAuraMeditation {
    pub auras: Vec<DivineMindAura>,
    pub started: u64,
    pub ready: u64,
    pub source: String,
    pub completed: Option<u64>,
    pub interrupted: Option<(u64, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DivineMindAllyWeaponAttack {
    #[serde(default)]
    pub wielded_weapon: bool,
    #[serde(default)]
    pub included_justice_bonus: u32,
    #[serde(default)]
    pub included_pain_bonus: u32,
    pub event: String,
    pub attacker: String,
    pub target: String,
    pub die: u32,
    pub attack_bonus: i32,
    pub armor_class: i32,
    pub included_attack_morale: u32,
    pub other_attack_morale: u32,
    pub included_defense_morale: u32,
    pub other_defense_morale: u32,
    pub included_damage_morale: u32,
    pub other_damage_morale: u32,
    pub critical_multiplier: u32,
    pub weapon_source: crate::tactics::PhysicalWeaponSource,
    pub traits: Vec<crate::combat::WeaponTrait>,
    pub actual_context: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindAllyWeaponOutcome {
    #[serde(default)]
    pub energy: Option<(Energy, i64)>,
    #[serde(default)]
    pub justice_bonus: i32,
    #[serde(default)]
    pub pain_bonus: i32,
    pub event: String,
    pub attacker: String,
    pub target: String,
    pub seconds: u64,
    pub die: u32,
    pub attack_total: i32,
    pub armor_class: i32,
    pub attack_morale: u32,
    pub defense_morale: u32,
    pub damage_adjustment: i32,
    pub critical_multiplier: u32,
    pub hit: bool,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DivineMindPerceptionCheck {
    Initiative,
    Listen,
    Spot,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DivineMindAllyPerception {
    #[serde(default)]
    pub included_time_bonus: u32,
    pub event: String,
    pub actor: String,
    pub kind: DivineMindPerceptionCheck,
    pub die: u32,
    pub modifier: i32,
    pub included_morale: u32,
    pub other_morale: u32,
    pub dc: Option<i32>,
    pub actual_context: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindPerceptionOutcome {
    #[serde(default)]
    pub time_bonus: i32,
    #[serde(default)]
    pub included_time_bonus: u32,
    pub actor: String,
    pub kind: DivineMindPerceptionCheck,
    pub seconds: u64,
    pub die: u32,
    pub supplied_modifier: i32,
    pub included_morale: u32,
    pub aura_morale: u32,
    pub applied_morale: u32,
    pub total: i32,
    pub dc: Option<i32>,
    pub passed: Option<bool>,
    pub sensory_failure: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindTimeSaveBaseline {
    pub included: i32,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindFall {
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindAtonement {
    pub fall: DivineMindFall,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsionicReserve {
    pub available: u32,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsionicFocus {
    #[serde(default)]
    pub element: Option<MantleElement>,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MantleElement {
    Air,
    Earth,
    Fire,
    Water,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MantlePhysicalAbility {
    Strength,
    Dexterity,
    Constitution,
}
impl MantlePhysicalAbility {
    pub fn key(self) -> &'static str {
        match self {
            Self::Strength => "STR",
            Self::Dexterity => "DEX",
            Self::Constitution => "CON",
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhysicalPowerBoost {
    pub ability: MantlePhysicalAbility,
    pub started: u64,
    pub expires: u64,
    pub expires_before_turn: u64,
    pub hp_bonus: i64,
    pub ended: Option<u64>,
    pub source: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MantleSenseChoice {
    LowLightVision,
    Darkvision,
    DoubleLowLightVision,
    ExtendDarkvision,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightDarknessSense {
    pub choice: MantleSenseChoice,
    pub low_light_multiplier: u32,
    pub darkvision_feet: u32,
    pub character_level: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindSenseAcquisition {
    pub slot: u32,
    pub mantle: crate::character::DivineMindMantle,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsionicFocusAttempt {
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub passed: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeMantleDelayedDamage {
    #[serde(default)]
    pub deferred_survival: Option<crate::loyal_death::LoyalDeathDeclaration>,
    #[serde(default)]
    pub knight_settlement: Option<TimeMantleKnightSettlement>,
    #[serde(default)]
    pub original_attack: Option<TimeMantleAttackSource>,
    #[serde(default)]
    pub mantle_sources: Vec<TimeMantleSource>,
    pub hit: String,
    pub activated: u64,
    pub due: u64,
    pub source: String,
    pub damage: Option<i64>,
    pub original_fortitude: Option<i32>,
    pub massive_die: Option<u32>,
    #[serde(default)]
    pub massive_saved: Option<bool>,
    pub resolved: Option<u64>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeKnightSettlementStatus {
    MatchingContext,
    ChangedContext,
    MissingImpactEvidence,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeMantleKnightSettlement {
    #[serde(default)]
    pub resolution: Option<TimeKnightResolution>,
    #[serde(default)]
    pub context: Option<TimeMantleAttackSource>,
    pub before: i64,
    pub after: i64,
    pub seconds: u64,
    pub status: TimeKnightSettlementStatus,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeKnightContextChoice {
    Impact,
    Settlement,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeKnightResolution {
    pub choice: TimeKnightContextChoice,
    pub seconds: u64,
    pub lost_uses: u32,
    pub gained_use: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeMantleAttackSource {
    pub attacker: String,
    pub target: String,
    pub registered_seconds: Option<u64>,
    pub knight_level: u32,
    pub lawful_knight: bool,
    pub fighting_challenge: bool,
    pub test_of_mettle: bool,
    pub mettle_reward_used: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TimeMantleSource {
    pub class_id: String,
    pub acquisition_source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindSourceAlignment {
    pub alignment: String,
    pub source: String,
    pub seconds: u64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindResistanceBaseline {
    pub included: [u32; 3],
    pub saves: [i32; 3],
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DivineMindKnowledgeRequest {
    #[serde(default)]
    pub spend_knowledge_focus: bool,
    pub question: String,
    pub actor: String,
    pub skill: String,
    pub die: u32,
    pub dc: i32,
    pub actual_ranks: f64,
    pub modifier: i32,
    pub included_aura: u32,
    pub source: String,
    pub actual_context: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindKnowledgeOutcome {
    #[serde(default)]
    pub mantle_sources: Vec<KnowledgeMantleSource>,
    #[serde(default)]
    pub focus_bonus: i32,
    #[serde(default)]
    pub fate_mantle_bonus: i32,
    pub question: String,
    pub actor: String,
    pub skill: String,
    pub seconds: u64,
    pub ranks: f64,
    pub die: u32,
    pub dc: i32,
    pub total: i64,
    pub aura: i32,
    pub passed: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnowledgeMantleSource {
    pub class_id: String,
    pub acquisition_source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeintTiming {
    pub expires_own_turn: Option<u64>,
    pub spell_eligible: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeintAcProvenance {
    pub normal_ac: i32,
    pub touch_ac: i32,
    pub included_dodge: i32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhysicalPowerCheckRequest {
    #[serde(default)]
    pub resist_bull_rush: bool,
    #[serde(default)]
    pub included_earth: u32,
    #[serde(default)]
    pub spend_freedom_focus: bool,
    #[serde(default)]
    pub execute_pin_escape: bool,
    #[serde(default)]
    pub escape_artist: bool,
    #[serde(default)]
    pub resist_or_escape: bool,
    #[serde(default)]
    pub included_freedom: u32,
    pub event: String,
    pub actor: String,
    pub opponent: String,
    pub grapple: bool,
    pub die: u32,
    pub opposed_die: u32,
    pub modifier: i32,
    pub opposing_modifier: i32,
    pub included_aura: u32,
    pub strength: u32,
    pub opposing_strength: u32,
    pub source: String,
    pub actual_context: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhysicalPowerCheckOutcome {
    #[serde(default)]
    pub freedom_source: Option<MantleFocusSource>,
    #[serde(default)]
    pub earth: i32,
    #[serde(default)]
    pub freedom_mantle: i32,
    #[serde(default)]
    pub freedom: i32,
    pub request: PhysicalPowerCheckRequest,
    pub seconds: u64,
    pub aura: i32,
    pub total: i64,
    pub opposed: i64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MantleFocusSource {
    pub class_id: String,
    pub manifester_level: u32,
    pub acquisition_source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrappleEscapeOpponent {
    /// Actual self/opponent d20 pairs, consumed only while exactly tied.
    #[serde(default)]
    pub rerolls: Vec<[u32; 2]>,
    pub actor: String,
    pub holding: bool,
    pub die: Option<u32>,
    pub modifier: Option<i32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrappleEscapeRequest {
    #[serde(default)]
    pub spend_freedom_focus: bool,
    pub event: String,
    pub die: u32,
    pub opponents: Vec<GrappleEscapeOpponent>,
    pub x: i32,
    pub y: i32,
    pub destination_clear: bool,
    pub actual_context: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrappleEscapeOutcome {
    #[serde(default)]
    pub freedom_source: Option<MantleFocusSource>,
    #[serde(default)]
    pub freedom_mantle: i32,
    #[serde(default)]
    pub own_totals: std::collections::BTreeMap<String, i64>,
    pub request: GrappleEscapeRequest,
    pub seconds: u64,
    pub modifier: i64,
    pub total: i64,
    pub opposed: std::collections::BTreeMap<String, i64>,
    pub passed: bool,
    pub released: Vec<crate::class_play::EncounterCondition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuraMindlinkExchange {
    pub sender: String,
    pub recipient: String,
    pub message: String,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeathAuraObservation {
    pub observer: String,
    pub target: String,
    pub seconds: u64,
    pub condition: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanarAuraLocation {
    pub target: String,
    pub seconds: u64,
    pub x: i32,
    pub y: i32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JusticeAttackRecord {
    pub attacker: String,
    pub target: String,
    pub seconds: u64,
    pub target_was_ally: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindAuraHealing {
    pub target: String,
    pub aura: DivineMindAura,
    pub started: u64,
    pub through: u64,
    pub interval: u64,
    pub points: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindForceGrant {
    pub turn: u64,
    pub seconds: u64,
    pub source: String,
    pub recipients: std::collections::BTreeMap<String, Option<u64>>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TouchIncorporealDefense {
    pub casting: String,
    pub contact: u32,
    pub target: String,
    pub seconds: u64,
    pub force_aura: bool,
    pub die: Option<u32>,
    pub ignored: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnergyMantleResistance {
    #[serde(default)]
    pub acquisition: Option<EnergyMantleSource>,
    pub energy: Energy,
    pub amount: u32,
    pub started: u64,
    pub expires: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnergyMantleSource {
    pub class_id: String,
    pub class_level: u32,
    pub wisdom: i32,
    pub mantle_source: String,
}
