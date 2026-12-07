use super::lens_and_extensions::CharacterRouteQuery;
use crate::play_card_forms::{
    render_aura_consent_matrix_panel, render_martial_flexibility_panel, render_mechanism_desk,
    render_wield_topology_panel, AuraConsentMatrixView, MartialFlexPanelView, PartyAllyConsentRow,
    PlayCardFormTarget, WeaponModeCardRow,
};
use crate::ui::url;
use crate::{character_context, AppState, CharacterDraft, Engine};
use axum::extract::{Query, State};
use pcgen_builder::wield_eval::{
    evaluate_weapon_modes, evaluate_wield_topology, query_off_turn_melee_reaction,
    OffTurnReactionQuery, WeaponEvalContext, WieldTopologyState,
};
use pcgen_core::abstract_values::{CritProfile, D20Mult, DiceTerm};
use pcgen_core::mechanisms::{ActorId, ConcurrencyGroupId};
use pcgen_core::weapon_modes::{
    AttackDelivery, CreatureSize, DrawAction, PostThrowState, WeaponSpec, WeaponUsageMode,
};
use pcgen_engine::mechanism_vm::{
    evaluate_mechanism_desk, ActiveLeaseSummary, MechanismEvalContext,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub(super) const FLEX_COMBAT_FEATS: &[(&str, &str, &[&str])] = &[
    ("Power Attack", "Power Attack", &[]),
    ("Cleave", "Cleave [prereq: Power Attack]", &["Power Attack"]),
    ("Great Cleave", "Great Cleave [prereq: Cleave]", &["Cleave"]),
    ("Combat Expertise", "Combat Expertise", &[]),
    (
        "Improved Trip",
        "Improved Trip [prereq: Combat Expertise]",
        &["Combat Expertise"],
    ),
    (
        "Greater Trip",
        "Greater Trip [prereq: Improved Trip]",
        &["Improved Trip"],
    ),
    (
        "Improved Disarm",
        "Improved Disarm [prereq: Combat Expertise]",
        &["Combat Expertise"],
    ),
    ("Dodge", "Dodge", &[]),
    ("Mobility", "Mobility [prereq: Dodge]", &["Dodge"]),
    (
        "Spring Attack",
        "Spring Attack [prereq: Mobility]",
        &["Mobility"],
    ),
    ("Blind-Fight", "Blind-Fight", &[]),
    ("Dedicated Adversary", "Dedicated Adversary", &[]),
    ("Step Up", "Step Up", &[]),
    ("Improved Initiative", "Improved Initiative", &[]),
];

/// Render inline generic `play_card_forms` mechanism desk on `/class-play` whenever
/// the character's `EncounterLedger` holds active clocks, leases, auras, or conditions.
pub(crate) fn render_inline_play_cards(out: &mut String, id: &str, draft: &CharacterDraft) {
    let ledger = &draft.encounter_ledger;
    let has_ledger_activity = !ledger.active_auras.is_empty()
        || !ledger.timed_overlays.is_empty()
        || !ledger.sustained_clocks.is_empty()
        || !ledger.conditions.is_empty();
    if !has_ledger_activity {
        return;
    }
    let actor = ActorId::new("self");
    let known = vec![actor.clone()];
    let owned = BTreeSet::new();
    let catalogs = BTreeMap::new();
    let desk = evaluate_mechanism_desk(&MechanismEvalContext {
        actor: &actor,
        mechanisms: &[],
        ledger,
        known_actors: &known,
        owned_features: &owned,
        flex_catalogs: &catalogs,
    });
    let target = PlayCardFormTarget::new("/play-cards", id, draft.class_play.revision);
    render_mechanism_desk(out, &target, &desk);
}

fn build_weapon_eval_context(draft: &CharacterDraft, engine: &Engine) -> WeaponEvalContext {
    let snapshot = engine.evaluate(draft);
    let mut ability_mods = BTreeMap::new();
    for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        let score = snapshot
            .stats
            .get(key)
            .copied()
            .or_else(|| draft.stats.get(key).copied())
            .unwrap_or(10);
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

fn lift_equipment_to_weapon_spec(item: &pcgen_core::EquipmentDefinition) -> Option<WeaponSpec> {
    let is_weapon = item
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Weapon"))
        || item.damage.as_deref().is_some_and(|d| !d.trim().is_empty());
    if !is_weapon {
        return None;
    }
    let base_damage = item
        .damage
        .as_deref()
        .and_then(parse_dice_term_simple)
        .unwrap_or_else(|| DiceTerm::dice_only(1, 6));
    let is_light = item
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("Light"));
    let is_two_handed_only = item
        .wield
        .as_deref()
        .is_some_and(|w| w.eq_ignore_ascii_case("TwoHanded"));
    let lower_name = item.name.to_ascii_lowercase();
    let is_rapier_or_whip = lower_name.contains("rapier") || lower_name.contains("whip");
    let is_finesseable = is_light
        || is_rapier_or_whip
        || item
            .type_tags
            .iter()
            .any(|t| t.eq_ignore_ascii_case("Finesseable"));
    let has_melee = item
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Melee"));
    let has_thrown = item
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Thrown"))
        || lower_name.contains("dagger")
        || lower_name.contains("starknife");
    let has_projectile = item
        .type_tags
        .iter()
        .any(|t| t.eq_ignore_ascii_case("Projectile"));

    let mut modes = Vec::new();
    if has_melee || !has_projectile {
        if is_light {
            modes.push(WeaponUsageMode::MeleeOneHanded);
            modes.push(WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: false,
            });
        } else if is_two_handed_only {
            modes.push(WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: true,
            });
        } else {
            modes.push(WeaponUsageMode::MeleeOneHanded);
            modes.push(WeaponUsageMode::MeleeTwoHanded {
                two_hand_power_eligible: !is_rapier_or_whip,
            });
        }
    }
    if has_thrown {
        modes.push(WeaponUsageMode::Thrown {
            range_increment: 10,
            draw_action: DrawAction::MoveUnlessQuickDraw,
            post_throw_state: PostThrowState::DroppedAtTarget,
        });
    }
    if has_projectile {
        modes.push(WeaponUsageMode::Projectile {
            range_increment: 100,
            composite_cap: None,
        });
    }
    if modes.is_empty() {
        modes.push(WeaponUsageMode::MeleeOneHanded);
    }

    Some(WeaponSpec {
        id: item.id.clone(),
        name: item.name.clone(),
        base_damage,
        base_size: CreatureSize::Medium,
        crit_profile: CritProfile::new(
            u32::try_from(item.crit_range.unwrap_or(1).max(1)).unwrap_or(1),
            0,
            0,
        ),
        crit_multiplier: D20Mult::DOUBLE,
        is_light,
        is_finesseable,
        damage_types: Vec::new(),
        modes,
    })
}

