//! Multi-modal weapon usage mode, `WieldTopology`, off-turn reaction, and
//! 4-step `RealSize -> SacredWeapon -> VirtualSize` base-die evaluation.
//!
//! Eliminates weapon-blueprint cloning and off-turn state swaps by evaluating
//! all legal [`WeaponUsageMode`]s of a single [`WeaponSpec`] simultaneously,
//! scoping ability replacements by [`AttackDelivery`], tracking turn-persisted
//! [`WieldTopology`] grips and shield/buckler leases, and auditing every stage
//! of the 4-step damage-die calculus.

use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
use pcgen_core::rational::Rational;
use pcgen_core::weapon_modes::{
    step_damage_die, step_damage_die_by_delta, AttackDelivery, BaseDieSpec, CreatureSize,
    DieSizeChart, DoubleWeaponEnd, DrawAction, PostThrowState, WeaponSpec, WeaponUsageMode,
    WieldTopology,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Delivery scope controlling which attack modes a feature or stat-replacement rule applies to.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "scope", content = "deliveries", rename_all = "snake_case")]
pub enum FeatureDeliveryScope {
    /// Applies strictly to one delivery channel (e.g. *Finesse Training* -> `Melee` only).
    OnlyDelivery(AttackDelivery),
    /// Applies across every legal delivery mode of the weapon (e.g. *Way of the Shooting Star*).
    AnyWeaponDelivery,
    /// Applies to an explicit subset of delivery channels.
    Deliveries(Vec<AttackDelivery>),
}

impl FeatureDeliveryScope {
    pub fn matches(&self, delivery: AttackDelivery) -> bool {
        match self {
            Self::OnlyDelivery(expected) => *expected == delivery,
            Self::AnyWeaponDelivery => true,
            Self::Deliveries(allowed) => allowed.contains(&delivery),
        }
    }
}

/// Ability-score replacement rule for weapon attack and/or damage rolls.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StatReplacementRule {
    pub source: String,
    /// Optional weapon identifier filter (case-insensitive); `None` matches any weapon.
    pub weapon_id_filter: Option<String>,
    pub scope: FeatureDeliveryScope,
    pub replaces_attack: bool,
    pub replaces_damage: bool,
    /// Ability key (e.g. `"DEX"`, `"CHA"`, `"WIS"`, `"INT"`).
    pub ability: String,
}

impl StatReplacementRule {
    pub fn applies_to_weapon(&self, weapon: &WeaponSpec, delivery: AttackDelivery) -> bool {
        if !self.scope.matches(delivery) {
            return false;
        }
        match &self.weapon_id_filter {
            Some(expected) => {
                weapon.id.eq_ignore_ascii_case(expected)
                    || weapon.name.eq_ignore_ascii_case(expected)
            }
            None => true,
        }
    }
}

/// Character combat flags and ability modifiers supplied to multi-modal weapon evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WeaponEvalContext {
    /// Ability modifiers keyed by uppercase ability code (`"STR"`, `"DEX"`, `"CHA"`, ...).
    pub ability_mods: BTreeMap<String, i32>,
    pub has_weapon_finesse: bool,
    pub has_quick_draw: bool,
    pub has_two_weapon_fighting: bool,
    pub has_double_slice: bool,
    pub has_improved_shield_bash: bool,
    pub has_unhindering_shield: bool,
    /// Active attack/damage stat replacement rules (e.g. *Finesse Training*, *Way of the Shooting Star*).
    pub stat_replacements: Vec<StatReplacementRule>,
}

impl WeaponEvalContext {
    pub fn ability_mod(&self, key: &str) -> i32 {
        self.ability_mods
            .get(&key.to_ascii_uppercase())
            .copied()
            .unwrap_or(0)
    }
}

/// Thrown weapon action economy separating `draw_action` from `post_throw_state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ThrownActionEconomy {
    pub range_increment: u32,
    pub draw_action: DrawAction,
    pub can_draw_as_free_action: bool,
    pub post_throw_state: PostThrowState,
    /// True if this same physical weapon returns immediately and can be thrown again on iteratives.
    pub same_weapon_ready_for_iteratives: bool,
    /// True if this physical weapon is back in hand after the throw for off-turn reactions.
    pub weapon_in_hand_after_throw: bool,
    pub returns_at_next_turn_start: bool,
    pub remains_dropped_at_target: bool,
}

/// Evaluated profile for one end of a double weapon.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EvaluatedDoubleEnd {
    pub label: String,
    pub base_damage: DiceTerm,
    pub crit_profile: CritProfile,
    pub crit_multiplier: D20Mult,
    pub counts_as_light: bool,
    pub attack_ability: String,
    pub attack_ability_mod: i32,
    pub damage_ability: String,
    pub damage_ability_multiplier: Rational,
    pub damage_ability_bonus: i32,
}

/// Evaluated profile for a single [`WeaponUsageMode`] on a multi-modal [`WeaponSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct EvaluatedUsageMode {
    pub mode: WeaponUsageMode,
    pub delivery: AttackDelivery,
    pub attack_ability: String,
    pub attack_ability_mod: i32,
    pub damage_ability: String,
    /// Exact damage-ability multiplier (`1`, `3/2`, or `1/2`; negative modifiers always apply at `1x`).
    pub damage_ability_multiplier: Rational,
    pub damage_ability_bonus: i32,
    /// True iff this mode qualifies for two-handed `1.5x STR` and `+50%` Power Attack
    /// (strictly `false` for Light weapons, Rapier, Whip, thrown, projectile, and 1H modes).
    pub two_hand_power_eligible: bool,
    pub thrown_economy: Option<ThrownActionEconomy>,
    pub projectile_range_increment: Option<u32>,
    pub projectile_composite_cap: Option<i32>,
    pub double_ends: Option<(EvaluatedDoubleEnd, EvaluatedDoubleEnd)>,
}

/// Simultaneous evaluation of every legal [`WeaponUsageMode`] exposed by a [`WeaponSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MultiModalWeaponEvaluation {
    pub weapon_id: String,
    pub weapon_name: String,
    pub is_light: bool,
    pub is_finesseable: bool,
    pub modes: Vec<EvaluatedUsageMode>,
}

impl MultiModalWeaponEvaluation {
    /// Return the first evaluated mode matching `delivery`.
    pub fn first_for_delivery(&self, delivery: AttackDelivery) -> Option<&EvaluatedUsageMode> {
        self.modes.iter().find(|entry| entry.delivery == delivery)
    }

    /// Return the evaluated `MeleeOneHanded` mode if present.
    pub fn melee_one_handed(&self) -> Option<&EvaluatedUsageMode> {
        self.modes
            .iter()
            .find(|entry| matches!(entry.mode, WeaponUsageMode::MeleeOneHanded))
    }

    /// Return the evaluated `MeleeTwoHanded` mode if present.
    pub fn melee_two_handed(&self) -> Option<&EvaluatedUsageMode> {
        self.modes
            .iter()
            .find(|entry| matches!(entry.mode, WeaponUsageMode::MeleeTwoHanded { .. }))
    }

    /// Return the evaluated `Thrown` mode if present.
    pub fn thrown(&self) -> Option<&EvaluatedUsageMode> {
        self.modes
            .iter()
            .find(|entry| matches!(entry.mode, WeaponUsageMode::Thrown { .. }))
    }

    /// Return the evaluated `Projectile` mode if present.
    pub fn projectile(&self) -> Option<&EvaluatedUsageMode> {
        self.modes
            .iter()
            .find(|entry| matches!(entry.mode, WeaponUsageMode::Projectile { .. }))
    }
}

