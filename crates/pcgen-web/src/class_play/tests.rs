//! Unit tests for strongly-typed `ClassPlayOp` deserialization, routing/delegation fallback,
//! revision validation, and form-field parsing.

use super::air_control::{
    parse_air_request, parse_control_event, parse_controlled_spell, AirControlOp, ControlEventKind,
};
use super::arcane_draconic::{
    parse_imbue_spell_request, parse_invocation_replacement, ArcaneDraconicOp,
};
use super::commit::{apply_commit_op, validate_revision};
use super::companions_martial::{
    parse_companion_selection, parse_skill_purchases, CompanionsMartialOp,
};
use super::hexblade_spellbook::{FamiliarLossKind, HexbladeSpellbookOp};
use super::ops::{
    opt_raw_nonempty, opt_scalar, opt_str, parse_enum, parse_op, parse_required_scalar, route_op,
    semicolon_list, ClassPlayOp, ClassPlayRoute,
};
use super::psionics_writing::PsionicsWritingOp;
use super::render::{control_events_for_spell, render_air_section, render_control_section};
use crate::character_page::render_non_vancian_summary;
use crate::forms::{FormError, NoticeBadge};
use crate::non_vancian_forms::{self, NonVancianOp};
use pcgen_core::class_play::{
    AirMode, BoundVestige, ControlEvent, ControlMode, ControlledSpell, PactQuality, SpellController,
};
use pcgen_core::incarnum::{IncarnumClass, IncarnumLevel, SoulmeldDefinition};
use pcgen_core::magic::{ClassMagic, Energy};
use pcgen_core::martial::{Maneuver, MartialClass, MartialLevel};
use pcgen_core::pact_binding::{PactBindingClass, VestigeDefinition};
use pcgen_core::shadow_magic::{MysteryDefinition, MysteryGrade, ShadowMagicClass};
use pcgen_core::truenaming::{TruenamingClass, UtteranceDefinition, UtteranceLexicon};
use pcgen_core::{
    AdvancementFrame, ClassDefinition, ClassProgression, CompiledEntity, CompiledRulePack,
    EntityCategory, EntityId, EntityMetadata, RaceDefinition, SkillDefinition,
};
use pcgen_engine::{CharacterDraft, Engine};
use std::collections::{BTreeMap, BTreeSet};

fn form(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect()
}

fn form_with_op(op: &str) -> BTreeMap<String, String> {
    form(&[
        ("id", "test-char"),
        ("revision", "7"),
        ("view", "all"),
        ("op", op),
    ])
}

const PSIONICS_WRITING_OPS: &[(&str, PsionicsWritingOp)] = &[
    (
        "magic_mantle_umd_reconcile",
        PsionicsWritingOp::MagicMantleUmdReconcile,
    ),
    (
        "ardent_learning_level",
        PsionicsWritingOp::ArdentLearningLevel,
    ),
    (
        "ardent_mantle_select",
        PsionicsWritingOp::ArdentMantleSelect,
    ),
    ("ardent_power_select", PsionicsWritingOp::ArdentPowerSelect),
    (
        "ardent_priority_decide",
        PsionicsWritingOp::ArdentPriorityDecide,
    ),
    ("divine_mind_patron", PsionicsWritingOp::DivineMindPatron),
    ("divine_mind_power", PsionicsWritingOp::DivineMindPower),
    ("divine_mind_mantle", PsionicsWritingOp::DivineMindMantle),
    (
        "writing_inscription_complete",
        PsionicsWritingOp::WritingInscriptionComplete,
    ),
    (
        "writing_borrowed_prepare",
        PsionicsWritingOp::WritingBorrowedPrepare,
    ),
    (
        "writing_reconstruction_complete",
        PsionicsWritingOp::WritingReconstructionComplete,
    ),
];

const COMPANIONS_MARTIAL_OPS: &[(&str, CompanionsMartialOp)] = &[
    ("scout_bonus_feat", CompanionsMartialOp::ScoutBonusFeat),
    ("knight_bonus_feat", CompanionsMartialOp::KnightBonusFeat),
    (
        "animal_companion_feat",
        CompanionsMartialOp::AnimalCompanionFeat,
    ),
    (
        "animal_companion_skills",
        CompanionsMartialOp::AnimalCompanionSkills,
    ),
    (
        "animal_companion_ability_increase",
        CompanionsMartialOp::AnimalCompanionAbilityIncrease,
    ),
    (
        "animal_companion_base_profile",
        CompanionsMartialOp::AnimalCompanionBaseProfile,
    ),
    (
        "animal_companion_trick",
        CompanionsMartialOp::AnimalCompanionTrick,
    ),
    (
        "animal_companion_ceremony_complete",
        CompanionsMartialOp::AnimalCompanionCeremonyComplete,
    ),
    (
        "animal_companion_configure",
        CompanionsMartialOp::AnimalCompanionConfigure,
    ),
    ("monk_bonus_feat", CompanionsMartialOp::MonkBonusFeat),
    (
        "skill_mastery_select",
        CompanionsMartialOp::SkillMasterySelect,
    ),
    (
        "ranger_style_select",
        CompanionsMartialOp::RangerStyleSelect,
    ),
    (
        "favored_enemy_select",
        CompanionsMartialOp::FavoredEnemySelect,
    ),
];

const ARCANE_DRACONIC_OPS: &[(&str, ArcaneDraconicOp)] = &[
    (
        "warlock_invocation_learn",
        ArcaneDraconicOp::WarlockInvocationLearn,
    ),
    ("warlock_imbue_spell", ArcaneDraconicOp::WarlockImbueSpell),
    (
        "warlock_energy_select",
        ArcaneDraconicOp::WarlockEnergySelect,
    ),
    ("dragon_totem_begin", ArcaneDraconicOp::DragonTotemBegin),
    ("dragon_totem_day", ArcaneDraconicOp::DragonTotemDay),
    ("dragon_totem_end", ArcaneDraconicOp::DragonTotemEnd),
    (
        "dragon_totem_complete",
        ArcaneDraconicOp::DragonTotemComplete,
    ),
    (
        "dragon_skill_focus_select",
        ArcaneDraconicOp::DragonSkillFocusSelect,
    ),
    ("draconic_aura_learn", ArcaneDraconicOp::DraconicAuraLearn),
    ("hamper_magic_select", ArcaneDraconicOp::HamperMagicSelect),
    ("trickster_select", ArcaneDraconicOp::TricksterSelect),
    ("spellskill_select", ArcaneDraconicOp::SpellskillSelect),
    ("spelleater_select", ArcaneDraconicOp::SpelleaterSelect),
    ("cursed_blow_select", ArcaneDraconicOp::CursedBlowSelect),
    ("spellthief_learn", ArcaneDraconicOp::SpellthiefLearn),
];

const HEXBLADE_SPELLBOOK_OPS: &[(&str, HexbladeSpellbookOp)] = &[
    (
        "hexblade_bonus_feat",
        HexbladeSpellbookOp::HexbladeBonusFeat,
    ),
    (
        "hexblade_familiar_departure",
        HexbladeSpellbookOp::HexbladeFamiliarDeparture,
    ),
    (
        "hexblade_familiar_loss",
        HexbladeSpellbookOp::HexbladeFamiliarLoss,
    ),
    (
        "hexblade_familiar_restore",
        HexbladeSpellbookOp::HexbladeFamiliarRestore,
    ),
    (
        "hexblade_familiar_begin",
        HexbladeSpellbookOp::HexbladeFamiliarBegin,
    ),
    (
        "hexblade_familiar_interrupt",
        HexbladeSpellbookOp::HexbladeFamiliarInterrupt,
    ),
    (
        "hexblade_familiar_complete",
        HexbladeSpellbookOp::HexbladeFamiliarComplete,
    ),
    (
        "spirit_retrieval_commit",
        HexbladeSpellbookOp::SpiritRetrievalCommit,
    ),
    (
        "wizard_specialization",
        HexbladeSpellbookOp::WizardSpecialization,
    ),
    ("wizard_level_book", HexbladeSpellbookOp::WizardLevelBook),
    (
        "wizard_initial_book",
        HexbladeSpellbookOp::WizardInitialBook,
    ),
    (
        "core_spontaneous_learn",
        HexbladeSpellbookOp::CoreSpontaneousLearn,
    ),
    ("hexblade_learn", HexbladeSpellbookOp::HexbladeLearn),
    ("necro_lich", HexbladeSpellbookOp::NecroLich),
    ("necro_negative_day", HexbladeSpellbookOp::NecroNegativeDay),
];

