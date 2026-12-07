//! Deterministic Foundry VTT actor JSON exporter supporting D35E and PF1 systems.

use crate::helpers::{
    active_lens_badge, active_lens_id, canonical_skill_key, creature_body_display,
    deterministic_id, extract_class_levels, extract_display_abilities, extract_display_skills,
    extract_multi_modal_weapons, fcb_summary, foundry_size_code, is_globally_unavailable,
    is_pf1_contest, maneuver_summary, pf1_foundry_skill_key, ManeuverSummary,
};
use pcgen_engine_core::{CharacterSnapshot, SnapshotDomain};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Render a character snapshot as a deterministic Foundry VTT actor JSON document.
///
/// Emits Foundry VTT `pf1` actor JSON when `snapshot.active_rule_lens.horizon.contest`
/// uses `ContestLens::Pf1CmbCmd`, and preserves D35E actor JSON for 3.5e snapshots.
pub fn render_foundry_vtt(snapshot: &CharacterSnapshot) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&build_foundry_vtt_actor(snapshot))
}

/// Build the structured Foundry VTT actor JSON [`Value`] for a snapshot.
///
/// Respects domain-granular validity: any unavailable domain emits `null` for
/// its derived blocks and omits its items rather than fabricating zeros.
pub fn build_foundry_vtt_actor(snapshot: &CharacterSnapshot) -> Value {
    if is_pf1_contest(snapshot) {
        build_pf1_actor(snapshot)
    } else {
        build_d35e_actor(snapshot)
    }
}

fn build_d35e_actor(snapshot: &CharacterSnapshot) -> Value {
    let global_unavailable = is_globally_unavailable(snapshot);
    let core_ok = !global_unavailable && snapshot.is_domain_available(SnapshotDomain::CoreStats);
    let combat_ok = !global_unavailable && snapshot.is_domain_available(SnapshotDomain::Combat);
    let skills_ok = !global_unavailable && snapshot.is_domain_available(SnapshotDomain::Skills);
    let general_ok = !global_unavailable && snapshot.is_domain_available(SnapshotDomain::General);

    let abilities = if core_ok {
        build_abilities(snapshot)
    } else {
        Value::Null
    };
    let attributes = if combat_ok {
        build_d35e_attributes(snapshot)
    } else {
        Value::Null
    };
    let details = build_details(snapshot, core_ok, general_ok, false);
    let skills = if skills_ok {
        build_d35e_skills(snapshot)
    } else {
        Value::Null
    };
    let saves = if combat_ok {
        build_saves(snapshot)
    } else {
        Value::Null
    };
    let resources = if global_unavailable {
        Value::Null
    } else {
        build_resources(snapshot)
    };
    let items = if global_unavailable {
        Vec::new()
    } else {
        build_items(snapshot)
    };

    json!({
        "name": snapshot.name,
        "type": "character",
        "system": {
            "abilities": abilities,
            "attributes": attributes,
            "details": details,
            "skills": skills,
            "saves": saves,
            "resources": resources,
        },
        "items": items,
        "flags": build_gladius_flags(snapshot, "pcgen-output/foundry-vtt-d35e", "d35e", skills_ok, general_ok)
    })
}

fn build_pf1_actor(snapshot: &CharacterSnapshot) -> Value {
    let global_unavailable = is_globally_unavailable(snapshot);
    let core_ok = !global_unavailable && snapshot.is_domain_available(SnapshotDomain::CoreStats);
    let combat_ok = !global_unavailable && snapshot.is_domain_available(SnapshotDomain::Combat);
    let skills_ok = !global_unavailable && snapshot.is_domain_available(SnapshotDomain::Skills);
    let general_ok = !global_unavailable && snapshot.is_domain_available(SnapshotDomain::General);

    let abilities = if core_ok {
        build_abilities(snapshot)
    } else {
        Value::Null
    };
    let attributes = if combat_ok {
        build_pf1_attributes(snapshot)
    } else {
        Value::Null
    };
    let traits = build_pf1_traits(snapshot, core_ok, general_ok);
    let details = build_details(snapshot, core_ok, general_ok, true);
    let skills = if skills_ok {
        build_pf1_skills(snapshot)
    } else {
        Value::Null
    };
    let resources = if global_unavailable {
        Value::Null
    } else {
        build_resources(snapshot)
    };
    let items = if global_unavailable {
        Vec::new()
    } else {
        build_items(snapshot)
    };

    json!({
        "name": snapshot.name,
        "type": "character",
        "system": {
            "abilities": abilities,
            "attributes": attributes,
            "traits": traits,
            "details": details,
            "skills": skills,
            "resources": resources,
        },
        "items": items,
        "flags": build_gladius_flags(snapshot, "pcgen-output/foundry-vtt-pf1", "pf1", skills_ok, general_ok)
    })
}

