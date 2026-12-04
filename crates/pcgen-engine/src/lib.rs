//! Deterministic runtime engine and character snapshot model.

pub mod error;
pub use error::{EngineError, EngineResult};

mod ability_damage;
mod ambush;
mod ambush_hinder;
pub mod animal_companion;
mod attack_wards;
mod augment_familiar;
pub mod bab;
pub mod bard;
pub mod bard_freedom;
pub mod bard_greatness;
pub mod bard_heroics;
pub mod bonus_feats;
mod companion_feats;
mod companion_scene;
mod concentration;
mod confusion_movement;
mod cursed_blow;
mod dark_companion;
pub mod draft;
mod dragon_adaptation;
mod dragon_aura;
mod dragon_totem;
mod dragon_vitality;
mod dragon_voice;
pub mod druid_actions;
mod duskblade_attunement;
pub mod effects;
pub mod engine;
mod favored_soul;
mod fear;
mod five_foot_step;
mod hexblade;
mod hexblade_familiar;
mod hexblade_known;
pub mod knight_defense;
pub mod knight_loyalty;
mod lurk_drain;
mod magic_missile;
pub mod monk_actions;
pub mod mounted_combat;
mod native_charge;
mod ninja;
mod ninja_ghost;
mod ninja_ki;
mod one_round_casting;
mod poison_damage;
mod poison_use;
pub mod progression;
mod psionic_drain;
mod reactive_actions;
mod rogue_strike;
mod samurai;
mod scout;
mod sensory_ambush;
mod shield;
pub mod shield_ally;
mod single_ray;
pub mod snapshot;
pub mod social;
mod spell_components;
mod spell_resistance;
mod spellbook_learning;
mod spellbook_reconstruction;
mod spellskill;
mod spellthief;
mod spellthief_absorb;
mod spellthief_cast;
mod spellthief_detection;
mod spellthief_effect;
mod spellthief_known;
mod spellthief_resistance;
mod spellthief_sight;
mod spellthief_sla;
mod spellthief_sr;
mod spellthief_theft;
mod spirit_detection;
pub mod spirit_shaman;
mod swashbuckler;
mod warlock;
mod warlock_blast;
mod warlock_invocations;
mod warlock_skill_invocations;
mod warmage;

pub use bab::{compute_bab, derive_prereq_bab};
pub use draft::{
    default_character_type, CharacterDraft, ClassLevelSummary, DraftCompanion, DraftSpell,
};
pub use effects::{apply_effects, EffectState};
pub use engine::{lane_summary, Engine};
pub use progression::{evaluate_class_formula, ClassProgress};
pub use snapshot::{
    alignment_morality, AbilityPoolUsage, CharacterSnapshot, ClassInteraction, CompanionSnapshot,
    SpellEffectApplication, TurningMode, TurningSnapshot,
};

mod pools;
mod skill_mastery;

mod bonuses;
mod variables;

mod derived;

pub mod magic;

pub mod metamagic;

pub mod class_actions;

pub mod class_features;

pub mod class_play;

pub mod class_resources;

pub mod targeting;

pub mod item_casting;

mod encounter_health;
pub mod feature_resolution;
pub mod spell_defenses;
pub mod spell_saves;

pub mod necromancy;

mod tactical_features;

mod combat;

mod spell_impacts;

mod touch_charges;

pub mod martial;

pub mod martial_case;

pub mod incarnum;
pub mod incarnum_case;
pub mod joker;
pub mod spell_features;

pub mod build;

pub mod execution;

pub mod cases;

pub mod environment;

pub mod tracking;

pub mod favored_enemy;

pub mod paladin;
mod paladin_detection;

pub mod aging;

pub mod rogue;

pub mod spirit_form;

pub mod spirit_warding;

mod heal;

pub mod native_experience;

pub mod favored_spirits;

mod weapon_finesse;

mod ardent;
mod consumption_aura;
mod consumption_mantle;
mod corruption_aura;
mod divine_mind;
mod fate_granted;
mod grapple_escape;
mod loyal_death;
mod magic_mantle;
mod mantle_access;
mod mantle_catalog;
mod mantle_confusion;
mod mantle_elements_aura;
mod mantle_fate;
mod mantle_light_countering;
mod mantle_senses;
mod native_powers;
mod object_sunder;
mod ordinary_casting;
mod pain_mantle;
mod painful_strike;
mod physical_power;
mod repose;
mod weaken_heart;

mod psionic_focus;

mod time_mantle;

mod spontaneous_domain;

pub use spontaneous_domain::DomainPreparationOption;

mod cleric_faith;

mod cleric_war;

mod domain_spell_level;

mod magic_domain;

pub use magic_domain::MagicDomainScrollEligibility;

mod barbarian_literacy;

mod core_spontaneous_known;

mod wizard_spellbook;

mod wizard_specialization;

pub mod minmax_cases;

pub mod native_overrides;