const AIR_CONTROL_OPS: &[(&str, AirControlOp)] = &[
    ("air", AirControlOp::Air),
    ("air_manage", AirControlOp::AirManage),
    ("register", AirControlOp::Register),
    ("control", AirControlOp::Control),
];

const NON_VANCIAN_OPS: &[(&str, NonVancianOp)] = &[
    ("bind_vestige", NonVancianOp::BindVestige),
    ("expel_vestige", NonVancianOp::ExpelVestige),
    ("cast_mystery", NonVancianOp::CastMystery),
    ("refresh_mysteries", NonVancianOp::RefreshMysteries),
    ("speak_utterance", NonVancianOp::SpeakUtterance),
    ("refresh_utterances", NonVancianOp::RefreshUtterances),
    ("ready_maneuvers", NonVancianOp::ReadyManeuvers),
    ("initiate_maneuver", NonVancianOp::InitiateManeuver),
    ("recover_maneuvers", NonVancianOp::RecoverManeuvers),
    ("switch_stance", NonVancianOp::SwitchStance),
    ("shape_soulmeld", NonVancianOp::ShapeSoulmeld),
    ("bind_chakra", NonVancianOp::BindChakra),
    ("invest_essentia", NonVancianOp::InvestEssentia),
    ("unshape_soulmelds", NonVancianOp::UnshapeSoulmelds),
];

/// Exhaustiveness guard: compile-time verification that every variant of every `ClassPlayOp`
/// sub-enum is accounted for in the test tables above.
fn op_wire_name(op: ClassPlayOp) -> &'static str {
    match op {
        ClassPlayOp::PsionicsWriting(sub) => match sub {
            PsionicsWritingOp::MagicMantleUmdReconcile => "magic_mantle_umd_reconcile",
            PsionicsWritingOp::ArdentLearningLevel => "ardent_learning_level",
            PsionicsWritingOp::ArdentMantleSelect => "ardent_mantle_select",
            PsionicsWritingOp::ArdentPowerSelect => "ardent_power_select",
            PsionicsWritingOp::ArdentPriorityDecide => "ardent_priority_decide",
            PsionicsWritingOp::DivineMindPatron => "divine_mind_patron",
            PsionicsWritingOp::DivineMindPower => "divine_mind_power",
            PsionicsWritingOp::DivineMindMantle => "divine_mind_mantle",
            PsionicsWritingOp::WritingInscriptionComplete => "writing_inscription_complete",
            PsionicsWritingOp::WritingBorrowedPrepare => "writing_borrowed_prepare",
            PsionicsWritingOp::WritingReconstructionComplete => "writing_reconstruction_complete",
        },
        ClassPlayOp::CompanionsMartial(sub) => match sub {
            CompanionsMartialOp::ScoutBonusFeat => "scout_bonus_feat",
            CompanionsMartialOp::KnightBonusFeat => "knight_bonus_feat",
            CompanionsMartialOp::AnimalCompanionFeat => "animal_companion_feat",
            CompanionsMartialOp::AnimalCompanionSkills => "animal_companion_skills",
            CompanionsMartialOp::AnimalCompanionAbilityIncrease => {
                "animal_companion_ability_increase"
            }
            CompanionsMartialOp::AnimalCompanionBaseProfile => "animal_companion_base_profile",
            CompanionsMartialOp::AnimalCompanionTrick => "animal_companion_trick",
            CompanionsMartialOp::AnimalCompanionCeremonyComplete => {
                "animal_companion_ceremony_complete"
            }
            CompanionsMartialOp::AnimalCompanionConfigure => "animal_companion_configure",
            CompanionsMartialOp::MonkBonusFeat => "monk_bonus_feat",
            CompanionsMartialOp::SkillMasterySelect => "skill_mastery_select",
            CompanionsMartialOp::RangerStyleSelect => "ranger_style_select",
            CompanionsMartialOp::FavoredEnemySelect => "favored_enemy_select",
        },
        ClassPlayOp::ArcaneDraconic(sub) => match sub {
            ArcaneDraconicOp::WarlockInvocationLearn => "warlock_invocation_learn",
            ArcaneDraconicOp::WarlockImbueSpell => "warlock_imbue_spell",
            ArcaneDraconicOp::WarlockEnergySelect => "warlock_energy_select",
            ArcaneDraconicOp::DragonTotemBegin => "dragon_totem_begin",
            ArcaneDraconicOp::DragonTotemDay => "dragon_totem_day",
            ArcaneDraconicOp::DragonTotemEnd => "dragon_totem_end",
            ArcaneDraconicOp::DragonTotemComplete => "dragon_totem_complete",
            ArcaneDraconicOp::DragonSkillFocusSelect => "dragon_skill_focus_select",
            ArcaneDraconicOp::DraconicAuraLearn => "draconic_aura_learn",
            ArcaneDraconicOp::HamperMagicSelect => "hamper_magic_select",
            ArcaneDraconicOp::TricksterSelect => "trickster_select",
            ArcaneDraconicOp::SpellskillSelect => "spellskill_select",
            ArcaneDraconicOp::SpelleaterSelect => "spelleater_select",
            ArcaneDraconicOp::CursedBlowSelect => "cursed_blow_select",
            ArcaneDraconicOp::SpellthiefLearn => "spellthief_learn",
        },
        ClassPlayOp::HexbladeSpellbook(sub) => match sub {
            HexbladeSpellbookOp::HexbladeBonusFeat => "hexblade_bonus_feat",
            HexbladeSpellbookOp::HexbladeFamiliarDeparture => "hexblade_familiar_departure",
            HexbladeSpellbookOp::HexbladeFamiliarLoss => "hexblade_familiar_loss",
            HexbladeSpellbookOp::HexbladeFamiliarRestore => "hexblade_familiar_restore",
            HexbladeSpellbookOp::HexbladeFamiliarBegin => "hexblade_familiar_begin",
            HexbladeSpellbookOp::HexbladeFamiliarInterrupt => "hexblade_familiar_interrupt",
            HexbladeSpellbookOp::HexbladeFamiliarComplete => "hexblade_familiar_complete",
            HexbladeSpellbookOp::SpiritRetrievalCommit => "spirit_retrieval_commit",
            HexbladeSpellbookOp::WizardSpecialization => "wizard_specialization",
            HexbladeSpellbookOp::WizardLevelBook => "wizard_level_book",
            HexbladeSpellbookOp::WizardInitialBook => "wizard_initial_book",
            HexbladeSpellbookOp::CoreSpontaneousLearn => "core_spontaneous_learn",
            HexbladeSpellbookOp::HexbladeLearn => "hexblade_learn",
            HexbladeSpellbookOp::NecroLich => "necro_lich",
            HexbladeSpellbookOp::NecroNegativeDay => "necro_negative_day",
        },
        ClassPlayOp::AirControl(sub) => match sub {
            AirControlOp::Air => "air",
            AirControlOp::AirManage => "air_manage",
            AirControlOp::Register => "register",
            AirControlOp::Control => "control",
        },
        ClassPlayOp::NonVancian(sub) => match sub {
            NonVancianOp::BindVestige => "bind_vestige",
            NonVancianOp::ExpelVestige => "expel_vestige",
            NonVancianOp::CastMystery => "cast_mystery",
            NonVancianOp::RefreshMysteries => "refresh_mysteries",
            NonVancianOp::SpeakUtterance => "speak_utterance",
            NonVancianOp::RefreshUtterances => "refresh_utterances",
            NonVancianOp::ReadyManeuvers => "ready_maneuvers",
            NonVancianOp::InitiateManeuver => "initiate_maneuver",
            NonVancianOp::RecoverManeuvers => "recover_maneuvers",
            NonVancianOp::SwitchStance => "switch_stance",
            NonVancianOp::ShapeSoulmeld => "shape_soulmeld",
            NonVancianOp::BindChakra => "bind_chakra",
            NonVancianOp::InvestEssentia => "invest_essentia",
            NonVancianOp::UnshapeSoulmelds => "unshape_soulmelds",
        },
    }
}

