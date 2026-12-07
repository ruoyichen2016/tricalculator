//! Unit tests for strongly-typed `ClassResourceOp` deserialization, error handling,
//! and typed HTML form payload parsing.

use super::casting_tapestry::{
    AdvanceClassForm, CastingTapestryOp, ClassAbilityForm, DismissIlluminationForm,
    GrappledCastingForm, MagicDomainScrollRegisterForm, RefreshForm,
};
use super::delegated::{DelegatedOp, TrackingDelegatedOp};
use super::divine_paladin::{
    ClericPreparationKindsForm, DivinePaladinOp, FavoredSoulAlternativeFeatForm,
    PaladinMountBindForm, PaladinMountCallForm,
};
use super::familiars_spells::{
    ConfusionApproachForm, ConfusionFleeForm, FamiliarMasterBaseSavesForm, FamiliarsSpellsOp,
};
use super::martial_stealth::{
    MartialStealthOp, NativeInitiativeForm, RegisterTrapForm, ScoutBattleSaveBindForm,
    SwashbucklerDodgeDefenseForm,
};
use super::ops::{parse_op, ClassResourceOp};
use super::psionics_mantles::{
    DivineMindResistanceBaselineForm, ExternalPsionicFocusForm, LurkPowerLearnForm,
    PsionicFocusGainForm, PsionicReserveRecordForm, PsionicsMantlesOp,
};
use super::serde_form::{
    deserialize_form, magic_aura_facts, parse_targets, roll, spelleater_consumption,
};
use super::spelltheft_detection::{
    LingeringMagicAuraForm, SpelleaterRestorationForm, SpelltheftDetectionOp,
    SpelltheftWillingForm, SpellthiefDetectStudyForm,
};
use super::warlock_draconic::{
    BrimstoneBurningForm, CursedBlowCompleteForm, DarkCompanionMoveForm,
    ExternalFrightfulPresenceForm, WarlockDraconicOp,
};
use super::wu_jen_casting::{
    OneRoundCompleteForm, OneRoundHailStartForm, WatchfulSpiritInitiativeForm,
    WuJenBookCapacityForm, WuJenCastingOp,
};
use crate::forms::{FormError, NoticeBadge};
use pcgen_core::magic::{ArmorWeight, MantleElement, ShieldWeight};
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
        ("revision", "42"),
        ("view", "casting"),
        ("op", op),
    ])
}

const TRACKING_OPS: &[(&str, TrackingDelegatedOp)] = &[
    (
        "scout_flawless_stride",
        TrackingDelegatedOp::ScoutFlawlessStride,
    ),
    ("tracking", TrackingDelegatedOp::Tracking),
    ("trail_presence", TrackingDelegatedOp::TrailPresence),
    ("hide_opposed", TrackingDelegatedOp::HideOpposed),
    ("hide_eligibility", TrackingDelegatedOp::HideEligibility),
    ("undergrowth", TrackingDelegatedOp::Undergrowth),
    ("age_transition", TrackingDelegatedOp::AgeTransition),
];

