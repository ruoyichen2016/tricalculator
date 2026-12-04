//! Comprehensive wire-format backwards-compatibility and `deny_unknown_fields` tests for
//! `ClassPlay` after its Phase 1 subsystem decomposition.

use pcgen_core::class_play::{
    AirEffect, ArcanePlay, BardPlay, BoundVestige, ClassPlay, CombatPlay, CompanionsPlay,
    ControlMode, DivinePlay, DraconicPlay, DragonCommuneDistractionKind, EffectOrigin,
    EncounterPlane, Evasion, MagicalTypePriority, MartialStealthPlay, NonVancianPlay, PactQuality,
    PlaySection, PsionicsPlay, ScenePlay, SpellController, SpiritPlay, TargetBody, TargetPath,
};
use pcgen_core::magic::Energy;
use pcgen_core::CharacterDraft;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Exact sorted JSON key set emitted by `serde_json::to_value(ClassPlay::default())` on commit
/// `49fc063110e1f3f3df77ad1ed1d036009ebb2ed5` (344 serialized keys; 2 `#[serde(skip)]` fields).
const BASELINE_49FC063_KEYS: &[&str] = &[
    "ability_recovery_days",
    "actor_evil",
    "actor_planes",
    "actor_subtypes",
    "actors",
    "aging",
    "air_commands",
    "air_effects",
    "air_spent",
    "animal_companion_retired",
    "ardent_sense",
    "ascetic_mage_empowerment",
    "attack_competence_included",
    "augment_familiar_sessions",
    "aura_mindlink_exchanges",
    "barbarian_literacy",
    "bard_suggestion_sources",
    "bard_suggestion_suppressions",
    "bard_suggestions",
    "bardic_knack_source",
    "bardic_knowledge_events",
    "burning_link_attack",
    "burning_link_connections",
    "burning_link_outcomes",
    "cast_effects",
    "casting_planes",
    "cleric_domain_slots_spent",
    "cleric_faith_events",
    "cleric_polarity",
    "cleric_preparation_kinds",
    "cleric_war_history",
    "cleric_war_weapon",
    "combat_state",
    "companion_ceremony",
    "companion_shared_end_reasons",
    "companion_shared_spells",
    "competence",
    "concentration_checks",
    "consumption_wound_uses",
    "core_spontaneous_acquisitions",
    "corruption_aura_check",
    "corruption_aura_outcomes",
    "corruption_sla_attempts",
    "countersong",
    "countersong_retries",
    "courage",
    "cursed_blow_effects",
    "cursed_blow_opportunity",
    "dancing_lights",
    "dark_companion",
    "dazzling_strike_attack",
    "death_aura_observations",
    "defenses",
    "deity_favor_uses",
    "devoted_inquisitor_dazes",
    "dimension_door_action_turn",
    "dimension_door_actions_until",
    "disease_cure_blocks",
    "divine_mind_ally_attacks",
    "divine_mind_atonements",
    "divine_mind_aura_healing",
    "divine_mind_aura_meditations",
    "divine_mind_aura_suppression",
    "divine_mind_auras",
    "divine_mind_fall",
    "divine_mind_force_grants",
    "divine_mind_grace_baseline",
    "divine_mind_knowledge_checks",
    "divine_mind_perception_checks",
    "divine_mind_power_costs",
    "divine_mind_resistance_baselines",
    "divine_mind_sense",
    "divine_mind_sense_acquisition",
    "divine_mind_source_alignments",
    "divine_mind_time_save_baselines",
    "draconic_adaptation_activations",
    "draconic_adaptation_effects",
    "draconic_adaptation_magic_suppressed",
    "draconic_adaptation_suppression_sources",
    "draconic_aura",
    "draconic_feather_descents",
    "draconic_ventriloquism",
    "draconic_vigor_last_turn",
    "dragon_commune",
    "druid_atonements",
    "druid_equipment_lockout_until",
    "druid_equipment_uses",
    "druid_fall",
    "druid_prohibited_equipment_worn",
    "eldritch_erosion_attack",
    "eldritch_erosion_effects",
    "empty_body",
    "encounter",
    "ended_spirit_possessions",
    "energy_mantle_resistance",
    "experience",
    "external_attack_wards",
    "external_psionic_focus",
    "familiar_base_save_bindings",
    "familiar_enhancement_baselines",
    "familiar_finesse_facts",
    "familiar_growth_bindings",
    "familiar_master_base_saves",
    "familiar_master_levels",
    "familiar_resistance_baselines",
    "familiar_touch_actions",
    "familiar_touch_contacts",
    "familiar_touch_designation",
    "fascinate",
    "fascinate_immunity",
    "fate_aura_days",
    "fate_aura_pending",
    "fate_aura_uses",
    "fate_mantle_concentration",
    "fate_mantle_melee",
    "fate_mantle_uses",
    "fate_mental_checks",
    "favored_soul_alternative_feats",
    "favored_soul_deitys_favor",
    "favored_soul_dr_choice",
    "favored_soul_resistances",
    "favored_soul_suppression",
    "favored_soul_weapon_feats",
    "favored_soul_wing_choice",
    "favored_spirit_protections",
    "favored_spirit_rites",
    "fear_escalations",
    "fear_save_sources",
    "feint_ac_provenance",
    "feint_timing",
    "five_foot_steps",
    "follow_guide_retries",
    "fortitude_competence_included",
    "frightful_presence_events",
    "frightful_presence_save_immunity",
    "ghost_sound_listen_checks",
    "ghost_sounds",
    "ghost_warrior_touches",
    "ghost_warrior_weapon",
    "grapple_escapes",
    "greatness",
    "guardian_spirit_save",
    "guide_magic_suppressions",
    "hail_of_stone_areas",
    "hamper_magic_attack",
    "hampered_magic",
    "health",
    "heroics",
    "hexblade_curse_endings",
    "hexblade_curse_save_immunity",
    "hexblade_curse_turn",
    "hexblade_curses",
    "hexblade_fall",
    "hexblade_familiar_binding",
    "hexblade_supernatural_suppressed",
    "hexblade_unluck_until",
    "hinder_attack",
    "hinder_effects",
    "hinder_land_profiles",
    "hinder_moves",
    "invalidated_spirit_form_spell_checks",
    "justice_attacks",
    "knight_defeats",
    "knight_foe_turn_history",
    "knight_land_moves",
    "knight_path_plans",
    "knight_tumble_checks",
    "lacerate_attack",
    "lacerate_hands",
    "lacerate_outcomes",
    "land_movement",
    "light_dispels",
    "lingering_courage",
    "loyal_death_closed_declarations",
    "loyal_death_declaration",
    "loyal_death_uses",
    "lurk_aligned_attack",
    "lurk_deceptive_defenses",
    "lurk_deceptive_strike",
    "lurk_drained_points",
    "lurk_extra_sneak",
    "lurk_ghost_touch",
    "lurk_ignore_concealment",
    "lurk_mental_assault",
    "lurk_planar_attack",
    "lurk_point_payments",
    "lurk_power_costs",
    "lurk_power_drain",
    "lurk_powers",
    "lurk_sneak_constructs",
    "lurk_sneak_undead",
    "lurk_solid_strike",
    "lurk_stunning",
    "lurk_stuns",
    "lurk_stygian",
    "lurk_synaptic",
    "lurk_unfocusing",
    "magic_domain_scrolls",
    "magical_inscriptions",
    "magical_type_precedence",
    "monk_diamond_body_suppressions",
    "monk_ki_strike_suppressions",
    "mounted_combat_used_turn",
    "native_attack_roll_turn",
    "native_damage_events",
    "native_illumination",
    "native_initiative_checks",
    "native_power_attempts",
    "native_power_effects",
    "native_power_suppressions",
    "native_power_turns",
    "necromancy",
    "next_incorporeal_melee",
    "nonlethal_wounds",
    "one_round_castings",
    "ordinary_casting_injuries",
    "ordinary_defensive_casting",
    "ordinary_defensive_outcomes",
    "ordinary_distraction_outcomes",
    "ordinary_distractions",
    "ordinary_familiar_health",
    "ordinary_injury_outcomes",
    "ordinary_movement_turn",
    "ordinary_readings",
    "paid_power_attempts",
    "pain_mantle_uses",
    "painful_strike_attack",
    "painful_strike_effects",
    "painful_strike_targets",
    "paladin_atonements",
    "paladin_courage_suppression",
    "paladin_courage_suppressions",
    "paladin_fall",
    "paladin_mount",
    "paladin_mount_deaths",
    "past_spirit_blessings",
    "pending_quivering_palm",
    "pending_smite_target",
    "performance_injuries",
    "physical_power_boosts",
    "physical_power_checks",
    "planar_aura_locations",
    "power_attack_history",
    "power_attack_round",
    "power_manifester_resources",
    "protections",
    "psionic_drain_choices",
    "psionic_focus",
    "psionic_focus_attempts",
    "psionic_level_losses",
    "psionic_reserve",
    "quivering_palms",
    "read_magic_readings",
    "read_magic_sessions",
    "read_magic_ward_checks",
    "recall_spirit_uses",
    "recorded_deaths",
    "repose_declaration",
    "repose_uses",
    "resources",
    "revision",
    "ring_the_ear_attack",
    "rushed_diplomacy",
    "samurai_advancement_lock",
    "samurai_atonements",
    "samurai_blade_draws",
    "samurai_blade_readiness",
    "samurai_dishonor",
    "samurai_kiai_bonus",
    "samurai_kiai_turn",
    "samurai_native_draw_events",
    "samurai_prestige_permissions",
    "save_morale_included",
    "scout_battle_save_baseline",
    "scroll_creator_readings",
    "scroll_decipher_attempts",
    "sensory_ambush_effects",
    "shared_draconic_adaptation",
    "shuriken_stocks",
    "slippery_mind",
    "social_attitudes",
    "song_of_freedom",
    "spell_defense_times",
    "spellbook_ink",
    "spells",
    "spellskill",
    "spider_climb_traversals",
    "spirit_blessing",
    "spirit_blessing_dispels",
    "spirit_blessing_rites",
    "spirit_category_evidence",
    "spirit_circle_ac_baselines",
    "spirit_circle_save_baselines",
    "spirit_detection",
    "spirit_detection_dispels",
    "spirit_exorcisms",
    "spirit_form_spell_checks",
    "spirit_form_touches",
    "spirit_form_travel",
    "spirit_forms",
    "spirit_meditation",
    "spirit_possession_bans",
    "spirit_possessions",
    "spirit_residual_auras",
    "spirit_ward_ac_baseline",
    "spirit_ward_save_baseline",
    "spirit_warding_dispels",
    "spirit_warding_rites",
    "spirit_wardings",
    "spontaneous_domain_casting",
    "spontaneous_domain_changes",
    "stunned_held_drops",
    "stunning_fist_stuns",
    "stunning_fist_used_turn",
    "sunder_objects",
    "sunder_results",
    "synaptic_blocks",
    "tactics",
    "thousand_faces",
    "throws_rounds",
    "time_mantle_damage",
    "touch_incorporeal_defenses",
    "tracking_attempts",
    "trap_weapon_attacks",
    "traps",
    "turning_focus_events",
    "watchful_spirit_initiative",
    "weaken_heart_attack",
    "weaken_heart_attempts",
    "weaken_heart_checks",
    "weaken_heart_effects",
    "weakened_spirits",
    "wild_empathy_outcomes",
    "wild_shape",
    "wild_shape_end_source",
    "wizard_initial_book",
    "wizard_level_books",
    "wizard_specialization",
    "woodland_stride_moves",
    "wu_jen_book_access",
    "wu_jen_book_reconstructions",
    "wu_jen_borrowed_preparations",
    "wu_jen_taboo_breaches",
    "wu_jen_writings",
];

