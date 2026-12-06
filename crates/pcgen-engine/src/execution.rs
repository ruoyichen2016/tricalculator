//! Operation plans are derived from current resources; commits re-evaluate and are atomic.
use crate::{
    class_play::PlayResult, magic::CastResolution, CharacterDraft, Engine, EngineError,
    EngineResult,
};
use pcgen_core::{
    build::{DecisionStatus, RuleDecision},
    magic::CastRequest,
};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct CastPlan {
    pub revision: u64,
    pub resolution: CastResolution,
    pub steps: Vec<RuleDecision>,
}

impl Engine {
    pub fn plan_cast(&self, d: &CharacterDraft, request: &CastRequest) -> EngineResult<CastPlan> {
        let current = d.materialized().map_err(EngineError::from_legacy)?;
        let mut request = request.clone();
        crate::class_resources::fund_request(&current, &mut request);
        let r = self.cast_preview(&current, &request)?;
        let mut steps = Vec::new();
        let action_label = match r.action_cost {
            Some(pcgen_core::actions::ActionCost::Standard) => "Standard action",
            Some(pcgen_core::actions::ActionCost::Move) => "Move action",
            Some(pcgen_core::actions::ActionCost::Swift) => "Swift action",
            Some(pcgen_core::actions::ActionCost::FullRound) => "Full-round action",
            None => "Special / non-turn action timing",
        };
        for (subject, text) in [
            (
                "Access",
                format!(
                    "{} via {} ({:?}); knowledge and prohibited schools checked",
                    r.spell, r.class_id, r.power
                ),
            ),
            (
                "Transformations",
                format!(
                    "Effective level {}; required slot {}; caster level {}; save DC {}; range {:?}",
                    r.effective_level, r.required_slot_level, r.caster_level, r.save_dc, r.range
                ),
            ),
            (
                "Resources",
                format!(
                    "Pay {} slot(s) of level {}; {} turning attempts. Current saved resource counters used.",
                    r.paid_slots, r.paid_slot_level, r.turning_cost
                ),
            ),
            (
                "Action",
                format!(
                    "{action_label}. {}. Supported standard/full-round costs are recorded on commit when actual-turn tracking is active; swift/immediate costs use their own ledger. The encounter-wide action budget and longer casting timelines remain incomplete.",
                    r.casting_time_note
                ),
            ),
            (
                "Targets",
                if request.tapestry {
                    "Tapestry membership, target restrictions and geometry checked".into()
                } else {
                    "No tapestry requested; effect-specific recipient resolution remains separate"
                        .into()
                },
            ),
        ] {
            steps.push(RuleDecision {
                level: d.total_level(),
                subject: subject.into(),
                status: DecisionStatus::Satisfied,
                tags: Vec::new(),
                explanation: text,
                source: None,
            });
        }
        if r.action_cost.is_none() {
            steps.push(RuleDecision {
                level: d.total_level(),
                subject: "Action timing".into(),
                status: DecisionStatus::NotImplemented,
                tags: Vec::new(),
                explanation:
                    "Exact action cost is unavailable or requires a longer/immediate-action timeline"
                        .into(),
                source: None,
            });
        }
        for text in &r.adjudications {
            steps.push(RuleDecision {
                level: d.total_level(),
                subject: "Adjudication".into(),
                status: DecisionStatus::NeedsRuling,
                tags: Vec::new(),
                explanation: text.clone(),
                source: None,
            });
        }
        Ok(CastPlan {
            revision: d.class_play.revision,
            resolution: r,
            steps,
        })
    }

    pub fn execute_cast(
        &self,
        d: &CharacterDraft,
        request: &CastRequest,
        revision: u64,
    ) -> EngineResult<PlayResult> {
        if d.class_play.revision != revision {
            return Err(EngineError::rule_failure(
                "Character changed; preview the action again",
            ));
        }
        let d = d.materialized().map_err(EngineError::from_legacy)?;
        if request.quiescent {
            self.store_weaving(&d, request)
        } else {
            self.cast_and_record(&d, request)
        }
    }
}

impl Engine {
    /// Record ordinary preparations before expenditure; this never replenishes spent slots.
    pub fn prepare_spell(
        &self,
        d: &CharacterDraft,
        track: &str,
        spell: &str,
        copies: u32,
    ) -> EngineResult<CharacterDraft> {
        self.prepare_spell_from_source(d, track, spell, copies, false)
    }

    fn validate_preparation_track(
        class: &pcgen_core::domain::ClassDefinition,
        current: &CharacterDraft,
        track: &str,
    ) -> EngineResult<()> {
        if class.id.eq_ignore_ascii_case("Paladin") && !crate::paladin::active(current) {
            return Err(EngineError::rule_failure(
                "A fallen or non-lawful-good Paladin cannot prepare Paladin spells before appropriate atonement",
            ));
        }
        if class.id.eq_ignore_ascii_case("Druid")
            && !crate::druid_actions::druid_abilities_available(current)
        {
            return Err(EngineError::rule_failure(
                "The current alignment or unresolved Druid loss prevents preparation of Druid spells",
            ));
        }
        if class.casting_type != pcgen_core::CastingType::Prepared {
            return Err(EngineError::rule_failure(
                "This track does not prepare spells",
            ));
        }
        if current
            .class_play
            .scene
            .resources
            .slots_spent
            .get(&track.to_ascii_lowercase())
            .is_some_and(|rows| rows.values().any(|n| *n > 0))
        {
            return Err(EngineError::rule_failure(
                "Complete the appropriate rest before changing preparations after expenditure",
            ));
        }
        if class.id.eq_ignore_ascii_case("Cleric")
            && (current
                .class_play
                .divine
                .cleric_domain_slots_spent
                .values()
                .any(|spent| *spent > 0)
                || current
                    .class_play
                    .scene
                    .resources
                    .prepared_spent
                    .iter()
                    .any(|(key, spent)| key.starts_with("cleric|") && *spent > 0))
        {
            return Err(EngineError::rule_failure(
                "Recover Cleric spells before changing preparations after ordinary or domain expenditure",
            ));
        }
        if class.id.eq_ignore_ascii_case("Cleric")
            && !current
                .class_play
                .divine
                .cleric_preparation_kinds
                .is_empty()
        {
            return Err(EngineError::rule_failure(
                "Current preparation origins are already bound; ordinary preparation edits cannot invalidate their recorded slot identities. Complete spell recovery before a new preparation cycle",
            ));
        }
        Ok(())
    }