fn all_class_play_ops() -> Vec<(&'static str, ClassPlayOp)> {
    let mut all = Vec::with_capacity(72);
    all.extend(
        PSIONICS_WRITING_OPS
            .iter()
            .map(|&(raw, op)| (raw, ClassPlayOp::PsionicsWriting(op))),
    );
    all.extend(
        COMPANIONS_MARTIAL_OPS
            .iter()
            .map(|&(raw, op)| (raw, ClassPlayOp::CompanionsMartial(op))),
    );
    all.extend(
        ARCANE_DRACONIC_OPS
            .iter()
            .map(|&(raw, op)| (raw, ClassPlayOp::ArcaneDraconic(op))),
    );
    all.extend(
        HEXBLADE_SPELLBOOK_OPS
            .iter()
            .map(|&(raw, op)| (raw, ClassPlayOp::HexbladeSpellbook(op))),
    );
    all.extend(
        AIR_CONTROL_OPS
            .iter()
            .map(|&(raw, op)| (raw, ClassPlayOp::AirControl(op))),
    );
    all.extend(
        NON_VANCIAN_OPS
            .iter()
            .map(|&(raw, op)| (raw, ClassPlayOp::NonVancian(op))),
    );
    all
}

#[test]
fn deserializes_all_72_class_play_op_variants_with_trimming_and_uniqueness() {
    let all = all_class_play_ops();
    assert_eq!(all.len(), 72);

    let mut seen = BTreeSet::new();
    for (raw, expected) in all {
        assert!(seen.insert(raw), "duplicate wire op: {raw}");
        assert_eq!(op_wire_name(expected), raw);
        assert_eq!(
            parse_op(&form_with_op(raw)),
            Ok(expected),
            "failed to parse op `{raw}`"
        );
        assert_eq!(
            parse_op(&form_with_op(&format!("  {raw}\t "))),
            Ok(expected),
            "failed to parse whitespace-padded op `{raw}`"
        );
        assert_eq!(
            route_op(&form_with_op(raw)),
            Ok(ClassPlayRoute::Direct(expected)),
            "failed to route direct op `{raw}`"
        );
    }
}

#[test]
fn rejects_missing_op_and_routes_delegated_or_unknown_ops_consistently() {
    assert_eq!(
        parse_op(&BTreeMap::new()),
        Err(FormError::invalid_field("Missing op"))
    );
    assert_eq!(
        route_op(&BTreeMap::new()),
        Err(FormError::invalid_field("Missing op"))
    );

    for delegated_or_unknown in [
        "",
        "   ",
        "unknown_op",
        "AIR",
        "Air",
        "magic_mantle_umd_reconcile_extra",
        "hide_eligibility",
        "trail_presence",
        "scene_add_actor",
        "cast",
    ] {
        assert_eq!(
            parse_op(&form_with_op(delegated_or_unknown)),
            Err(FormError::invalid_field("Unknown operation")),
            "expected Unknown operation for `{delegated_or_unknown}`"
        );
        assert_eq!(
            route_op(&form_with_op(delegated_or_unknown)),
            Ok(ClassPlayRoute::ClassResourceDelegate),
            "expected delegation route for `{delegated_or_unknown}`"
        );
    }
}

#[test]
fn validates_revision_with_exact_error_messages() {
    assert_eq!(
        validate_revision(&BTreeMap::new(), 0),
        Err(FormError::invalid_field("Missing revision"))
    );
    for invalid in ["", "abc", "-1", "1.5"] {
        assert_eq!(
            validate_revision(&form(&[("revision", invalid)]), 0),
            Err(FormError::invalid_field("Invalid revision"))
        );
    }
    assert_eq!(
        validate_revision(&form(&[("revision", "4")]), 5),
        Err(FormError::conflict(
            "Stale or already submitted form. Reload before performing another action."
        ))
    );
    assert_eq!(validate_revision(&form(&[("revision", " 5 ")]), 5), Ok(()));
}

#[test]
fn parses_shared_form_helpers_and_typed_enums() {
    let f = form(&[
        ("mode", "rebuke_air"),
        ("bad_mode", "turn_water"),
        ("loss_death", "death"),
        ("loss_dismiss", "dismissal"),
        ("loss_bad", "ran_away"),
        ("energy", "electricity"),
        ("num", "42"),
        ("neg", "-3"),
        ("blank", "   "),
        ("bad_num", "twelve"),
        ("padded", "  Abjuration  "),
        ("list", " Evocation ; ; Necromancy ;  "),
    ]);

    assert_eq!(
        parse_enum::<AirMode>(&f, "mode", "Unknown Air action"),
        Ok(AirMode::RebukeAir)
    );
    assert_eq!(
        parse_enum::<AirMode>(&f, "bad_mode", "Unknown Air action"),
        Err(FormError::invalid_field("Unknown Air action"))
    );
    assert_eq!(
        parse_enum::<AirMode>(&f, "missing", "Unknown Air action"),
        Err(FormError::invalid_field("Missing missing"))
    );

    assert_eq!(
        parse_enum::<FamiliarLossKind>(&f, "loss_death", "Choose death or dismissal"),
        Ok(FamiliarLossKind::Death)
    );
    assert_eq!(
        parse_enum::<FamiliarLossKind>(&f, "loss_dismiss", "Choose death or dismissal"),
        Ok(FamiliarLossKind::Dismissal)
    );
    assert_eq!(
        parse_enum::<FamiliarLossKind>(&f, "loss_bad", "Choose death or dismissal"),
        Err(FormError::invalid_field("Choose death or dismissal"))
    );

    assert_eq!(
        parse_enum::<Energy>(&f, "energy", "Invalid Warlock energy type"),
        Ok(Energy::Electricity)
    );

    assert_eq!(parse_required_scalar::<u32>(&f, "num", "Bad num"), Ok(42));
    assert_eq!(
        parse_required_scalar::<u32>(&f, "bad_num", "Bad num"),
        Err(FormError::invalid_field("Bad num"))
    );
    assert_eq!(
        parse_required_scalar::<u32>(&f, "missing", "Bad num"),
        Err(FormError::invalid_field("Missing missing"))
    );

    assert_eq!(opt_scalar::<i32>(&f, "neg", "Bad mod"), Ok(Some(-3)));
    assert_eq!(opt_scalar::<i32>(&f, "blank", "Bad mod"), Ok(None));
    assert_eq!(opt_scalar::<i32>(&f, "missing", "Bad mod"), Ok(None));
    assert_eq!(
        opt_scalar::<i32>(&f, "bad_num", "Bad mod"),
        Err(FormError::invalid_field("Bad mod"))
    );

    assert_eq!(opt_str(&f, "padded"), Some("Abjuration"));
    assert_eq!(opt_str(&f, "blank"), None);
    assert_eq!(opt_str(&f, "missing"), None);

    assert_eq!(opt_raw_nonempty(&f, "padded"), Some("  Abjuration  "));
    assert_eq!(opt_raw_nonempty(&f, "blank"), None);

    assert_eq!(
        semicolon_list(&f, "list"),
        Ok(vec!["Evocation".to_string(), "Necromancy".to_string()])
    );
    assert_eq!(
        semicolon_list(&f, "missing"),
        Err(FormError::invalid_field("Missing missing"))
    );
}

fn air_form_base() -> BTreeMap<String, String> {
    let mut f = form(&[
        ("op", "air"),
        ("mode", "turn_earth"),
        ("roll", "14"),
        ("die1", "4"),
        ("die2", "5"),
        ("original_check", ""),
    ]);
    for i in 0..8 {
        f.insert(format!("target_{i}"), String::new());
    }
    f
}

