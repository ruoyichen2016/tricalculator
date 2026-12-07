use crate::{CharacterDraft, EngineError, EngineResult};

pub(crate) fn interrupt_blessing_rite(
    state: &mut pcgen_core::class_play::ClassPlay,
    source: &str,
) -> bool {
    let now = state.scene.encounter.seconds;
    let mut interrupted = false;
    if let Some(rite) = state
        .spirit
        .spirit_blessing_rites
        .last_mut()
        .filter(|rite| rite.ended.is_none() && !rite.completed)
    {
        rite.ended = Some((now, source.into()));
        interrupted = true;
    }
    if let Some(record) = state
        .spirit
        .spirit_warding_rites
        .last_mut()
        .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
    {
        record.rite.ended = Some((now, source.into()));
        interrupted = true;
    }
    if let Some(record) = state
        .spirit
        .favored_spirit_rites
        .last_mut()
        .filter(|record| record.rite.ended.is_none() && !record.rite.completed)
    {
        record.rite.ended = Some((now, source.into()));
        interrupted = true;
    }
    interrupted
}
pub(crate) fn refresh_blessing_rite(state: &mut pcgen_core::class_play::ClassPlay) {
    let incapable = state.scene.encounter.rage.is_some()
        || state
            .scene
            .actors
            .get("self")
            .is_none_or(|actor| actor.dead || actor.unconscious)
        || [
            "unconscious",
            "sleeping",
            "asleep",
            "paralyzed",
            "fascinated",
            "stunned",
            "dazed",
            "panicked",
            "cowering",
        ]
        .iter()
        .any(|name| crate::combat::condition(state, "self", name));
    if incapable {
        interrupt_blessing_rite(
            state,
            "Meditative blessing rite interrupted by incapacity/Rage",
        );
    }
}
/// Call only after an actual native alive-to-dead HP transition; never infer a
/// fresh death time merely by observing an actor that was imported already dead.
pub(crate) fn capture_damage_death(state: &mut pcgen_core::class_play::ClassPlay, target: &str) {
    capture_native_death(
        state,
        target,
        "Native HP or massive-damage death transition",
    );
}
pub(crate) fn capture_native_death(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    source: &str,
) {
    if state
        .scene
        .actors
        .get(target)
        .is_some_and(|actor| actor.dead)
    {
        state.spirit.recorded_deaths.insert(
            target.into(),
            pcgen_core::spirit_shaman::RecordedDeath {
                seconds: state.scene.encounter.seconds,
                source: source.into(),
                revived: None,
            },
        );
    }
}
/// Find the minimum actual damage recovery that raises a damaged zero score to
/// one. Keep permanent drain, enhancement components and temporary penalties.
pub(super) fn recall_ability_recovery(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
) -> EngineResult<std::collections::BTreeMap<String, u32>> {
    let mut recovery = std::collections::BTreeMap::new();
    let Some(actor) = state.divine.necromancy.actors.get(target) else {
        return Ok(recovery);
    };
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        if !actor.scores.contains_key(key) || crate::necromancy::score(state, target, key)? > 0 {
            continue;
        }
        let damage = actor.damage.get(key).copied().unwrap_or(0);
        if damage > 10000 {
            return Err(EngineError::invalid_input(
                "Recall Spirit ability recovery requires bounded actual damage records",
            ));
        }
        let mut probe = state.clone();
        probe
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or_else(|| EngineError::rule_failure("Ability profile disappeared"))?
            .damage
            .insert(key.into(), 0);
        if crate::necromancy::score(&probe, target, key)? == 0 {
            if key == "CON" {
                return Err(EngineError::rule_failure("Constitution remains zero after removing temporary damage; Recall Spirit does not cure permanent drain or an independent zero-score penalty"));
            }
            continue;
        }
        let (mut low, mut high) = (0, damage);
        while low < high {
            let middle = low + (high - low).div_ceil(2);
            probe
                .divine
                .necromancy
                .actors
                .get_mut(target)
                .ok_or_else(|| EngineError::rule_failure("Ability profile disappeared"))?
                .damage
                .insert(key.into(), middle);
            if crate::necromancy::score(&probe, target, key)? >= 1 {
                low = middle;
            } else {
                high = middle - 1;
            }
        }
        if damage > low {
            recovery.insert(key.into(), damage - low);
        }
    }
    Ok(recovery)
}
pub(crate) fn ghost_touch_weapon(d: &CharacterDraft, equipment: &str) -> bool {
    d.level_in_class("Spirit Shaman") >= 6
        && crate::spellthief::require_supernatural_use(d, "self").is_ok()
        && d.class_play
            .spirit
            .ghost_warrior_weapon
            .as_ref()
            .is_some_and(|record| {
                record.equipment == equipment
                    && record.held
                    && !record.suppressed
                    && !record.source.trim().is_empty()
            })
}
pub(crate) fn weakened(state: &pcgen_core::class_play::ClassPlay, target: &str) -> bool {
    state
        .spirit
        .weakened_spirits
        .iter()
        .any(|effect| effect.target == target && effect.expires > state.scene.encounter.seconds)
}
/// Weaken Spirits removes the corporeal-source damage-ignore defense, not the
/// subtype, its AC terms, or independent critical/precision immunity.
pub(crate) fn incorporeal_damage_ignore_active(
    state: &pcgen_core::class_play::ClassPlay,
    target: &str,
) -> bool {
    !weakened(state, target) && crate::spirit_form::incorporeal(state, target)
}
pub(crate) fn weakening_removes_reduction(rule: &pcgen_core::combat::PhysicalReduction) -> bool {
    use pcgen_core::combat::WeaponTrait;
    if rule
        .bypass
        .iter()
        .flatten()
        .any(|trait_| *trait_ == WeaponTrait::Adamantine)
    {
        return false;
    }
    rule.bypass.iter().flatten().any(|trait_| {
        matches!(
            trait_,
            WeaponTrait::Magic
                | WeaponTrait::Silver
                | WeaponTrait::ColdIron
                | WeaponTrait::Good
                | WeaponTrait::Evil
                | WeaponTrait::Lawful
                | WeaponTrait::Chaotic
        )
    })
}

