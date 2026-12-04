//! CPsi p.70: sourced Magic mantle UMD rank reconciliation for current drafts.
use crate::{CharacterDraft, Engine};
impl Engine {
    pub fn reconcile_magic_mantle_umd(
        &self,
        d: &CharacterDraft,
        prior_cross_class_points: u32,
        source: &str,
        complete_actual_purchases: bool,
    ) -> Result<CharacterDraft, String> {
        if !crate::mantle_access::acquired(d, "Magic")
            || !complete_actual_purchases
            || !(1..=2000).contains(&prior_cross_class_points)
            || source.trim().is_empty()
            || source.len() > 4000
            || !d.magic_skill_reconciliations.is_empty()
        {
            return Err("Require acquired Magic mantle and complete actual prior UMD cross-class purchase evidence, reconciled once with a source".into());
        }
        if d.class_play
            .scene
            .encounter
            .combat
            .get("self")
            .is_some_and(|profile| profile.hit_dice > d.total_level())
        {
            return Err(
                "Racial-HD rank ceilings require separate source-aware reconciliation".into(),
            );
        }
        let definition = self
            .pack()
            .skills
            .values()
            .find(|skill| skill.name.eq_ignore_ascii_case("Use Magic Device"))
            .ok_or("Native Use Magic Device skill is unavailable")?;
        let matches = d
            .skills
            .iter()
            .filter(|(name, _)| {
                name.eq_ignore_ascii_case(&definition.name)
                    || name.eq_ignore_ascii_case(&definition.id)
            })
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            return Err(
                "Record one unambiguous original native UMD rank entry before reconciliation"
                    .into(),
            );
        }
        let (key, original) = matches[0];
        let original = *original;
        let additional = f64::from(prior_cross_class_points) / 2.0;
        let resulting = original + additional;
        if !original.is_finite()
            || original < additional
            || original < 0.0
            || resulting.fract() != 0.0
            || resulting > f64::from(d.total_level().saturating_add(3))
        {
            return Err("Actual prior cross-class points must fit the original ranks and produce whole ranks within the supported native class-skill ceiling".into());
        }
        let mut mantle_sources = Vec::new();
        if let Some(record) = crate::ardent::granted_mantle(d, "Magic") {
            mantle_sources.push(("Ardent".into(), record.source.clone()));
        }
        if let Some(record) = crate::divine_mind::granted_mantle(d, "Magic") {
            mantle_sources.push(("Divine Mind".into(), record.source.clone()));
        }
        let record = pcgen_core::magic_mantle::MagicSkillReconciliation {
            skill: definition.name.clone(),
            original_ranks: original,
            prior_cross_class_points,
            additional_ranks: additional,
            resulting_ranks: resulting,
            character_level: d.total_level(),
            source: source.trim().into(),
            mantle_sources,
        };
        if let Some(history) = &d.build_history {
            if history.recorded_through != d.total_level()
                || history
                    .events
                    .last()
                    .is_some_and(|event| event.level > d.total_level())
            {
                return Err("Complete the ordered acquisition history through the actual current level before appending this adjustment".into());
            }
            let before = d.build_at(d.total_level(), history.events.len())?;
            if key != &definition.name
                || before.skills.get(&definition.name).copied() != Some(original)
                || !before.magic_skill_reconciliations.is_empty()
            {
                return Err("Historical UMD purchases must use the canonical skill name and materialize exactly the original current ranks without a prior adjustment".into());
            }
        }
        let mut updated = d.clone();
        updated.skills.insert(key.clone(), resulting);
        updated.magic_skill_reconciliations.push(record.clone());
        if let Some(history) = updated.build_history.as_mut() {
            history.events.push(pcgen_core::build::BuildEvent {
                level: record.character_level,
                action: pcgen_core::build::Acquisition::MagicMantleSkillRanks { record },
            });
            updated.refresh_build_projection()?;
        }
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Magic skill reconciliation revision overflow")?;
        Ok(updated)
    }
    pub fn require_magic_skill_reconciliation_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.magic_skill_reconciliations != after.magic_skill_reconciliations {
            return Err("Use the sourced Magic mantle rank operation instead of rewriting its retained reconciliation evidence".into());
        }
        for record in &before.magic_skill_reconciliations {
            for (class, source) in &record.mantle_sources {
                let retained = if class.eq_ignore_ascii_case("Ardent") {
                    before.ardent_mantles.iter().any(|(slot, mantle)| {
                        mantle.mantle.eq_ignore_ascii_case("Magic")
                            && mantle.source == *source
                            && after.ardent_mantles.get(slot) == Some(mantle)
                            && after.ardent_learning.get(&mantle.acquisition_class_level)
                                == before.ardent_learning.get(&mantle.acquisition_class_level)
                    }) && crate::ardent::mantle_granted(after, "Magic")
                } else if class.eq_ignore_ascii_case("Divine Mind") {
                    before.divine_mind_mantles.iter().any(|(slot, mantle)| {
                        mantle.mantle.eq_ignore_ascii_case("Magic")
                            && mantle.source == *source
                            && after.divine_mind_mantles.get(slot) == Some(mantle)
                    }) && before.divine_mind_patron == after.divine_mind_patron
                        && crate::divine_mind::mantle_granted(after, "Magic")
                } else {
                    false
                };
                if !retained || after.total_level() < record.character_level {
                    return Err("Magic mantle rank evidence depends on its original acquired source; source loss, replacement and rollback require a separate rank reconciliation before ordinary editing".into());
                }
            }
        }
        Ok(())
    }
}
