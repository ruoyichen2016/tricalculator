//! Live [`SheetExtras`] projection from [`Engine`], [`CharacterDraft`], and [`CharacterSnapshot`].
//!
//! Populates every structured Page 1–4 enrichment (multi-modal weapons, encounter
//! mechanism cards, `FacetMask` skill cuts & situational sub-facet modifiers,
//! `ArcanistHybrid` preparation racks, lens-aware concentration & metamagic notes,
//! coinage, charged items & pools, `SlotTree` features with live `StandingGuard`
//! active/suppressed status, 3-stratum acyclic subordinates, and `BuildHistory`)
//! while strictly enforcing [`SnapshotDomain`] suppression parity.

use crate::view_model::{
    companion_snapshot_to_stratum, title_case, ArcanistRackView, ChargeSlotView, CurrencyPurse,
    FcbProgressView, FeatureTreeEntry, MechanismCardView, SheetExtras, SituationalSkillMod,
    SubordinateStratumView,
};
use pcgen_core::class_play::TriggerKind;
use pcgen_core::coords::ClassFamilyId;
use pcgen_core::decisions::{DecisionBinding, FcbChoiceTarget, RebindCadence};
use pcgen_core::encounter_ledger::EncounterLedger;
use pcgen_core::magic_track::{MagicTrackIR, SlotPoolKind};
use pcgen_core::mechanisms::{ActionEconomyCost, ActorId, AuraConsent, PoolResetCadence};
use pcgen_core::rule_lens::{ConcentrationLens, FavoredClassLens};
use pcgen_core::slot_algebra::{AttrValue, PrepModel, SlotNode, SlotPayload, StandingGuard};
use pcgen_core::stat_dag::{
    AbilityKind, ArmorCategory, EquipmentSnapshot, LoadCategory, ShieldKind, StatDagOverlay,
};
use pcgen_core::subordinates::{
    SubordinateEntity, SubordinateHpRule, SubordinateKind, SubordinateSnapshot,
};
use pcgen_core::weapon_modes::WieldTopology;
use pcgen_engine_core::lens_eval::{
    evaluate_concentration, evaluate_fcbs, FcbSelection, FcbTarget,
};
use pcgen_engine_core::mechanism_eval::{evaluate_mechanism_desk, MechanismEvalContext};
use pcgen_engine_core::{CharacterDraft, CharacterSnapshot, Engine, SnapshotDomain};
use std::collections::{BTreeMap, BTreeSet};

/// Build a fully populated, domain-suppression-safe [`SheetExtras`] from live
/// `engine`, `draft`, and `snapshot` state.
pub fn build_sheet_extras(
    engine: &Engine,
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> SheetExtras {
    let combat_ok = snapshot.is_domain_available(SnapshotDomain::Combat);
    let skills_ok = snapshot.is_domain_available(SnapshotDomain::Skills);
    let casting_ok = snapshot.is_domain_available(SnapshotDomain::Spellcasting);
    let companions_ok = snapshot.is_domain_available(SnapshotDomain::Companions);
    let general_ok = snapshot.is_domain_available(SnapshotDomain::General);

    let temp_hp = if combat_ok {
        extract_temp_hp(draft)
    } else {
        None
    };

    let weapons = if combat_ok {
        snapshot.multi_modal_weapons.clone()
    } else {
        Vec::new()
    };

    let mechanism_cards = if combat_ok {
        build_mechanism_cards(draft, snapshot)
    } else {
        Vec::new()
    };

    let (skill_cut, situational_skill_mods) = if skills_ok {
        (
            engine.effective_cut_spec(draft).cloned(),
            extract_situational_skill_mods(snapshot),
        )
    } else {
        (None, Vec::new())
    };

    let (arcanist_racks, concentration_bonuses, metamagic_notes) = if casting_ok {
        (
            build_arcanist_racks(engine, draft, snapshot),
            build_concentration_bonuses(engine, draft, snapshot),
            build_metamagic_notes(engine, draft, snapshot),
        )
    } else {
        (Vec::new(), BTreeMap::new(), Vec::new())
    };

    let currency = if combat_ok {
        extract_currency(draft, snapshot)
    } else {
        None
    };

    let charge_slots = if combat_ok {
        build_charge_slots(draft, snapshot)
    } else {
        Vec::new()
    };

    let feature_nodes = if general_ok {
        build_feature_nodes(engine, draft, snapshot)
    } else {
        Vec::new()
    };

    let subordinates = if companions_ok {
        build_subordinates(engine, draft, snapshot)
    } else {
        Vec::new()
    };

    let build_history = if general_ok {
        draft.build_history.clone()
    } else {
        None
    };

    let fcb_progress = if general_ok {
        build_fcb_progress(engine, draft)
    } else {
        Vec::new()
    };

    let active_archetypes = if general_ok {
        extract_active_archetypes(draft, snapshot)
    } else {
        Vec::new()
    };

    let wield_topology_summary = if combat_ok {
        format_wield_topology_summary(draft, &weapons)
    } else {
        None
    };

    SheetExtras {
        portrait_monogram: None,
        temp_hp,
        weapons,
        mechanism_cards,
        skill_cut,
        situational_skill_mods,
        arcanist_racks,
        concentration_bonuses,
        metamagic_notes,
        currency,
        charge_slots,
        feature_nodes,
        subordinates,
        build_history,
        fcb_progress,
        active_archetypes,
        wield_topology_summary,
    }
}

fn build_fcb_progress(engine: &Engine, draft: &CharacterDraft) -> Vec<FcbProgressView> {
    if draft.fcb_choices.is_empty() {
        return Vec::new();
    }
    let lens = engine.effective_rule_lens(draft).frame.favored_class;
    if !matches!(lens, FavoredClassLens::Pf1Bonus { .. }) {
        return Vec::new();
    }
    let mut designated = Vec::new();
    let mut selections = Vec::with_capacity(draft.fcb_choices.len());
    for choice in &draft.fcb_choices {
        let family = ClassFamilyId::new(choice.class_family.as_str().to_ascii_lowercase());
        if !designated.contains(&family) {
            designated.push(family.clone());
        }
        let target = choice.target.as_ref().map(|t| match t {
            FcbChoiceTarget::Channel(ch) => FcbTarget::Channel(ch.clone()),
            FcbChoiceTarget::DecisionBudget(path) => FcbTarget::DecisionBudget(path.clone()),
        });
        selections.push(FcbSelection::new(
            choice.character_level,
            family,
            choice.option_id.clone(),
            choice.slope,
            target,
        ));
    }
    let eval = evaluate_fcbs(lens, &designated, &selections);
    eval.by_key
        .values()
        .map(|summary| {
            let rem_num = summary.remainder.numerator().max(0) as u32;
            let rem_den = summary.remainder.denominator().max(1) as u32;
            let (progress_num, progress_den) = if rem_num == 0 && summary.granted > 0 {
                (1, 1)
            } else {
                (rem_num, rem_den)
            };
            FcbProgressView {
                class_family: title_case(summary.key.class_family.as_str()),
                option_id: title_case(&summary.key.option_id.as_str().replace('_', " ")),
                exact_fraction: summary.exact_total.to_string(),
                granted: summary.granted,
                progress_num,
                progress_den,
            }
        })
        .collect()
}

fn extract_active_archetypes(draft: &CharacterDraft, snapshot: &CharacterSnapshot) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for frame in &draft.advancement {
        for lane in &frame.lanes {
            if let Some(arch) = lane.archetype.as_deref().map(str::trim) {
                if !arch.is_empty() && seen.insert(arch.to_ascii_lowercase()) {
                    out.push(format!("{} ({})", title_case(arch), lane.class_id));
                }
            }
        }
    }
    for key in snapshot.variant_effects.keys() {
        let trimmed = key.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_ascii_lowercase()) {
            out.push(title_case(trimmed));
        }
    }
    out
}

