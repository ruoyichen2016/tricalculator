use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::magic::*;

impl Engine {
    pub fn wu_jen_mastery_save_delta(
        &self,
        draft: &CharacterDraft,
        target: &str,
        spell: &str,
        origin: &pcgen_core::class_play::EffectOrigin,
        save: SaveKind,
    ) -> EngineResult<i32> {
        if target != "self"
            || save == SaveKind::None
            || !matches!(origin, pcgen_core::class_play::EffectOrigin::Spell)
            || !self.wu_jen_mastery_matches(draft, spell)
        {
            return Ok(0);
        }
        // Spellgrace is already accounted for by the caller. Compare against
        // that same context so two competence class bonuses never add twice.
        let before = self.evaluate_class_spell_save_context(draft, true, false);
        let after = self.evaluate_class_spell_save_context(draft, true, true);
        if !before.is_available() || !after.is_available() {
            return Err(EngineError::rule_failure(
                "Elemental Mastery save context unavailable",
            ));
        }
        let key = match save {
            SaveKind::Fortitude => "Fortitude",
            SaveKind::Reflex => "Reflex",
            SaveKind::Will => "Will",
            SaveKind::None => return Ok(0),
        };
        after
            .saves
            .get(key)
            .copied()
            .ok_or_else(|| EngineError::rule_data("Elemental Mastery save unavailable"))?
            .checked_sub(
                before.saves.get(key).copied().ok_or_else(|| {
                    EngineError::rule_data("Baseline conditional save unavailable")
                })?,
            )
            .ok_or_else(|| EngineError::overflow("Elemental Mastery save delta overflow"))
    }
    pub fn select_wu_jen_elemental_mastery(
        &self,
        draft: &CharacterDraft,
        element: WuJenElement,
    ) -> EngineResult<CharacterDraft> {
        if draft.level_in_class("Wu Jen") < 6 {
            return Err(EngineError::rule_failure(
                "Elemental Mastery requires Wu Jen 6",
            ));
        }
        if draft.wu_jen_elemental_mastery.is_some() {
            return Err(EngineError::rule_failure(
                "Wu Jen Elemental Mastery is already selected",
            ));
        }
        let mut updated = draft.clone();
        if updated.build_history.is_some() {
            let acquired = updated
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == 6
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Elemental Mastery's Wu Jen level-6 acquisition frame is unavailable",
                    )
                })?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or_else(|| EngineError::missing_evidence("Acquisition history disappeared"))?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenElementalMastery { .. }
                    )
                })
            {
                return Err(EngineError::rule_failure("Record history through the acquisition frame and retain the existing permanent mastery event"));
            }
            let index = history
                .events
                .partition_point(|event| event.level <= acquired);
            history.events.insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: acquired,
                    action: pcgen_core::build::Acquisition::WuJenElementalMastery { element },
                },
            );
            updated.refresh_build_projection()?;
            self.require_wu_jen_native_acquisitions(&updated)?;
        } else {
            updated.wu_jen_elemental_mastery = Some(element);
        }
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    /// CAr pp.91–95, explicitly grouped spell-list entries.
    /// Energy descriptors cannot substitute for the book's elemental groups.
    pub(crate) fn wu_jen_mastery_matches(&self, draft: &CharacterDraft, spell: &str) -> bool {
        use WuJenElement::*;
        if draft.level_in_class("Wu Jen") < 6 {
            return false;
        }
        let Some(element) = draft.wu_jen_elemental_mastery else {
            return false;
        };
        let name = spell.to_ascii_lowercase();
        let group = match name.as_str() {
            "elemental burst" | "endure elements" | "resist energy" | "protection from energy" => {
                return true
            }
            "hail of stone"
            | "bear's endurance"
            | "bull's strength"
            | "earthbolt"
            | "terra cotta warrior" => Earth,
            "dancing lights" | "flare" | "fiery eyes" | "melt" | "smoke ladder"
            | "animate fire" | "cat's grace" | "fire shuriken" | "pyrotechnics" | "fire wings"
            | "fireball" => Fire,
            "iron scarf"
            | "magic weapon"
            | "entangling scarf"
            | "protection from arrows"
            | "rain of needles"
            | "keen edge"
            | "magic weapon, greater"
            | "greater magic weapon"
            | "magic weapon (greater)"
            | "magnetism" => Metal,
            "ray of frost" | "animate water" | "cobra's breath" | "obscuring mist"
            | "fog cloud" | "ice blast" | "ice knife" | "swim" | "gaseous form"
            | "steam breath" | "stinking cloud" | "water breathing" => Water,
            "animate wood" | "backbiter" | "warp wood" | "wood shape" | "plant growth"
            | "thornskin" => Wood,
            "elemental ward" | "scrying" | "scrying, greater" | "greater scrying"
            | "scrying (greater)" => return true,
            "dimension door" | "stoneskin" | "stone shape" | "terra cotta lion"
            | "wall of stone" | "flesh to stone" | "move earth" | "stone to flesh" | "statue"
            | "earthquake" => Earth,
            "fire shield"
            | "fire trap"
            | "wall of fire"
            | "fire breath"
            | "fire seeds"
            | "delayed blast fireball"
            | "incendiary cloud"
            | "internal fire" => Fire,
            "dancing blade"
            | "poison needles"
            | "rusting grasp"
            | "metal skin"
            | "spirit needle"
            | "wall of iron"
            | "decapitating scarf"
            | "repel metal or stone" => Metal,
            "ice storm" | "solid fog" | "wall of ice" | "water to poison" | "cone of cold"
            | "control water" | "cloud chariot" | "horrid wilting" => Water,
            "antiplant shell"
            | "command plants"
            | "wood rot"
            | "ironwood"
            | "repel wood"
            | "transmute metal to wood"
            | "control plants" => Wood,
            _ => return false,
        };
        group == element
    }
    pub fn select_wu_jen_initial_taboo(
        &self,
        draft: &CharacterDraft,
        taboo: &str,
    ) -> EngineResult<CharacterDraft> {
        if draft.level_in_class("Wu Jen") == 0
            || draft.build_history.is_none() && draft.level_in_class("Wu Jen") != 1
        {
            return Err(EngineError::rule_failure("Select the initial taboo at Wu Jen level 1 or through its actual historical acquisition frame"));
        }
        if draft.wu_jen_taboos.contains_key(&1) {
            return Err(EngineError::rule_failure(
                "The initial Wu Jen taboo is already selected",
            ));
        }
        let taboo = taboo.trim();
        if taboo.is_empty() || taboo.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Describe the initial Wu Jen taboo in at most 1000 bytes",
            ));
        }
        if draft
            .wu_jen_taboos
            .values()
            .any(|old| old.trim().eq_ignore_ascii_case(taboo))
            || draft
                .extra_wu_jen_spell_secrets
                .values()
                .any(|record| record.taboo.trim().eq_ignore_ascii_case(taboo))
        {
            return Err(EngineError::rule_failure("This taboo is already recorded"));
        }
        let mut updated = draft.clone();
        if updated.build_history.is_some() {
            let acquired = updated
                .advancement
                .iter()
                .find(|frame| {
                    frame.lanes.iter().any(|lane| {
                        lane.class_id.eq_ignore_ascii_case("Wu Jen") && lane.class_level == 1
                    })
                })
                .map(|frame| frame.character_level)
                .ok_or_else(|| {
                    EngineError::missing_evidence("Initial Wu Jen acquisition frame unavailable")
                })?;
            let history = updated
                .build_history
                .as_mut()
                .ok_or_else(|| EngineError::missing_evidence("History disappeared"))?;
            if history.recorded_through < acquired
                || history.events.iter().any(|event| {
                    matches!(
                        event.action,
                        pcgen_core::build::Acquisition::WuJenInitialTaboo { .. }
                    )
                })
            {
                return Err(EngineError::rule_failure("Record history through the initial Wu Jen frame and preserve any existing initial taboo event"));
            }
            let index = history
                .events
                .partition_point(|event| event.level <= acquired);
            history.events.insert(
                index,
                pcgen_core::build::BuildEvent {
                    level: acquired,
                    action: pcgen_core::build::Acquisition::WuJenInitialTaboo {
                        taboo: taboo.into(),
                    },
                },
            );
            updated.refresh_build_projection()?;
            self.require_wu_jen_native_acquisitions(&updated)?;
        } else {
            updated.wu_jen_taboos.insert(1, taboo.into());
        }
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(updated)
    }
    pub fn record_wu_jen_taboo_breach(
        &self,
        draft: &CharacterDraft,
        event: &str,
        taboo_level: u32,
        source: &str,
        violation_confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if draft.level_in_class("Wu Jen") == 0 || !violation_confirmed {
            return Err(EngineError::rule_failure(
                "Confirm an actual violation by a Wu Jen",
            ));
        }
        if event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "Identify the taboo violation event and adjudication source",
            ));
        }
        if draft
            .class_play
            .arcane
            .wu_jen_taboo_breaches
            .contains_key(event)
        {
            return Err(EngineError::rule_failure(
                "This taboo violation is already recorded",
            ));
        }
        let taboo = draft
            .wu_jen_taboos
            .get(&taboo_level)
            .filter(|taboo| !taboo.trim().is_empty())
            .ok_or_else(|| {
                EngineError::missing_evidence("Select a recorded taboo that was actually violated")
            })?;
        if taboo_level > draft.level_in_class("Wu Jen") {
            return Err(EngineError::rule_failure(
                "The violated taboo is not yet acquired",
            ));
        }
        let mut state = draft.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state.arcane.wu_jen_taboo_breaches.insert(
            event.into(),
            WuJenTabooBreach {
                extra_secret_slot: None,
                taboo_level,
                taboo: taboo.clone(),
                source: source.into(),
                seconds,
                cleared_at: None,
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Wu Jen taboo violated: {taboo}. Further spellcasting is unavailable for the remainder of the day; existing effects are not dispelled. Source: {source}")])
    }
    pub(crate) fn require_wu_jen_taboo_spellcasting(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<()> {
        if draft
            .class_play
            .arcane
            .wu_jen_taboo_breaches
            .values()
            .any(|breach| breach.cleared_at.is_none())
        {
            return Err(EngineError::rule_failure("A recorded Wu Jen taboo violation prevents further spellcasting today; no action, preparation or slot was spent"));
        }
        Ok(())
    }
    pub fn record_extra_wu_jen_taboo_breach(
        &self,
        draft: &CharacterDraft,
        event: &str,
        slot: u32,
        source: &str,
        violation_confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let record = draft
            .extra_wu_jen_spell_secrets
            .get(&slot)
            .ok_or_else(|| EngineError::missing_evidence("Unknown extra spell secret taboo"))?;
        if draft.level_in_class("Wu Jen") == 0
            || !violation_confirmed
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || record.acquired_at > draft.total_level()
            || draft
                .class_play
                .arcane
                .wu_jen_taboo_breaches
                .contains_key(event)
        {
            return Err(EngineError::invalid_input("Confirm a new actual violation of an acquired extra spell secret taboo with event identity and adjudication source"));
        }
        let mut state = draft.class_play.clone();
        let seconds = state.scene.encounter.seconds;
        state.arcane.wu_jen_taboo_breaches.insert(
            event.into(),
            WuJenTabooBreach {
                extra_secret_slot: Some(slot),
                taboo_level: 0,
                taboo: record.taboo.clone(),
                source: source.into(),
                seconds,
                cleared_at: None,
            },
        );
        crate::primitives::sla::finish_checked(state,true,vec![format!("Extra Spell Secret taboo {slot} violated: {}. Further spellcasting is barred for the rest of the day. Source: {source}",record.taboo)])
    }
    pub(crate) fn wu_jen_secret_modifications(
        &self,
        draft: &CharacterDraft,
        track: &str,
        spell: &str,
    ) -> EngineResult<Vec<SpellRule>> {
        if !track.eq_ignore_ascii_case("Wu Jen") {
            return Ok(vec![]);
        }
        let mut result = vec![];
        let mut taboos = std::collections::BTreeSet::new();
        if let Some(initial) = draft.wu_jen_taboos.get(&1) {
            let initial = initial.trim();
            if initial.is_empty() || initial.len() > 1000 {
                return Err(EngineError::invalid_input(
                    "The recorded initial Wu Jen taboo is invalid",
                ));
            }
            taboos.insert(initial.to_ascii_lowercase());
        }
        for (level, secret) in &draft.wu_jen_spell_secrets {
            if ![3, 9, 12, 15, 18].contains(level)
                || *level > draft.level_in_class("Wu Jen")
                || !matches!(
                    secret.modification,
                    SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
                )
            {
                return Err(EngineError::rule_failure(
                    "Invalid or unacquired Wu Jen Spell Secret record",
                ));
            }
            let taboo = draft
                .wu_jen_taboos
                .get(level)
                .map(|taboo| taboo.trim())
                .filter(|taboo| !taboo.is_empty() && taboo.len() <= 1000)
                .ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Each acquired Spell Secret requires its recorded additional taboo",
                    )
                })?;
            if !taboos.insert(taboo.to_ascii_lowercase()) {
                return Err(EngineError::rule_failure("Spell Secrets require distinct additional taboos; an existing taboo cannot pay for another secret"));
            }
            if secret.spell.eq_ignore_ascii_case(spell) {
                if result.contains(&secret.modification) {
                    return Err(EngineError::rule_failure(
                        "Duplicate Spell Secret modification on the same spell",
                    ));
                }
                result.push(secret.modification);
            }
        }
        for (slot, record) in &draft.extra_wu_jen_spell_secrets {
            if *slot == 0
                || *slot as usize > self.extra_spell_secret_count(draft)
                || record.acquired_at == 0
                || record.acquired_at > draft.total_level()
                || !matches!(
                    record.secret.modification,
                    SpellRule::Enlarge | SpellRule::Extend | SpellRule::Still | SpellRule::Silent
                )
            {
                return Err(EngineError::rule_failure(
                    "Invalid Extra Spell Secret acquisition record",
                ));
            }
            let taboo = record.taboo.trim();
            if taboo.is_empty() || taboo.len() > 1000 || !taboos.insert(taboo.to_ascii_lowercase())
            {
                return Err(EngineError::rule_failure(
                    "Each Extra Spell Secret requires a distinct recorded additional taboo",
                ));
            }
            if record.secret.spell.eq_ignore_ascii_case(spell) {
                if result.contains(&record.secret.modification) {
                    return Err(EngineError::rule_failure(
                        "Duplicate permanent modification across class and extra secrets",
                    ));
                }
                result.push(record.secret.modification);
            }
        }
        Ok(result)
    }
}