#[test]
fn parses_air_request_targets_and_errors() {
    let mut f = air_form_base();
    f.insert("target_2".into(), "earth-elem-1".into());
    f.insert("hd_2".into(), "4".into());
    f.insert("resistance_2".into(), "1".into());
    f.insert("distance_2".into(), "25".into());
    f.insert("earth_2".into(), "on".into());
    f.insert("original_check".into(), "18".into());

    let req = parse_air_request(&f).unwrap();
    assert_eq!(req.mode, AirMode::TurnEarth);
    assert_eq!(req.roll, 14);
    assert_eq!(req.damage_die_1, 4);
    assert_eq!(req.damage_die_2, 5);
    assert_eq!(req.original_turning_check, Some(18));
    assert_eq!(req.targets.len(), 1);
    assert_eq!(req.targets[0].id, "earth-elem-1");
    assert_eq!(req.targets[0].hit_dice, 4);
    assert_eq!(req.targets[0].turning_resistance, 1);
    assert_eq!(req.targets[0].distance_feet, 25);
    assert!(req.targets[0].earth);
    assert!(!req.targets[0].air);
    assert!(!req.targets[0].total_cover);

    let mut bad_mode = air_form_base();
    bad_mode.insert("mode".into(), "bad_air".into());
    assert_eq!(
        parse_air_request(&bad_mode).unwrap_err(),
        "Unknown Air action"
    );

    let mut bad_check = air_form_base();
    bad_check.insert("original_check".into(), "xyz".into());
    assert_eq!(
        parse_air_request(&bad_check).unwrap_err(),
        "Invalid original turning check"
    );

    let mut missing_target = air_form_base();
    missing_target.remove("target_0");
    assert_eq!(
        parse_air_request(&missing_target).unwrap_err(),
        "Missing target_0"
    );
}

fn register_spell_form() -> BTreeMap<String, String> {
    let mut f = form(&[
        ("op", "register"),
        ("effect", "eff-1"),
        ("spell", "Flaming Sphere"),
        ("original_caster", "Enemy Mage"),
        ("original_cl", "7"),
        ("spell_level", "2"),
        ("remaining", "5"),
        ("tail", "1"),
        ("controllable", "on"),
        ("dismissible", "on"),
    ]);
    for i in 0..4 {
        f.insert(format!("variable_{i}"), String::new());
        f.insert(format!("value_{i}"), String::new());
    }
    f
}

#[test]
fn parses_controlled_spell_registration_and_variables() {
    let mut f = register_spell_form();
    f.insert("variable_0".into(), "Save DC".into());
    f.insert("value_0".into(), "16".into());

    let (id, spell) = parse_controlled_spell(&f).unwrap();
    assert_eq!(id, "eff-1");
    assert_eq!(spell.spell, "Flaming Sphere");
    assert_eq!(spell.original_caster, "Enemy Mage");
    assert_eq!(spell.original_caster_level, 7);
    assert_eq!(spell.spell_level, 2);
    assert_eq!(spell.remaining_rounds, Some(5));
    assert_eq!(spell.concentration_tail_rounds, 1);
    assert!(!spell.original_divine);
    assert!(!spell.concentration);
    assert!(spell.controllable);
    assert!(spell.dismissible);
    assert_eq!(spell.controller, SpellController::Original);
    assert_eq!(
        spell.variables.get("Save DC").map(String::as_str),
        Some("16")
    );

    let mut blank_remaining = register_spell_form();
    blank_remaining.insert("remaining".into(), "".into());
    assert_eq!(
        parse_controlled_spell(&blank_remaining)
            .unwrap()
            .1
            .remaining_rounds,
        None
    );

    let mut bad_remaining = register_spell_form();
    bad_remaining.insert("remaining".into(), "forever".into());
    assert_eq!(
        parse_controlled_spell(&bad_remaining).unwrap_err(),
        "Invalid remaining duration"
    );

    let mut dup_var = register_spell_form();
    dup_var.insert("variable_0".into(), "DC".into());
    dup_var.insert("value_0".into(), "15".into());
    dup_var.insert("variable_1".into(), "DC".into());
    dup_var.insert("value_1".into(), "16".into());
    assert_eq!(
        parse_controlled_spell(&dup_var).unwrap_err(),
        "Duplicate casting variable"
    );
}

#[test]
fn parses_all_control_event_variants() {
    let all_kinds = [
        ("seize", ControlEventKind::Seize),
        ("snatch", ControlEventKind::Snatch),
        ("maintain", ControlEventKind::Maintain),
        ("lapse", ControlEventKind::Lapse),
        ("reassert", ControlEventKind::Reassert),
        ("decline", ControlEventKind::Decline),
        ("dismiss", ControlEventKind::Dismiss),
        ("advance", ControlEventKind::Advance),
        ("dispel", ControlEventKind::Dispel),
    ];
    for (raw, expected) in all_kinds {
        assert_eq!(
            parse_enum::<ControlEventKind>(
                &form(&[("event", raw)]),
                "event",
                "Unknown control event"
            ),
            Ok(expected)
        );
    }

    let seize = parse_control_event(&form(&[
        ("event", "seize"),
        ("track", "Wizard"),
        ("distance", "25"),
        ("willing", "on"),
        ("roll", "15"),
        ("original_roll", "10"),
    ]))
    .unwrap();
    assert_eq!(
        seize,
        ControlEvent::Acquire {
            mode: ControlMode::Seize,
            track: "Wizard".into(),
            distance_feet: 25,
            willing: true,
            roll: 15,
            original_roll: 10,
        }
    );

    let snatch = parse_control_event(&form(&[
        ("event", "snatch"),
        ("track", "Warmage"),
        ("distance", "30"),
        ("roll", "18"),
        ("original_roll", "9"),
    ]))
    .unwrap();
    assert_eq!(
        snatch,
        ControlEvent::Acquire {
            mode: ControlMode::Snatch,
            track: "Warmage".into(),
            distance_feet: 30,
            willing: false,
            roll: 18,
            original_roll: 9,
        }
    );

    assert_eq!(
        parse_control_event(&form(&[("event", "maintain")])).unwrap(),
        ControlEvent::Maintain
    );
    assert_eq!(
        parse_control_event(&form(&[("event", "lapse")])).unwrap(),
        ControlEvent::Lapse
    );
    assert_eq!(
        parse_control_event(&form(&[("event", "reassert"), ("roll", "12")])).unwrap(),
        ControlEvent::Reassert { roll: 12 }
    );
    assert_eq!(
        parse_control_event(&form(&[("event", "decline")])).unwrap(),
        ControlEvent::DeclineReassertion
    );
    assert_eq!(
        parse_control_event(&form(&[
            ("event", "dismiss"),
            ("track", "Wizard"),
            ("roll", "14"),
            ("original_roll", "8"),
        ]))
        .unwrap(),
        ControlEvent::Dismiss {
            track: "Wizard".into(),
            roll: 14,
            original_roll: 8,
        }
    );
    assert_eq!(
        parse_control_event(&form(&[("event", "advance"), ("rounds", "3")])).unwrap(),
        ControlEvent::AdvanceTime { rounds: 3 }
    );
    assert_eq!(
        parse_control_event(&form(&[("event", "dispel")])).unwrap(),
        ControlEvent::Dispel
    );
    assert_eq!(
        parse_control_event(&form(&[("event", "bogus")])).unwrap_err(),
        "Unknown control event"
    );
    assert_eq!(
        parse_control_event(&BTreeMap::new()).unwrap_err(),
        "Missing event"
    );
}

