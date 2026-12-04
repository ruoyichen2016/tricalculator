//! Comprehensive regression suite for deterministic rule-pack fingerprinting.
//!
//! Covers:
//! 1. Golden stability (exact pinned digest strings for canonical fixtures);
//! 2. Exhaustive sensitivity across `CreatureTraits`, `TemporaryValue`,
//!    `EntityMetadata` (including `ClassMagic`), `EffectPhase`, `EffectAction`,
//!    `Predicate`, `EntityCategory`, `ClassProgression`, `ClassGrant`,
//!    `BonusFeatTrack`, `VariantDefinition`, and `CompanionModDefinition`;
//! 3. Order independence for unordered/map/set collections and order
//!    sensitivity for ordered sequences;
//! 4. Domain separation and prefix/concatenation collision resistance.

use pcgen_core::build::{CoverageState, FeatureCoverage};
use pcgen_core::class_grant::{ClassGrant, GrantMode};
use pcgen_core::domain::{
    AttackProgression, BonusFeatTrack, ClassDefinition, ClassProgression, CompanionBonus,
    CompanionModDefinition, CreatureTraits, SpellPowerType,
};
use pcgen_core::fingerprint::{
    companion_mod_fingerprint, hash_parts, rules_fingerprint, stable_fingerprint,
    RuleFingerprintInput,
};
use pcgen_core::identity::EntityId;
use pcgen_core::incarnum::{IncarnumClass, IncarnumLevel};
use pcgen_core::magic::{
    ArmorWeight, ArmoredCasting, BonusFeatGrant, BreathRule, ClassAbilityClassification,
    ClassAbilityKind, ClassChoiceOption, ClassChoiceRule, ClassMagic, DailyUseTier,
    DescriptorBonus, DetectionFeature, DomainAccess, Energy, FeatureFormula, FeatureLevel,
    FeatureResolution, LearningRule, LimitedSpellFeature, ListAccess, MetamagicCost,
    MetamagicFeature, MetamagicMode, ProficiencyGrant, SaveKind, SchoolChoice, ShieldWeight,
    SpellRule, SuddenGrant, TurningModeRule, VitalityEnergy, WingsFeature,
};
use pcgen_core::martial::{MartialClass, MartialLevel};
use pcgen_core::necromancy::DiseaseRule;
use pcgen_core::pact_binding::PactBindingClass;
use pcgen_core::psionics::{PsionicClass, PsionicRepertoireMode};
use pcgen_core::rational::Rational;
use pcgen_core::rules::{
    AbilityRef, AddedDomain, AlternateWeaponProfile, CampaignSpec, ClassSpec, CompiledEntity,
    DamageReduction, DamageReductionSpec, Effect, EffectAction, EffectPhase, EntityMetadata,
    ExchangeLevel, FactSpec, ItemSpec, Modifier, ModifierOperation, MovementSpec, NaturalAttack,
    Predicate, Provenance, RaceSpec, SaveSpec, SkillRequirement, SkillSpec, SpellDescriptorSpec,
    SpellSchoolSpec, SpellSchoolSubSpec, SpellTypeSpec, TemporaryValue, VisionSpec,
};
use pcgen_core::shadow_magic::ShadowMagicClass;
use pcgen_core::tactics::ChallengeMode;
use pcgen_core::truenaming::TruenamingClass;
use pcgen_core::variants::VariantDefinition;
use pcgen_core::vocab::EntityCategory;
use pcgen_core::warlock::{InvocationClass, InvocationGrade};
use std::collections::{BTreeMap, BTreeSet};

