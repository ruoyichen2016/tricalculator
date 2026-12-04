//! PHB Paladin Detect Evil; SRD Detect Evil aura table and staged reports.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::EncounterCondition,
    tactics::{EvilAura, EvilAuraKind, EvilDetection},
};

#[derive(Debug, Clone, Copy)]
pub struct PaladinDetectEvilRequest<'a> {
    pub area: &'a str,
    pub auras: &'a [EvilAura],
    pub suppressed: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub injuries: &'a [pcgen_core::spelltheft::SpellLikeActivationInjury],
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}
fn visible_auras<'a>(
    state: &pcgen_core::class_play::ClassPlay,
    auras: &'a [EvilAura],
) -> Result<Vec<(&'a EvilAura, u32, u32)>, String> {
    if auras.len() > 1000 {
        return Err("Supply at most 1000 sourced evil aura facts".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut result = vec![];
    for aura in auras {
        if aura.id.trim().is_empty()
            || aura.id.len() > 200
            || !seen.insert(&aura.id)
            || aura.source.trim().is_empty()
            || aura.source.len() > 4000
            || aura.categories.len() > 5
        {
            return Err("Use distinct bounded evil aura identities, a source and applicable aura categories".into());
        }
        if let Some(residual) = state.combat.tactics.lingering_evil_auras.get(&aura.id) {
            if residual.expires > state.scene.encounter.seconds
                && aura.within_cone
                && aura.distance_feet <= 60
                && aura.stone_inches < 12
                && aura.metal_inches < 1
                && !aura.lead_sheet
                && aura.wood_or_dirt_inches < 36
            {
                result.push((aura, 0, 0));
            }
            continue;
        }
        if aura.categories.is_empty() {
            return Err("Active evil auras require their source categories/levels".into());
        }
        let mut power = 0;
        let mut strongest_level = 0;
        for (kind, level) in &aura.categories {
            if *level == 0 || *level > 10000 {
                return Err("Aura HD/class/caster levels must be 1–10000".into());
            }
            let thresholds = match kind {
                EvilAuraKind::Creature => [10, 25, 50],
                EvilAuraKind::Undead | EvilAuraKind::Magic => [2, 8, 20],
                EvilAuraKind::Outsider | EvilAuraKind::EvilCleric => [1, 4, 10],
            };
            let candidate = 1 + thresholds
                .iter()
                .filter(|threshold| level > *threshold)
                .count() as u32;
            if candidate > power {
                power = candidate;
                strongest_level = *level;
            } else if candidate == power {
                strongest_level = strongest_level.max(*level);
            }
        }
        if aura.within_cone
            && aura.distance_feet <= 60
            && aura.stone_inches < 12
            && aura.metal_inches < 1
            && !aura.lead_sheet
            && aura.wood_or_dirt_inches < 36
        {
            result.push((aura, power, strongest_level));
        }
    }
    Ok(result)
}
fn power_name(power: u32) -> &'static str {
    match power {
        0 => "dim residual",
        1 => "faint",
        2 => "moderate",
        3 => "strong",
        4 => "overwhelming",
        _ => "unknown",
    }
}
impl Engine {
    pub fn record_lingering_evil_aura(
        &self,
        d: &CharacterDraft,
        id: &str,
        source: &str,
        original_power: u32,
        ended_at: u64,
        die: u32,
    ) -> Result<PlayResult, String> {
        if id.trim().is_empty()
            || id.len() > 200
            || source.trim().is_empty()
            || source.len() > 4000
            || !(1..=4).contains(&original_power)
            || !(1..=6).contains(&die)
            || ended_at > d.class_play.scene.encounter.seconds
            || d.class_play
                .combat
                .tactics
                .lingering_evil_auras
                .contains_key(id)
        {
            return Err("Record a unique ended evil source, original power 1–4, past/current end time and one d6".into());
        }
        let unit = match original_power {
            1 => 6,
            2 => 60,
            3 => 600,
            4 => 86400,
            _ => {
                return Err("Record a unique ended evil source, original power 1–4, past/current end time and one d6".into());
            }
        };
        let expires = ended_at
            .checked_add(u64::from(die) * unit)
            .ok_or("Residual evil duration overflow")?;
        let mut state = d.class_play.clone();
        state.combat.tactics.lingering_evil_auras.insert(
            id.into(),
            pcgen_core::tactics::LingeringEvilAura {
                source: source.into(),
                original_power,
                ended_at,
                expires,
                die,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Evil aura {id}: source ended at {ended_at}, frozen d6 {die}, dim residual until {expires}. The source is not restored and residual evil cannot trigger overwhelming-aura stun.")])
    }
    pub fn resolve_detect_evil_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> Result<PlayResult, String> {
        let session = d
            .class_play
            .combat
            .tactics
            .paladin_evil_detection
            .as_ref()
            .ok_or("No ongoing Detect Evil")?;
        let injury = session
            .injuries
            .get(index)
            .filter(|injury| injury.passed.is_none())
            .ok_or("Choose an unresolved detection injury")?;
        if !(1..=20).contains(&die)
            || session.expires <= d.class_play.scene.encounter.seconds
            || session.concentration_until < d.class_play.scene.encounter.seconds
        {
            return Err("Supply a valid Concentration die during the ongoing detection".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!("detect-evil-injury:{}:{index}", d.class_play.revision),
                source: "Actual ongoing Detect Evil injury",
                combat_casting: false,
            },
            &mut facts,
        )?;
        let damage = if injury.continuous {
            injury.damage / 2
        } else {
            injury.damage
        };
        let dc = damage.checked_add(11).ok_or("Concentration DC overflow")?;
        let passed = total >= dc;
        if passed {
            let injury = state
                .combat
                .tactics
                .paladin_evil_detection
                .as_mut()
                .ok_or("Detection unavailable")?
                .injuries
                .get_mut(index)
                .ok_or("Injury unavailable")?;
            injury.die = Some(die);
            injury.passed = Some(true);
        } else {
            state.combat.tactics.paladin_evil_detection = None;
        }
        facts.push(format!("Detect Evil injury {index}: Concentration {total} vs DC {dc}; maintained {passed}. Existing damage is not applied again; Combat Casting does not apply to injury checks."));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn activate_paladin_detect_evil(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
        defensive_die: Option<u32>,
        threats_resolved: bool,
    ) -> Result<PlayResult, String> {
        self.activate_paladin_detect_evil_with_context(
            d,
            PaladinDetectEvilRequest {
                area,
                auras,
                suppressed,
                defensive_die,
                threats_resolved,
                injuries: &[],
                environment: &[],
            },
        )
    }
    pub fn activate_paladin_detect_evil_with_context(
        &self,
        d: &CharacterDraft,
        request: PaladinDetectEvilRequest<'_>,
    ) -> Result<PlayResult, String> {
        let PaladinDetectEvilRequest {
            area,
            auras,
            suppressed,
            defensive_die,
            threats_resolved,
            injuries,
            environment,
        } = request;
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        crate::combat::require_confusion_nonattack_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        crate::combat::require_confusion_spell_allowed(d)?;
        if !crate::paladin::active(d)
            || suppressed
            || !crate::dragon_aura::conscious_source(&d.class_play)
            || d.class_play.scene.encounter.rage.is_some()
            || area.trim().is_empty()
            || area.len() > 1000
            || d.class_play.combat.tactics.paladin_evil_detection.is_some()
        {
            return Err("Detect Evil requires an active Paladin, unsuppressed SLA, concentration, a bounded area and no prior detection session".into());
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err("Resolve activation threats or provide defensive Concentration".into());
        }
        let visible = visible_auras(&d.class_play, auras)?;
        let cl = u32::try_from(crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(d.total_level()).map_err(|_| "SLA caster level overflow")?,
        )?)
        .map_err(|_| "Invalid SLA caster level")?;
        let mut state = d.class_play.clone();
        let mut facts = vec![];
        let mut passed = if let Some(die) = defensive_die {
            self.actual_concentration_total(
                d,
                &mut state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("detect-evil-defensive:{}", d.class_play.revision),
                    source: "Actual defensive Detect Evil activation",
                    combat_casting: true,
                },
                &mut facts,
            )? >= 16
        } else {
            true
        };
        crate::reactive_actions::spend_standard_action(&mut state)?;
        passed &= self.resolve_sla_activation_injuries(d, &mut state, 1, injuries, &mut facts)?;
        passed &= self.resolve_sla_environment_checks(d, &mut state, 1, environment, &mut facts)?;
        passed &= self.resolve_grappled_casting_check(d, &mut state, 1, &mut facts)?;
        if !crate::spirit_detection::detection_is_guided(&state, "detect_magic") {
            state.combat.tactics.spellthief_detect_magic = None;
        }
        if passed {
            let now = state.scene.encounter.seconds;
            let next = now.checked_add(6).ok_or("Detection time overflow")?;
            state.combat.tactics.paladin_evil_detection = Some(EvilDetection {
                guide_source: None,
                injuries: vec![],
                area: area.into(),
                caster_level: cl,
                expires: now
                    .checked_add(u64::from(cl) * 600)
                    .ok_or("Detection duration overflow")?,
                next_study: next,
                concentration_until: next,
                rounds: 1,
            });
            facts.push(format!("Detect Evil first round: evil present {}. CL {cl}; at will, no slot or daily use; one standard action spent.",!visible.is_empty()));
        } else {
            facts.push("Detect Evil activation failed its Concentration check; action spent, no information or session created.".into());
        }
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn study_paladin_detect_evil(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.study_paladin_detect_evil_with_grapple(d, area, auras, suppressed, None)
    }
    pub fn study_paladin_detect_evil_with_grapple(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
        grapple_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.study_paladin_detect_evil_with_context(d, area, auras, suppressed, grapple_die, &[])
    }
    pub fn study_paladin_detect_evil_with_context(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[EvilAura],
        suppressed: bool,
        grapple_die: Option<u32>,
        environment: &[pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let session = d
            .class_play
            .combat
            .tactics
            .paladin_evil_detection
            .as_ref()
            .ok_or("Activate Detect Evil first")?;
        if session.guide_source.is_none() {
            crate::combat::require_confusion_nonattack_action(d)?;
            crate::native_charge::require_ordinary_action(d)?;
        }
        if session
            .injuries
            .iter()
            .any(|injury| injury.passed != Some(true))
        {
            return Err(
                "Resolve pending Detect Evil concentration injuries before further study".into(),
            );
        }
        let now = d.class_play.scene.encounter.seconds;
        if !crate::paladin::active(d)
            || suppressed
            || !crate::dragon_aura::conscious_source(&d.class_play)
            || d.class_play.scene.encounter.rage.is_some()
            || now >= session.expires
            || session.guide_source.is_none() && now > session.concentration_until
            || now < session.next_study
            || area.trim().is_empty()
            || area.len() > 1000
        {
            return Err(
                "Maintain uninterrupted Detect Evil on the actual next concentration round".into(),
            );
        }
        let visible = visible_auras(&d.class_play, auras)?;
        let rounds = if area == session.area {
            (session.rounds + 1).min(3)
        } else {
            1
        };
        let mut state = d.class_play.clone();
        let mut check_facts = Vec::new();
        if session.guide_source.is_some() && !environment.is_empty() {
            return Err("Guide-owned concentration does not use self environmental checks".into());
        }
        if session.guide_source.is_none()
            && !self.resolve_ongoing_environment_checks(
                d,
                &mut state,
                1,
                environment,
                &mut check_facts,
            )?
        {
            crate::reactive_actions::spend_detection_standard_action(&mut state, false)?;
            state.combat.tactics.paladin_evil_detection = None;
            check_facts.push("Environmental distraction ended Detect Evil; maintenance action spent without new aura information.".into());
            return crate::feature_resolution::finish(state, false, check_facts);
        }
        let grapple_fact = if session.guide_source.is_none()
            && crate::concentration::grappled(&d.class_play)
        {
            let die = grapple_die.filter(|die| (1..=20).contains(die)).ok_or(
                "Maintaining Detect Evil while grappling or pinned requires a Concentration d20",
            )?;
            let total = self.actual_concentration_total(
                d,
                &mut state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("detect-evil-maintenance:{}", d.class_play.revision),
                    source: "Actual grappled Detect Evil maintenance",
                    combat_casting: false,
                },
                &mut check_facts,
            )?;
            let passed = total >= 21;
            let fact=format!("Grappled/pinned Detect Evil maintenance: Concentration {total} vs DC 21; passed {passed}. Includes spell level one; Combat Casting does not apply to maintaining an existing effect.");
            if !passed {
                crate::reactive_actions::spend_standard_action(&mut state)?;
                state.combat.tactics.paladin_evil_detection = None;
                check_facts.extend([fact,"Concentration standard action spent; detection ends without new aura information.".into()]);
                return crate::feature_resolution::finish(state, false, check_facts);
            }
            Some(fact)
        } else {
            if grapple_die.is_some() {
                return Err("A grapple maintenance die requires an actual current grappled or pinned condition".into());
            }
            None
        };
        if session.guide_source.is_none() {
            crate::reactive_actions::spend_detection_standard_action(&mut state, false)?;
        }
        let mut facts = vec![format!(
            "Detect Evil round {rounds}: evil present {}.",
            !visible.is_empty()
        )];
        facts.extend(check_facts);
        if let Some(fact) = grapple_fact {
            facts.insert(0, fact);
        }
        if rounds >= 2 {
            let strongest = visible
                .iter()
                .map(|(_, power, _)| *power)
                .max()
                .unwrap_or(0);
            facts.push(format!(
                "{} evil auras; strongest {}.",
                visible.len(),
                if visible.is_empty() {
                    "none"
                } else {
                    power_name(strongest)
                }
            ));
            if visible.iter().any(|(_, power, level)| {
                *power == 4 && u64::from(*level) >= u64::from(d.total_level()) * 2
            }) {
                state.combat.tactics.paladin_evil_detection = None;
                state.scene.encounter.conditions.push(EncounterCondition {
                    source: "Detect Evil overwhelming aura".into(),
                    target: "self".into(),
                    name: "stunned".into(),
                    remaining_seconds: Some(6),
                    aura_radius_feet: None,
                });
                facts.push("Overwhelming evil at least twice character level stuns this good observer for one round and ends detection.".into());
                return crate::feature_resolution::finish(state, false, facts);
            }
        }
        if rounds >= 3 {
            for (aura, power, _) in visible {
                facts.push(format!(
                    "Aura {}: {}; {}. Source: {}.",
                    aura.id,
                    power_name(power),
                    if aura.in_line_of_sight {
                        "location discerned"
                    } else {
                        "direction only; exact location not discerned"
                    },
                    aura.source
                ));
            }
        }
        let session = state
            .combat
            .tactics
            .paladin_evil_detection
            .as_mut()
            .ok_or("Detection unavailable")?;
        session.area = area.into();
        session.rounds = rounds;
        session.next_study = now.checked_add(6).ok_or("Detection time overflow")?;
        session.concentration_until = session.next_study;
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn end_paladin_detect_evil(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.paladin_evil_detection = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Detect Evil concentration ended; no action, slot or daily-use refund.".into()],
        )
    }
}