/// Additional sorted JSON keys introduced by `NonVancianPlay` (9 keys; total 353).
const NON_VANCIAN_KEYS: &[&str] = &[
    "bound_vestiges",
    "incarnum_chakra_binds",
    "incarnum_invested_essentia",
    "incarnum_shaped_soulmelds",
    "martial_active_stance",
    "martial_expended_maneuvers",
    "martial_readied_maneuvers",
    "mysteries_cast_today",
    "utterances_spoken_today",
];

const SUBSTRUCT_WRAPPER_KEYS: &[&str] = &[
    "scene",
    "combat",
    "martial_stealth",
    "arcane",
    "bard",
    "divine",
    "spirit",
    "psionics",
    "draconic",
    "companions",
    "non_vancian",
];

fn legacy_flat_fixture() -> Value {
    let raw = r#"{
        "revision": 42,

        "encounter": {
            "cooldowns": { "breath": 18 },
            "seconds": 36,
            "combat": {},
            "conditions": [],
            "last_used": { "smite": 12 },
            "rage": null,
            "rage_used": true,
            "fatigued": false,
            "feints": { "goblin": 30 },
            "fear_immunity": {}
        },
        "actors": {
            "self": {
                "body": "living",
                "creature_type": "Humanoid",
                "dead": false,
                "allied": true,
                "willing": true,
                "unconscious": false,
                "x": 2,
                "y": 4,
                "space": 5,
                "touch_reach_feet": 5,
                "path": "clear"
            }
        },
        "actor_planes": { "self": "material", "ghost": "ethereal" },
        "casting_planes": { "cast_1": "ethereal" },
        "actor_evil": { "fiend": true, "paladin": false },
        "actor_subtypes": { "fiend": ["Evil", "Extraplanar"] },
        "health": {
            "self": {
                "maximum": 68,
                "current": 54,
                "temporary": 8,
                "stable": true
            }
        },
        "nonlethal_wounds": {
            "self": {
                "magical_healing_eligible": 6,
                "amount": 10,
                "fast_healing_eligible": 4,
                "source": "sap"
            }
        },
        "protections": {
            "self": {
                "resistance": { "fire": 10, "cold": 5 },
                "immunity": ["acid"],
                "spell_immunity": false,
                "evasion": "improved",
                "armor_blocks_evasion": false,
                "helpless": false,
                "bound_or_squeezing": false
            }
        },
        "defenses": {
            "self": {
                "fortitude": 9,
                "reflex": 11,
                "will": 8,
                "spell_resistance": 19
            }
        },
        "cast_effects": {
            "eff_1": {
                "origin": {
                    "kind": "spell_like",
                    "actor_id": "fiend",
                    "creature_type": "Outsider"
                },
                "source_class": "Warlock",
                "requires_touch": true,
                "contact_sequence": 1,
                "duration_multiplier": 1,
                "energy": "fire",
                "round": 1,
                "rounds": 3,
                "ended": false,
                "bound_target": "goblin",
                "sr_results": { "goblin": true },
                "spell": "Eldritch Blast",
                "caster_level": 7,
                "save_dc": 17,
                "penetration_bonus": 2,
                "defense": null,
                "damage_bounds": [4, 24],
                "shared_damage": false,
                "shared_damage_roll": null,
                "resolved": {}
            }
        },
        "concentration_checks": {
            "chk_1": {
                "spell": "Web",
                "dc": 17,
                "success": true,
                "fact": "defensive"
            }
        },
        "resources": {
            "prepared_spent": { "Wizard:1:Magic Missile": 1 },
            "daily": { "smite_evil": 2 },
            "weekly": { "quivering_palm": 1 },
            "wings_seconds": 30,
            "exorcised": { "ally": { "ghost": 60 } },
            "tapestry": null,
            "slots_spent": {
                "Wizard": { "1": 2, "3": 1 },
                "Cleric": { "2": 3 }
            },
            "turning_spent": 4,
            "instant_spent": 1,
            "trigger_items": {},
            "sudden_spent": { "Sudden Empower": 1 }
        },
        "native_initiative_checks": {
            "init_1": {
                "die": 14,
                "modifier": 5,
                "total": 19,
                "seconds": 0,
                "source": "encounter start"
            }
        },
        "barbarian_literacy": {
            "skill_points": 2,
            "character_level": 2,
            "seconds": 0,
            "source": "PHB"
        },
        "ordinary_readings": {
            "doc_1": {
                "document": "ledger",
                "language": "Common",
                "seconds": 6,
                "source": "read"
            }
        },
        "magical_type_precedence": [
            {
                "priority": "perfect_self",
                "original_type": "Humanoid",
                "monk_level": 20,
                "spirit_shaman_level": 20,
                "seconds": 12,
                "source": "monk capstone"
            }
        ],

        "mounted_combat_used_turn": 7,
        "ordinary_movement_turn": 5,
        "native_attack_roll_turn": 6,
        "power_attack_round": {
            "own_turn": 6,
            "penalty": 3,
            "source": "Power Attack"
        },
        "power_attack_history": [
            { "own_turn": 5, "penalty": 2, "source": "Power Attack" }
        ],
        "knight_foe_turn_history": [
            ["ogre", "turn_5"],
            ["troll", "turn_6"]
        ],
        "samurai_dishonor": "unprovoked strike",
        "samurai_advancement_lock": "dishonored",
        "samurai_kiai_turn": 4,
        "samurai_kiai_bonus": 3,
        "samurai_native_draw_events": ["draw_katana_1"],

        "stunning_fist_used_turn": 3,
        "stunning_fist_stuns": [
            {
                "target": "bandit",
                "applied_turn": 3,
                "ends_on_turn": 4,
                "started": 18,
                "ended": null,
                "source": "Stunning Fist"
            }
        ],
        "stunned_held_drops": [
            {
                "target": "bandit",
                "seconds": 18,
                "items": { "primary": "Longsword" },
                "unresolved_hands": false,
                "source": "stun drop"
            }
        ],
        "devoted_inquisitor_dazes": [
            {
                "target": "cultist",
                "applied_turn": 2,
                "ends_on_turn": 3,
                "started": 12,
                "ended": 18,
                "dc": 16,
                "die": 9,
                "save_bonus": 4,
                "source": "Devoted Inquisitor"
            }
        ],
        "monk_ki_strike_suppressions": ["antimagic_field"],
        "monk_diamond_body_suppressions": ["null_field"],
        "ascetic_mage_empowerment": {
            "bonus": 2,
            "expires": 42,
            "ends_at_turn": 7
        },
        "empty_body": {
            "started": 12,
            "expires": 72,
            "reserved_rounds": 10
        },
        "dimension_door_actions_until": 24,
        "dimension_door_action_turn": 4,
        "pending_quivering_palm": "boss",
        "quivering_palms": { "boss": 604800 },
        "scout_battle_save_baseline": {
            "entered_fortitude": 7,
            "included_battle_fortitude": 1,
            "other_competence": 0,
            "seconds": 12,
            "source": "Scout 1"
        },

        "spells": {
            "ctrl_1": {
                "spell": "Wall of Force",
                "original_caster": "archmage",
                "original_caster_level": 13,
                "spell_level": 5,
                "original_divine": false,
                "concentration": false,
                "controllable": true,
                "dismissible": true,
                "remaining_rounds": 10,
                "concentration_tail_rounds": 0,
                "tail_remaining": null,
                "variables": { "area": "10ft" },
                "controller": "incantatrix",
                "control_mode": "seize",
                "awaiting_reassertion": false,
                "ended": null
            }
        },
        "wizard_level_books": {
            "2": {
                "class_level": 2,
                "book": "primary",
                "intelligence": 18,
                "highest_castable": 1,
                "spells": [],
                "source": "Wizard 2",
                "seconds": 0
            },
            "3": {
                "class_level": 3,
                "book": "primary",
                "intelligence": 18,
                "highest_castable": 2,
                "spells": [],
                "source": "Wizard 3",
                "seconds": 0
            }
        },
        "wizard_specialization": {
            "school": "Conjuration",
            "prohibited": ["Evocation", "Necromancy"],
            "source": "Wizard 1",
            "seconds": 0
        },
        "magic_domain_scrolls": {
            "scr_1": {
                "document": "scroll_case_1",
                "spell": "Identify",
                "spell_level": 1,
                "caster_level": 1,
                "source": "loot",
                "registered": 0,
                "consumed": false
            }
        },
        "read_magic_sessions": {
            "rm_1": {
                "started": 0,
                "expires": 600,
                "caster_level": 5,
                "source": "Read Magic",
                "ended": null
            }
        },
        "hexblade_curse_turn": 9,
        "hexblade_fall": "oath broken",
        "hexblade_supernatural_suppressed": true,
        "hexblade_curse_save_immunity": { "goblin": 86400 },
        "hexblade_unluck_until": 60,

        "bardic_knack_source": "PHB II",
        "attack_competence_included": { "ally": 2 },
        "fortitude_competence_included": { "ally": 1 },
        "bard_suggestion_suppressions": { "guard": ["silence"] },
        "fascinate_immunity": { "bandit": 86400 },
        "countersong_retries": { "song_1": { "ally": 24 } },
        "save_morale_included": { "ally": { "fear": 2 } },

        "cleric_polarity": {
            "cure": true,
            "alignment": "NG",
            "deity": "Pelor",
            "seconds": 0,
            "source": "Cleric 1"
        },
        "cleric_domain_slots_spent": { "1": 1, "2": 1 },
        "air_spent": 2,
        "air_commands": { "air_elem_1": 4 },
        "air_effects": {
            "earth_elem_1": {
                "outcome": "turned",
                "rounds": 10,
                "effective_hit_dice": 4
            }
        },
        "favored_soul_resistances": {
            "5": { "energy": "fire", "source": "Favored Soul 5" },
            "10": { "energy": "cold", "source": "Favored Soul 10" }
        },
        "favored_soul_deitys_favor": "active",
        "favored_soul_dr_choice": { "bypass": "cold iron", "source": "Favored Soul 20" },
        "favored_soul_wing_choice": { "appearance": "feathered", "source": "Favored Soul 17" },
        "pending_smite_target": "lich",
        "paladin_courage_suppression": "antimagic",
        "paladin_courage_suppressions": ["antimagic", "fear_aura"],
        "druid_prohibited_equipment_worn": true,
        "wild_shape_end_source": "voluntary",
        "druid_equipment_lockout_until": 86400,

        "spirit_possession_bans": {
            "ally": { "ghost_king": 86400 }
        },
        "next_incorporeal_melee": ["ghost_king", 36, 2],

        "lurk_powers": {
            "1": {
                "power": "Burst",
                "power_level": 1,
                "class_level": 1,
                "character_level": 1,
                "intelligence": 16,
                "source": "Lurk 1"
            }
        },
        "lurk_power_drain": {
            "activated_turn": 5,
            "expires": 42,
            "greater": true,
            "source": "Lurk 14"
        },
        "lurk_solid_strike": {
            "activated_turn": 4,
            "started": 24,
            "expires": 30,
            "power_points": 3,
            "damage": 4,
            "source": "Lurk 3"
        },
        "synaptic_blocks": [
            {
                "target": "psion",
                "expires": 42,
                "ends_on_turn": 7,
                "source": "Synaptic Disconnect"
            }
        ],
        "external_psionic_focus": {
            "psion": {
                "focused": true,
                "available": 1,
                "seconds": 36,
                "source": "scene"
            }
        },
        "lurk_power_costs": { "Burst": { "points": 1, "source": "XPH" } },
        "divine_mind_power_costs": { "Force Screen": { "points": 1, "source": "CPsi" } },
        "divine_mind_grace_baseline": [3, "Divine Grace"],
        "divine_mind_aura_suppression": [48, "null_psionics"],
        "native_power_turns": { "Burst": 5 },

        "draconic_vigor_last_turn": 8,
        "draconic_adaptation_magic_suppressed": true,
        "draconic_adaptation_suppression_sources": { "water_breathing": ["antimagic"] },
        "dragon_commune": {
            "distractions": [
                {
                    "kind": { "distracting_spell": { "save_dc": 18 } },
                    "source": "enemy caster",
                    "seconds": 12,
                    "die": 15,
                    "total": 24,
                    "difficulty": 20,
                    "passed": true
                }
            ],
            "casting_maintained_until": 60,
            "injuries": [],
            "end_reason": null,
            "ready_at": 60,
            "expires": 660,
            "question_limit": 5,
            "ended": false,
            "answers": [
                { "question": "Where is the lair?", "answer": "North.", "source": "DM" }
            ]
        },

        "dark_companion": {
            "selection_source": "PHB II",
            "ritual": null,
            "position": [3, 5],
            "plane": "material",
            "suppressed": null,
            "dispelled_until": null,
            "events": [],
            "pending_recall": null,
            "prior_rituals": [],
            "movements": [],
            "suppression_causes": {}
        },
        "paladin_mount": {
            "actor_id": "warhorse",
            "source": "Paladin 5",
            "gear": ["Barding", "Saddle"],
            "absent_actor": null,
            "called_until": 7200,
            "save_facts": {
                "source": "MM",
                "own_base": [4, 4, 1],
                "included_base": [4, 4, 1]
            }
        },
        "paladin_mount_deaths": [
            {
                "actor_id": "old_mount",
                "seconds": 100,
                "paladin_level": 6,
                "source": "dragon breath",
                "dropped_gear": ["Saddle"]
            }
        ],
        "companion_shared_end_reasons": { "barkskin_1": "moved out of 5ft" },
        "animal_companion_retired": true
    }"#;
    serde_json::from_str(raw).expect("valid legacy JSON fixture")
}

