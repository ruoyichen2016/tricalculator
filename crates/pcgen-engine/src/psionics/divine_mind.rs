//! Complete Psionic pp.9–12: native Divine Mind patron qualification.
#[path = "aura_engine.rs"]
pub(crate) mod aura_engine;
#[path = "weighted_concurrency.rs"]
pub mod weighted_concurrency;

use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use aura_engine::{
    reject_input, reject_missing, reject_rule, reject_ruling, ActionCost, AuraContext,
    AuraEligibilitySpec, LegacyExt, MantleAuraEngine, MantleGate, MantleSourceSelection, OptionExt,
    QueuedTriggerLedger,
};
use pcgen_engine_core::play_queries::divine_mind::axes;
pub(crate) use pcgen_engine_core::play_queries::divine_mind::{
    active, basic_aura_bonus, compatible, elements_mantle_acquired, fatigue_severity,
    focused_mantle_element, granted_mantle, granted_mantle_acquisition, mantle_granted,
};

fn is_valid_aura_energy(energy: pcgen_core::magic::Energy) -> bool {
    matches!(
        energy,
        pcgen_core::magic::Energy::Cold
            | pcgen_core::magic::Energy::Electricity
            | pcgen_core::magic::Energy::Fire
    )
}

fn meditation_is_open(session: &pcgen_core::magic::DivineMindAuraMeditation) -> bool {
    session.completed.is_none() && session.interrupted.is_none()
}

const MEDITATION_INTERRUPTED_BY: &[&str] = &[
    "unconscious",
    "sleeping",
    "asleep",
    "fascinated",
    "stunned",
    "dazed",
    "panicked",
    "cowering",
];

const MINDLINK_INCAPACITATED: &[&str] = &["unconscious", "sleeping", "asleep", "stunned", "dazed"];

const ALLY_CONSCIOUS_SPEC: AuraEligibilitySpec = AuraEligibilitySpec {
    allow_self: false,
    require_allied: true,
    require_conscious: true,
    reject_dead: true,
    reject_object: false,
    require_same_plane: false,
    max_distance_feet: None,
    require_line_of_effect: false,
    forbidden_conditions: &[],
};

const SELF_OR_ALLY_CONSCIOUS_SPEC: AuraEligibilitySpec = AuraEligibilitySpec {
    allow_self: true,
    require_allied: true,
    require_conscious: true,
    reject_dead: true,
    reject_object: false,
    require_same_plane: false,
    max_distance_feet: None,
    require_line_of_effect: false,
    forbidden_conditions: &[],
};

#[derive(Debug, Clone, Copy)]
pub struct DeceptionAuraFeintRequest<'a> {
    pub target: &'a str,
    pub die: u32,
    pub opposed_die: u32,
    pub spend_focus: bool,
    pub source: &'a str,
    pub actual_context: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct AuraMindlinkExchangeRequest<'a> {
    pub event: &'a str,
    pub sender: &'a str,
    pub recipient: &'a str,
    pub message: &'a str,
    pub source: &'a str,
    pub actual_exchange: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct DivineMindAuraChangeRequest<'a> {
    pub auras: &'a [pcgen_core::magic::DivineMindAura],
    pub method: &'a str,
    pub meditation_started: Option<u64>,
    pub source: &'a str,
    pub actual_context: bool,
}

