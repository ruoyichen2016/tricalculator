//! PHB/SRD Ex-Clerics: source-resolved loss and atonement history, plus PF1 Channel Energy faith gates.
use crate::{necromancy::ChannelPolarity, CharacterDraft, Engine, EngineError, EngineResult};
pub(crate) use pcgen_engine_core::play_queries::cleric_faith::{
    active, domain_available, independent_domain_grant, require,
};

/// Alignment-derived Channel Energy polarity constraint for a PF1 Cleric.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClericAlignmentChannelRule {
    PositiveOnly,
    NegativeOnly,
    ChoiceEither,
}

/// Determine which Channel Energy polarity a Cleric's alignment allows (PF1 CRB p.40).
pub(crate) fn alignment_channel_rule(alignment: &str) -> ClericAlignmentChannelRule {
    match alignment.trim().to_ascii_lowercase().as_str() {
        "lg" | "ng" | "cg" | "lawful good" | "neutral good" | "chaotic good" => {
            ClericAlignmentChannelRule::PositiveOnly
        }
        "le" | "ne" | "ce" | "lawful evil" | "neutral evil" | "chaotic evil" => {
            ClericAlignmentChannelRule::NegativeOnly
        }
        _ => ClericAlignmentChannelRule::ChoiceEither,
    }
}

/// Validate that `d` is an active (non-fallen) Cleric whose alignment permits `polarity`,
/// returning the effective Cleric class level for Channel Energy scaling.
pub(crate) fn validate_cleric_channel_faith(
    d: &CharacterDraft,
    polarity: ChannelPolarity,
) -> EngineResult<u32> {
    let cleric_level = d.level_in_class("Cleric");
    if cleric_level == 0 {
        return Err(EngineError::rule_failure(
            "Channel Energy requires at least 1 Cleric level",
        ));
    }
    if !active(d) {
        return Err(EngineError::rule_failure(
            "Ex-Cleric cannot channel energy until actual atonement is recorded",
        ));
    }
    match (alignment_channel_rule(&d.alignment), polarity) {
        (ClericAlignmentChannelRule::PositiveOnly, ChannelPolarity::Negative) => {
            Err(EngineError::rule_failure(
                "A good-aligned Cleric channels positive energy, not negative energy",
            ))
        }
        (ClericAlignmentChannelRule::NegativeOnly, ChannelPolarity::Positive) => {
            Err(EngineError::rule_failure(
                "An evil-aligned Cleric channels negative energy, not positive energy",
            ))
        }
        _ => Ok(cleric_level),
    }
}

/// Infer the default PF1 Channel Energy polarity from alignment or explicit draft choice.
pub(crate) fn default_cleric_channel_polarity(d: &CharacterDraft) -> Option<ChannelPolarity> {
    match alignment_channel_rule(&d.alignment) {
        ClericAlignmentChannelRule::PositiveOnly => Some(ChannelPolarity::Positive),
        ClericAlignmentChannelRule::NegativeOnly => Some(ChannelPolarity::Negative),
        ClericAlignmentChannelRule::ChoiceEither => d
            .choices
            .get("channel_energy")
            .or_else(|| d.choices.get("channel_polarity"))
            .and_then(|val| match val.trim().to_ascii_lowercase().as_str() {
                "positive" => Some(ChannelPolarity::Positive),
                "negative" => Some(ChannelPolarity::Negative),
                _ => None,
            }),
    }
}
impl Engine {
    pub fn record_cleric_faith_event(
        &self,
        d: &CharacterDraft,
        restored: bool,
        source: &str,
        actual: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !actual || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record one actual gross Cleric-code violation or completed atonement, changing the current faith state",
            ));
        }
        if d.level_in_class("Cleric") == 0 || active(d) == restored {
            return Err(EngineError::rule_failure(
                "Record one actual gross Cleric-code violation or completed atonement, changing the current faith state",
            ));
        }
        if restored
            && d.class_play
                .divine
                .cleric_faith_events
                .last()
                .is_some_and(|event| {
                    event.deity.as_deref().map(str::to_ascii_lowercase)
                        != d.deity.as_deref().map(str::to_ascii_lowercase)
                })
        {
            return Err(EngineError::rule_failure(
                "Cross-deity restoration needs a separate faith-change lifecycle; this operation restores the recorded faith",
            ));
        }
        let mut state = d.class_play.clone();
        state
            .divine
            .cleric_faith_events
            .push(pcgen_core::class_play::ClericFaithEvent {
                restored,
                seconds: d.class_play.scene.encounter.seconds,
                deity: d.deity.clone(),
                alignment: d.alignment.clone(),
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Cleric faith state {} from actual external {}. Preparations, expenditure, choices and existing spell effects retained; no spell resources refunded. Source: {source}",
                if restored { "restored" } else { "lost" },
                if restored {
                    "completed atonement"
                } else {
                    "gross code violation"
                }
            )],
        )
    }
}

