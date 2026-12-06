//! Strongly-typed delegation router for sibling `*_forms` modules.
//!
//! `TrackingDelegatedOp` explicitly enumerates every operation forwarded to
//! `super::super::tracking_forms::execute`, while `DelegatedOp` enumerates every operation
//! forwarded to the other sibling form modules (including explicit variants replacing the
//! former `combat_*`, `tactical_*`, and `necro_*` prefix guards).

use crate::forms::{FormError, FormResult};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::Deserialize;
use std::collections::BTreeMap;

/// Operations delegated directly to `tracking_forms::execute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum TrackingDelegatedOp {
    ScoutFlawlessStride,
    Tracking,
    TrailPresence,
    HideOpposed,
    HideEligibility,
    Undergrowth,
    AgeTransition,
}

/// Operations delegated to all other sibling `*_forms` modules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum DelegatedOp {
    // --- hinder_forms ---
    HinderLandProfile,
    HinderQueue,
    HinderClear,
    HinderLandMove,

    // --- sensory_ambush_forms ---
    DazzlingStrikeQueue,
    DazzlingStrikeClear,
    RingTheEarQueue,
    RingTheEarClear,

    // --- native_powers_forms ---
    NativePowerManifest,
    NativePowerSuppression,
    NativePowerDismiss,

    // --- painful_strike_forms ---
    PainfulStrikeTarget,
    PainfulStrikeQueue,
    PainfulStrikeClear,
    LacerateHands,
    LacerateQueue,
    LacerateClear,
    LaceratePickup,
    BurningLinkRecord,
    BurningLinkEnd,
    BurningLinkQueue,
    BurningLinkClear,

    // --- weaken_heart_forms ---
    WeakenHeartQueue,
    WeakenHeartClear,
    WeakenHeartCheck,

    // --- shuriken_forms ---
    ShurikenStock,
    ShurikenAttack,
    ShurikenExternalThrow,
    ShurikenRecover,
    FlurryOfThrows,
    AttackWardRecord,
    AttackWardEnd,
    FiveFootStep,

    // --- ordinary_casting_forms ---
    OrdinaryDefensiveQueue,
    OrdinaryDefensiveClear,
    OrdinaryInjuryQueue,
    OrdinaryInjuryClear,
    OrdinaryDistractionQueue,
    OrdinaryDistractionClear,

    // --- repose_forms ---
    ReposeDeclare,
    ReposeClear,

    // --- consumption_mantle_forms ---
    ConsumptionWoundReaction,

    // --- pain_mantle_forms ---
    PainMantleActivate,

    // --- loyal_death_forms ---
    LoyalDeathDeclare,
    LoyalDeathSpell,
    LoyalDeathRedirect,
    LoyalDeathOrder,
    LoyalDeathClear,
    LoyalDeathSettle,

    // --- fate_granted_forms ---
    FateMantleCheck,
    FateMantleMeleeQueue,
    FateMantleMeleeClear,
    FateConcentrationQueue,
    FateConcentrationClear,
    FateMentalCheck,

    // --- sunder_forms ---
    SunderRegister,
    SunderDefendingWeapon,
    SunderAttack,

    // --- fate_aura_forms ---
    FateCampaignDay,
    FateAuraQueue,
    FateAuraCancel,

    // --- consumption_aura_forms ---
    PowerManifesterRegister,
    ManifestationPowerRegister,
    PaidPowerAttempt,

    // --- corruption_aura_forms ---
    CorruptionAuraQueue,
    CorruptionAuraClear,
    CorruptionSlaMaterialize,

    // --- spellbook_learning_forms ---
    WritingReconstructionBegin,
    WritingReconstructionAbandon,
    WritingRegister,
    WritingDecipher,
    WritingStudyBegin,
    WritingStudyComplete,
    WritingStudyAbandon,
    WritingInkSupply,
    WritingInscriptionBegin,
    WritingInscriptionAbandon,

    // --- monk_forms ---
    MonkLoad,
    DeflectArrows,
    StunningFistDeclare,
    MonkFlurry,
    EmptyBodyShunt,
    ActorPlane,
    EmptyBodyStart,
    EmptyBodyEnd,
    MonkCommunication,
    AbundantStep,
    PalmDeclare,
    PalmBlow,
    PalmTrigger,

    // --- combat_forms (explicit replacement for `combat_*` prefix guard) ---
    CombatWeapon,
    CombatDr,
    CombatPowerAttack,
    CombatStenchSr,
    CombatStench,

    // --- tactical_forms (explicit replacement for `tactical_*` prefix guard + `melee`) ---
    TacticalFacts,
    TacticalAttackEvent,
    TacticalTouch,
    TacticalObjectContact,
    TacticalChannel,
    MeleeWeaponAttack,

    // --- necromancy_forms (explicit replacement for `necro_*` prefix guard) ---
    NecroOrder,
    NecroSpell,
    NecroRebuild,
    NecroFacts,
    NecroArmDisease,
    NecroArmDrain,
    NecroDiseaseDay,
    NecroCure,
    NecroRecover,
    NecroBolster,
    NecroFocus,
    NecroExternalTurning,
    NecroDispelTurning,
    NecroTurn,
    NecroRebuke,
    NecroRelease,

    // --- favored_spirits_forms ---
    FavoredSpiritsBegin,
    FavoredSpiritsComplete,
    FavoredSpiritsInjury,
    FavoredSpiritsManage,

    // --- experience_forms ---
    NativeXpInitialize,
    NativeXpChange,
    NativeXpRebind,

    // --- paladin_detection_forms ---
    PaladinDetectStart,
    PaladinDetectStudy,
    PaladinDetectInjury,
    PaladinDetectEnd,
    PaladinEvilResidual,

    // --- spirit_shaman_forms ---
    SpiritMeditationBegin,
    SpiritMeditationComplete,
    SpiritMeditationInterrupt,
    SpiritRecovery,
    SpiritChastise,
    SpiritFollowGuide,
    SpiritGhostWarriorTouch,
    SpiritGhostWarriorWeapon,
    SpiritFormSuppression,
    SpiritFormMove,
    SpiritFormMaterialize,
    SpiritFormSpellCheck,
    SpiritFormTouch,
    SpiritFormActivate,
    SpiritFormEnd,
    SpiritPossessionEnd,
    SpiritPossessionRecord,
    SpiritExorcism,
    SpiritExternalDeath,
    SpiritRecall,
    SpiritAfflictionOrigin,

    // --- spirit_detection_forms ---
    SpiritGuideClassAssign,
    SpiritGuideClassResume,
    SpiritGuideSuppression,
    SpiritDetectDispel,
    SpiritGuideResume,
    SpiritGuideDetect,
    SpiritDetectStart,
    SpiritDetectStudy,
    SpiritDetectInjury,
    SpiritDetectEnd,
    SpiritDetectResidual,

    // --- spirit_warding_forms ---
    SpiritWardingDispel,
    SpiritWardingBegin,
    SpiritWardingComplete,
    SpiritWardingInterrupt,
    SpiritWardingInjury,
    SpiritWardingPath,
    SpiritWardingManage,
    SpiritCircleSaveBaseline,
    SpiritCircleAcBaseline,

    // --- spirit_blessing_forms ---
    SpiritBlessingDispel,
    SpiritBlessingBegin,
    SpiritBlessingComplete,
    SpiritBlessingInterrupt,
    SpiritBlessingInjury,
    SpiritBlessingManage,
    SpiritBlessingAcBaseline,
    SpiritBlessingSaveBaseline,
    SpiritCategoryEvidence,

    // --- samurai_forms ---
    SamuraiKiai,
    SamuraiBladeInitialize,
    SamuraiDraw,
    SamuraiSheathe,
    SamuraiDaisho,
    SamuraiDishonor,
    SamuraiAtonement,
    SamuraiPrestigePermission,
    SamuraiStaredown,
    SamuraiBladeDraw,
    SamuraiPresence,

    // --- hexblade_forms ---
    HexbladeCurse,
    HexbladeCurseRemove,
    HexbladeUnluck,

    // --- favored_enemy_forms ---
    FavoredEnemySkill,
    ActorSubtypes,

    // --- druid_forms ---
    AsceticMageEmpower,
    WildShapeForcedReturn,
    CompanionSharedEnd,
    DruidFall,
    DruidAtonement,
    DruidEquipmentUse,
    DruidEquipmentViolation,
    AnimalCompanionSynchronize,
    AnimalCompanionEnchantmentSave,
    AnimalCompanionHandle,
    AnimalCompanionCeremonyInterrupt,
    ThousandFacesChange,
    ThousandFacesEnd,
    WildShapeAttacks,
    WildShapeStart,
    WildShapeEnd,

    // --- knight_defense_forms ---
    KnightLoyaltyLucky,
    KnightRallyPresence,
    KnightRallyRecord,
    KnightRallyRetry,
    KnightCallBattle,
    KnightCodeViolation,
    KnightLoyaltyRecord,
    KnightLoyaltyNative,
    KnightLoyaltyExternal,
    KnightLandMovement,
    KnightLandMovementClear,
    KnightShieldBlock,
    KnightFoeTurn,
    KnightFoeTurnEnd,
    KnightAc,
    KnightTerrain,
    KnightLandPath,
    KnightPathPlan,
    KnightVigilant,

    // --- mounted_forms ---
    SpiritFormWeaponZero,
    SpiritFormWeaponDefense,
    ShieldAllyActivate,
    ShieldAllyEndTurn,
    ShieldAllyCommit,
    RecordRidingMount,
    IncomingWeaponHit,
    MountedCombatReaction,
    IncomingWeaponCancelledClose,
    IncomingWeaponDamage,

    // --- bard_forms ---
    HeroicsHearingResumed,
    HeroicsHearingEnded,
    HeroicsStart,
    HeroicsStop,
    BardSuggestion,
    BardSuggestionRestoredSr,
    BardSuggestionComplete,
    FascinateThreat,
    FascinateStart,
    FascinateMaintain,
    CountersongStop,
    CountersongRetry,
    CountersongRound,
    CompetenceStart,
    CompetenceMaintain,
    CompetenceCheck,
    CourageStart,
    CourageStop,
    CourageListener,
    SaveMoraleIncluded,
    GreatnessHearingEnded,
    GreatnessCompetence,
    GreatnessStart,
    GreatnessStop,
    BardConcentration,
    FreedomRelease,
    FreedomStart,
    FreedomMaintain,
    FreedomStop,

    // --- rogue_forms ---
    SkillTotal,
    DefensiveRoll,

    // --- paladin_forms ---
    PaladinSmite,

    // --- social_forms ---
    WildEmpathy,

    // --- feature_forms ---
    BardicKnowledge,
    DragonVitality,
    DragonCommuneBegin,
    DragonCommuneDistraction,
    DragonCommuneMaintain,
    DragonCommuneInjury,
    DragonCommuneEnd,
    DragonCommuneAnswer,
    ResolveFeature,
    CombatFacts,
    EndRage,
    AbilityTime,
    EndAbilityEncounter,

    // --- scene_forms ---
    SceneActor,

    // --- item_forms ---
    RegisterTrigger,
    UseTrigger,
    RegisterPreset,

    // --- defense_forms ---
    SaveDefenses,
    ResolveDefenses,
    SaveHealth,
    AdvanceEffect,
    DyingTurn,
    EnvironmentalCheck,
    RestArmorFatigue,
    SleepArmor,
    HardGroundFall,
    DamageConcentration,
}

