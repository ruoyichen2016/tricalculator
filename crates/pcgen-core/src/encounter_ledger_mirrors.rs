//! Canonical `EncounterLedger` Table 2/4/7/8 accessors for encounter-tracking state
//! migrated out of `ClassPlay` mirrors so `EncounterLedger` is the single source of truth.

use crate::class_play::{
    AirEffect, AsceticMageEmpowerment, LurkDeceptiveStrike, LurkGhostTouch, LurkIgnoreConcealment,
    LurkPowerDrain, LurkSneakConstructs, LurkSneakUndead, PowerAttackRound, SynapticBlock,
};
use crate::encounter_ledger::{
    ConditionSuppressionMask, CooldownLockout, EncounterLedger, LockoutKey, PoolKey, PoolState,
    RelationalMarkKey, RelationalMarkState,
};
use crate::fate_granted::{FateConcentrationDeclaration, FateMeleeDeclaration};
use crate::mechanisms::{
    ActorId, ChannelDelta, ConditionId, MechanismId, PoolId, PoolResetCadence,
};
use crate::repose::ReposeDeclaration;
use std::collections::{BTreeMap, BTreeSet};

/// Prefix for Cleric domain spell slots spent in Table 2 (`cleric:domain_slot:{level}`).
pub const CLERIC_DOMAIN_SLOT_POOL_PREFIX: &str = "cleric:domain_slot:";
/// Canonical Table 2 daily pool ID for Cleric Air-domain turning/rebuking uses.
pub const AIR_DOMAIN_TURNING_POOL_ID: &str = "divine:air_domain_turning";
/// Canonical Table 2 daily pool ID for Instant Metamagic uses.
pub const INSTANT_METAMAGIC_POOL_ID: &str = "metamagic:instant";
/// Prefix for Sudden Metamagic daily pools (`metamagic:sudden:{feat_key}`).
pub const SUDDEN_METAMAGIC_POOL_PREFIX: &str = "metamagic:sudden:";
/// Canonical Table 2 daily pool ID for Favored Soul wings duration spent (in seconds).
pub const FAVORED_SOUL_WINGS_SECONDS_POOL_ID: &str = "favored_soul:wings_seconds";
/// Prefix for Table 2 daily prepared-spell expenditure pools (`resources:prepared_spent:{key}`).
pub const PREPARED_SPENT_POOL_PREFIX: &str = "resources:prepared_spent:";
/// Prefix for Table 2 generic weekly resource pools (`resources:weekly:{key}`).
pub const WEEKLY_RESOURCE_POOL_PREFIX: &str = "resources:weekly:";
/// Canonical Table 2 weekly pool ID for Paladin Remove Disease.
pub const PALADIN_REMOVE_DISEASE_WEEKLY_POOL_ID: &str = "paladin:remove_disease";
/// Canonical Table 2 weekly pool ID for Monk Quivering Palm.
pub const MONK_QUIVERING_PALM_WEEKLY_POOL_ID: &str = "martial:quivering_palm";
/// Canonical Table 2 weekly pool ID for Spirit Shaman Recall Spirit.
pub const SPIRIT_SHAMAN_RECALL_WEEKLY_POOL_ID: &str = "spirit:recall_spirit";
/// Canonical Table 2 per-encounter pool ID for Barbarian once-per-encounter Rage consumption.
pub const ENCOUNTER_RAGE_USED_POOL_ID: &str = "encounter:rage_used";

/// Canonical Table 4 relational mark kind for pending Paladin Smite Evil declaration.
pub const SMITE_EVIL_MARK_KIND: &str = "paladin_smite_evil";
/// Canonical Table 4 relational mark kind for active Samurai Kiai Smite bonus.
pub const SAMURAI_KIAI_SMITE_MARK_KIND: &str = "combat:samurai_kiai_smite";
/// Canonical Table 4 relational mark kind for Cleric Air-domain commanded creatures.
pub const DIVINE_AIR_COMMAND_MARK_KIND: &str = "divine:air_command";
/// Canonical Table 4 relational mark kind for Monk pending Quivering Palm target declaration.
pub const PENDING_QUIVERING_PALM_MARK_KIND: &str = "martial:pending_quivering_palm";
/// Canonical Table 4 relational mark kind for queued Spirit Shaman incorporeal melee percentile.
pub const NEXT_INCORPOREAL_MELEE_MARK_KIND: &str = "spirit:next_incorporeal_melee";

/// Canonical Table 7 lockout kind for Hexblade's Curse 24-hour save immunity.
pub const HEXBLADE_CURSE_LOCKOUT_KIND: &str = "hexblade_curse";
/// Canonical Table 7 turn-stamp kind for Hexblade's Curse once-per-turn gate.
pub const HEXBLADE_CURSE_TURN_KIND: &str = "arcane:hexblade_curse_turn";
/// Canonical Table 7 window kind for Hexblade Aura of Unluck expiration (in encounter seconds).
pub const HEXBLADE_UNLUCK_WINDOW_KIND: &str = "hexblade:aura_of_unluck_until";
/// Canonical Table 7 lockout kind for Druid 24-hour prohibited armor/shield violation.
pub const DRUID_PROHIBITED_ARMOR_LOCKOUT_KIND: &str = "druid:prohibited_armor_lockout";
/// Canonical Table 7 turn-stamp kind for Dragon Shaman Vigor Aura once-per-turn healing.
pub const DRACONIC_VIGOR_TURN_KIND: &str = "draconic:vigor_last_turn";
/// Canonical Table 7 lockout kind for Bard Fascinate 24-hour save immunity.
pub const BARD_FASCINATE_LOCKOUT_KIND: &str = "bard:fascinate_immunity";
/// Canonical Table 7 per-(casting, listener) retry timestamp kind for Bard Countersong.
pub const BARD_COUNTERSONG_RETRY_KIND: &str = "bard:countersong_retry";
/// Canonical Table 7 lockout kind for Spirit Shaman 24-hour same-host/possessor Exorcism ban.
pub const EXORCISM_BAN_LOCKOUT_KIND: &str = "spirit:exorcism_ban";
/// Canonical Table 7 lockout kind for Frightful Presence 24-hour per-source save immunity.
pub const FRIGHTFUL_PRESENCE_LOCKOUT_KIND: &str = "fear:frightful_presence_save_immunity";
/// Canonical Table 7 timestamp kind for Spellthief swift-action gate (`next_swift` seconds).
pub const SPELLTHIEF_NEXT_SWIFT_KIND: &str = "spellthief:next_swift";
/// Canonical Table 7 turn-stamp kind for native attack roll own-turn gate.
pub const NATIVE_ATTACK_ROLL_TURN_KIND: &str = "combat:native_attack_roll_turn";
/// Canonical Table 7 turn-stamp kind for Mounted Combat once-per-round reaction gate.
pub const MOUNTED_COMBAT_USED_TURN_KIND: &str = "combat:mounted_combat_used_turn";
/// Canonical Table 7 turn-stamp kind for ordinary movement / 5-foot step own-turn gate.
pub const ORDINARY_MOVEMENT_TURN_KIND: &str = "combat:ordinary_movement_turn";
/// Canonical Table 7 history key kind for Knight opponent turn identities.
pub const KNIGHT_FOE_TURN_HISTORY_KIND: &str = "combat:knight_foe_turn_history";
/// Canonical Table 7 turn-stamp kind for Samurai Kiai Smite once-per-turn gate.
pub const SAMURAI_KIAI_TURN_KIND: &str = "combat:samurai_kiai_turn";
/// Canonical Table 7 history key kind for Samurai native blade-draw events.
pub const SAMURAI_NATIVE_DRAW_EVENT_KIND: &str = "combat:samurai_native_draw_event";
/// Canonical Table 7 active round kind for declared Power Attack penalty.
pub const POWER_ATTACK_ROUND_KIND: &str = "combat:power_attack_round";
/// Canonical Table 7 per-target effect kind for Cleric Air-domain turning/rebuking durations.
pub const DIVINE_AIR_EFFECT_KIND: &str = "divine:air_effect";
/// Canonical Table 7 turn-stamp kind for Monk Stunning Fist once-per-round gate.
pub const STUNNING_FIST_USED_TURN_KIND: &str = "martial:stunning_fist_used_turn";
/// Canonical Table 7 lockout window kind for Monk Dimension Door post-teleport action lock.
pub const DIMENSION_DOOR_ACTIONS_UNTIL_KIND: &str = "martial:dimension_door_actions_until";
/// Canonical Table 7 turn-stamp kind for Monk Dimension Door own-turn action lock.
pub const DIMENSION_DOOR_ACTION_TURN_KIND: &str = "martial:dimension_door_action_turn";
/// Canonical Table 7 per-target expiration kind for Monk Quivering Palm vibrations.
pub const QUIVERING_PALM_EXPIRATION_KIND: &str = "martial:quivering_palm_expiration";
/// Canonical Table 7 timed buff kind for Ascetic Mage empowerment.
pub const ASCETIC_MAGE_EMPOWERMENT_KIND: &str = "martial:ascetic_mage_empowerment";
/// Canonical Table 7 timed augment kind for Lurk Ghost Touch.
pub const LURK_GHOST_TOUCH_KIND: &str = "psionics:lurk_ghost_touch";
/// Canonical Table 7 timed augment kind for Lurk Ignore Concealment.
pub const LURK_IGNORE_CONCEALMENT_KIND: &str = "psionics:lurk_ignore_concealment";
/// Canonical Table 7 timed augment kind for Lurk Deceptive Strike.
pub const LURK_DECEPTIVE_STRIKE_KIND: &str = "psionics:lurk_deceptive_strike";
/// Canonical Table 7 timed augment kind for Lurk Sneak Attack Undead.
pub const LURK_SNEAK_UNDEAD_KIND: &str = "psionics:lurk_sneak_undead";
/// Canonical Table 7 timed augment kind for Lurk Sneak Attack Constructs.
pub const LURK_SNEAK_CONSTRUCTS_KIND: &str = "psionics:lurk_sneak_constructs";
/// Canonical Table 7 timed augment kind for Lurk Power Drain.
pub const LURK_POWER_DRAIN_KIND: &str = "psionics:lurk_power_drain";
/// Canonical Table 7 timed lockout kind for Synaptic Disconnect (turn-bounded).
pub const SYNAPTIC_BLOCK_TURN_KIND: &str = "psionics:synaptic_block:turn";
/// Canonical Table 7 timed lockout kind for Synaptic Disconnect (seconds-bounded).
pub const SYNAPTIC_BLOCK_SEC_KIND: &str = "psionics:synaptic_block:sec";
/// Canonical Table 7 queued declaration kind for Repose mantle Concentration check.
pub const REPOSE_DECLARATION_KIND: &str = "psionics:repose_declaration";
/// Canonical Table 7 queued declaration kind for Fate mantle melee attack.
pub const FATE_MANTLE_MELEE_KIND: &str = "psionics:fate_mantle_melee";
/// Canonical Table 7 queued declaration kind for Fate mantle Concentration check.
pub const FATE_MANTLE_CONCENTRATION_KIND: &str = "psionics:fate_mantle_concentration";
/// Canonical Table 7 timestamp kind for spell defense application times.
pub const SPELL_DEFENSE_TIME_KIND: &str = "scene:spell_defense_time";
/// Canonical Table 7 cooldown kind for general encounter ability cooldowns.
pub const ENCOUNTER_COOLDOWN_KIND: &str = "encounter:cooldown";
/// Canonical Table 7 timestamp kind for general encounter ability last-used timestamps.
pub const ENCOUNTER_LAST_USED_KIND: &str = "encounter:last_used";
/// Canonical Table 7 per-target window kind for active Feint expirations.
pub const ENCOUNTER_FEINT_KIND: &str = "encounter:feint";
/// Canonical Table 7 per-source lockout kind for 24-hour general fear immunity.
pub const ENCOUNTER_FEAR_IMMUNITY_KIND: &str = "encounter:fear_immunity";
/// Canonical Table 7 per-(victim, possessor) remaining-seconds protection kind for Exorcism.
pub const RESOURCES_EXORCISED_KIND: &str = "resources:exorcised";