impl Engine {
    pub fn require_cleric_faith_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        if before.class_play.divine.cleric_faith_events
            != after.class_play.divine.cleric_faith_events
        {
            return Err(EngineError::rule_failure(
                "Use the sourced Cleric faith-loss/atonement operation; ordinary editing cannot change its event history",
            ));
        }
        if !active(before) && after.level_in_class("Cleric") > before.level_in_class("Cleric") {
            return Err(EngineError::rule_failure(
                "An ex-Cleric cannot gain further Cleric levels of the fallen faith before actual atonement; another-faith entry requires its own lifecycle",
            ));
        }
        Ok(())
    }

    /// Infer the default PF1 Channel Energy polarity for a Cleric from alignment or draft choice.
    pub fn cleric_default_channel_polarity(&self, d: &CharacterDraft) -> Option<ChannelPolarity> {
        default_cleric_channel_polarity(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::AdvancementFrame;

    fn cleric_draft(alignment: &str, level: u32) -> CharacterDraft {
        let mut d = CharacterDraft {
            alignment: alignment.into(),
            deity: Some("Pelor".into()),
            ..CharacterDraft::default()
        };
        for lvl in 1..=level {
            d.advancement
                .push(AdvancementFrame::single(lvl, "Cleric", lvl, 8, 0));
        }
        d
    }

    #[test]
    fn cleric_faith_gates_channel_polarity_and_ex_cleric_block() {
        let engine = Engine::new(pcgen_core::CompiledRulePack::default());
        let good = cleric_draft("NG", 5);
        assert_eq!(
            validate_cleric_channel_faith(&good, ChannelPolarity::Positive),
            Ok(5)
        );
        assert!(validate_cleric_channel_faith(&good, ChannelPolarity::Negative).is_err());
        assert_eq!(
            default_cleric_channel_polarity(&good),
            Some(ChannelPolarity::Positive)
        );

        let evil = cleric_draft("NE", 3);
        assert_eq!(
            validate_cleric_channel_faith(&evil, ChannelPolarity::Negative),
            Ok(3)
        );
        assert!(validate_cleric_channel_faith(&evil, ChannelPolarity::Positive).is_err());
        assert_eq!(
            default_cleric_channel_polarity(&evil),
            Some(ChannelPolarity::Negative)
        );

        let mut neutral = cleric_draft("TN", 4);
        assert_eq!(
            validate_cleric_channel_faith(&neutral, ChannelPolarity::Positive),
            Ok(4)
        );
        assert_eq!(
            validate_cleric_channel_faith(&neutral, ChannelPolarity::Negative),
            Ok(4)
        );
        assert_eq!(default_cleric_channel_polarity(&neutral), None);
        neutral
            .choices
            .insert("channel_energy".into(), "negative".into());
        assert_eq!(
            default_cleric_channel_polarity(&neutral),
            Some(ChannelPolarity::Negative)
        );

        // Ex-Cleric loses Channel Energy until atonement is recorded.
        let mut fallen = good;
        let loss = match engine.record_cleric_faith_event(
            &fallen,
            false,
            "Gross violation of deity tenets",
            true,
        ) {
            Ok(res) => res,
            Err(err) => panic!("faith loss record failed: {err}"),
        };
        fallen.class_play = loss.state;
        assert!(validate_cleric_channel_faith(&fallen, ChannelPolarity::Positive).is_err());

        let atoned = match engine.record_cleric_faith_event(
            &fallen,
            true,
            "Completed Atonement ritual",
            true,
        ) {
            Ok(res) => res,
            Err(err) => panic!("atonement record failed: {err}"),
        };
        fallen.class_play = atoned.state;
        assert_eq!(
            validate_cleric_channel_faith(&fallen, ChannelPolarity::Positive),
            Ok(5)
        );
    }
}
