//! Deterministic Foundry VTT D35E-compatible actor JSON exporter.

use crate::helpers::{
    ability_modifier, deterministic_id, extract_class_levels, foundry_size_code,
    is_globally_unavailable,
};
use pcgen_engine_core::{CharacterSnapshot, SnapshotDomain};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// Render a character snapshot as a deterministic Foundry VTT D35E actor JSON document.
pub fn render_foundry_vtt(snapshot: &CharacterSnapshot) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&build_foundry_vtt_actor(snapshot))
}

/// Build the structured Foundry VTT D35E actor JSON [`Value`] for a snapshot.
///
/// Respects domain-granular validity: any unavailable domain emits `null` for
/// its derived blocks and omits its items rather than fabricating zeros.
pub fn build_foundry_vtt_actor(snapshot: &CharacterSnapshot) -> Value {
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
        build_attributes(snapshot)
    } else {
        Value::Null
    };
    let details = build_details(snapshot, core_ok, general_ok);
    let skills = if skills_ok {
        build_skills(snapshot)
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

    let provenance = if general_ok {
        json!(snapshot.provenance)
    } else {
        Value::Null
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
        "flags": {
            "gladius": {
                "schemaVersion": "1.0",
                "exporter": "pcgen-output/foundry-vtt-d35e",
                "draftId": snapshot.draft_id,
                "validity": snapshot.validity(),
                "domain_validity": snapshot.domain_validity_map(),
                "provenance": provenance,
                "rule_gaps": snapshot.rule_gaps,
                "diagnostics": snapshot.diagnostics,
            }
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
    for (stat, &score) in &snapshot.stats {
        let key = canonical_ability_key(stat);
        ordered.insert(
            key,
            json!({
                "value": score,
                "total": score,
                "mod": ability_modifier(score),
            }),
        );
    }
    Value::Object(ordered.into_iter().collect())
}

fn build_attributes(snapshot: &CharacterSnapshot) -> Value {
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

fn build_details(snapshot: &CharacterSnapshot, core_ok: bool, general_ok: bool) -> Value {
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
    json!({
        "race": snapshot.race_id,
        "level": { "value": snapshot.total_level },
        "size": size,
        "creatureType": creature_type,
        "languages": languages,
    })
}

fn canonical_skill_key(skill: &str) -> String {
    let mut out = String::with_capacity(skill.len());
    let mut prev_sep = false;
    for ch in skill.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('_');
            prev_sep = true;
        }
    }
    out.trim_end_matches('_').to_string()
}

fn build_skills(snapshot: &CharacterSnapshot) -> Value {
    let mut ordered: BTreeMap<String, Value> = BTreeMap::new();
    for (skill, &total) in &snapshot.skills {
        let key = canonical_skill_key(skill);
        ordered.insert(
            key,
            json!({
                "label": skill,
                "total": total,
            }),
        );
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
    append_equipment_items(snapshot, &mut items);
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

fn append_equipment_items(snapshot: &CharacterSnapshot, items: &mut Vec<Value>) {
    if !snapshot.is_domain_available(SnapshotDomain::Combat) {
        return;
    }
    for (index, item) in snapshot.equipment.iter().enumerate() {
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