const DELEGATED_OPS: &[(&str, DelegatedOp)] = &[
    ("hinder_land_profile", DelegatedOp::HinderLandProfile),
    ("hinder_queue", DelegatedOp::HinderQueue),
    ("hinder_clear", DelegatedOp::HinderClear),
    ("hinder_land_move", DelegatedOp::HinderLandMove),
    ("dazzling_strike_queue", DelegatedOp::DazzlingStrikeQueue),
    ("dazzling_strike_clear", DelegatedOp::DazzlingStrikeClear),
    ("ring_the_ear_queue", DelegatedOp::RingTheEarQueue),
    ("ring_the_ear_clear", DelegatedOp::RingTheEarClear),
    ("native_power_manifest", DelegatedOp::NativePowerManifest),
    (
        "native_power_suppression",
        DelegatedOp::NativePowerSuppression,
    ),
    ("native_power_dismiss", DelegatedOp::NativePowerDismiss),
    ("painful_strike_target", DelegatedOp::PainfulStrikeTarget),
    ("painful_strike_queue", DelegatedOp::PainfulStrikeQueue),
    ("painful_strike_clear", DelegatedOp::PainfulStrikeClear),
    ("lacerate_hands", DelegatedOp::LacerateHands),
    ("lacerate_queue", DelegatedOp::LacerateQueue),
    ("lacerate_clear", DelegatedOp::LacerateClear),
    ("lacerate_pickup", DelegatedOp::LaceratePickup),
    ("burning_link_record", DelegatedOp::BurningLinkRecord),
    ("burning_link_end", DelegatedOp::BurningLinkEnd),
    ("burning_link_queue", DelegatedOp::BurningLinkQueue),
    ("burning_link_clear", DelegatedOp::BurningLinkClear),
    ("weaken_heart_queue", DelegatedOp::WeakenHeartQueue),
    ("weaken_heart_clear", DelegatedOp::WeakenHeartClear),
    ("weaken_heart_check", DelegatedOp::WeakenHeartCheck),
    ("shuriken_stock", DelegatedOp::ShurikenStock),
    ("shuriken_attack", DelegatedOp::ShurikenAttack),
    (
        "shuriken_external_throw",
        DelegatedOp::ShurikenExternalThrow,
    ),
    ("shuriken_recover", DelegatedOp::ShurikenRecover),
    ("flurry_of_throws", DelegatedOp::FlurryOfThrows),
    ("attack_ward_record", DelegatedOp::AttackWardRecord),
    ("attack_ward_end", DelegatedOp::AttackWardEnd),
    ("five_foot_step", DelegatedOp::FiveFootStep),
    (
        "ordinary_defensive_queue",
        DelegatedOp::OrdinaryDefensiveQueue,
    ),
    (
        "ordinary_defensive_clear",
        DelegatedOp::OrdinaryDefensiveClear,
    ),
    ("ordinary_injury_queue", DelegatedOp::OrdinaryInjuryQueue),
    ("ordinary_injury_clear", DelegatedOp::OrdinaryInjuryClear),
    (
        "ordinary_distraction_queue",
        DelegatedOp::OrdinaryDistractionQueue,
    ),
    (
        "ordinary_distraction_clear",
        DelegatedOp::OrdinaryDistractionClear,
    ),
    ("repose_declare", DelegatedOp::ReposeDeclare),
    ("repose_clear", DelegatedOp::ReposeClear),
    (
        "consumption_wound_reaction",
        DelegatedOp::ConsumptionWoundReaction,
    ),
    ("pain_mantle_activate", DelegatedOp::PainMantleActivate),
    ("loyal_death_declare", DelegatedOp::LoyalDeathDeclare),
    ("loyal_death_spell", DelegatedOp::LoyalDeathSpell),
    ("loyal_death_redirect", DelegatedOp::LoyalDeathRedirect),
    ("loyal_death_order", DelegatedOp::LoyalDeathOrder),
    ("loyal_death_clear", DelegatedOp::LoyalDeathClear),
    ("loyal_death_settle", DelegatedOp::LoyalDeathSettle),
    ("fate_mantle_check", DelegatedOp::FateMantleCheck),
    ("fate_mantle_melee_queue", DelegatedOp::FateMantleMeleeQueue),
    ("fate_mantle_melee_clear", DelegatedOp::FateMantleMeleeClear),
    (
        "fate_concentration_queue",
        DelegatedOp::FateConcentrationQueue,
    ),
    (
        "fate_concentration_clear",
        DelegatedOp::FateConcentrationClear,
    ),
    ("fate_mental_check", DelegatedOp::FateMentalCheck),
    ("sunder_register", DelegatedOp::SunderRegister),
    (
        "sunder_defending_weapon",
        DelegatedOp::SunderDefendingWeapon,
    ),
    ("sunder_attack", DelegatedOp::SunderAttack),
    ("fate_campaign_day", DelegatedOp::FateCampaignDay),
    ("fate_aura_queue", DelegatedOp::FateAuraQueue),
    ("fate_aura_cancel", DelegatedOp::FateAuraCancel),
    (
        "power_manifester_register",
        DelegatedOp::PowerManifesterRegister,
    ),
    (
        "manifestation_power_register",
        DelegatedOp::ManifestationPowerRegister,
    ),
    ("paid_power_attempt", DelegatedOp::PaidPowerAttempt),
    ("corruption_aura_queue", DelegatedOp::CorruptionAuraQueue),
    ("corruption_aura_clear", DelegatedOp::CorruptionAuraClear),
    (
        "corruption_sla_materialize",
        DelegatedOp::CorruptionSlaMaterialize,
    ),
    (
        "writing_reconstruction_begin",
        DelegatedOp::WritingReconstructionBegin,
    ),
    (
        "writing_reconstruction_abandon",
        DelegatedOp::WritingReconstructionAbandon,
    ),
    ("writing_register", DelegatedOp::WritingRegister),
    ("writing_decipher", DelegatedOp::WritingDecipher),
    ("writing_study_begin", DelegatedOp::WritingStudyBegin),
    ("writing_study_complete", DelegatedOp::WritingStudyComplete),
    ("writing_study_abandon", DelegatedOp::WritingStudyAbandon),
    ("writing_ink_supply", DelegatedOp::WritingInkSupply),
    (
        "writing_inscription_begin",
        DelegatedOp::WritingInscriptionBegin,
    ),
    (
        "writing_inscription_abandon",
        DelegatedOp::WritingInscriptionAbandon,
    ),
    ("monk_load", DelegatedOp::MonkLoad),
    ("deflect_arrows", DelegatedOp::DeflectArrows),
    ("stunning_fist_declare", DelegatedOp::StunningFistDeclare),
    ("monk_flurry", DelegatedOp::MonkFlurry),
    ("empty_body_shunt", DelegatedOp::EmptyBodyShunt),
    ("actor_plane", DelegatedOp::ActorPlane),
    ("empty_body_start", DelegatedOp::EmptyBodyStart),
    ("empty_body_end", DelegatedOp::EmptyBodyEnd),
    ("monk_communication", DelegatedOp::MonkCommunication),
    ("abundant_step", DelegatedOp::AbundantStep),
    ("palm_declare", DelegatedOp::PalmDeclare),
    ("palm_blow", DelegatedOp::PalmBlow),
    ("palm_trigger", DelegatedOp::PalmTrigger),
    ("combat_weapon", DelegatedOp::CombatWeapon),
    ("combat_dr", DelegatedOp::CombatDr),
    ("combat_power_attack", DelegatedOp::CombatPowerAttack),
    ("combat_stench_sr", DelegatedOp::CombatStenchSr),
    ("combat_stench", DelegatedOp::CombatStench),
    ("tactical_facts", DelegatedOp::TacticalFacts),
    ("tactical_attack_event", DelegatedOp::TacticalAttackEvent),
    ("tactical_touch", DelegatedOp::TacticalTouch),
    (
        "tactical_object_contact",
        DelegatedOp::TacticalObjectContact,
    ),
    ("tactical_channel", DelegatedOp::TacticalChannel),
    ("melee_weapon_attack", DelegatedOp::MeleeWeaponAttack),
    ("necro_order", DelegatedOp::NecroOrder),
    ("necro_spell", DelegatedOp::NecroSpell),
    ("necro_rebuild", DelegatedOp::NecroRebuild),
    ("necro_facts", DelegatedOp::NecroFacts),
    ("necro_arm_disease", DelegatedOp::NecroArmDisease),
    ("necro_arm_drain", DelegatedOp::NecroArmDrain),
    ("necro_disease_day", DelegatedOp::NecroDiseaseDay),
    ("necro_cure", DelegatedOp::NecroCure),
    ("necro_recover", DelegatedOp::NecroRecover),
    ("necro_bolster", DelegatedOp::NecroBolster),
    ("necro_focus", DelegatedOp::NecroFocus),
    ("necro_external_turning", DelegatedOp::NecroExternalTurning),
    ("necro_dispel_turning", DelegatedOp::NecroDispelTurning),
    ("necro_turn", DelegatedOp::NecroTurn),
    ("necro_rebuke", DelegatedOp::NecroRebuke),
    ("necro_release", DelegatedOp::NecroRelease),
    ("favored_spirits_begin", DelegatedOp::FavoredSpiritsBegin),
    (
        "favored_spirits_complete",
        DelegatedOp::FavoredSpiritsComplete,
    ),
    ("favored_spirits_injury", DelegatedOp::FavoredSpiritsInjury),
    ("favored_spirits_manage", DelegatedOp::FavoredSpiritsManage),
    ("native_xp_initialize", DelegatedOp::NativeXpInitialize),
    ("native_xp_change", DelegatedOp::NativeXpChange),
    ("native_xp_rebind", DelegatedOp::NativeXpRebind),
    ("paladin_detect_start", DelegatedOp::PaladinDetectStart),
    ("paladin_detect_study", DelegatedOp::PaladinDetectStudy),
    ("paladin_detect_injury", DelegatedOp::PaladinDetectInjury),
    ("paladin_detect_end", DelegatedOp::PaladinDetectEnd),
    ("paladin_evil_residual", DelegatedOp::PaladinEvilResidual),
    (
        "spirit_meditation_begin",
        DelegatedOp::SpiritMeditationBegin,
    ),
    (
        "spirit_meditation_complete",
        DelegatedOp::SpiritMeditationComplete,
    ),
    (
        "spirit_meditation_interrupt",
        DelegatedOp::SpiritMeditationInterrupt,
    ),
    ("spirit_recovery", DelegatedOp::SpiritRecovery),
    ("spirit_chastise", DelegatedOp::SpiritChastise),
    ("spirit_follow_guide", DelegatedOp::SpiritFollowGuide),
    (
        "spirit_ghost_warrior_touch",
        DelegatedOp::SpiritGhostWarriorTouch,
    ),
    (
        "spirit_ghost_warrior_weapon",
        DelegatedOp::SpiritGhostWarriorWeapon,
    ),
    (
        "spirit_form_suppression",
        DelegatedOp::SpiritFormSuppression,
    ),
    ("spirit_form_move", DelegatedOp::SpiritFormMove),
    (
        "spirit_form_materialize",
        DelegatedOp::SpiritFormMaterialize,
    ),
    ("spirit_form_spell_check", DelegatedOp::SpiritFormSpellCheck),
    ("spirit_form_touch", DelegatedOp::SpiritFormTouch),
    ("spirit_form_activate", DelegatedOp::SpiritFormActivate),
    ("spirit_form_end", DelegatedOp::SpiritFormEnd),
    ("spirit_possession_end", DelegatedOp::SpiritPossessionEnd),
    (
        "spirit_possession_record",
        DelegatedOp::SpiritPossessionRecord,
    ),
    ("spirit_exorcism", DelegatedOp::SpiritExorcism),
    ("spirit_external_death", DelegatedOp::SpiritExternalDeath),
    ("spirit_recall", DelegatedOp::SpiritRecall),
    (
        "spirit_affliction_origin",
        DelegatedOp::SpiritAfflictionOrigin,
    ),
    (
        "spirit_guide_class_assign",
        DelegatedOp::SpiritGuideClassAssign,
    ),
    (
        "spirit_guide_class_resume",
        DelegatedOp::SpiritGuideClassResume,
    ),
    (
        "spirit_guide_suppression",
        DelegatedOp::SpiritGuideSuppression,
    ),
    ("spirit_detect_dispel", DelegatedOp::SpiritDetectDispel),
    ("spirit_guide_resume", DelegatedOp::SpiritGuideResume),
    ("spirit_guide_detect", DelegatedOp::SpiritGuideDetect),
    ("spirit_detect_start", DelegatedOp::SpiritDetectStart),
    ("spirit_detect_study", DelegatedOp::SpiritDetectStudy),
    ("spirit_detect_injury", DelegatedOp::SpiritDetectInjury),
    ("spirit_detect_end", DelegatedOp::SpiritDetectEnd),
    ("spirit_detect_residual", DelegatedOp::SpiritDetectResidual),
    ("spirit_warding_dispel", DelegatedOp::SpiritWardingDispel),
    ("spirit_warding_begin", DelegatedOp::SpiritWardingBegin),
    (
        "spirit_warding_complete",
        DelegatedOp::SpiritWardingComplete,
    ),
    (
        "spirit_warding_interrupt",
        DelegatedOp::SpiritWardingInterrupt,
    ),
    ("spirit_warding_injury", DelegatedOp::SpiritWardingInjury),
    ("spirit_warding_path", DelegatedOp::SpiritWardingPath),
    ("spirit_warding_manage", DelegatedOp::SpiritWardingManage),
    (
        "spirit_circle_save_baseline",
        DelegatedOp::SpiritCircleSaveBaseline,
    ),
    (
        "spirit_circle_ac_baseline",
        DelegatedOp::SpiritCircleAcBaseline,
    ),
    ("spirit_blessing_dispel", DelegatedOp::SpiritBlessingDispel),
    ("spirit_blessing_begin", DelegatedOp::SpiritBlessingBegin),
    (
        "spirit_blessing_complete",
        DelegatedOp::SpiritBlessingComplete,
    ),
    (
        "spirit_blessing_interrupt",
        DelegatedOp::SpiritBlessingInterrupt,
    ),
    ("spirit_blessing_injury", DelegatedOp::SpiritBlessingInjury),
    ("spirit_blessing_manage", DelegatedOp::SpiritBlessingManage),
    (
        "spirit_blessing_ac_baseline",
        DelegatedOp::SpiritBlessingAcBaseline,
    ),
    (
        "spirit_blessing_save_baseline",
        DelegatedOp::SpiritBlessingSaveBaseline,
    ),
    (
        "spirit_category_evidence",
        DelegatedOp::SpiritCategoryEvidence,
    ),
    ("samurai_kiai", DelegatedOp::SamuraiKiai),
    (
        "samurai_blade_initialize",
        DelegatedOp::SamuraiBladeInitialize,
    ),
    ("samurai_draw", DelegatedOp::SamuraiDraw),
    ("samurai_sheathe", DelegatedOp::SamuraiSheathe),
    ("samurai_daisho", DelegatedOp::SamuraiDaisho),
    ("samurai_dishonor", DelegatedOp::SamuraiDishonor),
    ("samurai_atonement", DelegatedOp::SamuraiAtonement),
    (
        "samurai_prestige_permission",
        DelegatedOp::SamuraiPrestigePermission,
    ),
    ("samurai_staredown", DelegatedOp::SamuraiStaredown),
    ("samurai_blade_draw", DelegatedOp::SamuraiBladeDraw),
    ("samurai_presence", DelegatedOp::SamuraiPresence),
    ("hexblade_curse", DelegatedOp::HexbladeCurse),
    ("hexblade_curse_remove", DelegatedOp::HexbladeCurseRemove),
    ("hexblade_unluck", DelegatedOp::HexbladeUnluck),
    ("favored_enemy_skill", DelegatedOp::FavoredEnemySkill),
    ("actor_subtypes", DelegatedOp::ActorSubtypes),
    ("ascetic_mage_empower", DelegatedOp::AsceticMageEmpower),
    (
        "wild_shape_forced_return",
        DelegatedOp::WildShapeForcedReturn,
    ),
    ("companion_shared_end", DelegatedOp::CompanionSharedEnd),
    ("druid_fall", DelegatedOp::DruidFall),
    ("druid_atonement", DelegatedOp::DruidAtonement),
    ("druid_equipment_use", DelegatedOp::DruidEquipmentUse),
    (
        "druid_equipment_violation",
        DelegatedOp::DruidEquipmentViolation,
    ),
    (
        "animal_companion_synchronize",
        DelegatedOp::AnimalCompanionSynchronize,
    ),
    (
        "animal_companion_enchantment_save",
        DelegatedOp::AnimalCompanionEnchantmentSave,
    ),
    (
        "animal_companion_handle",
        DelegatedOp::AnimalCompanionHandle,
    ),
    (
        "animal_companion_ceremony_interrupt",
        DelegatedOp::AnimalCompanionCeremonyInterrupt,
    ),
    ("thousand_faces_change", DelegatedOp::ThousandFacesChange),
    ("thousand_faces_end", DelegatedOp::ThousandFacesEnd),
    ("wild_shape_attacks", DelegatedOp::WildShapeAttacks),
    ("wild_shape_start", DelegatedOp::WildShapeStart),
    ("wild_shape_end", DelegatedOp::WildShapeEnd),
    ("knight_loyalty_lucky", DelegatedOp::KnightLoyaltyLucky),
    ("knight_rally_presence", DelegatedOp::KnightRallyPresence),
    ("knight_rally_record", DelegatedOp::KnightRallyRecord),
    ("knight_rally_retry", DelegatedOp::KnightRallyRetry),
    ("knight_call_battle", DelegatedOp::KnightCallBattle),
    ("knight_code_violation", DelegatedOp::KnightCodeViolation),
    ("knight_loyalty_record", DelegatedOp::KnightLoyaltyRecord),
    ("knight_loyalty_native", DelegatedOp::KnightLoyaltyNative),
    (
        "knight_loyalty_external",
        DelegatedOp::KnightLoyaltyExternal,
    ),
    ("knight_land_movement", DelegatedOp::KnightLandMovement),
    (
        "knight_land_movement_clear",
        DelegatedOp::KnightLandMovementClear,
    ),
    ("knight_shield_block", DelegatedOp::KnightShieldBlock),
    ("knight_foe_turn", DelegatedOp::KnightFoeTurn),
    ("knight_foe_turn_end", DelegatedOp::KnightFoeTurnEnd),
    ("knight_ac", DelegatedOp::KnightAc),
    ("knight_terrain", DelegatedOp::KnightTerrain),
    ("knight_land_path", DelegatedOp::KnightLandPath),
    ("knight_path_plan", DelegatedOp::KnightPathPlan),
    ("knight_vigilant", DelegatedOp::KnightVigilant),
    ("spirit_form_weapon_zero", DelegatedOp::SpiritFormWeaponZero),
    (
        "spirit_form_weapon_defense",
        DelegatedOp::SpiritFormWeaponDefense,
    ),
    ("shield_ally_activate", DelegatedOp::ShieldAllyActivate),
    ("shield_ally_end_turn", DelegatedOp::ShieldAllyEndTurn),
    ("shield_ally_commit", DelegatedOp::ShieldAllyCommit),
    ("record_riding_mount", DelegatedOp::RecordRidingMount),
    ("incoming_weapon_hit", DelegatedOp::IncomingWeaponHit),
    (
        "mounted_combat_reaction",
        DelegatedOp::MountedCombatReaction,
    ),
    (
        "incoming_weapon_cancelled_close",
        DelegatedOp::IncomingWeaponCancelledClose,
    ),
    ("incoming_weapon_damage", DelegatedOp::IncomingWeaponDamage),
    (
        "heroics_hearing_resumed",
        DelegatedOp::HeroicsHearingResumed,
    ),
    ("heroics_hearing_ended", DelegatedOp::HeroicsHearingEnded),
    ("heroics_start", DelegatedOp::HeroicsStart),
    ("heroics_stop", DelegatedOp::HeroicsStop),
    ("bard_suggestion", DelegatedOp::BardSuggestion),
    (
        "bard_suggestion_restored_sr",
        DelegatedOp::BardSuggestionRestoredSr,
    ),
    (
        "bard_suggestion_complete",
        DelegatedOp::BardSuggestionComplete,
    ),
    ("fascinate_threat", DelegatedOp::FascinateThreat),
    ("fascinate_start", DelegatedOp::FascinateStart),
    ("fascinate_maintain", DelegatedOp::FascinateMaintain),
    ("countersong_stop", DelegatedOp::CountersongStop),
    ("countersong_retry", DelegatedOp::CountersongRetry),
    ("countersong_round", DelegatedOp::CountersongRound),
    ("competence_start", DelegatedOp::CompetenceStart),
    ("competence_maintain", DelegatedOp::CompetenceMaintain),
    ("competence_check", DelegatedOp::CompetenceCheck),
    ("courage_start", DelegatedOp::CourageStart),
    ("courage_stop", DelegatedOp::CourageStop),
    ("courage_listener", DelegatedOp::CourageListener),
    ("save_morale_included", DelegatedOp::SaveMoraleIncluded),
    (
        "greatness_hearing_ended",
        DelegatedOp::GreatnessHearingEnded,
    ),
    ("greatness_competence", DelegatedOp::GreatnessCompetence),
    ("greatness_start", DelegatedOp::GreatnessStart),
    ("greatness_stop", DelegatedOp::GreatnessStop),
    ("bard_concentration", DelegatedOp::BardConcentration),
    ("freedom_release", DelegatedOp::FreedomRelease),
    ("freedom_start", DelegatedOp::FreedomStart),
    ("freedom_maintain", DelegatedOp::FreedomMaintain),
    ("freedom_stop", DelegatedOp::FreedomStop),
    ("skill_total", DelegatedOp::SkillTotal),
    ("defensive_roll", DelegatedOp::DefensiveRoll),
    ("paladin_smite", DelegatedOp::PaladinSmite),
    ("wild_empathy", DelegatedOp::WildEmpathy),
    ("bardic_knowledge", DelegatedOp::BardicKnowledge),
    ("dragon_vitality", DelegatedOp::DragonVitality),
    ("dragon_commune_begin", DelegatedOp::DragonCommuneBegin),
    (
        "dragon_commune_distraction",
        DelegatedOp::DragonCommuneDistraction,
    ),
    (
        "dragon_commune_maintain",
        DelegatedOp::DragonCommuneMaintain,
    ),
    ("dragon_commune_injury", DelegatedOp::DragonCommuneInjury),
    ("dragon_commune_end", DelegatedOp::DragonCommuneEnd),
    ("dragon_commune_answer", DelegatedOp::DragonCommuneAnswer),
    ("resolve_feature", DelegatedOp::ResolveFeature),
    ("combat_facts", DelegatedOp::CombatFacts),
    ("end_rage", DelegatedOp::EndRage),
    ("ability_time", DelegatedOp::AbilityTime),
    ("end_ability_encounter", DelegatedOp::EndAbilityEncounter),
    ("scene_actor", DelegatedOp::SceneActor),
    ("register_trigger", DelegatedOp::RegisterTrigger),
    ("use_trigger", DelegatedOp::UseTrigger),
    ("register_preset", DelegatedOp::RegisterPreset),
    ("save_defenses", DelegatedOp::SaveDefenses),
    ("resolve_defenses", DelegatedOp::ResolveDefenses),
    ("save_health", DelegatedOp::SaveHealth),
    ("advance_effect", DelegatedOp::AdvanceEffect),
    ("dying_turn", DelegatedOp::DyingTurn),
    ("environmental_check", DelegatedOp::EnvironmentalCheck),
    ("rest_armor_fatigue", DelegatedOp::RestArmorFatigue),
    ("sleep_armor", DelegatedOp::SleepArmor),
    ("hard_ground_fall", DelegatedOp::HardGroundFall),
    ("damage_concentration", DelegatedOp::DamageConcentration),
];