fn assert_json_subset_eq(expected: &Value, actual: &Value, path: &str) {
    match (expected, actual) {
        (Value::Object(exp_map), Value::Object(act_map)) => {
            for (k, exp_v) in exp_map {
                let act_v = act_map
                    .get(k)
                    .unwrap_or_else(|| panic!("missing key `{path}.{k}` in re-serialized JSON"));
                assert_json_subset_eq(exp_v, act_v, &format!("{path}.{k}"));
            }
        }
        (exp, act) => {
            assert_eq!(exp, act, "value mismatch at `{path}`");
        }
    }
}

#[test]
fn default_class_play_matches_pinned_49fc063_flat_key_set() {
    let default_play = ClassPlay::default();
    let value = serde_json::to_value(&default_play).expect("serialize default ClassPlay");
    let obj = value
        .as_object()
        .expect("ClassPlay must serialize as a flat JSON object");

    let mut actual_keys: Vec<&str> = obj.keys().map(String::as_str).collect();
    actual_keys.sort_unstable();

    let legacy_set: BTreeSet<&str> = BASELINE_49FC063_KEYS.iter().copied().collect();
    let non_vancian_set: BTreeSet<&str> = NON_VANCIAN_KEYS.iter().copied().collect();
    let mut expected_keys: Vec<&str> = BASELINE_49FC063_KEYS
        .iter()
        .chain(NON_VANCIAN_KEYS.iter())
        .copied()
        .collect();
    expected_keys.sort_unstable();
    let expected_set: BTreeSet<&str> = expected_keys.iter().copied().collect();
    let actual_set: BTreeSet<&str> = actual_keys.iter().copied().collect();

    assert_eq!(
        legacy_set.len(),
        344,
        "pinned 49fc063 baseline has 344 unique keys"
    );
    assert_eq!(
        non_vancian_set.len(),
        9,
        "NonVancianPlay adds 9 unique flat keys"
    );
    assert!(
        legacy_set.is_disjoint(&non_vancian_set),
        "NonVancianPlay keys must not collide with legacy 49fc063 keys"
    );
    assert_eq!(expected_set.len(), 353);

    // Every single one of the 344 pinned legacy keys must remain present.
    let missing_legacy: Vec<&str> = legacy_set.difference(&actual_set).copied().collect();
    assert!(
        missing_legacy.is_empty(),
        "ClassPlay dropped legacy 49fc063 keys: {missing_legacy:?}"
    );

    let missing: Vec<&str> = expected_set.difference(&actual_set).copied().collect();
    let extra: Vec<&str> = actual_set.difference(&expected_set).copied().collect();
    assert!(
        missing.is_empty() && extra.is_empty(),
        "ClassPlay serialized keys drifted! missing={missing:?}, extra={extra:?}"
    );
    assert_eq!(actual_keys, expected_keys);

    // Ensure zero sub-struct wrapper keys leaked into top-level JSON.
    for &wrapper in SUBSTRUCT_WRAPPER_KEYS {
        assert!(
            !obj.contains_key(wrapper),
            "sub-struct wrapper key `{wrapper}` must never appear in flat JSON"
        );
    }

    // Ensure skipped fields are never serialized.
    assert!(!obj.contains_key("scout_battle_save_adjustment"));
    assert!(!obj.contains_key("scout_battle_competence"));

    // Default value round-trips cleanly back to ClassPlay::default().
    let round_tripped: ClassPlay =
        serde_json::from_value(value).expect("deserialize default ClassPlay JSON");
    assert_eq!(round_tripped, default_play);
}