fn build_gladius_flags(
    snapshot: &CharacterSnapshot,
    exporter: &str,
    system: &str,
    skills_ok: bool,
    general_ok: bool,
) -> Value {
    let provenance = if general_ok {
        json!(snapshot.provenance)
    } else {
        Value::Null
    };
    let skill_cut = if skills_ok {
        snapshot
            .projected_skills
            .as_ref()
            .map(|table| table.cut_id.as_str())
    } else {
        None
    };
    let fcb = if general_ok {
        fcb_summary(snapshot)
    } else {
        None
    };
    let creature_body = creature_body_display(snapshot).map(|body| {
        let mut body_val = json!({
            "speciesFamily": body.species_family,
            "branchAxis": body.branch_axis,
            "creatureType": body.creature_type,
            "subtypes": body.subtypes,
            "augmentedSubtypes": body.augmented_subtypes,
            "countsAs": body.counts_as,
            "nonabilities": body.nonabilities,
            "activeRacialTraits": body.active_racial_traits,
            "templates": body.templates_timeline,
            "hpAbilityOverride": body.hp_ability_override,
            "fortAbilityOverride": body.fort_ability_override,
        });
        if let Some(body_obj) = body_val.as_object_mut() {
            if let Some(prog) = &body.progression_summary {
                body_obj.insert("progression".to_string(), json!(prog));
            }
            if let Some(pref) = &body.progression_ref {
                body_obj.insert("progressionRef".to_string(), json!(pref));
            }
            if body.is_advanced_variant {
                body_obj.insert("isAdvancedVariant".to_string(), json!(true));
            }
        }
        body_val
    });
    json!({
        "gladius": {
            "schemaVersion": "1.0",
            "exporter": exporter,
            "system": system,
            "ruleLens": active_lens_id(snapshot),
            "ruleLensBadge": active_lens_badge(snapshot),
            "skillCut": skill_cut,
            "fcbSummary": fcb,
            "creatureBody": creature_body,
            "draftId": snapshot.draft_id,
            "validity": snapshot.validity(),
            "domain_validity": snapshot.domain_validity_map(),
            "provenance": provenance,
            "rule_gaps": snapshot.rule_gaps,
            "diagnostics": snapshot.diagnostics,
        }
    })
}

fn canonical_ability_key(stat: &str) -> String {
    match stat.trim().to_ascii_lowercase().as_str() {
        "str" | "strength" => "str".to_string(),
        "dex" | "dexterity" => "dex".to_string(),
        "con" | "constitution" => "con".to_string(),
        "int" | "intelligence" => "int".to_string(),
        "wis" | "wisdom" => "wis".to_string(),
        "cha" | "charisma" => "cha".to_string(),
        other => other.to_string(),
    }
}

fn build_abilities(snapshot: &CharacterSnapshot) -> Value {
    let mut ordered: BTreeMap<String, Value> = BTreeMap::new();
    for row in extract_display_abilities(snapshot) {
        let key = canonical_ability_key(&row.code);
        let entry = if row.is_nonability {
            json!({
                "value": Value::Null,
                "total": Value::Null,
                "mod": 0,
                "nonability": true,
                "display": "—",
            })
        } else {
            let score = row.score.unwrap_or(10);
            let modifier = row.modifier.unwrap_or(0);
            json!({
                "value": score,
                "total": score,
                "mod": modifier,
            })
        };
        ordered.insert(key, entry);
    }
    Value::Object(ordered.into_iter().collect())
}

fn build_d35e_attributes(snapshot: &CharacterSnapshot) -> Value {
    let mut speed_map = Map::new();
    for (mode, &feet) in &snapshot.movement {
        speed_map.insert(mode.clone(), json!({ "total": feet }));
    }
    json!({
        "hp": {
            "value": snapshot.hit_points,
            "max": snapshot.hit_points,
            "temp": 0,
        },
        "ac": {
            "normal": { "total": snapshot.armor_class },
            "touch": { "total": snapshot.touch_ac },
            "flatFooted": { "total": snapshot.flat_footed_ac },
            "armor": snapshot.armor_bonus,
            "shield": snapshot.shield_bonus,
        },
        "bab": { "total": snapshot.base_attack_bonus },
        "init": { "total": snapshot.initiative },
        "attack": {
            "melee": snapshot.melee_attack,
            "ranged": snapshot.ranged_attack,
            "grapple": snapshot.grapple_attack,
        },
        "speed": Value::Object(speed_map),
        "sr": { "total": snapshot.spell_resistance },
        "dr": snapshot.damage_reduction,
        "vision": snapshot.vision,
        "naturalAttacks": snapshot.natural_attacks,
    })
}

