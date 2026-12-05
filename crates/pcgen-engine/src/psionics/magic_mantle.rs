//! CPsi p.70: sourced Magic mantle UMD rank reconciliation for current drafts.
use crate::divine_mind::aura_engine::{
    reject_input, reject_missing, reject_rule, reject_unimpl, AuraContext, LegacyExt,
    MantleAuraEngine, MantleGate,
};
use crate::{CharacterDraft, Engine, EngineResult};

impl Engine {
    pub fn reconcile_magic_mantle_umd_checked(
        &self,
        d: &CharacterDraft,
        prior_cross_class_points: u32,
        source: &str,
        complete_actual_purchases: bool,
    ) -> EngineResult<CharacterDraft> {
        let gate = MantleAuraEngine::gate(d);
        let msg = "Require acquired Magic mantle and complete actual prior UMD cross-class purchase evidence, reconciled once with a source";
        gate.require_acquired("Magic", msg)?;
        let source = MantleGate::require_source(source, complete_actual_purchases, 4000, msg)?;
        reject_rule(
            !(1..=2000).contains(&prior_cross_class_points)
                || !d.magic_skill_reconciliations.is_empty(),
            msg,
        )?;
        reject_unimpl(
            d.class_play
                .scene
                .encounter
                .combat
                .get("self")
                .is_some_and(|profile| profile.hit_dice > d.total_level()),
            "Racial-HD rank ceilings require separate source-aware reconciliation",
        )?;
        let definition = AuraContext::find_skill(
            self,
            "Use Magic Device",
            "Native Use Magic Device skill is unavailable",
        )?;
        let matches: Vec<_> = d
            .skills
            .iter()
            .filter(|(name, _)| {
                name.eq_ignore_ascii_case(&definition.name)
                    || name.eq_ignore_ascii_case(&definition.id)
            })
            .collect();
        reject_missing(
            matches.len() != 1,
            "Record one unambiguous original native UMD rank entry before reconciliation",
        )?;
        let (key, &original) = matches[0];
        let additional = f64::from(prior_cross_class_points) / 2.0;
        let resulting = original + additional;
        reject_input(
            !original.is_finite()
                || original < additional
                || original < 0.0
                || resulting.fract() != 0.0
                || resulting > f64::from(d.total_level().saturating_add(3)),
            "Actual prior cross-class points must fit the original ranks and produce whole ranks within the supported native class-skill ceiling",
        )?;
        let record = pcgen_core::magic_mantle::MagicSkillReconciliation {
            skill: definition.name.clone(),
            original_ranks: original,
            prior_cross_class_points,
            additional_ranks: additional,
            resulting_ranks: resulting,
            character_level: d.total_level(),
            source: source.into(),
            mantle_sources: gate.source_pairs("Magic"),
        };
        if let Some(history) = &d.build_history {
            reject_missing(
                history.recorded_through != d.total_level()
                    || history
                        .events
                        .last()
                        .is_some_and(|event| event.level > d.total_level()),
                "Complete the ordered acquisition history through the actual current level before appending this adjustment",
            )?;
            let before = d.build_at(d.total_level(), history.events.len()).engine()?;
            reject_rule(
                key != &definition.name
                    || before.skills.get(&definition.name).copied() != Some(original)
                    || !before.magic_skill_reconciliations.is_empty(),
                "Historical UMD purchases must use the canonical skill name and materialize exactly the original current ranks without a prior adjustment",
            )?;
        }
        let mut updated = d.clone();
        updated.skills.insert(key.clone(), resulting);
        updated.magic_skill_reconciliations.push(record.clone());
        if let Some(history) = updated.build_history.as_mut() {
            history.events.push(pcgen_core::build::BuildEvent {
                level: record.character_level,
                action: pcgen_core::build::Acquisition::MagicMantleSkillRanks { record },
            });
            updated.refresh_build_projection().engine()?;
        }
        MantleGate::bump_revision(&mut updated, "Magic skill reconciliation revision overflow")?;
        Ok(updated)
    }
    pub fn reconcile_magic_mantle_umd(
        &self,
        d: &CharacterDraft,
        prior_cross_class_points: u32,
        source: &str,
        complete_actual_purchases: bool,
    ) -> Result<CharacterDraft, String> {
        self.reconcile_magic_mantle_umd_checked(
            d,
            prior_cross_class_points,
            source,
            complete_actual_purchases,
        )
        .map_err(Into::into)
    }

    pub fn require_magic_skill_reconciliation_edit_checked(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        MantleGate::require_unchanged(
            &before.magic_skill_reconciliations,
            &after.magic_skill_reconciliations,
            "Use the sourced Magic mantle rank operation instead of rewriting its retained reconciliation evidence",
        )?;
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
                reject_rule(
                    !retained || after.total_level() < record.character_level,
                    "Magic mantle rank evidence depends on its original acquired source; source loss, replacement and rollback require a separate rank reconciliation before ordinary editing",
                )?;
            }
        }
        Ok(())
    }
    pub fn require_magic_skill_reconciliation_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        self.require_magic_skill_reconciliation_edit_checked(before, after)
            .map_err(Into::into)
    }
}
