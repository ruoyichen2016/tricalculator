//! Canonical `EncounterLedger` Table 2/4/7/8 accessors for encounter-tracking state
//! migrated out of `ClassPlay` mirrors so `EncounterLedger` is the single source of truth.

use crate::encounter_ledger::{
    ConditionSuppressionMask, CooldownLockout, EncounterLedger, LockoutKey, PoolKey, PoolState,
    RelationalMarkKey, RelationalMarkState,
};
use crate::mechanisms::{ActorId, ConditionId, MechanismId, PoolId, PoolResetCadence};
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

/// Canonical Table 4 relational mark kind for pending Paladin Smite Evil declaration.
pub const SMITE_EVIL_MARK_KIND: &str = "paladin_smite_evil";

/// Canonical Table 7 lockout kind for Hexblade's Curse 24-hour save immunity.
pub const HEXBLADE_CURSE_LOCKOUT_KIND: &str = "hexblade_curse";
/// Canonical Table 7 window kind for Hexblade Aura of Unluck expiration (in encounter seconds).
pub const HEXBLADE_UNLUCK_WINDOW_KIND: &str = "hexblade:aura_of_unluck_until";
/// Canonical Table 7 lockout kind for Druid 24-hour prohibited armor/shield violation.
pub const DRUID_PROHIBITED_ARMOR_LOCKOUT_KIND: &str = "druid:prohibited_armor_lockout";
/// Canonical Table 7 turn-stamp kind for Dragon Shaman Vigor Aura once-per-turn healing.
pub const DRACONIC_VIGOR_TURN_KIND: &str = "draconic:vigor_last_turn";
/// Canonical Table 7 lockout kind for Bard Fascinate 24-hour save immunity.
pub const BARD_FASCINATE_LOCKOUT_KIND: &str = "bard:fascinate_immunity";
/// Canonical Table 7 lockout kind for Spirit Shaman 24-hour same-host/possessor Exorcism ban.
pub const EXORCISM_BAN_LOCKOUT_KIND: &str = "spirit:exorcism_ban";
/// Canonical Table 7 lockout kind for Frightful Presence 24-hour per-source save immunity.
pub const FRIGHTFUL_PRESENCE_LOCKOUT_KIND: &str = "fear:frightful_presence_save_immunity";
/// Canonical Table 7 timestamp kind for Spellthief swift-action gate (`next_swift` seconds).
pub const SPELLTHIEF_NEXT_SWIFT_KIND: &str = "spellthief:next_swift";

/// Canonical Table 8 suppression mask ID for Hexblade supernatural ability suppression.
pub const HEXBLADE_SUPERNATURAL_MASK_ID: &str = "arcane:suppress:hexblade_supernatural";
/// Canonical Table 8 suppression mask ID for Warlock supernatural ability suppression.
pub const WARLOCK_SUPERNATURAL_MASK_ID: &str = "arcane:suppress:warlock_supernatural";
/// Canonical Table 8 suppression mask ID for Favored Soul ability suppression.
pub const FAVORED_SOUL_SUPPRESSION_MASK_ID: &str = "divine:suppress:favored_soul";
/// Prefix for Table 8 Paladin Aura of Courage suppression masks.
pub const PALADIN_COURAGE_MASK_PREFIX: &str = "divine:suppress:paladin_courage:";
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

fn set_daily_spent(ledger: &mut EncounterLedger, pool_id: &str, spent: u32) {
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
        .or_insert_with(|| PoolState::new(spent, PoolResetCadence::Daily));
    entry.spent = spent;
    if entry.capacity < spent {
        entry.capacity = spent;
    }
}

fn get_daily_spent(ledger: &EncounterLedger, pool_id: &str) -> u32 {
    let key = PoolKey::new(self_actor(), PoolId::new(pool_id));
    ledger.pools.get(&key).map_or(0, |p| p.spent)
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
}
