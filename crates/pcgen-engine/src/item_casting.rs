//! Spell-trigger activation is not ordinary spellcasting and cannot enter a tapestry.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{class_play::*, magic::*};
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;
#[derive(Debug, Serialize)]
pub struct ItemCastResolution {
    pub range_feet: Option<u32>,
    pub duration: Option<String>,
    pub area_multiplier: u32,
    pub action: String,
    pub caster_level: i32,
    pub save_dc: i32,
    pub charges_spent: u32,
    pub warmage_edge: Option<i32>,
    pub damage: Option<crate::class_actions::DamageResolution>,
    pub facts: Vec<String>,
}
impl Engine {
    pub fn validate_trigger_item(&self, item: &TriggerItem) -> EngineResult<()> {
        if item.powers.is_empty()
            || item.powers.len() > 20
            || (item.kind == TriggerKind::Wand && item.powers.len() != 1)
        {
            return Err(EngineError::invalid_input(
                "Wands require one power; staffs require 1–20 powers",
            ));
        }
        for (id, power) in &item.powers {
            if id.trim().is_empty() {
                return Err(EngineError::invalid_input("Power ID is required"));
            }
            let spell = self
                .pack()
                .spells
                .values()
                .find(|s| {
                    s.name.eq_ignore_ascii_case(&power.spell)
                        || s.id.eq_ignore_ascii_case(&power.spell)
                })
                .ok_or_else(|| EngineError::invalid_input("Unknown item spell"))?;
            let level = *spell
                .class_levels
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&power.spell_list))
                .map(|(_, v)| v)
                .ok_or_else(|| EngineError::invalid_input("Creation spell list unavailable"))?;
            if level > 9
                || item.caster_level == 0
                || item.caster_level > 10000
                || item.charges > 50
                || power.base_charges == 0
                || power.base_charges > 50
                || item.kind == TriggerKind::Wand && (level > 4 || power.base_charges != 1)
                || item.kind == TriggerKind::Staff && item.caster_level < 8
            {
                return Err(EngineError::invalid_input("Invalid item: wands hold spells up to level 4 and use one base charge; staffs require CL 8+; charges must be 0–50"));
            }
            let effective_level = power.heightened_level.unwrap_or(level);
            if effective_level < level
                || effective_level > 9
                || (item.kind == TriggerKind::Wand && effective_level > 4)
            {
                return Err(EngineError::invalid_input("Invalid stored Heighten level"));
            }
        }
        Ok(())
    }
    pub fn item_cast_preview(
        &self,
        d: &CharacterDraft,
        item: &TriggerItem,
        power_id: &str,
        metamagic: &[SpellRule],
    ) -> Result<ItemCastResolution, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        self.require_shape_trigger_item(d)?;
        if crate::combat::condition(&d.class_play, "self", "fascinated") {
            return Err("Cannot take this action while fascinated".into());
        }
        if crate::bard::music_performing(d) {
            return Err("Cannot cast or activate this item while performing bardic music".into());
        }
        if d.class_play.scene.encounter.rage.is_some() {
            return Err("Cannot activate spell-trigger items while raging".into());
        }
        let power = item.powers.get(power_id).ok_or("Unknown item power")?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|s| {
                s.name.eq_ignore_ascii_case(&power.spell) || s.id.eq_ignore_ascii_case(&power.spell)
            })
            .ok_or("Unknown item spell")?;
        let level = *spell
            .class_levels
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&power.spell_list))
            .map(|(_, v)| v)
            .ok_or("Item spell level is not defined on the creation spell list")?;
        self.validate_trigger_item(item)?;
        let effective_level = power.heightened_level.unwrap_or(level);
        let magic_domain_level = if item.casting_track.eq_ignore_ascii_case("Wizard") {
            self.magic_domain_device_wizard_level(d)
        } else {
            None
        };
        let magic_domain_trigger = magic_domain_level.is_some()
            && metamagic.is_empty()
            && spell
                .class_levels
                .keys()
                .any(|class| class.eq_ignore_ascii_case("Wizard"));
        if magic_domain_trigger {
            if crate::magic::native_prohibited_schools(self.pack(), d)?
                .iter()
                .chain(crate::wizard_specialization::choices(d)?.1.iter())
                .any(|school| school.eq_ignore_ascii_case(&spell.school))
            {
                return Err(
                    "A native prohibited school blocks this Magic-domain device activation",
                )?;
            }
        } else {
            let catalog = self.spell_catalog(d, &item.casting_track)?;
            let access=catalog.iter().find(|access|access.spell.eq_ignore_ascii_case(&spell.name)).ok_or("Spell is not on the selected user's class list (Use Magic Device is not assumed)")?;
            if access.prohibited {
                return Err("Focused Studies / prohibited school blocks activation".into());
            }
        }
        // Known spell, current slots and minimum casting ability are not spell-trigger prerequisites.
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err(snap.diagnostics.join("; "));
        }
        let class = self
            .pack()
            .classes
            .values()
            .find(|c| c.id.eq_ignore_ascii_case(&item.casting_track))
            .ok_or("Unknown casting track")?;
        let real_cl = snap.caster_levels.get(&class.id).copied();
        let own_cl = if magic_domain_trigger {
            let virtual_cl = (magic_domain_level.ok_or("Magic-domain device level unavailable")?
                as i32
                - crate::necromancy::negative_levels(&d.class_play, "self"))
            .max(0);
            virtual_cl.max(real_cl.unwrap_or(0))
        } else {
            real_cl.ok_or("Caster level unavailable")?
        };
        let mut cl = item.caster_level as i32;
        let mut dc = 10 + effective_level as i32 + (effective_level as i32 / 2);
        let mut edge = Some(0);
        if item.kind == TriggerKind::Staff {
            cl = cl.max(own_cl);
            let ability = class
                .spellcasting_ability
                .as_ref()
                .ok_or("Staff user's casting ability unavailable")?;
            dc = 10
                + effective_level as i32
                + (snap
                    .stats
                    .get(ability)
                    .ok_or("Staff user's ability score unavailable")?
                    - 10)
                    .div_euclid(2);
            let state = self.apply_effects(d);
            if !state.diagnostics.is_empty() {
                return Err(state.diagnostics.join("; "));
            }
            dc += crate::item_casting::dc_bonus(&state, &spell.school, &spell.name, &class.id);
            if let Some(ability) = self
                .class_magic(&class.id)
                .and_then(|m| m.edge_ability.as_ref())
            {
                edge = match spell.profile.hit_point_damage {
                    Some(true) => Some(crate::warmage::edge(self, d, &snap, &class.id, ability)?),
                    Some(false) => Some(0),
                    None => None,
                };
            }
        }
        if metamagic.contains(&SpellRule::Sanctum) {
            return Err("Sanctum Spell needs explicit location context; not supported by this activation form".into());
        }
        let mut duration = spell.profile.duration.clone();
        let mut range_multiplier = 1;
        let mut action =
            "Standard action, or the spell's longer casting time; no attack of opportunity"
                .to_string();
        let (charges, mut facts) = if metamagic.is_empty() {
            (
                power.base_charges,
                vec!["Normal spell-trigger activation; no item creation feat is required".into()],
            )
        } else {
            let result = self.class_action(
                d,
                &ClassActionRequest::MetamagicTrigger {
                    spell: spell.name.clone(),
                    item_creation_feat: match item.kind {
                        TriggerKind::Wand => "Craft Wand",
                        TriggerKind::Staff => "Craft Staff",
                    }
                    .into(),
                    metamagic: metamagic.to_vec(),
                    charges: item.charges,
                    base_charges: power.base_charges,
                },
            )?;
            let effect = result
                .trigger_effect
                .as_ref()
                .ok_or("Metamagic result unavailable")?;
            duration = effect.duration.clone();
            range_multiplier = effect.range_multiplier;
            action = result.action.clone();
            (result.charges_spent.ok_or("Charge cost unavailable")?, {
                let mut facts = result.facts;
                facts.push(result.action);
                facts
            })
        };
        if charges > item.charges {
            return Err("Insufficient item charges".into());
        }
        let damage = spell
            .profile
            .damage
            .as_ref()
            .map(|p| {
                crate::class_actions::damage_range(
                    p,
                    cl,
                    edge.ok_or("Warmage Edge applicability unavailable")?,
                    metamagic,
                )
            })
            .transpose()?;
        facts.push(format!(
            "{:?}: CL {cl}; save DC {dc}; {} charge(s) spent; Warmage Edge {}",
            item.kind,
            charges,
            edge.map(|v| v.to_string()).unwrap_or("unavailable".into())
        ));
        facts.push("No character spell slots spent. Item activation cannot be routed through Eldritch Tapestry or Quiescent Weaving. Initial saves and spell resistance use the recorded casting; other target effects resolve separately.".into());
        if let Some(damage) = &damage {
            for (i, p) in damage.packets.iter().enumerate() {
                facts.push(format!(
                    "Damage packet {}: {}–{} before defenses",
                    i + 1,
                    p.minimum,
                    p.maximum
                ));
            }
        }
        let range_feet = crate::targeting::range_feet(
            spell.profile.range,
            cl,
            range_multiplier,
            spell.profile.fixed_range_feet,
        )?;
        let area_multiplier = if metamagic.contains(&SpellRule::Widen) {
            2
        } else {
            1
        };
        facts.push(format!(
            "Range: {}; duration: {}; area multiplier: {area_multiplier}; {action}",
            range_feet
                .map(|n| format!("{n} feet"))
                .unwrap_or_else(|| format!("{:?}", spell.profile.range)),
            duration.as_deref().unwrap_or("unavailable")
        ));
        if magic_domain_trigger {
            facts.push(format!("Magic domain permits Wizard-list {:?} use with effective Wizard device level {}, adjusted personal contribution {own_cl}; no actual Wizard track, spell slots or known spells granted.",item.kind,magic_domain_level.unwrap_or(0)));
            facts.push(if item.kind==TriggerKind::Staff {"Staff uses the higher of its stored caster level and this personal Wizard-role contribution; save DC uses Intelligence and existing applicable feat modifiers.".into()} else {"Wand retains its own stored caster level and save DC; the virtual device role does not raise them.".into()});
        }
        Ok(ItemCastResolution {
            range_feet,
            duration,
            area_multiplier,
            action,
            caster_level: cl,
            save_dc: dc,
            charges_spent: charges,
            warmage_edge: edge,
            damage,
            facts,
        })
    }
}
pub(crate) fn dc_bonus(
    state: &crate::effects::EffectState,
    school: &str,
    spell: &str,
    track: &str,
) -> i32 {
    let keys = [
        "DC.ALL".to_owned(),
        format!("DC.SCHOOL.{school}"),
        format!("DC.SPELL.{spell}"),
        format!("DC.CLASS.{track}"),
    ];
    crate::bonuses::stacked_components(&state.typed_bonuses, |b| {
        if keys.iter().any(|k| k.eq_ignore_ascii_case(&b.target)) {
            vec!["dc".into()]
        } else {
            vec![]
        }
    })
    .get("dc")
    .copied()
    .unwrap_or(0)
}

pub fn item_templates() -> EngineResult<&'static BTreeMap<String, TriggerItem>> {
    static TEMPLATES: OnceLock<EngineResult<BTreeMap<String, TriggerItem>>> = OnceLock::new();
    TEMPLATES
        .get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../../data/books/dmg/spell_trigger_items.json"
            ))
            .map_err(|e| EngineError::rule_data(format!("embedded spell_trigger_items JSON: {e}")))
        })
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_templates_returns_stable_static_reference_with_expected_presets() {
        let first = item_templates().expect("embedded item templates should parse");
        let second = item_templates().expect("cached item templates should resolve");
        assert!(std::ptr::eq(first, second));

        let staff = first
            .get("Staff of Fire")
            .expect("Staff of Fire preset should exist");
        assert_eq!(staff.kind, TriggerKind::Staff);
        assert_eq!(staff.caster_level, 8);
        assert_eq!(staff.charges, 50);
        assert!(staff.powers.contains_key("Fireball"));
        assert!(staff.powers.contains_key("Burning Hands"));
        assert!(staff.powers.contains_key("Wall of Fire"));
    }
}
