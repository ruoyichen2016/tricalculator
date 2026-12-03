//! Forms for physical trail checks and the character's trail presence.
use super::forms::{begin, checked, input, number, value};
use super::ui::escape;
use pcgen_core::tracking::*;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

fn spelleater_consumption_controls(out: &mut String, d: &CharacterDraft, spell_like: bool) {
    if !d
        .spellthief_substitutions
        .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater)
    {
        return;
    }
    out.push_str("<label>Stolen energy<select name=consume_mode><option value=store>Store for later use</option><option value=healing>Consume immediately for healing (swift action)</option>");
    if !spell_like && d.level_in_class("Spellthief") >= 12 {
        out.push_str("<option value=neutralize_poison>Consume a level 5+ spell for Neutralize Poison</option><option value=remove_disease>Consume a level 5+ spell for Remove Disease</option><option value=restoration>Consume a level 5+ spell for Restoration</option>");
    }
    out.push_str("</select></label><p>Immediate consumption requires an available swift action on your own turn. Leave storage discards blank when consuming.</p>");
    if !spell_like && d.level_in_class("Spellthief") >= 12 {
        input(
            out,
            "Restoration: drained ability to restore, if any (STR, DEX, CON, INT, WIS or CHA)",
            "consume_drained_ability",
            "",
            "text",
        );
        checked(
            out,
            "Restoration: unsupported components have been resolved",
            "consume_other_components_resolved",
            false,
        );
    }
}

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    if d.level_in_class("Cleric") > 0 {
        if d.domains
            .iter()
            .any(|domain| domain.eq_ignore_ascii_case("War"))
            || d.class_play.cleric_war_weapon.is_some()
            || !d.class_play.cleric_war_history.is_empty()
        {
            out.push_str("<details><summary>Cleric War-domain favored weapon</summary>");
            if let Some(record) = &d.class_play.cleric_war_weapon {
                out.push_str(&format!("<p>Recorded deity {}, weapon {}. Source: {}. Requires current faith, War domain and the same deity.</p>",super::ui::escape(&record.deity),super::ui::escape(&record.weapon),super::ui::escape(&record.source)));
            } else {
                begin(out, id, d.class_play.revision, "cleric_war_weapon");
                input(
                    out,
                    "Actual Cleric War-domain acquisition source",
                    "source",
                    "",
                    "text",
                );
                checked(
                    out,
                    "Actual War-domain acquisition and deity established",
                    "actual_war_domain",
                    false,
                );
                out.push_str("<button>Bind catalog deity's favored-weapon grants</button></form>");
            }
            if d.class_play.cleric_war_weapon.is_some() {
                begin(out, id, d.class_play.revision, "cleric_war_retire");
                out.push_str("<label>Actual source-ending cause<select name=retirement_reason><option value=deity_change>Deity changed</option><option value=domain_loss>War domain lost</option><option value=source_ended>Other actual source ended</option></select></label>");
                input(
                    out,
                    "Actual ending of the inactive source",
                    "source",
                    "",
                    "text",
                );
                checked(
                    out,
                    "Source actually ended; this is not temporary suppression",
                    "actual_retirement",
                    false,
                );
                out.push_str("<button>Archive inactive source without granting another weapon</button></form>");
            }
            for event in &d.class_play.cleric_war_history {
                out.push_str(&format!(
                    "<p>Retired {} ({}) at {}: {}. Source: {}</p>",
                    super::ui::escape(&event.grant.weapon),
                    super::ui::escape(&event.grant.deity),
                    event.seconds,
                    super::ui::escape(&event.reason),
                    super::ui::escape(&event.source)
                ));
            }
            out.push_str("</details>");
        }
        out.push_str("<details><summary>Cleric faith loss and atonement — PHB/SRD</summary><p>Source-resolved events only; automatic code judgment and all domain-power consumers remain incomplete.</p>");
        begin(out, id, d.class_play.revision, "cleric_faith_event");
        input(
            out,
            "Actual gross violation or completed atonement source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Completed atonement restores faith (otherwise record loss)",
            "faith_restored",
            false,
        );
        checked(
            out,
            "Actual external event fully resolved",
            "actual_faith_event",
            false,
        );
        out.push_str("<button>Record faith transition without resource recovery</button></form>");
        for event in &d.class_play.cleric_faith_events {
            out.push_str(&format!(
                "<p>At {}: restored {}. Source: {}</p>",
                event.seconds,
                event.restored,
                super::ui::escape(&event.source)
            ));
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Spontaneous Domain Casting — PHB II p.37</summary><p>Ordinary-preparation conversion is available in the Cleric casting form. One additional domain copy can be prepared through the spellcasting page; cure/inflict alternatives require original polarity. Additional payment/delivery combinations remain unfinished.</p>");
        if let Some(choice) = &d.class_play.spontaneous_domain_casting {
            out.push_str(&format!(
                "<p>Permanent selected domain: {}. Source: {}</p>",
                super::ui::escape(&choice.domain),
                super::ui::escape(&choice.source)
            ));
            out.push_str(&format!("<p>Current selected-domain access: {}. Original conversion polarity: {}. Polarity source: {}</p>",d.domains.iter().any(|domain|domain.eq_ignore_ascii_case(&choice.domain)),match choice.original_cure {Some(true)=>"cure",Some(false)=>"inflict",None=>"not recorded"},super::ui::escape(choice.polarity_source.as_deref().unwrap_or("not recorded"))));
        } else {
            begin(out, id, d.class_play.revision, "spontaneous_domain_select");
            input(
                out,
                "One actually selected Cleric domain",
                "domain",
                "",
                "text",
            );
            input(
                out,
                "Actual Cleric-1 replacement source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Historical selection actually occurred at Cleric 1",
                "historical",
                false,
            );
            out.push_str("<button>Record permanent replacement choice</button></form>");
        }
        if d.class_play.spontaneous_domain_casting.is_some() {
            begin(out, id, d.class_play.revision, "spontaneous_domain_replace");
            input(
                out,
                "Currently selected replacement domain",
                "domain",
                "",
                "text",
            );
            out.push_str("<label>Actual access-loss cause<select name=loss_reason><option value=alignment_change>Alignment change</option><option value=deity_change>Deity change</option><option value=dramatic_event>Other dramatic event</option></select></label>");
            input(
                out,
                "Actual permanent-domain access-loss and replacement source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Original domain access actually lost through this event",
                "actual_domain_loss",
                false,
            );
            out.push_str("<button>Record exception after domain-access loss</button></form>");
        }
        for event in &d.class_play.spontaneous_domain_changes {
            out.push_str(&format!(
                "<p>Domain change at {}: {} to {}, cause {}. Source: {}</p>",
                event.seconds,
                super::ui::escape(&event.previous.domain),
                super::ui::escape(&event.replacement),
                super::ui::escape(&event.reason),
                super::ui::escape(&event.source)
            ));
        }
        begin(out, id, d.class_play.revision, "cleric_conversion_polarity");
        out.push_str("<label>Original Cleric conversion polarity<select name=conversion_polarity><option value=cure>Cure</option><option value=inflict>Inflict</option></select></label>");
        input(
            out,
            "Actual original polarity and deity-choice source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Actual original conversion polarity established",
            "actual_polarity",
            false,
        );
        out.push_str("<button>Record original polarity once</button></form>");
        begin(out, id, d.class_play.revision, "cleric_preparation_kinds");
        input(
            out,
            "Currently prepared Cleric spell",
            "prepared_spell",
            "",
            "text",
        );
        input(
            out,
            "Actual ordinary-slot copies",
            "ordinary_copies",
            "1",
            "number",
        );
        input(
            out,
            "Actual domain-slot copies",
            "domain_copies",
            "0",
            "number",
        );
        input(out, "Current preparation-slot source", "source", "", "text");
        checked(
            out,
            "Actual current preparation provenance established before spending",
            "actual_preparation",
            false,
        );
        out.push_str("<button>Record preparation origins without granting copies</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "cleric_preparation_spending",
        );
        input(
            out,
            "Previously spent prepared Cleric spell",
            "prepared_spell",
            "",
            "text",
        );
        input(
            out,
            "Cumulative classified ordinary copies spent",
            "ordinary_spent",
            "0",
            "number",
        );
        input(
            out,
            "Cumulative classified domain copies spent",
            "domain_spent",
            "0",
            "number",
        );
        input(
            out,
            "Actual expenditure-origin source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Existing expenditure origins actually established",
            "actual_spending",
            false,
        );
        out.push_str("<button>Classify existing expenditure without refund</button></form>");
        for record in d.class_play.cleric_preparation_kinds.values() {
            out.push_str(&format!(
                "<p>{}: {} ordinary, {} domain, {} total. Source: {}</p>",
                super::ui::escape(&record.spell),
                record.ordinary,
                record.domain,
                record.copies,
                super::ui::escape(&record.source)
            ));
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Bard") > 0 {
        out.push_str("<details><summary>Bardic Knack — PHB II p.35</summary><p>Replaces Bardic Knowledge at Bard 1. Shared rolled skill checks can use rounded-up half Bard level instead of actual ranks. Training still requires actual ranks; take 10 uses actual ranks.</p>");
        if let Some(source) = &d.class_play.bardic_knack_source {
            out.push_str(&format!(
                "<p>Selected. Acquisition source: {}</p>",
                super::ui::escape(source)
            ));
        } else {
            begin(out, id, d.class_play.revision, "bardic_knack_select");
            input(
                out,
                "Actual Bard-1 replacement source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Historical selection actually occurred at Bard 1",
                "historical",
                false,
            );
            out.push_str("<button>Select Bardic Knack</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Hexblade") >= 4 || d.class_play.dark_companion.is_some() {
        out.push_str("<details><summary>Dark Companion — PHB II p.47</summary><p>Replaces the Hexblade familiar at level 4. Creation requires 24 hours and 100 gp magical materials. Additional movement budgets, elevation and automatic return-square selection remain unfinished. Magical interactions require their actual externally resolved outcome.</p>");
        if d.class_play.dark_companion.is_none() {
            begin(out, id, d.class_play.revision, "dark_companion_select");
            input(
                out,
                "Actual level-4 replacement source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Historical selection actually occurred at Hexblade 4",
                "historical",
                false,
            );
            out.push_str("<button>Select familiar replacement</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "dark_companion_move");
            input(out, "Actual destination x", "companion_x", "0", "number");
            input(out, "Actual destination y", "companion_y", "0", "number");
            input(
                out,
                "Current owner movement mode (walk, fly, swim, climb, etc.)",
                "movement_mode",
                "walk",
                "text",
            );
            input(
                out,
                "Actual path length in feet",
                "path_feet",
                "5",
                "number",
            );
            input(
                out,
                "Actual route, terrain and line-of-effect source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Route resolved with continuous line of effect; no unresolved elevation",
                "actual_route",
                false,
            );
            out.push_str("<p>One ordinary speed allowance during the owner's turn; additional moves and mixed-mode budgets remain unsupported. No owner move action is spent.</p><button>Move Dark Companion</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_recall");
            input(
                out,
                "Actual adjacent recall square x",
                "companion_x",
                "0",
                "number",
            );
            input(
                out,
                "Actual adjacent recall square y",
                "companion_y",
                "0",
                "number",
            );
            input(
                out,
                "Recall trigger and adjacent square source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Actual line of effect lost (immediate recall)",
                "line_of_effect_lost",
                false,
            );
            out.push_str("<p>Otherwise requires the recorded native start-turn distance trigger; moving beyond 120 feet during a turn is insufficient.</p><button>Resolve mandatory recall</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_magic");
            out.push_str("<label>Actual magical outcome<select name=magic_kind><option value=suppress>Suppress</option><option value=resume>End recorded suppression</option><option value=dispel>Dispel; return due in 24 hours</option></select></label>");
            input(
                out,
                "Stable magical cause ID (legacy for an older single cause)",
                "suppression_cause",
                "legacy",
                "text",
            );
            input(
                out,
                "Actual resolved outcome and cause source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Actual magical interaction resolved externally",
                "actual_magic",
                false,
            );
            out.push_str("<button>Record magical outcome</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_reform");
            input(
                out,
                "Actual adjacent return square x",
                "companion_x",
                "0",
                "number",
            );
            input(
                out,
                "Actual adjacent return square y",
                "companion_y",
                "0",
                "number",
            );
            input(out, "Return-square source", "source", "", "text");
            checked(
                out,
                "Actual mandatory return square established",
                "actual_return",
                false,
            );
            out.push_str("<button>Resolve mandatory return when timer is due</button></form>");
            if let Some(companion) = &d.class_play.dark_companion {
                for (cause, source) in &companion.suppression_causes {
                    out.push_str(&format!(
                        "<p>Active suppression {}: {}</p>",
                        super::ui::escape(cause),
                        super::ui::escape(source)
                    ));
                }
                if companion.suppression_causes.is_empty() {
                    if let Some(source) = &companion.suppressed {
                        out.push_str(&format!(
                            "<p>Legacy suppression: {}</p>",
                            super::ui::escape(source)
                        ));
                    }
                }
                for (index, ritual) in companion
                    .prior_rituals
                    .iter()
                    .chain(companion.ritual.iter())
                    .enumerate()
                {
                    out.push_str(&format!("<p>Creation {}: started {}, ready {}, completed {}, interrupted {}. Material source: {}</p>",index+1,ritual.started,ritual.ready,ritual.completed,super::ui::escape(ritual.interrupted.as_deref().unwrap_or("none")),super::ui::escape(&ritual.payment_source)));
                }
            }
            begin(out, id, d.class_play.revision, "dark_companion_interrupt");
            input(out, "Actual interruption source", "source", "", "text");
            checked(
                out,
                "Creation actually interrupted",
                "actual_interruption",
                false,
            );
            out.push_str("<button>Record creation interruption</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_begin");
            input(
                out,
                "Actual material expenditure and creation source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "100 gp magical materials actually paid externally",
                "materials_paid",
                false,
            );
            out.push_str("<button>Begin 24-hour creation</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_complete");
            input(out, "Adjacent square x", "companion_x", "0", "number");
            input(out, "Adjacent square y", "companion_y", "0", "number");
            input(out, "Actual completion source", "source", "", "text");
            checked(
                out,
                "Original creation completed uninterrupted",
                "uninterrupted",
                false,
            );
            out.push_str("<button>Complete creation after elapsed time</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Duskblade") >= 1 || !d.class_play.ghost_sounds.is_empty() {
        out.push_str("<details><summary>Arcane Attunement: Ghost Sound</summary>");
        begin(out, id, d.class_play.revision, "duskblade_ghost_sound");
        input(out, "Actual sound origin x", "sound_x", "0", "number");
        input(out, "Actual sound origin y", "sound_y", "0", "number");
        input(
            out,
            "Fixed basic sound character",
            "sound_character",
            "",
            "text",
        );
        input(
            out,
            "Volume equivalent in normal humans",
            "human_volume",
            "4",
            "number",
        );
        input(
            out,
            "Actual creation-path and activation source",
            "source",
            "",
            "text",
        );
        input(
            out,
            "Defensive Concentration d20, optional",
            "defensive_die",
            "",
            "number",
        );
        checked(out, "SLA suppressed", "sla_suppressed", false);
        checked(
            out,
            "Actual context established; no unresolved injuries/environment checks",
            "actual_context",
            false,
        );
        out.push_str("<button>Create sound and spend one shared use</button></form>");
        for (casting, sound) in &d.class_play.ghost_sounds {
            out.push_str(&format!(
                "<p>{}: {}, volume {}, expires {}, ended {}. Source: {}</p>",
                super::ui::escape(casting),
                super::ui::escape(&sound.character),
                sound.human_volume,
                sound.expires,
                sound.ended.is_some(),
                super::ui::escape(&sound.source)
            ));
        }
        begin(out, id, d.class_play.revision, "ghost_sound_listen");
        for (label, key) in [
            ("Unique actual Listen event", "listen_event"),
            ("Casting ID", "casting"),
            ("Actual listener ID", "listener"),
            ("Sound DC, obstacles and action source", "source"),
        ] {
            input(out, label, key, "", "text");
        }
        for (label, key, default) in [
            ("Actual Listen d20", "listen_die", ""),
            ("Sourced base sound DC", "base_listen_dc", "0"),
            ("Closed doors on actual auditory path", "doors", "0"),
            ("Stone walls on actual auditory path", "walls", "0"),
            (
                "External complete Listen modifier; blank for self",
                "external_listen_bonus",
                "",
            ),
        ] {
            input(out, label, key, default, "number");
        }
        checked(
            out,
            "Listener distracted (+5 DC)",
            "listen_distracted",
            false,
        );
        out.push_str("<p>A changed recorded listener position can establish a new reactive opportunity from actual movement. Repeated checks at the same position require a move-action retry; elapsed time alone does not grant another free roll.</p>");
        checked(
            out,
            "Retry hearing with a move action",
            "listen_retry",
            false,
        );
        checked(
            out,
            "Actual auditory context established; external retry action resolved",
            "actual_context",
            false,
        );
        out.push_str("<button>Resolve native Listen discovery</button></form>");
        for (event, check) in &d.class_play.ghost_sound_listen_checks {
            out.push_str(&format!(
                "<p>{}: listener {}, Listen {} vs {}, heard {}, retry {}. Source: {}</p>",
                super::ui::escape(event),
                super::ui::escape(&check.listener),
                check.total,
                check.dc,
                check.passed,
                check.retry,
                super::ui::escape(&check.source)
            ));
        }
        begin(out, id, d.class_play.revision, "ghost_sound_hear");
        input(out, "Casting ID", "casting", "", "text");
        input(out, "Actual listener ID", "listener", "", "text");
        input(
            out,
            "Will d20 only after interaction, otherwise blank",
            "will_die",
            "",
            "number",
        );
        checked(
            out,
            "Actual qualifying interaction occurred",
            "interaction",
            false,
        );
        checked(
            out,
            "Use the recorded communicated-warning save (+4)",
            "use_warning",
            false,
        );
        input(
            out,
            "Actual hearing/path and interaction source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Actual auditory access established",
            "actual_context",
            false,
        );
        out.push_str("<button>Record hearing or resolve ordinary disbelief</button></form>");
        begin(out, id, d.class_play.revision, "ghost_sound_proof");
        input(out, "Casting ID", "casting", "", "text");
        input(out, "Actual listener ID", "listener", "", "text");
        input(out, "Conclusive proof source", "source", "", "text");
        checked(
            out,
            "Conclusive proof actually perceived, beyond suspicion",
            "actual_context",
            false,
        );
        out.push_str("<button>Record recognition from proof without a save</button></form>");
        begin(out, id, d.class_play.revision, "ghost_sound_warning");
        input(out, "Casting ID", "casting", "", "text");
        input(
            out,
            "Recognizing source listener ID",
            "warning_from",
            "",
            "text",
        );
        input(out, "Actually warned listener ID", "listener", "", "text");
        input(
            out,
            "Actual communication/action source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Warning actually communicated; capability and action resolved",
            "actual_context",
            false,
        );
        out.push_str("<button>Record one +4 warning-save entitlement</button></form>");
        for (casting, sound) in &d.class_play.ghost_sounds {
            for (listener, save) in &sound.disbelief {
                out.push_str(&format!(
                    "<p>{}: {} ordinary disbelief d20 {}, bonus {}, passed {}. Source: {}</p>",
                    super::ui::escape(casting),
                    super::ui::escape(listener),
                    save.die,
                    save.bonus,
                    save.passed,
                    super::ui::escape(&save.source)
                ));
            }
            for (listener, save) in &sound.warning_disbelief {
                out.push_str(&format!(
                    "<p>{}: {} warning disbelief d20 {}, bonus {}, passed {}. Source: {}</p>",
                    super::ui::escape(casting),
                    super::ui::escape(listener),
                    save.die,
                    save.bonus,
                    save.passed,
                    super::ui::escape(&save.source)
                ));
            }
            for (listener, source) in &sound.proofs {
                out.push_str(&format!(
                    "<p>{}: {} recognized from proof. Source: {}</p>",
                    super::ui::escape(casting),
                    super::ui::escape(listener),
                    super::ui::escape(source)
                ));
            }
        }
        begin(out, id, d.class_play.revision, "ghost_sound_dismiss");
        input(out, "Casting ID", "casting", "", "text");
        input(out, "Actual dismissal source", "source", "", "text");
        checked(
            out,
            "Original caster mental SLA dismissal resolved",
            "actual_context",
            false,
        );
        out.push_str("<button>Dismiss sound with one standard action</button></form></details>");
    }

    if d.level_in_class("Duskblade") >= 1 || !d.class_play.dancing_lights.is_empty() {
        out.push_str("<details><summary>Arcane Attunement: Dancing Lights (torch mode)</summary>");
        begin(out, id, d.class_play.revision, "duskblade_dancing_lights");
        input(
            out,
            "Ten-foot-radius cluster center x",
            "center_x",
            "0",
            "number",
        );
        input(out, "Cluster center y", "center_y", "0", "number");
        input(
            out,
            "One to four light positions: x,y x,y",
            "light_positions",
            "",
            "text",
        );
        input(
            out,
            "Actual clear creation-path and activation source",
            "source",
            "",
            "text",
        );
        input(
            out,
            "Defensive Concentration d20, optional",
            "defensive_die",
            "",
            "number",
        );
        checked(
            out,
            "Spell-like ability suppressed",
            "sla_suppressed",
            false,
        );
        checked(
            out,
            "Actual context established; no unresolved injuries/environment checks",
            "actual_context",
            false,
        );
        out.push_str("<button>Create torch lights and spend one shared use</button></form>");
        begin(out, id, d.class_play.revision, "dancing_lights_move");
        input(out, "Original casting ID", "casting", "", "text");
        input(
            out,
            "Destination cluster center x",
            "center_x",
            "0",
            "number",
        );
        input(
            out,
            "Destination cluster center y",
            "center_y",
            "0",
            "number",
        );
        input(
            out,
            "Destinations in original light-index order: x,y x,y",
            "light_positions",
            "",
            "text",
        );
        input(
            out,
            "Actual path feet for each original light (zero for extinguished)",
            "light_path_feet",
            "",
            "text",
        );
        input(out, "Actual route source", "source", "", "text");
        checked(
            out,
            "Clear routes, intermediate cluster and range continuity resolved",
            "actual_context",
            false,
        );
        out.push_str("<button>Redirect lights with one move action</button></form>");
        begin(out, id, d.class_play.revision, "dancing_lights_dismiss");
        input(out, "Original casting ID", "casting", "", "text");
        input(out, "Actual dismissal source", "source", "", "text");
        checked(
            out,
            "Original caster's mental SLA dismissal resolved",
            "actual_context",
            false,
        );
        out.push_str("<button>Dismiss lights with one standard action</button></form>");
        for (id, lights) in &d.class_play.dancing_lights {
            out.push_str(&format!(
                "<p>{}: expires {}, range {}, ended {}. Source: {}</p>",
                super::ui::escape(id),
                lights.expires,
                lights.range_feet,
                lights.ended.is_some(),
                super::ui::escape(&lights.source)
            ));
            for (index, point) in lights.points.iter().enumerate() {
                out.push_str(&format!(
                    "<p>Light {} at {},{}; extinguished {}</p>",
                    index,
                    point.position[0],
                    point.position[1],
                    point.ended.is_some()
                ));
            }
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Duskblade") >= 1 || !d.class_play.read_magic_sessions.is_empty() {
        out.push_str("<details><summary>Arcane Attunement: Read Magic</summary>");
        begin(out, id, d.class_play.revision, "duskblade_read_magic");
        input(out, "Actual activation source", "source", "", "text");
        input(
            out,
            "Defensive Concentration d20, optional",
            "defensive_die",
            "",
            "number",
        );
        checked(
            out,
            "Spell-like ability suppressed",
            "sla_suppressed",
            false,
        );
        checked(
            out,
            "Actual context established; no unresolved injuries/environmental checks",
            "actual_context",
            false,
        );
        out.push_str("<button>Activate Read Magic and spend one shared use</button></form>");
        for (session, record) in &d.class_play.read_magic_sessions {
            out.push_str(&format!(
                "<p>Session {}: seconds {}–{}, CL {}, ended {}. Source: {}</p>",
                super::ui::escape(session),
                record.started,
                record.expires,
                record.caster_level,
                record.ended.is_some(),
                super::ui::escape(&record.source)
            ));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "magical_inscription_register",
        );
        for (label, key) in [
            ("New inscription ID", "writing"),
            (
                "Exact physical inscription/folio/section identity",
                "document",
            ),
            ("Actual source", "source"),
        ] {
            input(out, label, key, "", "text");
        }
        input(
            out,
            "Actual pages in this inscription",
            "pages",
            "1",
            "number",
        );
        out.push_str("<button>Register magical inscription without deciphering</button></form>");
        for (writing, inscription) in &d.class_play.magical_inscriptions {
            out.push_str(&format!(
                "<p>{}: {} pages, deciphered {}. Physical identity: {}. Source: {}</p>",
                super::ui::escape(writing),
                inscription.pages,
                inscription.deciphered,
                super::ui::escape(&inscription.document),
                super::ui::escape(&inscription.source)
            ));
        }
        begin(out, id, d.class_play.revision, "native_read_magic_decipher");
        for (label, key) in [
            ("Unique actual reading event", "reading_event"),
            ("Active Read Magic session ID", "session"),
            (
                "Registered inscription or Wu Jen magical-writing ID",
                "writing",
            ),
            ("Actual reading/access source", "source"),
        ] {
            input(out, label, key, "", "text");
        }
        input(
            out,
            "Actual reading start, encounter seconds",
            "reading_started",
            "",
            "number",
        );
        input(out, "Actual pages read", "pages", "1", "number");
        checked(
            out,
            "Actual access, sight and uninterrupted reading interval established",
            "actual_context",
            false,
        );
        out.push_str("<button>Complete reading after elapsed time</button></form>");
        begin(out, id, d.class_play.revision, "read_magic_ward_identify");
        for (label, key) in [
            ("Unique identification event", "reading_event"),
            ("Active Read Magic session", "session"),
            ("Registered ward inscription ID", "writing"),
            (
                "Actual ward kind: glyph, greater_glyph or symbol",
                "ward_kind",
            ),
            ("Actual ward/hazard/retry context source", "source"),
        ] {
            input(out, label, key, "", "text");
        }
        input(
            out,
            "Symbol spell level only, otherwise blank",
            "ward_spell_level",
            "",
            "number",
        );
        input(out, "Actual Spellcraft d20", "spellcraft_die", "", "number");
        checked(
            out,
            "Actual visual access and check/hazard context established",
            "actual_context",
            false,
        );
        out.push_str("<button>Identify ward without disarming it</button></form>");
        for (event, check) in &d.class_play.read_magic_ward_checks {
            out.push_str(&format!(
                "<p>{}: {} Spellcraft {} vs DC {}, identified {}. Source: {}</p>",
                super::ui::escape(event),
                super::ui::escape(&check.kind),
                check.total,
                check.dc,
                check.passed,
                super::ui::escape(&check.source)
            ));
        }
        begin(out, id, d.class_play.revision, "native_read_magic_end");
        input(out, "Session ID", "session", "", "text");
        input(out, "Ending/suppression source", "source", "", "text");
        out.push_str("<button>End Read Magic without refund</button></form></details>");
    }
    if d.level_in_class("Duskblade") >= 1 {
        out.push_str("<details><summary>Arcane Attunement: Flare</summary><p>Shares the Arcane Attunement daily pool with Detect Magic. Activation creates a target-bound spell-like event; resolve its Fortitude save and SR through the spell-defense controls.</p>");
        begin(out, id, d.class_play.revision, "duskblade_flare");
        input(out, "Actual target ID", "target", "", "text");
        checked(out, "Target is actually sightless", "sightless", false);
        input(
            out,
            "Defensive Concentration d20, optional",
            "defensive_die",
            "",
            "number",
        );
        checked(
            out,
            "Spell-like ability is suppressed",
            "sla_suppressed",
            false,
        );
        input(
            out,
            "Actual anatomy, opportunity and activation context source",
            "source",
            "",
            "text",
        );
        checked(out,"Actual context is established; no unresolved activation injuries or environmental checks","actual_context",false);
        out.push_str("<button>Activate Flare and spend one shared use</button></form></details>");
    }

    if !d.class_play.power_manifester_resources.is_empty()
        || !d.class_play.lurk_powers.is_empty()
        || !d.ardent_powers.is_empty()
        || !d.divine_mind_powers.is_empty()
        || !d.class_play.psionic_level_losses.is_empty()
    {
        out.push_str("<details><summary>Psionic negative-level power losses</summary><p>Current native timed drain consumes ordered highest-level accessible power choices. Expiry restores access without returning lost PP.</p>");
        if !d.class_play.lurk_powers.is_empty() {
            begin(out, id, d.class_play.revision, "lurk_power_cost");
            input(
                out,
                "Actually learned Lurk power name",
                "power_name",
                "",
                "text",
            );
            input(out, "Printed base PP cost", "base_pp_cost", "", "number");
            input(out, "Primary cost source", "source", "", "text");
            out.push_str("<button>Record learned power cost</button></form>");
        }
        if !d.divine_mind_powers.is_empty() {
            begin(out, id, d.class_play.revision, "divine_mind_power_cost");
            input(
                out,
                "Actually learned Divine Mind power ID",
                "power_name",
                "",
                "text",
            );
            input(out, "Printed base PP cost", "base_pp_cost", "", "number");
            input(out, "Primary cost source", "source", "", "text");
            out.push_str("<button>Record learned mantle power cost</button></form>");
        }
        begin(out, id, d.class_play.revision, "psionic_drain_choices");
        input(
            out,
            "Target ID (self for a sole Lurk, Ardent or Divine Mind track)",
            "target",
            "",
            "text",
        );
        input(out,"Ordered power resource IDs (space separated); self Lurk names or mantle power IDs (semicolon separated)","power_loss_resources","","text");
        input(out, "Choice source", "source", "", "text");
        out.push_str("<button>Record power-loss choices</button></form>");
        for known in d
            .class_play
            .lurk_powers
            .values()
            .filter(|known| known.class_level <= d.level_in_class("Lurk"))
        {
            let unavailable = d.class_play.psionic_level_losses.iter().any(|loss| {
                loss.target == "self"
                    && loss.resource == known.power
                    && loss.ended.is_none()
                    && loss.expires > d.class_play.encounter.seconds
            });
            out.push_str(&format!("<p>Learned Lurk power {}: {}. Learning history retained.</p>",super::ui::escape(&known.power),if unavailable {"temporarily inaccessible through recorded negative-level loss"} else {"no recorded negative-level access block; other manifestation prerequisites still apply"}));
        }
        for loss in &d.class_play.psionic_level_losses {
            out.push_str(&format!("<p>{}: power resource {}, level {}, {} PP lost, expiration {}. Source: {}. Choice: {}. End reason: {}</p>",super::ui::escape(&loss.target),super::ui::escape(&loss.resource),loss.power_level,loss.points_lost,loss.expires,super::ui::escape(&loss.source),super::ui::escape(&loss.choice_source),super::ui::escape(loss.ended.as_deref().unwrap_or("Timed access block until expiration"))));
        }
        out.push_str("</details>");
    }

    if d.level_in_class("Lurk") >= 12 || d.class_play.lurk_stygian.is_some() {
        out.push_str("<details><summary>Lurk Stygian Weapon</summary><p>Complete Psionic pp.15–16, 101–102. Standalone or combined augment; effective selection level 14. Resistance handling is externally resolved with a source.</p>");
        begin(out, id, d.class_play.revision, "lurk_stygian_activate");
        input(
            out,
            "Duration enhancement PP (complete groups of four)",
            "stygian_points",
            "0",
            "number",
        );
        input(out, "Activation source", "source", "", "text");
        out.push_str("<button>Activate Stygian Weapon</button></form>");
        if let Some(pending) = &d.class_play.lurk_stygian {
            out.push_str(&format!(
                "<p>Pending through second {}; {} PP paid. Source: {}</p>",
                pending.expires,
                pending.power_points,
                super::ui::escape(&pending.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_stygian_resistance");
            input(out, "Actual target ID", "target", "", "text");
            input(out, "Actual negative-level d4", "stygian_die", "", "number");
            input(
                out,
                "Actual current target power resistance",
                "actual_pr",
                "0",
                "number",
            );
            input(out, "Actual resistance d20", "pr_die", "", "number");
            checked(
                out,
                "Campaign ruling applies the referenced power resistance rule using native Lurk ML",
                "stygian_reference_policy",
                false,
            );
            input(
                out,
                "Actual PR and campaign ruling source",
                "source",
                "",
                "text",
            );
            out.push_str("<button>Calculate and record resistance check</button></form>");
            begin(out, id, d.class_play.revision, "lurk_stygian_prepare");
            input(out, "Actual target ID", "target", "", "text");
            input(out, "Actual negative-level d4", "stygian_die", "", "number");
            checked(
                out,
                "Actual source-resolved resistance permits this effect",
                "stygian_resistance_passed",
                false,
            );
            input(
                out,
                "Resistance and roll source (including any Ex/power cross-reference ruling)",
                "source",
                "",
                "text",
            );
            out.push_str("<button>Record impact evidence</button></form>");
            begin(out, id, d.class_play.revision, "lurk_stygian_end");
            input(out, "Reason/source", "source", "", "text");
            out.push_str("<button>End without refund</button></form>");
        }
        out.push_str("</details>");
    }

    if d.level_in_class("Lurk") >= 9
        || d.class_play.lurk_power_drain.is_some()
        || !d.class_play.lurk_drained_points.is_empty()
    {
        out.push_str("<details><summary>Lurk Power Drain</summary><p>Complete Psionic pp.15–16. Standalone or combined activation; melee weapon delivery. Record current target PP through the external psionic evidence form, including zero.</p>");
        begin(out, id, d.class_play.revision, "lurk_power_drain_activate");
        checked(
            out,
            "Greater Power Drain (effective selection level 20)",
            "greater_drain",
            false,
        );
        input(out, "Activation source", "source", "", "text");
        out.push_str("<button>Activate Power Drain</button></form>");
        if let Some(pending) = &d.class_play.lurk_power_drain {
            out.push_str(&format!(
                "<p>Pending greater {} through second {}. Source: {}</p>",
                pending.greater,
                pending.expires,
                super::ui::escape(&pending.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_power_drain_end");
            input(out, "Reason/source", "source", "", "text");
            out.push_str("<button>End pending Power Drain</button></form>");
        }
        for payment in &d.class_play.lurk_point_payments {
            out.push_str(&format!("<p>Second {}, turn {:?}: {} temporary PP and {} ordinary PP paid. Purpose/source: {}</p>",payment.seconds,payment.turn,payment.temporary_paid,payment.ordinary_paid,super::ui::escape(&payment.purpose)));
        }
        for pool in &d.class_play.lurk_drained_points {
            out.push_str(&format!("<p>Target {}: drained {}, remaining {}, usable only during own turn {}; expires at its end. Source: {}</p>",super::ui::escape(&pool.target),pool.drained,pool.remaining,pool.usable_turn,super::ui::escape(&pool.source)));
        }
        out.push_str("</details>");
    }

    if d.level_in_class("Favored Soul") >= 3 || d.class_play.favored_soul_deitys_favor.is_some() {
        out.push_str("<details><summary>Favored Soul Deity's Favor replacement</summary><p>PHB II p.43: replaces deity weapon focus and specialization; favored-weapon proficiency remains. The benefit operation uses actual initial spell outcomes and records one recipient selection per casting. Unresolved temporary HP overlap requires a separate source-bound decision.</p>");
        if let Some(source) = &d.class_play.favored_soul_deitys_favor {
            out.push_str(&format!(
                "<p>Selected. Source: {}</p>",
                super::ui::escape(source)
            ));
            begin(out, id, d.class_play.revision, "deitys_favor_apply");
            input(out, "Actual Favored Soul casting ID", "casting", "", "text");
            input(
                out,
                "Actually affected ally IDs, space separated",
                "favor_targets",
                "",
                "text",
            );
            input(out, "Current benefit source", "source", "", "text");
            input(out,"Equal amounts with different durations only: spell or favor (optional table ruling)","favor_equal_duration","","text");
            input(
                out,
                "Equal-value duration ruling source",
                "favor_duration_source",
                "",
                "text",
            );
            out.push_str(
                "<button>Apply Deity's Favor to resolved spell recipients</button></form>",
            );
            for (casting, record) in &d.class_play.deity_favor_uses {
                if let Some(ruling) = &record.equal_duration_ruling {
                    out.push_str(&format!(
                        "<p>Equal-value duration ruling: {}. Source: {}</p>",
                        super::ui::escape(&ruling.selected),
                        super::ui::escape(&ruling.source)
                    ));
                }
                out.push_str(&format!(
                    "<p>{}: spell level {}, chosen allies {}, second {}. Source: {}</p>",
                    super::ui::escape(casting),
                    record.spell_level,
                    super::ui::escape(&format!("{:?}", record.targets)),
                    record.seconds,
                    super::ui::escape(&record.source)
                ));
            }
        } else {
            begin(out, id, d.class_play.revision, "favored_soul_deitys_favor");
            input(out, "Replacement acquisition source", "source", "", "text");
            checked(out,"For an earlier acquisition, this replacement was actually selected at class level 3","historical_favor",false);
            out.push_str("<button>Select Deity's Favor replacement</button></form>");
        }
        out.push_str("</details>");
    }
    let deity_weapon_levels = engine.favored_soul_deity_weapon_levels();
    let min_deity_weapon_level = deity_weapon_levels.first().copied();
    if min_deity_weapon_level.is_some_and(|min| d.level_in_class("Favored Soul") >= min)
        || !d.class_play.favored_soul_weapon_feats.is_empty()
        || !d.class_play.favored_soul_alternative_feats.is_empty()
    {
        let levels_and = pcgen_engine::bonus_feats::format_level_list(&deity_weapon_levels, "and");
        let levels_or = pcgen_engine::bonus_feats::format_level_list(&deity_weapon_levels, "or");
        let default_level = min_deity_weapon_level
            .map(|level| level.to_string())
            .unwrap_or_default();
        out.push_str(&format!("<details><summary>Favored Soul deity weapon feats</summary><p>Class levels {levels_and} grant Weapon Focus and Weapon Specialization for the actual deity favored weapon. Already possessing the matching feat permits the conditional alternative branch below. It supports the current acquisition frame, untargeted feats and Skill Focus with a catalog skill. Repeated native Skill Focus can select different skills. Mixed-source targeted acquisitions, other targets and historical alternatives remain incomplete.</p>"));
        for (level, record) in &d.class_play.favored_soul_weapon_feats {
            out.push_str(&format!(
                "<p>Class level {level}: {} ({}). Source: {}</p>",
                super::ui::escape(&record.feat_name),
                super::ui::escape(&record.weapon),
                super::ui::escape(&record.source)
            ));
        }
        begin(out, id, d.class_play.revision, "favored_soul_weapon_feat");
        input(
            out,
            &format!("Acquisition class level ({levels_or})"),
            "acquisition_level",
            &default_level,
            "number",
        );
        input(
            out,
            "Actual acquisition/deity weapon source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "For an earlier level, the current deity and weapon match the actual acquisition",
            "historical_weapon",
            false,
        );
        out.push_str("<button>Acquire original deity weapon feat</button></form>");
        for (level, record) in &d.class_play.favored_soul_alternative_feats {
            out.push_str(&format!(
                "<p>Class level {level} alternative: {}, instead of {} ({}). Source: {}</p>",
                super::ui::escape(&format!(
                    "{} {:?}",
                    record.acquisition.feat_name, record.acquisition.choice
                )),
                super::ui::escape(&record.original_feat),
                super::ui::escape(&record.weapon),
                super::ui::escape(&record.source)
            ));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "favored_soul_alternative_feat",
        );
        input(
            out,
            &format!("Current acquisition class level ({levels_or})"),
            "acquisition_level",
            &default_level,
            "number",
        );
        input(
            out,
            "Different catalog feat (Skill Focus also supported)",
            "alternative_feat",
            "",
            "text",
        );
        input(
            out,
            "Catalog skill for Skill Focus only",
            "alternative_skill",
            "",
            "text",
        );
        input(
            out,
            "Acquisition and prior ownership source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Acquire conditional alternative feat</button></form></details>");
    }
    if d.level_in_class("Favored Soul") >= 17 || d.class_play.favored_soul_wing_choice.is_some() {
        out.push_str("<details><summary>Favored Soul permanent wings</summary><p>Actual class level 17 grants extraordinary flight 60 feet with good maneuverability, while carrying no more than a light load. Record current carried load. Good alignment gives feathered wings; evil gives batlike wings. A character neither good nor evil chooses appearance. No timed activation or supernatural suppression applies.</p>");
        if let Some(choice) = &d.class_play.favored_soul_wing_choice {
            out.push_str(&format!(
                "<p>Recorded neutral appearance: {}. Source: {}</p>",
                super::ui::escape(&choice.appearance),
                super::ui::escape(&choice.source)
            ));
        } else {
            begin(out, id, d.class_play.revision, "favored_soul_wings");
            out.push_str("<label>Neutral moral-axis appearance<select name=wing_appearance><option value=feathered>Feathered</option><option value=batlike>Batlike</option></select></label>");
            input(out, "Wing appearance choice source", "source", "", "text");
            out.push_str("<button>Record neutral wing appearance</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Favored Soul") >= 20 || d.class_play.favored_soul_dr_choice.is_some() {
        out.push_str("<details><summary>Favored Soul capstone damage reduction</summary><p>Actual class level 20: lawful alignment gives 10/silver; chaotic gives 10/cold iron. A character neither lawful nor chaotic chooses one. Supernatural suppression removes this DR, not extraordinary energy resistance.</p>");
        if let Some(choice) = &d.class_play.favored_soul_dr_choice {
            out.push_str(&format!(
                "<p>Recorded neutral-axis choice: {}. Source: {}</p>",
                super::ui::escape(&choice.bypass),
                super::ui::escape(&choice.source)
            ));
        } else {
            begin(out, id, d.class_play.revision, "favored_soul_dr");
            out.push_str("<label>Neutral-axis DR bypass<select name=dr_bypass><option value=silver>Silver</option><option value=cold_iron>Cold iron</option></select></label>");
            input(out, "Capstone choice source", "source", "", "text");
            out.push_str("<button>Record neutral-axis DR choice</button></form>");
        }
        begin(out, id, d.class_play.revision, "favored_soul_suppression");
        checked(
            out,
            "Supernatural DR is actually suppressed",
            "suppressed",
            d.class_play.favored_soul_suppression.is_some(),
        );
        input(
            out,
            "Actual suppression or resumption source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Record current supernatural suppression</button></form></details>");
    }
    if d.level_in_class("Favored Soul") >= 5 || !d.class_play.favored_soul_resistances.is_empty() {
        out.push_str("<details><summary>Favored Soul energy resistance choices</summary><p>Select a different energy at actual class levels 5, 10 and 15. Each selected type has resistance 10, combined by maximum with other resistance sources. This extraordinary benefit is not a spell-like activation.</p>");
        for (at, choice) in &d.class_play.favored_soul_resistances {
            out.push_str(&format!(
                "<p>Class level {at}: {:?}, {}. Source: {}</p>",
                choice.energy,
                if *at <= d.level_in_class("Favored Soul") {
                    "acquired"
                } else {
                    "retained history; currently unavailable"
                },
                super::ui::escape(&choice.source)
            ));
        }
        begin(out, id, d.class_play.revision, "favored_soul_resistance");
        input(
            out,
            "Acquisition class level (5, 10 or 15)",
            "acquisition_level",
            "5",
            "number",
        );
        out.push_str("<label>Energy<select name=energy_type><option value=acid>Acid</option><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option><option value=sonic>Sonic</option></select></label>");
        input(out, "Acquisition source", "source", "", "text");
        checked(
            out,
            "An earlier acquisition's actual historical choice is confirmed by this source",
            "historical_choice",
            false,
        );
        out.push_str("<button>Record permanent resistance choice</button></form></details>");
    }

    if let Some(augment) = &d.class_play.lurk_aligned_attack {
        out.push_str(&format!("<details><summary>Pending Lurk Aligned Attack</summary><p>Aspect {}; owner alignment at activation {}; expires at second {}; activation turn {:?}. Source: {}</p>",super::ui::escape(&augment.alignment),super::ui::escape(&augment.owner_alignment),augment.expires,augment.activated_turn,super::ui::escape(&augment.source)));
        begin(out, id, d.class_play.revision, "lurk_aligned_end");
        input(
            out,
            "Actual reason the pending effect ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if d.level_in_class("Lurk") >= 11 || d.class_play.lurk_ghost_touch.is_some() {
        out.push_str("<details><summary>Lurk Ghost Touch augment</summary><p>One swift action and daily augment use, no PP. The next supported melee weapon attack gains ghost touch. Concealment and precision/critical immunity remain separate; no weapon enhancement or unrelated DR bypass is granted.</p>");
        if let Some(augment) = &d.class_play.lurk_ghost_touch {
            out.push_str(&format!(
                "<p>Pending through second {}; activation turn {:?}. Source: {}</p>",
                augment.expires,
                augment.activated_turn,
                super::ui::escape(&augment.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_ghost_end");
            input(
                out,
                "Actual reason the pending augment ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form>");
        }
        begin(out, id, d.class_play.revision, "lurk_ghost_activate");
        input(
            out,
            "Actual Ghost Touch activation source",
            "lurk_source",
            "",
            "text",
        );
        out.push_str("<button>Activate Ghost Touch</button></form></details>");
    }
    for (name, action, pending) in [
        (
            "Sneak Attack Undead",
            "lurk_undead_end",
            d.class_play
                .lurk_sneak_undead
                .as_ref()
                .map(|a| (a.expires, a.activated_turn, a.source.as_str())),
        ),
        (
            "Sneak Attack Constructs",
            "lurk_constructs_end",
            d.class_play
                .lurk_sneak_constructs
                .as_ref()
                .map(|a| (a.expires, a.activated_turn, a.source.as_str())),
        ),
    ] {
        if let Some((expires, turn, source)) = pending {
            out.push_str(&format!("<details><summary>Lurk {name}</summary><p>Recorded expiry {expires}, activation turn {turn:?}. Expired effects grant no benefit. Source: {}</p>",super::ui::escape(source)));
            begin(out, id, d.class_play.revision, action);
            input(
                out,
                "Actual reason this precision exception ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form></details>");
        }
    }
    if let Some(augment) = &d.class_play.lurk_ignore_concealment {
        out.push_str(&format!("<details><summary>Lurk Ignore Concealment</summary><p>Expiry {}, activation turn {:?}; expired records provide no benefit. Source: {}</p><p>Native visual miss chance is ignored on the next melee weapon attack. Nonvisual wards, incorporeality and Sneak Attack concealment restrictions remain.</p>",augment.expires,augment.activated_turn,super::ui::escape(&augment.source)));
        begin(
            out,
            id,
            d.class_play.revision,
            "lurk_ignore_concealment_end",
        );
        input(
            out,
            "Actual reason this augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if d.level_in_class("Lurk") >= 8 || d.class_play.lurk_deceptive_strike.is_some() {
        out.push_str("<details><summary>Lurk Deceptive Strike</summary><p>Record current defenses before the attack. Uncanny Dodge requires Lurk level at least four higher than the target's effective Rogue level. This augment grants no automatic hit or precision dice.</p>");
        if let Some(a) = &d.class_play.lurk_deceptive_strike {
            out.push_str(&format!(
                "<p>Expiry {}, activation turn {:?}. Source: {}</p>",
                a.expires,
                a.activated_turn,
                super::ui::escape(&a.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_deceptive_end");
            input(
                out,
                "Actual reason this augment ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form>");
        }
        begin(out, id, d.class_play.revision, "lurk_deceptive_defense");
        input(out, "Target actor ID", "target", "", "text");
        input(
            out,
            "Dodge bonus included in current normal AC",
            "included_dodge",
            "0",
            "number",
        );
        checked(out, "Target has Uncanny Dodge", "uncanny_dodge", false);
        input(
            out,
            "Effective Rogue level (zero without Uncanny Dodge)",
            "effective_rogue_level",
            "0",
            "number",
        );
        input(out, "Current target defense source", "source", "", "text");
        out.push_str("<button>Record current defenses without attacking</button></form></details>");
    }
    if let Some(a) = &d.class_play.lurk_planar_attack {
        out.push_str(&format!("<details><summary>Lurk Planar Attack</summary><p>Selected {} creatures; {} PP; expiry {}. Source: {}</p><p>Record current target alignment and one result per extra d6 before delivery. A matching target requires two dice plus one per PP; a nonmatching target requires no dice. A miss consumes the effect.</p>",super::ui::escape(&a.alignment),a.power_points,a.expires,super::ui::escape(&a.source)));
        begin(out, id, d.class_play.revision, "lurk_planar_roll");
        input(out, "Target actor ID", "target", "", "text");
        out.push_str("<label>Actual target moral alignment<select name=target_alignment><option value=good>Good</option><option value=evil>Evil</option><option value=neutral>Neutral</option></select></label>");
        input(
            out,
            "Planar Attack d6 results, space separated (blank for nonmatching target)",
            "planar_dice",
            "",
            "text",
        );
        input(
            out,
            "Current target alignment and roll source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Record Planar Attack target and dice</button></form>");
        begin(out, id, d.class_play.revision, "lurk_planar_end");
        input(
            out,
            "Actual reason this augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if let Some(a) = &d.class_play.lurk_unfocusing {
        out.push_str(&format!("<details><summary>Lurk Unfocusing Strike</summary><p>{} PP paid; expiry {}. Source: {}</p><p>Prepare current target focus evidence and an actual Will d20. The next supported melee hit resolves DC 10 + current Intelligence modifier + one per two PP. Ranged Lurk Augment does not include this ability.</p>",a.power_points,a.expires,super::ui::escape(&a.source)));
        begin(out, id, d.class_play.revision, "lurk_unfocusing_prepare");
        input(out, "Target actor ID", "target", "", "text");
        input(out, "Actual target Will d20", "will_die", "", "number");
        checked(
            out,
            "Target actually has psionic focus",
            "target_focused",
            false,
        );
        input(
            out,
            "Current focus evidence and die source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Prepare Unfocusing Strike evidence</button></form>");
        begin(out, id, d.class_play.revision, "lurk_unfocusing_end");
        input(
            out,
            "Actual reason this augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if d.level_in_class("Lurk") > 0 || !d.class_play.external_psionic_focus.is_empty() {
        out.push_str("<details><summary>External psionic reserve and focus evidence</summary><p>Reconcile actual external state before Unfocusing Strike. This does not grant PP, a native meditation or an action. A recorded lost focus requires an actually resolved new acquisition.</p>");
        for (target, record) in &d.class_play.external_psionic_focus {
            out.push_str(&format!(
                "<p>{}: focus {}, actual PP {:?}, second {}. Source: {}</p>",
                super::ui::escape(target),
                record.focused,
                record.available,
                record.seconds,
                super::ui::escape(&record.source)
            ));
        }
        begin(out, id, d.class_play.revision, "external_psionic_focus");
        input(out, "External target actor ID", "target", "", "text");
        input(
            out,
            "Actual current remaining PP",
            "actual_pp",
            "0",
            "number",
        );
        checked(
            out,
            "Actor actually has psionic focus",
            "actual_focus",
            false,
        );
        checked(
            out,
            "A new actual focus acquisition after prior loss was resolved externally",
            "actual_acquisition",
            false,
        );
        input(
            out,
            "Current reserve/focus evidence and acquisition source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Reconcile actual external psionic state</button></form></details>");
    }
    if let Some(a) = &d.class_play.lurk_stunning {
        out.push_str(&format!("<details><summary>Lurk Stunning Attack</summary><p>{} PP paid; expiry {}. Source: {}</p><p>Next melee hit: Fortitude DC 10 + Intelligence modifier + one per two PP, or stunned for one round. Dire Stun, when acquired with its prerequisite, adds two to DC and one round to duration. This is distinct from Stunning Fist.</p>",a.power_points,a.expires,super::ui::escape(&a.source)));
        begin(out, id, d.class_play.revision, "lurk_stunning_prepare");
        input(out, "Target actor ID", "target", "", "text");
        input(out, "Actual target Fortitude d20", "fort_die", "", "number");
        input(out, "Current save evidence source", "source", "", "text");
        out.push_str("<button>Prepare Stunning Attack save</button></form>");
        begin(out, id, d.class_play.revision, "lurk_stunning_end");
        input(
            out,
            "Actual reason this augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if !d.class_play.synaptic_blocks.is_empty() {
        out.push_str("<details><summary>Synaptic Disconnect target effects</summary><p>Active effects block hooked spell, power, spell-like and psi-like activations. They do not suppress existing effects or supernatural abilities. Expired source records remain as history.</p>");
        for effect in &d.class_play.synaptic_blocks {
            let active = effect.active(
                d.class_play.encounter.seconds,
                d.class_play
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .map(|turn| turn.turn),
            );
            out.push_str(&format!(
                "<p>{}: {}; ends before own turn {:?}, fallback second {}. Source: {}</p>",
                super::ui::escape(&effect.target),
                if active { "Active" } else { "Expired" },
                effect.ends_on_turn,
                effect.expires,
                super::ui::escape(&effect.source)
            ));
        }
        out.push_str("</details>");
    }
    if let Some(a) = &d.class_play.lurk_synaptic {
        out.push_str(&format!("<details><summary>Lurk Synaptic Disconnect</summary><p>{} PP paid; expiry {}. Source: {}</p><p>Failed Will blocks new spells, powers, spell-like and psi-like abilities for one round; supernatural abilities remain separate.</p>",a.power_points,a.expires,super::ui::escape(&a.source)));
        begin(out, id, d.class_play.revision, "lurk_synaptic_prepare");
        input(out, "Target actor ID", "target", "", "text");
        input(out, "Actual target Will d20", "will_die", "", "number");
        input(out, "Current save source", "source", "", "text");
        out.push_str("<button>Prepare Synaptic Disconnect save</button></form>");
        begin(out, id, d.class_play.revision, "lurk_synaptic_end");
        input(
            out,
            "Actual reason the pending augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End pending activation without refund</button></form></details>");
    }
    if d.level_in_class("Lurk") >= 1 {
        if let Some(augment) = &d.class_play.lurk_extra_sneak {
            out.push_str(&format!("<details><summary>Lurk Additional Sneak Attack</summary><p>Recorded +{}d6; {} PP paid; expires at second {}, activation turn {:?}. Expired records provide no dice. Source: {}</p><p>Queue combined Sneak Attack dice after activation. Augment dice do not require focus; class Psionic Sneak Attack dice do. Native melee weapon delivery requires a qualifying precision attack.</p>",augment.dice,augment.power_points,augment.expires,augment.activated_turn,super::ui::escape(&augment.source)));
            begin(out, id, d.class_play.revision, "lurk_extra_sneak_end");
            input(
                out,
                "Actual reason the pending augment ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form></details>");
        }
        out.push_str("<details><summary>Lurk combined augment activation</summary><p>Select distinct implemented augments: at most two from Lurk 10, three from Lurk 18. One swift action pays one daily use per selection and the combined PP cost. All share the next attack. Lurk Augment, Ranged supports the implemented weapon augments within 30 feet, including precision exceptions and Deceptive Strike. Ranged precision still requires denied Dexterity and normal precision eligibility; flanking alone does not qualify. Lurk Master raises only the selectable augment level by two; Lurk Augment, Extra adds three daily uses. Actual class level still controls simultaneous selections, PP spending and effect scaling. The native activation checks selected feat eligibility.</p>");
        begin(out, id, d.class_play.revision, "lurk_augments_activate");
        checked(
            out,
            "Include Synaptic Disconnect (Lurk 17)",
            "select_synaptic",
            false,
        );
        input(
            out,
            "Synaptic Disconnect PP (complete pairs)",
            "synaptic_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Stunning Attack (Lurk 3, melee only)",
            "select_lurk_stunning",
            false,
        );
        input(
            out,
            "Stunning Attack PP (complete pairs)",
            "stunning_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Stygian Weapon (effective selection level 14, melee only)",
            "select_stygian",
            false,
        );
        input(
            out,
            "Stygian Weapon enhancement PP (complete groups of four)",
            "combined_stygian_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Power Drain (effective selection level 11, melee only)",
            "select_power_drain",
            false,
        );
        checked(
            out,
            "Use Greater Power Drain instead (effective selection level 20)",
            "select_greater_drain",
            false,
        );
        checked(
            out,
            "Include Unfocusing Strike (Lurk 1, melee only)",
            "select_unfocusing",
            false,
        );
        input(
            out,
            "Unfocusing Strike PP (complete pairs)",
            "unfocusing_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Additional Sneak Attack (Lurk 1)",
            "select_extra_sneak",
            d.level_in_class("Lurk") < 3,
        );
        input(
            out,
            "Additional Sneak Attack PP (complete pairs)",
            "extra_sneak_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Solid Strike (Lurk 3)",
            "select_solid",
            d.level_in_class("Lurk") >= 3,
        );
        checked(
            out,
            "Include Mental Assault",
            "select_mental",
            d.level_in_class("Lurk") >= 10,
        );
        checked(
            out,
            "Include Sneak Attack Undead (Lurk 8)",
            "select_undead",
            false,
        );
        checked(
            out,
            "Include Sneak Attack Constructs (Lurk 14)",
            "select_constructs",
            false,
        );
        checked(out, "Include Ghost Touch (Lurk 11)", "select_ghost", false);
        checked(
            out,
            "Include Ignore Concealment (Lurk 5)",
            "select_ignore_concealment",
            false,
        );
        checked(
            out,
            "Include Deceptive Strike (Lurk 8)",
            "select_deceptive",
            false,
        );
        checked(
            out,
            "Include Planar Attack (Lurk 17)",
            "select_planar",
            false,
        );
        input(out, "Planar Attack PP", "planar_points", "0", "number");
        out.push_str("<label>Planar Attack affects<select name=planar_alignment><option value=good>Good creatures</option><option value=evil>Evil creatures</option></select></label>");
        out.push_str("<label>Optional Aligned Attack (Lurk 11)<select name=aligned_attack><option value=''>Do not select</option><option value=good>Good</option><option value=evil>Evil</option></select></label>");
        input(out, "Solid Strike PP", "solid_points", "0", "number");
        input(
            out,
            "Mental Assault PP (complete pairs)",
            "mental_points",
            "0",
            "number",
        );
        out.push_str("<label>Mental Assault ability<select name=lurk_ability><option value=INT>Intelligence</option><option value=WIS>Wisdom</option></select></label>");
        input(
            out,
            "Actual combined activation source",
            "lurk_source",
            "",
            "text",
        );
        out.push_str("<button>Activate selected augments</button></form></details>");
    }
    if d.level_in_class("Lurk") >= 5 || d.class_play.lurk_mental_assault.is_some() {
        out.push_str("<details><summary>Lurk Mental Assault</summary><p>Choose Intelligence or Wisdom damage now. One swift action and daily augment use; two ability damage plus one per two actual PP. A miss or one-round expiration wastes the effect. Native melee weapon delivery is supported.</p>");
        if let Some(augment) = &d.class_play.lurk_mental_assault {
            out.push_str(&format!(
                "<p>Pending {} {} damage; {} PP paid; expires at second {}. Source: {}</p>",
                augment.damage,
                super::ui::escape(&augment.ability),
                augment.power_points,
                augment.expires,
                super::ui::escape(&augment.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_mental_end");
            input(
                out,
                "Actual reason this effect ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form>");
        }
        begin(out, id, d.class_play.revision, "lurk_mental_activate");
        out.push_str("<label>Ability damaged<select name=lurk_ability><option value=INT>Intelligence</option><option value=WIS>Wisdom</option></select></label>");
        input(
            out,
            "Actual PP to spend (complete pairs, zero permitted)",
            "lurk_points",
            "0",
            "number",
        );
        input(out, "Actual activation source", "lurk_source", "", "text");
        out.push_str("<button>Activate Mental Assault</button></form></details>");
    }
    if d.level_in_class("Lurk") > 0 || !d.class_play.lurk_powers.is_empty() {
        out.push_str("<details><summary>Lurk powers learned by level</summary><p>Choose one power at each acquired Lurk level. Earlier learning requires sourced Intelligence from that acquisition; listing a power does not execute its effect.</p>");
        for (slot, record) in &d.class_play.lurk_powers {
            out.push_str(&format!(
                "<p>Lurk {} / character {}: {} (level {}), Intelligence {}. Source: {}</p>",
                slot,
                record.character_level,
                super::ui::escape(&record.power),
                record.power_level,
                record.intelligence,
                super::ui::escape(&record.source)
            ));
        }
        begin(out, id, d.class_play.revision, "lurk_power_learn");
        input(
            out,
            "Acquired Lurk learning level",
            "lurk_learning_level",
            "",
            "number",
        );
        out.push_str("<label>Printed Lurk power<select name=lurk_power>");
        for (name, level) in pcgen_core::lurk::power_catalog() {
            out.push_str(&format!(
                "<option value=\"{}\">{} (level {})</option>",
                super::ui::escape(name),
                super::ui::escape(name),
                level
            ));
        }
        out.push_str("</select></label>");
        input(
            out,
            "Intelligence at acquisition",
            "lurk_learning_intelligence",
            "",
            "number",
        );
        input(
            out,
            "Actual acquisition and Intelligence source",
            "lurk_learning_source",
            "",
            "text",
        );
        checked(
            out,
            "For an earlier level, I confirm this acquisition-time Intelligence",
            "lurk_historical_confirmed",
            false,
        );
        out.push_str("<button>Learn Lurk power</button></form></details>");
    }
    if d.level_in_class("Lurk") >= 3 || d.class_play.lurk_solid_strike.is_some() {
        out.push_str("<details><summary>Lurk Solid Strike</summary><p>One swift action and daily augment use; +2 flat melee damage, plus one per actual PP spent. The next attack or one-round expiration consumes the benefit. No focus is spent directly; spending the last PP can end focus.</p>");
        out.push_str(&format!(
            "<p>Augment uses spent today: {}.</p>",
            d.class_play
                .resources
                .daily
                .get("lurk_augments")
                .copied()
                .unwrap_or(0)
        ));
        if let Some(augment) = &d.class_play.lurk_solid_strike {
            out.push_str(&format!(
                "<p>Pending +{} damage; {} PP spent; expires at second {}. Source: {}</p>",
                augment.damage,
                augment.power_points,
                augment.expires,
                super::ui::escape(&augment.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_solid_end");
            input(
                out,
                "Actual reason for ending the pending effect",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form>");
        }
        begin(out, id, d.class_play.revision, "lurk_solid_activate");
        input(
            out,
            "Actual PP to spend (zero permitted)",
            "lurk_points",
            "0",
            "number",
        );
        input(out, "Activation source", "lurk_source", "", "text");
        out.push_str("<button>Activate Solid Strike</button></form></details>");
    }
    out.push_str("<details><summary>Actual initiative check</summary><p>Use the current derived initiative modifier, including qualified Scout Battle Fortitude. Record each actual event once; encounter order and ties are resolved separately.</p>");
    begin(out, id, d.class_play.revision, "native_initiative");
    input(out, "Initiative event ID", "initiative_event", "", "text");
    input(out, "Actual initiative d20", "initiative_die", "", "number");
    input(
        out,
        "Actual roll and timing source",
        "initiative_source",
        "",
        "text",
    );
    out.push_str("<label>Optional Fate mantle granted ability<select name=initiative_fate_class><option value=''>Do not spend focus</option><option value=Ardent>Ardent</option><option value='Divine Mind'>Divine Mind</option></select></label>");
    checked(
        out,
        "Fate mantle use was chosen before this initiative roll",
        "initiative_fate_prior",
        false,
    );
    out.push_str("<button>Record initiative</button></form>");
    for (event, check) in &d.class_play.native_initiative_checks {
        out.push_str(&format!(
            "<p>{}: d20 {} {:+} = {}; second {}; {}</p>",
            super::ui::escape(event),
            check.die,
            check.modifier,
            check.total,
            check.seconds,
            super::ui::escape(&check.source)
        ));
    }
    out.push_str("</details>");
    if d.level_in_class("Monk") >= 11 || !d.class_play.monk_diamond_body_suppressions.is_empty() {
        out.push_str("<details><summary>Diamond Body poison-immunity suppression</summary><p>Record actual sources affecting this supernatural immunity. Independent poison immunity remains separate; prior resolved poison stages are not recreated.</p>");
        for source in &d.class_play.monk_diamond_body_suppressions {
            out.push_str(&format!("<p>{}</p>", super::ui::escape(source)));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "monk_diamond_body_suppression",
        );
        input(
            out,
            "Actual Diamond Body suppression source",
            "diamond_body_source",
            "",
            "text",
        );
        checked(
            out,
            "Source is present (clear to remove this exact source)",
            "diamond_body_present",
            true,
        );
        out.push_str("<button>Record Diamond Body suppression</button></form></details>");
    }
    if d.level_in_class("Monk") >= 4 || !d.class_play.monk_ki_strike_suppressions.is_empty() {
        out.push_str("<details><summary>Ki Strike suppression</summary><p>Record the actual source affecting this supernatural ability. Removing one preserves other sources. Ki Strike's magic/lawful traits are DR bypass, not a weapon enhancement or an independent incorporeal-contact grant.</p>");
        for source in &d.class_play.monk_ki_strike_suppressions {
            out.push_str(&format!("<p>{}</p>", super::ui::escape(source)));
        }
        begin(out, id, d.class_play.revision, "monk_ki_suppression");
        input(
            out,
            "Actual Ki Strike suppression source",
            "ki_source",
            "",
            "text",
        );
        checked(
            out,
            "Source is present (clear to remove this exact source)",
            "ki_source_present",
            true,
        );
        out.push_str("<button>Record Ki Strike suppression</button></form></details>");
    }
    if d.level_in_class("Monk") >= 20
        && d.level_in_class("Spirit Shaman") >= 20
        && d.class_play
            .actors
            .get("self")
            .is_some_and(|actor| actor.creature_type.eq_ignore_ascii_case("humanoid"))
    {
        out.push_str("<details><summary>Magical-type capstone precedence</summary><p>Perfect Self and Spirit Who Walks conflict for this original humanoid. Record an actual table ruling before a type-restricted effect; no automatic official priority is assumed.</p>");
        for ruling in &d.class_play.magical_type_precedence {
            out.push_str(&format!(
                "<p>Second {}, {:?}, original type {}; source {}.</p>",
                ruling.seconds,
                ruling.priority,
                super::ui::escape(&ruling.original_type),
                super::ui::escape(&ruling.source)
            ));
        }
        begin(out, id, d.class_play.revision, "magical_type_precedence");
        out.push_str("<label>Actual ruling<select name=type_priority><option value=\"\">Choose the recorded ruling</option><option value=perfect_self>Perfect Self: outsider for magical effects</option><option value=spirit_who_walks>Spirit Who Walks: fey for magical effects</option></select></label>");
        input(
            out,
            "Actual table ruling source",
            "type_priority_source",
            "",
            "text",
        );
        checked(
            out,
            "This precedence has actually been adjudicated",
            "type_priority_confirmed",
            false,
        );
        out.push_str("<button>Record sourced type precedence</button></form></details>");
    }
    super::experience_forms::render(out, id, d);
    super::corruption_aura_forms::render(out, id, d);
    super::consumption_aura_forms::render(out, id, d);
    super::fate_aura_forms::render(out, id, d);
    super::sunder_forms::render(out, id, d);
    super::hinder_forms::render(out, id, d);
    super::sensory_ambush_forms::render(out, id, d);
    super::painful_strike_forms::render(out, id, d);
    super::shuriken_forms::render(out, id, d);
    super::weaken_heart_forms::render(out, id, d);
    super::ordinary_casting_forms::render(out, id, d);
    super::repose_forms::render(out, id, d);
    super::consumption_mantle_forms::render(out, id, d);
    super::pain_mantle_forms::render(out, id, d);
    super::fate_granted_forms::render(out, id, d);
    super::loyal_death_forms::render(out, id, d);
    if !d.class_play.knight_defeats.is_empty() {
        out.push_str("<details><summary>Knight: recorded HP defeat consequences</summary>");
        for (event, defeat) in &d.class_play.knight_defeats {
            out.push_str(&format!("<p>{}: source {}, HP {} to {}, second {}; challenge uses lost {}, daily Mettle reward {}. {}</p>",super::ui::escape(event),super::ui::escape(&defeat.attacker),defeat.before,defeat.after,defeat.seconds,defeat.lost_uses,defeat.gained_use,super::ui::escape(&defeat.source)));
        }
        for (event, defeat) in &d.class_play.knight_defeats {
            out.push_str(&format!(
                "<p>{}: original attack target {}.</p>",
                super::ui::escape(event),
                super::ui::escape(
                    defeat
                        .original_target
                        .as_deref()
                        .unwrap_or("Legacy record: original target was not captured")
                )
            ));
        }
        out.push_str("</details>");
    }
    super::magic_mantle_forms::render(out, id, d);
    super::native_powers_forms::render(out, id, d);
    out.push_str("<details><summary>Escape Artist: escape an entire grapple</summary>");
    begin(out, id, d.class_play.revision, "grapple_escape_skill");
    for (label, key, default, kind) in [
        ("Unique actual attempt ID", "event", "", "text"),
        ("Escape Artist d20", "die", "", "number"),
        ("Adjacent destination grid x", "x", "0", "number"),
        ("Adjacent destination grid y", "y", "0", "number"),
        (
            "Actual grapplers, complete opposing modifiers, terrain and reactions",
            "source",
            "",
            "text",
        ),
    ] {
        input(out, label, key, default, kind);
    }
    out.push_str("<p>Self's skill modifier is derived from the character. Include every current grappler exactly once. A nonholding opponent needs no roll. First break any pin on self and release any opponent self is pinning.</p>");
    for index in 0..16 {
        out.push_str(&format!(
            "<details><summary>Grappler {}</summary>",
            index + 1
        ));
        input(
            out,
            "Registered opponent actor ID",
            &format!("opponent_{index}_actor"),
            "",
            "text",
        );
        checked(
            out,
            "This opponent tries to hold self",
            &format!("opponent_{index}_holding"),
            false,
        );
        input(
            out,
            "Actual holding grapple d20",
            &format!("opponent_{index}_die"),
            "",
            "number",
        );
        input(
            out,
            "Complete holding grapple modifier",
            &format!("opponent_{index}_modifier"),
            "",
            "number",
        );
        input(out,"Actual tie-break d20 pairs, self/opponent (for example 8/8 12/7); leave blank unless exactly tied",&format!("opponent_{index}_rerolls"),"","text");
        out.push_str("</details>");
    }
    checked(
        out,
        "The adjacent destination is clear and terrain/reactions are resolved",
        "destination_clear",
        false,
    );
    checked(
        out,
        "The complete current grappler roster and all holding decisions are actual sourced facts",
        "actual_context",
        false,
    );
    checked(
        out,
        "Spend Freedom mantle focus to add its source class manifester level to this escape check",
        "spend_freedom_focus",
        false,
    );
    out.push_str("<label>Freedom source (focus expenditure only)<select name=freedom_class><option value=\"\">Use the sole acquired source</option><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
    out.push_str("<button>Spend standard action to escape grapple</button></form>");
    for (event, result) in &d.class_play.grapple_escapes {
        if result.request.spend_freedom_focus {
            out.push_str(&format!(
                "<p>Freedom mantle focus spent: +{} to this check.</p>",
                result.freedom_mantle
            ));
        }
        if let Some(source) = &result.freedom_source {
            out.push_str(&format!(
                "<p>Freedom source: {}, baseline ML {}. {}</p>",
                super::ui::escape(&source.class_id),
                source.manifester_level,
                super::ui::escape(&source.acquisition_source)
            ));
        }
        out.push_str(&format!("<p>{}: Escape Artist {} (modifier {}), escaped {}, released {} condition records at second {}. {}</p>",super::ui::escape(event),result.total,result.modifier,result.passed,result.released.len(),result.seconds,super::ui::escape(&result.request.source)));
        for (actor, total) in &result.opposed {
            out.push_str(&format!(
                "<p>Holding opponent {}: final Escape Artist {} vs grapple total {}.</p>",
                super::ui::escape(actor),
                result
                    .own_totals
                    .get(actor)
                    .copied()
                    .unwrap_or(result.total),
                total
            ));
        }
        for entry in &result.request.opponents {
            if !entry.rerolls.is_empty() {
                out.push_str(&format!(
                    "<p>{}: actual tie-break dice {:?} (self/opponent).</p>",
                    super::ui::escape(&entry.actor),
                    entry.rerolls
                ));
            }
        }
    }
    out.push_str("</details>");
    out.push_str("<details><summary>Feint target AC provenance</summary>");
    begin(out, id, d.class_play.revision, "feint_ac_provenance");
    input(
        out,
        "Registered feint target actor ID",
        "target",
        "",
        "text",
    );
    input(
        out,
        "Dodge AC already included in both normal/touch totals",
        "included_dodge",
        "0",
        "number",
    );
    input(
        out,
        "Actual complete AC component source",
        "source",
        "",
        "text",
    );
    checked(out,"Registered normal/touch totals contain this dodge contribution; separately derived temporary dodge effects are excluded","actual_complete_ac",false);
    out.push_str("<button>Record feint AC components</button></form></details>");
    let has_psionics = d.class_play.psionic_reserve.is_some()
        || d.class_play.psionic_focus.is_some()
        || d.class_levels().iter().any(|c| {
            [
                "Psion",
                "Psychic Warrior",
                "Wilder",
                "Soulknife",
                "Lurk",
                "Ardent",
                "Divine Mind",
                "Erudite",
            ]
            .iter()
            .any(|p| c.class_id.eq_ignore_ascii_case(p))
        })
        || d.abilities
            .iter()
            .any(|(_, f)| f.contains("Talent") || f.contains("Psionic"));
    if has_psionics {
        out.push_str("<details><summary>Actual psionic reserve and focus</summary>");
        if let Some(reserve) = &d.class_play.psionic_reserve {
            out.push_str(&format!(
                "<p>Actual shared reserve: {} power points, recorded at {}. {}</p>",
                reserve.available,
                reserve.seconds,
                super::ui::escape(&reserve.source)
            ));
        }
        out.push_str(&format!(
            "<p>Native psionic focus recorded: {}.</p>",
            d.class_play.psionic_focus.is_some()
        ));
        if let Some(focus) = &d.class_play.psionic_focus {
            out.push_str(&format!(
                "<p>Elements mantle choice for this focus: {:?}.</p>",
                focus.element
            ));
        }
        begin(out, id, d.class_play.revision, "psionic_reserve_record");
        input(
            out,
            "Actual remaining shared power points",
            "available",
            "0",
            "number",
        );
        input(
            out,
            "Actual reserve and prior spending/recovery evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "These power points actually remain; no recovery is requested",
            "actual_reserve",
            false,
        );
        out.push_str("<button>Record actual remaining reserve</button></form>");
        begin(out, id, d.class_play.revision, "psionic_focus_gain");
        out.push_str("<label>Elements mantle alignment at focus gain<select name=mantle_element><option value=\"\">No Elements mantle</option><option value=air>Air</option><option value=earth>Earth</option><option value=fire>Fire</option><option value=water>Water</option></select></label>");
        input(out, "Concentration d20", "die", "", "number");
        input(
            out,
            "Actual provoking meditation and distraction source",
            "source",
            "",
            "text",
        );
        checked(out,"Actual opportunity attacks and distractions are resolved and the full-round action is available","actual_context",false);
        out.push_str("<label>Optional pre-roll Fate granted ability<select name=fate_mantle_class><option value=\"\">Do not expend</option><option value=Ardent>Ardent Fate mantle</option><option value=\"Divine Mind\">Divine Mind Fate mantle</option></select></label><p>Requires an existing actual focus to spend and the current campaign day. Success creates a new focus; failure still spends the old focus and daily use. Clear any pending Repose declaration first.</p><button>Attempt psionic focus</button></form></details>");
    }
    if d.level_in_class("Divine Mind") > 0 {
        out.push_str("<details><summary>Divine Mind patron</summary>");
        let class_level = d.level_in_class("Divine Mind");
        if let Some(fall) = &d.class_play.divine_mind_fall {
            out.push_str(&format!("<p>Ex-Divine Mind since {}: {}. Class powers and advancement are unavailable pending appropriate atonement.</p>",fall.seconds,super::ui::escape(&fall.source)));
            begin(out, id, d.class_play.revision, "divine_mind_atonement");
            input(
                out,
                "Completed appropriate atonement source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Appropriate atonement was actually completed",
                "actual_completed_atonement",
                false,
            );
            out.push_str("<button>Record completed Divine Mind atonement</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "divine_mind_fall");
            input(
                out,
                "Actual gross violation of the deity's ethics",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "This was an actual gross violation",
                "actual_gross_violation",
                false,
            );
            out.push_str("<button>Record loss of Divine Mind abilities</button></form>");
        }
        if class_level >= 4 {
            begin(out, id, d.class_play.revision, "divine_mind_grace_baseline");
            input(
                out,
                "Divine Grace already included in each registered self save",
                "included",
                "0",
                "number",
            );
            input(
                out,
                "Actual registered complete-save source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "All three entered self saves include this same Divine Grace contribution once",
                "actual_total",
                false,
            );
            out.push_str("<button>Record Divine Grace save provenance</button></form>");
        }
        let (manifester, known, maximum) =
            pcgen_core::psionics::divine_mind_power_limits(class_level);
        out.push_str(&format!("<p>Base class power points: {}; Wild Talent reserve: 2. Base manifester level: {}; known-power capacity: {}; maximum power level: {}. Wisdom bonus points apply from class level 5 using the reduced manifester level. These capacities do not grant learned powers or represent remaining spendable points.</p>",pcgen_core::base_power_points("Divine Mind",class_level),manifester,known,maximum));
        if let Some(patron) = &d.divine_mind_patron {
            begin(out, id, d.class_play.revision, "divine_mind_power");
            input(
                out,
                "Acquired known-power slot (1–9)",
                "slot",
                "1",
                "number",
            );
            input(
                out,
                "Acquired mantle with a transcribed native power list",
                "mantle",
                "",
                "text",
            );
            input(
                out,
                "Native psionic power ID or exact name",
                "power",
                "",
                "text",
            );
            input(out, "Actual power acquisition source", "source", "", "text");
            out.push_str("<p>Fill acquired slots in order. Each slot uses the maximum power level available at its acquisition level, not the current higher-level maximum. Historical builds require advancement integration.</p><button>Record Divine Mind known power</button></form>");
            for (slot, power) in &d.divine_mind_powers {
                out.push_str(&format!(
                    "<p>Power slot {}: {} ({} level {}), acquisition class level {}. {}</p>",
                    slot,
                    super::ui::escape(&power.power),
                    super::ui::escape(&power.mantle),
                    power.power_level,
                    power.acquisition_class_level,
                    super::ui::escape(&power.source)
                ));
            }
            out.push_str(&format!("<p>Patron: {}; deity alignment {}; character alignment at selection {}; character level {}. Source: {}</p>",super::ui::escape(&patron.deity),super::ui::escape(&patron.deity_alignment),super::ui::escape(&patron.character_alignment),patron.character_level,super::ui::escape(&patron.source)));
        } else {
            begin(out, id, d.class_play.revision, "divine_mind_patron");
            input(out, "Native deity ID or name", "deity", "", "text");
            input(out, "Actual patron selection source", "source", "", "text");
            out.push_str("<p>Neither alignment axis may oppose the deity. This records a patron only; mantles and powers require separate acquisitions.</p><button>Record Divine Mind patron</button></form>");
        }
        if let Some(state) = &d.class_play.divine_mind_auras {
            out.push_str(&format!(
                "<p>Basic auras: {:?}; changed at {}; suppressed {}. {}</p>",
                state.active,
                state.seconds,
                d.class_play.divine_mind_aura_suppression.is_some(),
                super::ui::escape(&state.source)
            ));
        }
        begin(out, id, d.class_play.revision, "divine_mind_basic_auras");
        checked(
            out,
            "Elements aura (requires Elements mantle; emitter focus enables DR bypass)",
            "elements",
            false,
        );
        checked(
            out,
            "Light and Darkness aura (requires matching mantle)",
            "light_and_darkness",
            false,
        );
        checked(
            out,
            "Corruption and Madness aura (requires matching mantle)",
            "corruption_and_madness",
            false,
        );
        checked(
            out,
            "Destruction aura (requires matching mantle)",
            "destruction",
            false,
        );
        checked(out, "Fate aura (requires matching mantle)", "fate", false);
        checked(
            out,
            "Consumption aura (requires matching mantle)",
            "consumption",
            false,
        );
        for (label, key) in [
            ("Attack aura", "attack"),
            ("Defense aura", "defense"),
            ("Perception aura", "perception"),
            (
                "Conflict aura (requires acquired Conflict mantle)",
                "conflict",
            ),
            ("Time aura (requires acquired Time mantle)", "time"),
            ("Good aura (allied weapons; requires Good mantle)", "good"),
            ("Evil aura (allied weapons; requires Evil mantle)", "evil"),
            ("Magic aura (requires Magic mantle)", "magic"),
            ("Law aura (requires Law mantle)", "law"),
            ("Chaos aura (requires Chaos mantle)", "chaos"),
            (
                "Guardian aura (allies; requires Guardian mantle and native focus)",
                "guardian",
            ),
            ("Knowledge aura (requires Knowledge mantle)", "knowledge"),
            ("Deception aura (requires Deception mantle)", "deception"),
            (
                "Pain and Suffering aura (requires matching mantle)",
                "pain_and_suffering",
            ),
            (
                "Physical Power aura (requires matching mantle)",
                "physical_power",
            ),
            ("Freedom aura (requires Freedom mantle)", "freedom"),
            ("Life aura (allies; requires Life mantle)", "life"),
            (
                "Mental Power aura (requires matching mantle)",
                "mental_power",
            ),
            (
                "Communication aura (requires matching mantle)",
                "communication",
            ),
            ("Death aura (requires Death mantle)", "death"),
            ("The Planes aura (requires matching mantle)", "the_planes"),
            ("Justice aura (requires Justice mantle)", "justice"),
            ("Energy aura (requires Energy mantle)", "energy"),
            (
                "Creation aura (all constructs; requires Creation mantle)",
                "creation",
            ),
            (
                "Natural World aura (all animals, plants and fey; requires matching mantle)",
                "natural_world",
            ),
            ("Repose aura (requires Repose mantle and focus)", "repose"),
            ("Force aura (requires Force mantle)", "force"),
        ] {
            checked(out, label, key, false);
        }
        out.push_str("<label>Actual change method<select name=method><option value=begin_meditation>Begin a native meditation hour</option><option value=meditation>Complete the ongoing native meditation</option><option value=standard>Standard action (level 8)</option><option value=move>Move action (level 14)</option><option value=swift>Swift action (level 18)</option></select></label>");
        out.push_str("<p>Meditation completion uses its recorded start and original aura choices. Re-select those same choices and confirm actual uninterrupted meditation; a manually supplied past timestamp cannot replace a native session.</p>");
        input(
            out,
            "Actual action or uninterrupted meditation source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Actual uninterrupted meditation or available action and circumstances are confirmed",
            "actual_context",
            false,
        );
        out.push_str("<label>Energy type when Energy aura takes effect<select name=activation_energy><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option></select></label><p>This choice is saved together with activation. Beginning meditation does not activate or change the energy type.</p>");
        out.push_str("<label>Elements subtype when Elements aura takes effect<select name=activation_element><option value=air>Air</option><option value=earth>Earth</option><option value=fire>Fire</option><option value=water>Water</option></select></label><p>This aura alignment is independent of the granted ability's element chosen when gaining focus.</p>");
        out.push_str("<button>Change supported psychic auras</button></form>");
        if let Some(aura) = &d.class_play.divine_mind_auras {
            if let Some(element) = aura.element {
                out.push_str(&format!("<p>Elements aura alignment: {element:?}. Current emitter focus is required for attack DR bypass. {}</p>",super::ui::escape(aura.element_source.as_deref().unwrap_or(""))));
            }
        }
        begin(out, id, d.class_play.revision, "divine_mind_energy");
        out.push_str("<label>Energy type at aura activation<select name=energy_type><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option></select></label>");
        input(out, "Actual energy choice source", "source", "", "text");
        checked(
            out,
            "This choice occurs at the current Energy aura's activation",
            "actual_activation",
            false,
        );
        out.push_str("<p>Select once at the activation second. A new type requires another legal aura activation.</p><button>Select Energy aura type</button></form>");
        if let Some(aura) = &d.class_play.divine_mind_auras {
            if let Some(energy) = aura.energy {
                out.push_str(&format!(
                    "<p>Energy aura choice: {:?}. {}</p>",
                    energy,
                    super::ui::escape(
                        aura.energy_source
                            .as_deref()
                            .unwrap_or("Legacy choice without source")
                    )
                ));
            }
        }
        for session in &d.class_play.divine_mind_aura_meditations {
            // Session history is separate from continuous recipient exposure.
            out.push_str(&format!(
                "<p>Aura meditation {:?}: started {}, ready {}, completed {:?}; {}. Source: {}</p>",
                session.auras,
                session.started,
                session.ready,
                session.completed,
                session
                    .interrupted
                    .as_ref()
                    .map(|(seconds, source)| format!(
                        "Interrupted at {seconds}: {}",
                        super::ui::escape(source)
                    ))
                    .unwrap_or_else(|| "Not interrupted".into()),
                super::ui::escape(&session.source)
            ));
        }
        if d.class_play
            .divine_mind_aura_meditations
            .last()
            .is_some_and(|session| session.completed.is_none() && session.interrupted.is_none())
        {
            begin(
                out,
                id,
                d.class_play.revision,
                "divine_mind_aura_meditation_abandon",
            );
            input(out, "Actual abandonment source", "source", "", "text");
            out.push_str("<button>Abandon aura meditation</button></form>");
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_aura_suppression",
        );
        checked(out, "Aura is actually suppressed", "suppressed", false);
        input(
            out,
            "Suppression or restoration source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Record aura suppression state</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_ally_weapon_attack",
        );
        for (label, key, default, kind) in [
            ("Unique ally attack event", "event", "", "text"),
            (
                "Allied attacker actor ID (not self)",
                "attacker",
                "",
                "text",
            ),
            ("Defender actor ID", "target", "", "text"),
            ("Actual attack d20", "die", "", "number"),
            (
                "Complete attack bonus before aura adjustment",
                "attack_bonus",
                "",
                "number",
            ),
            (
                "Complete AC before aura adjustment",
                "armor_class",
                "",
                "number",
            ),
            (
                "Attack morale already included in attack bonus",
                "included_attack_morale",
                "0",
                "number",
            ),
            (
                "Highest other current attack morale",
                "other_attack_morale",
                "0",
                "number",
            ),
            (
                "Defense morale already included in AC",
                "included_defense_morale",
                "0",
                "number",
            ),
            (
                "Highest other current defense morale",
                "other_defense_morale",
                "0",
                "number",
            ),
            (
                "Damage morale already included, before critical multiplication",
                "included_damage_morale",
                "0",
                "number",
            ),
            (
                "Highest other current damage morale",
                "other_damage_morale",
                "0",
                "number",
            ),
            (
                "Actual confirmed critical multiplier (1 for ordinary hit)",
                "critical_multiplier",
                "1",
                "number",
            ),
            (
                "Actual attack, defense and morale provenance",
                "source",
                "",
                "text",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        input(
            out,
            "Justice aura already included in complete attack bonus",
            "included_justice_bonus",
            "0",
            "number",
        );
        input(
            out,
            "Pain aura damage already included, before critical multiplication (0 or 1)",
            "included_pain_bonus",
            "0",
            "number",
        );
        out.push_str("<label>Weapon delivery<select name=weapon_source><option value=melee>Melee</option><option value=ranged>Ranged</option></select></label>");
        for (label, key) in [
            ("Bludgeoning", "bludgeoning"),
            ("Piercing", "piercing"),
            ("Slashing", "slashing"),
        ] {
            checked(out, label, key, false);
        }
        checked(out,"Actual action, reach, concealment, critical confirmation and complete morale provenance are resolved","actual_context",false);
        checked(
            out,
            "Actual wielded weapon, not natural or unarmed (eligible for Energy aura)",
            "wielded_weapon",
            false,
        );
        out.push_str("<p>Later weapon damage inputs must exclude the separately saved Energy aura packet.</p>");
        out.push_str("<p>On a hit, use the same event ID for reactions and damage. Enter complete damage including its originally included morale; the frozen replacement is applied once before DR.</p><button>Resolve allied weapon attack with current aura morale</button></form>");
        for (event, record) in &d.class_play.divine_mind_ally_attacks {
            if let Some((energy, amount)) = record.energy {
                out.push_str(&format!(
                    "<p>{}: frozen Energy aura {:?} +{}, before energy defenses.</p>",
                    super::ui::escape(event),
                    energy,
                    amount
                ));
            }
            out.push_str(&format!(
                "<p>{}: {} vs {}; attack {} vs AC {}, hit {}; frozen damage adjustment {}. {}</p>",
                super::ui::escape(event),
                super::ui::escape(&record.attacker),
                super::ui::escape(&record.target),
                record.attack_total,
                record.armor_class,
                record.hit,
                record.damage_adjustment,
                super::ui::escape(&record.source)
            ));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "communication_rushed_diplomacy",
        );
        for (label, key, default, kind) in [
            ("Unique rushed interaction ID", "event", "", "text"),
            ("Registered interlocutor actor ID", "target", "", "text"),
            ("Diplomacy d20", "die", "", "number"),
            (
                "Interlocutor languages, comma-separated",
                "target_languages",
                "",
                "text",
            ),
            (
                "Actual conversation and renewed-attempt permission source",
                "source",
                "",
                "text",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        out.push_str("<label>Actual initial attitude<select name=initial><option value=hostile>Hostile</option><option value=unfriendly>Unfriendly</option><option value=indifferent>Indifferent</option><option value=friendly>Friendly</option><option value=helpful>Helpful</option></select></label>");
        checked(
            out,
            "Both participants can actually hear this conversation",
            "audible",
            false,
        );
        checked(
            out,
            "The real interaction and any repeat-attempt permission are established",
            "actual_context",
            false,
        );
        out.push_str("<button>Spend full-round action on rushed Diplomacy</button></form>");
        for result in d.class_play.rushed_diplomacy.values() {
            out.push_str(&format!(
                "<p>{}: Diplomacy {}, {:?} to {:?}. {}</p>",
                super::ui::escape(&result.event),
                result.total,
                result.initial,
                result.result,
                super::ui::escape(&result.source)
            ));
        }
        begin(out, id, d.class_play.revision, "physical_power_mantle");
        out.push_str("<label>Physical Power ability<select name=physical_ability><option value=strength>Strength</option><option value=dexterity>Dexterity</option><option value=constitution>Constitution</option></select></label>");
        input(
            out,
            "Actual free-action circumstances",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Actual own-turn free action and psionic focus are available",
            "actual_action",
            false,
        );
        out.push_str("<button>Spend focus for one-round +2 ability bonus</button></form>");
        for effect in &d.class_play.physical_power_boosts {
            out.push_str(&format!("<p>Physical Power {} +2: {} through {}, before own turn {}; ended {:?}; actual HP contribution {}. {}</p>",effect.ability.key(),effect.started,effect.expires,effect.expires_before_turn,effect.ended,effect.hp_bonus,super::ui::escape(&effect.source)));
        }
        if d.class_play.divine_mind_sense.is_none() {
            begin(out, id, d.class_play.revision, "divine_mind_sense");
            out.push_str("<label>Light and Darkness acquisition choice<select name=sense_choice><option value=low_light_vision>Low-light vision</option><option value=darkvision>Darkvision 60 feet</option><option value=double_low_light_vision>Double existing low-light vision (requires both senses)</option><option value=extend_darkvision>Extend existing darkvision 30 feet (requires both senses)</option></select></label>");
            input(
                out,
                "Actual mantle acquisition source",
                "source",
                "",
                "text",
            );
            out.push_str("<button>Record mantle sense choice</button></form>");
        }
        if let Some(record) = &d.class_play.divine_mind_sense {
            out.push_str(&format!("<p>Light and Darkness {:?}, selected at character level {}; baseline low-light multiplier {}, darkvision {} feet. {}</p>",record.choice,record.character_level,record.low_light_multiplier,record.darkvision_feet,super::ui::escape(&record.source)));
            if let Some(acquisition) = &d.class_play.divine_mind_sense_acquisition {
                out.push_str(&format!("<p>Original Divine Mind mantle slot {}, patron {}, acquired at character level {}. {}</p>",acquisition.slot,super::ui::escape(&acquisition.mantle.deity),acquisition.mantle.character_level,super::ui::escape(&acquisition.mantle.source)));
            } else {
                out.push_str("<p>Legacy sense choice: original mantle acquisition provenance was not captured. No source has been reconstructed.</p>");
            }
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_sense_visibility",
        );
        input(out, "Observed target actor ID", "target", "", "text");
        input(
            out,
            "Radial light source actor or object ID (blank for no light)",
            "light_source",
            "",
            "text",
        );
        input(
            out,
            "Bright radius for ordinary vision, feet",
            "bright",
            "0",
            "number",
        );
        input(
            out,
            "Shadowy outer radius for ordinary vision, feet",
            "shadowy",
            "0",
            "number",
        );
        checked(out, "Target is invisible", "invisible", false);
        checked(
            out,
            "Target is otherwise visible; hiding, light path and other obstructions are resolved",
            "otherwise_visible",
            false,
        );
        input(
            out,
            "Actual ordinary illumination and visibility source",
            "source",
            "",
            "text",
        );
        out.push_str("<p>For ordinary light only; magical darkness requires its specific effect rules. This observation reports illumination concealment without replacing an attack's concealment input.</p><button>Resolve mantle vision observation</button></form>");
        begin(out, id, d.class_play.revision, "energy_mantle_resistance");
        out.push_str("<label>Granting Energy mantle class<select name=energy_class><option value=\"\">Use the sole acquired source</option><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
        out.push_str("<label>Energy mantle resistance type<select name=energy_type><option value=acid>Acid</option><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option><option value=sonic>Sonic</option></select></label>");
        input(out, "Actual mantle use source", "source", "", "text");
        checked(
            out,
            "Actual standard action and native focus are available",
            "actual_action",
            false,
        );
        out.push_str("<button>Spend focus and standard action for resistance</button></form>");
        for effect in &d.class_play.energy_mantle_resistance {
            out.push_str(&format!(
                "<p>Energy mantle {:?} resistance {}: {} through {}. {}</p>",
                effect.energy,
                effect.amount,
                effect.started,
                effect.expires,
                super::ui::escape(&effect.source)
            ));
        }
        begin(out, id, d.class_play.revision, "divine_mind_force");
        input(out, "Actual Force aura action source", "source", "", "text");
        checked(
            out,
            "An actual move action and native focus are available",
            "actual_action",
            false,
        );
        out.push_str("<button>Spend move action and focus for Force aura</button></form>");
        for grant in &d.class_play.divine_mind_force_grants {
            out.push_str(&format!(
                "<p>Force grant at second {}, emitter turn {}. {}</p>",
                grant.seconds,
                grant.turn,
                super::ui::escape(&grant.source)
            ));
            for (actor, used) in &grant.recipients {
                out.push_str(&format!(
                    "<p>{}: next attack consumed at {:?}.</p>",
                    super::ui::escape(actor),
                    used
                ));
            }
        }
        begin(out, id, d.class_play.revision, "divine_mind_aura_healing");
        out.push_str("<label>Healing aura<select name=healing_aura><option value=creation>Creation (constructs)</option><option value=natural_world>Natural World (animals, plants, fey)</option></select></label>");
        input(
            out,
            "Recipient actor ID, any allegiance",
            "target",
            "",
            "text",
        );
        input(
            out,
            "Continuous exposure began at actual second",
            "started",
            "",
            "number",
        );
        input(
            out,
            "Actual uninterrupted exposure and injury history source",
            "source",
            "",
            "text",
        );
        checked(out,"Eligibility and exposure remained continuous; no intervening injury, healing or change needs earlier event resolution","actual_continuous",false);
        out.push_str("<button>Resolve elapsed aura healing</button></form>");
        for record in &d.class_play.divine_mind_aura_healing {
            out.push_str(&format!(
                "<p>{:?}: {} settled {} through {}, {} one-point intervals. {}</p>",
                record.aura,
                super::ui::escape(&record.target),
                record.started,
                record.through,
                record.points,
                super::ui::escape(&record.source)
            ));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_ally_perception",
        );
        for (label, key, default, kind) in [
            ("Unique perception check event", "event", "", "text"),
            ("Allied checking actor ID (not self)", "actor", "", "text"),
            ("Actual d20", "die", "", "number"),
            (
                "Complete current modifier before morale adjustment",
                "modifier",
                "",
                "number",
            ),
            (
                "Morale already included in modifier",
                "included_morale",
                "0",
                "number",
            ),
            (
                "Highest other current morale bonus",
                "other_morale",
                "0",
                "number",
            ),
            (
                "Actual fixed DC (optional; blank for initiative)",
                "dc",
                "",
                "number",
            ),
            ("Actual check and modifier source", "source", "", "text"),
        ] {
            input(out, label, key, default, kind);
        }
        out.push_str("<label>Check<select name=check_kind><option value=initiative>Initiative</option><option value=listen>Listen</option><option value=spot>Spot</option></select></label>");
        input(
            out,
            "Time-aura initiative bonus already included (0–2; zero for Listen/Spot)",
            "included_time_bonus",
            "0",
            "number",
        );
        checked(
            out,
            "This actual ordinary-sense check and all other modifier circumstances are resolved",
            "actual_context",
            false,
        );
        out.push_str("<button>Resolve allied perception check</button></form>");
        for (event, result) in &d.class_play.divine_mind_perception_checks {
            out.push_str(&format!("<p>{}: {} {:?}, total {}, DC {:?}, passed {:?}; ordinary sensory failure {}. {}</p>",super::ui::escape(event),super::ui::escape(&result.actor),result.kind,result.total,result.dc,result.passed,result.sensory_failure,super::ui::escape(&result.source)));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_time_save_baseline",
        );
        input(out, "Registered recipient actor ID", "target", "", "text");
        input(
            out,
            "Time aura bonus already included in registered Reflex total (0 or 1)",
            "included",
            "0",
            "number",
        );
        input(out, "Actual complete-save provenance", "source", "", "text");
        checked(
            out,
            "This is the contribution in the currently registered complete Reflex total",
            "actual_total",
            false,
        );
        out.push_str("<button>Record Time-aura Reflex provenance</button></form>");
        begin(out, id, d.class_play.revision, "time_mantle_delay_weapon");
        input(
            out,
            "Current direct incoming weapon hit ID on self",
            "hit",
            "",
            "text",
        );
        input(
            out,
            "Actual unsuppressed damaging trigger source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Actual unsuppressed Time mantle and damaging attack trigger are confirmed",
            "actual_context",
            false,
        );
        out.push_str("<p>Requires native focus, a tracked immediate action, the unused daily ability, living self and no temporary HP at impact. Resolve the bound hit's original defenses and damage before advancing time.</p><button>Delay this weapon damage using Time mantle</button></form>");
        for (hit, record) in &d.class_play.time_mantle_damage {
            if let Some(declaration) = &record.deferred_survival {
                out.push_str(&format!("<p>Original survival declaration deferred with hit {} from second {}. Source {}. Original order {:?}; renew intact-body evidence and settlement ordering at the deadline. No survival use has been spent by deferring this choice.</p>",super::ui::escape(hit),declaration.seconds,super::ui::escape(&declaration.source),declaration.challenge_order));
            }
            out.push_str(&format!("<p>Time delayed hit {}: activated {}, due {}, final damage {:?}, settled {:?}. {}</p>",super::ui::escape(hit),record.activated,record.due,record.damage,record.resolved,super::ui::escape(&record.source)));
            if let Some(original) = &record.original_attack {
                out.push_str(&format!("<p>Original attack: {} against {}; registered {:?}. Original Knight {}, lawful {}, Fighting Challenge {}, Test of Mettle {}, prior Mettle reward {}.</p>",super::ui::escape(&original.attacker),super::ui::escape(&original.target),original.registered_seconds,original.knight_level,original.lawful_knight,original.fighting_challenge,original.test_of_mettle,original.mettle_reward_used));
            }
            if let Some(settlement) = &record.knight_settlement {
                out.push_str(&format!(
                    "<p>Delayed Knight defeat: HP {} to {}, second {}, eligibility {:?}.</p>",
                    settlement.before, settlement.after, settlement.seconds, settlement.status
                ));
                if let Some(context) = &settlement.context {
                    out.push_str(&format!("<p>Settlement eligibility before challenge consequences: Knight {}, lawful {}, Fighting Challenge {}, Test of Mettle {}, prior Mettle reward {}.</p>",context.knight_level,context.lawful_knight,context.fighting_challenge,context.test_of_mettle,context.mettle_reward_used));
                }
                if let Some(resolution) = &settlement.resolution {
                    out.push_str(&format!("<p>Resource-only {:?} ruling: uses lost {}, reward {}, second {}; source {}.</p>",resolution.choice,resolution.lost_uses,resolution.gained_use,resolution.seconds,super::ui::escape(&resolution.source)));
                } else if settlement.status
                    != pcgen_core::magic::TimeKnightSettlementStatus::MatchingContext
                {
                    out.push_str("<p>Challenge resource loss/reward remains unresolved. Applied HP damage is already settled and must not be replayed to resolve this source interaction.</p>");
                }
                if settlement.status
                    == pcgen_core::magic::TimeKnightSettlementStatus::ChangedContext
                    && settlement.resolution.is_none()
                    && settlement.seconds == d.class_play.encounter.seconds
                {
                    begin(out, id, d.class_play.revision, "time_knight_reconcile");
                    input(out, "Delayed hit ID", "hit", hit, "text");
                    input(
                        out,
                        "Eligibility ruling: impact or settlement",
                        "choice",
                        "",
                        "text",
                    );
                    input(
                        out,
                        "Actual source for the timing ruling",
                        "source",
                        "",
                        "text",
                    );
                    checked(
                        out,
                        "This timing interpretation was actually adjudicated",
                        "actual_ruling",
                        false,
                    );
                    out.push_str("<button>Settle challenge resources only</button></form>");
                }
            }
            if record.damage.is_some() && record.resolved.is_none() {
                if d.level_in_class("Knight") >= 20 && record.due == d.class_play.encounter.seconds
                {
                    begin(out, id, d.class_play.revision, "loyal_death_time");
                    input(out, "Original delayed hit", "hit", hit, "text");
                    input(
                        out,
                        "Actual intact-body survival source",
                        "source",
                        "",
                        "text",
                    );
                    checked(
                        out,
                        "Body actually intact at delayed injury",
                        "body_intact",
                        false,
                    );
                    out.push_str(
                        "<button>Declare Loyal Beyond Death for due damage</button></form>",
                    );
                }
                begin(out, id, d.class_play.revision, "time_mantle_damage_resolve");
                out.push_str(&format!(
                    "<input type=hidden name=hit value=\"{}\">",
                    super::ui::escape(hit)
                ));
                out.push_str("<button>Apply due frozen damage once</button></form>");
            }
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_source_alignment",
        );
        input(
            out,
            "Actual source creature actor ID (not self)",
            "actor",
            "",
            "text",
        );
        input(
            out,
            "Actual source creature alignment",
            "alignment",
            "",
            "text",
        );
        input(out, "Alignment evidence", "source", "", "text");
        checked(
            out,
            "This is the actual source creature's current alignment",
            "actual",
            false,
        );
        out.push_str("<button>Record source alignment for Law/Chaos saves</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_resistance_baseline",
        );
        input(out, "Recipient actor ID", "target", "", "text");
        for (label, key) in [
            ("Resistance already included in Fortitude", "fortitude"),
            ("Resistance already included in Reflex", "reflex"),
            ("Resistance already included in Will", "will"),
        ] {
            input(out, label, key, "0", "number");
        }
        input(
            out,
            "Actual complete-save resistance provenance",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Entered complete saves exclude conditional Law/Chaos aura bonuses",
            "conditional_excluded",
            false,
        );
        out.push_str("<button>Record included resistance components</button></form>");
        begin(out, id, d.class_play.revision, "divine_mind_knowledge");
        for (label, key, default, kind) in [
            (
                "Stable actual lore-question identity",
                "question",
                "",
                "text",
            ),
            ("Checking actor ID (self or ally)", "actor", "self", "text"),
            ("Native Knowledge subskill name", "skill", "", "text"),
            ("Actual d20", "die", "", "number"),
            ("Actual question DC", "dc", "10", "number"),
            (
                "Ally's actual skill ranks (self uses native ranks)",
                "actual_ranks",
                "0",
                "number",
            ),
            (
                "Ally's complete modifier (self uses native calculation)",
                "modifier",
                "0",
                "number",
            ),
            (
                "This Knowledge aura already included in ally modifier",
                "included_aura",
                "0",
                "number",
            ),
            (
                "Question, DC and actual modifier provenance",
                "source",
                "",
                "text",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        checked(
            out,
            "Spend self Knowledge mantle focus for +5 on this one check (loses focused training)",
            "spend_knowledge_focus",
            false,
        );
        super::fate_granted_forms::knowledge_choice(out);
        checked(out,"Question identity, DC, actual ally ranks/modifiers and ordinary check circumstances are confirmed","actual_context",false);
        out.push_str("<p>Untrained checks cannot attempt DC above 10 unless self retains the focused Knowledge mantle training grant. Spending focus removes that training benefit; the +5 does not grant ranks. The aura alone does not grant training. A recorded question cannot be retried by the same creature in the same field; use stable actual question identities.</p><button>Resolve Knowledge question</button></form>");
        for result in d.class_play.divine_mind_knowledge_checks.values() {
            out.push_str(&format!(
                "<p>{}: {} {}, total {} vs DC {}, passed {}. {}</p>",
                super::ui::escape(&result.question),
                super::ui::escape(&result.actor),
                super::ui::escape(&result.skill),
                result.total,
                result.dc,
                result.passed,
                super::ui::escape(&result.source)
            ));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "divine_mind_deception_feint",
        );
        input(
            out,
            "Feint action: standard, move or swift (blank uses fastest granted)",
            "feint_action",
            "",
            "text",
        );
        input(out, "Target actor ID", "target", "", "text");
        input(out, "Bluff d20", "die", "", "number");
        input(out, "Target Sense Motive d20", "opposed_die", "", "number");
        checked(
            out,
            "Spend native psionic focus to feint as a move action",
            "spend_focus",
            false,
        );
        input(out, "Actual feint context source", "source", "", "text");
        checked(
            out,
            "Actual target defenses, skill circumstances and action availability are established",
            "actual_context",
            false,
        );
        out.push_str("<button>Resolve Deception-aura feint</button></form>");
        begin(out, id, d.class_play.revision, "physical_power_check");
        for (label, key, default, kind) in [
            ("Unique actual opposed event", "event", "", "text"),
            ("Checking actor ID", "actor", "self", "text"),
            ("Opponent actor ID", "opponent", "", "text"),
            ("Actual d20", "die", "", "number"),
            ("Opponent d20", "opposed_die", "", "number"),
            ("Complete check modifier", "modifier", "0", "number"),
            (
                "Complete opponent modifier",
                "opposing_modifier",
                "0",
                "number",
            ),
            (
                "Physical Power already included",
                "included_aura",
                "0",
                "number",
            ),
            (
                "Actual Strength score (opposed Strength ties)",
                "strength",
                "10",
                "number",
            ),
            (
                "Opponent Strength score",
                "opposing_strength",
                "10",
                "number",
            ),
            ("Actual check and physical context", "source", "", "text"),
        ] {
            input(out, label, key, default, kind);
        }
        checked(
            out,
            "This is an opposed Strength check to resist a bull rush",
            "resist_bull_rush",
            false,
        );
        input(
            out,
            "Elements earth bonus already included (0 or 4)",
            "included_earth",
            "0",
            "number",
        );
        checked(
            out,
            "Use Escape Artist against grapple (not a grapple/Strength check)",
            "escape_artist",
            false,
        );
        checked(
            out,
            "Spend self Freedom mantle focus on this actual grapple resistance/escape roll",
            "spend_freedom_focus",
            false,
        );
        out.push_str("<label>Freedom source (focus expenditure only)<select name=freedom_class><option value=\"\">Use the sole acquired source</option><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
        checked(out,"Spend self's standard action to break a pin sourced to the opponent actor ID; success still leaves self grappling","execute_pin_escape",false);
        out.push_str("<p>Native pin escape derives self's Escape Artist total from the character, including armor check penalty and current Freedom once. The entered own modifier and included Freedom are used only in check-only mode. The opponent's complete grapple modifier still requires actual source evidence.</p>");
        checked(
            out,
            "This check resists or escapes a grapple",
            "resist_or_escape",
            false,
        );
        input(
            out,
            "Freedom bonus already included (grapple resistance/escape or Escape Artist)",
            "included_freedom",
            "0",
            "number",
        );
        checked(
            out,
            "This is a grapple check (otherwise opposed Strength)",
            "grapple",
            false,
        );
        checked(out,"Physical prerequisites, action availability and current complete modifiers are resolved","actual_context",false);
        out.push_str("<button>Resolve opposed Physical Power check</button></form>");
        begin(out, id, d.class_play.revision, "aura_mindlink_exchange");
        for (label, key) in [
            ("Unique in-game exchange ID", "event"),
            ("Sender actor ID", "sender"),
            ("Recipient actor ID", "recipient"),
            ("Actual in-game telepathic message", "message"),
            ("Actual exchange source", "source"),
        ] {
            input(out, label, key, "", "text");
        }
        checked(
            out,
            "This communication actually occurs between the in-game participants",
            "actual_exchange",
            false,
        );
        out.push_str("<button>Record in-game mindlink exchange</button></form>");
        for (event, exchange) in &d.class_play.aura_mindlink_exchanges {
            out.push_str(&format!(
                "<p>{}: {} to {} at {}: {}. {}</p>",
                super::ui::escape(event),
                super::ui::escape(&exchange.sender),
                super::ui::escape(&exchange.recipient),
                exchange.seconds,
                super::ui::escape(&exchange.message),
                super::ui::escape(&exchange.source)
            ));
        }
        begin(out, id, d.class_play.revision, "death_aura_observe");
        for (label, key) in [
            ("Unique actual observation", "event"),
            ("Observer actor ID", "observer"),
            ("Known target creature actor ID", "target"),
            ("Actual observation and underlying body/HP source", "source"),
        ] {
            input(out, label, key, "", "text");
        }
        checked(
            out,
            "This is an actual known registered target; observation circumstances are established",
            "actual_target",
            false,
        );
        out.push_str("<button>Observe creature state through Death aura</button></form>");
        for (event, result) in &d.class_play.death_aura_observations {
            out.push_str(&format!(
                "<p>{}: {} observes {} at {}: {}. {}</p>",
                super::ui::escape(event),
                super::ui::escape(&result.observer),
                super::ui::escape(&result.target),
                result.seconds,
                super::ui::escape(&result.condition),
                super::ui::escape(&result.source)
            ));
        }
        begin(out, id, d.class_play.revision, "planar_aura_pinpoint");
        input(out, "Unique actual scan event", "event", "", "text");
        input(out, "Actual creature actor ID", "target", "", "text");
        input(out, "Actual creature and scan source", "source", "", "text");
        checked(
            out,
            "This is an actual registered creature in the scene",
            "actual_creature",
            false,
        );
        out.push_str("<button>Pinpoint outsider or extraplanar creature</button></form>");
        for (event, result) in &d.class_play.planar_aura_locations {
            out.push_str(&format!(
                "<p>{}: {} at ({}, {}) at second {}. {}</p>",
                super::ui::escape(event),
                super::ui::escape(&result.target),
                result.x,
                result.y,
                result.seconds,
                super::ui::escape(&result.source)
            ));
        }
        for (event, result) in &d.class_play.physical_power_checks {
            if result.request.spend_freedom_focus {
                out.push_str(&format!(
                    "<p>Freedom mantle focus spent: +{} to this check.</p>",
                    result.freedom_mantle
                ));
            }
            out.push_str(&format!("<p>{}: {} vs {}, Escape Artist {}, total {} vs {}, passed {}; Physical Power {}, Freedom {}. {}</p>",super::ui::escape(event),super::ui::escape(&result.request.actor),super::ui::escape(&result.request.opponent),result.request.escape_artist,result.total,result.opposed,result.passed,result.aura,result.freedom,super::ui::escape(&result.request.source)));
        }
        for (slot, record) in &d.divine_mind_mantles {
            out.push_str(&format!(
                "<p>Class-level {} mantle: {}; patron {}; recorded at character level {}. {}</p>",
                slot,
                super::ui::escape(&record.mantle),
                super::ui::escape(&record.deity),
                record.character_level,
                super::ui::escape(&record.source)
            ));
        }
        if d.divine_mind_patron.is_some() {
            begin(out, id, d.class_play.revision, "divine_mind_mantle");
            out.push_str("<label>Acquired mantle slot<select name=slot>");
            for slot in [1, 6, 12] {
                if class_level >= slot && !d.divine_mind_mantles.contains_key(&slot) {
                    out.push_str(&format!("<option value={slot}>{slot}</option>"));
                }
            }
            out.push_str("</select></label>");
            input(
                out,
                "Mantle assigned to this deity in CPsi Table 1–4",
                "mantle",
                "",
                "text",
            );
            input(
                out,
                "Actual mantle acquisition source",
                "source",
                "",
                "text",
            );
            out.push_str("<p>A mantle selection does not itself learn powers or activate an aura.</p><button>Record distinct mantle</button></form>");
        }
        out.push_str("</details>");
    }
    super::spellbook_learning_forms::render(out, id, d);
    super::favored_spirits_forms::render(out, id, d);
    super::paladin_detection_forms::render(out, id, d);
    super::samurai_forms::render(out, id, d);
    super::hexblade_forms::render(out, id, d, engine);
    super::spirit_shaman_forms::render(out, id, d);
    super::spirit_detection_forms::render(out, id, d);
    super::spirit_blessing_forms::render(out, id, d);
    out.push_str("<details><summary>Melee against an incorporeal target</summary><p>Queue a separate percentile for an ordinary magical melee weapon. Incorporeal damage-ignore is separate from concealment and Blind-Fight. Ghost Strike, active Ghost Warrior ghost touch and Weaken Spirits remove the relevant defense without requiring an unnecessary roll.</p>");
    begin(out, id, d.class_play.revision, "incorporeal_melee_queue");
    input(out, "Registered incorporeal target", "target", "", "text");
    input(out, "Damage-ignore percentile (1–100)", "die", "", "number");
    out.push_str("<button>Queue for next melee attack</button></form>");
    begin(out, id, d.class_play.revision, "incorporeal_melee_clear");
    out.push_str("<button>Clear pending percentile</button></form></details>");
    if let Some(designation) = &d.class_play.familiar_touch_designation {
        out.push_str(&format!("<p>Touch casting {} was assigned to familiar {} at {}. The master cannot also deliver it. Willing and ordinary corporeal unwilling delivery use the held-touch form with actual external action evidence; exceptional defenses and full turn tracking remain incomplete.</p>",super::ui::escape(&designation.casting),super::ui::escape(&designation.familiar),designation.seconds));
        if let Some(reason) = &designation.unavailable {
            out.push_str(&format!("<p>Current delivery unavailable: {}. Held spell data is retained; no transfer back to the master is inferred.</p>",super::ui::escape(reason)));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "familiar_touch_object_contact",
        );
        input(
            out,
            "Registered ineligible object actor ID",
            "object",
            "",
            "text",
        );
        input(out, "Unique actual contact event ID", "event", "", "text");
        input(out, "Physical contact source", "source", "", "text");
        checked(
            out,
            "The designated familiar actually contacted this object incidentally",
            "actual_contact",
            false,
        );
        out.push_str("<label>Familiar-to-object physical path<select name=physical_path><option value=clear>Clear</option><option value=obscured>Obscured but physically clear</option><option value=blocked>Blocked</option></select></label><p>Only spells verified not to affect objects use this path. One touch is consumed; no object effect, movement or action is granted.</p><button>Record familiar incidental object contact</button></form>");
    }
    for (casting, session) in &d.class_play.augment_familiar_sessions {
        out.push_str(&format!("<details><summary>Augment Familiar: {}</summary><p>Target: {}. Concentration through {}; tail length {} seconds; tail expiry {:?}. DR 5/magic, typed enhancement/resistance bonuses and native injury checks are connected. Familiar attacks/HP and other distractions still require integration.</p>",super::ui::escape(casting),super::ui::escape(&session.target),session.concentration_until,session.tail_seconds,session.tail_until));
        if let Some(source) = session
            .guide_source
            .as_ref()
            .filter(|_| session.tail_until.is_none())
        {
            out.push_str(&format!("<p>Guide Magic maintains this concentration without standard actions or shaman injury checks; source {}. Standard-action maintenance below returns ownership to the shaman.</p>",super::ui::escape(source)));
        } else if d.level_in_class("Spirit Shaman") >= 10 && session.tail_until.is_none() {
            begin(out, id, d.class_play.revision, "augment_familiar_guide");
            input(out, "Casting", "casting", casting, "hidden");
            input(
                out,
                "Actual free-action guide assignment evidence",
                "source",
                "",
                "text",
            );
            checked(out, "Guide Magic is suppressed", "suppressed", false);
            out.push_str("<button>Assign spirit guide to this spell (free action)</button></form>");
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "familiar_enhancement_baseline",
        );
        input(out, "Target", "target", &session.target, "hidden");
        for (label, key) in [
            (
                "Strength enhancement already included",
                "strength_enhancement",
            ),
            (
                "Dexterity enhancement already included",
                "dexterity_enhancement",
            ),
            (
                "Constitution enhancement already included",
                "constitution_enhancement",
            ),
        ] {
            input(out, label, key, "0", "number");
        }
        input(
            out,
            "Source of physical score components",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Recorded physical scores exclude native Augment Familiar bonuses",
            "native_bonus_excluded",
            false,
        );
        out.push_str("<p>Enhancement bonuses take the higher value. Damage and drain remain separate from these recorded scores.</p><button>Record enhancement components</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "familiar_resistance_baseline",
        );
        input(out, "Target", "target", &session.target, "hidden");
        for (label, key) in [
            (
                "Fortitude resistance already included",
                "fortitude_resistance",
            ),
            ("Reflex resistance already included", "reflex_resistance"),
            ("Will resistance already included", "will_resistance"),
        ] {
            input(out, label, key, "0", "number");
        }
        input(
            out,
            "Source of current save components",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Recorded save totals exclude the native Augment Familiar contribution",
            "native_bonus_excluded",
            false,
        );
        out.push_str("<p>Resistance bonuses take the higher value. Re-record after changing save totals or the underlying resistance source; zero must be an actual fact.</p><button>Record resistance components</button></form>");
        for (index, injury) in session.injuries.iter().enumerate() {
            out.push_str(&format!(
                "<p>Injury {index} at {}: damage {}, continuous {}, maintained {:?}.</p>",
                injury.seconds, injury.damage, injury.continuous, injury.passed
            ));
            if injury.passed.is_none() && session.tail_until.is_none() {
                begin(out, id, d.class_play.revision, "augment_familiar_injury");
                input(out, "Casting", "casting", casting, "hidden");
                input(out, "Injury", "injury", &index.to_string(), "hidden");
                input(out, "Concentration d20", "die", "", "number");
                out.push_str("<button>Resolve current native injury</button></form>");
            }
        }
        if session.caster == "self" && session.tail_until.is_none() {
            if session.guide_source.is_none() {
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "augment_familiar_environment",
                );
                input(out, "Casting", "casting", casting, "hidden");
                out.push_str("<label>Actual environmental distraction<select name=environment><option value=vigorous_motion>Vigorous motion</option><option value=violent_motion>Violent motion</option><option value=extraordinary_motion>Extraordinarily violent motion</option><option value=entangled>Entangled</option><option value=blinding_wind_rain>Blinding wind and rain/sleet</option><option value=wind_driven_debris>Wind-driven hail, dust or debris</option></select></label>");
                input(out, "Unique actual event ID", "event", "", "text");
                input(out, "Scene evidence", "source", "", "text");
                input(out, "Concentration d20", "die", "", "number");
                out.push_str("<button>Resolve environmental distraction</button></form>");
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "augment_familiar_spell_distraction",
                );
                input(out, "Maintained casting", "casting", casting, "hidden");
                input(
                    out,
                    "Resolved distracting spell casting ID",
                    "source_casting",
                    "",
                    "text",
                );
                input(out, "Resolved spell round", "round", "0", "number");
                input(out, "Concentration d20", "die", "", "number");
                out.push_str("<p>The source must be a current nondamaging spell that actually affected self. Its resolved save DC sets the distraction DC; an event cannot be rerolled.</p><button>Resolve spell distraction</button></form>");
            }
            begin(out, id, d.class_play.revision, "augment_familiar_maintain");
            input(out, "Casting", "casting", casting, "hidden");
            out.push_str(if session.guide_source.is_some() {
                "<button>Return own concentration (standard action)</button></form>"
            } else {
                "<button>Maintain concentration with a standard action</button></form>"
            });
            begin(
                out,
                id,
                d.class_play.revision,
                "augment_familiar_grapple_maintain",
            );
            input(out, "Casting", "casting", casting, "hidden");
            input(
                out,
                "Grappling/pinned Concentration d20",
                "die",
                "",
                "number",
            );
            out.push_str("<p>Only while actually grappling, grappled or pinned. DC 20 plus the maintained spell's effective level. This maintains an existing spell; it does not cast it again. The standard action is spent on success or failure.</p><button>Attempt grappled concentration maintenance</button></form>");
            begin(out, id, d.class_play.revision, "augment_familiar_stop");
            input(out, "Casting", "casting", casting, "hidden");
            out.push_str("<button>Stop concentration and start duration tail</button></form>");
        }
        for check in &session.grapple_maintenance {
            out.push_str(&format!("<p>Grappled maintenance turn {}, second {}, pinned {}: d20 {}, total {} vs DC {}; maintained {}.</p>",check.turn,check.seconds,check.pinned,check.die,check.total,check.dc,check.passed));
        }
        out.push_str("</details>");
    }
    if d.class_play.tactics.spellthief_detect_magic.is_some()
        || d.class_play.tactics.paladin_evil_detection.is_some()
        || d.class_play.spirit_detection.is_some()
    {
        out.push_str(
            "<details><summary>Detection concentration: environmental distraction</summary>",
        );
        begin(out, id, d.class_play.revision, "detection_environment");
        out.push_str("<label>Active detection<select name=detection>");
        if d.class_play.tactics.spellthief_detect_magic.is_some() {
            out.push_str("<option value=detect_magic>Detect Magic</option>");
        }
        if d.class_play.tactics.paladin_evil_detection.is_some() {
            out.push_str("<option value=detect_evil>Detect Evil</option>");
        }
        if d.class_play.spirit_detection.is_some() {
            out.push_str("<option value=detect_spirits>Detect Spirits</option>");
        }
        out.push_str("</select></label><label>Distraction<select name=environment><option value=vigorous_motion>Vigorous motion</option><option value=violent_motion>Violent motion</option><option value=extraordinary_motion>Extraordinarily violent motion</option><option value=entangled>Entangled</option><option value=blinding_wind_rain>Blinding wind with rain/sleet</option><option value=wind_driven_debris>Wind-driven hail/dust/debris</option></select></label>");
        input(out, "Unique distraction event", "event", "", "text");
        input(out, "Actual scene evidence", "source", "", "text");
        input(out, "Concentration d20", "die", "", "number");
        out.push_str("<button>Resolve environmental interruption</button></form></details>");
        out.push_str("<details><summary>Detection concentration: distracting spell</summary>");
        begin(
            out,
            id,
            d.class_play.revision,
            "detection_spell_distraction",
        );
        out.push_str("<label>Active detection<select name=detection>");
        if d.class_play.tactics.spellthief_detect_magic.is_some() {
            out.push_str("<option value=detect_magic>Detect Magic</option>");
        }
        if d.class_play.tactics.paladin_evil_detection.is_some() {
            out.push_str("<option value=detect_evil>Detect Evil</option>");
        }
        if d.class_play.spirit_detection.is_some() {
            out.push_str("<option value=detect_spirits>Detect Spirits</option>");
        }
        out.push_str("</select></label>");
        input(
            out,
            "Resolved distracting casting identity",
            "source_casting",
            "",
            "text",
        );
        input(out, "Source effect round", "source_round", "0", "number");
        input(out, "Concentration d20", "die", "", "number");
        checked(
            out,
            "This non-damaging spell actually distracted the observer",
            "actual_distraction",
            false,
        );
        out.push_str("<button>Resolve source-spell distraction</button></form></details>");
    }
    render_terrain(out, id, d, engine);
    if d.choices
        .get("Dragon Shaman.Totem")
        .is_some_and(|totem| totem.eq_ignore_ascii_case("Blue"))
        || !d.class_play.draconic_ventriloquism.is_empty()
    {
        out.push_str("<details><summary>Blue adaptation: Ventriloquism</summary><p>Relocate only sounds you can normally make vocally. Known-language speech remains required. Disbelieving listeners still hear the sound.</p>");
        begin(out, id, d.class_play.revision, "dragon_voice_activate");
        for (label, key, default, kind) in [
            ("Projected origin X", "voice_x", "0", "number"),
            ("Projected origin Y", "voice_y", "0", "number"),
            (
                "Defensive Concentration d20 (optional)",
                "voice_defensive_die",
                "",
                "number",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        checked(
            out,
            "Line of effect to projected origin",
            "voice_line_of_effect",
            false,
        );
        checked(
            out,
            "Ordinary activation threats and disruption resolved",
            "voice_threats_resolved",
            false,
        );
        super::forms::activation_injury_inputs(out, d, "voice_activation_injury_");
        super::forms::native_activation_injury_inputs(out, d, "voice_native_injury_");
        out.push_str("<label>Actual activation environment checks (JSON)<textarea name=voice_environment rows=3>[]</textarea></label><p>Use typed actual motion, weather, entanglement or resolved nondamaging-spell distractions. Current entanglement requires its actual check, DC 15 under the documented equivalent-spell casting interpretation. Injury damage is not applied again.</p>");
        if d.level_in_class("Dragon Shaman") >= 13 {
            out.push_str("<p>Share at activation: also spends one swift action. Original sound-origin point and expiry are retained. Shared ally speech is pending native language records; nonspeech vocal sounds are supported.</p>");
            for (index, (target, _)) in d
                .class_play
                .actors
                .iter()
                .filter(|(target, actor)| {
                    target.as_str() != "self" && actor.allied && actor.living()
                })
                .enumerate()
            {
                out.push_str(&format!("<label><input type=checkbox name=voice_recipient_{index} value=\"{}\">{}</label>",super::ui::escape(target),super::ui::escape(target)));
            }
        }
        out.push_str("<button>Activate projection (standard; sharing adds swift)</button></form>");
        for (key, effect) in d
            .class_play
            .draconic_ventriloquism
            .iter()
            .filter(|(key, effect)| {
                effect.expires > d.class_play.encounter.seconds
                    && d.class_play
                        .cast_effects
                        .get(*key)
                        .is_some_and(|cast| !cast.ended)
            })
        {
            let hidden = format!(
                "<input type=hidden name=projection_id value=\"{}\">",
                super::ui::escape(key)
            );
            out.push_str(&format!(
                "<p>Projection {} at ({},{}); {} seconds remaining.</p>",
                super::ui::escape(key),
                effect.x,
                effect.y,
                effect.expires - d.class_play.encounter.seconds
            ));
            begin(out, id, d.class_play.revision, "dragon_voice_emit");
            out.push_str(&hidden);
            input(
                out,
                "Actual vocal sound or speech",
                "voice_sound",
                "",
                "text",
            );
            input(
                out,
                "Known language (blank for nonspeech vocal sound)",
                "voice_language",
                "",
                "text",
            );
            checked(
                out,
                "Actually vocalized; physically able to produce this ordinary sound",
                "voice_vocalizable",
                false,
            );
            for (index, listener) in d.class_play.actors.keys().enumerate() {
                let escaped = super::ui::escape(listener);
                out.push_str(&format!("<label><input type=checkbox name=voice_listener_{index} value=\"{escaped}\">{escaped} actually heard the sound</label>"));
            }
            input(
                out,
                "Audibility and hearing adjudication source",
                "voice_hearing_source",
                "",
                "text",
            );
            out.push_str("<button>Record actual projected vocalization</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_disbelief");
            out.push_str(&hidden);
            out.push_str("<label>Actual listener<select name=voice_observer>");
            for listener in effect.heard.iter().filter(|listener| {
                listener.as_str() != "self"
                    && effect.disbelief.get(*listener) != Some(&true)
                    && (!effect.disbelief.contains_key(*listener)
                        || effect.warnings.contains_key(*listener)
                            && !effect.warning_saves.contains(*listener))
            }) {
                let escaped = super::ui::escape(listener);
                out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
            }
            out.push_str("</select></label>");
            input(out, "Will d20", "voice_save", "10", "number");
            checked(
                out,
                "Qualifying interaction with the illusion confirmed",
                "voice_interacted",
                false,
            );
            checked(
                out,
                "Use recorded communicated warning (+4, once)",
                "voice_use_warning",
                false,
            );
            out.push_str("<button>Resolve listener disbelief</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_proof");
            out.push_str(&hidden);
            out.push_str("<label>Observer faced with proof<select name=voice_proof_listener><option value=self>Creator (own casting)</option>");
            for listener in effect
                .heard
                .iter()
                .filter(|listener| listener.as_str() != "self")
            {
                let escaped = super::ui::escape(listener);
                out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
            }
            out.push_str("</select></label>");
            input(
                out,
                "Actual proof and adjudication source",
                "voice_proof_source",
                "",
                "text",
            );
            checked(
                out,
                "Actual proof established, beyond suspicion or another person's claim",
                "voice_proof_confirmed",
                false,
            );
            out.push_str("<button>Record recognition from proof (no save)</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_warning");
            out.push_str(&hidden);
            out.push_str("<label>Recorded disbeliever<select name=voice_warning_from>");
            for (listener, recognized) in &effect.disbelief {
                if *recognized {
                    let escaped = super::ui::escape(listener);
                    out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
                }
            }
            out.push_str(
                "</select></label><label>Warned listener<select name=voice_warning_listener>",
            );
            for listener in effect.heard.iter().filter(|listener| {
                listener.as_str() != "self"
                    && effect.disbelief.get(*listener) != Some(&true)
                    && !effect.warnings.contains_key(*listener)
            }) {
                let escaped = super::ui::escape(listener);
                out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
            }
            out.push_str("</select></label>");
            input(
                out,
                "Actual communication and adjudication source",
                "voice_warning_source",
                "",
                "text",
            );
            checked(
                out,
                "Disbelief successfully communicated to this listener",
                "voice_warning_communicated",
                false,
            );
            out.push_str("<button>Record communicated warning</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_suppress");
            out.push_str(&hidden);
            input(
                out,
                "Suppression source at projected effect",
                "voice_suppression_source",
                "",
                "text",
            );
            checked(
                out,
                "Source present (clear to remove this source)",
                "voice_suppression_present",
                true,
            );
            out.push_str("<button>Record projection suppression source</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_dismiss");
            out.push_str(&hidden);
            out.push_str("<button>Dismiss projection (standard)</button></form>");
            begin(out, id, d.class_play.revision, "dragon_voice_dispel");
            out.push_str(&hidden);
            out.push_str("<label>Already cast, unused dispel<select name=voice_dispel_casting>");
            for (casting, cast) in &d.class_play.cast_effects {
                if !cast.ended
                    && cast.resolved.is_empty()
                    && matches!(
                        cast.impact,
                        Some(pcgen_core::combat::TouchImpact::Dispel { .. })
                    )
                {
                    out.push_str(&format!(
                        "<option value=\"{}\">{}: {}</option>",
                        super::ui::escape(casting),
                        super::ui::escape(casting),
                        super::ui::escape(&cast.spell)
                    ));
                }
            }
            out.push_str("</select></label>");
            input(
                out,
                "Dispel d20 (unneeded for original caster)",
                "voice_dispel_die",
                "",
                "number",
            );
            checked(
                out,
                "Line of effect and point suppression interaction resolved",
                "voice_dispel_path",
                false,
            );
            out.push_str("<button>Resolve existing dispel against projection</button></form>");
        }
        out.push_str("</details>");
    }
    if d.class_play.actors.len() >= 2 {
        out.push_str("<details><summary>NPC Frightful Presence</summary><p>Record an actual Frightful Presence trigger. Source creature type determines Draconic Resolve eligibility. This does not resolve ordinary fear spells. Use the NPC ability's actual radius, DC and failed-save effect.</p>");
        begin(
            out,
            id,
            d.class_play.revision,
            "external_frightful_presence",
        );
        for (key, label) in [
            ("presence_origin", "Origin creature"),
            ("presence_target", "Recipient"),
        ] {
            out.push_str(&format!("<label>{label}<select name={key}>"));
            for actor in d.class_play.actors.keys() {
                let escaped = super::ui::escape(actor);
                out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
            }
            out.push_str("</select></label>");
        }
        for (label, key, default, kind) in [
            (
                "Unique trigger event identity",
                "presence_event",
                "",
                "text",
            ),
            (
                "Ability and eligibility source",
                "presence_source",
                "",
                "text",
            ),
            ("Actual radius in feet", "presence_radius", "30", "number"),
            ("Will save DC", "presence_dc", "10", "number"),
            (
                "Will d20 (unneeded when immune)",
                "presence_save",
                "",
                "number",
            ),
            (
                "Rolled duration in rounds",
                "presence_rounds",
                "1",
                "number",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        out.push_str("<label>Source's failed-save condition<select name=presence_condition><option value=shaken>Shaken</option><option value=frightened>Frightened</option><option value=panicked>Panicked</option></select></label>");
        checked(out,"Actual NPC trigger, awareness, Hit Dice eligibility and source-specific parameters confirmed","presence_confirmed",false);
        out.push_str(
            "<button>Resolve recipient's Frightful Presence defense</button></form></details>",
        );
    }
    if d.level_in_class("Dragon Shaman") >= 3
        && d.choices
            .get("Dragon Shaman.Totem")
            .is_some_and(|totem| totem.eq_ignore_ascii_case("Silver"))
    {
        out.push_str("<details><summary>Silver adaptation: Feather Fall</summary><p>Self only, at will. Uses the actual immediate-action ledger; flat-footed activation is unavailable. Advance descent time separately at 60 feet per round, then resolve the landing in the fall form. Sharing is pending.</p>");
        begin(out, id, d.class_play.revision, "draconic_feather_fall");
        checked(
            out,
            "Actually free-falling (not flying, attacking or charging)",
            "fall_free_fall",
            false,
        );
        checked(
            out,
            "Gear and carried objects are within maximum load",
            "fall_load",
            false,
        );
        checked(
            out,
            "Actual SLA provocation has been resolved",
            "fall_threats_resolved",
            false,
        );
        input(
            out,
            "Defensive Concentration d20 (optional)",
            "fall_defensive_die",
            "",
            "number",
        );
        super::forms::activation_injury_inputs(out, d, "fall_activation_injury_");
        super::forms::native_activation_injury_inputs(out, d, "fall_native_injury_");
        out.push_str("<label>Actual activation environment checks (JSON)<textarea name=fall_environment rows=3>[]</textarea></label><button>Activate Feather Fall (immediate)</button></form></details>");
    }
    if d.level_in_class("Dragon Shaman") >= 3 || !d.class_play.draconic_feather_descents.is_empty()
    {
        out.push_str("<details><summary>Feather Fall descent and landing</summary><p>Begin at the actual successful activation time using its casting identity and remaining height. Explicit advancement settles elapsed descent and the encounter clock together. Landings coinciding with expiry require an external ordering ruling.</p>");
        for descent in &d.class_play.draconic_feather_descents {
            out.push_str(&format!("<p>Source {}: started {}, settled {}, original height {} feet, remaining {} feet; {}.</p>",super::ui::escape(&descent.casting),descent.started,descent.settled_at,descent.height_feet,descent.remaining_feet,super::ui::escape(descent.ended.as_deref().unwrap_or("Active descent"))));
        }
        begin(out, id, d.class_play.revision, "feather_descent_begin");
        input(
            out,
            "Actual self Feather Fall casting",
            "descent_casting",
            "",
            "text",
        );
        input(
            out,
            "Remaining height at activation (feet)",
            "descent_height",
            "60",
            "number",
        );
        out.push_str("<button>Begin actual descent</button></form>");
        begin(out, id, d.class_play.revision, "feather_descent_advance");
        input(
            out,
            "Actual elapsed seconds",
            "descent_seconds",
            "6",
            "number",
        );
        out.push_str("<button>Advance descent and settle landing/expiry</button></form>");
        begin(out, id, d.class_play.revision, "feather_descent_interrupt");
        input(
            out,
            "Actual interruption or movement-change source",
            "descent_source",
            "",
            "text",
        );
        out.push_str(
            "<button>Record interruption; retain remaining height</button></form></details>",
        );
    }
    if !d.class_play.draconic_adaptation_activations.is_empty() {
        out.push_str("<details><summary>Draconic Adaptation activation history</summary>");
        for attempt in &d.class_play.draconic_adaptation_activations {
            out.push_str(&format!("<p>{:?}, second {}: passed {}; class level {}, caster level {}, save DC {}; standard action spent {}, swift action spent {}.</p>",attempt.adaptation,attempt.seconds,attempt.passed,attempt.class_level,attempt.caster_level,attempt.save_dc,attempt.standard_action_spent,attempt.swift_action_spent));
            out.push_str(&format!(
                "<p>Immediate action spent: {}.</p>",
                attempt.immediate_action_spent
            ));
            for fact in &attempt.facts {
                out.push_str(&format!("<p>{}</p>", super::ui::escape(fact)));
            }
            for casting in &attempt.castings {
                out.push_str(&format!(
                    "<p>Created casting: {}</p>",
                    super::ui::escape(casting)
                ));
            }
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Dragon Shaman") >= 3
        || !d.class_play.draconic_adaptation_effects.is_empty()
    {
        out.push_str("<details><summary>Adaptation magic: recipient suppression</summary><p>Record the actual source affecting one recipient. Removing one source preserves others. Suppression does not pause duration or restore a dispelled effect.</p>");
        for (target, sources) in &d.class_play.draconic_adaptation_suppression_sources {
            out.push_str(&format!(
                "<p>{}: {}</p>",
                super::ui::escape(target),
                super::ui::escape(&sources.iter().cloned().collect::<Vec<_>>().join(", "))
            ));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "draconic_adaptation_suppression_source",
        );
        out.push_str("<label>Recipient<select name=suppression_target>");
        for target in d.class_play.actors.keys() {
            let escaped = super::ui::escape(target);
            out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
        }
        out.push_str("</select></label>");
        input(
            out,
            "Suppression source identity",
            "suppression_source",
            "",
            "text",
        );
        checked(
            out,
            "This source is present (clear to remove this exact source)",
            "source_present",
            true,
        );
        out.push_str("<button>Record recipient suppression source</button></form></details>");
    }
    if d.level_in_class("Dragon Shaman") >= 3 || d.level_in_class("Warlock") > 0 {
        out.push_str("<details><summary>Spider Climb surface traversal</summary><p>Traverse a wall or ceiling with an active source and both hands free. This spends one move action and records distance; update scene position and height separately. Running is unavailable.</p>");
        begin(out, id, d.class_play.revision, "spider_climb_traverse");
        out.push_str("<label>Source<select name=climb_source><option value=draconic_adaptation>Draconic Adaptation: Spider Climb</option><option value=warlock_spiderwalk>Warlock Spiderwalk</option></select></label><label>Surface<select name=climb_surface><option value=wall>Wall</option><option value=ceiling>Ceiling</option></select></label>");
        input(out, "Traversed feet", "climb_distance", "20", "number");
        checked(
            out,
            "Both hands free throughout traversal",
            "both_hands_free",
            false,
        );
        checked(
            out,
            "Movement interruptions and opportunity attacks already resolved",
            "movement_interruptions_resolved",
            false,
        );
        out.push_str("<button>Traverse surface (move)</button></form></details>");
    }
    if d.level_in_class("Dragon Shaman") > 0 {
        out.push_str("<details><summary>Change totem dragon: week-long ritual</summary><p>A higher-level shaman of the new totem must willingly expend all daily Touch of Vitality on this character for seven successive days. Mentor qualifications and completed expenditures are recorded from external events; this does not spend this character's healing pool.</p>");
        if let Some(ritual) = d
            .dragon_totem_rituals
            .last()
            .filter(|ritual| !ritual.completed && ritual.ended.is_none())
        {
            out.push_str(&format!("<p>{} to {}; mentor {}, Dragon Shaman {}; {}/7 daily expenditures recorded; {} elapsed days.</p>",super::ui::escape(&ritual.old_totem),super::ui::escape(&ritual.new_totem),super::ui::escape(&ritual.mentor),ritual.mentor_level,ritual.days.len(),d.class_play.encounter.seconds.saturating_sub(ritual.started)/86400));
            begin(out, id, d.class_play.revision, "dragon_totem_day");
            checked(
                out,
                "Mentor completed expenditure of all daily Touch of Vitality on this character",
                "all_vitality_expended",
                false,
            );
            input(
                out,
                "Unique completed expenditure event identity",
                "expenditure_source",
                "",
                "text",
            );
            out.push_str("<button>Record this ritual day's expenditure</button></form>");
            begin(out, id, d.class_play.revision, "dragon_totem_complete");
            for &slot in engine.dragon_shaman_skill_focus_levels() {
                if d.level_in_class("Dragon Shaman") >= slot {
                    input(
                        out,
                        &format!("New Skill Focus skill for level {slot} reward"),
                        &format!("focus_{slot}"),
                        "",
                        "text",
                    );
                }
            }
            out.push_str("<button>Complete full week and apply new totem</button></form>");
            begin(out, id, d.class_play.revision, "dragon_totem_end");
            input(out, "Reason to end this ritual", "end_reason", "", "text");
            out.push_str("<button>End ritual, retaining paid expenditure history</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "dragon_totem_begin");
            out.push_str("<label>New totem<select name=new_totem>");
            for totem in [
                "Black", "Blue", "Brass", "Bronze", "Copper", "Gold", "Green", "Red", "Silver",
                "White",
            ] {
                out.push_str(&format!("<option>{totem}</option>"));
            }
            out.push_str("</select></label>");
            input(out, "Registered mentor actor ID", "mentor", "", "text");
            input(
                out,
                "Mentor's Dragon Shaman level",
                "mentor_level",
                "",
                "number",
            );
            input(out, "Mentor's actual totem", "mentor_totem", "", "text");
            input(
                out,
                "Mentor qualification source",
                "mentor_source",
                "",
                "text",
            );
            out.push_str("<button>Begin totem ritual</button></form>");
        }
        out.push_str("</details>");
        if d.level_in_class("Dragon Shaman") >= 3
            && d.choices.get("Dragon Shaman.Totem").is_some_and(|totem| {
                totem.eq_ignore_ascii_case("Brass") || totem.eq_ignore_ascii_case("Copper")
            })
        {
            out.push_str("<details><summary>Self spell-like Draconic Adaptation</summary><p>Brass: Endure Elements. Copper: Spider Climb. At will, self only, standard action. Spell-like ability: no components, spell slots or armor spell failure.</p>");
            begin(
                out,
                id,
                d.class_play.revision,
                "draconic_adaptation_activate",
            );
            input(
                out,
                "Defensive Concentration d20 (optional)",
                "defensive_die",
                "",
                "number",
            );
            checked(
                out,
                "Ordinary activation threats and provocation resolved externally",
                "threats_resolved",
                false,
            );
            super::forms::activation_injury_inputs(out, d, "adaptation_activation_injury_");
            super::forms::native_activation_injury_inputs(out, d, "adaptation_native_injury_");
            out.push_str("<label>Actual environmental Concentration inputs (JSON array)<textarea name=adaptation_environment>[]</textarea></label><p>Each entry records kind, die, source and actual_during_activation. A nondamaging_spell entry additionally identifies its actual source casting and round in spell. Current entanglement requires one entangled entry at fixed DC 15 under equivalent-spell casting treatment. Other distractions retain their separate shared DC rules; no missing distraction is silently waived.</p>");
            if d.level_in_class("Dragon Shaman") >= 13 {
                out.push_str("<fieldset><legend>Optional sharing at activation (also spends a swift action)</legend>");
                for (index, (target, actor)) in d.class_play.actors.iter().enumerate() {
                    if target != "self" && actor.allied && !actor.dead {
                        let escaped = super::ui::escape(target);
                        out.push_str(&format!("<label><input type=checkbox name=adaptation_spell_recipient_{index} value=\"{escaped}\">{escaped}</label>"));
                    }
                }
                out.push_str("</fieldset>");
            }
            out.push_str("<button>Activate adaptation (standard)</button></form>");
            if d.class_play
                .draconic_adaptation_effects
                .values()
                .any(|effect| effect.shared_from.is_some() && !effect.sharing_rescinded)
            {
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "draconic_adaptation_rescind",
                );
                out.push_str("<button>Rescind adaptation sharing (free)</button></form>");
            }
            begin(
                out,
                id,
                d.class_play.revision,
                "draconic_adaptation_suppress",
            );
            checked(
                out,
                "Additional self-only magic suppression",
                "suppressed",
                d.class_play.draconic_adaptation_magic_suppressed,
            );
            out.push_str("<button>Record magic suppression state</button></form></details>");
        }
        if d.level_in_class("Dragon Shaman") >= 13 {
            out.push_str("<details><summary>Share extraordinary Draconic Adaptation</summary><p>Select allies within 30 feet. Sharing uses a swift action. Spell-like adaptation sharing must instead be selected when activating that ability.</p>");
            begin(out, id, d.class_play.revision, "draconic_adaptation_share");
            for (index, (target, actor)) in d.class_play.actors.iter().enumerate() {
                if target != "self" && actor.allied && !actor.dead {
                    let escaped = super::ui::escape(target);
                    out.push_str(&format!("<label><input type=checkbox name=adaptation_recipient_{index} value=\"{escaped}\">{escaped}</label>"));
                }
            }
            out.push_str("<button>Share extraordinary adaptation (swift)</button></form>");
            if let Some(shared) = &d.class_play.shared_draconic_adaptation {
                out.push_str(&format!(
                    "<p>Shared {:?} with {}.</p>",
                    shared.adaptation,
                    super::ui::escape(
                        &shared
                            .recipients
                            .iter()
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                ));
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "draconic_adaptation_rescind",
                );
                out.push_str("<button>Rescind sharing (free)</button></form>");
            }
            out.push_str("</details>");
        }
        out.push_str("<details><summary>Dragon Shaman Skill Focus</summary>");
        for &slot in engine.dragon_shaman_skill_focus_levels() {
            if d.level_in_class("Dragon Shaman") < slot {
                continue;
            }
            if let Some(skill) = d.dragon_skill_focus.get(&slot) {
                out.push_str(&format!(
                    "<p>Level {slot}: Skill Focus ({}).</p>",
                    super::ui::escape(skill)
                ));
            } else {
                begin(out, id, d.class_play.revision, "dragon_skill_focus_select");
                out.push_str(&format!(
                    "<input type=hidden name=slot value={slot}><p>Level {slot} reward.</p>"
                ));
                input(out, "Skill name or catalog ID", "skill", "", "text");
                checked(
                    out,
                    "Choice made at this class reward's acquisition",
                    "at_acquisition",
                    false,
                );
                out.push_str("<button>Select Skill Focus</button></form>");
            }
        }
        out.push_str("</details>");
        use pcgen_core::dragon_aura::DraconicAura;
        let options = [
            (DraconicAura::EnergyShield, "energy_shield", "Energy Shield"),
            (DraconicAura::Power, "power", "Power"),
            (DraconicAura::Presence, "presence", "Presence"),
            (DraconicAura::Resistance, "resistance", "Resistance"),
            (DraconicAura::Senses, "senses", "Senses"),
            (DraconicAura::Toughness, "toughness", "Toughness"),
            (DraconicAura::Vigor, "vigor", "Vigor"),
        ];
        out.push_str("<details><summary>Draconic Aura</summary><p>One active aura. Activation or switching uses a swift action; dismissal uses a free action. Recipients must be self or allies within 30 feet and line of effect. Power, Presence and Senses affect native self totals; Resistance and Toughness affect encounter mitigation. Vigor can be resolved at self's actual turn start. Energy Shield contacts are resolved under recorded incoming weapon hits; other recipients' Vigor turns remain pending.</p>");
        begin(out, id, d.class_play.revision, "draconic_aura_learn");
        out.push_str("<label>New known aura<select name=aura>");
        for (aura, key, label) in options {
            if !d.draconic_auras.contains(&aura) {
                out.push_str(&format!("<option value={key}>{label}</option>"));
            }
        }
        out.push_str("</select></label>");
        checked(
            out,
            "Choice made when acquiring known-aura capacity",
            "at_acquisition",
            false,
        );
        out.push_str("<button>Learn aura</button></form>");
        begin(out, id, d.class_play.revision, "draconic_aura_activate");
        out.push_str("<label>Known aura<select name=aura>");
        for (aura, key, label) in options {
            if d.draconic_auras.contains(&aura) {
                out.push_str(&format!("<option value={key}>{label}</option>"));
            }
        }
        out.push_str("</select></label><button>Activate or switch aura (swift)</button></form>");
        if let Some(aura) = d.class_play.draconic_aura {
            out.push_str(&format!("<p>Selected aura: {aura:?}.</p>"));
            begin(out, id, d.class_play.revision, "draconic_aura_dismiss");
            out.push_str("<button>Dismiss aura (free)</button></form>");
            if aura == DraconicAura::Vigor {
                begin(out, id, d.class_play.revision, "draconic_vigor_turn");
                input(
                    out,
                    "Eligible missing HP (exclude starvation, thirst and suffocation)",
                    "eligible_hit_point_loss",
                    "0",
                    "number",
                );
                out.push_str("<button>Resolve Vigor at own-turn start</button></form>");
            }
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") > 0
        || d.level_in_class("Rogue") > 0
        || d.level_in_class("Ninja") > 0
        || d.level_in_class("Scout") > 0
        || !d.class_play.eldritch_erosion_effects.is_empty()
    {
        out.push_str("<details><summary>Dragon 344: Eldritch Erosion</summary><p>Requires the acquired Dragon 344 feat and a queued qualifying precision attack. Sacrifice two remaining damage dice from the chosen ability and retain at least one. A successful attack reduces spell resistance by 5, minimum 1, for one minute. Further applications refresh the duration. This is separate from the Complete Scoundrel version.</p>");
        if let Some(declaration) = &d.class_play.eldritch_erosion_attack {
            out.push_str(&format!(
                "<p>Declared against {} at second {}, using {:?}. {}</p>",
                super::ui::escape(&declaration.target),
                declaration.declared,
                declaration.precision,
                super::ui::escape(&declaration.source)
            ));
            begin(out, id, d.class_play.revision, "eldritch_erosion_clear");
            out.push_str("<button>Clear pending Eldritch Erosion</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "eldritch_erosion_queue");
            input(
                out,
                "Precision attack target actor ID",
                "target",
                "",
                "text",
            );
            out.push_str("<label>Damage dice to sacrifice<select name=precision><option value=sneak_attack>Sneak Attack</option><option value=sudden_strike>Sudden Strike</option><option value=skirmish>Skirmish</option></select></label>");
            input(
                out,
                "Actual attack declaration source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Declare before rolling the actual attack",
                "before_attack_roll",
                false,
            );
            out.push_str("<button>Declare Eldritch Erosion</button></form>");
        }
        for (target, effect) in d
            .class_play
            .eldritch_erosion_effects
            .iter()
            .filter(|(_, effect)| effect.expires > d.class_play.encounter.seconds)
        {
            out.push_str(&format!("<p>{}: spell resistance -5, minimum 1; {} seconds remain. Forgone {:?} dice {:?}. {}</p>",super::ui::escape(target),effect.expires-d.class_play.encounter.seconds,effect.precision,effect.forgone_dice,super::ui::escape(&effect.source)));
        }
        out.push_str("<p>Payments mixing different precision abilities, ranged delivery and overlapping SR theft still require separate resolution.</p></details>");
    }
    if !d.class_play.tactics.transferred_casting_levels.is_empty() {
        out.push_str("<details><summary>Transferred spell energy: casting levels</summary>");
        for (casting, record) in &d.class_play.tactics.transferred_casting_levels {
            out.push_str(&format!("<p>{}: {} from {}, original caster level {}. {} used {} at second {}: casting baseline {}, final caster level {}. Converted to an own spell: {}.</p>",super::ui::escape(casting),super::ui::escape(&record.donor_spell),super::ui::escape(&record.owner),record.donor_caster_level,super::ui::escape(&record.actor),super::ui::escape(&record.resource),record.seconds,record.base_caster_level,record.effective_caster_level,record.converted_own_spell));
            if let Some(hamper) = &record.hamper_magic {
                out.push_str(&format!(
                    "<p>Hamper Magic at casting: caster level -{}, expires at {}. {}</p>",
                    hamper.caster_level_reduction,
                    hamper.expires,
                    super::ui::escape(&hamper.adjudication)
                ));
            }
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") > 0 {
        out.push_str("<details><summary>Spellthief magazine sources and implementation boundaries</summary><p>Magazine substitutions are optional replacements, not automatic errata. Source inclusion does not establish complete execution. Dragon 344 ambush feats remain separately selected feats with their own prerequisites and costs.</p>");
        for definition in pcgen_core::spelltheft::dragon_353_substitutions() {
            let pages = definition
                .printed_pages
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let selected = d.spellthief_substitutions.contains(&definition.option);
            out.push_str(&format!("<details><summary>{}: {}</summary><p><a href=\"{}\">Dragon #{}, {} — {}, printed pages {}</a></p><p>Replacement level: {}. {}</p><p>{}</p><p>Replaced features:</p><ul>",
                super::ui::escape(definition.option.name()),if selected {"Selected"} else {"Not selected"},
                super::ui::escape(&definition.source_url),definition.source_issue,
                super::ui::escape(&definition.source_title),super::ui::escape(&definition.source_author),
                super::ui::escape(&pages),definition.selection_level,
                if selected {"This selection remains subject to its acquisition and compatibility rules."} else {"Reaching this level does not select the substitution."},
                super::ui::escape(&definition.rule_summary)));
            for replaced in &definition.replaced_rules {
                out.push_str(&format!("<li>{}</li>", super::ui::escape(replaced)));
            }
            out.push_str(
                "</ul><p>Implementation boundaries and unresolved source wording:</p><ul>",
            );
            for boundary in &definition.unresolved_rules {
                out.push_str(&format!("<li>{}</li>", super::ui::escape(boundary)));
            }
            out.push_str("</ul></details>");
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Dragon 353: Trickster</summary>");
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
        {
            out.push_str("<p>Trickster selected: two fewer base skill points per Spellthief level, reduced class skills, no Spellthief Trapfinding, initial 1d6 Sneak Attack only, Bard daily/known spell capacities and combined lists. Other classes retain their own contributions.</p>");
        } else if d.total_level() == 1 && d.build_history.is_none() {
            begin(out, id, d.class_play.revision, "trickster_select");
            checked(out,"Replace skill points, listed class skills, Trapfinding, later Sneak Attack increases and casting progression before allocating skills or spells","replace_trickster_features",false);
            out.push_str("<button>Select Trickster at creation</button></form>");
        } else {
            out.push_str("<p>Historical or later multiclass Trickster acquisition requires advancement integration.</p>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 3 {
        out.push_str("<details><summary>Dragon 353: Hamper Magic</summary>");
        if !d
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            begin(out, id, d.class_play.revision, "hamper_magic_select");
            checked(out,"Selected at Spellthief 3, replacing Steal Energy Resistance and level-5 Steal Spell-Like Ability","replace_at_three",false);
            out.push_str("<button>Select Hamper Magic</button></form>");
        } else {
            out.push_str("<p>Queue Sneak Attack first. Forgo distinct dice on the next qualifying weapon hit. Spell/SLA caster level reduction lasts one round per Spellthief level; a separate Will save governs supernatural use. Overlapping applications require external resolution.</p>");
            begin(out, id, d.class_play.revision, "hamper_magic_queue");
            input(out, "Target actor ID", "target", "", "text");
            input(
                out,
                "Sneak Attack dice forgone",
                "dice_forgone",
                "1",
                "number",
            );
            input(out, "Target Will d20", "will_die", "10", "number");
            out.push_str("<p>The target's registered Will defenses and current native modifiers are resolved on the hit; no separate save bonus is entered here.</p>");
            input(
                out,
                "External ability-type and SR adjudication",
                "adjudication",
                "",
                "text",
            );
            out.push_str("<button>Declare Hamper Magic</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 4 {
        use pcgen_core::spelltheft::{SpellskillPair, SpellthiefSubstitution};
        out.push_str("<details><summary>Dragon 353: Spellskill</summary>");
        if !d
            .spellthief_substitutions
            .contains(&SpellthiefSubstitution::Spellskill)
        {
            if d.spellthief_substitutions
                .contains(&SpellthiefSubstitution::Trickster)
            {
                out.push_str("<p>Spellskill conflicts with Trickster.</p>");
            } else {
                begin(out, id, d.class_play.revision, "spellskill_select");
                checked(out,"This character replaced native Spellthief casting with Spellskill at Spellthief level 4","replace_casting_at_four",false);
                out.push_str("<button>Select Spellskill</button></form>");
            }
        } else {
            let used = d
                .class_play
                .resources
                .daily
                .get("spellskill")
                .copied()
                .unwrap_or(0);
            out.push_str(&format!("<p>Daily uses: {used}/{}. Enhancement +{}; duration {} minutes. Only one skill pair can be active. Stolen-spell casting remains available.</p>",d.level_in_class("Spellthief")/2,d.level_in_class("Spellthief")/3,d.level_in_class("Spellthief")));
            if let Some(effect) = d
                .class_play
                .spellskill
                .as_ref()
                .filter(|effect| effect.expires > d.class_play.encounter.seconds)
            {
                out.push_str(&format!(
                    "<p>{}: {}; enhancement +{}; {} seconds remaining. Action ruling: {:?}. {}</p>",
                    if effect.suppressed() {
                        "Suppressed"
                    } else {
                        "Active"
                    },
                    super::ui::escape(&effect.pair.skills().join(" / ")),
                    effect.bonus,
                    effect.expires - d.class_play.encounter.seconds,
                    effect.activation_action,
                    super::ui::escape(&effect.activation_source)
                ));
                begin(out, id, d.class_play.revision, "spellskill_suppression");
                checked(
                    out,
                    "The current Spellskill effect is suppressed",
                    "spellskill_suppressed",
                    effect.suppressed(),
                );
                input(
                    out,
                    "Ruling and current cause of suppression or resumption",
                    "suppression_source",
                    "",
                    "text",
                );
                checked(
                    out,
                    "This change has actually occurred; the original duration continues",
                    "actual_spellskill_suppression",
                    false,
                );
                out.push_str("<button>Record Spellskill suppression change</button></form>");
                for change in &effect.suppression_changes {
                    out.push_str(&format!(
                        "<p>Second {}: {}. {}</p>",
                        change.seconds,
                        if change.suppressed {
                            "Suppressed"
                        } else {
                            "Resumed"
                        },
                        super::ui::escape(&change.source)
                    ));
                }
            }
            begin(out, id, d.class_play.revision, "spellskill_activate");
            out.push_str("<label>Skill pair<select name=pair>");
            for (pair, key) in [
                (SpellskillPair::Stealth, "stealth"),
                (SpellskillPair::Mechanisms, "mechanisms"),
                (SpellskillPair::Observation, "observation"),
                (SpellskillPair::Acrobatics, "acrobatics"),
            ] {
                if d.level_in_class("Spellthief") >= pair.minimum_level() {
                    out.push_str(&format!(
                        "<option value={key}>{}</option>",
                        super::ui::escape(&pair.skills().join(" / "))
                    ));
                }
            }
            out.push_str("</select></label>");
            out.push_str("<label>Action from your table's ruling<select name=activation_action><option value=externally_resolved>Already resolved separately</option><option value=free>Free action</option><option value=swift>Swift action</option><option value=immediate>Immediate action</option><option value=move>Move action</option><option value=standard>Standard action</option><option value=full_round>Full-round action</option></select></label><p>The article does not specify the activation action or ability type. Choosing an action spends it now; choose already resolved only if it has been handled separately.</p>");
            input(
                out,
                "Activation ruling and source",
                "activation_source",
                "",
                "text",
            );
            checked(out,"The actual activation circumstances, including interruptions and any required components, are resolved","actual_spellskill_context",false);
            out.push_str("<button>Activate Spellskill</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 5 {
        out.push_str("<details><summary>Dragon 353: Cursed Blow</summary>");
        if !d
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::CursedBlow)
        {
            begin(out, id, d.class_play.revision, "cursed_blow_select");
            checked(out,"Replace the level-5 Sneak Attack increase; later Spellthief Sneak Attack remains one die lower","replace_sneak_at_five",false);
            out.push_str("<button>Select Cursed Blow</button></form>");
        }
        out.push_str("<p>The printed successful-save penalty equals the failed-save penalty, and the level-7 duration example conflicts with the level-round rule. The native path uses the literal equal penalty and level-round duration with explicit adjudication. Domain-only/prepared metamagic payment and complete ability-type interactions remain incomplete.</p>");
        if d.class_play
            .cursed_blow_opportunity
            .as_ref()
            .is_some_and(|event| {
                event.available_revision == d.class_play.revision
                    && event.seconds == d.class_play.encounter.seconds
            })
        {
            begin(out, id, d.class_play.revision, "cursed_blow_complete");
            input(
                out,
                "Casting class paying the slot",
                "payment_class",
                "Spellthief",
                "text",
            );
            input(
                out,
                "Prepared spell to sacrifice (blank for spontaneous payment)",
                "prepared_spell",
                "",
                "text",
            );
            input(out, "Unspent slot level (1–4)", "slot_level", "1", "number");
            input(out, "Target Will d20", "will_die", "", "number");
            input(out,"Adjudication: printed save/duration policy, ability classification and free-action timing","adjudication","","text");
            out.push_str("<button>Spend slot and complete Cursed Blow</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 7 {
        let selected = d
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater);
        out.push_str("<details><summary>Dragon 353: Spelleater</summary>");
        if !selected {
            begin(out, id, d.class_play.revision, "spelleater_select");
            checked(
                out,
                "Replace Absorb Spell with Spelleater for this character configuration",
                "replace_absorb",
                false,
            );
            out.push_str("<button>Select Spelleater</button></form>");
        } else {
            out.push_str("<p>Absorb Spell is replaced. Consume stored spell/SLA energy to heal twice its level as a swift action. At level 12, level-5+ stolen spells can instead neutralize poison, remove diseases or resolve the supported Restoration recovery components below. Experience-level restoration remains incomplete.</p>");
            for (key, level, spell_like) in d
                .class_play
                .tactics
                .stolen_spells
                .iter()
                .filter(|(_, stored)| stored.expires > d.class_play.encounter.seconds)
                .map(|(key, stored)| (key, stored.spell.level, false))
                .chain(
                    d.class_play
                        .tactics
                        .stolen_spell_like
                        .iter()
                        .filter(|(_, stored)| stored.expires > d.class_play.encounter.seconds)
                        .map(|(key, stored)| (key, stored.ability.spell_level, true)),
                )
            {
                begin(out, id, d.class_play.revision, "spelleater_heal");
                out.push_str(&format!(
                    "<input type=hidden name=stored_id value=\"{}\">",
                    super::ui::escape(key)
                ));
                if spell_like {
                    out.push_str("<input type=hidden name=spell_like value=1>");
                }
                out.push_str(&format!(
                    "<button>Consume {} for {} HP (swift action)</button></form>",
                    super::ui::escape(key),
                    u64::from(level) * 2
                ));
                if !spell_like && level >= 5 && d.level_in_class("Spellthief") >= 12 {
                    begin(out, id, d.class_play.revision, "spelleater_remedy");
                    out.push_str(&format!(
                        "<input type=hidden name=stored_id value=\"{}\">",
                        super::ui::escape(key)
                    ));
                    out.push_str("<label>Self remedy<select name=remedy><option value=neutralize_poison>Neutralize current poison</option><option value=remove_disease>Remove diseases</option></select></label><button>Consume spell for remedy (swift action)</button></form>");
                    begin(out, id, d.class_play.revision, "spelleater_restoration");
                    out.push_str(&format!(
                        "<input type=hidden name=stored_id value=\"{}\">",
                        super::ui::escape(key)
                    ));
                    out.push_str("<p>Restoration recovery components: registered spell/SLA ability penalties, all temporary ability damage, all drain from one selected ability, negative levels, fatigue and exhaustion. Historical experience-level recovery and unrecognized magical penalty sources are not automated.</p><label>Ability drain to restore<select name=drained_ability><option value=\"\">No permanent ability drain</option>");
                    for ability in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                        out.push_str(&format!("<option>{ability}</option>"));
                    }
                    out.push_str("</select></label>");
                    checked(out,"Unrecognized magical ability penalties and experience-level recovery resolved separately or absent","other_components_resolved",false);
                    out.push_str("<button>Consume spell for Restoration recovery components (swift action)</button></form>");
                }
            }
        }
        out.push_str("</details>");
    }
    out.push_str("<details><summary>Age transition</summary><p>Use only for new age transitions. Existing age adjustments already included in base scores must not be entered again. Timeless Body preserves earlier penalties and does not extend maximum lifespan.</p>");
    begin(out, id, d.class_play.revision, "age_transition");
    out.push_str("<label>Next age stage<select name=age_stage><option>middle</option><option>old</option><option>venerable</option></select></label>");
    checked(out, "Magical aging", "magical_aging", false);
    out.push_str("<button>Apply age transition</button></form></details>");
    out.push_str("<details><summary>Tracking</summary><p>Resolve finding tracks or following one mile. Recheck when conditions change. Travel time and retry search time are accounted for separately.</p>");
    begin(out, id, d.class_play.revision, "tracking");
    out.push_str("<label>Tracked creature (optional)<select name=tracked_target><option value=''>Unspecified</option>");
    for target in d.class_play.actors.keys() {
        let escaped = super::ui::escape(target);
        out.push_str(&format!("<option value=\"{escaped}\">{escaped}</option>"));
    }
    out.push_str("</select></label>");

    for (name, label, options) in [
        ("surface", "Surface", "very_soft,soft,firm,hard"),
        (
            "largest_size",
            "Largest tracked creature",
            "fine,diminutive,tiny,small,medium,large,huge,gargantuan,colossal",
        ),
        ("pace", "Following speed", "half,normal,double"),
        (
            "presence",
            "Trail presence",
            "present,trackless_step,pass_without_trace",
        ),
    ] {
        out.push_str(&format!("<label>{label}<select name={name}>"));
        for option in options.split(',') {
            out.push_str(&format!("<option>{option}</option>"));
        }
        out.push_str("</select></label>");
    }
    out.push_str("<p>This entry reads visual physical tracks. Blindness cannot be bypassed with a Survival total; scent or other nonvisual tracking requires a separately sourced resolver.</p>");
    for (trail, attempts) in &d.class_play.tracking_attempts {
        out.push_str(&format!(
            "<details><summary>Actual tracking history: {}</summary>",
            super::ui::escape(trail)
        ));
        for attempt in attempts {
            out.push_str(&format!("<p>{}: second {}, total {} vs DC {}, success {}; active retry search completed {} seconds, next requirement {} seconds.</p>",super::ui::escape(&attempt.event),attempt.seconds,attempt.total,attempt.difficulty,attempt.success,attempt.completed_retry_search_seconds,attempt.retry_search_seconds));
            if let Some(roll) = &attempt.roll {
                out.push_str(&format!("<p>D20 {}, Survival {:+}, favored enemy {:+}, pace {:?} {:+}; original Ranger level {}, Track {}, Swift Tracker {}.</p>",roll.die,roll.survival_bonus,roll.favored_enemy_bonus,roll.pace,roll.pace_penalty,roll.ranger_level,roll.track_granted,roll.swift_tracker_granted));
            }
        }
        out.push_str("</details>");
    }
    input(
        out,
        "Recorded Woodland Stride event (optional; uses original trail presence, size and age)",
        "recorded_woodland_event",
        "",
        "text",
    );
    input(
        out,
        "Actual tracking event (blank calculates only)",
        "tracking_event",
        "",
        "text",
    );
    input(
        out,
        "Stable external trail identity (not needed for a recorded woodland route)",
        "tracking_trail",
        "",
        "text",
    );
    input(
        out,
        "Actual task, travel and completed-search source",
        "tracking_source",
        "",
        "text",
    );
    checked(
        out,
        "Actual finding/following circumstances and uninterrupted work confirmed",
        "tracking_context",
        false,
    );
    checked(
        out,
        "Perform required active retry search now",
        "tracking_retry_search",
        false,
    );
    for (label, name, default) in [
        ("D20", "die", "10"),
        ("Tracked creatures", "creatures", "1"),
        ("Trail age in hours", "age_hours", "0"),
        ("Hours of rain", "rain_hours", "0"),
    ] {
        input(out, label, name, default, "number");
    }
    for (label, name) in [
        ("Follow tracks", "following"),
        ("Indoors", "indoors"),
        ("Fresh snow", "fresh_snow"),
        ("Overcast or moonless night", "moonless_or_overcast_night"),
        ("Moonlight", "moonlight"),
        ("Fog or precipitation", "fog_or_precipitation"),
        ("Party hides trail at half speed", "hidden_trail"),
    ] {
        checked(out, label, name, false);
    }
    out.push_str("<button>Resolve tracking</button></form>");
    begin(out, id, d.class_play.revision, "trail_presence");
    checked(out, "Natural surroundings", "natural", true);
    checked(out, "Deliberately leave a trail", "leave_trail", false);
    checked(
        out,
        "Active pass without trace",
        "pass_without_trace",
        false,
    );
    out.push_str("<button>Determine my trail</button></form></details>");
}

pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let mut state = d.class_play.clone();
    state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
    if value(f, "op")? == "age_transition" {
        let stage =
            serde_json::from_value(serde_json::Value::String(value(f, "age_stage")?.into()))
                .map_err(|_| "Invalid age stage")?;
        return e.advance_age_stage(d, stage, f.contains_key("magical_aging"));
    }
    if value(f, "op")? == "hide_opposed" {
        return e.resolve_hide_opposed(
            d,
            value(f, "observer")?,
            &HideContext {
                natural_terrain: f.contains_key("natural"),
                cover_or_concealment: f.contains_key("cover"),
                observed: f.contains_key("observed"),
                diversion: f.contains_key("diversion"),
                hiding_place_reachable: f.contains_key("reachable"),
            },
            number(f, "hide_die")?,
            number(f, "spot_die")?,
            value(f, "spot_bonus")?
                .parse()
                .map_err(|_| "Invalid observer Spot modifier")?,
            value(f, "movement_penalty")?
                .parse()
                .map_err(|_| "Invalid Hide movement penalty")?,
        );
    }
    if value(f, "op")? == "hide_eligibility" {
        let r = e.hide_eligibility(
            d,
            &HideContext {
                natural_terrain: f.contains_key("natural"),
                cover_or_concealment: f.contains_key("cover"),
                observed: f.contains_key("observed"),
                diversion: f.contains_key("diversion"),
                hiding_place_reachable: f.contains_key("reachable"),
            },
        )?;
        let mut facts = vec![format!(
            "Hide permitted: {}; diversion modifier {:+}. Resolve Hide against Spot separately.",
            r.allowed, r.diversion_penalty
        )];
        if let Some(reason) = r.reason {
            facts.push(reason);
        }
        return Ok(PlayResult {
            state,
            success: r.allowed,
            facts,
        });
    }
    if value(f, "op")? == "scout_flawless_stride" {
        let impairments = f
            .get("impairments")
            .map(|value| {
                value
                    .lines()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        return e.scout_flawless_stride(
            d,
            number(f, "cost")?,
            f.contains_key("slowing"),
            f.contains_key("climb_swim"),
            f.contains_key("magical"),
            number(f, "damage")?,
            &impairments,
        );
    }
    if value(f, "op")? == "woodland_stride_move" {
        let steps: Vec<[i32; 2]> = serde_json::from_str(value(f, "woodland_steps")?)
            .map_err(|error| format!("Invalid Woodland Stride route: {error}"))?;
        let trail = WoodlandTrailChoice {
            conceal_trail: Some(f.contains_key("woodland_conceal_trail")),
            natural_surroundings: f.contains_key("woodland_natural"),
            deliberately_leave_trail: f.contains_key("woodland_leave_trail"),
            pass_without_trace_source: f
                .get("woodland_trace_source")
                .filter(|source| !source.trim().is_empty())
                .cloned(),
        };
        return e.traverse_woodland_stride_with_trail(
            d,
            value(f, "woodland_event")?,
            &steps,
            &UndergrowthPassage {
                undergrowth: true,
                magically_impedes_movement: f.contains_key("woodland_magical"),
                ordinary_movement_cost: 2,
                ordinary_damage: 0,
                ordinary_impairments: Vec::new(),
            },
            f.contains_key("woodland_route_resolved"),
            value(f, "woodland_source")?,
            Some(&trail),
        );
    }
    if value(f, "op")? == "undergrowth" {
        let r = e.resolve_undergrowth(
            d,
            &UndergrowthPassage {
                undergrowth: f.contains_key("undergrowth"),
                magically_impedes_movement: f.contains_key("magical"),
                ordinary_movement_cost: number(f, "cost")?,
                ordinary_damage: number(f, "damage")?,
                ordinary_impairments: Vec::new(),
            },
        )?;
        return Ok(PlayResult {state, success: true, facts: vec![format!("Woodland stride applies: {}; movement cost multiplier {}; undergrowth damage {}. Apply movement and damage to the journey separately.", r.woodland_stride, r.movement_cost, r.damage)]});
    }
    if value(f, "op")? == "trail_presence" {
        let presence = e.character_trail_presence(
            d,
            f.contains_key("natural"),
            f.contains_key("leave_trail"),
            f.contains_key("pass_without_trace"),
        )?;
        return Ok(PlayResult {
            state,
            success: true,
            facts: vec![format!("Trail presence for this journey: {presence:?}")],
        });
    }
    fn choice<T: serde::de::DeserializeOwned>(
        f: &BTreeMap<String, String>,
        key: &str,
    ) -> Result<T, String> {
        serde_json::from_value(serde_json::Value::String(value(f, key)?.into()))
            .map_err(|_| format!("Invalid {key}"))
    }
    let request = TrackingRequest {
        tracked_enemy: f
            .get("tracked_target")
            .filter(|s| !s.is_empty())
            .map(|target| e.scene_enemy_identity(d, target))
            .transpose()?,
        trail: TrailConditions {
            presence: choice(f, "presence")?,
            surface: choice(f, "surface")?,
            largest_size: choice(f, "largest_size")?,
            creatures: number(f, "creatures")?,
            age_hours: number(f, "age_hours")?,
            rain_hours: number(f, "rain_hours")?,
            fresh_snow: f.contains_key("fresh_snow"),
            moonless_or_overcast_night: f.contains_key("moonless_or_overcast_night"),
            moonlight: f.contains_key("moonlight"),
            fog_or_precipitation: f.contains_key("fog_or_precipitation"),
            hidden_trail: f.contains_key("hidden_trail"),
        },
        pace: choice(f, "pace")?,
        die: number(f, "die")?,
        following: f.contains_key("following"),
        indoors: f.contains_key("indoors"),
    };
    let recorded = f
        .get("recorded_woodland_event")
        .filter(|event| !event.trim().is_empty())
        .map(String::as_str);
    if let Some(event) = f
        .get("tracking_event")
        .filter(|event| !event.trim().is_empty())
    {
        let trail = if let Some(recorded) = recorded {
            format!("woodland:{recorded}")
        } else {
            value(f, "tracking_trail")?.to_owned()
        };
        return e.perform_tracking_attempt(
            d,
            &trail,
            event,
            &request,
            recorded,
            f.contains_key("tracking_context"),
            f.contains_key("tracking_retry_search"),
            value(f, "tracking_source")?,
        );
    }
    let r = if let Some(event) = recorded {
        e.resolve_recorded_woodland_tracking(d, event, &request)?
    } else {
        e.resolve_tracking(d, &request)?
    };
    let mut facts = vec![format!(
        "Tracking total {} (Survival {:+}, pace {:+}), DC {}; success: {}",
        r.total, r.survival_bonus, r.pace_penalty, r.difficulty, r.success
    )];
    facts.push(format!(
        "Included favored-enemy bonus: {:+}",
        r.favored_enemy_bonus
    ));
    if let Some(reason) = r.reason {
        facts.push(reason);
    }
    if !r.success && r.retry_search_seconds > 0 {
        facts.push(format!(
            "Before retrying, search for {} seconds. A suppressed trail remains unavailable.",
            r.retry_search_seconds
        ));
    }
    Ok(PlayResult {
        state,
        success: r.success,
        facts,
    })
}

fn render_terrain(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    out.push_str("<details><summary>Next native melee attack: flanking</summary><p>One attack only, including melee touch and a miss. Declare a qualifying flank after resolving the partner's threat, opposite-side geometry and Improved Uncanny Dodge or other anti-flanking rules. This does not queue Sneak Attack damage.</p>");
    begin(out, id, d.class_play.revision, "native_melee_flank");
    input(out, "Flanked target actor ID", "target", "", "text");
    checked(
        out,
        "Current flank qualifies after all geometry, threat and defensive restrictions",
        "qualifying_flank",
        false,
    );
    input(
        out,
        "Flanking bonus already included in attack totals (0, 2 or 4)",
        "included_flank_bonus",
        "0",
        "number",
    );
    out.push_str("<button>Queue one melee flank</button></form>");
    begin(out, id, d.class_play.revision, "phantom_threat_flank");
    input(
        out,
        "Target with an active native Phantom Threat",
        "target",
        "",
        "text",
    );
    checked(
        out,
        "Improved Uncanny Dodge and other anti-flanking defenses allow this flank",
        "anti_flanking_resolved",
        false,
    );
    input(
        out,
        "Flanking bonus already included (0, 2 or 4)",
        "included_flank_bonus",
        "0",
        "number",
    );
    out.push_str("<p>Phantom Threat replaces partner threat and opposite-side geometry. It does not remove immunity to flanking. Queue Sneak Attack separately if eligible; its other requirements still apply.</p><button>Queue Phantom Threat melee flank</button></form>");
    begin(out, id, d.class_play.revision, "native_melee_flank_clear");
    out.push_str("<button>Clear pending melee flank</button></form></details>");
    if d.level_in_class("Swashbuckler") >= 5 {
        out.push_str("<details><summary>Swashbuckler Dodge opponent</summary><p>This class designation is separate from the Dodge feat and applies only against the selected opponent's melee attacks.</p>");
        if let Some(target) = &d.class_play.tactics.swashbuckler_dodge_target {
            out.push_str("<p>Selected opponent: ");
            out.push_str(&super::ui::escape(target));
            out.push_str("</p>");
        }
        begin(out, id, d.class_play.revision, "swashbuckler_dodge_target");
        input(out, "Opponent actor ID", "target", "", "text");
        checked(
            out,
            "This designation occurs during an actual action",
            "during_action",
            false,
        );
        out.push_str("<button>Designate class Dodge opponent</button></form>");
        begin(out, id, d.class_play.revision, "swashbuckler_dodge_defense");
        input(out, "Attacker actor ID", "attacker", "", "text");
        checked(
            out,
            "This is a melee attack (including melee touch)",
            "melee_attack",
            true,
        );
        checked(
            out,
            "This attack denies Dexterity to AC",
            "denied_dexterity",
            false,
        );
        out.push_str("<button>Resolve the conditional Dodge AC bonus</button></form>");
        begin(out, id, d.class_play.revision, "swashbuckler_melee_defense");
        for (label, key, default, kind) in [
            ("Unique incoming attack ID", "event", "", "text"),
            ("Attacker actor ID", "attacker", "", "text"),
            ("Actual attack d20", "die", "", "number"),
            ("Complete attack bonus", "attack_bonus", "", "number"),
            (
                "Current complete AC for this attack",
                "supplied_ac",
                "",
                "number",
            ),
            (
                "Class Dodge already included in supplied AC",
                "included_class_bonus",
                "0",
                "number",
            ),
            (
                "Actual attack and defense source evidence",
                "source",
                "",
                "text",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        checked(
            out,
            "This attack denies Dexterity to AC",
            "denied_dexterity",
            false,
        );
        for (label, key) in [
            ("Weapon deals bludgeoning damage", "bludgeoning"),
            ("Weapon deals piercing damage", "piercing"),
            ("Weapon deals slashing damage", "slashing"),
        ] {
            checked(out, label, key, false);
        }
        checked(out,"Actual physical melee weapon attack, action, reach, concealment and other complete attack/AC facts are resolved","actual_attack_and_defenses",false);
        out.push_str(
            "<button>Resolve melee hit or miss and record hit for reactions/damage</button></form>",
        );
        for (event, result) in &d.class_play.tactics.swashbuckler_defenses {
            out.push_str(&format!(
                "<p>{}: {} attacked at {}; d20 {} + {} vs AC {}, class dodge {}, hit {}. {}</p>",
                super::ui::escape(event),
                super::ui::escape(&result.attacker),
                result.seconds,
                result.die,
                result.attack_bonus,
                result.resolved_ac,
                result.actual_class_bonus,
                result.hit,
                super::ui::escape(&result.source)
            ));
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Swashbuckler") >= 11 {
        out.push_str("<details><summary>Swashbuckler Lucky: next supported native attack</summary><p>Commit a conditional reroll before resolving a native melee weapon/natural/touch, single ray or Eldritch Blast attack. Only a failed matching attack or confirmation roll spends the shared daily Lucky use; the replacement is mandatory, even if worse. This does not reroll concealment, incorporeal ignore chances or spell resistance.</p>");
        begin(out, id, d.class_play.revision, "swashbuckler_lucky_attack");
        input(out, "Attack target actor ID", "target", "", "text");
        out.push_str("<label>Failed roll to replace<select name=\"lucky_phase\"><option value=\"attack\">Attack roll</option><option value=\"confirmation\">Critical confirmation</option></select></label>");
        input(out, "Replacement d20", "lucky_reroll", "", "number");
        out.push_str("<button>Queue conditional Lucky reroll</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "swashbuckler_lucky_attack_clear",
        );
        out.push_str("<button>Clear unused Lucky attack queue</button></form></details>");
        out.push_str("<details><summary>Swashbuckler Lucky: incoming spell save</summary><p>Select before the actual native spell save resolves. The final save drives damage, conditions and save-dependent abilities. It shares the daily Lucky use with attacks and other checks; SR, immunity or a waived save does not spend it.</p>");
        begin(out, id, d.class_play.revision, "swashbuckler_lucky_save");
        input(
            out,
            "Incoming casting event ID",
            "lucky_save_casting",
            "",
            "text",
        );
        out.push_str("<label>Spell save<select name=\"lucky_save_kind\"><option value=\"fortitude\">Fortitude</option><option value=\"reflex\">Reflex</option><option value=\"will\">Will</option></select></label>");
        input(
            out,
            "Mandatory replacement save d20",
            "lucky_save_reroll",
            "",
            "number",
        );
        out.push_str("<button>Queue conditional Lucky spell save</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "swashbuckler_lucky_save_clear",
        );
        out.push_str("<button>Clear unused Lucky save queue</button></form></details>");
        out.push_str("<details><summary>Swashbuckler Lucky: poison stage</summary><p>Choose an actual unresolved poison exposure on self. The secondary stage must already be due. This uses the same Lucky save queue and daily use as other checks; immunity or a successful original save spends nothing.</p>");
        begin(out, id, d.class_play.revision, "swashbuckler_lucky_poison");
        input(
            out,
            "Poison exposure index",
            "lucky_poison_index",
            "",
            "number",
        );
        checked(
            out,
            "Secondary stage (otherwise initial)",
            "lucky_poison_secondary",
            false,
        );
        input(
            out,
            "Mandatory replacement Fortitude d20",
            "lucky_poison_reroll",
            "",
            "number",
        );
        out.push_str("<button>Queue Lucky for this poison stage</button></form></details>");
        out.push_str("<details><summary>Swashbuckler Lucky: failed skill or ability check</summary><p>This calculates the failed original and mandatory replacement before task consequences are committed. It shares the daily use with Lucky attacks. It does not retry an already resolved trap, movement or other task.</p>");
        begin(out, id, d.class_play.revision, "swashbuckler_lucky_check");
        input(
            out,
            "Unique actual check event ID",
            "lucky_check_event",
            "",
            "text",
        );
        out.push_str("<label>Check kind<select name=\"lucky_check_kind\"><option value=\"skill\">Skill check</option><option value=\"ability\">Ordinary ability check</option></select></label>");
        input(
            out,
            "Skill name or ability abbreviation (STR/DEX/CON/INT/WIS/CHA)",
            "lucky_check_subject",
            "",
            "text",
        );
        input(out, "Actual check DC", "lucky_check_dc", "", "number");
        input(
            out,
            "Original failed check d20",
            "lucky_check_original",
            "",
            "number",
        );
        input(
            out,
            "Mandatory replacement d20",
            "lucky_check_reroll",
            "",
            "number",
        );
        out.push_str(
            "<button>Resolve Lucky check and spend the shared daily use</button></form></details>",
        );
    }
    out.push_str("<details><summary>Melee modes, Weapon Finesse &amp; nonlethal wounds</summary>");
    begin(out, id, d.class_play.revision, "nonlethal_wounds");
    input(
        out,
        "Nonlethal recipient actor ID",
        "target",
        "self",
        "text",
    );
    input(
        out,
        "Current nonlethal damage total",
        "nonlethal_total",
        "0",
        "number",
    );
    input(
        out,
        "Subset eligible for fast healing (exclude starvation etc.)",
        "nonlethal_eligible",
        "0",
        "number",
    );
    input(
        out,
        "Magically healable total (including fast-healable wounds)",
        "nonlethal_magical",
        "0",
        "number",
    );
    input(
        out,
        "Nonlethal damage source / scene record",
        "nonlethal_source",
        "",
        "text",
    );
    out.push_str("<button>Record current nonlethal wounds</button></form>");
    begin(out, id, d.class_play.revision, "weapon_finesse_choice");
    input(out, "Actual weapon equipment ID", "equipment", "", "text");
    checked(
        out,
        "Use Weapon Finesse on the next attack with this weapon (uncheck to clear)",
        "use_finesse",
        true,
    );
    input(
        out,
        "Actual shield armor-check penalty magnitude",
        "shield_check_penalty",
        "0",
        "number",
    );
    input(
        out,
        "Source of weapon sizing and current shield penalty",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This eligible weapon is appropriately sized and the shield penalty is current",
        "actual_context",
        false,
    );
    out.push_str("<button>Record next-attack Weapon Finesse choice</button></form>");
    for (weapon, choice) in &d.class_play.tactics.next_weapon_finesse {
        out.push_str(&format!(
            "<p>Pending Weapon Finesse: {}, shield penalty -{}. {}</p>",
            super::ui::escape(weapon),
            choice.shield_check_penalty,
            super::ui::escape(&choice.source)
        ));
    }
    begin(out, id, d.class_play.revision, "weapon_finesse_sequence");
    input(out, "Actual weapon equipment ID", "equipment", "", "text");
    input(
        out,
        "Ordered choices for upcoming attacks (DEX, STR, DEX)",
        "ability_sequence",
        "DEX",
        "text",
    );
    input(
        out,
        "Actual shield armor-check penalty magnitude",
        "shield_check_penalty",
        "0",
        "number",
    );
    input(
        out,
        "Actual weapon sizing, shield and attack-sequence source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This appropriately sized weapon and shield context apply to the intended attacks",
        "actual_context",
        false,
    );
    out.push_str("<button>Record ordered attack ability choices</button></form>");
    for (weapon, sequence) in &d.class_play.tactics.weapon_finesse_sequences {
        let modes = sequence
            .iter()
            .map(|choice| if choice.is_some() { "DEX" } else { "STR" })
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("<p>Pending ordered choices for {}: {}. Supported routine endings and the tracked own-turn end clear unused sequence entries. The single-attack form with its finesse box unchecked also clears them.</p>",super::ui::escape(weapon),modes));
    }
    begin(out, id, d.class_play.revision, "melee_damage_mode");
    out.push_str("<label>Selected melee weapon damage mode<select name=damage_mode><option value=lethal>Lethal</option><option value=nonlethal>Nonlethal</option></select></label><p>Changing the weapon's normal damage type gives -4 on the attack; Monk unarmed attacks choose either without that penalty. Lethal weapons converted to nonlethal do not gain nonlethal Sneak Attack.</p><button>Select mode for equipped melee weapon</button></form></details>");

    out.push_str("<details><summary>Rays, Magic Missile, Shield &amp; spell resistance</summary>");
    begin(out, id, d.class_play.revision, "single_ray_deliver");
    input(
        out,
        "Visual concealment percent (0-50)",
        "ray_visual_chance",
        "0",
        "number",
    );
    out.push_str("<p>The separate concealment field below is the nonvisual or unclassified chance. Blindsight can remove the visual component only; use the highest remaining chance once.</p>");
    input(
        out,
        "Native single-ray casting event ID",
        "blast_casting",
        "",
        "text",
    );
    input(out, "Target actor ID", "target", "", "text");
    for (label, key, default) in [
        ("Attack d20", "blast_attack", ""),
        ("Critical confirmation d20", "blast_confirmation", ""),
        ("Concealment percent", "blast_concealment", "0"),
        ("Concealment percentile", "blast_concealment_die", ""),
        ("Incorporeal percentile", "blast_incorporeal_die", ""),
        ("SR d20", "blast_sr", ""),
        ("Damage total", "blast_damage", ""),
    ] {
        input(out, label, key, default, "number");
    }
    checked(out, "Target is engaged in melee", "target_in_melee", false);
    checked(out, "Target lowered spell resistance", "sr_lowered", false);
    input(
        out,
        "Ordinary ray effect roll: d6 penalty, d4 drain or critical 2d4 total",
        "ray_effect_die",
        "",
        "number",
    );
    out.push_str("<button>Deliver one native single ray</button></form>");
    begin(out, id, d.class_play.revision, "drain_recovery_choices");
    out.push_str("<label>Victim's spell-recovery loss tracks, one class|level per line<textarea name=recovery_loss_choices></textarea></label><button>Queue recovery capacity choices</button></form>");
    begin(out, id, d.class_play.revision, "drain_prepared_choices");
    input(
        out,
        "Drained caster ID (self or registered external caster)",
        "target",
        "",
        "text",
    );
    out.push_str("<label>Victim's loss choices, one per line: self class|spell or class|level; external prepared copy ID<textarea name=prepared_loss_choices></textarea></label><button>Queue prepared spell losses for energy drain</button></form>");
    begin(out, id, d.class_play.revision, "external_spell_effect");
    input(
        out,
        "Successful committed external spell attempt ID",
        "external_attempt",
        "",
        "text",
    );
    checked(
        out,
        "This spell requires a single ranged attack roll",
        "external_ranged_attack",
        false,
    );
    input(
        out,
        "Ranged attack target actor ID",
        "external_target",
        "self",
        "text",
    );
    checked(
        out,
        "Externally resolved attack roll hit before miss chances",
        "external_attack_hit",
        false,
    );
    out.push_str("<label>Path from the actual external caster to the target<select name=external_attack_path><option value=clear>Clear</option><option value=obscured>Obscured, line of effect remains</option><option value=solid>Solid barrier</option><option value=transparent_solid>Transparent solid barrier</option></select></label>");
    out.push_str("<button>Create native effect from spent external spell</button></form>");
    begin(out, id, d.class_play.revision, "entropic_ranged_spell");
    input(
        out,
        "Incoming registered spell event ID",
        "incoming_casting",
        "",
        "text",
    );
    checked(
        out,
        "Effect requires a ranged attack roll against self",
        "requires_ranged_attack",
        false,
    );
    checked(
        out,
        "Ranged attack would otherwise hit",
        "otherwise_hit",
        false,
    );
    input(
        out,
        "Entropic Warding percentile",
        "ward_percentile",
        "",
        "number",
    );
    out.push_str("<button>Resolve incoming ranged spell deflection</button></form>");
    begin(out, id, d.class_play.revision, "entropic_trail_segment");
    input(
        out,
        "New journey segment identity",
        "trail_segment",
        "",
        "text",
    );
    out.push_str("<button>Record segment traversed under Entropic Warding</button></form>");
    begin(out, id, d.class_play.revision, "entropic_scent");
    checked(
        out,
        "Follow a scent trail rather than detect a nearby creature",
        "scent_tracking",
        false,
    );
    input(
        out,
        "Journey segment identity when tracking",
        "trail_segment",
        "",
        "text",
    );
    checked(
        out,
        "Ordinary scent rules succeeded",
        "ordinary_scent_success",
        false,
    );
    out.push_str("<button>Apply Entropic Warding scent interaction</button></form>");
    begin(out, id, d.class_play.revision, "stand_up_prone");
    input(out, "Standing actor ID", "target", "self", "text");
    checked(out, "Move action available", "move_available", false);
    checked(
        out,
        "Provoked standing-up reactions already resolved while prone, or none apply",
        "opportunities_resolved",
        false,
    );
    out.push_str("<button>Stand up from prone</button></form>");
    begin(out, id, d.class_play.revision, "actor_size_category");
    input(out, "External actor ID", "target", "", "text");
    out.push_str("<label>Current creature size<select name=creature_size><option value=fine>Fine</option><option value=diminutive>Diminutive</option><option value=tiny>Tiny</option><option value=small>Small</option><option value=medium>Medium</option><option value=large>Large</option><option value=huge>Huge</option><option value=gargantuan>Gargantuan</option><option value=colossal>Colossal</option></select></label><button>Record actual actor size</button></form>");
    begin(out, id, d.class_play.revision, "timed_level_restoration");
    input(out, "Restoration target actor ID", "target", "", "text");
    input(
        out,
        "Completed Restoration/Greater Restoration source event",
        "restoration_source",
        "",
        "text",
    );
    checked(
        out,
        "Restoration costs and delivery were already resolved externally",
        "completed_restoration",
        false,
    );
    out.push_str("<button>Record completed restoration of negative levels</button></form>");
    begin(out, id, d.class_play.revision, "vitriolic_acid");
    input(
        out,
        "Vitriolic acid source event ID",
        "acid_casting",
        "",
        "text",
    );
    input(
        out,
        "First subsequent acid d6",
        "acid_die_one",
        "",
        "number",
    );
    input(
        out,
        "Second subsequent acid d6",
        "acid_die_two",
        "",
        "number",
    );
    out.push_str("<button>Resolve due Vitriolic acid tick</button></form>");
    begin(out, id, d.class_play.revision, "magic_missile_allocate");
    input(
        out,
        "Magic Missile casting event ID",
        "missile_casting",
        "",
        "text",
    );
    out.push_str("<label>One target actor ID per missile, in order; first missile receives Edge<textarea name=\"missile_targets\"></textarea></label><label>Additional externally resolved Shield protection, one target actor ID per line (native active Shield is detected automatically)<textarea name=\"missile_shielded\"></textarea></label>");
    out.push_str("<label>External caster paths: one target ID | path per line (clear, obscured, solid or transparent_solid). Required for every distinct target of an external caster; self-cast spells use current scene paths.<textarea name=\"missile_source_paths\"></textarea></label>");
    checked(
        out,
        "All targets are visible and can be designated; none has total concealment",
        "visible_targets",
        false,
    );
    checked(
        out,
        "Applicable Shield effects were resolved for every target",
        "shield_status_resolved",
        false,
    );
    out.push_str("<button>Allocate every missile before defenses or damage</button></form>");
    begin(out, id, d.class_play.revision, "shield_dismiss");
    input(
        out,
        "Own active Shield casting event ID",
        "shield_casting",
        "",
        "text",
    );
    checked(
        out,
        "Standard action available",
        "standard_available",
        false,
    );
    checked(
        out,
        "Dismissal gesture available",
        "gesture_available",
        false,
    );
    out.push_str("<button>Dismiss this Shield source</button></form>");
    begin(out, id, d.class_play.revision, "record_move_action");
    checked(
        out,
        "One move action was resolved outside a native movement operation",
        "actual_move_action",
        false,
    );
    out.push_str("<button>Record spent move action</button></form>");
    begin(out, id, d.class_play.revision, "lower_spell_resistance");
    checked(
        out,
        "Standard action available to lower own spell resistance until next own turn",
        "standard_available",
        false,
    );
    out.push_str("<button>Lower own spell resistance</button></form>");
    if !d.class_play.tactics.pending_restored_sr.is_empty() {
        out.push_str("<p>Pending restored-SR checks from actual turn start:</p><ul>");
        for (casting, target) in &d.class_play.tactics.pending_restored_sr {
            out.push_str("<li>");
            out.push_str(&super::ui::escape(casting));
            out.push_str(" on ");
            out.push_str(&super::ui::escape(target));
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    begin(out, id, d.class_play.revision, "restored_spell_resistance");
    input(
        out,
        "Ongoing casting first encountered while SR was lowered",
        "sr_casting",
        "",
        "text",
    );
    input(out, "Recipient actor ID", "target", "self", "text");
    input(
        out,
        "Original caster's later SR-check d20 (not needed for SR-style immunity)",
        "restored_sr_die",
        "",
        "number",
    );
    checked(
        out,
        "External recipient's SR returned on its actual next turn (self uses native turn record)",
        "external_resistance_up",
        false,
    );
    out.push_str("<button>Resolve the single later SR chance</button></form></details>");

    out.push_str(
        "<details><summary>Encounter familiar synchronization &amp; touch delivery</summary>",
    );
    begin(out, id, d.class_play.revision, "encounter_familiar");
    input(out, "Master actor ID", "master", "self", "text");
    input(out, "Familiar actor ID", "familiar", "", "text");
    input(
        out,
        "Existing familiar relationship source",
        "relationship_source",
        "",
        "text",
    );
    out.push_str("<button>Record encounter familiar relationship</button></form>");
    begin(out, id, d.class_play.revision, "familiar_growth_sync");
    input(
        out,
        "Ordinary encounter familiar actor ID",
        "familiar",
        "",
        "text",
    );
    input(
        out,
        "Intelligence base already included (blank to reuse binding)",
        "included_intelligence",
        "",
        "number",
    );
    input(
        out,
        "Familiar natural-armor adjustment already included (exclude species armor)",
        "included_familiar_armor",
        "",
        "number",
    );
    input(out, "Current growth component source", "source", "", "text");
    checked(
        out,
        "Registered raw scores/normal AC exclude native ability and condition adjustments",
        "native_adjustments_excluded",
        false,
    );
    out.push_str("<p>Uses the printed familiar level 1–20 table. Supply both actual components initially; leave both blank to reuse a current binding. Species armor, other bonuses and ability damage/drain remain separate; touch AC is unchanged.</p><button>Synchronize familiar Intelligence and natural armor</button></form>");
    begin(out, id, d.class_play.revision, "familiar_finesse_fact");
    input(out, "Ordinary familiar actor ID", "familiar", "", "text");
    input(out, "Actual feat possession source", "source", "", "text");
    checked(
        out,
        "The familiar actually has Weapon Finesse",
        "has_finesse",
        false,
    );
    out.push_str("<p>Record the familiar's own feat, including a supported animal bonus feat. This does not copy the master's feat or grant a new one.</p><button>Record familiar Weapon Finesse fact</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "familiar_touch_attack_terms",
    );
    input(out, "Familiar actor ID", "familiar", "", "text");
    checked(
        out,
        "Choose Dexterity through actual Weapon Finesse",
        "use_finesse",
        false,
    );
    out.push_str("<p>Spell melee touch uses Strength by default. The familiar's natural-weapon higher-ability rule does not automatically apply. This calculates base terms; unwilling attack resolution remains incomplete.</p><button>Calculate familiar spell touch terms</button></form>");
    begin(out, id, d.class_play.revision, "familiar_master_level");
    input(out, "External master actor ID", "master", "", "text");
    input(
        out,
        "Effective familiar progression level",
        "effective_familiar_level",
        "",
        "number",
    );
    input(out, "Familiar progression source", "source", "", "text");
    out.push_str("<p>Self uses its current derived familiar progression, including supported class stacking. External masters need the effective familiar level, not total character level or caster level. Ordinary familiars gain SR level + 5 beginning at effective level 11; stronger SR sources do not stack.</p><button>Record external familiar progression</button></form>");
    begin(out, id, d.class_play.revision, "familiar_master_base_saves");
    input(out, "External master actor ID", "master", "", "text");
    for (label, key) in [
        ("Master base Fortitude", "fortitude_base"),
        ("Master base Reflex", "reflex_base"),
        ("Master base Will", "will_base"),
    ] {
        input(out, label, key, "", "number");
    }
    input(out, "Base-save source", "source", "", "text");
    checked(
        out,
        "These are base saves only, excluding ability, items, feats and other bonuses",
        "base_only",
        false,
    );
    out.push_str("<p>Self uses native class progression. Another actor's final save total is not its base save.</p><button>Record external master base saves</button></form>");
    begin(out, id, d.class_play.revision, "familiar_save_terms");
    input(out, "Ordinary familiar actor ID", "familiar", "", "text");
    out.push_str("<p>Requires a sourced ordinary familiar profile. Compares master base saves with normal familiar bases 2/2/0, then uses the familiar's own CON/DEX/WIS. This explains terms without overwriting registered defense totals or duplicating native typed bonuses.</p><button>Calculate familiar save terms</button></form>");
    begin(out, id, d.class_play.revision, "familiar_save_sync");
    input(out, "Ordinary familiar actor ID", "familiar", "", "text");
    for (label, key) in [
        (
            "Fortitude base already included (blank to reuse binding)",
            "fortitude_included_base",
        ),
        ("Reflex base already included", "reflex_included_base"),
        ("Will base already included", "will_included_base"),
    ] {
        input(out, label, key, "", "number");
    }
    input(out, "Current included-base source", "source", "", "text");
    checked(
        out,
        "Registered totals exclude native ability/condition and Augment Familiar adjustments",
        "native_modifiers_excluded",
        false,
    );
    out.push_str("<p>Replaces only base save components. Supply all three components for initial or changed totals; leave all blank to reuse a current binding. Other registered bonuses and spell resistance remain unchanged.</p><button>Synchronize familiar base saves</button></form>");
    begin(out, id, d.class_play.revision, "familiar_attack_terms");
    input(out, "Familiar actor ID", "familiar", "", "text");
    out.push_str("<p>Uses the master's total base attack bonus, the familiar's higher current Strength/Dexterity modifier and its actual size. This calculates natural melee base terms; it does not execute an attack or replace the animal's damage.</p><button>Calculate familiar natural attack terms</button></form>");
    begin(out, id, d.class_play.revision, "ordinary_familiar_hp");
    input(out, "Ordinary familiar actor ID", "familiar", "", "text");
    input(
        out,
        "Ordinary familiar HP-rule source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This is an ordinary familiar without a guardian/improved-familiar HP exception",
        "ordinary_confirmed",
        false,
    );
    out.push_str("<p>Record actual master/familiar HP and protections first. Maximum becomes floor(master non-temporary maximum / 2); existing missing HP and familiar temporary HP are preserved. This does not resurrect a dead actor or grant extra Constitution-based HP.</p><button>Synchronize ordinary familiar HP</button></form></details>");

    out.push_str("<details><summary>Confusion, Brimstone &amp; blind-melee resolution</summary>");
    begin(out, id, d.class_play.revision, "confusion_cannot_act");
    checked(
        out,
        "Current forced confusion behavior cannot be carried out",
        "required_action_impossible",
        false,
    );
    out.push_str("<button>Resolve impossible confusion behavior as babbling</button></form>");
    begin(out, id, d.class_play.revision, "confusion_turn");
    input(
        out,
        "Own-turn confusion percentile (record once)",
        "confusion_percentile",
        "",
        "number",
    );
    out.push_str("<button>Record own-turn confusion behavior</button></form>");
    begin(out, id, d.class_play.revision, "confusion_approach");
    input(
        out,
        "Closing destination grid X",
        "approach_x",
        "",
        "number",
    );
    input(
        out,
        "Closing destination grid Y",
        "approach_y",
        "",
        "number",
    );
    input(
        out,
        "Actual land path length in feet",
        "approach_feet",
        "",
        "number",
    );
    checked(
        out,
        "No melee or ranged weapon attack against the caster is currently possible",
        "weapon_attack_impossible",
        false,
    );
    checked(
        out,
        "A move action is available (including replacing an unused standard action)",
        "move_available",
        false,
    );
    checked(
        out,
        "The land path and destination are clear, with ordinary movement cost",
        "clear_land_path",
        false,
    );
    checked(
        out,
        "Movement opportunity attacks were resolved or none apply",
        "opportunities_resolved",
        false,
    );
    out.push_str("<button>Close with confusion caster</button></form>");
    begin(out, id, d.class_play.revision, "confusion_flee");
    input(
        out,
        "Running escape destination grid X",
        "flee_x",
        "",
        "number",
    );
    input(
        out,
        "Running escape destination grid Y",
        "flee_y",
        "",
        "number",
    );
    checked(
        out,
        "A full round is available and no five-foot step was taken",
        "full_round_available",
        false,
    );
    checked(
        out,
        "The entire straight land path is visible, clear and at ordinary movement cost",
        "clear_visible_land_path",
        false,
    );
    checked(
        out,
        "This is the fastest currently available escape route",
        "maximum_escape_route",
        false,
    );
    checked(
        out,
        "Running endurance permits this round, with any required checks/rest resolved",
        "endurance_resolved",
        false,
    );
    checked(
        out,
        "Movement opportunity attacks were resolved or none apply",
        "opportunities_resolved",
        false,
    );
    out.push_str("<button>Flee confusion caster by full-speed land run</button></form>");
    begin(out, id, d.class_play.revision, "confusion_behavior");
    input(out, "Confused actor ID", "target", "", "text");
    input(
        out,
        "Start-of-turn confusion percentile",
        "confusion_percentile",
        "",
        "number",
    );
    out.push_str("<button>Determine rolled confusion behavior</button></form>");
    begin(out, id, d.class_play.revision, "warlock_blast_dismiss");
    input(
        out,
        "Ongoing essence source event ID (condition, Brimstone or Vitriolic acid)",
        "blast_casting",
        "",
        "text",
    );
    checked(
        out,
        "Standard action available",
        "standard_available",
        false,
    );
    checked(
        out,
        "Dismissal gesture available",
        "gesture_available",
        false,
    );
    out.push_str("<button>Dismiss own ongoing blast invocation</button></form>");
    begin(out, id, d.class_play.revision, "brimstone_burning");
    input(out, "Burning target actor ID", "target", "", "text");
    input(out, "First burning d6", "burn_die_one", "", "number");
    input(out, "Second burning d6", "burn_die_two", "", "number");
    input(
        out,
        "Massive-damage Fortitude d20 if needed",
        "burn_massive",
        "",
        "number",
    );
    out.push_str("<button>Resolve due Brimstone burning</button></form>");
    begin(out, id, d.class_play.revision, "brimstone_extinguish");
    input(out, "Acting burning target ID", "target", "self", "text");
    checked(
        out,
        "Actor has a full-round action available",
        "full_round_available",
        false,
    );
    out.push_str("<button>Extinguish actor Brimstone flames</button></form>");
    begin(out, id, d.class_play.revision, "brimstone_suppression");
    input(
        out,
        "Brimstone burning source event ID",
        "burn_casting",
        "",
        "text",
    );
    checked(
        out,
        "Source is suppressed by antimagic at the victim",
        "suppressed",
        false,
    );
    out.push_str("<button>Record Brimstone suppression</button></form>");
    begin(out, id, d.class_play.revision, "blind_melee");
    input(out, "Next blind melee target ID", "target", "", "text");
    input(
        out,
        "Blindness concealment percentile (1-100)",
        "blind_die",
        "",
        "number",
    );
    input(
        out,
        "Blind-Fight reroll percentile if needed",
        "blind_retry",
        "",
        "number",
    );
    out.push_str("<button>Queue next blind melee concealment rolls</button></form></details>");
    if d.level_in_class("Warlock") > 0 {
        out.push_str("<details><summary>Warlock sustained invocations</summary>");
        begin(out, id, d.class_play.revision, "warlock_blast_deliver");
        input(
            out,
            "Visual concealment percent (0-50)",
            "blast_visual_chance",
            "0",
            "number",
        );
        out.push_str("<p>The target concealment field below is nonvisual or unclassified. Blindsight removes only the separate visual component; one roll uses the highest remaining chance.</p>");
        input(
            out,
            "Activated Eldritch Blast event ID",
            "blast_casting",
            "",
            "text",
        );
        input(out, "Ray target ID", "target", "", "text");
        for (label, key, default) in [
            ("Ranged touch attack d20", "blast_attack", ""),
            (
                "Critical confirmation d20 if threatened",
                "blast_confirmation",
                "",
            ),
            (
                "Target concealment percent (0-50)",
                "blast_concealment",
                "0",
            ),
            (
                "Concealment percentile if needed",
                "blast_concealment_die",
                "",
            ),
            ("Spell resistance d20 if needed", "blast_sr", ""),
            (
                "Damage total (double dice on confirmed critical)",
                "blast_damage",
                "",
            ),
            (
                "Massive-damage Fortitude d20 if needed",
                "blast_massive",
                "",
            ),
        ] {
            input(out, label, key, default, "number");
        }
        checked(out, "Target is engaged in melee", "target_in_melee", false);
        checked(
            out,
            "Target has lowered spell resistance",
            "sr_lowered",
            false,
        );
        input(
            out,
            "Separate incorporeal damage-ignore percentile if required",
            "blast_incorporeal_die",
            "",
            "number",
        );
        input(
            out,
            "Essence saving throw d20 if applicable",
            "blast_essence_save",
            "",
            "number",
        );
        checked(
            out,
            "Supply failed-save Repelling displacement facts",
            "repelling_facts",
            false,
        );
        for (label, key) in [
            ("Knockback d6", "repelling_die"),
            ("Distance travelled in feet", "repelling_feet"),
            ("Destination grid X", "repelling_x"),
            ("Destination grid Y", "repelling_y"),
        ] {
            input(out, label, key, "", "number");
        }
        checked(
            out,
            "Path goes directly away from the caster",
            "repelling_away",
            false,
        );
        checked(
            out,
            "A solid object stops the target",
            "repelling_collision",
            false,
        );
        input(
            out,
            "Collision d6 results, separated by spaces",
            "repelling_dice",
            "",
            "text",
        );
        out.push_str("<p>Deliver in the activation second. The frozen event supplies the base or Eldritch Spear range; Sickening, Frightful, Hellrime, Beshadowed, Brimstone, Bewitching, Noxious, Vitriolic and Utterdark Blast are supported; objects and other blast modifiers remain unsupported.</p><button>Resolve one activated Eldritch Blast ray</button></form>");
        begin(out, id, d.class_play.revision, "warlock_walk_unseen_attack");
        input(
            out,
            "Actual external hostile action source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Direct creature attack or spell including a perceived foe",
            "direct_attack_or_foe_spell",
            false,
        );
        out.push_str("<button>End Walk Unseen for the recorded hostile action</button></form>");
        begin(out, id, d.class_play.revision, "ninja_observer");
        input(out, "Opponent ID for invisible melee", "target", "", "text");
        input(out, "Current observer fact source", "source", "", "text");
        for (label, key) in [
            ("Opponent sees the invisible attacker", "sees_ninja"),
            ("Opponent is nonsighted", "nonsighted"),
            ("Opponent has Blind-Fight", "blind_fight"),
            (
                "Opponent retains Dexterity via Uncanny Dodge",
                "uncanny_dodge",
            ),
        ] {
            checked(out, label, key, false);
        }
        input(
            out,
            "Dodge bonus already included in opponent AC",
            "dodge_bonus",
            "0",
            "number",
        );
        out.push_str("<button>Record invisible-melee opponent facts</button></form>");
        begin(out, id, d.class_play.revision, "warlock_spiderwalk_profile");
        checked(
            out,
            "Hands free for Spider Climb traversal",
            "hands_free",
            false,
        );
        out.push_str(
            "<button>Resolve Spiderwalk traversal and web immunity profile</button></form>",
        );
        begin(
            out,
            id,
            d.class_play.revision,
            "warlock_fell_flight_profile",
        );
        out.push_str(
            "<button>Resolve current Fell Flight speed and maneuverability</button></form>",
        );
        begin(out, id, d.class_play.revision, "warlock_voidsense_location");
        input(
            out,
            "Target ID for blindsense location",
            "target",
            "",
            "text",
        );
        checked(
            out,
            "Nonvisual sensory conditions permit detection",
            "nonvisual_conditions_allow",
            false,
        );
        out.push_str("<button>Resolve active Voidsense location</button></form>");
        begin(out, id, d.class_play.revision, "warlock_invocation_vision");
        input(out, "Observed target ID", "target", "", "text");
        for (label, key) in [
            (
                "Otherwise visible: hiding, geometry and other obstructions resolved",
                "otherwise_visible",
            ),
            ("Unlit area", "unlit"),
            ("Magical darkness", "magical_darkness"),
            ("Target invisible", "invisible"),
        ] {
            checked(out, label, key, false);
        }
        out.push_str("<button>Resolve active invocation vision</button></form>");
        begin(out, id, d.class_play.revision, "warlock_luck_save_sync");
        checked(out,"First sync: entered self saves exclude Dark One's Own Luck; all other Luck sources are in the character","exclude_invocation",false);
        out.push_str("<p>Initialize provenance once. Supported spell and effective-save consumers refresh the contribution live. Re-entered manual saves require a new baseline confirmation.</p><button>Initialize or synchronize invocation save provenance</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "warlock_invocation_suppression",
        );
        checked(
            out,
            "Spell-like invocations suppressed",
            "suppressed",
            d.class_play.tactics.warlock_invocations_suppressed,
        );
        out.push_str("<button>Record invocation suppression</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "warlock_skill_invocation_start",
        );
        out.push_str("<label>Blast essence (only for Eldritch Blast)<select name=\"blast_essence\"><option value=\"\">No essence</option><option value=\"sickening_blast\">Sickening Blast (must be known)</option><option value=\"frightful_blast\">Frightful Blast (must be known)</option><option value=\"repelling_blast\">Repelling Blast (must be known)</option><option value=\"utterdark_blast\">Utterdark Blast (must be known)</option><option value=\"vitriolic_blast\">Vitriolic Blast (must be known)</option><option value=\"noxious_blast\">Noxious Blast (must be known)</option><option value=\"bewitching_blast\">Bewitching Blast (must be known)</option><option value=\"brimstone_blast\">Brimstone Blast (must be known)</option><option value=\"beshadowed_blast\">Beshadowed Blast (must be known)</option><option value=\"hellrime_blast\">Hellrime Blast (must be known)</option></select></label>");
        out.push_str("<label>Blast shape (only for Eldritch Blast)<select name=\"blast_shape\"><option value=\"\">Unmodified ray</option><option value=\"eldritch_spear\">Eldritch Spear (must be known)</option></select></label>");
        out.push_str("<label>Known invocation<select name=\"invocation\"><option>Entropic Warding</option><option>Beguiling Influence</option><option>Leaps and Bounds</option><option>Dark One's Own Luck</option><option>Devil's Sight</option><option>See the Unseen</option><option>Voidsense</option><option>Fell Flight</option><option>Spiderwalk</option><option>Walk Unseen</option><option>Eldritch Blast</option></select></label><label>Luck save (only for Dark One's Own Luck)<select name=\"luck_save\"><option value=\"\">No save choice</option><option value=\"fortitude\">Fortitude</option><option value=\"reflex\">Reflex</option><option value=\"will\">Will</option></select></label>");
        for (key, options) in [
            ("armor_weight", &["none", "light", "medium", "heavy"][..]),
            ("shield_weight", &["none", "light", "heavy", "tower"][..]),
        ] {
            out.push_str(&format!("<label>{key}<select name=\"{key}\">"));
            for option in options {
                out.push_str(&format!("<option>{option}</option>"));
            }
            out.push_str("</select></label>");
        }
        for (label, key, default) in [
            ("Armor failure percent", "armor_failure", "0"),
            ("Shield failure percent", "shield_failure", "0"),
            ("Arcane failure percentile when needed", "failure_die", ""),
            (
                "Defensive Concentration d20 if declared",
                "defensive_die",
                "",
            ),
        ] {
            input(out, label, key, default, "number");
        }
        checked(
            out,
            "Standard action available",
            "standard_available",
            false,
        );
        checked(
            out,
            "Somatic components available",
            "somatic_available",
            false,
        );
        for index in 0..4 {
            input(
                out,
                "Resolved invocation injury hit ID (optional)",
                &format!("invocation_injury_{index}"),
                "",
                "text",
            );
            input(
                out,
                "Injury Concentration d20",
                &format!("invocation_injury_die_{index}"),
                "",
                "number",
            );
        }
        out.push_str("<button>Attempt at-will invocation</button></form>");
        for (name, effect) in &d.class_play.tactics.warlock_skill_invocations {
            out.push_str(&format!(
                "<p>{}: original CL {}, expires at second {}.</p>",
                super::ui::escape(name),
                effect.caster_level,
                effect.expires
            ));
            begin(
                out,
                id,
                d.class_play.revision,
                "warlock_skill_invocation_dismiss",
            );
            input(out, "Invocation to dismiss", "invocation", name, "text");
            checked(
                out,
                "Standard action available",
                "standard_available",
                false,
            );
            out.push_str("<button>Dismiss invocation</button></form>");
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Warlock invocation acquisition</summary><p>Record choices in acquisition order. An optional replacement must be the same or a lower grade than the old invocation. Learning does not activate an effect.</p>");
        begin(out, id, d.class_play.revision, "warlock_invocation_learn");
        out.push_str("<label>New invocation<select name=\"learned_invocation\">");
        for (name, grade) in pcgen_core::warlock::invocation_catalog() {
            let name = super::ui::escape(name);
            out.push_str(&format!(
                "<option value=\"{name}\">{name} ({grade:?})</option>"
            ));
        }
        out.push_str("</select></label>");
        input(
            out,
            "Previously known invocation to replace (optional)",
            "replace_old",
            "",
            "text",
        );
        input(
            out,
            "Replacement invocation (optional)",
            "replace_new",
            "",
            "text",
        );
        out.push_str("<button>Record next invocation acquisition</button></form>");
        for (level, choice) in &d.warlock_invocations {
            out.push_str(&format!(
                "<p>Warlock {}: learned {}.</p>",
                level,
                super::ui::escape(&choice.learned)
            ));
        }
        out.push_str("</details>");
        if d.level_in_class("Warlock") >= 12 {
            out.push_str("<details><summary>Imbue Item spell prerequisite</summary><p>A failed check pauses crafting and locks this spell until a new character level. No gp or XP is spent by this check.</p>");
            begin(out, id, d.class_play.revision, "warlock_imbue_spell");
            input(out, "Crafting project ID", "project", "", "text");
            out.push_str("<label>Corresponding acquired feat<select name=\"creation_feat\">");
            for feat in [
                "Brew Potion",
                "Craft Magic Arms and Armor",
                "Craft Rod",
                "Craft Staff",
                "Craft Wand",
                "Craft Wondrous Item",
                "Forge Ring",
                "Scribe Scroll",
            ] {
                out.push_str(&format!("<option>{feat}</option>"));
            }
            out.push_str("</select></label>");
            input(out, "Required catalog spell", "required_spell", "", "text");
            input(out, "Required spell level", "required_level", "0", "number");
            checked(out, "Divine spell prerequisite", "divine", false);
            input(
                out,
                "Use Magic Device d20 (blank to take 10 with Deceive Item)",
                "imbue_die",
                "",
                "number",
            );
            out.push_str("<button>Resolve spell prerequisite substitution</button></form>");
            for attempt in &d.warlock_imbue_item.attempts {
                out.push_str(&format!(
                    "<p>{}: {} — {} vs DC {}, success {}, character level {}.</p>",
                    super::ui::escape(&attempt.project),
                    super::ui::escape(&attempt.spell),
                    attempt.total,
                    attempt.dc,
                    attempt.succeeded,
                    attempt.character_level
                ));
            }
            out.push_str("</details>");
        }
        out.push_str("<details><summary>Warlock supernatural suppression</summary>");
        begin(out, id, d.class_play.revision, "warlock_suppression");
        checked(
            out,
            "Supernatural features suppressed",
            "suppressed",
            d.class_play.tactics.warlock_supernatural_suppressed,
        );
        out.push_str("<button>Record Warlock suppression</button></form></details>");
        if d.level_in_class("Warlock") >= 8 {
            out.push_str("<details><summary>Fiendish Resilience</summary>");
            begin(out, id, d.class_play.revision, "warlock_resilience_start");
            out.push_str("<button>Activate daily resilience as a free action</button></form>");
            if let Some(effect) = &d.class_play.tactics.warlock_resilience {
                out.push_str(&format!(
                    "<p>Fast healing {}; expires at second {}; last accounted own turn {}.</p>",
                    effect.fast_healing, effect.expires, effect.last_turn
                ));
                begin(out, id, d.class_play.revision, "warlock_resilience_turn");
                input(
                    out,
                    "Eligible missing HP (exclude starvation, thirst and suffocation)",
                    "eligible_wounds",
                    "0",
                    "number",
                );
                out.push_str("<button>Resolve at actual own-turn start</button></form>");
            }
            out.push_str("</details>");
        }
        if d.level_in_class("Warlock") >= 10 {
            out.push_str("<details><summary>Warlock permanent energy resistance</summary>");
            if let Some(energies) = d.warlock_energy_resistance {
                out.push_str(&format!("<p>Permanent types: {:?}, {:?}. Native resistance {} unless supernatural power is suppressed.</p>",energies[0],energies[1],if d.level_in_class("Warlock")>=20 {10} else {5}));
            } else {
                begin(out, id, d.class_play.revision, "warlock_energy_select");
                for (key, label) in [
                    ("first_energy", "First permanent energy type"),
                    ("second_energy", "Second permanent energy type"),
                ] {
                    out.push_str(&format!("<label>{label}<select name=\"{key}\">"));
                    for energy in ["acid", "cold", "electricity", "fire", "sonic"] {
                        out.push_str(&format!("<option value=\"{energy}\">{energy}</option>"));
                    }
                    out.push_str("</select></label>");
                }
                out.push_str("<p>Choose two different types. This choice cannot be changed.</p><button>Record permanent energy types</button></form>");
            }
            out.push_str("</details>");
        }
    }
    out.push_str("<details><summary>Actual turns and recorded actions</summary><p>Initialize before reactions occur. Off-turn immediate use prevents swift/immediate actions until after the next own turn. Immediate actions cannot be used while flat-footed. Record actual turn boundaries; advancing seconds does not repay this debt. Supported class casting, willing theft and stolen spell/SLA activation record standard/full-round expenditure and constrain subsequent supported actions. The encounter-wide action budget remains incomplete.</p>");
    if let Some(ledger) = &d.class_play.tactics.reactive_actions {
        out.push_str(&format!(
            "<p>Own turn {}; open {}; swift spent {}; blocked through own turn {:?}.</p>",
            ledger.turn, ledger.own_turn_open, ledger.swift_used, ledger.blocked_through_turn
        ));
        out.push_str(&format!("<p>Native Dimension Door/Abundant Step post-use action lock: {}. Stored own-turn identity {:?}; beginning the next actual own turn releases a tracked lock, advancing seconds alone does not.</p>",d.class_play.dimension_door_action_turn==Some(ledger.turn),d.class_play.dimension_door_action_turn));
        let moves = d
            .class_play
            .tactics
            .own_move_actions
            .filter(|(turn, _)| *turn == ledger.turn)
            .map_or(0, |(_, count)| count);
        out.push_str(&format!("<p>Standard action recorded this turn: {}. Recorded move-action portions: {}. Charge recorded this turn: {}. SR-lowering standard action recorded this turn: {}.</p>",d.class_play.tactics.own_standard_action_turn==Some(ledger.turn),moves,d.class_play.tactics.native_charge_turn==Some(ledger.turn),d.class_play.tactics.lowered_spell_resistance_turn==Some(ledger.turn)));
        begin(out, id, d.class_play.revision, "reactive_begin");
        input(out, "New actual own-turn ID", "turn_id", "", "text");
        checked(
            out,
            "Keep previously lowered SR down across this turn boundary",
            "keep_sr_lowered",
            false,
        );
        checked(
            out,
            "Spend this new turn's available standard action to keep SR down",
            "sr_standard_available",
            false,
        );
        out.push_str("<button>Begin own action turn</button></form>");
        begin(out, id, d.class_play.revision, "reactive_end");
        out.push_str("<button>End own action turn</button></form>");
    } else {
        begin(out, id, d.class_play.revision, "reactive_init");
        out.push_str(
            "<button>Initialize actual swift/immediate tracking outside own turn</button></form>",
        );
    }
    out.push_str("</details>");
    if d.level_in_class("Spellthief") > 0 {
        if d.level_in_class("Spellthief") >= 2 {
            out.push_str("<details><summary>Steal Spell Effect: willing touch</summary><p>This entry transfers native source-bound ongoing spell conditions. Original caster level must not exceed Spellthief level plus Charisma modifier. Effects immune to Dispel Magic cannot be stolen. If the original caster could not legally affect the thief, the original target still loses the effect temporarily.</p>");
            begin(out, id, d.class_play.revision, "spelltheft_effect_touch");
            input(out, "Willing target actor ID", "target", "", "text");
            input(
                out,
                "Requested active source casting ID (blank for random)",
                "casting",
                "",
                "text",
            );
            input(
                out,
                "Uniform GM random selection roll if needed",
                "random",
                "",
                "number",
            );
            checked(
                out,
                "Original spell is vulnerable to Dispel Magic",
                "dispelable",
                false,
            );
            checked(out,"Original caster could legally affect self, including body/type/immunity restrictions","can_affect_self",false);
            checked(
                out,
                "Standard action available",
                "standard_available",
                false,
            );
            out.push_str("<button>Transfer or suppress one source spell effect</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_effect_queue");
            input(
                out,
                "Target of already queued Sneak Attack",
                "target",
                "",
                "text",
            );
            input(
                out,
                "Requested source casting ID (blank for random)",
                "casting",
                "",
                "text",
            );
            input(out, "GM random roll if needed", "random", "", "number");
            checked(
                out,
                "Original spell vulnerable to Dispel Magic",
                "dispelable",
                false,
            );
            checked(
                out,
                "Original caster could legally affect self",
                "can_affect_self",
                false,
            );
            out.push_str("<button>Declare next-attack spell-effect theft: forgo one distinct d6</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_effect_clear");
            out.push_str("<button>Clear spell-effect theft declaration</button></form>");
            for (key, effect) in &d.class_play.tactics.stolen_spell_effects {
                out.push_str(&format!("<p>Effect theft {}; source {}; original target {}; gained {}; returns by second {}.</p>",escape(key),escape(&effect.casting),escape(&effect.target),effect.gained,effect.returns_at));
            }
            out.push_str("</details>");
        }
        if d.level_in_class("Spellthief") >= 5 {
            out.push_str("<details><summary>Steal Spell-Like Ability</summary><p>Spell-backed SLAs use separate original-owner resources. Maximum level is one-third Spellthief level. Transfer one currently usable charge; use it within one minute. The donor is blocked until that use is attempted or expires.</p>");
            super::source_resource_forms::sla_registration(out, id, d);
            begin(out, id, d.class_play.revision, "spelltheft_sla_touch");
            input(out, "Willing owner actor ID", "target", "", "text");
            input(
                out,
                "Requested source ability ID (blank for random)",
                "ability_id",
                "",
                "text",
            );
            input(out, "GM random roll if needed", "random", "", "number");
            checked(
                out,
                "Standard action available",
                "standard_available",
                false,
            );
            spelleater_consumption_controls(out, d, true);
            out.push_str("<button>Steal one SLA use by willing touch</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_sla_queue");
            input(
                out,
                "Target of already queued Sneak Attack",
                "target",
                "",
                "text",
            );
            input(
                out,
                "Requested source SLA ID (blank for random)",
                "ability_id",
                "",
                "text",
            );
            input(
                out,
                "Uniform GM random roll if needed",
                "random",
                "",
                "number",
            );
            spelleater_consumption_controls(out, d, true);
            out.push_str("<button>Declare next-attack SLA theft: forgo one distinct Sneak Attack d6</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_sla_clear");
            out.push_str("<button>Clear SLA-theft attack declaration</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_sla_use");
            input(out, "Stored stolen SLA ID", "stored_id", "", "text");
            input(
                out,
                "Defensive activation Concentration d20 if declared",
                "defensive_die",
                "",
                "number",
            );
            for index in 0..4 {
                input(
                    out,
                    "Resolved weapon hit ID or damage:index (optional)",
                    &format!("sla_injury_{index}"),
                    "",
                    "text",
                );
                input(
                    out,
                    "Injury Concentration d20",
                    &format!("sla_injury_die_{index}"),
                    "",
                    "number",
                );
            }
            checked(
                out,
                "Original activation action available",
                "action_available",
                false,
            );
            checked(out, "SLA currently suppressed", "suppressed", false);
            input(
                out,
                "Actual environmental Concentration checks (JSON array)",
                "sla_environment",
                "[]",
                "text",
            );
            out.push_str("<button>Attempt one stolen SLA use</button></form>");
            super::source_resource_forms::sla_attempt(out, id, d);
            for (key, ability) in &d.class_play.tactics.stolen_spell_like {
                out.push_str(&format!(
                    "<p>Stored {}: {}; original owner {}; expires {}.</p>",
                    escape(key),
                    escape(&ability.ability.spell),
                    escape(&ability.owner),
                    ability.expires
                ));
                if let Some(snapshot) = &ability.owner_snapshot {
                    out.push_str(&format!("<p>Original source captured at {}: type {}; body {:?}; incorporeal {}; spirit {:?}. Later source-state changes require adjudication before activation.</p>",snapshot.seconds,escape(&snapshot.creature_type),snapshot.body,snapshot.incorporeal,snapshot.spirit));
                } else {
                    out.push_str("<p>Legacy stolen SLA: original spirit/corporeality snapshot unavailable. The thief's body is not used as replacement evidence.</p>");
                }
            }
            out.push_str("</details>");
        }
        if d.level_in_class("Spellthief") >= 15 {
            out.push_str("<details><summary>Steal Spell Resistance: willing touch</summary><p>Target SR decreases by five; gained SR is the lesser of target's original SR and five plus Spellthief level. Duration equals Charisma modifier rounds, minimum one, capped by a temporary source's lifetime.</p>");
            begin(out, id, d.class_play.revision, "spelltheft_sr_touch");
            input(
                out,
                "Willing target with registered spell defenses",
                "target",
                "",
                "text",
            );
            input(out, "Actual spell-resistance source", "source", "", "text");
            input(
                out,
                "Temporary SR source expiration second (blank for permanent)",
                "source_expires",
                "",
                "number",
            );
            checked(
                out,
                "Standard action available",
                "standard_available",
                false,
            );
            out.push_str("<button>Steal spell resistance by willing touch</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_sr_queue");
            input(
                out,
                "Target of already queued Sneak Attack",
                "target",
                "",
                "text",
            );
            input(out, "Actual SR source", "source", "", "text");
            input(
                out,
                "Temporary source expiration second, if any",
                "source_expires",
                "",
                "number",
            );
            out.push_str("<button>Declare next-attack SR theft: forgo three distinct Sneak Attack d6</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_sr_clear");
            out.push_str("<button>Clear SR-theft attack declaration</button></form>");
            for effect in &d.class_play.tactics.stolen_spell_resistance {
                out.push_str(&format!(
                    "<p>Target {}; original SR {}; gained SR {}; returns/expires at second {}.</p>",
                    escape(&effect.target),
                    effect.original,
                    effect.gained,
                    effect.expires
                ));
            }
            out.push_str("</details>");
        }
        if d.level_in_class("Spellthief") >= 3 {
            out.push_str("<details><summary>Steal Energy Resistance: willing touch</summary><p>Gain resistance 10/20/30 at Spellthief 3/11/19 for one minute, capped by a temporary source's lifetime. Target resistance decreases, but target energy immunity remains. Same-energy benefits do not stack.</p>");
            begin(out, id, d.class_play.revision, "spelltheft_energy_touch");
            input(out, "Willing target actor ID", "target", "", "text");
            input(
                out,
                "Actual resistance/immunity source",
                "source",
                "",
                "text",
            );
            out.push_str("<label>Energy<select name=energy><option value=''>Random eligible type</option><option value=acid>Acid</option><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option><option value=sonic>Sonic</option></select></label>");
            input(
                out,
                "GM random roll 1 through eligible type count, if needed",
                "random",
                "",
                "number",
            );
            input(
                out,
                "Temporary source expires at encounter second (blank for permanent source)",
                "source_expires",
                "",
                "number",
            );
            checked(
                out,
                "Standard action available",
                "standard_available",
                false,
            );
            out.push_str("<button>Steal energy resistance by willing touch</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_energy_queue");
            input(
                out,
                "Target of already queued Sneak Attack",
                "target",
                "",
                "text",
            );
            input(out, "Resistance/immunity source", "source", "", "text");
            out.push_str("<label>Energy<select name=energy><option value=''>Random</option><option value=acid>Acid</option><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option><option value=sonic>Sonic</option></select></label>");
            input(out, "GM random roll if needed", "random", "", "number");
            input(
                out,
                "Temporary source expiration second, if any",
                "source_expires",
                "",
                "number",
            );
            out.push_str("<button>Declare next-attack energy theft: forgo one distinct Sneak Attack d6</button></form>");
            begin(out, id, d.class_play.revision, "spelltheft_energy_clear");
            out.push_str("<button>Clear next-attack energy theft</button></form>");
            for effect in &d.class_play.tactics.stolen_energy_resistance {
                out.push_str(&format!(
                    "<p>{:?} resistance {} from {}; expires at second {}.</p>",
                    effect.energy,
                    effect.amount,
                    escape(&effect.target),
                    effect.expires
                ));
            }
            out.push_str("</details>");
        }
        out.push_str("<details><summary>Spellthief own spells known</summary><p>Select during class-level acquisition. Printed known-spell limits, eligible lists and Charisma/bonus-slot entry conditions apply. Trickster uses Bard known-spell capacity from class level 1, including cantrips through sixth-level spells as unlocked. Optional Spellthief replacement remains once at class levels 12, 15 and 18, at the same spell level and at least two levels below the highest currently castable level.</p>");
        begin(out, id, d.class_play.revision, "spellthief_learn");
        input(
            out,
            "New accessible Spellthief spell name",
            "spell",
            "",
            "text",
        );
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
        {
            input(
                out,
                "Combined-list spell level (optional; must occur on the Spellthief or Bard list)",
                "list_level",
                "",
                "number",
            );
        }
        input(
            out,
            "Known Spellthief spell to replace (blank for a new acquisition)",
            "replace",
            "",
            "text",
        );
        checked(
            out,
            "Selecting while acquiring this class level's new spells known",
            "at_acquisition",
            false,
        );
        out.push_str("<button>Record own-spell choice</button></form>");
        for (level, record) in &d.spellthief_replacements {
            out.push_str(&format!(
                "<p>Level {} replacement: {} → {}, spell level {}.</p>",
                level,
                escape(&record.old_spell),
                escape(&record.new_spell),
                record.level
            ));
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Spellthief: source spell resources and willing touch</summary><p>Register actual prepared copies or known spontaneous spells once. These records are separate from spell-like abilities and powers. Storage uses half-level units for cantrips; stolen energy lasts one hour.</p>");
        super::source_resource_forms::spells(out, id, d);
        begin(out, id, d.class_play.revision, "spelltheft_willing");
        input(out, "Willing target actor ID", "target", "", "text");
        input(
            out,
            "Requested exact resource ID (blank for random selection)",
            "resource",
            "",
            "text",
        );
        input(
            out,
            "GM uniform random roll 1 through eligible resource count, if needed",
            "random",
            "",
            "number",
        );
        out.push_str("<label>Stored spell IDs to lose, one per line<textarea name=discard></textarea></label>");
        checked(
            out,
            "Standard action available for willing touch",
            "standard_available",
            false,
        );
        spelleater_consumption_controls(out, d, false);
        out.push_str("<button>Steal one spell resource by willing touch</button></form>");
        begin(out, id, d.class_play.revision, "spelltheft_attack_queue");
        input(
            out,
            "Target of already queued Sneak Attack",
            "target",
            "",
            "text",
        );
        input(
            out,
            "Requested exact spell resource ID",
            "resource",
            "",
            "text",
        );
        input(
            out,
            "Uniform GM random roll if requested resource is unavailable",
            "random",
            "",
            "number",
        );
        out.push_str("<label>Stored spell IDs to lose if capacity requires, one per line<textarea name=discard></textarea></label>");
        spelleater_consumption_controls(out, d, false);
        out.push_str("<button>Declare Steal Spell: forgo first Sneak Attack d6</button></form>");
        begin(out, id, d.class_play.revision, "spelltheft_attack_clear");
        out.push_str("<button>Clear next-attack theft declaration</button></form>");
        begin(out, id, d.class_play.revision, "spelltheft_cast");
        input(out, "Stored stolen spell ID", "stored_id", "", "text");
        if d.level_in_class("Spellthief") >= 20 {
            checked(out,"Immediately reuse just-absorbed energy (requires unchanged reaction window and available immediate action)","immediate_absorption",false);
            if let Some(window) = &d.class_play.tactics.immediate_absorption {
                out.push_str(&format!(
                    "<p>Absorption reaction: {}, valid only at revision {} (current {}).</p>",
                    escape(&window.spell_id),
                    window.available_revision,
                    d.class_play.revision
                ));
            }
        }
        input(out,"Optional own known Spellthief spell to cast using this energy (blank casts stolen spell)","own_spell","","text");
        out.push_str("<label>Actual armor for own-spell conversion<select name=armor_weight><option value=none>None</option><option value=light>Light</option><option value=medium>Medium</option><option value=heavy>Heavy</option></select></label><label>Actual shield for own-spell conversion<select name=shield_weight><option value=none>None</option><option value=light>Light</option><option value=heavy>Heavy</option><option value=tower>Tower</option></select></label>");
        for (label, key) in [
            (
                "This is a subsequent turn after the theft",
                "subsequent_turn",
            ),
            (
                "Original required casting action is available",
                "action_available",
            ),
            (
                "All original verbal/somatic/material/XP/focus requirements can be supplied",
                "components_available",
            ),
        ] {
            checked(out, label, key, false);
        }
        for (label, key, default) in [
            ("Actual armor arcane failure percent", "armor_failure", "0"),
            (
                "Actual shield arcane failure percent",
                "shield_failure",
                "0",
            ),
            ("Arcane failure percentile if required", "failure_die", ""),
            ("Deaf verbal casting percentile if required", "deaf_die", ""),
            (
                "Defensive casting Concentration d20, if declared",
                "defensive_die",
                "",
            ),
        ] {
            input(out, label, key, default, "number");
        }
        out.push_str("<button>Attempt stored spell casting; consume energy even on casting failure</button></form>");
        for (id, spell) in &d.class_play.tactics.stolen_spells {
            out.push_str(&format!(
                "<p>Stored {}: {}; level {}; owner {}; expires at {}.</p>",
                escape(id),
                escape(&spell.spell.spell),
                spell.spell.level,
                escape(&spell.owner),
                spell.expires
            ));
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 9 {
        out.push_str("<details><summary>Spellthief Arcane Sight</summary><p>Swift spell-like activation; separate Charisma-based daily uses, minimum one. No continuing concentration. Visible aura location and power are revealed immediately within 120 feet. This does not identify exact spell names.</p>");
        begin(out, id, d.class_play.revision, "spellthief_arcane_start");
        checked(out, "Currently during my own action", "own_action", false);
        checked(out, "Swift action available", "swift_available", false);
        checked(
            out,
            "Spell-like ability suppressed",
            "sla_suppressed",
            false,
        );
        out.push_str("<button>Activate Arcane Sight (one daily use)</button></form>");
        if let Some(effect) = &d.class_play.tactics.spellthief_arcane_sight {
            out.push_str(&format!(
                "<p>Caster level {}; expires at encounter second {}.</p>",
                effect.caster_level, effect.expires
            ));
            begin(out, id, d.class_play.revision, "spellthief_arcane_scan");
            checked(
                out,
                "Arcane Sight currently suppressed",
                "sla_suppressed",
                false,
            );
            render_magic_aura_inputs(out);
            out.push_str("<button>Read visible aura facts immediately</button></form>");
            begin(out, id, d.class_play.revision, "spellthief_arcane_focus");
            input(out, "Observed creature ID", "target", "", "text");
            input(
                out,
                "GM capability and remaining-use source",
                "source",
                "",
                "text",
            );
            for (label, key) in [
                ("Standard action available", "standard_available"),
                ("Creature actually visible to current senses", "visible"),
                ("Arcane Sight suppressed", "sla_suppressed"),
                ("Creature has arcane spellcasting", "has_arcane"),
                ("Creature has divine spellcasting", "has_divine"),
                ("Creature has spell-like abilities", "has_sla"),
            ] {
                checked(out, label, key, false);
            }
            for (label, key) in [
                (
                    "Highest currently available arcane spell level (blank if none)",
                    "arcane_level",
                ),
                (
                    "Highest currently available divine spell level (blank if none)",
                    "divine_level",
                ),
                (
                    "Highest currently available SLA spell level (blank if none)",
                    "sla_level",
                ),
            ] {
                input(out, label, key, "", "number");
            }
            out.push_str("<button>Focus on one creature and reveal permitted capability information</button></form>");
            begin(out, id, d.class_play.revision, "spellthief_arcane_end");
            checked(
                out,
                "Standard action available for early dismissal",
                "standard_available",
                false,
            );
            out.push_str("<button>End Arcane Sight</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 2
        || d.level_in_class("Warlock") >= 2
        || d.level_in_class("Duskblade") >= 1
    {
        out.push_str("<details><summary>GM: residual magic aura</summary><p>Record an ended spell or destroyed item's aura once. Reuse the same aura identity in Detect Magic studies; the engine reports dim while the residual remains and ignores it after expiration. This does not restore an ended effect.</p>");
        begin(out, id, d.class_play.revision, "lingering_magic_aura");
        for (label, key) in [
            ("Unique ended-aura identity", "aura_id"),
            ("Original spell/item source", "aura_source"),
        ] {
            input(out, label, key, "", "text");
        }
        for (label, key, default) in [
            ("Original spell level (blank for item)", "spell_level", ""),
            (
                "Original magic item caster level (blank for spell)",
                "item_level",
                "",
            ),
            (
                "Actual effect ending time, encounter seconds",
                "ended_at",
                "",
            ),
            ("Single lingering-duration d6 result", "duration_die", ""),
        ] {
            input(out, label, key, default, "number");
        }
        out.push_str("<button>Record frozen residual duration</button></form></details>");
        out.push_str("<details><summary>Class Detect Magic</summary><p>Warlock uses are at will; Spellthief uses equal positive Charisma modifier, minimum one. Duskblade Detect Magic spends its shared Arcane Attunement allowance, 3 plus Intelligence modifier. Caster level equals the selected source class level. Advance six seconds between concentration studies; changing area resets depth.</p>");
        for (class, op) in [
            ("Warlock", "warlock_detect_start"),
            ("Spellthief", "spellthief_detect_start"),
            ("Duskblade", "duskblade_detect_start"),
        ] {
            if d.level_in_class(class) < if class == "Duskblade" { 1 } else { 2 } {
                continue;
            }
            out.push_str(&format!("<p>Activate using {class}.</p>"));
            begin(out, id, d.class_play.revision, op);
            input(out, "Study area identity", "area", "", "text");
            checked(
                out,
                "Standard action available for this activation attempt",
                "standard_available",
                false,
            );
            input(
                out,
                "Defensive activation Concentration d20 (blank for ordinary activation)",
                "defensive_die",
                "",
                "number",
            );
            out.push_str("<label>Activation injuries: one resolved weapon hit ID or damage:index | Concentration d20 per line<textarea name=activation_injuries></textarea></label>");
            input(
                out,
                "Actual environmental Concentration checks (JSON array)",
                "activation_environment",
                "[]",
                "text",
            );
            checked(
                out,
                "Spell-like ability suppressed",
                "sla_suppressed",
                false,
            );
            out.push_str("<p>Supply first-round aura facts below; leave Spellcraft dice blank. Activation reports only presence and spends one action.</p>");
            render_magic_aura_inputs(out);
            out.push_str("<button>Attempt class Detect Magic</button></form>");
        }
        if let Some(session) = &d.class_play.tactics.spellthief_detect_magic {
            if session.guide_source.is_some() {
                out.push_str("<p>Guide Magic maintains Detect Magic. Study reports use no shaman standard action or grapple/injury check; original maximum duration and staged information apply. Ownership handover is in the Spirit Shaman controls.</p>");
            }
            if session.rounds == 0
                && session.next_study.checked_sub(6) == Some(d.class_play.encounter.seconds)
            {
                begin(out, id, d.class_play.revision, "spellthief_detect_initial");
                checked(
                    out,
                    "Spell-like ability suppressed",
                    "sla_suppressed",
                    false,
                );
                out.push_str("<p>Supply current first-round aura facts without Spellcraft dice. This reports presence only and uses the activation action already spent.</p>");
                render_magic_aura_inputs(out);
                out.push_str("<button>Report activation's first-round information (no extra action)</button></form>");
            }
            out.push_str(&format!("<p>Source {}; caster level {}; completed study rounds {}; expires at second {}; next study at {}.</p>",super::ui::escape(session.source_class.as_deref().unwrap_or("Spellthief")),session.caster_level,session.rounds,session.expires,session.next_study));
            for (index, injury) in session
                .injuries
                .iter()
                .enumerate()
                .filter(|(_, injury)| injury.passed.is_none())
            {
                begin(out, id, d.class_play.revision, "spellthief_detect_injury");
                input(
                    out,
                    "Pending injury index",
                    "injury_index",
                    &index.to_string(),
                    "number",
                );
                out.push_str(&format!("<p>Recorded damage {}; continuous: {}; Concentration DC 10 + {}. A failed check ends detection.</p>",injury.damage,injury.continuous,if injury.continuous {injury.damage/2} else {injury.damage}));
                input(out, "Concentration d20", "die", "", "number");
                out.push_str("<button>Resolve concentration injury without applying damage again</button></form>");
            }
            begin(out, id, d.class_play.revision, "spellthief_detect_study");
            input(out, "Current area identity", "area", &session.area, "text");
            input(
                out,
                "Grappled/pinned maintenance Concentration d20 (only when applicable)",
                "grapple_die",
                "",
                "number",
            );
            if session.guide_source.is_none() {
                input(
                    out,
                    "Actual maintenance environmental checks (JSON array)",
                    "maintenance_environment",
                    "[]",
                    "text",
                );
            }
            checked(
                out,
                "Concentration standard action available",
                "standard_available",
                false,
            );
            checked(
                out,
                "Spell-like ability suppressed",
                "sla_suppressed",
                false,
            );
            render_magic_aura_inputs(out);
            out.push_str("<button>Resolve one concentration study round</button></form>");
            begin(out, id, d.class_play.revision, "spellthief_detect_end");
            out.push_str("<button>End Detect Magic</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 2 {
        out.push_str("<details><summary>Spellthief Spellgrace</summary><p>Competence bonus against spells only: +1 at level 2, +2 at 11, +3 at 20. Native spell defenses include only the increase above existing competence save bonuses. Ordinary saves and spell-like sources receive no unconditional bonus.</p>");
        begin(out, id, d.class_play.revision, "spellthief_suppression");
        checked(
            out,
            "Spellthief supernatural abilities suppressed",
            "suppressed",
            d.class_play.tactics.spellthief_supernatural_suppressed,
        );
        out.push_str("<button>Record supernatural suppression</button></form>");
        begin(out, id, d.class_play.revision, "spellthief_spellgrace");
        input(out, "Registered casting ID", "casting", "", "text");
        out.push_str(
            "<button>Show source-bound Spellgrace save increments</button></form></details>",
        );
    }
    if d.level_in_class("Rogue") > 0
        || d.level_in_class("Spellthief") > 0
        || d.level_in_class("Lurk") > 0
    {
        out.push_str("<details><summary>Rogue Opportunist</summary><p>Use immediately after another character damages an opponent in melee. Requires the acquired ability, a resolved incoming-hit event, a threatening weapon and a remaining opportunity attack. Combat Reflexes does not increase the once-per-round Opportunist limit.</p>");
        begin(out, id, d.class_play.revision, "rogue_opportunist");
        for (label, key) in [
            ("Triggering resolved melee hit ID", "hit_id"),
            ("Opponent actor ID", "target"),
        ] {
            input(out, label, key, "", "text");
        }
        for (label, key) in [
            ("Attack d20", "die"),
            ("Weapon damage dice total", "damage_dice"),
            ("Critical confirmation d20 if needed", "confirm"),
            (
                "Full critical damage dice total if confirmed",
                "critical_dice",
            ),
            ("Target massive-damage Fortitude d20 if needed", "massive"),
        ] {
            input(out, label, key, "", "number");
        }
        for (label, key) in [
            (
                "Immediate response; no intervening combat event",
                "immediate",
            ),
            ("Opponent has cover from this attack", "cover"),
            ("Opponent has total concealment", "concealment"),
        ] {
            checked(out, label, key, false);
        }
        out.push_str("<button>Resolve Opportunist melee attack</button></form></details>");
        out.push_str("<details><summary>Rogue / Spellthief / Lurk Sneak Attack: next weapon attack</summary><p>Native Rogue and Spellthief dice stack with Lurk Psionic Sneak Attack while focus is maintained. Supply ordinary dice first and Lurk dice last; spending focus before damage removes the Lurk tail. Explicitly nonlethal Sap/Unarmed equipment can deal nonlethal Sneak Attack; a lethal weapon converted to nonlethal cannot add Sneak Attack dice. Denied Dexterity or a qualifying flank permits Sneak Attack. Flank declarations must account for Improved Uncanny Dodge. Visible reachable vitals and no target concealment are required. Acquired Crippling Strike applies only when this attack actually deals damage.</p>");
        begin(out, id, d.class_play.revision, "rogue_sneak_queue");
        input(out, "Target actor ID", "target", "", "text");
        checked(
            out,
            "Preview ranged delivery: target within 30 feet; flanking alone does not qualify",
            "ranged_precision",
            false,
        );
        input(out,"Combined Sneak Attack d6: Rogue/Spellthief and augment first, focused Lurk class dice last","dice","","text");
        for (label, key) in [
            ("Target denied Dexterity against this attack", "denied"),
            ("Qualifying flank after target defenses", "flank"),
            ("Target has discernible anatomy", "anatomy"),
            ("Vitals reachable and visible", "vitals"),
            ("Target retains concealment", "concealment"),
        ] {
            checked(out, label, key, false);
        }
        out.push_str("<button>Queue Rogue Sneak Attack</button></form>");
        begin(out, id, d.class_play.revision, "rogue_sneak_clear");
        out.push_str("<button>Clear Rogue Sneak Attack queue</button></form></details>");
    }
    if d.class_play
        .encounter
        .conditions
        .iter()
        .any(|condition| condition.target == "self" && condition.name == "deafened")
        || d.class_play.tactics.next_cast_deafness_roll.is_some()
    {
        out.push_str("<details><summary>Ordinary casting while deafened</summary><p>Verbal casting fails on percentile 1–20. A failed attempt spends its action, slots and preparation without creating an effect. Preview retains the roll; the next committed ordinary casting consumes it.</p>");
        if let Some(die) = d.class_play.tactics.next_cast_deafness_roll {
            out.push_str(&format!("<p>Queued percentile: {die}.</p>"));
        } else {
            begin(out, id, d.class_play.revision, "cast_deafness_roll");
            input(out, "Deafness percentile (1–100)", "die", "", "number");
            out.push_str("<button>Queue casting deafness roll</button></form>");
        }
        out.push_str("</details>");
    }
    out.push_str("<details><summary>Grappled ordinary casting</summary><p>Only spells without somatic components and requiring at most one standard action are eligible. Required components must already be in hand. Concentration DC is 20 + effective spell level; Combat Casting applies.</p>");
    if let Some(check) = &d.class_play.tactics.next_grappled_casting_check {
        out.push_str(&format!(
            "<p>Queued Concentration d20: {}; expend Repose focus on resolution: {}.</p>",
            check.die, check.spend_repose_focus
        ));
    } else {
        begin(out, id, d.class_play.revision, "grappled_casting_check");
        input(
            out,
            "Grapple casting Concentration d20",
            "die",
            "",
            "number",
        );
        checked(out,"Expend Repose mantle focus for +5 to this check; the focused passive +2 is not retained","spend_repose_focus",false);
        checked(
            out,
            "Any required components are already in hand (or none are required)",
            "components_in_hand",
            false,
        );
        out.push_str("<button>Queue grapple casting check</button></form>");
    }
    out.push_str("</details>");
    out.push_str("<details><summary>Ordinary casting arcane failure roll</summary><p>Queue a percentile when the casting preview reports a positive armor/shield failure chance. A failed attempt spends casting resources and creates no effect. One-round casting uses its own completion roll.</p>");
    if let Some(die) = d.class_play.tactics.next_cast_arcane_failure_roll {
        out.push_str(&format!("<p>Queued percentile: {die}.</p>"));
    } else {
        begin(out, id, d.class_play.revision, "cast_arcane_failure_roll");
        input(
            out,
            "Arcane failure percentile (1–100)",
            "die",
            "",
            "number",
        );
        out.push_str("<button>Queue ordinary arcane failure roll</button></form>");
    }
    out.push_str("</details>");
    if !d.class_play.tactics.poison_exposures.is_empty() {
        out.push_str("<details><summary>Poison exposure stages</summary><p>Resolve initial Fortitude saves, then secondary saves one minute after exposure even when the initial save succeeded. Native profiles cover named contact or injury ability-damage poisons and Blue Whinnis / Drow Poison unconsciousness. For Bloodroot secondary damage, enter the Constitution d4 followed by the Wisdom d3; both components share one save. For a failed Blue Whinnis secondary save, enter one d3 for hours of unconsciousness. Drow Poison uses DC 13: initial failure causes unconsciousness until the one-minute secondary save; secondary failure uses two d4 for hours. Enter no effect dice for its initial stage. Temporary durations run from their actual stage onset, so late recording does not restart them. This temporary condition expires or ends when its poison is neutralized; unrelated unconsciousness remains independent.</p>");
        for (index, exposure) in d.class_play.tactics.poison_exposures.iter().enumerate() {
            let progress = d
                .class_play
                .tactics
                .poison_progress
                .get(&index)
                .cloned()
                .unwrap_or_default();
            out.push_str(&format!("<p>Exposure {}: {} on {}; initial resolved: {}; secondary resolved: {}; secondary due at encounter second {}.</p>",index,escape(&exposure.poison.name),escape(&exposure.target),progress.initial_resolved,progress.secondary_resolved,exposure.seconds.saturating_add(60)));
            out.push_str("<details><summary>Record a source-resolved temporary poison effect</summary><p>Use only for an actual condition that remains now after resolving the toxin's saves, immunity and any earlier cures. This records the outcome; it does not resolve a poison stage. Do not enter HP damage, ability damage, drain or permanent effects here. Heal and Spelleater's Neutralize Poison can remove this linked temporary effect.</p>");
            begin(out, id, d.class_play.revision, "poison_temporary_condition");
            out.push_str(&format!(
                "<input type=hidden name=exposure value=\"{index}\">"
            ));
            out.push_str("<label>Actual condition<select name=condition>");
            for name in [
                "blinded",
                "deafened",
                "confused",
                "dazed",
                "dazzled",
                "exhausted",
                "fatigued",
                "nauseated",
                "sickened",
                "stunned",
                "paralyzed",
            ] {
                out.push_str(&format!("<option value=\"{name}\">{name}</option>"));
            }
            out.push_str("</select></label>");
            input(
                out,
                "Actual remaining duration in seconds",
                "remaining_seconds",
                "",
                "number",
            );
            input(
                out,
                "Toxin rule locator and resolved outcome source",
                "source",
                "",
                "text",
            );
            checked(out,"This condition actually remains now; saves, immunity and prior cures have been resolved","actual_effect",false);
            out.push_str("<button>Record linked temporary condition</button></form></details>");
            if !progress.secondary_resolved {
                begin(out, id, d.class_play.revision, "poison_ability_stage");
                input(
                    out,
                    "Exposure index",
                    "exposure",
                    &index.to_string(),
                    "number",
                );
                checked(
                    out,
                    "Resolve secondary stage",
                    "secondary",
                    progress.initial_resolved,
                );
                input(
                    out,
                    "Fortitude d20 (blank for immune targets)",
                    "die",
                    "",
                    "number",
                );
                input(out,"Individual damage or duration dice in printed effect order, separated by spaces (only on failed save)","dice","","text");
                input(
                    out,
                    "Additional poison-only save modifier, not already included",
                    "other_bonus",
                    "0",
                    "number",
                );
                out.push_str("<button>Resolve poison stage</button></form>");
            }
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Ninja") > 0 {
        out.push_str("<details><summary>Ninja weapon poison application</summary><p>Poison Use at Ninja 3 removes application accidents; Ninja 9 reduces application to a move action. Exposure records still need source-specific poison saves and damage resolved separately.</p>");
        begin(out, id, d.class_play.revision, "ninja_poison_apply");
        for (label, key) in [
            ("Owned weapon ID", "weapon"),
            ("Unique full dose ID", "dose_id"),
            ("Poison name", "poison_name"),
            ("Poison source/rule locator", "poison_source"),
        ] {
            input(out, label, key, "", "text");
        }
        out.push_str("<label>Weapon delivery<select name=poison_kind><option value=injury>Injury</option><option value=contact>Contact</option></select></label>");
        input(
            out,
            "Application percentile (required without Ninja 3)",
            "percentile",
            "",
            "number",
        );
        out.push_str("<button>Apply one complete poison dose</button></form>");
        begin(out, id, d.class_play.revision, "poison_attack_reflex");
        input(
            out,
            "Reflex d20 for the next poisoned attack if it rolls natural 1",
            "die",
            "",
            "number",
        );
        out.push_str("<button>Queue one attack's poison-accident Reflex roll</button></form>");
        out.push_str("<p>Recorded exposures appear in Poison exposure stages for supported toxins.</p></details>");
        out.push_str("<details><summary>Ninja Sudden Strike: next melee attack</summary><p>Denied Dexterity is required even if the target has no positive Dexterity bonus. Flanking alone does not qualify. Concealment and nonlethal attacks prevent this extra damage.</p>");
        begin(out, id, d.class_play.revision, "ninja_sudden_strike_queue");
        input(out, "Target actor ID", "target", "", "text");
        input(
            out,
            "Individual Sudden Strike damage d6 results",
            "dice",
            "",
            "text",
        );
        for (label, key) in [
            (
                "Target is denied Dexterity against this attack",
                "denied_dexterity",
            ),
            ("Target has discernible anatomy", "anatomy"),
            ("Vitals are reachable", "vitals"),
            (
                "Target retains concealment against this attacker",
                "concealment",
            ),
            ("Attack deals lethal damage", "lethal"),
        ] {
            checked(out, label, key, false);
        }
        out.push_str("<button>Queue Sudden Strike for next melee attack</button></form>");
        begin(out, id, d.class_play.revision, "ninja_sudden_strike_clear");
        out.push_str("<button>Clear Sudden Strike queue</button></form></details>");
        if d.level_in_class("Ninja") >= 16 {
            out.push_str("<details><summary>Ninja Ghost Sight</summary><p>See invisible and ethereal creatures under ordinary sight conditions. This is not True Seeing or permission to attack across planes.</p>");
            begin(out, id, d.class_play.revision, "ninja_ghost_sight");
            input(out, "Observed target actor ID", "target", "", "text");
            checked(out,"Ordinary range, light and hidden-target detection allow sight except for invisibility/etherealness","ordinary_visibility",false);
            out.push_str("<button>Determine Ghost Sight perception</button></form></details>");
        }
        if d.level_in_class("Ninja") >= 14 {
            out.push_str("<details><summary>Ninja Ghost Mind</summary><p>Only scrying subschool spells qualify. Use the actual registered casting; its frozen caster level determines the check.</p>");
            begin(out, id, d.class_play.revision, "ninja_ghost_mind");
            input(out, "Scrying casting ID", "casting", "", "text");
            input(out, "Caster-level check d20", "die", "", "number");
            checked(
                out,
                "Spell specifically targets the ninja (otherwise an area scan)",
                "targeted",
                false,
            );
            out.push_str(
                "<button>Resolve this casting's Ghost Mind check once</button></form></details>",
            );
        }
        if d.level_in_class("Ninja") >= 7 {
            out.push_str("<details><summary>Ninja Speed Climb: final round traversal</summary><p>One move action at current speed, no accelerated-climb penalty. Begin the round on a horizontal surface; failing to finish on one causes a fall. Intermediate multi-action wall positions are outside this form.</p>");
            begin(out, id, d.class_play.revision, "ninja_speed_climb");
            for (label, key, default) in [
                ("Climb d20", "die", ""),
                ("Climb DC with surface modifiers", "dc", "15"),
                ("Requested climbing distance (feet)", "distance", ""),
                (
                    "Actual fall height if a fall occurs (feet)",
                    "fall_height",
                    "0",
                ),
            ] {
                input(out, label, key, default, "number");
            }
            for (label, key) in [
                ("At least one hand is free", "free_hand"),
                ("Round begins on a horizontal surface", "starts_horizontal"),
                (
                    "Successful traversal ends on a horizontal surface",
                    "ends_horizontal",
                ),
                ("This is the final movement of the round", "completes_round"),
                ("Wall or slope is actually climbable", "climbable"),
                ("A resulting fall lands on hard ground", "hard_ground"),
                (
                    "Wall remains within reach during a resulting fall",
                    "fall_wall",
                ),
            ] {
                checked(out, label, key, false);
            }
            input(
                out,
                "Individual falling damage d6 results (only if falling)",
                "fall_dice",
                "",
                "text",
            );
            input(
                out,
                "Massive-damage Fortitude d20 if needed",
                "fall_massive",
                "",
                "number",
            );
            out.push_str(
                "<button>Resolve Speed Climb and any hard-ground fall</button></form></details>",
            );
        }
        out.push_str("<details><summary>Ninja ki resource</summary>");
        if d.level_in_class("Ninja") >= 2 {
            begin(out, id, d.class_play.revision, "ninja_observer");
            input(
                out,
                "Opponent actor ID for invisible melee attacks",
                "target",
                "",
                "text",
            );
            input(
                out,
                "Current perception and defense source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Opponent sees the ninja despite invisibility",
                "sees_ninja",
                false,
            );
            checked(
                out,
                "Opponent is blind or otherwise nonsighted",
                "nonsighted",
                false,
            );
            checked(
                out,
                "Opponent has Blind-Fight for melee defense",
                "blind_fight",
                false,
            );
            checked(
                out,
                "Opponent retains Dexterity against invisible attackers (Uncanny Dodge)",
                "uncanny_dodge",
                false,
            );
            input(
                out,
                "Dodge bonuses included in opponent normal AC",
                "dodge_bonus",
                "0",
                "number",
            );
            out.push_str("<button>Record current invisible-melee opponent facts</button></form>");
        }
        if d.level_in_class("Ninja") >= 2 {
            begin(out, id, d.class_play.revision, "ninja_ghost_start");
            out.push_str("<label>Ghost power<select name=mode><option value=invisible_step>Ghost Step: invisible (Ninja 2, one ki, swift, one round)</option><option value=ethereal_step>Ghost Step: ethereal (Ninja 10, one ki, swift, one round)</option><option value=ghost_walk>Ghost Walk (Ninja 20, two ki, standard, one round per Ninja level)</option></select></label>");
            checked(out, "Currently during my own action", "own_action", false);
            checked(
                out,
                "Required swift or standard action is available",
                "action_available",
                false,
            );
            out.push_str("<button>Activate ghost power</button></form>");
            if let Some(effect) = &d.class_play.tactics.ninja_ghost_effect {
                out.push_str(&format!("<p>Ghost effect {:?}; expires at encounter second {}. Resolve any ethereal return before further actions. Ghost Walk can be dismissed early with a standard action.</p>",effect.mode,effect.expires));
                begin(out, id, d.class_play.revision, "ninja_ghost_end");
                let actor = d.class_play.actors.get("self");
                input(
                    out,
                    "Return grid x (unchanged unless shunted)",
                    "x",
                    &actor.map_or(0, |actor| actor.x).to_string(),
                    "number",
                );
                input(
                    out,
                    "Return grid y (unchanged unless shunted)",
                    "y",
                    &actor.map_or(0, |actor| actor.y).to_string(),
                    "number",
                );
                checked(
                    out,
                    "Return space is clear of Material terrain and obstacles",
                    "open_space",
                    false,
                );
                checked(out,"If shunted, original space is obstructed and destination is nearest open space","nearest",false);
                checked(
                    out,
                    "Standard action available for early Ghost Walk dismissal",
                    "standard_available",
                    false,
                );
                input(
                    out,
                    "Individual shunting damage d6 results",
                    "dice",
                    "",
                    "text",
                );
                input(
                    out,
                    "Massive damage Fortitude d20 if required",
                    "massive",
                    "",
                    "number",
                );
                out.push_str("<button>Resolve ghost effect ending and return</button></form>");
                if effect.mode != pcgen_core::tactics::NinjaGhostMode::InvisibleStep {
                    begin(out, id, d.class_play.revision, "ninja_ethereal_move");
                    input(out, "Destination grid x", "x", "", "number");
                    input(out, "Destination grid y", "y", "", "number");
                    input(
                        out,
                        "Actual horizontal path length (feet)",
                        "path_feet",
                        "",
                        "number",
                    );
                    checked(out, "Move action available", "move_available", false);
                    checked(
                        out,
                        "Path has no force/abjuration or other ethereal barrier",
                        "no_barrier",
                        false,
                    );
                    out.push_str("<button>Move ethereally at half normal speed</button></form>");
                    begin(out, id, d.class_play.revision, "ninja_ethereal_perception");
                    input(out, "Observed actor ID", "target", "", "text");
                    checked(
                        out,
                        "Ordinary sight conditions permit detection",
                        "ordinary_sight",
                        false,
                    );
                    checked(
                        out,
                        "Ordinary hearing conditions permit detection",
                        "ordinary_hearing",
                        false,
                    );
                    out.push_str("<button>Resolve ethereal perception</button></form>");
                }
            }
        }
        if d.level_in_class("Ninja") >= 8 {
            out.push_str("<p>Ghost Strike affects the next attack through the end of the next own turn. Record actual initiative boundaries; native melee consumes it even on a miss.</p>");
            begin(out, id, d.class_play.revision, "ninja_turn_begin");
            input(out, "Unique actual own-turn ID", "turn_id", "", "text");
            out.push_str("<button>Begin Ninja turn</button></form>");
            begin(out, id, d.class_play.revision, "ninja_turn_end");
            out.push_str("<button>End Ninja turn</button></form>");
            begin(out, id, d.class_play.revision, "ninja_ghost_strike_start");
            checked(
                out,
                "Move action available in the initiative tracker",
                "move_available",
                false,
            );
            out.push_str("<button>Activate Ghost Strike (one ki use)</button></form>");
            begin(
                out,
                id,
                d.class_play.revision,
                "ninja_ghost_strike_external",
            );
            input(
                out,
                "Target of next attack resolved outside native melee",
                "target",
                "",
                "text",
            );
            out.push_str("<button>Consume Ghost Strike for external attack</button></form>");
            if let Some(effect) = &d.class_play.tactics.ninja_ghost_strike {
                out.push_str(&format!("<p>Pending Ghost Strike ends with own turn {}; current own turn {}; turn open: {}.</p>",effect.last_turn,d.class_play.tactics.ninja_turn,d.class_play.tactics.ninja_turn_open));
            }
        }
        out.push_str(&format!("<p>Daily ki uses spent: {}. Capacity is half Ninja level (minimum 1) plus the current positive Wisdom modifier. Unspent ki grants the native Will bonus.</p>",d.class_play.resources.daily.get("ninja_ki").copied().unwrap_or(0)));
        begin(out, id, d.class_play.revision, "ninja_ki_suppression");
        checked(
            out,
            "Ninja supernatural powers currently suppressed",
            "suppressed",
            d.class_play.tactics.ninja_ki_suppressed,
        );
        out.push_str("<button>Record supernatural suppression</button></form>");
        if d.level_in_class("Ninja") >= 6 {
            begin(out, id, d.class_play.revision, "ninja_ki_dodge_start");
            checked(out, "Currently during my own action", "own_action", false);
            checked(
                out,
                "Swift action available in the initiative tracker",
                "swift_available",
                false,
            );
            out.push_str("<button>Activate Ki Dodge (one ki use)</button></form>");
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Ninja Great Leap check</summary><p>Great Leap requires Ninja 4, no armor, light load and an available supernatural ability. Acrobatics is included in skill totals independently.</p>");
        begin(out, id, d.class_play.revision, "ninja_jump");
        input(out, "Jump d20", "die", "", "number");
        input(
            out,
            "DC with a running start, including environmental modifiers",
            "jump_dc",
            "",
            "number",
        );
        checked(
            out,
            "Actual running start of at least 20 feet",
            "running_start",
            false,
        );
        checked(
            out,
            "Supernatural ability is suppressed (such as antimagic)",
            "suppressed",
            false,
        );
        out.push_str("<button>Resolve Ninja jump check</button></form></details>");
    }
    if d.level_in_class("Scout") > 0 || d.class_play.scout_battle_save_baseline.is_some() {
        out.push_str("<details><summary>Scout Battle Fortitude save baseline</summary><p>Bind the entered self Fortitude total to its included Battle Fortitude and highest other competence bonus. Current armor/load changes adjust only the overlapping contribution. Rebind when the entered total or other competence sources change. Unbound saves retain their entered values.</p>");
        if let Some(baseline) = &d.class_play.scout_battle_save_baseline {
            out.push_str(&format!("<p>Entered Fortitude {:+}; included Battle Fortitude {}; other competence {}; bound at second {}. Source: {}</p>",baseline.entered_fortitude,baseline.included_battle_fortitude,baseline.other_competence,baseline.seconds,super::ui::escape(&baseline.source)));
        }
        begin(out, id, d.class_play.revision, "scout_battle_save_bind");
        input(
            out,
            "Battle Fortitude included in entered total (0-3)",
            "included",
            "0",
            "number",
        );
        input(
            out,
            "Highest other included competence bonus (0-1000)",
            "other_competence",
            "0",
            "number",
        );
        input(
            out,
            "Actual save and competence source",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "I confirm these contributions to the entered self Fortitude total",
            "actual_total",
            false,
        );
        out.push_str("<button>Bind Fortitude baseline</button></form></details>");
        if d.level_in_class("Scout") >= 18 {
            out.push_str("<details><summary>Scout Free Movement</summary><p>Always active under the printed armor/load conditions. This query distinguishes covered effects from unrelated restraints; it does not erase conditions or grant actions.</p>");
            begin(out, id, d.class_play.revision, "scout_free_movement");
            out.push_str("<label>Situation<select name=freedom_case>");
            for (key, label) in [
                ("magical_paralysis", "Magical paralysis"),
                ("magical_slow", "Magical slowing"),
                ("solid_fog", "Solid fog"),
                ("web", "Web"),
                ("resist_grapple", "Resist a grapple attempt"),
                ("escape_grapple", "Escape a grapple"),
                ("escape_pin", "Escape a pin"),
                (
                    "underwater_hand_weapon",
                    "Underwater weapon wielded in hand",
                ),
                ("underwater_thrown_weapon", "Underwater hurled weapon"),
                ("escape_ropes", "Escape ropes"),
                ("nonmagical_paralysis", "Nonmagical paralysis"),
            ] {
                out.push_str(&format!("<option value={key}>{label}</option>"));
            }
            out.push_str("</select></label><button>Determine Free Movement consequence</button></form></details>");
        }
        if d.level_in_class("Scout") >= 10 {
            out.push_str("<details><summary>Scout nonvisual senses</summary><p>Blindsense locates creatures without removing concealment. Blindsight can negate visual concealment with line of effect. Record current sensory conditions to let native attacks apply Scout blindsight against blindness concealment.</p>");
            begin(out, id, d.class_play.revision, "scout_sense_target");
            input(out, "Target actor ID", "target", "", "text");
            checked(
                out,
                "Relevant nonvisual sensory channels are blocked",
                "channels_blocked",
                false,
            );
            checked(out, "Environment is a vacuum", "vacuum", false);
            out.push_str("<button>Record nonvisual perception context</button></form></details>");
        }
        out.push_str("<details><summary>Scout Rapid Reload action</summary>");
        begin(out, id, d.class_play.revision, "scout_crossbow_reload");
        out.push_str("<label>Crossbow type<select name=crossbow><option value=hand>Hand</option><option value=light>Light</option><option value=heavy>Heavy</option></select></label><button>Determine reload action</button></form></details>");
        out.push_str("<details><summary>Scout bonus feats</summary><p>Use one acquired class slot. Normal prerequisites apply. Skill Focus requires a skill target; Rapid Reload requires hand, light or heavy crossbow. Other unresolved choices are rejected.</p>");
        for &slot in engine.scout_bonus_feat_levels() {
            if d.level_in_class("Scout") < slot {
                continue;
            }
            if let Some(choice) = d.scout_bonus_feats.get(&slot) {
                let target = match &choice.choice {
                    Some(pcgen_core::tactics::ClassFeatChoice::Skill { name }) => {
                        format!(" ({})", super::ui::escape(name))
                    }
                    Some(pcgen_core::tactics::ClassFeatChoice::Crossbow { kind }) => {
                        format!(" ({kind:?} crossbow)")
                    }
                    Some(pcgen_core::tactics::ClassFeatChoice::School { name }) => {
                        format!(" ({})", super::ui::escape(name))
                    }
                    None => String::new(),
                };
                out.push_str(&format!(
                    "<p>Scout {slot}: {}{target}, recorded at character level {}.</p>",
                    super::ui::escape(&choice.feat_name),
                    choice.recorded_character_level
                ));
            } else {
                begin(out, id, d.class_play.revision, "scout_bonus_feat");
                out.push_str(&format!("<input type=hidden name=slot value={slot}>"));
                input(
                    out,
                    &format!("Scout {slot} feat name from the printed list"),
                    "feat",
                    "",
                    "text",
                );
                input(
                    out,
                    "Target: skill name for Skill Focus; hand/light/heavy for Rapid Reload",
                    "skill_target",
                    "",
                    "text",
                );
                out.push_str("<button>Record Scout bonus feat</button></form>");
            }
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Scout Skirmish turn</summary><p>Record the actual turn start before moving. Update self's scene position after actual movement, then qualify the displacement. Mounted use is excluded. Melee extra damage must be queued separately for each attack.</p>");
        begin(out, id, d.class_play.revision, "scout_turn_start");
        input(out, "Unique actual turn ID", "turn_id", "", "text");
        out.push_str("<button>Record Scout turn start</button></form>");
        begin(out, id, d.class_play.revision, "scout_skirmish_movement");
        checked(
            out,
            "The changed position records actual movement during this turn",
            "actual_movement",
            false,
        );
        out.push_str("<button>Qualify Skirmish movement</button></form>");
        begin(out, id, d.class_play.revision, "scout_turn_end");
        out.push_str("<button>Close Scout's own turn</button></form></details>");
        out.push_str("<details><summary>Skirmish extra damage for next melee attack</summary>");
        begin(out, id, d.class_play.revision, "scout_skirmish_queue");
        input(out, "Target actor ID", "target", "", "text");
        input(
            out,
            "Individual extra damage d6 results, separated by spaces",
            "dice",
            "",
            "text",
        );
        checked(
            out,
            "Target's discernible anatomy and vital spot are visible",
            "anatomy_visible",
            false,
        );
        checked(
            out,
            "This attack can reach that vital spot",
            "vital_reachable",
            false,
        );
        out.push_str("<button>Queue Skirmish damage for next melee attack</button></form>");
        begin(out, id, d.class_play.revision, "scout_skirmish_clear");
        out.push_str("<button>Clear queued Skirmish attack</button></form></details>");
    }
    if d.level_in_class("Scout") >= 6 {
        out.push_str("<details><summary>Scout Flawless Stride</summary><p>Negate qualifying terrain's slowing, damage and impairment. Independent traps, spells and hazards remain separate.</p>");
        begin(out, id, d.class_play.revision, "scout_flawless_stride");
        input(
            out,
            "Normal terrain movement-cost multiplier",
            "cost",
            "2",
            "number",
        );
        input(
            out,
            "Damage caused by this terrain",
            "damage",
            "0",
            "number",
        );
        out.push_str("<label>Impairments caused by this terrain, one per line<textarea name=impairments></textarea></label>");
        checked(
            out,
            "Terrain normally slows ordinary movement",
            "slowing",
            true,
        );
        checked(
            out,
            "Terrain requires a Climb or Swim check",
            "climb_swim",
            false,
        );
        checked(
            out,
            "Terrain was magically manipulated to impede movement",
            "magical",
            false,
        );
        out.push_str("<button>Determine Flawless Stride movement cost</button></form></details>");
    }
    out.push_str("<details><summary>Hiding and woodland passage</summary>");
    begin(out, id, d.class_play.revision, "hide_eligibility");
    for (label, name) in [
        ("Natural terrain", "natural"),
        ("Cover or concealment", "cover"),
        ("Observed", "observed"),
        ("Successful diversion", "diversion"),
        ("Hiding place reachable", "reachable"),
    ] {
        checked(out, label, name, false);
    }
    out.push_str("<button>Determine Hide eligibility</button></form>");
    begin(out, id, d.class_play.revision, "hide_opposed");
    for (label, name) in [
        ("Natural terrain", "natural"),
        ("Cover or concealment", "cover"),
        ("Observed", "observed"),
        ("Successful diversion", "diversion"),
        ("Hiding place reachable", "reachable"),
    ] {
        checked(out, label, name, false);
    }
    out.push_str("<p>This opposed entry covers same-plane visual observation. Blind, unconscious or dead observers cannot make visual Spot checks; nonvisual and cross-plane senses need separate resolution.</p>");
    input(out, "Observer actor ID", "observer", "", "text");
    input(out, "Hide d20", "hide_die", "", "number");
    input(out, "Observer Spot d20", "spot_die", "", "number");
    input(out,"Observer Spot baseline including distance/senses; exclude native Wisdom changes, negative levels, fear, sickened, dazzled, fascinated and curses","spot_bonus","0","number");
    out.push_str("<label>Hide movement modifier<select name=movement_penalty><option value=0>Up to half speed: 0</option><option value=-5>Above half, below normal speed: -5</option><option value=-20>Attacking, running or charging: -20</option></select></label><button>Resolve one observer's Hide check</button></form>");
    begin(out, id, d.class_play.revision, "undergrowth");
    checked(out, "Undergrowth", "undergrowth", true);
    checked(
        out,
        "Magically manipulated to impede movement",
        "magical",
        false,
    );
    input(
        out,
        "Normal movement cost multiplier",
        "cost",
        "2",
        "number",
    );
    input(out, "Damage from this undergrowth", "damage", "0", "number");
    out.push_str("<button>Resolve woodland passage</button></form>");
    out.push_str("<p>Actual Woodland Stride move: use one tracked move action along adjacent grid squares. Confirm all other terrain, occupants and interruptions separately. This route grants no charge, run or five-foot step.</p>");
    for (event, movement) in &d.class_play.woodland_stride_moves {
        out.push_str(&format!(
            "<p>{}: turn {}, cost {} feet, {} route squares; source {}.</p>",
            super::ui::escape(event),
            movement.own_turn,
            movement.movement_cost,
            movement.steps.len(),
            super::ui::escape(&movement.source)
        ));
        if let Some(trail) = &movement.trail {
            out.push_str(&format!("<p>Original trail {:?}, size {:?}; natural surroundings {}, deliberate trail {}, Druid {}, Scout {}.</p>",trail.presence,trail.size,trail.choice.natural_surroundings,trail.choice.deliberately_leave_trail,trail.druid_level,trail.scout_level));
        }
    }
    begin(out, id, d.class_play.revision, "woodland_stride_move");
    input(
        out,
        "Unique actual move event",
        "woodland_event",
        "",
        "text",
    );
    input(
        out,
        "Actual route and terrain source",
        "woodland_source",
        "",
        "text",
    );
    out.push_str("<label>Adjacent grid route (JSON coordinates)<textarea name=woodland_steps rows=3>[[1,0]]</textarea></label>");
    checked(
        out,
        "This entire route is in natural surroundings",
        "woodland_natural",
        false,
    );
    checked(
        out,
        "Deliberately leave a physical trail when Trackless Step would apply",
        "woodland_leave_trail",
        false,
    );
    checked(
        out,
        "Conceal an actual physical trail: half speed, +5 tracking DC",
        "woodland_conceal_trail",
        false,
    );
    input(
        out,
        "Actual external Pass Without Trace source, if any",
        "woodland_trace_source",
        "",
        "text",
    );
    checked(
        out,
        "Vegetation magically impedes movement (Woodland Stride will not waive it)",
        "woodland_magical",
        false,
    );
    checked(out,"Actual undergrowth route, other obstacles/terrain, occupied spaces and opportunities resolved","woodland_route_resolved",false);
    out.push_str("<button>Execute Woodland Stride move</button></form></details>");
}

fn render_magic_aura_inputs(out: &mut String) {
    for index in 0..8 {
        out.push_str(&format!(
            "<details><summary>GM aura slot {} (leave identity blank if unused)</summary>",
            index + 1
        ));
        for (label, suffix) in [
            ("Aura identity", "id"),
            ("Aura source and actual location", "source"),
            ("Actual school of magic", "school"),
        ] {
            input(out, label, &format!("a{index}_{suffix}"), "", "text");
        }
        for (label, suffix, default) in [
            (
                "Functioning spell level (blank for item)",
                "spell_level",
                "",
            ),
            (
                "Magic item caster level (blank for spell)",
                "item_level",
                "",
            ),
            ("Distance in feet", "distance", "0"),
            ("Stone barrier thickness in inches", "stone", "0"),
            ("Common metal thickness in inches", "metal", "0"),
            ("Wood/dirt thickness in inches", "wood", "0"),
            (
                "Spellcraft d20 for school identification in round three",
                "die",
                "",
            ),
        ] {
            input(out, label, &format!("a{index}_{suffix}"), default, "number");
        }
        for (label, suffix) in [
            ("Within selected cone", "cone"),
            ("Thin lead sheet blocks path", "lead"),
            ("Aura-bearing creature/item is in line of sight", "sight"),
        ] {
            checked(out, label, &format!("a{index}_{suffix}"), false);
        }
        out.push_str("</details>");
    }
}