fn format_wield_topology_summary(
    draft: &CharacterDraft,
    weapons: &[pcgen_core::weapon_modes::WeaponSpec],
) -> Option<String> {
    let topology = draft.wield_topology;
    if topology == WieldTopology::OneHanded && weapons.is_empty() {
        return None;
    }
    let label = match topology {
        WieldTopology::OneHanded => "1H Grip (Standard)".to_string(),
        WieldTopology::TwoHanded => "2H Grip (1.5x STR / Power Attack)".to_string(),
        WieldTopology::TwoWeaponFighting => "TWF (Main + Off-Hand)".to_string(),
        WieldTopology::DoubleWeaponTwf => "Double Weapon TWF".to_string(),
        WieldTopology::BucklerSharedHand {
            suppress_shield_ac_until_next_turn,
            unhindering,
        } => {
            if suppress_shield_ac_until_next_turn && !unhindering {
                "Buckler Shared Hand (Shield AC Suppressed)".to_string()
            } else {
                "Buckler Shared Hand (Shield AC Retained)".to_string()
            }
        }
        WieldTopology::ShieldBashOffHand { retain_shield_ac } => {
            if retain_shield_ac {
                "Shield Bash Off-Hand (AC Retained)".to_string()
            } else {
                "Shield Bash Off-Hand (AC Suppressed)".to_string()
            }
        }
    };
    if weapons.len() > 1 {
        Some(format!("{label} · {} multi-modal weapons", weapons.len()))
    } else {
        Some(label)
    }
}

fn ability_mod(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

fn stat_score(snapshot: &CharacterSnapshot, code: &str) -> Option<i32> {
    snapshot.stats.get(code).copied().or_else(|| {
        snapshot
            .stats
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(code))
            .map(|(_, &v)| v)
    })
}

fn actor_matches_character(actor: &str, draft: &CharacterDraft) -> bool {
    let trimmed = actor.trim();
    trimmed.eq_ignore_ascii_case("self")
        || (!draft.id.trim().is_empty() && trimmed.eq_ignore_ascii_case(draft.id.trim()))
        || (!draft.name.trim().is_empty() && trimmed.eq_ignore_ascii_case(draft.name.trim()))
}

fn primary_ledger_actor(draft: &CharacterDraft) -> ActorId {
    let ledger = &draft.encounter_ledger;
    for candidate in [draft.id.as_str(), "self", draft.name.as_str()] {
        let trimmed = candidate.trim();
        if trimmed.is_empty() {
            continue;
        }
        let has_match = ledger
            .pools
            .keys()
            .any(|k| k.actor.as_str().eq_ignore_ascii_case(trimmed))
            || ledger
                .sustained_clocks
                .keys()
                .any(|k| k.actor.as_str().eq_ignore_ascii_case(trimmed))
            || ledger
                .timed_overlays
                .values()
                .any(|l| l.actor.as_str().eq_ignore_ascii_case(trimmed))
            || ledger
                .conditions
                .keys()
                .any(|a| a.as_str().eq_ignore_ascii_case(trimmed))
            || ledger
                .aura_consents
                .keys()
                .any(|k| k.recipient.as_str().eq_ignore_ascii_case(trimmed))
            || ledger
                .relational_marks
                .keys()
                .any(|k| k.source.as_str().eq_ignore_ascii_case(trimmed));
        if has_match {
            return ActorId::new(trimmed);
        }
    }
    if !draft.id.trim().is_empty() {
        ActorId::new(draft.id.trim())
    } else {
        ActorId::new("self")
    }
}

fn extract_temp_hp(draft: &CharacterDraft) -> Option<i32> {
    let mut best: i64 = 0;
    let now_round = draft.encounter_ledger.clock.round;
    for (actor, state) in &draft.encounter_ledger.conditions {
        if !actor_matches_character(actor.as_str(), draft) {
            continue;
        }
        for entry in state.temp_hp_pools.values() {
            if entry.expires_round.is_none_or(|exp| exp > now_round) && entry.remaining > best {
                best = entry.remaining;
            }
        }
    }
    for (actor, hp) in &draft.class_play.scene.health {
        if actor_matches_character(actor, draft) && hp.temporary > best {
            best = hp.temporary;
        }
    }
    if best > 0 {
        Some(best.clamp(0, i64::from(i32::MAX)) as i32)
    } else {
        None
    }
}

fn action_cost_label(cost: ActionEconomyCost) -> &'static str {
    match cost {
        ActionEconomyCost::Free => "Free",
        ActionEconomyCost::Immediate => "Immediate",
        ActionEconomyCost::Swift => "Swift",
        ActionEconomyCost::Move => "Move",
        ActionEconomyCost::Standard => "Standard",
        ActionEconomyCost::FullRound => "Full-Round",
        ActionEconomyCost::NonAction => "Passive",
    }
}

fn cadence_label(cadence: PoolResetCadence) -> &'static str {
    match cadence {
        PoolResetCadence::Daily => "Daily",
        PoolResetCadence::Encounter => "Encounter",
        PoolResetCadence::PerRound => "Per Round",
        PoolResetCadence::Manual => "Tracked",
    }
}

fn consent_label(consent: AuraConsent) -> &'static str {
    match consent {
        AuraConsent::AcceptExternal => "Accepted",
        AuraConsent::UseOwnRageStats => "Own Rage Stats",
        AuraConsent::Decline => "Declined",
    }
}

