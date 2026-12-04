//! CAd p.15 Detect Magic; SRD Detect Magic staged aura information.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::tactics::{DetectMagicAura, SpellthiefDetectMagic};
pub(crate) fn strength(aura: &DetectMagicAura) -> Result<u32, String> {
    if aura.id.trim().is_empty() || aura.source.trim().is_empty() {
        return Err("Supply each aura's identity and source".into());
    }
    original_strength(aura.spell_level, aura.item_caster_level)
}
pub(crate) fn original_strength(spell: Option<u32>, item: Option<u32>) -> Result<u32, String> {
    let spell = spell.map(|level| match level {
        0..=3 => 1,
        4..=6 => 2,
        7..=9 => 3,
        _ => 4,
    });
    let item = item.map(|level| match level {
        0..=5 => 1,
        6..=11 => 2,
        12..=20 => 3,
        _ => 4,
    });
    spell
        .into_iter()
        .chain(item)
        .max()
        .ok_or_else(|| "Supply a functioning spell level or magic-item caster level".into())
}
pub(crate) fn name(power: u32) -> &'static str {
    match power {
        0 => "dim",
        1 => "faint",
        2 => "moderate",
        3 => "strong",
        4 => "overwhelming",
        _ => "unknown",
    }
}
#[derive(Debug, Clone, Copy)]
pub struct DetectMagicInitialAurasRequest<'a> {
    pub class: &'a str,
    pub area: &'a str,
    pub standard_available: bool,
    pub suppressed: bool,
    pub activation: &'a pcgen_core::tactics::DetectMagicActivation,
    pub auras: &'a [DetectMagicAura],
}

#[derive(Debug, Clone, Copy)]
pub struct LingeringMagicAuraRecord<'a> {
    pub id: &'a str,
    pub source: &'a str,
    pub spell_level: Option<u32>,
    pub item_level: Option<u32>,
    pub ended_at: u64,
    pub die: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct DetectMagicStudyRequest<'a> {
    pub area: &'a str,
    pub auras: &'a [DetectMagicAura],
    pub standard_available: bool,
    pub sla_suppressed: bool,
    pub grapple_die: Option<u32>,
    pub environment: &'a [pcgen_core::spelltheft::SpellLikeEnvironmentCheck],
}