const DIRECT_OPS: &[(&str, ClassResourceOp)] = &[
    (
        "one_round_hail_start",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::OneRoundHailStart),
    ),
    (
        "one_round_injury",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::OneRoundInjury),
    ),
    (
        "one_round_distraction",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::OneRoundDistraction),
    ),
    (
        "one_round_spell_distraction",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::OneRoundSpellDistraction),
    ),
    (
        "one_round_complete",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::OneRoundComplete),
    ),
    (
        "one_round_end",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::OneRoundEnd),
    ),
    (
        "hail_area_allocate",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::HailAreaAllocate),
    ),
    (
        "wu_jen_book_access",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::WuJenBookAccess),
    ),
    (
        "wu_jen_book_capacity",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::WuJenBookCapacity),
    ),
    (
        "guardian_spirit_queue",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::GuardianSpiritQueue),
    ),
    (
        "guardian_spirit_clear",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::GuardianSpiritClear),
    ),
    (
        "guardian_spirit_poison_queue",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::GuardianSpiritPoisonQueue),
    ),
    (
        "guardian_spirit_slippery_queue",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::GuardianSpiritSlipperyQueue),
    ),
    (
        "guardian_spirit_negative_level_queue",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::GuardianSpiritNegativeLevelQueue),
    ),
    (
        "guardian_spirit_disease_queue",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::GuardianSpiritDiseaseQueue),
    ),
    (
        "wu_jen_taboo_breach",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::WuJenTabooBreach),
    ),
    (
        "wu_jen_extra_taboo_breach",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::WuJenExtraTabooBreach),
    ),
    (
        "watchful_spirit_initiative",
        ClassResourceOp::WuJenCasting(WuJenCastingOp::WatchfulSpiritInitiative),
    ),
    (
        "dismiss_native_illumination",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::DismissNativeIllumination),
    ),
    (
        "cast_record",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::CastRecord),
    ),
    (
        "refresh",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::Refresh),
    ),
    (
        "advance_class",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::AdvanceClass),
    ),
    (
        "ability",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::Ability),
    ),
    (
        "metamagic_use",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::MetamagicUse),
    ),
    (
        "store_weaving",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::StoreWeaving),
    ),
    (
        "release_weaving",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::ReleaseWeaving),
    ),
    (
        "cast_deafness_roll",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::CastDeafnessRoll),
    ),
    (
        "cast_arcane_failure_roll",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::CastArcaneFailureRoll),
    ),
    (
        "grappled_casting_check",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::GrappledCastingCheck),
    ),
    (
        "ordinary_reading",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::OrdinaryReading),
    ),
    (
        "scroll_creator_decipher",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::ScrollCreatorDecipher),
    ),
    (
        "scroll_spellcraft_decipher",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::ScrollSpellcraftDecipher),
    ),
    (
        "magic_domain_scroll_register",
        ClassResourceOp::CastingTapestry(CastingTapestryOp::MagicDomainScrollRegister),
    ),
    (
        "communication_rushed_diplomacy",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::CommunicationRushedDiplomacy),
    ),
    (
        "physical_power_mantle",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::PhysicalPowerMantle),
    ),
    (
        "divine_mind_sense",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindSense),
    ),
    (
        "ardent_sense",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::ArdentSense),
    ),
    (
        "divine_mind_sense_visibility",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindSenseVisibility),
    ),
    (
        "energy_mantle_resistance",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::EnergyMantleResistance),
    ),
    (
        "divine_mind_force",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindForce),
    ),
    (
        "divine_mind_aura_healing",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindAuraHealing),
    ),
    (
        "divine_mind_energy",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindEnergy),
    ),
    (
        "time_mantle_delay_weapon",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::TimeMantleDelayWeapon),
    ),
    (
        "time_mantle_damage_resolve",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::TimeMantleDamageResolve),
    ),
    (
        "loyal_death_time",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LoyalDeathTime),
    ),
    (
        "time_knight_reconcile",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::TimeKnightReconcile),
    ),
    (
        "psionic_reserve_record",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::PsionicReserveRecord),
    ),
    (
        "psionic_focus_gain",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::PsionicFocusGain),
    ),
    (
        "divine_mind_fall",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindFall),
    ),
    (
        "divine_mind_atonement",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindAtonement),
    ),
    (
        "divine_mind_grace_baseline",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindGraceBaseline),
    ),
    (
        "feint_ac_provenance",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::FeintAcProvenance),
    ),
    (
        "divine_mind_deception_feint",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindDeceptionFeint),
    ),
    (
        "planar_aura_pinpoint",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::PlanarAuraPinpoint),
    ),
    (
        "death_aura_observe",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DeathAuraObserve),
    ),
    (
        "aura_mindlink_exchange",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::AuraMindlinkExchange),
    ),
    (
        "grapple_escape_skill",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::GrappleEscapeSkill),
    ),
    (
        "physical_power_check",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::PhysicalPowerCheck),
    ),
    (
        "divine_mind_knowledge",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindKnowledge),
    ),
    (
        "divine_mind_ally_perception",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindAllyPerception),
    ),
    (
        "divine_mind_ally_weapon_attack",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindAllyWeaponAttack),
    ),
    (
        "divine_mind_basic_auras",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindBasicAuras),
    ),
    (
        "divine_mind_aura_meditation_abandon",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindAuraMeditationAbandon),
    ),
    (
        "divine_mind_source_alignment",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindSourceAlignment),
    ),
    (
        "divine_mind_resistance_baseline",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindResistanceBaseline),
    ),
    (
        "divine_mind_time_save_baseline",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindTimeSaveBaseline),
    ),
    (
        "divine_mind_aura_suppression",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindAuraSuppression),
    ),
    (
        "divine_mind_power_cost",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::DivineMindPowerCost),
    ),
    (
        "psionic_drain_choices",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::PsionicDrainChoices),
    ),
    (
        "lurk_solid_activate",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkSolidActivate),
    ),
    (
        "lurk_power_learn",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkPowerLearn),
    ),
    (
        "lurk_solid_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkSolidEnd),
    ),
    (
        "lurk_mental_activate",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkMentalActivate),
    ),
    (
        "lurk_mental_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkMentalEnd),
    ),
    (
        "lurk_ghost_activate",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkGhostActivate),
    ),
    (
        "lurk_deceptive_defense",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkDeceptiveDefense),
    ),
    (
        "lurk_deceptive_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkDeceptiveEnd),
    ),
    (
        "lurk_ignore_concealment_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkIgnoreConcealmentEnd),
    ),
    (
        "lurk_ghost_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkGhostEnd),
    ),
    (
        "lurk_aligned_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkAlignedEnd),
    ),
    (
        "lurk_constructs_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkConstructsEnd),
    ),
    (
        "lurk_undead_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkUndeadEnd),
    ),
    (
        "external_psionic_focus",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::ExternalPsionicFocus),
    ),
    (
        "lurk_power_cost",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkPowerCost),
    ),
    (
        "lurk_stygian_activate",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkStygianActivate),
    ),
    (
        "lurk_stygian_resistance",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkStygianResistance),
    ),
    (
        "lurk_stygian_prepare",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkStygianPrepare),
    ),
    (
        "lurk_stygian_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkStygianEnd),
    ),
    (
        "lurk_power_drain_activate",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkPowerDrainActivate),
    ),
    (
        "lurk_power_drain_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkPowerDrainEnd),
    ),
    (
        "lurk_synaptic_prepare",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkSynapticPrepare),
    ),
    (
        "lurk_synaptic_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkSynapticEnd),
    ),
    (
        "lurk_stunning_prepare",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkStunningPrepare),
    ),
    (
        "lurk_stunning_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkStunningEnd),
    ),
    (
        "lurk_unfocusing_prepare",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkUnfocusingPrepare),
    ),
    (
        "lurk_unfocusing_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkUnfocusingEnd),
    ),
    (
        "lurk_planar_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkPlanarEnd),
    ),
    (
        "lurk_planar_roll",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkPlanarRoll),
    ),
    (
        "lurk_extra_sneak_end",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkExtraSneakEnd),
    ),
    (
        "lurk_augments_activate",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkAugmentsActivate),
    ),
    (
        "lurk_solid_mental_activate",
        ClassResourceOp::PsionicsMantles(PsionicsMantlesOp::LurkSolidMentalActivate),
    ),
    (
        "spellskill_activate",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellskillActivate),
    ),
    (
        "spellskill_suppression",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellskillSuppression),
    ),
    (
        "spelleater_remedy",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelleaterRemedy),
    ),
    (
        "spelleater_restoration",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelleaterRestoration),
    ),
    (
        "spelleater_heal",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelleaterHeal),
    ),
    (
        "spellthief_suppression",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefSuppression),
    ),
    (
        "spellthief_spellgrace",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefSpellgrace),
    ),
    (
        "spelltheft_register",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftRegister),
    ),
    (
        "spelltheft_willing",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftWilling),
    ),
    (
        "spelltheft_external_attempt",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftExternalAttempt),
    ),
    (
        "spelltheft_energy_touch",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftEnergyTouch),
    ),
    (
        "spelltheft_energy_queue",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftEnergyQueue),
    ),
    (
        "spelltheft_energy_clear",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftEnergyClear),
    ),
    (
        "spelltheft_sr_touch",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSrTouch),
    ),
    (
        "spelltheft_sr_queue",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSrQueue),
    ),
    (
        "spelltheft_sr_clear",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSrClear),
    ),
    (
        "spelltheft_sla_register",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSlaRegister),
    ),
    (
        "spelltheft_sla_touch",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSlaTouch),
    ),
    (
        "spelltheft_sla_queue",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSlaQueue),
    ),
    (
        "spelltheft_sla_clear",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSlaClear),
    ),
    (
        "spelltheft_effect_touch",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftEffectTouch),
    ),
    (
        "spelltheft_effect_queue",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftEffectQueue),
    ),
    (
        "spelltheft_effect_clear",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftEffectClear),
    ),
    (
        "spelltheft_sla_use",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSlaUse),
    ),
    (
        "spelltheft_sla_source_use",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftSlaSourceUse),
    ),
    (
        "spelltheft_attack_clear",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftAttackClear),
    ),
    (
        "spelltheft_cast",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftCast),
    ),
    (
        "spelltheft_attack_queue",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpelltheftAttackQueue),
    ),
    (
        "read_magic_ward_identify",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::ReadMagicWardIdentify),
    ),
    (
        "magical_inscription_register",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::MagicalInscriptionRegister),
    ),
    (
        "native_read_magic_end",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::NativeReadMagicEnd),
    ),
    (
        "native_read_magic_decipher",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::NativeReadMagicDecipher),
    ),
    (
        "ghost_sound_listen",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::GhostSoundListen),
    ),
    (
        "ghost_sound_proof",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::GhostSoundProof),
    ),
    (
        "ghost_sound_warning",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::GhostSoundWarning),
    ),
    (
        "ghost_sound_hear",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::GhostSoundHear),
    ),
    (
        "ghost_sound_dismiss",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::GhostSoundDismiss),
    ),
    (
        "duskblade_ghost_sound",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DuskbladeGhostSound),
    ),
    (
        "dancing_lights_dismiss",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DancingLightsDismiss),
    ),
    (
        "dancing_lights_move",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DancingLightsMove),
    ),
    (
        "duskblade_dancing_lights",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DuskbladeDancingLights),
    ),
    (
        "duskblade_read_magic",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DuskbladeReadMagic),
    ),
    (
        "duskblade_flare",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DuskbladeFlare),
    ),
    (
        "detection_environment",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DetectionEnvironment),
    ),
    (
        "detection_spell_distraction",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DetectionSpellDistraction),
    ),
    (
        "spellthief_detect_start",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefDetectStart),
    ),
    (
        "warlock_detect_start",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::WarlockDetectStart),
    ),
    (
        "duskblade_detect_start",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::DuskbladeDetectStart),
    ),
    (
        "spellthief_detect_end",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefDetectEnd),
    ),
    (
        "spellthief_arcane_start",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefArcaneStart),
    ),
    (
        "spellthief_arcane_end",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefArcaneEnd),
    ),
    (
        "spellthief_arcane_focus",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefArcaneFocus),
    ),
    (
        "spellthief_detect_injury",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefDetectInjury),
    ),
    (
        "lingering_magic_aura",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::LingeringMagicAura),
    ),
    (
        "spellthief_detect_study",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefDetectStudy),
    ),
    (
        "spellthief_arcane_scan",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefArcaneScan),
    ),
    (
        "spellthief_detect_initial",
        ClassResourceOp::SpelltheftDetection(SpelltheftDetectionOp::SpellthiefDetectInitial),
    ),
    (
        "warlock_suppression",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockSuppression),
    ),
    (
        "warlock_invocation_suppression",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockInvocationSuppression),
    ),
    (
        "warlock_luck_save_sync",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockLuckSaveSync),
    ),
    (
        "warlock_invocation_vision",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockInvocationVision),
    ),
    (
        "warlock_voidsense_location",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockVoidsenseLocation),
    ),
    (
        "warlock_fell_flight_profile",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockFellFlightProfile),
    ),
    (
        "warlock_blast_deliver",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockBlastDeliver),
    ),
    (
        "single_ray_deliver",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::SingleRayDeliver),
    ),
    (
        "warlock_blast_dismiss",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockBlastDismiss),
    ),
    (
        "warlock_spiderwalk_profile",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockSpiderwalkProfile),
    ),
    (
        "warlock_walk_unseen_attack",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockWalkUnseenAttack),
    ),
    (
        "warlock_skill_invocation_dismiss",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockSkillInvocationDismiss),
    ),
    (
        "warlock_skill_invocation_start",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockSkillInvocationStart),
    ),
    (
        "warlock_resilience_start",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockResilienceStart),
    ),
    (
        "warlock_resilience_turn",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::WarlockResilienceTurn),
    ),
    (
        "brimstone_burning",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::BrimstoneBurning),
    ),
    (
        "brimstone_extinguish",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::BrimstoneExtinguish),
    ),
    (
        "brimstone_suppression",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::BrimstoneSuppression),
    ),
    (
        "vitriolic_acid",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::VitriolicAcid),
    ),
    (
        "entropic_ranged_spell",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::EntropicRangedSpell),
    ),
    (
        "entropic_trail_segment",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::EntropicTrailSegment),
    ),
    (
        "entropic_scent",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::EntropicScent),
    ),
    (
        "draconic_aura_activate",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicAuraActivate),
    ),
    (
        "draconic_aura_dismiss",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicAuraDismiss),
    ),
    (
        "draconic_adaptation_share",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicAdaptationShare),
    ),
    (
        "draconic_adaptation_rescind",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicAdaptationRescind),
    ),
    (
        "draconic_adaptation_suppress",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicAdaptationSuppress),
    ),
    (
        "draconic_adaptation_suppression_source",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicAdaptationSuppressionSource),
    ),
    (
        "feather_descent_begin",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::FeatherDescentBegin),
    ),
    (
        "feather_descent_advance",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::FeatherDescentAdvance),
    ),
    (
        "feather_descent_interrupt",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::FeatherDescentInterrupt),
    ),
    (
        "draconic_feather_fall",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicFeatherFall),
    ),
    (
        "dragon_voice_activate",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DragonVoiceActivate),
    ),
    (
        "dragon_voice_emit",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DragonVoiceEmit),
    ),
    (
        "dragon_voice_disbelief",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DragonVoiceDisbelief),
    ),
    (
        "dragon_voice_proof",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DragonVoiceProof),
    ),
    (
        "dragon_voice_warning",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DragonVoiceWarning),
    ),
    (
        "dragon_voice_suppress",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DragonVoiceSuppress),
    ),
    (
        "dragon_voice_dismiss",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DragonVoiceDismiss),
    ),
    (
        "dragon_voice_dispel",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DragonVoiceDispel),
    ),
    (
        "external_frightful_presence",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::ExternalFrightfulPresence),
    ),
    (
        "spider_climb_traverse",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::SpiderClimbTraverse),
    ),
    (
        "draconic_adaptation_activate",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicAdaptationActivate),
    ),
    (
        "draconic_vigor_turn",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicVigorTurn),
    ),
    (
        "draconic_energy_shield",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DraconicEnergyShield),
    ),
    (
        "hamper_magic_queue",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::HamperMagicQueue),
    ),
    (
        "eldritch_erosion_queue",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::EldritchErosionQueue),
    ),
    (
        "eldritch_erosion_clear",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::EldritchErosionClear),
    ),
    (
        "dark_companion_select",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DarkCompanionSelect),
    ),
    (
        "dark_companion_begin",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DarkCompanionBegin),
    ),
    (
        "dark_companion_complete",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DarkCompanionComplete),
    ),
    (
        "dark_companion_magic",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DarkCompanionMagic),
    ),
    (
        "dark_companion_reform",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DarkCompanionReform),
    ),
    (
        "dark_companion_recall",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DarkCompanionRecall),
    ),
    (
        "dark_companion_interrupt",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DarkCompanionInterrupt),
    ),
    (
        "dark_companion_move",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::DarkCompanionMove),
    ),
    (
        "cursed_blow_complete",
        ClassResourceOp::WarlockDraconic(WarlockDraconicOp::CursedBlowComplete),
    ),
    (
        "cleric_conversion_polarity",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::ClericConversionPolarity),
    ),
    (
        "cleric_preparation_spending",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::ClericPreparationSpending),
    ),
    (
        "cleric_preparation_kinds",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::ClericPreparationKinds),
    ),
    (
        "spontaneous_domain_replace",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::SpontaneousDomainReplace),
    ),
    (
        "cleric_war_retire",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::ClericWarRetire),
    ),
    (
        "cleric_war_weapon",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::ClericWarWeapon),
    ),
    (
        "cleric_faith_event",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::ClericFaithEvent),
    ),
    (
        "spontaneous_domain_select",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::SpontaneousDomainSelect),
    ),
    (
        "deitys_favor_apply",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::DeitysFavorApply),
    ),
    (
        "favored_soul_deitys_favor",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::FavoredSoulDeitysFavor),
    ),
    (
        "favored_soul_alternative_feat",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::FavoredSoulAlternativeFeat),
    ),
    (
        "favored_soul_weapon_feat",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::FavoredSoulWeaponFeat),
    ),
    (
        "favored_soul_wings",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::FavoredSoulWings),
    ),
    (
        "favored_soul_dr",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::FavoredSoulDr),
    ),
    (
        "favored_soul_suppression",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::FavoredSoulSuppression),
    ),
    (
        "favored_soul_resistance",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::FavoredSoulResistance),
    ),
    (
        "paladin_fall",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinFall),
    ),
    (
        "paladin_courage_suppression",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinCourageSuppression),
    ),
    (
        "paladin_atonement",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinAtonement),
    ),
    (
        "devoted_inquisitor_save",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::DevotedInquisitorSave),
    ),
    (
        "paladin_mount_bind",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinMountBind),
    ),
    (
        "paladin_mount_call",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinMountCall),
    ),
    (
        "paladin_mount_dismiss",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinMountDismiss),
    ),
    (
        "paladin_mount_death",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinMountDeath),
    ),
    (
        "paladin_mount_release",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinMountRelease),
    ),
    (
        "paladin_mount_saves",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinMountSaves),
    ),
    (
        "paladin_remove_disease",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::PaladinRemoveDisease),
    ),
    (
        "disease_cure_minimum",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::DiseaseCureMinimum),
    ),
    (
        "ability_recovery_day",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::AbilityRecoveryDay),
    ),
    (
        "timed_level_restoration",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::TimedLevelRestoration),
    ),
    (
        "drain_recovery_choices",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::DrainRecoveryChoices),
    ),
    (
        "drain_prepared_choices",
        ClassResourceOp::DivinePaladin(DivinePaladinOp::DrainPreparedChoices),
    ),
    (
        "scout_turn_start",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutTurnStart),
    ),
    (
        "scout_battle_save_bind",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutBattleSaveBind),
    ),
    (
        "scout_skirmish_movement",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutSkirmishMovement),
    ),
    (
        "scout_turn_end",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutTurnEnd),
    ),
    (
        "scout_free_movement",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutFreeMovement),
    ),
    (
        "scout_sense_target",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutSenseTarget),
    ),
    (
        "scout_crossbow_reload",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutCrossbowReload),
    ),
    (
        "scout_skirmish_clear",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutSkirmishClear),
    ),
    (
        "scout_skirmish_queue",
        ClassResourceOp::MartialStealth(MartialStealthOp::ScoutSkirmishQueue),
    ),
    (
        "ninja_jump",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaJump),
    ),
    (
        "ninja_ghost_mind",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaGhostMind),
    ),
    (
        "ninja_ghost_sight",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaGhostSight),
    ),
    (
        "ninja_observer",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaObserver),
    ),
    (
        "ninja_ghost_start",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaGhostStart),
    ),
    (
        "ninja_ethereal_move",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaEtherealMove),
    ),
    (
        "ninja_ethereal_perception",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaEtherealPerception),
    ),
    (
        "ninja_ghost_end",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaGhostEnd),
    ),
    (
        "ninja_turn_begin",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaTurnBegin),
    ),
    (
        "ninja_turn_end",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaTurnEnd),
    ),
    (
        "ninja_ghost_strike_start",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaGhostStrikeStart),
    ),
    (
        "ninja_ghost_strike_external",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaGhostStrikeExternal),
    ),
    (
        "ninja_poison_apply",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaPoisonApply),
    ),
    (
        "ninja_sudden_strike_clear",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaSuddenStrikeClear),
    ),
    (
        "ninja_sudden_strike_queue",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaSuddenStrikeQueue),
    ),
    (
        "ninja_speed_climb",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaSpeedClimb),
    ),
    (
        "ninja_ki_suppression",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaKiSuppression),
    ),
    (
        "ninja_ki_dodge_start",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaKiDodgeStart),
    ),
    (
        "ninja_ki_dodge_check",
        ClassResourceOp::MartialStealth(MartialStealthOp::NinjaKiDodgeCheck),
    ),
    (
        "rogue_sneak_clear",
        ClassResourceOp::MartialStealth(MartialStealthOp::RogueSneakClear),
    ),
    (
        "rogue_opportunist",
        ClassResourceOp::MartialStealth(MartialStealthOp::RogueOpportunist),
    ),
    (
        "rogue_sneak_queue",
        ClassResourceOp::MartialStealth(MartialStealthOp::RogueSneakQueue),
    ),
    (
        "register_trap",
        ClassResourceOp::MartialStealth(MartialStealthOp::RegisterTrap),
    ),
    (
        "core_uncanny_flanking",
        ClassResourceOp::MartialStealth(MartialStealthOp::CoreUncannyFlanking),
    ),
    (
        "trap_weapon_attack",
        ClassResourceOp::MartialStealth(MartialStealthOp::TrapWeaponAttack),
    ),
    (
        "trap_sense_defense",
        ClassResourceOp::MartialStealth(MartialStealthOp::TrapSenseDefense),
    ),
    (
        "trap_skill",
        ClassResourceOp::MartialStealth(MartialStealthOp::TrapSkill),
    ),
    (
        "slippery_mind",
        ClassResourceOp::MartialStealth(MartialStealthOp::SlipperyMind),
    ),
    (
        "slippery_mind_forgo",
        ClassResourceOp::MartialStealth(MartialStealthOp::SlipperyMindForgo),
    ),
    (
        "swashbuckler_dodge_target",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerDodgeTarget),
    ),
    (
        "swashbuckler_lucky_attack",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerLuckyAttack),
    ),
    (
        "swashbuckler_lucky_attack_clear",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerLuckyAttackClear),
    ),
    (
        "swashbuckler_lucky_save",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerLuckySave),
    ),
    (
        "swashbuckler_lucky_save_clear",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerLuckySaveClear),
    ),
    (
        "swashbuckler_lucky_slippery",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerLuckySlippery),
    ),
    (
        "swashbuckler_lucky_poison",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerLuckyPoison),
    ),
    (
        "swashbuckler_lucky_check",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerLuckyCheck),
    ),
    (
        "swashbuckler_melee_defense",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerMeleeDefense),
    ),
    (
        "swashbuckler_dodge_defense",
        ClassResourceOp::MartialStealth(MartialStealthOp::SwashbucklerDodgeDefense),
    ),
    (
        "monk_ki_suppression",
        ClassResourceOp::MartialStealth(MartialStealthOp::MonkKiSuppression),
    ),
    (
        "monk_diamond_body_suppression",
        ClassResourceOp::MartialStealth(MartialStealthOp::MonkDiamondBodySuppression),
    ),
    (
        "magical_type_precedence",
        ClassResourceOp::MartialStealth(MartialStealthOp::MagicalTypePrecedence),
    ),
    (
        "poison_attack_reflex",
        ClassResourceOp::MartialStealth(MartialStealthOp::PoisonAttackReflex),
    ),
    (
        "poison_temporary_condition",
        ClassResourceOp::MartialStealth(MartialStealthOp::PoisonTemporaryCondition),
    ),
    (
        "poison_ability_stage",
        ClassResourceOp::MartialStealth(MartialStealthOp::PoisonAbilityStage),
    ),
    (
        "native_initiative",
        ClassResourceOp::MartialStealth(MartialStealthOp::NativeInitiative),
    ),
    (
        "stand_up_prone",
        ClassResourceOp::MartialStealth(MartialStealthOp::StandUpProne),
    ),
    (
        "actor_size_category",
        ClassResourceOp::MartialStealth(MartialStealthOp::ActorSizeCategory),
    ),
    (
        "record_move_action",
        ClassResourceOp::MartialStealth(MartialStealthOp::RecordMoveAction),
    ),
    (
        "lower_spell_resistance",
        ClassResourceOp::MartialStealth(MartialStealthOp::LowerSpellResistance),
    ),
    (
        "restored_spell_resistance",
        ClassResourceOp::MartialStealth(MartialStealthOp::RestoredSpellResistance),
    ),
    (
        "native_melee_flank",
        ClassResourceOp::MartialStealth(MartialStealthOp::NativeMeleeFlank),
    ),
    (
        "phantom_threat_flank",
        ClassResourceOp::MartialStealth(MartialStealthOp::PhantomThreatFlank),
    ),
    (
        "native_melee_flank_clear",
        ClassResourceOp::MartialStealth(MartialStealthOp::NativeMeleeFlankClear),
    ),
    (
        "blind_melee",
        ClassResourceOp::MartialStealth(MartialStealthOp::BlindMelee),
    ),
    (
        "incorporeal_melee_queue",
        ClassResourceOp::MartialStealth(MartialStealthOp::IncorporealMeleeQueue),
    ),
    (
        "incorporeal_melee_clear",
        ClassResourceOp::MartialStealth(MartialStealthOp::IncorporealMeleeClear),
    ),
    (
        "reactive_init",
        ClassResourceOp::MartialStealth(MartialStealthOp::ReactiveInit),
    ),
    (
        "reactive_begin",
        ClassResourceOp::MartialStealth(MartialStealthOp::ReactiveBegin),
    ),
    (
        "reactive_end",
        ClassResourceOp::MartialStealth(MartialStealthOp::ReactiveEnd),
    ),
    (
        "weapon_finesse_sequence",
        ClassResourceOp::MartialStealth(MartialStealthOp::WeaponFinesseSequence),
    ),
    (
        "weapon_finesse_choice",
        ClassResourceOp::MartialStealth(MartialStealthOp::WeaponFinesseChoice),
    ),
    (
        "melee_damage_mode",
        ClassResourceOp::MartialStealth(MartialStealthOp::MeleeDamageMode),
    ),
    (
        "nonlethal_wounds",
        ClassResourceOp::MartialStealth(MartialStealthOp::NonlethalWounds),
    ),
    (
        "barbarian_literacy",
        ClassResourceOp::MartialStealth(MartialStealthOp::BarbarianLiteracy),
    ),
    (
        "bardic_knack_select",
        ClassResourceOp::MartialStealth(MartialStealthOp::BardicKnackSelect),
    ),
    (
        "augment_familiar_guide",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::AugmentFamiliarGuide),
    ),
    (
        "augment_familiar_maintain",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::AugmentFamiliarMaintain),
    ),
    (
        "augment_familiar_grapple_maintain",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::AugmentFamiliarGrappleMaintain),
    ),
    (
        "augment_familiar_environment",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::AugmentFamiliarEnvironment),
    ),
    (
        "augment_familiar_spell_distraction",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::AugmentFamiliarSpellDistraction),
    ),
    (
        "familiar_resistance_baseline",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarResistanceBaseline),
    ),
    (
        "familiar_enhancement_baseline",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarEnhancementBaseline),
    ),
    (
        "augment_familiar_injury",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::AugmentFamiliarInjury),
    ),
    (
        "augment_familiar_stop",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::AugmentFamiliarStop),
    ),
    (
        "encounter_familiar",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::EncounterFamiliar),
    ),
    (
        "ordinary_familiar_hp",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::OrdinaryFamiliarHp),
    ),
    (
        "familiar_attack_terms",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarAttackTerms),
    ),
    (
        "familiar_touch_attack_terms",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarTouchAttackTerms),
    ),
    (
        "familiar_finesse_fact",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarFinesseFact),
    ),
    (
        "familiar_touch_object_contact",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarTouchObjectContact),
    ),
    (
        "familiar_save_terms",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarSaveTerms),
    ),
    (
        "familiar_growth_sync",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarGrowthSync),
    ),
    (
        "familiar_master_level",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarMasterLevel),
    ),
    (
        "familiar_save_sync",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarSaveSync),
    ),
    (
        "familiar_master_base_saves",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::FamiliarMasterBaseSaves),
    ),
    (
        "hexblade_familiar_bind",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::HexbladeFamiliarBind),
    ),
    (
        "confusion_cannot_act",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::ConfusionCannotAct),
    ),
    (
        "confusion_turn",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::ConfusionTurn),
    ),
    (
        "magic_missile_allocate",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::MagicMissileAllocate),
    ),
    (
        "shield_dismiss",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::ShieldDismiss),
    ),
    (
        "confusion_approach",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::ConfusionApproach),
    ),
    (
        "confusion_flee",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::ConfusionFlee),
    ),
    (
        "confusion_behavior",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::ConfusionBehavior),
    ),
    (
        "external_spell_effect",
        ClassResourceOp::FamiliarsSpells(FamiliarsSpellsOp::ExternalSpellEffect),
    ),
];