/// Evaluate all simultaneous [`WeaponUsageMode`]s of `weapon` without mutating or cloning blueprints.
pub fn evaluate_weapon_modes(
    weapon: &WeaponSpec,
    ctx: &WeaponEvalContext,
) -> MultiModalWeaponEvaluation {
    let modes = weapon
        .modes
        .iter()
        .map(|mode| evaluate_single_mode(weapon, mode, ctx))
        .collect();
    MultiModalWeaponEvaluation {
        weapon_id: weapon.id.clone(),
        weapon_name: weapon.name.clone(),
        is_light: weapon.is_light,
        is_finesseable: weapon.is_finesseable,
        modes,
    }
}

fn evaluate_single_mode(
    weapon: &WeaponSpec,
    mode: &WeaponUsageMode,
    ctx: &WeaponEvalContext,
) -> EvaluatedUsageMode {
    let delivery = mode.delivery();
    let (attack_ability, attack_ability_mod) = resolve_attack_ability(weapon, delivery, ctx);
    let (damage_ability, raw_damage_mod) = resolve_damage_ability(weapon, delivery, ctx);

    match mode {
        WeaponUsageMode::MeleeOneHanded => EvaluatedUsageMode {
            mode: mode.clone(),
            delivery,
            attack_ability,
            attack_ability_mod,
            damage_ability,
            damage_ability_multiplier: Rational::ONE,
            damage_ability_bonus: raw_damage_mod,
            two_hand_power_eligible: false,
            thrown_economy: None,
            projectile_range_increment: None,
            projectile_composite_cap: None,
            double_ends: None,
        },
        WeaponUsageMode::MeleeTwoHanded {
            two_hand_power_eligible,
        } => {
            let eligible = !weapon.is_light && *two_hand_power_eligible;
            let mult = if eligible {
                fixed_rational(3, 2)
            } else {
                Rational::ONE
            };
            let damage_bonus = scale_ability_damage(raw_damage_mod, mult);
            EvaluatedUsageMode {
                mode: mode.clone(),
                delivery,
                attack_ability,
                attack_ability_mod,
                damage_ability,
                damage_ability_multiplier: mult,
                damage_ability_bonus: damage_bonus,
                two_hand_power_eligible: eligible,
                thrown_economy: None,
                projectile_range_increment: None,
                projectile_composite_cap: None,
                double_ends: None,
            }
        }
        WeaponUsageMode::MeleeDouble { end_a, end_b } => {
            let abilities = DoubleEndAbilities {
                attack_ability: &attack_ability,
                attack_ability_mod,
                damage_ability: &damage_ability,
                raw_damage_mod,
            };
            let eval_a = evaluate_double_end(end_a, abilities, false, ctx.has_double_slice);
            let eval_b = evaluate_double_end(end_b, abilities, true, ctx.has_double_slice);
            EvaluatedUsageMode {
                mode: mode.clone(),
                delivery,
                attack_ability,
                attack_ability_mod,
                damage_ability,
                damage_ability_multiplier: Rational::ONE,
                damage_ability_bonus: raw_damage_mod,
                two_hand_power_eligible: false,
                thrown_economy: None,
                projectile_range_increment: None,
                projectile_composite_cap: None,
                double_ends: Some((eval_a, eval_b)),
            }
        }
        WeaponUsageMode::Thrown {
            range_increment,
            draw_action,
            post_throw_state,
        } => {
            let economy = evaluate_thrown_economy(
                *range_increment,
                *draw_action,
                *post_throw_state,
                ctx.has_quick_draw,
            );
            EvaluatedUsageMode {
                mode: mode.clone(),
                delivery,
                attack_ability,
                attack_ability_mod,
                damage_ability,
                damage_ability_multiplier: Rational::ONE,
                damage_ability_bonus: raw_damage_mod,
                two_hand_power_eligible: false,
                thrown_economy: Some(economy),
                projectile_range_increment: None,
                projectile_composite_cap: None,
                double_ends: None,
            }
        }
        WeaponUsageMode::Projectile {
            range_increment,
            composite_cap,
        } => {
            let proj_damage_bonus =
                resolve_projectile_damage_bonus(&damage_ability, raw_damage_mod, *composite_cap);
            EvaluatedUsageMode {
                mode: mode.clone(),
                delivery,
                attack_ability,
                attack_ability_mod,
                damage_ability,
                damage_ability_multiplier: Rational::ONE,
                damage_ability_bonus: proj_damage_bonus,
                two_hand_power_eligible: false,
                thrown_economy: None,
                projectile_range_increment: Some(*range_increment),
                projectile_composite_cap: *composite_cap,
                double_ends: None,
            }
        }
    }
}

#[derive(Clone, Copy)]
struct DoubleEndAbilities<'a> {
    attack_ability: &'a str,
    attack_ability_mod: i32,
    damage_ability: &'a str,
    raw_damage_mod: i32,
}

fn evaluate_double_end(
    end: &DoubleWeaponEnd,
    abilities: DoubleEndAbilities<'_>,
    is_off_hand: bool,
    has_double_slice: bool,
) -> EvaluatedDoubleEnd {
    let mult = if is_off_hand && !has_double_slice {
        fixed_rational(1, 2)
    } else {
        Rational::ONE
    };
    EvaluatedDoubleEnd {
        label: end.label.clone(),
        base_damage: end.base_damage,
        crit_profile: end.crit_profile,
        crit_multiplier: end.crit_multiplier,
        counts_as_light: end.counts_as_light,
        attack_ability: abilities.attack_ability.to_string(),
        attack_ability_mod: abilities.attack_ability_mod,
        damage_ability: abilities.damage_ability.to_string(),
        damage_ability_multiplier: mult,
        damage_ability_bonus: scale_ability_damage(abilities.raw_damage_mod, mult),
    }
}

fn evaluate_thrown_economy(
    range_increment: u32,
    draw_action: DrawAction,
    post_throw_state: PostThrowState,
    has_quick_draw: bool,
) -> ThrownActionEconomy {
    let can_draw_as_free_action = matches!(draw_action, DrawAction::FreeLikeAmmo) || has_quick_draw;
    let immediate = matches!(post_throw_state, PostThrowState::ImmediateReturn);
    ThrownActionEconomy {
        range_increment,
        draw_action,
        can_draw_as_free_action,
        post_throw_state,
        same_weapon_ready_for_iteratives: immediate,
        weapon_in_hand_after_throw: immediate,
        returns_at_next_turn_start: matches!(post_throw_state, PostThrowState::ReturnNextTurnStart),
        remains_dropped_at_target: matches!(post_throw_state, PostThrowState::DroppedAtTarget),
    }
}

fn resolve_attack_ability(
    weapon: &WeaponSpec,
    delivery: AttackDelivery,
    ctx: &WeaponEvalContext,
) -> (String, i32) {
    let mut best_key = match delivery {
        AttackDelivery::Melee => {
            if ctx.has_weapon_finesse && (weapon.is_finesseable || weapon.is_light) {
                let dex = ctx.ability_mod("DEX");
                let str_val = ctx.ability_mod("STR");
                if dex > str_val {
                    "DEX".to_string()
                } else {
                    "STR".to_string()
                }
            } else {
                "STR".to_string()
            }
        }
        AttackDelivery::Thrown | AttackDelivery::Projectile => "DEX".to_string(),
    };
    let mut best_val = ctx.ability_mod(&best_key);

    for rule in &ctx.stat_replacements {
        if rule.replaces_attack && rule.applies_to_weapon(weapon, delivery) {
            let candidate_key = rule.ability.to_ascii_uppercase();
            let candidate_val = ctx.ability_mod(&candidate_key);
            if candidate_val >= best_val {
                best_key = candidate_key;
                best_val = candidate_val;
            }
        }
    }

    (best_key, best_val)
}