fn build_pf1_attributes(snapshot: &CharacterSnapshot) -> Value {
    let mut speed_map = Map::new();
    for (mode, &feet) in &snapshot.movement {
        let pf1_mode = if mode.eq_ignore_ascii_case("walk") {
            "land".to_string()
        } else {
            mode.to_ascii_lowercase()
        };
        speed_map.insert(pf1_mode, json!({ "base": feet, "total": feet }));
    }
    let (cmb, cmd, flat_footed_cmd) = match maneuver_summary(snapshot) {
        ManeuverSummary::Pf1CmbCmd {
            cmb,
            cmd,
            flat_footed_cmd,
        } => (cmb, cmd, flat_footed_cmd),
        ManeuverSummary::Dnd35Grapple { grapple } => (grapple, 10 + grapple, 10 + grapple),
    };
    json!({
        "hp": {
            "value": snapshot.hit_points,
            "max": snapshot.hit_points,
            "temp": 0,
        },
        "ac": {
            "normal": { "total": snapshot.armor_class },
            "touch": { "total": snapshot.touch_ac },
            "flatFooted": { "total": snapshot.flat_footed_ac },
            "armor": snapshot.armor_bonus,
            "shield": snapshot.shield_bonus,
        },
        "bab": { "total": snapshot.base_attack_bonus },
        "cmb": { "total": cmb },
        "cmd": {
            "total": cmd,
            "flatFootedTotal": flat_footed_cmd,
        },
        "init": { "total": snapshot.initiative },
        "attack": {
            "melee": snapshot.melee_attack,
            "ranged": snapshot.ranged_attack,
            "cmb": cmb,
        },
        "savingThrows": build_saves(snapshot),
        "speed": Value::Object(speed_map),
        "sr": { "total": snapshot.spell_resistance },
        "dr": snapshot.damage_reduction,
        "vision": snapshot.vision,
        "naturalAttacks": snapshot.natural_attacks,
    })
}

fn build_pf1_traits(snapshot: &CharacterSnapshot, core_ok: bool, general_ok: bool) -> Value {
    let size = core_ok.then(|| foundry_size_code(snapshot.size_rank));
    let languages = if general_ok {
        json!({ "value": snapshot.languages })
    } else {
        Value::Null
    };
    let mut map = Map::new();
    map.insert("size".to_string(), json!(size));
    map.insert("languages".to_string(), languages);
    if core_ok {
        if let Some(body) = creature_body_display(snapshot) {
            if !body.subtypes.is_empty() {
                map.insert("subtypes".to_string(), json!(body.subtypes));
            }
        }
    }
    Value::Object(map)
}

