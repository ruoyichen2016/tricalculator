//! PHB Barbarian ordinary-language literacy, separate from magical deciphering.
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
impl Engine {
    pub fn ordinary_language_literacy(&self, d: &CharacterDraft) -> EngineResult<bool> {
        let current = d.materialized().map_err(EngineError::from_legacy)?;
        if let Some(record) = &current.class_play.scene.barbarian_literacy {
            if record.skill_points != 2
                || record.source.trim().is_empty()
                || record.source.len() > 1000
            {
                return Err(EngineError::invalid_input(
                    "Literacy requires a valid source record for two actually paid skill points",
                ));
            }
            return Ok(true);
        }
        let classes = crate::engine::effective_class_levels(self.pack(), &current);
        Ok(!classes
            .iter()
            .any(|entry| entry.class_id.eq_ignore_ascii_case("Barbarian") && entry.level > 0)
            || classes
                .iter()
                .any(|entry| !entry.class_id.eq_ignore_ascii_case("Barbarian") && entry.level > 0))
    }
    pub fn record_barbarian_literacy(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_payment: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !actual_payment || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input("Record one actual two-skill-point literacy purchase for a currently illiterate Barbarian; automatic multiclass literacy needs no purchase"));
        }
        if d.level_in_class("Barbarian") == 0 || self.ordinary_language_literacy(d)? {
            return Err(EngineError::rule_failure("Record one actual two-skill-point literacy purchase for a currently illiterate Barbarian; automatic multiclass literacy needs no purchase"));
        }
        let mut state = d.class_play.clone();
        state.scene.barbarian_literacy = Some(pcgen_core::class_play::BarbarianLiteracy {
            skill_points: 2,
            character_level: d.total_level(),
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        crate::primitives::sla::finish_checked(state,true,vec![format!("Barbarian literacy acquired for all languages actually spoken, with two skill points externally paid and reserved by source. No language, skill ranks or magical-writing knowledge granted. The native per-level skill budget is not yet integrated. Source: {source}")])
    }
}

impl Engine {
    pub fn ordinary_language_readable(
        &self,
        d: &CharacterDraft,
        language: &str,
    ) -> EngineResult<bool> {
        if language.trim().is_empty() || language.len() > 200 {
            return Err(EngineError::invalid_input("Identify the actual ordinary language; an alphabet alone does not establish language knowledge"));
        }
        if !self.ordinary_language_literacy(d)? {
            return Ok(false);
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        Ok(snapshot
            .languages
            .iter()
            .any(|known| known.trim().eq_ignore_ascii_case(language.trim())))
    }
    pub fn record_ordinary_reading(
        &self,
        d: &CharacterDraft,
        event: &str,
        document: &str,
        language: &str,
        source: &str,
        actual: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::combat::require_patient_attention(d).map_err(EngineError::from_legacy)?;
        if !actual
            || event.trim().is_empty()
            || event.len() > 200
            || document.trim().is_empty()
            || document.len() > 1000
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play.scene.ordinary_readings.contains_key(event)
        {
            return Err(EngineError::invalid_input("Record a unique actual ordinary-text reading with physical text, language, elapsed reading/access and illumination source"));
        }
        if crate::combat::blinded(&d.class_play, "self") {
            return Err(EngineError::rule_failure(
                "Ordinary visual reading requires sight; alternative senses need their own rule",
            ));
        }
        if !self.ordinary_language_readable(d, language)? {
            return Err(EngineError::rule_failure(
                "Ordinary reading requires literacy and actual knowledge of the written language",
            ));
        }
        let mut state = d.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state.scene.ordinary_readings.insert(
            event.into(),
            pcgen_core::class_play::OrdinaryReading {
                document: document.trim().into(),
                language: language.trim().into(),
                seconds,
                source: source.trim().into(),
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Ordinary text {document} read in known language {language}, with actual visual access and reading time established by source. No skill roll, magical deciphering, authenticity finding or hidden-message interpretation granted. Source: {source}")])
    }
}

impl Engine {
    /// Enforce acquisition without deleting historical ranks or guessing when
    /// imported ranks were learned. Multiclass literacy can qualify in this edit.
    pub fn require_literacy_skill_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if !self
            .pack()
            .skills
            .values()
            .any(|skill| skill.name.eq_ignore_ascii_case("Forgery"))
        {
            return Ok(());
        }
        let old = before.materialized().map_err(EngineError::from_legacy)?;
        let new = after.materialized().map_err(EngineError::from_legacy)?;
        let previous = self
            .actual_skill_ranks(&old, "Forgery")
            .map_err(EngineError::from_legacy)?;
        let next = self
            .actual_skill_ranks(&new, "Forgery")
            .map_err(EngineError::from_legacy)?;
        if next > previous && !self.ordinary_language_literacy(&new)? {
            return Err(EngineError::rule_failure("An illiterate Barbarian cannot learn or increase Forgery; acquire literacy through an actual paid record or another class level first"));
        }
        Ok(())
    }
}
