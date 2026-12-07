use super::helpers::{spirit_sla_caster_level, ExternalSpiritDispel, SpiritEvidenceKind};
use super::ledger;
use crate::{CharacterDraft, Engine, EngineError, EngineResult};

impl Engine {
    pub(crate) fn external_spirit_dispel_check(
        &self,
        d: &CharacterDraft,
        req: ExternalSpiritDispel<'_>,
    ) -> EngineResult<i64> {
        let path = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| {
                EngineError::missing_evidence("Register the actual protected/detecting creature")
            })?
            .path;
        self.external_spirit_dispel_check_target(d, "self", path, req)
    }
    pub(crate) fn external_spirit_dispel_check_target(
        &self,
        d: &CharacterDraft,
        target_id: &str,
        path: pcgen_core::class_play::TargetPath,
        req: ExternalSpiritDispel<'_>,
    ) -> EngineResult<i64> {
        let ExternalSpiritDispel {
            event,
            attacker,
            caster_level,
            die,
            greater,
            source,
            casting_resolved,
        } = req;
        let duplicate_event = d
            .class_play
            .spirit
            .spirit_detection_dispels
            .contains_key(event.trim())
            || d.class_play
                .spirit
                .spirit_blessing_dispels
                .contains_key(event.trim())
            || d.class_play
                .spirit
                .spirit_warding_dispels
                .contains_key(event.trim());
        if !casting_resolved
            || event.trim().is_empty()
            || event.len() > 200
            || duplicate_event
            || source.trim().is_empty()
            || source.len() > 1000
            || !(1..=20).contains(&die)
            || !(1..=1000).contains(&caster_level)
            || attacker == "self"
        {
            let msg = "Supply a unique external targeted dispel source, another caster, actual CL/d20, correct ordinary/Greater version and successful casting/expenditure evidence; self can dismiss its own effect";
            return Err(if !casting_resolved {
                EngineError::missing_evidence(msg)
            } else if duplicate_event {
                EngineError::rule_failure(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let caster = d.class_play.scene.actors.get(attacker).ok_or_else(|| {
            EngineError::missing_evidence("Register the external dispelling caster")
        })?;
        let target = d.class_play.scene.actors.get(target_id).ok_or_else(|| {
            EngineError::missing_evidence("Register the actual effect center/recipient")
        })?;
        crate::monk_actions::require_same_plane(&d.class_play, attacker, target_id)?;
        if crate::targeting::distance(caster, target) > 100 + 10 * caster_level
            || !matches!(
                path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err(EngineError::rule_failure("Establish the targeted dispel's medium range and line of effect to the actual effect source"));
        }
        Ok(i64::from(die) + i64::from(caster_level.min(if greater { 20 } else { 10 })))
    }
    pub fn dispel_spirit_blessing(
        &self,
        d: &CharacterDraft,
        req: ExternalSpiritDispel<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let ExternalSpiritDispel {
            event,
            attacker,
            caster_level,
            die,
            greater,
            source,
            ..
        } = req;
        let blessing = d
            .class_play
            .spirit
            .spirit_blessing
            .as_ref()
            .filter(|blessing| blessing.ended.is_none())
            .ok_or_else(|| {
                EngineError::rule_failure("No undismissed/undispelled Blessing of the Spirits")
            })?;
        if blessing.suppressed {
            return Err(EngineError::rule_failure("Resolve the suppressing area's dispel interaction first; this path targets an active blessing outside suppression"));
        }
        let total = self.external_spirit_dispel_check(d, req)?;
        let dc = 11 + i64::from(blessing.caster_level);
        let dispelled = total >= dc;
        let mut state = if dispelled {
            self.manage_spirit_blessing(d, "dispel", source, true)?
                .state
        } else {
            d.class_play.clone()
        };
        state.spirit.spirit_blessing_dispels.insert(
            event.trim().into(),
            pcgen_core::spirit_shaman::SpiritBlessingDispel {
                attacker: attacker.into(),
                seconds: state.scene.encounter.seconds,
                caster_level,
                greater,
                die,
                total,
                dc,
                dispelled,
                source: source.trim().into(),
                blessing: blessing.clone(),
            },
        );
        crate::feature_resolution::finish(state,dispelled,vec![format!("Targeted {} dispel vs Blessing of the Spirits: {total} vs DC {dc}, dispelled {dispelled}. Natural 1/20 have no automatic result. Success records the actual blessing ending; failure preserves protection and history. No defender action or external casting cost is replayed; a new blessing still requires a new ten-minute rite.",if greater {"Greater"} else {"ordinary"})])
    }
    pub fn record_spirit_ward_ac_baseline(
        &self,
        d: &CharacterDraft,
        included: u32,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if included > 1000 || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply the existing deflection component (0–1000) and current source evidence",
            ));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let mut state = d.class_play.clone();
        state.spirit.spirit_ward_ac_baseline =
            Some(pcgen_core::spirit_shaman::SpiritWardAcBaseline {
                included,
                totals: [snapshot.armor_class, snapshot.touch_ac],
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec!["Spirit blessing deflection component bound to derived normal/touch AC. Registration grants no protection by itself; changed totals/components require fresh evidence.".into()])
    }
    pub(crate) fn spirit_blessing_ac_delta(
        &self,
        d: &CharacterDraft,
        attacker: &str,
        totals: [i32; 2],
    ) -> EngineResult<i32> {
        let blessing = d
            .class_play
            .spirit
            .spirit_blessing
            .as_ref()
            .is_some_and(|blessing| blessing.ended.is_none() && !blessing.suppressed);
        let circle_exists = d.class_play.spirit.spirit_wardings.iter().any(|ward| {
            ward.ended.is_none()
                && !ward.suppressed
                && ward.expires > d.class_play.scene.encounter.seconds
        });
        if !blessing && !circle_exists {
            return Ok(0);
        }
        if !self.spirit_shaman_target_eligibility(d, attacker, None)? {
            return Ok(0);
        }
        if !blessing && !crate::spirit_warding::covers(d, "self")? {
            return Ok(0);
        }
        let baseline = d
            .class_play
            .spirit
            .spirit_ward_ac_baseline
            .as_ref()
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "Record the deflection bonus already included in the blessed shaman's AC",
                )
            })?;
        if baseline.source.trim().is_empty() || baseline.totals != totals {
            return Err(EngineError::missing_evidence("Spirit blessing AC baseline is stale; record current derived normal/touch AC deflection components"));
        }
        Ok(2u32.saturating_sub(baseline.included) as i32)
    }
    pub fn record_spirit_category(
        &self,
        d: &CharacterDraft,
        target: &str,
        kind: Option<SpiritEvidenceKind>,
        expires: Option<u64>,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if source.trim().is_empty()
            || source.len() > 1000
            || expires.is_some_and(|until| until <= d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::invalid_input("Supply current spirit-category source evidence and a future expiry for a temporary category"));
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the actual creature"))?;
        if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
            return Err(EngineError::rule_failure(
                "Record a current creature category, not a corpse/object",
            ));
        }
        let mut state = d.class_play.clone();
        if let Some(kind) = kind {
            if matches!(
                kind,
                SpiritEvidenceKind::AstralFormOrBody | SpiritEvidenceKind::SpellCreatedSpirit
            ) && expires.is_none()
            {
                return Err(EngineError::invalid_input("Temporary astral/spell-created spirit evidence needs its actual expiration; it cannot grant an indefinite category"));
            }
            state.spirit.spirit_category_evidence.insert(
                target.into(),
                pcgen_core::spirit_shaman::SpiritCategoryEvidence {
                    kind,
                    source: source.trim().into(),
                    expires,
                    creature_type: actor.creature_type.clone(),
                    body: actor.body,
                },
            );
        } else {
            state.spirit.spirit_category_evidence.remove(target);
        }
        crate::feature_resolution::finish(state,true,vec!["Actual additional spirit-category evidence updated. Expiry or a changed creature/body profile invalidates it. No creature type, astral travel, spell effect or action is granted.".into()])
    }
    pub fn record_spirit_ward_save_baseline(
        &self,
        d: &CharacterDraft,
        included: [u32; 3],
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if included.iter().any(|component| *component > 1000)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input("Supply included Fortitude/Reflex/Will resistance components, each 0–1000, and their current source"));
        }
        let saves = d.class_play.scene.defenses.get("self").ok_or_else(|| {
            EngineError::missing_evidence("Register actual self save totals first")
        })?;
        let mut state = d.class_play.clone();
        state.spirit.spirit_ward_save_baseline =
            Some(pcgen_core::spirit_shaman::SpiritWardSaveBaseline {
                included,
                totals: [saves.fortitude, saves.reflex, saves.will],
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec!["Spirit-ward save resistance baseline bound to current registered self totals. No bonus is granted by registration alone; typed changes require fresh evidence.".into()])
    }
    pub(crate) fn spirit_blessing_save_delta(
        &self,
        d: &CharacterDraft,
        target: &str,
        kind: pcgen_core::magic::SaveKind,
        caster_spirit: Option<bool>,
    ) -> EngineResult<i32> {
        use pcgen_core::magic::SaveKind;
        if kind == SaveKind::None || caster_spirit == Some(false) {
            return Ok(0);
        }
        if !(target == "self"
            && d.class_play
                .spirit
                .spirit_blessing
                .as_ref()
                .is_some_and(|blessing| blessing.ended.is_none() && !blessing.suppressed))
            && !crate::spirit_warding::covers(d, target)?
        {
            return Ok(0);
        }
        if !caster_spirit.ok_or_else(|| {
            EngineError::missing_evidence(
                "Blessing of the Spirits requires the original casting's native spirit-source classification; legacy unknown source facts cannot silently decide protection",
            )
        })? {
            return Ok(0);
        }
        let baseline = if target == "self" {
            d.class_play.spirit.spirit_ward_save_baseline.as_ref()
        } else {
            d.class_play.spirit.spirit_circle_save_baselines.get(target)
        }
        .ok_or_else(|| {
            EngineError::missing_evidence(
                "Record resistance components already included in this protected recipient's saves",
            )
        })?;
        let saves =
            d.class_play.scene.defenses.get(target).ok_or_else(|| {
                EngineError::missing_evidence("Recipient save totals unavailable")
            })?;
        if baseline.source.trim().is_empty()
            || baseline.totals != [saves.fortitude, saves.reflex, saves.will]
        {
            return Err(EngineError::missing_evidence("Spirit-ward save baseline is stale after registered totals changed; supply current resistance components"));
        }
        let index = match kind {
            SaveKind::Fortitude => 0,
            SaveKind::Reflex => 1,
            SaveKind::Will => 2,
            SaveKind::None => return Ok(0),
        };
        Ok(2u32.saturating_sub(baseline.included[index]) as i32)
    }
    pub fn begin_spirit_blessing(
        &self,
        d: &CharacterDraft,
        source: &str,
        defensive_die: Option<u32>,
        threats_resolved: bool,
        suppressed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::rogue_strike::require_synaptic_access(d, "self")?;
        crate::combat::require_confusion_spell_allowed(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if crate::concentration::grappled(&d.class_play) {
            return Err(EngineError::rule_failure("A ten-minute blessing rite cannot be activated as an ordinary grapple spell-like action; resolve the grapple first"));
        }
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if d.level_in_class("Spirit Shaman") < 4
            || suppressed
            || d.class_play.scene.encounter.rage.is_some()
            || source_invalid
            || d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.dead || actor.unconscious)
            || d.class_play
                .spirit
                .spirit_blessing_rites
                .iter()
                .any(|rite| rite.ended.is_none() && !rite.completed)
            || d.class_play
                .spirit
                .spirit_blessing
                .as_ref()
                .is_some_and(|blessing| blessing.ended.is_none())
        {
            let msg = "Require capable Spirit Shaman 4, an unsuppressed SLA, source evidence and no ongoing rite or existing blessing; the rite cannot stack another copy";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::missing_evidence(
                "Resolve initial spell-like activation threats or supply defensive Concentration",
            ));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let mut passed = if let Some(die) = defensive_die {
            self.actual_concentration_total(
                d,
                &mut state,
                &mut ledger,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("spirit-blessing-defensive:{}", d.class_play.revision),
                    source,
                    combat_casting: true,
                },
                &mut facts,
            )? >= 16
        } else {
            true
        };
        let caster_level = u32::try_from(spirit_sla_caster_level(d)?)
            .map_err(|_| EngineError::rule_failure("Invalid blessing caster level"))?;
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        passed &= self.resolve_grappled_casting_check(d, &mut state, &mut ledger, 1, &mut facts)?;
        if passed {
            let now = state.scene.encounter.seconds;
            state.spirit.spirit_blessing_rites.push(
                pcgen_core::spirit_shaman::SpiritBlessingRite {
                    started: now,
                    ready_at: now
                        .checked_add(600)
                        .ok_or_else(|| EngineError::overflow("Blessing rite time overflow"))?,
                    caster_level,
                    source: source.trim().into(),
                    ended: None,
                    completed: false,
                    injuries: Vec::new(),
                },
            );
            facts.push("Blessing of the Spirits rite started; the initial full-round action is spent. Advance ten actual uninterrupted minutes separately; no protection is granted before completion.".into());
        } else {
            facts.push("Blessing rite activation failed Concentration; initial action spent, no rite or protection created.".into());
        }
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn complete_spirit_blessing(
        &self,
        d: &CharacterDraft,
        uninterrupted: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let staged = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        if ledger::is_spirit_blessing_active(&staged, &pcgen_core::mechanisms::ActorId::new("self"))
        {
            return Err(EngineError::rule_failure(
                "An active Blessing of the Spirits is already recorded in EncounterLedger",
            ));
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let rite = d
            .class_play
            .spirit
            .spirit_blessing_rites
            .last()
            .filter(|rite| rite.ended.is_none() && !rite.completed)
            .ok_or_else(|| EngineError::rule_failure("Begin the blessing rite first"))?;
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if d.level_in_class("Spirit Shaman") < 4
            || !uninterrupted
            || source_invalid
            || d.class_play.scene.encounter.seconds < rite.ready_at
            || rite
                .injuries
                .iter()
                .any(|injury| injury.passed != Some(true))
            || d.class_play.scene.encounter.rage.is_some()
            || d.class_play
                .scene
                .actors
                .get("self")
                .is_none_or(|actor| actor.dead || actor.unconscious)
        {
            let msg = "Complete ten actual uninterrupted minutes with a capable shaman, resolved injury checks and source evidence";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let rite = state
            .spirit
            .spirit_blessing_rites
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Rite disappeared"))?;
        rite.completed = true;
        rite.source
            .push_str(&format!("; completion: {}", source.trim()));
        let new_blessing = pcgen_core::spirit_shaman::SpiritBlessing {
            created: now,
            caster_level: rite.caster_level,
            source: rite.source.clone(),
            ended: None,
            suppressed: false,
            status_history: Some(vec![pcgen_core::spirit_shaman::SpiritBlessingStatus {
                seconds: now,
                active: true,
                source: rite.source.clone(),
            }]),
        };
        if let Some(previous) = state.spirit.spirit_blessing.replace(new_blessing) {
            state.spirit.past_spirit_blessings.push(previous);
        }
        let play = crate::feature_resolution::finish(state,true,vec!["Blessing of the Spirits self rite completed and source/CL recorded. The blessing has no timed expiry; dismissal/dispel and source-specific protection consumers are separate. No other creature, spell slot or daily use is affected.".into()])?;
        ledger::finalize_spirit_play(self, d, staged, play)
    }
    pub fn resolve_spirit_blessing_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let rite = d
            .class_play
            .spirit
            .spirit_blessing_rites
            .last()
            .filter(|rite| rite.ended.is_none() && !rite.completed)
            .ok_or_else(|| EngineError::rule_failure("No ongoing blessing rite"))?;
        let injury = rite
            .injuries
            .get(index)
            .filter(|injury| injury.passed.is_none())
            .ok_or_else(|| EngineError::invalid_input("Choose an unresolved actual rite injury"))?;
        if injury.seconds != d.class_play.scene.encounter.seconds {
            return Err(EngineError::rule_failure("Resolve the injury at its actual event time; historical Concentration modifiers require ordered replay"));
        }
        let mut state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            &mut ledger,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("blessing-rite-injury:{}:{index}", d.class_play.revision),
                source: &rite.source,
                combat_casting: false,
            },
            &mut facts,
        )?;
        let dc = (if injury.continuous {
            injury.damage / 2
        } else {
            injury.damage
        })
        .checked_add(11)
        .ok_or_else(|| EngineError::overflow("Blessing injury DC overflow"))?;
        let passed = total >= dc;
        let rite = state
            .spirit
            .spirit_blessing_rites
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Rite disappeared"))?;
        let injury = rite
            .injuries
            .get_mut(index)
            .ok_or_else(|| EngineError::rule_failure("Injury disappeared"))?;
        injury.die = Some(die);
        injury.total = Some(total);
        injury.passed = Some(passed);
        if !passed {
            rite.ended = Some((
                state.scene.encounter.seconds,
                "Failed native injury Concentration".into(),
            ));
        }
        facts.push(format!("Blessing rite injury: Concentration {total} vs DC {dc}, continued {passed}; level-one effect included, no Combat Casting injury bonus or repeated damage."));
        crate::feature_resolution::finish_ledger(state, ledger, passed, facts)
    }
    pub fn interrupt_spirit_blessing(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply the actual rite interruption source",
            ));
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let rite = state
            .spirit
            .spirit_blessing_rites
            .last_mut()
            .filter(|rite| rite.ended.is_none() && !rite.completed)
            .ok_or_else(|| EngineError::rule_failure("No ongoing blessing rite"))?;
        rite.ended = Some((now, source.trim().into()));
        crate::feature_resolution::finish(state,true,vec!["Blessing rite interrupted; no protection acquired. A new rite requires a new ten-minute interval.".into()])
    }
    pub fn manage_spirit_blessing(
        &self,
        d: &CharacterDraft,
        operation: &str,
        source: &str,
        actual_event: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let staged = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let self_actor = pcgen_core::mechanisms::ActorId::new("self");
        let clock_key = pcgen_core::encounter_ledger::ClockInstanceKey::new(
            self_actor.clone(),
            ledger::SPIRIT_BLESSING_CLOCK_ID,
        );
        if let Some(clock) = staged.sustained_clocks.get(&clock_key) {
            if !clock.active {
                return Err(EngineError::rule_failure(
                    "No active Blessing of the Spirits in EncounterLedger",
                ));
            }
            if matches!(operation, "suppress" | "restore")
                && ledger::is_spirit_blessing_suppressed(&staged, &self_actor)
                    == (operation == "suppress")
            {
                return Err(EngineError::rule_failure(
                    "This suppression state is already recorded in EncounterLedger",
                ));
            }
        }
        if !actual_event || source.trim().is_empty() || source.len() > 1000 {
            let msg =
                "Confirm an actual dismissal, dispel or suppression event with source evidence";
            return Err(if !actual_event {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        if !["dismiss", "dispel", "suppress", "restore"].contains(&operation) {
            return Err(EngineError::invalid_input(
                "Choose dismiss, dispel, suppress or restore suppression",
            ));
        }
        let mut state = d.class_play.clone();
        if state
            .spirit
            .spirit_blessing
            .as_ref()
            .is_none_or(|blessing| blessing.ended.is_some())
        {
            return Err(EngineError::rule_failure("No existing undismissed/undispelled blessing; suppression restoration cannot recreate it"));
        }
        if matches!(operation, "suppress" | "restore")
            && state
                .spirit
                .spirit_blessing
                .as_ref()
                .is_some_and(|blessing| blessing.suppressed == (operation == "suppress"))
        {
            return Err(EngineError::rule_failure("This suppression state is already recorded; duplicate events cannot rewrite its onset"));
        }
        if operation == "dismiss" {
            crate::monk_actions::require_action_available(d)?;
            crate::combat::require_attention(d)?;
            crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        }
        let now = state.scene.encounter.seconds;
        let blessing = state
            .spirit
            .spirit_blessing
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Blessing disappeared"))?;
        if operation == "dismiss" || operation == "dispel" {
            blessing.ended = Some((now, format!("{operation}: {}", source.trim())));
        } else {
            blessing.suppressed = operation == "suppress";
            blessing
                .source
                .push_str(&format!("; {operation}: {}", source.trim()));
        }
        if let Some(history) = blessing.status_history.as_mut() {
            history.push(pcgen_core::spirit_shaman::SpiritBlessingStatus {
                seconds: now,
                active: operation == "restore",
                source: format!("{operation}: {}", source.trim()),
            });
        }
        let play = crate::feature_resolution::finish(state,true,vec![format!("Blessing status event {operation} recorded. Only actual dismissal spends a defender standard action; external dispel/suppression does not grant or replay any caster action.")])?;
        ledger::finalize_spirit_play(self, d, staged, play)
    }
}