fn build_details(
    snapshot: &CharacterSnapshot,
    core_ok: bool,
    general_ok: bool,
    include_lens_details: bool,
) -> Value {
    let size = core_ok.then(|| foundry_size_code(snapshot.size_rank));
    let creature_type = if core_ok {
        json!(snapshot.creature_type)
    } else {
        Value::Null
    };
    let languages = if general_ok {
        json!(snapshot.languages)
    } else {
        Value::Null
    };
    let mut map = Map::new();
    map.insert("race".to_string(), json!(snapshot.race_id));
    map.insert(
        "level".to_string(),
        json!({ "value": snapshot.total_level }),
    );
    map.insert("size".to_string(), json!(size));
    map.insert("creatureType".to_string(), creature_type);
    map.insert("languages".to_string(), languages);
    if core_ok {
        if let Some(body) = creature_body_display(snapshot) {
            if let Some(family) = &body.species_family {
                map.insert("speciesFamily".to_string(), json!(family));
            }
            map.insert("branchAxis".to_string(), json!(body.branch_axis));
            if let Some(prog) = &body.progression_summary {
                map.insert("progression".to_string(), json!(prog));
            }
            if let Some(pref) = &body.progression_ref {
                map.insert("progressionRef".to_string(), json!(pref));
            }
            if body.is_advanced_variant {
                map.insert("isAdvancedVariant".to_string(), json!(true));
            }
            map.insert("subtypes".to_string(), json!(body.subtypes));
            if !body.augmented_subtypes.is_empty() {
                map.insert(
                    "augmentedSubtypes".to_string(),
                    json!(body.augmented_subtypes),
                );
            }
            map.insert("countsAs".to_string(), json!(body.counts_as));
            if !body.active_racial_traits.is_empty() {
                map.insert(
                    "activeRacialTraits".to_string(),
                    json!(body.active_racial_traits),
                );
            }
            if !body.templates_timeline.is_empty() {
                map.insert("templates".to_string(), json!(body.templates_timeline));
            }
            if !body.nonabilities.is_empty() {
                map.insert("nonabilities".to_string(), json!(body.nonabilities));
            }
            if let Some(hp_stat) = &body.hp_ability_override {
                map.insert("hpAbility".to_string(), json!(hp_stat));
            }
            if let Some(fort_stat) = &body.fort_ability_override {
                map.insert("fortAbility".to_string(), json!(fort_stat));
            }
        }
    }
    if include_lens_details {
        map.insert("ruleLens".to_string(), json!(active_lens_id(snapshot)));
        if general_ok {
            if let Some(fcb) = fcb_summary(snapshot) {
                map.insert("fcbSummary".to_string(), json!(fcb));
            }
        }
    }
    Value::Object(map)
}

fn build_d35e_skills(snapshot: &CharacterSnapshot) -> Value {
    let mut ordered: BTreeMap<String, Value> = BTreeMap::new();
    let (_cut_name, rows) = extract_display_skills(snapshot);
    for row in rows {
        let key = canonical_skill_key(&row.name);
        let mut obj = Map::new();
        obj.insert("label".to_string(), json!(row.display_label));
        obj.insert("total".to_string(), json!(row.total));
        if !row.situational_tags.is_empty() {
            obj.insert("situational".to_string(), json!(row.situational_tags));
        }
        ordered.insert(key, Value::Object(obj));
    }
    Value::Object(ordered.into_iter().collect())
}

fn build_pf1_skills(snapshot: &CharacterSnapshot) -> Value {
    let mut ordered: BTreeMap<String, Value> = BTreeMap::new();
    let (_cut_name, rows) = extract_display_skills(snapshot);
    for row in rows {
        let preferred_key = pf1_foundry_skill_key(&row.id);
        let key = if ordered.contains_key(&preferred_key) {
            canonical_skill_key(&row.id)
        } else {
            preferred_key
        };
        let ability = row.key_ability.as_deref().map(canonical_ability_key);
        let mut obj = Map::new();
        obj.insert("label".to_string(), json!(row.display_label));
        obj.insert("name".to_string(), json!(row.name));
        if let Some(ab) = ability {
            obj.insert("ability".to_string(), json!(ab));
        }
        if let Some(cs) = row.is_class_skill {
            obj.insert("cs".to_string(), json!(cs));
        }
        if let Some(trained) = row.is_trained {
            obj.insert("trained".to_string(), json!(trained));
        }
        obj.insert("mod".to_string(), json!(row.total));
        obj.insert("total".to_string(), json!(row.total));
        if !row.situational_tags.is_empty() {
            obj.insert("situational".to_string(), json!(row.situational_tags));
        }
        ordered.insert(key, Value::Object(obj));
    }
    Value::Object(ordered.into_iter().collect())
}

fn canonical_save_key(save: &str) -> String {
    match save.trim().to_ascii_lowercase().as_str() {
        "fortitude" | "fort" => "fort".to_string(),
        "reflex" | "ref" => "ref".to_string(),
        "will" | "willpower" => "will".to_string(),
        other => other.to_string(),
    }
}

fn build_saves(snapshot: &CharacterSnapshot) -> Value {
    let mut ordered: BTreeMap<String, Value> = BTreeMap::new();
    for (save, &total) in &snapshot.saves {
        let key = canonical_save_key(save);
        ordered.insert(
            key,
            json!({
                "label": save,
                "total": total,
            }),
        );
    }
    Value::Object(ordered.into_iter().collect())
}