pub(crate) fn natural_world_empathy(d: &CharacterDraft) -> bool {
    mantle_granted(d, "Natural World")
}
pub(crate) fn communication_rushed(d: &CharacterDraft) -> bool {
    crate::mantle_access::acquired(d, "Communication")
        && crate::psionic_focus::focused(&d.class_play)
}
pub(crate) fn add_energy_mantle_resistance(
    d: &CharacterDraft,
    target: &str,
    p: &mut pcgen_core::class_play::Protections,
) {
    if target != "self" || crate::dragon_adaptation::magic_suppressed(&d.class_play, "self") {
        return;
    }
    for effect in d
        .class_play
        .psionics
        .energy_mantle_resistance
        .iter()
        .filter(|effect| {
            effect.started <= d.class_play.scene.encounter.seconds
                && effect.expires > d.class_play.scene.encounter.seconds
                && effect.acquisition.as_ref().map_or_else(
                    || active(d),
                    |source| {
                        source.class_id.eq_ignore_ascii_case("Ardent")
                            || source.class_id.eq_ignore_ascii_case("Divine Mind") && active(d)
                    },
                )
        })
    {
        let value = p.resistance.entry(effect.energy).or_default();
        *value = (*value).max(effect.amount);
    }
}
pub(crate) fn knowledge_mantle_trained(d: &CharacterDraft) -> bool {
    crate::mantle_access::acquired(d, "Knowledge") && crate::psionic_focus::focused(&d.class_play)
}
pub(crate) fn require_repose_focus_checked(d: &CharacterDraft) -> EngineResult<()> {
    let gate = MantleAuraEngine::gate(d);
    let msg =
        "Repose's single Concentration bonus requires the acquired mantle and actual native focus";
    gate.require_acquired("Repose", msg)?;
    gate.require_focused(msg)?;
    gate.require_action_available()?;
    gate.require_supernatural_self()
}
pub(crate) fn require_repose_focus(d: &CharacterDraft) -> Result<(), String> {
    require_repose_focus_checked(d).map_err(Into::into)
}
pub(crate) fn force_attack_available(d: &CharacterDraft, actor: &str) -> bool {
    active(d)
        && d.class_play.psionics.divine_mind_aura_suppression.is_none()
        && d.class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|ledger| {
                d.class_play
                    .psionics
                    .divine_mind_force_grants
                    .iter()
                    .any(|grant| {
                        grant.turn == ledger.turn && grant.recipients.get(actor) == Some(&None)
                    })
            })
}
pub(crate) fn consume_force_attack(state: &mut pcgen_core::class_play::ClassPlay, actor: &str) {
    let Some(turn) = state
        .combat
        .tactics
        .reactive_actions
        .as_ref()
        .map(|ledger| ledger.turn)
    else {
        return;
    };
    for grant in &mut state.psionics.divine_mind_force_grants {
        if grant.turn == turn {
            if let Some(used) = grant.recipients.get_mut(actor) {
                if used.is_none() {
                    *used = Some(state.scene.encounter.seconds);
                }
            }
        }
    }
}
/// CPsi p.11, Table 1–4. These are deity assignments, not Cleric domains.
fn mantle_names(deity: &str) -> Option<&'static [&'static str]> {
    match deity.trim().to_ascii_lowercase().as_str() {
        "boccob" => Some(&["Deception", "Fate", "Knowledge", "Magic"]),
        "corellon larethian" => Some(&["Chaos", "Good", "Guardian", "Magic"]),
        "ehlonna" => Some(&["Good", "Guardian", "Light and Darkness", "Natural World"]),
        "erythnul" => Some(&["Chaos", "Destruction", "Evil", "Pain and Suffering"]),
        "fharlanghn" => Some(&["Communication", "Fate", "Freedom", "Time"]),
        "garl glittergold" => Some(&["Good", "Guardian", "Deception", "Knowledge"]),
        "gruumsh" => Some(&["Chaos", "Destruction", "Evil", "Physical Power"]),
        "heironeous" => Some(&["Conflict", "Good", "Justice", "Law"]),
        "hextor" | "bane" => Some(&["Conflict", "Destruction", "Evil", "Law"]),
        "kord" | "dol dorn" => Some(&["Chaos", "Conflict", "Good", "Physical Power"]),
        "moradin" => Some(&["Creation", "Good", "Guardian", "Law"]),
        "nerull" => Some(&["Consumption", "Death", "Destruction", "Evil"]),
        "obad-hai" => Some(&["Communication", "Elements", "Life", "Natural World"]),
        "olidammara" => Some(&["Chaos", "Communication", "Deception", "Freedom"]),
        "pelor" => Some(&["Good", "Force", "Life", "Light and Darkness"]),
        "st. cuthbert" | "st cuthbert" | "saint cuthbert" => {
            Some(&["Energy", "Law", "Justice", "Physical Power"])
        }
        "vecna" => Some(&["Corruption and Madness", "Evil", "Knowledge", "The Planes"]),
        "wee jas" => Some(&["Death", "Law", "Magic", "Mental Power"]),
        "yondalla" => Some(&["Communication", "Freedom", "Good", "Repose"]),
        "ilsensine" => Some(&["Evil", "Law", "Magic", "Mental Power"]),
        "zuoken" => Some(&["Conflict", "Knowledge", "Mental Power", "Physical Power"]),
        "azuth" | "aureon" => Some(&["Knowledge", "Law", "Magic", "Mental Power"]),
        "chauntea" | "arawai" => Some(&["Good", "Guardian", "Life", "Natural World"]),
        "cyric" => Some(&["Chaos", "Corruption and Madness", "Deception", "Evil"]),
        "eilistraee" | "selune" => Some(&["Chaos", "Good", "Freedom", "Light and Darkness"]),
        "gond" => Some(&["Creation", "Elements", "Knowledge", "Repose"]),
        "helm" => Some(&["Guardian", "Law", "Physical Power", "Repose"]),
        "ilmater" => Some(&["Good", "Law", "Life", "Pain and Suffering"]),
        "kelemvor" => Some(&["Death", "Fate", "Guardian", "Law"]),
        "kossuth" => Some(&["Destruction", "Elements", "Energy", "The Planes"]),
        "lathander" => Some(&["Good", "Life", "Light and Darkness", "Time"]),
        "lolth" => Some(&["Chaos", "Destruction", "Evil", "Light and Darkness"]),
        "malar" => Some(&["Chaos", "Evil", "Natural World", "Physical Power"]),
        "mask" => Some(&["Deception", "Evil", "Fate", "Light and Darkness"]),
        "mielikki" => Some(&["Freedom", "Good", "Life", "Natural World"]),
        "mystra" => Some(&["Deception", "Good", "Knowledge", "Magic"]),
        "oghma" => Some(&["Communication", "Fate", "Freedom", "Knowledge"]),
        "shar" => Some(&["Deception", "Evil", "Knowledge", "Light and Darkness"]),
        "shaundakul" => Some(&["Chaos", "Elements", "Freedom", "The Planes"]),
        "silvanus" => Some(&["Guardian", "Life", "Natural World", "Repose"]),
        "sune" => Some(&["Chaos", "Communication", "Good", "Guardian"]),
        "talos" | "umberlee" => Some(&["Chaos", "Destruction", "Evil", "Natural World"]),
        "tempus" => Some(&["Chaos", "Conflict", "Force", "Physical Power"]),
        "torm" => Some(&["Good", "Guardian", "Law", "Physical Power"]),
        "tymora" => Some(&["Chaos", "Fate", "Freedom", "Good"]),
        "tyr" => Some(&["Good", "Justice", "Knowledge", "Law"]),
        "uthgar" => Some(&["Conflict", "Justice", "Natural World", "Physical Power"]),
        "waukeen" => Some(&["Consumption", "Freedom", "Guardian", "Knowledge"]),
        "silver flame" | "the silver flame" => Some(&["Good", "Guardian", "Law", "The Planes"]),
        "balinor" => Some(&["Elements", "Guardian", "Natural World", "Repose"]),
        "boldrei" => Some(&["Communication", "Good", "Justice", "Law"]),
        "dol arrah" => Some(&["Conflict", "Good", "Law", "Light and Darkness"]),
        "kol korran" => Some(&["Communication", "Consumption", "Guardian", "Freedom"]),
        "olladra" => Some(&["Fate", "Good", "Guardian", "Life"]),
        "onatar" => Some(&["Creation", "Energy", "Force", "Good"]),
        "the devourer" | "devourer" => {
            Some(&["Destruction", "Evil", "Natural World", "Pain and Suffering"])
        }
        "the fury" | "fury" => {
            Some(&["Consumption", "Corruption and Madness", "Deception", "Evil"])
        }
        "the keeper" | "keeper" => Some(&["Consumption", "Death", "Evil", "Time"]),
        "the mockery" | "mockery" => Some(&["Conflict", "Destruction", "Deception", "Evil"]),
        "the shadow" | "shadow" => Some(&["Chaos", "Evil", "Light and Darkness", "Magic"]),
        "the traveler" | "traveler" => Some(&["Chaos", "Creation", "Deception", "Freedom"]),
        "the blood of vol" | "blood of vol" => Some(&["Death", "Evil", "Knowledge", "Law"]),
        "the dragon below" | "dragon below" => {
            Some(&["Corruption and Madness", "Elements", "Evil", "The Planes"])
        }
        "the path of light" | "path of light" => {
            Some(&["Guardian", "Law", "Light and Darkness", "Repose"])
        }
        "the undying court" | "undying court" => Some(&["Death", "Fate", "Good", "Life"]),
        _ => None,
    }
}
pub(crate) fn interrupt_aura_meditation(
    state: &mut pcgen_core::class_play::ClassPlay,
    source: &str,
) {
    let now = state.scene.encounter.seconds;
    if let Some(session) = QueuedTriggerLedger::last_unresolved_mut(
        &mut state.psionics.divine_mind_aura_meditations,
        meditation_is_open,
    ) {
        session.interrupted = Some((now, source.into()));
    }
}
pub(crate) fn refresh_aura_meditation(state: &mut pcgen_core::class_play::ClassPlay) {
    if state
        .psionics
        .divine_mind_aura_meditations
        .last()
        .is_none_or(|s| !meditation_is_open(s))
    {
        return;
    }
    if state.scene.encounter.rage.is_some()
        || AuraContext::is_incapacitated(state, "self", MEDITATION_INTERRUPTED_BY)
    {
        interrupt_aura_meditation(state, "Aura meditation interrupted by incapacity or Rage");
    }
}
pub(crate) fn critical_confirmation_bonus(
    d: &CharacterDraft,
    recipient: &str,
    facts: &mut Vec<String>,
) -> i32 {
    let value = basic_aura_bonus(d, recipient, pcgen_core::magic::DivineMindAura::Conflict);
    if value > 0 {
        facts.push(format!("Divine Mind Conflict aura: +{value} on {recipient}'s critical confirmation only; threat range and damage are unchanged."));
    }
    value
}
/// These traits only answer DR bypass; they are not item enchantments.
pub(crate) fn wounded_weapon_bonus_checked(
    d: &CharacterDraft,
    attacker: &str,
    target: &str,
) -> EngineResult<i32> {
    if basic_aura_bonus(
        d,
        attacker,
        pcgen_core::magic::DivineMindAura::PainAndSuffering,
    ) == 0
    {
        return Ok(0);
    }
    let hp = d.class_play.scene.health.get(target).or_missing(
        "Record the target's actual current/maximum HP to determine wounded-foe aura eligibility",
    )?;
    Ok(i32::from(hp.current < hp.maximum))
}
pub(crate) fn wounded_weapon_bonus(
    d: &CharacterDraft,
    attacker: &str,
    target: &str,
) -> Result<i32, String> {
    wounded_weapon_bonus_checked(d, attacker, target).map_err(Into::into)
}
pub(crate) fn weapon_energy_checked(
    d: &CharacterDraft,
    attacker: &str,
) -> EngineResult<Option<(pcgen_core::magic::Energy, i64)>> {
    let value = basic_aura_bonus(d, attacker, pcgen_core::magic::DivineMindAura::Energy);
    if value == 0 {
        return Ok(None);
    }
    let energy = d
        .class_play
        .psionics
        .divine_mind_auras
        .as_ref()
        .and_then(|state| state.energy)
        .filter(|energy| is_valid_aura_energy(*energy))
        .or_missing("Select this Energy aura activation's cold, electricity or fire type before resolving weapon damage")?;
    Ok(Some((energy, i64::from(value))))
}
pub(crate) fn weapon_energy(
    d: &CharacterDraft,
    attacker: &str,
) -> Result<Option<(pcgen_core::magic::Energy, i64)>, String> {
    weapon_energy_checked(d, attacker).map_err(Into::into)
}
pub(crate) fn justice_attack_bonus(d: &CharacterDraft, attacker: &str, target: &str) -> i32 {
    if !d
        .class_play
        .scene
        .actors
        .get(target)
        .is_some_and(|actor| !actor.allied && !actor.dead)
        || !d.class_play.psionics.justice_attacks.iter().any(|event| {
            event.attacker == target
                && event.target_was_ally
                && event.seconds <= d.class_play.scene.encounter.seconds
        })
    {
        return 0;
    }
    basic_aura_bonus(d, attacker, pcgen_core::magic::DivineMindAura::Justice)
}
pub(crate) fn planar_spell_penetration_checked(
    engine: &Engine,
    d: &CharacterDraft,
    caster: &str,
    target: &str,
) -> EngineResult<i32> {
    let bonus = basic_aura_bonus(d, caster, pcgen_core::magic::DivineMindAura::ThePlanes);
    if bonus == 0
        || !engine
            .magical_creature_type(d, target)
            .engine()?
            .eq_ignore_ascii_case("outsider")
    {
        return Ok(0);
    }
    Ok(bonus)
}
pub(crate) fn planar_spell_penetration(
    engine: &Engine,
    d: &CharacterDraft,
    caster: &str,
    target: &str,
) -> Result<i32, String> {
    planar_spell_penetration_checked(engine, d, caster, target).map_err(Into::into)
}
pub(crate) fn guardian_reduction(d: &CharacterDraft, recipient: &str) -> u32 {
    if recipient == "self" || !crate::psionic_focus::focused(&d.class_play) {
        return 0;
    }
    basic_aura_bonus(d, recipient, pcgen_core::magic::DivineMindAura::Guardian).max(0) as u32
}
pub(crate) fn alignment_save_delta_checked(
    d: &CharacterDraft,
    target: &str,
    source_actor: &str,
    kind: pcgen_core::magic::SaveKind,
) -> EngineResult<i32> {
    use pcgen_core::magic::{DivineMindAura, SaveKind};
    let index = match kind {
        SaveKind::Fortitude => 0,
        SaveKind::Reflex => 1,
        SaveKind::Will => 2,
        SaveKind::None => return Ok(0),
    };
    let law = basic_aura_bonus(d, target, DivineMindAura::Law);
    let chaos = basic_aura_bonus(d, target, DivineMindAura::Chaos);
    if law == 0 && chaos == 0 {
        return Ok(0);
    }
    let alignment = if source_actor == "self" {
        d.alignment.as_str()
    } else {
        let record = d
            .class_play
            .psionics
            .divine_mind_source_alignments
            .get(source_actor)
            .or_missing("Law/Chaos aura saves require the actual source creature's sourced alignment, not the spell descriptor")?;
        reject_missing(
            record.source.trim().is_empty(),
            "Source alignment lacks evidence",
        )?;
        record.alignment.as_str()
    };
    let (axis, _) = axes(alignment)?;
    let amount = (if axis != 1 { law } else { 0 }).max(if axis != -1 { chaos } else { 0 });
    if amount == 0 {
        return Ok(0);
    }
    let baseline = d
        .class_play
        .psionics
        .divine_mind_resistance_baselines
        .get(target)
        .or_missing("Record the recipient's included resistance save components excluding the conditional Law/Chaos aura")?;
    let saves = d
        .class_play
        .scene
        .defenses
        .get(target)
        .or_missing("Register recipient saving throws")?;
    reject_rule(
        baseline.saves != [saves.fortitude, saves.reflex, saves.will]
            || baseline.source.trim().is_empty(),
        "Resistance provenance is stale after a save-total change; record actual current components",
    )?;
    Ok((amount - baseline.included[index] as i32).max(0))
}
pub(crate) fn alignment_save_delta(
    d: &CharacterDraft,
    target: &str,
    source_actor: &str,
    kind: pcgen_core::magic::SaveKind,
) -> Result<i32, String> {
    alignment_save_delta_checked(d, target, source_actor, kind).map_err(Into::into)
}
pub(crate) fn weapon_aura_traits(
    d: &CharacterDraft,
    recipient: &str,
) -> Vec<pcgen_core::combat::WeaponTrait> {
    use pcgen_core::combat::WeaponTrait;
    use pcgen_core::magic::DivineMindAura;
    let mut result = Vec::new();
    if basic_aura_bonus(d, recipient, DivineMindAura::Magic) > 0 {
        result.push(WeaponTrait::Magic);
    }
    // The printed Good/Evil entries name affected allies' weapons.
    if recipient != "self" {
        if basic_aura_bonus(d, recipient, DivineMindAura::Good) > 0 {
            result.push(WeaponTrait::Good);
        }
        if basic_aura_bonus(d, recipient, DivineMindAura::Evil) > 0 {
            result.push(WeaponTrait::Evil);
        }
    }
    result
}
pub(crate) fn time_reflex_delta_checked(d: &CharacterDraft, target: &str) -> EngineResult<i32> {
    let current =
        i32::from(basic_aura_bonus(d, target, pcgen_core::magic::DivineMindAura::Time) > 0);
    if let Some(baseline) = d
        .class_play
        .psionics
        .divine_mind_time_save_baselines
        .get(target)
    {
        reject_input(
            !(0..=1).contains(&baseline.included) || baseline.source.trim().is_empty(),
            "Registered Time-aura save provenance is invalid; record the actual complete total again",
        )?;
        return Ok(current - baseline.included);
    }
    reject_missing(
        current > 0,
        "Record how much Divine Mind Time-aura Reflex bonus is already included in this recipient's registered save total",
    )?;
    Ok(0)
}
pub(crate) fn time_reflex_delta(d: &CharacterDraft, target: &str) -> Result<i32, String> {
    time_reflex_delta_checked(d, target).map_err(Into::into)
}
impl Engine {
    pub fn activate_energy_mantle_resistance_checked(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_action: bool,
    ) -> EngineResult<PlayResult> {
        self.activate_energy_mantle_resistance_from_class_checked(
            d,
            energy,
            source,
            actual_action,
            None,
        )
    }
    pub fn activate_energy_mantle_resistance(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_action: bool,
    ) -> Result<PlayResult, String> {
        self.activate_energy_mantle_resistance_checked(d, energy, source, actual_action)
            .map_err(Into::into)
    }

    pub fn activate_energy_mantle_resistance_from_class_checked(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_action: bool,
        class_choice: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        gate.require_action_available()?;
        gate.require_supernatural_self()?;
        let req_msg =
            "Require acquired Energy mantle, actual native focus and sourced standard-action circumstances";
        let trimmed_source = MantleGate::require_source(source, actual_action, 4000, req_msg)?;
        gate.require_focused(req_msg)?;
        reject_ruling(
            crate::necromancy::negative_levels(&d.class_play, "self") > 0,
            "Resolve source-aware Energy mantle class-level qualification under negative levels before activating it",
        )?;
        let selected = gate.select_source(
            "Energy",
            class_choice,
            &MantleSourceSelection {
                missing_msg: "Acquire an available Energy mantle first",
                ambiguous_msg: "Choose the granting Energy mantle class when multiple sources exist; levels and resistances are not added",
                invalid_choice_msg: "Select an actual available Energy mantle source class",
            },
        )?;
        gate.require_own_turn("Energy mantle activation requires an actual tracked own turn")?;
        let snapshot = MantleGate::evaluate_available(self, d, None)?;
        let wisdom = snapshot
            .stats
            .get("WIS")
            .copied()
            .or_missing("Wisdom unavailable")?;
        let rounds = 3 + (wisdom - 10).div_euclid(2);
        reject_rule(
            rounds <= 0,
            "The printed 3 + Wisdom modifier duration is nonpositive; no minimum duration is invented",
        )?;
        let amount = if selected.class_level >= 10 { 10 } else { 5 };
        let duration = u64::try_from(rounds)
            .ok()
            .and_then(|r| r.checked_mul(6))
            .or_overflow("Duration overflow")?;
        let expires = AuraContext::checked_expiry(
            d.class_play.scene.encounter.seconds,
            duration,
            "Duration overflow",
        )?;
        let mut state = d.class_play.clone();
        MantleGate::spend_focus_and_action(&mut state, ActionCost::Standard)?;
        state
            .psionics
            .energy_mantle_resistance
            .push(pcgen_core::magic::EnergyMantleResistance {
                acquisition: Some(pcgen_core::magic::EnergyMantleSource {
                    class_id: selected.class_id.into(),
                    class_level: selected.class_level,
                    wisdom,
                    mantle_source: selected.acquisition_source,
                }),
                energy,
                amount,
                started: state.scene.encounter.seconds,
                expires,
                source: trimmed_source.into(),
            });
        MantleAuraEngine::finish(state, true, vec![format!("Energy mantle: standard action and focus spent; {energy:?} resistance {amount} for {rounds} rounds, through second {expires}. Uses the highest applicable resistance, not additive stacking. Regaining focus is not required to maintain the timed effect. Source: {source}")])
    }
    pub fn activate_energy_mantle_resistance_from_class(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_action: bool,
        class_choice: Option<&str>,
    ) -> Result<PlayResult, String> {
        self.activate_energy_mantle_resistance_from_class_checked(
            d,
            energy,
            source,
            actual_action,
            class_choice,
        )
        .map_err(Into::into)
    }

