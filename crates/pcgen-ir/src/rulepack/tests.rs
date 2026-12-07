//! Unit tests verifying each decomposed predicate family parser, negation,
//! `PREMULT` nesting, and exact `Predicate` AST shapes.

use super::predicate::parse_predicate;
use pcgen_core::{
    AbilityRef, CampaignSpec, ClassSpec, DamageReductionSpec, FactSpec, ItemSpec, MovementSpec,
    Predicate, RaceSpec, SaveSpec, SkillRequirement, SkillSpec, SpellDescriptorSpec,
    SpellSchoolSpec, SpellSchoolSubSpec, SpellTypeSpec, VisionSpec,
};
use std::collections::BTreeSet;

#[test]
fn negation_pretext_and_premult_nesting() {
    assert_eq!(parse_predicate("!"), None);
    assert_eq!(parse_predicate("!   "), None);
    assert_eq!(
        parse_predicate("!PRETYPE:1,Undead"),
        Some(Predicate::Not(Box::new(Predicate::HasTag {
            tag: "Undead".to_string(),
        })))
    );
    assert_eq!(
        parse_predicate("!!PRETYPE:1,Undead"),
        Some(Predicate::Not(Box::new(Predicate::Not(Box::new(
            Predicate::HasTag {
                tag: "Undead".to_string(),
            }
        )))))
    );
    assert_eq!(
        parse_predicate("PRETEXT:Must be approved by GM"),
        Some(Predicate::All(Vec::new()))
    );

    assert_eq!(
        parse_predicate(
            "PREMULT:1,[PREMULT:2,[PRETYPE:1,Enhancement],[!PRERACE:1,Undead]],[PREATT:5]"
        ),
        Some(Predicate::AtLeast {
            n: 1,
            items: vec![
                Predicate::All(vec![
                    Predicate::HasTag {
                        tag: "Enhancement".to_string(),
                    },
                    Predicate::Not(Box::new(Predicate::RaceMatches {
                        specs: vec![RaceSpec::Name("Undead".to_string())],
                        min_count: 1,
                    })),
                ]),
                Predicate::TotalBab { min: 5 },
            ],
        })
    );
    assert_eq!(parse_predicate("PREMULT:1,[PREATT:5"), None);
    assert_eq!(parse_predicate("PREUNKNOWN:1,Foo"), None);
}

