//! Bardic Knack and Duskblade Arcane Attunement forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render_bard(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Bard") > 0 {
        out.push_str("<details><summary>Bardic Knack — PHB II p.35</summary><p>Replaces Bardic Knowledge at Bard 1. Shared rolled skill checks can use rounded-up half Bard level instead of actual ranks. Training still requires actual ranks; take 10 uses actual ranks.</p>");
        if let Some(source) = &d.class_play.bard.bardic_knack_source {
            out.push_str(&format!(
                "<p>Selected. Acquisition source: {}</p>",
                escape(source)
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
}

pub(super) fn render_duskblade(out: &mut String, id: &str, d: &CharacterDraft) {
    render_duskblade_ghost_sound(out, id, d);
    render_duskblade_dancing_lights(out, id, d);
    render_duskblade_read_magic(out, id, d);
    render_duskblade_flare(out, id, d);
}

fn render_duskblade_ghost_sound(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Duskblade") >= 1 || !d.class_play.arcane.ghost_sounds.is_empty() {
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
        for (casting, sound) in &d.class_play.arcane.ghost_sounds {
            out.push_str(&format!(
                "<p>{}: {}, volume {}, expires {}, ended {}. Source: {}</p>",
                escape(casting),
                escape(&sound.character),
                sound.human_volume,
                sound.expires,
                sound.ended.is_some(),
                escape(&sound.source)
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
        for (event, check) in &d.class_play.arcane.ghost_sound_listen_checks {
            out.push_str(&format!(
                "<p>{}: listener {}, Listen {} vs {}, heard {}, retry {}. Source: {}</p>",
                escape(event),
                escape(&check.listener),
                check.total,
                check.dc,
                check.passed,
                check.retry,
                escape(&check.source)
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
        for (casting, sound) in &d.class_play.arcane.ghost_sounds {
            for (listener, save) in &sound.disbelief {
                out.push_str(&format!(
                    "<p>{}: {} ordinary disbelief d20 {}, bonus {}, passed {}. Source: {}</p>",
                    escape(casting),
                    escape(listener),
                    save.die,
                    save.bonus,
                    save.passed,
                    escape(&save.source)
                ));
            }
            for (listener, save) in &sound.warning_disbelief {
                out.push_str(&format!(
                    "<p>{}: {} warning disbelief d20 {}, bonus {}, passed {}. Source: {}</p>",
                    escape(casting),
                    escape(listener),
                    save.die,
                    save.bonus,
                    save.passed,
                    escape(&save.source)
                ));
            }
            for (listener, source) in &sound.proofs {
                out.push_str(&format!(
                    "<p>{}: {} recognized from proof. Source: {}</p>",
                    escape(casting),
                    escape(listener),
                    escape(source)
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
}

fn render_duskblade_dancing_lights(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Duskblade") >= 1 || !d.class_play.arcane.dancing_lights.is_empty() {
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
        for (id, lights) in &d.class_play.arcane.dancing_lights {
            out.push_str(&format!(
                "<p>{}: expires {}, range {}, ended {}. Source: {}</p>",
                escape(id),
                lights.expires,
                lights.range_feet,
                lights.ended.is_some(),
                escape(&lights.source)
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
}

fn render_duskblade_read_magic(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Duskblade") >= 1 || !d.class_play.arcane.read_magic_sessions.is_empty() {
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
        for (session, record) in &d.class_play.arcane.read_magic_sessions {
            out.push_str(&format!(
                "<p>Session {}: seconds {}–{}, CL {}, ended {}. Source: {}</p>",
                escape(session),
                record.started,
                record.expires,
                record.caster_level,
                record.ended.is_some(),
                escape(&record.source)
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
        for (writing, inscription) in &d.class_play.arcane.magical_inscriptions {
            out.push_str(&format!(
                "<p>{}: {} pages, deciphered {}. Physical identity: {}. Source: {}</p>",
                escape(writing),
                inscription.pages,
                inscription.deciphered,
                escape(&inscription.document),
                escape(&inscription.source)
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
        for (event, check) in &d.class_play.arcane.read_magic_ward_checks {
            out.push_str(&format!(
                "<p>{}: {} Spellcraft {} vs DC {}, identified {}. Source: {}</p>",
                escape(event),
                escape(&check.kind),
                check.total,
                check.dc,
                check.passed,
                escape(&check.source)
            ));
        }
        begin(out, id, d.class_play.revision, "native_read_magic_end");
        input(out, "Session ID", "session", "", "text");
        input(out, "Ending/suppression source", "source", "", "text");
        out.push_str("<button>End Read Magic without refund</button></form></details>");
    }
}

fn render_duskblade_flare(out: &mut String, id: &str, d: &CharacterDraft) {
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
}
