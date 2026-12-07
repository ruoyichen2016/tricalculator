//! Chronological qualification. Numeric availability is not a certificate of legality.

mod feats;
mod requirements;
mod retrain;
mod skills;
mod spells;

use self::feats::PoolFeatAudit;
use self::retrain::RetrainFeatAudit;
use crate::{CharacterDraft, Engine};
use pcgen_core::{build::*, EntityCategory};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize)]
pub struct BuildAudit {
    pub recorded_through: u32,
    #[serde(default)]
    pub tags: Vec<RuleTag>,
    pub decisions: Vec<RuleDecision>,
}

impl BuildAudit {
    pub fn is_npc(&self) -> bool {
        self.tags.contains(&RuleTag::Npc)
    }

    pub fn finalize_tags(&mut self, is_gestalt: bool) {
        let mut all_tags = std::collections::BTreeSet::new();
        if is_gestalt {
            all_tags.insert(RuleTag::Gestalt);
        }
        for dec in &self.decisions {
            for tag in &dec.tags {
                all_tags.insert(*tag);
            }
        }
        self.tags = all_tags.into_iter().collect();
    }

    pub fn errors(&self) -> Vec<String> {
        self.decisions
            .iter()
            .filter(|d| d.status == DecisionStatus::Failed)
            .map(|d| format!("Level {}: {}: {}", d.level, d.subject, d.explanation))
            .collect()
    }

    pub fn status(&self) -> DecisionStatus {
        for status in [
            DecisionStatus::Failed,
            DecisionStatus::MissingEvidence,
            DecisionStatus::NeedsRuling,
            DecisionStatus::NotImplemented,
        ] {
            if self.decisions.iter().any(|d| d.status == status) {
                return status;
            }
        }
        DecisionStatus::Satisfied
    }

    /// Status across all checked character/history steps, excluding the global
    /// row-0 engine `Coverage` scope disclaimer so clean builds do not display
    /// `Not Implemented` as their primary badge.
    pub fn verified_status(&self) -> DecisionStatus {
        for status in [
            DecisionStatus::Failed,
            DecisionStatus::MissingEvidence,
            DecisionStatus::NeedsRuling,
            DecisionStatus::NotImplemented,
        ] {
            if self
                .decisions
                .iter()
                .filter(|d| !(d.level == 0 && d.subject == "Coverage"))
                .any(|d| d.status == status)
            {
                return status;
            }
        }
        DecisionStatus::Satisfied
    }
}

pub(super) fn decision(
    level: u32,
    subject: &str,
    status: DecisionStatus,
    explanation: impl Into<String>,
    source: Option<&str>,
) -> RuleDecision {
    RuleDecision {
        level,
        subject: subject.into(),
        status,
        tags: Vec::new(),
        explanation: explanation.into(),
        source: source.map(str::to_owned),
    }
}

pub(super) fn decision_with_tags(
    level: u32,
    subject: &str,
    status: DecisionStatus,
    tags: Vec<RuleTag>,
    explanation: impl Into<String>,
    source: Option<&str>,
) -> RuleDecision {
    RuleDecision {
        level,
        subject: subject.into(),
        status,
        tags,
        explanation: explanation.into(),
        source: source.map(str::to_owned),
    }
}

impl Engine {
    fn audit_identity_requirements(
        &self,
        d: &CharacterDraft,
        history: &BuildHistory,
        out: &mut Vec<RuleDecision>,
    ) {
        if let Some(race_entity) = self.find_identity_entity(EntityCategory::Race, &d.race_id) {
            out.extend(self.requirements_at(d, race_entity, 1, history.recorded_through >= 1));
        }
        for template in &d.templates {
            if let Some(template_entity) =
                self.find_identity_entity(EntityCategory::Template, template)
            {
                out.extend(self.requirements_at(
                    d,
                    template_entity,
                    1,
                    history.recorded_through >= 1,
                ));
            }
        }
        self.audit_creature_body_and_acquired_templates(d, Some(history), out);
        self.audit_domain_requirements(d, history, out);
        self.audit_equipment_and_modifier_requirements(d, history, out);
    }

