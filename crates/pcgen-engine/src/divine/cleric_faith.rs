//! PHB/SRD Ex-Clerics: source-resolved loss and atonement history.
use crate::{CharacterDraft, Engine};
pub(crate) use pcgen_engine_core::play_queries::cleric_faith::{
    active, domain_available, independent_domain_grant, require,
};
impl Engine {
    pub fn record_cleric_faith_event(
        &self,
        d: &CharacterDraft,
        restored: bool,
        source: &str,
        actual: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual
            || d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
            || active(d) == restored
        {
            Err("Record one actual gross Cleric-code violation or completed atonement, changing the current faith state")?;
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
            Err("Cross-deity restoration needs a separate faith-change lifecycle; this operation restores the recorded faith")?;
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
        crate::feature_resolution::finish(state,true,vec![format!("Cleric faith state {} from actual external {}. Preparations, expenditure, choices and existing spell effects retained; no spell resources refunded. Source: {source}",if restored {"restored"} else {"lost"},if restored {"completed atonement"} else {"gross code violation"})])
    }
}

impl Engine {
    pub fn require_cleric_faith_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.divine.cleric_faith_events
            != after.class_play.divine.cleric_faith_events
        {
            Err("Use the sourced Cleric faith-loss/atonement operation; ordinary editing cannot change its event history")?;
        }
        if !active(before) && after.level_in_class("Cleric") > before.level_in_class("Cleric") {
            Err("An ex-Cleric cannot gain further Cleric levels of the fallen faith before actual atonement; another-faith entry requires its own lifecycle")?;
        }
        Ok(())
    }
}