fn parse_dice_term_simple(raw: &str) -> Option<DiceTerm> {
    let trimmed = raw.trim().to_ascii_lowercase();
    let (count_s, sides_s) = trimmed.split_once('d')?;
    let count = count_s.trim().parse::<u32>().ok()?;
    let sides = sides_s
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>()
        .parse::<u32>()
        .ok()?;
    Some(DiceTerm::dice_only(count.max(1), sides.max(1)))
}

fn reference_multimodal_weapons() -> Vec<WeaponSpec> {
    vec![
        WeaponSpec {
            id: "dagger".to_string(),
            name: "Dagger".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string(), "slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: false,
                },
                WeaponUsageMode::Thrown {
                    range_increment: 10,
                    draw_action: DrawAction::MoveUnlessQuickDraw,
                    post_throw_state: PostThrowState::ImmediateReturn,
                },
            ],
        },
        WeaponSpec {
            id: "rapier".to_string(),
            name: "Rapier".to_string(),
            base_damage: DiceTerm::dice_only(1, 6),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(3, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: false,
                },
            ],
        },
        WeaponSpec {
            id: "longsword".to_string(),
            name: "Longsword".to_string(),
            base_damage: DiceTerm::dice_only(1, 8),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: false,
            is_finesseable: false,
            damage_types: vec!["slashing".to_string()],
            modes: vec![
                WeaponUsageMode::MeleeOneHanded,
                WeaponUsageMode::MeleeTwoHanded {
                    two_hand_power_eligible: true,
                },
            ],
        },
    ]
}

