//! CPsi p.71: next damaging melee attack, using native incoming weapon damage.
use crate::divine_mind::aura_engine::{
    reject_rule, reject_ruling, reject_unimpl, ActionCost, LegacyExt, MantleAuraEngine, MantleGate,
    OptionExt, QueuedTriggerLedger,
};
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineResult};
use pcgen_core::{
    class_play::ClassPlay, pain_mantle::PainMantleUse, tactics::PhysicalWeaponSource,
};

pub(crate) fn reflect_checked(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    hit_id: &str,
    damage: i64,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let Some(index) =
        QueuedTriggerLedger::find_unresolved_index(&state.psionics.pain_mantle_uses, |record| {
            record.resolved.is_none()
        })
    else {
        return Ok(());
    };
    let hit = state
        .combat
        .tactics
        .incoming_weapon_hits
        .get(hit_id)
        .or_missing("Pain mantle incoming hit unavailable")?
        .clone();
    if hit.target != "self"
        || hit.attacker == "self"
        || hit.cancelled
        || hit.source != PhysicalWeaponSource::Melee
        || damage <= 0
    {
        return Ok(());
    }
    reject_rule(
        hit.registered_seconds
            .is_none_or(|seconds| seconds < state.psionics.pain_mantle_uses[index].activated),
        "An older or undated melee impact cannot consume a later Pain mantle activation; reconcile its original damage first",
    )?;
    if crate::dragon_adaptation::magic_suppressed(state, "self") {
        facts.push("Pain mantle feedback is suppressed at this impact; its paid pending effect is not resolved by this path.".into());
        return Ok(());
    }
    reject_ruling(
        state.psionics.time_mantle_damage.contains_key(hit_id)
            || hit.shield_ally_absorption.is_some(),
        "Resolve Pain mantle feedback ordering with delayed or split damage before committing this hit",
    )?;
    let reflected = damage / 2;
    let massive = state.psionics.pain_mantle_uses[index].massive_die;
    let context = MantleAuraEngine::draft_with_state(d, state);
    let event_start = state.combat.native_damage_events.len();
    // Consume locally before damage reactions. The returned transaction is atomic.
    let record = &mut state.psionics.pain_mantle_uses[index];
    record.hit = Some(hit_id.into());
    record.attacker = Some(hit.attacker.clone());
    record.incoming_damage = Some(damage);
    record.reflected_damage = Some(reflected);
    record.resolved = Some(state.scene.encounter.seconds);
    if reflected > 0 {
        let fort = engine
            .effective_save_bonus(
                &context,
                &hit.attacker,
                pcgen_core::magic::SaveKind::Fortitude,
            )
            .engine()?;
        crate::encounter_health::apply_damage(
            engine,
            &context,
            state,
            crate::encounter_health::DamagePacket {
                target: &hit.attacker,
                damage: reflected,
                massive,
                fort,
            },
            facts,
        )
        .engine()?;
    }
    for event in state
        .combat
        .native_damage_events
        .iter_mut()
        .skip(event_start)
    {
        event.source_hit = Some(hit_id.into());
        event.source = format!("Pain and Suffering mantle feedback from incoming hit {hit_id}");
    }
    facts.push(format!("Pain and Suffering granted ability: next damaging melee hit {hit_id} dealt {damage}; attacker {} takes {reflected} feedback damage (half rounded down). This does not reduce the original damage or apply the psychic aura bonus.", hit.attacker));
    Ok(())
}

pub(crate) fn reflect(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    hit_id: &str,
    damage: i64,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    reflect_checked(engine, d, state, hit_id, damage, facts).map_err(Into::into)
}

impl Engine {
    pub fn require_pain_mantle_edit_checked(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        MantleGate::require_unchanged(
            &before.class_play.psionics.pain_mantle_uses,
            &after.class_play.psionics.pain_mantle_uses,
            "Use actual Pain mantle activation and incoming damage settlement instead of rewriting paid feedback history",
        )
    }
    pub fn require_pain_mantle_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        self.require_pain_mantle_edit_checked(before, after)
            .map_err(Into::into)
    }

    pub fn activate_pain_mantle_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_immediate_action: bool,
        massive_die: Option<u32>,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        let req_msg = "Require acquired Pain and Suffering, actual focus, sourced immediate-action circumstances and no unresolved paid feedback";
        let source = MantleGate::require_source(source, actual_immediate_action, 4000, req_msg)?;
        gate.require_acquired("Pain and Suffering", req_msg)?;
        gate.require_focused(req_msg)?;
        reject_rule(
            QueuedTriggerLedger::find_unresolved_index(
                &d.class_play.psionics.pain_mantle_uses,
                |r| r.resolved.is_none(),
            )
            .is_some(),
            req_msg,
        )?;
        let die_msg = "Reserve an actual d20 result for a possible feedback massive-damage save; unused dice have no effect";
        MantleGate::require_d20(massive_die.or_input(die_msg)?, die_msg)?;
        gate.require_supernatural_self()?;
        reject_unimpl(
            d.class_play
                .psionics
                .time_mantle_damage
                .values()
                .any(|record| record.resolved.is_none()),
            "Settle outstanding Time-mantle damage before activating feedback; combined delayed-damage ordering is not yet implemented",
        )?;
        let mut state = d.class_play.clone();
        MantleGate::spend_focus_and_action(&mut state, ActionCost::Immediate)?;
        let entry = PainMantleUse {
            activated: state.scene.encounter.seconds,
            source: source.into(),
            sources: gate.source_pairs("Pain and Suffering"),
            massive_die,
            hit: None,
            attacker: None,
            incoming_damage: None,
            reflected_damage: None,
            resolved: None,
        };
        QueuedTriggerLedger::queue_unresolved(
            &mut state.psionics.pain_mantle_uses,
            entry,
            |record| record.resolved.is_none(),
            req_msg,
        )?;
        MantleAuraEngine::finish(state, true, vec!["Pain and Suffering: immediate action and native focus spent for the next supported damaging melee attack on self. No daily limit, duration, second source bonus or damage reduction invented.".into()])
    }
    pub fn activate_pain_mantle(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_immediate_action: bool,
        massive_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.activate_pain_mantle_checked(d, source, actual_immediate_action, massive_die)
            .map_err(Into::into)
    }
}
