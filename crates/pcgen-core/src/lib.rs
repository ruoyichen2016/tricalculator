//! PCGen-Rust core: IDs, exact arithmetic, rule IR, advancement frames,
//! Gestalt policy, and the two graph algorithms the domain needs.
//!
//! The design follows the Tri20 separation between a compatibility
//! importer and a deterministic runtime.  This crate is the runtime
//! vocabulary; it deliberately contains no PCGen `.lst` parsing.

pub mod abstract_values;
pub mod advancement;
pub mod algorithms;
pub mod ambush;
pub mod ambush_hinder;
pub mod ardent;
pub mod class_grant;
pub mod consumption_aura;
pub mod consumption_mantle;
pub mod coords;
pub mod corruption_aura;
pub mod creature_body;
pub mod decisions;
pub mod dragon_aura;
pub mod druid;
pub mod encounter_ledger;
pub mod encounter_ledger_mirrors;
pub mod error;
pub mod extensions;
pub mod facet_mask;
pub mod fate_granted;
pub mod fear;
pub mod hexblade;
pub mod knight_defeat;
pub mod knight_tumble;
pub mod loyal_death;
pub mod lurk;
pub mod magic_mantle;
pub mod magic_track;
pub mod mechanisms;
pub mod monster_progression;
pub mod movement;
pub mod native_powers;
pub mod ordinary_casting;
pub mod pain_mantle;
pub mod painful_strike;
pub mod repose;
pub mod rule_lens;
pub mod samurai;
pub mod sensory_ambush;
pub mod slot_algebra;
pub mod spirit_shaman;
pub mod stat_dag;
pub mod subordinates;
pub mod sunder;
pub mod warlock;
pub mod weaken_heart;
pub mod weapon_modes;

pub use class_grant::{ClassGrant, GrantMode};
pub use rules::{
    collapse_damage_reduction, AbilityRef, AddedDomain, CampaignSpec, ClassSpec, DamageReduction,
    DamageReductionSpec, ExchangeLevel, FactSpec, ItemSpec, MovementSpec, NaturalAttack,
    ProhibitedSpell, ProhibitionTarget, RaceSpec, SaveSpec, SkillRequirement, SkillSpec,
    SpellDescriptorSpec, SpellSchoolSpec, SpellSchoolSubSpec, SpellTypeSpec, VisionSpec,
};
pub mod books;
pub mod domain;
pub mod environment;
pub mod equipment;
pub mod faith;
pub mod fingerprint;
pub mod formula_vocab;
pub mod pack;
pub mod social;

pub use books::{
    BookSummary, EditionVariantRecord, LegacyPolicy, RewriteStage, SourceCitation, SourceTier,
};
pub use pack::{
    CampaignSource, CompiledPackHeader, CompiledRulePack, ImportReport, RuntimeCacheSlot,
};
pub mod gestalt;
pub mod identity;
pub mod progression;
pub mod psionics;
pub mod rational;
pub mod rules;
pub mod skill_rules;
pub mod tagclass;
pub mod variants;
pub mod vocab;