fn build_weapon_mode_rows(draft: &CharacterDraft, engine: &Engine) -> Vec<WeaponModeCardRow> {
    let ctx = build_weapon_eval_context(draft, engine);
    let mut specs: Vec<(bool, WeaponSpec)> = Vec::new();
    for item_key in &draft.equipment {
        let item_def = engine.pack().equipment.get(item_key).or_else(|| {
            engine
                .pack()
                .equipment
                .values()
                .find(|e| e.name.eq_ignore_ascii_case(item_key))
        });
        if let Some(def) = item_def {
            if let Some(spec) = lift_equipment_to_weapon_spec(def) {
                specs.push((true, spec));
            }
        }
    }
    if specs.is_empty() {
        for spec in reference_multimodal_weapons() {
            specs.push((false, spec));
        }
    }

    specs
        .into_iter()
        .map(|(equipped, spec)| {
            let evaluation = evaluate_weapon_modes(&spec, &ctx);
            let melee_reaction = query_off_turn_melee_reaction(
                &spec,
                OffTurnReactionQuery {
                    last_attack_delivery: Some(AttackDelivery::Melee),
                    last_thrown_post_state: None,
                    has_backup_weapon_in_hand: false,
                    active_topology: draft.wield_topology,
                },
            );
            let thrown_reaction = query_off_turn_melee_reaction(
                &spec,
                OffTurnReactionQuery {
                    last_attack_delivery: Some(AttackDelivery::Thrown),
                    last_thrown_post_state: None,
                    has_backup_weapon_in_hand: false,
                    active_topology: draft.wield_topology,
                },
            );
            WeaponModeCardRow {
                equipped,
                evaluation,
                melee_reaction,
                thrown_reaction,
            }
        })
        .collect()
}