    fn audit_creature_body_and_acquired_templates(
        &self,
        d: &CharacterDraft,
        history: Option<&BuildHistory>,
        out: &mut Vec<RuleDecision>,
    ) {
        let max_level = d.total_level().max(1);
        let mut chronological_acquired = d.acquired_templates.clone();
        chronological_acquired.sort_by_key(|step| step.acquired_at_level);
        let mut prior_acquired = Vec::with_capacity(chronological_acquired.len());
        for step in &chronological_acquired {
            if step.acquired_at_level == 0 || step.acquired_at_level > max_level {
                out.push(decision(
                    step.acquired_at_level,
                    &step.template_id,
                    DecisionStatus::Failed,
                    format!(
                        "Acquired template '{}' scheduled at level {}, outside character levels 1..={max_level}",
                        step.template_id, step.acquired_at_level
                    ),
                    None,
                ));
                continue;
            }
            if let Some(history) = history {
                if let Some(template_entity) =
                    self.find_identity_entity(EntityCategory::Template, &step.template_id)
                {
                    let mut before = d
                        .build_at(step.acquired_at_level, history.events.len())
                        .unwrap_or_else(|_| d.clone());
                    // Prevent an acquired template from self-bootstrapping its own prerequisites:
                    // only templates acquired strictly before `step` are active at qualification time.
                    before.acquired_templates = prior_acquired.clone();
                    before
                        .templates
                        .retain(|name| !name.eq_ignore_ascii_case(&step.template_id));
                    out.extend(self.requirements_at(
                        &before,
                        template_entity,
                        step.acquired_at_level,
                        history.recorded_through >= step.acquired_at_level,
                    ));
                }
            }
            prior_acquired.push(step.clone());
        }
        let resolution = crate::effects::resolve_draft_creature_body(self.pack(), d);
        for message in resolution.diagnostics {
            let diag_level = d
                .acquired_templates
                .iter()
                .map(|step| step.acquired_at_level)
                .max()
                .unwrap_or(1);
            out.push(decision(
                diag_level,
                "Creature body",
                DecisionStatus::Failed,
                message,
                None,
            ));
        }
    }

    fn audit_domain_requirements(
        &self,
        d: &CharacterDraft,
        history: &BuildHistory,
        out: &mut Vec<RuleDecision>,
    ) {
        let mut seen_domains = BTreeSet::new();
        let mut domain_entries: Vec<(&str, u32)> = Vec::new();
        for frame in &d.advancement {
            for lane in &frame.lanes {
                for domain in &lane.domains {
                    let key = domain.trim().to_ascii_lowercase();
                    if !key.is_empty() && seen_domains.insert(key) {
                        domain_entries.push((domain.as_str(), frame.character_level.max(1)));
                    }
                }
            }
        }
        for domain in &d.domains {
            let key = domain.trim().to_ascii_lowercase();
            if !key.is_empty() && seen_domains.insert(key) {
                domain_entries.push((domain.as_str(), 1));
            }
        }
        for (domain, domain_level) in domain_entries {
            if let Some(domain_entity) = self.find_identity_entity(EntityCategory::Domain, domain) {
                out.extend(self.requirements_at(
                    d,
                    domain_entity,
                    domain_level,
                    history.recorded_through >= domain_level,
                ));
            }
        }
    }

