//! Live tabletop EncounterLedger and WieldTopology CLI subcommands (`pcgen play`).

use crate::args::{PlayArgs, PlayAuraConsent, PlayCommand, PlayWieldTopology, RestKind};
use crate::helpers::{read_envelope, save_envelope};
use anyhow::{bail, Context, Result};
use pcgen_builder::{CharacterRepository, NativeSaveEnvelope};
use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
use pcgen_core::coords::{AuraSourceKey, LeaseId};
use pcgen_core::decisions::DecisionBinding;
use pcgen_core::encounter_ledger::{AcquireLeaseRequest, ConcurrencyCapKey, SECONDS_PER_HOUR};
use pcgen_core::mechanisms::{
    ActionEconomyCost, ActorId, AuraConsent, ConcurrencyGroupId, ConcurrencySlot, MechanismId,
    PoolResetCadence, ReplacePolicy,
};
use pcgen_core::slot_algebra::RebindCadence;
use pcgen_core::weapon_modes::{
    AttackDelivery, CreatureSize, DrawAction, PostThrowState, WeaponSpec, WeaponUsageMode,
    WieldTopology,
};
use pcgen_core::CharacterDraft;
use pcgen_engine_core::wield_eval::{
    evaluate_weapon_modes, evaluate_wield_topology, query_off_turn_melee_reaction,
    OffTurnReactionQuery, WeaponEvalContext, WieldTopologyState,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

enum SaveTarget {
    File(PathBuf),
    Repo { dir: PathBuf, id: String },
}

fn resolve_save_target(save_or_id: &str, characters_dir: Option<&Path>) -> SaveTarget {
    let as_path = Path::new(save_or_id);
    if as_path.is_file()
        || save_or_id.contains('/')
        || save_or_id.contains('\\')
        || save_or_id.ends_with(".json")
    {
        return SaveTarget::File(as_path.to_path_buf());
    }
    let dir = characters_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("characters"));
    SaveTarget::Repo {
        dir,
        id: save_or_id.to_string(),
    }
}

fn load_target(target: &SaveTarget) -> Result<NativeSaveEnvelope> {
    match target {
        SaveTarget::File(path) => read_envelope(path),
        SaveTarget::Repo { dir, id } => {
            let repo = CharacterRepository::new(dir);
            pcgen_save_migrate::load_migrating(&repo, id)
                .with_context(|| format!("failed to load character `{id}` from {}", dir.display()))
        }
    }
}

fn persist_target(target: &SaveTarget, envelope: &NativeSaveEnvelope) -> Result<()> {
    match target {
        SaveTarget::File(path) => save_envelope(path, envelope),
        SaveTarget::Repo { dir, .. } => {
            let repo = CharacterRepository::new(dir);
            repo.save(envelope).with_context(|| {
                format!(
                    "failed to save character `{}` into {}",
                    envelope.character.id,
                    dir.display()
                )
            })
        }
    }
}

pub(crate) fn run_play(args: PlayArgs) -> Result<()> {
    let chars_dir = args.characters_dir.as_deref();
    match args.command {
        PlayCommand::Status { save_or_id, json } => {
            let target = resolve_save_target(&save_or_id, chars_dir);
            let envelope = load_target(&target)?;
            run_play_status(&envelope.character, json)
        }
        PlayCommand::Rest { save_or_id, kind } => {
            let target = resolve_save_target(&save_or_id, chars_dir);
            let mut envelope = load_target(&target)?;
            run_play_rest(&target, &mut envelope, kind)
        }
        PlayCommand::Wield {
            save_or_id,
            weapon,
            topology,
        } => {
            let target = resolve_save_target(&save_or_id, chars_dir);
            let mut envelope = load_target(&target)?;
            run_play_wield(&target, &mut envelope, &weapon, topology)
        }
        PlayCommand::Flex {
            save_or_id,
            acquire,
            evict,
            evict_ids,
            duration,
            cap,
        } => {
            let target = resolve_save_target(&save_or_id, chars_dir);
            let mut envelope = load_target(&target)?;
            run_play_flex(
                &target,
                &mut envelope,
                acquire.as_deref(),
                evict.as_deref(),
                &evict_ids,
                duration,
                cap,
            )
        }
        PlayCommand::Aura {
            save_or_id,
            ally,
            consent,
            source,
        } => {
            let target = resolve_save_target(&save_or_id, chars_dir);
            let mut envelope = load_target(&target)?;
            run_play_aura(&target, &mut envelope, &ally, consent, &source)
        }
    }
}

