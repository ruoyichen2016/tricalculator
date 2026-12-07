//! Generic zero-JS `FormSpec` HTML renderers for encounter [`MechanismCard`]s,
//! [`ConcurrencySlot`] occupancy, `EvictFromGroup` selectors, [`AuraConsentCard`]s,
//! monotonic [`LeaseId`] overlays, condition suppression badges, and resumable
//! `AwaitRoll` continuation forms.
//!
//! Strictly zero JavaScript and 100% HTML-escaped through [`crate::ui::escape`]
//! and [`crate::form_spec`].

use crate::form_spec::{DetailsSpec, FieldBuilder, FieldSpec, FormSpec, SelectOption, SubmitSpec};
use crate::ui::escape;
use pcgen_builder::wield_eval::{
    EvaluatedUsageMode, MultiModalWeaponEvaluation, OffTurnReactionEvaluation,
    WieldTopologyEvaluation,
};
use pcgen_core::coords::AuraSourceKey;
use pcgen_core::encounter_ledger::ConcurrencyOccupant;
use pcgen_core::mechanisms::{ActorId, AuraConsent};
use pcgen_core::weapon_modes::{AttackDelivery, WeaponUsageMode, WieldTopology};
use pcgen_engine::mechanism_vm::{
    ActiveLeaseSummary, AuraConsentCard, CardParamSchema, ConcurrencyResolutionMode,
    ConcurrencyStatusView, ConditionStatusView, MechanismAvailability, MechanismCard,
    MechanismDeskView, PoolStatusView, RollRequest,
};
use std::fmt::Write;

/// Target endpoint and character envelope context for encounter play card forms.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayCardFormTarget {
    pub action_url: String,
    pub character_id: String,
    pub revision: u64,
}

impl PlayCardFormTarget {
    pub fn new(
        action_url: impl Into<String>,
        character_id: impl Into<String>,
        revision: u64,
    ) -> Self {
        Self {
            action_url: action_url.into(),
            character_id: character_id.into(),
            revision,
        }
    }
}