#[test]
fn parses_companion_and_warlock_form_payloads() {
    let purchases = parse_skill_purchases(" Spot = 2 \n\n Listen=1 \n").unwrap();
    assert_eq!(purchases.get("Spot"), Some(&2));
    assert_eq!(purchases.get("Listen"), Some(&1));
    assert_eq!(
        parse_skill_purchases("Spot 2").unwrap_err(),
        "Use Skill=points for each purchase"
    );
    assert_eq!(
        parse_skill_purchases("Spot=two").unwrap_err(),
        "Invalid skill point amount"
    );
    assert_eq!(
        parse_skill_purchases("Spot=1\nSpot=2").unwrap_err(),
        "Duplicate skill purchase"
    );

    let sel = parse_companion_selection(&form(&[
        ("species", "Wolf"),
        ("companion_race", "  Wolf  "),
        ("companion_actor", "   "),
        ("aquatic_campaign", "on"),
    ]))
    .unwrap();
    assert_eq!(sel.species, "Wolf");
    assert_eq!(sel.race_id.as_deref(), Some("Wolf"));
    assert_eq!(sel.actor_id, None);
    assert!(sel.aquatic_campaign);

    assert_eq!(parse_invocation_replacement(&BTreeMap::new()), Ok(None));
    let rep = parse_invocation_replacement(&form(&[
        ("replace_old", " See the Unseen "),
        ("replace_new", " Fell Flight "),
    ]))
    .unwrap()
    .unwrap();
    assert_eq!(rep.old, "See the Unseen");
    assert_eq!(rep.new, "Fell Flight");
    assert_eq!(
        parse_invocation_replacement(&form(&[("replace_old", "See the Unseen")])).unwrap_err(),
        "Supply both old and new invocations for an optional replacement"
    );
    assert_eq!(
        parse_invocation_replacement(&form(&[("replace_new", "Fell Flight")])).unwrap_err(),
        "Supply both old and new invocations for an optional replacement"
    );

    let imbue = parse_imbue_spell_request(&form(&[
        ("project", "Wand of Cure Light Wounds"),
        ("creation_feat", "Craft Wand"),
        ("required_spell", "Cure Light Wounds"),
        ("required_level", "1"),
        ("divine", "on"),
        ("imbue_die", "17"),
    ]))
    .unwrap();
    assert_eq!(imbue.project, "Wand of Cure Light Wounds");
    assert_eq!(imbue.spell_level, 1);
    assert!(imbue.divine);
    assert_eq!(imbue.die, Some(17));

    assert_eq!(
        parse_imbue_spell_request(&form(&[("imbue_die", "bad")])).unwrap_err(),
        "Invalid Imbue Item d20"
    );
    assert_eq!(
        parse_imbue_spell_request(&form(&[
            ("project", "Wand"),
            ("creation_feat", "Craft Wand"),
            ("required_spell", "Shield"),
            ("required_level", "bad"),
        ]))
        .unwrap_err(),
        "Invalid crafting spell level"
    );
}

#[test]
fn apply_commit_op_handles_direct_delegated_and_error_paths() {
    let engine = Engine::new(CompiledRulePack::default());
    let mut draft = CharacterDraft::default();

    // Missing op & unknown op via delegation boundary.
    assert_eq!(
        apply_commit_op(&engine, &mut draft, &BTreeMap::new()).unwrap_err(),
        "Missing op"
    );
    assert_eq!(
        apply_commit_op(&engine, &mut draft, &form(&[("op", "not_a_real_op")])).unwrap_err(),
        "Unknown operation"
    );

    // Delegation to class_resource_forms -> tracking_forms works end to end.
    let delegated_facts = apply_commit_op(
        &engine,
        &mut draft,
        &form(&[
            ("op", "hide_eligibility"),
            ("natural", "on"),
            ("cover", "on"),
        ]),
    )
    .unwrap();
    assert!(!delegated_facts.is_empty());
    assert_eq!(draft.class_play.revision, 1);

    // Direct AirControlOp::Register + AirControlOp::Control end to end.
    let reg_facts = apply_commit_op(&engine, &mut draft, &register_spell_form()).unwrap();
    assert!(!reg_facts.is_empty());
    assert!(draft.class_play.arcane.spells.contains_key("eff-1"));
    assert_eq!(draft.class_play.revision, 2);

    let dispel_facts = apply_commit_op(
        &engine,
        &mut draft,
        &form(&[("op", "control"), ("effect", "eff-1"), ("event", "dispel")]),
    )
    .unwrap();
    assert!(!dispel_facts.is_empty());
    assert!(draft.class_play.arcane.spells["eff-1"].ended.is_some());

    // Exact custom error preservation across every sub-domain handler.
    let error_cases: &[(&[(&str, &str)], &str)] = &[
        (
            &[
                ("op", "writing_borrowed_prepare"),
                ("take_ten", "on"),
                ("school_modifier", "nope"),
            ],
            "Invalid specialist modifier",
        ),
        (
            &[("op", "knight_bonus_feat"), ("feat", "NotAFeat")],
            "Invalid Knight bonus feat",
        ),
        (
            &[
                ("op", "animal_companion_ability_increase"),
                ("ability", "LUCK"),
            ],
            "Invalid companion ability",
        ),
        (
            &[("op", "animal_companion_trick"), ("trick", "fly")],
            "Invalid companion trick",
        ),
        (
            &[("op", "monk_bonus_feat"), ("feat", "NotAMonkFeat")],
            "Invalid Monk bonus feat",
        ),
        (
            &[
                ("op", "warlock_energy_select"),
                ("first_energy", "plasma"),
                ("second_energy", "fire"),
            ],
            "Invalid Warlock energy type",
        ),
        (
            &[
                ("op", "dragon_totem_begin"),
                ("new_totem", "Red"),
                ("mentor", "Elder"),
                ("mentor_level", "bad"),
                ("mentor_totem", "Red"),
                ("mentor_source", "table"),
            ],
            "Invalid mentor class level",
        ),
        (
            &[("op", "dragon_skill_focus_select"), ("slot", "bad")],
            "Invalid Dragon Shaman Skill Focus slot",
        ),
        (
            &[("op", "draconic_aura_learn"), ("aura", "not_an_aura")],
            "Invalid Draconic Aura",
        ),
        (
            &[("op", "hexblade_familiar_loss"), ("loss_kind", "banished")],
            "Choose death or dismissal",
        ),
        (
            &[("op", "spellthief_learn"), ("list_level", "bad")],
            "Invalid combined-list spell level",
        ),
        (&[("op", "air"), ("mode", "not_air")], "Unknown Air action"),
        (
            &[("op", "control"), ("event", "not_event")],
            "Unknown control event",
        ),
        (
            &[
                ("op", "bind_vestige"),
                ("vestige_id", "   "),
                ("d20_roll", "10"),
            ],
            "Choose a vestige to bind",
        ),
        (
            &[
                ("op", "bind_vestige"),
                ("vestige_id", "Amon"),
                ("d20_roll", "bad"),
            ],
            "Invalid binding d20 roll",
        ),
        (
            &[
                ("op", "speak_utterance"),
                ("utterance_id", "Universal Aptitude"),
                ("target_cr_or_level", "bad"),
                ("d20_roll", "10"),
            ],
            "Invalid target CR or level",
        ),
        (
            &[
                ("op", "invest_essentia"),
                ("target", "Blink Shirt"),
                ("points", "bad"),
            ],
            "Invalid essentia points",
        ),
    ];
    for (pairs, expected_err) in error_cases {
        assert_eq!(
            apply_commit_op(&engine, &mut draft, &form(pairs)).unwrap_err(),
            *expected_err,
            "unexpected error for {pairs:?}"
        );
    }
}