#[test]
fn all_tracking_delegated_ops_parse_cleanly() {
    assert_eq!(TRACKING_OPS.len(), 7);
    let mut seen = BTreeSet::new();
    for &(wire, expected) in TRACKING_OPS {
        assert!(seen.insert(wire), "duplicate tracking op {wire}");
        let f = form_with_op(wire);
        assert_eq!(
            parse_op(&f),
            Ok(ClassResourceOp::Tracking(expected)),
            "parse_op failed for tracking op `{wire}`"
        );
        assert_eq!(
            deserialize_form::<ClassResourceOp>(&f),
            Ok(ClassResourceOp::Tracking(expected)),
            "deserialize_form failed for tracking op `{wire}`"
        );
    }
}

#[test]
fn all_sibling_delegated_ops_parse_cleanly() {
    assert_eq!(DELEGATED_OPS.len(), 300);
    let mut seen = BTreeSet::new();
    for &(wire, expected) in DELEGATED_OPS {
        assert!(seen.insert(wire), "duplicate delegated op {wire}");
        let f = form_with_op(wire);
        assert_eq!(
            parse_op(&f),
            Ok(ClassResourceOp::Delegated(expected)),
            "parse_op failed for delegated op `{wire}`"
        );
        assert_eq!(
            deserialize_form::<ClassResourceOp>(&f),
            Ok(ClassResourceOp::Delegated(expected)),
            "deserialize_form failed for delegated op `{wire}`"
        );
    }
    // Verify combat_facts routes explicitly to feature_forms (DelegatedOp::CombatFacts)
    // and is no longer shadowed by a `combat_*` prefix guard.
    assert_eq!(
        parse_op(&form_with_op("combat_facts")),
        Ok(ClassResourceOp::Delegated(DelegatedOp::CombatFacts))
    );
    assert_eq!(
        parse_op(&form_with_op("combat_weapon")),
        Ok(ClassResourceOp::Delegated(DelegatedOp::CombatWeapon))
    );
}

