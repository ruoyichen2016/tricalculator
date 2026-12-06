//! PHB II p.47: independent noncreature Hexblade familiar replacement.
use crate::{
    animal_companion::subordinates::bond_lifecycle::{self as bond, LegacyResultExt, OptionErrExt},
    class_play::PlayResult,
    CharacterDraft, Engine, EngineError, EngineResult,
};

pub(crate) fn penalty(d: &CharacterDraft, target: &str) -> i32 {
    let Some(companion) = d.class_play.companions.dark_companion.as_ref() else {
        return 0;
    };
    if d.level_in_class("Hexblade") < 4
        || !crate::hexblade::active(d)
        || companion.pending_recall.is_some()
        || companion.suppressed.is_some()
        || !companion.suppression_causes.is_empty()
        || companion.dispelled_until.is_some()
        || !companion
            .ritual
            .as_ref()
            .is_some_and(|ritual| ritual.completed)
    {
        return 0;
    }
    let Some(position) = companion.position else {
        return 0;
    };
    let Some(enemy) = d
        .class_play
        .scene
        .actors
        .get(target)
        .filter(|actor| target != "self" && !actor.allied && !actor.dead)
    else {
        return 0;
    };
    if bond::square_occupied(&d.class_play, position, companion.plane)
        || crate::monk_actions::actor_plane(&d.class_play, target) != companion.plane
    {
        return 0;
    }
    if bond::grid_square_distance(enemy, position) == 5 {
        2
    } else {
        0
    }
}

/// Capture the actual start-turn distance trigger before any turn movement.
pub(crate) fn begin_owner_turn(
    state: &mut pcgen_core::class_play::ClassPlay,
    facts: &mut Vec<String>,
) {
    let Some(owner) = state.scene.actors.get("self") else {
        return;
    };
    let Some(companion) = state
        .companions
        .dark_companion
        .as_ref()
        .filter(|c| c.dispelled_until.is_none() && c.pending_recall.is_none())
    else {
        return;
    };
    let Some(position) = companion.position else {
        return;
    };
    if companion.plane != crate::monk_actions::actor_plane(state, "self") {
        return;
    }
    if bond::grid_square_distance(owner, position) <= 120 {
        return;
    }
    let turn = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .map(|t| t.turn)
        .unwrap_or(0);
    if let Some(companion) = state.companions.dark_companion.as_mut() {
        companion.pending_recall = Some(format!(
            "Native own-turn {turn} began with companion over 120 feet away"
        ));
        facts.push("Dark Companion must return adjacent now; resolve its actual return square before using its adjacency penalty. The trigger remains captured even if the owner subsequently moves.".into());
    }
}

impl Engine {
    pub fn select_dark_companion(
        &self,
        d: &CharacterDraft,
        source: &str,
        historical: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed = source.trim();
        bond::reject_rule(
            d.level_in_class("Hexblade") < 4
                || !crate::hexblade::active(d)
                || trimmed.is_empty()
                || source.len() > 1000
                || d.class_play.companions.dark_companion.is_some()
                || !d.hexblade_familiar_rituals.is_empty()
                || d.class_play.companions.hexblade_familiar_binding.is_some(),
            "Select Dark Companion at Hexblade 4 with source before acquiring the replaced Hexblade familiar; this does not retrain existing familiar history",
        )?;
        bond::reject_missing(
            d.level_in_class("Hexblade") > 4 && !historical,
            "Confirm the replacement was actually selected at Hexblade 4",
        )?;
        let mut state = d.class_play.clone();
        state.companions.dark_companion = Some(pcgen_core::class_play::DarkCompanion {
            selection_source: trimmed.into(),
            ritual: None,
            position: None,
            plane: crate::monk_actions::actor_plane(&d.class_play, "self"),
            suppressed: None,
            dispelled_until: None,
            events: Vec::new(),
            pending_recall: None,
            prior_rituals: Vec::new(),
            movements: Vec::new(),
            suppression_causes: std::collections::BTreeMap::new(),
        });
        bond::finish_checked(state, true, vec![format!(
            "Dark Companion replaces only the Hexblade familiar grant; no creature, ritual or debuff created. Source: {source}"
        )])
    }