fn build_mechanism_cards(
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> Vec<MechanismCardView> {
    let ledger = &draft.encounter_ledger;
    let now_round = ledger.clock.round;
    let primary_actor = primary_ledger_actor(draft);
    let owned_features: BTreeSet<String> = if snapshot.is_domain_available(SnapshotDomain::General)
    {
        snapshot.active_abilities.iter().cloned().collect()
    } else {
        BTreeSet::new()
    };
    let known_actors = vec![primary_actor.clone()];
    let catalogs = BTreeMap::new();
    let desk = evaluate_mechanism_desk(&MechanismEvalContext {
        actor: &primary_actor,
        mechanisms: &[],
        ledger,
        known_actors: &known_actors,
        owned_features: &owned_features,
        flex_catalogs: &catalogs,
    });

    let mut cards = Vec::new();
    append_pool_cards(draft, ledger, &mut cards);
    append_clock_cards(draft, ledger, now_round, &mut cards);
    append_mark_cards(draft, ledger, now_round, &mut cards);
    append_lease_cards(draft, ledger, now_round, &desk.active_leases, &mut cards);
    append_aura_cards(draft, ledger, &desk.aura_consents, &mut cards);
    append_condition_cards(&desk.conditions, &mut cards);

    if let Some(rage) = &draft.class_play.scene.encounter.rage {
        cards.push(MechanismCardView {
            name: "Rage".to_string(),
            action_cost: "Free".to_string(),
            summary: format!(
                "{}s remaining · Ability {:+}, Will {:+}, HP {:+}",
                rage.remaining_seconds, rage.ability_bonus, rage.will_bonus, rage.hp_bonus
            ),
            uses_max: 0,
            uses_remaining: 0,
        });
    }

    cards
}

fn append_pool_cards(
    draft: &CharacterDraft,
    ledger: &EncounterLedger,
    cards: &mut Vec<MechanismCardView>,
) {
    for (key, state) in &ledger.pools {
        if !actor_matches_character(key.actor.as_str(), draft) {
            continue;
        }
        let cadence = cadence_label(state.cadence);
        cards.push(MechanismCardView {
            name: title_case(&key.pool_id.as_str().replace('_', " ")),
            action_cost: cadence.to_string(),
            summary: format!(
                "{}/{} remaining ({cadence} pool)",
                state.remaining(),
                state.capacity
            ),
            uses_max: state.capacity,
            uses_remaining: state.remaining(),
        });
    }
}

fn append_clock_cards(
    draft: &CharacterDraft,
    ledger: &EncounterLedger,
    now_round: u64,
    cards: &mut Vec<MechanismCardView>,
) {
    for (key, clock) in &ledger.sustained_clocks {
        if !actor_matches_character(key.actor.as_str(), draft) {
            continue;
        }
        let is_lingering = clock
            .lingering_until_round
            .is_some_and(|until| until >= now_round);
        let is_active = clock.active && clock.expires_round.is_none_or(|exp| exp > now_round);
        if !is_active && !is_lingering {
            continue;
        }
        let status = if is_active {
            match clock.expires_round {
                Some(exp) => format!("Active ({} rd left)", exp.saturating_sub(now_round)),
                None => format!("Active (since Rd {})", clock.started_round),
            }
        } else {
            format!(
                "Lingering (until Rd {})",
                clock.lingering_until_round.unwrap_or(now_round)
            )
        };
        let group_note = clock
            .concurrency
            .as_ref()
            .map(|c| {
                format!(
                    " · Group: {}",
                    title_case(&c.group.as_str().replace('_', " "))
                )
            })
            .unwrap_or_default();
        cards.push(MechanismCardView {
            name: clock.display_name.clone(),
            action_cost: "Sustained".to_string(),
            summary: format!("{status}{group_note}"),
            uses_max: 0,
            uses_remaining: 0,
        });
    }
}

fn append_mark_cards(
    draft: &CharacterDraft,
    ledger: &EncounterLedger,
    now_round: u64,
    cards: &mut Vec<MechanismCardView>,
) {
    for (key, mark) in &ledger.relational_marks {
        if !mark.active || !actor_matches_character(key.source.as_str(), draft) {
            continue;
        }
        if mark.expires_round.is_some_and(|exp| exp <= now_round) {
            continue;
        }
        let mut details = Vec::new();
        if mark.bypass_dr {
            details.push("Bypasses DR".to_string());
        }
        for delta in &mark.channel_deltas {
            details.push(format!(
                "{} {:+} ({})",
                delta.channel, delta.amount, delta.bonus_type
            ));
        }
        if let Some(exp) = mark.expires_round {
            details.push(format!("{} rd left", exp.saturating_sub(now_round)));
        }
        let summary = if details.is_empty() {
            format!("Active mark on {}", key.target)
        } else {
            details.join(" · ")
        };
        cards.push(MechanismCardView {
            name: format!(
                "{} ({})",
                title_case(&key.kind.replace('_', " ")),
                key.target
            ),
            action_cost: "Mark".to_string(),
            summary,
            uses_max: 0,
            uses_remaining: 0,
        });
    }
}

fn append_lease_cards(
    draft: &CharacterDraft,
    ledger: &EncounterLedger,
    now_round: u64,
    desk_leases: &[pcgen_engine_core::mechanism_eval::ActiveLeaseSummary],
    cards: &mut Vec<MechanismCardView>,
) {
    let mut emitted_ids = BTreeSet::new();
    for lease in desk_leases {
        emitted_ids.insert(lease.lease_id);
        let choices = if lease.granted_choices.is_empty() {
            "Active overlay".to_string()
        } else {
            lease.granted_choices.join(", ")
        };
        cards.push(MechanismCardView {
            name: format!(
                "{} (Lease #{})",
                title_case(&lease.overlay_kind.replace('_', " ")),
                lease.lease_id.as_u64()
            ),
            action_cost: action_cost_label(lease.action_cost).to_string(),
            summary: format!("{choices} · {} rd left", lease.remaining_rounds),
            uses_max: 0,
            uses_remaining: 0,
        });
    }
    for lease in ledger.timed_overlays.values() {
        if emitted_ids.contains(&lease.lease_id)
            || lease.expires_round <= now_round
            || !actor_matches_character(lease.actor.as_str(), draft)
        {
            continue;
        }
        let choices = if lease.granted_choices.is_empty() {
            "Active overlay".to_string()
        } else {
            lease.granted_choices.join(", ")
        };
        let remaining = lease.expires_round.saturating_sub(now_round);
        cards.push(MechanismCardView {
            name: format!(
                "{} (Lease #{})",
                title_case(&lease.overlay_kind.replace('_', " ")),
                lease.lease_id.as_u64()
            ),
            action_cost: action_cost_label(lease.action_cost).to_string(),
            summary: format!("{choices} · {remaining} rd left"),
            uses_max: 0,
            uses_remaining: 0,
        });
    }
}

fn append_aura_cards(
    draft: &CharacterDraft,
    ledger: &EncounterLedger,
    desk_auras: &[pcgen_engine_core::mechanism_eval::AuraConsentCard],
    cards: &mut Vec<MechanismCardView>,
) {
    let mut seen_keys = BTreeSet::new();
    for aura in desk_auras {
        seen_keys.insert(aura.source_key.clone());
        cards.push(MechanismCardView {
            name: aura.label.clone(),
            action_cost: "Aura".to_string(),
            summary: format!(
                "From {} ({} ft) · Consent: {}",
                aura.projector,
                aura.radius_feet,
                consent_label(aura.current_consent)
            ),
            uses_max: 0,
            uses_remaining: 0,
        });
    }
    for (source_key, aura) in &ledger.active_auras {
        if !aura.active || seen_keys.contains(source_key) {
            continue;
        }
        let is_projector = actor_matches_character(aura.projector.as_str(), draft);
        let consent = ledger
            .aura_consents
            .iter()
            .find(|(k, _)| {
                &k.source_key == source_key && actor_matches_character(k.recipient.as_str(), draft)
            })
            .map(|(_, &c)| c);
        if !is_projector && consent.is_none() {
            continue;
        }
        let summary = if is_projector {
            format!("Projected ({} ft radius)", aura.radius_feet)
        } else {
            format!(
                "From {} ({} ft) · Consent: {}",
                aura.projector,
                aura.radius_feet,
                consent_label(consent.unwrap_or(AuraConsent::Decline))
            )
        };
        cards.push(MechanismCardView {
            name: aura.label.clone(),
            action_cost: "Aura".to_string(),
            summary,
            uses_max: 0,
            uses_remaining: 0,
        });
    }
}

fn append_condition_cards(
    conditions: &[pcgen_engine_core::mechanism_eval::ConditionStatusView],
    cards: &mut Vec<MechanismCardView>,
) {
    for cond in conditions {
        let name = title_case(&cond.condition.as_str().replace('_', " "));
        let duration = cond
            .remaining_rounds
            .map(|r| format!("{r} rd"))
            .unwrap_or_else(|| "ongoing".to_string());
        let summary = if cond.effective {
            format!("Active ({duration}) · Source: {}", cond.source)
        } else {
            format!(
                "Suppressed by {} ({duration})",
                cond.suppressed_by.join(", ")
            )
        };
        cards.push(MechanismCardView {
            name: format!("Condition: {name}"),
            action_cost: if cond.effective {
                "Condition"
            } else {
                "Suppressed"
            }
            .to_string(),
            summary,
            uses_max: 0,
            uses_remaining: 0,
        });
    }
}

fn extract_situational_skill_mods(snapshot: &CharacterSnapshot) -> Vec<SituationalSkillMod> {
    let Some(table) = &snapshot.projected_skills else {
        return Vec::new();
    };
    let mut mods = Vec::new();
    let mut seen = BTreeSet::new();
    for skill in &table.skills {
        for sit in &skill.situational_modifiers {
            let label = if sit.facet_labels.is_empty() {
                sit.source.clone()
            } else {
                sit.facet_labels.join("/")
            };
            let dedup_key = (sit.applies_to.bits(), sit.value, label.clone());
            if seen.insert(dedup_key) {
                mods.push(SituationalSkillMod {
                    label,
                    mask: sit.applies_to,
                    bonus: sit.value,
                });
            }
        }
    }
    mods
}

fn character_class_levels(
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> BTreeMap<String, u32> {
    let mut levels = BTreeMap::new();
    for summary in draft.class_levels() {
        if summary.level > 0 {
            levels.insert(summary.class_id, summary.level);
        }
    }
    if levels.is_empty() && snapshot.is_domain_available(SnapshotDomain::Spellcasting) {
        for (cls, &lvl) in &snapshot.caster_levels {
            if lvl > 0 {
                levels.insert(cls.clone(), lvl as u32);
            }
        }
    }
    levels
}

fn find_magic_track_for_class(
    engine: &Engine,
    class_id: &str,
    class_level: u32,
) -> Option<MagicTrackIR> {
    if let Some(ir) = engine.pack().magic_track_for_class(class_id) {
        return Some(ir.clone());
    }
    let tree = engine.pack().slot_tree_for_class(class_id)?;
    for (path, node) in tree.feature_nodes() {
        if node.unlock_level <= class_level {
            if let SlotPayload::MagicTrack(spec) = &node.payload {
                return Some(MagicTrackIR::from_spec(path.clone(), spec));
            }
        }
    }
    None
}

fn draft_has_feature_keyword(
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
    keyword: &str,
) -> bool {
    let matches_str = |s: &str| {
        let norm = s.to_ascii_lowercase().replace('_', " ");
        norm.contains(keyword)
    };
    let in_draft = draft.abilities.iter().any(|(_, name)| matches_str(name))
        || draft
            .decisions
            .iter()
            .any(|rec| rec.binding.values().into_iter().any(matches_str));
    if in_draft {
        return true;
    }
    snapshot.is_domain_available(SnapshotDomain::General)
        && snapshot.active_abilities.iter().any(|a| matches_str(a))
}

fn build_arcanist_racks(
    engine: &Engine,
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> Vec<ArcanistRackView> {
    let mut racks = Vec::new();
    let class_levels = character_class_levels(draft, snapshot);

    for (class_id, class_level) in class_levels {
        let Some(track) = find_magic_track_for_class(engine, &class_id, class_level) else {
            continue;
        };
        let PrepModel::ArcanistHybrid {
            prep_distinct_slots,
            cast_slots,
        } = &track.prep_model
        else {
            continue;
        };

        let caster_level = snapshot
            .caster_levels
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(&class_id))
            .map(|(_, &v)| v)
            .unwrap_or(class_level as i32);
        let quick_study_ready =
            track.supports_quick_study || draft_has_feature_keyword(draft, snapshot, "quick study");
        let metamixing_ready =
            track.supports_metamixing || draft_has_feature_keyword(draft, snapshot, "metamixing");

        let general_pool = track.slot_pools.get(&SlotPoolKind::General);
        let mut spell_levels: BTreeSet<u32> = BTreeSet::new();
        spell_levels.extend(prep_distinct_slots.keys().copied());
        spell_levels.extend(cast_slots.keys().copied());
        if let Some(pool) = general_pool {
            spell_levels.extend(pool.keys().copied());
        }

        for spell_level in spell_levels {
            let prep_distinct = prep_distinct_slots.get(&spell_level).copied().unwrap_or(0);
            let cast_total = cast_slots
                .get(&spell_level)
                .copied()
                .or_else(|| general_pool.and_then(|p| p.get(&spell_level).copied()))
                .unwrap_or(0);
            let spent = draft
                .class_play
                .scene
                .resources
                .slots_spent
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(&class_id))
                .and_then(|(_, map)| map.get(&spell_level).copied())
                .unwrap_or(0);
            let cast_remaining = cast_total.saturating_sub(spent);
            let prepared_spells = collect_prepared_spells_for_level(draft, &class_id, spell_level);

            racks.push(ArcanistRackView {
                class_name: class_id.clone(),
                caster_level,
                spell_level,
                prep_distinct_slots: prep_distinct,
                cast_slots_total: cast_total,
                cast_slots_remaining: cast_remaining,
                prepared_spells,
                quick_study_ready,
                metamixing_ready,
            });
        }
    }

    racks
}

fn collect_prepared_spells_for_level(
    draft: &CharacterDraft,
    class_id: &str,
    spell_level: u32,
) -> Vec<String> {
    let mut prepared = Vec::new();
    let mut seen = BTreeSet::new();
    let iter = draft.preparations.iter().chain(
        draft
            .spells
            .iter()
            .filter(|spell| spell.times_memorized > 0),
    );
    for spell in iter {
        if spell.level != spell_level {
            continue;
        }
        let class_ok = spell
            .class_id
            .as_deref()
            .is_none_or(|cid| cid.eq_ignore_ascii_case(class_id));
        if !class_ok {
            continue;
        }
        let key = spell.name.to_ascii_lowercase();
        if seen.insert(key) {
            prepared.push(spell.name.clone());
        }
    }
    prepared
}

fn resolve_casting_ability(engine: &Engine, class_name: &str, class_level: u32) -> Option<String> {
    if let Some(track) = find_magic_track_for_class(engine, class_name, class_level) {
        if !track.casting_ability.trim().is_empty() {
            return Some(track.casting_ability);
        }
    }
    engine
        .pack()
        .class_definition(class_name)
        .and_then(|c| c.spellcasting_ability.clone())
        .filter(|s| !s.trim().is_empty())
}

fn build_concentration_bonuses(
    engine: &Engine,
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> BTreeMap<String, i32> {
    let mut bonuses = BTreeMap::new();
    let lens = snapshot.active_rule_lens.horizon.concentration;
    let class_levels = character_class_levels(draft, snapshot);

    let skill_concentration = if snapshot.is_domain_available(SnapshotDomain::Skills) {
        snapshot
            .projected_skills
            .as_ref()
            .and_then(|table| {
                table
                    .skills
                    .iter()
                    .find(|s| s.name.eq_ignore_ascii_case("Concentration"))
                    .map(|s| {
                        s.total_check_bonus
                            .clamp(i64::from(i32::MIN), i64::from(i32::MAX))
                            as i32
                    })
            })
            .or_else(|| {
                snapshot
                    .skills
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("Concentration"))
                    .map(|(_, &v)| v)
            })
    } else {
        None
    };

    for (class_name, &cl) in &snapshot.caster_levels {
        match lens {
            ConcentrationLens::CasterCheck => {
                if !snapshot.is_domain_available(SnapshotDomain::CoreStats) {
                    continue;
                }
                let lvl = class_levels
                    .get(class_name)
                    .copied()
                    .unwrap_or_else(|| cl.max(1) as u32);
                if let Some(ability) = resolve_casting_ability(engine, class_name, lvl) {
                    if let Some(score) = stat_score(snapshot, &ability) {
                        let bonus = evaluate_concentration(
                            ConcentrationLens::CasterCheck,
                            0,
                            cl,
                            ability_mod(score),
                            0,
                        );
                        bonuses.insert(class_name.clone(), bonus);
                    }
                }
            }
            ConcentrationLens::SkillOnDemand => {
                if let Some(skill_bonus) = skill_concentration {
                    let bonus = evaluate_concentration(
                        ConcentrationLens::SkillOnDemand,
                        skill_bonus,
                        cl,
                        0,
                        0,
                    );
                    bonuses.insert(class_name.clone(), bonus);
                }
            }
        }
    }

    bonuses
}

fn is_metamagic_ability_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    const METAMAGIC_KEYWORDS: [&str; 22] = [
        "metamagic",
        "empower spell",
        "maximize spell",
        "quicken spell",
        "silent spell",
        "still spell",
        "extend spell",
        "widen spell",
        "heighten spell",
        "enlarge spell",
        "persistent spell",
        "dazing spell",
        "intensified spell",
        "piercing spell",
        "selective spell",
        "bouncing spell",
        "toppling spell",
        "rime spell",
        "reach spell",
        "sudden empower",
        "sudden maximize",
        "sudden extend",
    ];
    METAMAGIC_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

fn push_unique_note(notes: &mut Vec<String>, seen: &mut BTreeSet<String>, note: String) {
    let key = note.to_ascii_lowercase();
    if seen.insert(key) {
        notes.push(note);
    }
}

fn build_metamagic_notes(
    engine: &Engine,
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> Vec<String> {
    let mut notes = Vec::new();
    let mut seen = BTreeSet::new();

    for (class_id, class_level) in character_class_levels(draft, snapshot) {
        if let Some(track) = find_magic_track_for_class(engine, &class_id, class_level) {
            if track.supports_metamixing {
                push_unique_note(
                    &mut notes,
                    &mut seen,
                    format!("{class_id}: Metamixing (combine prepared & spontaneous metamagic)"),
                );
            }
            if track.supports_quick_study {
                push_unique_note(
                    &mut notes,
                    &mut seen,
                    format!("{class_id}: Quick Study (swap prepared spell as full-round action)"),
                );
            }
            for rule in &track.spontaneous_conversions {
                push_unique_note(
                    &mut notes,
                    &mut seen,
                    format!("{class_id}: {} -> {}", rule.label, rule.target_family),
                );
            }
            for adapter in &track.weapon_channel_adapters {
                if class_level >= adapter.unlocks_at_level {
                    push_unique_note(
                        &mut notes,
                        &mut seen,
                        format!("{class_id}: {}", adapter.label),
                    );
                }
            }
        }
    }

    if snapshot.is_domain_available(SnapshotDomain::General) {
        for ability in &snapshot.active_abilities {
            let is_pack_metamagic = engine
                .pack()
                .abilities
                .values()
                .find(|def| {
                    def.id.eq_ignore_ascii_case(ability) || def.name.eq_ignore_ascii_case(ability)
                })
                .is_some_and(|def| {
                    def.type_tags
                        .iter()
                        .any(|t| t.eq_ignore_ascii_case("Metamagic"))
                });
            if is_pack_metamagic || is_metamagic_ability_name(ability) {
                push_unique_note(&mut notes, &mut seen, ability.clone());
            }
        }
    }

    for (lvl, secret) in &draft.wu_jen_spell_secrets {
        push_unique_note(
            &mut notes,
            &mut seen,
            format!(
                "Spell Secret (L{lvl}): {:?} on {}",
                secret.modification, secret.spell
            ),
        );
    }
    for (lvl, extra) in &draft.extra_wu_jen_spell_secrets {
        push_unique_note(
            &mut notes,
            &mut seen,
            format!(
                "Extra Spell Secret (L{lvl}): {:?} on {}",
                extra.secret.modification, extra.secret.spell
            ),
        );
    }
    for (name, spent) in draft.encounter_ledger.sudden_metamagic_spent_map() {
        if spent > 0 {
            push_unique_note(
                &mut notes,
                &mut seen,
                format!("{name}: {spent} sudden use(s) spent"),
            );
        }
    }
    for effect in draft.class_play.scene.cast_effects.values() {
        if !effect.ended && !effect.prepared_metamagic.is_empty() {
            let mods: Vec<String> = effect
                .prepared_metamagic
                .iter()
                .map(|m| format!("{m:?}"))
                .collect();
            push_unique_note(
                &mut notes,
                &mut seen,
                format!("{}: {}", effect.spell, mods.join(", ")),
            );
        }
    }

    notes
}

fn parse_u32_currency(raw: &str) -> Option<u32> {
    raw.trim().parse::<u32>().ok()
}

fn extract_currency(draft: &CharacterDraft, snapshot: &CharacterSnapshot) -> Option<CurrencyPurse> {
    let mut purse = CurrencyPurse::default();
    let mut found = false;

    if snapshot.is_domain_available(SnapshotDomain::General) {
        let mut apply_pair = |key: &str, val: u32| {
            let lower = key.trim().to_ascii_lowercase();
            match lower.as_str() {
                "currency_pp" | "coins_pp" | "pp" | "platinum" => {
                    purse.pp = purse.pp.saturating_add(val);
                    found = true;
                }
                "currency_gp" | "coins_gp" | "gp" | "gold" => {
                    purse.gp = purse.gp.saturating_add(val);
                    found = true;
                }
                "currency_sp" | "coins_sp" | "sp" | "silver" => {
                    purse.sp = purse.sp.saturating_add(val);
                    found = true;
                }
                "currency_cp" | "coins_cp" | "cp" | "copper" => {
                    purse.cp = purse.cp.saturating_add(val);
                    found = true;
                }
                _ => {}
            }
        };
        for (key, &val) in &snapshot.variables {
            if val > 0 {
                apply_pair(key, val as u32);
            }
        }
        for (key, raw) in &draft.choices {
            if let Some(val) = parse_u32_currency(raw) {
                apply_pair(key, val);
            }
        }
    }

    for item in &snapshot.equipment {
        let is_coin = item.type_tags.iter().any(|t| {
            let l = t.to_ascii_lowercase();
            l == "coin" || l == "coins" || l == "currency"
        });
        if !is_coin || item.cost_gp <= 0.0 {
            continue;
        }
        let lower_name = item.name.to_ascii_lowercase();
        if lower_name.contains("platinum") {
            let count = (item.cost_gp / 10.0).round().max(0.0) as u32;
            purse.pp = purse.pp.saturating_add(count);
            found = true;
        } else if lower_name.contains("silver") {
            let count = (item.cost_gp * 10.0).round().max(0.0) as u32;
            purse.sp = purse.sp.saturating_add(count);
            found = true;
        } else if lower_name.contains("copper") {
            let count = (item.cost_gp * 100.0).round().max(0.0) as u32;
            purse.cp = purse.cp.saturating_add(count);
            found = true;
        } else {
            let count = item.cost_gp.round().max(0.0) as u32;
            purse.gp = purse.gp.saturating_add(count);
            found = true;
        }
    }

    found.then_some(purse)
}

fn build_charge_slots(draft: &CharacterDraft, snapshot: &CharacterSnapshot) -> Vec<ChargeSlotView> {
    let mut slots = Vec::new();
    let mut seen_names = BTreeSet::new();

    for (name, item) in &draft.class_play.scene.resources.trigger_items {
        let (category, default_max) = match item.kind {
            TriggerKind::Staff => ("Staff", 10u32),
            TriggerKind::Wand => ("Wand", 50u32),
        };
        let powers: Vec<&str> = item.powers.values().map(|p| p.spell.as_str()).collect();
        let note = if powers.is_empty() {
            format!("CL {}", item.caster_level)
        } else {
            format!("CL {} ({})", item.caster_level, powers.join(", "))
        };
        if seen_names.insert(name.to_ascii_lowercase()) {
            slots.push(ChargeSlotView {
                name: name.clone(),
                category: category.to_string(),
                max_charges: default_max.max(item.charges),
                remaining_charges: item.charges,
                note,
            });
        }
    }

    for (key, state) in &draft.encounter_ledger.pools {
        if !actor_matches_character(key.actor.as_str(), draft) {
            continue;
        }
        let label = title_case(&key.pool_id.as_str().replace('_', " "));
        if seen_names.insert(label.to_ascii_lowercase()) {
            let cadence = cadence_label(state.cadence);
            slots.push(ChargeSlotView {
                name: label,
                category: format!("{cadence} Pool"),
                max_charges: state.capacity,
                remaining_charges: state.remaining(),
                note: format!("Reset: {cadence}"),
            });
        }
    }

    if let Some(turning) = &snapshot.turning {
        let max_uses = turning.times_per_day.max(0) as u32;
        let rem = max_uses.saturating_sub(draft.class_play.scene.resources.turning_spent);
        let name = format!("{:?} Undead", turning.mode);
        if seen_names.insert(name.to_ascii_lowercase()) {
            slots.push(ChargeSlotView {
                name,
                category: "Daily".to_string(),
                max_charges: max_uses,
                remaining_charges: rem,
                note: format!("Lvl {}, 2d6{:+}", turning.level, turning.damage_bonus),
            });
        }
    }

    for item in &snapshot.equipment {
        let is_charged = item.type_tags.iter().any(|t| {
            let l = t.to_ascii_lowercase();
            l.contains("staff") || l.contains("wand") || l.contains("rod")
        });
        if !is_charged || !seen_names.insert(item.name.to_ascii_lowercase()) {
            continue;
        }
        let (category, cap) = if item
            .type_tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Staff"))
        {
            ("Staff", 10u32)
        } else if item.type_tags.iter().any(|t| t.eq_ignore_ascii_case("Rod")) {
            ("Rod", 3u32)
        } else {
            ("Wand", 50u32)
        };
        slots.push(ChargeSlotView {
            name: item.name.clone(),
            category: category.to_string(),
            max_charges: cap,
            remaining_charges: cap,
            note: item.equipment_mods.join(", "),
        });
    }

    slots
}

struct FeatureGuardContext {
    equipment: Option<EquipmentSnapshot>,
    alignment: String,
    stats: BTreeMap<String, i32>,
    active_features: BTreeSet<String>,
    active_flags: BTreeSet<String>,
    effective_conditions: BTreeSet<String>,
}

fn parse_armor_category(raw: &str) -> Option<ArmorCategory> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "none" | "unarmored" => Some(ArmorCategory::None),
        "light" => Some(ArmorCategory::Light),
        "medium" => Some(ArmorCategory::Medium),
        "heavy" => Some(ArmorCategory::Heavy),
        _ => None,
    }
}