#[test]
fn all_direct_domain_ops_parse_cleanly_and_match_bc09fc4_parity() {
    assert_eq!(DIRECT_OPS.len(), 351);
    let mut all_ops = BTreeSet::new();
    for &(wire, _) in TRACKING_OPS {
        assert!(all_ops.insert(wire), "collision on `{wire}`");
    }
    for &(wire, _) in DELEGATED_OPS {
        assert!(all_ops.insert(wire), "collision on `{wire}`");
    }
    for &(wire, expected) in DIRECT_OPS {
        assert!(all_ops.insert(wire), "collision on `{wire}`");
        let f = form_with_op(wire);
        assert_eq!(
            parse_op(&f),
            Ok(expected),
            "parse_op failed for direct op `{wire}`"
        );
        assert_eq!(
            deserialize_form::<ClassResourceOp>(&f),
            Ok(expected),
            "deserialize_form failed for direct op `{wire}`"
        );
        // Trimming parity with `forms::value(f, "op")`:
        let padded = form_with_op(&format!("  {wire}  "));
        assert_eq!(
            parse_op(&padded),
            Ok(expected),
            "trimmed parse_op failed for `{wire}`"
        );
    }
    // Exact 1-to-1 op count parity with bc09fc4 (632 exact arms + 26 explicit combat/tactical/necro ops).
    assert_eq!(all_ops.len(), 658);
}