fn render_availability_badge(out: &mut String, availability: &MechanismAvailability) {
    match availability {
        MechanismAvailability::Ready => {
            out.push_str(r#"<span class="badge status-ready">Ready</span>"#);
        }
        MechanismAvailability::Active => {
            out.push_str(r#"<span class="badge status-active">Active</span>"#);
        }
        MechanismAvailability::Lingering { until_round } => {
            let _ = write!(
                out,
                r#"<span class="badge status-lingering">Lingering (until round {until_round})</span>"#
            );
        }
        MechanismAvailability::Unavailable { .. } => {
            out.push_str(r#"<span class="badge status-unavailable">Unavailable</span>"#);
        }
    }
}

fn render_pool_meter(out: &mut String, pool: &PoolStatusView) {
    let _ = write!(
        out,
        r#"<p class="pool-meter"><strong>{}</strong>: {} / {} remaining (cost {})</p>"#,
        escape(pool.pool_id.as_str()),
        pool.remaining,
        pool.capacity,
        pool.spend_cost,
    );
}

fn render_concurrency_banner(out: &mut String, status: &ConcurrencyStatusView) {
    let _ = write!(
        out,
        r#"<p class="concurrency-status">Group <code>{}</code>: {}/{} occupied (weight {})"#,
        escape(status.group.as_str()),
        status.occupied_weight,
        status.capacity,
        status.slot_weight,
    );
    match &status.resolution {
        ConcurrencyResolutionMode::FitsDirectly => {
            out.push_str(" — fits directly.</p>");
        }
        ConcurrencyResolutionMode::RadioAutoReplace {
            replaced_label,
            on_replace,
            ..
        } => {
            let policy_note = match on_replace {
                pcgen_core::mechanisms::ReplacePolicy::SkipLinger => "skips linger",
                pcgen_core::mechanisms::ReplacePolicy::NormalCease => "normal cease",
            };
            let _ = write!(
                out,
                " — auto-replaces <strong>{}</strong> ({policy_note}).</p>",
                escape(replaced_label),
            );
        }
        ConcurrencyResolutionMode::RequiresExplicitEviction { weight_to_free } => {
            let _ = write!(
                out,
                " — <strong>explicit eviction required</strong> (free weight &gt;= {weight_to_free}).</p>"
            );
        }
    }
}

fn append_param_fields(mut form: FormSpec, param: &CardParamSchema) -> FormSpec {
    match param {
        CardParamSchema::TargetSelect {
            name,
            label,
            candidates,
            required,
        } => {
            let mut html = String::new();
            let _ = write!(
                html,
                r#"<label>{}<select name="{}"{}>"#,
                escape(label),
                escape(name),
                if *required { " required" } else { "" },
            );
            html.push_str(r#"<option value="">Select target...</option>"#);
            for cand in candidates {
                let text = match &cand.note {
                    Some(note) => format!("{} ({note})", cand.label),
                    None => cand.label.clone(),
                };
                let _ = write!(
                    html,
                    r#"<option value="{}"{}>{}</option>"#,
                    escape(&cand.value),
                    if cand.disabled { " disabled" } else { "" },
                    escape(&text),
                );
            }
            html.push_str("</select></label>");
            form = form.raw_html(html);
        }
        CardParamSchema::EvictFromGroup {
            name,
            label,
            group,
            weight_to_free,
            occupants,
        } => {
            let legend = format!(
                "{label} (group {}, free weight >= {weight_to_free})",
                group.as_str()
            );
            form = form.fieldset(legend, |mut grp| {
                for occ in occupants {
                    let item_label = format!("{} (weight {})", occ.label, occ.weight);
                    grp = grp.check_value(item_label, name.clone(), occ.occupant_id.clone(), false);
                }
                grp
            });
        }
        CardParamSchema::AuraConsentSelect {
            name,
            label,
            allow_own_rage_stats,
            current,
            ..
        } => {
            let mut options = vec![
                SelectOption::new(
                    AuraConsent::AcceptExternal.as_str(),
                    AuraConsent::AcceptExternal.label(),
                )
                .selected(*current == AuraConsent::AcceptExternal),
                SelectOption::new(AuraConsent::Decline.as_str(), AuraConsent::Decline.label())
                    .selected(*current == AuraConsent::Decline),
            ];
            if *allow_own_rage_stats {
                options.insert(
                    1,
                    SelectOption::new(
                        AuraConsent::UseOwnRageStats.as_str(),
                        AuraConsent::UseOwnRageStats.label(),
                    )
                    .selected(*current == AuraConsent::UseOwnRageStats),
                );
            }
            form = form.field(FieldSpec::Select {
                label: label.clone(),
                name: name.clone(),
                options,
                required: true,
            });
        }
        CardParamSchema::FlexFeatChain {
            name,
            label,
            max_slots,
            locked_choices,
            options,
        } => {
            if let Some(locked) = locked_choices {
                form = form.paragraph(format!("Daily choice lock active: {}", locked.join(" -> ")));
                for (idx, val) in locked.iter().enumerate() {
                    form = form.hidden(format!("{name}_{idx}"), val);
                }
            } else {
                let slots = (*max_slots).max(1) as usize;
                form = form.fieldset(label.clone(), |mut grp| {
                    for idx in 0..slots {
                        let mut select_opts = vec![SelectOption::new("", "(None)")];
                        for opt in options {
                            let opt_label = if opt.prerequisites.is_empty() {
                                opt.label.clone()
                            } else {
                                format!("{} [prereqs: {}]", opt.label, opt.prerequisites.join(", "))
                            };
                            select_opts.push(SelectOption::new(&opt.id, opt_label));
                        }
                        grp = grp.field(FieldSpec::Select {
                            label: format!("Choice #{}", idx + 1),
                            name: format!("{name}_{idx}"),
                            options: select_opts,
                            required: idx == 0,
                        });
                    }
                    grp
                });
            }
        }
        CardParamSchema::NumberInput {
            name,
            label,
            min,
            max,
            default_value,
        } => {
            let mut html = String::new();
            let _ = write!(
                html,
                r#"<label>{}<input type="number" name="{}" value="{}" min="{}" max="{}"></label>"#,
                escape(label),
                escape(name),
                default_value,
                min,
                max,
            );
            form = form.raw_html(html);
        }
        CardParamSchema::BooleanToggle {
            name,
            label,
            default_checked,
        } => {
            form = form.checked(label.clone(), name.clone(), *default_checked);
        }
        CardParamSchema::EnumSelect {
            name,
            label,
            options,
            required,
        } => {
            let select_opts: Vec<SelectOption> = options
                .iter()
                .map(|o| SelectOption::new(&o.value, &o.label))
                .collect();
            form = form.field(FieldSpec::Select {
                label: label.clone(),
                name: name.clone(),
                options: select_opts,
                required: *required,
            });
        }
    }
    form
}

/// Render a single [`MechanismCard`] as pure, XSS-escaped zero-JS semantic HTML.
pub fn render_mechanism_card(out: &mut String, target: &PlayCardFormTarget, card: &MechanismCard) {
    let _ = write!(
        out,
        r#"<article class="mechanism-card" data-mechanism-id="{}"><header><h3>{}</h3><span class="badge action-cost">{}</span>"#,
        escape(card.mechanism_id.as_str()),
        escape(&card.name),
        escape(card.action_cost.label()),
    );
    render_availability_badge(out, &card.availability);
    out.push_str("</header>");

    if !card.description.is_empty() {
        let _ = write!(out, "<p>{}</p>", escape(&card.description));
    }
    if let Some(pool) = &card.pool_status {
        render_pool_meter(out, pool);
    }
    if let Some(status) = &card.concurrency_status {
        render_concurrency_banner(out, status);
    }
    if !card.active_riders.is_empty() {
        out.push_str(r#"<div class="active-riders"><h4>Active riders</h4><ul>"#);
        for rider in &card.active_riders {
            let _ = write!(
                out,
                "<li><strong>{}</strong> ({}) — {}</li>",
                escape(&rider.label),
                escape(&rider.trigger_summary),
                escape(&rider.payload_summary),
            );
        }
        out.push_str("</ul></div>");
    }
    if let MechanismAvailability::Unavailable { reasons } = &card.availability {
        out.push_str(r#"<ul class="unavailable-reasons">"#);
        for reason in reasons {
            let _ = write!(out, "<li>{}</li>", escape(reason));
        }
        out.push_str("</ul>");
    }

    let mut form = FormSpec::with_submits(
        "invoke_mechanism",
        vec![SubmitSpec::new(format!("Invoke {}", card.name))
            .disabled(!card.availability.is_invocable())],
    )
    .action(&target.action_url)
    .class("mechanism-invoke-form")
    .hidden("mechanism_id", card.mechanism_id.as_str());

    for param in &card.params {
        form = append_param_fields(form, param);
    }

    form.render(out, &target.character_id, target.revision);
    out.push_str("</article>");
}

/// Render a recipient consent form for an active consent-gated aura (e.g. Skald *Inspired Rage*).
pub fn render_aura_consent_card(
    out: &mut String,
    target: &PlayCardFormTarget,
    card: &AuraConsentCard,
) {
    let _ = write!(
        out,
        r#"<article class="aura-consent-card" data-aura-key="{}"><header><h3>{}</h3><span class="badge">From {} ({} ft)</span></header>"#,
        escape(card.source_key.as_str()),
        escape(&card.label),
        escape(card.projector.as_str()),
        card.radius_feet,
    );

    let mut options = vec![
        SelectOption::new(
            AuraConsent::AcceptExternal.as_str(),
            AuraConsent::AcceptExternal.label(),
        )
        .selected(card.current_consent == AuraConsent::AcceptExternal),
        SelectOption::new(AuraConsent::Decline.as_str(), AuraConsent::Decline.label())
            .selected(card.current_consent == AuraConsent::Decline),
    ];
    if card.own_rage_override_allowed {
        options.insert(
            1,
            SelectOption::new(
                AuraConsent::UseOwnRageStats.as_str(),
                AuraConsent::UseOwnRageStats.label(),
            )
            .selected(card.current_consent == AuraConsent::UseOwnRageStats),
        );
    }

    FormSpec::new("set_aura_consent", "Update aura consent")
        .action(&target.action_url)
        .class("aura-consent-form")
        .hidden("aura_source_key", card.source_key.as_str())
        .field(FieldSpec::Select {
            label: "Consent stance".to_string(),
            name: "aura_consent".to_string(),
            options,
            required: true,
        })
        .render(out, &target.character_id, target.revision);

    out.push_str("</article>");
}

/// Render a zero-JS resumable `AwaitRoll` prompt collecting player/caller dice
/// and submitting the opaque continuation token back to `MechanismVM::resume`.
pub fn render_await_roll_form(
    out: &mut String,
    target: &PlayCardFormTarget,
    request: &RollRequest,
    continuation_token: &str,
) {
    let _ = write!(
        out,
        r#"<section class="await-roll-card" role="region" aria-label="Pending dice roll"><h3>Roll required: {}</h3><p>Enter {}d{} result(s) (1–{}).</p>"#,
        escape(&request.label),
        request.dice_count,
        request.sides,
        request.sides,
    );

    let mut form = FormSpec::new("resume_mechanism_roll", "Submit roll")
        .action(&target.action_url)
        .class("await-roll-form")
        .hidden("request_id", &request.request_id)
        .hidden("continuation_token", continuation_token);

    for idx in 0..request.dice_count {
        let mut html = String::new();
        let _ = write!(
            html,
            r#"<label>Die #{} (1–{})<input type="number" name="die_{idx}" min="1" max="{}" placeholder="1..{}" required></label>"#,
            idx + 1,
            request.sides,
            request.sides,
            request.sides,
        );
        form = form.raw_html(html);
    }

    form.render(out, &target.character_id, target.revision);
    out.push_str("</section>");
}

fn render_active_leases_table(out: &mut String, leases: &[ActiveLeaseSummary]) {
    if leases.is_empty() {
        return;
    }
    out.push_str(
        r#"<div class="active-leases"><h3>Active Timed Leases</h3><table><thead><tr><th>Lease</th><th>Kind</th><th>Choices</th><th>Action</th><th>Remaining</th></tr></thead><tbody>"#,
    );
    for lease in leases {
        let _ = write!(
            out,
            "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td><td>{} rd</td></tr>",
            escape(&lease.lease_id.to_string()),
            escape(&lease.overlay_kind),
            escape(&lease.granted_choices.join(" -> ")),
            escape(lease.action_cost.label()),
            lease.remaining_rounds,
        );
    }
    out.push_str("</tbody></table></div>");
}

fn render_conditions_list(out: &mut String, conditions: &[ConditionStatusView]) {
    if conditions.is_empty() {
        return;
    }
    out.push_str(r#"<div class="condition-list"><h3>Conditions</h3><ul>"#);
    for cond in conditions {
        let status = if cond.effective {
            "Effective".to_string()
        } else {
            format!("Suppressed by {}", cond.suppressed_by.join(", "))
        };
        let duration = match cond.remaining_rounds {
            Some(rd) => format!("{rd} rd"),
            None => "indefinite".to_string(),
        };
        let _ = write!(
            out,
            r#"<li class="{}"><strong>{}</strong> (from {}, {}) — {}</li>"#,
            if cond.effective {
                "condition-effective"
            } else {
                "condition-suppressed"
            },
            escape(cond.condition.as_str()),
            escape(&cond.source),
            escape(&duration),
            escape(&status),
        );
    }
    out.push_str("</ul></div>");
}

/// Render a full zero-JS encounter desk for an evaluated [`MechanismDeskView`].
pub fn render_mechanism_desk(
    out: &mut String,
    target: &PlayCardFormTarget,
    desk: &MechanismDeskView,
) {
    let _ = write!(
        out,
        r#"<section id="mechanism-desk" class="mechanism-desk"><h2>Encounter Mechanisms — {} (Round {}, {}s)</h2>"#,
        escape(desk.actor.as_str()),
        desk.round,
        desk.elapsed_seconds,
    );
    render_conditions_list(out, &desk.conditions);
    render_active_leases_table(out, &desk.active_leases);

    if !desk.aura_consents.is_empty() {
        out.push_str(r#"<div class="aura-consents"><h3>External Aura Consents</h3>"#);
        for consent in &desk.aura_consents {
            render_aura_consent_card(out, target, consent);
        }
        out.push_str("</div>");
    }

    if desk.cards.is_empty() {
        out.push_str(r#"<p class="empty-state">No encounter mechanisms registered.</p>"#);
    } else {
        out.push_str(r#"<div class="mechanism-card-grid">"#);
        for card in &desk.cards {
            render_mechanism_card(out, target, card);
        }
        out.push_str("</div>");
    }
    out.push_str("</section>");
}

/// Live evaluated row for one multi-modal weapon displayed in [`render_wield_topology_panel`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeaponModeCardRow {
    pub equipped: bool,
    pub evaluation: MultiModalWeaponEvaluation,
    pub melee_reaction: OffTurnReactionEvaluation,
    pub thrown_reaction: OffTurnReactionEvaluation,
}

/// View model for the Brawler *Martial Flexibility* sequential chain & eviction panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MartialFlexPanelView {
    pub occupied_weight: u32,
    pub capacity: u32,
    pub occupants: Vec<ConcurrencyOccupant>,
    pub active_leases: Vec<ActiveLeaseSummary>,
    pub feat_options: Vec<(String, String)>,
}

/// One ally row in a party [`AuraConsentMatrixView`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartyAllyConsentRow {
    pub ally_id: ActorId,
    pub consent: AuraConsent,
}

/// View model for a projected consent-gated aura (e.g. Skald *Inspired Rage*) party matrix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuraConsentMatrixView {
    pub source_key: AuraSourceKey,
    pub projector: ActorId,
    pub label: String,
    pub radius_feet: u32,
    pub own_rage_override_allowed: bool,
    pub allies: Vec<PartyAllyConsentRow>,
}

fn wield_topology_key(topology: WieldTopology) -> &'static str {
    match topology {
        WieldTopology::OneHanded => "one_handed",
        WieldTopology::TwoHanded => "two_handed",
        WieldTopology::TwoWeaponFighting => "two_weapon_fighting",
        WieldTopology::DoubleWeaponTwf => "double_weapon_twf",
        WieldTopology::BucklerSharedHand { .. } => "buckler_shared_hand",
        WieldTopology::ShieldBashOffHand { .. } => "shield_bash_off_hand",
    }
}

fn wield_topology_label(topology: WieldTopology) -> &'static str {
    match topology {
        WieldTopology::OneHanded => "One-Handed (1H)",
        WieldTopology::TwoHanded => "Two-Handed (2H)",
        WieldTopology::TwoWeaponFighting => "Two-Weapon Fighting (TWF)",
        WieldTopology::DoubleWeaponTwf => "Double Weapon TWF",
        WieldTopology::BucklerSharedHand { .. } => "Buckler Shared Hand",
        WieldTopology::ShieldBashOffHand { .. } => "Shield Bash Off-Hand",
    }
}

fn usage_mode_summary(mode: &EvaluatedUsageMode) -> String {
    match &mode.mode {
        WeaponUsageMode::MeleeOneHanded => "Melee 1H".to_string(),
        WeaponUsageMode::MeleeTwoHanded { .. } => "Melee 2H".to_string(),
        WeaponUsageMode::MeleeDouble { end_a, end_b } => {
            format!("Melee Double ({} / {})", end_a.label, end_b.label)
        }
        WeaponUsageMode::Thrown {
            range_increment, ..
        } => match mode.thrown_economy {
            Some(econ) => format!(
                "Thrown ({range_increment} ft, draw: {}, post: {:?})",
                if econ.can_draw_as_free_action {
                    "Free"
                } else {
                    "Move"
                },
                econ.post_throw_state
            ),
            None => format!("Thrown ({range_increment} ft)"),
        },
        WeaponUsageMode::Projectile {
            range_increment,
            composite_cap,
        } => match composite_cap {
            Some(cap) => format!("Projectile ({range_increment} ft, STR cap +{cap})"),
            None => format!("Projectile ({range_increment} ft)"),
        },
    }
}

fn two_hand_power_cell(eval: &MultiModalWeaponEvaluation, mode: &EvaluatedUsageMode) -> String {
    if mode.two_hand_power_eligible {
        "Eligible (1.5x STR, +50% PA)".to_string()
    } else if eval.is_light && mode.delivery == AttackDelivery::Melee {
        "Ineligible (Light weapon)".to_string()
    } else if matches!(
        mode.mode,
        WeaponUsageMode::MeleeTwoHanded {
            two_hand_power_eligible: false
        }
    ) {
        "Ineligible (Rapier / Light 2H exclusion)".to_string()
    } else {
        "N/A (1H / ranged)".to_string()
    }
}

fn parry_availability_cell(row: &WeaponModeCardRow, delivery: AttackDelivery) -> String {
    let reaction = match delivery {
        AttackDelivery::Thrown => &row.thrown_reaction,
        AttackDelivery::Melee | AttackDelivery::Projectile => &row.melee_reaction,
    };
    if reaction.can_parry_or_react_melee {
        "Melee parry ready (no weapon swap)".to_string()
    } else if reaction.weapon_exposes_melee_one_handed {
        "Thrown out of hand (Melee 1H mode intact; no swap)".to_string()
    } else {
        "No 1H melee parry mode".to_string()
    }
}

/// Render the zero-JS multi-modal `WieldTopology` grip switch form and live
/// Melee vs Thrown delivery / parry / 2H power eligibility table.
pub fn render_wield_topology_panel(
    out: &mut String,
    target: &PlayCardFormTarget,
    active_topology: WieldTopology,
    eval: &WieldTopologyEvaluation,
    weapons: &[WeaponModeCardRow],
) {
    let (buckler_suppress, buckler_unhindering) = match active_topology {
        WieldTopology::BucklerSharedHand {
            suppress_shield_ac_until_next_turn,
            unhindering,
        } => (suppress_shield_ac_until_next_turn, unhindering),
        _ => (true, false),
    };
    let shield_bash_retain = match active_topology {
        WieldTopology::ShieldBashOffHand { retain_shield_ac } => retain_shield_ac,
        _ => false,
    };

    let shield_status = if eval.shield_ac_suppressed {
        "Shield AC suppressed until next turn"
    } else {
        "Shield AC retained"
    };
    let _ = write!(
        out,
        r#"<section id="wield-topology" class="wield-topology-panel"><h2>Multi-Modal Weapon Grip &amp; Delivery (WieldTopology)</h2><p class="topology-summary">Active topology: <strong>{}</strong> · <span class="badge">{}</span> · Buckler attack penalty: <code>{:+}</code> · TWF penalties: <code>{:+}/{:+}</code></p>"#,
        escape(wield_topology_label(active_topology)),
        escape(shield_status),
        eval.buckler_attack_penalty,
        eval.twf_primary_penalty,
        eval.twf_off_hand_penalty,
    );

    let active_key = wield_topology_key(active_topology);
    let topology_opts = [
        ("one_handed", "One-Handed (1H)"),
        ("two_handed", "Two-Handed (2H)"),
        ("two_weapon_fighting", "Two-Weapon Fighting (TWF)"),
        ("double_weapon_twf", "Double Weapon TWF"),
        ("buckler_shared_hand", "Buckler Shared Hand"),
        ("shield_bash_off_hand", "Shield Bash Off-Hand"),
    ]
    .into_iter()
    .map(|(v, l)| SelectOption::new(v, l).selected(v == active_key))
    .collect::<Vec<_>>();

    FormSpec::new("set_wield_topology", "Apply grip / wield topology")
        .action(&target.action_url)
        .class("wield-topology-form")
        .note("1H <-> 2H grip switch is a free action on your own turn only. Weapon specs are evaluated across all legal modes without mutation.")
        .div("grid", |g| {
            g.select("Active WieldTopology", "wield_topology", topology_opts)
                .checked(
                    "On wielder's own turn (required for 1H <-> 2H free-action switch)",
                    "is_own_turn",
                    true,
                )
                .checked(
                    "Buckler arm attacked (suppress shield AC until next turn)",
                    "suppress_shield_ac_until_next_turn",
                    buckler_suppress,
                )
                .checked(
                    "Unhindering Shield (retain buckler AC & negate -1 penalty)",
                    "unhindering",
                    buckler_unhindering,
                )
                .checked(
                    "Improved Shield Bash (retain shield AC on off-hand bash)",
                    "retain_shield_ac",
                    shield_bash_retain,
                )
        })
        .render(out, &target.character_id, target.revision);

    if !weapons.is_empty() {
        out.push_str(
            r#"<div class="table-scroll"><table class="weapon-modes-table"><thead><tr><th>Weapon</th><th>Mode &amp; Delivery</th><th>Attack Stat</th><th>Damage Stat &amp; Mult</th><th>2H Power Eligibility</th><th>Off-Turn Melee Parry</th></tr></thead><tbody>"#,
        );
        for row in weapons {
            let source_tag = if row.equipped {
                "Equipped"
            } else {
                "Reference"
            };
            for mode in &row.evaluation.modes {
                let _ = write!(
                    out,
                    "<tr><td><strong>{}</strong> <span class=\"badge\">{}</span></td><td>{}</td><td>{} ({:+})</td><td>{} x{} ({:+})</td><td>{}</td><td>{}</td></tr>",
                    escape(&row.evaluation.weapon_name),
                    source_tag,
                    escape(&usage_mode_summary(mode)),
                    escape(&mode.attack_ability),
                    mode.attack_ability_mod,
                    escape(&mode.damage_ability),
                    escape(&mode.damage_ability_multiplier.to_string()),
                    mode.damage_ability_bonus,
                    escape(&two_hand_power_cell(&row.evaluation, mode)),
                    escape(&parry_availability_cell(row, mode.delivery)),
                );
            }
        }
        out.push_str("</tbody></table></div>");
    }
    out.push_str("</section>");
}

/// Render the zero-JS Brawler *Martial Flexibility* sequential chain picker,
/// live `LeaseId` occupancy meter, and explicit eviction selector.
pub fn render_martial_flexibility_panel(
    out: &mut String,
    target: &PlayCardFormTarget,
    view: &MartialFlexPanelView,
) {
    let status_note = if view.occupied_weight >= view.capacity {
        "Capacity full — explicit eviction required when used + k > cap."
    } else if view.occupied_weight > 0 {
        "Active leases present — select eviction targets if used + k > cap."
    } else {
        "Slots open — select 1 to 3 sequential feats."
    };
    let _ = write!(
        out,
        r#"<section id="martial-flexibility" class="martial-flex-panel"><h2>Brawler Martial Flexibility Chain Picker</h2><p class="concurrency-status">Group <code>martial_flexibility</code>: <strong>{}/{}</strong> slots occupied — {}</p>"#,
        view.occupied_weight,
        view.capacity,
        escape(status_note),
    );

    if !view.active_leases.is_empty() {
        out.push_str(
            r#"<div class="active-leases"><h3>Active Martial Flexibility Leases</h3><table><thead><tr><th>Lease</th><th>Sequential Chain</th><th>Action</th><th>Remaining</th><th>Control</th></tr></thead><tbody>"#,
        );
        for lease in &view.active_leases {
            let _ = write!(
                out,
                "<tr><td><code>{}</code></td><td>{}</td><td>{}</td><td>{} rd</td><td>",
                escape(&lease.lease_id.to_string()),
                escape(&lease.granted_choices.join(" -> ")),
                escape(lease.action_cost.label()),
                lease.remaining_rounds,
            );
            FormSpec::new("revoke_lease", "Revoke")
                .action(&target.action_url)
                .class("inline-revoke-form")
                .hidden("lease_id", lease.lease_id.as_u64().to_string())
                .render(out, &target.character_id, target.revision);
            out.push_str("</td></tr>");
        }
        out.push_str("</tbody></table></div>");
    }

    let mut form = FormSpec::new("acquire_martial_flex", "Activate Martial Flexibility chain")
        .action(&target.action_url)
        .class("martial-flex-form")
        .note("Ordered sequential chain [choice_0 -> choice_1 -> choice_2]: earlier choices qualify later prerequisites in the same lease.")
        .fieldset("Sequential Combat Feat Chain", |mut grp| {
            for idx in 0..3usize {
                let mut opts = vec![SelectOption::new("", "(None)")];
                for (val, label) in &view.feat_options {
                    opts.push(SelectOption::new(val, label));
                }
                grp = grp.field(FieldSpec::Select {
                    label: format!("Choice #{} (choice_{idx})", idx + 1),
                    name: format!("flex_choice_{idx}"),
                    options: opts,
                    required: idx == 0,
                });
            }
            grp
        })
        .div("grid", |g| {
            g.select(
                "Action economy",
                "flex_action_cost",
                [
                    SelectOption::new("move", "Move action (1 feat)").selected(true),
                    SelectOption::new("swift", "Swift action (1–2 feats)"),
                    SelectOption::new("free", "Free action (Brawler 20)"),
                    SelectOption::new("immediate", "Immediate action"),
                ],
            )
            .number("Duration (rounds)", "flex_duration_rounds", "10")
        });

    if !view.occupants.is_empty() {
        form = form.fieldset(
            format!(
                "Explicit Eviction Selector (occupied {}/{} — check leases to free slots)",
                view.occupied_weight, view.capacity
            ),
            |mut grp| {
                for (idx, occ) in view.occupants.iter().enumerate() {
                    let label = format!(
                        "{} — {} (weight {})",
                        occ.occupant_id, occ.label, occ.weight
                    );
                    grp = grp.check_value(
                        label,
                        format!("evict_{idx}"),
                        occ.occupant_id.clone(),
                        false,
                    );
                }
                grp
            },
        );
    }
    form.render(out, &target.character_id, target.revision);

    let cap_opts = [1u32, 2, 3, 4]
        .into_iter()
        .map(|c| {
            SelectOption::new(c.to_string(), format!("{c} concurrent feat(s)"))
                .selected(c == view.capacity)
        })
        .collect::<Vec<_>>();
    let cap_form = FormSpec::new("set_flex_cap", "Update concurrency cap")
        .action(&target.action_url)
        .select("Martial Flexibility slot cap", "flex_cap", cap_opts);
    DetailsSpec::new("Configure Martial Flexibility capacity (Brawler level scaling)").render_form(
        out,
        &target.character_id,
        target.revision,
        &cap_form,
    );

    out.push_str("</section>");
}

/// Render the zero-JS Skald *Inspired Rage* party `AuraConsent` matrix with
/// per-ally `AcceptExternal` / `UseOwnRageStats` / `Decline` toggles.
pub fn render_aura_consent_matrix_panel(
    out: &mut String,
    target: &PlayCardFormTarget,
    matrices: &[AuraConsentMatrixView],
) {
    out.push_str(
        r#"<section id="skald-aura-matrix" class="aura-matrix-panel"><h2>Skald Inspired Rage — Party AuraConsent Matrix</h2>"#,
    );

    if matrices.is_empty() {
        out.push_str(
            r#"<p class="empty-state">No active consent-gated party aura. Project Skald Inspired Rage below to configure per-ally consent stances.</p>"#,
        );
        FormSpec::new("activate_inspired_rage", "Project Skald Inspired Rage Aura")
            .action(&target.action_url)
            .class("activate-aura-form")
            .div("grid", |g| {
                g.text("Projector actor ID", "projector_name", "skald")
                    .number("Radius (ft)", "radius_feet", "30")
                    .checked(
                        "Allow allies with own Rage class feature to UseOwnRageStats",
                        "own_rage_override_allowed",
                        true,
                    )
            })
            .render(out, &target.character_id, target.revision);
        out.push_str("</section>");
        return;
    }

    for matrix in matrices {
        let override_badge = if matrix.own_rage_override_allowed {
            "UseOwnRageStats allowed"
        } else {
            "UseOwnRageStats disallowed"
        };
        let _ = write!(
            out,
            r#"<article class="aura-matrix-card" data-aura-key="{}"><header><h3>{}</h3><span class="badge">From {} ({} ft)</span> <span class="badge">{}</span></header>"#,
            escape(matrix.source_key.as_str()),
            escape(&matrix.label),
            escape(matrix.projector.as_str()),
            matrix.radius_feet,
            override_badge,
        );

        let mut form = FormSpec::new("set_aura_consent_matrix", "Save Party Aura Consents")
            .action(&target.action_url)
            .class("aura-consent-matrix-form")
            .hidden("aura_source_key", matrix.source_key.as_str())
            .hidden("ally_count", matrix.allies.len().to_string());

        for (idx, row) in matrix.allies.iter().enumerate() {
            form = form.hidden(format!("ally_id_{idx}"), row.ally_id.as_str());
            let mut opts = vec![
                SelectOption::new(
                    AuraConsent::AcceptExternal.as_str(),
                    AuraConsent::AcceptExternal.label(),
                )
                .selected(row.consent == AuraConsent::AcceptExternal),
                SelectOption::new(AuraConsent::Decline.as_str(), AuraConsent::Decline.label())
                    .selected(row.consent == AuraConsent::Decline),
            ];
            if matrix.own_rage_override_allowed {
                opts.insert(
                    1,
                    SelectOption::new(
                        AuraConsent::UseOwnRageStats.as_str(),
                        AuraConsent::UseOwnRageStats.label(),
                    )
                    .selected(row.consent == AuraConsent::UseOwnRageStats),
                );
            }
            form = form.field(FieldSpec::Select {
                label: format!("Ally {} (current: {})", row.ally_id, row.consent.label()),
                name: format!("ally_consent_{idx}"),
                options: opts,
                required: true,
            });
        }

        let mut new_ally_opts = vec![
            SelectOption::new(
                AuraConsent::AcceptExternal.as_str(),
                AuraConsent::AcceptExternal.label(),
            ),
            SelectOption::new(AuraConsent::Decline.as_str(), AuraConsent::Decline.label())
                .selected(true),
        ];
        if matrix.own_rage_override_allowed {
            new_ally_opts.insert(
                1,
                SelectOption::new(
                    AuraConsent::UseOwnRageStats.as_str(),
                    AuraConsent::UseOwnRageStats.label(),
                ),
            );
        }
        form = form.fieldset("Add Party Ally", |fs| {
            fs.text("New ally ID (optional)", "new_ally_id", "").select(
                "New ally consent",
                "new_ally_consent",
                new_ally_opts,
            )
        });

        form.render(out, &target.character_id, target.revision);
        out.push_str("</article>");
    }
    out.push_str("</section>");
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::coords::AuraSourceKey;
    use pcgen_core::encounter_ledger::{ActiveAuraState, EncounterLedger, StartClockRequest};
    use pcgen_core::mechanisms::{
        ActionEconomyCost, ActorId, ClockSpec, ConcurrencyGroupId, ConcurrencySlot, ConditionId,
        MechanismAtom, MechanismId, MechanismSpec, ReplacePolicy,
    };
    use pcgen_engine::mechanism_vm::{evaluate_mechanism_desk, MechanismEvalContext, RollPurpose};
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn renders_evict_from_group_aura_consent_suppressed_condition_and_await_roll_zero_js() {
        let actor = ActorId::new("inquisitor");
        let group = ConcurrencyGroupId::new("judgment");
        let mut ledger = EncounterLedger::new();
        ledger.set_concurrency_cap(actor.clone(), group.clone(), 2);
        for j in ["justice", "destruction"] {
            assert!(ledger
                .start_clock(StartClockRequest {
                    actor: actor.clone(),
                    clock_id: j.to_string(),
                    mechanism_id: MechanismId::new(format!("judgment_{j}")),
                    display_name: format!("Judgment: {j}"),
                    concurrency: Some(ConcurrencySlot::new(
                        group.clone(),
                        1,
                        ReplacePolicy::NormalCease,
                    )),
                    max_duration_rounds: None,
                    linger_rounds: 0,
                    on_cease_conditions: Vec::new(),
                    evict_ids: Vec::new(),
                })
                .is_ok());
        }
        ledger.set_active_aura(ActiveAuraState {
            source_key: AuraSourceKey::new("skald:inspired_rage"),
            projector: ActorId::new("skald"),
            mechanism_id: MechanismId::new("inspired_rage"),
            label: "Inspired Rage".to_string(),
            radius_feet: 30,
            requires_consent: true,
            own_rage_override_allowed: true,
            active: true,
        });
        assert!(ledger
            .apply_condition(
                actor.clone(),
                "fear_1".to_string(),
                ConditionId::new("shaken"),
                "Intimidate".to_string(),
                Some(3),
            )
            .is_ok());
        assert!(ledger
            .add_suppression_mask(
                actor.clone(),
                "remove_fear".to_string(),
                BTreeSet::from([ConditionId::new("shaken")]),
                "Remove Fear".to_string(),
                Some(10),
            )
            .is_ok());

        let mut protection = MechanismSpec::new(
            "judgment_protection",
            "Judgment: Protection",
            ActionEconomyCost::Swift,
        );
        protection.atoms.push(MechanismAtom::Clock(ClockSpec {
            clock_id: "protection".to_string(),
            display_name: "Judgment: Protection".to_string(),
            max_duration_rounds: None,
            upkeep_pool: None,
            upkeep_cost_per_round: 0,
            linger_rounds: 0,
            concurrency: Some(ConcurrencySlot::new(group, 1, ReplacePolicy::NormalCease)),
            on_cease_conditions: Vec::new(),
        }));

        let mechanisms = vec![protection];
        let known = vec![actor.clone()];
        let owned = BTreeSet::new();
        let catalogs = BTreeMap::new();
        let desk = evaluate_mechanism_desk(&MechanismEvalContext {
            actor: &actor,
            mechanisms: &mechanisms,
            ledger: &ledger,
            known_actors: &known,
            owned_features: &owned,
            flex_catalogs: &catalogs,
        });

        let target = PlayCardFormTarget::new("/class-play", "inq_1", 7);
        let mut html = String::new();
        render_mechanism_desk(&mut html, &target, &desk);

        assert!(html.contains("Judgment: Protection"));
        assert!(html.contains("explicit eviction required"));
        assert!(html.contains(r#"value="clock:justice""#));
        assert!(html.contains("Inspired Rage"));
        assert!(html.contains(r#"value="use_own_rage_stats""#));
        assert!(html.contains("Suppressed by Remove Fear"));

        // Also render an AwaitRoll continuation form.
        let roll_req = RollRequest {
            request_id: "primary_d20_pool".to_string(),
            label: "Fortune Attack".to_string(),
            dice_count: 2,
            sides: 20,
            purpose: RollPurpose::PreRollD20Pool {
                label: "Fortune Attack".to_string(),
            },
        };
        render_await_roll_form(&mut html, &target, &roll_req, "opaque-token-123");
        assert!(html.contains("Enter 2d20 result(s)"));
        assert!(html.contains(r#"name="die_0""#));
        assert!(html.contains(r#"name="die_1""#));
        assert!(html.contains(r#"max="20""#));

        // Zero-JS guarantee.
        assert!(!html.contains("<script"));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("onclick="));
        assert!(!html.contains("onchange="));
    }

    #[test]
    fn escapes_xss_in_play_cards_and_await_roll_forms() {
        let xss = r#""><script>alert('xss')</script><svg onload=alert(1)>"#;
        let target = PlayCardFormTarget::new(xss, xss, 1);
        let roll_req = RollRequest {
            request_id: xss.to_string(),
            label: xss.to_string(),
            dice_count: 1,
            sides: 20,
            purpose: RollPurpose::PreRollD20Pool {
                label: xss.to_string(),
            },
        };
        let mut html = String::new();
        render_await_roll_form(&mut html, &target, &roll_req, xss);

        assert!(!html.contains("<script>"));
        assert!(!html.contains("<svg "));
        assert!(html.contains("&lt;script&gt;alert(&#39;xss&#39;)&lt;/script&gt;"));
    }

    #[test]
    fn renders_wield_topology_martial_flex_and_aura_matrix_panels_zero_js() {
        let target = PlayCardFormTarget::new("/play-cards", "brawler_skald", 5);
        let mut html = String::new();

        let topo = WieldTopology::BucklerSharedHand {
            suppress_shield_ac_until_next_turn: true,
            unhindering: false,
        };
        let eval = pcgen_builder::wield_eval::evaluate_wield_topology(
            pcgen_builder::wield_eval::WieldTopologyState::new(topo),
            true,
            true,
        );
        render_wield_topology_panel(&mut html, &target, topo, &eval, &[]);
        assert!(html.contains("Buckler Shared Hand"));
        assert!(html.contains("Shield AC suppressed until next turn"));
        assert!(html.contains(r#"value="set_wield_topology""#));

        let flex_view = MartialFlexPanelView {
            occupied_weight: 2,
            capacity: 2,
            occupants: vec![ConcurrencyOccupant {
                occupant_id: "lease:1".to_string(),
                label: "Martial Flexibility [Power Attack -> Cleave]".to_string(),
                weight: 2,
                mechanism_id: MechanismId::new("martial_flexibility"),
            }],
            active_leases: Vec::new(),
            feat_options: vec![
                ("Power Attack".to_string(), "Power Attack".to_string()),
                (
                    "Cleave".to_string(),
                    "Cleave [prereq: Power Attack]".to_string(),
                ),
            ],
        };
        render_martial_flexibility_panel(&mut html, &target, &flex_view);
        assert!(html.contains("2/2"));
        assert!(html.contains(r#"value="lease:1""#));
        assert!(html.contains(r#"name="flex_choice_0""#));
        assert!(html.contains(r#"name="flex_choice_2""#));

        let matrix = AuraConsentMatrixView {
            source_key: AuraSourceKey::new("skald:inspired_rage"),
            projector: ActorId::new("skald"),
            label: "Inspired Rage".to_string(),
            radius_feet: 30,
            own_rage_override_allowed: true,
            allies: vec![
                PartyAllyConsentRow {
                    ally_id: ActorId::new("self"),
                    consent: AuraConsent::AcceptExternal,
                },
                PartyAllyConsentRow {
                    ally_id: ActorId::new("ally:amiri"),
                    consent: AuraConsent::UseOwnRageStats,
                },
            ],
        };
        render_aura_consent_matrix_panel(&mut html, &target, &[matrix]);
        assert!(html.contains(r#"value="set_aura_consent_matrix""#));
        assert!(html.contains("ally:amiri"));
        assert!(html.contains(r#"value="use_own_rage_stats" selected"#));
        assert!(!html.contains("<script"));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("onclick="));
        assert!(!html.contains("onchange="));
    }
}
