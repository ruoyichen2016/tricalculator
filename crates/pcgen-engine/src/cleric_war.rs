//! SRD War domain: source-bound automatic favored-weapon feats.
use crate::{CharacterDraft, Engine};
pub(crate) fn active_grant(d: &CharacterDraft) -> Option<&pcgen_core::class_play::ClericWarWeapon> {
    let record = d.class_play.divine.cleric_war_weapon.as_ref()?;
    if let Some(alignment) = record.deity_alignment.as_deref() {
        let (law, good) = crate::spontaneous_domain::cleric_alignment_axes(&d.alignment).ok()?;
        let (deity_law, deity_good) =
            crate::spontaneous_domain::cleric_alignment_axes(alignment).ok()?;
        if (law - deity_law).abs() + (good - deity_good).abs() > 1
            || (law, good) == (0, 0) && (deity_law, deity_good) != (0, 0)
        {
            return None;
        }
    }
    (d.level_in_class("Cleric") > 0
        && crate::cleric_faith::active(d)
        && d.domains
            .iter()
            .any(|domain| domain.eq_ignore_ascii_case("War"))
        && d.deity
            .as_deref()
            .is_some_and(|deity| deity.eq_ignore_ascii_case(&record.deity))
        && !record.source.trim().is_empty())
    .then_some(record)
}
impl Engine {
    pub fn bind_cleric_war_weapon(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::cleric_faith::require(d)?;
        if !actual
            || d.level_in_class("Cleric") == 0
            || !d
                .domains
                .iter()
                .any(|domain| domain.eq_ignore_ascii_case("War"))
            || d.class_play.divine.cleric_war_weapon.is_some()
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Record the actual acquired Cleric War domain and deity-favored weapon source once",
            )?;
        }
        let deity=d.deity.as_deref().filter(|deity|!deity.trim().is_empty()).ok_or("A favored-weapon deity identity is required; a cause alone does not identify a weapon")?;
        let definition = self
            .pack()
            .deities
            .values()
            .find(|entry| {
                entry.id.eq_ignore_ascii_case(deity) || entry.name.eq_ignore_ascii_case(deity)
            })
            .ok_or("Selected deity unavailable in the native catalog")?;
        if definition.valid_for_deity == Some(false) || definition.valid_for_follower == Some(false)
        {
            return Err("The cataloged deity is not available for this Cleric follower")?;
        }
        if let Some(alignment) = definition.alignment.as_deref() {
            let (law, good) = crate::spontaneous_domain::cleric_alignment_axes(&d.alignment)?;
            let (deity_law, deity_good) =
                crate::spontaneous_domain::cleric_alignment_axes(alignment)?;
            if (law - deity_law).abs() + (good - deity_good).abs() > 1
                || (law, good) == (0, 0) && (deity_law, deity_good) != (0, 0)
            {
                return Err("Cleric deity alignment must be within one step; a true-neutral Cleric requires a true-neutral deity")?;
            }
        }
        let weapon = definition
            .favored_weapon
            .as_deref()
            .filter(|weapon| !weapon.trim().is_empty())
            .ok_or("Selected deity has no explicit favored weapon")?;
        let proficiency = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.id.entity_type.eq_ignore_ascii_case("weaponprof")
                    && (entity.name.eq_ignore_ascii_case(weapon)
                        || entity.id.key.eq_ignore_ascii_case(weapon))
            })
            .ok_or("Favored weapon lacks a native proficiency identity")?;
        let categories = ["Simple", "Martial", "Exotic"]
            .into_iter()
            .filter(|category| {
                proficiency
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case(category))
            })
            .count();
        if categories != 1 {
            return Err("Favored weapon needs one unambiguous native Simple/Martial/Exotic proficiency category")?;
        }
        let martial = proficiency
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Martial"));
        if !martial
            && !proficiency
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Simple"))
        {
            return Err("Exotic or unclassified favored weapons need their own proficiency eligibility workflow; War does not grant Exotic Weapon Proficiency")?;
        }
        let focus = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case("Weapon Focus")
            })
            .ok_or("Weapon Focus definition unavailable")?;
        let martial_feat = if martial {
            Some(
                self.pack()
                    .entities
                    .iter()
                    .find(|entity| {
                        entity.category == pcgen_core::EntityCategory::Feat
                            && entity
                                .name
                                .eq_ignore_ascii_case("Martial Weapon Proficiency")
                    })
                    .ok_or("Martial Weapon Proficiency definition unavailable")?
                    .id
                    .key
                    .clone(),
            )
        } else {
            None
        };
        let mut state = d.class_play.clone();
        state.divine.cleric_war_weapon = Some(pcgen_core::class_play::ClericWarWeapon {
            deity: deity.into(),
            weapon: proficiency.name.clone(),
            focus_feat: focus.id.key.clone(),
            martial_feat,
            source: source.trim().into(),
            seconds: state.scene.encounter.seconds,
            deity_alignment: definition.alignment.clone(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Cleric War-domain Weapon Focus bound to {}; martial proficiency {}. No extra feat choice, weapon substitution or resource payment. Source: {source}",proficiency.name,martial)])
    }
}

impl Engine {
    pub fn retire_cleric_war_weapon(
        &self,
        d: &CharacterDraft,
        reason: &str,
        source: &str,
        actual: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual
            || source.trim().is_empty()
            || source.len() > 1000
            || !matches!(reason, "deity_change" | "domain_loss" | "source_ended")
        {
            return Err("Record the actual end of the old War-domain source and its reason")?;
        }
        let record = d
            .class_play
            .divine
            .cleric_war_weapon
            .as_ref()
            .ok_or("No recorded War weapon source to retire")?;
        if active_grant(d).is_some() {
            return Err("The old War source is still active; this operation does not freely replace a favored weapon")?;
        }
        if reason == "deity_change"
            && d.deity
                .as_deref()
                .is_some_and(|deity| deity.eq_ignore_ascii_case(&record.deity))
        {
            return Err("The recorded deity has not changed")?;
        }
        if reason == "domain_loss"
            && d.domains
                .iter()
                .any(|domain| domain.eq_ignore_ascii_case("War"))
        {
            return Err("War is still selected; use the actual source-ending cause")?;
        }
        let mut state = d.class_play.clone();
        let previous = state
            .divine
            .cleric_war_weapon
            .take()
            .ok_or("War source disappeared")?;
        state
            .divine
            .cleric_war_history
            .push(pcgen_core::class_play::ClericWarRetirement {
                grant: previous,
                seconds: state.scene.encounter.seconds,
                reason: reason.into(),
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec![format!("Inactive War-domain source retired to history after {reason}; no independent feat or base proficiency removed, no new weapon granted. Bind a later actually acquired grant through its own source operation. Source: {source}")])
    }
}
