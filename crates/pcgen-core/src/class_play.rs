//! Persisted encounter inputs and class-specific transitions, separate from derived snapshots.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MagicalTypePriority {
    PerfectSelf,
    SpiritWhoWalks,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagicalTypePrecedence {
    pub priority: MagicalTypePriority,
    pub original_type: String,
    pub monk_level: u32,
    pub spirit_shaman_level: u32,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StunnedHeldDrop {
    pub target: String,
    pub seconds: u64,
    pub items: BTreeMap<String, String>,
    pub unresolved_hands: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StunningFistStun {
    pub target: String,
    pub applied_turn: u64,
    pub ends_on_turn: u64,
    pub started: u64,
    pub ended: Option<u64>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DevotedInquisitorDaze {
    pub target: String,
    pub applied_turn: u64,
    pub ends_on_turn: u64,
    pub started: u64,
    pub ended: Option<u64>,
    pub dc: i64,
    pub die: u32,
    pub save_bonus: i32,
    pub source: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassPlay {
    #[serde(default)]
    pub loyal_death_closed_declarations: Vec<crate::loyal_death::LoyalDeathClosedDeclaration>,
    #[serde(default)]
    pub mounted_combat_used_turn: Option<u64>,
    #[serde(default)]
    pub devoted_inquisitor_dazes: Vec<DevotedInquisitorDaze>,
    #[serde(default)]
    pub stunning_fist_stuns: Vec<StunningFistStun>,
    #[serde(default)]
    pub stunned_held_drops: Vec<StunnedHeldDrop>,
    #[serde(default)]
    pub stunning_fist_used_turn: Option<u64>,
    #[serde(default)]
    pub samurai_kiai_turn: Option<u64>,
    #[serde(default)]
    pub hexblade_curse_turn: Option<u64>,
    #[serde(default)]
    pub hexblade_curse_endings: Vec<crate::hexblade::HexbladeCurseEnd>,
    #[serde(default)]
    pub five_foot_steps: Vec<crate::movement::FiveFootStep>,
    #[serde(default)]
    pub ordinary_movement_turn: Option<u64>,
    #[serde(default)]
    pub external_attack_wards: Vec<crate::combat::ExternalAttackWard>,
    #[serde(default)]
    pub throws_rounds: Vec<crate::ambush::ThrowsRound>,
    #[serde(default)]
    pub shuriken_stocks: BTreeMap<String, crate::ambush::ShurikenStock>,
    #[serde(default)]
    pub burning_link_connections: Vec<crate::ambush::BurningLinkConnection>,
    #[serde(default)]
    pub burning_link_attack: Option<crate::ambush::BurningLinkAttack>,
    #[serde(default)]
    pub burning_link_outcomes: Vec<crate::ambush::BurningLinkOutcome>,
    #[serde(default)]
    pub lacerate_hands: std::collections::BTreeMap<String, crate::painful_strike::LacerateHands>,
    #[serde(default)]
    pub lacerate_attack: Option<crate::painful_strike::LacerateAttack>,
    #[serde(default)]
    pub lacerate_outcomes: Vec<crate::painful_strike::LacerateOutcome>,
    #[serde(default)]
    pub power_attack_round: Option<PowerAttackRound>,
    #[serde(default)]
    pub native_attack_roll_turn: Option<u64>,
    #[serde(default)]
    pub power_attack_history: Vec<PowerAttackRound>,
    #[serde(default)]
    pub magical_type_precedence: Vec<MagicalTypePrecedence>,
    #[serde(default)]
    pub monk_ki_strike_suppressions: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub monk_diamond_body_suppressions: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub consumption_wound_uses: Vec<crate::consumption_mantle::ConsumptionWoundUse>,
    #[serde(default)]
    pub repose_declaration: Option<crate::repose::ReposeDeclaration>,
    #[serde(default)]
    pub repose_uses: Vec<crate::repose::ReposeUse>,
    #[serde(default)]
    pub wild_empathy_outcomes: Vec<crate::social::WildEmpathyOutcome>,
    #[serde(default)]
    pub ordinary_defensive_casting: Option<crate::ordinary_casting::DefensiveCastingDeclaration>,
    #[serde(default)]
    pub ordinary_defensive_outcomes: Vec<crate::ordinary_casting::DefensiveCastingOutcome>,
    #[serde(default)]
    pub ordinary_casting_injuries: Vec<crate::ordinary_casting::OrdinaryCastingInjury>,
    #[serde(default)]
    pub ordinary_injury_outcomes: Vec<crate::ordinary_casting::OrdinaryInjuryOutcome>,
    #[serde(default)]
    pub ordinary_distractions: Vec<crate::ordinary_casting::OrdinaryDistraction>,
    #[serde(default)]
    pub ordinary_distraction_outcomes: Vec<crate::ordinary_casting::OrdinaryDistractionOutcome>,
    #[serde(default)]
    pub sunder_objects: BTreeMap<String, crate::sunder::SunderObject>,
    #[serde(default)]
    pub sunder_results: BTreeMap<String, crate::sunder::SunderOutcome>,
    #[serde(default)]
    pub feint_timing: BTreeMap<String, crate::magic::FeintTiming>,
    #[serde(default)]
    pub feint_ac_provenance: BTreeMap<String, crate::magic::FeintAcProvenance>,
    #[serde(default)]
    pub psionic_reserve: Option<crate::magic::PsionicReserve>,
    #[serde(default)]
    pub read_magic_sessions: BTreeMap<String, ReadMagicSession>,
    #[serde(default)]
    pub dancing_lights: BTreeMap<String, DancingLights>,
    #[serde(default)]
    pub ghost_sounds: BTreeMap<String, GhostSound>,
    #[serde(default)]
    pub dark_companion: Option<DarkCompanion>,
    #[serde(default)]
    pub bardic_knack_source: Option<String>,
    #[serde(default)]
    pub spontaneous_domain_casting: Option<SpontaneousDomainCasting>,
    #[serde(default)]
    pub spontaneous_domain_changes: Vec<SpontaneousDomainChange>,
    #[serde(default)]
    pub cleric_faith_events: Vec<ClericFaithEvent>,
    #[serde(default)]
    pub cleric_war_weapon: Option<ClericWarWeapon>,
    #[serde(default)]
    pub cleric_war_history: Vec<ClericWarRetirement>,
    #[serde(default)]
    pub magic_domain_scrolls: BTreeMap<String, MagicDomainScroll>,
    #[serde(default)]
    pub scroll_decipher_attempts: Vec<ScrollDecipherAttempt>,
    #[serde(default)]
    pub scroll_creator_readings: Vec<ScrollCreatorReading>,
    #[serde(default)]
    pub barbarian_literacy: Option<BarbarianLiteracy>,
    #[serde(default)]
    pub ordinary_readings: BTreeMap<String, OrdinaryReading>,
    #[serde(default)]
    pub turning_focus_events: Vec<TurningFocusEvent>,
    #[serde(default)]
    pub cleric_polarity: Option<ClericPolarity>,
    #[serde(default)]
    pub core_spontaneous_acquisitions: Vec<CoreSpontaneousAcquisition>,
    #[serde(default)]
    pub wizard_initial_book: Option<WizardInitialBook>,
    #[serde(default)]
    pub wizard_level_books: BTreeMap<u32, WizardLevelBook>,
    #[serde(default)]
    pub wizard_specialization: Option<WizardSpecialization>,
    #[serde(default)]
    pub cleric_preparation_kinds: BTreeMap<String, ClericPreparationKinds>,
    #[serde(default)]
    pub cleric_domain_slots_spent: BTreeMap<u32, u32>,
    #[serde(default)]
    pub ghost_sound_listen_checks: BTreeMap<String, GhostSoundListenCheck>,
    #[serde(default)]
    pub read_magic_readings: BTreeMap<String, ReadMagicReading>,
    #[serde(default)]
    pub magical_inscriptions: BTreeMap<String, MagicalInscription>,
    #[serde(default)]
    pub read_magic_ward_checks: BTreeMap<String, ReadMagicWardCheck>,
    #[serde(default)]
    pub lurk_power_drain: Option<LurkPowerDrain>,
    #[serde(default)]
    pub lurk_stygian: Option<LurkStygian>,
    #[serde(default)]
    pub lurk_drained_points: Vec<LurkDrainedPoints>,
    #[serde(default)]
    pub lurk_point_payments: Vec<LurkPointPayment>,
    #[serde(default)]
    pub power_manifester_resources:
        BTreeMap<String, crate::consumption_aura::PowerManifesterResources>,
    #[serde(default)]
    pub psionic_drain_choices: BTreeMap<String, PsionicDrainChoices>,
    #[serde(default)]
    pub lurk_power_costs: BTreeMap<String, LurkPowerCost>,
    #[serde(default)]
    pub divine_mind_power_costs: BTreeMap<String, LurkPowerCost>,
    #[serde(default)]
    pub psionic_level_losses: Vec<PsionicLevelLoss>,
    #[serde(default)]
    pub paid_power_attempts: BTreeMap<String, crate::consumption_aura::PaidPowerAttempt>,
    #[serde(default)]
    pub native_power_attempts: BTreeMap<String, crate::native_powers::NativePowerAttempt>,
    #[serde(default)]
    pub native_power_effects: BTreeMap<String, crate::native_powers::NativePowerEffect>,
    #[serde(default)]
    pub native_power_suppressions: BTreeMap<String, crate::native_powers::NativePowerSuppression>,
    #[serde(default)]
    pub psionic_focus: Option<crate::magic::PsionicFocus>,
    #[serde(default)]
    pub time_mantle_damage: BTreeMap<String, crate::magic::TimeMantleDelayedDamage>,
    #[serde(default)]
    pub psionic_focus_attempts: Vec<crate::magic::PsionicFocusAttempt>,
    #[serde(default)]
    pub divine_mind_auras: Option<crate::magic::DivineMindAuraState>,
    #[serde(default)]
    pub justice_attacks: Vec<crate::magic::JusticeAttackRecord>,
    #[serde(default)]
    pub planar_aura_locations: BTreeMap<String, crate::magic::PlanarAuraLocation>,
    #[serde(default)]
    pub death_aura_observations: BTreeMap<String, crate::magic::DeathAuraObservation>,
    #[serde(default)]
    pub aura_mindlink_exchanges: BTreeMap<String, crate::magic::AuraMindlinkExchange>,
    #[serde(default)]
    pub divine_mind_aura_healing: Vec<crate::magic::DivineMindAuraHealing>,
    #[serde(default)]
    pub divine_mind_force_grants: Vec<crate::magic::DivineMindForceGrant>,
    #[serde(default)]
    pub energy_mantle_resistance: Vec<crate::magic::EnergyMantleResistance>,
    #[serde(default)]
    pub physical_power_boosts: Vec<crate::magic::PhysicalPowerBoost>,
    #[serde(default)]
    pub divine_mind_sense: Option<crate::magic::LightDarknessSense>,
    #[serde(default)]
    pub pain_mantle_uses: Vec<crate::pain_mantle::PainMantleUse>,
    #[serde(default)]
    pub fate_mantle_uses: Vec<crate::fate_granted::FateMantleUse>,
    #[serde(default)]
    pub fate_mantle_melee: Option<crate::fate_granted::FateMeleeDeclaration>,
    #[serde(default)]
    pub fate_mantle_concentration: Option<crate::fate_granted::FateConcentrationDeclaration>,
    #[serde(default)]
    pub fate_mental_checks: Vec<crate::fate_granted::FateMentalCheck>,
    #[serde(default)]
    pub loyal_death_declaration: Option<crate::loyal_death::LoyalDeathDeclaration>,
    #[serde(default)]
    pub loyal_death_uses: Vec<crate::loyal_death::LoyalDeathUse>,
    #[serde(default)]
    pub knight_defeats: BTreeMap<String, crate::knight_defeat::KnightDefeat>,
    #[serde(default)]
    pub knight_foe_turn_history: std::collections::BTreeSet<(String, String)>,
    #[serde(default)]
    pub knight_tumble_checks: BTreeMap<String, crate::knight_tumble::KnightTumbleCheck>,
    #[serde(default)]
    pub knight_land_moves: BTreeMap<String, crate::knight_tumble::KnightLandMove>,
    #[serde(default)]
    pub knight_path_plans: BTreeMap<String, crate::knight_tumble::KnightPathPlan>,
    #[serde(default)]
    pub divine_mind_sense_acquisition: Option<crate::magic::DivineMindSenseAcquisition>,
    #[serde(default)]
    pub ardent_sense: Option<crate::ardent::ArdentSense>,
    #[serde(default)]
    pub native_illumination: BTreeMap<String, crate::magic::NativeIllumination>,
    #[serde(default)]
    pub light_dispels: BTreeMap<String, crate::magic::LightDispelOutcome>,
    #[serde(default)]
    pub fate_aura_days: Vec<crate::magic::FateAuraDay>,
    #[serde(default)]
    pub fate_aura_pending: BTreeMap<String, crate::magic::FateAuraDeclaration>,
    #[serde(default)]
    pub fate_aura_uses: Vec<crate::magic::FateAuraUse>,
    #[serde(default)]
    pub rushed_diplomacy: BTreeMap<String, crate::social::RushedDiplomacyOutcome>,
    #[serde(default)]
    pub touch_incorporeal_defenses: BTreeMap<String, crate::magic::TouchIncorporealDefense>,
    #[serde(default)]
    pub physical_power_checks: BTreeMap<String, crate::magic::PhysicalPowerCheckOutcome>,
    #[serde(default)]
    pub grapple_escapes: BTreeMap<String, crate::magic::GrappleEscapeOutcome>,
    #[serde(default)]
    pub divine_mind_knowledge_checks: BTreeMap<String, crate::magic::DivineMindKnowledgeOutcome>,
    #[serde(default)]
    pub divine_mind_source_alignments: BTreeMap<String, crate::magic::DivineMindSourceAlignment>,
    #[serde(default)]
    pub divine_mind_resistance_baselines:
        BTreeMap<String, crate::magic::DivineMindResistanceBaseline>,
    #[serde(default)]
    pub divine_mind_fall: Option<crate::magic::DivineMindFall>,
    #[serde(default)]
    pub divine_mind_grace_baseline: Option<(i32, String)>,
    #[serde(default)]
    pub divine_mind_atonements: Vec<crate::magic::DivineMindAtonement>,
    #[serde(default)]
    pub divine_mind_ally_attacks: BTreeMap<String, crate::magic::DivineMindAllyWeaponOutcome>,
    #[serde(default)]
    pub divine_mind_perception_checks: BTreeMap<String, crate::magic::DivineMindPerceptionOutcome>,
    #[serde(default)]
    pub divine_mind_time_save_baselines: BTreeMap<String, crate::magic::DivineMindTimeSaveBaseline>,
    #[serde(default)]
    pub scout_battle_save_baseline: Option<ScoutBattleSaveBaseline>,
    /// Derived query context only; never persisted as an entered save component.
    #[serde(skip)]
    pub scout_battle_save_adjustment: i32,
    /// Highest current competence contribution in a bound Scout save query.
    #[serde(skip)]
    pub scout_battle_competence: Option<i32>,
    #[serde(default)]
    pub divine_mind_aura_meditations: Vec<crate::magic::DivineMindAuraMeditation>,
    #[serde(default)]
    pub divine_mind_aura_suppression: Option<(u64, String)>,
    #[serde(default)]
    pub experience: Option<crate::experience::NativeExperience>,
    #[serde(default)]
    pub spirit_forms: Vec<crate::spirit_shaman::SpiritForm>,
    #[serde(default)]
    pub spirit_form_travel: Vec<crate::spirit_shaman::SpiritFormTravel>,
    #[serde(default)]
    pub spirit_form_touches: Vec<crate::spirit_shaman::SpiritFormTouchOutcome>,
    #[serde(default)]
    pub spirit_form_spell_checks: BTreeMap<String, crate::spirit_shaman::SpiritFormSpellCheck>,
    #[serde(default)]
    pub invalidated_spirit_form_spell_checks: Vec<crate::spirit_shaman::SpiritFormSpellCheck>,
    #[serde(default)]
    pub spirit_meditation: Option<crate::spirit_shaman::SpiritMeditation>,
    #[serde(default)]
    pub spirit_detection: Option<crate::spirit_shaman::SpiritDetection>,
    #[serde(default)]
    pub guide_magic_suppressions: Vec<crate::spirit_shaman::GuideMagicSuppression>,
    #[serde(default)]
    pub spirit_detection_dispels: BTreeMap<String, crate::spirit_shaman::SpiritDetectionDispel>,
    #[serde(default)]
    pub spirit_blessing_dispels: BTreeMap<String, crate::spirit_shaman::SpiritBlessingDispel>,
    #[serde(default)]
    pub spirit_warding_dispels: BTreeMap<String, crate::spirit_shaman::SpiritWardingDispel>,
    #[serde(default)]
    pub spirit_residual_auras: BTreeMap<String, crate::spirit_shaman::SpiritResidualAura>,
    #[serde(default)]
    pub spirit_blessing_rites: Vec<crate::spirit_shaman::SpiritBlessingRite>,
    #[serde(default)]
    pub spirit_blessing: Option<crate::spirit_shaman::SpiritBlessing>,
    #[serde(default)]
    pub spirit_warding_rites: Vec<crate::spirit_shaman::SpiritWardingRite>,
    #[serde(default)]
    pub spirit_wardings: Vec<crate::spirit_shaman::SpiritWarding>,
    #[serde(default)]
    pub favored_spirit_rites: Vec<crate::spirit_shaman::FavoredSpiritRite>,
    #[serde(default)]
    pub favored_spirit_protections: Vec<crate::spirit_shaman::FavoredSpiritProtection>,
    #[serde(default)]
    pub spirit_circle_save_baselines:
        BTreeMap<String, crate::spirit_shaman::SpiritWardSaveBaseline>,
    #[serde(default)]
    pub spirit_circle_ac_baselines: BTreeMap<String, crate::spirit_shaman::SpiritWardAcBaseline>,
    #[serde(default)]
    pub past_spirit_blessings: Vec<crate::spirit_shaman::SpiritBlessing>,
    #[serde(default)]
    pub spirit_category_evidence: BTreeMap<String, crate::spirit_shaman::SpiritCategoryEvidence>,
    #[serde(default)]
    pub spirit_ward_save_baseline: Option<crate::spirit_shaman::SpiritWardSaveBaseline>,
    #[serde(default)]
    pub spirit_ward_ac_baseline: Option<crate::spirit_shaman::SpiritWardAcBaseline>,
    #[serde(default)]
    pub weakened_spirits: Vec<crate::spirit_shaman::WeakenedSpirit>,
    #[serde(default)]
    pub follow_guide_retries: BTreeMap<String, crate::rogue::SlipperyMindRetry>,
    #[serde(default)]
    pub ghost_warrior_touches: BTreeMap<String, crate::spirit_shaman::GhostWarriorTouch>,
    #[serde(default)]
    pub ghost_warrior_weapon: Option<crate::spirit_shaman::GhostWarriorWeapon>,
    #[serde(default)]
    pub spirit_possessions: BTreeMap<String, crate::spirit_shaman::SpiritPossession>,
    #[serde(default)]
    pub ended_spirit_possessions: Vec<crate::spirit_shaman::EndedSpiritPossession>,
    #[serde(default)]
    pub recorded_deaths: BTreeMap<String, crate::spirit_shaman::RecordedDeath>,
    #[serde(default)]
    pub recall_spirit_uses: Vec<crate::spirit_shaman::RecallSpiritUse>,
    #[serde(default)]
    pub native_damage_events: Vec<crate::combat::NativeDamageEvent>,
    #[serde(default)]
    pub spirit_exorcisms: BTreeMap<String, crate::spirit_shaman::SpiritExorcism>,
    #[serde(default)]
    pub spirit_possession_bans: BTreeMap<String, BTreeMap<String, u64>>,
    #[serde(default)]
    pub next_incorporeal_melee: Option<(String, u64, u32)>,
    #[serde(default)]
    pub familiar_growth_bindings: BTreeMap<String, crate::hexblade::FamiliarGrowthBinding>,
    #[serde(default)]
    pub familiar_finesse_facts: BTreeMap<String, crate::hexblade::FamiliarFinesseFact>,
    #[serde(default)]
    pub familiar_touch_contacts: BTreeMap<String, crate::hexblade::FamiliarTouchContact>,
    #[serde(default)]
    pub familiar_touch_actions: BTreeMap<String, crate::hexblade::FamiliarTouchAction>,
    #[serde(default)]
    pub familiar_touch_designation: Option<crate::hexblade::FamiliarTouchDesignation>,
    #[serde(default)]
    pub familiar_master_levels: BTreeMap<String, crate::hexblade::FamiliarMasterLevel>,
    #[serde(default)]
    pub familiar_base_save_bindings: BTreeMap<String, crate::hexblade::FamiliarBaseSaveBinding>,
    #[serde(default)]
    pub familiar_master_base_saves: BTreeMap<String, crate::hexblade::FamiliarMasterBaseSaves>,
    #[serde(default)]
    pub hexblade_familiar_binding: Option<crate::hexblade::HexbladeFamiliarBinding>,
    #[serde(default)]
    pub ordinary_familiar_health: BTreeMap<String, crate::hexblade::OrdinaryFamiliarHealth>,
    #[serde(default)]
    pub augment_familiar_sessions: BTreeMap<String, crate::hexblade::AugmentFamiliarSession>,
    #[serde(default)]
    pub familiar_resistance_baselines:
        BTreeMap<String, crate::hexblade::FamiliarResistanceBaseline>,
    #[serde(default)]
    pub familiar_enhancement_baselines:
        BTreeMap<String, crate::hexblade::FamiliarEnhancementBaseline>,
    #[serde(default)]
    pub fear_escalations: BTreeMap<String, crate::fear::FearEscalation>,
    #[serde(default)]
    pub fear_save_sources: BTreeMap<String, crate::fear::FearSaveSource>,
    #[serde(default)]
    pub hexblade_fall: Option<String>,
    #[serde(default)]
    pub hexblade_supernatural_suppressed: bool,
    #[serde(default)]
    pub hexblade_curses: Vec<crate::hexblade::HexbladeCurse>,
    #[serde(default)]
    pub hexblade_curse_save_immunity: BTreeMap<String, u64>,
    #[serde(default)]
    pub hexblade_unluck_until: Option<u64>,
    #[serde(default)]
    pub spell_defense_times: BTreeMap<String, BTreeMap<String, u64>>,
    #[serde(default)]
    pub hail_of_stone_areas: BTreeMap<String, crate::magic::HailOfStoneArea>,
    #[serde(default)]
    pub one_round_castings: BTreeMap<String, crate::magic::OneRoundCasting>,
    /// Spellbook labels normalized to lowercase; knowledge and preparations stay separate.
    #[serde(default)]
    pub wu_jen_book_access: BTreeMap<String, crate::magic::WuJenBookAccess>,
    #[serde(default)]
    pub wu_jen_writings: BTreeMap<String, crate::magic::WuJenWriting>,
    #[serde(default)]
    pub wu_jen_borrowed_preparations: Vec<crate::magic::BorrowedBookPreparation>,
    #[serde(default)]
    pub spellbook_ink: crate::magic::SpellbookInkStock,
    #[serde(default)]
    pub wu_jen_book_reconstructions: BTreeMap<String, crate::magic::WuJenBookReconstruction>,
    #[serde(default)]
    pub guardian_spirit_save: Option<crate::magic::GuardianSpiritSave>,
    #[serde(default)]
    pub wu_jen_taboo_breaches: BTreeMap<String, crate::magic::WuJenTabooBreach>,
    #[serde(default)]
    pub watchful_spirit_initiative: BTreeMap<String, crate::magic::WatchfulSpiritInitiative>,
    #[serde(default)]
    pub native_initiative_checks: BTreeMap<String, NativeInitiativeCheck>,
    #[serde(default)]
    pub lurk_solid_strike: Option<LurkSolidStrike>,
    #[serde(default)]
    pub lurk_mental_assault: Option<LurkMentalAssault>,
    #[serde(default)]
    pub lurk_ghost_touch: Option<LurkGhostTouch>,
    #[serde(default)]
    pub lurk_ignore_concealment: Option<LurkIgnoreConcealment>,
    #[serde(default)]
    pub lurk_deceptive_strike: Option<LurkDeceptiveStrike>,
    #[serde(default)]
    pub lurk_planar_attack: Option<LurkPlanarAttack>,
    #[serde(default)]
    pub lurk_unfocusing: Option<LurkUnfocusing>,
    #[serde(default)]
    pub lurk_stunning: Option<LurkStunning>,
    #[serde(default)]
    pub lurk_synaptic: Option<LurkSynaptic>,
    #[serde(default)]
    pub synaptic_blocks: Vec<SynapticBlock>,
    #[serde(default)]
    pub lurk_stuns: Vec<StunningFistStun>,
    #[serde(default)]
    pub external_psionic_focus: BTreeMap<String, ExternalPsionicFocus>,
    #[serde(default)]
    pub favored_soul_resistances: BTreeMap<u32, FavoredSoulResistanceChoice>,
    #[serde(default)]
    pub favored_soul_weapon_feats: BTreeMap<u32, FavoredSoulWeaponFeat>,
    #[serde(default)]
    pub favored_soul_alternative_feats: BTreeMap<u32, FavoredSoulAlternativeFeat>,
    #[serde(default)]
    pub favored_soul_deitys_favor: Option<String>,
    #[serde(default)]
    pub deity_favor_uses: BTreeMap<String, DeityFavorUse>,
    #[serde(default)]
    pub favored_soul_dr_choice: Option<FavoredSoulDrChoice>,
    #[serde(default)]
    pub favored_soul_wing_choice: Option<FavoredSoulWingChoice>,
    #[serde(default)]
    pub favored_soul_suppression: Option<String>,
    #[serde(default)]
    pub lurk_deceptive_defenses: BTreeMap<String, LurkDeceptiveDefense>,
    #[serde(default)]
    pub lurk_aligned_attack: Option<LurkAlignedAttack>,
    #[serde(default)]
    pub lurk_sneak_undead: Option<LurkSneakUndead>,
    #[serde(default)]
    pub lurk_sneak_constructs: Option<LurkSneakConstructs>,
    #[serde(default)]
    pub lurk_extra_sneak: Option<LurkExtraSneak>,
    #[serde(default)]
    pub lurk_powers: BTreeMap<u32, crate::lurk::PowerAcquisition>,
    #[serde(default)]
    pub native_power_turns: BTreeMap<String, u64>,
    #[serde(default)]
    pub frightful_presence_events: BTreeMap<String, crate::fear::FrightfulPresenceEvent>,
    #[serde(default)]
    pub frightful_presence_save_immunity: BTreeMap<String, BTreeMap<String, u64>>,
    #[serde(default)]
    pub draconic_aura: Option<crate::dragon_aura::DraconicAura>,
    #[serde(default)]
    pub draconic_vigor_last_turn: Option<u64>,
    #[serde(default)]
    pub shared_draconic_adaptation: Option<crate::dragon_aura::SharedDraconicAdaptation>,
    #[serde(default)]
    pub draconic_adaptation_effects: BTreeMap<String, crate::dragon_aura::DraconicAdaptationEffect>,
    #[serde(default)]
    pub draconic_adaptation_activations: Vec<crate::dragon_aura::DraconicAdaptationActivation>,
    #[serde(default)]
    pub draconic_feather_descents: Vec<crate::dragon_aura::DraconicFeatherDescent>,
    #[serde(default)]
    pub draconic_adaptation_magic_suppressed: bool,
    #[serde(default)]
    pub draconic_adaptation_suppression_sources:
        BTreeMap<String, std::collections::BTreeSet<String>>,
    #[serde(default)]
    pub draconic_ventriloquism: BTreeMap<String, crate::dragon_aura::VentriloquismProjection>,
    #[serde(default)]
    pub spider_climb_traversals: Vec<crate::movement::SpiderClimbTraversal>,
    #[serde(default)]
    pub hamper_magic_attack: Option<crate::spelltheft::HamperMagicAttack>,
    #[serde(default)]
    pub eldritch_erosion_attack: Option<crate::ambush::EldritchErosionAttack>,
    #[serde(default)]
    pub eldritch_erosion_effects: BTreeMap<String, crate::ambush::EldritchErosionEffect>,
    #[serde(default)]
    pub hinder_attack: Option<crate::ambush_hinder::HinderAttack>,
    #[serde(default)]
    pub hinder_effects: Vec<crate::ambush_hinder::HinderEffect>,
    #[serde(default)]
    pub hinder_land_profiles: BTreeMap<String, crate::ambush_hinder::HinderLandProfile>,
    #[serde(default)]
    pub hinder_moves: BTreeMap<String, crate::ambush_hinder::HinderMove>,
    #[serde(default)]
    pub bardic_knowledge_events: BTreeMap<String, crate::bard::BardicKnowledgeEvent>,
    #[serde(default)]
    pub dazzling_strike_attack: Option<crate::sensory_ambush::DazzlingStrikeAttack>,
    #[serde(default)]
    pub ring_the_ear_attack: Option<crate::sensory_ambush::RingTheEarAttack>,
    #[serde(default)]
    pub sensory_ambush_effects: Vec<crate::sensory_ambush::SensoryAmbushEffect>,
    #[serde(default)]
    pub painful_strike_attack: Option<crate::painful_strike::PainfulStrikeAttack>,
    #[serde(default)]
    pub painful_strike_targets: BTreeMap<String, crate::painful_strike::PainfulStrikeTarget>,
    #[serde(default)]
    pub painful_strike_effects: Vec<crate::painful_strike::PainfulStrikeEffect>,
    #[serde(default)]
    pub weaken_heart_attack: Option<crate::weaken_heart::WeakenHeartAttack>,
    #[serde(default)]
    pub weaken_heart_effects: Vec<crate::weaken_heart::WeakenHeartEffect>,
    #[serde(default)]
    pub weaken_heart_attempts: Vec<crate::weaken_heart::WeakenHeartAttempt>,
    #[serde(default)]
    pub weaken_heart_checks: Vec<crate::weaken_heart::WeakenHeartCheck>,
    #[serde(default)]
    pub corruption_aura_check: Option<crate::corruption_aura::CorruptionAuraCheck>,
    #[serde(default)]
    pub corruption_aura_outcomes: BTreeMap<String, crate::corruption_aura::CorruptionAuraOutcome>,
    #[serde(default)]
    pub corruption_sla_attempts: BTreeMap<String, crate::corruption_aura::CorruptionSlaAttempt>,
    #[serde(default)]
    pub cursed_blow_opportunity: Option<crate::spelltheft::CursedBlowOpportunity>,
    #[serde(default)]
    pub cursed_blow_effects: Vec<crate::spelltheft::CursedBlowEffect>,
    /// Source of an unresolved grave breach of bushido, distinct from alignment.
    #[serde(default)]
    pub samurai_dishonor: Option<String>,
    #[serde(default)]
    pub samurai_atonements: Vec<crate::samurai::SamuraiAtonement>,
    #[serde(default)]
    pub samurai_advancement_lock: Option<String>,
    #[serde(default)]
    pub samurai_prestige_permissions: BTreeMap<String, crate::samurai::SamuraiPrestigePermission>,
    #[serde(default)]
    pub samurai_kiai_bonus: Option<i32>,
    #[serde(default)]
    pub samurai_blade_draws: BTreeMap<String, crate::samurai::SamuraiBladeDraw>,
    #[serde(default)]
    pub samurai_blade_readiness: BTreeMap<String, crate::samurai::SamuraiBladeReadiness>,
    #[serde(default)]
    pub samurai_native_draw_events: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub hampered_magic: BTreeMap<String, crate::spelltheft::HamperMagicEffect>,
    #[serde(default)]
    pub spellskill: Option<crate::spelltheft::SpellskillEffect>,
    #[serde(default)]
    pub ascetic_mage_empowerment: Option<AsceticMageEmpowerment>,
    #[serde(default)]
    pub nonlethal_wounds: BTreeMap<String, NonlethalWounds>,
    #[serde(default)]
    pub dragon_commune: Option<DragonCommune>,
    #[serde(default)]
    pub paladin_fall: Option<crate::tactics::PaladinFall>,
    #[serde(default)]
    pub paladin_courage_suppression: Option<String>,
    #[serde(default)]
    pub paladin_courage_suppressions: std::collections::BTreeSet<String>,
    #[serde(default)]
    pub paladin_atonements: Vec<crate::tactics::PaladinAtonement>,
    #[serde(default)]
    pub paladin_mount: Option<PaladinMount>,
    #[serde(default)]
    pub paladin_mount_deaths: Vec<PaladinMountDeath>,
    #[serde(default)]
    pub land_movement: Option<crate::movement::LandMovementContext>,
    #[serde(default)]
    pub companion_shared_spells: BTreeMap<String, crate::druid::CompanionSharedSpell>,
    #[serde(default)]
    pub companion_shared_end_reasons: BTreeMap<String, String>,
    #[serde(default)]
    pub companion_ceremony: Option<crate::druid::CompanionCeremony>,
    /// Released/deceased companion records remain historical and inactive.
    #[serde(default)]
    pub animal_companion_retired: bool,
    #[serde(default)]
    pub thousand_faces: Option<crate::druid::ThousandFacesState>,
    #[serde(default)]
    pub wild_shape: Option<crate::druid::WildShapeState>,
    #[serde(default)]
    pub druid_prohibited_equipment_worn: bool,
    #[serde(default)]
    pub druid_fall: Option<crate::druid::DruidFall>,
    #[serde(default)]
    pub wild_shape_end_source: Option<String>,
    #[serde(default)]
    pub druid_atonements: Vec<crate::druid::DruidAtonement>,
    #[serde(default)]
    pub druid_equipment_lockout_until: Option<u64>,
    #[serde(default)]
    pub druid_equipment_uses: BTreeMap<String, crate::druid::DruidEquipmentUse>,
    /// Plane frozen at creation of each persistent casting.
    #[serde(default)]
    pub casting_planes: BTreeMap<String, EncounterPlane>,
    /// Scene plane facts; absent actors default to Material.
    #[serde(default)]
    pub actor_planes: BTreeMap<String, EncounterPlane>,
    #[serde(default)]
    pub empty_body: Option<EmptyBodyState>,
    /// Dimension Door action lock in the encounter's six-second turn model.
    #[serde(default)]
    pub dimension_door_actions_until: Option<u64>,
    /// Actual own-turn identity takes precedence over legacy elapsed seconds.
    #[serde(default)]
    pub dimension_door_action_turn: Option<u64>,
    #[serde(default)]
    pub pending_quivering_palm: Option<String>,
    /// Victim -> absolute expiration; multiple weekly uses may overlap.
    #[serde(default)]
    pub quivering_palms: BTreeMap<String, u64>,
    /// Positive competence components already included in recorded totals.
    #[serde(default)]
    pub attack_competence_included: BTreeMap<String, i32>,
    #[serde(default)]
    pub fortitude_competence_included: BTreeMap<String, i32>,
    #[serde(default)]
    pub greatness: Vec<crate::bard::GreatnessPerformance>,
    #[serde(default)]
    pub song_of_freedom: Option<crate::bard::FreedomPerformance>,
    #[serde(default)]
    pub heroics: Vec<crate::bard::HeroicsPerformance>,
    #[serde(default)]
    pub bard_suggestions: BTreeMap<String, crate::bard::BardSuggestion>,
    #[serde(default)]
    pub bard_suggestion_sources: BTreeMap<String, crate::bard::BardSuggestionSource>,
    #[serde(default)]
    pub bard_suggestion_suppressions: BTreeMap<String, std::collections::BTreeSet<String>>,
    #[serde(default)]
    pub performance_injuries: Vec<crate::bard::PerformanceInjury>,
    #[serde(default)]
    pub fascinate: Option<crate::bard::FascinatePerformance>,
    #[serde(default)]
    pub fascinate_immunity: BTreeMap<String, u64>,
    /// Casting -> listener -> countersong round expiration already retried.
    #[serde(default)]
    pub countersong_retries: BTreeMap<String, BTreeMap<String, u64>>,
    #[serde(default)]
    pub countersong: Option<crate::bard::CountersongPerformance>,
    #[serde(default)]
    pub competence: Option<crate::bard::CompetencePerformance>,
    /// Positive morale components already included in recorded save totals.
    #[serde(default)]
    pub save_morale_included: BTreeMap<String, BTreeMap<String, i32>>,
    #[serde(default)]
    pub courage: Option<crate::bard::CouragePerformance>,
    /// Previous performances whose listener-specific lingering effects remain.
    #[serde(default)]
    pub lingering_courage: Vec<crate::bard::CouragePerformance>,
    #[serde(default)]
    pub traps: BTreeMap<String, crate::rogue::TrapRecord>,
    #[serde(default)]
    pub woodland_stride_moves: BTreeMap<String, crate::tracking::WoodlandStrideMove>,
    #[serde(default)]
    pub tracking_attempts: BTreeMap<String, Vec<crate::tracking::TrackingAttempt>>,
    #[serde(default)]
    pub trap_weapon_attacks: BTreeMap<String, crate::rogue::TrapWeaponAttack>,
    #[serde(default)]
    pub slippery_mind: BTreeMap<String, crate::rogue::SlipperyMindRetry>,
    #[serde(default)]
    pub ability_recovery_days: Vec<crate::rogue::AbilityRecoveryDay>,
    #[serde(default)]
    pub aging: crate::aging::AgingState,
    #[serde(default)]
    pub pending_smite_target: Option<String>,
    /// Explicit target alignment facts; absence is unknown.
    #[serde(default)]
    pub actor_evil: BTreeMap<String, bool>,
    /// Disease names with unresolved special cure prerequisites, by actor.
    #[serde(default)]
    pub disease_cure_blocks: BTreeMap<String, Vec<String>>,
    /// Explicit scene subtypes used by source-sensitive class rules.
    #[serde(default)]
    pub actor_subtypes: BTreeMap<String, Vec<String>>,
    /// NPC attitudes toward the current character; distinct from allegiance or control.
    #[serde(default)]
    pub social_attitudes: BTreeMap<String, crate::social::Attitude>,
    #[serde(default)]
    pub combat_state: crate::combat::CombatState,
    #[serde(default)]
    pub tactics: crate::tactics::TacticalState,
    #[serde(default)]
    pub necromancy: crate::necromancy::NecromancyState,
    #[serde(default)]
    pub encounter: AbilityEncounter,
    #[serde(default)]
    pub concentration_checks: BTreeMap<String, ConcentrationCheck>,
    #[serde(default)]
    pub health: BTreeMap<String, HitPoints>,
    #[serde(default)]
    pub protections: BTreeMap<String, Protections>,
    #[serde(default)]
    pub cast_effects: BTreeMap<String, CastEffect>,
    #[serde(default)]
    pub defenses: BTreeMap<String, SpellDefenses>,
    #[serde(default)]
    pub resources: ClassResources,
    #[serde(default)]
    pub actors: BTreeMap<String, SceneActor>,
    pub air_spent: u32,
    pub air_commands: BTreeMap<String, u32>,
    pub air_effects: BTreeMap<String, AirEffect>,
    pub spells: BTreeMap<String, ControlledSpell>,
    /// Incremented on every committed transition to reject duplicate/stale form submissions.
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerAttackRound {
    pub own_turn: u64,
    pub penalty: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NonlethalWounds {
    /// Fast-healable wounds form a subset of this magically healable total.
    /// Legacy absent values preserve the former shared eligible subset.
    #[serde(default)]
    pub magical_healing_eligible: Option<u32>,
    pub amount: u32,
    pub fast_healing_eligible: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragonCommune {
    #[serde(default)]
    pub distractions: Vec<DragonCommuneDistraction>,
    #[serde(default)]
    pub casting_maintained_until: u64,
    #[serde(default)]
    pub injuries: Vec<DragonCommuneInjury>,
    #[serde(default)]
    pub end_reason: Option<String>,
    pub ready_at: u64,
    pub expires: u64,
    pub question_limit: u32,
    pub ended: bool,
    pub answers: Vec<DragonCommuneAnswer>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DragonCommuneDistractionKind {
    VigorousMotion,
    ViolentMotion,
    WindRain,
    WindDebris,
    Grappling,
    Entangled,
    DistractingSpell { save_dc: u32 },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragonCommuneDistraction {
    pub kind: DragonCommuneDistractionKind,
    pub source: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub difficulty: i64,
    pub passed: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragonCommuneInjury {
    pub damage: i64,
    pub continuous: bool,
    pub die: Option<u32>,
    pub total: Option<i64>,
    pub passed: Option<bool>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DragonCommuneAnswer {
    pub question: String,
    pub answer: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmptyBodyState {
    pub started: u64,
    pub expires: u64,
    pub reserved_rounds: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EncounterPlane {
    Material,
    Ethereal,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AbilityEncounter {
    #[serde(default)]
    pub cooldowns: BTreeMap<String, u64>,
    pub seconds: u64,
    pub combat: BTreeMap<String, CombatFacts>,
    pub conditions: Vec<EncounterCondition>,
    pub last_used: BTreeMap<String, u64>,
    pub rage: Option<RageState>,
    pub rage_used: bool,
    pub fatigued: bool,
    pub feints: BTreeMap<String, u64>,
    pub fear_immunity: BTreeMap<String, u64>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CombatFacts {
    pub fear_immune: bool,
    pub touch_ac: i32,
    pub hit_dice: u32,
    pub intelligence: u32,
    pub sense_motive: i32,
    pub base_attack_bonus: i32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncounterCondition {
    pub aura_radius_feet: Option<u32>,
    pub source: String,
    pub target: String,
    pub name: String,
    pub remaining_seconds: Option<u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RageState {
    pub remaining_seconds: u32,
    pub ability_bonus: i32,
    pub will_bonus: i32,
    pub hp_bonus: i64,
    pub tireless: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureRequest {
    /// Current initiative fact for abilities that begin only during own action.
    #[serde(default)]
    pub during_own_action: bool,
    /// PHB II does not state Daunting Challenge's duration.
    #[serde(default)]
    pub duration_ruling: Option<FeatureDurationRuling>,
    #[serde(default)]
    pub affliction: crate::necromancy::AfflictionRolls,
    pub class_id: String,
    pub feature: String,
    pub target: String,
    pub roll: Option<u32>,
    pub opposed_roll: Option<u32>,
    pub amount: u32,
    pub damage_roll: Option<i64>,
    pub saves: BTreeMap<String, u32>,
    pub massive_rolls: BTreeMap<String, u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureDurationRuling {
    pub rounds: u32,
    pub reason: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainLevelRuling {
    pub level: u32,
    pub reason: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlledSpell {
    pub spell: String,
    pub original_caster: String,
    pub original_caster_level: u32,
    pub spell_level: u32,
    pub original_divine: bool,
    pub concentration: bool,
    pub controllable: bool,
    pub dismissible: bool,
    /// None means no fixed duration limit; the concentration/tail rule still applies.
    pub remaining_rounds: Option<u32>,
    pub concentration_tail_rounds: u32,
    pub tail_remaining: Option<u32>,
    /// Variables fixed at original casting, never recomputed for the new controller.
    pub variables: BTreeMap<String, String>,
    pub controller: SpellController,
    pub control_mode: Option<ControlMode>,
    pub awaiting_reassertion: bool,
    pub ended: Option<String>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpellController {
    Original,
    Incantatrix,
    None,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlMode {
    Seize,
    Snatch,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum ControlEvent {
    Acquire {
        mode: ControlMode,
        track: String,
        distance_feet: u32,
        willing: bool,
        roll: u32,
        original_roll: u32,
    },
    Maintain,
    Lapse,
    Reassert {
        roll: u32,
    },
    DeclineReassertion,
    Dismiss {
        track: String,
        roll: u32,
        original_roll: u32,
    },
    AdvanceTime {
        rounds: u32,
    },
    Dispel,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AirMode {
    TurnEarth,
    RebukeAir,
    BolsterAir,
    DispelTurning,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirTarget {
    pub id: String,
    pub hit_dice: u32,
    pub turning_resistance: u32,
    pub distance_feet: u32,
    pub total_cover: bool,
    pub air: bool,
    pub earth: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirRequest {
    pub mode: AirMode,
    pub roll: u32,
    pub damage_die_1: u32,
    pub damage_die_2: u32,
    pub targets: Vec<AirTarget>,
    pub original_turning_check: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AirEffect {
    pub outcome: String,
    pub rounds: u32,
    pub effective_hit_dice: Option<u32>,
}

/// Resource expenditure survives page loads. Refreshes are explicit calendar events.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassResources {
    #[serde(default)]
    pub prepared_spent: BTreeMap<String, u32>,
    pub daily: BTreeMap<String, u32>,
    pub weekly: BTreeMap<String, u32>,
    pub wings_seconds: u32,
    /// Victim IDs protected from the same possessor; seconds remaining.
    pub exorcised: BTreeMap<String, BTreeMap<String, u32>>,
    pub tapestry: Option<TapestryState>,
    pub slots_spent: BTreeMap<String, BTreeMap<u32, u32>>,
    pub turning_spent: u32,
    pub instant_spent: u32,
    pub trigger_items: BTreeMap<String, TriggerItem>,
    pub sudden_spent: BTreeMap<String, u32>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TapestryState {
    pub casting_track: String,
    pub members: Vec<String>,
    pub remaining_seconds: u32,
    pub stored: Vec<StoredWeaving>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredWeaving {
    #[serde(default)]
    pub source_class: Option<String>,
    #[serde(default)]
    pub penetration_bonus: i32,
    #[serde(default)]
    pub bypass_sr: bool,
    #[serde(default)]
    pub cloaked_casting: Option<CloakedCastingTarget>,
    pub spell: String,
    pub caster_level: i32,
    pub save_dc: i32,
    pub effective_level: i32,
    pub duration: Option<String>,
    pub range: crate::magic::SpellRange,
    pub range_feet: Option<u32>,
    pub metamagic: Vec<crate::magic::SpellRule>,
    pub targets: crate::magic::TapestryTargets,
    pub material_cost_gp: u32,
    pub xp_cost: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerItem {
    pub powers: BTreeMap<String, TriggerPower>,
    pub kind: TriggerKind,
    pub caster_level: u32,
    pub casting_track: String,
    pub charges: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriggerPower {
    pub spell: String,
    pub spell_list: String,
    pub base_charges: u32,
    /// A pre-heightened power's effective spell level, as specified by the item.
    pub heightened_level: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerKind {
    Wand,
    Staff,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetBody {
    Living,
    Undead,
    Construct,
    LivingConstruct,
    Object,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetPath {
    Clear,
    Obscured,
    Solid,
    TransparentSolid,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaladinMount {
    pub actor_id: String,
    pub source: String,
    pub gear: Vec<String>,
    pub absent_actor: Option<SceneActor>,
    pub called_until: Option<u64>,
    #[serde(default)]
    pub save_facts: Option<PaladinMountSaveFacts>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaladinMountSaveFacts {
    pub source: String,
    /// Fortitude, Reflex, Will; base bonuses only, without ability modifiers.
    pub own_base: [i32; 3],
    /// Base components already present in entered scene saving-throw totals.
    pub included_base: [i32; 3],
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaladinMountDeath {
    pub actor_id: String,
    pub seconds: u64,
    pub paladin_level: u32,
    pub source: String,
    pub dropped_gear: Vec<String>,
}
/// Current encounter facts, not user-supplied rules verdicts. Coordinates are
/// occupied 5-foot squares on a planar battle grid; `self` identifies the caster.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SceneActor {
    pub body: TargetBody,
    pub creature_type: String,
    pub dead: bool,
    pub allied: bool,
    pub willing: bool,
    pub unconscious: bool,
    pub x: i32,
    pub y: i32,
    pub space: u32,
    pub touch_reach_feet: u32,
    /// Current path from caster to actor. Fog blocks sight but not effect;
    /// glass blocks effect but not sight. This is an environmental fact.
    pub path: TargetPath,
}
impl SceneActor {
    pub fn living(&self) -> bool {
        !self.dead && matches!(self.body, TargetBody::Living | TargetBody::LivingConstruct)
    }
    pub fn willing(&self) -> bool {
        self.willing || self.unconscious
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpellDefenses {
    pub fortitude: i32,
    pub reflex: i32,
    pub will: i32,
    pub spell_resistance: u32,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoutBattleSaveBaseline {
    pub entered_fortitude: i32,
    pub included_battle_fortitude: i32,
    pub other_competence: i32,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NativeInitiativeCheck {
    pub die: u32,
    pub modifier: i32,
    pub total: i64,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkExtraSneak {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub dice: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkSolidStrike {
    #[serde(default)]
    pub activated_turn: Option<u64>,
    pub started: u64,
    pub expires: u64,
    pub power_points: u32,
    pub damage: i32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkMentalAssault {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub ability: String,
    pub damage: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeityFavorDurationRuling {
    pub selected: String,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeityFavorUse {
    #[serde(default)]
    pub equal_duration_ruling: Option<DeityFavorDurationRuling>,
    pub targets: std::collections::BTreeSet<String>,
    pub seconds: u64,
    pub spell_level: u32,
    pub actual_class_level: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulAlternativeFeat {
    pub acquisition: crate::tactics::ClassFeatAcquisition,
    pub original_feat: String,
    pub weapon: String,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulWeaponFeat {
    pub feat_id: String,
    pub feat_name: String,
    pub weapon: String,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulWingChoice {
    pub appearance: String,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulDrChoice {
    pub bypass: String,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FavoredSoulResistanceChoice {
    pub energy: crate::magic::Energy,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalPsionicFocus {
    pub focused: bool,
    #[serde(default)]
    pub available: Option<u32>,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SynapticBlock {
    pub target: String,
    pub expires: u64,
    pub ends_on_turn: Option<u64>,
    pub source: String,
}
impl SynapticBlock {
    /// Preserve a captured turn boundary if encounter tracking is temporarily absent.
    pub fn active(&self, seconds: u64, current_turn: Option<u64>) -> bool {
        self.ends_on_turn.map_or(self.expires > seconds, |end| {
            current_turn.is_none_or(|turn| turn < end)
        })
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkSynaptic {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub source: String,
    pub save: Option<LurkUnfocusingSave>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStunning {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub source: String,
    pub save: Option<LurkStunningSave>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStunningSave {
    pub target: String,
    pub seconds: u64,
    pub die: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkUnfocusing {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub source: String,
    pub save: Option<LurkUnfocusingSave>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkUnfocusingSave {
    pub target: String,
    pub seconds: u64,
    pub die: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPlanarAttack {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub power_points: u32,
    pub alignment: String,
    pub source: String,
    pub roll: Option<LurkPlanarRoll>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPlanarRoll {
    pub target: String,
    pub seconds: u64,
    pub alignment: String,
    pub dice: Vec<u32>,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkDeceptiveStrike {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkDeceptiveDefense {
    pub seconds: u64,
    pub normal_ac: i32,
    pub included_dodge: i32,
    pub uncanny_dodge: bool,
    pub effective_rogue_level: u32,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkIgnoreConcealment {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkGhostTouch {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkAlignedAttack {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub alignment: String,
    pub owner_alignment: String,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkSneakConstructs {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkSneakUndead {
    pub activated_turn: Option<u64>,
    pub expires: u64,
    pub source: String,
}
/// Origin of an effect, recorded at creation rather than inferred from school.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EffectOrigin {
    #[default]
    Spell,
    SpellLike {
        actor_id: String,
        creature_type: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CastEffect {
    #[serde(default)]
    pub cloaked_casting: Option<CloakedCastingTarget>,
    /// Original source corporeality; effect theft must retain this snapshot.
    #[serde(default)]
    pub caster_incorporeal: Option<bool>,
    /// Native spirit classification at original casting, not the effect thief's.
    #[serde(default)]
    pub caster_spirit: Option<bool>,
    #[serde(default)]
    pub native_ranged_attack_required: bool,
    #[serde(default)]
    pub native_blast: Option<crate::warlock::BlastParameters>,
    /// Original casting actor; absent legacy events were cast by self.
    /// Effect theft changes the recipient, never this source identity.
    #[serde(default)]
    pub caster_actor: Option<String>,
    #[serde(default)]
    pub prepared_metamagic: Vec<crate::magic::SpellRule>,
    #[serde(default)]
    pub recurring_damage: bool,
    #[serde(default)]
    pub origin: EffectOrigin,
    pub source_class: Option<String>,
    /// Original donor track for transferred energy, not a grant of self's class features.
    #[serde(default)]
    pub donor_source_class: Option<String>,
    #[serde(default)]
    pub original_arcane: Option<bool>,
    /// Lower bound from the original casting track, not its metamagic slot cost.
    #[serde(default)]
    pub original_base_spell_level: Option<u32>,
    /// Actual effective level, including Heighten, separate from slot cost.
    #[serde(default)]
    pub original_effective_spell_level: Option<u32>,
    /// Prepared or spontaneous resource level actually committed by the source.
    #[serde(default)]
    pub original_resource_spell_level: Option<u32>,
    /// One attack's flat HP-damage rider, not a modification of the spell dice.
    #[serde(default)]
    pub attack_damage_bonus: i32,
    pub requires_touch: bool,
    pub contact_sequence: u32,
    pub duration_multiplier: u32,
    #[serde(default)]
    pub impact: Option<crate::combat::TouchImpact>,
    #[serde(default)]
    pub damage_kind: Option<crate::combat::DamageKind>,
    #[serde(default)]
    pub targeting: Option<crate::magic::TargetingRule>,
    #[serde(default)]
    pub hit_point_damage: Option<bool>,
    #[serde(default)]
    pub undead_immunity: Option<bool>,
    #[serde(default)]
    pub bypass_sr: bool,
    pub energy: Option<crate::magic::Energy>,
    pub round: u32,
    pub rounds: u32,
    pub ended: bool,
    pub bound_target: Option<String>,
    pub sr_results: BTreeMap<String, bool>,
    pub spell: String,
    pub caster_level: i32,
    pub save_dc: i32,
    pub penetration_bonus: i32,
    pub defense: Option<crate::magic::SpellDefenseRule>,
    pub damage_bounds: Option<(i64, i64)>,
    /// Frozen per-projectile bounds, preserving a once-per-casting Edge bonus.
    #[serde(default)]
    pub damage_packets: Vec<(i64, i64)>,
    pub shared_damage: bool,
    pub shared_damage_roll: Option<i64>,
    pub resolved: BTreeMap<String, DefenseOutcome>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DefenseOutcome {
    pub resisted: bool,
    pub saved: Option<bool>,
    pub damage: Option<i64>,
    pub effect: String,
    pub facts: Vec<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DefenseRequest {
    #[serde(default)]
    pub absorb: Option<crate::spelltheft::AbsorbSpellRequest>,
    /// This effect is delivered by a trap, rather than the character casting on itself.
    #[serde(default)]
    pub trap: bool,
    #[serde(default)]
    pub effect_roll: Option<u32>,
    #[serde(default)]
    pub dispel_rolls: BTreeMap<String, u32>,
    #[serde(default)]
    pub destination: Option<(i32, i32)>,
    #[serde(default)]
    pub destination_path: Option<TargetPath>,
    pub massive_roll: Option<u32>,
    pub target: String,
    pub sr_roll: Option<u32>,
    pub save_roll: Option<u32>,
    pub waive_save: bool,
    pub sr_lowered: bool,
    pub damage_roll: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HitPoints {
    pub maximum: i64,
    pub current: i64,
    pub temporary: i64,
    pub stable: bool,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Protections {
    pub resistance: BTreeMap<crate::magic::Energy, u32>,
    pub immunity: Vec<crate::magic::Energy>,
    /// SR-style spell immunity. Does not stop spells which do not allow SR.
    pub spell_immunity: bool,
    pub evasion: Evasion,
    pub armor_blocks_evasion: bool,
    pub helpless: bool,
    pub bound_or_squeezing: bool,
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Evasion {
    #[default]
    None,
    Evasion,
    Improved,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConcentrationCheck {
    pub spell: String,
    pub dc: i64,
    pub success: Option<bool>,
    pub fact: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyImmunity {
    Sickened,
    Nauseated,
    MindAffecting,
    Poison,
    Sleep,
    Paralysis,
    Stunning,
    Dazed,
    Disease,
    DeathEffects,
    CriticalHits,
    /// Independently sourced immunity to precision damage, not ordinary criticals.
    PrecisionDamage,
    NonlethalDamage,
    AbilityDrain,
    EnergyDrain,
    PhysicalAbilityDamage,
    Fatigue,
    Exhaustion,
    FortitudeUnlessObjectOrHarmless,
    MassiveDamage,
}
impl TargetBody {
    pub fn immunities(self) -> &'static [BodyImmunity] {
        use BodyImmunity::*;
        if self == Self::Undead {
            &[
                MindAffecting,
                Poison,
                Sleep,
                Paralysis,
                Stunning,
                Disease,
                DeathEffects,
                CriticalHits,
                NonlethalDamage,
                AbilityDrain,
                EnergyDrain,
                PhysicalAbilityDamage,
                Fatigue,
                Exhaustion,
                FortitudeUnlessObjectOrHarmless,
                MassiveDamage,
            ]
        } else {
            &[]
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AsceticMageEmpowerment {
    pub bonus: u32,
    pub expires: u64,
    pub ends_at_turn: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPowerDrain {
    pub activated_turn: u64,
    pub expires: u64,
    pub greater: bool,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkDrainedPoints {
    pub target: String,
    pub remaining: u32,
    pub drained: u32,
    pub usable_turn: u64,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStygian {
    pub activated_turn: u64,
    pub expires: u64,
    pub power_points: u32,
    pub source: String,
    pub impact: Option<LurkStygianImpact>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStygianImpact {
    pub target: String,
    pub seconds: u64,
    pub die: u32,
    pub resistance_passed: bool,
    pub source: String,
    #[serde(default)]
    pub resistance_check: Option<LurkStygianResistanceCheck>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkStygianResistanceCheck {
    pub resistance: u32,
    pub die: u32,
    pub native_lurk_manifester_level: u32,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPointPayment {
    pub seconds: u64,
    pub turn: Option<u64>,
    pub purpose: String,
    pub ordinary_paid: u32,
    pub temporary_paid: u32,
    pub allocations: Vec<LurkPointAllocation>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPointAllocation {
    pub pool_index: usize,
    pub amount: u32,
    pub before: u32,
    pub after: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsionicDrainChoices {
    pub resources: Vec<String>,
    pub seconds: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PsionicLevelLoss {
    pub target: String,
    pub resource: String,
    pub power: String,
    pub power_level: u32,
    pub points_lost: u32,
    pub expires: u64,
    pub source: String,
    pub choice_source: String,
    pub ended: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LurkPowerCost {
    pub points: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CloakedCastingTarget {
    pub target: String,
    pub class_level: u32,
    pub penetration_bonus: i32,
    pub bypass_sr: bool,
    #[serde(default)]
    pub targets: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadMagicSession {
    pub started: u64,
    pub expires: u64,
    pub caster_level: i32,
    pub source: String,
    pub ended: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadMagicReading {
    pub session: String,
    pub writing: String,
    pub started: u64,
    pub completed: u64,
    pub pages: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagicalInscription {
    /// Identity of this exact physical inscription, including folio/section.
    pub document: String,
    pub pages: u32,
    pub source: String,
    pub deciphered: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadMagicWardCheck {
    pub session: String,
    pub inscription: String,
    pub document: String,
    pub kind: String,
    pub spell_level: Option<u32>,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub dc: u32,
    pub passed: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DancingLightPoint {
    pub position: [i32; 2],
    pub ended: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DancingLights {
    #[serde(default)]
    pub moves: Vec<DancingLightMove>,
    pub started: u64,
    pub expires: u64,
    pub range_feet: u32,
    pub plane: EncounterPlane,
    pub points: Vec<DancingLightPoint>,
    pub source: String,
    pub ended: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DancingLightMove {
    pub seconds: u64,
    pub round: u64,
    pub positions: Vec<[i32; 2]>,
    pub path_feet: Vec<u32>,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostSound {
    #[serde(default)]
    pub proofs: BTreeMap<String, String>,
    #[serde(default)]
    pub warnings: BTreeMap<String, GhostSoundWarning>,
    #[serde(default)]
    pub warning_disbelief: BTreeMap<String, GhostSoundDisbelief>,
    pub position: [i32; 2],
    pub plane: EncounterPlane,
    pub started: u64,
    pub expires: u64,
    pub character: String,
    pub human_volume: u32,
    pub save_dc: i32,
    pub source: String,
    pub ended: Option<String>,
    pub heard: BTreeMap<String, String>,
    pub disbelief: BTreeMap<String, GhostSoundDisbelief>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostSoundDisbelief {
    pub seconds: u64,
    pub die: u32,
    pub bonus: i32,
    pub passed: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostSoundWarning {
    pub from: String,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostSoundListenCheck {
    #[serde(default)]
    pub listener_position: Option<[i32; 2]>,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub reactive_from_movement: bool,
    pub casting: String,
    pub listener: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub base_dc: i32,
    pub distance_feet: u32,
    pub doors: u32,
    pub walls: u32,
    pub distracted: bool,
    pub dc: i64,
    pub passed: bool,
    pub retry: bool,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DarkCompanion {
    pub selection_source: String,
    pub ritual: Option<DarkCompanionRitual>,
    pub position: Option<[i32; 2]>,
    pub plane: EncounterPlane,
    pub suppressed: Option<String>,
    pub dispelled_until: Option<u64>,
    #[serde(default)]
    pub events: Vec<DarkCompanionEvent>,
    #[serde(default)]
    pub pending_recall: Option<String>,
    #[serde(default)]
    pub prior_rituals: Vec<DarkCompanionRitual>,
    #[serde(default)]
    pub movements: Vec<DarkCompanionMove>,
    #[serde(default)]
    pub suppression_causes: BTreeMap<String, String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DarkCompanionRitual {
    pub started: u64,
    pub ready: u64,
    pub payment_source: String,
    pub completed: bool,
    pub interrupted: Option<String>,
    #[serde(default)]
    pub interrupted_at: Option<u64>,
    #[serde(default)]
    pub completed_at: Option<u64>,
    #[serde(default)]
    pub completion_source: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DarkCompanionEvent {
    pub seconds: u64,
    pub kind: String,
    pub source: String,
    pub position: Option<[i32; 2]>,
    pub spell_level: u32,
    pub reforms_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DarkCompanionMove {
    pub turn: u64,
    pub seconds: u64,
    pub from: [i32; 2],
    pub to: [i32; 2],
    pub mode: String,
    pub speed: u32,
    pub path_feet: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpontaneousDomainCasting {
    pub domain: String,
    pub source: String,
    pub selected_at: u64,
    #[serde(default)]
    pub original_cure: Option<bool>,
    #[serde(default)]
    pub polarity_source: Option<String>,
    #[serde(default)]
    pub context: Option<SpontaneousDomainContext>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericPreparationKinds {
    pub spell: String,
    pub level: u32,
    pub copies: u32,
    pub ordinary: u32,
    pub domain: u32,
    pub source: String,
    pub seconds: u64,
    #[serde(default)]
    pub ordinary_spent: u32,
    #[serde(default)]
    pub domain_spent: u32,
    #[serde(default)]
    pub spending_history: Vec<ClericPreparationSpending>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericPreparationSpending {
    pub seconds: u64,
    pub ordinary: u32,
    pub domain: u32,
    pub aggregate: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpontaneousDomainContext {
    pub alignment: String,
    pub deity: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpontaneousDomainChange {
    pub previous: SpontaneousDomainCasting,
    pub replacement: String,
    pub reason: String,
    pub source: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericFaithEvent {
    pub restored: bool,
    pub seconds: u64,
    pub deity: Option<String>,
    pub alignment: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericWarWeapon {
    pub deity: String,
    pub weapon: String,
    pub focus_feat: String,
    pub martial_feat: Option<String>,
    pub source: String,
    pub seconds: u64,
    #[serde(default)]
    pub deity_alignment: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericWarRetirement {
    pub grant: ClericWarWeapon,
    pub seconds: u64,
    pub reason: String,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MagicDomainScroll {
    pub document: String,
    pub spell: String,
    pub spell_level: u32,
    pub caster_level: u32,
    pub source: String,
    pub registered: u64,
    pub consumed: bool,
}

/// A physical-writing check; successful reading is not scroll activation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScrollDecipherAttempt {
    pub document: String,
    pub scroll: String,
    pub seconds: u64,
    pub die: u32,
    pub total: i64,
    pub dc: u32,
    pub school_modifier: i32,
    #[serde(default)]
    pub included_school_modifier: bool,
    pub scroll_synergy: i32,
    #[serde(default)]
    pub included_scroll_synergy: bool,
    #[serde(default)]
    pub take_ten: bool,
    #[serde(default)]
    pub threatened_or_distracted: bool,
    pub source: String,
    pub success: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScrollCreatorReading {
    pub document: String,
    pub scroll: String,
    pub creator: String,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BarbarianLiteracy {
    pub skill_points: u32,
    pub character_level: u32,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OrdinaryReading {
    pub document: String,
    pub language: String,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurningFocusEvent {
    pub symbol: String,
    pub presented: bool,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClericPolarity {
    pub cure: bool,
    pub alignment: String,
    pub deity: Option<String>,
    pub seconds: u64,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoreSpontaneousAcquisition {
    pub class_id: String,
    pub class_level: u32,
    pub spell: String,
    pub spell_level: u32,
    pub replaced: Option<String>,
    pub seconds: u64,
    pub source: String,
    #[serde(default)]
    pub charisma: Option<i32>,
    #[serde(default)]
    pub known_limit: Option<u32>,
    #[serde(default)]
    pub highest_castable: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WizardInitialBook {
    pub book: String,
    pub intelligence: i32,
    pub spells: Vec<crate::DraftSpell>,
    pub source: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WizardLevelBook {
    pub class_level: u32,
    pub book: String,
    pub intelligence: i32,
    pub highest_castable: u32,
    pub spells: Vec<crate::DraftSpell>,
    pub source: String,
    pub seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WizardSpecialization {
    pub school: Option<String>,
    pub prohibited: Vec<String>,
    pub source: String,
    pub seconds: u64,
}
