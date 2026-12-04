//! SRD Weapon Finesse and Complete Warrior's unconditional Swashbuckler grant.
use crate::{CharacterDraft, Engine};
pub(crate) fn eligible(weapon: &pcgen_core::EquipmentDefinition, natural: bool) -> bool {
    natural
        || weapon
            .wield
            .as_deref()
            .is_some_and(|wield| wield.eq_ignore_ascii_case("Light"))
        || [
            weapon.name.as_str(),
            weapon.proficiency.as_deref().unwrap_or(""),
        ]
        .iter()
        .any(|name| {
            ["Unarmed Strike", "Rapier", "Whip", "Spiked Chain"]
                .iter()
                .any(|allowed| name.eq_ignore_ascii_case(allowed))
        })
}
pub(crate) fn active(d: &CharacterDraft, snapshot: &crate::CharacterSnapshot) -> bool {
    d.level_in_class("Swashbuckler") > 0
        || snapshot
            .active_abilities
            .iter()
            .any(|id| id.eq_ignore_ascii_case("weapon_finesse"))
}
pub(crate) fn attack_delta(
    d: &CharacterDraft,
    snapshot: &crate::CharacterSnapshot,
    weapon: &pcgen_core::EquipmentDefinition,
    natural: bool,
) -> Result<i32, String> {
    let choice = match d
        .class_play
        .combat
        .tactics
        .weapon_finesse_sequences
        .get(&weapon.id)
        .and_then(|sequence| sequence.first())
    {
        Some(choice) => choice.as_ref(),
        None => d
            .class_play
            .combat
            .tactics
            .next_weapon_finesse
            .get(&weapon.id),
    };
    let Some(choice) = choice else {
        return Ok(0);
    };
    if !active(d, snapshot)
        || !eligible(weapon, natural)
        || choice.shield_check_penalty > 100
        || choice.source.trim().is_empty()
    {
        return Err("Queued Weapon Finesse no longer has an active feat, eligible weapon or actual sourced shield penalty; clear or update it".into());
    }
    let strength = (*snapshot.stats.get("STR").ok_or("Strength unavailable")? - 10).div_euclid(2);
    let dexterity = (*snapshot.stats.get("DEX").ok_or("Dexterity unavailable")? - 10).div_euclid(2);
    Ok(dexterity - strength - choice.shield_check_penalty as i32)
}
pub(crate) fn close_sequence(
    state: &mut pcgen_core::class_play::ClassPlay,
    equipment: &str,
    facts: &mut Vec<String>,
) {
    if let Some(sequence) = state
        .combat
        .tactics
        .weapon_finesse_sequences
        .remove(equipment)
    {
        if !sequence.is_empty() {
            facts.push(format!("Weapon {equipment}: {} unused ordered ability choices cleared at the end of the attack routine; omitted attacks were not granted or rolled.",sequence.len()));
        }
    }
}
impl Engine {
    /// Each entry is one matching actual attack, including a miss; confirmation
    /// is part of that attack and does not consume another entry.
    pub fn queue_weapon_finesse_sequence(
        &self,
        d: &CharacterDraft,
        equipment: &str,
        modes: &[bool],
        shield_check_penalty: u32,
        source: &str,
        actual_context: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if modes.is_empty() || modes.len() > 32 {
            return Err("Record between one and 32 ordered Strength/Dexterity choices for this weapon's actual upcoming attacks".into());
        }
        let mut result = self.queue_weapon_finesse(
            d,
            equipment,
            true,
            shield_check_penalty,
            source,
            actual_context,
        )?;
        let choice = result
            .state
            .combat
            .tactics
            .next_weapon_finesse
            .remove(equipment)
            .ok_or("Validated finesse choice disappeared")?;
        result.state.combat.tactics.weapon_finesse_sequences.insert(
            equipment.into(),
            modes
                .iter()
                .map(|mode| mode.then(|| choice.clone()))
                .collect(),
        );
        result.facts=vec![format!("Weapon {equipment}: {} actual upcoming attacks have ordered ability choices [{}]. Each matching attack, hit or miss, consumes one entry; confirmation and Lucky consume no extra entry. No attacks, hands, actions or iterative bonuses are granted. Supported routine and own-turn endings clear unused sequence entries; update changed shield/weapon facts before attacks. Source: {source}",modes.len(),modes.iter().map(|mode|if *mode {"DEX"} else {"STR"}).collect::<Vec<_>>().join(", "))];
        Ok(result)
    }
    pub fn queue_weapon_finesse(
        &self,
        d: &CharacterDraft,
        equipment: &str,
        use_finesse: bool,
        shield_check_penalty: u32,
        source: &str,
        actual_context: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .weapon_finesse_sequences
            .remove(equipment);
        if !use_finesse {
            state.combat.tactics.next_weapon_finesse.remove(equipment);
            return crate::feature_resolution::finish(state,true,vec![format!("Pending Weapon Finesse cleared for {equipment}; ordinary Strength remains in use.")]);
        }
        if !actual_context
            || shield_check_penalty > 100
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Confirm actual appropriately sized weapon and current shield-check penalty with bounded source evidence".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let weapon = snapshot
            .equipment
            .iter()
            .find(|weapon| weapon.id == equipment)
            .ok_or("Select current actual equipment for Weapon Finesse")?;
        if !active(d, &snapshot)
            || !eligible(weapon, false)
            || crate::druid_actions::equipment_is_melded(d, equipment)
        {
            return Err("Require active Weapon Finesse and an available eligible light weapon, unarmed strike, rapier, whip or spiked chain".into());
        }
        state.combat.tactics.next_weapon_finesse.insert(
            equipment.into(),
            pcgen_core::tactics::WeaponFinesseChoice {
                shield_check_penalty,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Weapon Finesse queued for the next native attack using {equipment}, including its confirmation; actual shield penalty -{shield_check_penalty}. The declaration is consumed by that attack even on a miss. No action, attack or damage bonus is granted. Source: {source}")])
    }
}