    fn audit_equipment_and_modifier_requirements(
        &self,
        d: &CharacterDraft,
        history: &BuildHistory,
        out: &mut Vec<RuleDecision>,
    ) {
        if d.equipment.is_empty() && d.equipment_modifiers.is_empty() {
            return;
        }
        let current_level = d.total_level().max(1);
        let complete = history.recorded_through >= current_level;
        // Reconstruct materialized chronological character state, then re-attach
        // current equipment & modifier selections (`build_at` clears gear so gear
        // cannot satisfy historical feat/class prerequisites).
        let mut current = d.materialized().unwrap_or_else(|_| d.clone());
        current.build_history = None;
        current.equipment = d.equipment.clone();
        current.equipment_modifiers = d.equipment_modifiers.clone();
        current.equipment_base_items = d.equipment_base_items.clone();
        current.equipment_display_names = d.equipment_display_names.clone();
        current.equip_slots = d.equip_slots.clone();

        let mut seen_equipment = BTreeSet::new();
        let mut seen_mods = BTreeSet::new();
        let mut modifiers_to_check: Vec<String> = Vec::new();

        for item in &d.equipment {
            let key_lower = item.to_ascii_lowercase();
            let lookup = d
                .equipment_display_names
                .get(&key_lower)
                .or_else(|| d.equipment_base_items.get(&key_lower))
                .map(String::as_str)
                .unwrap_or(item.as_str())
                .trim();
            if seen_equipment.insert(lookup.to_ascii_lowercase()) {
                if let Some(entity) = self
                    .find_equipment_entity(lookup)
                    .or_else(|| self.find_equipment_entity(item))
                {
                    out.extend(self.requirements_at(&current, entity, current_level, complete));
                }
            }
            if let Some(def) = self.pack().equipment.get(lookup).or_else(|| {
                self.pack()
                    .equipment
                    .iter()
                    .find(|(k, def)| {
                        k.eq_ignore_ascii_case(lookup) || def.name.eq_ignore_ascii_case(lookup)
                    })
                    .map(|(_, def)| def)
            }) {
                for intrinsic_mod in &def.equipment_mods {
                    if seen_mods.insert(intrinsic_mod.to_ascii_lowercase()) {
                        modifiers_to_check.push(intrinsic_mod.clone());
                    }
                }
            }
        }
        for mods in d.equipment_modifiers.values() {
            for modifier in mods {
                if seen_mods.insert(modifier.to_ascii_lowercase()) {
                    modifiers_to_check.push(modifier.clone());
                }
            }
        }

        for modifier in &modifiers_to_check {
            if let Some(mod_entity) = self.find_equipmod_entity(modifier) {
                out.extend(self.requirements_at(&current, mod_entity, current_level, complete));
            }
        }
    }

    fn audit_gestalt_frame_rules(
        &self,
        frame: &pcgen_core::AdvancementFrame,
        out: &mut Vec<RuleDecision>,
    ) {
        let n = frame.character_level;
        let prestige_lanes: Vec<_> = frame
            .lanes
            .iter()
            .filter(|l| self.class(&l.class_id).is_some_and(|c| c.is_prestige))
            .collect();
        if prestige_lanes.len() >= 2 {
            let names: Vec<_> = prestige_lanes.iter().map(|l| l.class_id.as_str()).collect();
            out.push(decision_with_tags(
                n,
                "Gestalt prestige",
                DecisionStatus::NeedsRuling,
                vec![RuleTag::Gestalt, RuleTag::Npc],
                format!(
                    "Level {n} combines multiple prestige classes ({}); violates PC Gestalt RAW (UA p.72), relaxed as NPC",
                    names.join(", ")
                ),
                None,
            ));
        }
        let mut tracks_advanced = BTreeMap::<String, usize>::new();
        for lane in &frame.lanes {
            if let Some(c) = self.class(&lane.class_id) {
                if c.spellcasting_ability.is_some() && !c.is_prestige {
                    *tracks_advanced.entry(c.id.clone()).or_default() += 1;
                }
            }
            for adv in &lane.advances {
                *tracks_advanced.entry(adv.clone()).or_default() += 1;
            }
        }
        for (track, count) in tracks_advanced {
            if count >= 2 {
                out.push(decision_with_tags(
                    n,
                    "Casting advancement",
                    DecisionStatus::NeedsRuling,
                    vec![RuleTag::Gestalt, RuleTag::Npc],
                    format!(
                        "Level {n} advances casting track `{track}` on multiple lanes simultaneously; relaxed as NPC",
                    ),
                    None,
                ));
            }
        }
    }