#[test]
fn render_helpers_emit_expected_air_and_control_markup() {
    let engine = Engine::new(CompiledRulePack::default());
    let mut draft = CharacterDraft::default();

    let mut air_html = String::new();
    render_air_section(&mut air_html, "char-1", &draft, &engine, 3);
    assert!(air_html.contains("<section id=\"air\"><h2>Air domain</h2>"));
    assert!(air_html.contains("Air uses are independent of undead turning"));

    let base_spell = ControlledSpell {
        spell: "Flaming Sphere".into(),
        original_caster: "Enemy".into(),
        original_caster_level: 7,
        spell_level: 2,
        original_divine: false,
        concentration: true,
        controllable: true,
        dismissible: true,
        remaining_rounds: Some(4),
        concentration_tail_rounds: 0,
        tail_remaining: None,
        variables: BTreeMap::from([("Save DC".into(), "16".into())]),
        controller: SpellController::Original,
        control_mode: None,
        awaiting_reassertion: false,
        ended: None,
    };
    let events_seize: Vec<&str> = control_events_for_spell(&base_spell)
        .into_iter()
        .map(|(v, _)| v)
        .collect();
    assert_eq!(events_seize, vec!["seize", "advance", "dispel"]);

    let mut snatch_spell = base_spell.clone();
    snatch_spell.concentration = false;
    let events_snatch: Vec<&str> = control_events_for_spell(&snatch_spell)
        .into_iter()
        .map(|(v, _)| v)
        .collect();
    assert_eq!(events_snatch, vec!["snatch", "advance", "dispel"]);

    let mut incantatrix_spell = base_spell.clone();
    incantatrix_spell.controller = SpellController::Incantatrix;
    incantatrix_spell.control_mode = Some(ControlMode::Seize);
    let events_inc: Vec<&str> = control_events_for_spell(&incantatrix_spell)
        .into_iter()
        .map(|(v, _)| v)
        .collect();
    assert_eq!(
        events_inc,
        vec!["maintain", "lapse", "dismiss", "advance", "dispel"]
    );

    let mut reassert_spell = incantatrix_spell;
    reassert_spell.awaiting_reassertion = true;
    let events_reassert: Vec<&str> = control_events_for_spell(&reassert_spell)
        .into_iter()
        .map(|(v, _)| v)
        .collect();
    assert_eq!(events_reassert, vec!["reassert", "decline", "dispel"]);

    draft
        .class_play
        .arcane
        .spells
        .insert("eff-1".into(), base_spell);
    let mut ctrl_html = String::new();
    render_control_section(&mut ctrl_html, "char-1", &draft, 3);
    assert!(ctrl_html.contains("<section id=\"control\"><h2>Spell control</h2>"));
    assert!(ctrl_html.contains("name=\"op\" value=\"control\""));
    assert!(ctrl_html.contains("name=\"op\" value=\"register\""));
    assert!(ctrl_html.contains("eff-1 · Flaming Sphere"));
    assert!(ctrl_html.contains("Save DC: 16"));
}

fn non_vancian_test_engine() -> Engine {
    let mut pack = CompiledRulePack::default();
    pack.races
        .insert("Human".into(), RaceDefinition::new("Human", "Human"));
    pack.skills.insert(
        "Truespeak".into(),
        SkillDefinition {
            id: "Truespeak".into(),
            name: "Truespeak".into(),
            type_tags: Vec::new(),
            key_stat: Some("INT".into()),
            armor_check: false,
            trained_only: true,
        },
    );

    let add_class = |pack: &mut CompiledRulePack, name: &str, magic: Option<ClassMagic>| {
        let def: ClassDefinition = serde_json::from_value(serde_json::json!({
            "id": name,
            "name": name,
            "is_prestige": false,
            "hit_die": "d8",
            "max_level": 20,
        }))
        .unwrap();
        pack.classes.insert(name.into(), def);
        let prog: ClassProgression = serde_json::from_value(serde_json::json!({
            "base_attack_bonus": [0, 1, 2, 3],
            "fortitude": [2, 3, 3, 4],
            "reflex": [0, 0, 1, 1],
            "will": [2, 3, 3, 4],
            "skill_points_per_level": 4,
            "first_level_skill_points": 16,
            "hit_die": "d8",
            "skill_multiplier": 4,
            "levels_per_feat": 3,
            "class_skills": ["Truespeak"],
        }))
        .unwrap();
        pack.progressions.insert(name.into(), prog);
        if let Some(class_magic) = magic {
            pack.entities.push(CompiledEntity {
                id: EntityId::new("35e", "test", "class", name),
                category: EntityCategory::Class,
                name: name.into(),
                type_tags: Vec::new(),
                effects: Vec::new(),
                requirements: Vec::new(),
                legacy_tags: Vec::new(),
                unsupported_tags: Vec::new(),
                source: "test".into(),
                ability_category: None,
                temporary_value: None,
                facts: BTreeMap::new(),
                traits: Default::default(),
                metadata: EntityMetadata {
                    class_magic: Some(class_magic),
                    ..Default::default()
                },
            });
        }
    };

    add_class(&mut pack, "Fighter", None);
    add_class(
        &mut pack,
        "Binder",
        Some(ClassMagic {
            pact_binding: Some(PactBindingClass {
                max_vestige_level_by_level: BTreeMap::from([("1".into(), 1), ("3".into(), 2)]),
                simultaneous_vestiges_by_level: BTreeMap::from([("1".into(), 1), ("8".into(), 2)]),
                pact_augmentations_by_level: BTreeMap::from([("2".into(), 1)]),
                soul_guardian_immunities: BTreeMap::from([("6".into(), vec!["Fear".into()])]),
            }),
            ..Default::default()
        }),
    );
    add_class(
        &mut pack,
        "Shadowcaster",
        Some(ClassMagic {
            save_dc_ability: Some("CHA".into()),
            shadow_magic: Some(ShadowMagicClass {
                ability: "INT".into(),
                fundamentals_known_by_level: BTreeMap::from([("1".into(), 3)]),
                mysteries_known_by_level: BTreeMap::from([("1".into(), 1)]),
                uses_per_mystery_by_level: BTreeMap::from([("1".into(), 1)]),
                max_mystery_level_by_level: BTreeMap::from([("1".into(), 1)]),
                grade_cast_mode: BTreeMap::from([("apprentice".into(), "arcane_spell".into())]),
            }),
            ..Default::default()
        }),
    );
    add_class(
        &mut pack,
        "Truenamer",
        Some(ClassMagic {
            save_dc_ability: Some("CHA".into()),
            truenaming: Some(TruenamingClass {
                ability: "INT".into(),
                evolving_mind_known_by_level: BTreeMap::from([("1".into(), 1)]),
                crafted_tool_known_by_level: BTreeMap::from([("4".into(), 1)]),
                perfected_map_known_by_level: BTreeMap::from([("8".into(), 1)]),
                max_level_by_lexicon_and_level: BTreeMap::from([(
                    "evolving_mind".into(),
                    BTreeMap::from([("1".into(), 1)]),
                )]),
                law_of_resistance: true,
                law_of_sequence: true,
            }),
            ..Default::default()
        }),
    );
    add_class(
        &mut pack,
        "Warblade",
        Some(ClassMagic {
            martial: Some(MartialClass {
                disciplines: vec!["Iron Heart".into(), "Diamond Mind".into()],
                prestige: false,
                levels: BTreeMap::from([(
                    "3".into(),
                    MartialLevel {
                        known: 5,
                        readied: 3,
                        stances: 1,
                        granted: 0,
                    },
                )]),
            }),
            ..Default::default()
        }),
    );
    add_class(
        &mut pack,
        "Totemist",
        Some(ClassMagic {
            incarnum: Some(IncarnumClass {
                entry_essentia: 0,
                levels: BTreeMap::from([(
                    "2".into(),
                    IncarnumLevel {
                        essentia: 2,
                        soulmelds: 3,
                        binds: 1,
                        chakras: vec!["Totem".into()],
                        totem_capacity_bonus: 1,
                    },
                )]),
                investments: BTreeMap::new(),
            }),
            ..Default::default()
        }),
    );

    pack.vestiges.insert(
        "Amon".into(),
        VestigeDefinition {
            id: "Amon".into(),
            name: "Amon".into(),
            level: 1,
            binding_dc: 20,
            sign: "Ram horns".into(),
            influence: "Prideful".into(),
            granted_abilities: vec!["Fire Breath".into(), "Darkvision".into()],
            ..Default::default()
        },
    );
    pack.mysteries.insert(
        "Steel Shadows".into(),
        MysteryDefinition {
            id: "Steel Shadows".into(),
            name: "Steel Shadows".into(),
            path: "Umbral Mind".into(),
            grade: MysteryGrade::Apprentice,
            level: 1,
            classes: vec!["Shadowcaster".into()],
            ..Default::default()
        },
    );
    pack.utterances.insert(
        "Universal Aptitude".into(),
        UtteranceDefinition {
            id: "Universal Aptitude".into(),
            name: "Universal Aptitude".into(),
            lexicon: UtteranceLexicon::EvolvingMind,
            level: 1,
            ..Default::default()
        },
    );
    for (name, disc, stance) in [
        ("Steel Wind", "Iron Heart", false),
        ("Moment of Perfect Mind", "Diamond Mind", false),
        ("Punishing Stance", "Iron Heart", true),
    ] {
        pack.maneuvers.insert(
            name.into(),
            Maneuver {
                name: name.into(),
                discipline: disc.into(),
                level: 1,
                stance,
                action: "Standard".into(),
                prerequisite_count: 0,
                teleportation: false,
                source: "ToB".into(),
            },
        );
    }
    pack.soulmelds.insert(
        "Blink Shirt".into(),
        SoulmeldDefinition {
            id: "Blink Shirt".into(),
            name: "Blink Shirt".into(),
            classes: vec!["Totemist".into()],
            chakras: vec!["Totem".into()],
            chakra_effects: BTreeMap::from([("Totem".into(), "Move-action dimension door".into())]),
            ..Default::default()
        },
    );

    Engine::new(pack)
}