fn resolve_damage_ability(
    weapon: &WeaponSpec,
    delivery: AttackDelivery,
    ctx: &WeaponEvalContext,
) -> (String, i32) {
    let mut best_key = "STR".to_string();
    let mut best_val = ctx.ability_mod(&best_key);

    for rule in &ctx.stat_replacements {
        if rule.replaces_damage && rule.applies_to_weapon(weapon, delivery) {
            let candidate_key = rule.ability.to_ascii_uppercase();
            let candidate_val = ctx.ability_mod(&candidate_key);
            if candidate_val >= best_val {
                best_key = candidate_key;
                best_val = candidate_val;
            }
        }
    }

    (best_key, best_val)
}

fn resolve_projectile_damage_bonus(
    damage_ability: &str,
    raw_damage_mod: i32,
    composite_cap: Option<i32>,
) -> i32 {
    if damage_ability == "STR" {
        match composite_cap {
            Some(cap) => {
                if raw_damage_mod > cap {
                    cap
                } else {
                    raw_damage_mod
                }
            }
            None => 0,
        }
    } else {
        raw_damage_mod
    }
}

/// Scale an ability modifier by a d20 damage multiplier (`3/2`, `1`, `1/2`).
/// Negative ability modifiers always apply at full `1x` penalty (never amplified or halved).
pub fn scale_ability_damage(ability_mod: i32, multiplier: Rational) -> i32 {
    if ability_mod <= 0 {
        return ability_mod;
    }
    let scaled = match Rational::from_integer(i64::from(ability_mod)).checked_mul(multiplier) {
        Some(v) => v.floor(),
        None => i64::from(ability_mod),
    };
    clamp_i32(scaled)
}

/// Query state for checking off-turn melee reaction capability (e.g. *Opportune Parry*, AoO)
/// without mutating or swapping weapon blueprints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct OffTurnReactionQuery {
    pub last_attack_delivery: Option<AttackDelivery>,
    pub last_thrown_post_state: Option<PostThrowState>,
    pub has_backup_weapon_in_hand: bool,
    pub active_topology: WieldTopology,
}

/// Reason an off-turn melee reaction cannot be performed with a weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffTurnReactionDenied {
    /// Weapon has no `MeleeOneHanded` usage mode (e.g. Longbow).
    NoMeleeOneHandedMode,
    /// Weapon was thrown without immediate return and no backup melee weapon is held.
    WeaponNotInHand,
}

/// Result of querying off-turn melee reaction capability on a multi-modal [`WeaponSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OffTurnReactionEvaluation {
    /// True iff `weapon` directly exposes `WeaponUsageMode::MeleeOneHanded` (zero blueprint swap).
    pub weapon_exposes_melee_one_handed: bool,
    /// True iff a melee-ready copy of the weapon physically occupies a hand off-turn.
    pub hand_holds_weapon_off_turn: bool,
    /// True iff the character can execute an off-turn `MeleeOneHanded` reaction (e.g. *Opportune Parry*).
    pub can_parry_or_react_melee: bool,
    pub reaction_mode: Option<WeaponUsageMode>,
    /// Always `false`: multi-modal weapons never require off-turn state swaps.
    pub required_state_swap: bool,
    pub denied_reason: Option<OffTurnReactionDenied>,
}

/// Query off-turn melee reaction capability (e.g. Flying Blade Swashbuckler *Opportune Parry*
/// after throwing a Dagger) directly from `weapon`'s simultaneous modes with zero state swap.
pub fn query_off_turn_melee_reaction(
    weapon: &WeaponSpec,
    query: OffTurnReactionQuery,
) -> OffTurnReactionEvaluation {
    let melee_mode = weapon.melee_one_handed_mode().cloned();
    let exposes = melee_mode.is_some();
    if !exposes {
        return OffTurnReactionEvaluation {
            weapon_exposes_melee_one_handed: false,
            hand_holds_weapon_off_turn: false,
            can_parry_or_react_melee: false,
            reaction_mode: None,
            required_state_swap: false,
            denied_reason: Some(OffTurnReactionDenied::NoMeleeOneHandedMode),
        };
    }

    let in_hand = match query.last_attack_delivery {
        None | Some(AttackDelivery::Melee) => true,
        Some(AttackDelivery::Thrown) => {
            let effective_post_state = query.last_thrown_post_state.or_else(|| {
                weapon.thrown_mode().and_then(|m| match m {
                    WeaponUsageMode::Thrown {
                        post_throw_state, ..
                    } => Some(*post_throw_state),
                    _ => None,
                })
            });
            matches!(effective_post_state, Some(PostThrowState::ImmediateReturn))
                || query.has_backup_weapon_in_hand
        }
        Some(AttackDelivery::Projectile) => query.has_backup_weapon_in_hand,
    };

    if in_hand {
        OffTurnReactionEvaluation {
            weapon_exposes_melee_one_handed: true,
            hand_holds_weapon_off_turn: true,
            can_parry_or_react_melee: true,
            reaction_mode: melee_mode,
            required_state_swap: false,
            denied_reason: None,
        }
    } else {
        OffTurnReactionEvaluation {
            weapon_exposes_melee_one_handed: true,
            hand_holds_weapon_off_turn: false,
            can_parry_or_react_melee: false,
            reaction_mode: None,
            required_state_swap: false,
            denied_reason: Some(OffTurnReactionDenied::WeaponNotInHand),
        }
    }
}

/// Turn-scoped shield AC suppression lease attached to a [`WieldTopologyState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShieldAcSuppressionLease {
    /// Shield/buckler AC bonus is suppressed until the start of the wielder's next turn.
    UntilNextTurnStart,
}

/// Turn-persisted wield topology state including active shield AC suppression lease.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct WieldTopologyState {
    pub topology: WieldTopology,
    pub shield_ac_lease: Option<ShieldAcSuppressionLease>,
}

impl WieldTopologyState {
    pub const fn new(topology: WieldTopology) -> Self {
        let lease = if topology.shield_ac_suppressed() {
            Some(ShieldAcSuppressionLease::UntilNextTurnStart)
        } else {
            None
        };
        Self {
            topology,
            shield_ac_lease: lease,
        }
    }
}

/// Action cost of a legal grip transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GripSwitchActionCost {
    FreeAction,
}

/// Error returned when an illegal grip or wield transition is attempted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WieldTransitionError {
    /// Switching between `1H` and `2H` grip is a free action on the creature's own turn only.
    GripSwitchNotOwnTurn,
    /// Weapon does not support the requested grip mode (`OneHanded` or `TwoHanded`).
    UnsupportedWeaponMode,
    /// Transition helper applies only to `OneHanded` / `TwoHanded` grip switches.
    NotAGripSwitchTarget,
}

/// Result of a legal `1H` <-> `2H` grip switch on the wielder's own turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GripSwitchOutcome {
    pub new_state: WieldTopologyState,
    pub action_cost: GripSwitchActionCost,
}

