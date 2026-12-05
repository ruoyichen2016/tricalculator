//! Structural, Gestalt, variant, and faith validation for character drafts.

use super::stats::effective_class_levels;
use super::Engine;
use crate::derived::DiagnosticSink;
use crate::draft::CharacterDraft;
use crate::progression::ProgressSource;
use crate::snapshot::SnapshotDomain;
use pcgen_core::coords::ExtensionPackId;
use pcgen_core::decisions::FcbChoiceTarget;
use pcgen_core::extensions::{
    parse_external_symbol, verify_extension_pins, ExtensionDiagnostic, ExtensionPin,
};
use pcgen_core::{plan_gestalt, DivineTrack, GestaltPolicy, LaneId};
use std::collections::{BTreeMap, BTreeSet};

impl Engine {
    /// Validate structural references and Gestalt policy constraints.
    pub fn validate(&self, draft: &CharacterDraft) -> Vec<String> {
        let mut sink = DiagnosticSink::default();
        self.validate_into_sink(draft, &mut sink);
        sink.diagnostics
    }

    pub(super) fn validate_into_sink(
        &self,
        draft: &CharacterDraft,
        sink: &mut DiagnosticSink,
    ) -> Vec<ExtensionDiagnostic> {
        if let Some(race) = self.race(&draft.race_id) {
            if draft.character_type.eq_ignore_ascii_case("PC") {
                match race.playability {
                    pcgen_core::RacePlayability::NonPlayable => {
                        sink.push(
                            SnapshotDomain::CoreStats,
                            format!(
                                "race `{}` is non-playable (`LA: —`) for PC characters",
                                race.name
                            ),
                        );
                    }
                    pcgen_core::RacePlayability::CohortOnly => {
                        sink.push(
                            SnapshotDomain::CoreStats,
                            format!("race `{}` is cohort-only", race.name),
                        );
                    }
                    pcgen_core::RacePlayability::Playable => {}
                }
            }
        }
        for entry in effective_class_levels(&self.pack, draft) {
            if self.class(&entry.class_id).is_none() {
                sink.push(
                    SnapshotDomain::CoreStats,
                    format!("unknown class `{}`", entry.class_id),
                );
            }
        }
        if draft.is_gestalt() {
            let state = self.apply_effects(draft);
            sink.merge_effect_state(&state);
            let source = ProgressSource {
                draft,
                pack: &self.pack,
                race_id: &draft.race_id,
                variables: &state.variables,
                total_level: draft.total_level(),
                diagnostics: Default::default(),
            };
            let int_mod = sink
                .record_for(SnapshotDomain::CoreStats, |diags| {
                    self.ability_modifiers(&draft.stats, diags)
                })
                .get("INT")
                .copied()
                .unwrap_or(0);
            let plan = plan_gestalt(
                &draft.advancement,
                &source,
                int_mod,
                &GestaltPolicy::default(),
            );
            for message in source.diagnostics.into_inner() {
                sink.push_many(
                    &[
                        SnapshotDomain::Combat,
                        SnapshotDomain::Skills,
                        SnapshotDomain::General,
                    ],
                    message,
                );
            }
            for diagnostic in &plan.diagnostics {
                if diagnostic.code.starts_with("gestalt.prestige_")
                    || diagnostic.code == "gestalt.dual_progression"
                {
                    sink.push(SnapshotDomain::CoreStats, diagnostic.message.clone());
                }
            }
        }
        sink.extend(
            SnapshotDomain::Psionics,
            self.divine_mind_patron_diagnostics(draft),
        );
        sink.extend(
            SnapshotDomain::Spellcasting,
            self.divine_faith_checks(draft),
        );
        sink.extend(SnapshotDomain::CoreStats, self.variant_checks(draft));
        self.extension_pin_checks(draft, sink)
    }