pub(crate) fn interrupt_meditation(
    state: &mut pcgen_core::class_play::ClassPlay,
    source: &str,
) -> bool {
    crate::divine_mind::interrupt_aura_meditation(state, source);
    let now = state.scene.encounter.seconds;
    let Some(session) = state
        .spirit
        .spirit_meditation
        .as_mut()
        .and_then(|record| record.sessions.last_mut())
        .filter(|session| session.completed.is_none() && session.interrupted.is_none())
    else {
        return false;
    };
    session.interrupted = Some((now, source.into()));
    true
}
pub(crate) fn refresh_meditation(state: &mut pcgen_core::class_play::ClassPlay) {
    crate::psionic_focus::refresh(state);
    crate::divine_mind::refresh_aura_meditation(state);
    if state.spirit.spirit_meditation.is_none() {
        return;
    }
    let incapable = state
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
        .any(|name| crate::combat::condition(state, "self", name));
    if incapable {
        interrupt_meditation(
            state,
            "Quiet meditation interrupted by the current incapacity or Rage",
        );
    }
}
pub(crate) fn retrieved_cast(
    d: &CharacterDraft,
    request: &pcgen_core::magic::CastRequest,
) -> EngineResult<pcgen_core::spirit_shaman::RetrievedSpiritSpell> {
    let session = d
        .class_play
        .spirit
        .spirit_meditation
        .as_ref()
        .and_then(|record| {
            record
                .sessions
                .iter()
                .rev()
                .find(|session| session.retrieval_committed)
        })
        .ok_or_else(|| {
            EngineError::rule_failure(
                "Complete daily meditation and commit the retrieved variants before Spirit Shaman casting",
            )
        })?;
    if !session.recovery_applied {
        return Err(EngineError::rule_failure("Spirit Shaman retrieval is recorded, but its native spell recovery/recent-cast transaction is not yet applied"));
    }
    if request.instant_metamagic.is_some()
        || !request.sudden.is_empty()
        || request.divine_metamagic.is_some()
        || request.earth
        || request.versatile
        || request.inside_sanctum
    {
        return Err(EngineError::not_implemented("This retrieval-bound casting path does not support on-the-fly payment, Earth/Versatile conversion or dynamic Sanctum context; those require separate source-specific integration"));
    }
    session
        .retrieved
        .iter()
        .find(|spell| {
            spell.spell.eq_ignore_ascii_case(&request.spell)
                && spell.heighten_to == request.heighten_to
                && spell
                    .metamagic
                    .iter()
                    .copied()
                    .filter(|rule| *rule != pcgen_core::magic::SpellRule::Heighten)
                    .collect::<Vec<_>>()
                    == request.metamagic
        })
        .cloned()
        .ok_or_else(|| {
            EngineError::rule_failure(
                "This exact spell/metamagic/Heighten variant was not retrieved; base spell knowledge does not permit changing it while casting",
            )
        })
}

/// Additional printed categories that cannot be inferred from encounter types.
/// Evidence is supplied for the actual target, not as a new granted subtype.
pub use pcgen_core::spirit_shaman::SpiritEvidenceKind;

/// CD does not designate a caster level for these SLAs. Apply the general
/// SLA default (actual HD), not divine spellcasting's Spirit Shaman track.
pub(crate) fn spirit_sla_caster_level(d: &CharacterDraft) -> EngineResult<i32> {
    crate::concentration::default_sla_caster_level(d)
}

#[derive(Debug, Clone, Copy)]
pub struct ExternalSpiritDispel<'a> {
    pub event: &'a str,
    pub attacker: &'a str,
    pub caster_level: u32,
    pub die: u32,
    pub greater: bool,
    pub source: &'a str,
    pub casting_resolved: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct RecallSpiritRequest<'a> {
    pub target: &'a str,
    pub soul_free_willing: bool,
    pub body_and_cause_eligible: bool,
    pub suppressed: bool,
    pub defensive_die: Option<u32>,
    pub threats_resolved: bool,
    pub sr_waived: bool,
    pub source: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct ExorciseSpiritRequest<'a> {
    pub event: &'a str,
    pub host: &'a str,
    pub die: u32,
    pub suppressed: bool,
    pub access_confirmed: bool,
    pub source: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct GhostWarriorTouchRequest<'a> {
    pub event: &'a str,
    pub attacker: &'a str,
    pub die: u32,
    pub attack_bonus: i32,
    pub normal_ac: i32,
    pub ordinary_contact_confirmed: bool,
    pub suppressed: bool,
    pub source: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct ChastiseSpiritsRequest<'a> {
    pub damage_dice: &'a [u32],
    pub will_dice: &'a std::collections::BTreeMap<String, u32>,
    pub additional: &'a std::collections::BTreeMap<String, (SpiritEvidenceKind, String)>,
    pub massive_dice: &'a std::collections::BTreeMap<String, u32>,
    pub suppressed: bool,
    pub weaken_rounds: u32,
}

pub(super) struct ChastiseOutcome {
    pub(super) target: String,
    pub(super) die: u32,
    pub(super) bonus: i32,
    pub(super) saved: bool,
    pub(super) damage: i64,
    pub(super) fort: i32,
}