#[test]
fn empty_json_object_deserializes_to_default() {
    let from_str: ClassPlay = serde_json::from_str("{}").expect("empty JSON object must default");
    assert_eq!(from_str, ClassPlay::default());

    let from_val: ClassPlay =
        serde_json::from_value(json!({})).expect("empty JSON Value must default");
    assert_eq!(from_val, ClassPlay::default());
}

#[test]
fn legacy_flat_json_populates_every_substruct_and_round_trips_losslessly() {
    let fixture = legacy_flat_fixture();
    let fixture_str = serde_json::to_string(&fixture).expect("stringify legacy fixture");

    let play_from_str: ClassPlay =
        serde_json::from_str(&fixture_str).expect("deserialize legacy flat JSON via from_str");
    let play_from_val: ClassPlay = serde_json::from_value(fixture.clone())
        .expect("deserialize legacy flat JSON via from_value");
    assert_eq!(play_from_str, play_from_val);

    let play = play_from_str;

    // Top-level
    assert_eq!(play.revision, 42);

    // 1. scene
    assert_eq!(play.scene.encounter.seconds, 36);
    assert!(play.scene.encounter.rage_used);
    assert_eq!(play.scene.actors["self"].body, TargetBody::Living);
    assert_eq!(play.scene.actors["self"].path, TargetPath::Clear);
    assert_eq!(play.scene.actor_planes["ghost"], EncounterPlane::Ethereal);
    assert_eq!(
        play.scene.casting_planes["cast_1"],
        EncounterPlane::Ethereal
    );
    assert!(play.scene.actor_evil["fiend"]);
    assert_eq!(play.scene.health["self"].current, 54);
    assert_eq!(play.scene.nonlethal_wounds["self"].amount, 10);
    assert_eq!(play.scene.protections["self"].evasion, Evasion::Improved);
    assert_eq!(play.scene.protections["self"].resistance[&Energy::Fire], 10);
    assert_eq!(play.scene.defenses["self"].spell_resistance, 19);
    assert!(matches!(
        play.scene.cast_effects["eff_1"].origin,
        EffectOrigin::SpellLike { .. }
    ));
    assert_eq!(play.scene.resources.slots_spent["Wizard"][&1], 2);
    assert_eq!(play.scene.resources.slots_spent["Wizard"][&3], 1);
    assert_eq!(play.scene.resources.slots_spent["Cleric"][&2], 3);
    assert_eq!(play.scene.native_initiative_checks["init_1"].total, 19);
    assert_eq!(
        play.scene.barbarian_literacy.as_ref().unwrap().skill_points,
        2
    );
    assert_eq!(play.scene.ordinary_readings["doc_1"].language, "Common");
    assert_eq!(
        play.scene.magical_type_precedence[0].priority,
        MagicalTypePriority::PerfectSelf
    );

    // 2. combat
    assert_eq!(play.combat.mounted_combat_used_turn, Some(7));
    assert_eq!(play.combat.ordinary_movement_turn, Some(5));
    assert_eq!(play.combat.native_attack_roll_turn, Some(6));
    assert_eq!(play.combat.power_attack_round.as_ref().unwrap().penalty, 3);
    assert_eq!(play.combat.power_attack_history.len(), 1);
    assert!(play
        .combat
        .knight_foe_turn_history
        .contains(&("ogre".into(), "turn_5".into())));
    assert_eq!(
        play.combat.samurai_dishonor.as_deref(),
        Some("unprovoked strike")
    );
    assert_eq!(play.combat.samurai_kiai_turn, Some(4));
    assert_eq!(play.combat.samurai_kiai_bonus, Some(3));
    assert!(play
        .combat
        .samurai_native_draw_events
        .contains("draw_katana_1"));

    // 3. martial_stealth (including skipped fields defaulting cleanly)
    assert_eq!(play.martial_stealth.stunning_fist_used_turn, Some(3));
    assert_eq!(play.martial_stealth.stunning_fist_stuns[0].target, "bandit");
    assert_eq!(play.martial_stealth.stunned_held_drops[0].target, "bandit");
    assert_eq!(play.martial_stealth.devoted_inquisitor_dazes[0].dc, 16);
    assert!(play
        .martial_stealth
        .monk_ki_strike_suppressions
        .contains("antimagic_field"));
    assert!(play
        .martial_stealth
        .monk_diamond_body_suppressions
        .contains("null_field"));
    assert_eq!(
        play.martial_stealth
            .ascetic_mage_empowerment
            .as_ref()
            .unwrap()
            .bonus,
        2
    );
    assert_eq!(
        play.martial_stealth
            .empty_body
            .as_ref()
            .unwrap()
            .reserved_rounds,
        10
    );
    assert_eq!(play.martial_stealth.dimension_door_actions_until, Some(24));
    assert_eq!(play.martial_stealth.dimension_door_action_turn, Some(4));
    assert_eq!(
        play.martial_stealth.pending_quivering_palm.as_deref(),
        Some("boss")
    );
    assert_eq!(play.martial_stealth.quivering_palms["boss"], 604800);
    assert_eq!(
        play.martial_stealth
            .scout_battle_save_baseline
            .as_ref()
            .unwrap()
            .entered_fortitude,
        7
    );
    assert_eq!(play.martial_stealth.scout_battle_save_adjustment, 0);
    assert_eq!(play.martial_stealth.scout_battle_competence, None);

    // 4. arcane (including u32-keyed wizard_level_books)
    assert_eq!(
        play.arcane.spells["ctrl_1"].controller,
        SpellController::Incantatrix
    );
    assert_eq!(
        play.arcane.spells["ctrl_1"].control_mode,
        Some(ControlMode::Seize)
    );
    assert_eq!(play.arcane.wizard_level_books[&2].highest_castable, 1);
    assert_eq!(play.arcane.wizard_level_books[&3].highest_castable, 2);
    assert_eq!(
        play.arcane
            .wizard_specialization
            .as_ref()
            .unwrap()
            .school
            .as_deref(),
        Some("Conjuration")
    );
    assert_eq!(play.arcane.magic_domain_scrolls["scr_1"].spell, "Identify");
    assert_eq!(play.arcane.read_magic_sessions["rm_1"].caster_level, 5);
    assert_eq!(play.arcane.hexblade_curse_turn, Some(9));
    assert_eq!(play.arcane.hexblade_fall.as_deref(), Some("oath broken"));
    assert!(play.arcane.hexblade_supernatural_suppressed);
    assert_eq!(play.arcane.hexblade_unluck_until, Some(60));

    // 5. bard
    assert_eq!(play.bard.bardic_knack_source.as_deref(), Some("PHB II"));
    assert_eq!(play.bard.attack_competence_included["ally"], 2);
    assert_eq!(play.bard.fortitude_competence_included["ally"], 1);
    assert!(play.bard.bard_suggestion_suppressions["guard"].contains("silence"));
    assert_eq!(play.bard.fascinate_immunity["bandit"], 86400);
    assert_eq!(play.bard.countersong_retries["song_1"]["ally"], 24);
    assert_eq!(play.bard.save_morale_included["ally"]["fear"], 2);

    // 6. divine (including u32-keyed cleric_domain_slots_spent & favored_soul_resistances)
    assert!(play.divine.cleric_polarity.as_ref().unwrap().cure);
    assert_eq!(play.divine.cleric_domain_slots_spent[&1], 1);
    assert_eq!(play.divine.cleric_domain_slots_spent[&2], 1);
    assert_eq!(play.divine.air_spent, 2);
    assert_eq!(play.divine.air_commands["air_elem_1"], 4);
    assert_eq!(
        play.divine.air_effects["earth_elem_1"],
        AirEffect {
            outcome: "turned".into(),
            rounds: 10,
            effective_hit_dice: Some(4),
        }
    );
    assert_eq!(
        play.divine.favored_soul_resistances[&5].energy,
        Energy::Fire
    );
    assert_eq!(
        play.divine.favored_soul_resistances[&10].energy,
        Energy::Cold
    );
    assert_eq!(
        play.divine.favored_soul_deitys_favor.as_deref(),
        Some("active")
    );
    assert_eq!(
        play.divine.favored_soul_dr_choice.as_ref().unwrap().bypass,
        "cold iron"
    );
    assert_eq!(
        play.divine
            .favored_soul_wing_choice
            .as_ref()
            .unwrap()
            .appearance,
        "feathered"
    );
    assert_eq!(play.divine.pending_smite_target.as_deref(), Some("lich"));
    assert_eq!(
        play.divine.paladin_courage_suppression.as_deref(),
        Some("antimagic")
    );
    assert_eq!(play.divine.paladin_courage_suppressions.len(), 2);
    assert!(play.divine.druid_prohibited_equipment_worn);
    assert_eq!(
        play.divine.wild_shape_end_source.as_deref(),
        Some("voluntary")
    );
    assert_eq!(play.divine.druid_equipment_lockout_until, Some(86400));

    // 7. spirit
    assert_eq!(
        play.spirit.spirit_possession_bans["ally"]["ghost_king"],
        86400
    );
    assert_eq!(
        play.spirit.next_incorporeal_melee,
        Some(("ghost_king".into(), 36, 2))
    );

    // 8. psionics (including u32-keyed lurk_powers)
    assert_eq!(play.psionics.lurk_powers[&1].power, "Burst");
    assert!(play.psionics.lurk_power_drain.as_ref().unwrap().greater);
    assert_eq!(play.psionics.lurk_solid_strike.as_ref().unwrap().damage, 4);
    assert_eq!(play.psionics.synaptic_blocks[0].target, "psion");
    assert!(play.psionics.external_psionic_focus["psion"].focused);
    assert_eq!(play.psionics.lurk_power_costs["Burst"].points, 1);
    assert_eq!(
        play.psionics.divine_mind_power_costs["Force Screen"].points,
        1
    );
    assert_eq!(
        play.psionics.divine_mind_grace_baseline,
        Some((3, "Divine Grace".into()))
    );
    assert_eq!(
        play.psionics.divine_mind_aura_suppression,
        Some((48, "null_psionics".into()))
    );
    assert_eq!(play.psionics.native_power_turns["Burst"], 5);

    // 9. draconic
    assert_eq!(play.draconic.draconic_vigor_last_turn, Some(8));
    assert!(play.draconic.draconic_adaptation_magic_suppressed);
    assert!(
        play.draconic.draconic_adaptation_suppression_sources["water_breathing"]
            .contains("antimagic")
    );
    assert_eq!(
        play.draconic.dragon_commune.as_ref().unwrap().distractions[0].kind,
        DragonCommuneDistractionKind::DistractingSpell { save_dc: 18 }
    );

    // 10. companions
    assert_eq!(
        play.companions.dark_companion.as_ref().unwrap().position,
        Some([3, 5])
    );
    assert_eq!(
        play.companions.paladin_mount.as_ref().unwrap().actor_id,
        "warhorse"
    );
    assert_eq!(
        play.companions.paladin_mount_deaths[0].actor_id,
        "old_mount"
    );
    assert_eq!(
        play.companions.companion_shared_end_reasons["barkskin_1"],
        "moved out of 5ft"
    );
    assert!(play.companions.animal_companion_retired);

    // 11. non_vancian stays untouched & pointer-identical to static default on legacy JSON!
    assert!(
        PlaySection::ptr_eq(&play.non_vancian, &ClassPlay::default().non_vancian),
        "legacy 344-key JSON must keep untouched non_vancian ptr_eq to ClassPlay::default()"
    );
    assert_eq!(*play.non_vancian, NonVancianPlay::default());

    // Re-serialize back to JSON and verify exact lossless flat Value equality on round-trip.
    let reserialized_val = serde_json::to_value(&play).expect("re-serialize populated ClassPlay");
    let reserialized_obj = reserialized_val
        .as_object()
        .expect("re-serialized ClassPlay must be a flat JSON object");
    assert_eq!(reserialized_obj.len(), 353);
    for &wrapper in SUBSTRUCT_WRAPPER_KEYS {
        assert!(!reserialized_obj.contains_key(wrapper));
    }

    // Every key/value from the legacy flat fixture must be preserved verbatim in the
    // re-serialized flat JSON object.
    assert_json_subset_eq(&fixture, &reserialized_val, "$");

    // Second-pass round-trip produces exact JSON Value and Rust PartialEq equality.
    let reserialized_str = serde_json::to_string(&play).expect("stringify re-serialized ClassPlay");
    let play_round_2: ClassPlay =
        serde_json::from_str(&reserialized_str).expect("second-pass deserialize");
    assert_eq!(play_round_2, play);
    let reserialized_val_2 =
        serde_json::to_value(&play_round_2).expect("second-pass serialize to Value");
    assert_eq!(reserialized_val_2, reserialized_val);
}