/// Attempt to switch grip between `OneHanded` and `TwoHanded`.
///
/// Enforces the d20/PF1 rule that changing between one-handed and two-handed grip
/// is a free action **on the creature's own turn only** (blocked off-turn so a
/// character cannot freely change grip for an AoO or off-turn reaction).
pub fn try_switch_grip(
    current: WieldTopologyState,
    weapon: &WeaponSpec,
    target: WieldTopology,
    is_own_turn: bool,
) -> Result<GripSwitchOutcome, WieldTransitionError> {
    if !matches!(target, WieldTopology::OneHanded | WieldTopology::TwoHanded) {
        return Err(WieldTransitionError::NotAGripSwitchTarget);
    }
    if current.topology == target {
        return Ok(GripSwitchOutcome {
            new_state: current,
            action_cost: GripSwitchActionCost::FreeAction,
        });
    }
    if !is_own_turn {
        return Err(WieldTransitionError::GripSwitchNotOwnTurn);
    }
    let supported = match target {
        WieldTopology::OneHanded => weapon.melee_one_handed_mode().is_some(),
        WieldTopology::TwoHanded => weapon
            .modes
            .iter()
            .any(|m| matches!(m, WeaponUsageMode::MeleeTwoHanded { .. })),
        _ => false,
    };
    if !supported {
        return Err(WieldTransitionError::UnsupportedWeaponMode);
    }
    Ok(GripSwitchOutcome {
        new_state: WieldTopologyState::new(target),
        action_cost: GripSwitchActionCost::FreeAction,
    })
}

/// Enter `ShieldBashOffHand` topology, retaining shield AC iff `has_improved_shield_bash`.
pub const fn engage_shield_bash_off_hand(has_improved_shield_bash: bool) -> WieldTopologyState {
    WieldTopologyState::new(WieldTopology::ShieldBashOffHand {
        retain_shield_ac: has_improved_shield_bash,
    })
}

/// Enter `BucklerSharedHand` topology when attacking with a weapon in the buckler-strapped hand.
///
/// Unless `has_unhindering_shield` is `true`, attacking with the buckler hand mounts a
/// `-1` attack penalty and suppresses shield AC until the start of the next turn.
pub const fn engage_buckler_shared_hand(
    has_unhindering_shield: bool,
    attacked_with_buckler_hand: bool,
) -> WieldTopologyState {
    WieldTopologyState::new(WieldTopology::BucklerSharedHand {
        suppress_shield_ac_until_next_turn: attacked_with_buckler_hand && !has_unhindering_shield,
        unhindering: has_unhindering_shield,
    })
}

/// Expire `UntilNextTurnStart` shield AC suppression leases at the start of the wielder's next turn.
pub fn advance_to_next_turn_start(state: &mut WieldTopologyState) {
    if let WieldTopology::BucklerSharedHand {
        suppress_shield_ac_until_next_turn,
        ..
    } = &mut state.topology
    {
        *suppress_shield_ac_until_next_turn = false;
    }
    if let WieldTopology::ShieldBashOffHand { retain_shield_ac } = &mut state.topology {
        *retain_shield_ac = true;
    }
    state.shield_ac_lease = None;
}

/// Resolved combat penalties and shield AC status for a [`WieldTopologyState`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct WieldTopologyEvaluation {
    pub topology: WieldTopology,
    /// Attack penalty from using a buckler-strapped hand (`-1` unless *Unhindering Shield* -> `0`).
    pub buckler_attack_penalty: i32,
    pub twf_primary_penalty: i32,
    pub twf_off_hand_penalty: i32,
    pub shield_ac_suppressed: bool,
    pub shield_ac_lease: Option<ShieldAcSuppressionLease>,
    pub is_two_handed_grip: bool,
    pub is_two_weapon_fighting: bool,
}

/// Evaluate active penalties, TWF attack modifiers, and shield AC suppression for `state`.
pub const fn evaluate_wield_topology(
    state: WieldTopologyState,
    off_hand_is_light: bool,
    has_two_weapon_fighting: bool,
) -> WieldTopologyEvaluation {
    let buckler_attack_penalty = match state.topology {
        WieldTopology::BucklerSharedHand {
            unhindering: false, ..
        } => -1,
        _ => 0,
    };

    let (twf_primary_penalty, twf_off_hand_penalty) = if state.topology.is_two_weapon_fighting() {
        match (has_two_weapon_fighting, off_hand_is_light) {
            (true, true) => (-2, -2),
            (true, false) => (-4, -4),
            (false, true) => (-4, -8),
            (false, false) => (-6, -10),
        }
    } else {
        (0, 0)
    };

    let shield_ac_suppressed = state.topology.shield_ac_suppressed();
    let shield_ac_lease = if shield_ac_suppressed {
        Some(ShieldAcSuppressionLease::UntilNextTurnStart)
    } else {
        None
    };

    WieldTopologyEvaluation {
        topology: state.topology,
        buckler_attack_penalty,
        twf_primary_penalty,
        twf_off_hand_penalty,
        shield_ac_suppressed,
        shield_ac_lease,
        is_two_handed_grip: state.topology.is_two_handed_grip(),
        is_two_weapon_fighting: state.topology.is_two_weapon_fighting(),
    }
}

/// Winning die source selected in Step 3 of the 4-step base-die calculus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaseDieSource {
    NaturalWeapon,
    SacredWeapon,
}

/// Complete 4-step audit trace for the `RealSize -> SacredWeapon -> VirtualSize` base-die calculus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct BaseDieEvaluation {
    pub chart: DieSizeChart,
    /// Step 1: resolved physical creature size (`[Polymorph]` suppresses non-polymorph size changes).
    pub real_creature_size: CreatureSize,
    /// Step 1: resolved physical weapon size (supports *Titan Mauler* oversized weapon offset).
    pub real_weapon_size: CreatureSize,
    /// Step 1: true when an active `[Polymorph]` suppressed a nonzero non-polymorph size delta.
    pub polymorph_suppressed_non_polymorph: bool,
    /// Step 2: natural weapon die stepped to `real_weapon_size` along `chart`.
    pub natural_at_real_weapon_size: DiceTerm,
    /// Step 3: optional *Sacred/Focused Weapon* die stepped to `real_creature_size` along `chart`.
    pub sacred_at_real_creature_size: Option<DiceTerm>,
    /// Step 3: winning source under `max_expected(natural, sacred)`.
    pub selected_source: BaseDieSource,
    /// Step 3: winning die before Step 4 virtual size scaling.
    pub pre_virtual_die: DiceTerm,
    /// Step 3: reference size carried into Step 4 (`real_creature_size` if Sacred, else `real_weapon_size`).
    pub pre_virtual_size: CreatureSize,
    /// Step 4: non-stacking net virtual size delta `max_pos_virtual - max_neg_virtual`.
    pub virtual_delta: i32,
    /// Step 4: final effective base damage die.
    pub final_die: DiceTerm,
}