fn base_entity(key: &str) -> CompiledEntity {
    CompiledEntity {
        id: EntityId::from_pcgen("35e", "rsrd", "CLASS", key),
        category: EntityCategory::Class,
        name: key.to_string(),
        type_tags: Vec::new(),
        effects: Vec::new(),
        requirements: Vec::new(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: "test.lst".to_string(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: CreatureTraits::default(),
        metadata: EntityMetadata::default(),
    }
}

fn fp_single_entity(entity: &CompiledEntity) -> String {
    let progressions = BTreeMap::new();
    let classes = BTreeMap::new();
    let variants = BTreeMap::new();
    rules_fingerprint(&RuleFingerprintInput {
        game_mode: "35e",
        sources: &[],
        entities: std::slice::from_ref(entity),
        progressions: &progressions,
        classes: &classes,
        variants: &variants,
        typed_digest: "typed-v1",
    })
}

fn sample_effect(tag: &str) -> Effect {
    Effect {
        phase: EffectPhase::Class,
        condition: None,
        action: EffectAction::GrantTag {
            tag: tag.to_string(),
        },
        source: Provenance::new("test.lst", "test"),
    }
}

struct RichFixture {
    sources: Vec<String>,
    entities: Vec<CompiledEntity>,
    progressions: BTreeMap<String, ClassProgression>,
    classes: BTreeMap<String, ClassDefinition>,
    variants: BTreeMap<String, VariantDefinition>,
}

type NamedMutator<T> = (&'static str, Box<dyn Fn(&mut T)>);

fn rich_canonical_fixture() -> RichFixture {
    let sources = vec![
        "rsrd_core.pcc".to_string(),
        "complete_arcane.pcc".to_string(),
    ];

    let mut entity = base_entity("Duskblade");
    entity.type_tags = vec!["Base.PC".to_string(), "Arcane".to_string()];
    entity.ability_category = Some("Class".to_string());
    entity
        .facts
        .insert("SpellType".to_string(), "Arcane".to_string());
    entity.temporary_value = Some(TemporaryValue {
        min: Some(1),
        max: Some(20),
        title: Some("Arcane Channeling".to_string()),
    });
    entity.traits = CreatureTraits {
        reach_feet: Some(5),
        reach_mult: Some(1),
        legs: Some(2),
        face: Some("5,5".to_string()),
        subtypes: vec!["Augmented".to_string()],
        race_type: Some("Humanoid".to_string()),
        natural_attacks: vec![NaturalAttack {
            name: "Claw".to_string(),
            count: 2,
            damage: "1d4".to_string(),
            types: vec!["Natural".to_string(), "Melee".to_string()],
            special_property: Some("Magic".to_string()),
        }],
        unarmed_damage: vec!["1d3".to_string(), "1d4".to_string()],
        unarmed_mult: Some(2),
        damage_reduction: vec![DamageReduction {
            value: "5/Magic".to_string(),
            condition: Some(Predicate::CharacterLevel {
                min: Some(4),
                max: None,
            }),
        }],
        spell_resistance: Some("10+TL".to_string()),
        challenge_rating: Some("1".to_string()),
        vision: vec!["Darkvision (60')".to_string()],
        move_clone: vec!["Walk,Swim,1".to_string()],
        unencumbered_move: vec!["MediumLoad".to_string()],
        attack_cycle: vec!["BAB|5".to_string()],
        region: Some("Greyhawk".to_string()),
        subregion: Some("Furyondy".to_string()),
    };

    let mut incarnum_levels = BTreeMap::new();
    incarnum_levels.insert(
        "1".to_string(),
        IncarnumLevel {
            essentia: 1,
            soulmelds: 2,
            binds: 0,
            chakras: vec!["Crown".to_string()],
            totem_capacity_bonus: 0,
        },
    );
    let mut martial_levels = BTreeMap::new();
    martial_levels.insert(
        "1".to_string(),
        MartialLevel {
            known: 3,
            readied: 3,
            stances: 1,
            granted: 0,
        },
    );
    entity.metadata = EntityMetadata {
        sudden_rule: Some(SpellRule::Maximize),
        spell_rule: Some(SpellRule::Quicken),
        metamagic_cost: Some(MetamagicCost {
            slot_increase: 1,
            casting_only: true,
        }),
        alternate_weapon: AlternateWeaponProfile {
            damage: Some("1d6".to_string()),
            crit_mult: Some("x2".to_string()),
            crit_range: Some(2),
            types: vec!["Melee".to_string()],
            equipment_mods: vec!["MWORKW".to_string()],
            base_quantity: Some("1".to_string()),
        },
        weapon_bonus: vec!["TYPE=Martial".to_string()],
        changed_proficiencies: BTreeMap::from([(
            "Bastard Sword".to_string(),
            "Martial".to_string(),
        )]),
        armor_types: vec!["Light".to_string()],
        added_domains: vec![AddedDomain {
            domain: "Magic".to_string(),
            condition: Some(Predicate::Alignment {
                allowed: vec!["NG".to_string()],
            }),
        }],
        prohibited_cost: Some(2),
        do_not_add: vec!["HITDIE".to_string()],
        spell_variants: vec!["Lesser".to_string()],
        language_bonus: vec!["Draconic".to_string()],
        class_magic: Some(ClassMagic {
            save_dc_ability: Some("INT".to_string()),
            incarnum: Some(IncarnumClass {
                entry_essentia: 1,
                levels: incarnum_levels,
                investments: BTreeMap::from([("Crown".to_string(), 1)]),
            }),
            martial: Some(MartialClass {
                disciplines: vec!["Diamond Mind".to_string()],
                prestige: false,
                levels: martial_levels,
            }),
            diseases: vec![DiseaseRule {
                name: "Cackle Fever".to_string(),
                dc: 16,
                damage: BTreeMap::from([("WIS".to_string(), 6)]),
                blindness: false,
                drain: false,
            }],
            choices: vec![ClassChoiceRule {
                key: "totem".to_string(),
                label: "Dragon Totem".to_string(),
                at_level: 1,
                options: vec![ClassChoiceOption {
                    breath: Some(BreathRule {
                        energy: Energy::Fire,
                        cone: true,
                    }),
                    value: "Red".to_string(),
                    alignments: vec!["CE".to_string()],
                    class_skills: vec!["Intimidate".to_string()],
                }],
            }],
            progression: vec![FeatureLevel {
                coverage: FeatureCoverage {
                    data: CoverageState::Implemented,
                    qualification: CoverageState::Recorded,
                    execution: CoverageState::Partial,
                    note: "core".to_string(),
                },
                level: 1,
                name: "Arcane Attunement".to_string(),
                summary: "SLA uses".to_string(),
            }],
            proficiencies: vec![ProficiencyGrant {
                level: 1,
                weapon_groups: vec!["Simple".to_string(), "Martial".to_string()],
                weapons: vec!["Longsword".to_string()],
                armor: vec![ArmorWeight::Light],
                shields: vec![ShieldWeight::Light],
            }],
            advanced_learning: Some(LearningRule {
                levels: vec![3, 7],
                lists: vec!["Wizard".to_string()],
                schools: vec!["Evocation".to_string()],
            }),
            prepared_entire_list: false,
            caster_level_formula: Some("ClassLevel_Duskblade".to_string()),
            first_spell_level: 1,
            feature_values: vec![FeatureFormula {
                classification: Some(ClassAbilityClassification {
                    kind: ClassAbilityKind::Supernatural,
                    source: "PHB2 p.19".to_string(),
                }),
                at_level: 3,
                name: "Arcane Channeling".to_string(),
                values: BTreeMap::from([("uses".to_string(), "3+INT".to_string())]),
                daily_uses: Some("3+INT".to_string()),
                resolution: Some(FeatureResolution::Vitality {
                    energy: VitalityEnergy::Positive,
                    self_only: false,
                    touch: true,
                    radius_feet: Some(30),
                    dice_sides: Some(6),
                    save: SaveKind::Will,
                    points: true,
                    cap_half: false,
                }),
            }],
            bonus_feats: vec![BonusFeatGrant {
                level: 2,
                feat: "Combat Casting".to_string(),
            }],
            cloaked_casting: true,
            sudden_grants: vec![SuddenGrant {
                level: 5,
                feat: "Sudden Empower".to_string(),
                rule: SpellRule::Empower,
            }],
            improved_metamagic: Some(10),
            instant_metamagic: vec![DailyUseTier { level: 7, uses: 1 }],
            trigger_from_level: Some(3),
            seize_from_level: Some(6),
            snatch_from_level: Some(9),
            sacred_features: true,
            sacred_spells: vec![LimitedSpellFeature {
                spell: "Heal".to_string(),
                spell_level: 6,
                period: "day".to_string(),
                tiers: vec![DailyUseTier { level: 11, uses: 1 }],
            }],
            domains: vec![DomainAccess {
                level: 1,
                domain: "War".to_string(),
                spells: BTreeMap::from([("Magic Weapon".to_string(), 1)]),
            }],
            edge_ability: Some("INT".to_string()),
            armored_casting: Some(ArmoredCasting {
                light_from_level: 1,
                medium_from_level: 4,
                light_shield: true,
                heavy_shield_from_level: Some(7),
            }),
            wings: Some(WingsFeature {
                at_level: 12,
                speed_feet: 60,
                minutes_per_level: 1,
                maneuverability: "Good".to_string(),
            }),
            exorcism_from_level: Some(5),
            detections: vec![DetectionFeature {
                at_level: 1,
                spell: "Detect Evil".to_string(),
                spell_level: 1,
            }],
            descriptor_bonuses: vec![DescriptorBonus {
                at_level: 2,
                descriptor: "Fire".to_string(),
                caster_level: 1,
            }],
            metamagic_features: vec![MetamagicFeature {
                mode: MetamagicMode::Cooperative,
                at_level: 2,
                dc_base: 18,
                dc_per_spell_level: 3,
                uses_base: 3,
                uses_ability: "INT".to_string(),
                action: "Standard".to_string(),
                excluded: vec![SpellRule::Quicken],
                source: "PGtF".to_string(),
            }],
            school_choice: Some(SchoolChoice {
                at_level: 1,
                choice_key: "school".to_string(),
                allowed: vec!["Evocation".to_string()],
            }),
            entry_forbidden_schools: vec!["Necromancy".to_string()],
            knows_entire_list: false,
            list_access: vec![ListAccess {
                schools: vec!["Abjuration".to_string()],
                target_class: Some("Wizard".to_string()),
                power: Some(SpellPowerType::Arcane),
                max_spell_level: Some(5),
                at_level: 1,
                list: "Duskblade".to_string(),
                divine_unless_on: vec!["Sorcerer".to_string()],
            }],
            turning_from_level: Some(4),
            turning_mode: Some(TurningModeRule::Turn),
            tapestry_from_level: Some(8),
            enlarged_tapestry_level: Some(12),
            entry_spells_any: vec!["Read Magic".to_string()],
            entry_states: vec!["Attuned".to_string()],
            psionic: Some(PsionicClass {
                ability: "INT".to_string(),
                power_points_by_level: BTreeMap::from([("1".to_string(), 2)]),
                powers_known_by_level: BTreeMap::from([("1".to_string(), 3)]),
                max_power_level_by_level: BTreeMap::from([("1".to_string(), 1)]),
                manifester_level_offset: 0,
                bonus_pp_wild_talent: true,
                repertoire_mode: PsionicRepertoireMode::Discipline,
            }),
            invocations: Some(InvocationClass {
                ability: Some("CHA".to_string()),
                known_by_level: BTreeMap::from([("1".to_string(), 1)]),
                max_grade_by_level: BTreeMap::from([("1".to_string(), InvocationGrade::Least)]),
                eldritch_blast_dice_by_level: BTreeMap::from([("1".to_string(), 1)]),
                breath_weapon_dice_by_level: BTreeMap::new(),
            }),
            pact_binding: Some(PactBindingClass {
                max_vestige_level_by_level: BTreeMap::from([("1".to_string(), 1)]),
                simultaneous_vestiges_by_level: BTreeMap::from([("1".to_string(), 1)]),
                pact_augmentations_by_level: BTreeMap::from([("2".to_string(), 1)]),
                soul_guardian_immunities: BTreeMap::from([(
                    "6".to_string(),
                    vec!["Fear".to_string()],
                )]),
            }),
            shadow_magic: Some(ShadowMagicClass {
                ability: "INT".to_string(),
                fundamentals_known_by_level: BTreeMap::from([("1".to_string(), 3)]),
                mysteries_known_by_level: BTreeMap::from([("1".to_string(), 1)]),
                uses_per_mystery_by_level: BTreeMap::from([("1".to_string(), 1)]),
                max_mystery_level_by_level: BTreeMap::from([("1".to_string(), 1)]),
                grade_cast_mode: BTreeMap::from([("apprentice".to_string(), "spell".to_string())]),
            }),
            truenaming: Some(TruenamingClass {
                ability: "INT".to_string(),
                evolving_mind_known_by_level: BTreeMap::from([("1".to_string(), 1)]),
                crafted_tool_known_by_level: BTreeMap::new(),
                perfected_map_known_by_level: BTreeMap::new(),
                max_level_by_lexicon_and_level: BTreeMap::from([(
                    "evolving_mind".to_string(),
                    BTreeMap::from([("1".to_string(), 1)]),
                )]),
                law_of_resistance: true,
                law_of_sequence: true,
            }),
        }),
    };
    entity.effects = vec![
        Effect {
            phase: EffectPhase::Class,
            condition: Some(Predicate::ClassRequirement {
                specs: vec![ClassSpec::Class {
                    class_id: "Duskblade".to_string(),
                    min_level: 1,
                }],
                min_count: 1,
            }),
            action: EffectAction::Modify {
                modifier: Modifier {
                    target: "COMBAT.AC".to_string(),
                    operation: ModifierOperation::Add,
                    value: Rational::new(3, 2).unwrap(),
                    bonus_type: Some("Insight".to_string()),
                    stack_key: None,
                    condition: Some(Predicate::HasTag {
                        tag: "ArmoredMage".to_string(),
                    }),
                    source: Provenance::new("phb2.lst", "Armored Mage").with_line(42),
                },
            },
            source: Provenance::new("phb2.lst", "class effect").with_line(42),
        },
        Effect {
            phase: EffectPhase::Global,
            condition: None,
            action: EffectAction::DefineVariable {
                name: "ArcaneChanneling".to_string(),
                expression: "ClassLevel_Duskblade".to_string(),
            },
            source: Provenance::new("phb2.lst", "var"),
        },
    ];
    entity.requirements = vec![Predicate::All(vec![
        Predicate::Stat {
            stat: "INT".to_string(),
            min: Some(11),
            max: None,
        },
        Predicate::Not(Box::new(Predicate::HasTag {
            tag: "Illiterate".to_string(),
        })),
    ])];

    let mut progressions = BTreeMap::new();
    progressions.insert(
        "Duskblade".to_string(),
        ClassProgression {
            base_attack_bonus: vec![1, 2, 3],
            fortitude: vec![2, 3, 3],
            reflex: vec![0, 0, 1],
            will: vec![2, 3, 3],
            skill_points_per_level: 2,
            first_level_skill_points: 8,
            hit_die: "d8".to_string(),
            skill_multiplier: 4,
            levels_per_feat: 3,
            add_levels: BTreeMap::from([("Caster".to_string(), 1)]),
            excluded_class: Some("Ex-Duskblade".to_string()),
            exchange_level: Some(ExchangeLevel {
                donating_class: "Fighter".to_string(),
                minimum_level: 5,
                maximum_levels: 3,
                floor_level: 1,
            }),
            class_skills: vec!["Concentration".to_string(), "Spellcraft".to_string()],
        },
    );

    let mut class_def = ClassDefinition::new("duskblade", "Duskblade");
    class_def.level_abilities.insert(
        1,
        vec![ClassGrant {
            pool: Some("Duskblade Class Feature".to_string()),
            feature: "Armored Mage (Light)".to_string(),
            mode: GrantMode::Automatic,
            unless_replaced: vec!["DuskbladeArmoredMage".to_string()],
            unless_category: Some("ACF".to_string()),
            guards: vec!["PRELEVEL:MIN=1".to_string()],
        }],
    );
    class_def.bonus_feat_tracks.push(BonusFeatTrack {
        id: "duskblade_bonus".to_string(),
        name: "Duskblade Bonus Feat".to_string(),
        levels: vec![2, 10],
        allowed_types: vec!["Combat".to_string()],
        allowed_feats: vec!["Combat Casting".to_string()],
    });
    let mut classes = BTreeMap::new();
    classes.insert("Duskblade".to_string(), class_def);

    let mut variant = VariantDefinition::new("cloistered", "Cloistered Cleric");
    variant.applies_to = Some("Cleric".to_string());
    variant.replaces = vec!["Medium Armor Proficiency".to_string()];
    variant.grants = vec!["Lore".to_string()];
    variant.class_skills = vec!["Decipher Script".to_string()];
    variant.bonus_tags = vec!["SKILLPOINTS|NUMBER|4".to_string()];
    variant.effects = vec![sample_effect("CloisteredLore")];
    variant.spellcaster_advance = true;
    variant.kind = Some("class_variant".to_string());
    variant.summary = "Scholarly cleric variant".to_string();
    variant.override_hit_die = Some(6);
    variant.override_attack = Some(AttackProgression::Half);
    variant.override_skill_points = Some(6);
    let mut variants = BTreeMap::new();
    variants.insert("cloistered".to_string(), variant);

    RichFixture {
        sources,
        entities: vec![entity],
        progressions,
        classes,
        variants,
    }
}

fn sample_companion_mod() -> CompanionModDefinition {
    CompanionModDefinition {
        id: "FamiliarLVL=5".to_string(),
        companion_type: "Familiar".to_string(),
        master_variable: "FamiliarLVL".to_string(),
        master_level: 5,
        hit_dice_bonus: 2,
        spell_resistance: Some("10+FamiliarLVL".to_string()),
        traits: CreatureTraits {
            vision: vec!["Low-Light".to_string()],
            ..CreatureTraits::default()
        },
        abilities: vec!["Alertness".to_string(), "Share Spells".to_string()],
        requirements: vec!["PRECLASS:1,Wizard=5".to_string()],
        bonuses: vec![CompanionBonus {
            target: "COMBAT.AC".to_string(),
            formula: "3".to_string(),
            bonus_type: Some("NaturalArmor".to_string()),
            stack_key: None,
        }],
        race_names: vec!["Owl".to_string(), "Raven".to_string()],
    }
}

// ---------------------------------------------------------------------------
// 1. Golden stability tests (pinned digests)
// ---------------------------------------------------------------------------

#[test]
fn golden_empty_rulepack_fingerprint() {
    let progressions = BTreeMap::new();
    let classes = BTreeMap::new();
    let variants = BTreeMap::new();
    let digest = rules_fingerprint(&RuleFingerprintInput {
        game_mode: "35e",
        sources: &[],
        entities: &[],
        progressions: &progressions,
        classes: &classes,
        variants: &variants,
        typed_digest: "",
    });
    assert_eq!(digest, "fnv1a64:408d3bd40d0311ac");
}

#[test]
fn golden_rich_canonical_rulepack_fingerprint() {
    let fixture = rich_canonical_fixture();
    let digest = rules_fingerprint(&RuleFingerprintInput {
        game_mode: "35e",
        sources: &fixture.sources,
        entities: &fixture.entities,
        progressions: &fixture.progressions,
        classes: &fixture.classes,
        variants: &fixture.variants,
        typed_digest: "fnv1a64:deadbeefcafebabe",
    });
    assert_eq!(digest, "fnv1a64:72eb66848e9e5560");
}

#[test]
fn golden_companion_mod_and_parts_fingerprints() {
    let comp = companion_mod_fingerprint(&sample_companion_mod());
    assert_eq!(comp, "fnv1a64:81bce364b741199b");

    let parts = hash_parts(&["alpha".to_string(), "beta".to_string()]);
    let stable = stable_fingerprint(["alpha", "beta"]);
    assert_eq!(parts, stable);
    assert_eq!(parts, "fnv1a64:8060805cbf3822f6");
}

// ---------------------------------------------------------------------------
// 2. Sensitivity tests
// ---------------------------------------------------------------------------

#[test]
fn sensitivity_creature_traits_all_fields() {
    let base = base_entity("TraitProbe");
    let base_fp = fp_single_entity(&base);

    let mutations: Vec<NamedMutator<CreatureTraits>> = vec![
        ("reach_feet", Box::new(|t| t.reach_feet = Some(10))),
        ("reach_mult", Box::new(|t| t.reach_mult = Some(2))),
        ("legs", Box::new(|t| t.legs = Some(4))),
        ("face", Box::new(|t| t.face = Some("10,10".to_string()))),
        (
            "subtypes",
            Box::new(|t| t.subtypes.push("Fire".to_string())),
        ),
        (
            "race_type",
            Box::new(|t| t.race_type = Some("Dragon".to_string())),
        ),
        (
            "natural_attacks.name",
            Box::new(|t| {
                t.natural_attacks.push(NaturalAttack {
                    name: "Bite".to_string(),
                    count: 1,
                    damage: "1d6".to_string(),
                    types: vec![],
                    special_property: None,
                })
            }),
        ),
        (
            "natural_attacks.count",
            Box::new(|t| {
                t.natural_attacks.push(NaturalAttack {
                    name: "Bite".to_string(),
                    count: 2,
                    damage: "1d6".to_string(),
                    types: vec![],
                    special_property: None,
                })
            }),
        ),
        (
            "natural_attacks.damage",
            Box::new(|t| {
                t.natural_attacks.push(NaturalAttack {
                    name: "Bite".to_string(),
                    count: 1,
                    damage: "1d8".to_string(),
                    types: vec![],
                    special_property: None,
                })
            }),
        ),
        (
            "natural_attacks.types",
            Box::new(|t| {
                t.natural_attacks.push(NaturalAttack {
                    name: "Bite".to_string(),
                    count: 1,
                    damage: "1d6".to_string(),
                    types: vec!["Melee".to_string()],
                    special_property: None,
                })
            }),
        ),
        (
            "natural_attacks.special_property",
            Box::new(|t| {
                t.natural_attacks.push(NaturalAttack {
                    name: "Bite".to_string(),
                    count: 1,
                    damage: "1d6".to_string(),
                    types: vec![],
                    special_property: Some("Trip".to_string()),
                })
            }),
        ),
        (
            "unarmed_damage",
            Box::new(|t| t.unarmed_damage.push("1d6".to_string())),
        ),
        ("unarmed_mult", Box::new(|t| t.unarmed_mult = Some(3))),
        (
            "damage_reduction.value",
            Box::new(|t| {
                t.damage_reduction.push(DamageReduction {
                    value: "5/Silver".to_string(),
                    condition: None,
                })
            }),
        ),
        (
            "damage_reduction.condition",
            Box::new(|t| {
                t.damage_reduction.push(DamageReduction {
                    value: "5/Silver".to_string(),
                    condition: Some(Predicate::CharacterLevel {
                        min: Some(4),
                        max: None,
                    }),
                })
            }),
        ),
        (
            "spell_resistance",
            Box::new(|t| t.spell_resistance = Some("15".to_string())),
        ),
        (
            "challenge_rating",
            Box::new(|t| t.challenge_rating = Some("3".to_string())),
        ),
        (
            "vision",
            Box::new(|t| t.vision.push("Darkvision".to_string())),
        ),
        (
            "move_clone",
            Box::new(|t| t.move_clone.push("Walk,Climb,1".to_string())),
        ),
        (
            "unencumbered_move",
            Box::new(|t| t.unencumbered_move.push("HeavyArmor".to_string())),
        ),
        (
            "attack_cycle",
            Box::new(|t| t.attack_cycle.push("BAB|5".to_string())),
        ),
        (
            "region",
            Box::new(|t| t.region = Some("Varisia".to_string())),
        ),
        (
            "subregion",
            Box::new(|t| t.subregion = Some("Magnimar".to_string())),
        ),
    ];

    let mut seen = BTreeSet::from([base_fp.clone()]);
    for (label, mutate) in mutations {
        let mut e = base.clone();
        mutate(&mut e.traits);
        let fp = fp_single_entity(&e);
        assert_ne!(
            fp, base_fp,
            "mutating CreatureTraits::{label} must change fingerprint"
        );
        assert!(
            seen.insert(fp),
            "CreatureTraits::{label} collided with another mutation"
        );
    }
}

#[test]
fn sensitivity_temporary_value_all_fields() {
    let variants = [
        None,
        Some(TemporaryValue {
            min: None,
            max: None,
            title: None,
        }),
        Some(TemporaryValue {
            min: Some(0),
            max: None,
            title: None,
        }),
        Some(TemporaryValue {
            min: None,
            max: Some(0),
            title: None,
        }),
        Some(TemporaryValue {
            min: None,
            max: None,
            title: Some(String::new()),
        }),
        Some(TemporaryValue {
            min: Some(1),
            max: Some(5),
            title: Some("Power Attack".to_string()),
        }),
        Some(TemporaryValue {
            min: Some(1),
            max: Some(6),
            title: Some("Power Attack".to_string()),
        }),
    ];

    let mut seen = BTreeSet::new();
    for tv in variants {
        let mut e = base_entity("TempProbe");
        e.temporary_value = tv;
        assert!(seen.insert(fp_single_entity(&e)));
    }
}

#[test]
fn sensitivity_entity_metadata_and_class_magic() {
    let base = base_entity("MetaProbe");
    let base_fp = fp_single_entity(&base);

    let all_spell_rules = [
        SpellRule::Heighten,
        SpellRule::Earth,
        SpellRule::Versatile,
        SpellRule::Sanctum,
        SpellRule::Persistent,
        SpellRule::Extend,
        SpellRule::Enlarge,
        SpellRule::DivineMetamagic,
        SpellRule::Empower,
        SpellRule::Maximize,
        SpellRule::Silent,
        SpellRule::Still,
        SpellRule::Quicken,
        SpellRule::Widen,
    ];
    let mut seen = BTreeSet::from([base_fp.clone()]);
    for rule in all_spell_rules {
        let mut e = base.clone();
        e.metadata.sudden_rule = Some(rule);
        assert!(seen.insert(fp_single_entity(&e)));
        let mut e2 = base.clone();
        e2.metadata.spell_rule = Some(rule);
        assert!(seen.insert(fp_single_entity(&e2)));
    }

    let mutations: Vec<NamedMutator<EntityMetadata>> = vec![
        (
            "metamagic_cost.slot",
            Box::new(|m| {
                m.metamagic_cost = Some(MetamagicCost {
                    slot_increase: 2,
                    casting_only: false,
                })
            }),
        ),
        (
            "metamagic_cost.casting_only",
            Box::new(|m| {
                m.metamagic_cost = Some(MetamagicCost {
                    slot_increase: 2,
                    casting_only: true,
                })
            }),
        ),
        (
            "alternate_weapon.damage",
            Box::new(|m| m.alternate_weapon.damage = Some("1d8".to_string())),
        ),
        (
            "alternate_weapon.crit_mult",
            Box::new(|m| m.alternate_weapon.crit_mult = Some("x3".to_string())),
        ),
        (
            "alternate_weapon.crit_range",
            Box::new(|m| m.alternate_weapon.crit_range = Some(2)),
        ),
        (
            "alternate_weapon.types",
            Box::new(|m| m.alternate_weapon.types.push("Double".to_string())),
        ),
        (
            "alternate_weapon.equipment_mods",
            Box::new(|m| m.alternate_weapon.equipment_mods.push("MWORKW".to_string())),
        ),
        (
            "alternate_weapon.base_quantity",
            Box::new(|m| m.alternate_weapon.base_quantity = Some("20".to_string())),
        ),
        (
            "weapon_bonus",
            Box::new(|m| m.weapon_bonus.push("Longbow".to_string())),
        ),
        (
            "changed_proficiencies",
            Box::new(|m| {
                m.changed_proficiencies
                    .insert("Katana".to_string(), "Martial".to_string());
            }),
        ),
        (
            "armor_types",
            Box::new(|m| m.armor_types.push("Medium".to_string())),
        ),
        (
            "added_domains.domain",
            Box::new(|m| {
                m.added_domains.push(AddedDomain {
                    domain: "Chaos".to_string(),
                    condition: None,
                })
            }),
        ),
        (
            "added_domains.condition",
            Box::new(|m| {
                m.added_domains.push(AddedDomain {
                    domain: "Chaos".to_string(),
                    condition: Some(Predicate::HasSpellbook),
                })
            }),
        ),
        ("prohibited_cost", Box::new(|m| m.prohibited_cost = Some(1))),
        (
            "do_not_add",
            Box::new(|m| m.do_not_add.push("SKILLPOINTS".to_string())),
        ),
        (
            "spell_variants",
            Box::new(|m| m.spell_variants.push("Mass".to_string())),
        ),
        (
            "language_bonus",
            Box::new(|m| m.language_bonus.push("Sylvan".to_string())),
        ),
        (
            "class_magic.default",
            Box::new(|m| m.class_magic = Some(ClassMagic::default())),
        ),
        (
            "class_magic.save_dc_ability",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    save_dc_ability: Some("CHA".to_string()),
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.prepared_entire_list",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    prepared_entire_list: true,
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.knows_entire_list",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    knows_entire_list: true,
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.turning_turn",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    turning_mode: Some(TurningModeRule::Turn),
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.turning_rebuke",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    turning_mode: Some(TurningModeRule::Rebuke),
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.psionic",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    psionic: Some(PsionicClass {
                        ability: "WIS".to_string(),
                        repertoire_mode: PsionicRepertoireMode::Mantle,
                        ..PsionicClass::default()
                    }),
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.invocations",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    invocations: Some(InvocationClass {
                        max_grade_by_level: BTreeMap::from([(
                            "16".to_string(),
                            InvocationGrade::Dark,
                        )]),
                        ..InvocationClass::default()
                    }),
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.pact_binding",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    pact_binding: Some(PactBindingClass {
                        max_vestige_level_by_level: BTreeMap::from([("1".to_string(), 1)]),
                        ..PactBindingClass::default()
                    }),
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.shadow_magic",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    shadow_magic: Some(ShadowMagicClass {
                        ability: "CHA".to_string(),
                        ..ShadowMagicClass::default()
                    }),
                    ..ClassMagic::default()
                });
            }),
        ),
        (
            "class_magic.truenaming",
            Box::new(|m| {
                m.class_magic = Some(ClassMagic {
                    truenaming: Some(TruenamingClass {
                        law_of_resistance: true,
                        ..TruenamingClass::default()
                    }),
                    ..ClassMagic::default()
                });
            }),
        ),
    ];

    for (label, mutate) in mutations {
        let mut e = base.clone();
        mutate(&mut e.metadata);
        let fp = fp_single_entity(&e);
        assert_ne!(
            fp, base_fp,
            "mutating EntityMetadata::{label} must change fingerprint"
        );
        assert!(
            seen.insert(fp),
            "EntityMetadata::{label} collided with another mutation"
        );
    }

    // All 7 FeatureResolution variants must produce distinct fingerprints.
    let resolutions = [
        FeatureResolution::KnightChallenge {
            mode: ChallengeMode::Fighting,
        },
        FeatureResolution::KnightChallenge {
            mode: ChallengeMode::Mettle,
        },
        FeatureResolution::KnightChallenge {
            mode: ChallengeMode::Daunting,
        },
        FeatureResolution::BreathWeapon,
        FeatureResolution::QuickCast,
        FeatureResolution::Vitality {
            energy: VitalityEnergy::Healing,
            self_only: false,
            touch: true,
            radius_feet: None,
            dice_sides: None,
            save: SaveKind::None,
            points: true,
            cap_half: false,
        },
        FeatureResolution::Vitality {
            energy: VitalityEnergy::Negative,
            self_only: false,
            touch: true,
            radius_feet: None,
            dice_sides: None,
            save: SaveKind::Will,
            points: true,
            cap_half: true,
        },
        FeatureResolution::FearAura { radius_feet: 30 },
        FeatureResolution::FearAura { radius_feet: 60 },
        FeatureResolution::SurpriseFeint,
        FeatureResolution::Rage,
    ];
    let mut res_seen = BTreeSet::new();
    for res in resolutions {
        let mut e = base.clone();
        let mut cm = ClassMagic::default();
        cm.feature_values.push(FeatureFormula {
            classification: None,
            at_level: 1,
            name: "Feature".to_string(),
            values: BTreeMap::new(),
            daily_uses: None,
            resolution: Some(res),
        });
        e.metadata.class_magic = Some(cm);
        assert!(res_seen.insert(fp_single_entity(&e)));
    }
}