fn build_resources(snapshot: &CharacterSnapshot) -> Value {
    let skills_ok = snapshot.is_domain_available(SnapshotDomain::Skills);
    let general_ok = snapshot.is_domain_available(SnapshotDomain::General);
    let casting_ok = snapshot.is_domain_available(SnapshotDomain::Spellcasting);
    let psionics_ok = snapshot.is_domain_available(SnapshotDomain::Psionics);
    let companions_ok = snapshot.is_domain_available(SnapshotDomain::Companions);
    let non_vancian_ok = snapshot.is_domain_available(SnapshotDomain::NonVancian);

    let spellcasting = if casting_ok {
        json!({
            "casterLevels": snapshot.caster_levels,
            "spellSlots": snapshot.spell_slots,
            "knownLimits": snapshot.known_limits,
            "spellDcs": snapshot.spell_dcs,
            "hasSpellbook": snapshot.has_spellbook,
        })
    } else {
        Value::Null
    };

    let psionics = if psionics_ok {
        json!({
            "powerPoints": snapshot.power_points,
            "manifesterLevels": snapshot.manifester_levels,
            "powersKnown": snapshot.powers_known,
        })
    } else {
        Value::Null
    };

    let companions = if companions_ok {
        json!(snapshot.companions)
    } else {
        Value::Null
    };

    let non_vancian = if non_vancian_ok {
        build_non_vancian_resources(snapshot)
    } else {
        Value::Null
    };

    json!({
        "skillPoints": skills_ok.then_some(snapshot.skill_points),
        "featSlots": general_ok.then_some(snapshot.feat_slots),
        "abilityPools": if general_ok { json!(snapshot.ability_pools) } else { Value::Null },
        "spellcasting": spellcasting,
        "psionics": psionics,
        "companions": companions,
        "nonVancian": non_vancian,
    })
}

fn build_non_vancian_resources(snapshot: &CharacterSnapshot) -> Value {
    let mut map = Map::new();
    if let Some(pact) = &snapshot.pact_binding {
        map.insert("pactBinding".to_string(), json!(pact));
    }
    if let Some(shadow) = &snapshot.shadow_magic {
        map.insert("shadowMagic".to_string(), json!(shadow));
    }
    if let Some(tn) = &snapshot.truenaming {
        map.insert("truenaming".to_string(), json!(tn));
    }
    if let Some(martial) = &snapshot.martial_adept {
        map.insert("martialAdept".to_string(), json!(martial));
    }
    if let Some(inc) = &snapshot.incarnum {
        map.insert("incarnum".to_string(), json!(inc));
    }
    Value::Object(map)
}

fn build_items(snapshot: &CharacterSnapshot) -> Vec<Value> {
    let mut items = Vec::new();
    append_class_items(snapshot, &mut items);
    append_feat_items(snapshot, &mut items);
    append_spell_items(snapshot, &mut items);
    let emitted_weapons = append_multi_modal_weapon_items(snapshot, &mut items);
    append_equipment_items(snapshot, &emitted_weapons, &mut items);
    items
}

fn append_class_items(snapshot: &CharacterSnapshot, items: &mut Vec<Value>) {
    let classes = extract_class_levels(snapshot);
    for (index, (class_name, level)) in classes.into_iter().enumerate() {
        items.push(json!({
            "_id": deterministic_id("class", index, &class_name),
            "name": class_name,
            "type": "class",
            "system": {
                "levels": level,
            }
        }));
    }
}

fn append_feat_items(snapshot: &CharacterSnapshot, items: &mut Vec<Value>) {
    if !snapshot.is_domain_available(SnapshotDomain::General) {
        return;
    }
    for (index, ability) in snapshot.active_abilities.iter().enumerate() {
        items.push(json!({
            "_id": deterministic_id("feat", index, ability),
            "name": ability,
            "type": "feat",
            "system": {
                "featType": "feat",
            }
        }));
    }
}