    pub fn select_divine_mind_power_checked(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        power: &str,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        let req_msg = "Record a sourced current-build Divine Mind power choice; historical acquisition requires advancement integration";
        reject_rule(!active(d) || d.build_history.is_some(), req_msg)?;
        let trimmed_source = MantleGate::require_source(source, true, 4000, req_msg)?;
        let index = slot.checked_sub(1).or_input("Power slots begin at one")? as usize;
        let acquisition = [5, 6, 8, 10, 12, 14, 16, 18, 20]
            .get(index)
            .copied()
            .or_input("Divine Mind has nine supported known-power slots")?;
        reject_rule(
            d.level_in_class("Divine Mind") < acquisition
                || d.divine_mind_powers.contains_key(&slot)
                || (1..slot).any(|prior| !d.divine_mind_powers.contains_key(&prior))
                || !mantle_granted(d, mantle),
            "Fill acquired known-power slots in order from an actually acquired mantle",
        )?;
        let mantle_record = d
            .divine_mind_mantles
            .iter()
            .find(|(_, r)| r.mantle.eq_ignore_ascii_case(mantle))
            .or_missing("Mantle selection unavailable")?;
        reject_rule(
            *mantle_record.0 > acquisition,
            "This power slot precedes acquisition of the selected mantle",
        )?;
        let (def_id, def_name) = self.find_psionic_power(power).or_input(
            "Select a native psionic power definition; a spell or free-text power is not sufficient",
        )?;
        let list = crate::mantle_catalog::powers(&mantle_record.1.mantle).or_unimpl(
            "This mantle's primary-source native power membership has not yet been transcribed",
        )?;
        let power_level = list
            .iter()
            .find(|(_, name)| def_name.eq_ignore_ascii_case(name))
            .map(|(level, _)| *level)
            .or_input("The native power does not belong to the selected transcribed mantle list")?;
        let (_, _, maximum) = pcgen_core::psionics::divine_mind_power_limits(acquisition);
        let wisdom = crate::feature_resolution::encounter_stats(d)
            .get("WIS")
            .copied()
            .or_missing("Wisdom unavailable")?;
        reject_rule(
            power_level > maximum || wisdom < 10 + power_level as i32,
            "The acquisition slot's maximum power level and actual Wisdom must permit learning this power",
        )?;
        reject_rule(
            d.divine_mind_powers
                .values()
                .any(|r| r.power.eq_ignore_ascii_case(&def_id)),
            "The same power cannot fill two known-power slots through different mantles",
        )?;
        let mut updated = d.clone();
        updated.divine_mind_powers.insert(
            slot,
            pcgen_core::character::DivineMindPower {
                power: def_id,
                mantle: mantle_record.1.mantle.clone(),
                power_level,
                acquisition_class_level: acquisition,
                character_level: d.total_level(),
                source: trimmed_source.into(),
            },
        );
        MantleGate::bump_revision(&mut updated, "Revision overflow")?;
        Ok(updated)
    }
    pub fn select_divine_mind_power(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        power: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        self.select_divine_mind_power_checked(d, slot, mantle, power, source)
            .map_err(Into::into)
    }

