//! Lossless `SAVE_SCHEMA = 2/3` upcaster hydrating retired `ClassPlay` encounter-tracking
//! mirror keys into canonical `CharacterDraft.encounter_ledger` Tables 2, 4, 7, and 8.

use crate::error::BuilderError;
use pcgen_core::encounter_ledger::EncounterLedger;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

fn take_field<T: DeserializeOwned>(
    obj: &mut Map<String, Value>,
    key: &str,
) -> Result<Option<T>, BuilderError> {
    match obj.remove(key) {
        Some(value) => Ok(Some(serde_json::from_value(value)?)),
        None => Ok(None),
    }
}

fn hydrate_top_level_pools_and_marks(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
) -> Result<bool, BuilderError> {
    let mut touched = false;
    if let Some(slots) = take_field::<BTreeMap<u32, u32>>(cp, "cleric_domain_slots_spent")? {
        for (level, spent) in slots {
            if spent > 0 && ledger.cleric_domain_slot_spent(level) == 0 {
                ledger.set_cleric_domain_slot_spent(level, spent);
                touched = true;
            }
        }
    }
    if let Some(spent) = take_field::<u32>(cp, "air_spent")? {
        if spent > 0 && ledger.air_domain_spent() == 0 {
            ledger.set_air_domain_spent(spent);
            touched = true;
        }
    }
    if let Some(Some(target)) = take_field::<Option<String>>(cp, "pending_smite_target")? {
        if ledger.pending_smite_target().is_none() {
            ledger.set_pending_smite_target(Some(&target));
            touched = true;
        }
    }
    Ok(touched)
}