    fn audit_class_frames(
        &self,
        d: &CharacterDraft,
        history: &BuildHistory,
        out: &mut Vec<RuleDecision>,
        can_cast_entry_spell: &dyn Fn(&CharacterDraft, &str, &str) -> bool,
    ) {
        let mut class_counts = BTreeMap::new();
        for (i, frame) in d.advancement.iter().enumerate() {
            let n = frame.character_level;
            if n != i as u32 + 1 {
                out.push(decision(
                    n,
                    "Class level",
                    DecisionStatus::Failed,
                    "Character levels must be consecutive and ordered",
                    None,
                ));
            }
            let before = match d.build_at(n.saturating_sub(1), history.events.len()) {
                Ok(b) => b,
                Err(e) => {
                    out.push(decision(
                        n,
                        "Build history",
                        DecisionStatus::Failed,
                        e.to_string(),
                        None,
                    ));
                    continue;
                }
            };
            self.audit_gestalt_frame_rules(frame, out);

            for lane in &frame.lanes {
                let count = class_counts.entry(&lane.class_id).or_insert(0u32);
                *count += 1;
                let Some(c) = self.class(&lane.class_id) else {
                    out.push(decision(
                        n,
                        &lane.class_id,
                        DecisionStatus::NotImplemented,
                        "Unknown class",
                        None,
                    ));
                    continue;
                };
                if lane.class_level != *count || lane.class_level > c.max_level {
                    out.push(decision(
                        n,
                        &lane.class_id,
                        DecisionStatus::Failed,
                        "Class level is out of sequence or exceeds the class table",
                        None,
                    ));
                }
                if *count == 1 {
                    out.extend(self.audit_class_entry(
                        &before,
                        &lane.class_id,
                        c.is_prestige,
                        n,
                        history.recorded_through,
                        can_cast_entry_spell,
                    ));
                }
            }

            let after = match d.build_at(n, history.events.len()) {
                Ok(a) => a,
                Err(e) => {
                    out.push(decision(
                        n,
                        "Build history",
                        DecisionStatus::Failed,
                        e.to_string(),
                        None,
                    ));
                    continue;
                }
            };
            let mut errors = Vec::new();
            crate::magic::casting_levels(self.pack(), &after, &mut errors);
            for e in errors {
                if !out.iter().any(|r| r.explanation == e) {
                    out.push(decision(
                        n,
                        "Casting advancement",
                        DecisionStatus::Failed,
                        e,
                        None,
                    ));
                }
            }

            let after_state = self.apply_effects(&after);
            if let Some(skill_decision) =
                self.audit_level_skill_budget(frame, &after, &after_state, history)
            {
                out.push(skill_decision);
            }
            out.push(self.audit_level_feat_slots(
                &after,
                &after_state,
                n,
                history.recorded_through,
            ));
        }
    }

    fn audit_events(
        &self,
        d: &CharacterDraft,
        history: &BuildHistory,
        out: &mut Vec<RuleDecision>,
    ) {
        for (i, event) in history.events.iter().enumerate() {
            let before = match d.build_at(event.level, i) {
                Ok(b) => b,
                Err(e) => {
                    out.push(decision(
                        event.level,
                        "Build history",
                        DecisionStatus::Failed,
                        e.to_string(),
                        None,
                    ));
                    continue;
                }
            };
            match &event.action {
                Acquisition::PoolFeat { name, pool } => {
                    out.extend(self.audit_pool_feat(PoolFeatAudit {
                        draft: d,
                        before: &before,
                        level: event.level,
                        event_index: i,
                        name,
                        pool,
                        recorded_through: history.recorded_through,
                    }));
                }
                Acquisition::Feat { name } => out.extend(self.feat_acquisition(
                    &before,
                    name,
                    event.level,
                    history.recorded_through >= event.level,
                )),
                Acquisition::RetrainFeat { old, new } => {
                    out.extend(self.audit_retrain_feat(RetrainFeatAudit {
                        draft: d,
                        history,
                        before: &before,
                        level: event.level,
                        event_index: i,
                        old,
                        new,
                    }));
                }
                Acquisition::Skill { name, ranks } => {
                    out.push(self.audit_skill_rank_cap(&before, event.level, name, *ranks));
                }
                Acquisition::Spell { spell } => {
                    out.extend(self.audit_spell_acquisition(d, &before, event.level, i, spell));
                }
                Acquisition::CoreSpontaneousSpell { record, .. } => {
                    out.extend(self.audit_core_spontaneous_spell(
                        d,
                        &before,
                        event.level,
                        i,
                        record,
                    ));
                }
                Acquisition::AbilityIncrease { .. } => {
                    let count = history.events[..=i]
                        .iter()
                        .filter(|e| matches!(e.action, Acquisition::AbilityIncrease { .. }))
                        .count() as u32;
                    if count > event.level / 4 {
                        out.push(decision(
                            event.level,
                            "Ability increase",
                            DecisionStatus::Failed,
                            "Standard level-up ability increases are available every four levels",
                            None,
                        ));
                    }
                }
                _ => {}
            }
        }
    }