    pub(crate) fn prepare_spell_from_source(
        &self,
        d: &CharacterDraft,
        track: &str,
        spell: &str,
        copies: u32,
        borrowed_book: bool,
    ) -> EngineResult<CharacterDraft> {
        let mut current = d.materialized().map_err(EngineError::from_legacy)?;
        let class = self
            .pack()
            .classes
            .get(track)
            .ok_or_else(|| EngineError::invalid_input("Unknown casting track"))?;
        Self::validate_preparation_track(class, &current, track)?;
        let list = self.spell_catalog_checked(&current, track)?;
        let selected = list
            .iter()
            .find(|s| s.spell.eq_ignore_ascii_case(spell) && s.known && !s.prohibited)
            .ok_or_else(|| {
                EngineError::rule_failure("Spell is not available for preparation on this track")
            })?;
        if copies > 0 && class.id.eq_ignore_ascii_case("Cleric") {
            let definition = self
                .pack()
                .spells
                .values()
                .find(|spell| spell.name.eq_ignore_ascii_case(&selected.spell))
                .ok_or_else(|| EngineError::rule_data("Cleric spell definition unavailable"))?;
            self.require_cleric_spell_alignment(&current, &definition.descriptors)
                .map_err(EngineError::rule_failure)?;
        }
        if copies > 0
            && class.id.eq_ignore_ascii_case("Wu Jen")
            && !selected.spell.eq_ignore_ascii_case("Read Magic")
        {
            let available = current.spells.iter().any(|entry| {
                entry.name.eq_ignore_ascii_case(&selected.spell)
                    && entry
                        .class_id
                        .as_deref()
                        .is_some_and(|id| id.eq_ignore_ascii_case("Wu Jen"))
                    && entry.book.as_deref().is_some_and(|book| {
                        current
                            .class_play
                            .arcane
                            .wu_jen_book_access
                            .get(&book.trim().to_ascii_lowercase())
                            .is_some_and(|access| access.available)
                    })
            });
            if !available && !borrowed_book {
                return Err(EngineError::missing_evidence(
                    "Wu Jen preparation requires an available recorded book containing this spell; confirm book access first. Read Magic may be prepared from memory",
                ));
            }
        }
        let mut errors = Vec::new();
        let tracks = crate::magic::casting_levels(self.pack(), &current, &mut errors);
        if !errors.is_empty() {
            return Err(EngineError::missing_evidence(errors.join("; ")));
        }
        let row = class
            .spell_slots
            .get(
                tracks
                    .get(track)
                    .ok_or_else(|| EngineError::rule_failure("Casting progression unavailable"))?,
            )
            .ok_or_else(|| EngineError::rule_data("Slot row unavailable"))?;
        let base = *row
            .get(selected.level as usize)
            .ok_or_else(|| EngineError::rule_failure("Spell level unavailable"))?;
        let ability = class
            .spellcasting_ability
            .as_ref()
            .ok_or_else(|| EngineError::rule_data("Casting ability unavailable"))?;
        let score = self
            .evaluate(&current)
            .stats
            .get(ability)
            .copied()
            .ok_or_else(|| EngineError::missing_evidence("Casting score unavailable"))?;
        if score < 10 + selected.level as i32 {
            return Err(EngineError::rule_failure("Casting ability is too low"));
        }
        let modifier = (score - 10).div_euclid(2);
        let bonus = if selected.level > 0 && modifier >= selected.level as i32 {
            1 + (modifier - selected.level as i32) as u32 / 4
        } else {
            0
        };
        let others = list
            .iter()
            .filter(|s| s.level == selected.level && !s.spell.eq_ignore_ascii_case(spell))
            .try_fold(0u32, |n, s| {
                let count = current
                    .prepared_copies(track, &s.spell)
                    .map_err(EngineError::from_legacy)?;
                n.checked_add(count)
                    .ok_or_else(|| EngineError::overflow("Preparation count overflow"))
            })?;
        if copies > base + bonus || others > base + bonus - copies {
            return Err(EngineError::rule_failure(
                "Ordinary preparation slots exceeded; restricted domain/specialist slots are not assigned by this form",
            ));
        }
        let prep = pcgen_core::DraftSpell {
            name: selected.spell.clone(),
            class_id: Some(track.into()),
            level: selected.level,
            times_memorized: copies,
            book: Some("Daily preparation".into()),
        };
        let mut original = d.clone();
        original.preparations.retain(|s| {
            !(s.class_id.as_deref() == Some(track) && s.name.eq_ignore_ascii_case(spell))
        });
        original.preparations.push(prep);
        original
            .refresh_build_projection()
            .map_err(EngineError::from_legacy)?;
        original.class_play.revision = original
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        current = original;
        Ok(current)
    }
}