fn non_vancian_draft(id: &str, class_id: &str, level: u32) -> CharacterDraft {
    let mut stats = BTreeMap::new();
    for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        stats.insert(stat.into(), 16);
    }
    let advancement = (1..=level)
        .map(|lvl| AdvancementFrame::single(lvl, class_id, lvl, 6, 0))
        .collect();
    CharacterDraft {
        id: id.into(),
        name: id.into(),
        race_id: "Human".into(),
        alignment: "TN".into(),
        stats,
        advancement,
        ..Default::default()
    }
}

#[test]
fn non_vancian_render_commit_and_character_summary_end_to_end() {
    let engine = non_vancian_test_engine();

    // 0. Standard Fighter omits both encounter non-Vancian forms and `/` summary cards.
    let fighter = non_vancian_draft("fighter-1", "Fighter", 3);
    let fighter_snap = engine.evaluate(&fighter);
    assert!(
        fighter_snap.is_available(),
        "{:?}",
        fighter_snap.diagnostics
    );
    assert!(!non_vancian_forms::has_active_subsystems(
        &fighter_snap,
        &fighter
    ));
    let mut empty_enc = String::new();
    non_vancian_forms::render(
        &mut empty_enc,
        "fighter-1",
        &fighter,
        &engine,
        &fighter_snap,
        "",
    );
    assert!(empty_enc.is_empty());
    let mut empty_home = String::new();
    render_non_vancian_summary(&mut empty_home, "fighter-1", &fighter_snap);
    assert!(empty_home.is_empty());

    // 1. Pact Binding: bind_vestige -> render -> expel_vestige.
    let mut binder = non_vancian_draft("binder-1", "Binder", 3);
    let b_snap = engine.evaluate(&binder);
    let mut b_html = String::new();
    non_vancian_forms::render(
        &mut b_html,
        "binder-1",
        &binder,
        &engine,
        &b_snap,
        "casting",
    );
    assert!(b_html.contains(r#"<section id="non-vancian">"#));
    assert!(b_html.contains(r#"name="op" value="bind_vestige""#));
    assert!(b_html.contains(r#"name="view" value="casting""#));
    assert!(b_html.contains(r#"<option value="Amon">"#));
    assert!(!b_html.contains("<script"));

    let bind_facts = apply_commit_op(
        &engine,
        &mut binder,
        &form(&[
            ("op", "bind_vestige"),
            ("vestige_id", "Amon"),
            ("d20_roll", "15"),
            ("misc_bonus", "0"),
            ("suppress_sign", "on"),
        ]),
    )
    .unwrap();
    assert!(bind_facts.iter().any(|f| f.contains("Good pact with Amon")));
    assert_eq!(binder.class_play.revision, 1);

    let b_snap_bound = engine.evaluate(&binder);
    let mut b_bound_html = String::new();
    non_vancian_forms::render(
        &mut b_bound_html,
        "binder-1",
        &binder,
        &engine,
        &b_snap_bound,
        "",
    );
    assert!(b_bound_html.contains(r#"name="op" value="expel_vestige""#));
    assert!(b_bound_html.contains("Fire Breath"));
    let mut b_home = String::new();
    render_non_vancian_summary(&mut b_home, "binder-1", &b_snap_bound);
    assert!(b_home.contains("Pact Binding"));
    assert!(b_home.contains("EBL 3"));
    assert!(b_home.contains("Amon"));

    let expel_facts = apply_commit_op(
        &engine,
        &mut binder,
        &form(&[("op", "expel_vestige"), ("vestige_id", "Amon")]),
    )
    .unwrap();
    assert!(expel_facts.iter().any(|f| f.contains("Expelled")));
    assert!(binder.class_play.non_vancian.bound_vestiges.is_empty());

    // 2. Shadow Magic: cast_mystery -> daily cap -> refresh_mysteries.
    let mut shadow = non_vancian_draft("shadow-1", "Shadowcaster", 1);
    let s_facts = apply_commit_op(
        &engine,
        &mut shadow,
        &form(&[("op", "cast_mystery"), ("mystery_id", "Steel Shadows")]),
    )
    .unwrap();
    assert!(s_facts.iter().any(|f| f.contains("Steel Shadows")));
    let s_snap = engine.evaluate(&shadow);
    let mut s_html = String::new();
    non_vancian_forms::render(&mut s_html, "shadow-1", &shadow, &engine, &s_snap, "");
    assert!(s_html.contains(r#"name="op" value="cast_mystery""#));
    assert!(s_html.contains(r#"name="op" value="refresh_mysteries""#));
    let mut s_home = String::new();
    render_non_vancian_summary(&mut s_home, "shadow-1", &s_snap);
    assert!(s_home.contains("Shadow Magic"));
    assert!(s_home.contains("1 cast today"));
    assert!(apply_commit_op(
        &engine,
        &mut shadow,
        &form(&[("op", "cast_mystery"), ("mystery_id", "Steel Shadows")]),
    )
    .is_err());
    apply_commit_op(&engine, &mut shadow, &form(&[("op", "refresh_mysteries")])).unwrap();
    assert!(shadow
        .class_play
        .non_vancian
        .mysteries_cast_today
        .is_empty());

    // 3. Truenaming: speak_utterance (Law of Resistance) -> refresh_utterances.
    let mut truenamer = non_vancian_draft("tn-1", "Truenamer", 1);
    truenamer.skills.insert("Truespeak".into(), 4.0);
    let tn_facts = apply_commit_op(
        &engine,
        &mut truenamer,
        &form(&[
            ("op", "speak_utterance"),
            ("utterance_id", "Universal Aptitude"),
            ("target_cr_or_level", "1"),
            ("d20_roll", "15"),
            ("misc_bonus", "0"),
        ]),
    )
    .unwrap();
    assert!(tn_facts.iter().any(|f| f.contains("+2 DC")));
    let tn_snap = engine.evaluate(&truenamer);
    let mut tn_html = String::new();
    non_vancian_forms::render(&mut tn_html, "tn-1", &truenamer, &engine, &tn_snap, "");
    assert!(tn_html.contains(r#"name="op" value="speak_utterance""#));
    assert!(tn_html.contains(r#"name="op" value="refresh_utterances""#));
    assert!(tn_html.contains("+2 DC"));
    let mut tn_home = String::new();
    render_non_vancian_summary(&mut tn_home, "tn-1", &tn_snap);
    assert!(tn_home.contains("Truenaming"));
    assert!(tn_home.contains("1 spoken"));
    apply_commit_op(
        &engine,
        &mut truenamer,
        &form(&[("op", "refresh_utterances")]),
    )
    .unwrap();
    assert!(truenamer
        .class_play
        .non_vancian
        .utterances_spoken_today
        .is_empty());

    // 4. Martial Adepts: ready_maneuvers -> switch_stance -> initiate_maneuver -> recover_maneuvers.
    let mut warblade = non_vancian_draft("wb-1", "Warblade", 3);
    apply_commit_op(
        &engine,
        &mut warblade,
        &form(&[
            ("op", "ready_maneuvers"),
            ("maneuvers", "Steel Wind; Moment of Perfect Mind"),
        ]),
    )
    .unwrap();
    apply_commit_op(
        &engine,
        &mut warblade,
        &form(&[("op", "switch_stance"), ("stance_name", "Punishing Stance")]),
    )
    .unwrap();
    apply_commit_op(
        &engine,
        &mut warblade,
        &form(&[("op", "initiate_maneuver"), ("maneuver_name", "Steel Wind")]),
    )
    .unwrap();
    let wb_snap = engine.evaluate(&warblade);
    let mut wb_html = String::new();
    non_vancian_forms::render(&mut wb_html, "wb-1", &warblade, &engine, &wb_snap, "");
    for op in [
        "ready_maneuvers",
        "initiate_maneuver",
        "recover_maneuvers",
        "switch_stance",
    ] {
        assert!(wb_html.contains(&format!(r#"name="op" value="{op}""#)));
    }
    assert!(wb_html.contains("Expended"));
    let mut wb_home = String::new();
    render_non_vancian_summary(&mut wb_home, "wb-1", &wb_snap);
    assert!(wb_home.contains("Martial Adepts"));
    assert!(wb_home.contains("Punishing Stance"));
    apply_commit_op(
        &engine,
        &mut warblade,
        &form(&[("op", "recover_maneuvers"), ("maneuver_name", "Steel Wind")]),
    )
    .unwrap();
    assert!(warblade
        .class_play
        .non_vancian
        .martial_expended_maneuvers
        .is_empty());
    apply_commit_op(
        &engine,
        &mut warblade,
        &form(&[("op", "recover_maneuvers")]),
    )
    .unwrap();

    // 5. Magic of Incarnum: shape_soulmeld -> bind_chakra -> invest_essentia -> unshape_soulmelds.
    let mut totemist = non_vancian_draft("tot-1", "Totemist", 2);
    apply_commit_op(
        &engine,
        &mut totemist,
        &form(&[("op", "shape_soulmeld"), ("soulmeld_id", "Blink Shirt")]),
    )
    .unwrap();
    apply_commit_op(
        &engine,
        &mut totemist,
        &form(&[
            ("op", "bind_chakra"),
            ("soulmeld_id", "Blink Shirt"),
            ("chakra", "Totem"),
        ]),
    )
    .unwrap();
    apply_commit_op(
        &engine,
        &mut totemist,
        &form(&[
            ("op", "invest_essentia"),
            ("target", "Blink Shirt"),
            ("points", "1"),
        ]),
    )
    .unwrap();
    let inc_snap = engine.evaluate(&totemist);
    let mut inc_html = String::new();
    non_vancian_forms::render(&mut inc_html, "tot-1", &totemist, &engine, &inc_snap, "");
    for op in [
        "shape_soulmeld",
        "bind_chakra",
        "invest_essentia",
        "unshape_soulmelds",
    ] {
        assert!(inc_html.contains(&format!(r#"name="op" value="{op}""#)));
    }
    assert!(inc_html.contains("Blink Shirt"));
    let mut inc_home = String::new();
    render_non_vancian_summary(&mut inc_home, "tot-1", &inc_snap);
    assert!(inc_home.contains("Magic of Incarnum"));
    assert!(inc_home.contains("Essentia 1/2"));
    apply_commit_op(
        &engine,
        &mut totemist,
        &form(&[("op", "unshape_soulmelds")]),
    )
    .unwrap();
    assert!(totemist
        .class_play
        .non_vancian
        .incarnum_shaped_soulmelds
        .is_empty());

    // 6. XSS escaping on persisted untrusted strings in both encounter forms & `/` summary.
    let mut xss_binder = non_vancian_draft("xss-1", "Binder", 3);
    xss_binder
        .class_play
        .non_vancian
        .bound_vestiges
        .push(BoundVestige {
            vestige_id: r#"<script>alert('xss')</script>"#.into(),
            binding_check: 15,
            pact_quality: PactQuality::Poor,
            sign_shown: true,
            ability_cooldowns: BTreeMap::new(),
        });
    let xss_snap = engine.evaluate(&xss_binder);
    let mut xss_enc = String::new();
    non_vancian_forms::render(&mut xss_enc, "xss-1", &xss_binder, &engine, &xss_snap, "");
    assert!(!xss_enc.contains("<script>"));
    assert!(xss_enc.contains("&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;"));
    let mut xss_home = String::new();
    render_non_vancian_summary(&mut xss_home, "xss-1", &xss_snap);
    assert!(!xss_home.contains("<script>"));
    assert!(xss_home.contains("&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;"));
}

#[test]
fn apply_commit_op_preserves_typed_engine_error_and_decision_status_banner() {
    use pcgen_core::build::DecisionStatus;
    use pcgen_engine::EngineError;

    let engine = Engine::new(CompiledRulePack::default());
    let mut draft = CharacterDraft::default();

    // Direct AirControlOp errors preserve typed EngineError variants + DecisionStatus.
    let air_err = apply_commit_op(
        &engine,
        &mut draft,
        &form(&[
            ("op", "air_manage"),
            ("operation", "unknown_op"),
            ("target", "elem"),
            ("rounds", "1"),
        ]),
    )
    .unwrap_err();
    assert!(matches!(
        air_err.engine_error(),
        Some(EngineError::RuleFailure(_))
    ));
    assert_eq!(air_err.decision_status(), DecisionStatus::Failed);

    let ctrl_err = apply_commit_op(
        &engine,
        &mut draft,
        &form(&[
            ("op", "control"),
            ("effect", "no-such-effect"),
            ("event", "dispel"),
        ]),
    )
    .unwrap_err();
    assert!(matches!(
        ctrl_err.engine_error(),
        Some(EngineError::InvalidInput(_))
    ));
    assert_eq!(ctrl_err.decision_status(), DecisionStatus::Failed);

    // Delegated consolidated detection cone route preserves EngineError::RuleFailure.
    let detect_err = apply_commit_op(
        &engine,
        &mut draft,
        &form(&[
            ("op", "paladin_detect_injury"),
            ("index", "0"),
            ("die", "10"),
        ]),
    )
    .unwrap_err();
    assert!(matches!(
        detect_err.engine_error(),
        Some(EngineError::RuleFailure(_))
    ));
    assert_eq!(detect_err.decision_status(), DecisionStatus::Failed);

    // Delegated consolidated psionic aura/mantle route preserves typed EngineError.
    let psionic_err = apply_commit_op(
        &engine,
        &mut draft,
        &form(&[
            ("op", "consumption_wound_reaction"),
            ("damage_event", "0"),
            ("source", "combat log"),
            ("actual_immediate_trigger", "on"),
        ]),
    )
    .unwrap_err();
    assert!(psionic_err.engine_error().is_some());
    assert_eq!(psionic_err.decision_status(), DecisionStatus::Failed);

    // Form-level input validation preserves InvalidField with unified Failed / InvalidInput badge.
    let form_err = apply_commit_op(&engine, &mut draft, &BTreeMap::new()).unwrap_err();
    assert!(form_err.engine_error().is_none());
    assert_eq!(form_err, FormError::InvalidField("Missing op".into()));
    assert_eq!(form_err.decision_status(), DecisionStatus::Failed);
    assert_eq!(form_err.notice_badge(), NoticeBadge::InvalidInput);
    assert_eq!(form_err, "Missing op");

    // UI notice renders structured DecisionStatus badge directly when provided.
    let mut banner = String::new();
    crate::ui::notice_with_status(
        &mut banner,
        "Not recorded: custom text",
        true,
        Some(DecisionStatus::NeedsRuling),
    );
    assert!(banner.contains(r#"<span class="decision NeedsRuling">Needs ruling</span>"#));
    let mut flash_banner = String::new();
    let flash_entry = crate::flash::FlashEntry::from_form_error("Not recorded", &form_err);
    crate::ui::notice_flash(&mut flash_banner, &flash_entry);
    assert!(flash_banner.contains(r#"<span class="decision Failed">Invalid input</span>"#));
    let mut err_banner = String::new();
    crate::ui::notice_form_error(&mut err_banner, &FormError::conflict("Stale form"));
    assert!(err_banner.contains(r#"<span class="decision Failed">Conflict</span>"#));
}