pub(super) fn execute_tracking(
    _op: TrackingDelegatedOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    super::super::tracking_forms::execute(engine, d, f)
}

pub(super) fn execute_delegated(
    op: DelegatedOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<PlayResult> {
    if let Some(res) = try_execute_combat_and_mantles(op, engine, d, f) {
        return res;
    }
    if let Some(res) = try_execute_spirits_and_classes(op, engine, d, f) {
        return res;
    }
    if let Some(res) = try_execute_mounted_bard_and_core(op, engine, d, f) {
        return res;
    }
    Err("Unknown delegated operation".into())
}

fn try_execute_combat_and_mantles(
    op: DelegatedOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Option<FormResult<PlayResult>> {
    use DelegatedOp as D;
    let res = match op {
        D::HinderLandProfile | D::HinderQueue | D::HinderClear | D::HinderLandMove => {
            super::super::hinder_forms::execute(engine, d, f)
        }
        D::DazzlingStrikeQueue
        | D::DazzlingStrikeClear
        | D::RingTheEarQueue
        | D::RingTheEarClear => super::super::sensory_ambush_forms::execute(engine, d, f),
        D::NativePowerManifest | D::NativePowerSuppression | D::NativePowerDismiss => {
            super::super::native_powers_forms::execute(engine, d, f)
        }
        D::PainfulStrikeTarget
        | D::PainfulStrikeQueue
        | D::PainfulStrikeClear
        | D::LacerateHands
        | D::LacerateQueue
        | D::LacerateClear
        | D::LaceratePickup
        | D::BurningLinkRecord
        | D::BurningLinkEnd
        | D::BurningLinkQueue
        | D::BurningLinkClear => super::super::painful_strike_forms::execute(engine, d, f),
        D::WeakenHeartQueue | D::WeakenHeartClear | D::WeakenHeartCheck => {
            super::super::weaken_heart_forms::execute(engine, d, f)
        }
        D::ShurikenStock
        | D::ShurikenAttack
        | D::ShurikenExternalThrow
        | D::ShurikenRecover
        | D::FlurryOfThrows
        | D::AttackWardRecord
        | D::AttackWardEnd
        | D::FiveFootStep => super::super::shuriken_forms::execute(engine, d, f),
        D::OrdinaryDefensiveQueue
        | D::OrdinaryDefensiveClear
        | D::OrdinaryInjuryQueue
        | D::OrdinaryInjuryClear
        | D::OrdinaryDistractionQueue
        | D::OrdinaryDistractionClear => {
            super::super::ordinary_casting_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::ReposeDeclare | D::ReposeClear => super::super::repose_forms::execute(engine, d, f),
        D::ConsumptionWoundReaction => {
            super::psionic_aura_mantles::execute_consumption_mantle(engine, d, f)
        }
        D::PainMantleActivate => super::psionic_aura_mantles::execute_pain_mantle(engine, d, f),
        D::LoyalDeathDeclare
        | D::LoyalDeathSpell
        | D::LoyalDeathRedirect
        | D::LoyalDeathOrder
        | D::LoyalDeathClear
        | D::LoyalDeathSettle => {
            super::super::loyal_death_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::FateMantleCheck
        | D::FateMantleMeleeQueue
        | D::FateMantleMeleeClear
        | D::FateConcentrationQueue
        | D::FateConcentrationClear
        | D::FateMentalCheck => super::super::fate_granted_forms::execute(engine, d, f),
        D::SunderRegister | D::SunderDefendingWeapon | D::SunderAttack => {
            super::super::sunder_forms::execute(engine, d, f)
        }
        D::FateCampaignDay | D::FateAuraQueue | D::FateAuraCancel => {
            super::psionic_aura_mantles::execute_fate_aura(engine, d, f)
        }
        D::PowerManifesterRegister | D::ManifestationPowerRegister | D::PaidPowerAttempt => {
            super::psionic_aura_mantles::execute_consumption_aura(engine, d, f)
        }
        D::CorruptionAuraQueue | D::CorruptionAuraClear | D::CorruptionSlaMaterialize => {
            super::psionic_aura_mantles::execute_corruption_aura(engine, d, f)
        }
        D::WritingReconstructionBegin
        | D::WritingReconstructionAbandon
        | D::WritingRegister
        | D::WritingDecipher
        | D::WritingStudyBegin
        | D::WritingStudyComplete
        | D::WritingStudyAbandon
        | D::WritingInkSupply
        | D::WritingInscriptionBegin
        | D::WritingInscriptionAbandon => {
            super::super::spellbook_learning_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::MonkLoad
        | D::DeflectArrows
        | D::StunningFistDeclare
        | D::MonkFlurry
        | D::EmptyBodyShunt
        | D::ActorPlane
        | D::EmptyBodyStart
        | D::EmptyBodyEnd
        | D::MonkCommunication
        | D::AbundantStep
        | D::PalmDeclare
        | D::PalmBlow
        | D::PalmTrigger => {
            super::super::monk_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::CombatWeapon
        | D::CombatDr
        | D::CombatPowerAttack
        | D::CombatStenchSr
        | D::CombatStench => {
            super::super::combat_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::TacticalFacts
        | D::TacticalAttackEvent
        | D::TacticalTouch
        | D::TacticalObjectContact
        | D::TacticalChannel => super::super::tactical_forms::execute(engine, d, f),
        D::MeleeWeaponAttack => {
            super::super::tactical_forms::melee(engine, d, f).map_err(FormError::from)
        }
        D::NecroOrder
        | D::NecroSpell
        | D::NecroRebuild
        | D::NecroFacts
        | D::NecroArmDisease
        | D::NecroArmDrain
        | D::NecroDiseaseDay
        | D::NecroCure
        | D::NecroRecover
        | D::NecroBolster
        | D::NecroFocus
        | D::NecroExternalTurning
        | D::NecroDispelTurning
        | D::NecroTurn
        | D::NecroRebuke
        | D::NecroRelease => {
            super::super::necromancy_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::FavoredSpiritsBegin
        | D::FavoredSpiritsComplete
        | D::FavoredSpiritsInjury
        | D::FavoredSpiritsManage => {
            super::super::favored_spirits_forms::execute(engine, d, f).map_err(FormError::from)
        }
        _ => return None,
    };
    Some(res)
}

fn try_execute_spirits_and_classes(
    op: DelegatedOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Option<FormResult<PlayResult>> {
    use DelegatedOp as D;
    let res = match op {
        D::NativeXpInitialize | D::NativeXpChange | D::NativeXpRebind => {
            super::super::experience_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::PaladinDetectStart
        | D::PaladinDetectStudy
        | D::PaladinDetectInjury
        | D::PaladinDetectEnd
        | D::PaladinEvilResidual => super::super::paladin_detection_forms::execute(engine, d, f),
        D::SpiritMeditationBegin
        | D::SpiritMeditationComplete
        | D::SpiritMeditationInterrupt
        | D::SpiritRecovery
        | D::SpiritChastise
        | D::SpiritFollowGuide
        | D::SpiritGhostWarriorTouch
        | D::SpiritGhostWarriorWeapon
        | D::SpiritFormSuppression
        | D::SpiritFormMove
        | D::SpiritFormMaterialize
        | D::SpiritFormSpellCheck
        | D::SpiritFormTouch
        | D::SpiritFormActivate
        | D::SpiritFormEnd
        | D::SpiritPossessionEnd
        | D::SpiritPossessionRecord
        | D::SpiritExorcism
        | D::SpiritExternalDeath
        | D::SpiritRecall
        | D::SpiritAfflictionOrigin => super::super::spirit_shaman_forms::execute(engine, d, f),
        D::SpiritGuideClassAssign
        | D::SpiritGuideClassResume
        | D::SpiritGuideSuppression
        | D::SpiritDetectDispel
        | D::SpiritGuideResume
        | D::SpiritGuideDetect
        | D::SpiritDetectStart
        | D::SpiritDetectStudy
        | D::SpiritDetectInjury
        | D::SpiritDetectEnd
        | D::SpiritDetectResidual => super::super::spirit_detection_forms::execute(engine, d, f),
        D::SpiritWardingDispel
        | D::SpiritWardingBegin
        | D::SpiritWardingComplete
        | D::SpiritWardingInterrupt
        | D::SpiritWardingInjury
        | D::SpiritWardingPath
        | D::SpiritWardingManage
        | D::SpiritCircleSaveBaseline
        | D::SpiritCircleAcBaseline => {
            super::super::spirit_warding_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::SpiritBlessingDispel
        | D::SpiritBlessingBegin
        | D::SpiritBlessingComplete
        | D::SpiritBlessingInterrupt
        | D::SpiritBlessingInjury
        | D::SpiritBlessingManage
        | D::SpiritBlessingAcBaseline
        | D::SpiritBlessingSaveBaseline
        | D::SpiritCategoryEvidence => {
            super::super::spirit_blessing_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::SamuraiKiai
        | D::SamuraiBladeInitialize
        | D::SamuraiDraw
        | D::SamuraiSheathe
        | D::SamuraiDaisho
        | D::SamuraiDishonor
        | D::SamuraiAtonement
        | D::SamuraiPrestigePermission
        | D::SamuraiStaredown
        | D::SamuraiBladeDraw
        | D::SamuraiPresence => {
            super::super::samurai_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::HexbladeCurse | D::HexbladeCurseRemove | D::HexbladeUnluck => {
            super::super::hexblade_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::FavoredEnemySkill => {
            super::super::favored_enemy_forms::skill(engine, d, f).map_err(FormError::from)
        }
        D::ActorSubtypes => {
            super::super::favored_enemy_forms::subtypes(d, f).map_err(FormError::from)
        }
        D::AsceticMageEmpower
        | D::WildShapeForcedReturn
        | D::CompanionSharedEnd
        | D::DruidFall
        | D::DruidAtonement
        | D::DruidEquipmentUse
        | D::DruidEquipmentViolation
        | D::AnimalCompanionSynchronize
        | D::AnimalCompanionEnchantmentSave
        | D::AnimalCompanionHandle
        | D::AnimalCompanionCeremonyInterrupt
        | D::ThousandFacesChange
        | D::ThousandFacesEnd
        | D::WildShapeAttacks
        | D::WildShapeStart
        | D::WildShapeEnd => super::super::druid_forms::execute(engine, d, f),
        D::KnightLoyaltyLucky
        | D::KnightRallyPresence
        | D::KnightRallyRecord
        | D::KnightRallyRetry
        | D::KnightCallBattle
        | D::KnightCodeViolation
        | D::KnightLoyaltyRecord
        | D::KnightLoyaltyNative
        | D::KnightLoyaltyExternal
        | D::KnightLandMovement
        | D::KnightLandMovementClear
        | D::KnightShieldBlock
        | D::KnightFoeTurn
        | D::KnightFoeTurnEnd
        | D::KnightAc
        | D::KnightTerrain
        | D::KnightLandPath
        | D::KnightPathPlan
        | D::KnightVigilant => {
            super::super::knight_defense_forms::execute(engine, d, f).map_err(FormError::from)
        }
        _ => return None,
    };
    Some(res)
}

fn try_execute_mounted_bard_and_core(
    op: DelegatedOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Option<FormResult<PlayResult>> {
    use DelegatedOp as D;
    let res = match op {
        D::SpiritFormWeaponZero
        | D::SpiritFormWeaponDefense
        | D::ShieldAllyActivate
        | D::ShieldAllyEndTurn
        | D::ShieldAllyCommit
        | D::RecordRidingMount
        | D::IncomingWeaponHit
        | D::MountedCombatReaction
        | D::IncomingWeaponCancelledClose
        | D::IncomingWeaponDamage => super::super::mounted_forms::execute(engine, d, f),
        D::HeroicsHearingResumed
        | D::HeroicsHearingEnded
        | D::HeroicsStart
        | D::HeroicsStop
        | D::BardSuggestion
        | D::BardSuggestionRestoredSr
        | D::BardSuggestionComplete
        | D::FascinateThreat
        | D::FascinateStart
        | D::FascinateMaintain
        | D::CountersongStop
        | D::CountersongRetry
        | D::CountersongRound
        | D::CompetenceStart
        | D::CompetenceMaintain
        | D::CompetenceCheck
        | D::CourageStart
        | D::CourageStop
        | D::CourageListener
        | D::SaveMoraleIncluded
        | D::GreatnessHearingEnded
        | D::GreatnessCompetence
        | D::GreatnessStart
        | D::GreatnessStop
        | D::BardConcentration
        | D::FreedomRelease
        | D::FreedomStart
        | D::FreedomMaintain
        | D::FreedomStop => super::super::bard_forms::execute(engine, d, f),
        D::SkillTotal => {
            super::super::rogue_forms::skill_total(engine, d, f).map_err(FormError::from)
        }
        D::DefensiveRoll => super::super::rogue_forms::defensive(engine, d, f),
        D::PaladinSmite => super::super::paladin_forms::smite(engine, d, f),
        D::WildEmpathy => {
            super::super::social_forms::execute(engine, d, f).map_err(FormError::from)
        }
        D::BardicKnowledge
        | D::DragonVitality
        | D::DragonCommuneBegin
        | D::DragonCommuneDistraction
        | D::DragonCommuneMaintain
        | D::DragonCommuneInjury
        | D::DragonCommuneEnd
        | D::DragonCommuneAnswer
        | D::ResolveFeature
        | D::CombatFacts
        | D::EndRage
        | D::AbilityTime
        | D::EndAbilityEncounter => super::super::feature_forms::execute(engine, d, f),
        D::SceneActor => super::super::scene_forms::execute(engine, d, f).map_err(FormError::from),
        D::RegisterTrigger | D::UseTrigger | D::RegisterPreset => {
            super::super::item_forms::execute(engine, d, f)
        }
        D::SaveDefenses
        | D::ResolveDefenses
        | D::SaveHealth
        | D::AdvanceEffect
        | D::DyingTurn
        | D::EnvironmentalCheck
        | D::RestArmorFatigue
        | D::SleepArmor
        | D::HardGroundFall
        | D::DamageConcentration => {
            super::super::defense_forms::execute(engine, d, f).map_err(FormError::from)
        }
        _ => return None,
    };
    Some(res)
}
