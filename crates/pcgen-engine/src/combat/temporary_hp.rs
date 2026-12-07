//! Source-tracked temporary hit point pools, spell-origin temporary grants,
//! expiration ordering, and timed combat-state cleanup.

use super::stench::refresh_stench;
use crate::{EngineError, EngineResult};
use pcgen_core::{class_play::*, combat::*};

fn checked_add_temporary(current: i64, delta: i64) -> EngineResult<i64> {
    current
        .checked_add(delta)
        .ok_or_else(|| EngineError::overflow("Temporary HP overflow"))
}

pub(crate) fn apply_temporary(
    s: &mut ClassPlay,
    target: &str,
    source: &str,
    n: i64,
    expires: u64,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let hp =
        s.scene.health.get_mut(target).ok_or_else(|| {
            EngineError::missing_evidence("Temporary HP recipient HP unavailable")
        })?;
    let entries = s
        .combat
        .combat_state
        .temporary
        .entry(target.into())
        .or_default();
    let old = entries.get(source).map_or(0, |e| e.remaining);
    if n > old {
        hp.temporary = checked_add_temporary(hp.temporary, n - old)?;
        entries.insert(
            source.into(),
            TemporaryHP {
                remaining: n,
                expires,
            },
        );
    }
    facts.push(format!(
        "{target}: {source} temporary HP {} (same-source amounts do not stack)",
        n.max(old)
    ));
    Ok(())
}

/// Keep the actual spell's proposed benefit distinct from the pool that wins
/// same-source overlap, so class riders can compare original spell values.
pub(crate) fn apply_spell_temporary(
    s: &mut ClassPlay,
    casting: &str,
    target: &str,
    source: &str,
    n: i64,
    expires: u64,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    if n < 0 {
        return Err(EngineError::invalid_input(
            "Spell temporary HP cannot be negative",
        ));
    }
    let prior_remaining = s
        .combat
        .combat_state
        .temporary
        .get(target)
        .and_then(|entries| entries.get(source))
        .map_or(0, |pool| pool.remaining);
    apply_temporary(s, target, source, n, expires, facts)?;
    let resulting = s
        .combat
        .combat_state
        .temporary
        .get(target)
        .and_then(|entries| entries.get(source));
    let record = SpellTemporaryGrant {
        pool: source.into(),
        amount: n,
        expires,
        seconds: s.scene.encounter.seconds,
        prior_remaining,
        resulting_remaining: resulting.map_or(0, |pool| pool.remaining),
        resulting_expires: resulting.map_or(expires, |pool| pool.expires),
    };
    s.combat
        .combat_state
        .spell_temporary_grants
        .entry(casting.into())
        .or_default()
        .insert(target.into(), record);
    Ok(())
}

pub(crate) fn consume_temporary(s: &mut ClassPlay, target: &str, mut n: i64) {
    if let Some(entries) = s.combat.combat_state.temporary.get_mut(target) {
        let mut keys: Vec<_> = entries
            .iter()
            .map(|(key, e)| (e.expires, key.clone()))
            .collect();
        keys.sort();
        for (_, key) in keys {
            let Some(e) = entries.get_mut(&key) else {
                continue;
            };
            let spent = n.min(e.remaining);
            e.remaining -= spent;
            n -= spent;
            if n == 0 {
                break;
            }
        }
    }
}

pub(crate) fn expire(s: &mut ClassPlay, facts: &mut Vec<String>) {
    crate::necromancy::expire_timed_negative_levels(s, facts);
    crate::spellthief_effect::return_expired_effects(s, facts);
    let now = s.scene.encounter.seconds;
    for (target, entries) in &mut s.combat.combat_state.temporary {
        entries.retain(|name, e| {
            if e.expires <= now {
                if let Some(h) = s.scene.health.get_mut(target) {
                    h.temporary = (h.temporary - e.remaining).max(0);
                }
                facts.push(format!("{target}: {name} temporary HP expired"));
                false
            } else {
                true
            }
        });
    }
    s.combat.combat_state.effects.retain(|_, e| e.expires > now);
    s.combat.combat_state.stench.retain(|_, e| e.expires > now);
    refresh_stench(s);
}
