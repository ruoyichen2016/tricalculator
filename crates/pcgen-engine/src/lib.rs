//! Deterministic runtime engine and character snapshot model.

pub mod bab;
pub mod bard;
pub mod bard_heroics;
pub mod bard_freedom;
pub mod bard_greatness;
pub mod monk_actions;
pub mod druid_actions;
mod dragon_vitality;
mod duskblade_attunement;
mod dark_companion;
mod dragon_aura;
mod dragon_adaptation;
mod dragon_totem;
mod dragon_voice;
mod fear;
pub mod animal_companion;
pub mod knight_defense;
pub mod mounted_combat;
mod scout;
mod ninja;
mod ninja_ki;
mod ninja_ghost;
mod poison_use;
mod poison_damage;
mod ability_damage;
mod rogue_strike;
mod lurk_drain;
mod psionic_drain;
mod ambush;
mod attack_wards;
mod five_foot_step;
mod ambush_hinder;
mod sensory_ambush;
mod spellthief;
mod spellskill;
mod cursed_blow;
mod samurai;
pub mod spirit_shaman;
mod spirit_detection;
mod hexblade;
mod spellthief_detection;
mod spellthief_sight;
mod spellthief_theft;
mod spellthief_cast;
mod spell_components;
mod spellthief_known;
mod hexblade_known;
mod hexblade_familiar;
mod augment_familiar;
mod spellthief_resistance;
mod spellthief_sr;
mod spellthief_absorb;
mod reactive_actions;
mod spellthief_sla;
mod spellthief_effect;
mod favored_soul;
mod warlock;
mod warlock_invocations;
mod warlock_skill_invocations;
mod warlock_blast;
mod single_ray;
mod confusion_movement;
mod warmage;
mod spellbook_learning;
mod spellbook_reconstruction;
mod one_round_casting;
mod concentration;
mod magic_missile;
mod shield;
mod spell_resistance;
mod swashbuckler;
mod native_charge;
pub mod knight_loyalty;
pub mod shield_ally;
mod companion_feats;
mod companion_scene;
pub mod draft;
pub mod effects;
pub mod engine;
pub mod progression;
pub mod snapshot;
pub mod social;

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

mod divine_mind;
mod ardent;
mod mantle_catalog;
mod mantle_access;
mod painful_strike;
mod weaken_heart;
mod ordinary_casting;
mod repose;
mod consumption_mantle;
mod pain_mantle;
mod fate_granted;
mod loyal_death;
mod magic_mantle;
mod physical_power;
mod mantle_senses;
mod mantle_light_countering;
mod mantle_confusion;
mod corruption_aura;
mod consumption_aura;
mod native_powers;
mod mantle_fate;
mod object_sunder;
mod mantle_elements_aura;
mod grapple_escape;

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