fn parse_load_category(raw: &str) -> Option<LoadCategory> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "light" | "none" => Some(LoadCategory::Light),
        "medium" => Some(LoadCategory::Medium),
        "heavy" => Some(LoadCategory::Heavy),
        "overloaded" => Some(LoadCategory::Overloaded),
        _ => None,
    }
}

fn evaluate_slot_standing_guard(
    guard: &StandingGuard,
    ctx: &FeatureGuardContext,
) -> Option<String> {
    match guard {
        StandingGuard::MaxArmorCategory { max_category } => {
            let equip = ctx.equipment.as_ref()?;
            let limit = parse_armor_category(max_category)?;
            (equip.armor.category > limit).then(|| {
                format!(
                    "Armor {:?} exceeds max {max_category}",
                    equip.armor.category
                )
            })
        }
        StandingGuard::NoShield => {
            let equip = ctx.equipment.as_ref()?;
            (equip.shield.kind != ShieldKind::None)
                .then(|| format!("Requires no shield (wielding {:?})", equip.shield.kind))
        }
        StandingGuard::MaxEncumbrance { max_load } => {
            let equip = ctx.equipment.as_ref()?;
            let limit = parse_load_category(max_load)?;
            (equip.load.category > limit)
                .then(|| format!("Load {:?} exceeds max {max_load}", equip.load.category))
        }
        StandingGuard::AlignmentIn { allowed } => {
            if ctx.alignment.is_empty()
                || allowed
                    .iter()
                    .any(|a| a.eq_ignore_ascii_case(&ctx.alignment))
            {
                None
            } else {
                let list: Vec<&str> = allowed.iter().map(String::as_str).collect();
                Some(format!("Requires alignment in [{}]", list.join(", ")))
            }
        }
        StandingGuard::AbilityAtLeast { ability, min_score } => {
            let score = ctx
                .stats
                .get(&ability.to_ascii_uppercase())
                .copied()
                .unwrap_or(10);
            (score < *min_score).then(|| format!("Requires {ability} >= {min_score} (has {score})"))
        }
        StandingGuard::RequiresFeature { feature_id } => (!ctx
            .active_features
            .contains(&feature_id.to_ascii_lowercase()))
        .then(|| format!("Requires feature {feature_id}")),
        StandingGuard::ChannelAtLeast { .. } => None,
        StandingGuard::LacksCondition { condition } => ctx
            .effective_conditions
            .contains(&condition.to_ascii_lowercase())
            .then(|| format!("Suppressed while {condition}")),
        StandingGuard::ActiveFlag { flag } => {
            (!ctx.active_flags.contains(&flag.to_ascii_lowercase()))
                .then(|| format!("Requires active flag {flag}"))
        }
        StandingGuard::Not(inner) => match evaluate_slot_standing_guard(inner, ctx) {
            None => Some("Negated standing guard failed".to_string()),
            Some(_) => None,
        },
        StandingGuard::All(guards) => guards
            .iter()
            .find_map(|g| evaluate_slot_standing_guard(g, ctx)),
        StandingGuard::Any(guards) => {
            if guards.is_empty() {
                return None;
            }
            let mut last_err = None;
            for g in guards {
                let reason = evaluate_slot_standing_guard(g, ctx)?;
                last_err = Some(reason);
            }
            Some(last_err.unwrap_or_else(|| "Standing guard unsatisfied".to_string()))
        }
    }
}

