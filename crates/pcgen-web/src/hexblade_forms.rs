//! Complete Warrior Hexblade curse controls and current implementation boundaries.
use super::forms::{begin, checked, input, number, value};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    let level = d.level_in_class("Hexblade");
    if level == 0 {
        return;
    }
    out.push_str("<details><summary>Complete Warrior: Hexblade</summary><p>Arcane Resistance applies only to actual spell/SLA saves. Mettle applies to successful Fortitude/Will half or partial saves while awake and conscious. Native spell acquisition enforces known capacity and the 12/15/18 exchange limits. The primary-book spell list is registered; full spell effects, historical acquisition, familiar, bonus feat history and full miss-chance/suppression coverage remain incomplete.</p>");
    if level >= 4 {
        if let Some(binding) = &d.class_play.companions.hexblade_familiar_binding {
            out.push_str(&format!(
                "<p>Native familiar actor {}: ritual {}, retired {}. Source: {}.</p>",
                super::ui::escape(&binding.actor),
                binding.ritual_index,
                binding.retired,
                super::ui::escape(&binding.source)
            ));
            if let Some(death) = binding.death_pending.as_ref().filter(|_| !binding.retired) {
                out.push_str(&format!("<p>Familiar death captured at {}, Hexblade level {}: {}. Resolve its Fortitude/XP transaction before advancing time or level.</p>",death.seconds,death.class_level,super::ui::escape(&death.source)));
            }
        }
        begin(out, id, d.class_play.revision, "hexblade_familiar_bind");
        input(
            out,
            "Actual acquired familiar's encounter actor ID",
            "familiar",
            "",
            "text",
        );
        input(
            out,
            "Identity source linking this actor to the completed ritual",
            "source",
            "",
            "text",
        );
        out.push_str("<p>Bind the native acquired familiar once. Actor must already be a living magical beast; this grants no free creature conversion or resurrection.</p><button>Bind native familiar actor</button></form>");
        if let Some(ritual) = d
            .hexblade_familiar_rituals
            .last()
            .filter(|ritual| ritual.ended.is_none())
        {
            out.push_str(&format!("<p>Familiar ritual for {}: started {}, earliest completion {}. Material payment: {}.</p>",super::ui::escape(&ritual.species),ritual.started,ritual.completes_at,super::ui::escape(&ritual.material_payment_source)));
            begin(out, id, d.class_play.revision, "hexblade_familiar_complete");
            checked(
                out,
                "The full 24-hour ritual was uninterrupted",
                "uninterrupted",
                false,
            );
            out.push_str("<button>Complete familiar ritual</button></form>");
            begin(
                out,
                id,
                d.class_play.revision,
                "hexblade_familiar_interrupt",
            );
            out.push_str("<button>Record ritual interruption</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "hexblade_familiar_begin");
            out.push_str("<label>Ordinary familiar species<select name=species><option>Bat</option><option>Cat</option><option>Hawk</option><option>Lizard</option><option>Owl</option><option>Rat</option><option>Raven</option><option>Snake (Tiny Viper)</option><option>Toad</option><option>Weasel</option></select></label>");
            input(
                out,
                "External material-payment transaction source",
                "payment_source",
                "",
                "text",
            );
            checked(
                out,
                "100 gp of magical materials were actually expended externally",
                "materials_paid",
                false,
            );
            out.push_str("<p>One familiar across all granting classes. This records the external expenditure; it does not debit an untracked purse. A prior completed familiar requires its loss/replacement lifecycle.</p><button>Begin 24-hour familiar ritual</button></form>");
        }
        begin(out, id, d.class_play.revision, "hexblade_learn");
        input(
            out,
            "Hexblade spell name from the currently accessible list",
            "spell",
            "",
            "text",
        );
        input(
            out,
            "Known Hexblade spell to exchange (optional)",
            "replace",
            "",
            "text",
        );
        checked(
            out,
            "This choice occurs at the actual Hexblade class-level acquisition",
            "at_acquisition",
            false,
        );
        out.push_str("<p>One exchange at class levels 12, 15 and 18 only; retain spell level and stay at least two spell levels below the highest currently castable level. Zero-base-slot entry levels require a Charisma bonus slot. Historical builds require ordered acquisition.</p><button>Record Hexblade spell choice</button></form>");
        if d.companions
            .iter()
            .any(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
            && d.hexblade_familiar_rituals
                .iter()
                .any(|ritual| ritual.completed)
        {
            begin(out, id, d.class_play.revision, "hexblade_familiar_loss");
            out.push_str("<label>Actual familiar loss<select name=loss_kind><option value=death>Death</option><option value=dismissal>Dismissal by master</option></select></label>");
            input(
                out,
                "Master's Fortitude d20 against DC 15",
                "fortitude_die",
                "",
                "number",
            );
            input(out, "Actual loss event source", "event_source", "", "text");
            input(
                out,
                "Campaign calendar days per year",
                "days_per_year",
                "365",
                "number",
            );
            input(
                out,
                "Campaign calendar source",
                "calendar_source",
                "",
                "text",
            );
            out.push_str("<p>Loss is 200 XP per current Hexblade level, halved on a successful save, floored at zero total XP. The year-and-day wait uses the recorded calendar. Character-level loss from reduced XP still requires advancement reconciliation.</p><button>Resolve familiar loss</button></form>");
        }
        for loss in &d.hexblade_familiar_losses {
            out.push_str(&format!("<p>Familiar {} at {}: Fortitude save {}; {} XP lost from {}; replacement not before {}. Event: {}.</p>",if loss.died {"death"} else {"dismissal"},loss.occurred,if loss.saved {"passed"} else {"failed"},loss.experience_lost,loss.experience_before,loss.replacement_not_before,super::ui::escape(&loss.event_source)));
        }
        if let Some((index, _)) = d
            .hexblade_familiar_rituals
            .iter()
            .enumerate()
            .rev()
            .find(|(_, ritual)| ritual.completed)
        {
            if d.hexblade_familiar_losses
                .iter()
                .rev()
                .find(|loss| loss.ritual_index == index)
                .is_some_and(|loss| loss.died && loss.restored.is_none())
            {
                begin(out, id, d.class_play.revision, "hexblade_familiar_restore");
                input(
                    out,
                    "Completed resurrection source for the same slain familiar",
                    "resurrection_source",
                    "",
                    "text",
                );
                checked(
                    out,
                    "Resurrection actually completed externally",
                    "completed_resurrection",
                    false,
                );
                out.push_str("<p>Returning the same familiar does not require a new familiar ritual or refund the master's XP. Resurrection casting, costs and eligibility are resolved externally.</p><button>Record familiar's return</button></form>");
            }
        }
    }
    for slot in engine
        .hexblade_bonus_feat_levels()
        .iter()
        .copied()
        .filter(|slot| level >= *slot)
    {
        if let Some(record) = d.hexblade_bonus_feats.get(&slot) {
            out.push_str(&format!(
                "<p>Level {slot} bonus feat: {}.</p>",
                super::ui::escape(&format!(
                    "{}{}",
                    record.feat_name,
                    match &record.choice {
                        Some(pcgen_core::tactics::ClassFeatChoice::School { name }) =>
                            format!(" ({name})"),
                        _ => String::new(),
                    }
                ))
            ));
        } else {
            begin(out, id, d.class_play.revision, "hexblade_bonus_feat");
            out.push_str(&format!("<input type=hidden name=slot value={slot}><label>Level {slot} bonus feat<select name=feat><option>Combat Casting</option><option>Spell Penetration</option><option>Greater Spell Penetration</option><option>Spell Focus</option><option>Greater Spell Focus</option></select></label><label>School for focus feats<select name=school><option value=\"\">No school</option><option>Enchantment</option><option>Necromancy</option><option>Transmutation</option></select></label><p>Normal prerequisites apply. Greater Spell Focus requires Spell Focus in the same school; other feats use No school.</p><button>Acquire class bonus feat</button></form>"));
        }
    }
    if let Some(source) = &d.class_play.arcane.hexblade_fall {
        out.push_str(&format!("<p>Ex-Hexblade: {}. Spells and supernatural powers are unavailable; extraordinary benefits remain.</p>",super::ui::escape(source)));
    }
    if let Some(departure) = &d.hexblade_familiar_departure {
        out.push_str(&format!("<p>The former {} familiar became an ordinary animal at {}. Familiar powers and its encounter familiar relationship have ended.</p>",super::ui::escape(&departure.species),departure.converted_at));
        if let Some((at, source)) = &departure.departed {
            out.push_str(&format!(
                "<p>Animal departed at {at}: {}.</p>",
                super::ui::escape(source)
            ));
        } else {
            begin(
                out,
                id,
                d.class_play.revision,
                "hexblade_familiar_departure",
            );
            input(
                out,
                "Actual ordinary-animal departure source",
                "departure_source",
                "",
                "text",
            );
            checked(
                out,
                "The animal actually left when able to do so",
                "actually_departed",
                false,
            );
            out.push_str("<p>Record departure when possible. Conversion is already effective; no familiar death/dismissal XP charge applies to this departure. Encounter animal statistics require separate reconciliation.</p><button>Record animal departure</button></form>");
        }
    }
    let used = d
        .class_play
        .scene
        .resources
        .daily
        .get("hexblade_curse")
        .copied()
        .unwrap_or(0);
    let turn = d.class_play.combat.tactics.reactive_actions.as_ref();
    let round_used =
        turn.is_some_and(|turn| d.class_play.arcane.hexblade_curse_turn == Some(turn.turn));
    let curse_available = turn.is_some_and(|turn| turn.own_turn_open)
        && !round_used
        && used < 1 + (level.min(20) - 1) / 4;
    out.push_str(&format!("<p>Curse uses spent: {used}/{}. Use is spent on either save result. Same-family penalties do not stack.</p>",1+(level.min(20)-1)/4));
    out.push_str(&format!("<p>Curse already attempted in the current recorded round: {round_used}. Complete Warrior errata permits one attempt per round; an open actual own turn is required.</p>"));
    begin(out, id, d.class_play.revision, "hexblade_curse");
    input(
        out,
        "Visible foe actor ID within 60 feet",
        "target",
        "",
        "text",
    );
    input(out, "Target Will d20", "will_die", "", "number");
    checked(
        out,
        "Foe actually visible to the Hexblade",
        "visible",
        false,
    );
    out.push_str(if curse_available {
        "<button>Unleash Hexblade curse as a free action</button></form>"
    } else {
        "<button disabled>Unleash Hexblade curse as a free action</button></form>"
    });
    begin(out, id, d.class_play.revision, "hexblade_curse_remove");
    input(out, "Actual cursed target actor", "target", "", "text");
    input(
        out,
        "Completed external curse-removal source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "An actual effect has already removed or dispelled this curse",
        "actual",
        false,
    );
    out.push_str("<button>Record completed external curse removal</button></form>");
    for ending in &d.class_play.arcane.hexblade_curse_endings {
        out.push_str(&format!(
            "<p>Curse removal on {} at second {}: {} native records; source {}.</p>",
            super::ui::escape(&ending.target),
            ending.seconds,
            ending.removed.len(),
            super::ui::escape(&ending.source)
        ));
    }
    if level >= 12 {
        begin(out, id, d.class_play.revision, "hexblade_unluck");
        out.push_str("<button>Activate Aura of Unluck as a free action</button></form>");
        if let Some(until) = d
            .class_play
            .arcane
            .hexblade_unluck_until
            .filter(|until| *until > d.class_play.scene.encounter.seconds)
        {
            out.push_str(&format!("<p>Aura of Unluck expires at {until}; resolve recorded incoming attack miss chances before damage.</p>"));
        }
    }
    for curse in d
        .class_play
        .arcane
        .hexblade_curses
        .iter()
        .filter(|curse| curse.expires > d.class_play.scene.encounter.seconds)
    {
        out.push_str(&format!(
            "<p>{}: Hexblade curse -{}, expires at {}.</p>",
            super::ui::escape(&curse.target),
            curse.penalty,
            curse.expires
        ));
    }
    for (target, until) in d
        .class_play
        .arcane
        .hexblade_curse_save_immunity
        .iter()
        .filter(|(_, until)| **until > d.class_play.scene.encounter.seconds)
    {
        out.push_str(&format!(
            "<p>{}: immune to this Hexblade's curse until {} after a successful save.</p>",
            super::ui::escape(target),
            until
        ));
    }
    out.push_str("</details>");
}
pub(super) fn execute(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "hexblade_curse_remove" => engine.record_external_hexblade_curse_removal(
            d,
            value(f, "target")?,
            value(f, "source")?,
            f.contains_key("actual"),
        ),
        "hexblade_unluck" => engine.activate_hexblade_unluck(d),
        "hexblade_curse" => engine.use_hexblade_curse(
            d,
            value(f, "target")?,
            number(f, "will_die")?,
            f.contains_key("visible"),
        ),
        _ => Err("Unknown Hexblade action".into()),
    }
}