    pub fn audit_build(&self, d: &CharacterDraft) -> BuildAudit {
        self.audit_build_with_entry_spell_check(d, &|before, track, spell| {
            self.can_cast_known_entry_spell(before, track, spell)
        })
    }

    /// Audit build chronology using a caller-supplied spell-castability predicate
    /// for `ClassMagic::entry_spells_any` checks (allowing `pcgen-engine` to wire
    /// full `cast_preview` while keeping `pcgen-engine-core` free of encounter actions).
    pub fn audit_build_with_entry_spell_check(
        &self,
        d: &CharacterDraft,
        can_cast_entry_spell: &dyn Fn(&CharacterDraft, &str, &str) -> bool,
    ) -> BuildAudit {
        let mut out = BuildAudit {
            recorded_through: 0,
            tags: Vec::new(),
            decisions: Vec::new(),
        };
        let Some(history) = &d.build_history else {
            self.audit_creature_body_and_acquired_templates(d, None, &mut out.decisions);
            out.decisions.push(decision(
                0,
                "Build history",
                DecisionStatus::MissingEvidence,
                "No acquisition history. Final skills, feats and spells cannot prove earlier prerequisites.",
                None,
            ));
            out.finalize_tags(d.is_gestalt());
            return out;
        };
        out.recorded_through = history.recorded_through;
        if history.recorded_through > d.total_level() {
            out.decisions.push(decision(
                0,
                "Build history",
                DecisionStatus::Failed,
                "Completeness exceeds recorded character levels",
                None,
            ));
        }
        if let Err(e) = d.materialized() {
            out.decisions.push(decision(
                0,
                "Build history",
                DecisionStatus::Failed,
                e.to_string(),
                None,
            ));
            out.finalize_tags(d.is_gestalt());
            return out;
        }
        if history.recorded_through < d.total_level() {
            out.decisions.push(decision(
                0,
                "Build history",
                DecisionStatus::MissingEvidence,
                "Some levels have incomplete acquisition records",
                None,
            ));
        }

        self.audit_identity_requirements(d, history, &mut out.decisions);
        self.audit_class_frames(d, history, &mut out.decisions, can_cast_entry_spell);
        self.audit_events(d, history, &mut out.decisions);

        out.decisions.push(decision(
            0,
            "Coverage",
            DecisionStatus::NotImplemented,
            "Chronology, race/template/domain/equipment/equipment-modifier requirements, per-level skill-point budgets, skill rank caps, class entry, recorded feat prerequisites, ordinary/pool feat slot quotas, spell-list eligibility, pack-driven modeled spontaneous known-spell quotas, recorded feat retraining dependencies and original-acquisition-time retraining legality are audited. Unmodeled spontaneous known-spell tables, external campaign/regional evidence, PHB II retraining table approval and unmodeled special feat/skill exceptions remain outside automated certification.",
            None,
        ));
        out.finalize_tags(d.is_gestalt());
        out
    }

    /// Adapt an incomplete forum chronology without inventing omitted selections.
    pub fn audit_sequence(&self, d: &CharacterDraft, feats: &[(u32, String)]) -> BuildAudit {
        self.audit_sequence_with_entry_spell_check(d, feats, &|before, track, spell| {
            self.can_cast_known_entry_spell(before, track, spell)
        })
    }

    pub fn audit_sequence_with_entry_spell_check(
        &self,
        d: &CharacterDraft,
        feats: &[(u32, String)],
        can_cast_entry_spell: &dyn Fn(&CharacterDraft, &str, &str) -> bool,
    ) -> BuildAudit {
        let mut input = d.clone();
        input.build_history = Some(BuildHistory {
            initial_stats: d.stats.clone(),
            initial_alignment: d.alignment.clone(),
            recorded_through: 0,
            events: feats
                .iter()
                .filter(|(n, _)| *n <= d.total_level())
                .map(|(level, name)| BuildEvent {
                    level: *level,
                    action: Acquisition::Feat { name: name.clone() },
                })
                .collect(),
        });
        self.audit_build_with_entry_spell_check(&input, can_cast_entry_spell)
    }
}
