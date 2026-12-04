//! Paladin healing actions.
use super::{
    forms::{begin, checked},
    ui::escape,
};
use pcgen_engine::CharacterDraft;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, e: &pcgen_engine::Engine) {
    let level = d.level_in_class("Paladin");
    if level >= 3 {
        out.push_str("<details><summary>Aura of Courage suppression</summary>");
        let mut sources = d.class_play.divine.paladin_courage_suppressions.clone();
        sources.extend(
            d.class_play
                .divine
                .paladin_courage_suppression
                .iter()
                .cloned(),
        );
        for source in sources {
            begin(
                out,
                id,
                d.class_play.revision,
                "paladin_courage_suppression",
            );
            out.push_str(&format!("<p>{}</p><input type=hidden name=source value=\"{}\"><button>Remove this suppression source</button></form>",escape(&source),escape(&source)));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "paladin_courage_suppression",
        );
        out.push_str("<input type=hidden name=suppressed value=1>");
        super::forms::input(out, "New suppression source", "source", "", "text");
        out.push_str("<p>Each actual source is recorded separately. Consciousness, class level and Paladin standing are checked independently.</p><button>Add suppression source</button></form></details>");
    }
    if level >= 5 {
        out.push_str("<details><summary>Special mount calling</summary><p>Use a sourced scene profile with the mount's already resolved derived statistics and HP. Binding reserves that actor outside the scene. Calling restores current maximum HP and costs one daily use and a full round; it does not automatically mount the rider. Called mounts count as magical beasts for type-dependent effects, gain native Improved Evasion and gain native spell resistance at Paladin 15. Their HD/BAB/save progression remains based on the sourced animal profile.</p>");
        if let Some(mount) = &d.class_play.companions.paladin_mount {
            out.push_str(&format!(
                "<p>Mount {}; source {}; called until {:?}; recorded gear {}.</p>",
                escape(&mount.actor_id),
                escape(&mount.source),
                mount.called_until,
                escape(&mount.gear.join(", "))
            ));
            begin(out, id, d.class_play.revision, "paladin_mount_death");
            super::forms::input(out,"Uncaptured current death event/source (native HP deaths are recorded automatically)","mount_death_source","","text");
            out.push_str("<button>Record actual mount death</button></form>");
            begin(out, id, d.class_play.revision, "paladin_mount_release");
            out.push_str("<button>Release mount when eligible</button></form>");
            begin(out, id, d.class_play.revision, "paladin_mount_saves");
            super::forms::input(
                out,
                "Base-save source",
                "mount_save_source",
                mount
                    .save_facts
                    .as_ref()
                    .map(|facts| facts.source.as_str())
                    .unwrap_or(""),
                "text",
            );
            for (index, label) in ["Fortitude", "Reflex", "Will"].iter().enumerate() {
                let own = mount
                    .save_facts
                    .as_ref()
                    .map(|facts| facts.own_base[index].to_string())
                    .unwrap_or_default();
                let included = mount
                    .save_facts
                    .as_ref()
                    .map(|facts| facts.included_base[index].to_string())
                    .unwrap_or_default();
                super::forms::input(
                    out,
                    &format!("Mount own base {label}"),
                    &format!("mount_own_{index}"),
                    &own,
                    "number",
                );
                super::forms::input(
                    out,
                    &format!("Base component already included in entered {label} total"),
                    &format!("mount_included_{index}"),
                    &included,
                    "number",
                );
            }
            out.push_str("<p>Enter base bonuses only. The master contributes the higher class-derived base; the mount keeps its own ability modifiers and other bonuses.</p><button>Record Share Saving Throws provenance</button></form>");
            if mount.absent_actor.is_some() {
                begin(out, id, d.class_play.revision, "paladin_mount_call");
                super::forms::input(out, "Arrival X (five-foot grid)", "mount_x", "0", "number");
                super::forms::input(out, "Arrival Y (five-foot grid)", "mount_y", "0", "number");
                checked(
                    out,
                    "The adjacent arrival space is clear",
                    "mount_arrival_clear",
                    false,
                );
                out.push_str("<button>Call special mount</button></form>");
            } else {
                begin(out, id, d.class_play.revision, "paladin_mount_dismiss");
                out.push_str("<button>Dismiss as a free action</button></form>");
            }
        } else {
            begin(out, id, d.class_play.revision, "paladin_mount_bind");
            super::forms::input(out, "Registered mount actor ID", "mount_actor", "", "text");
            super::forms::input(
                out,
                "Source and special-mount selection record",
                "mount_source",
                "",
                "text",
            );
            out.push_str("<label>Recorded gear, one item per line<textarea name=mount_gear></textarea></label><button>Bind sourced mount in celestial reserve</button></form>");
        }
        for death in &d.class_play.companions.paladin_mount_deaths {
            out.push_str(&format!(
                "<p>Death {} at second {}, Paladin level {}; dropped gear: {}. Source: {}.</p>",
                escape(&death.actor_id),
                death.seconds,
                death.paladin_level,
                escape(&death.dropped_gear.join(", ")),
                escape(&death.source)
            ));
        }
        out.push_str("<p>Death records gate replacement and supported attacks. Native HP damage, ability damage, disease, touch-rider/timed energy drain, dying-turn and HP-state deaths capture time/level automatically. Record other uncaptured deaths before advancing time or levels. Remaining death sources, actual ground inventory transfers, calling interruption and complete derived-stat synchronization remain unfinished.</p></details>");
    }
    if level > 0 {
        out.push_str("<details><summary>Paladin standing and atonement</summary><p>Record GM-adjudicated willful evil, gross code violations or loss of lawful-good alignment. A recorded fall persists until appropriate atonement is completed; changing alignment back alone is insufficient.</p>");
        if let Some(fall) = &d.class_play.divine.paladin_fall {
            out.push_str(&format!(
                "<p>Unresolved fall: {:?}; {}.</p>",
                fall.reason,
                escape(&fall.source_note)
            ));
            begin(out, id, d.class_play.revision, "paladin_atonement");
            super::forms::input(
                out,
                "Completed ritual and source/adjudication record",
                "note",
                "",
                "text",
            );
            checked(
                out,
                "Appropriate atonement has been resolved by the GM",
                "completed",
                false,
            );
            out.push_str("<button>Record completed atonement</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "paladin_fall");
            out.push_str("<label>Reason<select name=reason><option value=willful_evil>Willfully committed an evil act</option><option value=gross_code_violation>Grossly violated the code</option><option value=lost_lawful_good_alignment>Lost lawful-good alignment</option></select></label>");
            super::forms::input(
                out,
                "Event and source/adjudication record",
                "note",
                "",
                "text",
            );
            out.push_str("<button>Record Paladin fall</button></form>");
        }
        out.push_str("<p>Recording atonement does not refresh spent uses or cast a spell. Passive imported abilities, spellcasting and mount consequences still require further integration.</p></details>");
        out.push_str("<details><summary>Smite Evil</summary><p>Declare before the melee attack. A miss or a non-evil target still spends one daily use when the attack is resolved.</p>");
        for target in d
            .class_play
            .scene
            .actors
            .keys()
            .filter(|id| id.as_str() != "self")
        {
            begin(out, id, d.class_play.revision, "paladin_smite");
            out.push_str(&format!(
                "<input type=hidden name=target value=\"{}\"><p>{}</p>",
                escape(target),
                escape(target)
            ));
            checked(
                out,
                "Target is evil (GM fact)",
                "evil",
                d.class_play
                    .scene
                    .actor_evil
                    .get(target)
                    .copied()
                    .unwrap_or(false),
            );
            out.push_str("<button>Declare smite</button></form>");
        }
        out.push_str("</details>");
        if d.class_play.divine.pending_smite_target.is_some() && e.devoted_inquisitor_available(d) {
            for effect in &d.class_play.martial_stealth.devoted_inquisitor_dazes {
                out.push_str(&format!("<p>Devoted Inquisitor daze on {}: Will {} + {} vs DC {}, ends before own turn {}, ended {:?}; source {}.</p>",super::ui::escape(&effect.target),effect.die,effect.save_bonus,effect.dc,effect.ends_on_turn,effect.ended,super::ui::escape(&effect.source)));
            }
            begin(out, id, d.class_play.revision, "devoted_inquisitor_save");
            super::forms::input(
                out,
                "Devoted Inquisitor target Will d20 (requires the feat)",
                "roll",
                "",
                "number",
            );
            out.push_str("<button>Record smiting Sneak Attack rider save</button></form>");
        }
    }
    if level < 6 {
        return;
    }
    out.push_str("<details><summary>Paladin: Remove Disease</summary><p>One willing creature touched; recorded diseases are cured unless their source has an unresolved cure restriction. Magical origin alone does not prevent removal. Existing ability damage and drain remain. A successful recorded cure clears the generic diseased marker only when no disease cases remain. Parasites, source-less condition flags, unregistered spell-caused distractions and source-specific save rerolls remain unsupported here. Use the weekly resource reset only after a new week begins.</p>");
    let spent = d
        .class_play
        .scene
        .resources
        .weekly
        .get("paladin_remove_disease")
        .copied()
        .unwrap_or(0);
    for (index, case) in d.class_play.divine.necromancy.diseases.iter().enumerate() {
        begin(out, id, d.class_play.revision, "disease_cure_minimum");
        out.push_str(&format!(
            "<input type=hidden name=disease_index value=\"{index}\"><p>{}: {}</p>",
            escape(&case.target),
            escape(&case.rule.name)
        ));
        if let Some(minimum) = &case.remove_disease_minimum {
            out.push_str(&format!(
                "<p>Remove Disease minimum CL {}: {}</p>",
                minimum.caster_level,
                escape(&minimum.source)
            ));
        }
        super::forms::input(
            out,
            "Actual minimum caster level for Remove Disease",
            "minimum_caster_level",
            "",
            "number",
        );
        super::forms::input(out, "Disease rule source", "source", "", "text");
        checked(out,"The source requires this caster level; other prerequisites remain separately restricted","actual_rule",false);
        out.push_str("<button>Record disease cure prerequisite</button></form>");
    }
    out.push_str(&format!("<p>Weekly uses: {spent}/{}</p>", level / 3 - 1));
    for target in d.class_play.scene.actors.keys() {
        begin(out, id, d.class_play.revision, "paladin_remove_disease");
        out.push_str(&format!(
            "<input type=hidden name=target value=\"{}\"><p>{}</p>",
            escape(target),
            escape(target)
        ));
        checked(
            out,
            "Recipient has lowered spell resistance",
            "resistance_lowered",
            false,
        );
        super::forms::input(
            out,
            "Caster-level d20 if the recipient retains spell resistance",
            "paladin_disease_sr_die",
            "",
            "number",
        );
        checked(
            out,
            "Recipient voluntarily forgoes the harmless Fortitude save",
            "paladin_disease_save_waived",
            false,
        );
        super::forms::input(
            out,
            "Recipient Fortitude d20 if the save is not waived",
            "paladin_disease_fortitude_die",
            "",
            "number",
        );
        out.push_str("<p>Retained spell resistance uses actual SLA caster level and eligible Spell Penetration feats. A failed check spends the action and weekly use without a cure. No SR check is needed against your own ability.</p>");
        super::forms::input(
            out,
            "Optional defensive Concentration d20 (DC 18)",
            "paladin_disease_defensive_die",
            "",
            "number",
        );
        checked(
            out,
            "Ordinary activation threats resolved (required unless activating defensively)",
            "paladin_disease_threats_resolved",
            false,
        );
        checked(
            out,
            "This spell-like ability is currently suppressed",
            "paladin_disease_suppressed",
            false,
        );
        out.push_str("<details><summary>Actual environmental distractions</summary><p>Select each distraction actually affecting this activation, supply its source and roll. A current entangled condition requires its check. Spell-caused weather and nondamaging spells use the source-spell fields below.</p>");
        for (key, label) in [
            ("vigorous_motion", "Vigorous motion"),
            ("violent_motion", "Violent motion"),
            ("extraordinary_motion", "Extraordinarily violent motion"),
            ("entangled", "Entangled"),
            ("blinding_wind_rain", "Blinding wind/rain/sleet"),
            ("wind_driven_debris", "Wind-driven hail/dust/debris"),
        ] {
            checked(
                out,
                &format!("{label} actually occurs during activation"),
                &format!("disease_env_{key}"),
                false,
            );
            super::forms::input(
                out,
                "Concentration d20",
                &format!("disease_env_{key}_die"),
                "",
                "number",
            );
            super::forms::input(
                out,
                "Actual distraction source",
                &format!("disease_env_{key}_source"),
                "",
                "text",
            );
        }
        out.push_str("</details>");
        out.push_str("<p>For each actual injury during activation, choose the resolved damage event and enter a Concentration d20. DC is 13 + damage, or 13 + half continuous damage. A failed defensive, injury or queued grapple check spends the standard action and weekly use without curing disease. Record actual physical environmental distractions above; source-spell distractions use the fields below.</p>");
        out.push_str("<details><summary>Source-spell distractions</summary><p>Use a current resolved nondamaging spell on self. Its frozen save DC plus three determines Concentration DC. Resisted or negated results do not qualify. Confirm it actually distracted this activation.</p>");
        for index in 0..2 {
            checked(
                out,
                "This source spell actually distracted activation",
                &format!("disease_spell_{index}_actual"),
                false,
            );
            for (label, suffix, kind) in [
                ("Actual source casting ID", "casting", "text"),
                ("Source resolution round", "round", "number"),
                ("Concentration d20", "die", "number"),
                ("Distraction source evidence", "source", "text"),
            ] {
                super::forms::input(
                    out,
                    label,
                    &format!("disease_spell_{index}_{suffix}"),
                    "",
                    kind,
                );
            }
        }
        out.push_str("</details>");
        for slot in 0..4 {
            out.push_str(&format!("<label>Activation injury {}<select name=disease_injury_{slot}_id><option value=\"\">None</option>",slot+1));
            for (index, event) in d
                .class_play
                .combat
                .native_damage_events
                .iter()
                .enumerate()
                .filter(|(_, event)| {
                    event.target == "self"
                        && event.seconds == d.class_play.scene.encounter.seconds
                        && event.damage > 0
                })
            {
                out.push_str(&format!("<option value=\"damage:{index}\">Damage event {index}: {} HP; continuous {}</option>",event.damage,event.continuous));
            }
            for (hit_id, _hit) in d
                .class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .iter()
                .filter(|(_, hit)| {
                    hit.target == "self"
                        && !hit.cancelled
                        && hit.resolved_at == Some(d.class_play.scene.encounter.seconds)
                        && hit.resolved_damage.is_some_and(|damage| damage > 0)
                })
            {
                out.push_str(&format!(
                    "<option value=\"{}\">Resolved weapon hit {}</option>",
                    escape(hit_id),
                    escape(hit_id)
                ));
            }
            out.push_str("</select></label>");
            super::forms::input(
                out,
                "Injury Concentration d20",
                &format!("disease_injury_{slot}_die"),
                "",
                "number",
            );
        }
        out.push_str("<button>Remove disease</button></form>");
    }
    out.push_str("</details>");
}

pub(super) fn smite(
    e: &pcgen_engine::Engine,
    d: &CharacterDraft,
    f: &std::collections::BTreeMap<String, String>,
) -> Result<pcgen_engine::class_play::PlayResult, String> {
    let target = super::forms::value(f, "target")?;
    let mut updated = d.clone();
    updated
        .class_play
        .scene
        .actor_evil
        .insert(target.into(), f.contains_key("evil"));
    e.declare_smite_evil(&updated, target)
}
