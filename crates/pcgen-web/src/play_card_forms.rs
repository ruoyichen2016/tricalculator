//! Generic zero-JS `FormSpec` HTML renderers for encounter [`MechanismCard`]s,
//! [`ConcurrencySlot`] occupancy, `EvictFromGroup` selectors, [`AuraConsentCard`]s,
//! monotonic [`LeaseId`] overlays, condition suppression badges, and resumable
//! `AwaitRoll` continuation forms.
//!
//! Strictly zero JavaScript and 100% HTML-escaped through [`crate::ui::escape`]
//! and [`crate::form_spec`].

use crate::form_spec::{FieldBuilder, FieldSpec, FormSpec, SelectOption, SubmitSpec};
use crate::ui::escape;
use pcgen_core::mechanisms::AuraConsent;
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
}