impl Engine {
    pub fn activate_detect_magic_with_initial_auras(
        &self,
        d: &CharacterDraft,
        req: DetectMagicInitialAurasRequest<'_>,
    ) -> Result<PlayResult, String> {
        let DetectMagicInitialAurasRequest {
            class,
            area,
            standard_available,
            suppressed,
            activation,
            auras,
        } = req;
        if !matches!(class, "Spellthief" | "Warlock" | "Duskblade") {
            return Err(
                "Choose Spellthief, Warlock or Duskblade as the native Detect Magic source".into(),
            );
        }
        let activated = self.activate_class_detect_magic(
            d,
            class,
            area,
            standard_available,
            suppressed,
            activation,
        )?;
        if !activated.success {
            return Ok(activated);
        }
        let mut pending = d.clone();
        pending.class_play = activated.state;
        let mut reported = self.report_detect_magic_initial_round(&pending, auras, suppressed)?;
        let mut facts = activated.facts;
        facts.extend(reported.facts);
        reported.facts = facts;
        Ok(reported)
    }
    /// Complete the information step of the already paid activation action.
    pub fn report_detect_magic_initial_round(
        &self,
        d: &CharacterDraft,
        auras: &[DetectMagicAura],
        suppressed: bool,
    ) -> Result<PlayResult, String> {
        let session = d
            .class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .ok_or("Activate Detect Magic first")?;
        let now = d.class_play.scene.encounter.seconds;
        if suppressed
            || !crate::dragon_aura::conscious_source(&d.class_play)
            || session.rounds != 0
            || session.next_study.checked_sub(6) != Some(now)
            || session.expires <= now
            || session
                .injuries
                .iter()
                .any(|injury| injury.passed != Some(true))
            || auras.len() > 1000
        {
            return Err("Report the first-round aura facts once, at the successful activation's current second, after resolving any concentration injuries".into());
        }
        let mut ids = std::collections::BTreeSet::new();
        let mut present = false;
        for aura in auras {
            if !ids.insert(&aura.id) || aura.spellcraft_die.is_some() {
                return Err("Use distinct aura identities without school-identification dice in the first round".into());
            }
            if !aura.within_cone
                || aura.distance_feet > 60
                || aura.stone_inches >= 12
                || aura.metal_inches >= 1
                || aura.lead_sheet
                || aura.wood_or_dirt_inches >= 36
            {
                continue;
            }
            if let Some(residual) = d
                .class_play
                .combat
                .tactics
                .lingering_magic_auras
                .get(&aura.id)
            {
                if residual.expires <= now {
                    continue;
                }
            } else {
                strength(aura)?;
            }
            present = true;
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .tactics
            .spellthief_detect_magic
            .as_mut()
            .ok_or("Detection unavailable")?
            .rounds = 1;
        crate::feature_resolution::finish(state,true,vec![format!("Detect Magic first round: magical auras present {present}. Information belongs to the activation action already spent; no second action or daily use. Aura count, strength, location and schools are not yet revealed.")])
    }
    pub fn resolve_detect_magic_injury(
        &self,
        d: &CharacterDraft,
        index: usize,
        die: u32,
    ) -> Result<PlayResult, String> {
        let session = d
            .class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .ok_or("No ongoing Spellthief Detect Magic")?;
        let injury = session
            .injuries
            .get(index)
            .ok_or("Unknown concentration injury")?;
        if injury.passed.is_some() {
            return Err("This concentration injury has already been resolved".into());
        }
        if session.expires <= d.class_play.scene.encounter.seconds
            || session.concentration_until < d.class_play.scene.encounter.seconds
        {
            return Err("Concentration already expired; end the detection session".into());
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let total = self.actual_concentration_total(
            d,
            &mut state,
            crate::concentration::ConcentrationRoll {
                die,
                event: &format!(
                    "detect-magic-ongoing-injury:{}:{index}",
                    d.class_play.revision
                ),
                source: "Actual ongoing Detect Magic injury",
                combat_casting: false,
            },
            &mut facts,
        )?;
        let basis = if injury.continuous {
            injury.damage / 2
        } else {
            injury.damage
        };
        let dc = basis.checked_add(10).ok_or("Concentration DC overflow")?;
        let passed = total >= dc;
        if passed {
            let injury = state
                .combat
                .tactics
                .spellthief_detect_magic
                .as_mut()
                .ok_or("Detection unavailable")?
                .injuries
                .get_mut(index)
                .ok_or("Injury unavailable")?;
            injury.die = Some(die);
            injury.passed = Some(true);
        } else {
            state.combat.tactics.spellthief_detect_magic = None;
        }
        facts.push(format!("Detect Magic injury {index}: Concentration {total} vs DC {dc}; maintained {passed}. No HP change and no daily use refund; a failed check ends detection."));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn record_lingering_magic_aura(
        &self,
        d: &CharacterDraft,
        req: LingeringMagicAuraRecord<'_>,
    ) -> Result<PlayResult, String> {
        let LingeringMagicAuraRecord {
            id,
            source,
            spell_level,
            item_level,
            ended_at,
            die,
        } = req;
        if id.trim().is_empty()
            || id.len() > 200
            || source.trim().is_empty()
            || source.len() > 4000
            || ended_at > d.class_play.scene.encounter.seconds
            || !(1..=6).contains(&die)
            || d.class_play
                .combat
                .tactics
                .lingering_magic_auras
                .contains_key(id)
        {
            return Err("Supply a unique ended-aura identity, source, actual past ending time and one duration d6; recorded durations cannot be rerolled".into());
        }
        let power = original_strength(spell_level, item_level)?;
        let unit = match power {
            1 => 6,
            2 => 60,
            3 => 600,
            _ => 86400,
        };
        let expires = ended_at
            .checked_add(u64::from(die) * unit)
            .ok_or("Lingering aura time overflow")?;
        let mut state = d.class_play.clone();
        state.combat.tactics.lingering_magic_auras.insert(
            id.into(),
            pcgen_core::tactics::LingeringMagicAura {
                source: source.into(),
                original_strength: power,
                ended_at,
                expires,
                duration_die: die,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Ended aura {id}: original {}, one frozen d6 {die}, dim residual expires at second {expires}. This record is residual evidence, not an active spell or item power.",name(power))])
    }
    pub fn start_spellthief_detect_magic(
        &self,
        d: &CharacterDraft,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.activate_spellthief_detect_magic(
            d,
            area,
            standard_available,
            sla_suppressed,
            &Default::default(),
        )
    }
    pub fn activate_spellthief_detect_magic(
        &self,
        d: &CharacterDraft,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
        activation: &pcgen_core::tactics::DetectMagicActivation,
    ) -> Result<PlayResult, String> {
        self.activate_class_detect_magic(
            d,
            "Spellthief",
            area,
            standard_available,
            sla_suppressed,
            activation,
        )
    }
    pub fn activate_warlock_detect_magic(
        &self,
        d: &CharacterDraft,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
        activation: &pcgen_core::tactics::DetectMagicActivation,
    ) -> Result<PlayResult, String> {
        self.activate_class_detect_magic(
            d,
            "Warlock",
            area,
            standard_available,
            sla_suppressed,
            activation,
        )
    }
    fn activate_class_detect_magic(
        &self,
        d: &CharacterDraft,
        class: &str,
        area: &str,
        standard_available: bool,
        sla_suppressed: bool,
        activation: &pcgen_core::tactics::DetectMagicActivation,
    ) -> Result<PlayResult, String> {
        crate::rogue_strike::require_synaptic_access(&d.class_play, "self")?;
        crate::combat::require_confusion_nonattack_action(d)?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class(class);
        let at_will = class == "Warlock";
        if level < if class == "Duskblade" { 1 } else { 2 }
            || !standard_available
            || sla_suppressed
            || area.trim().is_empty()
            || area.len() > 1000
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err("Detect Magic requires its actual source-class acquisition level and an available standard action, an unsuppressed spell-like ability, concentration and an area identity".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("The actor cannot activate this mental spell-like ability".into());
        }
        if d.class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .is_some()
        {
            return Err("End the existing detection first".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let cap = if class == "Duskblade" {
            (3 + (*snapshot
                .stats
                .get("INT")
                .ok_or("Intelligence unavailable")?
                - 10)
                .div_euclid(2))
            .max(0) as u32
        } else {
            (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10)
                .div_euclid(2)
                .max(1) as u32
        };
        let resource_key = if class == "Duskblade" {
            "Duskblade: Arcane Attunement"
        } else {
            "spellthief_detect_magic"
        };
        let spent = d
            .class_play
            .scene
            .resources
            .daily
            .get(resource_key)
            .copied()
            .unwrap_or(0);
        if !at_will && spent >= cap {
            return Err("No uses remain in the selected Detect Magic source's daily pool".into());
        }
        let caster_level = u32::try_from(crate::spellthief::hampered_caster_level(
            &d.class_play,
            "self",
            i32::try_from(level).map_err(|_| "Detect Magic caster level overflow")?,
        )?)
        .map_err(|_| "Invalid Detect Magic caster level")?;
        let mut succeeded = true;
        let mut facts = vec![];
        let mut state = d.class_play.clone();
        if let Some(die) = activation.defensive_die {
            let total = self.actual_concentration_total(
                d,
                &mut state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("detect-magic-defensive:{}", d.class_play.revision),
                    source: "Actual defensive Detect Magic activation",
                    combat_casting: true,
                },
                &mut facts,
            )?;
            succeeded = total >= 15;
            facts.push(format!("Defensive Detect Magic Concentration {total} vs DC 15 (spell level zero); passed {succeeded}. No opportunity attack is provoked by defensive activation."));
        } else {
            facts.push("Ordinary spell-like activation provokes opportunity attacks; resolve any resulting damage before committing this activation.".into());
        }
        let injuries = activation
            .injuries
            .iter()
            .map(|injury| pcgen_core::spelltheft::SpellLikeActivationInjury {
                hit_id: injury.hit_id.clone(),
                die: injury.die,
            })
            .collect::<Vec<_>>();
        succeeded &=
            self.resolve_sla_activation_injuries(d, &mut state, 0, &injuries, &mut facts)?;
        let now = state.scene.encounter.seconds;
        succeeded &= self.resolve_sla_environment_checks(
            d,
            &mut state,
            0,
            &activation.environment,
            &mut facts,
        )?;
        crate::reactive_actions::spend_standard_action(&mut state)?;
        if !crate::spirit_detection::detection_is_guided(&state, "detect_evil") {
            state.combat.tactics.paladin_evil_detection = None;
        }
        succeeded &= self.resolve_grappled_casting_check(d, &mut state, 0, &mut facts)?;
        if !at_will {
            state
                .scene
                .resources
                .daily
                .insert(resource_key.into(), spent + 1);
        }
        if succeeded {
            state.combat.tactics.spellthief_detect_magic = Some(SpellthiefDetectMagic {
                guide_source: None,
                school_results: Default::default(),
                source_class: Some(class.into()),
                injuries: vec![],
                caster_level,
                expires: now
                    .checked_add(u64::from(caster_level) * 60)
                    .ok_or("Time overflow")?,
                concentration_until: now.checked_add(6).ok_or("Time overflow")?,
                area: area.into(),
                rounds: 0,
                next_study: now.checked_add(6).ok_or("Time overflow")?,
            });
        }
        let resource = if at_will {
            "at-will Warlock ability; no daily use spent".into()
        } else {
            format!(
                "{class} daily pool {resource_key}: use {}/{cap} spent even on failure",
                spent + 1
            )
        };
        facts.push(format!("Detect Magic activation success {succeeded}: {resource}, caster level {caster_level} including Hamper Magic, standard action. No components, armor failure or spell slots; successful concentration lasts up to {caster_level} minutes."));
        crate::feature_resolution::finish(state, succeeded, facts)
    }
    pub fn study_spellthief_detect_magic(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[DetectMagicAura],
        standard_available: bool,
        sla_suppressed: bool,
    ) -> Result<PlayResult, String> {
        self.study_spellthief_detect_magic_with_grapple(
            d,
            area,
            auras,
            standard_available,
            sla_suppressed,
            None,
        )
    }
    pub fn study_spellthief_detect_magic_with_grapple(
        &self,
        d: &CharacterDraft,
        area: &str,
        auras: &[DetectMagicAura],
        standard_available: bool,
        sla_suppressed: bool,
        grapple_die: Option<u32>,
    ) -> Result<PlayResult, String> {
        self.study_spellthief_detect_magic_with_context(
            d,
            DetectMagicStudyRequest {
                area,
                auras,
                standard_available,
                sla_suppressed,
                grapple_die,
                environment: &[],
            },
        )
    }
    pub fn study_spellthief_detect_magic_with_context(
        &self,
        d: &CharacterDraft,
        req: DetectMagicStudyRequest<'_>,
    ) -> Result<PlayResult, String> {
        let DetectMagicStudyRequest {
            area,
            auras,
            standard_available,
            sla_suppressed,
            grapple_die,
            environment,
        } = req;
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let session = d
            .class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .as_ref()
            .ok_or("Activate Detect Magic first")?;
        if session.guide_source.is_none() {
            crate::combat::require_confusion_nonattack_action(d)?;
            crate::native_charge::require_ordinary_action(d)?;
        }
        let now = d.class_play.scene.encounter.seconds;
        if session
            .injuries
            .iter()
            .any(|injury| injury.passed.is_none())
        {
            return Err(
                "Resolve all pending damage Concentration checks before studying auras".into(),
            );
        }
        if now >= session.expires
            || session.guide_source.is_none() && now > session.concentration_until
            || now < session.next_study
            || session.guide_source.is_none() && !standard_available
            || sla_suppressed
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err("Detection requires an unexpired, uninterrupted concentration round and an available standard action".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
            return Err("The actor cannot concentrate".into());
        }
        if area.trim().is_empty() || area.len() > 1000 || auras.len() > 1000 {
            return Err("Supply a bounded study area and aura list".into());
        }
        let mut state = d.class_play.clone();
        let mut check_facts = Vec::new();
        if session.guide_source.is_some() && !environment.is_empty() {
            return Err("Guide Magic owns this concentration; do not submit the shaman's maintenance distractions through the self-concentration path".into());
        }
        if session.guide_source.is_none()
            && !self.resolve_ongoing_environment_checks(
                d,
                &mut state,
                0,
                environment,
                &mut check_facts,
            )?
        {
            crate::reactive_actions::spend_detection_standard_action(&mut state, true)?;
            state.combat.tactics.spellthief_detect_magic = None;
            check_facts.push("Environmental distraction broke Detect Magic maintenance. Standard action spent; no aura information or daily-use refund.".into());
            return crate::feature_resolution::finish(state, false, check_facts);
        }
        let grapple_fact = if session.guide_source.is_none()
            && crate::concentration::grappled(&d.class_play)
        {
            let die = grapple_die.filter(|die| (1..=20).contains(die)).ok_or(
                "Maintaining Detect Magic while grappling or pinned requires a Concentration d20",
            )?;
            let total = self.actual_concentration_total(
                d,
                &mut state,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("detect-magic-maintenance:{}", d.class_play.revision),
                    source: "Actual grappled Detect Magic maintenance",
                    combat_casting: false,
                },
                &mut check_facts,
            )?;
            let passed = total >= 20;
            let fact=format!("Grappled/pinned Detect Magic maintenance: Concentration {total} vs DC 20; passed {passed}. Spell level zero; Combat Casting does not apply to maintaining an existing effect.");
            if !passed {
                crate::reactive_actions::spend_standard_action(&mut state)?;
                state.combat.tactics.spellthief_detect_magic = None;
                check_facts.extend([fact,"Concentration standard action spent; detection ends without aura information or a daily-use refund.".into()]);
                return crate::feature_resolution::finish(state, false, check_facts);
            }
            Some(fact)
        } else {
            if grapple_die.is_some() {
                return Err("A grapple maintenance die requires an actual current grappled or pinned condition".into());
            }
            None
        };
        let rounds = if area == session.area {
            session.rounds.saturating_add(1).min(3)
        } else {
            1
        };
        let mut school_results = session.school_results.clone();
        let visible = collect_visible_detect_magic_auras(d, auras, now)?;
        let mut facts = vec![format!(
            "Detect Magic study round {rounds}; magical auras present: {}.",
            !visible.is_empty()
        )];
        facts.extend(check_facts);
        if let Some(fact) = grapple_fact {
            facts.insert(0, fact);
        }
        if rounds >= 2 {
            facts.push(format!(
                "Aura count {}; strongest {}.",
                visible.len(),
                visible
                    .iter()
                    .map(|(_, power)| *power)
                    .max()
                    .map(name)
                    .unwrap_or("none")
            ));
        }
        if rounds >= 3 {
            self.append_detect_magic_round3_facts(d, &visible, &mut school_results, &mut facts)?;
        }
        if session.guide_source.is_none() {
            crate::reactive_actions::spend_detection_standard_action(&mut state, true)?;
        }
        let session = state
            .combat
            .tactics
            .spellthief_detect_magic
            .as_mut()
            .ok_or("Detection unavailable")?;
        session.school_results = school_results;
        session.area = area.into();
        session.rounds = rounds;
        session.next_study = now.checked_add(6).ok_or("Time overflow")?;
        session.concentration_until = session.next_study;
        crate::feature_resolution::finish(state, true, facts)
    }
    fn append_detect_magic_round3_facts(
        &self,
        d: &CharacterDraft,
        visible: &[(&DetectMagicAura, u32)],
        school_results: &mut std::collections::BTreeMap<String, Option<String>>,
        facts: &mut Vec<String>,
    ) -> Result<(), String> {
        for &(aura, power) in visible {
            facts.push(format!(
                "Aura {} at {}: {}.",
                aura.id,
                aura.source,
                name(power)
            ));
            if let Some(die) = aura.spellcraft_die {
                if school_results.contains_key(&aura.id) {
                    return Err("This aura already has a school-identification result in this Detect Magic activation; omit another die".into());
                }
                if power == 0 {
                    return Err("This school-identification path covers functioning auras; residual-aura identification needs its own source-specific adjudication".into());
                }
                if !aura.in_line_of_sight {
                    return Err("School identification requires line of sight to the aura-bearing item or creature".into());
                }
                let dc = 15
                    + if let Some(level) = aura.spell_level {
                        i64::from(level)
                    } else {
                        i64::from(
                            aura.item_caster_level
                                .ok_or("Aura caster level unavailable")?,
                        ) / 2
                    };
                let total = self.skill_check_total(d, "Spellcraft", Some(die), true)?;
                school_results.insert(
                    aura.id.clone(),
                    if total >= dc {
                        Some(aura.school.clone())
                    } else {
                        None
                    },
                );
                facts.push(format!(
                    "Aura {} school-identification Spellcraft {total} vs DC {dc}.",
                    aura.id
                ));
            }
            if let Some(result) = school_results.get(&aura.id) {
                facts.push(format!(
                    "Aura {} school: {}.",
                    aura.id,
                    result.as_deref().unwrap_or("unknown")
                ));
            }
        }
        Ok(())
    }
    pub fn end_spellthief_detect_magic(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        let mut state = d.class_play.clone();
        state.combat.tactics.spellthief_detect_magic = None;
        crate::feature_resolution::finish(
            state,
            true,
            vec!["Spellthief Detect Magic ended; daily expenditure retained.".into()],
        )
    }
}

fn collect_visible_detect_magic_auras<'a>(
    d: &CharacterDraft,
    auras: &'a [DetectMagicAura],
    now: u64,
) -> Result<Vec<(&'a DetectMagicAura, u32)>, String> {
    let mut visible = vec![];
    let mut ids = std::collections::BTreeSet::new();
    for aura in auras {
        if !ids.insert(&aura.id) {
            return Err("Each aura must have a distinct identity".into());
        }
        if aura.within_cone
            && aura.distance_feet <= 60
            && aura.stone_inches < 12
            && aura.metal_inches < 1
            && !aura.lead_sheet
            && aura.wood_or_dirt_inches < 36
        {
            let power = if let Some(lingering) = d
                .class_play
                .combat
                .tactics
                .lingering_magic_auras
                .get(&aura.id)
            {
                if lingering.expires <= now {
                    continue;
                }
                0
            } else {
                strength(aura)?
            };
            visible.push((aura, power));
        }
    }
    Ok(visible)
}