    /// Verify external extension pins and referenced external symbols against
    /// `self.pack.mounted_extensions`, emitting fail-closed quarantine diagnostics
    /// onto dependent [`SnapshotDomain`]s without stripping character draft inputs.
    pub(super) fn extension_pin_checks(
        &self,
        draft: &CharacterDraft,
        sink: &mut DiagnosticSink,
    ) -> Vec<ExtensionDiagnostic> {
        let mut pins_by_pack: BTreeMap<ExtensionPackId, ExtensionPin> = BTreeMap::new();
        for pin in &draft.required_extensions {
            pins_by_pack
                .entry(pin.pack_id.clone())
                .or_insert_with(|| pin.clone());
        }
        let mut referenced_by_pack: BTreeMap<ExtensionPackId, BTreeSet<String>> = BTreeMap::new();
        for sym in draft.referenced_external_symbols() {
            if let Some((pack_id, _)) = parse_external_symbol(&sym) {
                referenced_by_pack
                    .entry(pack_id.clone())
                    .or_default()
                    .insert(sym);
                pins_by_pack
                    .entry(pack_id.clone())
                    .or_insert_with(|| ExtensionPin {
                        pack_id,
                        semver: "0.0.0".to_string(),
                        content_sha256: String::new(),
                    });
            }
        }

        let all_pins: Vec<ExtensionPin> = pins_by_pack.into_values().collect();
        let mut missing_diags = Vec::new();
        let mut missing_pack_ids = BTreeSet::new();
        for diag in verify_extension_pins(&all_pins, &self.pack.mounted_extensions) {
            if let ExtensionDiagnostic::MissingExtension {
                ref pack_id,
                ref semver,
            } = diag
            {
                missing_pack_ids.insert(pack_id.clone());
                let domains = dependent_domains_for_external_pack(draft, pack_id);
                let symbols: Vec<String> = referenced_by_pack
                    .get(pack_id)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .collect();
                let reason = if symbols.is_empty() {
                    format!("missing required extension '{pack_id}' (semver {semver})")
                } else {
                    format!(
                        "missing required extension '{pack_id}' (semver {semver}) for symbols [{}]",
                        symbols.join(", ")
                    )
                };
                sink.push_many(&domains, reason);
                missing_diags.push(diag);
            }
        }

        if let Some(lens_id) = &draft.active_lens_id {
            let covered_by_missing_pack = parse_external_symbol(lens_id.as_str())
                .is_some_and(|(pack_id, _)| missing_pack_ids.contains(&pack_id));
            if !covered_by_missing_pack
                && !self.pack.rule_lenses.is_empty()
                && !self.pack.rule_lenses.contains_key(lens_id)
            {
                sink.push_many(
                    &[SnapshotDomain::Skills, SnapshotDomain::General],
                    format!("unknown active rule lens `{lens_id}`"),
                );
            }
        }

        missing_diags
    }

    /// Diagnose variant selections that cannot be applied as written.
    ///
    /// Two lanes can legitimately pick different archetypes, but two variants
    /// that replace the *same* feature on the same class leave the result
    /// undefined (whichever is applied last wins), so it is reported instead of
    /// silently resolved.
    fn variant_checks(&self, draft: &CharacterDraft) -> Vec<String> {
        let mut diagnostics = Vec::new();
        for frame in &draft.advancement {
            for lane in &frame.lanes {
                let variants = self.variants_for(lane, &lane.class_id);
                if variants.len() < 2 {
                    continue;
                }
                for (index, left) in variants.iter().enumerate() {
                    for right in variants.iter().skip(index + 1) {
                        let left_targets = left.replace_targets();
                        let overlap: Vec<&str> = left_targets
                            .iter()
                            .filter(|target| {
                                right.replace_targets().iter().any(|other| other == *target)
                            })
                            .map(|target| match target {
                                pcgen_core::ReplaceTarget::TypeTag(tag) => tag.as_str(),
                                pcgen_core::ReplaceTarget::Name(name) => name.as_str(),
                            })
                            .collect();
                        if !overlap.is_empty() {
                            diagnostics.push(format!(
                                "variants `{}` and `{}` both replace `{}` on class `{}`; \
                                 the result is undefined",
                                left.name,
                                right.name,
                                overlap.join("`, `"),
                                lane.class_id
                            ));
                        }
                    }
                }
            }
        }
        diagnostics
    }