    pub fn begin_dark_companion_creation(
        &self,
        d: &CharacterDraft,
        source: &str,
        materials_paid: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).into_engine()?;
        crate::combat::require_attention(d).into_engine()?;
        let trimmed = source.trim();
        bond::reject_rule(
            !materials_paid
                || trimmed.is_empty()
                || source.len() > 1000
                || d.level_in_class("Hexblade") < 4
                || !crate::hexblade::active(d),
            "Record actual external expenditure of 100 gp magical materials and source; no native purse or free recovery is inferred",
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let companion = state
            .companions
            .dark_companion
            .as_mut()
            .ok_rule("Select Dark Companion first")?;
        bond::reject_rule(
            companion
                .ritual
                .as_ref()
                .is_some_and(|r| r.completed || r.interrupted.is_none()),
            "An active or completed creation cannot be replaced; dispelling uses its own mandatory return timer",
        )?;
        if let Some(previous) = companion.ritual.take() {
            companion.prior_rituals.push(previous);
        }
        companion.ritual = Some(pcgen_core::class_play::DarkCompanionRitual {
            started: now,
            ready: bond::day_window_deadline(now, "Creation time overflow")?,
            payment_source: trimmed.into(),
            completed: false,
            interrupted: None,
            interrupted_at: None,
            completed_at: None,
            completion_source: None,
        });
        bond::finish_checked(state, true, vec![format!(
            "Dark Companion creation begun: 24 actual hours and 100 gp externally paid materials; no companion effect before completion. Source: {source}"
        )])
    }

