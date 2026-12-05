use super::casting_levels;
use super::preview::CastResolution;
use crate::{CharacterDraft, EffectState, Engine, EngineError, EngineResult};
use pcgen_core::magic::CastRequest;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct EntryRequirement {
    pub requirement: String,
    pub satisfied: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct EntryReport {
    pub class_id: String,
    pub qualified: bool,
    pub requirements_met: bool,
    pub conditional: bool,
    pub checks: Vec<EntryRequirement>,
    pub casting_proof: Option<CastResolution>,
}

fn check_skill_ranks_caps(
    draft: &CharacterDraft,
    state: &EffectState,
    specs: &[pcgen_core::SkillRequirement],
    checks: &mut Vec<EntryRequirement>,
) {
    for spec in specs {
        if spec.is_type {
            let candidates = state
                .skill_types
                .get(&spec.name.to_ascii_lowercase())
                .into_iter()
                .flatten()
                .filter_map(|name| {
                    let ranks = draft
                        .skills
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(name))
                        .map(|(_, ranks)| *ranks)?;
                    (ranks >= spec.min_ranks as f64).then_some((name, ranks))
                })
                .collect::<Vec<_>>();
            let valid = candidates.is_empty()
                || candidates.iter().any(|(name, ranks)| {
                    ranks.is_finite()
                        && *ranks
                            <= pcgen_core::skill_rules::max_rank(
                                draft.total_level(),
                                state.class_skills.contains(&name.to_ascii_lowercase()),
                            )
                });
            checks.push(EntryRequirement {
                requirement: format!(
                    "TYPE.{} qualifying ranks within a real candidate's pre-entry cap",
                    spec.name
                ),
                satisfied: Some(valid),
            });
            continue;
        }
        let ranks = draft
            .skills
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(&spec.name))
            .map(|(_, n)| *n)
            .unwrap_or(0.0);
        let class_skill = state.class_skills.contains(&spec.name.to_ascii_lowercase());
        let cap = pcgen_core::skill_rules::max_rank(draft.total_level(), class_skill);
        checks.push(EntryRequirement {
            requirement: format!("{} ranks within the pre-entry maximum {cap}", spec.name),
            satisfied: Some(ranks.is_finite() && ranks >= 0.0 && ranks <= cap),
        });
    }
}

fn evaluate_entity_requirements(
    draft: &CharacterDraft,
    state: &EffectState,
    requirements: &[pcgen_core::Predicate],
    cast: Option<&CastResolution>,
) -> Vec<EntryRequirement> {
    let mut checks = Vec::new();
    for pre in requirements {
        let satisfied =
            if let (pcgen_core::Predicate::SpellType { specs, count }, Some(cast)) = (pre, cast) {
                if *count <= 1
                    && specs.iter().any(|s| {
                        cast.effective_level >= s.min_level as i32
                            && s.spell_type.as_deref().is_none_or(|p| {
                                p.eq_ignore_ascii_case("any")
                                    || p.eq_ignore_ascii_case(&format!("{:?}", cast.power))
                            })
                    })
                {
                    Some(true)
                } else {
                    crate::effects::predicate_result(Some(pre), draft, state)
                }
            } else {
                crate::effects::predicate_result(Some(pre), draft, state)
            };
        checks.push(EntryRequirement {
            requirement: format!("{pre:?}"),
            satisfied,
        });
        if let pcgen_core::Predicate::SkillRanks { specs, .. } = pre {
            check_skill_ranks_caps(draft, state, specs, &mut checks);
        }
    }
    checks
}

impl Engine {
    fn check_entry_spells_any(
        &self,
        draft: &CharacterDraft,
        entry_spells_any: &[String],
    ) -> EngineResult<EntryRequirement> {
        let tracks = casting_levels(self.pack(), draft, &mut Vec::new());
        let mut known = false;
        for track in tracks.keys() {
            for spell in self.spell_catalog_checked(draft, track)? {
                if spell.known
                    && entry_spells_any
                        .iter()
                        .any(|s| s.eq_ignore_ascii_case(&spell.spell))
                    && self
                        .cast_preview(
                            draft,
                            &CastRequest {
                                class_id: track.clone(),
                                spell: spell.spell,
                                ..Default::default()
                            },
                        )
                        .is_ok()
                {
                    known = true;
                }
            }
        }
        Ok(EntryRequirement {
            requirement: format!("Can cast any of: {}", entry_spells_any.join(", ")),
            satisfied: Some(known),
        })
    }