#[test]
fn unknown_fields_are_rejected_preserving_deny_unknown_fields() {
    // 1. Standalone unknown key
    let err = serde_json::from_str::<ClassPlay>(r#"{"definitely_not_a_real_field": 1}"#)
        .expect_err("unknown top-level key must be rejected");
    let msg = err.to_string();
    assert!(
        msg.contains("definitely_not_a_real_field"),
        "error must name the unknown key, got: {msg}"
    );

    // 2. Unknown key mixed with valid keys
    let err = serde_json::from_str::<ClassPlay>(
        r#"{"revision": 5, "air_spent": 1, "bogus_extra_key": true}"#,
    )
    .expect_err("mixed unknown key must be rejected");
    let msg = err.to_string();
    assert!(
        msg.contains("bogus_extra_key"),
        "error must name the unknown key, got: {msg}"
    );

    // 3. Sub-struct wrapper keys must NOT be accepted in JSON
    for &wrapper in SUBSTRUCT_WRAPPER_KEYS {
        let payload = format!(r#"{{"{wrapper}": {{}}}}"#);
        let err = serde_json::from_str::<ClassPlay>(&payload)
            .expect_err(&format!("wrapper key `{wrapper}` must be rejected"));
        let msg = err.to_string();
        assert!(
            msg.contains(wrapper),
            "error must name wrapper key `{wrapper}`, got: {msg}"
        );
    }

    // 4. `#[serde(skip)]` fields must still be rejected if supplied in JSON
    for skipped in ["scout_battle_save_adjustment", "scout_battle_competence"] {
        let payload = format!(r#"{{"{skipped}": 2}}"#);
        let err = serde_json::from_str::<ClassPlay>(&payload)
            .expect_err(&format!("skipped field `{skipped}` must be rejected"));
        let msg = err.to_string();
        assert!(
            msg.contains(skipped),
            "error must name skipped field `{skipped}`, got: {msg}"
        );
    }

    // 5. Standalone sub-structs also enforce deny_unknown_fields
    assert!(serde_json::from_str::<ScenePlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<CombatPlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<MartialStealthPlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<ArcanePlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<BardPlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<DivinePlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<SpiritPlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<PsionicsPlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<DraconicPlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<CompanionsPlay>(r#"{"bogus": 1}"#).is_err());
    assert!(serde_json::from_str::<NonVancianPlay>(r#"{"bogus": 1}"#).is_err());
}

#[test]
fn duplicate_fields_are_rejected() {
    for (payload, field) in [
        (r#"{"revision": 1, "revision": 2}"#, "revision"),
        (r#"{"air_spent": 1, "air_spent": 2}"#, "air_spent"),
        (
            r#"{"mounted_combat_used_turn": 1, "mounted_combat_used_turn": 2}"#,
            "mounted_combat_used_turn",
        ),
        (
            r#"{"animal_companion_retired": false, "animal_companion_retired": true}"#,
            "animal_companion_retired",
        ),
        (
            r#"{"martial_active_stance": "Punishing Stance", "martial_active_stance": "Leading the Charge"}"#,
            "martial_active_stance",
        ),
    ] {
        let err = serde_json::from_str::<ClassPlay>(payload)
            .expect_err(&format!("duplicate field `{field}` must be rejected"));
        let msg = err.to_string();
        assert!(
            msg.contains(field),
            "error must mention duplicate field `{field}`, got: {msg}"
        );
    }
}

#[test]
fn skipped_fields_are_never_serialized_and_reset_on_round_trip() {
    let mut play = ClassPlay {
        revision: 9,
        ..ClassPlay::default()
    };
    play.martial_stealth.scout_battle_save_adjustment = 3;
    play.martial_stealth.scout_battle_competence = Some(2);

    let val = serde_json::to_value(&play).expect("serialize with non-default skipped fields");
    let obj = val.as_object().unwrap();
    assert!(!obj.contains_key("scout_battle_save_adjustment"));
    assert!(!obj.contains_key("scout_battle_competence"));
    assert_eq!(obj["revision"], json!(9));

    let round_tripped: ClassPlay = serde_json::from_value(val).expect("deserialize back");
    assert_eq!(round_tripped.revision, 9);
    assert_eq!(
        round_tripped.martial_stealth.scout_battle_save_adjustment,
        0
    );
    assert_eq!(round_tripped.martial_stealth.scout_battle_competence, None);
}

#[test]
fn character_draft_with_non_default_class_play_round_trips_cleanly() {
    let play: ClassPlay =
        serde_json::from_value(legacy_flat_fixture()).expect("build rich ClassPlay");
    let mut draft = CharacterDraft {
        id: "hero-1".into(),
        name: "Aelar".into(),
        race_id: "Human".into(),
        campaign: "35e".into(),
        alignment: "NG".into(),
        stats: BTreeMap::from([
            ("STR".into(), 14),
            ("DEX".into(), 16),
            ("CON".into(), 14),
            ("INT".into(), 18),
            ("WIS".into(), 12),
            ("CHA".into(), 14),
        ]),
        class_play: play,
        ..CharacterDraft::default()
    };
    // Ensure skipped transient fields stay at defaults before full equality comparison.
    draft
        .class_play
        .martial_stealth
        .scout_battle_save_adjustment = 0;
    draft.class_play.martial_stealth.scout_battle_competence = None;

    let serialized = serde_json::to_string(&draft).expect("serialize CharacterDraft");
    let val: Value = serde_json::from_str(&serialized).expect("parse CharacterDraft JSON");
    let cp_obj = val["class_play"]
        .as_object()
        .expect("draft.class_play must serialize as flat JSON object");
    assert_eq!(cp_obj.len(), 353);
    assert_eq!(cp_obj["revision"], json!(42));
    assert_eq!(cp_obj["mounted_combat_used_turn"], json!(7));
    assert_eq!(cp_obj["air_spent"], json!(2));
    assert_eq!(cp_obj["animal_companion_retired"], json!(true));
    for &wrapper in SUBSTRUCT_WRAPPER_KEYS {
        assert!(!cp_obj.contains_key(wrapper));
    }

    let round_tripped: CharacterDraft =
        serde_json::from_str(&serialized).expect("deserialize CharacterDraft");
    assert_eq!(round_tripped, draft);

    // Unknown field nested inside CharacterDraft.class_play is also rejected.
    let mut bad_val = val;
    bad_val["class_play"]
        .as_object_mut()
        .unwrap()
        .insert("not_a_real_class_play_key".into(), json!(true));
    let err = serde_json::from_value::<CharacterDraft>(bad_val)
        .expect_err("CharacterDraft must reject unknown keys in class_play");
    assert!(
        err.to_string().contains("not_a_real_class_play_key"),
        "unexpected error: {err}"
    );
}

fn section_ptr_matches(a: &ClassPlay, b: &ClassPlay) -> [(&'static str, bool); 11] {
    [
        ("scene", PlaySection::ptr_eq(&a.scene, &b.scene)),
        ("combat", PlaySection::ptr_eq(&a.combat, &b.combat)),
        (
            "martial_stealth",
            PlaySection::ptr_eq(&a.martial_stealth, &b.martial_stealth),
        ),
        ("arcane", PlaySection::ptr_eq(&a.arcane, &b.arcane)),
        ("bard", PlaySection::ptr_eq(&a.bard, &b.bard)),
        ("divine", PlaySection::ptr_eq(&a.divine, &b.divine)),
        ("spirit", PlaySection::ptr_eq(&a.spirit, &b.spirit)),
        ("psionics", PlaySection::ptr_eq(&a.psionics, &b.psionics)),
        ("draconic", PlaySection::ptr_eq(&a.draconic, &b.draconic)),
        (
            "companions",
            PlaySection::ptr_eq(&a.companions, &b.companions),
        ),
        (
            "non_vancian",
            PlaySection::ptr_eq(&a.non_vancian, &b.non_vancian),
        ),
    ]
}

#[test]
fn default_class_play_shares_static_arc_sections_without_reallocating() {
    let a = ClassPlay::default();
    let b = ClassPlay::default();

    for (name, same_ptr) in section_ptr_matches(&a, &b) {
        assert!(
            same_ptr,
            "ClassPlay::default() section `{name}` must share the static default Arc"
        );
    }
    assert_eq!(a, b);
}

#[test]
fn clone_shares_all_ten_sections_and_mutating_one_detaches_only_that_section() {
    let play: ClassPlay =
        serde_json::from_value(legacy_flat_fixture()).expect("build rich ClassPlay");
    let mut play2 = play.clone();

    // O(1) clone shares all 10 PlaySection allocations.
    for (name, same_ptr) in section_ptr_matches(&play, &play2) {
        assert!(
            same_ptr,
            "cloned ClassPlay section `{name}` must share Arc pointer before mutation"
        );
    }

    // Mutate only `bard`: only `bard` detaches, leaving the other 9 subsystems shared.
    play2
        .bard
        .attack_competence_included
        .insert("wizard".into(), 3);
    play2.bard.bardic_knack_source = Some("Mutated".into());

    for (name, same_ptr) in section_ptr_matches(&play, &play2) {
        if name == "bard" {
            assert!(
                !same_ptr,
                "mutated `bard` section must detach to a fresh Arc allocation"
            );
        } else {
            assert!(
                same_ptr,
                "unmodified section `{name}` must remain pointer-identical after mutating `bard`"
            );
        }
    }

    // Original snapshot is completely isolated from the mutation.
    assert!(!play.bard.attack_competence_included.contains_key("wizard"));
    assert_eq!(play.bard.bardic_knack_source.as_deref(), Some("PHB II"));
    assert_eq!(play2.bard.attack_competence_included["wizard"], 3);
    assert_eq!(play2.bard.bardic_knack_source.as_deref(), Some("Mutated"));
    assert_ne!(play, play2);

    // Subsequent writes to an already-unique section mutate in place without reallocating.
    let bard_ptr_before = std::ptr::from_ref(&*play2.bard);
    play2
        .bard
        .fortitude_competence_included
        .insert("wizard".into(), 2);
    let bard_ptr_after = std::ptr::from_ref(&*play2.bard);
    assert_eq!(
        bard_ptr_before, bard_ptr_after,
        "unique PlaySection should mutate in place without cloning again"
    );

    // Mutating a second section (`draconic`) detaches only `draconic`, keeping 8 others shared.
    play2.draconic.draconic_vigor_last_turn = Some(99);
    for (name, same_ptr) in section_ptr_matches(&play, &play2) {
        let expect_shared = name != "bard" && name != "draconic";
        assert_eq!(
            same_ptr, expect_shared,
            "unexpected sharing state for section `{name}` after mutating `bard` and `draconic`"
        );
    }
    assert_eq!(play.draconic.draconic_vigor_last_turn, Some(8));
    assert_eq!(play2.draconic.draconic_vigor_last_turn, Some(99));
}

#[test]
fn deserialization_preserves_shared_default_sections_for_untouched_subsystems() {
    let default_play = ClassPlay::default();

    // Empty JSON object keeps all 10 sections pointing to static defaults.
    let from_empty: ClassPlay = serde_json::from_str("{}").expect("empty object");
    for (name, same_ptr) in section_ptr_matches(&default_play, &from_empty) {
        assert!(
            same_ptr,
            "empty JSON section `{name}` should stay on shared static default Arc"
        );
    }

    // Sparse JSON detaches only the subsystem that actually changed.
    let sparse: ClassPlay =
        serde_json::from_str(r#"{"bardic_knack_source": "PHB II"}"#).expect("sparse JSON");
    for (name, same_ptr) in section_ptr_matches(&default_play, &sparse) {
        assert_eq!(
            same_ptr,
            name != "bard",
            "sparse JSON should detach only `bard`, got same_ptr={same_ptr} for `{name}`"
        );
    }

    // Full 344-key default JSON also keeps all 10 sections on static defaults.
    let full_default_json =
        serde_json::to_string(&default_play).expect("serialize default ClassPlay");
    let from_full_default: ClassPlay =
        serde_json::from_str(&full_default_json).expect("deserialize full default JSON");
    for (name, same_ptr) in section_ptr_matches(&default_play, &from_full_default) {
        assert!(
            same_ptr,
            "full default JSON section `{name}` should stay on shared static default Arc"
        );
    }
}

#[test]
fn play_section_helpers_equality_and_standalone_serde() {
    let raw = BardPlay {
        bardic_knack_source: Some("PHB II".into()),
        ..BardPlay::default()
    };

    let sec_a: PlaySection<BardPlay> = raw.clone().into();
    let sec_b = sec_a.clone();
    assert!(sec_a.ptr_eq(&sec_b));
    assert_eq!(sec_a, sec_b);

    // Separate allocation with equal contents compares equal even when ptr_eq is false.
    let sec_c = PlaySection::new(raw.clone());
    assert!(!sec_a.ptr_eq(&sec_c));
    assert_eq!(sec_a, sec_c);

    // Standalone Serialize/Deserialize delegates transparently to inner T.
    let json_val = serde_json::to_value(&sec_a).expect("serialize PlaySection");
    let raw_val = serde_json::to_value(&raw).expect("serialize inner BardPlay");
    assert_eq!(json_val, raw_val);
    let round_tripped: PlaySection<BardPlay> =
        serde_json::from_value(json_val).expect("deserialize PlaySection");
    assert_eq!(round_tripped, sec_a);
    assert!(serde_json::from_str::<PlaySection<BardPlay>>(r#"{"bogus": 1}"#).is_err());

    // `into_inner` works for both shared and uniquely owned sections.
    let cloned_out = sec_a.into_inner();
    assert_eq!(cloned_out, raw);
    let moved_out = sec_b.into_inner();
    assert_eq!(moved_out, raw);
}

#[test]
fn non_vancian_play_round_trips_flat_and_cow_detaches_only_non_vancian() {
    let default_play = ClassPlay::default();
    let mut play = default_play.clone();

    play.non_vancian.bound_vestiges.push(BoundVestige {
        vestige_id: "Amon".into(),
        binding_check: 22,
        pact_quality: PactQuality::Good,
        sign_shown: false,
        ability_cooldowns: BTreeMap::from([("Fire Breath".into(), 5)]),
    });
    play.non_vancian
        .mysteries_cast_today
        .insert("Steel Shadows".into(), 1);
    play.non_vancian
        .utterances_spoken_today
        .insert("Universal Aptitude".into(), 2);
    play.non_vancian.martial_readied_maneuvers =
        vec!["Steel Wind".into(), "Moment of Perfect Mind".into()];
    play.non_vancian
        .martial_expended_maneuvers
        .insert("Steel Wind".into());
    play.non_vancian.martial_active_stance = Some("Punishing Stance".into());
    play.non_vancian.incarnum_shaped_soulmelds = vec!["Blink Shirt".into()];
    play.non_vancian
        .incarnum_chakra_binds
        .insert("Totem".into(), "Blink Shirt".into());
    play.non_vancian
        .incarnum_invested_essentia
        .insert("Blink Shirt".into(), 2);

    // Only `non_vancian` detached; the other 10 sections remain ptr_eq to static default.
    for (name, same_ptr) in section_ptr_matches(&default_play, &play) {
        assert_eq!(
            same_ptr,
            name != "non_vancian",
            "expected only `non_vancian` detached, got same_ptr={same_ptr} for `{name}`"
        );
    }

    let json_val = serde_json::to_value(&play).expect("serialize NonVancianPlay in ClassPlay");
    let obj = json_val.as_object().expect("flat object");
    assert_eq!(obj.len(), 353);
    assert!(!obj.contains_key("non_vancian"));
    assert_eq!(obj["bound_vestiges"][0]["vestige_id"], json!("Amon"));
    assert_eq!(obj["bound_vestiges"][0]["pact_quality"], json!("good"));
    assert_eq!(obj["mysteries_cast_today"]["Steel Shadows"], json!(1));
    assert_eq!(
        obj["utterances_spoken_today"]["Universal Aptitude"],
        json!(2)
    );
    assert_eq!(obj["martial_active_stance"], json!("Punishing Stance"));
    assert_eq!(obj["incarnum_chakra_binds"]["Totem"], json!("Blink Shirt"));
    assert_eq!(obj["incarnum_invested_essentia"]["Blink Shirt"], json!(2));

    let round_tripped: ClassPlay =
        serde_json::from_value(json_val).expect("round-trip ClassPlay with NonVancianPlay");
    assert_eq!(round_tripped, play);
    // Untouched 10 sections stay on shared static defaults after deserialization.
    for (name, same_ptr) in section_ptr_matches(&default_play, &round_tripped) {
        assert_eq!(
            same_ptr,
            name != "non_vancian",
            "deserialized non-vancian-only ClassPlay should detach only `non_vancian`, got same_ptr={same_ptr} for `{name}`"
        );
    }
}
