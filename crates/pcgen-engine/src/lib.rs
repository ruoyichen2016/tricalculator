//! Deterministic runtime engine, encounter resolvers, and character snapshot model.
//!
//! Core evaluation, effects, build chronology auditing, and snapshot types live in
//! `pcgen-engine-core` and are re-exported here alongside encounter/class-action
//! resolvers so callers using `pcgen_engine::Engine` keep full compatibility.

pub use error::{EngineError, EngineResult};
pub use pcgen_engine_core::{
    bab, bonus_feats, build, draft, effects, error, native_overrides, progression, snapshot,
};

pub(crate) use pcgen_engine_core::bonuses;

// Core root modules & existing multi-file subsystems
pub mod class_play;
pub mod class_resources;
mod combat;
// TEMPORARY P2A/P2B slice-migration bridge — scheduled for deletion in W12.
pub(crate) mod compat_lens;
pub mod engine;
pub mod execution;
pub mod magic;
pub mod mechanism_vm;
pub mod non_vancian;
pub mod primitives;
pub mod spell_defenses;
mod warlock_blast;

// Domain: arcane
#[path = "arcane/concentration.rs"]
mod concentration;
#[path = "arcane/core_spontaneous_known.rs"]
mod core_spontaneous_known;
#[path = "arcane/cursed_blow.rs"]
mod cursed_blow;
#[path = "arcane/duskblade_attunement.rs"]
pub mod duskblade_attunement;
#[path = "arcane/hexblade.rs"]
mod hexblade;
#[path = "arcane/hexblade_known.rs"]
mod hexblade_known;
#[path = "arcane/magic_missile.rs"]
mod magic_missile;
#[path = "arcane/metamagic.rs"]
pub mod metamagic;
#[path = "arcane/one_round_casting.rs"]
pub mod one_round_casting;
#[path = "arcane/ordinary_casting.rs"]
pub mod ordinary_casting;
#[path = "arcane/shield.rs"]
mod shield;
#[path = "arcane/single_ray.rs"]
mod single_ray;
#[path = "arcane/spell_components.rs"]
mod spell_components;
#[path = "arcane/spell_features.rs"]
pub mod spell_features;
#[path = "arcane/spell_impacts.rs"]
mod spell_impacts;
#[path = "arcane/spell_resistance.rs"]
mod spell_resistance;
#[path = "arcane/spell_saves.rs"]
pub mod spell_saves;
#[path = "arcane/spellbook_learning.rs"]
pub mod spellbook_learning;
#[path = "arcane/spellbook_reconstruction.rs"]
pub mod spellbook_reconstruction;
#[path = "arcane/spellskill.rs"]
mod spellskill;
#[path = "arcane/spellthief.rs"]
mod spellthief;
#[path = "arcane/spellthief_absorb.rs"]
mod spellthief_absorb;
#[path = "arcane/spellthief_cast.rs"]
mod spellthief_cast;
#[path = "arcane/spellthief_detection.rs"]
pub mod spellthief_detection;
#[path = "arcane/spellthief_effect.rs"]
pub mod spellthief_effect;
#[path = "arcane/spellthief_known.rs"]
mod spellthief_known;
#[path = "arcane/spellthief_resistance.rs"]
pub mod spellthief_resistance;
#[path = "arcane/spellthief_sight.rs"]
mod spellthief_sight;
#[path = "arcane/spellthief_sla.rs"]
pub mod spellthief_sla;
#[path = "arcane/spellthief_sr.rs"]
mod spellthief_sr;
#[path = "arcane/spellthief_theft.rs"]
pub mod spellthief_theft;
#[path = "arcane/touch_charges.rs"]
mod touch_charges;
#[path = "arcane/warlock.rs"]
mod warlock;
#[path = "arcane/warlock_invocations.rs"]
mod warlock_invocations;
#[path = "arcane/warlock_skill_invocations.rs"]
mod warlock_skill_invocations;
#[path = "arcane/warmage.rs"]
mod warmage;
#[path = "arcane/wizard_specialization.rs"]
mod wizard_specialization;
#[path = "arcane/wizard_spellbook.rs"]
mod wizard_spellbook;

// Domain: bard
#[path = "bard/bard.rs"]
pub mod bard;
#[path = "bard/bard_freedom.rs"]
pub mod bard_freedom;
#[path = "bard/bard_greatness.rs"]
pub mod bard_greatness;
#[path = "bard/bard_heroics.rs"]
pub mod bard_heroics;

