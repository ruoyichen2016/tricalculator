//! PHB II p.14: one Touch of Vitality may combine healing and condition cures.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{TargetBody, TargetPath},
    combat::SpellCondition,
};

pub(crate) fn end_commune(state: &mut pcgen_core::class_play::ClassPlay, reason: &str) {
    if let Some(session) = state
        .draconic
        .dragon_commune
        .as_mut()
        .filter(|session| !session.ended)
    {
        session.ended = true;
        session.end_reason = Some(reason.into());
    }
}
pub(crate) fn refresh_commune(state: &mut pcgen_core::class_play::ClassPlay) {
    let Some(session) = state
        .draconic
        .dragon_commune
        .as_ref()
        .filter(|session| !session.ended)
    else {
        return;
    };
    let reason = if state.scene.encounter.seconds >= session.expires {
        Some("Commune duration expired")
    } else if session.casting_maintained_until < session.ready_at
        && state.scene.encounter.seconds > session.casting_maintained_until
    {
        Some("Continuous casting round was not maintained")
    } else if state
        .scene
        .actors
        .get("self")
        .is_none_or(|actor| actor.dead || actor.unconscious)
        || ["dazed", "stunned", "paralyzed", "nauseated", "fascinated"]
            .iter()
            .any(|name| crate::combat::condition(state, "self", name))
    {
        Some("Caster incapacitated or unable to maintain the commune")
    } else {
        None
    };
    if let Some(reason) = reason {
        end_commune(state, reason);
    }
}

