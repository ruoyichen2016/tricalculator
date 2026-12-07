//! Lossless upcaster hydrating all 23 retired `ClassPlay` encounter-tracking
//! mirror keys into canonical `CharacterDraft.encounter_ledger` Tables 2, 4, 7, and 8.
//!
//! Enforces fail-closed validation of malformed retired keys and preserves
//! authoritative `EncounterLedger` precedence whenever a modern ledger already
//! holds an explicit value.

use crate::error::{MigrateError, MigrateResult};
use pcgen_core::encounter_ledger::EncounterLedger;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

fn take_retired_field<T: DeserializeOwned>(
    obj: &mut Map<String, Value>,
    key: &str,
    full_path: &str,
    retired_fields: &mut Vec<String>,
) -> MigrateResult<Option<T>> {
    match obj.remove(key) {
        Some(value) => {
            let parsed = serde_json::from_value(value).map_err(|source| {
                MigrateError::MalformedLegacyField {
                    path: full_path.to_string(),
                    source,
                }
            })?;
            retired_fields.push(full_path.to_string());
            Ok(Some(parsed))
        }
        None => Ok(None),
    }
}

fn hydrate_top_level_pools_and_marks(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
    retired_fields: &mut Vec<String>,
) -> MigrateResult<bool> {
    let mut touched = false;
    if let Some(slots) = take_retired_field::<BTreeMap<u32, u32>>(
        cp,
        "cleric_domain_slots_spent",
        "class_play.cleric_domain_slots_spent",
        retired_fields,
    )? {
        for (level, spent) in slots {
            if spent > 0 && ledger.cleric_domain_slot_spent(level) == 0 {
                ledger.set_cleric_domain_slot_spent(level, spent);
                touched = true;
            }
        }
    }
    if let Some(spent) =
        take_retired_field::<u32>(cp, "air_spent", "class_play.air_spent", retired_fields)?
    {
        if spent > 0 && ledger.air_domain_spent() == 0 {
            ledger.set_air_domain_spent(spent);
            touched = true;
        }
    }
    if let Some(Some(target)) = take_retired_field::<Option<String>>(
        cp,
        "pending_smite_target",
        "class_play.pending_smite_target",
        retired_fields,
    )? {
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
    retired_fields: &mut Vec<String>,
) -> MigrateResult<bool> {
    let mut touched = false;
    if let Some(map) = take_retired_field::<BTreeMap<String, u64>>(
        cp,
        "hexblade_curse_save_immunity",
        "class_play.hexblade_curse_save_immunity",
        retired_fields,
    )? {
        for (target, until) in map {
            if ledger.hexblade_curse_save_immunity_until(&target).is_none() {
                ledger.set_hexblade_curse_save_immunity(&target, until);
                touched = true;
            }
        }
    }
    if let Some(Some(until)) = take_retired_field::<Option<u64>>(
        cp,
        "hexblade_unluck_until",
        "class_play.hexblade_unluck_until",
        retired_fields,
    )? {
        if ledger.hexblade_unluck_until().is_none() {
            ledger.set_hexblade_unluck_until(Some(until));
            touched = true;
        }
    }
    if let Some(Some(until)) = take_retired_field::<Option<u64>>(
        cp,
        "druid_equipment_lockout_until",
        "class_play.druid_equipment_lockout_until",
        retired_fields,
    )? {
        if ledger.druid_equipment_lockout_until().is_none() {
            ledger.set_druid_equipment_lockout_until(Some(until));
            touched = true;
        }
    }
    if let Some(Some(turn)) = take_retired_field::<Option<u64>>(
        cp,
        "draconic_vigor_last_turn",
        "class_play.draconic_vigor_last_turn",
        retired_fields,
    )? {
        if ledger.draconic_vigor_last_turn().is_none() {
            ledger.set_draconic_vigor_last_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(map) = take_retired_field::<BTreeMap<String, u64>>(
        cp,
        "fascinate_immunity",
        "class_play.fascinate_immunity",
        retired_fields,
    )? {
        for (target, until) in map {
            if ledger.bard_fascinate_immunity_until(&target).is_none() {
                ledger.set_bard_fascinate_immunity(&target, until);
                touched = true;
            }
        }
    }
    if let Some(bans) = take_retired_field::<BTreeMap<String, BTreeMap<String, u64>>>(
        cp,
        "spirit_possession_bans",
        "class_play.spirit_possession_bans",
        retired_fields,
    )? {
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
    if let Some(immunities) = take_retired_field::<BTreeMap<String, BTreeMap<String, u64>>>(
        cp,
        "frightful_presence_save_immunity",
        "class_play.frightful_presence_save_immunity",
        retired_fields,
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
    retired_fields: &mut Vec<String>,
) -> MigrateResult<bool> {
    let mut touched = false;
    if let Some(true) = take_retired_field::<bool>(
        cp,
        "hexblade_supernatural_suppressed",
        "class_play.hexblade_supernatural_suppressed",
        retired_fields,
    )? {
        if !ledger.is_hexblade_supernatural_suppressed() {
            ledger.set_hexblade_supernatural_suppressed(true);
            touched = true;
        }
    }
    if let Some(Some(src)) = take_retired_field::<Option<String>>(
        cp,
        "paladin_courage_suppression",
        "class_play.paladin_courage_suppression",
        retired_fields,
    )? {
        if !ledger.paladin_courage_suppressions().contains(&src) {
            ledger.add_paladin_courage_suppression(&src);
            touched = true;
        }
    }
    if let Some(sources) = take_retired_field::<BTreeSet<String>>(
        cp,
        "paladin_courage_suppressions",
        "class_play.paladin_courage_suppressions",
        retired_fields,
    )? {
        for src in sources {
            if !ledger.paladin_courage_suppressions().contains(&src) {
                ledger.add_paladin_courage_suppression(&src);
                touched = true;
            }
        }
    }
    if let Some(Some(src)) = take_retired_field::<Option<String>>(
        cp,
        "favored_soul_suppression",
        "class_play.favored_soul_suppression",
        retired_fields,
    )? {
        if ledger.favored_soul_suppression().is_none() {
            ledger.set_favored_soul_suppression(Some(&src));
            touched = true;
        }
    }
    if let Some(Some((secs, src))) = take_retired_field::<Option<(u64, String)>>(
        cp,
        "divine_mind_aura_suppression",
        "class_play.divine_mind_aura_suppression",
        retired_fields,
    )? {
        if ledger.divine_mind_aura_suppression().is_none() {
            ledger.set_divine_mind_aura_suppression(Some((secs, &src)));
            touched = true;
        }
    }
    if let Some(map) = take_retired_field::<BTreeMap<String, BTreeSet<String>>>(
        cp,
        "bard_suggestion_suppressions",
        "class_play.bard_suggestion_suppressions",
        retired_fields,
    )? {
        for (key, sources) in map {
            for src in sources {
                if !ledger.bard_suggestion_suppressions(&key).contains(&src) {
                    ledger.add_bard_suggestion_suppression(&key, &src);
                    touched = true;
                }
            }
        }
    }
    if let Some(sources) = take_retired_field::<BTreeSet<String>>(
        cp,
        "monk_ki_strike_suppressions",
        "class_play.monk_ki_strike_suppressions",
        retired_fields,
    )? {
        for src in sources {
            if !ledger.monk_ki_strike_suppressions().contains(&src) {
                ledger.add_monk_ki_strike_suppression(&src);
                touched = true;
            }
        }
    }
    if let Some(sources) = take_retired_field::<BTreeSet<String>>(
        cp,
        "monk_diamond_body_suppressions",
        "class_play.monk_diamond_body_suppressions",
        retired_fields,
    )? {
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
    retired_fields: &mut Vec<String>,
) -> MigrateResult<bool> {
    let mut touched = false;
    if let Some(res) = cp.get_mut("resources").and_then(Value::as_object_mut) {
        if let Some(spent) = take_retired_field::<u32>(
            res,
            "instant_spent",
            "class_play.resources.instant_spent",
            retired_fields,
        )? {
            if spent > 0 && ledger.instant_metamagic_spent() == 0 {
                ledger.set_instant_metamagic_spent(spent);
                touched = true;
            }
        }
        if let Some(map) = take_retired_field::<BTreeMap<String, u32>>(
            res,
            "sudden_spent",
            "class_play.resources.sudden_spent",
            retired_fields,
        )? {
            for (feat, spent) in map {
                if spent > 0 && ledger.sudden_metamagic_spent(&feat) == 0 {
                    ledger.set_sudden_metamagic_spent(&feat, spent);
                    touched = true;
                }
            }
        }
        if let Some(secs) = take_retired_field::<u32>(
            res,
            "wings_seconds",
            "class_play.resources.wings_seconds",
            retired_fields,
        )? {
            if secs > 0 && ledger.favored_soul_wings_seconds_spent() == 0 {
                ledger.set_favored_soul_wings_seconds_spent(secs);
                touched = true;
            }
        }
    }
    if let Some(tactics) = cp.get_mut("tactics").and_then(Value::as_object_mut) {
        if let Some(next_swift) = take_retired_field::<u64>(
            tactics,
            "spellthief_next_swift",
            "class_play.tactics.spellthief_next_swift",
            retired_fields,
        )? {
            if next_swift > 0 && ledger.spellthief_next_swift() == 0 {
                ledger.set_spellthief_next_swift(next_swift);
                touched = true;
            }
        }
        if let Some(true) = take_retired_field::<bool>(
            tactics,
            "warlock_supernatural_suppressed",
            "class_play.tactics.warlock_supernatural_suppressed",
            retired_fields,
        )? {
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
/// Returns the list of retired field paths stripped/migrated from `class_play`.
pub fn upcast_legacy_class_play_into_ledger(
    character_json: &mut Value,
) -> MigrateResult<Vec<String>> {
    let Some(char_obj) = character_json.as_object_mut() else {
        return Ok(Vec::new());
    };
    if !char_obj.get("class_play").is_some_and(Value::is_object) {
        return Ok(Vec::new());
    }

    let mut ledger: EncounterLedger = match char_obj.get("encounter_ledger") {
        Some(val) if !val.is_null() => serde_json::from_value(val.clone())?,
        _ => EncounterLedger::default(),
    };

    let mut retired_fields = Vec::new();
    let mut hydrated = false;
    if let Some(cp) = char_obj
        .get_mut("class_play")
        .and_then(Value::as_object_mut)
    {
        hydrated |= hydrate_top_level_pools_and_marks(cp, &mut ledger, &mut retired_fields)?;
        hydrated |= hydrate_top_level_lockouts(cp, &mut ledger, &mut retired_fields)?;
        hydrated |= hydrate_top_level_suppressions(cp, &mut ledger, &mut retired_fields)?;
        hydrated |= hydrate_nested_resources_and_tactics(cp, &mut ledger, &mut retired_fields)?;
    }

    if hydrated {
        char_obj.insert(
            "encounter_ledger".to_string(),
            serde_json::to_value(&ledger)?,
        );
    }
    Ok(retired_fields)
}
