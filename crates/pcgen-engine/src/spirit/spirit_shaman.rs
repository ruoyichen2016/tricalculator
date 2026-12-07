//! CD p.17: spirit eligibility is not synonymous with incorporeality or plane.
#[path = "ledger.rs"]
pub mod ledger;
use crate::{CharacterDraft, CharacterSnapshot, EffectState, Engine, EngineError, EngineResult};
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
fn recall_ability_recovery(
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

struct ChastiseOutcome {
    target: String,
    die: u32,
    bonus: i32,
    saved: bool,
    damage: i64,
    fort: i32,
}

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
    pub fn record_affliction_origin(
        &self,
        d: &CharacterDraft,
        poison: bool,
        index: usize,
        origin: pcgen_core::necromancy::AfflictionOrigin,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if origin == pcgen_core::necromancy::AfflictionOrigin::Unknown
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input("Supply an actual ordinary, magical or supernatural origin with bounded source evidence; unknown is not ordinary"));
        }
        let mut state = d.class_play.clone();
        if poison {
            let exposure = state
                .combat
                .tactics
                .poison_exposures
                .get_mut(index)
                .ok_or_else(|| EngineError::invalid_input("Unknown current poison exposure"))?;
            exposure.origin = origin;
            exposure.origin_source = source.trim().into();
        } else {
            let case = state
                .divine
                .necromancy
                .diseases
                .get_mut(index)
                .ok_or_else(|| EngineError::invalid_input("Unknown current disease case"))?;
            case.origin = origin;
            case.origin_source = source.trim().into();
        }
        crate::feature_resolution::finish(state,true,vec!["Actual affliction origin recorded on this case/exposure. No cure, saving throw, damage recovery or action is granted.".into()])
    }
    pub fn recall_spirit(
        &self,
        d: &CharacterDraft,
        req: RecallSpiritRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.recall_spirit_with_sr(d, req, None)
    }
    pub fn recall_spirit_with_sr(
        &self,
        d: &CharacterDraft,
        req: RecallSpiritRequest<'_>,
        sr_die: Option<u32>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.recall_spirit_with_activation(d, req, sr_die, &[])
    }
    pub fn recall_spirit_with_activation(
        &self,
        d: &CharacterDraft,
        req: RecallSpiritRequest<'_>,
        sr_die: Option<u32>,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
    ) -> EngineResult<crate::class_play::PlayResult> {
        let mut staged = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let working = ledger::hydrate_weekly_pool_into_draft(
            d,
            &staged,
            ledger::RECALL_SPIRIT_POOL_ID,
            ledger::RECALL_SPIRIT_WEEKLY_KEY,
            "Recall Spirit's weekly use is already spent",
        )?;
        let RecallSpiritRequest {
            target,
            defensive_die,
            threats_resolved,
            sr_waived,
            source,
            ..
        } = req;
        let ability_recovery = validate_recall_spirit_target(&working, req)?;
        let resistance = self.resolve_recall_spirit_sr(&working, target, sr_waived, sr_die)?;
        let spent = staged.weekly_resource_spent("spirit_shaman_recall");
        if spent >= 1 {
            return Err(EngineError::rule_failure(
                "Recall Spirit's weekly use is already spent",
            ));
        }
        if defensive_die.is_none() && !threats_resolved {
            return Err(EngineError::missing_evidence(
                "Resolve ordinary spell-like activation threats or supply defensive Concentration",
            ));
        }
        let now = working.class_play.scene.encounter.seconds;
        let mut facts = Vec::new();
        let mut state = working.class_play.clone();
        let mut passed = if let Some(die) = defensive_die {
            let total = self.actual_concentration_total(
                &working,
                &mut state,
                &mut staged,
                crate::concentration::ConcentrationRoll {
                    die,
                    event: &format!("recall-spirit-defensive:{}", working.class_play.revision),
                    source,
                    combat_casting: true,
                },
                &mut facts,
            )?;
            facts.push(format!("Defensive Recall Spirit activation: Concentration {total} vs DC 20; passed {}. Combat Casting applies to this defensive activation only.",total>=20));
            total >= 20
        } else {
            true
        };
        let (injuries_ok, injury_checks) = self.resolve_recall_spirit_injuries(
            &working,
            &mut state,
            &mut staged,
            injuries,
            &mut facts,
        )?;
        passed &= injuries_ok;
        crate::reactive_actions::spend_standard_action(&mut state, &d.encounter_ledger)?;
        staged.set_weekly_resource_spent("spirit_shaman_recall", spent + 1);
        passed &=
            self.resolve_grappled_casting_check(&working, &mut state, &mut staged, 5, &mut facts)?;
        if !passed {
            state
                .spirit
                .recall_spirit_uses
                .push(pcgen_core::spirit_shaman::RecallSpiritUse {
                    target: target.into(),
                    seconds: now,
                    source: source.trim().into(),
                    succeeded: false,
                    resistance: None,
                    ability_damage_restored: Default::default(),
                    cured_disease_sources: Vec::new(),
                    injury_checks,
                });
            facts.push("Recall Spirit activation failed Concentration; standard action and weekly use remain spent, with no revival or SR roll.".into());
            let play = crate::feature_resolution::finish(state, false, facts)?;
            return ledger::finalize_spirit_play(self, &working, staged, play);
        }
        if let Some(check) = &resistance {
            facts.push(format!("Recall Spirit SR: d20 {} + caster level {} + penetration {} = {} vs {}; passed {}. Natural 1/20 have no automatic result.",check.die,check.caster_level,check.penetration_bonus,check.total,check.resistance,check.passed));
        }
        let penetrated = resistance.as_ref().is_none_or(|check| check.passed);
        state
            .spirit
            .recall_spirit_uses
            .push(pcgen_core::spirit_shaman::RecallSpiritUse {
                target: target.into(),
                seconds: now,
                source: source.trim().into(),
                succeeded: penetrated,
                resistance,
                ability_damage_restored: if penetrated {
                    ability_recovery.clone()
                } else {
                    Default::default()
                },
                cured_disease_sources: Vec::new(),
                injury_checks,
            });
        if !penetrated {
            facts.push("Recall Spirit was resisted; standard action and weekly use remain spent, and the actual death/deadline is unchanged.".into());
            let play = crate::feature_resolution::finish(state, false, facts)?;
            return ledger::finalize_spirit_play(self, &working, staged, play);
        }
        apply_recall_spirit_recovery(&mut state, target, &ability_recovery, source, &mut facts)?;
        let play = crate::feature_resolution::finish(state, true, facts)?;
        ledger::finalize_spirit_play(self, &working, staged, play)
    }
    fn resolve_recall_spirit_sr(
        &self,
        d: &CharacterDraft,
        target: &str,
        sr_waived: bool,
        sr_die: Option<u32>,
    ) -> EngineResult<Option<pcgen_core::spirit_shaman::RecallSpiritResistance>> {
        let defense = self.encounter_spell_defenses(d, target)?;
        if defense.spell_resistance == 0 || sr_waived {
            return Ok(None);
        }
        let die = sr_die.filter(|die| (1..=20).contains(die)).ok_or_else(|| {
            EngineError::invalid_input(
                "Supply an actual caster-level d20 against the deceased target's nonwaived harmless SR",
            )
        })?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let has = |name: &str| {
            self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case(name)
                    && (crate::effects::ability_matches_draft(self.pack(), d, entity)
                        || snapshot.active_abilities.contains(&entity.id.key))
            })
        };
        let penetration_bonus = 2 * i32::from(has("Spell Penetration"))
            + 2 * i32::from(has("Greater Spell Penetration"));
        let caster_level = spirit_sla_caster_level(d)?;
        let total = i64::from(die) + i64::from(caster_level) + i64::from(penetration_bonus);
        Ok(Some(pcgen_core::spirit_shaman::RecallSpiritResistance {
            die,
            caster_level,
            penetration_bonus,
            resistance: defense.spell_resistance,
            total,
            passed: total >= i64::from(defense.spell_resistance),
        }))
    }
    fn resolve_recall_spirit_injuries(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ledger: &mut pcgen_core::encounter_ledger::EncounterLedger,
        injuries: &[pcgen_core::spelltheft::SpellLikeActivationInjury],
        facts: &mut Vec<String>,
    ) -> EngineResult<(bool, Vec<pcgen_core::spirit_shaman::RecallSpiritInjury>)> {
        if injuries.len() > 100 {
            return Err(EngineError::invalid_input(
                "Supply at most 100 distinct actual Recall Spirit activation injuries",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let mut seen = std::collections::BTreeSet::new();
        let mut injury_checks = Vec::new();
        let mut passed = true;
        for injury in injuries {
            let (damage, continuous, identity) = if let Some(index) =
                injury.hit_id.strip_prefix("damage:")
            {
                if d.class_play
                    .combat
                    .tactics
                    .incoming_weapon_hits
                    .contains_key(&injury.hit_id)
                {
                    return Err(EngineError::needs_ruling("Ambiguous legacy weapon/native damage identity; reconcile the event identity before resolving Concentration"));
                }
                let index = index.parse::<usize>().map_err(|_| {
                    EngineError::invalid_input("Invalid native damage event identity")
                })?;
                let event = d
                    .class_play
                    .combat
                    .native_damage_events
                    .get(index)
                    .ok_or_else(|| EngineError::invalid_input("Unknown native damage event"))?;
                if event.target != "self" || event.seconds != now || event.damage <= 0 {
                    return Err(EngineError::rule_failure(
                        "Select actual current native damage to the shaman during this activation",
                    ));
                }
                (
                    event.damage,
                    event.continuous,
                    event
                        .source_hit
                        .as_ref()
                        .map(|hit| format!("weapon:{hit}"))
                        .unwrap_or_else(|| format!("damage:{index}")),
                )
            } else {
                let hit = d
                    .class_play
                    .combat
                    .tactics
                    .incoming_weapon_hits
                    .get(&injury.hit_id)
                    .ok_or_else(|| {
                        EngineError::missing_evidence("Resolve the actual interrupting hit first")
                    })?;
                let damage = hit
                    .resolved_damage
                    .filter(|damage| *damage > 0)
                    .ok_or_else(|| {
                        EngineError::rule_failure(
                            "The activation injury must be an actual damaging resolved hit",
                        )
                    })?;
                if hit.target != "self" || hit.cancelled || hit.resolved_at != Some(now) {
                    return Err(EngineError::rule_failure("Recall Spirit injury evidence must be a current resolved hit on the shaman, actually occurring during this activation"));
                }
                (damage, false, format!("weapon:{}", injury.hit_id))
            };
            if !seen.insert(identity) {
                return Err(EngineError::rule_failure("The same injury cannot be checked again through a weapon-hit/native-damage alias"));
            }
            let total = self.actual_concentration_total(
                d,
                state,
                ledger,
                crate::concentration::ConcentrationRoll {
                    die: injury.die,
                    event: &format!(
                        "recall-spirit-injury:{}:{}",
                        d.class_play.revision, injury.hit_id
                    ),
                    source: &format!("Actual Recall Spirit injury {}", injury.hit_id),
                    combat_casting: false,
                },
                facts,
            )?;
            let basis = if continuous { damage / 2 } else { damage };
            let dc = basis
                .checked_add(15)
                .ok_or_else(|| EngineError::overflow("Recall Spirit injury DC overflow"))?;
            let survived = total >= dc;
            passed &= survived;
            injury_checks.push(pcgen_core::spirit_shaman::RecallSpiritInjury {
                hit: injury.hit_id.clone(),
                damage,
                continuous,
                die: injury.die,
                total,
                dc,
                passed: survived,
            });
            facts.push(format!("Recall Spirit activation injury {}: Concentration {total} vs DC {dc}, passed {survived}; continuous {continuous}. Spell level five included; no Combat Casting injury bonus or repeated damage.",injury.hit_id));
        }
        Ok((passed, injury_checks))
    }
    pub fn record_external_death(
        &self,
        d: &CharacterDraft,
        target: &str,
        seconds: u64,
        source: &str,
        actual_death_confirmed: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !actual_death_confirmed
            || seconds > d.class_play.scene.encounter.seconds
            || source.trim().is_empty()
            || source.len() > 1000
        {
            let msg = "Supply an actual past/current death event and bounded evidence; observing a dead actor does not establish when it died";
            return Err(if !actual_death_confirmed {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the deceased actor"))?;
        if !actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
            return Err(EngineError::rule_failure(
                "Use an actually dead creature actor; this operation does not kill a creature",
            ));
        }
        if d.class_play
            .spirit
            .recorded_deaths
            .get(target)
            .is_some_and(|event| event.revived.is_none())
        {
            return Err(EngineError::rule_failure("This death already has an authoritative time; do not replace it to reopen a revival deadline"));
        }
        let mut state = d.class_play.clone();
        state.spirit.recorded_deaths.insert(
            target.into(),
            pcgen_core::spirit_shaman::RecordedDeath {
                seconds,
                source: source.trim().into(),
                revived: None,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Death of {target} recorded at actual second {seconds}. No revival, deadline extension, HP edit or spell recovery is granted.")])
    }
    pub fn record_spirit_possession(
        &self,
        d: &CharacterDraft,
        host: &str,
        possessor: &str,
        source: &str,
        actual_possession: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        self.record_spirit_possession_at(
            d,
            host,
            possessor,
            d.class_play.scene.encounter.seconds,
            source,
            actual_possession,
        )
    }
    /// Record actual onset separately from entry time; an older possession is
    /// not expelled by a later blessing. Existing onset records are immutable.
    pub fn record_spirit_possession_at(
        &self,
        d: &CharacterDraft,
        host: &str,
        possessor: &str,
        began: u64,
        source: &str,
        actual_possession: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let staged = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        if ledger::is_exorcism_ban_active(&staged, host, possessor) {
            return Err(EngineError::rule_failure(
                "This possessor is barred from this same host by an active 24-hour Exorcism lockout in EncounterLedger",
            ));
        }
        if began > d.class_play.scene.encounter.seconds {
            return Err(EngineError::invalid_input(
                "Possession onset cannot be in the future",
            ));
        }
        if !actual_possession
            || host == possessor
            || source.trim().is_empty()
            || source.len() > 1000
        {
            let msg = "Supply distinct actual host/possessor actors and bounded evidence of an existing possession; this does not grant possession";
            return Err(if !actual_possession {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        for target in [host, possessor] {
            let actor =
                d.class_play.scene.actors.get(target).ok_or_else(|| {
                    EngineError::missing_evidence("Register both possession actors")
                })?;
            if actor.dead || actor.body == pcgen_core::class_play::TargetBody::Object {
                return Err(EngineError::rule_failure("Possession requires surviving creature actors, not an ordinary object or dead body"));
            }
        }
        if d.class_play
            .spirit
            .ended_spirit_possessions
            .iter()
            .any(|record| record.host == host && began <= record.ended)
        {
            return Err(EngineError::rule_failure("New possession onset overlaps an already ended possession on this host. Historical backfill or same-second ordering requires an ordered event record; do not reopen an ended event"));
        }
        if d.class_play.spirit.spirit_exorcisms.values().any(|event| {
            event.expelled
                && event.host == host
                && event.possessor == possessor
                && event.seconds <= began
                && began < event.seconds.saturating_add(86400)
        }) {
            return Err(EngineError::rule_failure("This actual possession onset falls within the native successful Exorcism's same-host/same-possessor 24-hour ban; waiting until registration cannot bypass it"));
        }
        if d.encounter_ledger
            .spirit_possession_ban_until(host, possessor)
            .is_some_and(|until| until > d.class_play.scene.encounter.seconds)
        {
            return Err(EngineError::rule_failure("This possessor is barred from this same host by a successful Spirit Shaman exorcism"));
        }
        if let Some(existing) = d.class_play.spirit.spirit_possessions.get(host) {
            if existing.possessor != possessor {
                return Err(EngineError::rule_failure("Resolve the host's existing distinct possessor before replacing the possession record"));
            }
            if existing.recorded_at != began {
                return Err(EngineError::rule_failure("An existing possession onset cannot be rewritten; resolve its actual end before recording a distinct event"));
            }
            let play = crate::feature_resolution::finish(d.class_play.clone(),true,vec!["Existing authoritative possession and original source/onset retained. A later blessing/circle does not expel an already present life force, and duplicate registration cannot rewrite its evidence.".into()])?;
            return ledger::finalize_spirit_play(self, d, staged, play);
        }
        self.check_possession_ward_and_blessing_blocks(d, host, possessor, began)?;
        let mut state = d.class_play.clone();
        state.spirit.spirit_possessions.insert(
            host.into(),
            pcgen_core::spirit_shaman::SpiritPossession {
                possessor: possessor.into(),
                source: source.trim().into(),
                recorded_at: began,
            },
        );
        let play = crate::feature_resolution::finish(state,true,vec!["Actual possession recorded. No alignment, mind-control condition, source spell, HP or creature location is invented.".into()])?;
        ledger::finalize_spirit_play(self, d, staged, play)
    }
    fn check_possession_ward_and_blessing_blocks(
        &self,
        d: &CharacterDraft,
        host: &str,
        possessor: &str,
        began: u64,
    ) -> EngineResult<()> {
        if !self.spirit_shaman_target_eligibility(d, possessor, None)? {
            return Ok(());
        }
        let now = d.class_play.scene.encounter.seconds;
        if began == now {
            if crate::spirit_warding::covers(d, host)? {
                return Err(EngineError::rule_failure("Warding of the Spirits currently covers this host and prevents a new spirit possession; the protection applies regardless of the possessor's spell resistance. An earlier possession is not expelled"));
            }
        } else if d.class_play.spirit.spirit_wardings.iter().any(|ward| {
            ward.created <= began
                && began < ward.expires
                && ward.ended.as_ref().is_none_or(|(ended, _)| began <= *ended)
        }) {
            return Err(EngineError::missing_evidence("Historical possession overlaps a possible Warding interval; current positions, paths and suppression cannot establish past coverage. Supply ordered historical source geometry before registering this onset"));
        }
        if host != "self" {
            return Ok(());
        }
        for blessing in d
            .class_play
            .spirit
            .past_spirit_blessings
            .iter()
            .chain(d.class_play.spirit.spirit_blessing.iter())
        {
            if began < blessing.created
                || blessing
                    .ended
                    .as_ref()
                    .is_some_and(|(ended, _)| began > *ended)
            {
                continue;
            }
            let protected = if began == now {
                blessing.ended.is_none() && !blessing.suppressed
            } else {
                let history = blessing.status_history.as_ref().ok_or_else(|| {
                    EngineError::missing_evidence(
                        "Historical possession overlaps a legacy blessing without suppression history; do not infer past protection from its current status",
                    )
                })?;
                if history.iter().any(|event| event.seconds == began) {
                    return Err(EngineError::needs_ruling("Possession and blessing status changed in the same historical second; their order needs explicit event-order integration"));
                }
                history
                    .iter()
                    .rev()
                    .find(|event| event.seconds <= began)
                    .map(|event| event.active)
                    .ok_or_else(|| {
                        EngineError::missing_evidence(
                            "Blessing history does not cover possession onset",
                        )
                    })?
            };
            if protected {
                return Err(EngineError::rule_failure("Blessing of the Spirits was active at possession onset and blocks this new spirit possession; an earlier possession is not expelled"));
            }
        }
        Ok(())
    }
    pub fn end_spirit_possession(
        &self,
        d: &CharacterDraft,
        host: &str,
        possessor: &str,
        source: &str,
        actual_end: bool,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if !actual_end || source.trim().is_empty() || source.len() > 1000 {
            let msg = "Confirm an actually resolved possession ending and its source; registration does not dispel or exorcise a creature";
            return Err(if !actual_end {
                EngineError::missing_evidence(msg)
            } else {
                EngineError::invalid_input(msg)
            });
        }
        let possession = d
            .class_play
            .spirit
            .spirit_possessions
            .get(host)
            .ok_or_else(|| {
                EngineError::rule_failure("No registered ongoing possession on this host")
            })?;
        if possession.possessor != possessor
            || possession.recorded_at > d.class_play.scene.encounter.seconds
        {
            return Err(EngineError::rule_failure("Match the actual ongoing possessor/host and its valid onset before recording an end"));
        }
        let mut state = d.class_play.clone();
        state.spirit.spirit_possessions.remove(host);
        state.spirit.ended_spirit_possessions.push(
            pcgen_core::spirit_shaman::EndedSpiritPossession {
                host: host.into(),
                possession: possession.clone(),
                ended: state.scene.encounter.seconds,
                source: source.trim().into(),
                exorcism: None,
            },
        );
        crate::feature_resolution::finish(state,true,vec!["Actual possession end recorded with original onset/source retained. No action, dispel, expulsion, new immunity, same-host ban, body movement or removal of independent control effects is granted. Existing Exorcism bans remain unchanged.".into()])
    }
    pub fn exorcise_spirit(
        &self,
        d: &CharacterDraft,
        req: ExorciseSpiritRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let (possession, total, dc) = self.validate_exorcise_spirit(d, req)?;
        let ExorciseSpiritRequest {
            event,
            host,
            die,
            source,
            ..
        } = req;
        let expelled = total >= dc;
        let mut state = d.class_play.clone();
        let mut next_ledger = ledger::prepare_staged_ledger(
            &d.encounter_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        crate::reactive_actions::spend_full_round_action(&mut state, &d.encounter_ledger)?;
        if expelled {
            state.spirit.spirit_possessions.remove(host);
            state.spirit.ended_spirit_possessions.push(
                pcgen_core::spirit_shaman::EndedSpiritPossession {
                    host: host.into(),
                    possession: possession.clone(),
                    ended: state.scene.encounter.seconds,
                    source: source.trim().into(),
                    exorcism: Some(event.trim().into()),
                },
            );
            let until = state
                .scene
                .encounter
                .seconds
                .checked_add(86400)
                .ok_or_else(|| EngineError::overflow("Exorcism protection expiry overflow"))?;
            next_ledger.set_spirit_possession_ban(host, &possession.possessor, until);
        }
        state.spirit.spirit_exorcisms.insert(
            event.trim().into(),
            pcgen_core::spirit_shaman::SpiritExorcism {
                host: host.into(),
                possessor: possession.possessor.clone(),
                seconds: state.scene.encounter.seconds,
                die,
                total,
                dc,
                expelled,
                source: format!(
                    "{}; possession evidence: {}",
                    source.trim(),
                    possession.source
                ),
            },
        );
        let play = crate::feature_resolution::finish(state, expelled, vec![format!("Spirit Shaman Exorcism: class-level check {total} vs DC {dc}, expelled {expelled}. Full-round action spent on either result; natural 1/20 do not automatically decide this check. Success clears this registered possession and bars this same possessor/host pair for 24 hours. Source-specific emergence, body return, source effects and placement still require possession-method resolution; no other enchantment or possession is removed.")])?;
        ledger::finalize_spirit_play(self, d, next_ledger, play)
    }
    fn validate_exorcise_spirit<'a>(
        &self,
        d: &'a CharacterDraft,
        req: ExorciseSpiritRequest<'_>,
    ) -> EngineResult<(&'a pcgen_core::spirit_shaman::SpiritPossession, i64, i64)> {
        let ExorciseSpiritRequest {
            event,
            host,
            die,
            suppressed,
            access_confirmed,
            source,
        } = req;
        crate::spellthief::require_supernatural_use(d, "self")?;
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        let level = d.level_in_class("Spirit Shaman");
        let input_invalid = !(1..=20).contains(&die)
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000;
        if level < 13
            || suppressed
            || !access_confirmed
            || input_invalid
            || d.class_play
                .spirit
                .spirit_exorcisms
                .contains_key(event.trim())
        {
            let msg = "Require unsuppressed Spirit Shaman 13, a unique full-round attempt, actual d20 and sourced access to the possessed host";
            return Err(if !access_confirmed {
                EngineError::missing_evidence(msg)
            } else if input_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
        if actor.dead
            || actor.unconscious
            || ["paralyzed", "fascinated", "panicked", "cowering"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err(EngineError::rule_failure(
                "The shaman cannot perform the exorcism full-round action",
            ));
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
            return Err(EngineError::rule_failure(
                "Exorcism during confusion requires Act Normally",
            ));
        }
        crate::monk_actions::require_same_plane(&d.class_play, "self", host)?;
        let possession = d
            .class_play
            .spirit
            .spirit_possessions
            .get(host)
            .ok_or_else(|| EngineError::missing_evidence("Record the actual possession first"))?;
        let victim = d
            .class_play
            .scene
            .actors
            .get(host)
            .ok_or_else(|| EngineError::missing_evidence("Register the host"))?;
        if victim.dead {
            return Err(EngineError::rule_failure(
                "A dead host needs source-specific possession/death resolution",
            ));
        }
        if d.class_play
            .scene
            .actors
            .get(&possession.possessor)
            .is_none_or(|actor| actor.dead)
        {
            return Err(EngineError::rule_failure("The recorded possessor is unavailable or dead; reconcile the possession source before exorcising it"));
        }
        crate::necromancy::require_actor(&d.class_play, &possession.possessor)?;
        let hd = d
            .class_play
            .scene
            .encounter
            .combat
            .get(&possession.possessor)
            .filter(|facts| facts.hit_dice > 0)
            .ok_or_else(|| EngineError::missing_evidence("Record the possessor's actual Hit Dice"))?
            .hit_dice;
        let enemy_charisma =
            (crate::necromancy::score(&d.class_play, &possession.possessor, "CHA")? - 10)
                .div_euclid(2);
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let charisma = (*snapshot
            .stats
            .get("CHA")
            .ok_or_else(|| EngineError::missing_evidence("Shaman Charisma unavailable"))?
            - 10)
            .div_euclid(2);
        let effective_level = level.saturating_sub(
            crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32,
        );
        let total = i64::from(die) + i64::from(effective_level) + i64::from(charisma);
        let dc = 10 + i64::from(hd) + i64::from(enemy_charisma);
        Ok((possession, total, dc))
    }
    pub fn record_ghost_warrior_weapon(
        &self,
        d: &CharacterDraft,
        held: bool,
        suppressed: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if d.level_in_class("Spirit Shaman") < 6 || source_invalid {
            let msg = "Require Spirit Shaman 6 and current held-weapon/suppression evidence";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let weapon = d
            .class_play
            .combat
            .combat_state
            .weapon
            .as_ref()
            .ok_or_else(|| EngineError::missing_evidence("Select the actual melee weapon first"))?;
        if !self.pack().equipment.contains_key(&weapon.equipment) {
            return Err(EngineError::rule_data(
                "Selected weapon definition unavailable",
            ));
        }
        let mut state = d.class_play.clone();
        state.spirit.ghost_warrior_weapon = Some(pcgen_core::spirit_shaman::GhostWarriorWeapon {
            equipment: weapon.equipment.clone(),
            held,
            suppressed,
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec!["Ghost Warrior held-weapon facts recorded for the selected weapon. Ghost touch is conditional while held and unsuppressed; no enhancement bonus, permanent item property, draw action or DR bypass is granted. Update these facts after releasing/disarming the weapon.".into()])
    }
    pub fn queue_incorporeal_melee(
        &self,
        d: &CharacterDraft,
        target: &str,
        die: u32,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let die_invalid = !(1..=100).contains(&die);
        if die_invalid
            || d.encounter_ledger.next_incorporeal_melee().is_some()
            || !crate::spirit_form::incorporeal(&d.class_play, target)
        {
            let msg = "Queue one separate damage-ignore percentile for a current incorporeal target; clear an earlier queue first";
            return Err(if die_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_next_incorporeal_melee(Some((target, state.scene.encounter.seconds, die)));
        crate::feature_resolution::finish_ledger(state, ledger, true, vec!["Queued one current melee incorporeal damage-ignore percentile. It is consumed by the next melee attack even if it misses or attacks another target, and is separate from concealment/Blind-Fight.".into()])
    }
    pub fn clear_incorporeal_melee(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_next_incorporeal_melee(None);
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec!["Pending incorporeal melee percentile cleared.".into()],
        )
    }
    /// Resolve only contact for an externally spent incoming incorporeal touch.
    /// Its source-specific damage/ability effects must not be treated as weapon
    /// damage merely to use the incoming physical-weapon ledger.
    pub fn resolve_ghost_warrior_touch(
        &self,
        d: &CharacterDraft,
        req: GhostWarriorTouchRequest<'_>,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let GhostWarriorTouchRequest {
            event,
            attacker,
            die,
            attack_bonus,
            normal_ac,
            ordinary_contact_confirmed,
            suppressed,
            source,
        } = req;
        let input_invalid = !(1..=20).contains(&die)
            || !(-1000..=1000).contains(&attack_bonus)
            || !(-1000..=1000).contains(&normal_ac)
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000;
        if d.level_in_class("Spirit Shaman") < 6
            || suppressed
            || !ordinary_contact_confirmed
            || input_invalid
            || d.class_play
                .spirit
                .ghost_warrior_touches
                .contains_key(event.trim())
        {
            let msg = "Require unsuppressed Spirit Shaman 6, a unique incoming touch event, valid d20, sourced current complete attack bonus/normal AC and confirmed ordinary physical contact circumstances";
            return Err(if !ordinary_contact_confirmed {
                EngineError::missing_evidence(msg)
            } else if input_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        crate::spellthief::require_supernatural_use(d, "self")?;
        let origin =
            d.class_play.scene.actors.get(attacker).ok_or_else(|| {
                EngineError::missing_evidence("Register the incorporeal attacker")
            })?;
        let target =
            d.class_play.scene.actors.get("self").ok_or_else(|| {
                EngineError::missing_evidence("Register the Spirit Shaman defender")
            })?;
        if attacker == "self"
            || origin.dead
            || origin.unconscious
            || target.dead
            || crate::targeting::distance(origin, target) > origin.touch_reach_feet
            || !matches!(
                target.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
            || !crate::spirit_form::incorporeal(&d.class_play, attacker)
        {
            return Err(EngineError::rule_failure("Use an actual capable separate incorporeal attacker in reach of the surviving defender; ordinary corporeal and remote-touch attacks need their own workflow"));
        }
        crate::monk_actions::require_same_plane(&d.class_play, attacker, "self")?;
        crate::necromancy::require_actor(&d.class_play, attacker)?;
        if self.spirit_shaman_target_eligibility(d, attacker, None)?
            && (d
                .class_play
                .spirit
                .spirit_blessing
                .as_ref()
                .is_some_and(|blessing| blessing.ended.is_none() && !blessing.suppressed)
                || crate::spirit_warding::covers(d, "self")?)
        {
            let native_ac = self.knight_ac_against(d, attacker, false)?;
            if normal_ac != native_ac {
                return Err(EngineError::rule_failure(format!("With an active spirit blessing, supply native current normal AC {native_ac}, including its nonstacking deflection adjustment; exceptional external AC components need separate integration")));
            }
        }
        let contact = die == 20
            || die != 1 && i64::from(die) + i64::from(attack_bonus) >= i64::from(normal_ac);
        let mut state = d.class_play.clone();
        state.spirit.ghost_warrior_touches.insert(
            event.trim().into(),
            pcgen_core::spirit_shaman::GhostWarriorTouch {
                attacker: attacker.into(),
                seconds: state.scene.encounter.seconds,
                die,
                attack_bonus,
                normal_ac,
                contact,
                source: source.trim().into(),
            },
        );
        crate::combat::note_confusion_attack(d, &mut state, attacker, "self");
        crate::feature_resolution::finish(state,contact,vec![format!("Ghost Warrior incoming incorporeal touch {event}: d20 {die} + {attack_bonus} vs normal AC {normal_ac}, contact {contact}. Normal armor/shield/natural-armor contributions remain eligible rather than using touch AC. Current complete totals and ordinary contact circumstances are sourced; no defender action, attacker action refresh, damage, critical or source ability effect is granted/replayed.")])
    }
    pub fn recover_spirit_spells(
        &self,
        d: &CharacterDraft,
        prior: &[pcgen_core::spirit_shaman::SpiritSlotExpenditure],
        complete_prior_history: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        let now = d.class_play.scene.encounter.seconds;
        let record = d
            .class_play
            .spirit
            .spirit_meditation
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("No native daily meditation"))?;
        let session = record
            .sessions
            .last()
            .filter(|session| {
                session.completed == Some(now)
                    && session.retrieval_committed
                    && !session.recovery_applied
                    && session.interrupted.is_none()
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Recover once at the actual completed meditation after committing its retrieved selections",
                )
            })?;
        let input_invalid = source.trim().is_empty() || source.len() > 1000 || prior.len() > 1000;
        if session.class_level != d.level_in_class("Spirit Shaman") || input_invalid {
            let msg = "Require unchanged class level and a bounded recovery/history source";
            return Err(if input_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        if d.class_play
            .divine
            .necromancy
            .timed_negative_levels
            .iter()
            .any(|loss| loss.target == "self" && loss.expires > now)
        {
            return Err(EngineError::not_implemented("Spirit Shaman recovery with active timed negative-level slot losses requires its dedicated track-choice integration before recovery"));
        }
        let tracking = record.cast_tracking_started.ok_or_else(|| {
            EngineError::missing_evidence("Native cast-history coverage is unavailable")
        })?;
        let cutoff = now.saturating_sub(28800);
        if (now < 28800 || tracking > cutoff) && !complete_prior_history {
            return Err(EngineError::missing_evidence("Confirm complete actual spell-slot expenditure history for the part of the preceding eight hours before native tracking began, including an explicit empty history if none"));
        }
        if !prior.is_empty()
            && record
                .sessions
                .iter()
                .any(|session| session.recovery_applied)
        {
            return Err(EngineError::rule_failure("Pre-tracking history was already established by an earlier recovery; do not submit it again"));
        }
        let mut recent = std::collections::BTreeMap::<u32, u32>::new();
        for event in prior {
            if event.seconds < cutoff
                || event.seconds >= tracking
                || event.seconds > now
                || event.level > 9
                || event.count == 0
                || event.count > 1000
            {
                return Err(EngineError::invalid_input("External history covers only actual bounded expenditures in the preceding eight hours before native tracking; do not duplicate native events"));
            }
        }
        for event in record
            .expenditures
            .iter()
            .chain(prior)
            .filter(|event| event.seconds >= cutoff && event.seconds <= now)
        {
            let count = recent.entry(event.level).or_default();
            *count = count.checked_add(event.count).ok_or_else(|| {
                EngineError::overflow("Recent Spirit Shaman expenditure overflow")
            })?;
        }
        let mut state = d.class_play.clone();
        state
            .scene
            .resources
            .slots_spent
            .retain(|class, _| !class.eq_ignore_ascii_case("Spirit Shaman"));
        state
            .scene
            .resources
            .slots_spent
            .insert("spirit shaman".into(), recent.clone());
        let record = state
            .spirit
            .spirit_meditation
            .as_mut()
            .ok_or_else(|| EngineError::rule_failure("Meditation disappeared"))?;
        record.expenditures.extend_from_slice(prior);
        let session = record
            .sessions
            .last_mut()
            .ok_or_else(|| EngineError::rule_failure("Meditation disappeared"))?;
        session.recovery_applied = true;
        session
            .source
            .push_str(&format!("; recovery/history: {}", source.trim()));
        crate::feature_resolution::finish(state,true,vec![format!("Spirit Shaman daily spell recovery applied once; preceding-eight-hour expenditure remains unavailable by slot level: {recent:?}. Other class slots, daily powers and existing spell effects are preserved. Recovery source: {}",source.trim())])
    }
    pub fn commit_spirit_retrieval(
        &self,
        d: &CharacterDraft,
        spells: &[String],
    ) -> EngineResult<CharacterDraft> {
        let choices = spells
            .iter()
            .map(|spell| pcgen_core::spirit_shaman::SpiritRetrievalChoice {
                spell: spell.clone(),
                metamagic: Vec::new(),
                heighten_to: None,
            })
            .collect::<Vec<_>>();
        self.commit_spirit_retrieval_variants(d, &choices)
    }
    pub fn commit_spirit_retrieval_variants(
        &self,
        d: &CharacterDraft,
        spells: &[pcgen_core::spirit_shaman::SpiritRetrievalChoice],
    ) -> EngineResult<CharacterDraft> {
        if d.build_history.is_some() || spells.len() > 100 {
            let msg = "Use current daily retrieval with at most 100 selected variants; historical acquisition needs its own ordered path";
            return Err(if spells.len() > 100 {
                EngineError::invalid_input(msg)
            } else {
                EngineError::not_implemented(msg)
            });
        }
        let session = d
            .class_play
            .spirit
            .spirit_meditation
            .as_ref()
            .and_then(|record| record.sessions.last())
            .filter(|session| {
                session.completed.is_some()
                    && session.interrupted.is_none()
                    && !session.retrieval_committed
            })
            .ok_or_else(|| {
                EngineError::rule_failure(
                    "Complete an unused uninterrupted meditation before committing the entire daily selection",
                )
            })?;
        if session.completed != Some(d.class_play.scene.encounter.seconds)
            || session.class_level != d.level_in_class("Spirit Shaman")
        {
            return Err(EngineError::rule_failure("Bind retrieval to the actual completion time and unchanged class level; do not reconstruct past selections using later qualifications"));
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        let wisdom = *snapshot
            .stats
            .get("WIS")
            .ok_or_else(|| EngineError::missing_evidence("Wisdom unavailable"))?;
        let catalog = self.spell_catalog_checked(d, "Spirit Shaman")?;
        let effects = self.apply_effects(d);
        let mut qualified = d.clone();
        qualified.stats = snapshot.stats.clone();
        let ctx = SpiritRetrievalContext {
            wisdom,
            snapshot: &snapshot,
            catalog: &catalog,
            effects: &effects,
            qualified: &qualified,
        };
        let mut selected = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        let mut counts = std::collections::BTreeMap::<u32, u32>::new();
        for choice in spells {
            let entry =
                self.resolve_retrieved_spirit_choice(d, &ctx, choice, &mut names, &mut counts)?;
            selected.push(entry);
        }
        let mut result = d.clone();
        result.spells.retain(|spell| {
            !spell
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Spirit Shaman"))
        });
        let mut base_names = std::collections::BTreeSet::new();
        for spell in &selected {
            if !base_names.insert(spell.spell.to_ascii_lowercase()) {
                continue;
            }
            result.spells.push(pcgen_core::character::DraftSpell {
                name: spell.spell.clone(),
                level: spell.base_level,
                class_id: Some("Spirit Shaman".into()),
                times_memorized: 0,
                book: Some(format!(
                    "Spirit retrieval at {}",
                    d.class_play.scene.encounter.seconds
                )),
            });
        }
        let session = result
            .class_play
            .spirit
            .spirit_meditation
            .as_mut()
            .and_then(|record| record.sessions.last_mut())
            .ok_or_else(|| EngineError::rule_failure("Meditation disappeared"))?;
        session.retrieved = selected;
        session.retrieval_committed = true;
        result.class_play.revision = result
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(result)
    }
    fn resolve_retrieved_spirit_choice(
        &self,
        d: &CharacterDraft,
        ctx: &SpiritRetrievalContext<'_>,
        choice: &pcgen_core::spirit_shaman::SpiritRetrievalChoice,
        names: &mut std::collections::BTreeSet<String>,
        counts: &mut std::collections::BTreeMap<u32, u32>,
    ) -> EngineResult<pcgen_core::spirit_shaman::RetrievedSpiritSpell> {
        let name = &choice.spell;
        let candidate = ctx
            .catalog
            .iter()
            .find(|entry| entry.spell.eq_ignore_ascii_case(name) && !entry.prohibited)
            .ok_or_else(|| {
                EngineError::rule_failure(format!(
                    "{name}: unavailable on the current Spirit Shaman source list"
                ))
            })?;
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name.eq_ignore_ascii_case(&candidate.spell))
            .ok_or_else(|| EngineError::rule_data("Retrieved spell definition unavailable"))?;
        let mut retrieval_level = candidate.level;
        let mut effective = candidate.level as i32;
        let mut duration = definition.profile.duration.clone();
        let mut multiplier = 1;
        let mut applied = Vec::new();
        for rule in &choice.metamagic {
            if applied.contains(rule) {
                return Err(EngineError::invalid_input(
                    "The same metamagic feat cannot be applied twice to one retrieved variant",
                ));
            }
            let entity = self
                .pack()
                .entities
                .iter()
                .find(|entity| {
                    entity.metadata.spell_rule == Some(*rule)
                        && (crate::effects::ability_matches_draft(self.pack(), d, entity)
                            || ctx.effects.active_abilities.contains(&entity.id.key))
                })
                .ok_or_else(|| {
                    EngineError::rule_failure(format!(
                        "The retrieved variant requires an actually held metamagic feat: {rule:?}"
                    ))
                })?;
            for requirement in &entity.requirements {
                if crate::effects::predicate_result(Some(requirement), ctx.qualified, ctx.effects)
                    != Some(true)
                {
                    return Err(EngineError::rule_failure(format!(
                        "Unmet or unresolved retrieval feat prerequisite: {}",
                        entity.name
                    )));
                }
            }
            let increase = if *rule == pcgen_core::magic::SpellRule::Heighten {
                let heightened = choice
                    .heighten_to
                    .filter(|level| *level > candidate.level && *level <= 9)
                    .ok_or_else(|| {
                        EngineError::invalid_input(
                            "Heighten retrieval requires an explicit higher effective spell level, at most nine",
                        )
                    })?;
                effective = heightened as i32;
                heightened - candidate.level
            } else {
                let adjustment = crate::metamagic::transform(
                    self.pack(),
                    definition,
                    *rule,
                    false,
                    crate::metamagic::MetamagicState {
                        effective: &mut effective,
                        duration: &mut duration,
                        range: definition.profile.range,
                        multiplier: &mut multiplier,
                    },
                )?;
                crate::class_features::improved_cost(self.pack(), d, adjustment)
            };
            retrieval_level = retrieval_level
                .checked_add(increase)
                .ok_or_else(|| EngineError::overflow("Retrieval slot level overflow"))?;
            applied.push(*rule);
        }
        if choice.heighten_to.is_some()
            && !applied.contains(&pcgen_core::magic::SpellRule::Heighten)
        {
            return Err(EngineError::invalid_input(
                "A heightened level requires Heighten Spell in this retrieved variant",
            ));
        }
        if candidate.level > 9 || retrieval_level > 9 || ctx.wisdom < 10 + effective {
            return Err(EngineError::rule_failure("Retrieval requires supported spell/slot levels through nine and sufficient Wisdom for the effective spell level"));
        }
        let mut identity = applied
            .iter()
            .map(|rule| format!("{rule:?}"))
            .collect::<Vec<_>>();
        identity.sort();
        if !names.insert(format!(
            "{}|{}|{:?}",
            candidate.spell.to_ascii_lowercase(),
            identity.join(","),
            choice.heighten_to
        )) {
            return Err(EngineError::invalid_input("Do not retrieve an identical variant twice; one identity permits repeated casts from daily slots"));
        }
        if ctx
            .snapshot
            .spell_slots
            .get(&format!("Spirit Shaman|{retrieval_level}"))
            .copied()
            .unwrap_or(0)
            == 0
        {
            return Err(EngineError::rule_failure(
                "The retrieved variant's adjusted level has no current daily casting capacity",
            ));
        }
        let count = counts.entry(retrieval_level).or_default();
        *count += 1;
        let limit = ctx
            .snapshot
            .known_limits
            .get(&format!("Spirit Shaman|{retrieval_level}"))
            .copied()
            .unwrap_or(0);
        if *count > limit {
            return Err(EngineError::rule_failure(format!(
                "Spell level {retrieval_level} exceeds its printed daily retrieval limit {limit}"
            )));
        }
        Ok(pcgen_core::spirit_shaman::RetrievedSpiritSpell {
            spell: candidate.spell.clone(),
            base_level: candidate.level,
            retrieval_level,
            metamagic: applied,
            heighten_to: choice.heighten_to,
        })
    }
    pub fn begin_spirit_meditation(
        &self,
        d: &CharacterDraft,
        scheduled_second: u32,
        earliest_after_missed_time: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let level = d.level_in_class("Spirit Shaman");
        let now = d.class_play.scene.encounter.seconds;
        let input_invalid =
            scheduled_second >= 86400 || source.trim().is_empty() || source.len() > 1000;
        if level == 0 || d.build_history.is_some() || input_invalid {
            let msg = "Require a current Spirit Shaman, daily scheduled second 0–86399 and a bounded source for quiet meditation; historical retrieval requires an ordered history";
            return Err(if input_invalid {
                EngineError::invalid_input(msg)
            } else if d.build_history.is_some() {
                EngineError::not_implemented(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err(EngineError::rule_failure(
                "The shaman must be conscious and able to meditate quietly",
            ));
        }
        if now % 86400 != u64::from(scheduled_second) && !earliest_after_missed_time {
            return Err(EngineError::rule_failure("Begin at the chosen daily time, or supply evidence that this is the first opportunity after missing it"));
        }
        if let Some(record) = &d.class_play.spirit.spirit_meditation {
            if record.scheduled_second != scheduled_second {
                return Err(EngineError::rule_failure("The chosen daily meditation time is already fixed; this operation cannot move it to obtain another recovery"));
            }
            if record
                .sessions
                .iter()
                .any(|session| session.completed.is_none() && session.interrupted.is_none())
            {
                return Err(EngineError::rule_failure(
                    "Complete or interrupt the ongoing meditation first",
                ));
            }
            if record
                .sessions
                .iter()
                .any(|session| session.day == now / 86400 && session.completed.is_some())
            {
                return Err(EngineError::rule_failure("This daily meditation has already been completed; retrieval cannot create another recovery today"));
            }
        }
        let mut state = d.class_play.clone();
        crate::concentration::end_detection_concentration(&mut state);
        crate::augment_familiar::end_self_concentration(&mut state);
        crate::bard::end_concentrating_music(&mut state);
        let record = state.spirit.spirit_meditation.get_or_insert_with(|| {
            pcgen_core::spirit_shaman::SpiritMeditation {
                scheduled_second,
                sessions: Vec::new(),
                cast_tracking_started: Some(now),
                expenditures: Vec::new(),
            }
        });
        if record.cast_tracking_started.is_none() {
            record.cast_tracking_started = Some(now);
        }
        record
            .sessions
            .push(pcgen_core::spirit_shaman::SpiritMeditationSession {
                day: now / 86400,
                started: now,
                class_level: level,
                source: source.trim().into(),
                completed: None,
                interrupted: None,
                retrieval_committed: false,
                recovery_applied: false,
                retrieved: Vec::new(),
            });
        crate::feature_resolution::finish(state,true,vec!["One-hour Spirit Shaman meditation started; elapsed time must advance separately. No slots, retrieved spells or daily class powers are refreshed at the start.".into()])
    }
    pub fn complete_spirit_meditation(
        &self,
        d: &CharacterDraft,
        uninterrupted: bool,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        crate::monk_actions::require_action_available(d)?;
        crate::combat::require_attention(d)?;
        let record = d
            .class_play
            .spirit
            .spirit_meditation
            .as_ref()
            .ok_or_else(|| EngineError::rule_failure("Begin the daily meditation first"))?;
        let session = record
            .sessions
            .last()
            .filter(|session| session.completed.is_none() && session.interrupted.is_none())
            .ok_or_else(|| EngineError::rule_failure("No unfinished meditation"))?;
        let now = d.class_play.scene.encounter.seconds;
        let ready_at = session
            .started
            .checked_add(3600)
            .ok_or_else(|| EngineError::overflow("Meditation time overflow"))?;
        let source_invalid = source.trim().is_empty() || source.len() > 1000;
        if !uninterrupted
            || source_invalid
            || now < ready_at
            || session.class_level != d.level_in_class("Spirit Shaman")
        {
            let msg = "Complete one uninterrupted hour at the recorded class level with current source evidence; beginning or waiting less than an hour grants no recovery";
            return Err(if source_invalid {
                EngineError::invalid_input(msg)
            } else {
                EngineError::rule_failure(msg)
            });
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || d.class_play.scene.encounter.rage.is_some()
        {
            return Err(EngineError::rule_failure(
                "The shaman cannot complete quiet meditation in this state",
            ));
        }
        let mut state = d.class_play.clone();
        let session = state
            .spirit
            .spirit_meditation
            .as_mut()
            .and_then(|record| record.sessions.last_mut())
            .ok_or_else(|| EngineError::rule_failure("Meditation disappeared"))?;
        session.completed = Some(now);
        session
            .source
            .push_str(&format!("; completion: {}", source.trim()));
        crate::feature_resolution::finish(state,true,vec!["One uninterrupted hour of Spirit Shaman meditation completed. The completed event is available for a single retrieval transaction; this operation alone does not clear spent slots, grant spells or reset Chastise Spirits.".into()])
    }
    pub fn interrupt_spirit_meditation(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> EngineResult<crate::class_play::PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Supply a bounded interruption source",
            ));
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let session = state
            .spirit
            .spirit_meditation
            .as_mut()
            .and_then(|record| record.sessions.last_mut())
            .filter(|session| session.completed.is_none() && session.interrupted.is_none())
            .ok_or_else(|| EngineError::rule_failure("No ongoing meditation"))?;
        session.interrupted = Some((now, source.trim().into()));
        crate::feature_resolution::finish(state,true,vec!["Spirit meditation interrupted; no spell recovery or retrieval awarded. A later attempt must complete a new uninterrupted hour.".into()])
    }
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

struct SpiritRetrievalContext<'a> {
    wisdom: i32,
    snapshot: &'a CharacterSnapshot,
    catalog: &'a [crate::magic::AccessibleSpell],
    effects: &'a EffectState,
    qualified: &'a CharacterDraft,
}

fn validate_recall_spirit_target(
    d: &CharacterDraft,
    req: RecallSpiritRequest<'_>,
) -> EngineResult<std::collections::BTreeMap<String, u32>> {
    let RecallSpiritRequest {
        target,
        soul_free_willing,
        body_and_cause_eligible,
        suppressed,
        source,
        ..
    } = req;
    crate::rogue_strike::require_synaptic_access(d, "self")?;
    crate::combat::require_confusion_spell_allowed(d)?;
    crate::native_charge::require_ordinary_action(d)?;
    crate::monk_actions::require_action_available(d)?;
    crate::combat::require_attention(d)?;
    let source_invalid = source.trim().is_empty() || source.len() > 1000;
    if d.level_in_class("Spirit Shaman") < 11
        || suppressed
        || !soul_free_willing
        || !body_and_cause_eligible
        || source_invalid
    {
        let msg = "Require unsuppressed Spirit Shaman 11, a free willing soul and sourced Raise Dead-eligible intact body/death cause; old age, death effects and former undead are excluded";
        return Err(if source_invalid {
            EngineError::invalid_input(msg)
        } else {
            EngineError::rule_failure(msg)
        });
    }
    let caster = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or_else(|| EngineError::missing_evidence("Register the shaman"))?;
    let actor = d
        .class_play
        .scene
        .actors
        .get(target)
        .ok_or_else(|| EngineError::missing_evidence("Register the deceased target"))?;
    if caster.dead
        || caster.unconscious
        || ["paralyzed", "fascinated", "panicked", "cowering"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        || d.class_play.scene.encounter.rage.is_some()
    {
        return Err(EngineError::rule_failure(
            "The shaman cannot activate Recall Spirit in this state",
        ));
    }
    if target == "self"
        || !actor.dead
        || actor.body != pcgen_core::class_play::TargetBody::Living
        || ["construct", "elemental", "outsider", "undead"]
            .iter()
            .any(|kind| actor.creature_type.eq_ignore_ascii_case(kind))
    {
        return Err(EngineError::rule_failure("Use a dead eligible living-body creature; unsupported LivingConstruct recovery and excluded creature types need their own source rules"));
    }
    let death = d
        .class_play
        .spirit
        .recorded_deaths
        .get(target)
        .filter(|event| event.revived.is_none())
        .ok_or_else(|| EngineError::missing_evidence("Record the actual death time first"))?;
    let now = d.class_play.scene.encounter.seconds;
    if now < death.seconds || now - death.seconds > 6 {
        return Err(EngineError::rule_failure("Recall Spirit must be activated within one actual round of the recorded death; the deadline cannot be refreshed by observing the corpse"));
    }
    if crate::targeting::distance(caster, actor) > caster.touch_reach_feet
        || !matches!(
            actor.path,
            pcgen_core::class_play::TargetPath::Clear
                | pcgen_core::class_play::TargetPath::Obscured
        )
    {
        return Err(EngineError::rule_failure(
            "Recall Spirit inherits Raise Dead's touch range; establish actual access to the body",
        ));
    }
    crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
    if !d.class_play.scene.health.contains_key(target) {
        return Err(EngineError::missing_evidence(
            "Record the deceased creature's actual HP profile",
        ));
    }
    if d.class_play.divine.necromancy.diseases.iter().any(|case| {
        case.target == target
            && (case.origin == pcgen_core::necromancy::AfflictionOrigin::Unknown
                || case.origin_source.trim().is_empty())
    }) || d
        .class_play
        .combat
        .tactics
        .poison_exposures
        .iter()
        .enumerate()
        .any(|(index, exposure)| {
            exposure.target == target
                && (d
                    .class_play
                    .combat
                    .tactics
                    .poison_progress
                    .get(&index)
                    .is_none_or(|progress| {
                        !progress.initial_resolved || !progress.secondary_resolved
                    })
                    || crate::poison_use::has_temporary_effect(&d.class_play, index))
                && (exposure.origin == pcgen_core::necromancy::AfflictionOrigin::Unknown
                    || exposure.origin_source.trim().is_empty())
        })
    {
        return Err(EngineError::missing_evidence("Classify the actual ordinary/magical/supernatural origin of each current poison and disease before inherited Raise Dead recovery"));
    }
    if d.class_play.divine.necromancy.diseases.iter().any(|case| {
        case.target == target
            && case.origin == pcgen_core::necromancy::AfflictionOrigin::Ordinary
            && d.encounter_ledger
                .disease_cure_blocks_for(target)
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&case.rule.name))
    }) {
        return Err(EngineError::rule_failure("An ordinary-classified disease has a specific cure restriction; resolve its source exception before Recall Spirit"));
    }
    recall_ability_recovery(&d.class_play, target)
}

fn apply_recall_spirit_recovery(
    state: &mut pcgen_core::class_play::ClassPlay,
    target: &str,
    ability_recovery: &std::collections::BTreeMap<String, u32>,
    source: &str,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    let now = state.scene.encounter.seconds;
    let before_diseases = state.divine.necromancy.diseases.len();
    let cured_sources = state
        .divine
        .necromancy
        .diseases
        .iter()
        .filter(|case| {
            case.target == target
                && case.origin == pcgen_core::necromancy::AfflictionOrigin::Ordinary
        })
        .map(|case| format!("{}: {}", case.rule.name, case.origin_source))
        .collect();
    state
        .spirit
        .recall_spirit_uses
        .last_mut()
        .ok_or_else(|| EngineError::rule_failure("Recall use record disappeared"))?
        .cured_disease_sources = cured_sources;
    state.divine.necromancy.diseases.retain(|case| {
        case.target != target || case.origin != pcgen_core::necromancy::AfflictionOrigin::Ordinary
    });
    let mut cured_poisons = 0;
    let tactics = &mut state.combat.tactics;
    for (index, exposure) in tactics.poison_exposures.iter().enumerate() {
        if exposure.target != target
            || exposure.origin != pcgen_core::necromancy::AfflictionOrigin::Ordinary
        {
            continue;
        }
        let progress = tactics.poison_progress.entry(index).or_default();
        if !progress.initial_resolved || !progress.secondary_resolved {
            cured_poisons += 1;
        }
        progress.initial_resolved = true;
        progress.secondary_resolved = true;
    }
    let poison_conditions = crate::poison_use::end_temporary_effects_by_origin(
        state,
        target,
        Some(pcgen_core::necromancy::AfflictionOrigin::Ordinary),
    );
    facts.push(format!("Recall Spirit ended {poison_conditions} ordinary-poison temporary conditions; magical/supernatural poison conditions and independent unconsciousness remain. Revival itself still leaves the recipient unconscious at -1 HP."));
    facts.push(format!("Inherited Raise Dead recovery cures {} ordinary disease cases and {cured_poisons} active ordinary poison exposures. Magical/supernatural afflictions, curses, exposure history, existing nonzero ability damage and drain remain.",before_diseases-state.divine.necromancy.diseases.len()));
    crate::ability_damage::restore(state, target, ability_recovery, facts)?;
    if ability_recovery.contains_key("INT") {
        let intelligence = u32::try_from(crate::necromancy::score(state, target, "INT")?)
            .map_err(|_| EngineError::rule_failure("Invalid restored Intelligence"))?;
        if let Some(combat) = state.scene.encounter.combat.get_mut(target) {
            combat.intelligence = intelligence;
        }
    }
    let actor = state
        .scene
        .actors
        .get_mut(target)
        .ok_or_else(|| EngineError::rule_failure("Deceased target disappeared"))?;
    actor.dead = false;
    actor.unconscious = true;
    let hp = state
        .scene
        .health
        .get_mut(target)
        .ok_or_else(|| EngineError::rule_failure("Deceased HP disappeared"))?;
    hp.current = -1;
    hp.stable = true;
    state
        .spirit
        .recorded_deaths
        .get_mut(target)
        .ok_or_else(|| EngineError::rule_failure("Death event disappeared"))?
        .revived = Some(now);
    facts.push(format!("Recall Spirit restored {target} at second {now}: -1 HP, stable and unconscious. Standard action and one weekly use spent. No level/HD, Constitution or spell loss; existing levels, XP, spells, other resources and possessions are preserved. No material component is charged for this spell-like ability. Source: {}",source.trim()));
    Ok(())
}
