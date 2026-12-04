//! Cleric and Favored Soul encounter tracking forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::{CharacterDraft, Engine};

pub(super) fn render_cleric(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Cleric") > 0 {
        render_cleric_war_weapon(out, id, d);
        render_cleric_faith(out, id, d);
        render_cleric_spontaneous_domain(out, id, d);
    }
}

fn render_cleric_war_weapon(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.domains
        .iter()
        .any(|domain| domain.eq_ignore_ascii_case("War"))
        || d.class_play.divine.cleric_war_weapon.is_some()
        || !d.class_play.divine.cleric_war_history.is_empty()
    {
        out.push_str("<details><summary>Cleric War-domain favored weapon</summary>");
        if let Some(record) = &d.class_play.divine.cleric_war_weapon {
            out.push_str(&format!("<p>Recorded deity {}, weapon {}. Source: {}. Requires current faith, War domain and the same deity.</p>",escape(&record.deity),escape(&record.weapon),escape(&record.source)));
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
        if d.class_play.divine.cleric_war_weapon.is_some() {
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
            out.push_str(
                "<button>Archive inactive source without granting another weapon</button></form>",
            );
        }
        for event in &d.class_play.divine.cleric_war_history {
            out.push_str(&format!(
                "<p>Retired {} ({}) at {}: {}. Source: {}</p>",
                escape(&event.grant.weapon),
                escape(&event.grant.deity),
                event.seconds,
                escape(&event.reason),
                escape(&event.source)
            ));
        }
        out.push_str("</details>");
    }
}

fn render_cleric_faith(out: &mut String, id: &str, d: &CharacterDraft) {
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
    for event in &d.class_play.divine.cleric_faith_events {
        out.push_str(&format!(
            "<p>At {}: restored {}. Source: {}</p>",
            event.seconds,
            event.restored,
            escape(&event.source)
        ));
    }
    out.push_str("</details>");
}

fn render_cleric_spontaneous_domain(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Spontaneous Domain Casting — PHB II p.37</summary><p>Ordinary-preparation conversion is available in the Cleric casting form. One additional domain copy can be prepared through the spellcasting page; cure/inflict alternatives require original polarity. Additional payment/delivery combinations remain unfinished.</p>");
    if let Some(choice) = &d.class_play.divine.spontaneous_domain_casting {
        out.push_str(&format!(
            "<p>Permanent selected domain: {}. Source: {}</p>",
            escape(&choice.domain),
            escape(&choice.source)
        ));
        out.push_str(&format!("<p>Current selected-domain access: {}. Original conversion polarity: {}. Polarity source: {}</p>",d.domains.iter().any(|domain|domain.eq_ignore_ascii_case(&choice.domain)),match choice.original_cure {Some(true)=>"cure",Some(false)=>"inflict",None=>"not recorded"},escape(choice.polarity_source.as_deref().unwrap_or("not recorded"))));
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
    if d.class_play.divine.spontaneous_domain_casting.is_some() {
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
    for event in &d.class_play.divine.spontaneous_domain_changes {
        out.push_str(&format!(
            "<p>Domain change at {}: {} to {}, cause {}. Source: {}</p>",
            event.seconds,
            escape(&event.previous.domain),
            escape(&event.replacement),
            escape(&event.reason),
            escape(&event.source)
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
    for record in d.class_play.divine.cleric_preparation_kinds.values() {
        out.push_str(&format!(
            "<p>{}: {} ordinary, {} domain, {} total. Source: {}</p>",
            escape(&record.spell),
            record.ordinary,
            record.domain,
            record.copies,
            escape(&record.source)
        ));
    }
    out.push_str("</details>");
}

pub(super) fn render_favored_soul(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    render_favored_soul_deitys_favor(out, id, d);
    render_favored_soul_weapon_feats(out, id, d, engine);
    render_favored_soul_wings_dr_resist(out, id, d);
}

fn render_favored_soul_deitys_favor(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Favored Soul") >= 3
        || d.class_play.divine.favored_soul_deitys_favor.is_some()
    {
        out.push_str("<details><summary>Favored Soul Deity's Favor replacement</summary><p>PHB II p.43: replaces deity weapon focus and specialization; favored-weapon proficiency remains. The benefit operation uses actual initial spell outcomes and records one recipient selection per casting. Unresolved temporary HP overlap requires a separate source-bound decision.</p>");
        if let Some(source) = &d.class_play.divine.favored_soul_deitys_favor {
            out.push_str(&format!("<p>Selected. Source: {}</p>", escape(source)));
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
            for (casting, record) in &d.class_play.divine.deity_favor_uses {
                if let Some(ruling) = &record.equal_duration_ruling {
                    out.push_str(&format!(
                        "<p>Equal-value duration ruling: {}. Source: {}</p>",
                        escape(&ruling.selected),
                        escape(&ruling.source)
                    ));
                }
                out.push_str(&format!(
                    "<p>{}: spell level {}, chosen allies {}, second {}. Source: {}</p>",
                    escape(casting),
                    record.spell_level,
                    escape(&format!("{:?}", record.targets)),
                    record.seconds,
                    escape(&record.source)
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
}

fn render_favored_soul_weapon_feats(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    engine: &Engine,
) {
    let deity_weapon_levels = engine.favored_soul_deity_weapon_levels();
    let min_deity_weapon_level = deity_weapon_levels.first().copied();
    if min_deity_weapon_level.is_some_and(|min| d.level_in_class("Favored Soul") >= min)
        || !d.class_play.divine.favored_soul_weapon_feats.is_empty()
        || !d
            .class_play
            .divine
            .favored_soul_alternative_feats
            .is_empty()
    {
        let levels_and = pcgen_engine::bonus_feats::format_level_list(&deity_weapon_levels, "and");
        let levels_or = pcgen_engine::bonus_feats::format_level_list(&deity_weapon_levels, "or");
        let default_level = min_deity_weapon_level
            .map(|level| level.to_string())
            .unwrap_or_default();
        out.push_str(&format!("<details><summary>Favored Soul deity weapon feats</summary><p>Class levels {levels_and} grant Weapon Focus and Weapon Specialization for the actual deity favored weapon. Already possessing the matching feat permits the conditional alternative branch below. It supports the current acquisition frame, untargeted feats and Skill Focus with a catalog skill. Repeated native Skill Focus can select different skills. Mixed-source targeted acquisitions, other targets and historical alternatives remain incomplete.</p>"));
        for (level, record) in &d.class_play.divine.favored_soul_weapon_feats {
            out.push_str(&format!(
                "<p>Class level {level}: {} ({}). Source: {}</p>",
                escape(&record.feat_name),
                escape(&record.weapon),
                escape(&record.source)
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
        for (level, record) in &d.class_play.divine.favored_soul_alternative_feats {
            out.push_str(&format!(
                "<p>Class level {level} alternative: {}, instead of {} ({}). Source: {}</p>",
                escape(&format!(
                    "{} {:?}",
                    record.acquisition.feat_name, record.acquisition.choice
                )),
                escape(&record.original_feat),
                escape(&record.weapon),
                escape(&record.source)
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
}

fn render_favored_soul_wings_dr_resist(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Favored Soul") >= 17
        || d.class_play.divine.favored_soul_wing_choice.is_some()
    {
        out.push_str("<details><summary>Favored Soul permanent wings</summary><p>Actual class level 17 grants extraordinary flight 60 feet with good maneuverability, while carrying no more than a light load. Record current carried load. Good alignment gives feathered wings; evil gives batlike wings. A character neither good nor evil chooses appearance. No timed activation or supernatural suppression applies.</p>");
        if let Some(choice) = &d.class_play.divine.favored_soul_wing_choice {
            out.push_str(&format!(
                "<p>Recorded neutral appearance: {}. Source: {}</p>",
                escape(&choice.appearance),
                escape(&choice.source)
            ));
        } else {
            begin(out, id, d.class_play.revision, "favored_soul_wings");
            out.push_str("<label>Neutral moral-axis appearance<select name=wing_appearance><option value=feathered>Feathered</option><option value=batlike>Batlike</option></select></label>");
            input(out, "Wing appearance choice source", "source", "", "text");
            out.push_str("<button>Record neutral wing appearance</button></form>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Favored Soul") >= 20
        || d.class_play.divine.favored_soul_dr_choice.is_some()
    {
        out.push_str("<details><summary>Favored Soul capstone damage reduction</summary><p>Actual class level 20: lawful alignment gives 10/silver; chaotic gives 10/cold iron. A character neither lawful nor chaotic chooses one. Supernatural suppression removes this DR, not extraordinary energy resistance.</p>");
        if let Some(choice) = &d.class_play.divine.favored_soul_dr_choice {
            out.push_str(&format!(
                "<p>Recorded neutral-axis choice: {}. Source: {}</p>",
                escape(&choice.bypass),
                escape(&choice.source)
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
            d.class_play.divine.favored_soul_suppression.is_some(),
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
    if d.level_in_class("Favored Soul") >= 5
        || !d.class_play.divine.favored_soul_resistances.is_empty()
    {
        out.push_str("<details><summary>Favored Soul energy resistance choices</summary><p>Select a different energy at actual class levels 5, 10 and 15. Each selected type has resistance 10, combined by maximum with other resistance sources. This extraordinary benefit is not a spell-like activation.</p>");
        for (at, choice) in &d.class_play.divine.favored_soul_resistances {
            out.push_str(&format!(
                "<p>Class level {at}: {:?}, {}. Source: {}</p>",
                choice.energy,
                if *at <= d.level_in_class("Favored Soul") {
                    "acquired"
                } else {
                    "retained history; currently unavailable"
                },
                escape(&choice.source)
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
}
