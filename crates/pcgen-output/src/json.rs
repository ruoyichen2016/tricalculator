//! JSON character snapshot renderer.

use crate::helpers::{
    active_lens_badge, active_lens_id, extract_multi_modal_weapons, fcb_summary, is_pf1_contest,
    maneuver_summary, ManeuverSummary,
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
    }
    serde_json::to_string_pretty(&value)
}