fn append_spell_items(snapshot: &CharacterSnapshot, items: &mut Vec<Value>) {
    if !snapshot.is_domain_available(SnapshotDomain::Spellcasting) {
        return;
    }
    // Aggregate deterministic spell metadata keyed by spell name.
    let mut spells: BTreeMap<String, (Option<i32>, u32, Option<String>)> = BTreeMap::new();
    for (spell, &dc) in &snapshot.spell_dcs {
        spells
            .entry(spell.clone())
            .and_modify(|entry| entry.0 = Some(dc))
            .or_insert((Some(dc), 0, None));
    }
    for (prepared_key, &count) in &snapshot.prepared_spells {
        let (class_hint, spell_name) = match prepared_key.split_once('|') {
            Some((cls, name)) => (Some(cls.trim().to_string()), name.trim().to_string()),
            None => (None, prepared_key.trim().to_string()),
        };
        spells
            .entry(spell_name)
            .and_modify(|entry| {
                entry.1 = entry.1.saturating_add(count);
                if entry.2.is_none() {
                    entry.2 = class_hint.clone();
                }
            })
            .or_insert((None, count, class_hint));
    }
    for (domain, domain_spells) in &snapshot.domain_spells {
        for spell in domain_spells {
            spells
                .entry(spell.name.clone())
                .and_modify(|entry| {
                    if entry.2.is_none() {
                        entry.2 = Some(format!("Domain:{domain}"));
                    }
                })
                .or_insert((None, 0, Some(format!("Domain:{domain}"))));
        }
    }

    for (index, (spell_name, (dc, prepared, source))) in spells.into_iter().enumerate() {
        items.push(json!({
            "_id": deterministic_id("spell", index, &spell_name),
            "name": spell_name,
            "type": "spell",
            "system": {
                "saveDc": dc,
                "preparation": { "preparedAmount": prepared },
                "source": source,
            }
        }));
    }
}

fn equipment_subtype(type_tags: &[String]) -> &'static str {
    if type_tags
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case("Weapon"))
    {
        "weapon"
    } else if type_tags
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case("Shield"))
    {
        "shield"
    } else if type_tags
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case("Armor"))
    {
        "armor"
    } else {
        "gear"
    }
}

fn append_multi_modal_weapon_items(
    snapshot: &CharacterSnapshot,
    items: &mut Vec<Value>,
) -> BTreeSet<String> {
    let mut emitted = BTreeSet::new();
    if !snapshot.is_domain_available(SnapshotDomain::Combat) {
        return emitted;
    }
    for (index, weapon) in extract_multi_modal_weapons(snapshot)
        .into_iter()
        .enumerate()
    {
        emitted.insert(weapon.name.to_ascii_lowercase());
        let actions: Vec<Value> = weapon
            .modes
            .iter()
            .enumerate()
            .map(|(action_idx, mode)| {
                let action_type = if mode.delivery == "melee" {
                    "mwak"
                } else {
                    "rwak"
                };
                json!({
                    "_id": deterministic_id(
                        "action",
                        action_idx,
                        &format!("{}:{}", weapon.name, mode.mode_label),
                    ),
                    "name": mode.mode_label,
                    "actionType": action_type,
                    "delivery": mode.delivery,
                    "attackBonus": mode.attack_bonus,
                    "damage": {
                        "parts": [
                            {
                                "formula": mode.damage,
                                "types": weapon.damage_types,
                            }
                        ]
                    },
                    "crit": mode.crit,
                    "notes": mode.notes,
                })
            })
            .collect();
        items.push(json!({
            "_id": deterministic_id("weapon", index, &weapon.name),
            "name": weapon.name,
            "type": "weapon",
            "system": {
                "subType": if weapon.is_light { "light" } else { "simple" },
                "equipped": true,
                "properties": {
                    "fin": weapon.is_finesseable,
                    "lgt": weapon.is_light,
                },
                "damageTypes": weapon.damage_types,
                "actions": actions,
            }
        }));
    }
    emitted
}

fn append_equipment_items(
    snapshot: &CharacterSnapshot,
    emitted_weapons: &BTreeSet<String>,
    items: &mut Vec<Value>,
) {
    if !snapshot.is_domain_available(SnapshotDomain::Combat) {
        return;
    }
    for (index, item) in snapshot.equipment.iter().enumerate() {
        if emitted_weapons.contains(&item.name.to_ascii_lowercase()) {
            continue;
        }
        let equipped = item
            .location
            .as_deref()
            .is_some_and(|loc| loc.eq_ignore_ascii_case("Equipped"));
        items.push(json!({
            "_id": deterministic_id("equipment", index, &item.name),
            "name": item.name,
            "type": "equipment",
            "system": {
                "subType": equipment_subtype(&item.type_tags),
                "price": item.cost_gp,
                "weight": item.weight_lb,
                "equipped": equipped,
                "armor": {
                    "value": item.armor_bonus,
                    "dex": item.max_dex_bonus,
                    "acp": item.armor_check_penalty,
                },
                "damage": item.damage,
                "critMult": item.crit_mult,
                "critRange": item.crit_range,
                "typeTags": item.type_tags,
            }
        }));
    }
}