#[test]
fn missing_empty_and_unknown_ops_return_clear_errors() {
    assert_eq!(
        parse_op(&BTreeMap::new()),
        Err(FormError::invalid_field("Missing op"))
    );
    let missing_err = parse_op(&form(&[("id", "hero"), ("revision", "1")])).unwrap_err();
    assert_eq!(missing_err, FormError::invalid_field("Missing op"));
    assert_eq!(
        missing_err.decision_status(),
        pcgen_core::build::DecisionStatus::Failed
    );
    assert_eq!(missing_err.notice_badge(), NoticeBadge::InvalidInput);
    for invalid in [
        "",
        "   ",
        "unknown_action",
        "Refresh",
        "combat_unknown",
        "tactical_unknown",
        "necro_unknown",
        "tracking_invalid",
    ] {
        assert_eq!(
            parse_op(&form_with_op(invalid)),
            Err(FormError::invalid_field("Unknown operation")),
            "expected Unknown operation for `{invalid}`"
        );
    }
}

#[test]
fn wu_jen_and_one_round_payload_parsing() {
    let valid = form(&[
        ("op", "one_round_hail_start"),
        ("one_round_track", "Wu Jen"),
        ("one_round_armor", "light"),
        ("one_round_shield", "none"),
        ("one_round_armor_failure", "15"),
        ("one_round_shield_failure", "0"),
        ("one_round_defensive_die", ""),
        ("one_round_initial_resolved", "on"),
    ]);
    let parsed: OneRoundHailStartForm = deserialize_form(&valid).unwrap();
    assert_eq!(parsed.one_round_track, "Wu Jen");
    assert_eq!(parsed.one_round_armor, ArmorWeight::Light);
    assert_eq!(parsed.one_round_shield, ShieldWeight::None);
    assert_eq!(parsed.one_round_armor_failure, 15);
    assert_eq!(parsed.one_round_shield_failure, 0);
    assert_eq!(parsed.one_round_defensive_die, None);
    assert!(parsed.one_round_initial_resolved);

    // Optional numeric populated & checkbox absent
    let complete = form(&[
        ("one_round_casting", "cast-1"),
        ("one_round_failure_die", "73"),
    ]);
    let parsed_complete: OneRoundCompleteForm = deserialize_form(&complete).unwrap();
    assert_eq!(parsed_complete.one_round_casting, "cast-1");
    assert!(!parsed_complete.one_round_other_resolved);
    assert_eq!(parsed_complete.one_round_failure_die, Some(73));

    // Malformed numeric input fails cleanly
    let bad_num = form(&[
        ("wu_jen_book", "Book I"),
        ("book_pages", "not-a-number"),
        ("wu_jen_book_source", "PHB"),
    ]);
    assert!(deserialize_form::<WuJenBookCapacityForm>(&bad_num).is_err());

    // Missing required field fails cleanly
    let missing = form(&[
        ("initiative_event", "init-1"),
        ("original_die", "4"),
        ("reroll_die", "18"),
    ]);
    assert!(deserialize_form::<WatchfulSpiritInitiativeForm>(&missing).is_err());

    // Invalid enum value fails cleanly
    let mut bad_armor = valid.clone();
    bad_armor.insert("one_round_armor".into(), "mithral_invalid".into());
    assert!(deserialize_form::<OneRoundHailStartForm>(&bad_armor).is_err());
}