    pub fn complete_dark_companion_creation(
        &self,
        d: &CharacterDraft,
        position: [i32; 2],
        source: &str,
        uninterrupted: bool,
    ) -> EngineResult<PlayResult> {
        crate::monk_actions::require_action_available(d).into_engine()?;
        crate::combat::require_attention(d).into_engine()?;
        let trimmed = source.trim();
        bond::reject_rule(
            !uninterrupted
                || trimmed.is_empty()
                || source.len() > 1000
                || position
                    .iter()
                    .any(|coordinate| coordinate.unsigned_abs() > 10_000)
                || !crate::hexblade::active(d)
                || d.level_in_class("Hexblade") < 4,
            "Record completed uninterrupted creation and a bounded actual adjacent square",
        )?;
        let plane = bond::require_owner_adjacent_square(
            &d.class_play,
            position,
            "Register self",
            "Created Dark Companion must stand adjacent to its owner",
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let companion = state
            .companions
            .dark_companion
            .as_mut()
            .ok_rule("Select Dark Companion")?;
        let ritual = companion
            .ritual
            .as_mut()
            .filter(|ritual| {
                !ritual.completed && ritual.interrupted.is_none() && ritual.ready <= now
            })
            .ok_rule("The original uninterrupted 24-hour creation is not complete")?;
        ritual.completed = true;
        ritual.completed_at = Some(now);
        ritual.completion_source = Some(trimmed.into());
        companion.position = Some(position);
        companion.plane = plane;
        bond::finish_checked(state, true, vec![format!(
            "Dark Companion created at {},{}; a noncreature five-foot effect, no attack/flanking/occupancy restriction. Adjacent enemies suffer -2 saves and AC only while it occupies its own empty square. Source: {source}",
            position[0], position[1]
        )])
    }

    /// Record an actually resolved external magical interaction, without inventing
    /// a dispel roll, caster level, antimagic area or an action by the Hexblade.
    pub fn record_dark_companion_magic(
        &self,
        d: &CharacterDraft,
        kind: &str,
        source: &str,
        actual: bool,
    ) -> EngineResult<PlayResult> {
        self.record_dark_companion_magic_cause(d, kind, "legacy", source, actual)
    }

    pub fn record_dark_companion_magic_cause(
        &self,
        d: &CharacterDraft,
        kind: &str,
        cause: &str,
        source: &str,
        actual: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed_source = source.trim();
        let trimmed_cause = cause.trim();
        bond::reject_input(
            !actual
                || trimmed_source.is_empty()
                || source.len() > 1000
                || trimmed_cause.is_empty()
                || cause.len() > 200,
            "Supply a stable cause identity, actual resolved magical interaction and source",
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let companion = state
            .companions
            .dark_companion
            .as_mut()
            .filter(|c| c.ritual.as_ref().is_some_and(|r| r.completed))
            .ok_rule("Create Dark Companion first")?;
        if companion.suppression_causes.is_empty() {
            if let Some(legacy) = &companion.suppressed {
                companion
                    .suppression_causes
                    .insert("legacy".into(), legacy.clone());
            }
        }
        match kind {
            "suppress" => {
                bond::reject_rule(
                    companion.suppression_causes.contains_key(trimmed_cause),
                    "This suppression cause is already active; use a distinct identity for an independent cause",
                )?;
                companion
                    .suppression_causes
                    .insert(trimmed_cause.into(), trimmed_source.into());
            }
            "resume" => {
                if companion.suppression_causes.remove(trimmed_cause).is_none() {
                    return Err(EngineError::rule_failure(
                        "No active suppression with this cause identity; other causes cannot be cleared implicitly",
                    ));
                }
            }
            "dispel" => {
                bond::reject_rule(
                    companion.dispelled_until.is_some(),
                    "An absent dispelled companion cannot be dispelled again to reset its return",
                )?;
                companion.dispelled_until =
                    Some(bond::day_window_deadline(now, "Reformation time overflow")?);
                companion.position = None;
                companion.pending_recall = None;
            }
            _ => {
                return Err(EngineError::invalid_input(
                    "Choose suppress, resume or dispel",
                ))
            }
        }
        companion.suppressed = if companion.suppression_causes.is_empty() {
            None
        } else {
            Some(format!(
                "Active suppression causes: {}",
                companion
                    .suppression_causes
                    .keys()
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        };
        companion
            .events
            .push(pcgen_core::class_play::DarkCompanionEvent {
                seconds: now,
                kind: kind.into(),
                source: format!("Cause {trimmed_cause}: {trimmed_source}"),
                position: companion.position,
                spell_level: d.level_in_class("Hexblade") / 4,
                reforms_at: companion.dispelled_until,
            });
        bond::finish_checked(state, true, vec![format!(
            "Dark Companion {kind}: actual external outcome recorded; no owner action or material payment. Source: {source}"
        )])
    }

    /// Resolve the square of the mandatory return once the original timer is due.
    /// This is not a new ritual, voluntary activation or paid owner action.
    pub fn reform_dark_companion(
        &self,
        d: &CharacterDraft,
        position: [i32; 2],
        source: &str,
        actual_return: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed = source.trim();
        bond::reject_input(
            !actual_return
                || trimmed.is_empty()
                || source.len() > 1000
                || position.iter().any(|c| c.unsigned_abs() > 10_000),
            "Supply the actual adjacent return square and source",
        )?;
        let plane = bond::require_owner_adjacent_square(
            &d.class_play,
            position,
            "Register the owner's current position",
            "Dark Companion reforms adjacent to its owner",
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let companion = state
            .companions
            .dark_companion
            .as_mut()
            .ok_rule("Select Dark Companion")?;
        let due = companion
            .dispelled_until
            .filter(|due| *due <= now)
            .ok_rule("The original 24-hour reformation timer is not due")?;
        companion.position = Some(position);
        companion.plane = plane;
        companion.dispelled_until = None;
        companion
            .events
            .push(pcgen_core::class_play::DarkCompanionEvent {
                seconds: now,
                kind: "reform".into(),
                source: trimmed.into(),
                position: Some(position),
                spell_level: d.level_in_class("Hexblade") / 4,
                reforms_at: Some(due),
            });
        bond::finish_checked(state, true, vec![format!(
            "Mandatory Dark Companion return resolved after its original timer; suppression remains until its own cause ends. Source: {source}"
        )])
    }

    pub fn recall_dark_companion(
        &self,
        d: &CharacterDraft,
        position: [i32; 2],
        source: &str,
        line_of_effect_lost: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed = bond::require_bounded_text(
            source,
            1000,
            "Supply a bounded actual adjacent recall square and trigger source",
        )?;
        bond::require_bounded_coord(
            position,
            "Supply a bounded actual adjacent recall square and trigger source",
        )?;
        let plane = bond::require_owner_adjacent_square(
            &d.class_play,
            position,
            "Register the owner's position",
            "Dark Companion recall must end adjacent to its owner",
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let companion = state
            .companions
            .dark_companion
            .as_mut()
            .filter(|c| {
                c.dispelled_until.is_none()
                    && c.position.is_some()
                    && c.ritual.as_ref().is_some_and(|r| r.completed)
            })
            .ok_rule("Recall requires an existing undispelled companion")?;
        let trigger = if line_of_effect_lost {
            format!("Actual loss of line of effect: {source}")
        } else {
            companion
                .pending_recall
                .clone()
                .ok_rule("No native start-turn distance trigger; distance alone during the turn does not authorize recall")?
        };
        companion.position = Some(position);
        companion.plane = plane;
        companion.pending_recall = None;
        companion
            .events
            .push(pcgen_core::class_play::DarkCompanionEvent {
                seconds: now,
                kind: "recall".into(),
                source: format!("{trigger}; adjacent square: {trimmed}"),
                position: Some(position),
                spell_level: d.level_in_class("Hexblade") / 4,
                reforms_at: None,
            });
        bond::finish_checked(state, true, vec![format!(
            "Mandatory Dark Companion recall resolved without an owner action or payment. Source: {source}"
        )])
    }

    /// Source-bearing interruption is a fact about the ongoing process; it
    /// does not require the interrupted owner to be able to take an action.
    pub fn interrupt_dark_companion_creation(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed = source.trim();
        bond::reject_input(
            !actual || trimmed.is_empty() || source.len() > 1000,
            "Record the actual creation interruption and its source",
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let ritual = state
            .companions
            .dark_companion
            .as_mut()
            .and_then(|c| c.ritual.as_mut())
            .filter(|r| !r.completed && r.interrupted.is_none())
            .ok_rule("No ongoing Dark Companion creation to interrupt")?;
        ritual.interrupted = Some(trimmed.into());
        ritual.interrupted_at = Some(now);
        bond::finish_checked(state, true, vec![format!(
            "Dark Companion creation interrupted; original payment and timing retained, no companion created and no automatic material refund. A new attempt requires its own actual payment evidence. Source: {source}"
        )])
    }

    /// One ordinary speed allowance, split into source-confirmed route legs.
    /// Additional moves and mixed-mode conversion need a separate budget policy.
    pub fn move_dark_companion(
        &self,
        d: &CharacterDraft,
        position: [i32; 2],
        mode: &str,
        path_feet: u32,
        source: &str,
        actual_route: bool,
    ) -> EngineResult<PlayResult> {
        let trimmed = source.trim();
        bond::reject_input(
            !actual_route
                || trimmed.is_empty()
                || source.len() > 1000
                || position.iter().any(|c| c.unsigned_abs() > 10_000)
                || path_feet == 0
                || path_feet > 10_000,
            "Supply an actual bounded route, maintained line of effect, movement mode and source",
        )?;
        crate::monk_actions::require_action_available(d).into_engine()?;
        crate::combat::require_attention(d).into_engine()?;
        bond::require_active_hexblade(
            d,
            4,
            "Active Hexblade 4 is required to direct Dark Companion",
        )?;
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|t| t.own_turn_open)
            .ok_rule("Dark Companion moves during its owner's tracked turn")?
            .turn;
        let companion = d
            .class_play
            .companions
            .dark_companion
            .as_ref()
            .filter(|c| {
                c.suppressed.is_none()
                    && c.suppression_causes.is_empty()
                    && c.dispelled_until.is_none()
                    && c.pending_recall.is_none()
                    && c.ritual.as_ref().is_some_and(|r| r.completed)
            })
            .ok_rule(
                "An existing unsuppressed companion with no pending mandatory return is required",
            )?;
        let from = companion
            .position
            .ok_evidence("Companion position unavailable")?;
        bond::reject_rule(
            companion.plane != crate::monk_actions::actor_plane(&d.class_play, "self"),
            "Resolve cross-plane line of effect and mandatory return first",
        )?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let mode = mode.trim().to_ascii_lowercase();
        let speed = snapshot
            .movement
            .get(&mode)
            .copied()
            .filter(|s| *s > 0)
            .ok_rule("The owner does not currently possess this movement mode")?;
        let owner = bond::scene_actor(&d.class_play, "self", "Register the owner")?;
        bond::reject_input(
            bond::grid_displacement(owner, from, position) > path_feet,
            "Actual route length cannot be shorter than displacement",
        )?;
        let earlier = companion
            .movements
            .iter()
            .filter(|m| m.turn == turn)
            .collect::<Vec<_>>();
        bond::reject_unimpl(
            earlier.iter().any(|m| m.mode != mode),
            "Mixed movement modes need a separate conversion budget; do not reset the allowance by changing modes",
        )?;
        let spent = earlier
            .iter()
            .try_fold(0u32, |sum, m| sum.checked_add(m.path_feet))
            .ok_overflow("Movement distance overflow")?;
        let allowance = earlier
            .iter()
            .map(|m| m.speed)
            .min()
            .unwrap_or(speed)
            .min(speed);
        bond::reject_rule(
            spent
                .checked_add(path_feet)
                .is_none_or(|total| total > allowance),
            "This ordinary companion movement exceeds its current captured speed allowance; additional moves require their own budget resolver",
        )?;
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let companion = state
            .companions
            .dark_companion
            .as_mut()
            .ok_rule("Select Dark Companion")?;
        companion.position = Some(position);
        companion
            .movements
            .push(pcgen_core::class_play::DarkCompanionMove {
                turn,
                seconds: now,
                from,
                to: position,
                mode: mode.clone(),
                speed,
                path_feet,
                source: trimmed.into(),
            });
        bond::finish_checked(state, true, vec![format!(
            "Dark Companion moved {path_feet} feet by {mode}, owner speed {speed}; no owner move action, attack of opportunity or creature created. Actual route, terrain and continuous line of effect source: {source}"
        )])
    }
}