pub(super) fn default_martial_flex_cap(draft: &CharacterDraft) -> u32 {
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

fn build_martial_flex_view(draft: &CharacterDraft) -> MartialFlexPanelView {
    let actor = ActorId::new("self");
    let group = ConcurrencyGroupId::new("martial_flexibility");
    let ledger = &draft.encounter_ledger;
    let default_cap = default_martial_flex_cap(draft);
    let cap_key =
        pcgen_core::encounter_ledger::ConcurrencyCapKey::new(actor.clone(), group.clone());
    let capacity = ledger
        .concurrency_caps
        .get(&cap_key)
        .copied()
        .unwrap_or(default_cap);
    let occupants = ledger.group_occupants(&actor, &group);
    let occupied_weight = occupants
        .iter()
        .fold(0u32, |acc, item| acc.saturating_add(item.weight));
    let active_leases: Vec<ActiveLeaseSummary> = ledger
        .timed_overlays
        .values()
        .filter(|lease| {
            lease.actor == actor
                && lease.expires_round > ledger.clock.round
                && lease
                    .concurrency
                    .as_ref()
                    .is_some_and(|slot| slot.group == group)
        })
        .map(|lease| ActiveLeaseSummary {
            lease_id: lease.lease_id,
            mechanism_id: lease.mechanism_id.clone(),
            overlay_kind: lease.overlay_kind.clone(),
            granted_choices: lease.granted_choices.clone(),
            expires_round: lease.expires_round,
            remaining_rounds: lease.expires_round.saturating_sub(ledger.clock.round),
            action_cost: lease.action_cost,
        })
        .collect();

    let feat_options = FLEX_COMBAT_FEATS
        .iter()
        .map(|&(id, label, _)| (id.to_string(), label.to_string()))
        .collect();

    MartialFlexPanelView {
        occupied_weight,
        capacity,
        occupants,
        active_leases,
        feat_options,
    }
}

fn build_aura_consent_matrices(draft: &CharacterDraft) -> Vec<AuraConsentMatrixView> {
    let ledger = &draft.encounter_ledger;
    let mut base_allies = BTreeSet::new();
    base_allies.insert(ActorId::new("self"));
    for key in ledger.aura_consents.keys() {
        base_allies.insert(key.recipient.clone());
    }
    for sub in &draft.subordinates {
        if !sub.id.trim().is_empty() {
            base_allies.insert(ActorId::new(sub.id.clone()));
        }
    }

    ledger
        .active_auras
        .values()
        .filter(|aura| aura.active && aura.requires_consent)
        .map(|aura| {
            let allies = base_allies
                .iter()
                .map(|ally_id| PartyAllyConsentRow {
                    ally_id: ally_id.clone(),
                    consent: ledger.aura_consent(ally_id, &aura.source_key),
                })
                .collect();
            AuraConsentMatrixView {
                source_key: aura.source_key.clone(),
                projector: aura.projector.clone(),
                label: aura.label.clone(),
                radius_feet: aura.radius_feet,
                own_rage_override_allowed: aura.own_rage_override_allowed,
                allies,
            }
        })
        .collect()
}

/// Dedicated zero-JS `GET /play-cards?id=<id>` route wrapping [`crate::play_card_forms`].
pub(crate) async fn play_cards_page(
    State(state): State<AppState>,
    Query(q): Query<CharacterRouteQuery>,
) -> axum::response::Response {
    let flash = state.flash.take(q.flash);
    let id = q.id.clone();
    crate::ui::render_blocking(
        crate::ui::Page::Encounter,
        id,
        "Encounter Play Cards",
        move || {
            let mut out = crate::ui::start(
                crate::ui::Page::Encounter,
                &q.id,
                "Encounter Play Cards",
                "Zero-JS WieldTopology grip toggles, Martial Flexibility chain leases, Skald AuraConsent matrix, and encounter mechanisms.",
                &[
                    ("wield-topology", "Weapon grip & delivery"),
                    ("martial-flexibility", "Martial Flexibility"),
                    ("skald-aura-matrix", "Skald AuraConsent matrix"),
                    ("mechanism-desk", "Encounter desk"),
                ],
            );
            if let Some(fl) = &flash {
                crate::ui::notice_flash(&mut out, fl);
            }
            if q.id.is_empty() {
                out.push_str("<p class=\"muted\">Pass <code>?id=&lt;character_id&gt;</code> or open <a href=\"/class-play\">Encounter Desk</a>.</p>");
            } else {
                match character_context::load(&state, &q.id) {
                    Ok((env, engine)) => {
                        let draft = &env.character;
                        let target = PlayCardFormTarget::new(
                            "/play-cards",
                            &q.id,
                            draft.class_play.revision,
                        );

                        let has_twf = draft
                            .abilities
                            .iter()
                            .any(|(_, name)| name.eq_ignore_ascii_case("Two-Weapon Fighting"));
                        let topo_eval = evaluate_wield_topology(
                            WieldTopologyState::new(draft.wield_topology),
                            true,
                            has_twf,
                        );
                        let weapon_rows = build_weapon_mode_rows(draft, &engine);
                        render_wield_topology_panel(
                            &mut out,
                            &target,
                            draft.wield_topology,
                            &topo_eval,
                            &weapon_rows,
                        );

                        let flex_view = build_martial_flex_view(draft);
                        render_martial_flexibility_panel(&mut out, &target, &flex_view);

                        let aura_matrices = build_aura_consent_matrices(draft);
                        render_aura_consent_matrix_panel(&mut out, &target, &aura_matrices);

                        let actor = ActorId::new("self");
                        let known = vec![actor.clone()];
                        let owned = BTreeSet::new();
                        let catalogs = BTreeMap::new();
                        let desk = evaluate_mechanism_desk(&MechanismEvalContext {
                            actor: &actor,
                            mechanisms: &[],
                            ledger: &draft.encounter_ledger,
                            known_actors: &known,
                            owned_features: &owned,
                            flex_catalogs: &catalogs,
                        });
                        render_mechanism_desk(&mut out, &target, &desk);
                        let _ = write!(
                            out,
                            "<p><a class=\"text-link\" href=\"/class-play?id={}\">← Back to encounter desk</a></p>",
                            url(&q.id)
                        );
                    }
                    Err(err) => crate::ui::notice_form_error(&mut out, &err),
                }
            }
            crate::ui::finish(&mut out, "Zero-JS encounter mechanism cards");
            out
        },
    )
    .await
}
