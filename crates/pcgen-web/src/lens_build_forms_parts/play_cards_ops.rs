use super::play_cards_views::{default_martial_flex_cap, FLEX_COMBAT_FEATS};
use crate::forms::{FormError, FormResult};
use crate::{AppState, CharacterDraft};
use axum::extract::State;
use axum::Form;
use pcgen_builder::wield_eval::{try_switch_grip, WieldTopologyState};
use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
use pcgen_core::coords::{AuraSourceKey, LeaseId};
use pcgen_core::encounter_ledger::{AcquireLeaseRequest, ActiveAuraState};
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, AuraConsent, ConcurrencyGroupId, ConcurrencySlot, MechanismId,
    ReplacePolicy,
};
use pcgen_core::weapon_modes::{CreatureSize, WeaponSpec, WeaponUsageMode, WieldTopology};
use pcgen_engine::EngineError;
use std::collections::{BTreeMap, BTreeSet};

fn parse_aura_consent_value(raw: &str) -> FormResult<AuraConsent> {
    match raw.trim() {
        "accept_external" => Ok(AuraConsent::AcceptExternal),
        "use_own_rage_stats" => Ok(AuraConsent::UseOwnRageStats),
        "decline" => Ok(AuraConsent::Decline),
        other => Err(FormError::Engine(EngineError::invalid_input(format!(
            "Unsupported aura_consent `{other}`"
        )))),
    }
}

fn apply_set_wield_topology(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let raw = f
        .get("wield_topology")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing wield_topology")))?;
    let is_own_turn = f.contains_key("is_own_turn");
    let next = match raw {
        "one_handed" => WieldTopology::OneHanded,
        "two_handed" => WieldTopology::TwoHanded,
        "two_weapon_fighting" => WieldTopology::TwoWeaponFighting,
        "double_weapon_twf" => WieldTopology::DoubleWeaponTwf,
        "buckler_shared_hand" => WieldTopology::BucklerSharedHand {
            suppress_shield_ac_until_next_turn: f
                .contains_key("suppress_shield_ac_until_next_turn"),
            unhindering: f.contains_key("unhindering"),
        },
        "shield_bash_off_hand" => WieldTopology::ShieldBashOffHand {
            retain_shield_ac: f.contains_key("retain_shield_ac"),
        },
        other => {
            return Err(FormError::Engine(EngineError::invalid_input(format!(
                "Unsupported wield_topology `{other}`"
            ))));
        }
    };

    if matches!(
        (draft.wield_topology, next),
        (WieldTopology::OneHanded, WieldTopology::TwoHanded)
            | (WieldTopology::TwoHanded, WieldTopology::OneHanded)
    ) {
        let probe = WeaponSpec {
            id: "grip_probe".to_string(),
            name: "Grip Probe".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(1, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: false,
            damage_types: Vec::new(),
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: true,
                },
            ],
        };
        if let Err(err) = try_switch_grip(
            WieldTopologyState::new(draft.wield_topology),
            &probe,
            next,
            is_own_turn,
        ) {
            return Err(FormError::Engine(EngineError::rule_failure(format!(
                "Illegal grip switch ({err:?}): changing between One-Handed and Two-Handed grip is a free action on the wielder's own turn only"
            ))));
        }
    }

    draft.wield_topology = next;
    Ok(format!("Updated active WieldTopology to {raw}."))
}