    /// Evaluate against the character BEFORE acquiring the requested class.
    /// A cast proof can satisfy casting capability; it never creates spell slots.
    pub fn class_entry(
        &self,
        draft: &CharacterDraft,
        target: &str,
        proof: Option<&CastRequest>,
    ) -> EngineResult<EntryReport> {
        if draft
            .advancement
            .iter()
            .flat_map(|f| &f.lanes)
            .any(|l| l.class_id.eq_ignore_ascii_case(target))
        {
            return Err(EngineError::invalid_input(
                "Entry checks require the character before acquiring the target class",
            ));
        }
        let entity = self
            .pack()
            .entities
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(target) && e.metadata.class_magic.is_some())
            .ok_or_else(|| EngineError::not_implemented("Class has no native entry model"))?;
        let magic = entity
            .metadata
            .class_magic
            .as_ref()
            .ok_or_else(|| EngineError::not_implemented("Class has no native entry model"))?;
        let state = self.apply_effects(draft);
        if !state.diagnostics.is_empty() {
            return Err(EngineError::missing_evidence(state.diagnostics.join("; ")));
        }
        let cast = proof.map(|r| self.cast_preview(draft, r)).transpose()?;
        let mut checks =
            evaluate_entity_requirements(draft, &state, &entity.requirements, cast.as_ref());
        let snapshot = self.evaluate(draft);
        if !snapshot.is_available() {
            return Err(EngineError::missing_evidence(
                snapshot.diagnostics.join("; "),
            ));
        }
        for school in &magic.entry_forbidden_schools {
            checks.push(EntryRequirement {
                requirement: format!("{school} must not be a prohibited school"),
                satisfied: Some(!snapshot.prohibited_spells.iter().any(|p| {
                    matches!(
                        &p.target,
                        pcgen_core::ProhibitionTarget::School(s) if s.eq_ignore_ascii_case(school)
                    )
                })),
            });
        }
        if let Some(incarnum) = &magic.incarnum {
            if incarnum.entry_essentia > 0 {
                let pool =
                    self.incarnum_snapshot(draft, &crate::incarnum::IncarnumLoadout::default());
                checks.push(EntryRequirement {
                    requirement: format!(
                        "Essentia pool at least {} before class entry",
                        incarnum.entry_essentia
                    ),
                    satisfied: Some(pool.errors.is_empty() && pool.pool >= incarnum.entry_essentia),
                });
            }
        }
        for name in &magic.entry_states {
            checks.push(EntryRequirement {
                requirement: name.clone(),
                satisfied: Some(draft.active_states.iter().any(|s| s == name)),
            });
        }
        if !magic.entry_spells_any.is_empty() {
            checks.push(self.check_entry_spells_any(draft, &magic.entry_spells_any)?);
        }
        let requirements_met = checks.iter().all(|c| c.satisfied == Some(true));
        let conditional = cast.as_ref().is_some_and(|c| !c.adjudications.is_empty());
        Ok(EntryReport {
            class_id: entity.name.clone(),
            qualified: requirements_met && !conditional,
            requirements_met,
            conditional,
            checks,
            casting_proof: cast,
        })
    }

    /// Evaluate query-driven prestige class entry against `target_tree`'s
    /// `DomainQuery::ActiveMagicTracks` decision slots BEFORE acquiring `target_tree`,
    /// enforcing `distinct_from` peer disjointness and `AllowUnboundNoOp` (SLA early entry).
    pub fn evaluate_prestige_track_entry(
        &self,
        draft: &CharacterDraft,
        target_tree: &pcgen_core::slot_algebra::SlotTree,
        patched_base_trees: &std::collections::BTreeMap<String, pcgen_core::slot_algebra::SlotTree>,
        proposed_decisions: &[pcgen_core::decisions::DecisionRecord],
    ) -> EngineResult<EntryReport> {
        let mut preview = draft.clone();
        preview.decisions.extend(proposed_decisions.iter().cloned());
        let next_char_level = preview.total_level().saturating_add(1);
        preview
            .advancement
            .push(pcgen_core::advancement::AdvancementFrame::new(
                next_char_level,
                vec![pcgen_core::advancement::AdvancementLane::primary(
                    target_tree.class_id.clone(),
                    1,
                    6,
                    0,
                )],
            ));
        let mut trees = patched_base_trees.clone();
        trees.insert(target_tree.class_id.clone(), target_tree.clone());

        let mut checks = Vec::new();
        match self
            .as_core()
            .validate_magic_track_decisions(&preview, &trees)
        {
            Ok(bound) => {
                for (slot_path, binding) in bound {
                    let desc = match binding {
                        Some(track) => {
                            format!("Slot '{slot_path}' bound to active track '{track}'")
                        }
                        None => {
                            format!("Slot '{slot_path}' satisfied via AllowUnboundNoOp (SLA entry)")
                        }
                    };
                    checks.push(EntryRequirement {
                        requirement: desc,
                        satisfied: Some(true),
                    });
                }
            }
            Err(errors) => {
                for err in errors {
                    checks.push(EntryRequirement {
                        requirement: err.to_string(),
                        satisfied: Some(false),
                    });
                }
            }
        }
        let requirements_met = checks.iter().all(|c| c.satisfied == Some(true));
        Ok(EntryReport {
            class_id: target_tree.class_id.clone(),
            qualified: requirements_met,
            requirements_met,
            conditional: false,
            checks,
            casting_proof: None,
        })
    }
}