    pub fn activate_divine_mind_force_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_action: bool,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        let ctx = MantleAuraEngine::aura_context(d);
        gate.require_action_available()?;
        gate.require_supernatural_self()?;
        let req_msg = "Require the actual acquired active Force aura, native psionic focus and sourced move action";
        let trimmed_source = MantleGate::require_source(source, actual_action, 4000, req_msg)?;
        ctx.require_active_aura("self", pcgen_core::magic::DivineMindAura::Force, req_msg)?;
        gate.require_focused(req_msg)?;
        let turn = gate.require_own_turn("Track the emitter's actual open own turn")?;
        let recipients = d
            .class_play
            .scene
            .actors
            .keys()
            .filter(|a| basic_aura_bonus(d, a, pcgen_core::magic::DivineMindAura::Force) > 0)
            .map(|a| (a.clone(), None))
            .collect();
        let mut state = d.class_play.clone();
        MantleGate::spend_focus_and_action(&mut state, ActionCost::Move)?;
        state
            .psionics
            .divine_mind_force_grants
            .push(pcgen_core::magic::DivineMindForceGrant {
                turn,
                seconds: state.scene.encounter.seconds,
                source: trimmed_source.into(),
                recipients,
            });
        MantleAuraEngine::finish(state, true, vec![format!("Force aura: move action and psionic focus spent. Each captured recipient's next attack ignores incorporeal 50% damage-ignore before the emitter's next own turn; any attack consumes the grant, including a miss or corporeal target. Ordinary concealment and nonmagical weapon immunity remain separate. Source: {source}")])
    }
    pub fn activate_divine_mind_force(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_action: bool,
    ) -> Result<PlayResult, String> {
        self.activate_divine_mind_force_checked(d, source, actual_action)
            .map_err(Into::into)
    }

    pub fn resolve_divine_mind_aura_healing_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        aura: pcgen_core::magic::DivineMindAura,
        started: u64,
        source: &str,
        actual_continuous: bool,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::magic::DivineMindAura::{Creation, NaturalWorld};
        let ctx = MantleAuraEngine::aura_context(d);
        let req_msg = "Confirm an uninterrupted actual Creation/Natural World healing interval, with no intervening injury, restoration or eligibility change requiring earlier event ordering";
        let trimmed_source = MantleGate::require_source(source, actual_continuous, 4000, req_msg)?;
        reject_input(!matches!(aura, Creation | NaturalWorld), req_msg)?;
        ctx.require_active_aura(target, aura, req_msg)?;
        let actor = ctx.actor(target, "Register the healing recipient")?;
        let eligible = match aura {
            Creation => actor.creature_type.eq_ignore_ascii_case("construct"),
            NaturalWorld => ["animal", "plant", "fey"]
                .iter()
                .any(|k| actor.creature_type.eq_ignore_ascii_case(k)),
            _ => false,
        };
        reject_rule(
            !eligible || actor.dead,
            "Creation heals constructs; Natural World heals animals, plants and fey. Neither restores dead or destroyed creatures",
        )?;
        reject_ruling(
            actor.body == pcgen_core::class_play::TargetBody::LivingConstruct,
            "Living-construct healing modifiers need their own source-resolved treatment",
        )?;
        let activation = ctx.active_state("No aura activation")?;
        let now = d.class_play.scene.encounter.seconds;
        reject_rule(
            started < activation.seconds || started > now,
            "The continuous healing interval must begin within the current aura activation and not in the future",
        )?;
        let interval = match ctx.divine_mind_level() {
            17.. => 6,
            10..=16 => 60,
            5..=9 => 600,
            _ => 3600,
        };
        let points = (now - started) / interval;
        reject_rule(points == 0, "No full healing interval has elapsed")?;
        let through = started + points * interval;
        reject_rule(
            d.class_play
                .psionics
                .divine_mind_aura_healing
                .iter()
                .any(|r| {
                    r.target == target
                        && r.aura == aura
                        && started < r.through
                        && r.started < through
                }),
            "This recipient's aura-healing interval overlaps a previously settled interval",
        )?;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        let heal = i64::try_from(points)
            .ok()
            .or_overflow("Healing amount overflow")?;
        crate::encounter_health::apply_healing(&mut state, target, heal, false, &mut facts)
            .engine()?;
        state
            .psionics
            .divine_mind_aura_healing
            .push(pcgen_core::magic::DivineMindAuraHealing {
                target: target.into(),
                aura,
                started,
                through,
                interval,
                points,
                source: trimmed_source.into(),
            });
        facts.push(format!("{aura:?} heals {target}: {points} complete intervals of {interval} seconds, {started} through {through}; HP capped at actual maximum. Allegiance is irrelevant. Partial remaining time is not consumed. This records sourced continuous exposure, not a new action, resurrection or automatic movement history. Source: {source}"));
        MantleAuraEngine::finish(state, true, facts)
    }
    pub fn resolve_divine_mind_aura_healing(
        &self,
        d: &CharacterDraft,
        target: &str,
        aura: pcgen_core::magic::DivineMindAura,
        started: u64,
        source: &str,
        actual_continuous: bool,
    ) -> Result<PlayResult, String> {
        self.resolve_divine_mind_aura_healing_checked(
            d,
            target,
            aura,
            started,
            source,
            actual_continuous,
        )
        .map_err(Into::into)
    }

    pub fn select_divine_mind_aura_energy_checked(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_activation: bool,
    ) -> EngineResult<PlayResult> {
        let ctx = MantleAuraEngine::aura_context(d);
        let req_msg = "Require an actual active acquired Energy aura and a sourced cold, electricity or fire choice at activation";
        let trimmed_source = MantleGate::require_source(source, actual_activation, 4000, req_msg)?;
        reject_input(!is_valid_aura_energy(energy), req_msg)?;
        ctx.require_active_aura("self", pcgen_core::magic::DivineMindAura::Energy, req_msg)?;
        let aura = ctx.active_state("No aura activation")?;
        reject_rule(
            aura.seconds != d.class_play.scene.encounter.seconds || aura.energy.is_some(),
            "Choose energy once at this aura's activation second; changing energy requires a new legal aura activation",
        )?;
        let mut state = d.class_play.clone();
        let stored = state
            .psionics
            .divine_mind_auras
            .as_mut()
            .or_rule("Aura disappeared")?;
        stored.energy = Some(energy);
        stored.energy_source = Some(trimmed_source.into());
        MantleAuraEngine::finish(state, true, vec![format!("Energy aura activation selects {energy:?}, +{} energy damage per wielded weapon hit. The existing activation pays its action or meditation; this choice spends no additional action. Choice source: {source}", 1 + d.level_in_class("Divine Mind").min(20) / 5)])
    }
    pub fn select_divine_mind_aura_energy(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_activation: bool,
    ) -> Result<PlayResult, String> {
        self.select_divine_mind_aura_energy_checked(d, energy, source, actual_activation)
            .map_err(Into::into)
    }

    pub fn record_divine_mind_source_alignment_checked(
        &self,
        d: &CharacterDraft,
        actor: &str,
        alignment: &str,
        source: &str,
        actual: bool,
    ) -> EngineResult<PlayResult> {
        axes(alignment)?;
        let req_msg = "Record an actual registered source creature's alignment and evidence; self uses the character alignment";
        let trimmed_source = MantleGate::require_source(source, actual, 4000, req_msg)?;
        reject_missing(
            actor == "self" || !d.class_play.scene.actors.contains_key(actor),
            req_msg,
        )?;
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_source_alignments.insert(
            actor.into(),
            pcgen_core::magic::DivineMindSourceAlignment {
                alignment: alignment.trim().into(),
                source: trimmed_source.into(),
                seconds: state.scene.encounter.seconds,
            },
        );
        MantleAuraEngine::finish(state, true, vec![format!("Actual source creature {actor} alignment {alignment} recorded for conditional saves. No alignment or spell descriptor changed. Source: {source}")])
    }
    pub fn record_divine_mind_source_alignment(
        &self,
        d: &CharacterDraft,
        actor: &str,
        alignment: &str,
        source: &str,
        actual: bool,
    ) -> Result<PlayResult, String> {
        self.record_divine_mind_source_alignment_checked(d, actor, alignment, source, actual)
            .map_err(Into::into)
    }

    pub fn record_divine_mind_resistance_baseline_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: [u32; 3],
        source: &str,
        conditional_excluded: bool,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Record actual included Fortitude/Reflex/Will resistance components and confirm conditional aura bonuses are excluded";
        let trimmed_source =
            MantleGate::require_source(source, conditional_excluded, 4000, req_msg)?;
        reject_input(included.iter().any(|v| *v > 100), req_msg)?;
        let saves = d
            .class_play
            .scene
            .defenses
            .get(target)
            .or_missing("Register recipient complete saves first")?;
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_resistance_baselines.insert(
            target.into(),
            pcgen_core::magic::DivineMindResistanceBaseline {
                included,
                saves: [saves.fortitude, saves.reflex, saves.will],
                source: trimmed_source.into(),
            },
        );
        MantleAuraEngine::finish(state, true, vec![format!("Recipient {target} resistance components {included:?} bound to current complete saves; Law/Chaos conditional bonuses are excluded. Source: {source}")])
    }
    pub fn record_divine_mind_resistance_baseline(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: [u32; 3],
        source: &str,
        conditional_excluded: bool,
    ) -> Result<PlayResult, String> {
        self.record_divine_mind_resistance_baseline_checked(
            d,
            target,
            included,
            source,
            conditional_excluded,
        )
        .map_err(Into::into)
    }

    /// Conditional untyped aura saves never enter unconditional save totals.
    pub(crate) fn divine_mind_effect_save_bonus_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: pcgen_core::magic::SaveKind,
    ) -> EngineResult<i32> {
        if save == pcgen_core::magic::SaveKind::None {
            return Ok(0);
        }
        let life = if target == "self" {
            0
        } else {
            basic_aura_bonus(d, target, pcgen_core::magic::DivineMindAura::Life)
        };
        let mental = basic_aura_bonus(d, target, pcgen_core::magic::DivineMindAura::MentalPower);
        if life == 0 && mental == 0 {
            return Ok(0);
        }
        let def = AuraContext::find_spell(
            self,
            spell,
            "Life/Mental Power aura requires native effect descriptors before conditional saves",
        )?;
        let death = def
            .descriptors
            .iter()
            .any(|desc| desc.eq_ignore_ascii_case("Death"));
        let mind = def.school.eq_ignore_ascii_case("Enchantment")
            || def
                .descriptors
                .iter()
                .any(|desc| desc.eq_ignore_ascii_case("Mind-Affecting"));
        Ok((if death { life } else { 0 }) + (if mind { mental } else { 0 }))
    }
    pub(crate) fn divine_mind_effect_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: pcgen_core::magic::SaveKind,
    ) -> Result<i32, String> {
        self.divine_mind_effect_save_bonus_checked(d, target, spell, save)
            .map_err(Into::into)
    }

    pub fn record_divine_mind_grace_baseline_checked(
        &self,
        d: &CharacterDraft,
        included: i32,
        source: &str,
        actual_total: bool,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Record the single same-named Divine Grace contribution already included in all three registered self save totals, with actual source evidence";
        let trimmed_source = MantleGate::require_source(source, actual_total, 4000, req_msg)?;
        reject_rule(
            d.level_in_class("Divine Mind") < 4
                || !(0..=500).contains(&included)
                || !d.class_play.scene.defenses.contains_key("self"),
            req_msg,
        )?;
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_grace_baseline = Some((included, trimmed_source.into()));
        MantleAuraEngine::finish(state, true, vec![format!("Complete registered self saves include Divine Grace +{included} once across its class grants. Current eligibility replaces that amount; update this provenance whenever the entered save totals change. Source: {source}")])
    }
    pub fn record_divine_mind_grace_baseline(
        &self,
        d: &CharacterDraft,
        included: i32,
        source: &str,
        actual_total: bool,
    ) -> Result<PlayResult, String> {
        self.record_divine_mind_grace_baseline_checked(d, included, source, actual_total)
            .map_err(Into::into)
    }

    pub fn record_divine_mind_fall_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_gross_violation: bool,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Record an actual gross violation of the Divine Mind deity's ethics and bounded source evidence";
        let trimmed_source =
            MantleGate::require_source(source, actual_gross_violation, 4000, req_msg)?;
        reject_rule(
            d.level_in_class("Divine Mind") == 0
                || d.class_play.psionics.divine_mind_fall.is_some(),
            req_msg,
        )?;
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_fall = Some(pcgen_core::magic::DivineMindFall {
            seconds: state.scene.encounter.seconds,
            source: trimmed_source.into(),
        });
        interrupt_aura_meditation(&mut state, "Gross violation removed Divine Mind abilities");
        MantleAuraEngine::finish(state, true, vec![format!("Divine Mind powers, abilities and further advancement lost pending appropriate atonement. Base statistics and weapon/armor/shield proficiencies remain; recorded choices are preserved. Source: {source}")])
    }
    pub fn record_divine_mind_fall(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_gross_violation: bool,
    ) -> Result<PlayResult, String> {
        self.record_divine_mind_fall_checked(d, source, actual_gross_violation)
            .map_err(Into::into)
    }

    pub fn record_divine_mind_atonement_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_completed_atonement: bool,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Record actual completed appropriate atonement and its source; no ritual casting is granted";
        let trimmed_source =
            MantleGate::require_source(source, actual_completed_atonement, 4000, req_msg)?;
        reject_rule(d.level_in_class("Divine Mind") == 0, req_msg)?;
        let patron = d
            .divine_mind_patron
            .as_ref()
            .or_missing("Record the actual Divine Mind patron")?;
        reject_rule(
            !compatible(&d.alignment, &patron.deity_alignment)?,
            "Restore alignment compatibility with the patron before recording atonement",
        )?;
        let mut state = d.class_play.clone();
        let fall = state
            .psionics
            .divine_mind_fall
            .take()
            .or_rule("No recorded Divine Mind violation awaits atonement")?;
        state
            .psionics
            .divine_mind_atonements
            .push(pcgen_core::magic::DivineMindAtonement {
                fall,
                seconds: state.scene.encounter.seconds,
                source: trimmed_source.into(),
            });
        MantleAuraEngine::finish(state, true, vec!["Appropriate Divine Mind atonement recorded; eligibility restored. This does not cast Atonement, refund spent resources or complete an interrupted meditation.".into()])
    }
    pub fn record_divine_mind_atonement(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_completed_atonement: bool,
    ) -> Result<PlayResult, String> {
        self.record_divine_mind_atonement_checked(d, source, actual_completed_atonement)
            .map_err(Into::into)
    }

    pub fn record_divine_mind_time_save_baseline_checked(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: i32,
        source: &str,
        actual_total: bool,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Record an actual registered recipient/save total, its included Time-aura Reflex contribution (0 or 1) and source";
        let trimmed_source = MantleGate::require_source(source, actual_total, 4000, req_msg)?;
        reject_rule(
            !active(d)
                || !(0..=1).contains(&included)
                || !d.class_play.scene.actors.contains_key(target)
                || !d.class_play.scene.defenses.contains_key(target),
            req_msg,
        )?;
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_time_save_baselines.insert(
            target.into(),
            pcgen_core::magic::DivineMindTimeSaveBaseline {
                included,
                seconds: state.scene.encounter.seconds,
                source: trimmed_source.into(),
            },
        );
        MantleAuraEngine::finish(state, true, vec![format!("Registered Reflex total for {target} includes {included} from Divine Mind Time aura. Current eligibility replaces this amount; re-record whenever the entered complete Reflex total changes. Source: {source}")])
    }
    pub fn record_divine_mind_time_save_baseline(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: i32,
        source: &str,
        actual_total: bool,
    ) -> Result<PlayResult, String> {
        self.record_divine_mind_time_save_baseline_checked(
            d,
            target,
            included,
            source,
            actual_total,
        )
        .map_err(Into::into)
    }
    /// Actual external actor totals are sourced; native morale replacement and
    /// the attack die determine contact before ordinary native hit reactions.
    pub fn resolve_divine_mind_ally_weapon_attack_checked(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindAllyWeaponAttack,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::magic::DivineMindAura::*;
        let req_msg = "Record one unique actual weapon attack with bounded complete totals, actual morale provenance, confirmed critical multiplier and source evidence";
        let trimmed_source =
            MantleGate::require_source(&r.source, r.actual_context, 4000, req_msg)?;
        MantleGate::require_bounded_text(&r.event, 200, req_msg)?;
        MantleGate::require_d20(r.die, req_msg)?;
        reject_input(
            !active(d)
                || !(1..=5).contains(&r.critical_multiplier)
                || r.included_pain_bonus > 1
                || r.included_justice_bonus > 100
                || !(-500..=500).contains(&r.attack_bonus)
                || !(-500..=500).contains(&r.armor_class)
                || [
                    r.included_attack_morale,
                    r.other_attack_morale,
                    r.included_defense_morale,
                    r.other_defense_morale,
                    r.included_damage_morale,
                    r.other_damage_morale,
                ]
                .iter()
                .any(|v| *v > 100)
                || d.class_play
                    .psionics
                    .divine_mind_ally_attacks
                    .contains_key(&r.event)
                || d.class_play
                    .combat
                    .tactics
                    .incoming_weapon_hits
                    .contains_key(&r.event)
                || d.class_play
                    .combat
                    .tactics
                    .deflected_attacks
                    .contains(&r.event)
                || r.attacker == r.target,
            req_msg,
        )?;
        let ctx = MantleAuraEngine::aura_context(d);
        let attacker = ctx.actor(&r.attacker, "Register the actual attacker")?;
        let target = ctx.actor(&r.target, "Register the actual defender")?;
        reject_rule(
            r.attacker == "self" || !attacker.allied || attacker.dead || attacker.unconscious || target.dead,
            "Use another registered conscious allied attacker and a living defender; self attacks have their own native resolver",
        )?;
        ctx.require_same_plane(&r.attacker, &r.target)?;
        reject_input(
            !r.traits.iter().any(|k| {
                matches!(
                    k,
                    pcgen_core::combat::WeaponTrait::Bludgeoning
                        | pcgen_core::combat::WeaponTrait::Piercing
                        | pcgen_core::combat::WeaponTrait::Slashing
                )
            }),
            "Record the actual physical weapon damage types",
        )?;
        reject_rule(
            r.critical_multiplier > 1
                && crate::combat::immune(
                    &d.class_play,
                    &r.target,
                    pcgen_core::class_play::BodyImmunity::CriticalHits,
                ),
            "A critical-immune defender cannot supply a multiplied weapon-damage morale contribution",
        )?;
        let aura = basic_aura_bonus(d, &r.attacker, Attack) as u32;
        let courage = crate::bard::courage_bonus(d, &r.attacker).max(0) as u32;
        let attack_morale = aura.max(courage).max(r.other_attack_morale);
        let defense_morale =
            (basic_aura_bonus(d, &r.target, Defense) as u32).max(r.other_defense_morale);
        let damage_morale = aura.max(courage).max(r.other_damage_morale);
        let justice_bonus = justice_attack_bonus(d, &r.attacker, &r.target);
        let attack_total = r.die as i32 + r.attack_bonus - r.included_attack_morale as i32
            + attack_morale as i32
            - r.included_justice_bonus as i32
            + justice_bonus;
        let ac = r.armor_class - r.included_defense_morale as i32 + defense_morale as i32;
        let hit = r.die == 20 || r.die != 1 && attack_total >= ac;
        let energy = if hit && r.wielded_weapon {
            weapon_energy_checked(d, &r.attacker)?
        } else {
            None
        };
        let pain_bonus = wounded_weapon_bonus_checked(d, &r.attacker, &r.target)?;
        let adjustment = (damage_morale as i32 - r.included_damage_morale as i32 + pain_bonus
            - r.included_pain_bonus as i32)
            * r.critical_multiplier as i32;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        if hit {
            let result = self
                .record_incoming_weapon_hit(
                    d,
                    crate::mounted_combat::IncomingWeaponHitRequest {
                        id: &r.event,
                        attacker: &r.attacker,
                        target: &r.target,
                        attack_total,
                        source: r.weapon_source,
                        traits: r.traits.clone(),
                    },
                )
                .engine()?;
            state = result.state;
            facts.extend(result.facts);
            state.revision = d.class_play.revision;
        } else {
            crate::combat::note_confusion_attack(d, &mut state, &r.attacker, &r.target);
        }
        state.psionics.divine_mind_ally_attacks.insert(
            r.event.clone(),
            pcgen_core::magic::DivineMindAllyWeaponOutcome {
                energy,
                justice_bonus,
                pain_bonus,
                event: r.event.clone(),
                attacker: r.attacker.clone(),
                target: r.target.clone(),
                seconds: state.scene.encounter.seconds,
                die: r.die,
                attack_total,
                armor_class: ac,
                attack_morale,
                defense_morale,
                damage_adjustment: adjustment,
                critical_multiplier: r.critical_multiplier,
                hit,
                source: trimmed_source.into(),
            },
        );
        facts.push(format!("Ally attack {}: total {attack_total} vs AC {ac}, hit {hit}. Current attack/defense morale {attack_morale}/{defense_morale}; Justice +{justice_bonus}; frozen weapon-damage morale/Pain adjustment {adjustment} (Pain +{pain_bonus}) (critical multiplier {}). Natural 1 misses and 20 hits. Ordinary action, reach, concealment and critical confirmation are sourced external facts; hit reactions and damage resolve separately. Source: {}", r.event, r.critical_multiplier, r.source));
        MantleAuraEngine::finish(state, hit, facts)
    }
    pub fn resolve_divine_mind_ally_weapon_attack(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindAllyWeaponAttack,
    ) -> Result<PlayResult, String> {
        self.resolve_divine_mind_ally_weapon_attack_checked(d, r)
            .map_err(Into::into)
    }

    pub fn resolve_divine_mind_ally_perception_checked(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindAllyPerception,
    ) -> EngineResult<PlayResult> {
        use pcgen_core::magic::DivineMindPerceptionCheck::*;
        let req_msg = "Record a unique actual allied Initiative/Listen/Spot check with a d20, complete modifier, included/other morale and source; initiative has no DC";
        let trimmed_source =
            MantleGate::require_source(&r.source, r.actual_context, 4000, req_msg)?;
        MantleGate::require_bounded_text(&r.event, 200, req_msg)?;
        MantleGate::require_d20(r.die, req_msg)?;
        reject_input(
            !active(d)
                || d.class_play
                    .psionics
                    .divine_mind_perception_checks
                    .contains_key(&r.event)
                || !(-500..=500).contains(&r.modifier)
                || r.included_morale > 100
                || r.other_morale > 100
                || r.included_time_bonus > 2
                || r.kind != Initiative && r.included_time_bonus != 0
                || r.dc.is_some_and(|dc| !(-1000..=1000).contains(&dc))
                || r.kind == Initiative && r.dc.is_some(),
            req_msg,
        )?;
        MantleAuraEngine::aura_context(d).require_actor_eligible(
            &r.actor,
            &ALLY_CONSCIOUS_SPEC,
            "Register the actual checking ally",
            "Use another registered conscious ally; self checks use the native derived character totals",
        )?;
        let aura =
            basic_aura_bonus(d, &r.actor, pcgen_core::magic::DivineMindAura::Perception) as u32;
        let applied = aura.max(r.other_morale);
        let time_bonus = if r.kind == Initiative {
            basic_aura_bonus(d, &r.actor, pcgen_core::magic::DivineMindAura::Time)
        } else {
            0
        };
        let total = r.die as i32 + r.modifier - r.included_morale as i32 + applied as i32
            - r.included_time_bonus as i32
            + time_bonus;
        let sensory_failure = match r.kind {
            Listen => {
                AuraContext::has_any_condition(&d.class_play, &r.actor, &["deaf", "deafened"])
            }
            Spot => AuraContext::has_any_condition(&d.class_play, &r.actor, &["blind", "blinded"]),
            Initiative => false,
        };
        let passed = if sensory_failure {
            Some(false)
        } else {
            r.dc.map(|dc| total >= dc)
        };
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_perception_checks.insert(
            r.event.clone(),
            pcgen_core::magic::DivineMindPerceptionOutcome {
                time_bonus,
                included_time_bonus: r.included_time_bonus,
                actor: r.actor.clone(),
                kind: r.kind,
                seconds: state.scene.encounter.seconds,
                die: r.die,
                supplied_modifier: r.modifier,
                included_morale: r.included_morale,
                aura_morale: aura,
                applied_morale: applied,
                total,
                dc: r.dc,
                passed,
                sensory_failure,
                source: trimmed_source.into(),
            },
        );
        MantleAuraEngine::finish(state, passed.unwrap_or(true), vec![format!("Time-aura initiative contribution: current {time_bonus}, already included {}; separate from morale and unchanged mantle-granted initiative bonuses.", r.included_time_bonus), format!("Allied {:?} {}: d20 {} + modifier {} - included morale {} + current highest morale {} = {total}; DC {:?}, passed {passed:?}, ordinary sensory failure {sensory_failure}. Natural 1/20 do not automatically decide skill or initiative checks. Initiative ordering, opposed-check ties and observation consequences remain separate. Source: {}", r.kind, r.event, r.die, r.modifier, r.included_morale, applied, r.dc, r.source)])
    }
    pub fn resolve_divine_mind_ally_perception(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindAllyPerception,
    ) -> Result<PlayResult, String> {
        self.resolve_divine_mind_ally_perception_checked(d, r)
            .map_err(Into::into)
    }

    pub fn resolve_divine_mind_knowledge_checked(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
    ) -> EngineResult<PlayResult> {
        self.resolve_mantle_knowledge_checked(d, r)
    }
    pub fn resolve_divine_mind_knowledge(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
    ) -> Result<PlayResult, String> {
        self.resolve_divine_mind_knowledge_checked(d, r)
            .map_err(Into::into)
    }

    pub fn resolve_mantle_knowledge_checked(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
    ) -> EngineResult<PlayResult> {
        self.resolve_mantle_knowledge_with_fate_checked(d, r, None)
    }
    pub fn resolve_mantle_knowledge(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
    ) -> Result<PlayResult, String> {
        self.resolve_mantle_knowledge_checked(d, r)
            .map_err(Into::into)
    }

    pub fn resolve_mantle_knowledge_with_fate_checked(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
        fate_class: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Record an actual stable lore question, valid die/DC, actual ranks/modifier provenance and bounded source evidence";
        let trimmed_source =
            MantleGate::require_source(&r.source, r.actual_context, 4000, req_msg)?;
        MantleGate::require_bounded_text(&r.question, 1000, req_msg)?;
        MantleGate::require_d20(r.die, req_msg)?;
        reject_input(
            !(0..=1000).contains(&r.dc)
                || !r.actual_ranks.is_finite()
                || !(0.0..=1000.0).contains(&r.actual_ranks)
                || !(-500..=500).contains(&r.modifier)
                || r.included_aura > 100,
            req_msg,
        )?;
        let ctx = MantleAuraEngine::aura_context(d);
        let gate = MantleAuraEngine::gate(d);
        ctx.require_actor_eligible(
            &r.actor,
            &SELF_OR_ALLY_CONSCIOUS_SPEC,
            "Register the actual checking creature",
            "Require a conscious self or registered allied creature for this Knowledge check",
        )?;
        let skill = AuraContext::find_skill(self, &r.skill, "Choose a native Knowledge subskill")?;
        reject_input(
            !AuraContext::is_knowledge_skill(skill),
            "This operation resolves Knowledge subskills only",
        )?;
        let key = serde_json::to_string(&(
            r.actor.as_str(),
            skill.id.as_str(),
            r.question.trim().to_ascii_lowercase(),
        ))
        .map_err(|e| EngineError::rule_failure(e.to_string()))?;
        reject_rule(
            d.class_play.psionics.divine_mind_knowledge_checks.contains_key(&key),
            "This creature already checked this lore question in this field; thinking again does not permit a retry",
        )?;
        let ranks = if r.actor == "self" {
            d.skills
                .iter()
                .find(|(n, _)| {
                    n.eq_ignore_ascii_case(&skill.id) || n.eq_ignore_ascii_case(&skill.name)
                })
                .map_or(0.0, |(_, ranks)| *ranks)
        } else {
            r.actual_ranks
        };
        let mut check_context = d.clone();
        let fate_mantle_bonus = if let Some(class) = fate_class {
            reject_rule(
                r.actor != "self" || r.spend_knowledge_focus,
                "Fate applies to its owner's actual Knowledge check; one focus cannot pay both Knowledge and Fate",
            )?;
            gate.require_action_available()?;
            crate::fate_granted::consume_checked(
                d,
                &mut check_context.class_play,
                class,
                &format!("knowledge:{key}"),
                r.die,
                &r.source,
            )?
        } else {
            0
        };
        let mantle_sources = if r.actor == "self" && knowledge_mantle_trained(d) {
            gate.granted_sources("Knowledge")
                .into_iter()
                .map(|src| pcgen_core::magic::KnowledgeMantleSource {
                    class_id: src.class_id.into(),
                    acquisition_source: src.acquisition_source,
                })
                .collect()
        } else {
            Vec::new()
        };
        let focus_bonus = if r.spend_knowledge_focus {
            reject_rule(
                r.actor != "self" || !knowledge_mantle_trained(d),
                "Only self with acquired Knowledge mantle and actual focus can expend that focus for this Knowledge check",
            )?;
            gate.require_action_available()?;
            gate.require_supernatural_self()?;
            check_context.class_play.psionics.psionic_focus = None;
            5
        } else {
            0
        };
        let trained_mantle = r.actor == "self" && knowledge_mantle_trained(&check_context);
        reject_rule(
            !ranks.is_finite() || ranks < 0.0 || ranks < 1.0 && r.dc > 10 && !trained_mantle,
            "Untrained Knowledge permits only DC 10 or lower unless self has the active focused Knowledge mantle training grant; the aura alone does not grant training",
        )?;
        let aura = basic_aura_bonus(
            &check_context,
            &r.actor,
            pcgen_core::magic::DivineMindAura::Knowledge,
        );
        let total = if r.actor == "self" {
            self.skill_check_total_with_common_knowledge(
                &check_context,
                &skill.name,
                Some(r.die),
                true,
                r.dc <= 10,
            )
            .engine()?
        } else {
            i64::from(r.die) + i64::from(r.modifier) - i64::from(r.included_aura) + i64::from(aura)
        };
        let total = total
            .checked_add(i64::from(focus_bonus))
            .and_then(|v| v.checked_add(i64::from(fate_mantle_bonus)))
            .or_overflow("Knowledge check bonus overflow")?;
        let passed = total >= i64::from(r.dc);
        let mut state = check_context.class_play;
        state.psionics.divine_mind_knowledge_checks.insert(
            key,
            pcgen_core::magic::DivineMindKnowledgeOutcome {
                mantle_sources,
                focus_bonus,
                fate_mantle_bonus,
                question: r.question.trim().into(),
                actor: r.actor.clone(),
                skill: skill.name.clone(),
                seconds: state.scene.encounter.seconds,
                ranks,
                die: r.die,
                dc: r.dc,
                total,
                aura,
                passed,
                source: trimmed_source.into(),
            },
        );
        MantleAuraEngine::finish(state, passed, vec![format!("{} Knowledge {} for question {}: d20 {}, actual ranks {ranks}, total {total} vs DC {}, passed {passed}; aura {aura}; Knowledge focus bonus {focus_bonus}; Fate granted bonus {fate_mantle_bonus}. No extra ranks, automatic lore discovery or retry granted; natural 1/20 do not decide skill checks. Source: {}", r.actor, skill.name, r.question, r.die, r.dc, r.source)])
    }
    pub fn resolve_mantle_knowledge_with_fate(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
        fate_class: Option<&str>,
    ) -> Result<PlayResult, String> {
        self.resolve_mantle_knowledge_with_fate_checked(d, r, fate_class)
            .map_err(Into::into)
    }

    pub fn feint_with_deception_aura_checked(
        &self,
        d: &CharacterDraft,
        req: DeceptionAuraFeintRequest<'_>,
    ) -> EngineResult<PlayResult> {
        self.feint_with_deception_aura_action_checked(d, req, None)
    }
    pub fn feint_with_deception_aura(
        &self,
        d: &CharacterDraft,
        req: DeceptionAuraFeintRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.feint_with_deception_aura_checked(d, req)
            .map_err(Into::into)
    }

    pub fn feint_with_deception_aura_action_checked(
        &self,
        d: &CharacterDraft,
        req: DeceptionAuraFeintRequest<'_>,
        requested_action: Option<&str>,
    ) -> EngineResult<PlayResult> {
        let DeceptionAuraFeintRequest {
            target,
            die,
            opposed_die,
            spend_focus,
            source,
            actual_context,
        } = req;
        let gate = MantleAuraEngine::gate(d);
        let ctx = MantleAuraEngine::aura_context(d);
        gate.require_action_available()?;
        gate.require_attention()?;
        let req_msg =
            "Require an actual native Deception aura, two opposed d20s and sourced feint circumstances";
        MantleGate::require_source(source, actual_context, 4000, req_msg)?;
        MantleGate::require_d20(die, req_msg)?;
        MantleGate::require_d20(opposed_die, req_msg)?;
        ctx.require_active_aura(
            "self",
            pcgen_core::magic::DivineMindAura::Deception,
            req_msg,
        )?;
        let origin = ctx.actor("self", "Register self")?;
        let victim = ctx.actor(target, "Register feint target")?;
        ctx.require_same_plane("self", target)?;
        reject_rule(
            target == "self"
                || victim.dead
                || crate::targeting::distance(origin, victim) > origin.touch_reach_feet
                || !AuraContext::has_line_of_effect(victim.path),
            "Feint requires another accessible creature within actual melee reach",
        )?;
        let combat = d
            .class_play
            .scene
            .encounter
            .combat
            .get(target)
            .or_missing("Register actual target Intelligence, Sense Motive and BAB")?;
        reject_rule(
            combat.intelligence == 0,
            "A nonintelligent creature cannot be feinted",
        )?;
        let penalty = if combat.intelligence <= 2 {
            8
        } else if !victim.creature_type.eq_ignore_ascii_case("humanoid") {
            4
        } else {
            0
        };
        let (bluff, favored) = self
            .favored_enemy_skill_check(d, target, "Bluff", die)
            .engine()?;
        let total = bluff + 2 - i64::from(penalty);
        let modifier = total - i64::from(die);
        let other = combat.sense_motive + combat.base_attack_bonus;
        let opposed = i64::from(opposed_die) + i64::from(other);
        reject_ruling(
            total == opposed && modifier == i64::from(other),
            "Equal opposed totals and modifiers require rerolling both dice for this feint",
        )?;
        let passed = total > opposed || total == opposed && modifier > i64::from(other);
        let improved = self.pack().entities.iter().any(|entry| {
            entry.name.eq_ignore_ascii_case("Improved Feint")
                && crate::effects::ability_matches_draft(self.pack(), d, entry)
        });
        let best = if !spend_focus && improved && d.level_in_class("Beguiler") >= 6 {
            "swift"
        } else if spend_focus || improved || d.level_in_class("Beguiler") >= 6 {
            "move"
        } else {
            "standard"
        };
        let action =
            crate::feature_resolution::choose_feint_action(best, requested_action).engine()?;
        reject_rule(
            spend_focus && action != "move",
            "The explicit Deception focus alternative requires its granted move action; omit focus expenditure to use another feint action",
        )?;
        let mut state = d.class_play.clone();
        crate::psionic_focus::refresh(&mut state);
        if spend_focus {
            MantleGate::require_focused_state(
                &state,
                "Deception's move-action alternative requires actual native focus",
            )?;
            gate.require_supernatural_self()?;
            MantleGate::spend_focus_and_action(&mut state, ActionCost::Move)?;
        } else {
            let cost = match action {
                "swift" => ActionCost::Swift,
                "move" => ActionCost::Move,
                _ => ActionCost::Standard,
            };
            MantleGate::spend_action(&mut state, cost)?;
        }
        if passed {
            crate::feature_resolution::record_feint(
                &mut state,
                target,
                d.level_in_class("Beguiler") >= 2,
            )
            .engine()?;
        }
        MantleAuraEngine::finish(state, passed, vec![format!("Deception feint: Bluff {total} including +2 aura, source-qualified Favored Enemy +{favored} and -{penalty} creature penalty vs Sense Motive + BAB {opposed}, passed {passed}. {action} action spent; focus spent {spend_focus}. Success binds existing next-melee Dexterity denial, with Surprise Casting spell eligibility at actual Beguiler 2; no attack or damage is created. Source: {source}")])
    }
    pub fn feint_with_deception_aura_action(
        &self,
        d: &CharacterDraft,
        req: DeceptionAuraFeintRequest<'_>,
        requested_action: Option<&str>,
    ) -> Result<PlayResult, String> {
        self.feint_with_deception_aura_action_checked(d, req, requested_action)
            .map_err(Into::into)
    }

    fn validate_physical_power_request(
        d: &CharacterDraft,
        r: &pcgen_core::magic::PhysicalPowerCheckRequest,
        freedom_class: Option<&str>,
    ) -> EngineResult<()> {
        reject_rule(
            freedom_class.is_some() && !r.spend_freedom_focus,
            "A Freedom source selection requires actual focus expenditure on this check",
        )?;
        let req_msg = "Record one actual opposed Strength/grapple event, complete modifiers, included aura, tie-breaking scores and source evidence";
        MantleGate::require_source(&r.source, r.actual_context, 4000, req_msg)?;
        MantleGate::require_bounded_text(&r.event, 200, req_msg)?;
        MantleGate::require_d20(r.die, req_msg)?;
        MantleGate::require_d20(r.opposed_die, req_msg)?;
        reject_input(
            d.class_play
                .psionics
                .physical_power_checks
                .contains_key(&r.event)
                || !(-500..=500).contains(&r.modifier)
                || !(-500..=500).contains(&r.opposing_modifier)
                || r.included_aura > 100
                || r.resist_bull_rush && (r.grapple || r.escape_artist || r.resist_or_escape)
                || ![0, 4].contains(&r.included_earth)
                || r.included_earth > 0 && (!r.resist_bull_rush || r.actor != "self")
                || r.escape_artist && (r.grapple || !r.resist_or_escape || r.included_aura != 0)
                || r.included_freedom > 7
                || (!(r.grapple || r.escape_artist) || !r.resist_or_escape)
                    && r.included_freedom != 0
                || !r.grapple
                    && !r.escape_artist
                    && (!(1..=500).contains(&r.strength)
                        || !(1..=500).contains(&r.opposing_strength)),
            req_msg,
        )?;
        let ctx = MantleAuraEngine::aura_context(d);
        let actor = ctx.actor(&r.actor, "Register the checking creature")?;
        let opponent = ctx.actor(&r.opponent, "Register the opponent")?;
        reject_rule(
            r.actor == r.opponent
                || actor.dead
                || actor.unconscious
                || opponent.dead
                || r.actor != "self" && !actor.allied,
            "Require a capable self/ally and a separate actual opponent",
        )?;
        if r.execute_pin_escape {
            reject_rule(
                !r.escape_artist || r.actor != "self" || opponent.unconscious,
                "Native pin escape currently requires self using Escape Artist against a conscious opponent; other checks remain check-only",
            )?;
            let gate = MantleAuraEngine::gate(d);
            gate.require_action_available()?;
            ctx.require_same_plane(&r.actor, &r.opponent)?;
            reject_rule(
                crate::spirit_form::incorporeal(&d.class_play, "self")
                    || !d.class_play.scene.encounter.conditions.iter().any(|c| {
                        c.target == r.actor
                            && c.source == r.opponent
                            && c.name == "pinned"
                            && c.remaining_seconds != Some(0)
                    }),
                "Require an actual active pin whose condition source is the registered opposing creature ID on the same plane",
            )?;
            gate.require_own_turn("Native pin escape requires an open tracked own turn")?;
        }
        Ok(())
    }

    pub fn resolve_physical_power_check_checked(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::PhysicalPowerCheckRequest,
    ) -> EngineResult<PlayResult> {
        self.resolve_physical_power_check_from_mantle_checked(d, r, None)
    }
    pub fn resolve_physical_power_check(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::PhysicalPowerCheckRequest,
    ) -> Result<PlayResult, String> {
        self.resolve_physical_power_check_checked(d, r)
            .map_err(Into::into)
    }

    pub fn resolve_physical_power_check_from_mantle_checked(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::PhysicalPowerCheckRequest,
        freedom_class: Option<&str>,
    ) -> EngineResult<PlayResult> {
        Self::validate_physical_power_request(d, r, freedom_class)?;
        let aura = if r.escape_artist {
            0
        } else {
            basic_aura_bonus(
                d,
                &r.actor,
                pcgen_core::magic::DivineMindAura::PhysicalPower,
            )
        };
        let freedom = if (r.grapple || r.escape_artist) && r.resist_or_escape {
            basic_aura_bonus(d, &r.actor, pcgen_core::magic::DivineMindAura::Freedom)
        } else {
            0
        };
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        if r.execute_pin_escape {
            facts.extend(
                crate::weaken_heart::trigger_attempt(
                    &mut state,
                    "self",
                    &format!("pin-escape:{}", r.event),
                    &r.source,
                )
                .engine()?,
            );
        }
        let check_context = MantleAuraEngine::draft_with_state(d, &state);
        let modifier = if r.execute_pin_escape {
            self.skill_check_total(&check_context, "Escape Artist", Some(r.die), true)
                .engine()?
                - i64::from(r.die)
        } else {
            i64::from(r.modifier) - i64::from(r.included_aura) + i64::from(aura)
                - i64::from(r.included_freedom)
                + i64::from(freedom)
        };
        let freedom_source = if r.spend_freedom_focus {
            reject_rule(
                r.actor != "self" || !r.resist_or_escape || !(r.grapple || r.escape_artist),
                "Freedom mantle focus expenditure applies only to self resisting or escaping a grapple",
            )?;
            Some(crate::mantle_access::freedom_focus_source_checked(
                d,
                freedom_class,
            )?)
        } else {
            None
        };
        let freedom_mantle = freedom_source
            .as_ref()
            .map_or(0, |s| s.manifester_level as i32);
        let earth = if r.resist_bull_rush
            && r.actor == "self"
            && focused_mantle_element(d) == Some(pcgen_core::magic::MantleElement::Earth)
        {
            4
        } else {
            0
        };
        let modifier =
            modifier + i64::from(freedom_mantle) - i64::from(r.included_earth) + i64::from(earth);
        let total = i64::from(r.die) + modifier;
        let opposed = i64::from(r.opposed_die) + i64::from(r.opposing_modifier);
        let (own_tie, other_tie) = if r.grapple || r.escape_artist {
            (modifier, i64::from(r.opposing_modifier))
        } else {
            (i64::from(r.strength), i64::from(r.opposing_strength))
        };
        reject_ruling(
            total == opposed && own_tie == other_tie,
            "Equal opposed totals and tie-breakers require rerolling both dice for this same event",
        )?;
        let passed = total > opposed || total == opposed && own_tie > other_tie;
        if r.execute_pin_escape {
            MantleGate::spend_action(&mut state, ActionCost::Standard)?;
            if passed {
                for condition in &mut state.scene.encounter.conditions {
                    if condition.target == r.actor
                        && condition.source == r.opponent
                        && condition.name == "pinned"
                        && condition.remaining_seconds != Some(0)
                    {
                        condition.name = "grappled".into();
                        condition.remaining_seconds = None;
                        condition.aura_radius_feet = None;
                    }
                }
            }
        }
        if r.spend_freedom_focus {
            state.psionics.psionic_focus = None;
        }
        state.psionics.physical_power_checks.insert(
            r.event.clone(),
            pcgen_core::magic::PhysicalPowerCheckOutcome {
                freedom_source,
                earth,
                freedom_mantle,
                freedom,
                request: r.clone(),
                seconds: state.scene.encounter.seconds,
                aura,
                total,
                opposed,
                passed,
            },
        );
        if r.execute_pin_escape {
            facts.push(format!("Escape Artist pin escape {}: native skill modifier {modifier}, {total} vs {opposed}, passed {passed}. The native skill total includes current Freedom {freedom} once; caller skill modifier/included-Freedom fields are not used in this mode. Standard action spent on either result. Success converts only pins sourced to {} into grappling; other controls, positions and grapple sources remain. Source: {}", r.event, r.opponent, r.source));
            return MantleAuraEngine::finish(state, passed, facts);
        }
        facts.push(format!("Opposed physical check {} (Escape Artist {}): total {total} vs {opposed}, passed {passed}; current Physical Power {aura} replaces included {}; conditional Freedom {freedom}; Elements earth {earth} replaces included {}. No automatic natural-1/20 result. This check grants no action, grapple position, disarm or forced movement; those physical prerequisites/consequences require their own resolution. Source: {}", r.event, r.escape_artist, r.included_aura, r.included_earth, r.source));
        MantleAuraEngine::finish(state, passed, facts)
    }

    pub fn resolve_physical_power_check_from_mantle(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::PhysicalPowerCheckRequest,
        freedom_class: Option<&str>,
    ) -> Result<PlayResult, String> {
        self.resolve_physical_power_check_from_mantle_checked(d, r, freedom_class)
            .map_err(Into::into)
    }
    pub fn divine_mind_mindlink_member_checked(
        &self,
        d: &CharacterDraft,
        actor: &str,
    ) -> EngineResult<bool> {
        if basic_aura_bonus(d, actor, pcgen_core::magic::DivineMindAura::Communication) == 0 {
            return Ok(false);
        }
        let recipient = MantleAuraEngine::aura_context(d)
            .actor(actor, "Register the actual mindlink participant")?;
        if actor == "self" {
            return Ok(true);
        }
        if !recipient.willing() {
            return Ok(false);
        }
        Ok(crate::necromancy::score(&d.class_play, actor, "INT").engine()? >= 3)
    }
    pub fn divine_mind_mindlink_member(
        &self,
        d: &CharacterDraft,
        actor: &str,
    ) -> Result<bool, String> {
        self.divine_mind_mindlink_member_checked(d, actor)
            .map_err(Into::into)
    }

    pub fn record_aura_mindlink_exchange_checked(
        &self,
        d: &CharacterDraft,
        req: AuraMindlinkExchangeRequest<'_>,
    ) -> EngineResult<PlayResult> {
        let AuraMindlinkExchangeRequest {
            event,
            sender,
            recipient,
            message,
            source,
            actual_exchange,
        } = req;
        let req_msg = "Identify one actual in-game telepathic exchange between distinct participants, with bounded message and source evidence";
        let trimmed_source = MantleGate::require_source(source, actual_exchange, 4000, req_msg)?;
        MantleGate::require_bounded_text(event, 200, req_msg)?;
        let trimmed_message = MantleGate::require_bounded_text(message, 4000, req_msg)?;
        reject_input(
            d.class_play
                .psionics
                .aura_mindlink_exchanges
                .contains_key(event)
                || sender == recipient,
            req_msg,
        )?;
        reject_rule(
            !self.divine_mind_mindlink_member_checked(d, sender)?
                || !self.divine_mind_mindlink_member_checked(d, recipient)?,
            "Both participants must currently belong to the aura's willing, same-plane, in-range mindlink; leaving range breaks the link",
        )?;
        for actor in [sender, recipient] {
            reject_rule(
                AuraContext::is_incapacitated(&d.class_play, actor, MINDLINK_INCAPACITATED),
                "An actual exchange requires conscious, capable participants; no mind reading or compelled response is supplied",
            )?;
        }
        if sender == "self" {
            crate::time_mantle::require_no_due_damage(&d.class_play).engine()?;
        }
        let mut state = d.class_play.clone();
        state.psionics.aura_mindlink_exchanges.insert(
            event.into(),
            pcgen_core::magic::AuraMindlinkExchange {
                sender: sender.into(),
                recipient: recipient.into(),
                message: trimmed_message.into(),
                seconds: state.scene.encounter.seconds,
                source: trimmed_source.into(),
            },
        );
        MantleAuraEngine::finish(state, true, vec![format!("In-game mindlink exchange {event}: {sender} to {recipient}; common language is not required. This records communication only, without reading thoughts, influencing actions, revealing other creatures or sending any real-world message. Source: {source}")])
    }
    pub fn record_aura_mindlink_exchange(
        &self,
        d: &CharacterDraft,
        req: AuraMindlinkExchangeRequest<'_>,
    ) -> Result<PlayResult, String> {
        self.record_aura_mindlink_exchange_checked(d, req)
            .map_err(Into::into)
    }

    pub fn observe_death_aura_checked(
        &self,
        d: &CharacterDraft,
        event: &str,
        observer: &str,
        target: &str,
        source: &str,
        actual_registered_target: bool,
    ) -> EngineResult<PlayResult> {
        let ctx = MantleAuraEngine::aura_context(d);
        let req_msg =
            "Record a unique actual Death-aura observation by a current eligible self/allied observer";
        let trimmed_source =
            MantleGate::require_source(source, actual_registered_target, 4000, req_msg)?;
        MantleGate::require_bounded_text(event, 200, req_msg)?;
        reject_input(
            d.class_play
                .psionics
                .death_aura_observations
                .contains_key(event),
            req_msg,
        )?;
        ctx.require_active_aura(observer, pcgen_core::magic::DivineMindAura::Death, req_msg)?;
        let reader = ctx.actor(observer, "Register the observer")?;
        let victim = ctx.actor(target, "Register the actually known observed creature")?;
        let origin = ctx.actor("self", "Register the aura emitter")?;
        reject_rule(
            reader.dead
                || reader.unconscious
                || crate::targeting::distance(origin, victim) > ctx.radius_feet()
                || ctx.require_same_plane("self", target).is_err()
                || !AuraContext::has_line_of_effect(victim.path),
            "Require a capable observer and actual creature within the current aura's same-plane accessible area",
        )?;
        use pcgen_core::class_play::TargetBody;
        let obj_msg = "Objects are not creatures; living-construct deathwatch classification needs a dedicated source rule";
        reject_ruling(
            matches!(
                victim.body,
                TargetBody::Object | TargetBody::LivingConstruct
            ),
            obj_msg,
        )?;
        let condition = if victim.dead {
            "Dead or destroyed"
        } else {
            match victim.body {
                TargetBody::Undead => "Undead",
                TargetBody::Construct => "Neither alive nor dead",
                TargetBody::Living => {
                    let hp = d.class_play.scene.health.get(target).or_missing(
                        "Record actual current and maximum HP for the living observed creature",
                    )?;
                    if hp.current <= 3 {
                        if hp.current < hp.maximum {
                            "Fragile: alive, wounded, at most 3 HP"
                        } else {
                            "Alive at most 3 HP, currently unwounded; literal wounded qualifier unresolved"
                        }
                    } else {
                        "Alive: at least 4 HP, fighting off death"
                    }
                }
                TargetBody::Object | TargetBody::LivingConstruct => {
                    return Err(EngineError::needs_ruling(obj_msg));
                }
            }
        };
        let mut state = d.class_play.clone();
        state.psionics.death_aura_observations.insert(
            event.into(),
            pcgen_core::magic::DeathAuraObservation {
                observer: observer.into(),
                target: target.into(),
                seconds: state.scene.encounter.seconds,
                condition: condition.into(),
                source: trimmed_source.into(),
            },
        );
        MantleAuraEngine::finish(state, true, vec![format!("Death aura observation {event}: {observer} perceives {target} as {condition}. Actual body/HP facts control the result rather than a displayed feigned-death label. No HP, immunity, hidden-creature discovery, spell slot or action is granted. Source: {source}")])
    }
    pub fn observe_death_aura(
        &self,
        d: &CharacterDraft,
        event: &str,
        observer: &str,
        target: &str,
        source: &str,
        actual_registered_target: bool,
    ) -> Result<PlayResult, String> {
        self.observe_death_aura_checked(
            d,
            event,
            observer,
            target,
            source,
            actual_registered_target,
        )
        .map_err(Into::into)
    }

    pub fn pinpoint_planar_aura_creature_checked(
        &self,
        d: &CharacterDraft,
        event: &str,
        target: &str,
        source: &str,
        actual_creature: bool,
    ) -> EngineResult<PlayResult> {
        let ctx = MantleAuraEngine::aura_context(d);
        let req_msg =
            "Record one actual planar-aura scan with an active eligible The Planes aura and source evidence";
        let trimmed_source = MantleGate::require_source(source, actual_creature, 4000, req_msg)?;
        MantleGate::require_bounded_text(event, 200, req_msg)?;
        reject_input(
            d.class_play
                .psionics
                .planar_aura_locations
                .contains_key(event),
            req_msg,
        )?;
        ctx.require_active_aura(
            "self",
            pcgen_core::magic::DivineMindAura::ThePlanes,
            req_msg,
        )?;
        let origin = ctx.actor("self", "Register emitter")?;
        let target_actor = ctx.actor(target, "Register the actual scanned creature")?;
        reject_rule(
            origin.unconscious || target_actor.body == pcgen_core::class_play::TargetBody::Object,
            "A conscious observer and actual creature are required",
        )?;
        if !target_actor.creature_type.eq_ignore_ascii_case("outsider") {
            let subtypes = d.class_play.scene.actor_subtypes.get(target).or_missing(
                "Record actual subtypes to establish extraplanar eligibility for a nonoutsider",
            )?;
            reject_rule(
                !subtypes
                    .iter()
                    .any(|s| s.eq_ignore_ascii_case("Extraplanar")),
                "Only outsiders or extraplanar creatures can be pinpointed by this aura",
            )?;
        }
        reject_rule(
            crate::targeting::distance(origin, target_actor) > ctx.radius_feet()
                || ctx.require_same_plane("self", target).is_err()
                || !AuraContext::has_line_of_effect(target_actor.path),
            "The actual planar creature must be inside the same-plane aura area with line of effect",
        )?;
        let mut state = d.class_play.clone();
        state.psionics.planar_aura_locations.insert(
            event.into(),
            pcgen_core::magic::PlanarAuraLocation {
                target: target.into(),
                seconds: state.scene.encounter.seconds,
                x: target_actor.x,
                y: target_actor.y,
                source: trimmed_source.into(),
            },
        );
        MantleAuraEngine::finish(state, true, vec![format!("The Planes aura pinpoints {target} at ({}, {}) now. This is a time-bound location result, not visual sight, immunity removal, concealment negation, an attack or discovery of unregistered creatures. Source: {source}", target_actor.x, target_actor.y)])
    }
    pub fn pinpoint_planar_aura_creature(
        &self,
        d: &CharacterDraft,
        event: &str,
        target: &str,
        source: &str,
        actual_creature: bool,
    ) -> Result<PlayResult, String> {
        self.pinpoint_planar_aura_creature_checked(d, event, target, source, actual_creature)
            .map_err(Into::into)
    }

    pub fn change_divine_mind_auras_with_energy_checked(
        &self,
        d: &CharacterDraft,
        req: DivineMindAuraChangeRequest<'_>,
        energy: Option<pcgen_core::magic::Energy>,
    ) -> EngineResult<PlayResult> {
        self.change_divine_mind_auras_with_options_checked(d, req, energy, None)
    }
    pub fn change_divine_mind_auras_with_energy(
        &self,
        d: &CharacterDraft,
        req: DivineMindAuraChangeRequest<'_>,
        energy: Option<pcgen_core::magic::Energy>,
    ) -> Result<PlayResult, String> {
        self.change_divine_mind_auras_with_energy_checked(d, req, energy)
            .map_err(Into::into)
    }

    pub fn change_divine_mind_auras_with_options_checked(
        &self,
        d: &CharacterDraft,
        req: DivineMindAuraChangeRequest<'_>,
        energy: Option<pcgen_core::magic::Energy>,
        element: Option<pcgen_core::magic::MantleElement>,
    ) -> EngineResult<PlayResult> {
        let DivineMindAuraChangeRequest {
            auras,
            method,
            meditation_started,
            source,
            actual_context,
        } = req;
        let uses_energy = auras.contains(&pcgen_core::magic::DivineMindAura::Energy);
        reject_input(
            uses_energy != energy.is_some()
                || energy.is_some_and(|e| !is_valid_aura_energy(e)),
            "An Energy aura activation requires exactly one cold, electricity or fire selection; other aura sets have no energy selection",
        )?;
        reject_input(
            auras.contains(&pcgen_core::magic::DivineMindAura::Elements) != element.is_some(),
            "An Elements aura activation requires exactly one air, earth, fire or water alignment; other aura sets have no elemental alignment",
        )?;
        let mut result = self.change_divine_mind_aura_state(
            d,
            auras,
            method,
            meditation_started,
            source,
            actual_context,
        )?;
        if let Some(energy) = energy {
            let aura = result
                .state
                .psionics
                .divine_mind_auras
                .as_mut()
                .or_rule("Aura activation did not create a state")?;
            aura.energy = Some(energy);
            aura.energy_source = Some(source.trim().into());
            result.facts.push(format!("Energy type {energy:?} selected atomically with this aura activation; no intermediate unconfigured aura, extra action or extra revision."));
        }
        if let Some(element) = element {
            let aura = result
                .state
                .psionics
                .divine_mind_auras
                .as_mut()
                .or_rule("Aura activation did not create a state")?;
            aura.element = Some(element);
            aura.element_source = Some(source.trim().into());
            result.facts.push(format!("Elements aura alignment {element:?} selected with this activation. The separate Elements mantle focus choice is unchanged."));
        }
        Ok(result)
    }
    pub fn change_divine_mind_auras_with_options(
        &self,
        d: &CharacterDraft,
        req: DivineMindAuraChangeRequest<'_>,
        energy: Option<pcgen_core::magic::Energy>,
        element: Option<pcgen_core::magic::MantleElement>,
    ) -> Result<PlayResult, String> {
        self.change_divine_mind_auras_with_options_checked(d, req, energy, element)
            .map_err(Into::into)
    }

    pub fn begin_divine_mind_aura_meditation_checked(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        source: &str,
        actual_context: bool,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        let ctx = MantleAuraEngine::aura_context(d);
        gate.require_action_available()?;
        gate.require_attention()?;
        let req_msg = "Begin one actual sourced aura meditation with legal distinct choices and no ongoing aura meditation";
        let trimmed_source = MantleGate::require_source(source, actual_context, 4000, req_msg)?;
        ctx.validate_aura_selection(self, auras, req_msg)?;
        let mut state = d.class_play.clone();
        let started = state.scene.encounter.seconds;
        let ready = AuraContext::checked_expiry(started, 3600, "Aura meditation time overflow")?;
        let entry = pcgen_core::magic::DivineMindAuraMeditation {
            auras: auras.to_vec(),
            started,
            ready,
            source: trimmed_source.into(),
            completed: None,
            interrupted: None,
        };
        QueuedTriggerLedger::queue_unresolved(
            &mut state.psionics.divine_mind_aura_meditations,
            entry,
            meditation_is_open,
            req_msg,
        )?;
        refresh_aura_meditation(&mut state);
        reject_rule(
            state
                .psionics
                .divine_mind_aura_meditations
                .last()
                .is_some_and(|s| s.interrupted.is_some()),
            "A capable conscious actor is required to begin aura meditation",
        )?;
        MantleAuraEngine::finish(state, true, vec![format!("Aura meditation began at {started}, ready at {ready}; existing active auras remain unchanged until actual completion. Source: {source}")])
    }
    pub fn begin_divine_mind_aura_meditation(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        source: &str,
        actual_context: bool,
    ) -> Result<PlayResult, String> {
        self.begin_divine_mind_aura_meditation_checked(d, auras, source, actual_context)
            .map_err(Into::into)
    }

    pub fn abandon_divine_mind_aura_meditation_checked(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Identify an ongoing aura meditation and actual abandonment source";
        let trimmed_source = MantleGate::require_source(source, true, 4000, req_msg)?;
        let mut state = d.class_play.clone();
        QueuedTriggerLedger::last_unresolved_mut(
            &mut state.psionics.divine_mind_aura_meditations,
            meditation_is_open,
        )
        .or_rule(req_msg)?;
        interrupt_aura_meditation(&mut state, trimmed_source);
        MantleAuraEngine::finish(state, true, vec!["Aura meditation abandoned; existing active auras retained, no completed hour banked.".into()])
    }
    pub fn abandon_divine_mind_aura_meditation(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.abandon_divine_mind_aura_meditation_checked(d, source)
            .map_err(Into::into)
    }

    pub fn change_divine_mind_basic_auras_checked(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        method: &str,
        meditation_started: Option<u64>,
        source: &str,
        actual_context: bool,
    ) -> EngineResult<PlayResult> {
        reject_rule(
            auras.contains(&pcgen_core::magic::DivineMindAura::Elements),
            "Use the aura-options activation to select Elements alignment atomically",
        )?;
        self.change_divine_mind_aura_state(
            d,
            auras,
            method,
            meditation_started,
            source,
            actual_context,
        )
    }
    pub fn change_divine_mind_basic_auras(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        method: &str,
        meditation_started: Option<u64>,
        source: &str,
        actual_context: bool,
    ) -> Result<PlayResult, String> {
        self.change_divine_mind_basic_auras_checked(
            d,
            auras,
            method,
            meditation_started,
            source,
            actual_context,
        )
        .map_err(Into::into)
    }

    fn change_divine_mind_aura_state(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        method: &str,
        meditation_started: Option<u64>,
        source: &str,
        actual_context: bool,
    ) -> EngineResult<PlayResult> {
        let gate = MantleAuraEngine::gate(d);
        let ctx = MantleAuraEngine::aura_context(d);
        gate.require_action_available()?;
        gate.require_attention()?;
        let (level, cap) = (ctx.divine_mind_level(), ctx.capacity());
        let req_msg = "Choose distinct basic auras within actual class capacity, with a qualified patron and actual action/meditation evidence";
        let trimmed_source = MantleGate::require_source(source, actual_context, 4000, req_msg)?;
        let distinct = ctx.validate_aura_selection(self, auras, req_msg)?;
        let mut state = d.class_play.clone();
        refresh_aura_meditation(&mut state);
        let mut actual_start = None;
        match method {
            "meditation" => {
                let now = state.scene.encounter.seconds;
                let session = QueuedTriggerLedger::last_unresolved_mut(
                    &mut state.psionics.divine_mind_aura_meditations,
                    meditation_is_open,
                )
                .or_rule("Begin a native aura meditation first; interrupted/completed hours cannot be reused")?;
                let expected_ready = AuraContext::checked_expiry(
                    session.started,
                    3600,
                    "Aura meditation time overflow",
                )?;
                let session_set: std::collections::BTreeSet<_> =
                    session.auras.iter().copied().collect();
                reject_rule(
                    now < session.ready
                        || session.ready != expected_ready
                        || meditation_started.is_some_and(|s| s != session.started)
                        || session_set != distinct,
                    "Complete the same actual uninterrupted native meditation hour and its originally selected auras",
                )?;
                actual_start = Some(session.started);
                session.completed = Some(now);
            }
            "standard" if level >= 8 => MantleGate::spend_action(&mut state, ActionCost::Standard)?,
            "move" if level >= 14 => MantleGate::spend_action(&mut state, ActionCost::Move)?,
            "swift" if level >= 18 => MantleGate::spend_action(&mut state, ActionCost::Swift)?,
            _ => {
                return Err(EngineError::rule_failure("Aura changes require an actual meditation hour, or standard/move/swift action at Divine Mind 8/14/18"));
            }
        }
        state.psionics.divine_mind_auras = Some(pcgen_core::magic::DivineMindAuraState {
            element: None,
            element_source: None,
            energy: None,
            energy_source: None,
            active: auras.to_vec(),
            seconds: state.scene.encounter.seconds,
            source: trimmed_source.into(),
            meditation_started: actual_start,
        });
        MantleAuraEngine::finish(state, true, vec![format!("Divine Mind basic auras set to {auras:?} by {method}. Capacity {cap}; range and typed morale bonuses use current class level and recipient geometry. Actual meditation continuity and externally untracked action availability are source facts. Source: {source}")])
    }

    pub fn record_divine_mind_aura_suppression_checked(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
    ) -> EngineResult<PlayResult> {
        let req_msg = "Record actual aura suppression/restoration and its source";
        let trimmed_source = MantleGate::require_source(source, true, 4000, req_msg)?;
        reject_rule(!active(d), req_msg)?;
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_aura_suppression = if suppressed {
            Some((state.scene.encounter.seconds, trimmed_source.into()))
        } else {
            None
        };
        MantleAuraEngine::finish(state, true, vec![format!("Divine Mind psychic aura suppression {suppressed}. Selected auras are retained; other supernatural abilities require their own suppression provenance. Source: {source}")])
    }
    pub fn record_divine_mind_aura_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.record_divine_mind_aura_suppression_checked(d, suppressed, source)
            .map_err(Into::into)
    }

    pub fn select_divine_mind_patron_checked(
        &self,
        d: &CharacterDraft,
        deity: &str,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        let req_msg = "Select an unfilled acquired Divine Mind patron with actual source evidence; changing a patron requires a separate sourced transaction";
        let trimmed_source = MantleGate::require_source(source, true, 4000, req_msg)?;
        reject_rule(!active(d) || d.divine_mind_patron.is_some(), req_msg)?;
        let definition = self
            .pack()
            .deities
            .values()
            .find(|e| e.id.eq_ignore_ascii_case(deity) || e.name.eq_ignore_ascii_case(deity))
            .or_input("Select a native deity with recorded alignment")?;
        let alignment = definition
            .alignment
            .as_deref()
            .or_missing("The deity needs sourced native alignment before patron qualification")?;
        reject_rule(
            definition.valid_for_deity == Some(false)
                || definition.valid_for_follower == Some(false)
                || !compatible(&d.alignment, alignment)?,
            "A Divine Mind cannot choose a deity opposed on either alignment axis; native follower eligibility also applies",
        )?;
        let mut updated = d.clone();
        updated.divine_mind_patron = Some(pcgen_core::character::DivineMindPatron {
            deity: definition.id.clone(),
            deity_alignment: alignment.into(),
            character_alignment: d.alignment.clone(),
            character_level: d.total_level(),
            source: trimmed_source.into(),
        });
        MantleGate::bump_revision(&mut updated, "Revision overflow")?;
        Ok(updated)
    }
    pub fn select_divine_mind_patron(
        &self,
        d: &CharacterDraft,
        deity: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        self.select_divine_mind_patron_checked(d, deity, source)
            .map_err(Into::into)
    }

    pub fn divine_mind_mantle_options_checked(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<Vec<String>> {
        let patron = d
            .divine_mind_patron
            .as_ref()
            .or_missing("Select the Divine Mind patron first")?;
        reject_rule(
            !compatible(&d.alignment, &patron.deity_alignment)?,
            "Current alignment opposes the recorded deity",
        )?;
        let deity = self
            .pack()
            .deities
            .values()
            .find(|deity| deity.id == patron.deity)
            .or_data("Recorded native deity is unavailable")?;
        let names = mantle_names(&deity.name).or_unimpl(
            "This deity has no implemented source assignment in CPsi Table 1–4; do not infer mantles from Cleric domains",
        )?;
        Ok(names.iter().map(|name| (*name).into()).collect())
    }
    pub fn divine_mind_mantle_options(&self, d: &CharacterDraft) -> Result<Vec<String>, String> {
        self.divine_mind_mantle_options_checked(d)
            .map_err(Into::into)
    }

    pub fn select_divine_mind_mantle_checked(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        source: &str,
    ) -> EngineResult<CharacterDraft> {
        let req_msg = "Fill an acquired unfilled Divine Mind mantle slot (1, 6, 12) in order with actual source evidence";
        let trimmed_source = MantleGate::require_source(source, true, 4000, req_msg)?;
        reject_rule(
            ![1, 6, 12].contains(&slot)
                || d.level_in_class("Divine Mind") < slot
                || d.divine_mind_mantles.contains_key(&slot)
                || [1, 6, 12]
                    .iter()
                    .any(|prior| *prior < slot && !d.divine_mind_mantles.contains_key(prior)),
            req_msg,
        )?;
        let mantle = self
            .divine_mind_mantle_options_checked(d)?
            .into_iter()
            .find(|name| name.eq_ignore_ascii_case(mantle.trim()))
            .or_input("Choose one of this deity's CPsi-assigned mantles")?;
        reject_rule(
            d.divine_mind_mantles
                .values()
                .any(|r| r.mantle.eq_ignore_ascii_case(&mantle)),
            "Choose a distinct additional mantle",
        )?;
        let mut updated = d.clone();
        updated.divine_mind_mantles.insert(
            slot,
            pcgen_core::character::DivineMindMantle {
                mantle,
                deity: d
                    .divine_mind_patron
                    .as_ref()
                    .or_missing("Patron missing")?
                    .deity
                    .clone(),
                character_level: d.total_level(),
                source: trimmed_source.into(),
            },
        );
        MantleGate::bump_revision(&mut updated, "Revision overflow")?;
        Ok(updated)
    }
    pub fn select_divine_mind_mantle(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        self.select_divine_mind_mantle_checked(d, slot, mantle, source)
            .map_err(Into::into)
    }

    pub fn require_divine_mind_patron_edit_checked(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
        let (bp, ap) = (&before.class_play.psionics, &after.class_play.psionics);
        let standing_msg = "Use the sourced Divine Mind violation/atonement operations rather than rewriting standing through ordinary editing";
        MantleGate::require_all(&[
            (
                bp.divine_mind_sense_acquisition == ap.divine_mind_sense_acquisition,
                "Use the sourced Light and Darkness acquisition operation instead of rewriting its original mantle evidence",
            ),
            (
                bp.divine_mind_sense == ap.divine_mind_sense,
                "Use the sourced Light and Darkness acquisition operation rather than rewriting its sense choice through ordinary editing",
            ),
            (
                bp.physical_power_boosts == ap.physical_power_boosts,
                "Use Physical Power activation and actual duration transitions rather than rewriting timed benefits through ordinary editing",
            ),
            (
                before.divine_mind_powers == after.divine_mind_powers,
                "Use sourced Divine Mind power acquisition rather than rewriting known powers through ordinary editing",
            ),
            (bp.divine_mind_fall == ap.divine_mind_fall && bp.divine_mind_atonements == ap.divine_mind_atonements, standing_msg),
            (
                !(bp.divine_mind_fall.is_some()
                    && after.level_in_class("Divine Mind") > before.level_in_class("Divine Mind")),
                "An ex-Divine Mind cannot gain Divine Mind levels before appropriate atonement",
            ),
            (
                before.divine_mind_patron.as_ref().is_none_or(|p| after.divine_mind_patron.as_ref() == Some(p)),
                "Ordinary editing cannot replace a sourced Divine Mind patron acquisition",
            ),
            (
                before.divine_mind_mantles.iter().all(|(s, r)| after.divine_mind_mantles.get(s) == Some(r)),
                "Ordinary editing cannot replace a recorded Divine Mind mantle",
            ),
        ])?;
        if after.level_in_class("Divine Mind") > 0 {
            if let Some(patron) = &after.divine_mind_patron {
                reject_rule(
                    !compatible(&after.alignment, &patron.deity_alignment)?,
                    "Current Divine Mind alignment opposes the recorded patron on an alignment axis",
                )?;
            }
        }
        Ok(())
    }
    pub fn require_divine_mind_patron_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        self.require_divine_mind_patron_edit_checked(before, after)
            .map_err(Into::into)
    }
}