// Domain: companions
#[path = "companions/animal_companion.rs"]
pub mod animal_companion;
#[path = "companions/augment_familiar.rs"]
mod augment_familiar;
#[path = "companions/companion_feats.rs"]
mod companion_feats;
#[path = "companions/companion_scene.rs"]
mod companion_scene;
#[path = "companions/dark_companion.rs"]
mod dark_companion;
#[path = "companions/hexblade_familiar.rs"]
pub mod hexblade_familiar;

// Domain: divine
#[path = "divine/cleric_faith.rs"]
mod cleric_faith;
#[path = "divine/cleric_war.rs"]
mod cleric_war;
#[path = "divine/domain_spell_level.rs"]
mod domain_spell_level;
#[path = "divine/druid_actions.rs"]
pub mod druid_actions;
#[path = "divine/favored_soul.rs"]
mod favored_soul;
#[path = "divine/heal.rs"]
mod heal;
#[path = "divine/magic_domain.rs"]
pub mod magic_domain;
#[path = "divine/necromancy.rs"]
pub mod necromancy;
#[path = "divine/paladin.rs"]
pub mod paladin;
#[path = "divine/paladin_detection.rs"]
pub mod paladin_detection;
#[path = "divine/spontaneous_domain.rs"]
mod spontaneous_domain;

// Domain: draconic
#[path = "draconic/dragon_adaptation.rs"]
pub mod dragon_adaptation;
#[path = "draconic/dragon_aura.rs"]
mod dragon_aura;
#[path = "draconic/dragon_totem.rs"]
mod dragon_totem;
#[path = "draconic/dragon_vitality.rs"]
pub mod dragon_vitality;
#[path = "draconic/dragon_voice.rs"]
pub mod dragon_voice;

// Domain: items_and_features
#[path = "items_and_features/ability_damage.rs"]
pub mod ability_damage;
#[path = "items_and_features/aging.rs"]
pub mod aging;
#[path = "items_and_features/barbarian_literacy.rs"]
mod barbarian_literacy;
#[path = "items_and_features/class_actions.rs"]
pub mod class_actions;
#[path = "items_and_features/class_features.rs"]
pub mod class_features;
#[path = "items_and_features/encounter_health.rs"]
mod encounter_health;
#[path = "items_and_features/environment.rs"]
pub mod environment;
#[path = "items_and_features/fear.rs"]
mod fear;
#[path = "items_and_features/feature_resolution.rs"]
pub mod feature_resolution;
#[path = "items_and_features/item_casting.rs"]
pub mod item_casting;
#[path = "items_and_features/native_experience.rs"]
pub mod native_experience;
#[path = "items_and_features/poison_damage.rs"]
mod poison_damage;
#[path = "items_and_features/poison_use.rs"]
mod poison_use;
#[path = "items_and_features/social.rs"]
pub mod social;
#[path = "items_and_features/targeting.rs"]
pub mod targeting;
#[path = "items_and_features/tracking.rs"]
pub mod tracking;

// Domain: martial_stealth
#[path = "martial_stealth/ambush.rs"]
pub mod ambush;
#[path = "martial_stealth/ambush_hinder.rs"]
mod ambush_hinder;
#[path = "martial_stealth/favored_enemy.rs"]
pub mod favored_enemy;
#[path = "martial_stealth/incarnum.rs"]
pub mod incarnum;
#[path = "martial_stealth/martial.rs"]
pub mod martial;
#[path = "martial_stealth/monk_actions.rs"]
pub mod monk_actions;
#[path = "martial_stealth/ninja.rs"]
mod ninja;
#[path = "martial_stealth/ninja_ghost.rs"]
pub mod ninja_ghost;
#[path = "martial_stealth/ninja_ki.rs"]
pub mod ninja_ki;
#[path = "martial_stealth/painful_strike.rs"]
mod painful_strike;
#[path = "martial_stealth/rogue.rs"]
pub mod rogue;
#[path = "martial_stealth/rogue_strike.rs"]
mod rogue_strike;
#[path = "martial_stealth/samurai.rs"]
mod samurai;
#[path = "martial_stealth/scout.rs"]
pub mod scout;
#[path = "martial_stealth/sensory_ambush.rs"]
pub mod sensory_ambush;
#[path = "martial_stealth/skill_mastery.rs"]
mod skill_mastery;
#[path = "martial_stealth/swashbuckler.rs"]
mod swashbuckler;
#[path = "martial_stealth/weaken_heart.rs"]
pub mod weaken_heart;
#[path = "martial_stealth/weapon_finesse.rs"]
mod weapon_finesse;