/// Canonical Table 8 suppression mask ID for Hexblade supernatural ability suppression.
pub const HEXBLADE_SUPERNATURAL_MASK_ID: &str = "arcane:suppress:hexblade_supernatural";
/// Canonical Table 8 suppression mask ID for Warlock supernatural ability suppression.
pub const WARLOCK_SUPERNATURAL_MASK_ID: &str = "arcane:suppress:warlock_supernatural";
/// Canonical Table 8 suppression mask ID for Favored Soul ability suppression.
pub const FAVORED_SOUL_SUPPRESSION_MASK_ID: &str = "divine:suppress:favored_soul";
/// Prefix for Table 8 Paladin Aura of Courage suppression masks.
pub const PALADIN_COURAGE_MASK_PREFIX: &str = "divine:suppress:paladin_courage:";
/// Canonical Table 8 suppression mask ID for Druid prohibited metal armor/shield worn state.
pub const DRUID_PROHIBITED_EQUIPMENT_WORN_MASK_ID: &str =
    "divine:suppress:druid_prohibited_equipment_worn";
/// Canonical Table 8 suppression mask ID for forced Wild Shape return source record.
pub const WILD_SHAPE_END_SOURCE_MASK_ID: &str = "divine:suppress:wild_shape_end_source";
/// Canonical Table 8 suppression mask ID for Samurai advancement lock.
pub const SAMURAI_ADVANCEMENT_LOCK_MASK_ID: &str = "combat:suppress:samurai_advancement_lock";
/// Prefix for Table 8 per-actor disease cure restriction blocks.
pub const DISEASE_CURE_BLOCK_MASK_PREFIX: &str = "scene:suppress:disease_cure_block:";
/// Canonical Table 8 suppression mask ID for Divine Mind Psychic Aura suppression.
pub const DIVINE_MIND_AURA_MASK_ID: &str = "psionics:suppress:divine_mind_aura";
/// Prefix for Table 8 Bard Suggestion suppression masks (stored per suggestion key).
pub const BARD_SUGGESTION_MASK_PREFIX: &str = "bard:suppress:suggestion:";
/// Prefix for Table 8 Monk Ki Strike suppression masks.
pub const MONK_KI_STRIKE_MASK_PREFIX: &str = "martial:suppress:monk_ki_strike:";
/// Prefix for Table 8 Monk Diamond Body suppression masks.
pub const MONK_DIAMOND_BODY_MASK_PREFIX: &str = "martial:suppress:monk_diamond_body:";

fn self_actor() -> ActorId {
    ActorId::new("self")
}

fn prune_empty_actor_condition_state(ledger: &mut EncounterLedger, actor: &ActorId) {
    let empty = ledger.conditions.get(actor).is_some_and(|st| {
        st.active_conditions.is_empty()
            && st.suppression_masks.is_empty()
            && st.temp_hp_pools.is_empty()
            && st.max_hp == 0
            && st.current_hp == 0
    });
    if empty {
        ledger.conditions.remove(actor);
    }
}

fn set_pool_spent(
    ledger: &mut EncounterLedger,
    pool_id: &str,
    cadence: PoolResetCadence,
    spent: u32,
) {
    let key = PoolKey::new(self_actor(), PoolId::new(pool_id));
    if spent == 0 {
        if let Some(pool) = ledger.pools.get_mut(&key) {
            if pool.capacity == 0 || pool.capacity == pool.spent {
                ledger.pools.remove(&key);
            } else {
                pool.spent = 0;
            }
        }
        return;
    }
    let entry = ledger
        .pools
        .entry(key)
        .or_insert_with(|| PoolState::new(spent, cadence));
    entry.spent = spent;
    if entry.capacity < spent {
        entry.capacity = spent;
    }
}

fn set_daily_spent(ledger: &mut EncounterLedger, pool_id: &str, spent: u32) {
    set_pool_spent(ledger, pool_id, PoolResetCadence::Daily, spent);
}

fn get_daily_spent(ledger: &EncounterLedger, pool_id: &str) -> u32 {
    let key = PoolKey::new(self_actor(), PoolId::new(pool_id));
    ledger.pools.get(&key).map_or(0, |p| p.spent)
}

fn weekly_resource_pool_id(key: &str) -> String {
    match key {
        "paladin_remove_disease" => PALADIN_REMOVE_DISEASE_WEEKLY_POOL_ID.to_string(),
        "monk_quivering_palm" => MONK_QUIVERING_PALM_WEEKLY_POOL_ID.to_string(),
        "spirit_shaman_recall" => SPIRIT_SHAMAN_RECALL_WEEKLY_POOL_ID.to_string(),
        other => format!("{WEEKLY_RESOURCE_POOL_PREFIX}{other}"),
    }
}

fn set_self_turn_stamp(ledger: &mut EncounterLedger, kind: &str, reason: &str, turn: Option<u64>) {
    let key = LockoutKey::self_only(self_actor(), kind);
    if let Some(t) = turn {
        ledger.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: t,
                expires_seconds: u64::MAX,
                reason: reason.to_string(),
            },
        );
    } else {
        ledger.cooldown_lockouts.remove(&key);
    }
}

fn get_self_turn_stamp(ledger: &EncounterLedger, kind: &str) -> Option<u64> {
    let key = LockoutKey::self_only(self_actor(), kind);
    ledger
        .cooldown_lockouts
        .get(&key)
        .map(|l| l.started_seconds)
}

fn set_self_window_until(
    ledger: &mut EncounterLedger,
    kind: &str,
    reason: &str,
    until: Option<u64>,
) {
    let key = LockoutKey::self_only(self_actor(), kind);
    if let Some(exp) = until {
        ledger.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: ledger.clock.elapsed_seconds,
                expires_seconds: exp,
                reason: reason.to_string(),
            },
        );
    } else {
        ledger.cooldown_lockouts.remove(&key);
    }
}

fn get_self_window_until(ledger: &EncounterLedger, kind: &str) -> Option<u64> {
    let key = LockoutKey::self_only(self_actor(), kind);
    ledger
        .cooldown_lockouts
        .get(&key)
        .map(|l| l.expires_seconds)
}

fn get_lurk_timed_flag(ledger: &EncounterLedger, kind: &str) -> Option<(Option<u64>, u64, String)> {
    ledger
        .cooldown_lockouts
        .iter()
        .find(|(k, _)| k.source.as_str() == "self" && k.kind == kind)
        .map(|(k, l)| {
            (
                k.target.as_ref().map(|_| l.started_seconds),
                l.expires_seconds,
                l.reason.clone(),
            )
        })
}

fn set_lurk_timed_flag(
    ledger: &mut EncounterLedger,
    kind: &str,
    payload: Option<(Option<u64>, u64, String)>,
) {
    ledger
        .cooldown_lockouts
        .retain(|k, _| !(k.source.as_str() == "self" && k.kind == kind));
    if let Some((activated_turn, expires, source)) = payload {
        let key = match activated_turn {
            Some(_) => LockoutKey::per_target(self_actor(), kind, ActorId::new("turn")),
            None => LockoutKey::self_only(self_actor(), kind),
        };
        ledger.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: activated_turn.unwrap_or(0),
                expires_seconds: expires,
                reason: source,
            },
        );
    }
}

fn set_single_mask(
    ledger: &mut EncounterLedger,
    actor: ActorId,
    mask_id: &str,
    condition_tag: &str,
    applied_round: u64,
    source: Option<&str>,
) {
    if let Some(src) = source {
        let entry = ledger.conditions.entry(actor).or_default();
        entry.suppression_masks.retain(|m| m.mask_id != mask_id);
        entry.suppression_masks.push(ConditionSuppressionMask {
            mask_id: mask_id.to_string(),
            suppressed_conditions: BTreeSet::from([ConditionId::new(condition_tag)]),
            source: src.to_string(),
            applied_round,
            expires_round: None,
        });
    } else {
        if let Some(entry) = ledger.conditions.get_mut(&actor) {
            entry.suppression_masks.retain(|m| m.mask_id != mask_id);
        }
        prune_empty_actor_condition_state(ledger, &actor);
    }
}

fn get_single_mask<'a>(
    ledger: &'a EncounterLedger,
    actor: &ActorId,
    mask_id: &str,
) -> Option<&'a ConditionSuppressionMask> {
    ledger
        .conditions
        .get(actor)
        .and_then(|st| st.suppression_masks.iter().find(|m| m.mask_id == mask_id))
}