#[test]
fn sensitivity_effect_phase_all_variants() {
    let phases = [
        EffectPhase::Base,
        EffectPhase::Race,
        EffectPhase::Class,
        EffectPhase::Template,
        EffectPhase::Feat,
        EffectPhase::Ability,
        EffectPhase::Equipment,
        EffectPhase::Faith,
        EffectPhase::Global,
        EffectPhase::Final,
    ];
    let mut seen = BTreeSet::new();
    for phase in phases {
        let mut e = base_entity("PhaseProbe");
        e.effects.push(Effect {
            phase,
            condition: None,
            action: EffectAction::GrantTag {
                tag: "X".to_string(),
            },
            source: Provenance::new("test.lst", "phase"),
        });
        assert!(seen.insert(fp_single_entity(&e)));
    }
    assert_eq!(seen.len(), phases.len());
}

#[test]
fn sensitivity_effect_action_all_variants_and_modifier_ops() {
    let prov = Provenance::new("test.lst", "reason");
    let ops = [
        ModifierOperation::Add,
        ModifierOperation::Set,
        ModifierOperation::Replace,
        ModifierOperation::Min,
        ModifierOperation::Max,
        ModifierOperation::Multiply,
    ];
    let mut actions: Vec<EffectAction> = ops
        .into_iter()
        .map(|operation| EffectAction::Modify {
            modifier: Modifier {
                target: "STAT.STR".to_string(),
                operation,
                value: Rational::from(2),
                bonus_type: Some("Enhancement".to_string()),
                stack_key: None,
                condition: None,
                source: prov.clone(),
            },
        })
        .collect();

    actions.extend([
        EffectAction::Modify {
            modifier: Modifier {
                target: "STAT.STR".to_string(),
                operation: ModifierOperation::Add,
                value: Rational::new(3, 2).unwrap(),
                bonus_type: Some("Enhancement".to_string()),
                stack_key: None,
                condition: None,
                source: prov.clone(),
            },
        },
        EffectAction::Modify {
            modifier: Modifier {
                target: "STAT.STR".to_string(),
                operation: ModifierOperation::Add,
                value: Rational::from(2),
                bonus_type: None,
                stack_key: Some("k1".to_string()),
                condition: Some(Predicate::HasSpellbook),
                source: prov.clone().with_line(7),
            },
        },
        EffectAction::ModifyFormula {
            target: "COMBAT.AC".to_string(),
            expression: "TL/2".to_string(),
            bonus_type: Some("Dodge".to_string()),
            stack_key: None,
            condition: None,
            source: prov.clone(),
        },
        EffectAction::ModifyVariable {
            names: vec!["SneakAttack".to_string()],
            expression: "1".to_string(),
            bonus_type: None,
            stack_key: None,
            condition: None,
            source: prov.clone(),
        },
        EffectAction::Grant {
            entity: EntityId::from_pcgen("35e", "rsrd", "FEAT", "Alertness"),
            ignore_prerequisites: false,
        },
        EffectAction::Grant {
            entity: EntityId::from_pcgen("35e", "rsrd", "FEAT", "Alertness"),
            ignore_prerequisites: true,
        },
        EffectAction::GrantByType {
            category: "Feat".to_string(),
            type_tag: "Fighter".to_string(),
        },
        EffectAction::GrantTag {
            tag: "Darkvision".to_string(),
        },
        EffectAction::Choose {
            spec: "WEAPONPROFICIENCY|1".to_string(),
        },
        EffectAction::GrantSpecialAbility {
            name: "Sneak Attack".to_string(),
        },
        EffectAction::DeclareVariable {
            name: "SneakAttack".to_string(),
            initial: Rational::ZERO,
        },
        EffectAction::DefineVariable {
            name: "SneakAttack".to_string(),
            expression: "0".to_string(),
        },
        EffectAction::SetVariable {
            name: "SneakAttack".to_string(),
            value: Rational::ZERO,
        },
    ]);

    let mut seen = BTreeSet::new();
    for action in actions {
        let mut e = base_entity("ActionProbe");
        e.effects.push(Effect {
            phase: EffectPhase::Class,
            condition: None,
            action,
            source: prov.clone(),
        });
        assert!(seen.insert(fp_single_entity(&e)));
    }
}