pub use advancement::{AdvancementFrame, AdvancementLane, LaneId};
pub use algorithms::{strongly_connected_components, topological_sort};
pub use creature_body::{
    build_race_slot_tree, compose_racial_patches, compose_racial_patches_strict,
    resolve_creature_body, resolve_race_art_patches, AbilityRule, AcquiredTemplateStep,
    AlternateRacialTrait, AppliedTemplateRecord, CreatureBody, HitDieTransform, MovementTransform,
    RaceBranchAxis, RacialTraitSlot, SizeTransform, TemplateCostModel, TemplateTransform,
};
pub use domain::{
    AbilityCategoryDefinition, AbilityDefinition, AlignmentDefinition, AttackProgression,
    BonusFeatTrack, CastingType, ClassDefinition, ClassProgression, CompanionBonus,
    CompanionModDefinition, CreatureTraits, DeityDefinition, DomainDefinition, DomainSpell,
    EquipmentDefinition, EquipmentModifierDefinition, KitDefinition, KitEntry, RaceDefinition,
    RacePlayability, SaveProgression, SizeDefinition, SkillDefinition, SpellDefinition,
    SpellPowerType, StatDefinition, TemplateDefinition, TemplateKind, TypedDefinitions,
};
pub use error::{CoreError, CoreResult};
pub use faith::{evaluate_faith, FaithDecision};
pub use fingerprint::{
    hash_parts, rules_fingerprint, stable_fingerprint, BuildProvenance, RuleFingerprintInput,
};
pub use gestalt::{
    plan_gestalt, plan_gestalt_incremental, ClassProgressSource, CollectionMode, DivineTrack,
    FaithPolicy, GestaltDiagnostic, GestaltFramePlan, GestaltPlan, GestaltPolicy,
    IncrementalGestaltUpdate, MergeMode, PrestigeSlotCost,
};
pub use identity::EntityId;
pub use incarnum::SoulmeldDefinition;
pub use monster_progression::{
    apply_monster_advancement, default_reach_for_size_rank, default_space_for_size_rank, dragon_hd,
    dragon_natural_armor, dragon_natural_attacks_for_size, dragon_projection_for_lens,
    expand_parametric_hydra, expand_parametric_species, expand_tiered_species,
    expand_true_dragon_species, hydra_head_word, size_advancement_step_deltas,
    step_natural_attack_damage, DragonAgeEffect, DragonAgeTierSpec, DragonLensProjection,
    ExpandedMonsterRace, MonsterAdvancement, MonsterChassisKind, MonsterProgressionRef,
    MonsterTierEntry, ParametricHydraSpec, ParametricSpeciesSpec, SizeAdvancementDelta,
    TierScopedEffect, TieredSpeciesSpec, TrueDragonChassis, TrueDragonSpeciesSpec,
    DRAGON_AGE_CATEGORIES,
};
pub use pact_binding::{PactBindingClass, VestigeDefinition};
pub use progression::SaveKind;
pub use psionics::{
    ability_bonus_power_points, base_power_points, total_power_points, PowerDefinition,
    PsionicClass, PsionicRepertoireMode,
};
pub use rational::{Rational, RationalError};
pub use rules::{
    normalize_size, parse_stat_dag_bonus_type, size_at_least, size_at_most, size_rank,
    AlternateWeaponProfile, BonusTypePolicy, CategoryCoverage, CompiledEntity, Contribution,
    Effect, EffectAction, EffectPhase, EntityMetadata, Explanation, Modifier, ModifierOperation,
    Predicate, Provenance, RuleCoverage, StackPolicyKind, TemporaryValue, SIZE_ORDER,
};
pub use shadow_magic::{MysteryDefinition, MysteryGrade, ShadowMagicClass};
pub use tagclass::{
    bucket_for_unsupported, classify as classify_tag, is_allowlisted, TagBucket, TagClass,
};
pub use truenaming::{TruenamingClass, UtteranceDefinition, UtteranceLexicon};
pub use variants::{feature_match_key, feature_name, line_owner, ReplaceTarget, VariantDefinition};
pub use vocab::{ChoiceKind, EntityCategory};
pub use warlock::{InvocationClass, InvocationDefinition};

pub mod character;
pub use character::{
    default_character_type, CharacterDraft, ClassLevelSummary, DraftCompanion, DraftSpell,
};

pub mod magic;

pub mod class_play;

pub mod necromancy;

pub mod tactics;

pub mod combat;

pub mod martial;

pub mod incarnum;
pub mod pact_binding;
pub mod shadow_magic;
pub mod truenaming;

pub mod build;

pub mod actions;

pub mod tracking;

pub mod favored_enemy;

pub mod aging;

pub mod rogue;
pub mod spelltheft;

pub mod bard;

pub mod experience;