fn apply_acquire_martial_flex(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let mut chain = Vec::new();
    let mut saw_gap = false;
    for idx in 0..3usize {
        let val = f
            .get(&format!("flex_choice_{idx}"))
            .map(|s| s.trim())
            .unwrap_or("");
        if val.is_empty() {
            saw_gap = true;
        } else {
            if saw_gap {
                return Err(FormError::Engine(EngineError::invalid_input(
                    "Martial Flexibility chain must be contiguous from choice_0 without gaps",
                )));
            }
            if chain.iter().any(|c: &String| c.eq_ignore_ascii_case(val)) {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Duplicate feat `{val}` in Martial Flexibility chain"
                ))));
            }
            chain.push(val.to_string());
        }
    }
    if chain.is_empty() {
        return Err(FormError::Engine(EngineError::invalid_input(
            "Select at least one combat feat (flex_choice_0) for Martial Flexibility",
        )));
    }

    let mut evict_ids = Vec::new();
    for (k, v) in f {
        if k.starts_with("evict_") && !v.trim().is_empty() {
            evict_ids.push(v.trim().to_string());
        }
    }
    if let Some(raw) = f.get("evict_ids") {
        for part in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            if !evict_ids.iter().any(|existing| existing == part) {
                evict_ids.push(part.to_string());
            }
        }
    }

    validate_flex_chain_prerequisites(draft, &chain, &evict_ids)?;

    let action_cost = match f
        .get("flex_action_cost")
        .map(|s| s.trim())
        .unwrap_or("move")
    {
        "swift" => ActionEconomyCost::Swift,
        "immediate" => ActionEconomyCost::Immediate,
        "free" => ActionEconomyCost::Free,
        _ => ActionEconomyCost::Move,
    };
    let duration_rounds = f
        .get("flex_duration_rounds")
        .and_then(|s| s.trim().parse::<u32>().ok())
        .filter(|&r| r > 0)
        .unwrap_or(10);

    let actor = ActorId::new("self");
    let group = ConcurrencyGroupId::new("martial_flexibility");
    let cap_key =
        pcgen_core::encounter_ledger::ConcurrencyCapKey::new(actor.clone(), group.clone());
    let default_cap = default_martial_flex_cap(draft);
    draft
        .encounter_ledger
        .concurrency_caps
        .entry(cap_key)
        .or_insert(default_cap);
    let weight = chain.len() as u32;
    let (lease_id, evicted) = draft
        .encounter_ledger
        .acquire_timed_overlay(AcquireLeaseRequest {
            actor,
            mechanism_id: MechanismId::new("martial_flexibility"),
            overlay_kind: "Martial Flexibility".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                group,
                weight,
                ReplacePolicy::NormalCease,
            )),
            granted_choices: chain.clone(),
            duration_rounds,
            action_cost,
            daily_lock_key: None,
            evict_ids,
        })
        .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;

    if evicted.is_empty() {
        Ok(format!(
            "Activated Martial Flexibility lease {lease_id}: [{}].",
            chain.join(" -> ")
        ))
    } else {
        Ok(format!(
            "Activated Martial Flexibility lease {lease_id}: [{}] (evicted {}).",
            chain.join(" -> "),
            evicted.join(", ")
        ))
    }
}

fn validate_flex_chain_prerequisites(
    draft: &CharacterDraft,
    chain: &[String],
    evict_ids: &[String],
) -> FormResult<()> {
    let mut available: BTreeSet<String> = draft
        .abilities
        .iter()
        .map(|(_, name)| name.to_ascii_lowercase())
        .collect();
    let now = draft.encounter_ledger.clock.round;
    for (lease_id, lease) in &draft.encounter_ledger.timed_overlays {
        let handle = format!("lease:{}", lease_id.as_u64());
        if lease.expires_round > now && !evict_ids.iter().any(|e| e == &handle) {
            for choice in &lease.granted_choices {
                available.insert(choice.to_ascii_lowercase());
            }
        }
    }

    for choice in chain {
        if let Some(&(_, _, prereqs)) = FLEX_COMBAT_FEATS
            .iter()
            .find(|(id, _, _)| id.eq_ignore_ascii_case(choice))
        {
            for &prereq in prereqs {
                if !available.contains(&prereq.to_ascii_lowercase()) {
                    return Err(FormError::Engine(EngineError::rule_failure(format!(
                        "Martial Flexibility choice `{choice}` requires prerequisite `{prereq}` earlier in the chain or already owned"
                    ))));
                }
            }
        }
        available.insert(choice.to_ascii_lowercase());
    }
    Ok(())
}

fn apply_aura_consent_matrix(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let source = f
        .get("aura_source_key")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Missing aura_source_key")))?;
    let source_key = AuraSourceKey::new(source);
    let ally_count = f
        .get("ally_count")
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(0);
    if ally_count > 64 {
        return Err(FormError::Engine(EngineError::invalid_input(
            "Too many party allies in aura consent matrix",
        )));
    }

    let mut updated = 0usize;
    for idx in 0..ally_count {
        let Some(ally_id) = f
            .get(&format!("ally_id_{idx}"))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let consent_raw = f
            .get(&format!("ally_consent_{idx}"))
            .map(String::as_str)
            .unwrap_or("decline");
        let consent = parse_aura_consent_value(consent_raw)?;
        draft
            .encounter_ledger
            .set_aura_consent(ActorId::new(ally_id), source_key.clone(), consent)
            .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
        updated = updated.saturating_add(1);
    }

    if let Some(new_ally) = f
        .get("new_ally_id")
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
    {
        let consent_raw = f
            .get("new_ally_consent")
            .map(String::as_str)
            .unwrap_or("accept_external");
        let consent = parse_aura_consent_value(consent_raw)?;
        draft
            .encounter_ledger
            .set_aura_consent(ActorId::new(new_ally), source_key, consent)
            .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
        updated = updated.saturating_add(1);
    }

    Ok(format!(
        "Saved Party AuraConsent matrix for `{source}` ({updated} ally stance(s))."
    ))
}