fn build_guard_context(
    engine: &Engine,
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> FeatureGuardContext {
    let combat_ok = snapshot.is_domain_available(SnapshotDomain::Combat);
    let equipment = combat_ok.then(|| engine.evaluate_equipment_topology(draft));
    let mut stats = BTreeMap::new();
    if snapshot.is_domain_available(SnapshotDomain::CoreStats) {
        for (k, &v) in &snapshot.stats {
            stats.insert(k.to_ascii_uppercase(), v);
        }
    }

    let mut active_features = BTreeSet::new();
    for ability in &snapshot.active_abilities {
        active_features.insert(ability.to_ascii_lowercase());
    }
    for (_, name) in &draft.abilities {
        active_features.insert(name.to_ascii_lowercase());
    }
    for rec in &draft.decisions {
        for val in rec.binding.values() {
            active_features.insert(val.to_ascii_lowercase());
        }
    }

    let mut active_flags = BTreeSet::new();
    for st in &snapshot.active_states {
        active_flags.insert(st.to_ascii_lowercase());
    }
    for st in &draft.active_states {
        active_flags.insert(st.to_ascii_lowercase());
    }

    let mut effective_conditions = BTreeSet::new();
    if combat_ok {
        let now_round = draft.encounter_ledger.clock.round;
        for (key, clock) in &draft.encounter_ledger.sustained_clocks {
            if actor_matches_character(key.actor.as_str(), draft) && clock.active {
                active_flags.insert(key.clock_id.to_ascii_lowercase());
                active_flags.insert(clock.mechanism_id.as_str().to_ascii_lowercase());
            }
        }
        for (actor, cond_state) in &draft.encounter_ledger.conditions {
            if !actor_matches_character(actor.as_str(), draft) {
                continue;
            }
            for cond in &cond_state.active_conditions {
                if cond.expires_round.is_some_and(|exp| exp <= now_round) {
                    continue;
                }
                let suppressed = cond_state.suppression_masks.iter().any(|mask| {
                    mask.expires_round.is_none_or(|exp| exp > now_round)
                        && mask.suppressed_conditions.contains(&cond.condition)
                });
                if !suppressed {
                    effective_conditions.insert(cond.condition.as_str().to_ascii_lowercase());
                }
            }
        }
        for cond in &draft.class_play.scene.encounter.conditions {
            if actor_matches_character(&cond.target, draft) {
                effective_conditions.insert(cond.name.to_ascii_lowercase());
            }
        }
    }

    FeatureGuardContext {
        equipment,
        alignment: draft.alignment.trim().to_string(),
        stats,
        active_features,
        active_flags,
        effective_conditions,
    }
}

fn format_attr_summary(attrs: &BTreeMap<String, AttrValue>) -> String {
    attrs
        .iter()
        .map(|(k, v)| match v {
            AttrValue::Text(s) => format!("{k}: {s}"),
            AttrValue::Int(n) => format!("{k}: {n}"),
            AttrValue::Bool(b) => format!("{k}: {b}"),
            AttrValue::Rational(r) => format!("{k}: {r}"),
            AttrValue::FacetMask(m) => format!("{k}: {}", m.canonical_names().join("/")),
            AttrValue::Tags(tags) => {
                let joined: Vec<&str> = tags.iter().map(String::as_str).collect();
                format!("{k}: {}", joined.join(", "))
            }
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

fn project_slot_node_entry(
    class_id: &str,
    node: &SlotNode,
    guards: &BTreeSet<StandingGuard>,
    guard_ctx: &FeatureGuardContext,
    draft: &CharacterDraft,
) -> Option<FeatureTreeEntry> {
    let leaf_segment = node
        .path
        .as_str()
        .rsplit('.')
        .next()
        .unwrap_or(node.path.as_str());
    let (name, detail) = match &node.payload {
        SlotPayload::FeatureGrant(grant) => {
            let attr_text = format_attr_summary(&grant.attrs);
            let detail = if attr_text.is_empty() {
                format!("Lvl {}", node.unlock_level)
            } else {
                format!("Lvl {} · {attr_text}", node.unlock_level)
            };
            (grant.display_name.clone(), detail)
        }
        SlotPayload::DecisionSlot(spec) => {
            let binding_label = draft
                .decisions
                .iter()
                .find(|rec| rec.slot_path == node.path)
                .map(|rec| match &rec.binding {
                    DecisionBinding::Bound(v) => v.clone(),
                    DecisionBinding::BoundChain(chain) => chain.join(" -> "),
                    DecisionBinding::UnboundNoOp => "Unbound (No-Op)".to_string(),
                })
                .unwrap_or_else(|| "Unbound".to_string());
            let cadence = match spec.rebind {
                RebindCadence::BuildPermanent => "Build",
                RebindCadence::DailyRest => "Daily",
                RebindCadence::EncounterTimed => "Encounter",
            };
            (
                format!(
                    "{}: {binding_label}",
                    title_case(&leaf_segment.replace('_', " "))
                ),
                format!("Lvl {} · {cadence}", node.unlock_level),
            )
        }
        SlotPayload::ScalingTrackGrant(grant) => (
            format!(
                "{} ({})",
                title_case(&leaf_segment.replace('_', " ")),
                grant.track_id
            ),
            format!("Lvl {} · Rate {}", node.unlock_level, grant.rate),
        ),
        SlotPayload::MagicTrack(spec) => (
            format!(
                "{} Magic ({:?})",
                title_case(&spec.track_key),
                spec.power_source
            ),
            format!(
                "Lvl {} · {} · Max L{}",
                node.unlock_level, spec.casting_ability, spec.max_spell_level
            ),
        ),
        SlotPayload::Chassis(_) | SlotPayload::Container { .. } => return None,
    };

    let mut suppressed_reasons = Vec::new();
    for guard in guards {
        if let Some(reason) = evaluate_slot_standing_guard(guard, guard_ctx) {
            suppressed_reasons.push(reason);
        }
    }
    let active = suppressed_reasons.is_empty();
    let suppressed_reason = if active {
        None
    } else {
        Some(suppressed_reasons.join("; "))
    };
    let ui_series_group = node
        .ui_series_group
        .clone()
        .filter(|g| !g.trim().is_empty())
        .unwrap_or_else(|| title_case(class_id));

    Some(FeatureTreeEntry {
        slot_path: node.path.as_str().to_string(),
        name,
        ui_series_group,
        detail,
        active,
        suppressed_reason,
    })
}

fn build_feature_nodes(
    engine: &Engine,
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> Vec<FeatureTreeEntry> {
    let mut guard_ctx = build_guard_context(engine, draft, snapshot);
    let class_levels = character_class_levels(draft, snapshot);

    // Seed unlocked FeatureGrant IDs so sibling RequiresFeature guards see them.
    for (class_id, class_level) in &class_levels {
        if let Some(tree) = engine.pack().slot_tree_for_class(class_id) {
            for (_, node) in tree.feature_nodes() {
                if node.unlock_level <= *class_level {
                    if let SlotPayload::FeatureGrant(grant) = &node.payload {
                        guard_ctx
                            .active_features
                            .insert(grant.feature_id.to_ascii_lowercase());
                    }
                }
            }
        }
    }

    let mut entries = Vec::new();
    let mut seen_paths = BTreeSet::new();

    for (class_id, class_level) in &class_levels {
        let Some(tree) = engine.pack().slot_tree_for_class(class_id) else {
            continue;
        };
        for (path, node) in tree.feature_nodes() {
            if node.unlock_level > *class_level {
                continue;
            }
            let guards = tree.effective_standing_guards(path);
            if let Some(entry) = project_slot_node_entry(class_id, node, &guards, &guard_ctx, draft)
            {
                seen_paths.insert(entry.slot_path.clone());
                entries.push(entry);
            }
        }
    }

    for rec in &draft.decisions {
        if seen_paths.contains(rec.slot_path.as_str()) {
            continue;
        }
        let leaf = rec
            .slot_path
            .as_str()
            .rsplit('.')
            .next()
            .unwrap_or(rec.slot_path.as_str());
        let bound_text = match &rec.binding {
            DecisionBinding::Bound(v) => v.clone(),
            DecisionBinding::BoundChain(chain) => chain.join(" -> "),
            DecisionBinding::UnboundNoOp => "Unbound (No-Op)".to_string(),
        };
        let group = rec
            .owner_class_id
            .as_deref()
            .map(title_case)
            .unwrap_or_else(|| "Character Decisions".to_string());
        let lease_suffix = rec
            .lease_id
            .map(|id| format!(" · Lease #{}", id.as_u64()))
            .unwrap_or_default();
        entries.push(FeatureTreeEntry {
            slot_path: rec.slot_path.as_str().to_string(),
            name: format!("{}: {bound_text}", title_case(&leaf.replace('_', " "))),
            ui_series_group: group,
            detail: format!("Lvl {}{lease_suffix}", rec.acquired_at_level),
            active: true,
            suppressed_reason: None,
        });
    }

    entries
}

fn subordinate_kind_label(kind: SubordinateKind) -> &'static str {
    match kind {
        SubordinateKind::AnimalCompanion => "Animal Companion",
        SubordinateKind::Familiar => "Familiar",
        SubordinateKind::Eidolon => "Eidolon",
        SubordinateKind::Mount => "Mount",
        SubordinateKind::Cohort => "Cohort",
        SubordinateKind::Phantom => "Phantom",
        SubordinateKind::BondedWeapon => "Bonded Weapon",
    }
}

fn find_subordinate_entity<'a>(
    entities: &'a [SubordinateEntity],
    id: &str,
) -> Option<&'a SubordinateEntity> {
    for entity in entities {
        if entity.id == id {
            return Some(entity);
        }
        if let Some(nested) = find_subordinate_entity(&entity.nested_subordinates, id) {
            return Some(nested);
        }
    }
    None
}

fn subordinate_snapshot_to_view(
    sub: &SubordinateSnapshot,
    entity: Option<&SubordinateEntity>,
    out: &mut Vec<SubordinateStratumView>,
) {
    let kind_label = subordinate_kind_label(sub.kind).to_string();
    let mut scores = BTreeMap::new();
    for ability in AbilityKind::ALL {
        if let Some(score) = sub.stat_snapshot.abilities.get(ability).effective_score() {
            scores.insert(ability.key().to_ascii_uppercase(), score);
        }
    }

    let natural_armor = sub.stat_snapshot.ac_projection.natural_armor.total.max(0) as u32;
    let base_hd = match entity.map(|e| &e.hp_rule) {
        Some(SubordinateHpRule::OwnHitDice {
            racial_hd_count, ..
        }) => (*racial_hd_count).max(sub.stat_snapshot.character_hd),
        _ => sub.stat_snapshot.character_hd,
    };
    let bonus_hd = (sub.stat_snapshot.character_hd as i32).saturating_sub(base_hd as i32);

    let mut abilities = Vec::new();
    for grant_id in &sub.active_master_grant_ids {
        let label = entity
            .and_then(|e| e.master_grants.iter().find(|g| &g.id == grant_id))
            .map(|g| g.label.clone())
            .unwrap_or_else(|| grant_id.clone());
        if !abilities.contains(&label) {
            abilities.push(label);
        }
    }
    for flag in &sub.stat_snapshot.active_flags {
        if !abilities.contains(flag) {
            abilities.push(flag.clone());
        }
    }

    let mut traits_summary = vec![if sub.within_master_reach {
        "Within Reach".to_string()
    } else {
        "Outside Reach".to_string()
    }];
    if let Some(hardness) = sub.effective_hardness {
        traits_summary.push(format!("Hardness {hardness}"));
    }
    if !sub.is_active {
        traits_summary.push("Inactive".to_string());
    }

    out.push(SubordinateStratumView {
        name: sub.name.clone(),
        kind: kind_label.clone(),
        species: kind_label,
        base_hd,
        scores,
        natural_armor,
        master_level: sub.effective_level.max(0) as u32,
        bonus_hd,
        ac_bonus: sub.stat_snapshot.ac_projection.natural_armor.total,
        spell_resistance: None,
        hit_points: Some(i64::from(sub.effective_hp)),
        armor_class: Some(sub.stat_snapshot.ac_projection.total),
        touch_ac: Some(sub.stat_snapshot.ac_projection.touch),
        bab: Some(sub.effective_bab),
        saves: Some((
            sub.effective_base_saves.fort,
            sub.effective_base_saves.reflex,
            sub.effective_base_saves.will,
        )),
        bonus_tricks: 0,
        abilities,
        traits_summary,
    });

    for nested_snap in sub.nested.values() {
        let nested_entity =
            entity.and_then(|e| find_subordinate_entity(&e.nested_subordinates, &nested_snap.id));
        subordinate_snapshot_to_view(nested_snap, nested_entity, out);
    }
}

fn build_subordinates(
    engine: &Engine,
    draft: &CharacterDraft,
    snapshot: &CharacterSnapshot,
) -> Vec<SubordinateStratumView> {
    let mut views = Vec::new();
    if !draft.subordinates.is_empty() {
        if let Ok(eval) =
            engine.evaluate_subordinates_three_stratum(draft, &StatDagOverlay::default())
        {
            for sub in eval.stratum_2_subordinates.values() {
                let entity = find_subordinate_entity(&draft.subordinates, &sub.id);
                subordinate_snapshot_to_view(sub, entity, &mut views);
            }
        }
    }

    for comp in &snapshot.companions {
        let view = companion_snapshot_to_stratum(comp);
        if !views.iter().any(|existing| {
            existing.name.eq_ignore_ascii_case(&view.name)
                && existing.kind.eq_ignore_ascii_case(&view.kind)
        }) {
            views.push(view);
        }
    }

    views
}