#[test]
fn sensitivity_predicate_all_variants_in_condition_and_requirement() {
    let predicates = vec![
        Predicate::Always,
        Predicate::Unsupported {
            raw: "PREFOO:1".to_string(),
        },
        Predicate::ActiveState {
            states: vec!["Rage".to_string()],
        },
        Predicate::All(vec![Predicate::Always]),
        Predicate::Any(vec![Predicate::Always]),
        Predicate::Not(Box::new(Predicate::Always)),
        Predicate::Stat {
            stat: "STR".to_string(),
            min: Some(13),
            max: None,
        },
        Predicate::HasEntity {
            entity: EntityId::from_pcgen("35e", "rsrd", "FEAT", "Power Attack"),
        },
        Predicate::Variable {
            name: "Rage".to_string(),
            min: Some(1),
            max: None,
        },
        Predicate::SkillRanks {
            specs: vec![SkillRequirement {
                name: "Spot".to_string(),
                is_type: false,
                min_ranks: 5,
            }],
            min_count: 1,
        },
        Predicate::SkillRanks {
            specs: vec![SkillRequirement {
                name: "Spot".to_string(),
                is_type: true,
                min_ranks: 5,
            }],
            min_count: 1,
        },
        Predicate::HighestClassBab { min: 4 },
        Predicate::SkillTotal {
            specs: vec![SkillSpec {
                name: "Spot".to_string(),
                is_type: false,
            }],
            total: 10,
        },
        Predicate::ClassSkill {
            specs: vec![SkillSpec {
                name: "Spot".to_string(),
                is_type: false,
            }],
            min_count: 1,
        },
        Predicate::Alignment {
            allowed: vec!["LG".to_string()],
        },
        Predicate::DeityAlignment {
            allowed: vec!["LG".to_string()],
        },
        Predicate::CharacterLevel {
            min: Some(5),
            max: None,
        },
        Predicate::CharacterClassLevel {
            min: Some(5),
            max: None,
        },
        Predicate::TotalBab { min: 5 },
        Predicate::BaseSave {
            save: "Will".to_string(),
            min: 2,
        },
        Predicate::Check {
            base: true,
            specs: vec![SaveSpec {
                save: "Will".to_string(),
                min: 2,
            }],
            min_count: 1,
        },
        Predicate::Check {
            base: false,
            specs: vec![SaveSpec {
                save: "Will".to_string(),
                min: 2,
            }],
            min_count: 1,
        },
        Predicate::HasTag {
            tag: "Undead".to_string(),
        },
        Predicate::SizeAtLeast {
            size: "L".to_string(),
        },
        Predicate::SizeAtMost {
            size: "L".to_string(),
        },
        Predicate::Item {
            specs: vec![ItemSpec::Name("Longsword".to_string())],
            min_count: 1,
        },
        Predicate::Item {
            specs: vec![ItemSpec::Types(vec!["Weapon".to_string()])],
            min_count: 1,
        },
        Predicate::Item {
            specs: vec![ItemSpec::BaseItem("Longsword".to_string())],
            min_count: 1,
        },
        Predicate::Item {
            specs: vec![ItemSpec::WieldCategory("OneHanded".to_string())],
            min_count: 1,
        },
        Predicate::ReachAtLeast { feet: 10 },
        Predicate::ReachAtMost { feet: 10 },
        Predicate::LegsAtLeast { count: 4 },
        Predicate::LegsAtMost { count: 4 },
        Predicate::RuleEnabled {
            rule: "SYS_WTALLOW".to_string(),
        },
        Predicate::AtLeast {
            n: 1,
            items: vec![Predicate::Always],
        },
        Predicate::RaceType {
            type_tag: "Humanoid".to_string(),
        },
        Predicate::SpellResistance {
            min: Some(10),
            max: None,
        },
        Predicate::Vision {
            specs: vec![VisionSpec {
                kind: "Darkvision".to_string(),
                min_distance: Some(60),
            }],
            min_count: 1,
        },
        Predicate::Gender {
            prefix: "Female".to_string(),
        },
        Predicate::Region {
            prefix: "Varisia".to_string(),
        },
        Predicate::ClassRequirement {
            specs: vec![ClassSpec::Class {
                class_id: "Wizard".to_string(),
                min_level: 3,
            }],
            min_count: 1,
        },
        Predicate::ClassRequirement {
            specs: vec![ClassSpec::Type {
                type_tag: "Prestige".to_string(),
                min_level: 3,
            }],
            min_count: 1,
        },
        Predicate::ClassRequirement {
            specs: vec![ClassSpec::Spellcaster {
                kind: Some("Arcane".to_string()),
                min_level: 3,
            }],
            min_count: 1,
        },
        Predicate::ClassRequirement {
            specs: vec![ClassSpec::Any { min_level: 3 }],
            min_count: 1,
        },
        Predicate::AbilityRequirement {
            category: "Feat".to_string(),
            wanted: vec![AbilityRef::Name("Power Attack".to_string())],
            excluded: vec!["Weapon Finesse".to_string()],
            min_count: 1,
        },
        Predicate::AbilityRequirement {
            category: "Feat".to_string(),
            wanted: vec![AbilityRef::Type("Metamagic".to_string())],
            excluded: vec![],
            min_count: 1,
        },
        Predicate::RaceMatches {
            specs: vec![RaceSpec::Name("Elf".to_string())],
            min_count: 1,
        },
        Predicate::RaceMatches {
            specs: vec![RaceSpec::Pattern("Elf%".to_string())],
            min_count: 1,
        },
        Predicate::RaceMatches {
            specs: vec![RaceSpec::TypeTag("Dire".to_string())],
            min_count: 1,
        },
        Predicate::RaceMatches {
            specs: vec![RaceSpec::CreatureType("Giant".to_string())],
            min_count: 1,
        },
        Predicate::RaceMatches {
            specs: vec![RaceSpec::Subtype("Incorporeal".to_string())],
            min_count: 1,
        },
        Predicate::AgeCategory {
            category: "Middle Age".to_string(),
        },
        Predicate::SpellcastingLevel {
            level: 3,
            scope: "arcane".to_string(),
        },
        Predicate::SpellType {
            specs: vec![SpellTypeSpec {
                spell_type: Some("Arcane".to_string()),
                min_level: 3,
            }],
            count: 1,
        },
        Predicate::HasSpellbook,
        Predicate::SpellDescriptor {
            specs: vec![SpellDescriptorSpec {
                descriptor: "Fire".to_string(),
                min_level: 2,
            }],
            count: 1,
        },
        Predicate::SpellSchoolSub {
            specs: vec![SpellSchoolSubSpec {
                subschool: "Summoning".to_string(),
                min_level: 2,
            }],
            count: 1,
        },
        Predicate::HasSpellType {
            spell_type: "Arcane".to_string(),
        },
        Predicate::CastingTypeIs { prepared: true },
        Predicate::CastingTypeIs { prepared: false },
        Predicate::TemplateCount {
            names: BTreeSet::from(["Lich".to_string()]),
            min_count: 1,
        },
        Predicate::HandsAtLeast { count: 2 },
        Predicate::HandsAtMost { count: 2 },
        Predicate::MovementAtLeast {
            mode: "fly".to_string(),
            feet: 30,
        },
        Predicate::MovementCount {
            min_count: 1,
            specs: vec![MovementSpec {
                mode: "fly".to_string(),
                feet: 30,
            }],
        },
        Predicate::Equipped {
            slot: "primary".to_string(),
            values: vec!["sword".to_string()],
            specs: vec![ItemSpec::Name("Longsword".to_string())],
            min_count: 1,
        },
        Predicate::WeaponProf {
            names: vec!["Longsword".to_string()],
        },
        Predicate::Wield {
            categories: vec!["TwoHanded".to_string()],
        },
        Predicate::Domain {
            names: vec!["War".to_string()],
        },
        Predicate::Deity {
            names: BTreeSet::from(["Heironeous".to_string()]),
            min_count: 1,
        },
        Predicate::HitDice {
            min: Some(5),
            max: None,
        },
        Predicate::VariableCompare {
            left: "A".to_string(),
            right: "B".to_string(),
            greater: true,
            strict: false,
        },
        Predicate::VariableCompare {
            left: "A".to_string(),
            right: "B".to_string(),
            greater: true,
            strict: true,
        },
        Predicate::VariableEquals {
            left: "A".to_string(),
            right: "B".to_string(),
            equals: true,
        },
        Predicate::VariableEquals {
            left: "A".to_string(),
            right: "B".to_string(),
            equals: false,
        },
        Predicate::ArmorType {
            types: vec!["Heavy".to_string()],
        },
        Predicate::ArmorProf {
            categories: vec!["Heavy".to_string()],
        },
        Predicate::ShieldProf {
            categories: vec!["Tower".to_string()],
        },
        Predicate::KnownSpell {
            names: vec!["Fireball".to_string()],
        },
        Predicate::SpellSchoolLevel {
            entries: vec![("Evocation".to_string(), 3)],
        },
        Predicate::SpellSchool {
            specs: vec![SpellSchoolSpec {
                school: "Evocation".to_string(),
                min_level: 3,
            }],
            count: 1,
        },
        Predicate::DamageReduction {
            specs: vec![DamageReductionSpec {
                kind: "Magic".to_string(),
                min: 5,
            }],
            min_count: 1,
        },
        Predicate::Fact {
            location: "abilities".to_string(),
            specs: vec![FactSpec {
                name: "SpellType".to_string(),
                value: "Arcane".to_string(),
            }],
            min_count: 1,
        },
        Predicate::SpecialAbility {
            prefixes: vec!["Sneak Attack".to_string()],
            min_count: 1,
        },
        Predicate::CharacterType {
            types: vec!["PC".to_string()],
            min_count: 1,
        },
        Predicate::Campaign {
            specs: vec![CampaignSpec::Key("RSRD".to_string())],
            min_count: 1,
        },
        Predicate::Campaign {
            specs: vec![CampaignSpec::BookType("Core".to_string())],
            min_count: 1,
        },
        Predicate::Campaign {
            specs: vec![CampaignSpec::Includes("RSRD".to_string())],
            min_count: 1,
        },
        Predicate::Campaign {
            specs: vec![CampaignSpec::IncludesBookType("Core".to_string())],
            min_count: 1,
        },
        Predicate::Subclass {
            names: vec!["Evoker".to_string()],
        },
        Predicate::Language {
            names: vec!["Draconic".to_string()],
        },
    ];

    let mut base_effect_entity = base_entity("CondProbe");
    base_effect_entity.effects.push(sample_effect("X"));
    let mut cond_seen = BTreeSet::from([fp_single_entity(&base_effect_entity)]);
    let mut req_seen = BTreeSet::from([fp_single_entity(&base_entity("ReqProbe"))]);

    for pred in predicates {
        let mut e_cond = base_effect_entity.clone();
        e_cond.effects[0].condition = Some(pred.clone());
        assert!(cond_seen.insert(fp_single_entity(&e_cond)));

        let mut e_req = base_entity("ReqProbe");
        e_req.requirements.push(pred);
        assert!(req_seen.insert(fp_single_entity(&e_req)));
    }
}