fn hydrate_top_level_lockouts(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
) -> Result<bool, BuilderError> {
    let mut touched = false;
    if let Some(map) = take_field::<BTreeMap<String, u64>>(cp, "hexblade_curse_save_immunity")? {
        for (target, until) in map {
            if ledger.hexblade_curse_save_immunity_until(&target).is_none() {
                ledger.set_hexblade_curse_save_immunity(&target, until);
                touched = true;
            }
        }
    }
    if let Some(Some(until)) = take_field::<Option<u64>>(cp, "hexblade_unluck_until")? {
        if ledger.hexblade_unluck_until().is_none() {
            ledger.set_hexblade_unluck_until(Some(until));
            touched = true;
        }
    }
    if let Some(Some(until)) = take_field::<Option<u64>>(cp, "druid_equipment_lockout_until")? {
        if ledger.druid_equipment_lockout_until().is_none() {
            ledger.set_druid_equipment_lockout_until(Some(until));
            touched = true;
        }
    }
    if let Some(Some(turn)) = take_field::<Option<u64>>(cp, "draconic_vigor_last_turn")? {
        if ledger.draconic_vigor_last_turn().is_none() {
            ledger.set_draconic_vigor_last_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(map) = take_field::<BTreeMap<String, u64>>(cp, "fascinate_immunity")? {
        for (target, until) in map {
            if ledger.bard_fascinate_immunity_until(&target).is_none() {
                ledger.set_bard_fascinate_immunity(&target, until);
                touched = true;
            }
        }
    }
    if let Some(bans) =
        take_field::<BTreeMap<String, BTreeMap<String, u64>>>(cp, "spirit_possession_bans")?
    {
        for (host, possessors) in bans {
            for (possessor, until) in possessors {
                if ledger
                    .spirit_possession_ban_until(&host, &possessor)
                    .is_none()
                {
                    ledger.set_spirit_possession_ban(&host, &possessor, until);
                    touched = true;
                }
            }
        }
    }
    if let Some(immunities) = take_field::<BTreeMap<String, BTreeMap<String, u64>>>(
        cp,
        "frightful_presence_save_immunity",
    )? {
        for (origin, targets) in immunities {
            for (target, until) in targets {
                if ledger
                    .frightful_presence_immunity_until(&origin, &target)
                    .is_none()
                {
                    ledger.set_frightful_presence_immunity(&origin, &target, until);
                    touched = true;
                }
            }
        }
    }
    Ok(touched)
}

fn hydrate_top_level_suppressions(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
) -> Result<bool, BuilderError> {
    let mut touched = false;
    if let Some(true) = take_field::<bool>(cp, "hexblade_supernatural_suppressed")? {
        if !ledger.is_hexblade_supernatural_suppressed() {
            ledger.set_hexblade_supernatural_suppressed(true);
            touched = true;
        }
    }
    if let Some(Some(src)) = take_field::<Option<String>>(cp, "paladin_courage_suppression")? {
        if !ledger.paladin_courage_suppressions().contains(&src) {
            ledger.add_paladin_courage_suppression(&src);
            touched = true;
        }
    }
    if let Some(sources) = take_field::<BTreeSet<String>>(cp, "paladin_courage_suppressions")? {
        for src in sources {
            if !ledger.paladin_courage_suppressions().contains(&src) {
                ledger.add_paladin_courage_suppression(&src);
                touched = true;
            }
        }
    }
    if let Some(Some(src)) = take_field::<Option<String>>(cp, "favored_soul_suppression")? {
        if ledger.favored_soul_suppression().is_none() {
            ledger.set_favored_soul_suppression(Some(&src));
            touched = true;
        }
    }
    if let Some(Some((secs, src))) =
        take_field::<Option<(u64, String)>>(cp, "divine_mind_aura_suppression")?
    {
        if ledger.divine_mind_aura_suppression().is_none() {
            ledger.set_divine_mind_aura_suppression(Some((secs, &src)));
            touched = true;
        }
    }
    if let Some(map) =
        take_field::<BTreeMap<String, BTreeSet<String>>>(cp, "bard_suggestion_suppressions")?
    {
        for (key, sources) in map {
            for src in sources {
                if !ledger.bard_suggestion_suppressions(&key).contains(&src) {
                    ledger.add_bard_suggestion_suppression(&key, &src);
                    touched = true;
                }
            }
        }
    }
    if let Some(sources) = take_field::<BTreeSet<String>>(cp, "monk_ki_strike_suppressions")? {
        for src in sources {
            if !ledger.monk_ki_strike_suppressions().contains(&src) {
                ledger.add_monk_ki_strike_suppression(&src);
                touched = true;
            }
        }
    }
    if let Some(sources) = take_field::<BTreeSet<String>>(cp, "monk_diamond_body_suppressions")? {
        for src in sources {
            if !ledger.monk_diamond_body_suppressions().contains(&src) {
                ledger.add_monk_diamond_body_suppression(&src);
                touched = true;
            }
        }
    }
    Ok(touched)
}

fn hydrate_nested_resources_and_tactics(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
) -> Result<bool, BuilderError> {
    let mut touched = false;
    if let Some(res) = cp.get_mut("resources").and_then(Value::as_object_mut) {
        if let Some(spent) = take_field::<u32>(res, "instant_spent")? {
            if spent > 0 && ledger.instant_metamagic_spent() == 0 {
                ledger.set_instant_metamagic_spent(spent);
                touched = true;
            }
        }
        if let Some(map) = take_field::<BTreeMap<String, u32>>(res, "sudden_spent")? {
            for (feat, spent) in map {
                if spent > 0 && ledger.sudden_metamagic_spent(&feat) == 0 {
                    ledger.set_sudden_metamagic_spent(&feat, spent);
                    touched = true;
                }
            }
        }
        if let Some(secs) = take_field::<u32>(res, "wings_seconds")? {
            if secs > 0 && ledger.favored_soul_wings_seconds_spent() == 0 {
                ledger.set_favored_soul_wings_seconds_spent(secs);
                touched = true;
            }
        }
    }
    if let Some(tactics) = cp.get_mut("tactics").and_then(Value::as_object_mut) {
        if let Some(next_swift) = take_field::<u64>(tactics, "spellthief_next_swift")? {
            if next_swift > 0 && ledger.spellthief_next_swift() == 0 {
                ledger.set_spellthief_next_swift(next_swift);
                touched = true;
            }
        }
        if let Some(true) = take_field::<bool>(tactics, "warlock_supernatural_suppressed")? {
            if !ledger.is_warlock_supernatural_suppressed() {
                ledger.set_warlock_supernatural_suppressed(true);
                touched = true;
            }
        }
    }
    Ok(touched)
}

/// Losslessly strips any retired legacy `ClassPlay` mirror keys from a serialized
/// `CharacterDraft` JSON object and hydrates non-default values into
/// `character_json["encounter_ledger"]`.
///
/// Returns `Ok(true)` if any retired value was hydrated into `encounter_ledger`.
pub fn upcast_legacy_class_play_into_ledger(
    character_json: &mut Value,
) -> Result<bool, BuilderError> {
    let Some(char_obj) = character_json.as_object_mut() else {
        return Ok(false);
    };
    if !char_obj.get("class_play").is_some_and(Value::is_object) {
        return Ok(false);
    }

    let mut ledger: EncounterLedger = match char_obj.get("encounter_ledger") {
        Some(val) if !val.is_null() => serde_json::from_value(val.clone())?,
        _ => EncounterLedger::default(),
    };

    let mut hydrated = false;
    if let Some(cp) = char_obj
        .get_mut("class_play")
        .and_then(Value::as_object_mut)
    {
        hydrated |= hydrate_top_level_pools_and_marks(cp, &mut ledger)?;
        hydrated |= hydrate_top_level_lockouts(cp, &mut ledger)?;
        hydrated |= hydrate_top_level_suppressions(cp, &mut ledger)?;
        hydrated |= hydrate_nested_resources_and_tactics(cp, &mut ledger)?;
    }

    if hydrated {
        char_obj.insert(
            "encounter_ledger".to_string(),
            serde_json::to_value(&ledger)?,
        );
    }
    Ok(hydrated)
}