/// Execute the exact 4-step `RealSize -> SacredWeapon -> VirtualSize` base-die calculus
/// with full per-step audit values.
pub fn evaluate_base_die(spec: BaseDieSpec) -> BaseDieEvaluation {
    // Step 1: Resolve physical (real_creature_size, real_weapon_size).
    let real_creature_size = spec.real_size.creature_size();
    let real_weapon_size = spec.real_size.weapon_size();
    let polymorph_suppressed_non_polymorph =
        spec.real_size.polymorph_size.is_some() && spec.real_size.non_polymorph_delta != 0;

    // Step 2: Step natural weapon die to real_weapon_size along chart.
    let natural_at_real_weapon_size = step_damage_die(
        spec.natural_die,
        spec.natural_base_size,
        real_weapon_size,
        spec.chart,
    );

    // Step 3: Take max_expected(natural_at_real_weapon_size, sacred_at_real_creature_size).
    let sacred_at_real_creature_size = spec.sacred_weapon_die.map(|sacred_die| {
        step_damage_die(
            sacred_die,
            spec.sacred_base_size,
            real_creature_size,
            spec.chart,
        )
    });

    let (selected_source, pre_virtual_die, pre_virtual_size) = match sacred_at_real_creature_size {
        Some(sacred_stepped)
            if sacred_stepped.expected_value() > natural_at_real_weapon_size.expected_value() =>
        {
            (
                BaseDieSource::SacredWeapon,
                sacred_stepped,
                real_creature_size,
            )
        }
        _ => (
            BaseDieSource::NaturalWeapon,
            natural_at_real_weapon_size,
            real_weapon_size,
        ),
    };

    // Step 4: Apply virtual_delta = max_pos_virtual - max_neg_virtual.
    let virtual_delta = spec.virtual_size.delta();
    let final_die =
        step_damage_die_by_delta(pre_virtual_die, pre_virtual_size, virtual_delta, spec.chart);

    BaseDieEvaluation {
        chart: spec.chart,
        real_creature_size,
        real_weapon_size,
        polymorph_suppressed_non_polymorph,
        natural_at_real_weapon_size,
        sacred_at_real_creature_size,
        selected_source,
        pre_virtual_die,
        pre_virtual_size,
        virtual_delta,
        final_die,
    }
}

fn fixed_rational(numerator: i64, denominator: i64) -> Rational {
    match Rational::new(numerator, denominator) {
        Ok(value) => value,
        Err(_) => Rational::ZERO,
    }
}

fn clamp_i32(value: i64) -> i32 {
    if value > i64::from(i32::MAX) {
        i32::MAX
    } else if value < i64::from(i32::MIN) {
        i32::MIN
    } else {
        value as i32
    }
}

fn parse_equipment_dice_term(raw: Option<&str>) -> DiceTerm {
    let Some(text) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return DiceTerm::new(1, 4, 0);
    };
    let primary = text.split('/').next().unwrap_or(text).trim();
    let Some((count_part, rest)) = primary.split_once(['d', 'D']) else {
        return DiceTerm::new(1, 4, 0);
    };
    let count = count_part.trim().parse::<u32>().unwrap_or(1).max(1);
    let (sides_str, flat) = if let Some((s, plus)) = rest.split_once('+') {
        (s, plus.trim().parse::<i32>().unwrap_or(0))
    } else if let Some((s, minus)) = rest.split_once('-') {
        (s, -minus.trim().parse::<i32>().unwrap_or(0))
    } else {
        (rest, 0)
    };
    let sides = sides_str.trim().parse::<u32>().unwrap_or(4).max(1);
    DiceTerm::new(count, sides, flat)
}

fn parse_equipment_crit_mult(raw: Option<&str>) -> D20Mult {
    let parsed = raw
        .and_then(|s| s.split('/').next())
        .and_then(|s| s.trim().trim_start_matches(['x', 'X']).parse::<u32>().ok())
        .unwrap_or(2)
        .max(2);
    D20Mult::new(parsed)
}

fn is_two_hand_power_ineligible_weapon(weapon: &pcgen_core::EquipmentDefinition) -> bool {
    let is_light = weapon
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("Light"));
    if is_light {
        return true;
    }
    let name_lower = weapon.name.to_ascii_lowercase();
    let id_lower = weapon.id.to_ascii_lowercase();
    name_lower.contains("rapier")
        || id_lower.contains("rapier")
        || name_lower.contains("whip")
        || id_lower.contains("whip")
}