    fn divine_faith_checks(&self, draft: &CharacterDraft) -> Vec<String> {
        let mut diagnostics = crate::play_queries::favored_soul::faith_errors(&self.pack, draft);
        for track in &collect_divine_tracks(draft) {
            if let Some(deity) = &track.deity {
                self.check_deity_faith(draft, track, deity, &mut diagnostics);
            }
            for domain in &track.domains {
                if self.domain(domain).is_none() {
                    diagnostics.push(format!("unknown domain `{domain}`"));
                }
            }
        }
        if let Some(alignment) = self.alignment(&draft.alignment) {
            if alignment.valid_for_deity == Some(false) {
                diagnostics.push(format!(
                    "alignment `{}` is not valid for deity selection",
                    draft.alignment
                ));
            }
            if alignment.valid_for_follower == Some(false) {
                diagnostics.push(format!(
                    "alignment `{}` is not valid for followers",
                    draft.alignment
                ));
            }
        }
        diagnostics
    }

    fn check_deity_faith(
        &self,
        draft: &CharacterDraft,
        track: &DivineTrack,
        deity: &str,
        diagnostics: &mut Vec<String>,
    ) {
        if !draft.deity_domains.is_empty() {
            for domain in &track.domains {
                if !draft
                    .deity_domains
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(domain))
                {
                    diagnostics.push(format!(
                        "domain `{domain}` is not granted by deity `{deity}`"
                    ));
                }
            }
        }
        if deity.eq_ignore_ascii_case("none") {
            // PCGen / divine-philosophy sentinel: no patron deity.
            return;
        }
        let Some(definition) = self.deity(deity) else {
            diagnostics.push(format!("unknown deity `{deity}`"));
            return;
        };
        if definition.valid_for_deity == Some(false) {
            diagnostics.push(format!("deity `{deity}` is not valid for deity selection"));
        }
        if definition.valid_for_follower == Some(false) {
            diagnostics.push(format!("deity `{deity}` is not valid for followers"));
        }
        let catalog: Vec<String> = if draft.deity_domains.is_empty() {
            definition.domains.clone()
        } else {
            draft.deity_domains.clone()
        };
        for domain in &track.domains {
            if !catalog.is_empty()
                && !catalog.iter().any(|known| {
                    known.eq_ignore_ascii_case(domain) || known.eq_ignore_ascii_case("ANY")
                })
            {
                diagnostics.push(format!(
                    "domain `{domain}` is not granted by deity `{deity}`"
                ));
            }
        }
        if let Some(alignment) = &definition.alignment {
            if !track.class_id.eq_ignore_ascii_case("Favored Soul")
                && !alignment.eq_ignore_ascii_case(&draft.alignment)
            {
                diagnostics.push(format!(
                    "deity `{deity}` alignment `{alignment}` does not match character alignment `{}`",
                    draft.alignment
                ));
            }
        }
        if let Some(weapon) = definition.favored_weapon.as_ref().filter(|weapon| {
            !track.class_id.eq_ignore_ascii_case("Favored Soul")
                && !weapon.eq_ignore_ascii_case("ANY")
        }) {
            let has_weapon = draft.equipment.iter().any(|item| {
                item.eq_ignore_ascii_case(weapon)
                    || item
                        .to_ascii_lowercase()
                        .contains(&weapon.to_ascii_lowercase())
            });
            if !has_weapon {
                diagnostics.push(format!(
                    "deity `{deity}` favored weapon `{weapon}` is not equipped"
                ));
            }
        }
    }
}