fn apply_play_card_op(
    draft: &mut CharacterDraft,
    f: &BTreeMap<String, String>,
) -> FormResult<String> {
    let op = f.get("op").map(|s| s.trim()).unwrap_or("");
    match op {
        "set_wield_topology" => apply_set_wield_topology(draft, f),
        "acquire_martial_flex" => apply_acquire_martial_flex(draft, f),
        "set_flex_cap" => {
            let cap = f
                .get("flex_cap")
                .and_then(|s| s.trim().parse::<u32>().ok())
                .filter(|&c| (1..=4).contains(&c))
                .ok_or_else(|| {
                    FormError::Engine(EngineError::invalid_input(
                        "flex_cap must be an integer from 1 to 4",
                    ))
                })?;
            draft.encounter_ledger.set_concurrency_cap(
                ActorId::new("self"),
                ConcurrencyGroupId::new("martial_flexibility"),
                cap,
            );
            Ok(format!("Updated Martial Flexibility slot cap to {cap}."))
        }
        "activate_inspired_rage" => {
            let projector = f
                .get("projector_name")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("skald");
            let radius = f
                .get("radius_feet")
                .and_then(|s| s.trim().parse::<u32>().ok())
                .unwrap_or(30);
            let allow_own_rage = f.contains_key("own_rage_override_allowed");
            draft.encounter_ledger.set_active_aura(ActiveAuraState {
                source_key: AuraSourceKey::new("skald:inspired_rage"),
                projector: ActorId::new(projector),
                mechanism_id: MechanismId::new("inspired_rage"),
                label: "Inspired Rage".to_string(),
                radius_feet: radius,
                requires_consent: true,
                own_rage_override_allowed: allow_own_rage,
                active: true,
            });
            Ok(format!(
                "Activated Skald Inspired Rage aura from `{projector}` ({radius} ft)."
            ))
        }
        "set_aura_consent_matrix" => apply_aura_consent_matrix(draft, f),
        "set_aura_consent" => {
            let source = f
                .get("aura_source_key")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .ok_or_else(|| {
                    FormError::Engine(EngineError::invalid_input("Missing aura_source_key"))
                })?;
            let recipient = f
                .get("recipient")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or("self");
            let consent_raw = f.get("aura_consent").map(String::as_str).unwrap_or("");
            let consent = parse_aura_consent_value(consent_raw)?;
            draft
                .encounter_ledger
                .set_aura_consent(ActorId::new(recipient), AuraSourceKey::new(source), consent)
                .map_err(|err| FormError::Engine(EngineError::rule_failure(err.to_string())))?;
            Ok(format!(
                "Updated aura consent for `{source}` ({recipient}) to {}.",
                consent.label()
            ))
        }
        "revoke_lease" => {
            let raw_id = f
                .get("lease_id")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Invalid lease_id")))?;
            let removed = draft
                .encounter_ledger
                .timed_overlays
                .remove(&LeaseId::new(raw_id));
            if removed.is_none() {
                return Err(FormError::Engine(EngineError::rule_failure(format!(
                    "Lease #{raw_id} was not active"
                ))));
            }
            Ok(format!("Revoked lease #{raw_id}."))
        }
        other => Err(FormError::Engine(EngineError::invalid_input(format!(
            "Unsupported play-card op `{other}`"
        )))),
    }
}

/// Dedicated zero-JS `POST /play-cards` handler with typed `FormResult` & `DecisionStatus`.
pub(crate) async fn play_cards_post(
    State(state): State<AppState>,
    Form(f): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = f.get("id").cloned().unwrap_or_default();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        let id_for_save = id.clone();
        tokio::task::spawn_blocking(move || -> FormResult<String> {
            let mut env = state_for_save.repository.load(&id_for_save)?;
            let rev = f
                .get("revision")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .ok_or_else(|| FormError::Engine(EngineError::invalid_input("Invalid revision")))?;
            if rev != env.character.class_play.revision {
                return Err(FormError::conflict(
                    "Character changed; reload before submitting",
                ));
            }
            let msg = apply_play_card_op(&mut env.character, &f)?;
            env.character.class_play.revision = env
                .character
                .class_play
                .revision
                .checked_add(1)
                .ok_or_else(|| FormError::Engine(EngineError::overflow("Revision overflow")))?;
            crate::save_with_history(&state_for_save.repository, &env)?;
            Ok(msg)
        })
        .await
    };
    let entry = match joined {
        Ok(Ok(msg)) => crate::flash::FlashEntry::ok(msg),
        Ok(Err(e)) => crate::flash::FlashEntry::from_form_error("Not recorded", &e),
        Err(e) => crate::flash::FlashEntry::blocking_failed("Not recorded", &e),
    };
    let tok = state.flash.put(entry).to_string();
    crate::flash::see_other(crate::flash::redirect_url(
        "/play-cards",
        [("id", id.as_str()), ("flash", tok.as_str())],
    ))
}