#[test]
fn casting_tapestry_ability_and_resource_payload_parsing() {
    let wings = form(&[
        ("op", "ability"),
        ("ability", "wings"),
        ("seconds", "120"),
        ("restricted", "on"),
    ]);
    assert_eq!(
        deserialize_form::<ClassAbilityForm>(&wings).unwrap(),
        ClassAbilityForm::Wings {
            seconds: 120,
            restricted: true,
            grappling: false,
        }
    );

    let exorcism = form(&[
        ("ability", "exorcism"),
        ("roll", "17"),
        ("hd", "8"),
        ("cha", "-2"),
        ("victim", "ally1"),
        ("possessor", "fiend1"),
    ]);
    assert_eq!(
        deserialize_form::<ClassAbilityForm>(&exorcism).unwrap(),
        ClassAbilityForm::Exorcism {
            roll: 17,
            hd: 8,
            cha: -2,
            victim: "ally1".into(),
            possessor: "fiend1".into(),
        }
    );

    // Tapestry with empty roll string -> None; missing roll key -> Err (matching `roll(f)`)
    let tapestry_take10 = form(&[
        ("ability", "tapestry"),
        ("track", "Warmage"),
        ("roll", ""),
        ("threatened", "1"),
    ]);
    assert_eq!(
        deserialize_form::<ClassAbilityForm>(&tapestry_take10).unwrap(),
        ClassAbilityForm::Tapestry {
            track: "Warmage".into(),
            roll: None,
            threatened: true,
            distracted: false,
        }
    );
    let tapestry_missing_roll = form(&[("ability", "tapestry"), ("track", "Warmage")]);
    assert!(deserialize_form::<ClassAbilityForm>(&tapestry_missing_roll).is_err());

    // Unknown ability tag rejected
    let bad_ability = form(&[("ability", "teleport_invalid")]);
    assert!(deserialize_form::<ClassAbilityForm>(&bad_ability).is_err());

    // Simple resource forms
    assert_eq!(
        deserialize_form::<RefreshForm>(&form(&[("period", " day ")])).unwrap(),
        RefreshForm {
            period: "day".into()
        }
    );
    assert_eq!(
        deserialize_form::<AdvanceClassForm>(&form(&[("seconds", "60")])).unwrap(),
        AdvanceClassForm { seconds: 60 }
    );
    assert!(deserialize_form::<AdvanceClassForm>(&form(&[("seconds", "-5")])).is_err());
    assert_eq!(
        deserialize_form::<DismissIlluminationForm>(&form(&[
            ("casting", "c1"),
            ("source", "touch")
        ]))
        .unwrap(),
        DismissIlluminationForm {
            casting: "c1".into(),
            source: "touch".into()
        }
    );
    assert_eq!(
        deserialize_form::<GrappledCastingForm>(&form(&[
            ("die", "14"),
            ("components_in_hand", "on")
        ]))
        .unwrap(),
        GrappledCastingForm {
            die: 14,
            components_in_hand: true,
            spend_repose_focus: false
        }
    );
    assert_eq!(
        deserialize_form::<MagicDomainScrollRegisterForm>(&form(&[
            ("scroll_id", "sc1"),
            ("inscription", "ins1"),
            ("scroll_spell", "Identify"),
            ("scroll_cl", "3"),
            ("source", "loot"),
            ("actual_scroll", ""),
        ]))
        .unwrap(),
        MagicDomainScrollRegisterForm {
            scroll_id: "sc1".into(),
            inscription: "ins1".into(),
            scroll_spell: "Identify".into(),
            scroll_cl: 3,
            source: "loot".into(),
            actual_scroll: true,
        }
    );
}

