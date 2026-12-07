//! CAd pp.6-8: daily ki and Ki Dodge. Expenditure is separate from temporary effects.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
pub(crate) use pcgen_engine_core::play_queries::ninja_ki::capacity;
#[derive(Debug, Clone, Copy)]
pub struct NinjaConcealmentRequest<'a> {
    pub hit_id: &'a str,
    pub percentile: u32,
    pub attacker_true_seeing: bool,
    pub bypasses_invisibility: bool,
    pub other_concealment: u32,
    pub blind_fight: bool,
    pub reroll: Option<u32>,
}

impl Engine {
    pub fn record_ninja_ki_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
    ) -> EngineResult<PlayResult> {
        let mut state = d.class_play.clone();
        state.combat.tactics.ninja_ki_suppressed = suppressed;
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Ninja supernatural suppression recorded: {suppressed}. Spent daily uses and expiration times are unchanged."
            )],
        )
    }
    pub fn activate_ninja_ki_dodge(
        &self,
        d: &CharacterDraft,
        own_action: bool,
        swift_available: bool,
    ) -> EngineResult<PlayResult> {
        let synced = crate::monk_actions::ledger::prepare_martial_ledger(d)?;
        crate::monk_actions::ledger::enforce_no_ledger_suppression(
            &synced,
            &pcgen_core::mechanisms::ActorId::new("self"),
            "ninja_ki",
            "Ninja ki is suppressed in the encounter ledger",
        )?;
        let mut working = d.clone();
        crate::monk_actions::ledger::hydrate_daily_pool_from_ledger(
            &mut working,
            &synced,
            crate::monk_actions::ledger::NINJA_KI_POOL_ID,
            crate::monk_actions::ledger::NINJA_KI_MIRROR_KEY,
            1,
            "No daily Ninja ki uses remain",
        )?;
        let d = &working;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if d.level_in_class("Ninja") < 6
            || d.class_play.combat.tactics.ninja_ki_suppressed
            || !own_action
            || !swift_available
            || d.class_play.combat.tactics.reactive_actions.is_none()
                && (d.class_play.combat.tactics.ninja_next_swift
                    > d.class_play.scene.encounter.seconds
                    || d.encounter_ledger.spellthief_next_swift()
                        > d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure(
                "Ki Dodge requires Ninja 6, unsuppressed power and an available swift action during the ninja's own action",
            ));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register self"))?;
        if actor.dead || actor.unconscious {
            return Err(EngineError::rule_failure("A conscious ninja is required"));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if !crate::ninja::unarmored_light(d, &snapshot.equipment) {
            return Err(EngineError::rule_failure(
                "Ki powers require no armor and light load",
            ));
        }
        let cap = capacity(
            d,
            *snapshot
                .stats
                .get("WIS")
                .ok_or_else(|| EngineError::missing_evidence("Wisdom unavailable"))?,
        );
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("ninja_ki")
            .copied()
            .unwrap_or(0);
        if spent >= cap {
            return Err(EngineError::rule_failure("No daily Ninja ki uses remain"));
        }
        let mut state = d.class_play.clone();
        state.scene.resources.daily.insert(
            "ninja_ki".into(),
            spent
                .checked_add(1)
                .ok_or_else(|| EngineError::overflow("Ki use overflow"))?,
        );
        let expires = state
            .scene
            .encounter
            .seconds
            .checked_add(6)
            .ok_or_else(|| EngineError::overflow("Time overflow"))?;
        let miss_chance = if d.level_in_class("Ninja") >= 18 {
            50
        } else {
            20
        };
        state.combat.tactics.ninja_ki_dodge = Some(pcgen_core::tactics::NinjaKiDodge {
            expires,
            miss_chance,
        });
        if state.combat.tactics.reactive_actions.is_some() {
            crate::reactive_actions::spend_swift(&mut state, &d.encounter_ledger)?;
        }
        state.combat.tactics.ninja_next_swift = expires;
        let play = crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Ki Dodge: swift action, no opportunity attack; one ki use spent ({}/{cap}); {miss_chance}% miss chance for six seconds. Does not stack with other concealment.",
                spent + 1
            )],
        )?;
        crate::monk_actions::ledger::finalize_martial_play(self, d, synced, play)
    }
    pub fn ninja_ki_dodge_reaction(
        &self,
        d: &CharacterDraft,
        hit_id: &str,
        percentile: u32,
        attacker_true_seeing: bool,
        other_concealment: u32,
    ) -> EngineResult<PlayResult> {
        self.ninja_concealment_reaction(
            d,
            NinjaConcealmentRequest {
                hit_id,
                percentile,
                attacker_true_seeing,
                bypasses_invisibility: false,
                other_concealment,
                blind_fight: false,
                reroll: None,
            },
        )
    }
    pub fn ninja_concealment_reaction(
        &self,
        d: &CharacterDraft,
        req: NinjaConcealmentRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let NinjaConcealmentRequest {
            hit_id,
            percentile,
            attacker_true_seeing,
            bypasses_invisibility,
            other_concealment,
            blind_fight,
            reroll,
        } = req;
        if !(1..=100).contains(&percentile) || other_concealment > 50 {
            return Err(EngineError::invalid_input(
                "Supply percentile 1-100 and other remaining concealment chance 0-50",
            ));
        }
        let hit = d
            .class_play
            .combat
            .tactics
            .incoming_weapon_hits
            .get(hit_id)
            .ok_or_else(|| EngineError::missing_evidence("Register the incoming weapon hit"))?;
        if hit.cancelled
            || hit.resolved_damage.is_some()
            || hit.ki_dodge_checked
            || !hit.ninja_invisibility
                && hit.ninja_ki_miss_chance == 0
                && !hit.entropic_ward
                && !hit.hexblade_unluck
        {
            return Err(EngineError::rule_failure(
                "This pending hit has no unresolved recorded concealment, Entropic Warding or Aura of Unluck",
            ));
        }
        let ki = if attacker_true_seeing {
            0
        } else {
            hit.ninja_ki_miss_chance
        };
        let invisible = if hit.ninja_invisibility && !attacker_true_seeing && !bypasses_invisibility
        {
            50
        } else {
            0
        };
        let ward = if hit.entropic_ward { 20 } else { 0 };
        let unluck = if hit.hexblade_unluck { 20 } else { 0 };
        let concealment = ki.max(invisible).max(other_concealment);
        let chance = concealment.max(ward).max(unluck);
        let first_miss = percentile <= chance;
        let may_reroll = blind_fight
            && hit.source == pcgen_core::tactics::PhysicalWeaponSource::Melee
            && first_miss
            && concealment > 0
            && concealment == chance;
        let missed = if may_reroll {
            let roll = reroll
                .filter(|roll| (1..=100).contains(roll))
                .ok_or_else(|| {
                    EngineError::invalid_input(
                        "Supply the melee Blind-Fight reroll percentile after the first concealment miss",
                    )
                })?;
            roll <= chance
        } else {
            if reroll.is_some() {
                return Err(EngineError::rule_failure(
                    "Blind-Fight reroll requires a first-roll concealment miss on a melee attack",
                ));
            }
            first_miss
        };
        let ward_sources = hit.attack_ward_sources.clone();
        let mut state = d.class_play.clone();
        let hit = state
            .combat
            .tactics
            .incoming_weapon_hits
            .get_mut(hit_id)
            .ok_or_else(|| EngineError::missing_evidence("Hit unavailable"))?;
        hit.ki_dodge_checked = true;
        hit.cancelled = missed;
        if missed {
            hit.energy_shield = None;
        }
        hit.ninja_unseen = invisible > 0;
        hit.ninja_concealed = ki.max(invisible).max(other_concealment) > 0;
        crate::feature_resolution::finish(
            state,
            missed,
            vec![format!(
                "Miss percentile {percentile} vs {chance}%; Entropic Shield/Warding {ward}%; Aura of Unluck {unluck}%; captured ward sources {ward_sources:?}; Ki Dodge {ki}%; invisibility {invisible}%; other remaining concealment {other_concealment}%; True Seeing {attacker_true_seeing}; Blind-Fight reroll {reroll:?}; hit cancelled {missed}. See Invisibility bypasses invisibility alone. Highest chance used once; Blind-Fight permits one eligible melee concealment reroll, never a ward-only reroll or one roll per source."
            )],
        )
    }
}
