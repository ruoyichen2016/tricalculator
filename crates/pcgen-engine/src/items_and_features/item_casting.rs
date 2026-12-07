//! Spell-trigger activation is not ordinary spellcasting and cannot enter a tapestry.

#[path = "ledger.rs"]
pub mod ledger;

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::encounter_ledger::{
    CooldownLockout, EncounterLedger, LockoutKey, SECONDS_PER_HOUR,
};
use pcgen_core::magic_track::SlotPoolKind;
use pcgen_core::mechanisms::ActorId;
use pcgen_core::{class_play::*, magic::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// PF1 maximum charge capacity for rechargeable magic staves.
pub const PF1_STAFF_MAX_CHARGES: u32 = 10;

/// D&D 3.5e maximum charge capacity for non-rechargeable magic staves.
pub const DND35_STAFF_MAX_CHARGES: u32 = 50;

/// Edition-specific charge cap and rechargeability policy for magic staves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum StaffEditionRule {
    /// D&D 3.0 / 3.5e: 50 maximum charges, non-rechargeable.
    Dnd35FiftyCharges,
    /// PF1 Core / Unchained: 10 maximum charges, rechargeable once per day
    /// (+1 charge) by sacrificing a general spell slot of at least the highest
    /// spell level stored in the staff (while able to cast at least one spell in it).
    Pf1TenChargesRechargeable,
}

impl StaffEditionRule {
    pub const fn max_charges(self) -> u32 {
        match self {
            Self::Dnd35FiftyCharges => DND35_STAFF_MAX_CHARGES,
            Self::Pf1TenChargesRechargeable => PF1_STAFF_MAX_CHARGES,
        }
    }

    pub const fn is_rechargeable(self) -> bool {
        matches!(self, Self::Pf1TenChargesRechargeable)
    }
}

/// Request to recharge a PF1 magic staff (+1 charge, once per day per staff).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StaffRechargeRequest {
    pub actor: ActorId,
    pub staff_id: String,
    pub staff: TriggerItem,
    pub sacrificed_slot_level: u32,
    pub sacrificed_slot_pool: SlotPoolKind,
}