#[test]
fn psionics_spelltheft_warlock_divine_martial_and_familiar_payload_parsing() {
    // Psionics: optional serde enum (`mantle_element`) empty vs valid vs invalid
    let focus_blank = form(&[("die", "15"), ("source", "round 1"), ("mantle_element", "")]);
    let parsed_blank: PsionicFocusGainForm = deserialize_form(&focus_blank).unwrap();
    assert_eq!(parsed_blank.mantle_element, None);
    assert_eq!(parsed_blank.fate_mantle_class, None);
    assert!(!parsed_blank.actual_context);

    let focus_fire = form(&[
        ("die", "19"),
        ("source", "round 2"),
        ("actual_context", "on"),
        ("mantle_element", "fire"),
        ("fate_mantle_class", "Divine Mind"),
    ]);
    let parsed_fire: PsionicFocusGainForm = deserialize_form(&focus_fire).unwrap();
    assert_eq!(parsed_fire.mantle_element, Some(MantleElement::Fire));
    assert_eq!(
        parsed_fire.fate_mantle_class.as_deref(),
        Some("Divine Mind")
    );
    assert!(parsed_fire.actual_context);

    let focus_bad_el = form(&[("die", "15"), ("source", "s"), ("mantle_element", "plasma")]);
    assert!(deserialize_form::<PsionicFocusGainForm>(&focus_bad_el).is_err());

    assert_eq!(
        deserialize_form::<PsionicReserveRecordForm>(&form(&[
            ("available", "24"),
            ("source", "sheet"),
            ("actual_reserve", "on"),
        ]))
        .unwrap(),
        PsionicReserveRecordForm {
            available: 24,
            source: "sheet".into(),
            actual_reserve: true,
        }
    );
    assert_eq!(
        deserialize_form::<DivineMindResistanceBaselineForm>(&form(&[
            ("target", "self"),
            ("fortitude", "1"),
            ("reflex", "2"),
            ("will", "3"),
            ("source", "cloak"),
        ]))
        .unwrap(),
        DivineMindResistanceBaselineForm {
            target: "self".into(),
            fortitude: 1,
            reflex: 2,
            will: 3,
            source: "cloak".into(),
            conditional_excluded: false,
        }
    );
    assert_eq!(
        deserialize_form::<LurkPowerLearnForm>(&form(&[
            ("lurk_learning_level", "3"),
            ("lurk_power", "Conceal Thoughts"),
            ("lurk_learning_intelligence", "16"),
            ("lurk_learning_source", "CPsi"),
        ]))
        .unwrap(),
        LurkPowerLearnForm {
            lurk_learning_level: 3,
            lurk_power: "Conceal Thoughts".into(),
            lurk_learning_intelligence: 16,
            lurk_learning_source: "CPsi".into(),
            lurk_historical_confirmed: false,
        }
    );
    assert_eq!(
        deserialize_form::<ExternalPsionicFocusForm>(&form(&[
            ("target", "foe1"),
            ("actual_pp", "9"),
            ("actual_focus", "on"),
            ("source", "observed"),
        ]))
        .unwrap(),
        ExternalPsionicFocusForm {
            target: "foe1".into(),
            actual_pp: 9,
            actual_focus: true,
            actual_acquisition: false,
            source: "observed".into(),
        }
    );

    // Spelltheft & detection
    let aura = form(&[
        ("aura_id", "a1"),
        ("aura_source", "dispelled shield"),
        ("spell_level", "3"),
        ("item_level", ""),
        ("ended_at", "120"),
        ("duration_die", "4"),
    ]);
    assert_eq!(
        deserialize_form::<LingeringMagicAuraForm>(&aura).unwrap(),
        LingeringMagicAuraForm {
            aura_id: "a1".into(),
            aura_source: "dispelled shield".into(),
            spell_level: Some(3),
            item_level: None,
            ended_at: 120,
            duration_die: 4,
        }
    );
    let willing = form(&[
        ("target", "ally1"),
        ("discard", "  s1 \n\n s2  "),
        ("standard_available", "on"),
    ]);
    assert_eq!(
        deserialize_form::<SpelltheftWillingForm>(&willing).unwrap(),
        SpelltheftWillingForm {
            target: "ally1".into(),
            resource: String::new(),
            random: None,
            discard: vec!["s1".into(), "s2".into()],
            standard_available: true,
        }
    );
    assert_eq!(
        deserialize_form::<SpelleaterRestorationForm>(&form(&[
            ("stored_id", "st1"),
            ("drained_ability", "   "),
        ]))
        .unwrap(),
        SpelleaterRestorationForm {
            stored_id: "st1".into(),
            drained_ability: None,
            other_components_resolved: false,
        }
    );
    // Optional JSON field: empty -> Vec::new(), invalid JSON -> Err
    let study_ok: SpellthiefDetectStudyForm = deserialize_form(&form(&[
        ("area", "cone-north"),
        ("grapple_die", ""),
        ("maintenance_environment", ""),
    ]))
    .unwrap();
    assert_eq!(study_ok.area, "cone-north");
    assert_eq!(study_ok.grapple_die, None);
    assert!(study_ok.maintenance_environment.is_empty());
    assert!(deserialize_form::<SpellthiefDetectStudyForm>(&form(&[
        ("area", "cone-north"),
        ("maintenance_environment", "{invalid-json"),
    ]))
    .is_err());

    // Warlock / Draconic / Hexblade
    assert_eq!(
        deserialize_form::<BrimstoneBurningForm>(&form(&[
            ("target", "foe1"),
            ("burn_die_one", "4"),
            ("burn_die_two", "6"),
            ("burn_massive", ""),
        ]))
        .unwrap(),
        BrimstoneBurningForm {
            target: "foe1".into(),
            burn_die_one: 4,
            burn_die_two: 6,
            burn_massive: None,
        }
    );
    assert_eq!(
        deserialize_form::<DarkCompanionMoveForm>(&form(&[
            ("companion_x", "-10"),
            ("companion_y", "15"),
            ("movement_mode", "land"),
            ("path_feet", "30"),
            ("source", "grid"),
            ("actual_route", "on"),
        ]))
        .unwrap(),
        DarkCompanionMoveForm {
            companion_x: -10,
            companion_y: 15,
            movement_mode: "land".into(),
            path_feet: 30,
            source: "grid".into(),
            actual_route: true,
        }
    );
    assert_eq!(
        deserialize_form::<CursedBlowCompleteForm>(&form(&[
            ("payment_class", "Hexblade"),
            ("slot_level", "2"),
            ("prepared_spell", ""),
            ("will_die", "11"),
            ("adjudication", "failed"),
        ]))
        .unwrap(),
        CursedBlowCompleteForm {
            payment_class: "Hexblade".into(),
            slot_level: 2,
            prepared_spell: None,
            will_die: 11,
            adjudication: "failed".into(),
        }
    );
    assert_eq!(
        deserialize_form::<ExternalFrightfulPresenceForm>(&form(&[
            ("presence_event", "fp-1"),
            ("presence_origin", "dragon"),
            ("presence_target", "self"),
            ("presence_source", "MM"),
            ("presence_confirmed", "on"),
            ("presence_radius", "120"),
            ("presence_dc", "22"),
            ("presence_save", "14"),
            ("presence_condition", "shaken"),
            ("presence_rounds", "5"),
        ]))
        .unwrap(),
        ExternalFrightfulPresenceForm {
            presence_event: "fp-1".into(),
            presence_origin: "dragon".into(),
            presence_target: "self".into(),
            presence_source: "MM".into(),
            presence_confirmed: true,
            presence_radius: 120,
            presence_dc: 22,
            presence_save: Some(14),
            presence_condition: "shaken".into(),
            presence_rounds: 5,
        }
    );

    // Divine / Paladin
    assert_eq!(
        deserialize_form::<PaladinMountCallForm>(&form(&[
            ("mount_x", "-5"),
            ("mount_y", "20"),
            ("mount_arrival_clear", "on"),
        ]))
        .unwrap(),
        PaladinMountCallForm {
            mount_x: -5,
            mount_y: 20,
            mount_arrival_clear: true,
        }
    );
    assert_eq!(
        deserialize_form::<PaladinMountBindForm>(&form(&[
            ("mount_actor", "steed"),
            ("mount_source", "PHB"),
            ("mount_gear", "saddle\n\n  barding "),
        ]))
        .unwrap(),
        PaladinMountBindForm {
            mount_actor: "steed".into(),
            mount_source: "PHB".into(),
            mount_gear: vec!["saddle".into(), "barding".into()],
        }
    );
    assert_eq!(
        deserialize_form::<ClericPreparationKindsForm>(&form(&[
            ("prepared_spell", "Bless"),
            ("ordinary_copies", "2"),
            ("domain_copies", "1"),
            ("source", "morning"),
        ]))
        .unwrap(),
        ClericPreparationKindsForm {
            prepared_spell: "Bless".into(),
            ordinary_copies: 2,
            domain_copies: 1,
            source: "morning".into(),
            actual_preparation: false,
        }
    );
    assert_eq!(
        deserialize_form::<FavoredSoulAlternativeFeatForm>(&form(&[
            ("acquisition_level", "3"),
            ("alternative_feat", "Skill Focus"),
            ("alternative_skill", "Diplomacy"),
            ("source", "CDiv"),
        ]))
        .unwrap(),
        FavoredSoulAlternativeFeatForm {
            acquisition_level: 3,
            alternative_feat: "Skill Focus".into(),
            alternative_skill: Some("Diplomacy".into()),
            source: "CDiv".into(),
        }
    );

    // Martial / Stealth
    assert_eq!(
        deserialize_form::<RegisterTrapForm>(&form(&[
            ("trap", "pit"),
            ("search_dc", "20"),
            ("disable_dc", "20"),
            ("disarmable", "on"),
        ]))
        .unwrap(),
        RegisterTrapForm {
            trap: "pit".into(),
            search_dc: 20,
            disable_dc: 20,
            magical: false,
            disarmable: true,
        }
    );
    assert_eq!(
        deserialize_form::<NativeInitiativeForm>(&form(&[
            ("initiative_event", "e1"),
            ("initiative_die", "13"),
            ("initiative_source", "combat"),
            ("initiative_fate_class", ""),
        ]))
        .unwrap(),
        NativeInitiativeForm {
            initiative_event: "e1".into(),
            initiative_die: 13,
            initiative_source: "combat".into(),
            initiative_fate_class: None,
            initiative_fate_prior: false,
        }
    );
    assert_eq!(
        deserialize_form::<ScoutBattleSaveBindForm>(&form(&[
            ("included", "-1"),
            ("other_competence", "2"),
            ("source", "sheet"),
            ("actual_total", "on"),
        ]))
        .unwrap(),
        ScoutBattleSaveBindForm {
            included: -1,
            other_competence: 2,
            source: "sheet".into(),
            actual_total: true,
        }
    );
    assert_eq!(
        deserialize_form::<SwashbucklerDodgeDefenseForm>(&form(&[
            ("attacker", "orc"),
            ("melee_attack", "on"),
        ]))
        .unwrap(),
        SwashbucklerDodgeDefenseForm {
            attacker: "orc".into(),
            melee_attack: true,
            denied_dexterity: false,
        }
    );

    // Familiars & general spell effects
    assert_eq!(
        deserialize_form::<FamiliarMasterBaseSavesForm>(&form(&[
            ("master", "wiz"),
            ("fortitude_base", "2"),
            ("reflex_base", "2"),
            ("will_base", "5"),
            ("source", "sheet"),
            ("base_only", "on"),
        ]))
        .unwrap(),
        FamiliarMasterBaseSavesForm {
            master: "wiz".into(),
            fortitude_base: 2,
            reflex_base: 2,
            will_base: 5,
            source: "sheet".into(),
            base_only: true,
        }
    );
    assert_eq!(
        deserialize_form::<ConfusionApproachForm>(&form(&[
            ("approach_x", "4"),
            ("approach_y", "-2"),
            ("approach_feet", "25"),
            ("move_available", "on"),
            ("clear_land_path", "on"),
        ]))
        .unwrap(),
        ConfusionApproachForm {
            approach_x: 4,
            approach_y: -2,
            approach_feet: 25,
            weapon_attack_impossible: false,
            move_available: true,
            clear_land_path: true,
            opportunities_resolved: false,
        }
    );
    assert_eq!(
        deserialize_form::<ConfusionFleeForm>(&form(&[
            ("flee_x", "-8"),
            ("flee_y", "12"),
            ("full_round_available", "on"),
        ]))
        .unwrap(),
        ConfusionFleeForm {
            flee_x: -8,
            flee_y: 12,
            full_round_available: true,
            clear_visible_land_path: false,
            maximum_escape_route: false,
            endurance_resolved: false,
            opportunities_resolved: false,
        }
    );
}

#[test]
fn shared_dynamic_form_helpers_preserve_wire_semantics() {
    let targets_form = form(&[
        ("s0_target_0", "ally_a"),
        ("s0_target_1", "  "),
        ("s0_target_2", "ally_b"),
        ("s0_choice", "fire"),
    ]);
    let parsed = parse_targets(&targets_form, "s0_").unwrap();
    assert_eq!(parsed.recipients, vec!["ally_a", "ally_b"]);
    assert_eq!(parsed.choice.as_deref(), Some("fire"));

    assert_eq!(roll(&form(&[("roll", "")])), Ok(None));
    assert_eq!(roll(&form(&[("roll", "17")])), Ok(Some(17)));
    assert!(roll(&BTreeMap::new()).is_err());
    assert!(roll(&form(&[("roll", "bad")])).is_err());

    assert!(spelleater_consumption(&form(&[("consume_mode", "store")]))
        .unwrap()
        .is_none());
    assert!(
        spelleater_consumption(&form(&[("consume_mode", "healing")]))
            .unwrap()
            .is_some()
    );
    assert!(spelleater_consumption(&form(&[("consume_mode", "bogus")])).is_err());

    let aura_form = form(&[
        ("a0_id", "aura-1"),
        ("a0_source", "ring"),
        ("a0_school", "Abjuration"),
        ("a0_spell_level", ""),
        ("a0_item_level", "5"),
        ("a0_distance", "20"),
        ("a0_cone", "on"),
        ("a0_stone", "0"),
        ("a0_metal", "0"),
        ("a0_wood", "0"),
        ("a0_sight", "on"),
        ("a0_die", "14"),
    ]);
    let auras = magic_aura_facts(&aura_form).unwrap();
    assert_eq!(auras.len(), 1);
    assert_eq!(auras[0].id, "aura-1");
    assert_eq!(auras[0].spell_level, None);
    assert_eq!(auras[0].item_caster_level, Some(5));
    assert_eq!(auras[0].spellcraft_die, Some(14));
    assert!(auras[0].within_cone);
    assert!(!auras[0].lead_sheet);
}