#[test]
fn character_family_predicates() {
    assert_eq!(
        parse_predicate("PRESTAT:1,STR=13"),
        Some(Predicate::Stat {
            stat: "STR".to_string(),
            min: Some(13),
            max: None,
        })
    );
    assert_eq!(
        parse_predicate("PREVISION:1,Darkvision=60,Low-Light=ANY"),
        Some(Predicate::Vision {
            specs: vec![
                VisionSpec {
                    kind: "Darkvision".to_string(),
                    min_distance: Some(60),
                },
                VisionSpec {
                    kind: "Low-Light".to_string(),
                    min_distance: None,
                },
            ],
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PREGENDER:F"),
        Some(Predicate::Gender {
            prefix: "F".to_string(),
        })
    );
    assert_eq!(
        parse_predicate("PRECHARACTERTYPE:1,PC,NPC"),
        Some(Predicate::CharacterType {
            types: vec!["PC".to_string(), "NPC".to_string()],
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PRERACE:1,Elf%,TYPE=Humanoid,RACETYPE=Fey,RACESUBTYPE=Aquatic,Human"),
        Some(Predicate::RaceMatches {
            specs: vec![
                RaceSpec::Pattern("Elf%".to_string()),
                RaceSpec::TypeTag("Humanoid".to_string()),
                RaceSpec::CreatureType("Fey".to_string()),
                RaceSpec::Subtype("Aquatic".to_string()),
                RaceSpec::Name("Human".to_string()),
            ],
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PREALIGN:LG,NG,0"),
        Some(Predicate::Alignment {
            allowed: vec!["LG".to_string(), "NG".to_string(), "0".to_string()],
        })
    );
    assert_eq!(
        parse_predicate("PREAGESET:1,Middle Age"),
        Some(Predicate::AgeCategory {
            category: "Middle Age".to_string(),
        })
    );
    assert_eq!(
        parse_predicate("PRERACETYPE:Humanoid"),
        Some(Predicate::RaceType {
            type_tag: "Humanoid".to_string(),
        })
    );
    assert_eq!(
        parse_predicate("PREREGION:Q:Elorii Nations,Dwarven Enclaves"),
        Some(Predicate::Region {
            prefix: "Elorii Nations,Dwarven Enclaves".to_string(),
        })
    );
    assert_eq!(
        parse_predicate("PRETEMPLATE:2,Celestial,Fiendish"),
        Some(Predicate::TemplateCount {
            names: BTreeSet::from(["celestial".to_string(), "fiendish".to_string()]),
            min_count: 2,
        })
    );
}

#[test]
fn size_predicates() {
    // Base size keeps raw text without normalize_size.
    assert_eq!(
        parse_predicate("PREBASESIZEEQ:M"),
        Some(Predicate::All(vec![
            Predicate::SizeAtLeast {
                size: "M".to_string(),
            },
            Predicate::SizeAtMost {
                size: "M".to_string(),
            },
        ]))
    );
    assert_eq!(
        parse_predicate("PREBASESIZELT:Tiny"),
        Some(Predicate::All(vec![
            Predicate::SizeAtMost {
                size: "Tiny".to_string(),
            },
            Predicate::Not(Box::new(Predicate::SizeAtLeast {
                size: "Tiny".to_string(),
            })),
        ]))
    );
    assert_eq!(
        parse_predicate("PREBASESIZELTEQ:Small"),
        Some(Predicate::SizeAtMost {
            size: "Small".to_string(),
        })
    );

    // Current size normalizes size abbreviations to lowercase canonical names.
    assert_eq!(
        parse_predicate("PRESIZEGTEQ:L"),
        Some(Predicate::SizeAtLeast {
            size: "large".to_string(),
        })
    );
    assert_eq!(
        parse_predicate("PRESIZEGT:M"),
        Some(Predicate::All(vec![
            Predicate::SizeAtLeast {
                size: "medium".to_string(),
            },
            Predicate::Not(Box::new(Predicate::SizeAtMost {
                size: "medium".to_string(),
            })),
        ]))
    );
    assert_eq!(
        parse_predicate("PRESIZELTEQ:S"),
        Some(Predicate::SizeAtMost {
            size: "small".to_string(),
        })
    );
    assert_eq!(
        parse_predicate("PRESIZELT:S"),
        Some(Predicate::All(vec![
            Predicate::SizeAtMost {
                size: "small".to_string(),
            },
            Predicate::Not(Box::new(Predicate::SizeAtLeast {
                size: "small".to_string(),
            })),
        ]))
    );
    assert_eq!(
        parse_predicate("PRESIZEEQ:T"),
        Some(Predicate::All(vec![
            Predicate::SizeAtLeast {
                size: "tiny".to_string(),
            },
            Predicate::SizeAtMost {
                size: "tiny".to_string(),
            },
        ]))
    );
}

#[test]
fn legs_hands_and_movement_predicates() {
    // All 7 PRELEGS* operators.
    assert_eq!(
        parse_predicate("PRELEGS:4"),
        Some(Predicate::LegsAtLeast { count: 4 })
    );
    assert_eq!(
        parse_predicate("PRELEGSGTEQ:4"),
        Some(Predicate::LegsAtLeast { count: 4 })
    );
    assert_eq!(
        parse_predicate("PRELEGSLTEQ:2"),
        Some(Predicate::LegsAtMost { count: 2 })
    );
    assert_eq!(
        parse_predicate("PRELEGSGT:2"),
        Some(Predicate::Not(Box::new(Predicate::LegsAtMost { count: 2 })))
    );
    assert_eq!(
        parse_predicate("PRELEGSLT:2"),
        Some(Predicate::Not(Box::new(Predicate::LegsAtLeast {
            count: 2
        })))
    );
    assert_eq!(
        parse_predicate("PRELEGSEQ:2"),
        Some(Predicate::All(vec![
            Predicate::LegsAtLeast { count: 2 },
            Predicate::LegsAtMost { count: 2 },
        ]))
    );
    assert_eq!(
        parse_predicate("PRELEGSNEQ:2"),
        Some(Predicate::Not(Box::new(Predicate::All(vec![
            Predicate::LegsAtLeast { count: 2 },
            Predicate::LegsAtMost { count: 2 },
        ]))))
    );

    // All 4 PREHANDS* operators.
    assert_eq!(
        parse_predicate("PREHANDSLTEQ:2"),
        Some(Predicate::HandsAtMost { count: 2 })
    );
    assert_eq!(
        parse_predicate("PREHANDSGT:2"),
        Some(Predicate::HandsAtLeast { count: 3 })
    );
    assert_eq!(
        parse_predicate("PREHANDSGTEQ:4"),
        Some(Predicate::HandsAtLeast { count: 4 })
    );
    assert_eq!(
        parse_predicate("PREHANDSEQ:2"),
        Some(Predicate::All(vec![
            Predicate::HandsAtLeast { count: 2 },
            Predicate::HandsAtMost { count: 2 },
        ]))
    );

    // PREMOVE single vs multi.
    assert_eq!(
        parse_predicate("PREMOVE:1,Fly=30|TYPE=Natural"),
        Some(Predicate::MovementAtLeast {
            mode: "fly".to_string(),
            feet: 30,
        })
    );
    assert_eq!(
        parse_predicate("PREMOVE:2,Walk=30,Swim=20"),
        Some(Predicate::MovementCount {
            min_count: 2,
            specs: vec![
                MovementSpec {
                    mode: "walk".to_string(),
                    feet: 30,
                },
                MovementSpec {
                    mode: "swim".to_string(),
                    feet: 20,
                },
            ],
        })
    );
}

#[test]
fn class_and_faith_family_predicates() {
    assert_eq!(
        parse_predicate("PRECLASS:1,Fighter=4,SPELLCASTER.Arcane=3,TYPE.Base=2,ANY=1,Bard"),
        Some(Predicate::ClassRequirement {
            specs: vec![
                ClassSpec::Class {
                    class_id: "Fighter".to_string(),
                    min_level: 4,
                },
                ClassSpec::Spellcaster {
                    kind: Some("ARCANE".to_string()),
                    min_level: 3,
                },
                ClassSpec::Type {
                    type_tag: "Base".to_string(),
                    min_level: 2,
                },
                ClassSpec::Any { min_level: 1 },
                ClassSpec::Class {
                    class_id: "Bard".to_string(),
                    min_level: 1,
                },
            ],
            min_count: 1,
        })
    );
    assert_eq!(parse_predicate("PRECLASS:1,Wizard=9th"), None);

    assert_eq!(
        parse_predicate("PRECLASSLEVELMAX:1,Barbarian=1"),
        Some(Predicate::AtLeast {
            n: 1,
            items: vec![Predicate::Not(Box::new(Predicate::ClassRequirement {
                specs: vec![ClassSpec::Class {
                    class_id: "Barbarian".to_string(),
                    min_level: 2,
                }],
                min_count: 1,
            }))],
        })
    );
    assert_eq!(
        parse_predicate("PRESUBCLASS:1,Evoker,Abjurer"),
        Some(Predicate::Subclass {
            names: vec!["Evoker".to_string(), "Abjurer".to_string()],
        })
    );
    assert_eq!(
        parse_predicate("PRELEVEL:MIN=3,MAX=10"),
        Some(Predicate::CharacterLevel {
            min: Some(3),
            max: Some(10),
        })
    );
    assert_eq!(
        parse_predicate("PRELEVEL:5"),
        Some(Predicate::CharacterLevel {
            min: Some(5),
            max: None,
        })
    );
    assert_eq!(
        parse_predicate("PRELEVELMAX:6"),
        Some(Predicate::CharacterClassLevel {
            min: None,
            max: Some(6),
        })
    );
    assert_eq!(
        parse_predicate("PREPCLEVEL:Q:MIN=2,MAX=8"),
        Some(Predicate::CharacterClassLevel {
            min: Some(2),
            max: Some(8),
        })
    );
    assert_eq!(
        parse_predicate("PREHD:MIN=2,MAX=6"),
        Some(Predicate::HitDice {
            min: Some(2),
            max: Some(6),
        })
    );
    assert_eq!(
        parse_predicate("PREDEITY:1,Pelor,Heironeous"),
        Some(Predicate::Deity {
            names: BTreeSet::from(["pelor".to_string(), "heironeous".to_string()]),
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PREDEITYALIGN:LG,NG"),
        Some(Predicate::DeityAlignment {
            allowed: vec!["LG".to_string(), "NG".to_string()],
        })
    );
    assert_eq!(
        parse_predicate("PREDOMAIN:1,Sun,TYPE=Good"),
        Some(Predicate::Domain {
            names: vec!["sun".to_string(), "type.good".to_string()],
        })
    );
}

#[test]
fn ability_and_skill_family_predicates() {
    assert_eq!(
        parse_predicate(
            "PREABILITY:2,CATEGORY=Special Ability,CHECKMULT,TYPE.Metamagic,Sneak Attack,[Evasion]"
        ),
        Some(Predicate::AbilityRequirement {
            category: "Special Ability".to_string(),
            wanted: vec![
                AbilityRef::Type("Metamagic".to_string()),
                AbilityRef::Name("Sneak Attack".to_string()),
            ],
            excluded: vec!["Evasion".to_string()],
            min_count: 2,
        })
    );
    assert_eq!(
        parse_predicate("PREFEAT:1,Power Attack"),
        Some(Predicate::AbilityRequirement {
            category: "Feat".to_string(),
            wanted: vec![AbilityRef::Name("Power Attack".to_string())],
            excluded: Vec::new(),
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PRESA:1,Sneak Attack,Turn Undead"),
        Some(Predicate::SpecialAbility {
            prefixes: vec!["Sneak Attack".to_string(), "Turn Undead".to_string()],
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PRESKILL:2,Spot=5,TYPE.Knowledge=4,Knowledge (TYPE=Other)=3"),
        Some(Predicate::SkillRanks {
            specs: vec![
                SkillRequirement {
                    name: "Spot".to_string(),
                    is_type: false,
                    min_ranks: 5,
                },
                SkillRequirement {
                    name: "Knowledge".to_string(),
                    is_type: true,
                    min_ranks: 4,
                },
                SkillRequirement {
                    name: "Knowledge (TYPE=Other)".to_string(),
                    is_type: false,
                    min_ranks: 3,
                },
            ],
            min_count: 2,
        })
    );
    assert_eq!(parse_predicate("PRESKILL:1,Spot"), None);
    assert_eq!(
        parse_predicate("PRESKILLTOT:Spot,TYPE.Perception=12"),
        Some(Predicate::SkillTotal {
            specs: vec![
                SkillSpec {
                    name: "Spot".to_string(),
                    is_type: false,
                },
                SkillSpec {
                    name: "Perception".to_string(),
                    is_type: true,
                },
            ],
            total: 12,
        })
    );
    assert_eq!(
        parse_predicate("PRECSKILL:1,Tumble,TYPE.Knowledge"),
        Some(Predicate::ClassSkill {
            specs: vec![
                SkillSpec {
                    name: "Tumble".to_string(),
                    is_type: false,
                },
                SkillSpec {
                    name: "Knowledge".to_string(),
                    is_type: true,
                },
            ],
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PRELANG:1,Elven,Draconic"),
        Some(Predicate::Language {
            names: vec!["Elven".to_string(), "Draconic".to_string()],
        })
    );
}

#[test]
fn spell_family_predicates() {
    assert_eq!(
        parse_predicate("PRESRGTEQ:12"),
        Some(Predicate::SpellResistance {
            min: Some(12),
            max: None,
        })
    );
    assert_eq!(
        parse_predicate("PRESRLTEQ:20"),
        Some(Predicate::SpellResistance {
            min: None,
            max: Some(20),
        })
    );
    assert_eq!(
        parse_predicate("PRESREQ:15"),
        Some(Predicate::SpellResistance {
            min: Some(15),
            max: Some(15),
        })
    );
    assert_eq!(
        parse_predicate("PRESPELL:1,Fireball,Magic Missile"),
        Some(Predicate::KnownSpell {
            names: vec!["Fireball".to_string(), "Magic Missile".to_string()],
        })
    );
    assert_eq!(
        parse_predicate("PRESPELLSCHOOL:2,Evocation=3"),
        Some(Predicate::SpellSchool {
            specs: vec![SpellSchoolSpec {
                school: "Evocation".to_string(),
                min_level: 3,
            }],
            count: 2,
        })
    );
    assert_eq!(
        parse_predicate("PRESPELLSCHOOLSUB:1,Summoning=2"),
        Some(Predicate::SpellSchoolSub {
            specs: vec![SpellSchoolSubSpec {
                subschool: "Summoning".to_string(),
                min_level: 2,
            }],
            count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PRESPELLDESCRIPTOR:1,Fire=1"),
        Some(Predicate::SpellDescriptor {
            specs: vec![SpellDescriptorSpec {
                descriptor: "Fire".to_string(),
                min_level: 1,
            }],
            count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PRESPELLTYPE:1,Arcane=3,ANY=ANY"),
        Some(Predicate::SpellType {
            specs: vec![
                SpellTypeSpec {
                    spell_type: Some("Arcane".to_string()),
                    min_level: 3,
                },
                SpellTypeSpec {
                    spell_type: None,
                    min_level: 1,
                },
            ],
            count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PRESPELLBOOK:YES"),
        Some(Predicate::HasSpellbook)
    );
    assert_eq!(
        parse_predicate("PRESPELLBOOK:NO"),
        Some(Predicate::Not(Box::new(Predicate::HasSpellbook)))
    );
    assert_eq!(parse_predicate("PRESPELLBOOK:MAYBE"), None);
    assert_eq!(
        parse_predicate("PRESPELLCAST:MEMORIZE=N"),
        Some(Predicate::CastingTypeIs { prepared: false })
    );
    assert_eq!(
        parse_predicate("PRESPELLCAST:TYPE=Arcane,TYPE=Divine"),
        Some(Predicate::AtLeast {
            n: 1,
            items: vec![
                Predicate::HasSpellType {
                    spell_type: "Arcane".to_string(),
                },
                Predicate::HasSpellType {
                    spell_type: "Divine".to_string(),
                },
            ],
        })
    );
}

#[test]
fn combat_and_item_family_predicates() {
    assert_eq!(
        parse_predicate("PREATT:6"),
        Some(Predicate::TotalBab { min: 6 })
    );
    assert_eq!(
        parse_predicate("PRETOTALAB:Q:8"),
        Some(Predicate::TotalBab { min: 8 })
    );
    assert_eq!(
        parse_predicate("PREUATT:4"),
        Some(Predicate::HighestClassBab { min: 4 })
    );
    assert_eq!(
        parse_predicate("PRECHECKBASE:2,Fortitude=5,Reflex=3"),
        Some(Predicate::Check {
            base: true,
            specs: vec![
                SaveSpec {
                    save: "Fortitude".to_string(),
                    min: 5,
                },
                SaveSpec {
                    save: "Reflex".to_string(),
                    min: 3,
                },
            ],
            min_count: 2,
        })
    );
    assert_eq!(
        parse_predicate("PREDR:1,Good=10,Silver.5,Magic"),
        Some(Predicate::DamageReduction {
            specs: vec![
                DamageReductionSpec {
                    kind: "Good".to_string(),
                    min: 10,
                },
                DamageReductionSpec {
                    kind: "Silver".to_string(),
                    min: 5,
                },
                DamageReductionSpec {
                    kind: "Magic".to_string(),
                    min: 0,
                },
            ],
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PREREACHGT:10"),
        Some(Predicate::All(vec![
            Predicate::ReachAtLeast { feet: 10 },
            Predicate::Not(Box::new(Predicate::ReachAtMost { feet: 10 })),
        ]))
    );
    assert_eq!(
        parse_predicate("PREREACHNEQ:5"),
        Some(Predicate::Not(Box::new(Predicate::All(vec![
            Predicate::ReachAtLeast { feet: 5 },
            Predicate::ReachAtMost { feet: 5 },
        ]))))
    );
    assert_eq!(
        parse_predicate("PREWEAPONPROF:1,Longsword,TYPE=Martial"),
        Some(Predicate::WeaponProf {
            names: vec!["longsword".to_string(), "type.martial".to_string()],
        })
    );
    assert_eq!(
        parse_predicate("PREWIELD:1,TwoHanded"),
        Some(Predicate::Wield {
            categories: vec!["twohanded".to_string()],
        })
    );
    assert_eq!(
        parse_predicate("PREARMORTYPE:1,Medium,Heavy"),
        Some(Predicate::ArmorType {
            types: vec!["medium".to_string(), "heavy".to_string()],
        })
    );
    assert_eq!(
        parse_predicate("PREPROFWITHARMOR:1,Light"),
        Some(Predicate::ArmorProf {
            categories: vec!["light".to_string()],
        })
    );
    assert_eq!(
        parse_predicate("PREPROFWITHSHIELD:1,Tower"),
        Some(Predicate::ShieldProf {
            categories: vec!["tower".to_string()],
        })
    );
    assert_eq!(
        parse_predicate(
            "PREEQUIPPRIMARY:1,TYPE=Weapon.Melee,BASEITEM=Longsword,WIELDCATEGORY=Light,Dagger"
        ),
        Some(Predicate::Equipped {
            slot: "primary".to_string(),
            values: Vec::new(),
            min_count: 1,
            specs: vec![
                ItemSpec::Types(vec!["Weapon".to_string(), "Melee".to_string()]),
                ItemSpec::BaseItem("Longsword".to_string()),
                ItemSpec::WieldCategory("Light".to_string()),
                ItemSpec::Name("Dagger".to_string()),
            ],
        })
    );
    assert_eq!(
        parse_predicate("PREEQUIPTWOWEAPON:1,TYPE.Melee"),
        Some(Predicate::Equipped {
            slot: "two_hands".to_string(),
            values: Vec::new(),
            min_count: 1,
            specs: vec![ItemSpec::Types(vec!["Melee".to_string()])],
        })
    );
    assert_eq!(
        parse_predicate("PREITEM:1,Holy Symbol,TYPE=Magic.Ring"),
        Some(Predicate::Item {
            specs: vec![
                ItemSpec::Name("Holy Symbol".to_string()),
                ItemSpec::Types(vec!["Magic".to_string(), "Ring".to_string()]),
            ],
            min_count: 1,
        })
    );
}

#[test]
fn var_and_misc_family_predicates() {
    assert_eq!(
        parse_predicate("PREVARGT:RageLevel,5"),
        Some(Predicate::Variable {
            name: "RageLevel".to_string(),
            min: Some(6),
            max: None,
        })
    );
    assert_eq!(
        parse_predicate("PREVARLT:Encumbrance=3"),
        Some(Predicate::Variable {
            name: "Encumbrance".to_string(),
            min: None,
            max: Some(2),
        })
    );
    assert_eq!(
        parse_predicate("PREVARNEQ:Mode,0"),
        Some(Predicate::Not(Box::new(Predicate::Variable {
            name: "Mode".to_string(),
            min: Some(0),
            max: Some(0),
        })))
    );
    assert_eq!(
        parse_predicate("PREVARGT:%CHOICE,STR"),
        Some(Predicate::VariableCompare {
            left: "%CHOICE".to_string(),
            right: "STR".to_string(),
            greater: true,
            strict: true,
        })
    );
    assert_eq!(
        parse_predicate("PREVARNEQ:Foo,Bar"),
        Some(Predicate::VariableEquals {
            left: "Foo".to_string(),
            right: "Bar".to_string(),
            equals: false,
        })
    );
    assert_eq!(
        parse_predicate("PREFACT:1,ABILITIES,Applied=True"),
        Some(Predicate::Fact {
            location: "abilities".to_string(),
            specs: vec![FactSpec {
                name: "Applied".to_string(),
                value: "True".to_string(),
            }],
            min_count: 1,
        })
    );
    assert_eq!(parse_predicate("PREFACT:1,CLASSES,Applied=True"), None);
    assert_eq!(parse_predicate("PREFACT:1,RACE,Key=Bad|Pipe"), None);
    assert_eq!(
        parse_predicate(
            "PRECAMPAIGN:1,BOOKTYPE=Core Rules,INCLUDES=RSRD,INCLUDESBOOKTYPE=Supplement,MyBook"
        ),
        Some(Predicate::Campaign {
            specs: vec![
                CampaignSpec::BookType("Core Rules".to_string()),
                CampaignSpec::Includes("RSRD".to_string()),
                CampaignSpec::IncludesBookType("Supplement".to_string()),
                CampaignSpec::Key("MyBook".to_string()),
            ],
            min_count: 1,
        })
    );
    assert_eq!(
        parse_predicate("PRERULE:1,SYS_DWS_RACIAL,SYS_DWS_EXTRA"),
        Some(Predicate::All(vec![
            Predicate::RuleEnabled {
                rule: "SYS_DWS_RACIAL".to_string(),
            },
            Predicate::RuleEnabled {
                rule: "SYS_DWS_EXTRA".to_string(),
            },
        ]))
    );
    assert_eq!(
        parse_predicate("PRETYPE:1,Magic"),
        Some(Predicate::HasTag {
            tag: "Magic".to_string(),
        })
    );
}

#[test]
fn typed_digest_is_sensitive_to_advanced_variant_and_progression_ref() {
    use pcgen_core::{
        MonsterChassisKind, MonsterProgressionRef, RaceBranchAxis, RaceDefinition, TypedDefinitions,
    };

    let mut typed = TypedDefinitions::default();
    let mut race = RaceDefinition::new("Dragon (Black Wyrmling)", "Black Dragon, Wyrmling");
    race.species_family = Some("Dragon".to_string());
    race.branch_axis = RaceBranchAxis::MonsterAgeTier;
    typed.races.insert(race.id.clone(), race.clone());
    let digest_base = super::typed_digest(&typed);

    let mut typed_adv = typed.clone();
    if let Some(r) = typed_adv.races.get_mut(&race.id) {
        r.branch_axis = RaceBranchAxis::AdvancedVariant;
    }
    assert_ne!(digest_base, super::typed_digest(&typed_adv));

    let mut typed_prog = typed.clone();
    if let Some(r) = typed_prog.races.get_mut(&race.id) {
        r.progression_ref = Some(MonsterProgressionRef {
            chassis: MonsterChassisKind::TrueDragon,
            species_id: "dragon_black".to_string(),
            tier_index: 0,
            tier_label: "Wyrmling".to_string(),
        });
    }
    let digest_prog_0 = super::typed_digest(&typed_prog);
    assert_ne!(digest_base, digest_prog_0);

    let mut typed_prog_1 = typed_prog.clone();
    if let Some(r) = typed_prog_1.races.get_mut(&race.id) {
        if let Some(ref mut pref) = r.progression_ref {
            pref.tier_index = 1;
            pref.tier_label = "Very Young".to_string();
        }
    }
    assert_ne!(digest_prog_0, super::typed_digest(&typed_prog_1));
}
