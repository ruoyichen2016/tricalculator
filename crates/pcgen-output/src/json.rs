//! JSON character snapshot renderer.

use crate::helpers::{
    active_lens_badge, active_lens_id, creature_body_display, extract_display_abilities,
    extract_multi_modal_weapons, fcb_summary, is_pf1_contest, maneuver_summary, ManeuverSummary,
};
use pcgen_engine_core::{CharacterSnapshot, SnapshotDomain};
use serde_json::{json, Value};

/// Render a character snapshot as pretty-printed JSON.
///
/// Domain-granular validity and field gating are enforced at the
/// [`CharacterSnapshot`] `Serialize` boundary, enriched with lens-aware
/// maneuver and favored-class summaries without altering 3.5e schemas.
pub fn render_json(snapshot: &CharacterSnapshot) -> Result<String, serde_json::Error> {
    let mut value = serde_json::to_value(snapshot)?;
    if let Some(obj) = value.as_object_mut() {
        obj.insert(
            "active_lens_id".to_string(),
            Value::String(active_lens_id(snapshot).to_string()),
        );
        obj.insert(
            "active_lens_badge".to_string(),
            Value::String(active_lens_badge(snapshot)),
        );

        let combat_ok = snapshot.is_domain_available(SnapshotDomain::Combat);
        if is_pf1_contest(snapshot) {
            if combat_ok {
                if let ManeuverSummary::Pf1CmbCmd {
                    cmb,
                    cmd,
                    flat_footed_cmd,
                } = maneuver_summary(snapshot)
                {
                    obj.insert("cmb".to_string(), json!(cmb));
                    obj.insert("cmd".to_string(), json!(cmd));
                    obj.insert("flat_footed_cmd".to_string(), json!(flat_footed_cmd));
                }
            } else {
                obj.insert("cmb".to_string(), Value::Null);
                obj.insert("cmd".to_string(), Value::Null);
                obj.insert("flat_footed_cmd".to_string(), Value::Null);
            }
        }

        if combat_ok {
            let weapons = extract_multi_modal_weapons(snapshot);
            if !weapons.is_empty() {
                let weapon_attacks: Vec<Value> = weapons
                    .into_iter()
                    .map(|weapon| {
                        let modes: Vec<Value> = weapon
                            .modes
                            .into_iter()
                            .map(|mode| {
                                json!({
                                    "mode": mode.mode_label,
                                    "delivery": mode.delivery,
                                    "attack_bonus": mode.attack_bonus,
                                    "damage": mode.damage,
                                    "crit": mode.crit,
                                    "notes": mode.notes,
                                })
                            })
                            .collect();
                        json!({
                            "id": weapon.id,
                            "name": weapon.name,
                            "modes": modes,
                        })
                    })
                    .collect();
                obj.insert("weapon_attacks".to_string(), Value::Array(weapon_attacks));
            }
        }

        if snapshot.is_domain_available(SnapshotDomain::General) {
            if let Some(fcb) = fcb_summary(snapshot) {
                obj.insert("fcb_summary".to_string(), Value::String(fcb));
            }
        }
        if let Some(body) = creature_body_display(snapshot) {
            let abilities_display: serde_json::Map<String, Value> =
                extract_display_abilities(snapshot)
                    .into_iter()
                    .map(|row| {
                        let val = if row.is_nonability {
                            json!({ "score": Value::Null, "modifier": Value::Null, "nonability": true, "display": "—" })
                        } else {
                            json!({
                                "score": row.score,
                                "modifier": row.modifier,
                                "nonability": false,
                                "display": row.score_text(),
                            })
                        };
                        (row.code, val)
                    })
                    .collect();
            let mut ancestry_summary = json!({
                "species_family": body.species_family,
                "branch_axis": body.branch_axis,
                "creature_type": body.creature_type,
                "subtypes": body.subtypes,
                "augmented_subtypes": body.augmented_subtypes,
                "type_and_subtypes": body.type_and_subtypes,
                "counts_as": body.counts_as,
                "nonabilities": body.nonabilities,
                "active_racial_traits": body.active_racial_traits,
                "templates": body.templates_timeline,
                "hp_ability_override": body.hp_ability_override,
                "fort_ability_override": body.fort_ability_override,
                "hp_ability_note": body.hp_ability_note,
                "cost_summary": body.cost_summary,
                "abilities_display": abilities_display,
            });
            if let Some(anc_obj) = ancestry_summary.as_object_mut() {
                if let Some(prog) = &body.progression_summary {
                    anc_obj.insert("progression_summary".to_string(), json!(prog));
                }
                if let Some(pref) = &body.progression_ref {
                    anc_obj.insert("progression_ref".to_string(), json!(pref));
                }
                if body.is_advanced_variant {
                    anc_obj.insert("is_advanced_variant".to_string(), json!(true));
                }
            }
            obj.insert("ancestry_summary".to_string(), ancestry_summary);
        }
    }
    serde_json::to_string_pretty(&value)
}