#[test]
fn sensitivity_entity_category_all_variants() {
    let categories = [
        EntityCategory::Race,
        EntityCategory::Class,
        EntityCategory::ClassLevel,
        EntityCategory::Skill,
        EntityCategory::Spell,
        EntityCategory::Equipment,
        EntityCategory::EquipmentModifier,
        EntityCategory::Ability,
        EntityCategory::AbilityCategory,
        EntityCategory::Feat,
        EntityCategory::Template,
        EntityCategory::Deity,
        EntityCategory::Domain,
        EntityCategory::CompanionMod,
        EntityCategory::Kit,
        EntityCategory::Language,
        EntityCategory::Alignment,
        EntityCategory::Size,
        EntityCategory::Stat,
        EntityCategory::Save,
        EntityCategory::WeaponProf,
        EntityCategory::ArmorProf,
        EntityCategory::ShieldProf,
        EntityCategory::DataControl,
        EntityCategory::GlobalModifier,
        EntityCategory::Dynamic,
        EntityCategory::DataTable,
        EntityCategory::BioSet,
        EntityCategory::Other("RACE".to_string()),
    ];
    let mut seen = BTreeSet::new();
    for category in categories {
        let mut e = base_entity("CatProbe");
        e.category = category;
        assert!(seen.insert(fp_single_entity(&e)));
    }
    assert_eq!(seen.len(), 29);
}