fn spell_condition_matches(condition: &SpellCondition, name: &str) -> bool {
    matches!(
        (condition, name),
        (SpellCondition::Nauseated, "nauseated")
            | (SpellCondition::Blinded, "blinded")
            | (SpellCondition::Fatigued, "fatigued")
            | (SpellCondition::Sickened, "sickened")
    )
}
pub(crate) fn flight_from_features(
    d: &CharacterDraft,
    features: &[crate::class_features::ResolvedClassFeature],
) -> Result<pcgen_core::movement::DraconicFlight, String> {
    use pcgen_core::movement::{DraconicFlight, LoadCategory};
    let wings = features
        .iter()
        .find(|feature| feature.class_id == "Dragon Shaman" && feature.name == "Draconic Wings")
        .ok_or("Acquire Draconic Wings first")?;
    let load = d
        .class_play
        .combat
        .land_movement
        .as_ref()
        .ok_or("Record carried load before deriving winged flight")?
        .load;
    let blocked = matches!(load, LoadCategory::Heavy | LoadCategory::Overloaded);
    let speed = if blocked {
        0
    } else {
        u32::try_from(
            *wings
                .values
                .get(if load == LoadCategory::Medium {
                    "medium_load_speed_feet"
                } else {
                    "speed_feet"
                })
                .ok_or("Draconic wing speed unavailable")?,
        )
        .map_err(|_| "Invalid draconic wing speed")?
    };
    Ok(DraconicFlight {
        speed_feet: speed,
        good_maneuverability: true,
        heavy_load_prevents_flight: blocked,
    })
}
impl Engine {
    pub fn check_dragon_commune_distraction(
        &self,
        d: &CharacterDraft,
        kind: pcgen_core::class_play::DragonCommuneDistractionKind,
        source: &str,
        die: u32,
    ) -> Result<PlayResult, String> {
        use pcgen_core::class_play::{
            DragonCommuneDistraction, DragonCommuneDistractionKind as Kind,
        };
        if !(1..=20).contains(&die) || source.trim().is_empty() || source.len() > 1000 {
            return Err("Supply a Concentration d20 and a unique distraction event source".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let session = d
            .class_play
            .draconic
            .dragon_commune
            .as_ref()
            .filter(|session| {
                !session.ended && now < session.ready_at && now <= session.casting_maintained_until
            })
            .ok_or("A distraction check requires active continuous commune casting")?;
        if matches!(&kind, Kind::Grappling) {
            if !crate::concentration::grappled(&d.class_play) {
                return Err(
                    "A grapple interruption requires an actual current grapple or pin".into(),
                );
            }
            let mut state = d.class_play.clone();
            end_commune(&mut state,"Grappling interrupted the ten-minute casting; a long spell cannot be cast in a grapple");
            return crate::feature_resolution::finish(state,false,vec!["The ten-minute commune casting ended through actual grappling. No Concentration roll can permit this longer casting; no Repose use or physical-check susceptibility is triggered by an unnecessary roll. Prior resources remain spent.".into()]);
        }
        if matches!(&kind, Kind::Entangled)
            && !crate::combat::condition(&d.class_play, "self", "entangled")
        {
            return Err(
                "An entanglement casting check requires the actual current native condition".into(),
            );
        }
        if session
            .distractions
            .iter()
            .any(|event| event.source == source.trim())
        {
            return Err("This distraction event already has a resolved check".into());
        }
        let difficulty=match &kind {
            Kind::VigorousMotion|Kind::WindDebris|Kind::Entangled=>15,
            Kind::ViolentMotion=>20,
            Kind::WindRain=>10,
            Kind::Grappling=>return Err("Grappling interrupts this long casting instead of permitting a Concentration check".into()),
            Kind::DistractingSpell {save_dc}=>{
                if *save_dc==0 || *save_dc>1000000 {return Err("Supply the distracting spell's bounded actual or hypothetical save DC".into());}
                i64::from(*save_dc)+5
            },
        };
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            die,
            &format!("dragon-commune-distraction:{}", d.class_play.revision),
            source,
            false,
            &mut facts,
        )?;
        let passed = total >= difficulty;
        state
            .draconic
            .dragon_commune
            .as_mut()
            .ok_or("Commune unavailable")?
            .distractions
            .push(DragonCommuneDistraction {
                kind,
                source: source.trim().into(),
                seconds: now,
                die,
                total,
                difficulty,
                passed,
            });
        if !passed {
            end_commune(
                &mut state,
                "Noninjury casting distraction Concentration check failed",
            );
        }
        facts.push(format!("Commune distraction {}: Concentration {total} vs DC {difficulty}; maintained {passed}. No extra action is spent.",source.trim()));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn maintain_dragon_commune_casting(
        &self,
        d: &CharacterDraft,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let mut session = d
            .class_play
            .draconic
            .dragon_commune
            .clone()
            .filter(|session| !session.ended)
            .ok_or("Begin an active commune first")?;
        if crate::concentration::grappled(&d.class_play) {
            let mut state = d.class_play.clone();
            end_commune(&mut state, "Grappling interrupted the ten-minute casting");
            return crate::feature_resolution::finish(state,false,vec!["The actual grapple/pin interrupts this long casting. No continuation action or ineligible Concentration check is performed.".into()]);
        }
        let now = d.class_play.scene.encounter.seconds;
        if session.casting_maintained_until >= session.ready_at
            || now != session.casting_maintained_until
        {
            return Err("Maintain casting at the next six-second boundary before completing the ten-minute interval".into());
        }
        if session
            .injuries
            .iter()
            .any(|injury| injury.passed != Some(true))
        {
            return Err("Resolve pending casting injury checks before continuing".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead
            || actor.unconscious
            || ["dazed", "stunned", "paralyzed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("The shaman cannot continue casting".into());
        }
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state)?;
        // The shared action helper ends other casting. This is the same cast,
        // so restore the validated session after charging its continuation.
        session.casting_maintained_until = now
            .checked_add(6)
            .ok_or("Casting time overflow")?
            .min(session.ready_at);
        let until = session.casting_maintained_until;
        state.draconic.dragon_commune = Some(session);
        crate::feature_resolution::finish(state,true,vec![format!("One full-round casting continuation recorded through time {until}; advance time and actual turns normally. No additional weekly use or cooldown is charged.")])
    }
    pub fn resolve_dragon_commune_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> Result<PlayResult, String> {
        if !(1..=20).contains(&die) {
            return Err("Supply a Concentration d20".into());
        }
        let session = d
            .class_play
            .draconic
            .dragon_commune
            .as_ref()
            .filter(|session| {
                !session.ended && d.class_play.scene.encounter.seconds < session.expires
            })
            .ok_or("No active dragon commune")?;
        let injury = session
            .injuries
            .get(index)
            .filter(|injury| injury.passed.is_none())
            .ok_or("Choose an unresolved commune injury")?;
        let dc = 15i64
            .checked_add(if injury.continuous {
                injury.damage / 2
            } else {
                injury.damage
            })
            .ok_or("Commune Concentration DC overflow")?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            die,
            &format!("dragon-commune-injury:{}:{index}", d.class_play.revision),
            "Actual dragon commune casting injury",
            false,
            &mut facts,
        )?;
        let passed = total >= dc;
        let injury = state
            .draconic
            .dragon_commune
            .as_mut()
            .and_then(|session| session.injuries.get_mut(index))
            .ok_or("Commune injury unavailable")?;
        injury.die = Some(die);
        injury.total = Some(total);
        injury.passed = Some(passed);
        if !passed {
            end_commune(
                &mut state,
                "Injury Concentration check failed while casting",
            );
        }
        facts.push(format!("Dragon commune injury: Concentration {total} vs DC {dc}; maintained {passed}. No extra action or use is spent by this check."));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn end_dragon_commune(
        &self,
        d: &CharacterDraft,
        reason: &str,
    ) -> Result<PlayResult, String> {
        if reason.trim().is_empty() || reason.len() > 1000 {
            return Err("Record a bounded commune interruption or ending reason".into());
        }
        if d.class_play
            .draconic
            .dragon_commune
            .as_ref()
            .is_none_or(|session| session.ended)
        {
            return Err("No active commune to end".into());
        }
        let mut state = d.class_play.clone();
        end_commune(&mut state, reason.trim());
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Dragon commune ended: {}. Recorded answers and the seven-day cooldown remain.",
                reason.trim()
            )],
        )
    }
    pub fn begin_dragon_commune(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        crate::dragon_aura::require_power(self.pack(), d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        let features = self.class_feature_values(d)?;
        let feature = features
            .iter()
            .find(|feature| {
                feature.class_id == "Dragon Shaman" && feature.name == "Commune with Dragon Spirit"
            })
            .ok_or("Acquire Commune with Dragon Spirit first")?;
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("A capable conscious shaman is required".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let key = "Dragon Shaman: Commune with Dragon Spirit";
        if d.class_play
            .scene
            .encounter
            .cooldowns
            .get(key)
            .is_some_and(|until| *until > now)
        {
            return Err("Seven-day commune recovery has not elapsed".into());
        }
        let questions = u32::try_from(
            *feature
                .values
                .get("questions")
                .ok_or("Commune question count unavailable")?,
        )
        .map_err(|_| "Invalid question count")?;
        let days = u64::try_from(
            *feature
                .values
                .get("recovery_days")
                .ok_or("Commune recovery unavailable")?,
        )
        .map_err(|_| "Invalid recovery")?;
        let hd = d
            .class_play
            .scene
            .encounter
            .combat
            .get("self")
            .ok_or("Record caster Hit Dice")?
            .hit_dice;
        let ready = now.checked_add(600).ok_or("Commune time overflow")?;
        let expires = ready
            .checked_add(u64::from(hd) * 6)
            .ok_or("Commune duration overflow")?;
        let recovery = days
            .checked_mul(86400)
            .and_then(|seconds| now.checked_add(seconds))
            .ok_or("Commune recovery overflow")?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_full_round_action(&mut state)?;
        state.scene.encounter.cooldowns.insert(key.into(), recovery);
        state.draconic.dragon_commune = Some(pcgen_core::class_play::DragonCommune {
            distractions: vec![],
            casting_maintained_until: now + 6,
            injuries: vec![],
            end_reason: None,
            ready_at: ready,
            expires,
            question_limit: questions,
            ended: false,
            answers: vec![],
        });
        crate::feature_resolution::finish(state,true,vec![format!("Commune begun: maintain uninterrupted casting for 600 seconds, then ask up to {questions} questions before time {expires}. Recovery ends at {recovery}; no material, focus or XP cost. Continue with a full-round casting action at each six-second boundary; other distractions still require source-specific adjudication.")])
    }
    pub fn answer_dragon_commune(
        &self,
        d: &CharacterDraft,
        question: &str,
        answer: &str,
        source: &str,
        uninterrupted: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let session = d
            .class_play
            .draconic
            .dragon_commune
            .as_ref()
            .ok_or("Begin a dragon commune first")?;
        let now = d.class_play.scene.encounter.seconds;
        if session.casting_maintained_until < session.ready_at {
            return Err(
                "Complete every full-round casting continuation before receiving answers".into(),
            );
        }
        if session
            .injuries
            .iter()
            .any(|injury| injury.passed != Some(true))
        {
            return Err(
                "Resolve all casting injury Concentration checks before receiving commune answers"
                    .into(),
            );
        }
        if session.ended
            || now < session.ready_at
            || now >= session.expires
            || session.answers.len() >= session.question_limit as usize
        {
            return Err(
                "Commune is not ready, expired, ended or has no questions remaining".into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if !uninterrupted || actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("Confirm uninterrupted casting and questioning by a capable shaman".into());
        }
        if question.trim().is_empty()
            || question.len() > 2000
            || answer.trim().is_empty()
            || answer.split_whitespace().count() > 5
            || answer.len() > 300
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Supply a bounded yes/no question, an adjudicated answer of at most five words and its source".into());
        }
        let mut state = d.class_play.clone();
        let session = state
            .draconic
            .dragon_commune
            .as_mut()
            .ok_or("Commune unavailable")?;
        session
            .answers
            .push(pcgen_core::class_play::DragonCommuneAnswer {
                question: question.trim().into(),
                answer: answer.trim().into(),
                source: source.trim().into(),
            });
        if session.answers.len() == session.question_limit as usize {
            session.ended = true;
            session.end_reason = Some("Question limit reached".into());
        }
        crate::feature_resolution::finish(state,true,vec!["Dragon commune answer recorded from the supplied adjudication; the engine does not invent the dragon spirit's knowledge or answers.".into()])
    }
    /// PHB II p.14; this queries the acquired wings, not other flight sources.
    pub fn dragon_shaman_flight(
        &self,
        d: &CharacterDraft,
    ) -> Result<pcgen_core::movement::DraconicFlight, String> {
        crate::dragon_aura::require_power(self.pack(), d)?;
        let features = self.class_feature_values(d)?;
        flight_from_features(d, &features)
    }
    pub fn touch_dragon_vitality(
        &self,
        d: &CharacterDraft,
        target: &str,
        healing: u32,
        conditions: &[String],
    ) -> Result<PlayResult, String> {
        self.touch_dragon_vitality_with_ability_recovery(
            d,
            target,
            healing,
            conditions,
            &std::collections::BTreeMap::new(),
        )
    }
    pub fn touch_dragon_vitality_with_ability_recovery(
        &self,
        d: &CharacterDraft,
        target: &str,
        healing: u32,
        conditions: &[String],
        ability_recovery: &std::collections::BTreeMap<String, u32>,
    ) -> Result<PlayResult, String> {
        self.touch_dragon_vitality_cures(d, target, healing, conditions, ability_recovery, 0)
    }
    pub fn touch_dragon_vitality_cures(
        &self,
        d: &CharacterDraft,
        target: &str,
        healing: u32,
        conditions: &[String],
        ability_recovery: &std::collections::BTreeMap<String, u32>,
        negative_levels: u32,
    ) -> Result<PlayResult, String> {
        self.touch_dragon_vitality_selected(
            d,
            target,
            healing,
            conditions,
            ability_recovery,
            negative_levels,
            None,
        )
    }
    /// Selected indices refer to the current revision's energy-drain and timed
    /// level vectors respectively; both lists must be unique and target-local.
    pub fn touch_dragon_vitality_selected(
        &self,
        d: &CharacterDraft,
        target: &str,
        healing: u32,
        conditions: &[String],
        ability_recovery: &std::collections::BTreeMap<String, u32>,
        negative_levels: u32,
        selection: Option<(&[usize], &[usize])>,
    ) -> Result<PlayResult, String> {
        crate::dragon_aura::require_power(self.pack(), d)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        if let Some((drain, timed)) = selection {
            if drain.len().checked_add(timed.len()) != Some(negative_levels as usize) {
                return Err(
                    "Selected negative-level records must match the requested count".into(),
                );
            }
            let mut unique = std::collections::BTreeSet::new();
            for index in drain {
                if !unique.insert(*index)
                    || !d
                        .class_play
                        .divine
                        .necromancy
                        .negative_levels
                        .get(*index)
                        .is_some_and(|level| level.target == target)
                {
                    return Err(
                        "Select unique current energy-drain records belonging to the recipient"
                            .into(),
                    );
                }
            }
            unique.clear();
            for index in timed {
                if !unique.insert(*index)
                    || !d
                        .class_play
                        .divine
                        .necromancy
                        .timed_negative_levels
                        .get(*index)
                        .is_some_and(|level| {
                            level.target == target
                                && level.expires > d.class_play.scene.encounter.seconds
                        })
                {
                    return Err("Select unique unexpired timed negative-level records belonging to the recipient".into());
                }
            }
        }
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        let features = self.class_feature_values(d)?;
        let feature = features
            .iter()
            .find(|feature| {
                feature.class_id == "Dragon Shaman" && feature.name == "Touch of Vitality"
            })
            .ok_or("Acquire Touch of Vitality first")?;
        let cures = features.iter().find(|feature| {
            feature.class_id == "Dragon Shaman"
                && feature.name == "Touch of Vitality (Remove Conditions)"
        });
        if (!conditions.is_empty() || !ability_recovery.is_empty() || negative_levels > 0)
            && cures.is_none()
        {
            return Err(
                "Condition, ability damage and negative-level removal require Dragon Shaman 11"
                    .into(),
            );
        }
        if conditions.len() > 10
            || ability_recovery.len() > 6
            || healing > 1000000
            || healing == 0
                && conditions.is_empty()
                && ability_recovery.is_empty()
                && negative_levels == 0
        {
            return Err("Choose positive healing and/or bounded cures".into());
        }
        let caster = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let recipient = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register recipient")?;
        if caster.dead
            || caster.unconscious
            || crate::bard::fascinated(d, "self")
            || recipient.dead
            || !matches!(
                recipient.body,
                TargetBody::Living | TargetBody::LivingConstruct
            )
            || target != "self"
                && (!recipient.willing()
                    || crate::targeting::distance(caster, recipient) > caster.touch_reach_feet
                    || !matches!(recipient.path, TargetPath::Clear | TargetPath::Obscured))
        {
            return Err(
                "Require a capable shaman and a supported living willing touch recipient".into(),
            );
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        let living_construct = recipient.body == TargetBody::LivingConstruct;
        let mut selected = std::collections::BTreeSet::new();
        let mut cost = healing;
        for name in conditions {
            if !matches!(
                name.as_str(),
                "dazed"
                    | "fatigued"
                    | "sickened"
                    | "exhausted"
                    | "nauseated"
                    | "stunned"
                    | "blinded"
                    | "deafened"
                    | "poisoned"
                    | "diseased"
            ) || !selected.insert(name.as_str())
            {
                return Err("Select each supported named condition once; negative levels require their separate cure logic".into());
            }
            let present = crate::combat::condition(&d.class_play, target, name)
                || name == "blinded" && crate::combat::condition(&d.class_play, target, "blind")
                || name == "diseased"
                    && d.class_play
                        .divine
                        .necromancy
                        .diseases
                        .iter()
                        .any(|case| case.target == target)
                || name == "poisoned"
                    && d.class_play
                        .combat
                        .tactics
                        .poison_exposures
                        .iter()
                        .enumerate()
                        .any(|(index, exposure)| {
                            exposure.target == target
                                && (!d
                                    .class_play
                                    .combat
                                    .tactics
                                    .poison_progress
                                    .get(&index)
                                    .is_some_and(|progress| {
                                        progress.initial_resolved && progress.secondary_resolved
                                    })
                                    || crate::poison_use::has_temporary_effect(
                                        &d.class_play,
                                        index,
                                    ))
                        });
            if !present {
                return Err(format!("No current native {name} condition on {target}"));
            }
            let points = cures
                .and_then(|feature| feature.values.get(&format!("{name}_cost")))
                .copied()
                .ok_or("Condition cure cost unavailable")?;
            cost = cost
                .checked_add(u32::try_from(points).map_err(|_| "Invalid cure cost")?)
                .ok_or("Vitality cost overflow")?;
        }
        if !ability_recovery.is_empty() {
            let point_cost = cures
                .and_then(|feature| feature.values.get("ability_damage_point_cost"))
                .copied()
                .ok_or("Ability recovery cost unavailable")?;
            let point_cost = u32::try_from(point_cost)
                .map_err(|_| "Invalid ability recovery cost")?
                .checked_mul(if living_construct { 2 } else { 1 })
                .ok_or("Ability recovery cost overflow")?;
            let actor = d
                .class_play
                .divine
                .necromancy
                .actors
                .get(target)
                .ok_or("Record recipient ability scores")?;
            for (ability, amount) in ability_recovery {
                if !matches!(
                    ability.as_str(),
                    "STR" | "DEX" | "CON" | "INT" | "WIS" | "CHA"
                ) || *amount == 0
                    || *amount > actor.damage.get(ability).copied().unwrap_or(0)
                {
                    return Err("Recovery must select positive existing ability damage; permanent drain cannot be healed".into());
                }
                cost = amount
                    .checked_mul(point_cost)
                    .and_then(|points| cost.checked_add(points))
                    .ok_or("Vitality ability recovery cost overflow")?;
            }
        }
        if negative_levels > 0 {
            let available = crate::necromancy::negative_levels(&d.class_play, target);
            if i64::from(negative_levels) > i64::from(available) {
                return Err("Removal exceeds current negative levels; permanent experience-level loss cannot be restored".into());
            }
            let per_level = cures
                .and_then(|feature| feature.values.get("negative_level_cost"))
                .copied()
                .ok_or("Negative-level cure cost unavailable")?;
            let per_level =
                u32::try_from(per_level).map_err(|_| "Invalid negative-level cure cost")?;
            cost = negative_levels
                .checked_mul(per_level)
                .and_then(|points| cost.checked_add(points))
                .ok_or("Negative-level cure cost overflow")?;
        }
        let key = "Dragon Shaman: Touch of Vitality";
        let total = d
            .class_play
            .scene
            .resources
            .daily
            .get(key)
            .copied()
            .unwrap_or(0)
            .checked_add(cost)
            .filter(|spent| feature.daily_uses.is_some_and(|cap| *spent <= cap))
            .ok_or("Insufficient Touch of Vitality points")?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.scene.resources.daily.insert(key.into(), total);
        crate::dragon_aura::refresh(&mut state);
        let restricted_disease = state.divine.necromancy.diseases.iter().any(|case| {
            case.target == target
                && state
                    .scene
                    .disease_cure_blocks
                    .get(target)
                    .is_some_and(|blocked| {
                        blocked
                            .iter()
                            .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
                    })
        });
        state.scene.encounter.conditions.retain(|condition| {
            condition.target != target
                || condition.name == "diseased" && restricted_disease
                || !selected.contains(condition.name.as_str())
                    && !(condition.name == "blind" && selected.contains("blinded"))
        });
        state.combat.combat_state.effects.retain(|_, effect| {
            effect.target != target
                || !selected
                    .iter()
                    .any(|name| spell_condition_matches(&effect.condition, name))
        });
        if selected.contains("stunned") {
            state.combat.tactics.stunned_until.remove(target);
            crate::monk_actions::end_stunning_fist_stuns(
                &mut state,
                target,
                "Touch of Vitality selected and removed stunned",
            );
        }
        if selected.contains("dazed") {
            state.combat.tactics.dazed_until.remove(target);
            crate::class_actions::end_devoted_dazes(
                &mut state,
                target,
                "Touch of Vitality selected and removed dazed",
            );
        }
        if target == "self" && selected.contains("fatigued") {
            state.scene.encounter.fatigued = false;
        }
        let mut facts=vec![format!("Touch of Vitality: one standard action, {cost} shared daily points spent; selected condition cures {:?}. Existing daily expenditure {total}.",conditions)];
        if selected.contains("deafened") {
            let ended = crate::sensory_ambush::end_conditions(
                &mut state,
                target,
                &["deaf", "deafened"],
                "Touch of Vitality",
            );
            facts.push(format!(
                "Touch of Vitality ended {ended} active source-bound deafening ambush effects."
            ));
        }
        if living_construct {
            facts.push("Living construct: HP healing points have half effect, rounded down; selected actual ability damage recovery costs twice the ordinary points. Condition and negative-level removal costs are unchanged.".into());
        }
        if selected.contains("poisoned") {
            let mut closed = 0;
            for (index, exposure) in state.combat.tactics.poison_exposures.iter().enumerate() {
                if exposure.target != target {
                    continue;
                }
                let progress = state
                    .combat
                    .tactics
                    .poison_progress
                    .entry(index)
                    .or_default();
                if !progress.initial_resolved || !progress.secondary_resolved {
                    closed += 1;
                }
                progress.initial_resolved = true;
                progress.secondary_resolved = true;
            }
            let ended = crate::poison_use::end_temporary_effects(&mut state, target);
            facts.push(format!("{target}: removed poison from {closed} unresolved recorded exposures and ended {ended} exposure-bound temporary poison conditions. The selected poisoned cure costs its ordinary shared points even when only a temporary effect remains. Prior instantaneous damage, independent conditions and future exposures remain independent; no timed poison immunity is granted."));
        }
        if selected.contains("diseased") {
            let blocked = state
                .scene
                .disease_cure_blocks
                .get(target)
                .cloned()
                .unwrap_or_default();
            let before = state.divine.necromancy.diseases.len();
            state.divine.necromancy.diseases.retain(|case| {
                case.target != target
                    || blocked
                        .iter()
                        .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
            });
            let remaining = state
                .divine
                .necromancy
                .diseases
                .iter()
                .filter(|case| case.target == target)
                .count();
            facts.push(format!("{target}: removed {} recorded diseases; {remaining} special cure-restricted diseases remain. Existing damage and drain are not cured.",before-state.divine.necromancy.diseases.len()));
        }
        crate::ability_damage::restore(&mut state, target, ability_recovery, &mut facts)?;
        if negative_levels > 0 {
            // Preserve stable order: save-bearing energy drain first, then
            // unexpired timed levels. Removing one level does not end its source.
            let mut remaining = negative_levels;
            let mut index = 0;
            state.divine.necromancy.negative_levels.retain(|level| {
                let remove = selection
                    .map_or(level.target == target && remaining > 0, |(drain, _)| {
                        drain.contains(&index)
                    });
                index += 1;
                if remove {
                    remaining -= 1;
                    false
                } else {
                    true
                }
            });
            let mut index = 0;
            state
                .divine
                .necromancy
                .timed_negative_levels
                .retain(|level| {
                    let remove = selection.map_or(
                        level.target == target
                            && level.expires > state.scene.encounter.seconds
                            && remaining > 0,
                        |(_, timed)| timed.contains(&index),
                    );
                    index += 1;
                    if remove {
                        remaining -= 1;
                        false
                    } else {
                        true
                    }
                });
            let restored = i64::from(negative_levels) * 5;
            let hp = state
                .scene
                .health
                .get_mut(target)
                .ok_or("Record negative-level recipient HP")?;
            hp.current = hp
                .current
                .checked_add(restored)
                .ok_or("Negative-level recovery HP overflow")?;
            hp.maximum = hp
                .maximum
                .checked_add(restored)
                .ok_or("Negative-level recovery HP overflow")?;
            crate::necromancy::recover_timed_level_unconscious(&mut state, target);
            facts.push(format!("{target}: removed {negative_levels} current negative levels using {}; restored {restored} current/maximum HP. Permanent level loss and spells already expended remain unchanged.",if selection.is_some() {"explicit source-record selection"} else {"stored order, energy drain before timed levels"}));
        }
        if healing > 0 {
            crate::encounter_health::apply_magical_healing(
                &mut state,
                target,
                i64::from(if living_construct {
                    healing / 2
                } else {
                    healing
                }),
                false,
                &mut facts,
            )?;
        }
        crate::feature_resolution::finish(state, true, facts)
    }
}
