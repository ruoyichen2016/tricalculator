//! Complete Psionic pp.9–12: native Divine Mind patron qualification.
use crate::{CharacterDraft, Engine};
pub(crate) fn active(d: &CharacterDraft) -> bool {
    d.level_in_class("Divine Mind") > 0 && d.class_play.psionics.divine_mind_fall.is_none()
}
pub(crate) fn mental_power_pp_modifier(d: &CharacterDraft) -> i32 {
    i32::from(mantle_granted(d, "Mental Power"))
}
pub(crate) fn magic_mantle_class_skill(d: &CharacterDraft) -> bool {
    crate::mantle_access::acquired(d, "Magic")
}
pub(crate) fn natural_world_empathy(d: &CharacterDraft) -> bool {
    mantle_granted(d, "Natural World")
}
pub(crate) fn elements_mantle_acquired(d: &CharacterDraft) -> bool {
    crate::mantle_access::acquired(d, "Elements")
}
pub(crate) fn focused_mantle_element(
    d: &CharacterDraft,
) -> Option<pcgen_core::magic::MantleElement> {
    if elements_mantle_acquired(d) && crate::psionic_focus::focused(&d.class_play) {
        d.class_play
            .psionics
            .psionic_focus
            .as_ref()
            .and_then(|focus| focus.element)
    } else {
        None
    }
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
pub(crate) fn require_repose_focus(d: &CharacterDraft) -> Result<(), String> {
    if !crate::mantle_access::acquired(d, "Repose") || !crate::psionic_focus::focused(&d.class_play)
    {
        return Err("Repose's single Concentration bonus requires the acquired mantle and actual native focus".into());
    }
    crate::monk_actions::require_action_available(d)?;
    crate::spellthief::require_supernatural_use(d, "self")
}
pub(crate) fn freedom_mantle_speed(d: &CharacterDraft) -> u32 {
    if crate::mantle_access::acquired(d, "Freedom") && crate::psionic_focus::focused(&d.class_play)
    {
        10
    } else {
        0
    }
}
#[allow(dead_code)]
pub(crate) fn freedom_mantle_focus_bonus(d: &CharacterDraft) -> Result<i32, String> {
    Ok(crate::mantle_access::freedom_focus_source(d, None)?.manifester_level as i32)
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
/// Effective penalties only: never erase the underlying fatigue sources.
pub(crate) fn fatigue_severity(d: &CharacterDraft, target: &str) -> u8 {
    let raw = if crate::combat::condition(&d.class_play, target, "exhausted") {
        2
    } else if crate::combat::condition(&d.class_play, target, "fatigued") {
        1
    } else {
        0
    };
    // The printed exhaustion downgrade names an ally, whereas fatigue
    // suppression expressly includes the emitter.
    if raw == 2 && target == "self" {
        return raw;
    }
    if raw > 0
        && crate::psionic_focus::focused(&d.class_play)
        && basic_aura_bonus(d, target, pcgen_core::magic::DivineMindAura::Repose) > 0
    {
        raw - 1
    } else {
        raw
    }
}
fn axes(alignment: &str) -> Result<(i8, i8), String> {
    match alignment
        .trim()
        .to_ascii_lowercase()
        .replace([' ', '_', '-'], "")
        .as_str()
    {
        "lg" | "lawfulgood" => Ok((1, 1)),
        "ng" | "neutralgood" => Ok((0, 1)),
        "cg" | "chaoticgood" => Ok((-1, 1)),
        "ln" | "lawfulneutral" => Ok((1, 0)),
        "n" | "tn" | "neutral" | "trueneutral" => Ok((0, 0)),
        "cn" | "chaoticneutral" => Ok((-1, 0)),
        "le" | "lawfulevil" => Ok((1, -1)),
        "ne" | "neutralevil" => Ok((0, -1)),
        "ce" | "chaoticevil" => Ok((-1, -1)),
        _ => Err(
            "Record one of the nine standard alignments for Divine Mind patron qualification"
                .into(),
        ),
    }
}
pub(crate) fn compatible(character: &str, deity: &str) -> Result<bool, String> {
    let (law, moral) = axes(character)?;
    let (divine_law, divine_moral) = axes(deity)?;
    Ok(law * divine_law != -1 && moral * divine_moral != -1)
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
    if let Some(session) = state
        .psionics
        .divine_mind_aura_meditations
        .last_mut()
        .filter(|session| session.completed.is_none() && session.interrupted.is_none())
    {
        session.interrupted = Some((now, source.into()));
    }
}
pub(crate) fn refresh_aura_meditation(state: &mut pcgen_core::class_play::ClassPlay) {
    if state
        .psionics
        .divine_mind_aura_meditations
        .last()
        .is_none_or(|session| session.completed.is_some() || session.interrupted.is_some())
    {
        return;
    }
    if state
        .scene
        .actors
        .get("self")
        .is_none_or(|actor| actor.dead || actor.unconscious)
        || state.scene.encounter.rage.is_some()
        || [
            "unconscious",
            "sleeping",
            "asleep",
            "fascinated",
            "stunned",
            "dazed",
            "panicked",
            "cowering",
        ]
        .iter()
        .any(|name| crate::combat::condition(state, "self", name))
    {
        interrupt_aura_meditation(state, "Aura meditation interrupted by incapacity or Rage");
    }
}
pub(crate) fn mantle_granted(d: &CharacterDraft, name: &str) -> bool {
    granted_mantle(d, name).is_some()
}
pub(crate) fn granted_mantle<'a>(
    d: &'a CharacterDraft,
    name: &str,
) -> Option<&'a pcgen_core::character::DivineMindMantle> {
    granted_mantle_acquisition(d, name).map(|(_, record)| record)
}
pub(crate) fn granted_mantle_acquisition<'a>(
    d: &'a CharacterDraft,
    name: &str,
) -> Option<(u32, &'a pcgen_core::character::DivineMindMantle)> {
    if !active(d) {
        return None;
    }
    d.divine_mind_mantles
        .iter()
        .find(|(slot, record)| {
            [1, 6, 12].contains(slot)
                && d.level_in_class("Divine Mind") >= **slot
                && record.character_level <= d.total_level()
                && record.mantle.eq_ignore_ascii_case(name)
                && d.divine_mind_patron.as_ref().is_some_and(|patron| {
                    patron.deity == record.deity
                        && compatible(&d.alignment, &patron.deity_alignment) == Ok(true)
                })
        })
        .map(|(slot, record)| (*slot, record))
}
fn aura_known(d: &CharacterDraft, aura: pcgen_core::magic::DivineMindAura) -> bool {
    if aura == pcgen_core::magic::DivineMindAura::Elements {
        return mantle_granted(d, "Elements");
    }
    if aura == pcgen_core::magic::DivineMindAura::LightAndDarkness {
        return mantle_granted(d, "Light and Darkness");
    }
    if aura == pcgen_core::magic::DivineMindAura::CorruptionAndMadness {
        return mantle_granted(d, "Corruption and Madness");
    }
    if aura == pcgen_core::magic::DivineMindAura::Destruction {
        return mantle_granted(d, "Destruction");
    }
    if aura == pcgen_core::magic::DivineMindAura::Fate {
        return mantle_granted(d, "Fate");
    }
    if aura == pcgen_core::magic::DivineMindAura::Consumption {
        return mantle_granted(d, "Consumption");
    }
    let required = match aura {
        pcgen_core::magic::DivineMindAura::Conflict => "Conflict",
        pcgen_core::magic::DivineMindAura::Time => "Time",
        pcgen_core::magic::DivineMindAura::Good => "Good",
        pcgen_core::magic::DivineMindAura::Evil => "Evil",
        pcgen_core::magic::DivineMindAura::Magic => "Magic",
        pcgen_core::magic::DivineMindAura::Law => "Law",
        pcgen_core::magic::DivineMindAura::Chaos => "Chaos",
        pcgen_core::magic::DivineMindAura::Guardian => "Guardian",
        pcgen_core::magic::DivineMindAura::Knowledge => "Knowledge",
        pcgen_core::magic::DivineMindAura::Deception => "Deception",
        pcgen_core::magic::DivineMindAura::PainAndSuffering => "Pain and Suffering",
        pcgen_core::magic::DivineMindAura::PhysicalPower => "Physical Power",
        pcgen_core::magic::DivineMindAura::Freedom => "Freedom",
        pcgen_core::magic::DivineMindAura::Life => "Life",
        pcgen_core::magic::DivineMindAura::MentalPower => "Mental Power",
        pcgen_core::magic::DivineMindAura::Communication => "Communication",
        pcgen_core::magic::DivineMindAura::Death => "Death",
        pcgen_core::magic::DivineMindAura::ThePlanes => "The Planes",
        pcgen_core::magic::DivineMindAura::Justice => "Justice",
        pcgen_core::magic::DivineMindAura::Energy => "Energy",
        pcgen_core::magic::DivineMindAura::Creation => "Creation",
        pcgen_core::magic::DivineMindAura::NaturalWorld => "Natural World",
        pcgen_core::magic::DivineMindAura::Repose => "Repose",
        pcgen_core::magic::DivineMindAura::Force => "Force",
        _ => return true,
    };
    mantle_granted(d, required)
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
pub(crate) fn basic_aura_bonus(
    d: &CharacterDraft,
    target: &str,
    aura: pcgen_core::magic::DivineMindAura,
) -> i32 {
    let level = d.level_in_class("Divine Mind");
    if !active(d)
        || !aura_known(d, aura)
        || d.class_play.psionics.divine_mind_aura_suppression.is_some()
        || !d
            .class_play
            .psionics
            .divine_mind_auras
            .as_ref()
            .is_some_and(|state| state.active.contains(&aura))
    {
        return 0;
    }
    let cap = if level >= 20 {
        3
    } else if level >= 10 {
        2
    } else {
        1
    };
    if d.class_play
        .psionics
        .divine_mind_auras
        .as_ref()
        .is_some_and(|state| {
            state.active.len() > cap
                || state
                    .active
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    != state.active.len()
        })
    {
        return 0;
    }
    let Some(patron) = &d.divine_mind_patron else {
        return 0;
    };
    if compatible(&d.alignment, &patron.deity_alignment) != Ok(true) {
        return 0;
    }
    let Some(origin) = d.class_play.scene.actors.get("self") else {
        return 0;
    };
    let Some(recipient) = d.class_play.scene.actors.get(target) else {
        return 0;
    };
    let radius = (5 + 5 * ((level.min(20) - 1) / 2)).min(50);
    let hostile = aura == pcgen_core::magic::DivineMindAura::CorruptionAndMadness;
    if origin.dead
        || recipient.dead
        || hostile && (target == "self" || recipient.allied)
        || !hostile
            && target != "self"
            && !recipient.allied
            && !matches!(
                aura,
                pcgen_core::magic::DivineMindAura::Creation
                    | pcgen_core::magic::DivineMindAura::NaturalWorld
                    | pcgen_core::magic::DivineMindAura::Consumption
            )
        || crate::monk_actions::require_same_plane(&d.class_play, "self", target).is_err()
        || crate::targeting::distance(origin, recipient) > radius
        || target != "self"
            && !matches!(
                recipient.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        || matches!(
            aura,
            pcgen_core::magic::DivineMindAura::Attack
                | pcgen_core::magic::DivineMindAura::Defense
                | pcgen_core::magic::DivineMindAura::Perception
                | pcgen_core::magic::DivineMindAura::Communication
        ) && crate::combat::immune(
            &d.class_play,
            target,
            pcgen_core::class_play::BodyImmunity::MindAffecting,
        )
    {
        return 0;
    }
    if aura == pcgen_core::magic::DivineMindAura::Conflict {
        return if level >= 10 { 5 } else { 2 };
    }
    if matches!(
        aura,
        pcgen_core::magic::DivineMindAura::Time
            | pcgen_core::magic::DivineMindAura::Deception
            | pcgen_core::magic::DivineMindAura::ThePlanes
    ) {
        return 2;
    }
    if aura == pcgen_core::magic::DivineMindAura::Freedom {
        return (2 + level.min(20) / 4).min(7) as i32;
    }
    if aura == pcgen_core::magic::DivineMindAura::Life {
        return (2 + level.min(20) / 5).min(5) as i32;
    }
    if aura == pcgen_core::magic::DivineMindAura::Fate {
        return (2 + level.min(20) / 5).min(5) as i32;
    }
    if aura == pcgen_core::magic::DivineMindAura::MentalPower {
        return (2 + level.min(20) / 6) as i32;
    }
    if aura == pcgen_core::magic::DivineMindAura::Justice {
        return (1 + level.min(20) / 6) as i32;
    }
    if aura == pcgen_core::magic::DivineMindAura::Knowledge {
        return (1 + level.min(20) / 6) as i32;
    }
    if matches!(
        aura,
        pcgen_core::magic::DivineMindAura::Law | pcgen_core::magic::DivineMindAura::Chaos
    ) {
        return (2 + level.min(20) / 6) as i32;
    }
    let base = if aura == pcgen_core::magic::DivineMindAura::Perception {
        2
    } else {
        1
    };
    (base + level.min(20) / 5) as i32
}
/// These traits only answer DR bypass; they are not item enchantments.
pub(crate) fn wounded_weapon_bonus(
    d: &CharacterDraft,
    attacker: &str,
    target: &str,
) -> Result<i32, String> {
    if basic_aura_bonus(
        d,
        attacker,
        pcgen_core::magic::DivineMindAura::PainAndSuffering,
    ) == 0
    {
        return Ok(0);
    }
    let hp = d.class_play.scene.health.get(target).ok_or(
        "Record the target's actual current/maximum HP to determine wounded-foe aura eligibility",
    )?;
    Ok(i32::from(hp.current < hp.maximum))
}
pub(crate) fn weapon_energy(
    d: &CharacterDraft,
    attacker: &str,
) -> Result<Option<(pcgen_core::magic::Energy, i64)>, String> {
    let value = basic_aura_bonus(d, attacker, pcgen_core::magic::DivineMindAura::Energy);
    if value == 0 {
        return Ok(None);
    }
    let energy=d.class_play.psionics.divine_mind_auras.as_ref().and_then(|state|state.energy)
        .filter(|energy|matches!(energy,pcgen_core::magic::Energy::Cold|pcgen_core::magic::Energy::Electricity|pcgen_core::magic::Energy::Fire))
        .ok_or("Select this Energy aura activation's cold, electricity or fire type before resolving weapon damage")?;
    Ok(Some((energy, i64::from(value))))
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
pub(crate) fn planar_spell_penetration(
    engine: &Engine,
    d: &CharacterDraft,
    caster: &str,
    target: &str,
) -> Result<i32, String> {
    let bonus = basic_aura_bonus(d, caster, pcgen_core::magic::DivineMindAura::ThePlanes);
    if bonus == 0 {
        return Ok(0);
    }
    // This is a magical spell-penetration interaction. Perfect Self and
    // Spirit Who Walks use the same sourced type projection as spell targeting.
    if !engine
        .magical_creature_type(d, target)?
        .eq_ignore_ascii_case("outsider")
    {
        return Ok(0);
    }
    Ok(bonus)
}
pub(crate) fn guardian_reduction(d: &CharacterDraft, recipient: &str) -> u32 {
    // CPsi names allies as the recipients; a chosen aura alone does not supply
    // its psionic-focus requirement, nor does a stale persisted focus marker.
    if recipient == "self" || !crate::psionic_focus::focused(&d.class_play) {
        return 0;
    }
    basic_aura_bonus(d, recipient, pcgen_core::magic::DivineMindAura::Guardian).max(0) as u32
}
pub(crate) fn alignment_save_delta(
    d: &CharacterDraft,
    target: &str,
    source_actor: &str,
    kind: pcgen_core::magic::SaveKind,
) -> Result<i32, String> {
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
        let record=d.class_play.psionics.divine_mind_source_alignments.get(source_actor).ok_or("Law/Chaos aura saves require the actual source creature's sourced alignment, not the spell descriptor")?;
        if record.source.trim().is_empty() {
            return Err("Source alignment lacks evidence".into());
        }
        record.alignment.as_str()
    };
    let (axis, _) = axes(alignment)?;
    let amount = (if axis != 1 { law } else { 0 }).max(if axis != -1 { chaos } else { 0 });
    if amount == 0 {
        return Ok(0);
    }
    let baseline=d.class_play.psionics.divine_mind_resistance_baselines.get(target).ok_or("Record the recipient's included resistance save components excluding the conditional Law/Chaos aura")?;
    let saves = d
        .class_play
        .scene
        .defenses
        .get(target)
        .ok_or("Register recipient saving throws")?;
    if baseline.saves != [saves.fortitude, saves.reflex, saves.will]
        || baseline.source.trim().is_empty()
    {
        return Err("Resistance provenance is stale after a save-total change; record actual current components".into());
    }
    Ok((amount - baseline.included[index] as i32).max(0))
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
    // The printed Good/Evil entries name affected allies' weapons. They do
    // not expressly include the emitter, unlike Magic's wording.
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
pub(crate) fn basic_aura_self_bonuses(
    pack: &pcgen_core::CompiledRulePack,
    d: &CharacterDraft,
) -> Vec<crate::effects::TypedBonus> {
    use pcgen_core::magic::DivineMindAura::*;
    let mut result = Vec::new();
    if crate::psionic_focus::focused(&d.class_play) {
        if focused_mantle_element(d) == Some(pcgen_core::magic::MantleElement::Water) {
            result.push(crate::effects::TypedBonus {
                target: "SKILL.Swim".into(),
                value: 8,
                bonus_type: Some("Racial".into()),
                stack_key: Some("native_divine_mind_elements_water_swim".into()),
            });
        }
        if focused_mantle_element(d) == Some(pcgen_core::magic::MantleElement::Earth) {
            result.push(crate::effects::TypedBonus {
                target: "SKILL.Balance".into(),
                value: 4,
                bonus_type: None,
                stack_key: Some("native_divine_mind_elements_earth_balance".into()),
            });
        }
        if crate::mantle_access::acquired(d, "Communication") {
            result.push(crate::effects::TypedBonus {
                target: "SKILL.Diplomacy".into(),
                value: 2,
                bonus_type: Some("Competence".into()),
                stack_key: Some("native_divine_mind_communication_mantle".into()),
            });
        }
        if crate::mantle_access::acquired(d, "Force") {
            result.push(crate::effects::TypedBonus {
                target: "COMBAT.AC".into(),
                value: 1,
                bonus_type: Some("Deflection".into()),
                stack_key: Some("native_divine_mind_force_mantle".into()),
            });
        }
        if crate::mantle_access::acquired(d, "Repose") {
            result.push(crate::effects::TypedBonus {
                target: "SKILL.Concentration".into(),
                value: 2,
                bonus_type: None,
                stack_key: Some("native_divine_mind_repose_mantle".into()),
            });
        }
    }
    for (aura, targets) in [
        (Defense, vec!["COMBAT.AC"]),
        (Perception, vec!["INITIATIVE", "SKILL.Listen", "SKILL.Spot"]),
        (Freedom, vec!["SKILL.Escape Artist"]),
    ] {
        let value = basic_aura_bonus(d, "self", aura);
        if value > 0 {
            for target in targets {
                result.push(crate::effects::TypedBonus {
                    target: target.into(),
                    value,
                    bonus_type: if aura == Freedom {
                        None
                    } else {
                        Some("Morale".into())
                    },
                    stack_key: if aura == Freedom {
                        Some("native_divine_mind_freedom_escape".into())
                    } else {
                        None
                    },
                });
            }
        }
    }
    let knowledge = basic_aura_bonus(d, "self", Knowledge);
    if knowledge > 0 {
        for skill in pack.skills.values().filter(|skill| {
            skill
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Knowledge"))
                || skill.name.to_ascii_lowercase().starts_with("knowledge (")
        }) {
            result.push(crate::effects::TypedBonus {
                target: format!("SKILL.{}", skill.name),
                value: knowledge,
                bonus_type: None,
                stack_key: Some(format!("native_divine_mind_knowledge_{}", skill.id)),
            });
        }
    }
    if crate::mantle_access::acquired(d, "Time") {
        result.push(crate::effects::TypedBonus {
            target: "INITIATIVE".into(),
            value: 2,
            bonus_type: None,
            stack_key: Some("native_divine_mind_time_mantle".into()),
        });
    }
    if basic_aura_bonus(d, "self", Time) > 0 {
        for (target, value) in [("INITIATIVE", 2), ("SAVE.Reflex", 1)] {
            result.push(crate::effects::TypedBonus {
                target: target.into(),
                value,
                bonus_type: None,
                stack_key: Some(format!("native_divine_mind_time_{target}")),
            });
        }
    }
    result
}
pub(crate) fn time_reflex_delta(d: &CharacterDraft, target: &str) -> Result<i32, String> {
    let current =
        i32::from(basic_aura_bonus(d, target, pcgen_core::magic::DivineMindAura::Time) > 0);
    if let Some(baseline) = d
        .class_play
        .psionics
        .divine_mind_time_save_baselines
        .get(target)
    {
        if !(0..=1).contains(&baseline.included) || baseline.source.trim().is_empty() {
            return Err("Registered Time-aura save provenance is invalid; record the actual complete total again".into());
        }
        return Ok(current - baseline.included);
    }
    if current > 0 {
        return Err("Record how much Divine Mind Time-aura Reflex bonus is already included in this recipient's registered save total".into());
    }
    Ok(0)
}
impl Engine {
    pub fn activate_energy_mantle_resistance(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_action: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.activate_energy_mantle_resistance_from_class(d, energy, source, actual_action, None)
    }
    pub fn activate_energy_mantle_resistance_from_class(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_action: bool,
        class_choice: Option<&str>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        if !actual_action
            || source.trim().is_empty()
            || source.len() > 4000
            || !crate::psionic_focus::focused(&d.class_play)
        {
            return Err("Require acquired Energy mantle, actual native focus and sourced standard-action circumstances".into());
        }
        if crate::necromancy::negative_levels(&d.class_play, "self") > 0 {
            return Err("Resolve source-aware Energy mantle class-level qualification under negative levels before activating it".into());
        }
        let mut sources = Vec::new();
        if let Some(mantle) = crate::ardent::granted_mantle(d, "Energy") {
            sources.push(("Ardent", d.level_in_class("Ardent"), mantle.source.clone()));
        }
        if let Some(mantle) = granted_mantle(d, "Energy") {
            sources.push((
                "Divine Mind",
                d.level_in_class("Divine Mind"),
                mantle.source.clone(),
            ));
        }
        let (class_id, class_level, mantle_source) = if let Some(choice) = class_choice {
            sources
                .into_iter()
                .find(|(name, _, _)| name.eq_ignore_ascii_case(choice))
                .ok_or("Select an actual available Energy mantle source class")?
        } else {
            if sources.len() != 1 {
                return Err("Choose the granting Energy mantle class when multiple sources exist; levels and resistances are not added".into());
            }
            sources
                .pop()
                .ok_or("Acquire an available Energy mantle first")?
        };
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err("Energy mantle activation requires an actual tracked own turn".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let wisdom = snapshot
            .stats
            .get("WIS")
            .copied()
            .ok_or("Wisdom unavailable")?;
        let rounds = 3 + (wisdom - 10).div_euclid(2);
        if rounds <= 0 {
            return Err("The printed 3 + Wisdom modifier duration is nonpositive; no minimum duration is invented".into());
        }
        let amount = if class_level >= 10 { 10 } else { 5 };
        let expires = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add(
                u64::try_from(rounds)
                    .map_err(|_| "Duration overflow")?
                    .checked_mul(6)
                    .ok_or("Duration overflow")?,
            )
            .ok_or("Duration overflow")?;
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_standard_action(&mut state)?;
        state.psionics.psionic_focus = None;
        state
            .psionics
            .energy_mantle_resistance
            .push(pcgen_core::magic::EnergyMantleResistance {
                acquisition: Some(pcgen_core::magic::EnergyMantleSource {
                    class_id: class_id.into(),
                    class_level,
                    wisdom,
                    mantle_source,
                }),
                energy,
                amount,
                started: state.scene.encounter.seconds,
                expires,
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec![format!("Energy mantle: standard action and focus spent; {energy:?} resistance {amount} for {rounds} rounds, through second {expires}. Uses the highest applicable resistance, not additive stacking. Regaining focus is not required to maintain the timed effect. Source: {source}")])
    }
    pub fn select_divine_mind_power(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        power: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        if !active(d)
            || d.build_history.is_some()
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Record a sourced current-build Divine Mind power choice; historical acquisition requires advancement integration".into());
        }
        let acquisition = [5, 6, 8, 10, 12, 14, 16, 18, 20]
            .get(slot.checked_sub(1).ok_or("Power slots begin at one")? as usize)
            .copied()
            .ok_or("Divine Mind has nine supported known-power slots")?;
        if d.level_in_class("Divine Mind") < acquisition
            || d.divine_mind_powers.contains_key(&slot)
            || (1..slot).any(|prior| !d.divine_mind_powers.contains_key(&prior))
            || !mantle_granted(d, mantle)
        {
            return Err(
                "Fill acquired known-power slots in order from an actually acquired mantle".into(),
            );
        }
        let mantle_record = d
            .divine_mind_mantles
            .iter()
            .find(|(_, record)| record.mantle.eq_ignore_ascii_case(mantle))
            .ok_or("Mantle selection unavailable")?;
        if *mantle_record.0 > acquisition {
            return Err("This power slot precedes acquisition of the selected mantle".into());
        }
        let (def_id, def_name) = self.find_psionic_power(power).ok_or("Select a native psionic power definition; a spell or free-text power is not sufficient")?;
        let list: &[(u32, &str)] = match mantle.to_ascii_lowercase().as_str() {
            "chaos" => &[
                (1, "Destiny Dissonance"),
                (1, "Matter Agitation"),
                (2, "Distracting Shout"),
                (4, "Personality Parasite"),
                (5, "Catapsi"),
                (6, "Inconstant Location"),
                (8, "Chaos Fissure"),
            ],
            "communication" => &[
                (1, "Attraction"),
                (1, "Charm, Psionic"),
                (1, "Missive"),
                (1, "Telempathic Projection"),
                (2, "Missive, Mass"),
                (2, "Suggestion, Psionic"),
                (2, "Tongues, Psionic"),
                (4, "Correspond"),
                (5, "Metaconcert"),
                (9, "Metafaculty"),
            ],
            "conflict" => &[
                (1, "Metaphysical Weapon"),
                (1, "Prescience, Offensive"),
                (2, "Psionic Lion's Charge"),
                (3, "Dimension Slide"),
                (4, "Immovability"),
                (5, "Psychic Crush"),
                (5, "Graft Weapon"),
                (8, "Spirit of War"),
            ],
            "consumption" => &[
                (1, "Hungry Touch"),
                (2, "Feat Leech"),
                (4, "Power Leech"),
                (7, "Power Thief"),
                (7, "Decerebrate"),
                (9, "Apopsi"),
            ],
            "corruption and madness" => &[
                (1, "Daze, Psionic"),
                (1, "Primal Fear"),
                (2, "Brain Lock"),
                (3, "Mental Turmoil"),
                (4, "Mindwipe"),
                (7, "Decerebrate"),
                (7, "Insanity"),
                (9, "Microcosm"),
            ],
            "death" => &[
                (1, "Stygian Discernment"),
                (2, "Stygian Ray"),
                (3, "Speak with Dead, Psionic"),
                (4, "Death Urge"),
                (5, "Stygian Dominion"),
                (7, "Crisis of Life"),
                (8, "Recall Death"),
                (8, "Stygian Veil"),
            ],
            "deception" => &[
                (1, "Charm, Psionic"),
                (2, "Cloud Mind"),
                (2, "Concealing Amorpha"),
                (3, "False Sensory Input"),
                (3, "Escape Detection"),
                (6, "Cloud Mind, Mass"),
                (8, "Bend Reality"),
            ],
            "destruction" => &[
                (1, "Dissipating Touch"),
                (2, "Dissolving Touch"),
                (2, "Dissolving Weapon"),
                (3, "Dispel Psionics"),
                (6, "Disintegrate, Psionic"),
                (7, "Ultrablast"),
                (9, "Intellect Bomb"),
            ],
            "elements" => &[
                (1, "Control Flames"),
                (1, "Elemental Steward"),
                (2, "Control Air"),
                (2, "Earth Walk"),
                (3, "Breathless"),
                (5, "Adapt Body"),
                (6, "Blackstone Hammer"),
                (9, "Tornado Blast"),
            ],
            "evil" => &[
                (1, "Protection from Good, Psionic"),
                (2, "Death Knell, Psionic"),
                (4, "Planar Apotheosis"),
                (5, "Fiendish Conduit"),
                (6, "Planar Embrace"),
                (8, "Dark Despair"),
            ],
            "good" => &[
                (1, "Protection from Evil, Psionic"),
                (2, "Empathic Transfer"),
                (4, "Planar Apotheosis"),
                (5, "Celestial Conduit"),
                (6, "Planar Embrace"),
                (8, "Greater Glory"),
            ],
            "fate" => &[
                (1, "Precognition, Defensive"),
                (1, "Precognition, Offensive"),
                (2, "Clairvoyant Sense"),
                (4, "Remote Viewing"),
                (6, "Precognition, Greater"),
                (7, "Fate of One"),
                (9, "Metafaculty"),
            ],
            "justice" => &[
                (1, "Call Weaponry"),
                (2, "Call Armor"),
                (2, "Incite Bravery"),
                (2, "Zone of Truth, Psionic"),
                (4, "Aura Sight"),
                (4, "Discern Lies, Psionic"),
                (5, "True Seeing, Psionic"),
                (6, "Perfect Riposte"),
                (7, "Reddopsi"),
            ],
            "knowledge" => &[
                (1, "Call to Mind"),
                (1, "Detect Psionics"),
                (1, "Detect Teleportation"),
                (1, "Know Direction and Location"),
                (2, "Detect Hostile Intent"),
                (2, "Identify, Psionic"),
                (2, "Object Reading"),
                (3, "Touchsight"),
                (4, "Detect Remote Viewing"),
                (4, "Trace Teleport"),
                (6, "Psychometry"),
            ],
            "law" => &[
                (1, "Grip of Iron"),
                (1, "Hammer"),
                (2, "Psionic Lock"),
                (3, "Heavy Earth"),
                (4, "Immovability"),
                (4, "Steadfast Perception"),
                (5, "Tower of Iron Will"),
                (8, "Iron Body, Psionic"),
                (9, "Timeless Body"),
            ],
            "life" => &[
                (1, "Touch of Health"),
                (2, "From the Brink"),
                (3, "Body Purification"),
                (4, "Stygian Ward"),
                (5, "Psionic Revivify"),
                (6, "Mend Wounds"),
                (6, "Restoration, Psionic"),
                (8, "True Metabolism"),
            ],
            "light and darkness" => &[
                (1, "Control Light"),
                (1, "Elfsight"),
                (1, "My Light"),
                (2, "Claws of Darkness"),
                (4, "Light Beam"),
                (5, "Shadow Walk, Psionic"),
                (8, "Light Burst"),
            ],
            "magic" => &[
                (1, "Metaphysical Weapon"),
                (3, "Dispel Psionics"),
                (5, "Power Resistance"),
                (6, "Analyze Dweomer, Psionic"),
                (6, "Null Psionics Field"),
                (8, "Protection from Spells, Psionic"),
            ],
            "pain and suffering" => &[
                (1, "Disable"),
                (2, "Inflict Pain"),
                (2, "Recall Agony"),
                (3, "Empathic Transfer, Hostile"),
                (3, "Share Pain, Forced"),
                (4, "Empathic Feedback"),
                (5, "Psychotic Break"),
                (6, "Fuse Flesh"),
                (9, "Affinity Field, Pain"),
            ],
            "freedom" => &[
                (1, "Dimension Hop"),
                (2, "Hustle"),
                (4, "Fly, Psionic"),
                (5, "Freedom of Movement, Psionic"),
                (5, "Teleport, Psionic"),
                (6, "Evade Burst"),
                (8, "Teleport, Psionic Greater"),
            ],
            "guardian" => &[
                (1, "Deaden Blow"),
                (1, "Thicken Skin"),
                (2, "Damp Power"),
                (3, "Dispel Psionics"),
                (4, "Wall of Ectoplasm"),
                (5, "Protection from Psionics"),
                (6, "Mind over Energy"),
                (8, "Iron Body, Psionic"),
            ],
            "natural world" => &[
                (1, "Chameleon"),
                (1, "Metaphysical Claw"),
                (1, "Stone Mind"),
                (2, "Animal Affinity"),
                (2, "Psionic Scent"),
                (4, "Metamorphosis"),
                (5, "Oak Body"),
                (7, "Animate Plants, Psionic"),
                (9, "Earthquake, Psionic"),
            ],
            "mental power" => &[
                (1, "Mind Thrust"),
                (2, "Id Insinuation"),
                (2, "Mental Disruption"),
                (3, "Mind Trap"),
                (4, "Intellect Fortress"),
                (5, "Psychic Crush"),
                (6, "Cranial Deluge"),
                (8, "Hypercognition"),
            ],
            "physical power" => &[
                (1, "Adrenaline Boost"),
                (1, "Vigor"),
                (2, "Animal Affinity"),
                (3, "Graft Weapon"),
                (5, "Psychofeedback"),
                (7, "Oak Body"),
                (8, "True Metabolism"),
            ],
            "creation" => &[
                (1, "Astral Construct"),
                (1, "Minor Creation, Psionic"),
                (4, "Fabricate, Psionic"),
                (5, "Major Creation, Psionic"),
                (6, "Fabricate, Greater Psionic"),
                (9, "True Creation"),
            ],
            "energy" => &[
                (1, "Energy Ray"),
                (2, "Energy Push"),
                (3, "Energy Bolt"),
                (3, "Energy Burst"),
                (3, "Energy Wall"),
                (5, "Energy Manipulation"),
                (7, "Energy Wave"),
            ],
            "force" => &[
                (1, "Force Screen"),
                (1, "Deflection Field"),
                (2, "Concussion Blast"),
                (3, "Telekinetic Force"),
                (3, "Ethereal Volley"),
                (4, "Telekinetic Maneuver"),
                (6, "Concussive Detonation"),
                (8, "Telekinetic Sphere, Psionic"),
            ],
            "time" => &[
                (1, "Deceleration"),
                (2, "Sustenance"),
                (3, "Time Hop"),
                (5, "Anticipatory Strike"),
                (6, "Temporal Acceleration"),
                (8, "Time Hop, Mass"),
                (9, "Time Regression"),
            ],
            "repose" => &[
                (1, "Empty Mind"),
                (2, "Serenity"),
                (2, "Empathic Transfer"),
                (3, "Solicit Psicrystal"),
                (4, "Steadfast Perception"),
                (6, "Suspend Life"),
                (7, "Mind Blank, Personal"),
            ],
            "the planes" => &[
                (1, "Astral Traveler"),
                (3, "Astral Caravan"),
                (4, "Dimensional Anchor, Psionic"),
                (4, "Dismissal, Psionic"),
                (5, "Plane Shift, Psionic"),
                (6, "Planar Champion"),
                (7, "Ethereal Jaunt, Psionic"),
                (9, "Etherealness, Psionic"),
            ],
            _ => return Err(
                "This mantle's primary-source native power membership has not yet been transcribed"
                    .into(),
            ),
        };
        let power_level = list
            .iter()
            .find(|(_, name)| def_name.eq_ignore_ascii_case(name))
            .map(|(level, _)| *level)
            .ok_or("The native power does not belong to the selected transcribed mantle list")?;
        let (_, _, maximum) = pcgen_core::psionics::divine_mind_power_limits(acquisition);
        let wisdom = crate::feature_resolution::encounter_stats(d)
            .get("WIS")
            .copied()
            .ok_or("Wisdom unavailable")?;
        if power_level > maximum || wisdom < 10 + power_level as i32 {
            return Err("The acquisition slot's maximum power level and actual Wisdom must permit learning this power".into());
        }
        if d.divine_mind_powers
            .values()
            .any(|record| record.power.eq_ignore_ascii_case(&def_id))
        {
            return Err(
                "The same power cannot fill two known-power slots through different mantles".into(),
            );
        }
        let mut updated = d.clone();
        updated.divine_mind_powers.insert(
            slot,
            pcgen_core::character::DivineMindPower {
                power: def_id,
                mantle: mantle_record.1.mantle.clone(),
                power_level,
                acquisition_class_level: acquisition,
                character_level: d.total_level(),
                source: source.trim().into(),
            },
        );
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn activate_divine_mind_force(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_action: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::spellthief::require_supernatural_use(d, "self")?;
        if !actual_action
            || source.trim().is_empty()
            || source.len() > 4000
            || basic_aura_bonus(d, "self", pcgen_core::magic::DivineMindAura::Force) == 0
            || !crate::psionic_focus::focused(&d.class_play)
        {
            return Err("Require the actual acquired active Force aura, native psionic focus and sourced move action".into());
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|ledger| ledger.own_turn_open)
            .ok_or("Track the emitter's actual open own turn")?
            .turn;
        let recipients = d
            .class_play
            .scene
            .actors
            .keys()
            .filter(|actor| {
                basic_aura_bonus(d, actor, pcgen_core::magic::DivineMindAura::Force) > 0
            })
            .map(|actor| (actor.clone(), None))
            .collect();
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state)?;
        state.psionics.psionic_focus = None;
        state
            .psionics
            .divine_mind_force_grants
            .push(pcgen_core::magic::DivineMindForceGrant {
                turn,
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
                recipients,
            });
        crate::feature_resolution::finish(state,true,vec![format!("Force aura: move action and psionic focus spent. Each captured recipient's next attack ignores incorporeal 50% damage-ignore before the emitter's next own turn; any attack consumes the grant, including a miss or corporeal target. Ordinary concealment and nonmagical weapon immunity remain separate. Source: {source}")])
    }
    pub fn resolve_divine_mind_aura_healing(
        &self,
        d: &CharacterDraft,
        target: &str,
        aura: pcgen_core::magic::DivineMindAura,
        started: u64,
        source: &str,
        actual_continuous: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        use pcgen_core::magic::DivineMindAura::{Creation, NaturalWorld};
        if !actual_continuous
            || source.trim().is_empty()
            || source.len() > 4000
            || !matches!(aura, Creation | NaturalWorld)
            || basic_aura_bonus(d, target, aura) == 0
        {
            return Err("Confirm an uninterrupted actual Creation/Natural World healing interval, with no intervening injury, restoration or eligibility change requiring earlier event ordering".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the healing recipient")?;
        let eligible = match aura {
            Creation => actor.creature_type.eq_ignore_ascii_case("construct"),
            NaturalWorld => ["animal", "plant", "fey"]
                .iter()
                .any(|kind| actor.creature_type.eq_ignore_ascii_case(kind)),
            _ => false,
        };
        if !eligible || actor.dead {
            return Err("Creation heals constructs; Natural World heals animals, plants and fey. Neither restores dead or destroyed creatures".into());
        }
        if actor.body == pcgen_core::class_play::TargetBody::LivingConstruct {
            return Err(
                "Living-construct healing modifiers need their own source-resolved treatment"
                    .into(),
            );
        }
        let activation = d
            .class_play
            .psionics
            .divine_mind_auras
            .as_ref()
            .ok_or("No aura activation")?;
        let now = d.class_play.scene.encounter.seconds;
        if started < activation.seconds || started > now {
            return Err("The continuous healing interval must begin within the current aura activation and not in the future".into());
        }
        let level = d.level_in_class("Divine Mind");
        let interval = if level >= 17 {
            6
        } else if level >= 10 {
            60
        } else if level >= 5 {
            600
        } else {
            3600
        };
        let points = (now - started) / interval;
        if points == 0 {
            return Err("No full healing interval has elapsed".into());
        }
        let through = started + points * interval;
        if d.class_play
            .psionics
            .divine_mind_aura_healing
            .iter()
            .any(|record| {
                record.target == target
                    && record.aura == aura
                    && started < record.through
                    && record.started < through
            })
        {
            return Err(
                "This recipient's aura-healing interval overlaps a previously settled interval"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        crate::encounter_health::apply_healing(
            &mut state,
            target,
            i64::try_from(points).map_err(|_| "Healing amount overflow")?,
            false,
            &mut facts,
        )?;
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
                source: source.trim().into(),
            });
        facts.push(format!("{aura:?} heals {target}: {points} complete intervals of {interval} seconds, {started} through {through}; HP capped at actual maximum. Allegiance is irrelevant. Partial remaining time is not consumed. This records sourced continuous exposure, not a new action, resurrection or automatic movement history. Source: {source}"));
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn select_divine_mind_aura_energy(
        &self,
        d: &CharacterDraft,
        energy: pcgen_core::magic::Energy,
        source: &str,
        actual_activation: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual_activation
            || source.trim().is_empty()
            || source.len() > 4000
            || !matches!(
                energy,
                pcgen_core::magic::Energy::Cold
                    | pcgen_core::magic::Energy::Electricity
                    | pcgen_core::magic::Energy::Fire
            )
            || basic_aura_bonus(d, "self", pcgen_core::magic::DivineMindAura::Energy) == 0
        {
            return Err("Require an actual active acquired Energy aura and a sourced cold, electricity or fire choice at activation".into());
        }
        let aura = d
            .class_play
            .psionics
            .divine_mind_auras
            .as_ref()
            .ok_or("No aura activation")?;
        if aura.seconds != d.class_play.scene.encounter.seconds || aura.energy.is_some() {
            return Err("Choose energy once at this aura's activation second; changing energy requires a new legal aura activation".into());
        }
        let mut state = d.class_play.clone();
        state
            .psionics
            .divine_mind_auras
            .as_mut()
            .ok_or("Aura disappeared")?
            .energy = Some(energy);
        state
            .psionics
            .divine_mind_auras
            .as_mut()
            .ok_or("Aura disappeared")?
            .energy_source = Some(source.trim().into());
        crate::feature_resolution::finish(state,true,vec![format!("Energy aura activation selects {energy:?}, +{} energy damage per wielded weapon hit. The existing activation pays its action or meditation; this choice spends no additional action. Choice source: {source}",1+d.level_in_class("Divine Mind").min(20)/5)])
    }
    pub fn record_divine_mind_source_alignment(
        &self,
        d: &CharacterDraft,
        actor: &str,
        alignment: &str,
        source: &str,
        actual: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        axes(alignment)?;
        if !actual
            || source.trim().is_empty()
            || source.len() > 4000
            || actor == "self"
            || !d.class_play.scene.actors.contains_key(actor)
        {
            return Err("Record an actual registered source creature's alignment and evidence; self uses the character alignment".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_source_alignments.insert(
            actor.into(),
            pcgen_core::magic::DivineMindSourceAlignment {
                alignment: alignment.trim().into(),
                source: source.trim().into(),
                seconds: state.scene.encounter.seconds,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Actual source creature {actor} alignment {alignment} recorded for conditional saves. No alignment or spell descriptor changed. Source: {source}")])
    }
    pub fn record_divine_mind_resistance_baseline(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: [u32; 3],
        source: &str,
        conditional_excluded: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !conditional_excluded
            || included.iter().any(|value| *value > 100)
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Record actual included Fortitude/Reflex/Will resistance components and confirm conditional aura bonuses are excluded".into());
        }
        let saves = d
            .class_play
            .scene
            .defenses
            .get(target)
            .ok_or("Register recipient complete saves first")?;
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_resistance_baselines.insert(
            target.into(),
            pcgen_core::magic::DivineMindResistanceBaseline {
                included,
                saves: [saves.fortitude, saves.reflex, saves.will],
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Recipient {target} resistance components {included:?} bound to current complete saves; Law/Chaos conditional bonuses are excluded. Source: {source}")])
    }
    /// Conditional untyped aura saves never enter unconditional save totals.
    pub(crate) fn divine_mind_effect_save_bonus(
        &self,
        d: &CharacterDraft,
        target: &str,
        spell: &str,
        save: pcgen_core::magic::SaveKind,
    ) -> Result<i32, String> {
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
        let definition=self.pack().spells.values().find(|entry|entry.name.eq_ignore_ascii_case(spell) || entry.id.eq_ignore_ascii_case(spell)).ok_or("Life/Mental Power aura requires native effect descriptors before conditional saves")?;
        let death = definition
            .descriptors
            .iter()
            .any(|descriptor| descriptor.eq_ignore_ascii_case("Death"));
        let mind = definition.school.eq_ignore_ascii_case("Enchantment")
            || definition
                .descriptors
                .iter()
                .any(|descriptor| descriptor.eq_ignore_ascii_case("Mind-Affecting"));
        Ok((if death { life } else { 0 }) + (if mind { mental } else { 0 }))
    }
    pub fn record_divine_mind_grace_baseline(
        &self,
        d: &CharacterDraft,
        included: i32,
        source: &str,
        actual_total: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if d.level_in_class("Divine Mind") < 4
            || !actual_total
            || !(0..=500).contains(&included)
            || source.trim().is_empty()
            || source.len() > 4000
            || !d.class_play.scene.defenses.contains_key("self")
        {
            return Err("Record the single same-named Divine Grace contribution already included in all three registered self save totals, with actual source evidence".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_grace_baseline = Some((included, source.trim().into()));
        crate::feature_resolution::finish(state,true,vec![format!("Complete registered self saves include Divine Grace +{included} once across its class grants. Current eligibility replaces that amount; update this provenance whenever the entered save totals change. Source: {source}")])
    }
    pub fn record_divine_mind_fall(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_gross_violation: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if d.level_in_class("Divine Mind") == 0
            || !actual_gross_violation
            || source.trim().is_empty()
            || source.len() > 4000
            || d.class_play.psionics.divine_mind_fall.is_some()
        {
            return Err("Record an actual gross violation of the Divine Mind deity's ethics and bounded source evidence".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_fall = Some(pcgen_core::magic::DivineMindFall {
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        interrupt_aura_meditation(&mut state, "Gross violation removed Divine Mind abilities");
        crate::feature_resolution::finish(state,true,vec![format!("Divine Mind powers, abilities and further advancement lost pending appropriate atonement. Base statistics and weapon/armor/shield proficiencies remain; recorded choices are preserved. Source: {source}")])
    }
    pub fn record_divine_mind_atonement(
        &self,
        d: &CharacterDraft,
        source: &str,
        actual_completed_atonement: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if d.level_in_class("Divine Mind") == 0
            || !actual_completed_atonement
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Record actual completed appropriate atonement and its source; no ritual casting is granted".into());
        }
        let patron = d
            .divine_mind_patron
            .as_ref()
            .ok_or("Record the actual Divine Mind patron")?;
        if !compatible(&d.alignment, &patron.deity_alignment)? {
            return Err(
                "Restore alignment compatibility with the patron before recording atonement".into(),
            );
        }
        let mut state = d.class_play.clone();
        let fall = state
            .psionics
            .divine_mind_fall
            .take()
            .ok_or("No recorded Divine Mind violation awaits atonement")?;
        state
            .psionics
            .divine_mind_atonements
            .push(pcgen_core::magic::DivineMindAtonement {
                fall,
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec!["Appropriate Divine Mind atonement recorded; eligibility restored. This does not cast Atonement, refund spent resources or complete an interrupted meditation.".into()])
    }
    pub fn record_divine_mind_time_save_baseline(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: i32,
        source: &str,
        actual_total: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !active(d)
            || !actual_total
            || !(0..=1).contains(&included)
            || source.trim().is_empty()
            || source.len() > 4000
            || !d.class_play.scene.actors.contains_key(target)
            || !d.class_play.scene.defenses.contains_key(target)
        {
            return Err("Record an actual registered recipient/save total, its included Time-aura Reflex contribution (0 or 1) and source".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_time_save_baselines.insert(
            target.into(),
            pcgen_core::magic::DivineMindTimeSaveBaseline {
                included,
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Registered Reflex total for {target} includes {included} from Divine Mind Time aura. Current eligibility replaces this amount; re-record whenever the entered complete Reflex total changes. Source: {source}")])
    }
    /// Actual external actor totals are sourced; native morale replacement and
    /// the attack die determine contact before ordinary native hit reactions.
    pub fn resolve_divine_mind_ally_weapon_attack(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindAllyWeaponAttack,
    ) -> Result<crate::class_play::PlayResult, String> {
        use pcgen_core::magic::DivineMindAura::*;
        if !active(d)
            || !r.actual_context
            || r.source.trim().is_empty()
            || r.source.len() > 4000
            || r.event.trim().is_empty()
            || r.event.len() > 200
            || !(1..=20).contains(&r.die)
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
            .any(|value| *value > 100)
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
            || r.attacker == r.target
        {
            return Err("Record one unique actual weapon attack with bounded complete totals, actual morale provenance, confirmed critical multiplier and source evidence".into());
        }
        let attacker = d
            .class_play
            .scene
            .actors
            .get(&r.attacker)
            .ok_or("Register the actual attacker")?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&r.target)
            .ok_or("Register the actual defender")?;
        if r.attacker == "self"
            || !attacker.allied
            || attacker.dead
            || attacker.unconscious
            || target.dead
        {
            return Err("Use another registered conscious allied attacker and a living defender; self attacks have their own native resolver".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, &r.attacker, &r.target)?;
        if !r.traits.iter().any(|kind| {
            matches!(
                kind,
                pcgen_core::combat::WeaponTrait::Bludgeoning
                    | pcgen_core::combat::WeaponTrait::Piercing
                    | pcgen_core::combat::WeaponTrait::Slashing
            )
        }) {
            return Err("Record the actual physical weapon damage types".into());
        }
        if r.critical_multiplier > 1
            && crate::combat::immune(
                &d.class_play,
                &r.target,
                pcgen_core::class_play::BodyImmunity::CriticalHits,
            )
        {
            return Err("A critical-immune defender cannot supply a multiplied weapon-damage morale contribution".into());
        }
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
            weapon_energy(d, &r.attacker)?
        } else {
            None
        };
        let pain_bonus = wounded_weapon_bonus(d, &r.attacker, &r.target)?;
        let adjustment = (damage_morale as i32 - r.included_damage_morale as i32 + pain_bonus
            - r.included_pain_bonus as i32)
            * r.critical_multiplier as i32;
        let mut state = d.class_play.clone();
        let mut facts = Vec::new();
        if hit {
            let result = self.record_incoming_weapon_hit(
                d,
                &r.event,
                &r.attacker,
                &r.target,
                attack_total,
                r.weapon_source,
                r.traits.clone(),
            )?;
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
                source: r.source.trim().into(),
            },
        );
        facts.push(format!("Ally attack {}: total {attack_total} vs AC {ac}, hit {hit}. Current attack/defense morale {attack_morale}/{defense_morale}; Justice +{justice_bonus}; frozen weapon-damage morale/Pain adjustment {adjustment} (Pain +{pain_bonus}) (critical multiplier {}). Natural 1 misses and 20 hits. Ordinary action, reach, concealment and critical confirmation are sourced external facts; hit reactions and damage resolve separately. Source: {}",r.event,r.critical_multiplier,r.source));
        crate::feature_resolution::finish(state, hit, facts)
    }
    pub fn resolve_divine_mind_ally_perception(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindAllyPerception,
    ) -> Result<crate::class_play::PlayResult, String> {
        use pcgen_core::magic::DivineMindPerceptionCheck::*;
        if !active(d)
            || !r.actual_context
            || r.event.trim().is_empty()
            || r.event.len() > 200
            || d.class_play
                .psionics
                .divine_mind_perception_checks
                .contains_key(&r.event)
            || r.source.trim().is_empty()
            || r.source.len() > 4000
            || !(1..=20).contains(&r.die)
            || !(-500..=500).contains(&r.modifier)
            || r.included_morale > 100
            || r.other_morale > 100
            || r.included_time_bonus > 2
            || r.kind != Initiative && r.included_time_bonus != 0
            || r.dc.is_some_and(|dc| !(-1000..=1000).contains(&dc))
            || r.kind == Initiative && r.dc.is_some()
        {
            return Err("Record a unique actual allied Initiative/Listen/Spot check with a d20, complete modifier, included/other morale and source; initiative has no DC".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(&r.actor)
            .ok_or("Register the actual checking ally")?;
        if r.actor == "self" || !actor.allied || actor.dead || actor.unconscious {
            return Err("Use another registered conscious ally; self checks use the native derived character totals".into());
        }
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
            Listen => ["deaf", "deafened"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, &r.actor, condition)),
            Spot => ["blind", "blinded"]
                .iter()
                .any(|condition| crate::combat::condition(&d.class_play, &r.actor, condition)),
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
                source: r.source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,passed.unwrap_or(true),vec![format!("Time-aura initiative contribution: current {time_bonus}, already included {}; separate from morale and unchanged mantle-granted initiative bonuses.",r.included_time_bonus),format!("Allied {:?} {}: d20 {} + modifier {} - included morale {} + current highest morale {} = {total}; DC {:?}, passed {passed:?}, ordinary sensory failure {sensory_failure}. Natural 1/20 do not automatically decide skill or initiative checks. Initiative ordering, opposed-check ties and observation consequences remain separate. Source: {}",r.kind,r.event,r.die,r.modifier,r.included_morale,applied,r.dc,r.source)])
    }
    pub fn resolve_divine_mind_knowledge(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.resolve_mantle_knowledge(d, r)
    }
    pub fn resolve_mantle_knowledge(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.resolve_mantle_knowledge_with_fate(d, r, None)
    }
    pub fn resolve_mantle_knowledge_with_fate(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::DivineMindKnowledgeRequest,
        fate_class: Option<&str>,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !r.actual_context
            || r.question.trim().is_empty()
            || r.question.len() > 1000
            || r.source.trim().is_empty()
            || r.source.len() > 4000
            || !(1..=20).contains(&r.die)
            || !(0..=1000).contains(&r.dc)
            || !r.actual_ranks.is_finite()
            || !(0.0..=1000.0).contains(&r.actual_ranks)
            || !(-500..=500).contains(&r.modifier)
            || r.included_aura > 100
        {
            return Err("Record an actual stable lore question, valid die/DC, actual ranks/modifier provenance and bounded source evidence".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(&r.actor)
            .ok_or("Register the actual checking creature")?;
        if actor.dead || actor.unconscious || r.actor != "self" && !actor.allied {
            return Err(
                "Require a conscious self or registered allied creature for this Knowledge check"
                    .into(),
            );
        }
        let skill = self
            .pack()
            .skills
            .values()
            .find(|skill| {
                skill.name.eq_ignore_ascii_case(&r.skill) || skill.id.eq_ignore_ascii_case(&r.skill)
            })
            .ok_or("Choose a native Knowledge subskill")?;
        if !skill
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Knowledge"))
            && !skill.name.to_ascii_lowercase().starts_with("knowledge (")
        {
            return Err("This operation resolves Knowledge subskills only".into());
        }
        let key = serde_json::to_string(&(
            r.actor.as_str(),
            skill.id.as_str(),
            r.question.trim().to_ascii_lowercase(),
        ))
        .map_err(|error| error.to_string())?;
        if d.class_play
            .psionics
            .divine_mind_knowledge_checks
            .contains_key(&key)
        {
            return Err("This creature already checked this lore question in this field; thinking again does not permit a retry".into());
        }
        let ranks = if r.actor == "self" {
            d.skills
                .iter()
                .find(|(name, _)| {
                    name.eq_ignore_ascii_case(&skill.id) || name.eq_ignore_ascii_case(&skill.name)
                })
                .map_or(0.0, |(_, ranks)| *ranks)
        } else {
            r.actual_ranks
        };
        let mut check_context = d.clone();
        let fate_mantle_bonus = if let Some(class) = fate_class {
            if r.actor != "self" || r.spend_knowledge_focus {
                return Err("Fate applies to its owner's actual Knowledge check; one focus cannot pay both Knowledge and Fate".into());
            }
            crate::monk_actions::require_action_available(d)?;
            crate::fate_granted::consume(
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
        let mut mantle_sources = Vec::new();
        if r.actor == "self" && knowledge_mantle_trained(d) {
            if crate::ardent::mantle_granted(d, "Knowledge") {
                if let Some(record) = crate::ardent::granted_mantle(d, "Knowledge") {
                    mantle_sources.push(pcgen_core::magic::KnowledgeMantleSource {
                        class_id: "Ardent".into(),
                        acquisition_source: record.source.clone(),
                    });
                }
            }
            if mantle_granted(d, "Knowledge") {
                if let Some(record) = crate::divine_mind::granted_mantle(d, "Knowledge") {
                    mantle_sources.push(pcgen_core::magic::KnowledgeMantleSource {
                        class_id: "Divine Mind".into(),
                        acquisition_source: record.source.clone(),
                    });
                }
            }
        }
        let focus_bonus = if r.spend_knowledge_focus {
            if r.actor != "self" || !knowledge_mantle_trained(d) {
                return Err("Only self with acquired Knowledge mantle and actual focus can expend that focus for this Knowledge check".into());
            }
            crate::monk_actions::require_action_available(d)?;
            crate::spellthief::require_supernatural_use(d, "self")?;
            check_context.class_play.psionics.psionic_focus = None;
            5
        } else {
            0
        };
        let trained_mantle = r.actor == "self" && knowledge_mantle_trained(&check_context);
        if !ranks.is_finite() || ranks < 0.0 || ranks < 1.0 && r.dc > 10 && !trained_mantle {
            return Err("Untrained Knowledge permits only DC 10 or lower unless self has the active focused Knowledge mantle training grant; the aura alone does not grant training".into());
        }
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
            )?
        } else {
            i64::from(r.die) + i64::from(r.modifier) - i64::from(r.included_aura) + i64::from(aura)
        };
        let total = total
            .checked_add(i64::from(focus_bonus))
            .and_then(|value| value.checked_add(i64::from(fate_mantle_bonus)))
            .ok_or("Knowledge check bonus overflow")?;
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
                source: r.source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,passed,vec![format!("{} Knowledge {} for question {}: d20 {}, actual ranks {ranks}, total {total} vs DC {}, passed {passed}; aura {aura}; Knowledge focus bonus {focus_bonus}; Fate granted bonus {fate_mantle_bonus}. No extra ranks, automatic lore discovery or retry granted; natural 1/20 do not decide skill checks. Source: {}",r.actor,skill.name,r.question,r.die,r.dc,r.source)])
    }
    pub fn feint_with_deception_aura(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        opposed_die: u32,
        spend_focus: bool,
        source: &str,
        actual_context: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.feint_with_deception_aura_action(
            d,
            target,
            die,
            opposed_die,
            spend_focus,
            source,
            actual_context,
            None,
        )
    }
    pub fn feint_with_deception_aura_action(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
        opposed_die: u32,
        spend_focus: bool,
        source: &str,
        actual_context: bool,
        requested_action: Option<&str>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        if !actual_context
            || source.trim().is_empty()
            || source.len() > 4000
            || !(1..=20).contains(&die)
            || !(1..=20).contains(&opposed_die)
            || basic_aura_bonus(d, "self", pcgen_core::magic::DivineMindAura::Deception) == 0
        {
            return Err("Require an actual native Deception aura, two opposed d20s and sourced feint circumstances".into());
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self")?;
        let victim = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register feint target")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        if target == "self"
            || victim.dead
            || crate::targeting::distance(origin, victim) > origin.touch_reach_feet
            || !matches!(
                victim.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err(
                "Feint requires another accessible creature within actual melee reach".into(),
            );
        }
        let combat = d
            .class_play
            .scene
            .encounter
            .combat
            .get(target)
            .ok_or("Register actual target Intelligence, Sense Motive and BAB")?;
        if combat.intelligence == 0 {
            return Err("A nonintelligent creature cannot be feinted".into());
        }
        let penalty = if combat.intelligence <= 2 {
            8
        } else if !victim.creature_type.eq_ignore_ascii_case("humanoid") {
            4
        } else {
            0
        };
        let (bluff, favored) = self.favored_enemy_skill_check(d, target, "Bluff", die)?;
        let total = bluff + 2 - i64::from(penalty);
        let modifier = total - i64::from(die);
        let other = combat.sense_motive + combat.base_attack_bonus;
        let opposed = i64::from(opposed_die) + i64::from(other);
        if total == opposed && modifier == i64::from(other) {
            return Err(
                "Equal opposed totals and modifiers require rerolling both dice for this feint"
                    .into(),
            );
        }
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
        let action = crate::feature_resolution::choose_feint_action(best, requested_action)?;
        if spend_focus && action != "move" {
            return Err("The explicit Deception focus alternative requires its granted move action; omit focus expenditure to use another feint action".into());
        }
        let mut state = d.class_play.clone();
        crate::psionic_focus::refresh(&mut state);
        if spend_focus {
            if !crate::psionic_focus::focused(&state) {
                return Err(
                    "Deception's move-action alternative requires actual native focus".into(),
                );
            }
            crate::spellthief::require_supernatural_use(d, "self")?;
            crate::reactive_actions::spend_move_action(&mut state)?;
            state.psionics.psionic_focus = None;
        } else {
            match action {
                "swift" => crate::reactive_actions::spend_swift(&mut state)?,
                "move" => crate::reactive_actions::spend_move_action(&mut state)?,
                _ => crate::reactive_actions::spend_standard_action(&mut state)?,
            }
        }
        if passed {
            crate::feature_resolution::record_feint(
                &mut state,
                target,
                d.level_in_class("Beguiler") >= 2,
            )?;
        }
        crate::feature_resolution::finish(state,passed,vec![format!("Deception feint: Bluff {total} including +2 aura, source-qualified Favored Enemy +{favored} and -{penalty} creature penalty vs Sense Motive + BAB {opposed}, passed {passed}. {} action spent; focus spent {spend_focus}. Success binds existing next-melee Dexterity denial, with Surprise Casting spell eligibility at actual Beguiler 2; no attack or damage is created. Source: {source}",action)])
    }
    pub fn resolve_physical_power_check(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::PhysicalPowerCheckRequest,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.resolve_physical_power_check_from_mantle(d, r, None)
    }
    pub fn resolve_physical_power_check_from_mantle(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::PhysicalPowerCheckRequest,
        freedom_class: Option<&str>,
    ) -> Result<crate::class_play::PlayResult, String> {
        if freedom_class.is_some() && !r.spend_freedom_focus {
            return Err(
                "A Freedom source selection requires actual focus expenditure on this check".into(),
            );
        }
        if !r.actual_context
            || r.event.trim().is_empty()
            || r.event.len() > 200
            || d.class_play
                .psionics
                .physical_power_checks
                .contains_key(&r.event)
            || r.source.trim().is_empty()
            || r.source.len() > 4000
            || !(1..=20).contains(&r.die)
            || !(1..=20).contains(&r.opposed_die)
            || !(-500..=500).contains(&r.modifier)
            || !(-500..=500).contains(&r.opposing_modifier)
            || r.included_aura > 100
            || r.resist_bull_rush && (r.grapple || r.escape_artist || r.resist_or_escape)
            || ![0, 4].contains(&r.included_earth)
            || r.included_earth > 0 && (!r.resist_bull_rush || r.actor != "self")
            || r.escape_artist && (r.grapple || !r.resist_or_escape || r.included_aura != 0)
            || r.included_freedom > 7
            || (!(r.grapple || r.escape_artist) || !r.resist_or_escape) && r.included_freedom != 0
            || !r.grapple
                && !r.escape_artist
                && (!(1..=500).contains(&r.strength) || !(1..=500).contains(&r.opposing_strength))
        {
            return Err("Record one actual opposed Strength/grapple event, complete modifiers, included aura, tie-breaking scores and source evidence".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(&r.actor)
            .ok_or("Register the checking creature")?;
        let opponent = d
            .class_play
            .scene
            .actors
            .get(&r.opponent)
            .ok_or("Register the opponent")?;
        if r.actor == r.opponent
            || actor.dead
            || actor.unconscious
            || opponent.dead
            || r.actor != "self" && !actor.allied
        {
            return Err("Require a capable self/ally and a separate actual opponent".into());
        }
        if r.execute_pin_escape {
            if !r.escape_artist || r.actor != "self" || opponent.unconscious {
                return Err("Native pin escape currently requires self using Escape Artist against a conscious opponent; other checks remain check-only".into());
            }
            crate::monk_actions::require_action_available(d)?;
            crate::monk_actions::require_same_plane(&d.class_play, &r.actor, &r.opponent)?;
            if crate::spirit_form::incorporeal(&d.class_play, "self")
                || !d
                    .class_play
                    .scene
                    .encounter
                    .conditions
                    .iter()
                    .any(|condition| {
                        condition.target == r.actor
                            && condition.source == r.opponent
                            && condition.name == "pinned"
                            && condition.remaining_seconds != Some(0)
                    })
            {
                return Err("Require an actual active pin whose condition source is the registered opposing creature ID on the same plane".into());
            }
            if !d
                .class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|ledger| ledger.own_turn_open)
            {
                return Err("Native pin escape requires an open tracked own turn".into());
            }
        }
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
            facts.extend(crate::weaken_heart::trigger_attempt(
                &mut state,
                "self",
                &format!("pin-escape:{}", r.event),
                &r.source,
            )?);
        }
        let mut check_context = d.clone();
        check_context.class_play = state.clone();
        let modifier = if r.execute_pin_escape {
            // The native skill total already includes the current Freedom aura,
            // armor check penalty, ranks and supported effects. Do not apply
            // the caller's included-bonus replacement a second time.
            self.skill_check_total(&check_context, "Escape Artist", Some(r.die), true)?
                - i64::from(r.die)
        } else {
            i64::from(r.modifier) - i64::from(r.included_aura) + i64::from(aura)
                - i64::from(r.included_freedom)
                + i64::from(freedom)
        };
        let freedom_source = if r.spend_freedom_focus {
            if r.actor != "self" || !r.resist_or_escape || !(r.grapple || r.escape_artist) {
                return Err("Freedom mantle focus expenditure applies only to self resisting or escaping a grapple".into());
            }
            Some(crate::mantle_access::freedom_focus_source(
                d,
                freedom_class,
            )?)
        } else {
            None
        };
        let freedom_mantle = freedom_source
            .as_ref()
            .map_or(0, |source| source.manifester_level as i32);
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
        if total == opposed && own_tie == other_tie {
            return Err("Equal opposed totals and tie-breakers require rerolling both dice for this same event".into());
        }
        let passed = total > opposed || total == opposed && own_tie > other_tie;
        if r.execute_pin_escape {
            crate::reactive_actions::spend_standard_action(&mut state)?;
            if passed {
                // Breaking a pin does not escape the grapple or release other pins.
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
            facts.push(format!("Escape Artist pin escape {}: native skill modifier {modifier}, {total} vs {opposed}, passed {passed}. The native skill total includes current Freedom {freedom} once; caller skill modifier/included-Freedom fields are not used in this mode. Standard action spent on either result. Success converts only pins sourced to {} into grappling; other controls, positions and grapple sources remain. Source: {}",r.event,r.opponent,r.source));
            return crate::feature_resolution::finish(state, passed, facts);
        }
        facts.push(format!("Opposed physical check {} (Escape Artist {}): total {total} vs {opposed}, passed {passed}; current Physical Power {aura} replaces included {}; conditional Freedom {freedom}; Elements earth {earth} replaces included {}. No automatic natural-1/20 result. This check grants no action, grapple position, disarm or forced movement; those physical prerequisites/consequences require their own resolution. Source: {}",r.event,r.escape_artist,r.included_aura,r.included_earth,r.source));
        crate::feature_resolution::finish(state, passed, facts)
    }
    pub fn divine_mind_mindlink_member(
        &self,
        d: &CharacterDraft,
        actor: &str,
    ) -> Result<bool, String> {
        if basic_aura_bonus(d, actor, pcgen_core::magic::DivineMindAura::Communication) == 0 {
            return Ok(false);
        }
        let recipient = d
            .class_play
            .scene
            .actors
            .get(actor)
            .ok_or("Register the actual mindlink participant")?;
        if actor == "self" {
            return Ok(true);
        }
        if !recipient.willing() {
            return Ok(false);
        }
        Ok(crate::necromancy::score(&d.class_play, actor, "INT")? >= 3)
    }
    pub fn record_aura_mindlink_exchange(
        &self,
        d: &CharacterDraft,
        event: &str,
        sender: &str,
        recipient: &str,
        message: &str,
        source: &str,
        actual_exchange: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual_exchange
            || event.trim().is_empty()
            || event.len() > 200
            || d.class_play
                .psionics
                .aura_mindlink_exchanges
                .contains_key(event)
            || sender == recipient
            || message.trim().is_empty()
            || message.len() > 4000
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Identify one actual in-game telepathic exchange between distinct participants, with bounded message and source evidence".into());
        }
        if !self.divine_mind_mindlink_member(d, sender)?
            || !self.divine_mind_mindlink_member(d, recipient)?
        {
            return Err("Both participants must currently belong to the aura's willing, same-plane, in-range mindlink; leaving range breaks the link".into());
        }
        for actor in [sender, recipient] {
            if d.class_play
                .scene
                .actors
                .get(actor)
                .is_none_or(|actor| actor.dead || actor.unconscious)
                || ["unconscious", "sleeping", "asleep", "stunned", "dazed"]
                    .iter()
                    .any(|condition| crate::combat::condition(&d.class_play, actor, condition))
            {
                return Err("An actual exchange requires conscious, capable participants; no mind reading or compelled response is supplied".into());
            }
        }
        if sender == "self" {
            crate::time_mantle::require_no_due_damage(&d.class_play)?;
        }
        let mut state = d.class_play.clone();
        state.psionics.aura_mindlink_exchanges.insert(
            event.into(),
            pcgen_core::magic::AuraMindlinkExchange {
                sender: sender.into(),
                recipient: recipient.into(),
                message: message.trim().into(),
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("In-game mindlink exchange {event}: {sender} to {recipient}; common language is not required. This records communication only, without reading thoughts, influencing actions, revealing other creatures or sending any real-world message. Source: {source}")])
    }
    pub fn observe_death_aura(
        &self,
        d: &CharacterDraft,
        event: &str,
        observer: &str,
        target: &str,
        source: &str,
        actual_registered_target: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual_registered_target
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 4000
            || d.class_play
                .psionics
                .death_aura_observations
                .contains_key(event)
            || basic_aura_bonus(d, observer, pcgen_core::magic::DivineMindAura::Death) == 0
        {
            return Err("Record a unique actual Death-aura observation by a current eligible self/allied observer".into());
        }
        let reader = d
            .class_play
            .scene
            .actors
            .get(observer)
            .ok_or("Register the observer")?;
        let victim = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the actually known observed creature")?;
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the aura emitter")?;
        let radius = (5 + 5 * ((d.level_in_class("Divine Mind").min(20) - 1) / 2)).min(50);
        if reader.dead
            || reader.unconscious
            || crate::targeting::distance(origin, victim) > radius
            || crate::monk_actions::require_same_plane(&d.class_play, "self", target).is_err()
            || !matches!(
                victim.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err("Require a capable observer and actual creature within the current aura's same-plane accessible area".into());
        }
        use pcgen_core::class_play::TargetBody;
        if matches!(
            victim.body,
            TargetBody::Object | TargetBody::LivingConstruct
        ) {
            return Err("Objects are not creatures; living-construct deathwatch classification needs a dedicated source rule".into());
        }
        let condition = if victim.dead {
            "Dead or destroyed"
        } else {
            match victim.body {
                TargetBody::Undead => "Undead",
                TargetBody::Construct => "Neither alive nor dead",
                TargetBody::Living => {
                    let hp = d.class_play.scene.health.get(target).ok_or(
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
                _ => unreachable!(),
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
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Death aura observation {event}: {observer} perceives {target} as {condition}. Actual body/HP facts control the result rather than a displayed feigned-death label. No HP, immunity, hidden-creature discovery, spell slot or action is granted. Source: {source}")])
    }
    pub fn pinpoint_planar_aura_creature(
        &self,
        d: &CharacterDraft,
        event: &str,
        target: &str,
        source: &str,
        actual_creature: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual_creature
            || event.trim().is_empty()
            || event.len() > 200
            || d.class_play
                .psionics
                .planar_aura_locations
                .contains_key(event)
            || source.trim().is_empty()
            || source.len() > 4000
            || basic_aura_bonus(d, "self", pcgen_core::magic::DivineMindAura::ThePlanes) == 0
        {
            return Err("Record one actual planar-aura scan with an active eligible The Planes aura and source evidence".into());
        }
        let origin = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register emitter")?;
        let target_actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the actual scanned creature")?;
        if origin.unconscious || target_actor.body == pcgen_core::class_play::TargetBody::Object {
            return Err("A conscious observer and actual creature are required".into());
        }
        if !target_actor.creature_type.eq_ignore_ascii_case("outsider") {
            let subtypes = d.class_play.scene.actor_subtypes.get(target).ok_or(
                "Record actual subtypes to establish extraplanar eligibility for a nonoutsider",
            )?;
            if !subtypes
                .iter()
                .any(|subtype| subtype.eq_ignore_ascii_case("Extraplanar"))
            {
                return Err(
                    "Only outsiders or extraplanar creatures can be pinpointed by this aura".into(),
                );
            }
        }
        let radius = (5 + 5 * ((d.level_in_class("Divine Mind").min(20) - 1) / 2)).min(50);
        if crate::targeting::distance(origin, target_actor) > radius
            || crate::monk_actions::require_same_plane(&d.class_play, "self", target).is_err()
            || !matches!(
                target_actor.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err("The actual planar creature must be inside the same-plane aura area with line of effect".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.planar_aura_locations.insert(
            event.into(),
            pcgen_core::magic::PlanarAuraLocation {
                target: target.into(),
                seconds: state.scene.encounter.seconds,
                x: target_actor.x,
                y: target_actor.y,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("The Planes aura pinpoints {target} at ({}, {}) now. This is a time-bound location result, not visual sight, immunity removal, concealment negation, an attack or discovery of unregistered creatures. Source: {source}",target_actor.x,target_actor.y)])
    }
    pub fn change_divine_mind_auras_with_energy(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        energy: Option<pcgen_core::magic::Energy>,
        method: &str,
        meditation_started: Option<u64>,
        source: &str,
        actual_context: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.change_divine_mind_auras_with_options(
            d,
            auras,
            energy,
            None,
            method,
            meditation_started,
            source,
            actual_context,
        )
    }
    pub fn change_divine_mind_auras_with_options(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        energy: Option<pcgen_core::magic::Energy>,
        element: Option<pcgen_core::magic::MantleElement>,
        method: &str,
        meditation_started: Option<u64>,
        source: &str,
        actual_context: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        let uses_energy = auras.contains(&pcgen_core::magic::DivineMindAura::Energy);
        if uses_energy != energy.is_some()
            || energy.is_some_and(|energy| {
                !matches!(
                    energy,
                    pcgen_core::magic::Energy::Cold
                        | pcgen_core::magic::Energy::Electricity
                        | pcgen_core::magic::Energy::Fire
                )
            })
        {
            return Err("An Energy aura activation requires exactly one cold, electricity or fire selection; other aura sets have no energy selection".into());
        }
        if auras.contains(&pcgen_core::magic::DivineMindAura::Elements) != element.is_some() {
            return Err("An Elements aura activation requires exactly one air, earth, fire or water alignment; other aura sets have no elemental alignment".into());
        }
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
                .ok_or("Aura activation did not create a state")?;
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
                .ok_or("Aura activation did not create a state")?;
            aura.element = Some(element);
            aura.element_source = Some(source.trim().into());
            result.facts.push(format!("Elements aura alignment {element:?} selected with this activation. The separate Elements mantle focus choice is unchanged."));
        }
        Ok(result)
    }
    pub fn begin_divine_mind_aura_meditation(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        source: &str,
        actual_context: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Divine Mind");
        let cap = if level >= 20 {
            3
        } else if level >= 10 {
            2
        } else {
            1
        };
        if !active(d)
            || !actual_context
            || source.trim().is_empty()
            || source.len() > 4000
            || auras.is_empty()
            || auras.len() > cap
            || auras.iter().any(|aura| !aura_known(d, *aura))
            || auras
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != auras.len()
            || !self.divine_mind_patron_diagnostics(d).is_empty()
            || d.class_play
                .psionics
                .divine_mind_aura_meditations
                .last()
                .is_some_and(|session| session.completed.is_none() && session.interrupted.is_none())
        {
            return Err("Begin one actual sourced aura meditation with legal distinct choices and no ongoing aura meditation".into());
        }
        let mut state = d.class_play.clone();
        let started = state.scene.encounter.seconds;
        let ready = started
            .checked_add(3600)
            .ok_or("Aura meditation time overflow")?;
        state.psionics.divine_mind_aura_meditations.push(
            pcgen_core::magic::DivineMindAuraMeditation {
                auras: auras.to_vec(),
                started,
                ready,
                source: source.trim().into(),
                completed: None,
                interrupted: None,
            },
        );
        refresh_aura_meditation(&mut state);
        if state
            .psionics
            .divine_mind_aura_meditations
            .last()
            .is_some_and(|session| session.interrupted.is_some())
        {
            return Err("A capable conscious actor is required to begin aura meditation".into());
        }
        crate::feature_resolution::finish(state,true,vec![format!("Aura meditation began at {started}, ready at {ready}; existing active auras remain unchanged until actual completion. Source: {source}")])
    }
    pub fn abandon_divine_mind_aura_meditation(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        if source.trim().is_empty()
            || source.len() > 4000
            || !d
                .class_play
                .psionics
                .divine_mind_aura_meditations
                .last()
                .is_some_and(|session| session.completed.is_none() && session.interrupted.is_none())
        {
            return Err("Identify an ongoing aura meditation and actual abandonment source".into());
        }
        let mut state = d.class_play.clone();
        interrupt_aura_meditation(&mut state, source.trim());
        crate::feature_resolution::finish(state,true,vec!["Aura meditation abandoned; existing active auras retained, no completed hour banked.".into()])
    }
    pub fn change_divine_mind_basic_auras(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        method: &str,
        meditation_started: Option<u64>,
        source: &str,
        actual_context: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if auras.contains(&pcgen_core::magic::DivineMindAura::Elements) {
            return Err(
                "Use the aura-options activation to select Elements alignment atomically".into(),
            );
        }
        self.change_divine_mind_aura_state(
            d,
            auras,
            method,
            meditation_started,
            source,
            actual_context,
        )
    }
    fn change_divine_mind_aura_state(
        &self,
        d: &CharacterDraft,
        auras: &[pcgen_core::magic::DivineMindAura],
        method: &str,
        meditation_started: Option<u64>,
        source: &str,
        actual_context: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Divine Mind");
        let cap = if level >= 20 {
            3
        } else if level >= 10 {
            2
        } else {
            1
        };
        let distinct = auras.iter().collect::<std::collections::BTreeSet<_>>();
        if !active(d)
            || !actual_context
            || source.trim().is_empty()
            || source.len() > 4000
            || auras.is_empty()
            || auras.len() > cap
            || distinct.len() != auras.len()
            || auras.iter().any(|aura| !aura_known(d, *aura))
            || !self.divine_mind_patron_diagnostics(d).is_empty()
        {
            return Err("Choose distinct basic auras within actual class capacity, with a qualified patron and actual action/meditation evidence".into());
        }
        let mut state = d.class_play.clone();
        refresh_aura_meditation(&mut state);
        let mut actual_start = None;
        match method {
            "meditation"=>{
                let now=state.scene.encounter.seconds;
                let session=state.psionics.divine_mind_aura_meditations.last_mut().filter(|session|session.completed.is_none() && session.interrupted.is_none()).ok_or("Begin a native aura meditation first; interrupted/completed hours cannot be reused")?;
                if now<session.ready || session.ready!=session.started.checked_add(3600).ok_or("Aura meditation time overflow")?
                    || meditation_started.is_some_and(|start|start!=session.started) || session.auras.iter().collect::<std::collections::BTreeSet<_>>()!=distinct {
                    return Err("Complete the same actual uninterrupted native meditation hour and its originally selected auras".into());
                }
                actual_start=Some(session.started);session.completed=Some(now);
            },
            "standard" if level>=8=>crate::reactive_actions::spend_standard_action(&mut state)?,
            "move" if level>=14=>crate::reactive_actions::spend_move_action(&mut state)?,
            "swift" if level>=18=>crate::reactive_actions::spend_swift(&mut state)?,
            _=>return Err("Aura changes require an actual meditation hour, or standard/move/swift action at Divine Mind 8/14/18".into()),
        }
        state.psionics.divine_mind_auras = Some(pcgen_core::magic::DivineMindAuraState {
            element: None,
            element_source: None,
            energy: None,
            energy_source: None,
            active: auras.to_vec(),
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
            meditation_started: actual_start,
        });
        crate::feature_resolution::finish(state,true,vec![format!("Divine Mind basic auras set to {auras:?} by {method}. Capacity {cap}; range and typed morale bonuses use current class level and recipient geometry. Actual meditation continuity and externally untracked action availability are source facts. Source: {source}")])
    }
    pub fn record_divine_mind_aura_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !active(d) || source.trim().is_empty() || source.len() > 4000 {
            return Err("Record actual aura suppression/restoration and its source".into());
        }
        let mut state = d.class_play.clone();
        state.psionics.divine_mind_aura_suppression = if suppressed {
            Some((state.scene.encounter.seconds, source.trim().into()))
        } else {
            None
        };
        crate::feature_resolution::finish(state,true,vec![format!("Divine Mind psychic aura suppression {suppressed}. Selected auras are retained; other supernatural abilities require their own suppression provenance. Source: {source}")])
    }
    pub(crate) fn divine_mind_patron_diagnostics(&self, d: &CharacterDraft) -> Vec<String> {
        if d.level_in_class("Divine Mind") == 0 {
            return Vec::new();
        }
        let Some(patron) = &d.divine_mind_patron else {
            return vec!["Divine Mind requires a sourced native patron selection; no mantle or power eligibility is inferred from another class's deity".into()];
        };
        match compatible(&d.alignment, &patron.deity_alignment) {
            Ok(true) => Vec::new(),
            Ok(false) => {
                vec!["Divine Mind alignment opposes its recorded deity on an alignment axis".into()]
            }
            Err(error) => vec![error],
        }
    }
    pub fn select_divine_mind_patron(
        &self,
        d: &CharacterDraft,
        deity: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        if !active(d)
            || source.trim().is_empty()
            || source.len() > 4000
            || d.divine_mind_patron.is_some()
        {
            return Err("Select an unfilled acquired Divine Mind patron with actual source evidence; changing a patron requires a separate sourced transaction".into());
        }
        let definition = self
            .pack()
            .deities
            .values()
            .find(|entry| {
                entry.id.eq_ignore_ascii_case(deity) || entry.name.eq_ignore_ascii_case(deity)
            })
            .ok_or("Select a native deity with recorded alignment")?;
        let alignment = definition
            .alignment
            .as_deref()
            .ok_or("The deity needs sourced native alignment before patron qualification")?;
        if definition.valid_for_deity == Some(false)
            || definition.valid_for_follower == Some(false)
            || !compatible(&d.alignment, alignment)?
        {
            return Err("A Divine Mind cannot choose a deity opposed on either alignment axis; native follower eligibility also applies".into());
        }
        let mut updated = d.clone();
        updated.divine_mind_patron = Some(pcgen_core::character::DivineMindPatron {
            deity: definition.id.clone(),
            deity_alignment: alignment.into(),
            character_alignment: d.alignment.clone(),
            character_level: d.total_level(),
            source: source.trim().into(),
        });
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn divine_mind_mantle_options(&self, d: &CharacterDraft) -> Result<Vec<String>, String> {
        let patron = d
            .divine_mind_patron
            .as_ref()
            .ok_or("Select the Divine Mind patron first")?;
        if !compatible(&d.alignment, &patron.deity_alignment)? {
            return Err("Current alignment opposes the recorded deity".into());
        }
        let deity = self
            .pack()
            .deities
            .values()
            .find(|deity| deity.id == patron.deity)
            .ok_or("Recorded native deity is unavailable")?;
        let names=mantle_names(&deity.name).ok_or("This deity has no implemented source assignment in CPsi Table 1–4; do not infer mantles from Cleric domains")?;
        Ok(names.iter().map(|name| (*name).into()).collect())
    }
    pub fn select_divine_mind_mantle(
        &self,
        d: &CharacterDraft,
        slot: u32,
        mantle: &str,
        source: &str,
    ) -> Result<CharacterDraft, String> {
        if ![1, 6, 12].contains(&slot)
            || d.level_in_class("Divine Mind") < slot
            || d.divine_mind_mantles.contains_key(&slot)
            || source.trim().is_empty()
            || source.len() > 4000
            || [1, 6, 12]
                .iter()
                .any(|prior| *prior < slot && !d.divine_mind_mantles.contains_key(prior))
        {
            return Err("Fill an acquired unfilled Divine Mind mantle slot (1, 6, 12) in order with actual source evidence".into());
        }
        let mantle = self
            .divine_mind_mantle_options(d)?
            .into_iter()
            .find(|name| name.eq_ignore_ascii_case(mantle.trim()))
            .ok_or("Choose one of this deity's CPsi-assigned mantles")?;
        if d.divine_mind_mantles
            .values()
            .any(|record| record.mantle.eq_ignore_ascii_case(&mantle))
        {
            return Err("Choose a distinct additional mantle".into());
        }
        let mut updated = d.clone();
        updated.divine_mind_mantles.insert(
            slot,
            pcgen_core::character::DivineMindMantle {
                mantle,
                deity: d
                    .divine_mind_patron
                    .as_ref()
                    .ok_or("Patron missing")?
                    .deity
                    .clone(),
                character_level: d.total_level(),
                source: source.trim().into(),
            },
        );
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
    pub fn require_divine_mind_patron_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.psionics.divine_mind_sense_acquisition
            != after.class_play.psionics.divine_mind_sense_acquisition
        {
            return Err("Use the sourced Light and Darkness acquisition operation instead of rewriting its original mantle evidence".into());
        }
        if before.class_play.psionics.divine_mind_sense
            != after.class_play.psionics.divine_mind_sense
        {
            return Err("Use the sourced Light and Darkness acquisition operation rather than rewriting its sense choice through ordinary editing".into());
        }
        if before.class_play.psionics.physical_power_boosts
            != after.class_play.psionics.physical_power_boosts
        {
            return Err("Use Physical Power activation and actual duration transitions rather than rewriting timed benefits through ordinary editing".into());
        }
        if before.divine_mind_powers != after.divine_mind_powers {
            return Err("Use sourced Divine Mind power acquisition rather than rewriting known powers through ordinary editing".into());
        }
        if before.class_play.psionics.divine_mind_fall != after.class_play.psionics.divine_mind_fall
            || before.class_play.psionics.divine_mind_atonements
                != after.class_play.psionics.divine_mind_atonements
        {
            return Err("Use the sourced Divine Mind violation/atonement operations rather than rewriting standing through ordinary editing".into());
        }
        if before.class_play.psionics.divine_mind_fall.is_some()
            && after.level_in_class("Divine Mind") > before.level_in_class("Divine Mind")
        {
            return Err(
                "An ex-Divine Mind cannot gain Divine Mind levels before appropriate atonement"
                    .into(),
            );
        }
        if let Some(patron) = &before.divine_mind_patron {
            if after.divine_mind_patron.as_ref() != Some(patron) {
                return Err(
                    "Ordinary editing cannot replace a sourced Divine Mind patron acquisition"
                        .into(),
                );
            }
        }
        for (slot, record) in &before.divine_mind_mantles {
            if after.divine_mind_mantles.get(slot) != Some(record) {
                return Err("Ordinary editing cannot replace a recorded Divine Mind mantle".into());
            }
        }
        if after.level_in_class("Divine Mind") > 0 {
            if let Some(patron) = &after.divine_mind_patron {
                if !compatible(&after.alignment, &patron.deity_alignment)? {
                    return Err("Current Divine Mind alignment opposes the recorded patron on an alignment axis".into());
                }
            }
        }
        Ok(())
    }
}