/// Lift an equipped [`pcgen_core::EquipmentDefinition`] weapon into a multi-modal
/// [`WeaponSpec`] (returning `None` for non-weapon gear such as armor/shields/packs).
pub fn weapon_spec_from_equipment(weapon: &pcgen_core::EquipmentDefinition) -> Option<WeaponSpec> {
    let is_weapon_tagged = weapon
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Weapon"));
    let is_armor_or_shield = weapon
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Armor") || t.eq_ignore_ascii_case("Shield"));
    if !is_weapon_tagged && (is_armor_or_shield || weapon.damage.is_none()) {
        return None;
    }

    let is_light = weapon
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("Light"));
    let is_two_handed_only = weapon
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("TwoHanded"));
    let name_lower = weapon.name.to_ascii_lowercase();
    let is_finesseable = is_light
        || name_lower.contains("rapier")
        || name_lower.contains("whip")
        || name_lower.contains("spiked chain")
        || name_lower.contains("elven curve blade")
        || weapon
            .type_tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Finesseable"));

    let is_thrown = weapon
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Thrown"))
        || [
            "dagger",
            "starknife",
            "shortspear",
            "spear",
            "club",
            "javelin",
            "shuriken",
            "dart",
            "light hammer",
            "throwing axe",
            "trident",
        ]
        .iter()
        .any(|known| name_lower == *known);

    let has_melee_tag = weapon
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Melee"));
    let has_ranged_tag = weapon
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Ranged"));
    let is_melee = has_melee_tag || !has_ranged_tag;
    let is_projectile = has_ranged_tag && !is_thrown;

    let mut modes = Vec::new();
    if is_melee {
        if !is_two_handed_only {
            modes.push(WeaponUsageMode::MeleeOneHanded);
        }
        modes.push(WeaponUsageMode::MeleeTwoHanded {
            two_hand_power_eligible: !is_two_hand_power_ineligible_weapon(weapon),
        });
    }
    if is_thrown {
        let draw_action = if name_lower == "shuriken" {
            DrawAction::FreeLikeAmmo
        } else {
            DrawAction::MoveUnlessQuickDraw
        };
        let post_throw_state = if weapon
            .equipment_mods
            .iter()
            .any(|m| m.to_ascii_lowercase().contains("returning"))
        {
            PostThrowState::ReturnNextTurnStart
        } else {
            PostThrowState::DroppedAtTarget
        };
        modes.push(WeaponUsageMode::Thrown {
            range_increment: 10,
            draw_action,
            post_throw_state,
        });
    }
    if is_projectile {
        modes.push(WeaponUsageMode::Projectile {
            range_increment: 60,
            composite_cap: None,
        });
    }
    if modes.is_empty() {
        modes.push(WeaponUsageMode::MeleeOneHanded);
    }

    let damage_types: Vec<String> = ["Bludgeoning", "Piercing", "Slashing"]
        .into_iter()
        .filter(|tag| weapon.type_tags.iter().any(|t| t.eq_ignore_ascii_case(tag)))
        .map(|tag| tag.to_ascii_lowercase())
        .collect();

    Some(WeaponSpec {
        id: weapon.id.clone(),
        name: weapon.name.clone(),
        base_damage: parse_equipment_dice_term(weapon.damage.as_deref()),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(weapon.crit_range.unwrap_or(1).max(1) as u32, 0, 0),
        crit_multiplier: parse_equipment_crit_mult(weapon.crit_mult.as_deref()),
        is_light,
        is_finesseable,
        damage_types,
        modes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::weapon_modes::{RealSize, VirtualSize};

    fn dagger_spec(post_throw_state: PostThrowState) -> WeaponSpec {
        WeaponSpec {
            id: "dagger".to_string(),
            name: "Dagger".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string(), "slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: true, // light weapon MUST still override to false!
                },
                WeaponUsageMode::Thrown {
                    range_increment: 10,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state,
                },
            ],
        }
    }

    fn starknife_spec() -> WeaponSpec {
        WeaponSpec {
            id: "starknife".to_string(),
            name: "Starknife".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::TRIPLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::Thrown {
                    range_increment: 20,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state: PostThrowState::ReturnNextTurnStart,
                },
            ],
        }
    }

    fn rapier_spec() -> WeaponSpec {
        WeaponSpec {
            id: "rapier".to_string(),
            name: "Rapier".to_string(),
            base_damage: DiceTerm::dice_only(1, 6),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(3, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: false,
                },
            ],
        }
    }

    fn whip_spec() -> WeaponSpec {
        WeaponSpec {
            id: "whip".to_string(),
            name: "Whip".to_string(),
            base_damage: DiceTerm::dice_only(1, 3),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: true,
            damage_types: vec!["slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: false,
                },
            ],
        }
    }

    fn longsword_spec() -> WeaponSpec {
        WeaponSpec {
            id: "longsword".to_string(),
            name: "Longsword".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: true,
                },
            ],
        }
    }

    #[test]
    fn flying_blade_dagger_off_turn_parry_and_delivery_scoped_stat_replacements() {
        // Flying Blade Swashbuckler / Unchained Rogue with DEX +5, STR +1, CHA +4:
        // - Finesse Training (Dagger) grants DEX to damage ONLY on AttackDelivery::Melee!
        // - Throwing the Dagger exposes MeleeOneHanded for off-turn Opportune Parry with zero swap!
        let dagger = dagger_spec(PostThrowState::ImmediateReturn);
        let ctx = WeaponEvalContext {
            ability_mods: BTreeMap::from([
                ("STR".to_string(), 1),
                ("DEX".to_string(), 5),
                ("CHA".to_string(), 4),
            ]),
            has_weapon_finesse: true,
            has_quick_draw: true,
            stat_replacements: vec![
                StatReplacementRule {
                    source: "Finesse Training".to_string(),
                    weapon_id_filter: Some("dagger".to_string()),
                    scope: FeatureDeliveryScope::OnlyDelivery(AttackDelivery::Melee),
                    replaces_attack: false,
                    replaces_damage: true,
                    ability: "DEX".to_string(),
                },
                StatReplacementRule {
                    source: "Way of the Shooting Star".to_string(),
                    weapon_id_filter: Some("starknife".to_string()),
                    scope: FeatureDeliveryScope::AnyWeaponDelivery,
                    replaces_attack: true,
                    replaces_damage: true,
                    ability: "CHA".to_string(),
                },
            ],
            ..WeaponEvalContext::default()
        };

        let dagger_eval = evaluate_weapon_modes(&dagger, &ctx);
        let melee = match dagger_eval.melee_one_handed() {
            Some(m) => m,
            None => panic!("expected MeleeOneHanded on Dagger"),
        };
        assert_eq!(melee.attack_ability, "DEX");
        assert_eq!(melee.damage_ability, "DEX");
        assert_eq!(melee.damage_ability_bonus, 5);

        // Thrown Dagger: DEX to attack, STR (+1) to damage — FinesseTraining does NOT leak!
        let thrown = match dagger_eval.thrown() {
            Some(m) => m,
            None => panic!("expected Thrown on Dagger"),
        };
        assert_eq!(thrown.attack_ability, "DEX");
        assert_eq!(thrown.damage_ability, "STR");
        assert_eq!(thrown.damage_ability_bonus, 1);
        let econ = match thrown.thrown_economy {
            Some(e) => e,
            None => panic!("expected thrown economy"),
        };
        assert!(econ.can_draw_as_free_action);
        assert!(econ.same_weapon_ready_for_iteratives);
        assert!(econ.weapon_in_hand_after_throw);

        // Off-turn Opportune Parry after throwing Dagger: succeeds with ZERO state swap!
        let parry = query_off_turn_melee_reaction(
            &dagger,
            OffTurnReactionQuery {
                last_attack_delivery: Some(AttackDelivery::Thrown),
                last_thrown_post_state: Some(PostThrowState::ImmediateReturn),
                has_backup_weapon_in_hand: false,
                active_topology: WieldTopology::OneHanded,
            },
        );
        assert!(parry.weapon_exposes_melee_one_handed);
        assert!(parry.hand_holds_weapon_off_turn);
        assert!(parry.can_parry_or_react_melee);
        assert_eq!(parry.reaction_mode, Some(WeaponUsageMode::MeleeOneHanded));
        assert!(!parry.required_state_swap);
        assert_eq!(parry.denied_reason, None);

        // DroppedAtTarget with no backup weapon in hand cannot parry off-turn (though weapon still exposes mode)
        let dropped_dagger = dagger_spec(PostThrowState::DroppedAtTarget);
        let dropped_parry = query_off_turn_melee_reaction(
            &dropped_dagger,
            OffTurnReactionQuery {
                last_attack_delivery: Some(AttackDelivery::Thrown),
                last_thrown_post_state: Some(PostThrowState::DroppedAtTarget),
                has_backup_weapon_in_hand: false,
                active_topology: WieldTopology::OneHanded,
            },
        );
        assert!(dropped_parry.weapon_exposes_melee_one_handed);
        assert!(!dropped_parry.can_parry_or_react_melee);
        assert_eq!(
            dropped_parry.denied_reason,
            Some(OffTurnReactionDenied::WeaponNotInHand)
        );

        // Starknife with Way of the Shooting Star (CHA +6 > DEX +5) applies CHA to BOTH Melee and Thrown!
        let mut cha_ctx = ctx;
        cha_ctx.ability_mods.insert("CHA".to_string(), 6);
        let star_eval = evaluate_weapon_modes(&starknife_spec(), &cha_ctx);
        let star_melee = match star_eval.melee_one_handed() {
            Some(m) => m,
            None => panic!("expected Starknife melee"),
        };
        let star_thrown = match star_eval.thrown() {
            Some(m) => m,
            None => panic!("expected Starknife thrown"),
        };
        assert_eq!(star_melee.attack_ability, "CHA");
        assert_eq!(star_melee.damage_ability, "CHA");
        assert_eq!(star_melee.damage_ability_bonus, 6);
        assert_eq!(star_thrown.attack_ability, "CHA");
        assert_eq!(star_thrown.damage_ability, "CHA");
        assert_eq!(star_thrown.damage_ability_bonus, 6);
        let star_econ = match star_thrown.thrown_economy {
            Some(e) => e,
            None => panic!("expected Starknife thrown economy"),
        };
        assert!(star_econ.returns_at_next_turn_start);
        assert!(!star_econ.same_weapon_ready_for_iteratives);
    }

    #[test]
    fn two_hand_power_eligibility_denied_for_light_rapier_whip_and_granted_for_longsword() {
        let ctx = WeaponEvalContext {
            ability_mods: BTreeMap::from([("STR".to_string(), 4), ("DEX".to_string(), 2)]),
            ..WeaponEvalContext::default()
        };

        for weapon in [
            dagger_spec(PostThrowState::DroppedAtTarget),
            rapier_spec(),
            whip_spec(),
        ] {
            let eval = evaluate_weapon_modes(&weapon, &ctx);
            let two_h = match eval.melee_two_handed() {
                Some(m) => m,
                None => panic!("expected MeleeTwoHanded on {}", weapon.name),
            };
            assert!(
                !two_h.two_hand_power_eligible,
                "{} must deny two-hand power eligibility",
                weapon.name
            );
            assert_eq!(two_h.damage_ability_multiplier, Rational::ONE);
            assert_eq!(two_h.damage_ability_bonus, 4);
        }

        let ls_eval = evaluate_weapon_modes(&longsword_spec(), &ctx);
        let ls_2h = match ls_eval.melee_two_handed() {
            Some(m) => m,
            None => panic!("expected MeleeTwoHanded on Longsword"),
        };
        assert!(ls_2h.two_hand_power_eligible);
        assert_eq!(ls_2h.damage_ability_multiplier, fixed_rational(3, 2));
        assert_eq!(ls_2h.damage_ability_bonus, 6); // floor(4 * 3/2) = 6
    }

    #[test]
    fn double_weapon_and_projectile_modes_evaluate_exact_mechanics() {
        let quarterstaff = WeaponSpec {
            id: "quarterstaff".to_string(),
            name: "Quarterstaff".to_string(),
            base_damage: DiceTerm::dice_only(1, 6),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["bludgeoning".to_string()],
            modes: vec![WeaponUsageMode::MeleeDouble {
                end_a: DoubleWeaponEnd {
                    label: "Main End".to_string(),
                    base_damage: DiceTerm::dice_only(1, 6),
                    crit_profile: CritProfile::NATURAL_20,
                    crit_multiplier: D20Mult::DOUBLE,
                    damage_types: vec!["bludgeoning".to_string()],
                    counts_as_light: false,
                },
                end_b: DoubleWeaponEnd {
                    label: "Off End".to_string(),
                    base_damage: DiceTerm::dice_only(1, 6),
                    crit_profile: CritProfile::NATURAL_20,
                    crit_multiplier: D20Mult::DOUBLE,
                    damage_types: vec!["bludgeoning".to_string()],
                    counts_as_light: true,
                },
            }],
        };

        let ctx = WeaponEvalContext {
            ability_mods: BTreeMap::from([("STR".to_string(), 5), ("DEX".to_string(), 3)]),
            has_double_slice: false,
            ..WeaponEvalContext::default()
        };
        let q_eval = evaluate_weapon_modes(&quarterstaff, &ctx);
        let (end_a, end_b) = match q_eval.modes[0].double_ends.as_ref() {
            Some(pair) => pair,
            None => panic!("expected double weapon ends"),
        };
        assert_eq!(end_a.damage_ability_bonus, 5);
        assert_eq!(end_b.damage_ability_bonus, 2); // floor(5 / 2) = 2 without Double Slice
        assert!(end_b.counts_as_light);

        let comp_bow = WeaponSpec {
            id: "composite_longbow".to_string(),
            name: "Composite Longbow (+3)".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::TRIPLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["piercing".to_string()],
            modes: vec![WeaponUsageMode::Projectile {
                range_increment: 110,
                composite_cap: Some(3),
            }],
        };
        let bow_eval = evaluate_weapon_modes(&comp_bow, &ctx);
        let proj = match bow_eval.projectile() {
            Some(m) => m,
            None => panic!("expected Projectile mode"),
        };
        assert_eq!(proj.attack_ability, "DEX");
        assert_eq!(proj.damage_ability_bonus, 3); // STR +5 capped at +3 composite rating
        assert_eq!(proj.projectile_range_increment, Some(110));
    }

    #[test]
    fn wield_topology_grip_switch_own_turn_only_shield_bash_and_buckler_leases() {
        let ls = longsword_spec();
        let state_1h = WieldTopologyState::new(WieldTopology::OneHanded);

        // Off-turn 1H -> 2H grip switch is strictly DENIED
        assert_eq!(
            try_switch_grip(state_1h, &ls, WieldTopology::TwoHanded, false),
            Err(WieldTransitionError::GripSwitchNotOwnTurn)
        );

        // Own-turn 1H -> 2H grip switch succeeds as FreeAction
        let switched = match try_switch_grip(state_1h, &ls, WieldTopology::TwoHanded, true) {
            Ok(outcome) => outcome,
            Err(err) => panic!("expected own-turn grip switch to succeed: {err:?}"),
        };
        assert_eq!(switched.action_cost, GripSwitchActionCost::FreeAction);
        assert_eq!(switched.new_state.topology, WieldTopology::TwoHanded);

        // ShieldBashOffHand retains shield AC iff ImprovedShieldBash
        let bash_no_feat = evaluate_wield_topology(engage_shield_bash_off_hand(false), true, true);
        assert!(bash_no_feat.shield_ac_suppressed);
        assert_eq!(
            bash_no_feat.shield_ac_lease,
            Some(ShieldAcSuppressionLease::UntilNextTurnStart)
        );
        assert_eq!(bash_no_feat.twf_primary_penalty, -2);
        assert_eq!(bash_no_feat.twf_off_hand_penalty, -2);

        let bash_imp = evaluate_wield_topology(engage_shield_bash_off_hand(true), true, true);
        assert!(!bash_imp.shield_ac_suppressed);
        assert_eq!(bash_imp.shield_ac_lease, None);

        // BucklerSharedHand: -1 attack + UntilNextTurnStart AC suppression unless UnhinderingShield
        let mut buckler_state = engage_buckler_shared_hand(false, true);
        let buckler_eval = evaluate_wield_topology(buckler_state, false, false);
        assert_eq!(buckler_eval.buckler_attack_penalty, -1);
        assert!(buckler_eval.shield_ac_suppressed);
        assert_eq!(
            buckler_eval.shield_ac_lease,
            Some(ShieldAcSuppressionLease::UntilNextTurnStart)
        );

        // Next turn start expires the UntilNextTurnStart buckler suppression lease
        advance_to_next_turn_start(&mut buckler_state);
        let buckler_next_turn = evaluate_wield_topology(buckler_state, false, false);
        assert!(!buckler_next_turn.shield_ac_suppressed);
        assert_eq!(buckler_next_turn.shield_ac_lease, None);

        // UnhinderingShield removes both the -1 attack penalty and AC suppression
        let unhindering =
            evaluate_wield_topology(engage_buckler_shared_hand(true, true), false, false);
        assert_eq!(unhindering.buckler_attack_penalty, 0);
        assert!(!unhindering.shield_ac_suppressed);
        assert_eq!(unhindering.shield_ac_lease, None);
    }

    #[test]
    fn four_step_base_die_warpriest_enlarged_impact_dagger_and_polymorph_titan_mauler() {
        // Golden base-die test:
        // Enlarged Large Warpriest 1 with Impact Dagger:
        // 1d4 -> 1d6 (RealSize) -> 1d8 (Large Sacred) -> 2d6 (Impact VirtualSize)
        let warpriest_spec = BaseDieSpec {
            natural_die: DiceTerm::dice_only(1, 4),
            natural_base_size: CreatureSize::Medium,
            sacred_weapon_die: Some(DiceTerm::dice_only(1, 6)),
            sacred_base_size: CreatureSize::Medium,
            real_size: RealSize::new(CreatureSize::Medium, None, 1, 0),
            virtual_size: VirtualSize::from_deltas([1, 1]), // Impact + Lead Blades non-stacking!
            chart: DieSizeChart::Pf1Unified2015,
        };
        let eval = evaluate_base_die(warpriest_spec);
        assert_eq!(eval.real_creature_size, CreatureSize::Large);
        assert_eq!(eval.real_weapon_size, CreatureSize::Large);
        assert!(!eval.polymorph_suppressed_non_polymorph);
        assert_eq!(eval.natural_at_real_weapon_size, DiceTerm::dice_only(1, 6));
        assert_eq!(
            eval.sacred_at_real_creature_size,
            Some(DiceTerm::dice_only(1, 8))
        );
        assert_eq!(eval.selected_source, BaseDieSource::SacredWeapon);
        assert_eq!(eval.pre_virtual_die, DiceTerm::dice_only(1, 8));
        assert_eq!(eval.virtual_delta, 1);
        assert_eq!(eval.final_die, DiceTerm::dice_only(2, 6));
        assert_eq!(eval.final_die, warpriest_spec.resolve());

        // [Polymorph] suppresses non-polymorph size buff (Enlarge +1 ignored under Large Polymorph)
        // AND Strong Jaw (+2) beats Impact (+1) without stacking (+2 total, not +3!)
        let poly_spec = BaseDieSpec {
            natural_die: DiceTerm::dice_only(1, 6),
            natural_base_size: CreatureSize::Medium,
            sacred_weapon_die: None,
            sacred_base_size: CreatureSize::Medium,
            real_size: RealSize::new(CreatureSize::Medium, Some(CreatureSize::Large), 1, 0),
            virtual_size: VirtualSize::from_deltas([1, 2]),
            chart: DieSizeChart::Pf1Unified2015,
        };
        let poly_eval = evaluate_base_die(poly_spec);
        assert!(poly_eval.polymorph_suppressed_non_polymorph);
        assert_eq!(poly_eval.real_creature_size, CreatureSize::Large);
        assert_eq!(
            poly_eval.natural_at_real_weapon_size,
            DiceTerm::dice_only(1, 8)
        );
        assert_eq!(poly_eval.virtual_delta, 2);
        // 1d8 at Large + 2 virtual steps on Paizo 2015 Unified Chart: 1d8 -> 2d6 -> 3d6
        assert_eq!(poly_eval.final_die, DiceTerm::dice_only(3, 6));
        assert_eq!(poly_eval.final_die, poly_spec.resolve());

        // Titan Mauler oversized Large Greatsword (+1 weapon_size_offset) beats Medium Warpriest 1 Sacred (1d6)
        let titan_spec = BaseDieSpec {
            natural_die: DiceTerm::dice_only(2, 6),
            natural_base_size: CreatureSize::Medium,
            sacred_weapon_die: Some(DiceTerm::dice_only(1, 6)),
            sacred_base_size: CreatureSize::Medium,
            real_size: RealSize::new(CreatureSize::Medium, None, 0, 1),
            virtual_size: VirtualSize::from_deltas([1]),
            chart: DieSizeChart::Pf1Unified2015,
        };
        let titan_eval = evaluate_base_die(titan_spec);
        assert_eq!(titan_eval.real_creature_size, CreatureSize::Medium);
        assert_eq!(titan_eval.real_weapon_size, CreatureSize::Large);
        assert_eq!(
            titan_eval.natural_at_real_weapon_size,
            DiceTerm::dice_only(3, 6)
        );
        assert_eq!(
            titan_eval.sacred_at_real_creature_size,
            Some(DiceTerm::dice_only(1, 6))
        );
        assert_eq!(titan_eval.selected_source, BaseDieSource::NaturalWeapon);
        assert_eq!(titan_eval.pre_virtual_size, CreatureSize::Large);
        assert_eq!(titan_eval.final_die, DiceTerm::dice_only(4, 6));

        // 3.5e DMG vs Paizo 2015 Unified Chart divergence on Small 1d8 -> Medium
        let small_d8_35 = BaseDieSpec {
            natural_die: DiceTerm::dice_only(1, 8),
            natural_base_size: CreatureSize::Small,
            sacred_weapon_die: None,
            sacred_base_size: CreatureSize::Small,
            real_size: RealSize::new(CreatureSize::Medium, None, 0, 0),
            virtual_size: VirtualSize::NONE,
            chart: DieSizeChart::Dnd35Dmg,
        };
        let small_d8_pf1 = BaseDieSpec {
            chart: DieSizeChart::Pf1Unified2015,
            ..small_d8_35
        };
        assert_eq!(
            evaluate_base_die(small_d8_35).final_die,
            DiceTerm::dice_only(2, 6)
        );
        assert_eq!(
            evaluate_base_die(small_d8_pf1).final_die,
            DiceTerm::dice_only(1, 10)
        );
    }

    #[test]
    fn thrown_draw_action_negative_str_and_off_turn_edge_cases() {
        // Negative STR modifier stays 1x on both 2H eligible and off-hand attacks
        assert_eq!(scale_ability_damage(-2, fixed_rational(3, 2)), -2);
        assert_eq!(scale_ability_damage(-2, fixed_rational(1, 2)), -2);

        // Shuriken: FreeLikeAmmo even without Quick Draw, DroppedAtTarget
        let shuriken = WeaponSpec {
            id: "shuriken".to_string(),
            name: "Shuriken".to_string(),
            base_damage: DiceTerm::dice_only(1, 2),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: false,
            damage_types: vec!["piercing".to_string()],
            modes: vec![WeaponUsageMode::Thrown {
                range_increment: 10,
                draw_action: DrawAction::FreeLikeAmmo,
                post_throw_state: PostThrowState::DroppedAtTarget,
            }],
        };
        let no_qd = WeaponEvalContext::default();
        let shuriken_eval = evaluate_weapon_modes(&shuriken, &no_qd);
        let econ = match shuriken_eval.thrown().and_then(|m| m.thrown_economy) {
            Some(e) => e,
            None => panic!("expected shuriken thrown economy"),
        };
        assert!(econ.can_draw_as_free_action);
        assert!(econ.remains_dropped_at_target);
        assert!(!econ.same_weapon_ready_for_iteratives);

        // Pure Projectile Longbow has no melee mode for off-turn reactions
        let longbow = WeaponSpec {
            id: "longbow".to_string(),
            name: "Longbow".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::NATURAL_20,
            crit_multiplier: D20Mult::TRIPLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["piercing".to_string()],
            modes: vec![WeaponUsageMode::Projectile {
                range_increment: 100,
                composite_cap: None,
            }],
        };
        let bow_parry = query_off_turn_melee_reaction(&longbow, OffTurnReactionQuery::default());
        assert!(!bow_parry.weapon_exposes_melee_one_handed);
        assert_eq!(
            bow_parry.denied_reason,
            Some(OffTurnReactionDenied::NoMeleeOneHandedMode)
        );

        // DroppedAtTarget Dagger WITH a backup dagger in hand still allows off-turn parry
        let dropped_dagger = dagger_spec(PostThrowState::DroppedAtTarget);
        let backup_parry = query_off_turn_melee_reaction(
            &dropped_dagger,
            OffTurnReactionQuery {
                last_attack_delivery: Some(AttackDelivery::Thrown),
                last_thrown_post_state: Some(PostThrowState::DroppedAtTarget),
                has_backup_weapon_in_hand: true,
                active_topology: WieldTopology::OneHanded,
            },
        );
        assert!(backup_parry.can_parry_or_react_melee);
        assert!(!backup_parry.required_state_swap);

        // Grip switch to unsupported mode returns UnsupportedWeaponMode
        assert_eq!(
            try_switch_grip(
                WieldTopologyState::new(WieldTopology::OneHanded),
                &starknife_spec(),
                WieldTopology::TwoHanded,
                true,
            ),
            Err(WieldTransitionError::UnsupportedWeaponMode)
        );
    }
}
