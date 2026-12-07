//! Lossless upcaster hydrating all 65 retired `ClassPlay` encounter-tracking
//! mirror keys into canonical `CharacterDraft.encounter_ledger` Tables 2, 4, 7, and 8.
//!
//! Enforces fail-closed validation of malformed retired keys and preserves
//! authoritative `EncounterLedger` precedence whenever a modern ledger already
//! holds an explicit value.

use crate::error::{MigrateError, MigrateResult};
use pcgen_core::class_play::{
    AirEffect, AsceticMageEmpowerment, LurkDeceptiveStrike, LurkGhostTouch, LurkIgnoreConcealment,
    LurkPowerDrain, LurkSneakConstructs, LurkSneakUndead, PowerAttackRound, SynapticBlock,
};
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::fate_granted::{FateConcentrationDeclaration, FateMeleeDeclaration};
use pcgen_core::repose::ReposeDeclaration;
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
    if let Some(Some(bonus)) = take_retired_field::<Option<i32>>(
        cp,
        "samurai_kiai_bonus",
        "class_play.samurai_kiai_bonus",
        retired_fields,
    )? {
        if ledger.samurai_kiai_bonus().is_none() {
            ledger.set_samurai_kiai_bonus(Some(bonus));
            touched = true;
        }
    }
    if let Some(commands) = take_retired_field::<BTreeMap<String, u32>>(
        cp,
        "air_commands",
        "class_play.air_commands",
        retired_fields,
    )? {
        for (target, hit_dice) in commands {
            if !ledger.has_air_command(&target) {
                ledger.set_air_command(&target, hit_dice);
                touched = true;
            }
        }
    }
    if let Some(Some(target)) = take_retired_field::<Option<String>>(
        cp,
        "pending_quivering_palm",
        "class_play.pending_quivering_palm",
        retired_fields,
    )? {
        if ledger.pending_quivering_palm().is_none() {
            ledger.set_pending_quivering_palm(Some(&target));
            touched = true;
        }
    }
    if let Some(Some((target, seconds, die))) = take_retired_field::<Option<(String, u64, u32)>>(
        cp,
        "next_incorporeal_melee",
        "class_play.next_incorporeal_melee",
        retired_fields,
    )? {
        if ledger.next_incorporeal_melee().is_none() {
            ledger.set_next_incorporeal_melee(Some((&target, seconds, die)));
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

fn hydrate_turn_and_combat_lockouts(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
    retired_fields: &mut Vec<String>,
) -> MigrateResult<bool> {
    let mut touched = false;
    if let Some(Some(turn)) = take_retired_field::<Option<u64>>(
        cp,
        "hexblade_curse_turn",
        "class_play.hexblade_curse_turn",
        retired_fields,
    )? {
        if ledger.hexblade_curse_turn().is_none() {
            ledger.set_hexblade_curse_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(retries) = take_retired_field::<BTreeMap<String, BTreeMap<String, u64>>>(
        cp,
        "countersong_retries",
        "class_play.countersong_retries",
        retired_fields,
    )? {
        for (casting, listeners) in retries {
            for (listener, until) in listeners {
                if ledger
                    .countersong_retry_until(&casting, &listener)
                    .is_none()
                {
                    ledger.set_countersong_retry(&casting, &listener, until);
                    touched = true;
                }
            }
        }
    }
    if let Some(Some(turn)) = take_retired_field::<Option<u64>>(
        cp,
        "native_attack_roll_turn",
        "class_play.native_attack_roll_turn",
        retired_fields,
    )? {
        if ledger.native_attack_roll_turn().is_none() {
            ledger.set_native_attack_roll_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(Some(turn)) = take_retired_field::<Option<u64>>(
        cp,
        "mounted_combat_used_turn",
        "class_play.mounted_combat_used_turn",
        retired_fields,
    )? {
        if ledger.mounted_combat_used_turn().is_none() {
            ledger.set_mounted_combat_used_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(Some(turn)) = take_retired_field::<Option<u64>>(
        cp,
        "ordinary_movement_turn",
        "class_play.ordinary_movement_turn",
        retired_fields,
    )? {
        if ledger.ordinary_movement_turn().is_none() {
            ledger.set_ordinary_movement_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(history) = take_retired_field::<BTreeSet<(String, String)>>(
        cp,
        "knight_foe_turn_history",
        "class_play.knight_foe_turn_history",
        retired_fields,
    )? {
        for (foe, turn_id) in history {
            if !ledger.has_knight_foe_turn(&foe, &turn_id) {
                ledger.insert_knight_foe_turn(&foe, &turn_id);
                touched = true;
            }
        }
    }
    if let Some(Some(turn)) = take_retired_field::<Option<u64>>(
        cp,
        "samurai_kiai_turn",
        "class_play.samurai_kiai_turn",
        retired_fields,
    )? {
        if ledger.samurai_kiai_turn().is_none() {
            ledger.set_samurai_kiai_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(events) = take_retired_field::<BTreeSet<String>>(
        cp,
        "samurai_native_draw_events",
        "class_play.samurai_native_draw_events",
        retired_fields,
    )? {
        for event in events {
            if !ledger.has_samurai_native_draw_event(&event) {
                ledger.insert_samurai_native_draw_event(&event);
                touched = true;
            }
        }
    }
    if let Some(Some(round)) = take_retired_field::<Option<PowerAttackRound>>(
        cp,
        "power_attack_round",
        "class_play.power_attack_round",
        retired_fields,
    )? {
        if ledger.power_attack_round().is_none() {
            ledger.set_power_attack_round(Some(round));
            touched = true;
        }
    }
    Ok(touched)
}

fn hydrate_martial_and_spell_lockouts(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
    retired_fields: &mut Vec<String>,
) -> MigrateResult<bool> {
    let mut touched = false;
    if let Some(effects) = take_retired_field::<BTreeMap<String, AirEffect>>(
        cp,
        "air_effects",
        "class_play.air_effects",
        retired_fields,
    )? {
        for (target, effect) in effects {
            if ledger.air_effect(&target).is_none() {
                ledger.set_air_effect(&target, effect);
                touched = true;
            }
        }
    }
    if let Some(Some(turn)) = take_retired_field::<Option<u64>>(
        cp,
        "stunning_fist_used_turn",
        "class_play.stunning_fist_used_turn",
        retired_fields,
    )? {
        if ledger.stunning_fist_used_turn().is_none() {
            ledger.set_stunning_fist_used_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(Some(until)) = take_retired_field::<Option<u64>>(
        cp,
        "dimension_door_actions_until",
        "class_play.dimension_door_actions_until",
        retired_fields,
    )? {
        if ledger.dimension_door_actions_until().is_none() {
            ledger.set_dimension_door_actions_until(Some(until));
            touched = true;
        }
    }
    if let Some(Some(turn)) = take_retired_field::<Option<u64>>(
        cp,
        "dimension_door_action_turn",
        "class_play.dimension_door_action_turn",
        retired_fields,
    )? {
        if ledger.dimension_door_action_turn().is_none() {
            ledger.set_dimension_door_action_turn(Some(turn));
            touched = true;
        }
    }
    if let Some(palms) = take_retired_field::<BTreeMap<String, u64>>(
        cp,
        "quivering_palms",
        "class_play.quivering_palms",
        retired_fields,
    )? {
        for (target, expires) in palms {
            if ledger.quivering_palm_until(&target).is_none() {
                ledger.set_quivering_palm(&target, expires);
                touched = true;
            }
        }
    }
    if let Some(Some(emp)) = take_retired_field::<Option<AsceticMageEmpowerment>>(
        cp,
        "ascetic_mage_empowerment",
        "class_play.ascetic_mage_empowerment",
        retired_fields,
    )? {
        if ledger.ascetic_mage_empowerment().is_none() {
            ledger.set_ascetic_mage_empowerment(Some(emp));
            touched = true;
        }
    }
    if let Some(times) = take_retired_field::<BTreeMap<String, BTreeMap<String, u64>>>(
        cp,
        "spell_defense_times",
        "class_play.spell_defense_times",
        retired_fields,
    )? {
        for (source_key, defenses) in times {
            for (defense_key, seconds) in defenses {
                if ledger
                    .spell_defense_time(&source_key, &defense_key)
                    .is_none()
                {
                    ledger.set_spell_defense_time(&source_key, &defense_key, seconds);
                    touched = true;
                }
            }
        }
    }
    Ok(touched)
}

fn hydrate_psionic_lockouts(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
    retired_fields: &mut Vec<String>,
) -> MigrateResult<bool> {
    let mut touched = false;
    if let Some(Some(val)) = take_retired_field::<Option<LurkGhostTouch>>(
        cp,
        "lurk_ghost_touch",
        "class_play.lurk_ghost_touch",
        retired_fields,
    )? {
        if ledger.lurk_ghost_touch().is_none() {
            ledger.set_lurk_ghost_touch(Some(val));
            touched = true;
        }
    }
    if let Some(Some(val)) = take_retired_field::<Option<LurkIgnoreConcealment>>(
        cp,
        "lurk_ignore_concealment",
        "class_play.lurk_ignore_concealment",
        retired_fields,
    )? {
        if ledger.lurk_ignore_concealment().is_none() {
            ledger.set_lurk_ignore_concealment(Some(val));
            touched = true;
        }
    }
    if let Some(Some(val)) = take_retired_field::<Option<LurkDeceptiveStrike>>(
        cp,
        "lurk_deceptive_strike",
        "class_play.lurk_deceptive_strike",
        retired_fields,
    )? {
        if ledger.lurk_deceptive_strike().is_none() {
            ledger.set_lurk_deceptive_strike(Some(val));
            touched = true;
        }
    }
    if let Some(Some(val)) = take_retired_field::<Option<LurkSneakUndead>>(
        cp,
        "lurk_sneak_undead",
        "class_play.lurk_sneak_undead",
        retired_fields,
    )? {
        if ledger.lurk_sneak_undead().is_none() {
            ledger.set_lurk_sneak_undead(Some(val));
            touched = true;
        }
    }
    if let Some(Some(val)) = take_retired_field::<Option<LurkSneakConstructs>>(
        cp,
        "lurk_sneak_constructs",
        "class_play.lurk_sneak_constructs",
        retired_fields,
    )? {
        if ledger.lurk_sneak_constructs().is_none() {
            ledger.set_lurk_sneak_constructs(Some(val));
            touched = true;
        }
    }
    if let Some(Some(val)) = take_retired_field::<Option<LurkPowerDrain>>(
        cp,
        "lurk_power_drain",
        "class_play.lurk_power_drain",
        retired_fields,
    )? {
        if ledger.lurk_power_drain().is_none() {
            ledger.set_lurk_power_drain(Some(val));
            touched = true;
        }
    }
    if let Some(blocks) = take_retired_field::<Vec<SynapticBlock>>(
        cp,
        "synaptic_blocks",
        "class_play.synaptic_blocks",
        retired_fields,
    )? {
        if !blocks.is_empty() && ledger.synaptic_blocks().is_empty() {
            ledger.set_synaptic_blocks(blocks);
            touched = true;
        }
    }
    if let Some(Some(decl)) = take_retired_field::<Option<ReposeDeclaration>>(
        cp,
        "repose_declaration",
        "class_play.repose_declaration",
        retired_fields,
    )? {
        if ledger.repose_declaration().is_none() {
            ledger.set_repose_declaration(Some(decl));
            touched = true;
        }
    }
    if let Some(Some(decl)) = take_retired_field::<Option<FateMeleeDeclaration>>(
        cp,
        "fate_mantle_melee",
        "class_play.fate_mantle_melee",
        retired_fields,
    )? {
        if ledger.fate_mantle_melee().is_none() {
            ledger.set_fate_mantle_melee(Some(decl));
            touched = true;
        }
    }
    if let Some(Some(decl)) = take_retired_field::<Option<FateConcentrationDeclaration>>(
        cp,
        "fate_mantle_concentration",
        "class_play.fate_mantle_concentration",
        retired_fields,
    )? {
        if ledger.fate_mantle_concentration().is_none() {
            ledger.set_fate_mantle_concentration(Some(decl));
            touched = true;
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
    if let Some(Some(src)) = take_retired_field::<Option<String>>(
        cp,
        "samurai_advancement_lock",
        "class_play.samurai_advancement_lock",
        retired_fields,
    )? {
        if ledger.samurai_advancement_lock().is_none() {
            ledger.set_samurai_advancement_lock(Some(&src));
            touched = true;
        }
    }
    if let Some(true) = take_retired_field::<bool>(
        cp,
        "druid_prohibited_equipment_worn",
        "class_play.druid_prohibited_equipment_worn",
        retired_fields,
    )? {
        if !ledger.is_druid_prohibited_equipment_worn() {
            ledger.set_druid_prohibited_equipment_worn(true);
            touched = true;
        }
    }
    if let Some(Some(src)) = take_retired_field::<Option<String>>(
        cp,
        "wild_shape_end_source",
        "class_play.wild_shape_end_source",
        retired_fields,
    )? {
        if ledger.wild_shape_end_source().is_none() {
            ledger.set_wild_shape_end_source(Some(&src));
            touched = true;
        }
    }
    if let Some(blocks) = take_retired_field::<BTreeMap<String, Vec<String>>>(
        cp,
        "disease_cure_blocks",
        "class_play.disease_cure_blocks",
        retired_fields,
    )? {
        for (actor, diseases) in blocks {
            if !diseases.is_empty() && ledger.disease_cure_blocks_for(&actor).is_empty() {
                ledger.set_disease_cure_blocks(&actor, diseases);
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
        if let Some(map) = take_retired_field::<BTreeMap<String, u32>>(
            res,
            "prepared_spent",
            "class_play.resources.prepared_spent",
            retired_fields,
        )? {
            for (spell_key, spent) in map {
                if spent > 0 && ledger.prepared_spell_spent(&spell_key) == 0 {
                    ledger.set_prepared_spell_spent(&spell_key, spent);
                    touched = true;
                }
            }
        }
        if let Some(map) = take_retired_field::<BTreeMap<String, u32>>(
            res,
            "weekly",
            "class_play.resources.weekly",
            retired_fields,
        )? {
            for (resource_key, spent) in map {
                if spent > 0 && ledger.weekly_resource_spent(&resource_key) == 0 {
                    ledger.set_weekly_resource_spent(&resource_key, spent);
                    touched = true;
                }
            }
        }
        if let Some(map) = take_retired_field::<BTreeMap<String, BTreeMap<String, u32>>>(
            res,
            "exorcised",
            "class_play.resources.exorcised",
            retired_fields,
        )? {
            for (victim, possessors) in map {
                for (possessor, remaining) in possessors {
                    if remaining > 0 && ledger.exorcised_remaining(&victim, &possessor).is_none() {
                        ledger.set_exorcised_remaining(&victim, &possessor, remaining);
                        touched = true;
                    }
                }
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

fn hydrate_nested_encounter(
    cp: &mut Map<String, Value>,
    ledger: &mut EncounterLedger,
    retired_fields: &mut Vec<String>,
) -> MigrateResult<bool> {
    let mut touched = false;
    let Some(enc) = cp.get_mut("encounter").and_then(Value::as_object_mut) else {
        return Ok(false);
    };
    if let Some(map) = take_retired_field::<BTreeMap<String, u64>>(
        enc,
        "cooldowns",
        "class_play.encounter.cooldowns",
        retired_fields,
    )? {
        for (ability, ready_seconds) in map {
            if ledger.encounter_cooldown_until(&ability).is_none() {
                ledger.set_encounter_cooldown(&ability, ready_seconds);
                touched = true;
            }
        }
    }
    if let Some(map) = take_retired_field::<BTreeMap<String, u64>>(
        enc,
        "last_used",
        "class_play.encounter.last_used",
        retired_fields,
    )? {
        for (ability, seconds) in map {
            if ledger.encounter_last_used(&ability).is_none() {
                ledger.set_encounter_last_used(&ability, seconds);
                touched = true;
            }
        }
    }
    if let Some(true) = take_retired_field::<bool>(
        enc,
        "rage_used",
        "class_play.encounter.rage_used",
        retired_fields,
    )? {
        if !ledger.encounter_rage_used() {
            ledger.set_encounter_rage_used(true);
            touched = true;
        }
    }
    if let Some(map) = take_retired_field::<BTreeMap<String, u64>>(
        enc,
        "feints",
        "class_play.encounter.feints",
        retired_fields,
    )? {
        for (target, expires) in map {
            if ledger.encounter_feint_until(&target).is_none() {
                ledger.set_encounter_feint(&target, expires);
                touched = true;
            }
        }
    }
    if let Some(map) = take_retired_field::<BTreeMap<String, u64>>(
        enc,
        "fear_immunity",
        "class_play.encounter.fear_immunity",
        retired_fields,
    )? {
        for (source, expires) in map {
            if ledger.encounter_fear_immunity_until(&source).is_none() {
                ledger.set_encounter_fear_immunity(&source, expires);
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
        hydrated |= hydrate_turn_and_combat_lockouts(cp, &mut ledger, &mut retired_fields)?;
        hydrated |= hydrate_martial_and_spell_lockouts(cp, &mut ledger, &mut retired_fields)?;
        hydrated |= hydrate_psionic_lockouts(cp, &mut ledger, &mut retired_fields)?;
        hydrated |= hydrate_top_level_suppressions(cp, &mut ledger, &mut retired_fields)?;
        hydrated |= hydrate_nested_resources_and_tactics(cp, &mut ledger, &mut retired_fields)?;
        hydrated |= hydrate_nested_encounter(cp, &mut ledger, &mut retired_fields)?;
    }

    if hydrated {
        char_obj.insert(
            "encounter_ledger".to_string(),
            serde_json::to_value(&ledger)?,
        );
    }
    Ok(retired_fields)
}