/// Outcome of a PF1 staff recharge operation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StaffRechargeResolution {
    pub updated_staff: TriggerItem,
    pub previous_charges: u32,
    pub new_charges: u32,
    pub highest_staff_spell_level: u32,
    pub sacrificed_slot_level: u32,
    pub lockout_expires_seconds: u64,
    pub facts: Vec<String>,
}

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
    /// Return the active magic staff edition rule based on `draft`'s `RuleLens`.
    pub fn staff_edition_rule(&self, draft: &CharacterDraft) -> StaffEditionRule {
        if self.is_pf1_casting_rules(draft) {
            StaffEditionRule::Pf1TenChargesRechargeable
        } else {
            StaffEditionRule::Dnd35FiftyCharges
        }
    }

    /// Validate a spell-trigger item under the edition rule active on `draft`
    /// (enforcing PF1's 10-charge staff cap vs. 3.5e's 50-charge staff cap).
    pub fn validate_trigger_item_for_draft(
        &self,
        draft: &CharacterDraft,
        item: &TriggerItem,
    ) -> EngineResult<()> {
        self.validate_trigger_item(item)?;
        if item.kind == TriggerKind::Staff {
            let max_charges = self.staff_edition_rule(draft).max_charges();
            if item.charges > max_charges {
                return Err(EngineError::invalid_input(format!(
                    "Staff charges ({}) exceed active edition maximum ({max_charges})",
                    item.charges
                )));
            }
            if item
                .powers
                .values()
                .any(|power| power.base_charges > max_charges)
            {
                return Err(EngineError::invalid_input(format!(
                    "Staff power charge cost exceeds active edition maximum ({max_charges})"
                )));
            }
        }
        Ok(())
    }

    fn validate_staff_recharge_caster_slot(
        &self,
        draft: &CharacterDraft,
        track_id: &str,
        sacrificed_slot_level: u32,
    ) -> EngineResult<()> {
        let track_class = crate::magic::find_class(self.pack(), track_id)
            .ok_or_else(|| EngineError::invalid_input("Unknown casting track"))?;
        let snap = self.evaluate(draft);

        let snap_has_slots_for_track = snap.spell_slots.keys().any(|k| {
            k.split_once('|')
                .is_some_and(|(cls, _)| cls.eq_ignore_ascii_case(&track_class.id))
        });
        let has_slot_from_snap = snap.spell_slots.iter().any(|(k, &count)| {
            k.split_once('|').is_some_and(|(cls, lvl)| {
                cls.eq_ignore_ascii_case(&track_class.id)
                    && lvl.parse::<u32>().ok() == Some(sacrificed_slot_level)
                    && count > 0
            })
        });
        let active_tracks = self.as_core().active_magic_tracks(draft, &BTreeMap::new());
        let has_slot_from_magic_track = active_tracks.values().any(|ir| {
            ir.track_key.eq_ignore_ascii_case(&track_class.id)
                && ir
                    .slot_pools
                    .get(&SlotPoolKind::General)
                    .and_then(|pool| pool.get(&sacrificed_slot_level))
                    .is_some_and(|&count| count > 0)
        });

        let has_slot_at_level = if snap_has_slots_for_track {
            has_slot_from_snap || has_slot_from_magic_track
        } else if has_slot_from_magic_track {
            true
        } else {
            let mut prog_errors = Vec::new();
            let tracks = crate::magic::casting_levels(self.pack(), draft, &mut prog_errors);
            if !prog_errors.is_empty() {
                return Err(EngineError::missing_evidence(prog_errors.join("; ")));
            }
            tracks.get(&track_class.id).is_some_and(|track_level| {
                track_class
                    .spell_slots
                    .get(track_level)
                    .and_then(|row| row.get(sacrificed_slot_level as usize))
                    .is_some_and(|&base| base > 0)
            })
        };
        if !has_slot_at_level {
            return Err(EngineError::rule_failure(format!(
                "Caster does not have level-{sacrificed_slot_level} spell slots on '{}' to sacrifice for staff recharging",
                track_class.id
            )));
        }

        if let Some(ability_key) = track_class.spellcasting_ability.as_deref() {
            let score = snap
                .stats
                .get(ability_key)
                .copied()
                .or_else(|| draft.stats.get(ability_key).copied())
                .unwrap_or(0);
            if score < 10 + sacrificed_slot_level as i32 {
                return Err(EngineError::rule_failure(format!(
                    "Casting ability {ability_key} ({score}) is too low to cast level-{sacrificed_slot_level} spells for staff recharging"
                )));
            }
        }
        Ok(())
    }

    /// Recharge a PF1 10-charge magic staff by 1 charge during daily spell preparation.
    ///
    /// Enforces (PF1 CRB p. 492):
    /// - PF1 lens active (3.5e 50-charge staves cannot be recharged);
    /// - Item is a valid PF1 Staff with `< 10` current charges;
    /// - Dual once-per-day lockout in `EncounterLedger` Table 7 (`86_400s`):
    ///   (1) at most 1 staff recharged per caster per day, AND
    ///   (2) at most 1 charge gained per staff per day (across all casters);
    /// - Caster can cast at least one spell stored in the staff on `staff.casting_track`;
    /// - Sacrificed slot comes from `SlotPoolKind::General`, has level >= highest
    ///   spell level stored in the staff, and is actually available on the caster's
    ///   effective spell slots and effective casting ability score.
    pub fn recharge_staff(
        &self,
        draft: &CharacterDraft,
        ledger: &mut EncounterLedger,
        req: &StaffRechargeRequest,
    ) -> EngineResult<StaffRechargeResolution> {
        let rule = self.staff_edition_rule(draft);
        if !rule.is_rechargeable() {
            return Err(EngineError::rule_failure(
                "D&D 3.5e 50-charge staves cannot be recharged; PF1 rules are required",
            ));
        }
        let staff_id = req.staff_id.trim();
        if staff_id.is_empty() {
            return Err(EngineError::invalid_input("Staff ID is required"));
        }
        if req.staff.kind != TriggerKind::Staff {
            return Err(EngineError::rule_failure(
                "Only magic staves (not wands) can be recharged",
            ));
        }
        self.validate_trigger_item_for_draft(draft, &req.staff)?;
        let max_charges = rule.max_charges();
        if req.staff.charges >= max_charges {
            return Err(EngineError::rule_failure(format!(
                "Staff '{staff_id}' is already at full capacity ({max_charges}/{max_charges} charges)"
            )));
        }
        if req.sacrificed_slot_pool != SlotPoolKind::General {
            return Err(EngineError::rule_failure(
                "Recharging a PF1 staff requires sacrificing a general spell slot, not a restricted school/domain slot",
            ));
        }

        let actor_lockout_key = LockoutKey::self_only(req.actor.clone(), "staff_recharge:daily");
        if let Some(active) = ledger.active_lockout(&actor_lockout_key) {
            return Err(EngineError::rule_failure(format!(
                "Caster '{}' has already recharged a staff today (lockout active until {}s)",
                req.actor, active.expires_seconds
            )));
        }
        let staff_lockout_key = LockoutKey::per_target(
            ActorId::new("world"),
            "staff_recharge",
            ActorId::new(staff_id.to_string()),
        );
        if let Some(active) = ledger.active_lockout(&staff_lockout_key) {
            return Err(EngineError::rule_failure(format!(
                "Staff '{staff_id}' has already gained a charge today (lockout active until {}s)",
                active.expires_seconds
            )));
        }

        let catalog = self.spell_catalog_checked(draft, &req.staff.casting_track)?;
        let mut highest_level = 0u32;
        let mut can_cast_any = false;
        for power in req.staff.powers.values() {
            let spell = self
                .pack()
                .spells
                .values()
                .find(|s| {
                    s.name.eq_ignore_ascii_case(&power.spell)
                        || s.id.eq_ignore_ascii_case(&power.spell)
                })
                .ok_or_else(|| EngineError::invalid_input("Unknown staff spell"))?;
            let list_level = *spell
                .class_levels
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&power.spell_list))
                .map(|(_, v)| v)
                .ok_or_else(|| EngineError::invalid_input("Creation spell list unavailable"))?;
            let effective = power.heightened_level.unwrap_or(list_level);
            if effective > highest_level {
                highest_level = effective;
            }
            if catalog
                .iter()
                .any(|entry| entry.spell.eq_ignore_ascii_case(&spell.name) && entry.known)
            {
                can_cast_any = true;
            }
        }
        if !can_cast_any {
            return Err(EngineError::rule_failure(
                "Recharging a PF1 staff requires the ability to cast at least one spell stored in the staff",
            ));
        }
        if req.sacrificed_slot_level < highest_level {
            return Err(EngineError::rule_failure(format!(
                "Sacrificed spell slot level ({}) must be at least the highest spell level in the staff ({highest_level})",
                req.sacrificed_slot_level
            )));
        }
        self.validate_staff_recharge_caster_slot(
            draft,
            &req.staff.casting_track,
            req.sacrificed_slot_level,
        )?;

        let now = ledger.clock.elapsed_seconds;
        let expires_seconds = now
            .checked_add(24 * SECONDS_PER_HOUR)
            .ok_or_else(|| EngineError::overflow("Staff recharge lockout overflow"))?;
        ledger.cooldown_lockouts.insert(
            actor_lockout_key,
            CooldownLockout {
                started_seconds: now,
                expires_seconds,
                reason: format!("PF1 caster daily staff recharge limit ({})", req.actor),
            },
        );
        ledger.cooldown_lockouts.insert(
            staff_lockout_key,
            CooldownLockout {
                started_seconds: now,
                expires_seconds,
                reason: format!("PF1 staff daily charge-gain limit ({staff_id})"),
            },
        );

        let previous_charges = req.staff.charges;
        let mut updated_staff = req.staff.clone();
        updated_staff.charges = previous_charges
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Staff charge overflow"))?;
        let _ = ledger::credit_staff_recharge_in_ledger(
            ledger,
            None,
            &req.actor,
            staff_id,
            &updated_staff,
            rule,
        )?;

        let facts = vec![format!(
            "Recharged PF1 staff '{staff_id}': {} -> {}/{max_charges} charges by sacrificing a level-{} general slot (highest staff spell level {highest_level}); locked until {expires_seconds}s.",
            previous_charges, updated_staff.charges, req.sacrificed_slot_level
        )];

        Ok(StaffRechargeResolution {
            new_charges: updated_staff.charges,
            updated_staff,
            previous_charges,
            highest_staff_spell_level: highest_level,
            sacrificed_slot_level: req.sacrificed_slot_level,
            lockout_expires_seconds: expires_seconds,
            facts,
        })
    }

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
    fn validate_item_cast_prerequisites_and_access<'a>(
        &'a self,
        d: &CharacterDraft,
        item: &'a TriggerItem,
        power_id: &str,
        metamagic: &[SpellRule],
    ) -> EngineResult<(
        &'a TriggerPower,
        &'a pcgen_core::SpellDefinition,
        u32,
        Option<u32>,
        bool,
    )> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        self.require_shape_trigger_item(d)?;
        if crate::combat::condition(&d.class_play, "self", "fascinated") {
            return Err(EngineError::rule_failure(
                "Cannot take this action while fascinated",
            ));
        }
        if crate::bard::music_performing(d) {
            return Err(EngineError::rule_failure(
                "Cannot cast or activate this item while performing bardic music",
            ));
        }
        if d.class_play.scene.encounter.rage.is_some() {
            return Err(EngineError::rule_failure(
                "Cannot activate spell-trigger items while raging",
            ));
        }
        let power = item
            .powers
            .get(power_id)
            .ok_or_else(|| EngineError::invalid_input("Unknown item power"))?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|s| {
                s.name.eq_ignore_ascii_case(&power.spell) || s.id.eq_ignore_ascii_case(&power.spell)
            })
            .ok_or_else(|| EngineError::invalid_input("Unknown item spell"))?;
        let level = *spell
            .class_levels
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&power.spell_list))
            .map(|(_, v)| v)
            .ok_or_else(|| {
                EngineError::rule_data("Item spell level is not defined on the creation spell list")
            })?;
        self.validate_trigger_item_for_draft(d, item)?;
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
            let blocked_by_native = crate::magic::native_prohibited_schools(self.pack(), d)?
                .iter()
                .any(|school| school.eq_ignore_ascii_case(&spell.school));
            let blocked_by_wizard = !self.is_pf1_casting_rules(d)
                && crate::wizard_specialization::choices(d)?
                    .1
                    .iter()
                    .any(|school| school.eq_ignore_ascii_case(&spell.school));
            if blocked_by_native || blocked_by_wizard {
                return Err(EngineError::rule_failure(
                    "A native prohibited school blocks this Magic-domain device activation",
                ));
            }
        } else {
            let catalog = self.spell_catalog_checked(d, &item.casting_track)?;
            let access = catalog
                .iter()
                .find(|access| access.spell.eq_ignore_ascii_case(&spell.name))
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "Spell is not on the selected user's class list (Use Magic Device is not assumed)",
                    )
                })?;
            if access.prohibited {
                let pf1_opposition_allowed = self.is_pf1_casting_rules(d)
                    && item.casting_track.eq_ignore_ascii_case("Wizard")
                    && !crate::magic::native_prohibited_schools(self.pack(), d)?
                        .iter()
                        .any(|school| school.eq_ignore_ascii_case(&spell.school));
                if !pf1_opposition_allowed {
                    return Err(EngineError::rule_failure(
                        "Focused Studies / prohibited school blocks activation",
                    ));
                }
            }
        }
        Ok((
            power,
            spell,
            effective_level,
            magic_domain_level,
            magic_domain_trigger,
        ))
    }

    fn resolve_staff_cast_overrides(
        &self,
        d: &CharacterDraft,
        snap: &crate::CharacterSnapshot,
        class: &pcgen_core::ClassDefinition,
        spell: &pcgen_core::SpellDefinition,
        effective_level: u32,
    ) -> EngineResult<(i32, Option<i32>)> {
        let ability = class
            .spellcasting_ability
            .as_ref()
            .ok_or_else(|| EngineError::rule_data("Staff user's casting ability unavailable"))?;
        let mut dc =
            10 + effective_level as i32
                + (snap.stats.get(ability).ok_or_else(|| {
                    EngineError::rule_data("Staff user's ability score unavailable")
                })? - 10)
                    .div_euclid(2);
        let state = self.apply_effects(d);
        if !state.diagnostics.is_empty() {
            return Err(EngineError::rule_failure(state.diagnostics.join("; ")));
        }
        dc += crate::item_casting::dc_bonus(&state, &spell.school, &spell.name, &class.id);
        let mut edge = Some(0);
        if let Some(ability) = self
            .class_magic(&class.id)
            .and_then(|m| m.edge_ability.as_ref())
        {
            edge = match spell.profile.hit_point_damage {
                Some(true) => Some(crate::warmage::edge(self, d, snap, &class.id, ability)?),
                Some(false) => Some(0),
                None => None,
            };
        }
        Ok((dc, edge))
    }

    pub fn item_cast_preview(
        &self,
        d: &CharacterDraft,
        item: &TriggerItem,
        power_id: &str,
        metamagic: &[SpellRule],
    ) -> EngineResult<ItemCastResolution> {
        let (power, spell, effective_level, magic_domain_level, magic_domain_trigger) =
            self.validate_item_cast_prerequisites_and_access(d, item, power_id, metamagic)?;
        // Known spell, current slots and minimum casting ability are not spell-trigger prerequisites.
        let snap = self.evaluate(d);
        if !snap.is_available() {
            return Err(EngineError::rule_failure(snap.diagnostics.join("; ")));
        }
        let class = self
            .pack()
            .classes
            .values()
            .find(|c| c.id.eq_ignore_ascii_case(&item.casting_track))
            .ok_or_else(|| EngineError::invalid_input("Unknown casting track"))?;
        let real_cl = snap.caster_levels.get(&class.id).copied();
        let own_cl = if magic_domain_trigger {
            let virtual_cl = (magic_domain_level
                .ok_or_else(|| EngineError::rule_data("Magic-domain device level unavailable"))?
                as i32
                - crate::necromancy::negative_levels(&d.class_play, "self"))
            .max(0);
            virtual_cl.max(real_cl.unwrap_or(0))
        } else {
            real_cl.ok_or_else(|| EngineError::rule_data("Caster level unavailable"))?
        };
        let mut cl = item.caster_level as i32;
        let mut dc = 10 + effective_level as i32 + (effective_level as i32 / 2);
        let mut edge = Some(0);
        if item.kind == TriggerKind::Staff {
            cl = cl.max(own_cl);
            (dc, edge) =
                self.resolve_staff_cast_overrides(d, &snap, class, spell, effective_level)?;
        }
        if metamagic.contains(&SpellRule::Sanctum) {
            return Err(EngineError::needs_ruling(
                "Sanctum Spell depends on whether the scene is inside or outside the caster's designated sanctum; adjudicate effective spell level at the table",
            ));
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
                .ok_or_else(|| EngineError::rule_data("Metamagic result unavailable"))?;
            duration = effect.duration.clone();
            range_multiplier = effect.range_multiplier;
            action = result.action.clone();
            (
                result
                    .charges_spent
                    .ok_or_else(|| EngineError::rule_data("Charge cost unavailable"))?,
                {
                    let mut facts = result.facts;
                    facts.push(result.action);
                    facts
                },
            )
        };
        if charges > item.charges {
            return Err(EngineError::rule_failure("Insufficient item charges"));
        }
        let damage = spell
            .profile
            .damage
            .as_ref()
            .map(|p| {
                crate::class_actions::damage_range(
                    p,
                    cl,
                    edge.ok_or_else(|| {
                        EngineError::rule_data("Warmage Edge applicability unavailable")
                    })?,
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
                "../../../../data/books/dmg/spell_trigger_items.json"
            ))
            .map_err(|e| EngineError::rule_data(format!("embedded spell_trigger_items JSON: {e}")))
        })
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::rule_lens::HorizonLens;
    use pcgen_core::{
        CastingType, ClassDefinition, CompiledRulePack, DraftSpell, RaceDefinition,
        SpellDefinition, SpellPowerType,
    };

    fn staff_test_pack() -> CompiledRulePack {
        let mut pack = CompiledRulePack::default();

        let mut elf = RaceDefinition::new("Elf", "Elf");
        elf.ability_adjustments.insert("INT".to_string(), 2);
        pack.races.insert("Elf".to_string(), elf);

        let mut wizard = ClassDefinition::new("Wizard", "Wizard");
        wizard.casting_type = CastingType::Prepared;
        wizard.spell_power = SpellPowerType::Arcane;
        wizard.spellcasting_ability = Some("INT".to_string());
        wizard.spell_slots.insert(1, vec![3, 1]);
        wizard.spell_slots.insert(7, vec![4, 4, 3, 2, 1]);
        pack.classes.insert("Wizard".to_string(), wizard);

        let mut burning = SpellDefinition::new("burning_hands", "Burning Hands");
        burning.school = "Evocation".to_string();
        burning.class_levels.insert("Wizard".to_string(), 1);
        pack.spells.insert("burning_hands".to_string(), burning);

        let mut fireball = SpellDefinition::new("fireball", "Fireball");
        fireball.school = "Evocation".to_string();
        fireball.class_levels.insert("Wizard".to_string(), 3);
        pack.spells.insert("fireball".to_string(), fireball);

        pack
    }

    fn sample_fire_staff(charges: u32) -> TriggerItem {
        let mut powers = BTreeMap::new();
        powers.insert(
            "Burning Hands".to_string(),
            TriggerPower {
                spell: "Burning Hands".to_string(),
                spell_list: "Wizard".to_string(),
                heightened_level: None,
                base_charges: 1,
            },
        );
        powers.insert(
            "Fireball".to_string(),
            TriggerPower {
                spell: "Fireball".to_string(),
                spell_list: "Wizard".to_string(),
                heightened_level: None,
                base_charges: 2,
            },
        );
        TriggerItem {
            kind: TriggerKind::Staff,
            caster_level: 8,
            charges,
            casting_track: "Wizard".to_string(),
            powers,
        }
    }

    fn wizard_draft_for_staff(lens: HorizonLens, knows_burning_hands: bool) -> CharacterDraft {
        let mut draft = CharacterDraft {
            horizon_lens: Some(lens),
            ..Default::default()
        };
        draft.stats.insert("INT".to_string(), 18);
        for lvl in 1..=7 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Wizard", lvl, 4, 0)],
            ));
        }
        if knows_burning_hands {
            draft.spells.push(DraftSpell {
                name: "Burning Hands".to_string(),
                level: 1,
                class_id: Some("Wizard".to_string()),
                times_memorized: 1,
                book: None,
            });
        }
        draft
    }

    #[test]
    fn item_templates_returns_stable_static_reference_with_expected_presets() {
        let first = match item_templates() {
            Ok(map) => map,
            Err(err) => panic!("embedded item templates should parse: {err}"),
        };
        let second = match item_templates() {
            Ok(map) => map,
            Err(err) => panic!("cached item templates should resolve: {err}"),
        };
        assert!(std::ptr::eq(first, second));

        let staff = match first.get("Staff of Fire") {
            Some(s) => s,
            None => panic!("Staff of Fire preset should exist"),
        };
        assert_eq!(staff.kind, TriggerKind::Staff);
        assert_eq!(staff.caster_level, 8);
        assert_eq!(staff.charges, 50);
        assert!(staff.powers.contains_key("Fireball"));
        assert!(staff.powers.contains_key("Burning Hands"));
        assert!(staff.powers.contains_key("Wall of Fire"));
    }

    #[test]
    fn pf1_ten_charge_rechargeable_staves_contrast_with_35e_fifty_charge_staves() {
        let engine = Engine::new(staff_test_pack());
        let pf1_wizard = wizard_draft_for_staff(HorizonLens::pf1_core(), true);
        let dnd35_wizard = wizard_draft_for_staff(HorizonLens::dnd35(), true);

        assert_eq!(
            engine.staff_edition_rule(&pf1_wizard),
            StaffEditionRule::Pf1TenChargesRechargeable
        );
        assert_eq!(
            engine.staff_edition_rule(&dnd35_wizard),
            StaffEditionRule::Dnd35FiftyCharges
        );

        // 50-charge staff is valid under 3.5e, rejected under PF1 (>10 charges).
        let fifty = sample_fire_staff(50);
        assert!(engine
            .validate_trigger_item_for_draft(&dnd35_wizard, &fifty)
            .is_ok());
        assert!(engine
            .validate_trigger_item_for_draft(&pf1_wizard, &fifty)
            .is_err());

        // 3.5e staff cannot be recharged.
        let mut ledger = EncounterLedger::new();
        let dnd35_req = StaffRechargeRequest {
            actor: ActorId::new("self"),
            staff_id: "staff_fire".to_string(),
            staff: sample_fire_staff(8),
            sacrificed_slot_level: 3,
            sacrificed_slot_pool: SlotPoolKind::General,
        };
        assert!(engine
            .recharge_staff(&dnd35_wizard, &mut ledger, &dnd35_req)
            .is_err());

        // PF1: sacrificing a slot lower than highest staff spell (level 3) fails.
        let low_slot_req = StaffRechargeRequest {
            sacrificed_slot_level: 2,
            ..dnd35_req.clone()
        };
        assert!(engine
            .recharge_staff(&pf1_wizard, &mut ledger, &low_slot_req)
            .is_err());

        // PF1: sacrificing a restricted school/domain slot fails.
        let restricted_req = StaffRechargeRequest {
            sacrificed_slot_pool: SlotPoolKind::Restricted,
            ..dnd35_req.clone()
        };
        assert!(engine
            .recharge_staff(&pf1_wizard, &mut ledger, &restricted_req)
            .is_err());

        // PF1: Level-1 Wizard knowing Burning Hands cannot sacrifice a level-3 slot they lack!
        let mut level1_pf1 = CharacterDraft {
            horizon_lens: Some(HorizonLens::pf1_core()),
            ..Default::default()
        };
        level1_pf1.stats.insert("INT".to_string(), 18);
        level1_pf1.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Wizard", 1, 4, 0)],
        ));
        level1_pf1.spells.push(DraftSpell {
            name: "Burning Hands".to_string(),
            level: 1,
            class_id: Some("Wizard".to_string()),
            times_memorized: 1,
            book: None,
        });
        assert!(engine
            .recharge_staff(&level1_pf1, &mut ledger, &dnd35_req)
            .is_err());

        // PF1: caster knowing Burning Hands sacrifices a level-3 General slot -> 8 -> 9 charges!
        let recharged = match engine.recharge_staff(&pf1_wizard, &mut ledger, &dnd35_req) {
            Ok(res) => res,
            Err(err) => panic!("PF1 staff recharge should succeed: {err}"),
        };
        assert_eq!(recharged.previous_charges, 8);
        assert_eq!(recharged.new_charges, 9);
        assert_eq!(recharged.highest_staff_spell_level, 3);
        assert_eq!(recharged.lockout_expires_seconds, 86_400);

        // Same day: same caster cannot recharge a SECOND different staff (per-actor daily cap).
        let other_staff_same_caster = StaffRechargeRequest {
            staff_id: "staff_ice".to_string(),
            staff: sample_fire_staff(5),
            ..dnd35_req.clone()
        };
        assert!(engine
            .recharge_staff(&pf1_wizard, &mut ledger, &other_staff_same_caster)
            .is_err());

        // Same day: a SECOND caster cannot recharge the SAME staff (per-staff daily cap).
        let second_caster_same_staff = StaffRechargeRequest {
            actor: ActorId::new("ally_wizard"),
            staff: recharged.updated_staff.clone(),
            ..dnd35_req.clone()
        };
        assert!(engine
            .recharge_staff(&pf1_wizard, &mut ledger, &second_caster_same_staff)
            .is_err());

        // Same day: a SECOND caster CAN recharge a DIFFERENT staff (lockouts are scoped, not global).
        let second_caster_other_staff = StaffRechargeRequest {
            actor: ActorId::new("ally_wizard"),
            staff_id: "staff_ice".to_string(),
            staff: sample_fire_staff(5),
            ..dnd35_req.clone()
        };
        let ally_recharged =
            match engine.recharge_staff(&pf1_wizard, &mut ledger, &second_caster_other_staff) {
                Ok(res) => res,
                Err(err) => {
                    panic!("Second caster recharging a different staff should succeed: {err}")
                }
            };
        assert_eq!(ally_recharged.new_charges, 6);

        // Same day second recharge of the same staff by same caster is also blocked.
        let second_same_day = StaffRechargeRequest {
            staff: recharged.updated_staff.clone(),
            ..dnd35_req.clone()
        };
        assert!(engine
            .recharge_staff(&pf1_wizard, &mut ledger, &second_same_day)
            .is_err());

        // Racial +2 INT lifts base INT 11 -> effective INT 13, enabling level-3 staff recharge
        // (whereas base INT 11 without the racial bonus fails!).
        let mut low_int_wiz = wizard_draft_for_staff(HorizonLens::pf1_core(), true);
        low_int_wiz.stats.insert("INT".to_string(), 11);
        let mut fresh_ledger = EncounterLedger::new();
        assert!(engine
            .recharge_staff(&low_int_wiz, &mut fresh_ledger, &dnd35_req)
            .is_err());
        low_int_wiz.race_id = "Elf".to_string();
        let boosted = match engine.recharge_staff(&low_int_wiz, &mut fresh_ledger, &dnd35_req) {
            Ok(res) => res,
            Err(err) => panic!("Racial +2 INT should raise effective INT to 13: {err}"),
        };
        assert_eq!(boosted.new_charges, 9);

        // Next day (+86_400s): recharge reaches 10/10, and a further recharge at 10/10 fails.
        ledger.clock.elapsed_seconds = 86_400;
        let capped = match engine.recharge_staff(&pf1_wizard, &mut ledger, &second_same_day) {
            Ok(res) => res,
            Err(err) => panic!("Next-day PF1 recharge should succeed: {err}"),
        };
        assert_eq!(capped.new_charges, 10);

        ledger.clock.elapsed_seconds = 172_800;
        let over_cap = StaffRechargeRequest {
            staff: capped.updated_staff,
            ..dnd35_req
        };
        assert!(engine
            .recharge_staff(&pf1_wizard, &mut ledger, &over_cap)
            .is_err());
    }

    #[test]
    fn pf1_recharge_staff_honors_slot_tree_prestige_slots() {
        use pcgen_core::abstract_values::{BabGrade, ContainerKind, SaveGrade};
        use pcgen_core::decisions::DecisionRecord;
        use pcgen_core::facet_mask::FacetMask;
        use pcgen_core::slot_algebra::{
            ChassisSpec, MagicPowerSource, MagicTrackSpec, PrepModel, SaveGrades, SlotNode,
            SlotPayload, SlotTree,
        };

        let mut pack = CompiledRulePack::default();
        let mut sorc = ClassDefinition::new("Sorcerer", "Sorcerer");
        sorc.casting_type = CastingType::Spontaneous;
        sorc.spell_power = SpellPowerType::Arcane;
        sorc.spellcasting_ability = Some("CHA".to_string());
        sorc.spell_slots.insert(1, vec![4, 3]);
        sorc.spell_slots.insert(4, vec![6, 6, 3]);
        pack.classes.insert("Sorcerer".to_string(), sorc);

        let mut sorc_tree = SlotTree::new(
            "Sorcerer",
            ChassisSpec::new(
                ContainerKind::BaseClass,
                6,
                BabGrade::Poor,
                SaveGrades::new(SaveGrade::Poor, SaveGrade::Poor, SaveGrade::Good),
                2,
                FacetMask::SPELLCRAFT,
            ),
        );
        if let Err(err) = sorc_tree.insert_node(SlotNode::new(
            "features.sorcerer",
            1,
            SlotPayload::Container {
                attrs: BTreeMap::new(),
            },
        )) {
            panic!("insert sorcerer container: {err}");
        }
        if let Err(err) = sorc_tree.insert_node(SlotNode::new(
            "features.sorcerer.magic",
            1,
            SlotPayload::MagicTrack(MagicTrackSpec::new(
                "sorcerer",
                MagicPowerSource::Arcane,
                PrepModel::SpontaneousKnown,
                "CHA",
                "Sorcerer",
                9,
            )),
        )) {
            panic!("insert sorcerer magic track: {err}");
        }
        pack.slot_trees.insert("Sorcerer".to_string(), sorc_tree);

        let mut dd_cls = ClassDefinition::new("Dragon Disciple", "Dragon Disciple");
        dd_cls.is_prestige = true;
        pack.classes.insert("Dragon Disciple".to_string(), dd_cls);
        let dd_tree = match crate::magic::track_advancement::dragon_disciple_slot_tree() {
            Ok(tree) => tree,
            Err(err) => panic!("dragon disciple tree: {err}"),
        };
        pack.slot_trees
            .insert("Dragon Disciple".to_string(), dd_tree);

        let mut burning = SpellDefinition::new("burning_hands", "Burning Hands");
        burning.school = "Evocation".to_string();
        burning.class_levels.insert("Sorcerer".to_string(), 1);
        pack.spells.insert("burning_hands".to_string(), burning);

        let mut scorching = SpellDefinition::new("scorching_ray", "Scorching Ray");
        scorching.school = "Evocation".to_string();
        scorching.class_levels.insert("Sorcerer".to_string(), 2);
        pack.spells.insert("scorching_ray".to_string(), scorching);

        let engine = Engine::new(pack);
        let staff = TriggerItem {
            kind: TriggerKind::Staff,
            caster_level: 8,
            charges: 6,
            casting_track: "Sorcerer".to_string(),
            powers: BTreeMap::from([
                (
                    "Burning Hands".to_string(),
                    TriggerPower {
                        spell: "Burning Hands".to_string(),
                        spell_list: "Sorcerer".to_string(),
                        heightened_level: None,
                        base_charges: 1,
                    },
                ),
                (
                    "Scorching Ray".to_string(),
                    TriggerPower {
                        spell: "Scorching Ray".to_string(),
                        spell_list: "Sorcerer".to_string(),
                        heightened_level: None,
                        base_charges: 2,
                    },
                ),
            ]),
        };
        let req = StaffRechargeRequest {
            actor: ActorId::new("self"),
            staff_id: "staff_ember".to_string(),
            staff,
            sacrificed_slot_level: 2,
            sacrificed_slot_pool: SlotPoolKind::General,
        };

        // Base Sorcerer 1 lacks level-2 spell slots -> rejected.
        let mut draft = CharacterDraft {
            horizon_lens: Some(HorizonLens::pf1_core()),
            ..Default::default()
        };
        draft.stats.insert("CHA".to_string(), 16);
        draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Sorcerer", 1, 6, 0)],
        ));
        draft.spells.push(DraftSpell {
            name: "Burning Hands".to_string(),
            level: 1,
            class_id: Some("Sorcerer".to_string()),
            times_memorized: 0,
            book: None,
        });
        let mut ledger = EncounterLedger::new();
        assert!(engine.recharge_staff(&draft, &mut ledger, &req).is_err());

        // Adding Dragon Disciple 4 (+3 SlotTree Sorcerer levels -> effective Sorcerer 4 -> level-2 slots) succeeds!
        for lvl in 1..=4 {
            draft.advancement.push(AdvancementFrame::new(
                1 + lvl,
                vec![AdvancementLane::primary("Dragon Disciple", lvl, 12, 0)],
            ));
        }
        draft.decisions.push(DecisionRecord::permanent(
            "features.dragon_disciple.casting.arcane_track",
            3,
            "sorcerer",
        ));
        let recharged = match engine.recharge_staff(&draft, &mut ledger, &req) {
            Ok(res) => res,
            Err(err) => {
                panic!("SlotTree prestige Sorcerer 1 / DD 4 should recharge L2 staff: {err}")
            }
        };
        assert_eq!(recharged.new_charges, 7);
    }
}