pub(super) fn collect_divine_tracks(draft: &CharacterDraft) -> Vec<DivineTrack> {
    let mut tracks = Vec::new();
    for frame in &draft.advancement {
        for lane in &frame.lanes {
            if lane.is_divine() {
                tracks.push(DivineTrack {
                    lane_id: LaneId::new(lane.lane_id.to_string()),
                    class_id: lane.class_id.clone(),
                    class_level: lane.class_level,
                    deity: lane.deity.clone(),
                    domains: lane.domains.clone(),
                });
            }
        }
    }
    if tracks.is_empty() && (draft.deity.is_some() || !draft.domains.is_empty()) {
        let class_id = draft
            .class_levels()
            .first()
            .map(|entry| entry.class_id.clone())
            .unwrap_or_else(|| "Divine".to_string());
        tracks.push(DivineTrack {
            lane_id: LaneId::new("divine"),
            class_id,
            class_level: draft.total_level(),
            deity: draft.deity.clone(),
            domains: draft.domains.clone(),
        });
    }
    tracks
}

fn symbol_belongs_to_pack(sym: &str, pack_id: &ExtensionPackId) -> bool {
    parse_external_symbol(sym).is_some_and(|(found, _)| found == *pack_id)
}

fn dependent_domains_for_external_pack(
    draft: &CharacterDraft,
    pack_id: &ExtensionPackId,
) -> Vec<SnapshotDomain> {
    let mut domains = BTreeSet::new();
    if draft
        .active_lens_id
        .as_ref()
        .is_some_and(|id| symbol_belongs_to_pack(id.as_str(), pack_id))
        || draft
            .horizon_lens
            .as_ref()
            .is_some_and(|h| symbol_belongs_to_pack(h.skill_cut.cut_id.as_str(), pack_id))
    {
        domains.insert(SnapshotDomain::Skills);
        domains.insert(SnapshotDomain::General);
    }
    for decision in &draft.decisions {
        let touches = symbol_belongs_to_pack(decision.slot_path.as_str(), pack_id)
            || decision
                .binding
                .values()
                .iter()
                .any(|v| symbol_belongs_to_pack(v, pack_id))
            || decision
                .distinct_from
                .iter()
                .any(|peer| symbol_belongs_to_pack(peer.as_str(), pack_id));
        if touches {
            domains.insert(SnapshotDomain::Skills);
            domains.insert(SnapshotDomain::General);
        }
    }
    for fcb in &draft.fcb_choices {
        let target_touches = match &fcb.target {
            Some(FcbChoiceTarget::Channel(channel)) => {
                symbol_belongs_to_pack(channel.as_str(), pack_id)
            }
            Some(FcbChoiceTarget::DecisionBudget(path)) => {
                symbol_belongs_to_pack(path.as_str(), pack_id)
            }
            None => false,
        };
        if symbol_belongs_to_pack(fcb.class_family.as_str(), pack_id)
            || symbol_belongs_to_pack(fcb.option_id.as_str(), pack_id)
            || target_touches
        {
            domains.insert(SnapshotDomain::General);
        }
    }
    if draft
        .subordinates
        .iter()
        .any(|sub| subordinate_touches_pack(sub, pack_id))
    {
        domains.insert(SnapshotDomain::Companions);
    }
    if domains.is_empty() {
        domains.insert(SnapshotDomain::Skills);
        domains.insert(SnapshotDomain::General);
    }
    domains.into_iter().collect()
}

fn subordinate_touches_pack(
    sub: &pcgen_core::subordinates::SubordinateEntity,
    pack_id: &ExtensionPackId,
) -> bool {
    sub.scaling_track
        .as_ref()
        .is_some_and(|track| symbol_belongs_to_pack(track.as_str(), pack_id))
        || sub.master_grants.iter().any(|grant| {
            grant
                .channel_modifiers
                .iter()
                .any(|(ch, _)| symbol_belongs_to_pack(ch.as_str(), pack_id))
        })
        || sub
            .nested_subordinates
            .iter()
            .any(|nested| subordinate_touches_pack(nested, pack_id))
}