#[test]
fn sensitivity_entity_semantic_fields_and_reporting_exclusions() {
    let base = base_entity("SemProbe");
    let base_fp = fp_single_entity(&base);

    // Reporting metadata changes MUST NOT invalidate the fingerprint.
    let mut reporting_changed = base.clone();
    reporting_changed
        .legacy_tags
        .push("DESC:ignored".to_string());
    reporting_changed
        .unsupported_tags
        .push("FOO:ignored".to_string());
    reporting_changed.source = "/some/other/machine/path.lst".to_string();
    assert_eq!(fp_single_entity(&reporting_changed), base_fp);

    // Runtime semantic fields MUST invalidate the fingerprint.
    let mut with_type_tag = base.clone();
    with_type_tag.type_tags.push("Metamagic".to_string());
    assert_ne!(fp_single_entity(&with_type_tag), base_fp);

    let mut with_ability_cat = base.clone();
    with_ability_cat.ability_category = Some("Feat".to_string());
    assert_ne!(fp_single_entity(&with_ability_cat), base_fp);

    let mut with_fact = base.clone();
    with_fact
        .facts
        .insert("SpellType".to_string(), "Arcane".to_string());
    assert_ne!(fp_single_entity(&with_fact), base_fp);
}

#[test]
fn sensitivity_variant_and_class_grants_and_companion_mod() {
    // VariantDefinition: summary is excluded; semantic fields & full Effect fields are included.
    let mut base_var = VariantDefinition::new("v1", "Variant One");
    base_var.effects.push(sample_effect("A"));
    let fp_var = |v: &VariantDefinition| {
        let mut variants = BTreeMap::new();
        variants.insert("v1".to_string(), v.clone());
        rules_fingerprint(&RuleFingerprintInput {
            game_mode: "35e",
            sources: &[],
            entities: &[],
            progressions: &BTreeMap::new(),
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "",
        })
    };
    let base_vfp = fp_var(&base_var);

    let mut summary_changed = base_var.clone();
    summary_changed.summary = "Different flavor text".to_string();
    assert_eq!(fp_var(&summary_changed), base_vfp);

    let mut phase_changed = base_var.clone();
    phase_changed.effects[0].phase = EffectPhase::Feat;
    assert_ne!(fp_var(&phase_changed), base_vfp);

    let mut cond_changed = base_var.clone();
    cond_changed.effects[0].condition = Some(Predicate::HasSpellbook);
    assert_ne!(fp_var(&cond_changed), base_vfp);

    let mut action_changed = base_var.clone();
    action_changed.effects[0].action = EffectAction::GrantTag {
        tag: "B".to_string(),
    };
    assert_ne!(fp_var(&action_changed), base_vfp);

    let mut hd_changed = base_var.clone();
    hd_changed.override_hit_die = Some(6);
    assert_ne!(fp_var(&hd_changed), base_vfp);

    let mut atk_seen = BTreeSet::from([base_vfp.clone()]);
    for atk in [
        AttackProgression::Full,
        AttackProgression::ThreeQuarter,
        AttackProgression::Half,
        AttackProgression::Custom,
        AttackProgression::None,
    ] {
        let mut v = base_var.clone();
        v.override_attack = Some(atk);
        assert!(atk_seen.insert(fp_var(&v)));
    }

    // ClassGrant: `unless_category: None` vs `Some("ACF")` must differ!
    let fp_grant = |g: ClassGrant| {
        let mut class = ClassDefinition::new("wizard", "Wizard");
        class.level_abilities.insert(1, vec![g]);
        let mut classes = BTreeMap::new();
        classes.insert("Wizard".to_string(), class);
        rules_fingerprint(&RuleFingerprintInput {
            game_mode: "35e",
            sources: &[],
            entities: &[],
            progressions: &BTreeMap::new(),
            classes: &classes,
            variants: &BTreeMap::new(),
            typed_digest: "",
        })
    };
    let g_none = ClassGrant {
        pool: Some("Wizard Class Feature".to_string()),
        feature: "Familiar".to_string(),
        mode: GrantMode::Automatic,
        unless_replaced: vec!["WizardFamiliar".to_string()],
        unless_category: None,
        guards: vec![],
    };
    let mut g_acf = g_none.clone();
    g_acf.unless_category = Some("ACF".to_string());
    let mut g_sel = g_none.clone();
    g_sel.mode = GrantMode::Selectable;
    assert_ne!(fp_grant(g_none.clone()), fp_grant(g_acf));
    assert_ne!(fp_grant(g_none), fp_grant(g_sel));

    // ClassDefinition::bonus_feat_tracks exhaustive field + order + boundary sensitivity.
    let fp_tracks = |tracks: Vec<BonusFeatTrack>| {
        let mut class = ClassDefinition::new("scout", "Scout");
        class.bonus_feat_tracks = tracks;
        let mut classes = BTreeMap::new();
        classes.insert("Scout".to_string(), class);
        rules_fingerprint(&RuleFingerprintInput {
            game_mode: "35e",
            sources: &[],
            entities: &[],
            progressions: &BTreeMap::new(),
            classes: &classes,
            variants: &BTreeMap::new(),
            typed_digest: "",
        })
    };
    let base_track = BonusFeatTrack {
        id: "scout_bonus".to_string(),
        name: "Scout Bonus Feat".to_string(),
        levels: vec![4, 8, 12, 16, 20],
        allowed_types: vec!["Scout".to_string()],
        allowed_feats: vec!["Dodge".to_string(), "Mobility".to_string()],
    };
    let empty_tracks_fp = fp_tracks(vec![]);
    let base_track_fp = fp_tracks(vec![base_track.clone()]);
    assert_ne!(empty_tracks_fp, base_track_fp);

    let mut seen = BTreeSet::from([empty_tracks_fp, base_track_fp.clone()]);
    let track_mutations: Vec<NamedMutator<BonusFeatTrack>> = vec![
        ("id", Box::new(|t| t.id = "scout_alt".to_string())),
        (
            "name",
            Box::new(|t| t.name = "Skirmisher Bonus".to_string()),
        ),
        (
            "levels_changed",
            Box::new(|t| t.levels = vec![4, 8, 12, 16, 19]),
        ),
        (
            "levels_reordered",
            Box::new(|t| t.levels = vec![8, 4, 12, 16, 20]),
        ),
        (
            "allowed_types",
            Box::new(|t| t.allowed_types.push("Fighter".to_string())),
        ),
        (
            "allowed_feats",
            Box::new(|t| t.allowed_feats.push("Spring Attack".to_string())),
        ),
    ];
    for (label, mutate) in track_mutations {
        let mut mutated = base_track.clone();
        mutate(&mut mutated);
        let fp = fp_tracks(vec![mutated]);
        assert_ne!(
            fp, base_track_fp,
            "BonusFeatTrack mutation `{label}` must change fingerprint"
        );
        assert!(
            seen.insert(fp),
            "BonusFeatTrack mutation `{label}` collided with another digest"
        );
    }
    // Track order sensitivity
    let second_track = BonusFeatTrack {
        id: "scout_extra".to_string(),
        name: "Extra".to_string(),
        levels: vec![6],
        allowed_types: vec![],
        allowed_feats: vec!["Track".to_string()],
    };
    assert_ne!(
        fp_tracks(vec![base_track.clone(), second_track.clone()]),
        fp_tracks(vec![second_track, base_track])
    );
    // Boundary separation between `allowed_types` and `allowed_feats`
    assert_ne!(
        fp_tracks(vec![BonusFeatTrack {
            id: "t".to_string(),
            name: String::new(),
            levels: vec![1],
            allowed_types: vec!["X".to_string()],
            allowed_feats: vec![],
        }]),
        fp_tracks(vec![BonusFeatTrack {
            id: "t".to_string(),
            name: String::new(),
            levels: vec![1],
            allowed_types: vec![],
            allowed_feats: vec!["X".to_string()],
        }])
    );

    // CompanionModDefinition sensitivity.
    let base_comp = sample_companion_mod();
    let base_cfp = companion_mod_fingerprint(&base_comp);
    let mut c_hd = base_comp.clone();
    c_hd.hit_dice_bonus += 1;
    assert_ne!(companion_mod_fingerprint(&c_hd), base_cfp);
    let mut c_bonus = base_comp.clone();
    c_bonus.bonuses[0].formula = "4".to_string();
    assert_ne!(companion_mod_fingerprint(&c_bonus), base_cfp);
    let mut c_trait = base_comp.clone();
    c_trait.traits.legs = Some(4);
    assert_ne!(companion_mod_fingerprint(&c_trait), base_cfp);
}

