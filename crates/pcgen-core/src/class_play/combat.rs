//! Combat state, tactics, damage events, attack wards, power attack, sunder, grapple, feint, mounted combat, movement, Knight, Loyal Beyond Death, and Samurai.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

define_play_section! {
    /// Combat state, tactics, damage events, attack wards, power attack, sunder, grapple, feint, mounted combat, movement, Knight, Loyal Beyond Death, and Samurai.
    pub struct CombatPlay {
        pub combat_state: crate::combat::CombatState,
        pub tactics: crate::tactics::TacticalState,
        pub native_damage_events: Vec<crate::combat::NativeDamageEvent>,
        pub external_attack_wards: Vec<crate::combat::ExternalAttackWard>,
        pub power_attack_history: Vec<PowerAttackRound>,
        pub sunder_objects: BTreeMap<String, crate::sunder::SunderObject>,
        pub sunder_results: BTreeMap<String, crate::sunder::SunderOutcome>,
        pub grapple_escapes: BTreeMap<String, crate::magic::GrappleEscapeOutcome>,
        pub feint_timing: BTreeMap<String, crate::magic::FeintTiming>,
        pub feint_ac_provenance: BTreeMap<String, crate::magic::FeintAcProvenance>,
        pub five_foot_steps: Vec<crate::movement::FiveFootStep>,
        pub land_movement: Option<crate::movement::LandMovementContext>,
        pub spider_climb_traversals: Vec<crate::movement::SpiderClimbTraversal>,
        pub knight_defeats: BTreeMap<String, crate::knight_defeat::KnightDefeat>,
        pub knight_tumble_checks: BTreeMap<String, crate::knight_tumble::KnightTumbleCheck>,
        pub knight_land_moves: BTreeMap<String, crate::knight_tumble::KnightLandMove>,
        pub knight_path_plans: BTreeMap<String, crate::knight_tumble::KnightPathPlan>,
        pub loyal_death_declaration: Option<crate::loyal_death::LoyalDeathDeclaration>,
        pub loyal_death_uses: Vec<crate::loyal_death::LoyalDeathUse>,
        pub loyal_death_closed_declarations: Vec<crate::loyal_death::LoyalDeathClosedDeclaration>,
        /// Source of an unresolved grave breach of bushido, distinct from alignment.
        pub samurai_dishonor: Option<String>,
        pub samurai_atonements: Vec<crate::samurai::SamuraiAtonement>,
        pub samurai_prestige_permissions: BTreeMap<String, crate::samurai::SamuraiPrestigePermission>,
        pub samurai_blade_draws: BTreeMap<String, crate::samurai::SamuraiBladeDraw>,
        pub samurai_blade_readiness: BTreeMap<String, crate::samurai::SamuraiBladeReadiness>,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerAttackRound {
    pub own_turn: u64,
    pub penalty: u32,
    pub source: String,
}
