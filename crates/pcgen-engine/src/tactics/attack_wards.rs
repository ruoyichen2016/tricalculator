//! Source-bound nonvisual attack miss chances; not concealment qualification.
pub use crate::combat::ledger as combat_ledger;
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::combat::{AttackWardKind, ExternalAttackWard};

pub(crate) fn active(d: &CharacterDraft, target: &str, kind: AttackWardKind) -> bool {
    if target == "self" {
        return match kind {
            AttackWardKind::EntropicShield => {
                crate::warlock_skill_invocations::entropic_shield_active(d)
            }
            AttackWardKind::AuraOfUnluck => crate::hexblade::unluck_active(d),
        };
    }
    let now = d.class_play.scene.encounter.seconds;
    d.class_play
        .combat
        .external_attack_wards
        .iter()
        .any(|ward| {
            ward.target == target
                && ward.kind == kind
                && ward.ended.is_none()
                && ward.started <= now
                && ward.expires > now
        })
}
pub(crate) fn miss_chance(d: &CharacterDraft, target: &str, ranged: bool) -> u32 {
    if active(d, target, AttackWardKind::AuraOfUnluck)
        || ranged && active(d, target, AttackWardKind::EntropicShield)
    {
        20
    } else {
        0
    }
}
pub(crate) fn source_ids(d: &CharacterDraft, target: &str, ranged: bool) -> Vec<String> {
    if target == "self" {
        let mut sources = Vec::new();
        if active(d, target, AttackWardKind::AuraOfUnluck) {
            sources.push("native:hexblade:aura_of_unluck".into());
        }
        if ranged && active(d, target, AttackWardKind::EntropicShield) {
            sources.push("native:warlock:entropic_warding".into());
        }
        return sources;
    }
    let now = d.class_play.scene.encounter.seconds;
    d.class_play
        .combat
        .external_attack_wards
        .iter()
        .filter(|ward| {
            ward.target == target
                && ward.ended.is_none()
                && ward.started <= now
                && ward.expires > now
                && (ranged || ward.kind == AttackWardKind::AuraOfUnluck)
        })
        .map(|ward| ward.id.clone())
        .collect()
}
#[derive(Debug, Clone, Copy)]
pub struct ExternalAttackWardRequest<'a> {
    pub id: &'a str,
    pub target: &'a str,
    pub kind: AttackWardKind,
    pub remaining_seconds: u64,
    pub source: &'a str,
    pub actual_effect: bool,
}

impl Engine {
    pub fn record_external_attack_ward(
        &self,
        d: &CharacterDraft,
        req: ExternalAttackWardRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let next_ledger = crate::knight_defense::ledger::prepare_tactics_ledger(d)?;
        if crate::knight_defense::ledger::has_active_external_ward_clock(&next_ledger, req.id) {
            return Err(EngineError::invalid_input("Record a unique actual external Entropic Shield/Aura of Unluck effect, remaining duration and original source; self uses its native ability lifecycle"));
        }
        let ExternalAttackWardRequest {
            id,
            target,
            kind,
            remaining_seconds,
            source,
            actual_effect,
        } = req;
        let actor =
            d.class_play.scene.actors.get(target).ok_or_else(|| {
                EngineError::missing_evidence("Register the external ward recipient")
            })?;
        if target == "self"
            || actor.dead
            || actor.body == pcgen_core::class_play::TargetBody::Object
        {
            return Err(EngineError::rule_failure("Record a unique actual external Entropic Shield/Aura of Unluck effect, remaining duration and original source; self uses its native ability lifecycle"));
        }
        if !actual_effect
            || id.trim().is_empty()
            || id.len() > 200
            || source.trim().is_empty()
            || source.len() > 4000
            || !(1..=31536000).contains(&remaining_seconds)
            || d.class_play
                .combat
                .external_attack_wards
                .iter()
                .any(|ward| ward.id == id)
        {
            return Err(EngineError::invalid_input("Record a unique actual external Entropic Shield/Aura of Unluck effect, remaining duration and original source; self uses its native ability lifecycle"));
        }
        let mut state = d.class_play.clone();
        let started = state.scene.encounter.seconds;
        let expires = started
            .checked_add(remaining_seconds)
            .ok_or_else(|| EngineError::overflow("Ward expiration overflow"))?;
        state.combat.external_attack_wards.push(ExternalAttackWard {
            id: id.into(),
            target: target.into(),
            kind,
            started,
            expires,
            ended: None,
            source: source.trim().into(),
        });
        let play = crate::feature_resolution::finish(state,true,vec![format!("External {kind:?} effect {id} on {target} recorded through second {expires}; no casting, activation, resource grant or action executed. Its 20% nonvisual miss chance does not establish concealment for precision damage.")])?;
        crate::knight_defense::ledger::finalize_record_attack_ward_ledger(
            self,
            d,
            next_ledger,
            req,
            play,
        )
    }
    pub fn end_external_attack_ward(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 4000 {
            return Err(EngineError::invalid_input(
                "Record the actual ward-ending source or suppression event",
            ));
        }
        let next_ledger = crate::knight_defense::ledger::prepare_tactics_ledger(d)?;
        let active_actors =
            crate::knight_defense::ledger::active_external_ward_actors(&next_ledger, id);
        let active_in_play = d
            .class_play
            .combat
            .external_attack_wards
            .iter()
            .any(|ward| ward.id == id && ward.ended.is_none());
        let play = if active_in_play {
            let mut state = d.class_play.clone();
            let now = state.scene.encounter.seconds;
            let ward = state
                .combat
                .external_attack_wards
                .iter_mut()
                .find(|ward| ward.id == id && ward.ended.is_none())
                .ok_or_else(|| {
                    EngineError::rule_failure("No active external attack ward with this identity")
                })?;
            ward.ended = Some(now);
            ward.source.push_str(&format!("; ended: {}", source.trim()));
            crate::feature_resolution::finish(state,true,vec![format!("External attack ward {id} ended; original source and historical attack outcomes remain unchanged.")])?
        } else if !active_actors.is_empty() {
            crate::feature_resolution::finish(
                d.class_play.clone(),
                true,
                vec![format!(
                    "External attack ward {id} ended in encounter ledger; original source and historical attack outcomes remain unchanged."
                )],
            )?
        } else {
            return Err(EngineError::rule_failure(
                "No active external attack ward with this identity",
            ));
        };
        crate::knight_defense::ledger::finalize_end_attack_ward_ledger(
            self,
            d,
            next_ledger,
            id,
            active_actors,
            play,
        )
    }
}