#[test]
fn sensitivity_class_progression_all_fields() {
    let base = ClassProgression::default();
    let fp_prog = |p: &ClassProgression| {
        let mut progs = BTreeMap::new();
        progs.insert("Fighter".to_string(), p.clone());
        rules_fingerprint(&RuleFingerprintInput {
            game_mode: "35e",
            sources: &[],
            entities: &[],
            progressions: &progs,
            classes: &BTreeMap::new(),
            variants: &BTreeMap::new(),
            typed_digest: "",
        })
    };
    let base_fp = fp_prog(&base);

    let mutations: Vec<NamedMutator<ClassProgression>> = vec![
        (
            "base_attack_bonus",
            Box::new(|p| p.base_attack_bonus = vec![1]),
        ),
        ("fortitude", Box::new(|p| p.fortitude = vec![2])),
        ("reflex", Box::new(|p| p.reflex = vec![0])),
        ("will", Box::new(|p| p.will = vec![2])),
        (
            "skill_points_per_level",
            Box::new(|p| p.skill_points_per_level = 4),
        ),
        (
            "first_level_skill_points",
            Box::new(|p| p.first_level_skill_points = 16),
        ),
        ("hit_die", Box::new(|p| p.hit_die = "d10".to_string())),
        ("skill_multiplier", Box::new(|p| p.skill_multiplier = 4)),
        ("levels_per_feat", Box::new(|p| p.levels_per_feat = 3)),
        (
            "add_levels",
            Box::new(|p| {
                p.add_levels.insert("Caster".to_string(), 1);
            }),
        ),
        (
            "excluded_class",
            Box::new(|p| p.excluded_class = Some("Ex-Paladin".to_string())),
        ),
        (
            "exchange_level.donating_class",
            Box::new(|p| {
                p.exchange_level = Some(ExchangeLevel {
                    donating_class: "Paladin".to_string(),
                    minimum_level: 11,
                    maximum_levels: 10,
                    floor_level: 1,
                })
            }),
        ),
        (
            "exchange_level.minimum_level",
            Box::new(|p| {
                p.exchange_level = Some(ExchangeLevel {
                    donating_class: "Paladin".to_string(),
                    minimum_level: 12,
                    maximum_levels: 10,
                    floor_level: 1,
                })
            }),
        ),
        (
            "exchange_level.maximum_levels",
            Box::new(|p| {
                p.exchange_level = Some(ExchangeLevel {
                    donating_class: "Paladin".to_string(),
                    minimum_level: 11,
                    maximum_levels: 9,
                    floor_level: 1,
                })
            }),
        ),
        (
            "exchange_level.floor_level",
            Box::new(|p| {
                p.exchange_level = Some(ExchangeLevel {
                    donating_class: "Paladin".to_string(),
                    minimum_level: 11,
                    maximum_levels: 10,
                    floor_level: 2,
                })
            }),
        ),
        (
            "class_skills",
            Box::new(|p| p.class_skills.push("Climb".to_string())),
        ),
    ];

    let mut seen = BTreeSet::from([base_fp.clone()]);
    for (label, mutate) in mutations {
        let mut p = base.clone();
        mutate(&mut p);
        let fp = fp_prog(&p);
        assert_ne!(
            fp, base_fp,
            "mutating ClassProgression::{label} must change fingerprint"
        );
        assert!(seen.insert(fp), "ClassProgression::{label} collided");
    }
}