fn run_play_status(draft: &CharacterDraft, as_json: bool) -> Result<()> {
    let ledger = &draft.encounter_ledger;
    if as_json {
        let payload = serde_json::json!({
            "id": draft.id,
            "name": draft.name,
            "revision": draft.class_play.revision,
            "active_weapon": draft.choices.get("play.active_weapon"),
            "wield_topology": draft.wield_topology,
            "encounter_ledger": ledger,
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
        return Ok(());
    }

    println!(
        "Character: {} ({}) [rev {}]",
        draft.name, draft.id, draft.class_play.revision
    );
    println!(
        "WieldTopology: {:?}{}",
        draft.wield_topology,
        draft
            .choices
            .get("play.active_weapon")
            .map(|w| format!(" (weapon: {w})"))
            .unwrap_or_default()
    );
    println!(
        "Clock: round={} turn={} elapsed={}s next_lease=#{}",
        ledger.clock.round,
        ledger.clock.turn_index,
        ledger.clock.elapsed_seconds,
        ledger.clock.next_lease_id.as_u64()
    );

    println!("Pools ({}):", ledger.pools.len());
    for (key, state) in &ledger.pools {
        println!(
            "  - {}:{} = {}/{} ({:?})",
            key.actor,
            key.pool_id,
            state.remaining(),
            state.capacity,
            state.cadence
        );
    }

    println!("Sustained Clocks ({}):", ledger.sustained_clocks.len());
    for (key, state) in &ledger.sustained_clocks {
        println!(
            "  - {}:{} `{}` active={} linger_until={:?}",
            key.actor, key.clock_id, state.display_name, state.active, state.lingering_until_round
        );
    }

    println!("Relational Marks ({}):", ledger.relational_marks.len());
    for (key, mark) in &ledger.relational_marks {
        println!(
            "  - {} -[{}]-> {} active={} expires={:?}",
            key.source, key.kind, key.target, mark.active, mark.expires_round
        );
    }

    println!("Cooldown Lockouts ({}):", ledger.cooldown_lockouts.len());
    for (key, lockout) in &ledger.cooldown_lockouts {
        let target = key
            .target
            .as_ref()
            .map(|t| t.to_string())
            .unwrap_or_else(|| "self".to_string());
        println!(
            "  - {}:{} -> {} expires={}s ({})",
            key.source, key.kind, target, lockout.expires_seconds, lockout.reason
        );
    }

    println!("Active Leases ({}):", ledger.timed_overlays.len());
    for (lease_id, lease) in &ledger.timed_overlays {
        println!(
            "  - lease:{} [{}] choices=[{}] expires_round={} cost={:?}",
            lease_id.as_u64(),
            lease.overlay_kind,
            lease.granted_choices.join(" -> "),
            lease.expires_round,
            lease.action_cost
        );
    }

    println!("Aura Consents ({}):", ledger.aura_consents.len());
    for (key, consent) in &ledger.aura_consents {
        println!(
            "  - {} @ {} => {:?}",
            key.recipient, key.source_key, consent
        );
    }
    Ok(())
}

fn run_play_rest(
    target: &SaveTarget,
    envelope: &mut NativeSaveEnvelope,
    kind: RestKind,
) -> Result<()> {
    let draft = &mut envelope.character;
    let ledger = &mut draft.encounter_ledger;

    let leases_before = ledger.timed_overlays.len();
    let decisions_before = draft.decisions.len();
    let lockouts_before = ledger.cooldown_lockouts.len();
    let mut reset_daily_decisions = 0usize;

    match kind {
        RestKind::Encounter => {
            ledger.reset_cadence(PoolResetCadence::Encounter);
            for clock in ledger.sustained_clocks.values_mut() {
                clock.active = false;
                clock.lingering_until_round = None;
            }
            ledger.relational_marks.clear();
            ledger.timed_overlays.clear();
            draft
                .decisions
                .retain(|rec| rec.cadence != RebindCadence::EncounterTimed);
        }
        RestKind::Daily => {
            ledger.reset_cadence(PoolResetCadence::Encounter);
            ledger.reset_cadence(PoolResetCadence::Daily);
            for clock in ledger.sustained_clocks.values_mut() {
                clock.active = false;
                clock.lingering_until_round = None;
            }
            ledger.relational_marks.clear();
            ledger.timed_overlays.clear();
            ledger
                .advance_seconds(24 * SECONDS_PER_HOUR)
                .map_err(|err| anyhow::anyhow!("{err}"))?;
            for rec in &mut draft.decisions {
                if rec.cadence == RebindCadence::DailyRest {
                    rec.binding = DecisionBinding::UnboundNoOp;
                    reset_daily_decisions = reset_daily_decisions.saturating_add(1);
                }
            }
            draft
                .decisions
                .retain(|rec| rec.cadence != RebindCadence::EncounterTimed);
        }
    }

    draft.class_play.revision = draft.class_play.revision.saturating_add(1);
    persist_target(target, envelope)?;

    let expired_leases =
        leases_before.saturating_sub(envelope.character.encounter_ledger.timed_overlays.len());
    let expired_encounter_decisions =
        decisions_before.saturating_sub(envelope.character.decisions.len());
    let expired_lockouts =
        lockouts_before.saturating_sub(envelope.character.encounter_ledger.cooldown_lockouts.len());

    let kind_label = match kind {
        RestKind::Encounter => "encounter",
        RestKind::Daily => "daily",
    };
    println!(
        "rest complete ({kind_label}) for {} ({}): expired_leases={} reset_daily_decisions={} expired_encounter_decisions={} expired_lockouts={}",
        envelope.character.name,
        envelope.character.id,
        expired_leases,
        reset_daily_decisions,
        expired_encounter_decisions,
        expired_lockouts
    );
    Ok(())
}

fn synthesize_weapon_spec(weapon: &str, topology: PlayWieldTopology) -> WeaponSpec {
    let lower = weapon.trim().to_ascii_lowercase();
    let is_light = lower.contains("dagger")
        || lower.contains("short sword")
        || lower.contains("shortsword")
        || lower.contains("kukri")
        || lower.contains("starknife")
        || lower.contains("handaxe");
    let is_rapier_or_whip = lower.contains("rapier") || lower.contains("whip");
    let is_bow_or_xbow =
        lower.contains("bow") || lower.contains("crossbow") || lower.contains("sling");
    let is_two_handed_only = lower.contains("greatsword")
        || lower.contains("greataxe")
        || lower.contains("glaive")
        || lower.contains("halberd")
        || lower.contains("falchion")
        || lower.contains("earth breaker");
    let is_finesseable = is_light || is_rapier_or_whip;

    let mut modes = Vec::new();
    if is_bow_or_xbow || topology == PlayWieldTopology::Ranged {
        modes.push(WeaponUsageMode::Projectile {
            range_increment: 100,
            composite_cap: None,
        });
    }
    if !is_bow_or_xbow {
        if !is_two_handed_only {
            modes.push(WeaponUsageMode::MeleeOneHanded);
        }
        modes.push(WeaponUsageMode::MeleeTwoHanded {
            two_hand_power_eligible: !is_light && !is_rapier_or_whip,
        });
    }
    if lower.contains("dagger")
        || lower.contains("javelin")
        || lower.contains("starknife")
        || lower.contains("throwing")
        || topology == PlayWieldTopology::Thrown
    {
        modes.push(WeaponUsageMode::Thrown {
            range_increment: 10,
            draw_action: DrawAction::MoveUnlessQuickDraw,
            post_throw_state: PostThrowState::DroppedAtTarget,
        });
    }

    WeaponSpec {
        id: lower.replace(' ', "_"),
        name: weapon.trim().to_string(),
        base_damage: DiceTerm::dice_only(1, 8),
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(2, 0, 0),
        crit_multiplier: D20Mult::DOUBLE,
        is_light,
        is_finesseable,
        damage_types: vec!["slashing".to_string()],
        modes,
    }
}

fn build_weapon_eval_context(draft: &CharacterDraft) -> WeaponEvalContext {
    let mut ability_mods = BTreeMap::new();
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        let score = draft.stats.get(key).copied().unwrap_or(10);
        ability_mods.insert(key.to_string(), (score - 10).div_euclid(2));
    }
    let has_feat = |needle: &str| {
        draft
            .abilities
            .iter()
            .any(|(_, name)| name.eq_ignore_ascii_case(needle))
            || draft.encounter_ledger.timed_overlays.values().any(|lease| {
                lease.expires_round > draft.encounter_ledger.clock.round
                    && lease
                        .granted_choices
                        .iter()
                        .any(|c| c.eq_ignore_ascii_case(needle))
            })
    };
    WeaponEvalContext {
        ability_mods,
        has_weapon_finesse: has_feat("Weapon Finesse"),
        has_quick_draw: has_feat("Quick Draw"),
        has_two_weapon_fighting: has_feat("Two-Weapon Fighting"),
        has_double_slice: has_feat("Double Slice"),
        has_improved_shield_bash: has_feat("Improved Shield Bash"),
        has_unhindering_shield: has_feat("Unhindering Shield"),
        stat_replacements: Vec::new(),
    }
}

fn run_play_wield(
    target: &SaveTarget,
    envelope: &mut NativeSaveEnvelope,
    weapon: &str,
    topology: PlayWieldTopology,
) -> Result<()> {
    let trimmed_weapon = weapon.trim();
    if trimmed_weapon.is_empty() {
        bail!("--weapon cannot be empty");
    }

    let (wield_topology, equip_slot, delivery, topology_label) = match topology {
        PlayWieldTopology::OneHanded => (
            WieldTopology::OneHanded,
            "primary",
            AttackDelivery::Melee,
            "one-handed",
        ),
        PlayWieldTopology::TwoHanded => (
            WieldTopology::TwoHanded,
            "two_hands",
            AttackDelivery::Melee,
            "two-handed",
        ),
        PlayWieldTopology::TwoWeaponPrimary => (
            WieldTopology::TwoWeaponFighting,
            "primary",
            AttackDelivery::Melee,
            "two-weapon-primary",
        ),
        PlayWieldTopology::TwoWeaponOffhand => (
            WieldTopology::TwoWeaponFighting,
            "secondary",
            AttackDelivery::Melee,
            "two-weapon-offhand",
        ),
        PlayWieldTopology::Thrown => (
            WieldTopology::OneHanded,
            "primary",
            AttackDelivery::Thrown,
            "thrown",
        ),
        PlayWieldTopology::Ranged => (
            WieldTopology::TwoHanded,
            "two_hands",
            AttackDelivery::Projectile,
            "ranged",
        ),
    };

    let draft = &mut envelope.character;
    draft.wield_topology = wield_topology;
    draft
        .equip_slots
        .insert(trimmed_weapon.to_ascii_lowercase(), equip_slot.to_string());
    draft
        .choices
        .insert("play.active_weapon".to_string(), trimmed_weapon.to_string());
    draft.class_play.revision = draft.class_play.revision.saturating_add(1);

    let spec = synthesize_weapon_spec(trimmed_weapon, topology);
    let ctx = build_weapon_eval_context(draft);
    let mode_eval = evaluate_weapon_modes(&spec, &ctx);
    let topo_eval = evaluate_wield_topology(
        WieldTopologyState::new(wield_topology),
        spec.is_light,
        ctx.has_two_weapon_fighting,
    );
    let reaction = query_off_turn_melee_reaction(
        &spec,
        OffTurnReactionQuery {
            last_attack_delivery: Some(delivery),
            last_thrown_post_state: (delivery == AttackDelivery::Thrown)
                .then_some(PostThrowState::DroppedAtTarget),
            has_backup_weapon_in_hand: matches!(
                topology,
                PlayWieldTopology::TwoWeaponPrimary | PlayWieldTopology::TwoWeaponOffhand
            ),
            active_topology: wield_topology,
        },
    );

    let selected_mode = match topology {
        PlayWieldTopology::TwoHanded => mode_eval
            .melee_two_handed()
            .or_else(|| mode_eval.first_for_delivery(delivery)),
        PlayWieldTopology::OneHanded
        | PlayWieldTopology::TwoWeaponPrimary
        | PlayWieldTopology::TwoWeaponOffhand => mode_eval
            .melee_one_handed()
            .or_else(|| mode_eval.first_for_delivery(delivery)),
        PlayWieldTopology::Thrown => mode_eval.thrown(),
        PlayWieldTopology::Ranged => mode_eval.projectile(),
    };

    persist_target(target, envelope)?;

    let two_hand_power = selected_mode.is_some_and(|m| m.two_hand_power_eligible);
    let atk_summary = selected_mode
        .map(|m| format!("{} ({:+})", m.attack_ability, m.attack_ability_mod))
        .unwrap_or_else(|| "STR (+0)".to_string());
    let dmg_summary = selected_mode
        .map(|m| {
            format!(
                "{} x{} ({:+})",
                m.damage_ability, m.damage_ability_multiplier, m.damage_ability_bonus
            )
        })
        .unwrap_or_else(|| "STR x1 (+0)".to_string());

    println!(
        "wield updated for {} ({}): weapon=`{}` topology={} ({:?})",
        envelope.character.name,
        envelope.character.id,
        trimmed_weapon,
        topology_label,
        wield_topology
    );
    println!(
        "  attack: {atk_summary} | twf_penalties: primary={:+} offhand={:+}",
        topo_eval.twf_primary_penalty, topo_eval.twf_off_hand_penalty
    );
    println!("  damage: {dmg_summary} | two_hand_power_eligible={two_hand_power}");
    println!(
        "  parry_eligible={} | shield_ac_suppressed={}",
        reaction.can_parry_or_react_melee, topo_eval.shield_ac_suppressed
    );
    Ok(())
}

fn default_flex_cap(draft: &CharacterDraft) -> u32 {
    let brawler_lvl = draft.level_in_class("Brawler");
    if brawler_lvl >= 20 {
        4
    } else if brawler_lvl >= 10 {
        3
    } else if brawler_lvl >= 6 {
        2
    } else {
        1
    }
}

fn parse_lease_id(raw: &str) -> Result<LeaseId> {
    let stripped = raw
        .trim()
        .strip_prefix("lease:")
        .or_else(|| raw.trim().strip_prefix('#'))
        .unwrap_or(raw.trim());
    let parsed = stripped.parse::<u64>().with_context(|| {
        format!("invalid lease ID `{raw}` (expected positive integer or `lease:<id>`)")
    })?;
    if parsed == 0 {
        bail!("lease ID must be >= 1");
    }
    Ok(LeaseId::new(parsed))
}

fn run_play_flex(
    target: &SaveTarget,
    envelope: &mut NativeSaveEnvelope,
    acquire: Option<&str>,
    evict: Option<&str>,
    evict_ids: &[String],
    duration: u32,
    cap_override: Option<u32>,
) -> Result<()> {
    let draft = &mut envelope.character;
    let actor = ActorId::new("self");
    let group = ConcurrencyGroupId::new("martial_flexibility");

    if let Some(raw_evict) = evict {
        let lease_id = parse_lease_id(raw_evict)?;
        let Some(removed) = draft.encounter_ledger.timed_overlays.remove(&lease_id) else {
            bail!(
                "Martial Flexibility lease `lease:{}` is not active",
                lease_id.as_u64()
            );
        };
        draft.class_play.revision = draft.class_play.revision.saturating_add(1);
        persist_target(target, envelope)?;
        println!(
            "evicted lease:{} [{}] for {} ({})",
            lease_id.as_u64(),
            removed.granted_choices.join(" -> "),
            envelope.character.name,
            envelope.character.id
        );
        return Ok(());
    }

    let Some(feat_raw) = acquire else {
        bail!("pass either --acquire <feat> or --evict <lease_id>");
    };
    let feat = feat_raw.trim();
    if feat.is_empty() {
        bail!("--acquire feat name cannot be empty");
    }
    if duration == 0 {
        bail!("--duration must be at least 1 round");
    }

    if let Some(cap) = cap_override {
        if !(1..=4).contains(&cap) {
            bail!("--cap must be between 1 and 4");
        }
        draft
            .encounter_ledger
            .set_concurrency_cap(actor.clone(), group.clone(), cap);
    } else {
        let cap_key = ConcurrencyCapKey::new(actor.clone(), group.clone());
        let fallback_cap = default_flex_cap(draft);
        draft
            .encounter_ledger
            .concurrency_caps
            .entry(cap_key)
            .or_insert(fallback_cap);
    }

    let normalized_evicts: Vec<String> = evict_ids
        .iter()
        .map(|raw| {
            if raw.starts_with("lease:") || raw.starts_with("clock:") {
                raw.clone()
            } else {
                format!("lease:{}", raw.trim().trim_start_matches('#'))
            }
        })
        .collect();

    let (lease_id, evicted) = draft
        .encounter_ledger
        .acquire_timed_overlay(AcquireLeaseRequest {
            actor: actor.clone(),
            mechanism_id: MechanismId::new("martial_flexibility"),
            overlay_kind: "Martial Flexibility".to_string(),
            concurrency: Some(ConcurrencySlot::new(
                group.clone(),
                1,
                ReplacePolicy::NormalCease,
            )),
            granted_choices: vec![feat.to_string()],
            duration_rounds: duration,
            action_cost: ActionEconomyCost::Move,
            daily_lock_key: None,
            evict_ids: normalized_evicts,
        })
        .map_err(|err| anyhow::anyhow!("Martial Flexibility acquisition blocked: {err}"))?;

    let cap_effective = draft.encounter_ledger.concurrency_cap(&actor, &group);
    let occ_effective = draft.encounter_ledger.group_occupancy(&actor, &group);
    let expires_round = draft
        .encounter_ledger
        .timed_overlays
        .get(&lease_id)
        .map(|l| l.expires_round)
        .unwrap_or(0);

    draft.class_play.revision = draft.class_play.revision.saturating_add(1);
    persist_target(target, envelope)?;

    println!(
        "acquired Martial Flexibility lease:{} feat=`{}` expires_round={} occupancy={}/{}{}",
        lease_id.as_u64(),
        feat,
        expires_round,
        occ_effective,
        cap_effective,
        if evicted.is_empty() {
            String::new()
        } else {
            format!(" evicted=[{}]", evicted.join(", "))
        }
    );
    Ok(())
}

fn run_play_aura(
    target: &SaveTarget,
    envelope: &mut NativeSaveEnvelope,
    ally: &str,
    consent: PlayAuraConsent,
    source: &str,
) -> Result<()> {
    let ally_trimmed = ally.trim();
    if ally_trimmed.is_empty() {
        bail!("--ally cannot be empty");
    }
    let source_trimmed = source.trim();
    if source_trimmed.is_empty() {
        bail!("--source cannot be empty");
    }

    let mapped = match consent {
        PlayAuraConsent::Accept => AuraConsent::AcceptExternal,
        PlayAuraConsent::UseOwnRage => AuraConsent::UseOwnRageStats,
        PlayAuraConsent::Decline => AuraConsent::Decline,
    };

    envelope
        .character
        .encounter_ledger
        .set_aura_consent(
            ActorId::new(ally_trimmed),
            AuraSourceKey::new(source_trimmed),
            mapped,
        )
        .map_err(|err| anyhow::anyhow!("{err}"))?;
    envelope.character.class_play.revision =
        envelope.character.class_play.revision.saturating_add(1);
    persist_target(target, envelope)?;

    println!(
        "aura consent updated for {} ({}): ally=`{}` source=`{}` consent={:?}",
        envelope.character.name, envelope.character.id, ally_trimmed, source_trimmed, mapped
    );
    Ok(())
}