// Domain: psionics
#[path = "psionics/ardent.rs"]
mod ardent;
#[path = "psionics/consumption_aura.rs"]
pub mod consumption_aura;
#[path = "psionics/consumption_mantle.rs"]
mod consumption_mantle;
#[path = "psionics/corruption_aura.rs"]
pub mod corruption_aura;
#[path = "psionics/divine_mind.rs"]
pub mod divine_mind;
#[path = "psionics/fate_granted.rs"]
pub mod fate_granted;
#[path = "psionics/lurk_drain.rs"]
pub mod lurk_drain;
#[path = "psionics/magic_mantle.rs"]
mod magic_mantle;
#[path = "psionics/mantle_access.rs"]
mod mantle_access;
#[path = "psionics/mantle_catalog.rs"]
mod mantle_catalog;
#[path = "psionics/mantle_confusion.rs"]
mod mantle_confusion;
#[path = "psionics/mantle_elements_aura.rs"]
mod mantle_elements_aura;
#[path = "psionics/mantle_fate.rs"]
mod mantle_fate;
#[path = "psionics/mantle_light_countering.rs"]
mod mantle_light_countering;
#[path = "psionics/mantle_senses.rs"]
pub mod mantle_senses;
#[path = "psionics/native_powers.rs"]
mod native_powers;
#[path = "psionics/pain_mantle.rs"]
mod pain_mantle;
#[path = "psionics/physical_power.rs"]
mod physical_power;
#[path = "psionics/psionic_drain.rs"]
mod psionic_drain;
#[path = "psionics/psionic_focus.rs"]
mod psionic_focus;
#[path = "psionics/repose.rs"]
mod repose;
#[path = "psionics/time_mantle.rs"]
mod time_mantle;

// Domain: spirit
#[path = "spirit/favored_spirits.rs"]
pub mod favored_spirits;
#[path = "spirit/spirit_detection.rs"]
pub mod spirit_detection;
#[path = "spirit/spirit_form.rs"]
pub mod spirit_form;
#[path = "spirit/spirit_shaman.rs"]
pub mod spirit_shaman;
#[path = "spirit/spirit_warding.rs"]
pub mod spirit_warding;

// Domain: tactics
#[path = "tactics/attack_wards.rs"]
pub mod attack_wards;
#[path = "tactics/confusion_movement.rs"]
mod confusion_movement;
#[path = "tactics/five_foot_step.rs"]
mod five_foot_step;
#[path = "tactics/grapple_escape.rs"]
mod grapple_escape;
#[path = "tactics/knight_defense.rs"]
pub mod knight_defense;
#[path = "tactics/knight_loyalty.rs"]
pub mod knight_loyalty;
#[path = "tactics/loyal_death.rs"]
mod loyal_death;
#[path = "tactics/mounted_combat.rs"]
pub mod mounted_combat;
#[path = "tactics/native_charge.rs"]
mod native_charge;
#[path = "tactics/object_sunder.rs"]
mod object_sunder;
#[path = "tactics/reactive_actions.rs"]
mod reactive_actions;
#[path = "tactics/shield_ally.rs"]
pub mod shield_ally;
#[path = "tactics/tactical_features.rs"]
mod tactical_features;

pub use bab::{compute_bab, derive_prereq_bab};
pub use draft::{
    default_character_type, CharacterDraft, ClassLevelSummary, DraftCompanion, DraftSpell,
};
pub use effects::{apply_effects, EffectState};
pub use engine::{lane_summary, CoreEngine, Engine};
pub use magic_domain::MagicDomainScrollEligibility;
pub use progression::{evaluate_class_formula, ClassProgress};
pub use snapshot::{
    alignment_morality, AbilityPoolUsage, BoundVestigeSnapshot, CharacterSnapshot,
    ClassInteraction, CompanionSnapshot, IncarnumSnapshot, MartialAdeptSnapshot,
    MartialTrackSnapshot, PactBindingSnapshot, ShadowMagicSnapshot, SpellEffectApplication,
    TruenamingSnapshot, TurningMode, TurningSnapshot,
};
pub use spontaneous_domain::DomainPreparationOption;
