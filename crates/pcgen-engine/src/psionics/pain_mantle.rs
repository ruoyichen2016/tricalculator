//! CPsi p.71: next damaging melee attack, using native incoming weapon damage.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::ClassPlay, pain_mantle::PainMantleUse, tactics::PhysicalWeaponSource,
};

pub(crate) fn reflect(
    engine: &Engine,
    d: &CharacterDraft,
    state: &mut ClassPlay,
    hit_id: &str,
    damage: i64,
    facts: &mut Vec<String>,
) -> Result<(), String> {
    let Some(index) = state
        .psionics
        .pain_mantle_uses
        .iter()
        .position(|record| record.resolved.is_none())
    else {
        return Ok(());
    };
    let hit = state
        .combat
        .tactics
        .incoming_weapon_hits
        .get(hit_id)
        .ok_or("Pain mantle incoming hit unavailable")?
        .clone();
    if hit.target != "self"
        || hit.attacker == "self"
        || hit.cancelled
        || hit.source != PhysicalWeaponSource::Melee
        || damage <= 0
    {
        return Ok(());
    }
    if hit
        .registered_seconds
        .is_none_or(|seconds| seconds < state.psionics.pain_mantle_uses[index].activated)
    {
        return Err("An older or undated melee impact cannot consume a later Pain mantle activation; reconcile its original damage first".into());
    }
    if crate::dragon_adaptation::magic_suppressed(state, "self") {
        facts.push("Pain mantle feedback is suppressed at this impact; its paid pending effect is not resolved by this path.".into());
        return Ok(());
    }
    if state.psionics.time_mantle_damage.contains_key(hit_id)
        || hit.shield_ally_absorption.is_some()
    {
        return Err("Resolve Pain mantle feedback ordering with delayed or split damage before committing this hit".into());
    }
    let reflected = damage / 2;
    let massive = state.psionics.pain_mantle_uses[index].massive_die;
    let mut context = d.clone();
    context.class_play = state.clone();
    let event_start = state.combat.native_damage_events.len();
    // Consume locally before damage reactions. The returned transaction is atomic.
    let record = &mut state.psionics.pain_mantle_uses[index];
    record.hit = Some(hit_id.into());
    record.attacker = Some(hit.attacker.clone());
    record.incoming_damage = Some(damage);
    record.reflected_damage = Some(reflected);
    record.resolved = Some(state.scene.encounter.seconds);
    if reflected > 0 {
        let fort = engine.effective_save_bonus(
            &context,
            &hit.attacker,
            pcgen_core::magic::SaveKind::Fortitude,
        )?;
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
        )?;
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
    facts.push(format!("Pain and Suffering granted ability: next damaging melee hit {hit_id} dealt {damage}; attacker {} takes {reflected} feedback damage (half rounded down). This does not reduce the original damage or apply the psychic aura bonus.",hit.attacker));
    Ok(())
}
impl Engine {
    pub fn require_pain_mantle_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.psionics.pain_mantle_uses != after.class_play.psionics.pain_mantle_uses
        {
            return Err("Use actual Pain mantle activation and incoming damage settlement instead of rewriting paid feedback history".into());
        }
        Ok(())
    }
    pub fn activate_pain_mantle(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_immediate_action: bool,
        massive_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        if !actual_immediate_action
            || source.trim().is_empty()
            || source.len() > 4000
            || !crate::mantle_access::acquired(d, "Pain and Suffering")
            || !crate::psionic_focus::focused(&d.class_play)
            || d.class_play
                .psionics
                .pain_mantle_uses
                .iter()
                .any(|record| record.resolved.is_none())
        {
            return Err("Require acquired Pain and Suffering, actual focus, sourced immediate-action circumstances and no unresolved paid feedback".into());
        }
        if massive_die.is_none_or(|die| !(1..=20).contains(&die)) {
            return Err("Reserve an actual d20 result for a possible feedback massive-damage save; unused dice have no effect".into());
        }
        crate::spellthief::require_supernatural_use(d, "self")?;
        if d.class_play
            .psionics
            .time_mantle_damage
            .values()
            .any(|record| record.resolved.is_none())
        {
            return Err("Settle outstanding Time-mantle damage before activating feedback; combined delayed-damage ordering is not yet implemented".into());
        }
        let mut sources = Vec::new();
        if let Some(record) = crate::ardent::granted_mantle(d, "Pain and Suffering") {
            sources.push(("Ardent".into(), record.source.clone()));
        }
        if let Some(record) = crate::divine_mind::granted_mantle(d, "Pain and Suffering") {
            sources.push(("Divine Mind".into(), record.source.clone()));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_immediate(&mut state)?;
        state.psionics.psionic_focus = None;
        state.psionics.pain_mantle_uses.push(PainMantleUse {
            activated: state.scene.encounter.seconds,
            source: source.trim().into(),
            sources,
            massive_die,
            hit: None,
            attacker: None,
            incoming_damage: None,
            reflected_damage: None,
            resolved: None,
        });
        crate::feature_resolution::finish(state,true,vec!["Pain and Suffering: immediate action and native focus spent for the next supported damaging melee attack on self. No daily limit, duration, second source bonus or damage reduction invented.".into()])
    }
}