// ---------------------------------------------------------------------------
// 3. Order independence (unordered) & order sensitivity (ordered)
// ---------------------------------------------------------------------------

#[test]
fn order_independence_for_unordered_collections_and_duplicate_entity_ids() {
    // Two entities with the EXACT same (id, category, name) but different effects.
    let mut dup_a = base_entity("Shared");
    dup_a.effects.push(sample_effect("First"));
    let mut dup_b = base_entity("Shared");
    dup_b.effects.push(sample_effect("Second"));

    let mut e1 = base_entity("Alpha");
    e1.facts.insert("A".to_string(), "1".to_string());
    e1.facts.insert("B".to_string(), "2".to_string());
    e1.metadata
        .changed_proficiencies
        .insert("X".to_string(), "Y".to_string());
    e1.metadata
        .changed_proficiencies
        .insert("P".to_string(), "Q".to_string());
    e1.requirements.push(Predicate::TemplateCount {
        names: ["Vampire", "Lich"]
            .into_iter()
            .map(str::to_string)
            .collect(),
        min_count: 1,
    });

    let mut e1_rev = base_entity("Alpha");
    e1_rev.facts.insert("B".to_string(), "2".to_string());
    e1_rev.facts.insert("A".to_string(), "1".to_string());
    e1_rev
        .metadata
        .changed_proficiencies
        .insert("P".to_string(), "Q".to_string());
    e1_rev
        .metadata
        .changed_proficiencies
        .insert("X".to_string(), "Y".to_string());
    e1_rev.requirements.push(Predicate::TemplateCount {
        names: ["Lich", "Vampire"]
            .into_iter()
            .map(str::to_string)
            .collect(),
        min_count: 1,
    });

    let fp1 = rules_fingerprint(&RuleFingerprintInput {
        game_mode: "35e",
        sources: &["a.pcc".to_string(), "b.pcc".to_string()],
        entities: &[e1, dup_a.clone(), dup_b.clone()],
        progressions: &BTreeMap::new(),
        classes: &BTreeMap::new(),
        variants: &BTreeMap::new(),
        typed_digest: "t",
    });
    let fp2 = rules_fingerprint(&RuleFingerprintInput {
        game_mode: "35e",
        sources: &["b.pcc".to_string(), "a.pcc".to_string()],
        entities: &[dup_b, e1_rev, dup_a],
        progressions: &BTreeMap::new(),
        classes: &BTreeMap::new(),
        variants: &BTreeMap::new(),
        typed_digest: "t",
    });
    assert_eq!(fp1, fp2);
}

#[test]
fn order_sensitivity_for_ordered_sequences() {
    // 1. Entity effects order
    let mut e1 = base_entity("OrderProbe");
    e1.effects = vec![sample_effect("A"), sample_effect("B")];
    let mut e2 = base_entity("OrderProbe");
    e2.effects = vec![sample_effect("B"), sample_effect("A")];
    assert_ne!(fp_single_entity(&e1), fp_single_entity(&e2));

    // 2. Entity requirements order
    let mut r1 = base_entity("ReqOrder");
    r1.requirements = vec![
        Predicate::HasTag {
            tag: "A".to_string(),
        },
        Predicate::HasTag {
            tag: "B".to_string(),
        },
    ];
    let mut r2 = base_entity("ReqOrder");
    r2.requirements = vec![
        Predicate::HasTag {
            tag: "B".to_string(),
        },
        Predicate::HasTag {
            tag: "A".to_string(),
        },
    ];
    assert_ne!(fp_single_entity(&r1), fp_single_entity(&r2));

    // 3. Progression BAB level table order
    let fp_prog = |bab: Vec<i32>| {
        let mut progs = BTreeMap::new();
        progs.insert(
            "Fighter".to_string(),
            ClassProgression {
                base_attack_bonus: bab,
                ..ClassProgression::default()
            },
        );
        rules_fingerprint(&RuleFingerprintInput {
            game_mode: "35e",
            sources: &[],
            entities: &[],
            progressions: &progs,
            classes: &BTreeMap::new(),
            variants: &BTreeMap::new(),
            typed_digest: "",
        })
    };
    assert_ne!(fp_prog(vec![1, 2]), fp_prog(vec![2, 1]));

    // 4. Traits unarmed_damage order
    let mut t1 = base_entity("UnarmedOrder");
    t1.traits.unarmed_damage = vec!["1d4".to_string(), "1d6".to_string()];
    let mut t2 = base_entity("UnarmedOrder");
    t2.traits.unarmed_damage = vec!["1d6".to_string(), "1d4".to_string()];
    assert_ne!(fp_single_entity(&t1), fp_single_entity(&t2));

    // 5. hash_parts / stable_fingerprint order
    assert_ne!(
        stable_fingerprint(["first", "second"]),
        stable_fingerprint(["second", "first"])
    );
}

// ---------------------------------------------------------------------------
// 4. Domain separation & prefix/concatenation collision resistance
// ---------------------------------------------------------------------------

#[test]
fn domain_separation_prevents_prefix_and_boundary_collisions() {
    // String part boundaries
    assert_ne!(
        hash_parts(&["ab".to_string(), "c".to_string()]),
        hash_parts(&["a".to_string(), "bc".to_string()])
    );
    assert_ne!(
        hash_parts(&[String::new(), "a".to_string()]),
        hash_parts(&["a".to_string(), String::new()])
    );
    assert_ne!(
        hash_parts(&["1:a".to_string()]),
        hash_parts(&["1".to_string(), "a".to_string()])
    );

    // EntityId colon boundary separation
    let mut id1 = base_entity("X");
    id1.id = EntityId {
        ruleset: "a:b".to_string(),
        source: "c".to_string(),
        entity_type: "d".to_string(),
        key: "e".to_string(),
    };
    let mut id2 = base_entity("X");
    id2.id = EntityId {
        ruleset: "a".to_string(),
        source: "b:c".to_string(),
        entity_type: "d".to_string(),
        key: "e".to_string(),
    };
    assert_ne!(fp_single_entity(&id1), fp_single_entity(&id2));

    // ClassProgression adjacent Vec boundary & Option vs Vec boundary
    let fp_prog = |p: ClassProgression| {
        let mut progs = BTreeMap::new();
        progs.insert("P".to_string(), p);
        rules_fingerprint(&RuleFingerprintInput {
            game_mode: "35e",
            sources: &[],
            entities: &[],
            progressions: &progs,
            classes: &BTreeMap::new(),
            variants: &BTreeMap::new(),
            typed_digest: "",
        })
    };
    assert_ne!(
        fp_prog(ClassProgression {
            base_attack_bonus: vec![1, 2],
            fortitude: vec![3],
            ..ClassProgression::default()
        }),
        fp_prog(ClassProgression {
            base_attack_bonus: vec![1],
            fortitude: vec![2, 3],
            ..ClassProgression::default()
        })
    );
    assert_ne!(
        fp_prog(ClassProgression {
            excluded_class: Some("Foo".to_string()),
            class_skills: vec![],
            ..ClassProgression::default()
        }),
        fp_prog(ClassProgression {
            excluded_class: None,
            class_skills: vec!["Foo".to_string()],
            ..ClassProgression::default()
        })
    );

    // VariantDefinition adjacent Vec boundary
    let fp_var = |replaces: Vec<&str>, grants: Vec<&str>| {
        let mut v = VariantDefinition::new("v", "V");
        v.replaces = replaces.into_iter().map(str::to_string).collect();
        v.grants = grants.into_iter().map(str::to_string).collect();
        let mut variants = BTreeMap::new();
        variants.insert("v".to_string(), v);
        rules_fingerprint(&RuleFingerprintInput {
            game_mode: "35e",
            sources: &[],
            entities: &[],
            progressions: &BTreeMap::new(),
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "",
        })
    };
    assert_ne!(fp_var(vec!["A"], vec![]), fp_var(vec![], vec!["A"]));

    // Predicate Option<u32> min vs max boundary & VariableCompare string split boundary
    let fp_req = |p: Predicate| {
        let mut e = base_entity("PredBoundary");
        e.requirements.push(p);
        fp_single_entity(&e)
    };
    assert_ne!(
        fp_req(Predicate::CharacterLevel {
            min: Some(5),
            max: None
        }),
        fp_req(Predicate::CharacterLevel {
            min: None,
            max: Some(5)
        })
    );
    assert_ne!(
        fp_req(Predicate::VariableCompare {
            left: "ab".to_string(),
            right: "c".to_string(),
            greater: true,
            strict: false,
        }),
        fp_req(Predicate::VariableCompare {
            left: "a".to_string(),
            right: "bc".to_string(),
            greater: true,
            strict: false,
        })
    );

    // Rational normalization: 2/4 and 1/2 hash identically; 1/2 != 2/1 != -1/2
    let fp_rat = |n: i64, d: i64| {
        let mut e = base_entity("RatProbe");
        e.effects.push(Effect {
            phase: EffectPhase::Base,
            condition: None,
            action: EffectAction::SetVariable {
                name: "x".to_string(),
                value: Rational::new(n, d).unwrap(),
            },
            source: Provenance::new("test.lst", "rat"),
        });
        fp_single_entity(&e)
    };
    assert_eq!(fp_rat(2, 4), fp_rat(1, 2));
    assert_ne!(fp_rat(1, 2), fp_rat(2, 1));
    assert_ne!(fp_rat(1, 2), fp_rat(-1, 2));
}
