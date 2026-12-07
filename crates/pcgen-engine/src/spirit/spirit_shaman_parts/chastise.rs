use super::helpers::{ChastiseOutcome, ChastiseSpiritsRequest, SpiritEvidenceKind};
use super::ledger;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};

impl Engine {
    /// CD p.17: one area pulse, one use and one standard action. The map supplies
    /// saves for every eligible registered recipient, not a selected enemy list.
    pub fn chastise_spirits(
        &self,
        d: &CharacterDraft,
        damage_dice: &[u32],
        will_dice: &std::collections::BTreeMap<String, u32>,
        additional: &std::collections::BTreeMap<String, (SpiritEvidenceKind, String)>,
        massive_dice: &std::collections::BTreeMap<String, u32>,
        suppressed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.chastise_spirits_with_weakening(
            d,
            ChastiseSpiritsRequest {
                damage_dice,
                will_dice,
                additional,
                massive_dice,
                suppressed,
                weaken_rounds: 0,
            },
        )
    }
    pub fn chastise_spirits_with_weakening(
        &self,
        d: &CharacterDraft,
        req: ChastiseSpiritsRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let staged = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let working = ledger::hydrate_daily_pool_into_draft(
            d,
            &staged,
            ledger::CHASTISE_SPIRITS_POOL_ID,
            ledger::CHASTISE_SPIRITS_DAILY_KEY,
            "No Chastise Spirits daily uses remain",
        )?;
        let d = &working;
        let ChastiseSpiritsRequest {
            damage_dice,
            will_dice,
            additional,
            massive_dice,
            suppressed,
            weaken_rounds,
        } = req;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Spirit Shaman");
        if !(2..=20).contains(&level)
            || suppressed
            || weaken_rounds > level / 3
            || weaken_rounds > 0 && level < 16
        {
            return Err(EngineError::rule_failure("Require unsuppressed Spirit Shaman 2–20; weakening needs level 16 and trades three damage dice per round"));
        }
        let damage_count = level - weaken_rounds * 3;
        if damage_dice.len() != damage_count as usize
            || damage_dice.iter().any(|die| !(1..=6).contains(die))
        {
            return Err(EngineError::invalid_input(format!(
                "Supply exactly {damage_count} actual damage d6 after the weakening exchange"
            )));
        }
        if crate::mantle_confusion::confused(d, "self")
            && !d
                .class_play
                .combat
                .tactics
                .confusion_turn
                .is_some_and(|(_, behavior)| {
                    behavior == pcgen_core::combat::ConfusionBehavior::ActNormally
                })
        {
            return Err(EngineError::rule_failure("Chastise Spirits requires Act Normally during confusion; it cannot replace a forced nearest-creature weapon attack"));
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
        if origin.dead
            || origin.unconscious
            || crate::bard::fascinated(d, "self")
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
        {
            return Err(EngineError::rule_failure(
                "A conscious capable shaman must perform the standard action",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let capacity = u32::try_from((3i64 + i64::from(charisma)).max(0))
            .map_err(|_| EngineError::overflow("Chastise Spirits capacity overflow"))?;
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get("spirit_shaman_chastise")
            .copied()
            .unwrap_or(0);
        if spent >= capacity {
            return Err(EngineError::rule_failure(
                "No Chastise Spirits daily uses remain",
            ));
        }
        for (target, (kind, source)) in additional {
            self.spirit_shaman_target_eligibility(d, target, Some((*kind, source.as_str())))?;
        }
        let dc = 10 + i64::from(level) + i64::from(charisma);
        let rolled = damage_dice.iter().map(|die| i64::from(*die)).sum::<i64>();
        let (recipients, outcomes) = self.collect_chastise_outcomes(d, origin, req, dc, rolled)?;
        if will_dice.keys().any(|target| !recipients.contains(target))
            || massive_dice
                .keys()
                .any(|target| !recipients.contains(target))
        {
            return Err(EngineError::invalid_input(
                "Save dice must refer only to actual affected spirits in this pulse",
            ));
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        state
            .scene
            .resources
            .daily
            .insert("spirit_shaman_chastise".into(), spent + 1);
        let mut facts=vec![format!("Chastise Spirits: use {}/{capacity}, standard action, {damage_count}d6 = {rolled}, Will DC {dc}; weakening {weaken_rounds} rounds; all {} registered eligible spirits within 30 feet and line of effect. No attack roll, incorporeal miss chance, SR check or physical weapon DR.",spent+1,recipients.len())];
        for outcome in outcomes {
            if weaken_rounds > 0 && !outcome.saved {
                let expires = u64::from(weaken_rounds)
                    .checked_mul(6)
                    .and_then(|dur| state.scene.encounter.seconds.checked_add(dur))
                    .ok_or_else(|| EngineError::overflow("Spirit weakening expiry overflow"))?;
                state
                    .spirit
                    .weakened_spirits
                    .push(pcgen_core::spirit_shaman::WeakenedSpirit {
                        target: outcome.target.clone(),
                        source: "self".into(),
                        expires,
                        rounds: weaken_rounds,
                    });
                facts.push(format!("{}: spirit defenses weakened until second {expires}; SR and supported magic/material/alignment DR consumers apply the timed loss. Incorporeal movement and complete physical-interaction rules remain unfinished.", outcome.target));
            }
            facts.push(format!("{}: Will {}+{} vs {dc}, saved {}; damage {}. Successful native Mettle negates instead of halving.", outcome.target, outcome.die, outcome.bonus, outcome.saved, outcome.damage));
            if outcome.damage > 0 {
                crate::encounter_health::apply_damage(
                    self,
                    d,
                    &mut state,
                    crate::encounter_health::DamagePacket {
                        target: &outcome.target,
                        damage: outcome.damage,
                        massive: massive_dice.get(&outcome.target).copied(),
                        fort: outcome.fort,
                    },
                    &mut facts,
                )?;
            }
        }
        let play = crate::feature_resolution::finish(state, true, facts)?;
        ledger::finalize_spirit_play(self, d, staged, play)
    }
    fn collect_chastise_outcomes(
        &self,
        d: &CharacterDraft,
        origin: &pcgen_core::class_play::SceneActor,
        req: ChastiseSpiritsRequest<'_>,
        dc: i64,
        rolled: i64,
    ) -> EngineResult<(std::collections::BTreeSet<String>, Vec<ChastiseOutcome>)> {
        use pcgen_core::{
            class_play::{TargetBody, TargetPath},
            magic::SaveKind,
        };
        let mut recipients = std::collections::BTreeSet::new();
        let mut outcomes = Vec::new();
        let caster_spirit = Some(self.spirit_shaman_target_eligibility(d, "self", None)?);
        for (target, actor) in &d.class_play.scene.actors {
            if actor.dead
                || actor.body == TargetBody::Object
                || crate::targeting::distance(origin, actor) > 30
                || !matches!(actor.path, TargetPath::Clear | TargetPath::Obscured)
                || crate::monk_actions::actor_plane(&d.class_play, "self")
                    != crate::monk_actions::actor_plane(&d.class_play, target)
            {
                continue;
            }
            let evidence = req
                .additional
                .get(target)
                .map(|(kind, source)| (*kind, source.as_str()));
            if !self.spirit_shaman_target_eligibility(d, target, evidence)? {
                continue;
            }
            recipients.insert(target.clone());
            let die = req
                .will_dice
                .get(target)
                .copied()
                .filter(|die| (1..=20).contains(die))
                .ok_or_else(|| {
                    EngineError::invalid_input(format!(
                        "Supply the actual Will d20 for every affected spirit, including {target}; allies cannot be selectively omitted"
                    ))
                })?;
            let existing_resistance =
                crate::augment_familiar::resistance_delta(d, target, SaveKind::Will)?;
            let ward_resistance =
                self.spirit_blessing_save_delta(d, target, SaveKind::Will, caster_spirit)?;
            let bonus = self.effective_save_bonus(d, target, SaveKind::Will)?
                + ward_resistance.max(existing_resistance)
                - existing_resistance;
            let saved = crate::feature_resolution::saving_throw_succeeds(d, target, die, bonus, dc);
            let damage = if saved && crate::hexblade::mettle_active(d, target) {
                0
            } else if saved {
                rolled / 2
            } else {
                rolled
            };
            let fort = self.effective_save_bonus(d, target, SaveKind::Fortitude)?;
            outcomes.push(ChastiseOutcome {
                target: target.clone(),
                die,
                bonus,
                saved,
                damage,
                fort,
            });
        }
        Ok((recipients, outcomes))
    }
    /// Resolve the shared target category before applying a particular ability's
    /// range, save, action, resource and effect rules. No ability is activated.
    pub fn spirit_shaman_target_eligibility(
        &self,
        d: &CharacterDraft,
        target: &str,
        additional: Option<(SpiritEvidenceKind, &str)>,
    ) -> EngineResult<bool> {
        let actor =
            d.class_play.scene.actors.get(target).ok_or_else(|| {
                EngineError::missing_evidence("Register the potential spirit target")
            })?;
        if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
            return Err(EngineError::rule_failure("A dead body or ordinary object is not an active spirit creature; register any surviving separate spirit as its own actor"));
        }
        if let Some((_, source)) = additional {
            if source.trim().is_empty() || source.len() > 1000 {
                return Err(EngineError::invalid_input("Additional spirit-category evidence requires a bounded source for this actual creature; physical presence on the Astral Plane is insufficient"));
            }
        }
        let subtypes = d.class_play.scene.actor_subtypes.get(target);
        let has_subtype = |name: &str| {
            subtypes.is_some_and(|types| types.iter().any(|kind| kind.eq_ignore_ascii_case(name)))
        };
        let undead = actor.body == pcgen_core::class_play::TargetBody::Undead
            || actor.creature_type.eq_ignore_ascii_case("undead");
        let magical_type = self.magical_creature_type(d, target)?;
        Ok(["fey", "elemental"]
            .iter()
            .any(|kind| magical_type.eq_ignore_ascii_case(kind))
            || undead && crate::spirit_form::incorporeal(&d.class_play, target)
            || has_subtype("spirit")
            || additional.is_some()
            || d.class_play
                .spirit
                .spirit_category_evidence
                .get(target)
                .is_some_and(|evidence| {
                    !evidence.source.trim().is_empty()
                        && evidence
                            .expires
                            .is_none_or(|until| until > d.class_play.scene.encounter.seconds)
                        && evidence.body == actor.body
                        && evidence
                            .creature_type
                            .eq_ignore_ascii_case(&actor.creature_type)
                }))
    }
}
