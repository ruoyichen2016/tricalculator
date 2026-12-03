//! Consolidated integration test binary for synthetic and rule-level
//! `pcgen-engine` suites (grouping 29 standalone test files to minimize
//! test-binary link overhead while preserving every test verbatim).

mod advanced_rules;
mod auto_proficiency;
mod bonus_types;
mod class_progression;
mod companion_stacking_rules;
mod creature_traits;
mod define_highest;
mod derived_formulas;
mod effects;
mod equipment_slots;
mod exchange_level;
mod external_modifiers;
mod faith_rules;
mod gender_gate;
mod gestalt_engine;
mod hit_die_rules;
mod multiclass_rules;
mod natural_attacks;
mod prohibited_spells;
mod psionics;
mod snapshot_summary;
mod spellcasting_prereq;
mod srd_text_rules;
mod stats_and_size;
mod trait_predicates;
mod turning_rules;
mod untrained_skills;
mod variant_grant_levels;
mod weapon_proficiency_types;