fn collect_prefixed_mask_sources(
    ledger: &EncounterLedger,
    actor: &ActorId,
    prefix: &str,
) -> BTreeSet<String> {
    ledger
        .conditions
        .get(actor)
        .map(|st| {
            st.suppression_masks
                .iter()
                .filter(|m| m.mask_id.starts_with(prefix))
                .map(|m| m.source.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn add_prefixed_mask_source(
    ledger: &mut EncounterLedger,
    actor: ActorId,
    prefix: &str,
    condition_tag: &str,
    source: &str,
) {
    let mask_id = format!("{prefix}{source}");
    let entry = ledger.conditions.entry(actor).or_default();
    if entry.suppression_masks.iter().any(|m| m.mask_id == mask_id) {
        return;
    }
    entry.suppression_masks.push(ConditionSuppressionMask {
        mask_id,
        suppressed_conditions: BTreeSet::from([ConditionId::new(condition_tag)]),
        source: source.to_string(),
        applied_round: ledger.clock.round,
        expires_round: None,
    });
}

fn remove_prefixed_mask_source(
    ledger: &mut EncounterLedger,
    actor: &ActorId,
    prefix: &str,
    source: &str,
) -> bool {
    let mask_id = format!("{prefix}{source}");
    let removed = if let Some(entry) = ledger.conditions.get_mut(actor) {
        let before = entry.suppression_masks.len();
        entry.suppression_masks.retain(|m| m.mask_id != mask_id);
        entry.suppression_masks.len() != before
    } else {
        false
    };
    prune_empty_actor_condition_state(ledger, actor);
    removed
}

impl EncounterLedger {
    // ── Table 2: Cleric domain slots, Air turning, Instant/Sudden Metamagic, Favored Soul wings ──

    pub fn cleric_domain_slot_spent(&self, level: u32) -> u32 {
        get_daily_spent(self, &format!("{CLERIC_DOMAIN_SLOT_POOL_PREFIX}{level}"))
    }

    pub fn cleric_domain_slots_spent(&self) -> BTreeMap<u32, u32> {
        let mut out = BTreeMap::new();
        for (key, state) in &self.pools {
            if key.actor.as_str() == "self" && state.spent > 0 {
                if let Some(level) = key
                    .pool_id
                    .as_str()
                    .strip_prefix(CLERIC_DOMAIN_SLOT_POOL_PREFIX)
                    .and_then(|s| s.parse::<u32>().ok())
                {
                    out.insert(level, state.spent);
                }
            }
        }
        out
    }

    pub fn set_cleric_domain_slot_spent(&mut self, level: u32, spent: u32) {
        set_daily_spent(
            self,
            &format!("{CLERIC_DOMAIN_SLOT_POOL_PREFIX}{level}"),
            spent,
        );
    }

    pub fn add_cleric_domain_slot_spent(&mut self, level: u32, delta: u32) {
        let next = self.cleric_domain_slot_spent(level).saturating_add(delta);
        self.set_cleric_domain_slot_spent(level, next);
    }

    pub fn clear_cleric_domain_slots_spent(&mut self) {
        self.pools.retain(|key, _| {
            !(key.actor.as_str() == "self"
                && key
                    .pool_id
                    .as_str()
                    .starts_with(CLERIC_DOMAIN_SLOT_POOL_PREFIX))
        });
    }

    pub fn air_domain_spent(&self) -> u32 {
        get_daily_spent(self, AIR_DOMAIN_TURNING_POOL_ID)
    }

    pub fn set_air_domain_spent(&mut self, spent: u32) {
        set_daily_spent(self, AIR_DOMAIN_TURNING_POOL_ID, spent);
    }

    pub fn instant_metamagic_spent(&self) -> u32 {
        get_daily_spent(self, INSTANT_METAMAGIC_POOL_ID)
    }

    pub fn set_instant_metamagic_spent(&mut self, spent: u32) {
        set_daily_spent(self, INSTANT_METAMAGIC_POOL_ID, spent);
    }

    pub fn sudden_metamagic_spent(&self, key: &str) -> u32 {
        get_daily_spent(self, &format!("{SUDDEN_METAMAGIC_POOL_PREFIX}{key}"))
    }

    pub fn sudden_metamagic_spent_map(&self) -> BTreeMap<String, u32> {
        let mut out = BTreeMap::new();
        for (key, state) in &self.pools {
            if key.actor.as_str() == "self" && state.spent > 0 {
                if let Some(feat) = key
                    .pool_id
                    .as_str()
                    .strip_prefix(SUDDEN_METAMAGIC_POOL_PREFIX)
                {
                    out.insert(feat.to_string(), state.spent);
                }
            }
        }
        out
    }

    pub fn set_sudden_metamagic_spent(&mut self, key: &str, spent: u32) {
        set_daily_spent(self, &format!("{SUDDEN_METAMAGIC_POOL_PREFIX}{key}"), spent);
    }

    pub fn add_sudden_metamagic_spent(&mut self, key: &str, delta: u32) {
        let next = self.sudden_metamagic_spent(key).saturating_add(delta);
        self.set_sudden_metamagic_spent(key, next);
    }

    pub fn clear_sudden_metamagic_spent(&mut self) {
        self.pools.retain(|key, _| {
            !(key.actor.as_str() == "self"
                && key
                    .pool_id
                    .as_str()
                    .starts_with(SUDDEN_METAMAGIC_POOL_PREFIX))
        });
    }

    pub fn favored_soul_wings_seconds_spent(&self) -> u32 {
        get_daily_spent(self, FAVORED_SOUL_WINGS_SECONDS_POOL_ID)
    }

    pub fn set_favored_soul_wings_seconds_spent(&mut self, spent: u32) {
        set_daily_spent(self, FAVORED_SOUL_WINGS_SECONDS_POOL_ID, spent);
    }

    // ── Table 4: Pending Paladin Smite Evil target mark ──

    pub fn pending_smite_target(&self) -> Option<&str> {
        self.relational_marks
            .iter()
            .find(|(key, state)| {
                state.active && key.source.as_str() == "self" && key.kind == SMITE_EVIL_MARK_KIND
            })
            .map(|(key, _)| key.target.as_str())
    }

    pub fn set_pending_smite_target(&mut self, target: Option<&str>) {
        self.relational_marks
            .retain(|key, _| !(key.source.as_str() == "self" && key.kind == SMITE_EVIL_MARK_KIND));
        if let Some(tgt) = target {
            let key = RelationalMarkKey::new(self_actor(), SMITE_EVIL_MARK_KIND, ActorId::new(tgt));
            self.relational_marks.insert(
                key,
                RelationalMarkState {
                    mechanism_id: MechanismId::new("paladin:smite_evil"),
                    applied_round: self.clock.round,
                    applied_order: 0,
                    expires_round: None,
                    bypass_dr: false,
                    channel_deltas: Vec::new(),
                    active: true,
                },
            );
        }
    }

    // ── Table 7: Hexblade, Druid, Draconic Vigor, Bard Fascinate, Spirit Bans, Fear, Spellthief ──

    pub fn hexblade_curse_save_immunity_until(&self, target: &str) -> Option<u64> {
        let key = LockoutKey::per_target(
            self_actor(),
            HEXBLADE_CURSE_LOCKOUT_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn hexblade_curse_save_immunities(&self) -> BTreeMap<String, u64> {
        self.cooldown_lockouts
            .iter()
            .filter_map(|(key, lockout)| {
                if key.source.as_str() == "self" && key.kind == HEXBLADE_CURSE_LOCKOUT_KIND {
                    key.target
                        .as_ref()
                        .map(|t| (t.as_str().to_string(), lockout.expires_seconds))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn set_hexblade_curse_save_immunity(&mut self, target: &str, expires_seconds: u64) {
        let key = LockoutKey::per_target(
            self_actor(),
            HEXBLADE_CURSE_LOCKOUT_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds,
                reason: "Hexblade's Curse 24-hour save immunity".to_string(),
            },
        );
    }

    pub fn hexblade_unluck_until(&self) -> Option<u64> {
        let key = LockoutKey::self_only(self_actor(), HEXBLADE_UNLUCK_WINDOW_KIND);
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn set_hexblade_unluck_until(&mut self, expires_seconds: Option<u64>) {
        let key = LockoutKey::self_only(self_actor(), HEXBLADE_UNLUCK_WINDOW_KIND);
        if let Some(until) = expires_seconds {
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: self.clock.elapsed_seconds,
                    expires_seconds: until,
                    reason: "Hexblade Aura of Unluck".to_string(),
                },
            );
        } else {
            self.cooldown_lockouts.remove(&key);
        }
    }

    pub fn druid_equipment_lockout_until(&self) -> Option<u64> {
        let key = LockoutKey::self_only(self_actor(), DRUID_PROHIBITED_ARMOR_LOCKOUT_KIND);
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn set_druid_equipment_lockout_until(&mut self, expires_seconds: Option<u64>) {
        let key = LockoutKey::self_only(self_actor(), DRUID_PROHIBITED_ARMOR_LOCKOUT_KIND);
        if let Some(until) = expires_seconds {
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: self.clock.elapsed_seconds,
                    expires_seconds: until,
                    reason: "Druid prohibited metal armor or shield 24-hour lockout".to_string(),
                },
            );
        } else {
            self.cooldown_lockouts.remove(&key);
        }
    }

    pub fn draconic_vigor_last_turn(&self) -> Option<u64> {
        let key = LockoutKey::self_only(self_actor(), DRACONIC_VIGOR_TURN_KIND);
        self.cooldown_lockouts.get(&key).map(|l| l.started_seconds)
    }

    pub fn set_draconic_vigor_last_turn(&mut self, turn: Option<u64>) {
        let key = LockoutKey::self_only(self_actor(), DRACONIC_VIGOR_TURN_KIND);
        if let Some(t) = turn {
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: t,
                    expires_seconds: u64::MAX,
                    reason: "Draconic Vigor aura turn stamp".to_string(),
                },
            );
        } else {
            self.cooldown_lockouts.remove(&key);
        }
    }

    pub fn bard_fascinate_immunity_until(&self, target: &str) -> Option<u64> {
        let key = LockoutKey::per_target(
            self_actor(),
            BARD_FASCINATE_LOCKOUT_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn set_bard_fascinate_immunity(&mut self, target: &str, expires_seconds: u64) {
        let key = LockoutKey::per_target(
            self_actor(),
            BARD_FASCINATE_LOCKOUT_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds,
                reason: "Bard Fascinate 24-hour immunity".to_string(),
            },
        );
    }

    pub fn spirit_possession_ban_until(&self, host: &str, possessor: &str) -> Option<u64> {
        let key = LockoutKey::per_target(
            ActorId::new(host),
            EXORCISM_BAN_LOCKOUT_KIND,
            ActorId::new(possessor),
        );
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn set_spirit_possession_ban(&mut self, host: &str, possessor: &str, expires_seconds: u64) {
        let key = LockoutKey::per_target(
            ActorId::new(host),
            EXORCISM_BAN_LOCKOUT_KIND,
            ActorId::new(possessor),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds,
                reason: "Spirit Shaman Exorcism 24-hour possession ban".to_string(),
            },
        );
    }

    pub fn frightful_presence_immunity_until(&self, origin: &str, target: &str) -> Option<u64> {
        let key = LockoutKey::per_target(
            ActorId::new(origin),
            FRIGHTFUL_PRESENCE_LOCKOUT_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn set_frightful_presence_immunity(
        &mut self,
        origin: &str,
        target: &str,
        expires_seconds: u64,
    ) {
        let key = LockoutKey::per_target(
            ActorId::new(origin),
            FRIGHTFUL_PRESENCE_LOCKOUT_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds,
                reason: "Frightful Presence 24-hour save immunity".to_string(),
            },
        );
    }

    pub fn spellthief_next_swift(&self) -> u64 {
        let key = LockoutKey::self_only(self_actor(), SPELLTHIEF_NEXT_SWIFT_KIND);
        self.cooldown_lockouts
            .get(&key)
            .map_or(0, |l| l.expires_seconds)
    }

    pub fn set_spellthief_next_swift(&mut self, seconds: u64) {
        let key = LockoutKey::self_only(self_actor(), SPELLTHIEF_NEXT_SWIFT_KIND);
        if seconds == 0 {
            self.cooldown_lockouts.remove(&key);
        } else {
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: self.clock.elapsed_seconds,
                    expires_seconds: seconds,
                    reason: "Spellthief swift-action gate".to_string(),
                },
            );
        }
    }

    // ── Table 8: Non-destructive suppression masks ──

    pub fn is_hexblade_supernatural_suppressed(&self) -> bool {
        get_single_mask(self, &self_actor(), HEXBLADE_SUPERNATURAL_MASK_ID).is_some()
    }

    pub fn set_hexblade_supernatural_suppressed(&mut self, suppressed: bool) {
        set_single_mask(
            self,
            self_actor(),
            HEXBLADE_SUPERNATURAL_MASK_ID,
            "hexblade_supernatural",
            self.clock.round,
            suppressed.then_some("Antimagic or supernatural suppression"),
        );
    }

    pub fn is_warlock_supernatural_suppressed(&self) -> bool {
        get_single_mask(self, &self_actor(), WARLOCK_SUPERNATURAL_MASK_ID).is_some()
    }

    pub fn set_warlock_supernatural_suppressed(&mut self, suppressed: bool) {
        set_single_mask(
            self,
            self_actor(),
            WARLOCK_SUPERNATURAL_MASK_ID,
            "warlock_supernatural",
            self.clock.round,
            suppressed.then_some("Antimagic or supernatural suppression"),
        );
    }

    pub fn favored_soul_suppression(&self) -> Option<&str> {
        get_single_mask(self, &self_actor(), FAVORED_SOUL_SUPPRESSION_MASK_ID)
            .map(|m| m.source.as_str())
    }

    pub fn set_favored_soul_suppression(&mut self, source: Option<&str>) {
        set_single_mask(
            self,
            self_actor(),
            FAVORED_SOUL_SUPPRESSION_MASK_ID,
            "favored_soul_abilities",
            self.clock.round,
            source,
        );
    }

    pub fn paladin_courage_suppressions(&self) -> BTreeSet<String> {
        collect_prefixed_mask_sources(self, &self_actor(), PALADIN_COURAGE_MASK_PREFIX)
    }

    pub fn has_paladin_courage_suppression(&self) -> bool {
        self.conditions.get(&self_actor()).is_some_and(|st| {
            st.suppression_masks
                .iter()
                .any(|m| m.mask_id.starts_with(PALADIN_COURAGE_MASK_PREFIX))
        })
    }

    pub fn add_paladin_courage_suppression(&mut self, source: &str) {
        add_prefixed_mask_source(
            self,
            self_actor(),
            PALADIN_COURAGE_MASK_PREFIX,
            "paladin_aura_of_courage",
            source,
        );
    }

    pub fn remove_paladin_courage_suppression(&mut self, source: &str) -> bool {
        remove_prefixed_mask_source(self, &self_actor(), PALADIN_COURAGE_MASK_PREFIX, source)
    }

    pub fn divine_mind_aura_suppression(&self) -> Option<(u64, &str)> {
        get_single_mask(self, &self_actor(), DIVINE_MIND_AURA_MASK_ID)
            .map(|m| (m.applied_round, m.source.as_str()))
    }

    pub fn set_divine_mind_aura_suppression(&mut self, suppression: Option<(u64, &str)>) {
        match suppression {
            Some((seconds, source)) => set_single_mask(
                self,
                self_actor(),
                DIVINE_MIND_AURA_MASK_ID,
                "divine_mind_aura",
                seconds,
                Some(source),
            ),
            None => set_single_mask(
                self,
                self_actor(),
                DIVINE_MIND_AURA_MASK_ID,
                "divine_mind_aura",
                0,
                None,
            ),
        }
    }

    pub fn bard_suggestion_suppressions(&self, key: &str) -> BTreeSet<String> {
        collect_prefixed_mask_sources(self, &ActorId::new(key), BARD_SUGGESTION_MASK_PREFIX)
    }

    pub fn all_bard_suggestion_suppressions(&self) -> BTreeMap<String, BTreeSet<String>> {
        let mut out = BTreeMap::new();
        for (actor, st) in &self.conditions {
            let sources: BTreeSet<String> = st
                .suppression_masks
                .iter()
                .filter(|m| m.mask_id.starts_with(BARD_SUGGESTION_MASK_PREFIX))
                .map(|m| m.source.clone())
                .collect();
            if !sources.is_empty() {
                out.insert(actor.as_str().to_string(), sources);
            }
        }
        out
    }

    pub fn add_bard_suggestion_suppression(&mut self, key: &str, source: &str) {
        add_prefixed_mask_source(
            self,
            ActorId::new(key),
            BARD_SUGGESTION_MASK_PREFIX,
            "bard_suggestion",
            source,
        );
    }

    pub fn remove_bard_suggestion_suppression(&mut self, key: &str, source: &str) -> bool {
        remove_prefixed_mask_source(
            self,
            &ActorId::new(key),
            BARD_SUGGESTION_MASK_PREFIX,
            source,
        )
    }

    pub fn monk_ki_strike_suppressions(&self) -> BTreeSet<String> {
        collect_prefixed_mask_sources(self, &self_actor(), MONK_KI_STRIKE_MASK_PREFIX)
    }

    pub fn add_monk_ki_strike_suppression(&mut self, source: &str) {
        add_prefixed_mask_source(
            self,
            self_actor(),
            MONK_KI_STRIKE_MASK_PREFIX,
            "monk_ki_strike",
            source,
        );
    }

    pub fn remove_monk_ki_strike_suppression(&mut self, source: &str) -> bool {
        remove_prefixed_mask_source(self, &self_actor(), MONK_KI_STRIKE_MASK_PREFIX, source)
    }

    pub fn monk_diamond_body_suppressions(&self) -> BTreeSet<String> {
        collect_prefixed_mask_sources(self, &self_actor(), MONK_DIAMOND_BODY_MASK_PREFIX)
    }

    pub fn add_monk_diamond_body_suppression(&mut self, source: &str) {
        add_prefixed_mask_source(
            self,
            self_actor(),
            MONK_DIAMOND_BODY_MASK_PREFIX,
            "monk_diamond_body",
            source,
        );
    }

    pub fn remove_monk_diamond_body_suppression(&mut self, source: &str) -> bool {
        remove_prefixed_mask_source(self, &self_actor(), MONK_DIAMOND_BODY_MASK_PREFIX, source)
    }

    // ── Table 2: Prepared spells, weekly class resources, per-encounter rage flag ──

    pub fn prepared_spell_spent(&self, key: &str) -> u32 {
        get_daily_spent(self, &format!("{PREPARED_SPENT_POOL_PREFIX}{key}"))
    }

    pub fn all_prepared_spells_spent(&self) -> BTreeMap<String, u32> {
        let mut out = BTreeMap::new();
        for (key, state) in &self.pools {
            if key.actor.as_str() == "self" && state.spent > 0 {
                if let Some(spell_key) = key
                    .pool_id
                    .as_str()
                    .strip_prefix(PREPARED_SPENT_POOL_PREFIX)
                {
                    out.insert(spell_key.to_string(), state.spent);
                }
            }
        }
        out
    }

    pub fn set_prepared_spell_spent(&mut self, key: &str, spent: u32) {
        set_daily_spent(self, &format!("{PREPARED_SPENT_POOL_PREFIX}{key}"), spent);
    }

    pub fn add_prepared_spell_spent(&mut self, key: &str, delta: u32) {
        let next = self.prepared_spell_spent(key).saturating_add(delta);
        self.set_prepared_spell_spent(key, next);
    }

    pub fn clear_prepared_spells_spent(&mut self) {
        self.pools.retain(|key, _| {
            !(key.actor.as_str() == "self"
                && key.pool_id.as_str().starts_with(PREPARED_SPENT_POOL_PREFIX))
        });
    }

    pub fn weekly_resource_spent(&self, key: &str) -> u32 {
        get_daily_spent(self, &weekly_resource_pool_id(key))
    }

    pub fn set_weekly_resource_spent(&mut self, key: &str, spent: u32) {
        let pool_id = weekly_resource_pool_id(key);
        set_pool_spent(self, &pool_id, PoolResetCadence::Manual, spent);
    }

    pub fn add_weekly_resource_spent(&mut self, key: &str, delta: u32) {
        let next = self.weekly_resource_spent(key).saturating_add(delta);
        self.set_weekly_resource_spent(key, next);
    }

    pub fn clear_weekly_resources_spent(&mut self) {
        for (key, state) in &mut self.pools {
            if key.actor.as_str() == "self"
                && (key.pool_id.as_str() == PALADIN_REMOVE_DISEASE_WEEKLY_POOL_ID
                    || key.pool_id.as_str() == MONK_QUIVERING_PALM_WEEKLY_POOL_ID
                    || key.pool_id.as_str() == SPIRIT_SHAMAN_RECALL_WEEKLY_POOL_ID
                    || key
                        .pool_id
                        .as_str()
                        .starts_with(WEEKLY_RESOURCE_POOL_PREFIX))
            {
                state.spent = 0;
            }
        }
        self.pools.retain(|key, state| {
            !(key.actor.as_str() == "self"
                && key
                    .pool_id
                    .as_str()
                    .starts_with(WEEKLY_RESOURCE_POOL_PREFIX)
                && state.spent == 0)
        });
    }

    pub fn encounter_rage_used(&self) -> bool {
        get_daily_spent(self, ENCOUNTER_RAGE_USED_POOL_ID) > 0
    }

    pub fn set_encounter_rage_used(&mut self, used: bool) {
        set_pool_spent(
            self,
            ENCOUNTER_RAGE_USED_POOL_ID,
            PoolResetCadence::Encounter,
            u32::from(used),
        );
    }

    // ── Table 4: Samurai Kiai Smite, Air Commands, Pending Quivering Palm, Incorporeal Melee ──

    pub fn samurai_kiai_bonus(&self) -> Option<i32> {
        let key = RelationalMarkKey::new(self_actor(), SAMURAI_KIAI_SMITE_MARK_KIND, self_actor());
        self.relational_marks
            .get(&key)
            .filter(|m| m.active)
            .and_then(|m| m.channel_deltas.first().map(|d| d.amount))
    }

    pub fn set_samurai_kiai_bonus(&mut self, bonus: Option<i32>) {
        let key = RelationalMarkKey::new(self_actor(), SAMURAI_KIAI_SMITE_MARK_KIND, self_actor());
        if let Some(amount) = bonus {
            self.relational_marks.insert(
                key,
                RelationalMarkState {
                    mechanism_id: MechanismId::new("combat:samurai_kiai_smite"),
                    applied_round: self.clock.round,
                    applied_order: 0,
                    expires_round: None,
                    bypass_dr: false,
                    channel_deltas: vec![ChannelDelta::new("kiai_smite", "Untyped", amount)],
                    active: true,
                },
            );
        } else {
            self.relational_marks.remove(&key);
        }
    }

    pub fn take_samurai_kiai_bonus(&mut self) -> Option<i32> {
        let val = self.samurai_kiai_bonus();
        if val.is_some() {
            self.set_samurai_kiai_bonus(None);
        }
        val
    }

    pub fn air_commands(&self) -> BTreeMap<String, u32> {
        self.relational_marks
            .iter()
            .filter_map(|(key, state)| {
                if state.active
                    && key.source.as_str() == "self"
                    && key.kind == DIVINE_AIR_COMMAND_MARK_KIND
                {
                    u32::try_from(state.applied_order)
                        .ok()
                        .map(|hd| (key.target.as_str().to_string(), hd))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn has_air_command(&self, target: &str) -> bool {
        let key = RelationalMarkKey::new(
            self_actor(),
            DIVINE_AIR_COMMAND_MARK_KIND,
            ActorId::new(target),
        );
        self.relational_marks.get(&key).is_some_and(|m| m.active)
    }

    pub fn set_air_command(&mut self, target: &str, hit_dice: u32) {
        let key = RelationalMarkKey::new(
            self_actor(),
            DIVINE_AIR_COMMAND_MARK_KIND,
            ActorId::new(target),
        );
        self.relational_marks.insert(
            key,
            RelationalMarkState {
                mechanism_id: MechanismId::new("divine:air_domain_command"),
                applied_round: self.clock.round,
                applied_order: u64::from(hit_dice),
                expires_round: None,
                bypass_dr: false,
                channel_deltas: Vec::new(),
                active: true,
            },
        );
    }

    pub fn remove_air_command(&mut self, target: &str) -> Option<u32> {
        let key = RelationalMarkKey::new(
            self_actor(),
            DIVINE_AIR_COMMAND_MARK_KIND,
            ActorId::new(target),
        );
        self.relational_marks
            .remove(&key)
            .and_then(|m| u32::try_from(m.applied_order).ok())
    }

    pub fn pending_quivering_palm(&self) -> Option<&str> {
        self.relational_marks
            .iter()
            .find(|(key, state)| {
                state.active
                    && key.source.as_str() == "self"
                    && key.kind == PENDING_QUIVERING_PALM_MARK_KIND
            })
            .map(|(key, _)| key.target.as_str())
    }

    pub fn set_pending_quivering_palm(&mut self, target: Option<&str>) {
        self.relational_marks.retain(|key, _| {
            !(key.source.as_str() == "self" && key.kind == PENDING_QUIVERING_PALM_MARK_KIND)
        });
        if let Some(tgt) = target {
            let key = RelationalMarkKey::new(
                self_actor(),
                PENDING_QUIVERING_PALM_MARK_KIND,
                ActorId::new(tgt),
            );
            self.relational_marks.insert(
                key,
                RelationalMarkState {
                    mechanism_id: MechanismId::new("martial:quivering_palm"),
                    applied_round: self.clock.round,
                    applied_order: 0,
                    expires_round: None,
                    bypass_dr: false,
                    channel_deltas: Vec::new(),
                    active: true,
                },
            );
        }
    }

    pub fn take_pending_quivering_palm(&mut self) -> Option<String> {
        let target = self.pending_quivering_palm().map(str::to_string);
        if target.is_some() {
            self.set_pending_quivering_palm(None);
        }
        target
    }

    pub fn next_incorporeal_melee(&self) -> Option<(String, u64, u32)> {
        self.relational_marks.iter().find_map(|(key, state)| {
            if state.active
                && key.source.as_str() == "self"
                && key.kind == NEXT_INCORPOREAL_MELEE_MARK_KIND
            {
                u32::try_from(state.applied_order)
                    .ok()
                    .map(|die| (key.target.as_str().to_string(), state.applied_round, die))
            } else {
                None
            }
        })
    }

    pub fn set_next_incorporeal_melee(&mut self, value: Option<(&str, u64, u32)>) {
        self.relational_marks.retain(|key, _| {
            !(key.source.as_str() == "self" && key.kind == NEXT_INCORPOREAL_MELEE_MARK_KIND)
        });
        if let Some((target, seconds, die)) = value {
            let key = RelationalMarkKey::new(
                self_actor(),
                NEXT_INCORPOREAL_MELEE_MARK_KIND,
                ActorId::new(target),
            );
            self.relational_marks.insert(
                key,
                RelationalMarkState {
                    mechanism_id: MechanismId::new("spirit:next_incorporeal_melee"),
                    applied_round: seconds,
                    applied_order: u64::from(die),
                    expires_round: None,
                    bypass_dr: false,
                    channel_deltas: Vec::new(),
                    active: true,
                },
            );
        }
    }

    pub fn take_next_incorporeal_melee(&mut self) -> Option<(String, u64, u32)> {
        let val = self.next_incorporeal_melee();
        if val.is_some() {
            self.set_next_incorporeal_melee(None);
        }
        val
    }

    // ── Table 7: Turn-stamps, round gates, cooldowns, lockouts, & timed augments ──

    pub fn hexblade_curse_turn(&self) -> Option<u64> {
        get_self_turn_stamp(self, HEXBLADE_CURSE_TURN_KIND)
    }

    pub fn set_hexblade_curse_turn(&mut self, turn: Option<u64>) {
        set_self_turn_stamp(
            self,
            HEXBLADE_CURSE_TURN_KIND,
            "Hexblade's Curse once-per-turn stamp",
            turn,
        );
    }

    pub fn countersong_retry_until(&self, casting: &str, listener: &str) -> Option<u64> {
        let key = LockoutKey::per_target(
            ActorId::new(casting),
            BARD_COUNTERSONG_RETRY_KIND,
            ActorId::new(listener),
        );
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn set_countersong_retry(&mut self, casting: &str, listener: &str, until: u64) {
        let key = LockoutKey::per_target(
            ActorId::new(casting),
            BARD_COUNTERSONG_RETRY_KIND,
            ActorId::new(listener),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds: until,
                reason: "Bard Countersong per-round retry stamp".to_string(),
            },
        );
    }

    pub fn native_attack_roll_turn(&self) -> Option<u64> {
        get_self_turn_stamp(self, NATIVE_ATTACK_ROLL_TURN_KIND)
    }

    pub fn set_native_attack_roll_turn(&mut self, turn: Option<u64>) {
        set_self_turn_stamp(
            self,
            NATIVE_ATTACK_ROLL_TURN_KIND,
            "Native attack roll own-turn stamp",
            turn,
        );
    }

    pub fn mounted_combat_used_turn(&self) -> Option<u64> {
        get_self_turn_stamp(self, MOUNTED_COMBAT_USED_TURN_KIND)
    }

    pub fn set_mounted_combat_used_turn(&mut self, turn: Option<u64>) {
        set_self_turn_stamp(
            self,
            MOUNTED_COMBAT_USED_TURN_KIND,
            "Mounted Combat once-per-round reaction stamp",
            turn,
        );
    }

    pub fn ordinary_movement_turn(&self) -> Option<u64> {
        get_self_turn_stamp(self, ORDINARY_MOVEMENT_TURN_KIND)
    }

    pub fn set_ordinary_movement_turn(&mut self, turn: Option<u64>) {
        set_self_turn_stamp(
            self,
            ORDINARY_MOVEMENT_TURN_KIND,
            "Ordinary movement own-turn stamp",
            turn,
        );
    }

    pub fn has_knight_foe_turn(&self, foe: &str, turn_id: &str) -> bool {
        let key = LockoutKey::per_target(
            ActorId::new(foe),
            KNIGHT_FOE_TURN_HISTORY_KIND,
            ActorId::new(turn_id),
        );
        self.cooldown_lockouts.contains_key(&key)
    }

    pub fn insert_knight_foe_turn(&mut self, foe: &str, turn_id: &str) {
        let key = LockoutKey::per_target(
            ActorId::new(foe),
            KNIGHT_FOE_TURN_HISTORY_KIND,
            ActorId::new(turn_id),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds: u64::MAX,
                reason: "Knight opponent turn history".to_string(),
            },
        );
    }

    pub fn knight_foe_turn_history(&self) -> BTreeSet<(String, String)> {
        self.cooldown_lockouts
            .keys()
            .filter_map(|key| {
                if key.kind == KNIGHT_FOE_TURN_HISTORY_KIND {
                    key.target
                        .as_ref()
                        .map(|t| (key.source.as_str().to_string(), t.as_str().to_string()))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn samurai_kiai_turn(&self) -> Option<u64> {
        get_self_turn_stamp(self, SAMURAI_KIAI_TURN_KIND)
    }

    pub fn set_samurai_kiai_turn(&mut self, turn: Option<u64>) {
        set_self_turn_stamp(
            self,
            SAMURAI_KIAI_TURN_KIND,
            "Samurai Kiai Smite once-per-turn stamp",
            turn,
        );
    }

    pub fn has_samurai_native_draw_event(&self, event: &str) -> bool {
        let key = LockoutKey::per_target(
            self_actor(),
            SAMURAI_NATIVE_DRAW_EVENT_KIND,
            ActorId::new(event),
        );
        self.cooldown_lockouts.contains_key(&key)
    }

    pub fn insert_samurai_native_draw_event(&mut self, event: &str) {
        let key = LockoutKey::per_target(
            self_actor(),
            SAMURAI_NATIVE_DRAW_EVENT_KIND,
            ActorId::new(event),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds: u64::MAX,
                reason: "Samurai native draw event".to_string(),
            },
        );
    }

    pub fn power_attack_round(&self) -> Option<PowerAttackRound> {
        let key = LockoutKey::self_only(self_actor(), POWER_ATTACK_ROUND_KIND);
        self.cooldown_lockouts.get(&key).and_then(|l| {
            u32::try_from(l.expires_seconds)
                .ok()
                .map(|penalty| PowerAttackRound {
                    own_turn: l.started_seconds,
                    penalty,
                    source: l.reason.clone(),
                })
        })
    }

    pub fn set_power_attack_round(&mut self, round: Option<PowerAttackRound>) {
        let key = LockoutKey::self_only(self_actor(), POWER_ATTACK_ROUND_KIND);
        if let Some(pa) = round {
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: pa.own_turn,
                    expires_seconds: u64::from(pa.penalty),
                    reason: pa.source,
                },
            );
        } else {
            self.cooldown_lockouts.remove(&key);
        }
    }

    pub fn take_power_attack_round(&mut self) -> Option<PowerAttackRound> {
        let val = self.power_attack_round();
        if val.is_some() {
            self.set_power_attack_round(None);
        }
        val
    }

    pub fn air_effect(&self, target: &str) -> Option<AirEffect> {
        let key =
            LockoutKey::per_target(self_actor(), DIVINE_AIR_EFFECT_KIND, ActorId::new(target));
        self.cooldown_lockouts.get(&key).and_then(|l| {
            let rounds = u32::try_from(l.expires_seconds).ok()?;
            let effective_hit_dice = if l.started_seconds == 0 {
                None
            } else {
                Some(u32::try_from(l.started_seconds - 1).ok()?)
            };
            Some(AirEffect {
                outcome: l.reason.clone(),
                rounds,
                effective_hit_dice,
            })
        })
    }

    pub fn air_effects(&self) -> BTreeMap<String, AirEffect> {
        self.cooldown_lockouts
            .iter()
            .filter_map(|(key, l)| {
                if key.source.as_str() == "self" && key.kind == DIVINE_AIR_EFFECT_KIND {
                    let target = key.target.as_ref()?.as_str().to_string();
                    let rounds = u32::try_from(l.expires_seconds).ok()?;
                    let effective_hit_dice = if l.started_seconds == 0 {
                        None
                    } else {
                        Some(u32::try_from(l.started_seconds - 1).ok()?)
                    };
                    Some((
                        target,
                        AirEffect {
                            outcome: l.reason.clone(),
                            rounds,
                            effective_hit_dice,
                        },
                    ))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn set_air_effect(&mut self, target: &str, effect: AirEffect) {
        let key =
            LockoutKey::per_target(self_actor(), DIVINE_AIR_EFFECT_KIND, ActorId::new(target));
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: effect.effective_hit_dice.map_or(0, |hd| u64::from(hd) + 1),
                expires_seconds: u64::from(effect.rounds),
                reason: effect.outcome,
            },
        );
    }

    pub fn remove_air_effect(&mut self, target: &str) -> Option<AirEffect> {
        let existing = self.air_effect(target);
        if existing.is_some() {
            let key =
                LockoutKey::per_target(self_actor(), DIVINE_AIR_EFFECT_KIND, ActorId::new(target));
            self.cooldown_lockouts.remove(&key);
        }
        existing
    }

    pub fn advance_air_effects(&mut self, rounds: u32) {
        self.cooldown_lockouts.retain(|key, l| {
            if key.source.as_str() == "self" && key.kind == DIVINE_AIR_EFFECT_KIND {
                l.expires_seconds = l.expires_seconds.saturating_sub(u64::from(rounds));
                l.expires_seconds > 0
            } else {
                true
            }
        });
    }

    pub fn stunning_fist_used_turn(&self) -> Option<u64> {
        get_self_turn_stamp(self, STUNNING_FIST_USED_TURN_KIND)
    }

    pub fn set_stunning_fist_used_turn(&mut self, turn: Option<u64>) {
        set_self_turn_stamp(
            self,
            STUNNING_FIST_USED_TURN_KIND,
            "Monk Stunning Fist once-per-round stamp",
            turn,
        );
    }

    pub fn dimension_door_actions_until(&self) -> Option<u64> {
        get_self_window_until(self, DIMENSION_DOOR_ACTIONS_UNTIL_KIND)
    }

    pub fn set_dimension_door_actions_until(&mut self, until: Option<u64>) {
        set_self_window_until(
            self,
            DIMENSION_DOOR_ACTIONS_UNTIL_KIND,
            "Monk Dimension Door post-teleport action lockout",
            until,
        );
    }

    pub fn dimension_door_action_turn(&self) -> Option<u64> {
        get_self_turn_stamp(self, DIMENSION_DOOR_ACTION_TURN_KIND)
    }

    pub fn set_dimension_door_action_turn(&mut self, turn: Option<u64>) {
        set_self_turn_stamp(
            self,
            DIMENSION_DOOR_ACTION_TURN_KIND,
            "Monk Dimension Door own-turn action lockout",
            turn,
        );
    }

    pub fn quivering_palm_until(&self, target: &str) -> Option<u64> {
        let key = LockoutKey::per_target(
            self_actor(),
            QUIVERING_PALM_EXPIRATION_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn quivering_palms(&self) -> BTreeMap<String, u64> {
        self.cooldown_lockouts
            .iter()
            .filter_map(|(key, l)| {
                if key.source.as_str() == "self" && key.kind == QUIVERING_PALM_EXPIRATION_KIND {
                    key.target
                        .as_ref()
                        .map(|t| (t.as_str().to_string(), l.expires_seconds))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn set_quivering_palm(&mut self, target: &str, expires_seconds: u64) {
        let key = LockoutKey::per_target(
            self_actor(),
            QUIVERING_PALM_EXPIRATION_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds,
                reason: "Monk Quivering Palm pending vibration expiration".to_string(),
            },
        );
    }

    pub fn remove_quivering_palm(&mut self, target: &str) -> Option<u64> {
        let key = LockoutKey::per_target(
            self_actor(),
            QUIVERING_PALM_EXPIRATION_KIND,
            ActorId::new(target),
        );
        self.cooldown_lockouts
            .remove(&key)
            .map(|l| l.expires_seconds)
    }

    pub fn retain_quivering_palms(&mut self, mut predicate: impl FnMut(&str, u64) -> bool) {
        self.cooldown_lockouts.retain(|key, l| {
            if key.source.as_str() == "self" && key.kind == QUIVERING_PALM_EXPIRATION_KIND {
                key.target
                    .as_ref()
                    .is_some_and(|t| predicate(t.as_str(), l.expires_seconds))
            } else {
                true
            }
        });
    }

    pub fn ascetic_mage_empowerment(&self) -> Option<AsceticMageEmpowerment> {
        self.cooldown_lockouts.iter().find_map(|(key, l)| {
            if key.source.as_str() == "self" && key.kind == ASCETIC_MAGE_EMPOWERMENT_KIND {
                let bonus = key.target.as_ref()?.as_str().parse::<u32>().ok()?;
                Some(AsceticMageEmpowerment {
                    bonus,
                    expires: l.expires_seconds,
                    ends_at_turn: l.started_seconds,
                })
            } else {
                None
            }
        })
    }

    pub fn set_ascetic_mage_empowerment(&mut self, value: Option<AsceticMageEmpowerment>) {
        self.cooldown_lockouts.retain(|key, _| {
            !(key.source.as_str() == "self" && key.kind == ASCETIC_MAGE_EMPOWERMENT_KIND)
        });
        if let Some(emp) = value {
            let key = LockoutKey::per_target(
                self_actor(),
                ASCETIC_MAGE_EMPOWERMENT_KIND,
                ActorId::new(emp.bonus.to_string()),
            );
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: emp.ends_at_turn,
                    expires_seconds: emp.expires,
                    reason: "Ascetic Mage empowerment".to_string(),
                },
            );
        }
    }

    pub fn lurk_ghost_touch(&self) -> Option<LurkGhostTouch> {
        get_lurk_timed_flag(self, LURK_GHOST_TOUCH_KIND).map(|(activated_turn, expires, source)| {
            LurkGhostTouch {
                activated_turn,
                expires,
                source,
            }
        })
    }

    pub fn set_lurk_ghost_touch(&mut self, value: Option<LurkGhostTouch>) {
        set_lurk_timed_flag(
            self,
            LURK_GHOST_TOUCH_KIND,
            value.map(|v| (v.activated_turn, v.expires, v.source)),
        );
    }

    pub fn take_lurk_ghost_touch(&mut self) -> Option<LurkGhostTouch> {
        let val = self.lurk_ghost_touch();
        if val.is_some() {
            self.set_lurk_ghost_touch(None);
        }
        val
    }

    pub fn lurk_ignore_concealment(&self) -> Option<LurkIgnoreConcealment> {
        get_lurk_timed_flag(self, LURK_IGNORE_CONCEALMENT_KIND).map(
            |(activated_turn, expires, source)| LurkIgnoreConcealment {
                activated_turn,
                expires,
                source,
            },
        )
    }

    pub fn set_lurk_ignore_concealment(&mut self, value: Option<LurkIgnoreConcealment>) {
        set_lurk_timed_flag(
            self,
            LURK_IGNORE_CONCEALMENT_KIND,
            value.map(|v| (v.activated_turn, v.expires, v.source)),
        );
    }

    pub fn take_lurk_ignore_concealment(&mut self) -> Option<LurkIgnoreConcealment> {
        let val = self.lurk_ignore_concealment();
        if val.is_some() {
            self.set_lurk_ignore_concealment(None);
        }
        val
    }

    pub fn lurk_deceptive_strike(&self) -> Option<LurkDeceptiveStrike> {
        get_lurk_timed_flag(self, LURK_DECEPTIVE_STRIKE_KIND).map(
            |(activated_turn, expires, source)| LurkDeceptiveStrike {
                activated_turn,
                expires,
                source,
            },
        )
    }

    pub fn set_lurk_deceptive_strike(&mut self, value: Option<LurkDeceptiveStrike>) {
        set_lurk_timed_flag(
            self,
            LURK_DECEPTIVE_STRIKE_KIND,
            value.map(|v| (v.activated_turn, v.expires, v.source)),
        );
    }

    pub fn take_lurk_deceptive_strike(&mut self) -> Option<LurkDeceptiveStrike> {
        let val = self.lurk_deceptive_strike();
        if val.is_some() {
            self.set_lurk_deceptive_strike(None);
        }
        val
    }

    pub fn lurk_sneak_undead(&self) -> Option<LurkSneakUndead> {
        get_lurk_timed_flag(self, LURK_SNEAK_UNDEAD_KIND).map(
            |(activated_turn, expires, source)| LurkSneakUndead {
                activated_turn,
                expires,
                source,
            },
        )
    }

    pub fn set_lurk_sneak_undead(&mut self, value: Option<LurkSneakUndead>) {
        set_lurk_timed_flag(
            self,
            LURK_SNEAK_UNDEAD_KIND,
            value.map(|v| (v.activated_turn, v.expires, v.source)),
        );
    }

    pub fn take_lurk_sneak_undead(&mut self) -> Option<LurkSneakUndead> {
        let val = self.lurk_sneak_undead();
        if val.is_some() {
            self.set_lurk_sneak_undead(None);
        }
        val
    }

    pub fn lurk_sneak_constructs(&self) -> Option<LurkSneakConstructs> {
        get_lurk_timed_flag(self, LURK_SNEAK_CONSTRUCTS_KIND).map(
            |(activated_turn, expires, source)| LurkSneakConstructs {
                activated_turn,
                expires,
                source,
            },
        )
    }

    pub fn set_lurk_sneak_constructs(&mut self, value: Option<LurkSneakConstructs>) {
        set_lurk_timed_flag(
            self,
            LURK_SNEAK_CONSTRUCTS_KIND,
            value.map(|v| (v.activated_turn, v.expires, v.source)),
        );
    }

    pub fn take_lurk_sneak_constructs(&mut self) -> Option<LurkSneakConstructs> {
        let val = self.lurk_sneak_constructs();
        if val.is_some() {
            self.set_lurk_sneak_constructs(None);
        }
        val
    }

    pub fn lurk_power_drain(&self) -> Option<LurkPowerDrain> {
        self.cooldown_lockouts.iter().find_map(|(key, l)| {
            if key.source.as_str() == "self" && key.kind == LURK_POWER_DRAIN_KIND {
                let greater = key.target.as_ref().is_some_and(|t| t.as_str() == "greater");
                Some(LurkPowerDrain {
                    activated_turn: l.started_seconds,
                    expires: l.expires_seconds,
                    greater,
                    source: l.reason.clone(),
                })
            } else {
                None
            }
        })
    }

    pub fn set_lurk_power_drain(&mut self, value: Option<LurkPowerDrain>) {
        self.cooldown_lockouts
            .retain(|key, _| !(key.source.as_str() == "self" && key.kind == LURK_POWER_DRAIN_KIND));
        if let Some(drain) = value {
            let tag = if drain.greater { "greater" } else { "standard" };
            let key =
                LockoutKey::per_target(self_actor(), LURK_POWER_DRAIN_KIND, ActorId::new(tag));
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: drain.activated_turn,
                    expires_seconds: drain.expires,
                    reason: drain.source,
                },
            );
        }
    }

    pub fn take_lurk_power_drain(&mut self) -> Option<LurkPowerDrain> {
        let val = self.lurk_power_drain();
        if val.is_some() {
            self.set_lurk_power_drain(None);
        }
        val
    }

    pub fn synaptic_blocks(&self) -> Vec<SynapticBlock> {
        let mut indexed: Vec<(usize, SynapticBlock)> = self
            .cooldown_lockouts
            .iter()
            .filter_map(|(key, l)| {
                let ends_on_turn = if key.kind == SYNAPTIC_BLOCK_TURN_KIND {
                    Some(l.started_seconds)
                } else if key.kind == SYNAPTIC_BLOCK_SEC_KIND {
                    None
                } else {
                    return None;
                };
                let idx = key
                    .source
                    .as_str()
                    .strip_prefix("self#")
                    .and_then(|s| s.parse::<usize>().ok())
                    .unwrap_or(0);
                let target = key.target.as_ref()?.as_str().to_string();
                Some((
                    idx,
                    SynapticBlock {
                        target,
                        expires: l.expires_seconds,
                        ends_on_turn,
                        source: l.reason.clone(),
                    },
                ))
            })
            .collect();
        indexed.sort_by_key(|(idx, _)| *idx);
        indexed.into_iter().map(|(_, block)| block).collect()
    }

    pub fn set_synaptic_blocks(&mut self, blocks: Vec<SynapticBlock>) {
        self.cooldown_lockouts.retain(|key, _| {
            key.kind != SYNAPTIC_BLOCK_TURN_KIND && key.kind != SYNAPTIC_BLOCK_SEC_KIND
        });
        for (idx, block) in blocks.into_iter().enumerate() {
            let kind = if block.ends_on_turn.is_some() {
                SYNAPTIC_BLOCK_TURN_KIND
            } else {
                SYNAPTIC_BLOCK_SEC_KIND
            };
            let key = LockoutKey::per_target(
                ActorId::new(format!("self#{idx:08}")),
                kind,
                ActorId::new(block.target),
            );
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: block.ends_on_turn.unwrap_or(0),
                    expires_seconds: block.expires,
                    reason: block.source,
                },
            );
        }
    }

    pub fn push_synaptic_block(&mut self, block: SynapticBlock) {
        let mut all = self.synaptic_blocks();
        all.push(block);
        self.set_synaptic_blocks(all);
    }

    pub fn repose_declaration(&self) -> Option<ReposeDeclaration> {
        let key = LockoutKey::self_only(self_actor(), REPOSE_DECLARATION_KIND);
        self.cooldown_lockouts.get(&key).map(|l| ReposeDeclaration {
            seconds: l.started_seconds,
            turn: l.expires_seconds,
            source: l.reason.clone(),
        })
    }

    pub fn set_repose_declaration(&mut self, value: Option<ReposeDeclaration>) {
        let key = LockoutKey::self_only(self_actor(), REPOSE_DECLARATION_KIND);
        if let Some(decl) = value {
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: decl.seconds,
                    expires_seconds: decl.turn,
                    reason: decl.source,
                },
            );
        } else {
            self.cooldown_lockouts.remove(&key);
        }
    }

    pub fn take_repose_declaration(&mut self) -> Option<ReposeDeclaration> {
        let val = self.repose_declaration();
        if val.is_some() {
            self.set_repose_declaration(None);
        }
        val
    }

    pub fn fate_mantle_melee(&self) -> Option<FateMeleeDeclaration> {
        self.cooldown_lockouts.iter().find_map(|(key, l)| {
            if key.kind == FATE_MANTLE_MELEE_KIND {
                let target = key.target.as_ref()?.as_str().to_string();
                Some(FateMeleeDeclaration {
                    target,
                    class_id: key.source.as_str().to_string(),
                    seconds: l.started_seconds,
                    source: l.reason.clone(),
                })
            } else {
                None
            }
        })
    }

    pub fn set_fate_mantle_melee(&mut self, value: Option<FateMeleeDeclaration>) {
        self.cooldown_lockouts
            .retain(|key, _| key.kind != FATE_MANTLE_MELEE_KIND);
        if let Some(decl) = value {
            let key = LockoutKey::per_target(
                ActorId::new(decl.class_id),
                FATE_MANTLE_MELEE_KIND,
                ActorId::new(decl.target),
            );
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: decl.seconds,
                    expires_seconds: u64::MAX,
                    reason: decl.source,
                },
            );
        }
    }

    pub fn take_fate_mantle_melee(&mut self) -> Option<FateMeleeDeclaration> {
        let val = self.fate_mantle_melee();
        if val.is_some() {
            self.set_fate_mantle_melee(None);
        }
        val
    }

    pub fn fate_mantle_concentration(&self) -> Option<FateConcentrationDeclaration> {
        self.cooldown_lockouts.iter().find_map(|(key, l)| {
            if key.kind == FATE_MANTLE_CONCENTRATION_KIND {
                Some(FateConcentrationDeclaration {
                    class_id: key.source.as_str().to_string(),
                    seconds: l.started_seconds,
                    source: l.reason.clone(),
                })
            } else {
                None
            }
        })
    }

    pub fn set_fate_mantle_concentration(&mut self, value: Option<FateConcentrationDeclaration>) {
        self.cooldown_lockouts
            .retain(|key, _| key.kind != FATE_MANTLE_CONCENTRATION_KIND);
        if let Some(decl) = value {
            let key =
                LockoutKey::self_only(ActorId::new(decl.class_id), FATE_MANTLE_CONCENTRATION_KIND);
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: decl.seconds,
                    expires_seconds: u64::MAX,
                    reason: decl.source,
                },
            );
        }
    }

    pub fn take_fate_mantle_concentration(&mut self) -> Option<FateConcentrationDeclaration> {
        let val = self.fate_mantle_concentration();
        if val.is_some() {
            self.set_fate_mantle_concentration(None);
        }
        val
    }

    pub fn spell_defense_time(&self, source_key: &str, defense_key: &str) -> Option<u64> {
        let key = LockoutKey::per_target(
            ActorId::new(source_key),
            SPELL_DEFENSE_TIME_KIND,
            ActorId::new(defense_key),
        );
        self.cooldown_lockouts.get(&key).map(|l| l.expires_seconds)
    }

    pub fn spell_defense_times_for(&self, source_key: &str) -> BTreeMap<String, u64> {
        self.cooldown_lockouts
            .iter()
            .filter_map(|(key, l)| {
                if key.source.as_str() == source_key && key.kind == SPELL_DEFENSE_TIME_KIND {
                    key.target
                        .as_ref()
                        .map(|t| (t.as_str().to_string(), l.expires_seconds))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn set_spell_defense_time(&mut self, source_key: &str, defense_key: &str, seconds: u64) {
        let key = LockoutKey::per_target(
            ActorId::new(source_key),
            SPELL_DEFENSE_TIME_KIND,
            ActorId::new(defense_key),
        );
        self.cooldown_lockouts.insert(
            key,
            CooldownLockout {
                started_seconds: seconds,
                expires_seconds: seconds,
                reason: "Spell defense snapshot timestamp".to_string(),
            },
        );
    }

    pub fn encounter_cooldown_until(&self, key: &str) -> Option<u64> {
        let lk = LockoutKey::per_target(self_actor(), ENCOUNTER_COOLDOWN_KIND, ActorId::new(key));
        self.cooldown_lockouts.get(&lk).map(|l| l.expires_seconds)
    }

    pub fn set_encounter_cooldown(&mut self, key: &str, ready_seconds: u64) {
        let lk = LockoutKey::per_target(self_actor(), ENCOUNTER_COOLDOWN_KIND, ActorId::new(key));
        self.cooldown_lockouts.insert(
            lk,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds: ready_seconds,
                reason: "Encounter ability cooldown".to_string(),
            },
        );
    }

    pub fn encounter_last_used(&self, key: &str) -> Option<u64> {
        let lk = LockoutKey::per_target(self_actor(), ENCOUNTER_LAST_USED_KIND, ActorId::new(key));
        self.cooldown_lockouts.get(&lk).map(|l| l.started_seconds)
    }

    pub fn set_encounter_last_used(&mut self, key: &str, seconds: u64) {
        let lk = LockoutKey::per_target(self_actor(), ENCOUNTER_LAST_USED_KIND, ActorId::new(key));
        self.cooldown_lockouts.insert(
            lk,
            CooldownLockout {
                started_seconds: seconds,
                expires_seconds: u64::MAX,
                reason: "Encounter ability last-used timestamp".to_string(),
            },
        );
    }

    pub fn encounter_feint_until(&self, target: &str) -> Option<u64> {
        let lk = LockoutKey::per_target(self_actor(), ENCOUNTER_FEINT_KIND, ActorId::new(target));
        self.cooldown_lockouts.get(&lk).map(|l| l.expires_seconds)
    }

    pub fn encounter_feints(&self) -> BTreeMap<String, u64> {
        self.cooldown_lockouts
            .iter()
            .filter_map(|(key, l)| {
                if key.source.as_str() == "self" && key.kind == ENCOUNTER_FEINT_KIND {
                    key.target
                        .as_ref()
                        .map(|t| (t.as_str().to_string(), l.expires_seconds))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn set_encounter_feint(&mut self, target: &str, expires_seconds: u64) {
        let lk = LockoutKey::per_target(self_actor(), ENCOUNTER_FEINT_KIND, ActorId::new(target));
        self.cooldown_lockouts.insert(
            lk,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds,
                reason: "Feint flat-footed window".to_string(),
            },
        );
    }

    pub fn remove_encounter_feint(&mut self, target: &str) -> Option<u64> {
        let lk = LockoutKey::per_target(self_actor(), ENCOUNTER_FEINT_KIND, ActorId::new(target));
        self.cooldown_lockouts
            .remove(&lk)
            .map(|l| l.expires_seconds)
    }

    pub fn clear_encounter_feints(&mut self) {
        self.cooldown_lockouts
            .retain(|key, _| !(key.source.as_str() == "self" && key.kind == ENCOUNTER_FEINT_KIND));
    }

    pub fn retain_encounter_feints(&mut self, mut predicate: impl FnMut(&str, u64) -> bool) {
        self.cooldown_lockouts.retain(|key, l| {
            if key.source.as_str() == "self" && key.kind == ENCOUNTER_FEINT_KIND {
                key.target
                    .as_ref()
                    .is_some_and(|t| predicate(t.as_str(), l.expires_seconds))
            } else {
                true
            }
        });
    }

    pub fn encounter_fear_immunity_until(&self, key: &str) -> Option<u64> {
        let lk = LockoutKey::per_target(
            self_actor(),
            ENCOUNTER_FEAR_IMMUNITY_KIND,
            ActorId::new(key),
        );
        self.cooldown_lockouts.get(&lk).map(|l| l.expires_seconds)
    }

    pub fn encounter_fear_immunities(&self) -> BTreeMap<String, u64> {
        self.cooldown_lockouts
            .iter()
            .filter_map(|(key, l)| {
                if key.source.as_str() == "self" && key.kind == ENCOUNTER_FEAR_IMMUNITY_KIND {
                    key.target
                        .as_ref()
                        .map(|t| (t.as_str().to_string(), l.expires_seconds))
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn set_encounter_fear_immunity(&mut self, key: &str, expires_seconds: u64) {
        let lk = LockoutKey::per_target(
            self_actor(),
            ENCOUNTER_FEAR_IMMUNITY_KIND,
            ActorId::new(key),
        );
        self.cooldown_lockouts.insert(
            lk,
            CooldownLockout {
                started_seconds: self.clock.elapsed_seconds,
                expires_seconds,
                reason: "Fear 24-hour save immunity".to_string(),
            },
        );
    }

    pub fn prune_encounter_fear_immunities(&mut self, now: u64) {
        self.cooldown_lockouts.retain(|key, l| {
            !(key.source.as_str() == "self"
                && key.kind == ENCOUNTER_FEAR_IMMUNITY_KIND
                && l.expires_seconds <= now)
        });
    }

    pub fn exorcised_remaining(&self, victim: &str, possessor: &str) -> Option<u32> {
        let key = LockoutKey::per_target(
            ActorId::new(victim),
            RESOURCES_EXORCISED_KIND,
            ActorId::new(possessor),
        );
        self.cooldown_lockouts
            .get(&key)
            .and_then(|l| u32::try_from(l.expires_seconds).ok())
    }

    pub fn all_exorcised(&self) -> BTreeMap<String, BTreeMap<String, u32>> {
        let mut out: BTreeMap<String, BTreeMap<String, u32>> = BTreeMap::new();
        for (key, l) in &self.cooldown_lockouts {
            if key.kind == RESOURCES_EXORCISED_KIND {
                if let (Some(target), Ok(rem)) = (&key.target, u32::try_from(l.expires_seconds)) {
                    out.entry(key.source.as_str().to_string())
                        .or_default()
                        .insert(target.as_str().to_string(), rem);
                }
            }
        }
        out
    }

    pub fn set_exorcised_remaining(
        &mut self,
        victim: &str,
        possessor: &str,
        remaining_seconds: u32,
    ) {
        let key = LockoutKey::per_target(
            ActorId::new(victim),
            RESOURCES_EXORCISED_KIND,
            ActorId::new(possessor),
        );
        if remaining_seconds == 0 {
            self.cooldown_lockouts.remove(&key);
        } else {
            self.cooldown_lockouts.insert(
                key,
                CooldownLockout {
                    started_seconds: self.clock.elapsed_seconds,
                    expires_seconds: u64::from(remaining_seconds),
                    reason: "Exorcism possession protection".to_string(),
                },
            );
        }
    }

    pub fn advance_exorcised_seconds(&mut self, elapsed_seconds: u32) {
        self.cooldown_lockouts.retain(|key, l| {
            if key.kind == RESOURCES_EXORCISED_KIND {
                l.expires_seconds = l.expires_seconds.saturating_sub(u64::from(elapsed_seconds));
                l.expires_seconds > 0
            } else {
                true
            }
        });
    }

    // ── Table 8: Samurai lock, Druid prohibited gear, Wild Shape end source, Disease cure blocks ──

    pub fn samurai_advancement_lock(&self) -> Option<&str> {
        get_single_mask(self, &self_actor(), SAMURAI_ADVANCEMENT_LOCK_MASK_ID)
            .map(|m| m.source.as_str())
    }

    pub fn set_samurai_advancement_lock(&mut self, source: Option<&str>) {
        set_single_mask(
            self,
            self_actor(),
            SAMURAI_ADVANCEMENT_LOCK_MASK_ID,
            "samurai_advancement",
            self.clock.round,
            source,
        );
    }

    pub fn is_druid_prohibited_equipment_worn(&self) -> bool {
        get_single_mask(self, &self_actor(), DRUID_PROHIBITED_EQUIPMENT_WORN_MASK_ID).is_some()
    }

    pub fn set_druid_prohibited_equipment_worn(&mut self, worn: bool) {
        set_single_mask(
            self,
            self_actor(),
            DRUID_PROHIBITED_EQUIPMENT_WORN_MASK_ID,
            "druid_prohibited_equipment",
            self.clock.round,
            worn.then_some("Prohibited metal armor or shield worn"),
        );
    }

    pub fn wild_shape_end_source(&self) -> Option<&str> {
        get_single_mask(self, &self_actor(), WILD_SHAPE_END_SOURCE_MASK_ID)
            .map(|m| m.source.as_str())
    }

    pub fn set_wild_shape_end_source(&mut self, source: Option<&str>) {
        set_single_mask(
            self,
            self_actor(),
            WILD_SHAPE_END_SOURCE_MASK_ID,
            "wild_shape_forced_return",
            self.clock.round,
            source,
        );
    }

    pub fn disease_cure_blocks_for(&self, actor: &str) -> Vec<String> {
        let actor_id = ActorId::new(actor);
        let Some(st) = self.conditions.get(&actor_id) else {
            return Vec::new();
        };
        let mut entries: Vec<(&str, &str)> = st
            .suppression_masks
            .iter()
            .filter(|m| m.mask_id.starts_with(DISEASE_CURE_BLOCK_MASK_PREFIX))
            .map(|m| (m.mask_id.as_str(), m.source.as_str()))
            .collect();
        entries.sort_by_key(|(id, _)| *id);
        entries
            .into_iter()
            .map(|(_, src)| src.to_string())
            .collect()
    }

    pub fn set_disease_cure_blocks(&mut self, actor: &str, diseases: Vec<String>) {
        let actor_id = ActorId::new(actor);
        if let Some(entry) = self.conditions.get_mut(&actor_id) {
            entry
                .suppression_masks
                .retain(|m| !m.mask_id.starts_with(DISEASE_CURE_BLOCK_MASK_PREFIX));
        }
        if diseases.is_empty() {
            prune_empty_actor_condition_state(self, &actor_id);
            return;
        }
        let entry = self.conditions.entry(actor_id).or_default();
        for (idx, disease) in diseases.into_iter().enumerate() {
            entry.suppression_masks.push(ConditionSuppressionMask {
                mask_id: format!("{DISEASE_CURE_BLOCK_MASK_PREFIX}{idx:08}"),
                suppressed_conditions: BTreeSet::from([ConditionId::new("disease_cure")]),
                source: disease,
                applied_round: idx as u64,
                expires_round: None,
            });
        }
    }

    pub fn add_disease_cure_block(&mut self, actor: &str, disease: &str) {
        let mut current = self.disease_cure_blocks_for(actor);
        current.push(disease.to_string());
        self.set_disease_cure_blocks(actor, current);
    }

    pub fn clear_disease_cure_blocks(&mut self) {
        let actors: Vec<ActorId> = self.conditions.keys().cloned().collect();
        for actor in actors {
            if let Some(entry) = self.conditions.get_mut(&actor) {
                entry
                    .suppression_masks
                    .retain(|m| !m.mask_id.starts_with(DISEASE_CURE_BLOCK_MASK_PREFIX));
            }
            prune_empty_actor_condition_state(self, &actor);
        }
    }
}
