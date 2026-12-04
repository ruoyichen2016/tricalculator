//! PHB II Knight defensive scene operations.
use super::forms::{begin, checked, input, number, value};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    if d.level_in_class("Knight") == 0 {
        return;
    }
    if d.level_in_class("Knight") >= 8 {
        out.push_str("<details><summary>Call to Battle: fear ability records</summary><p>Register an ongoing fear ability whose original successful save negates it. Bound native fear conditions are removed on success; external consequences must be synchronized with their source tracker.</p>");
        begin(out, id, d.class_play.revision, "knight_rally_record");
        for (label, name, default, kind) in [
            ("Unique fear effect ID", "effect_id", "", "text"),
            ("Recipient actor", "target", "", "text"),
            ("Ability and rule source", "source", "", "text"),
            ("Original save DC", "dc", "", "number"),
            ("Expiration time", "expires", "", "number"),
            (
                "Native condition-to-casting bindings (JSON object)",
                "bindings",
                "{}",
                "text",
            ),
        ] {
            input(out, label, name, default, kind);
        }
        out.push_str("<label>Original save<select name=save><option value=will>Will</option><option value=fortitude>Fortitude</option><option value=reflex>Reflex</option></select></label>");
        input(
            out,
            "Exact encounter fear source (blank for spell bindings)",
            "encounter_source",
            "",
            "text",
        );
        checked(
            out,
            "Source confirms a fear effect with a negating successful save",
            "negating_fear",
            false,
        );
        out.push_str("<button>Register fear ability</button></form>");
        for (key, source) in d
            .class_play
            .scene
            .fear_save_sources
            .iter()
            .filter(|(_, source)| {
                source.expires > d.class_play.scene.encounter.seconds
                    && !source.ambiguous
                    && d.class_play
                        .scene
                        .encounter
                        .conditions
                        .iter()
                        .any(|condition| {
                            condition.target == source.target
                                && condition.source == source.condition_source
                                && condition.remaining_seconds != Some(0)
                        })
            })
        {
            begin(out, id, d.class_play.revision, "knight_rally_presence");
            out.push_str(&format!("<p>Original presence event {}: {} — Will DC {}, expires {}.</p><input type=hidden name=source_key value=\"{}\">",super::ui::escape(&source.event),super::ui::escape(&source.target),source.dc,source.expires,super::ui::escape(key)));
            input(
                out,
                "Unique Call to Battle binding ID",
                "effect_id",
                "",
                "text",
            );
            out.push_str("<button>Bind original presence data</button></form>");
        }
        for (key, effect) in &d.class_play.combat.tactics.rally_effects {
            if effect.ended || effect.expires <= d.class_play.scene.encounter.seconds {
                continue;
            }
            begin(out, id, d.class_play.revision, "knight_rally_retry");
            input(out, "Fear effect ID", "effect_id", key, "text");
            input(out, "Ally saving-throw d20", "roll", "", "number");
            out.push_str("<button>Grant fear ability retry</button></form>");
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Call to Battle: native fear spell</summary><p>Spend one swift action and challenge use to grant another ally a save against an ongoing fear spell. This entry supports negating saves and Fear's one-round shaken result; other partial-save results and external fear abilities require separate integration. The printed ability gives no numeric range.</p>");
        begin(out, id, d.class_play.revision, "knight_call_battle");
        input(out, "Allied recipient actor ID", "target", "", "text");
        input(out, "Native fear casting ID", "effect_id", "", "text");
        input(out, "Ally saving-throw d20", "roll", "", "number");
        out.push_str("<button>Grant fear save retry</button></form></details>");
    }
    out.push_str("<p>Knight alignment rules: nonlawful ex-knights cannot use challenge-dependent abilities and receive no Knight's Code penalty. Other Knight features remain available. Returning to lawful alignment restores challenge eligibility without replenishing spent daily uses.</p>");
    out.push_str("<details><summary>Knight's Code</summary><p>Each violation loses one available challenge use. If none is available, attack rolls and saves take a fixed -2 penalty for the rest of the day. Record actual events; this form does not grant a flanking bonus or perform an attack.</p>");
    begin(out, id, d.class_play.revision, "knight_code_violation");
    input(out, "Unique violation event ID", "event_id", "", "text");
    out.push_str("<label>Violation<select name=reason><option value=claimed_flanking_bonus>Claimed the flanking attack bonus</option><option value=attacked_flat_footed>Attacked a flat-footed opponent</option><option value=dealt_lethal_to_helpless>Dealt lethal damage to a helpless opponent</option></select></label><button>Record violation and apply consequence</button></form></details>");
    if d.level_in_class("Knight") < 2 {
        return;
    }
    if d.level_in_class("Knight") >= 16 {
        if d.level_in_class("Swashbuckler") >= 11 {
            begin(out, id, d.class_play.revision, "knight_loyalty_lucky");
            input(
                out,
                "Bond of Loyalty effect/casting ID",
                "effect_id",
                "",
                "text",
            );
            checked(
                out,
                "Native spell (otherwise external recorded ability)",
                "native_spell",
                true,
            );
            input(out, "Lucky replacement d20", "reroll", "", "number");
            out.push_str("<button>Queue Lucky for this loyalty retry</button></form>");
        }
        out.push_str("<details><summary>Bond of Loyalty</summary><p>Once per round as a free action, spend one Knight's Challenge use to retry an ongoing mind-affecting effect's original saving throw. Control by that effect does not prevent this ability. With turn tracking, use is limited to once per open own turn; untracked scenes use a six-second interval.</p>");
        begin(out, id, d.class_play.revision, "knight_loyalty_native");
        input(
            out,
            "Native casting ID affecting self",
            "effect_id",
            "",
            "text",
        );
        input(out, "Additional saving-throw d20", "roll", "", "number");
        out.push_str("<button>Retry native spell save with Bond of Loyalty</button></form>");
        for (effect_id, effect) in &d.class_play.combat.tactics.loyalty_effects {
            if effect.ended || effect.expires <= d.class_play.scene.encounter.seconds {
                continue;
            }
            out.push_str(&format!(
                "<p>External effect {}: {}; {:?} DC {}; expires at {} seconds.</p>",
                super::ui::escape(effect_id),
                super::ui::escape(&effect.source),
                effect.save,
                effect.dc,
                effect.expires
            ));
            begin(out, id, d.class_play.revision, "knight_loyalty_external");
            out.push_str(&format!(
                "<input type=hidden name=effect_id value=\"{}\">",
                super::ui::escape(effect_id)
            ));
            input(out, "Additional saving-throw d20", "roll", "", "number");
            out.push_str("<button>Retry external effect save</button></form>");
        }
        begin(out, id, d.class_play.revision, "knight_loyalty_record");
        input(out, "Unique external effect ID", "effect_id", "", "text");
        input(out, "Ability name and source", "source", "", "text");
        out.push_str("<label>Original saving throw<select name=save><option value=will>Will</option><option value=fortitude>Fortitude</option><option value=reflex>Reflex</option></select></label>");
        input(out, "Original save DC", "dc", "", "number");
        input(
            out,
            "Effect expires at encounter seconds",
            "expires",
            "",
            "number",
        );
        checked(
            out,
            "This ongoing mind-affecting ability currently affects self",
            "ongoing_mind_affecting",
            false,
        );
        out.push_str("<p>External ability consequences remain in the external tracker. Successful retries mark this record ended; synchronize those consequences separately. Include source-specific conditional save bonuses in the scene defense facts.</p><button>Record external effect for a later retry</button></form></details>");
    }
    let knight_slots = engine.knight_bonus_feat_levels();
    if knight_slots
        .iter()
        .any(|&slot| d.level_in_class("Knight") >= slot)
    {
        out.push_str("<details><summary>Knight bonus feats</summary><p>Class slots have a restricted list and retain normal feat prerequisites.</p>");
        for &slot in knight_slots {
            if d.level_in_class("Knight") < slot {
                continue;
            }
            if let Some(choice) = d.knight_bonus_feats.get(&slot) {
                out.push_str(&format!(
                    "<p>Knight {slot}: {}{}, recorded at character level {}.</p>",
                    choice.feat.name(),
                    if choice.feat == pcgen_core::tactics::KnightBonusFeat::WeaponFocusLance {
                        " (lance)"
                    } else {
                        ""
                    },
                    choice.recorded_character_level
                ));
                continue;
            }
            begin(out, id, d.class_play.revision, "knight_bonus_feat");
            out.push_str(&format!("<input type=hidden name=slot value={slot}><label>Knight level {slot} bonus feat<select name=feat>"));
            for (key, label) in [
                ("animal_affinity", "Animal Affinity"),
                ("diehard", "Diehard"),
                ("endurance", "Endurance"),
                ("great_fortitude", "Great Fortitude"),
                ("iron_will", "Iron Will"),
                ("quick_draw", "Quick Draw"),
                ("ride_by_attack", "Ride-By Attack"),
                ("spirited_charge", "Spirited Charge"),
                ("trample", "Trample"),
                ("weapon_focus_lance", "Weapon Focus (lance)"),
            ] {
                out.push_str(&format!("<option value={key}>{label}</option>"));
            }
            out.push_str("</select></label><button>Record Knight bonus feat</button></form>");
        }
        out.push_str("</details>");
    }
    out.push_str("<details><summary>Land speed and Armor Mastery</summary><p>Record carried load separately from worn armor. Special material classifications and racial movement exceptions may be supplied explicitly.</p>");
    begin(out, id, d.class_play.revision, "knight_land_movement");
    let context = d.class_play.combat.land_movement.as_ref();
    out.push_str("<label>Carried load<select name=load>");
    for (key, label, kind) in [
        ("light", "Light", pcgen_core::movement::LoadCategory::Light),
        (
            "medium",
            "Medium",
            pcgen_core::movement::LoadCategory::Medium,
        ),
        ("heavy", "Heavy", pcgen_core::movement::LoadCategory::Heavy),
        (
            "overloaded",
            "Overloaded; stagger five feet as a full-round action",
            pcgen_core::movement::LoadCategory::Overloaded,
        ),
    ] {
        out.push_str(&format!(
            "<option value={key}{}>{label}</option>",
            if context.is_some_and(|value| value.load == kind) {
                " selected"
            } else {
                ""
            }
        ));
    }
    out.push_str(
        "</select></label><label>Effective armor category override<select name=armor_override>",
    );
    for (key, label, kind) in [
        ("", "Use worn equipment", None),
        (
            "none",
            "No armor",
            Some(pcgen_core::movement::ArmorWeight::None),
        ),
        (
            "light",
            "Light",
            Some(pcgen_core::movement::ArmorWeight::Light),
        ),
        (
            "medium",
            "Medium",
            Some(pcgen_core::movement::ArmorWeight::Medium),
        ),
        (
            "heavy",
            "Heavy",
            Some(pcgen_core::movement::ArmorWeight::Heavy),
        ),
    ] {
        out.push_str(&format!(
            "<option value=\"{key}\"{}>{label}</option>",
            if context.and_then(|value| value.effective_armor_override) == kind {
                " selected"
            } else {
                ""
            }
        ));
    }
    out.push_str("</select></label>");
    input(
        out,
        "Standard reduced speed for unlisted base speeds (optional)",
        "reduced_speed",
        &context
            .and_then(|value| value.standard_reduced_speed)
            .map(|value| value.to_string())
            .unwrap_or_default(),
        "number",
    );
    input(
        out,
        "Other effect's maximum land speed (optional)",
        "other_speed_cap",
        &context
            .and_then(|value| value.other_speed_cap)
            .map(|value| value.to_string())
            .unwrap_or_default(),
        "number",
    );
    checked(
        out,
        "Another rule ignores armor speed reduction",
        "ignore_armor",
        context.is_some_and(|value| value.ignores_armor_slowing),
    );
    checked(
        out,
        "Another rule ignores medium/heavy load speed reduction",
        "ignore_load",
        context.is_some_and(|value| value.ignores_load_slowing),
    );
    out.push_str("<button>Record land-speed conditions</button></form>");
    if context.is_some() {
        begin(out, id, d.class_play.revision, "knight_land_movement_clear");
        out.push_str("<button>Clear land-speed conditions</button></form>");
    }
    out.push_str("</details>");
    out.push_str("<details><summary>Shield Block</summary>");
    begin(out, id, d.class_play.revision, "knight_shield_block");
    input(
        out,
        "Designated opponent ID",
        "opponent",
        d.class_play
            .combat
            .tactics
            .shield_block_target
            .as_deref()
            .unwrap_or(""),
        "text",
    );
    checked(
        out,
        "Designation occurs during the knight's own action",
        "own_action",
        false,
    );
    out.push_str("<button>Designate Shield Block opponent</button></form>");
    begin(out, id, d.class_play.revision, "knight_ac");
    input(out, "Attacker ID", "opponent", "", "text");
    checked(out, "Ordinary touch attack", "touch", false);
    out.push_str("<button>Determine knight AC against attacker</button></form></details>");
    if d.level_in_class("Knight") >= 3 {
        out.push_str("<details><summary>Bulwark of Defense</summary>");
        begin(out, id, d.class_play.revision, "knight_foe_turn");
        input(out, "Opponent ID", "opponent", "", "text");
        input(out, "Unique opponent turn ID", "turn_id", "", "text");
        checked(
            out,
            "Opponent starts this turn in the knight's threatened area",
            "started_threatened",
            false,
        );
        out.push_str("<button>Record opponent turn start</button></form>");
        begin(out, id, d.class_play.revision, "knight_foe_turn_end");
        input(out, "Opponent ID", "opponent", "", "text");
        input(
            out,
            "Current actual opponent turn ID",
            "turn_id",
            "",
            "text",
        );
        out.push_str("<button>End this opponent's actual turn</button></form><p>End an existing turn before recording its next one. Earlier turn IDs cannot be reused to replace start-of-turn threat evidence.</p>");
        begin(out, id, d.class_play.revision, "knight_terrain");
        input(out, "Opponent ID", "opponent", "", "text");
        input(out, "Current opponent turn ID", "turn_id", "", "text");
        input(
            out,
            "Ordinary movement cost for the square in feet",
            "base_feet",
            "5",
            "number",
        );
        checked(
            out,
            "This square is currently threatened by the knight",
            "threatened",
            false,
        );
        checked(
            out,
            "Square is already difficult terrain",
            "difficult",
            false,
        );
        out.push_str("<button>Determine movement cost</button></form>");
        begin(out, id, d.class_play.revision, "hinder_land_profile");
        input(out, "Moving actor ID", "target", "", "text");
        input(
            out,
            "Actual unhindered base land speed",
            "base_land_speed",
            "30",
            "number",
        );
        input(
            out,
            "Actual actor land-speed evidence",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Record actual actor land-speed profile</button></form>");
        begin(out, id, d.class_play.revision, "knight_land_path");
        input(out, "Moving opponent ID", "opponent", "", "text");
        input(
            out,
            "Current actual opponent turn ID",
            "turn_id",
            "",
            "text",
        );
        input(
            out,
            "Unique actual move-action event ID",
            "event",
            "",
            "text",
        );
        input(
            out,
            "Intended adjacent grid steps with actual threatened/difficult facts (JSON array)",
            "steps",
            "[]",
            "text",
        );
        input(
            out,
            "Actual route, ordinary land conditions, action and reaction evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "The moving actor actually has this move action available",
            "move_available",
            false,
        );
        checked(out,"Ordinary land conditions except explicitly checked passage through this knight; no independent armor/load, restricted-speed or exceptional movement regime","ordinary_land",false);
        checked(
            out,
            "All actual opportunity reactions are resolved or absent",
            "opportunities_resolved",
            false,
        );
        out.push_str("<p>Each step supplies x, y, threatened and difficult. Costs use actual terrain and the current land-speed profile, including Hinder. This is a move action, not a free five-foot step, run or charge. Use the exact recorded Tumble event ID to apply its half/full-speed budget. Only an explicitly recorded occupied-space Tumble task permits passing through this knight. Failure stops before entry; movement cannot end in that square. Other occupied actors remain separate work. Mixed segments require the original pre-roll plan and explicit tumble true/false on every step.</p><button>Execute actual Knight-opponent land route</button></form></details>");
        for (event, route) in &d.class_play.combat.knight_land_moves {
            out.push_str(&format!(
                "<p>Captured Tumble speed {:?}; pre-Tumble terrain cost {:?}.</p>",
                route.tumble_speed, route.terrain_cost
            ));
            out.push_str(&format!("<p>Entered steps {:?}; stopped before occupied square {:?}. Unentered planned steps are not executed.</p>",route.executed_steps,route.stopped_before_occupied));
            out.push_str(&format!("<p>Route {}: {} / turn {}, {:?} to {:?}; base cost {}, actual cost {}, diagonal steps {} after {} previous. {}</p>",super::ui::escape(event),super::ui::escape(&route.opponent),super::ui::escape(&route.turn_id),route.from,route.to,route.base_cost,route.movement_cost,route.diagonal_steps,route.diagonal_before,super::ui::escape(&route.source)));
        }
    }
    if d.level_in_class("Knight") >= 5 {
        out.push_str("<details><summary>Vigilant Defender</summary>");
        begin(out, id, d.class_play.revision, "knight_path_plan");
        input(out, "Unique movement/check event ID", "event", "", "text");
        input(out, "Moving opponent ID", "opponent", "", "text");
        input(out, "Current opponent turn ID", "turn_id", "", "text");
        input(out,"Original intended adjacent steps; every step includes tumble true or false (JSON array)","steps","[]","text");
        out.push_str("<label>Pre-roll Tumble speed<select name=tumble_speed required><option value=\"\">Choose mode</option><option value=half>Half speed</option><option value=full>Full speed with -10 check</option></select></label><label>Pre-roll Tumble task<select name=tumble_task required><option value=\"\">Choose task</option><option value=avoid_opportunity>Avoid this knight's opportunity</option><option value=through_knight_space>Pass through this knight's square</option></select></label>");
        checked(
            out,
            "The route's current starting square is threatened by this knight",
            "start_threatened",
            false,
        );
        input(
            out,
            "Original segment, current-threat, task and mode evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "All original segment choices are fixed before the actual Tumble roll",
            "before_roll",
            false,
        );
        out.push_str("<p>Optional for whole-route Tumble; required for mixed walking/Tumble. Planning spends no action or die. Walking out of this knight's threat needs a separately ordered unprotected opportunity and is outside this mixed-route entry.</p><button>Record original pre-roll mixed path</button></form>");
        for (event, plan) in &d.class_play.combat.knight_path_plans {
            out.push_str(&format!("<p>Original plan {}: {} / {}, speed {:?}, task {:?}, planned cost {}/{}. {}</p><pre>{}</pre>",super::ui::escape(event),super::ui::escape(&plan.opponent),super::ui::escape(&plan.turn_id),plan.speed,plan.task,plan.movement_cost_at_declaration,plan.speed_at_declaration,super::ui::escape(&plan.source),super::ui::escape(&serde_json::to_string(&plan.steps).unwrap_or_default())));
        }
        begin(out, id, d.class_play.revision, "knight_vigilant");
        input(
            out,
            "Unique actual movement opportunity event ID (use this same ID for any resulting AoO)",
            "event",
            "",
            "text",
        );
        input(out, "Actual moving opponent ID", "opponent", "", "text");
        input(out, "Current opponent turn ID", "turn_id", "", "text");
        input(
            out,
            "Tumble DC before Vigilant Defender",
            "base_dc",
            "15",
            "number",
        );
        input(out, "Opponent Tumble d20", "roll", "", "number");
        input(
            out,
            "Complete opponent Tumble modifier before accelerated-tumbling penalty",
            "bonus",
            "",
            "number",
        );
        out.push_str("<label>Actual pre-roll Tumble speed<select name=tumble_speed required><option value=\"\">Choose the actual movement mode</option><option value=half>Half speed: ordinary check, doubled path budget</option><option value=full>Full speed: -10 check, ordinary path budget</option></select></label>");
        out.push_str("<label>Actual pre-roll Tumble task<select name=tumble_task required><option value=\"\">Choose the original task</option><option value=avoid_opportunity>Avoid this knight's opportunity attack; base DC at least 15</option><option value=through_knight_space>Pass through this knight's occupied square; base DC at least 25</option></select></label>");
        input(
            out,
            "Actual Tumble ranks (at least one)",
            "ranks",
            "",
            "number",
        );
        input(
            out,
            "Actual movement, training, complete modifier and base-DC source",
            "source",
            "",
            "text",
        );
        checked(out,"This actual trained Tumble avoids this knight's AoO; threat, armor/load, speed and movement-action circumstances are resolved","actual_context",false);
        out.push_str("<button>Resolve Tumble against Vigilant Defender</button></form></details>");
        for (event, check) in &d.class_play.combat.knight_tumble_checks {
            out.push_str(&format!("<p>Tumble {}: opponent {}, turn {}, {} + {} - {} = {} vs base {} + Knight {} = {}; passed {}, speed {:?}, task {:?}. {}</p>",super::ui::escape(event),super::ui::escape(&check.opponent),super::ui::escape(&check.turn_id),check.die,check.modifier,check.speed_penalty,check.total,check.base_dc,check.knight_level,check.dc,check.passed,check.speed,check.task,super::ui::escape(&check.source)));
        }
    }
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let query = |success: bool, facts: Vec<String>| {
        Ok(PlayResult {
            state: d.class_play.clone(),
            success,
            facts,
        })
    };
    match value(f, "op")? {
        "knight_code_violation" => e.record_knight_code_violation(
            d,
            value(f, "event_id")?,
            serde_json::from_value(serde_json::Value::String(value(f, "reason")?.into()))
                .map_err(|_| "Invalid code violation")?,
        ),
        "knight_loyalty_lucky" => e.queue_loyalty_lucky(
            d,
            value(f, "effect_id")?,
            f.contains_key("native_spell"),
            number(f, "reroll")?,
        ),
        "knight_rally_retry" => {
            e.call_to_battle_ability(d, value(f, "effect_id")?, number(f, "roll")?)
        }
        "knight_rally_presence" => {
            e.record_rally_from_presence(d, value(f, "effect_id")?, value(f, "source_key")?)
        }
        "knight_rally_record" => {
            let save = match value(f, "save")? {
                "will" => pcgen_core::magic::SaveKind::Will,
                "fortitude" => pcgen_core::magic::SaveKind::Fortitude,
                "reflex" => pcgen_core::magic::SaveKind::Reflex,
                _ => return Err("Invalid original save".into()),
            };
            e.record_rally_fear(
                d,
                value(f, "effect_id")?,
                pcgen_core::tactics::RallyFearEffect {
                    target: value(f, "target")?.into(),
                    source: value(f, "source")?.into(),
                    save,
                    dc: value(f, "dc")?.parse().map_err(|_| "Invalid DC")?,
                    expires: value(f, "expires")?
                        .parse()
                        .map_err(|_| "Invalid expiration")?,
                    ended: false,
                    conditions: serde_json::from_str(value(f, "bindings")?)
                        .map_err(|_| "Invalid native condition bindings")?,
                    encounter_sources: f
                        .get("encounter_source")
                        .map(|source| source.trim())
                        .filter(|source| !source.is_empty())
                        .map(|source| vec![source.to_owned()])
                        .unwrap_or_default(),
                },
                f.contains_key("negating_fear"),
            )
        }
        "knight_call_battle" => e.call_to_battle_spell(
            d,
            value(f, "target")?,
            value(f, "effect_id")?,
            number(f, "roll")?,
        ),
        "knight_loyalty_native" | "knight_loyalty_external" => e.bond_of_loyalty(
            d,
            value(f, "effect_id")?,
            value(f, "op")? == "knight_loyalty_native",
            number(f, "roll")?,
        ),
        "knight_loyalty_record" => {
            let save = match value(f, "save")? {
                "fortitude" => pcgen_core::magic::SaveKind::Fortitude,
                "reflex" => pcgen_core::magic::SaveKind::Reflex,
                "will" => pcgen_core::magic::SaveKind::Will,
                _ => return Err("Choose the original saving throw".into()),
            };
            e.record_loyalty_effect(
                d,
                value(f, "effect_id")?,
                pcgen_core::tactics::LoyaltyEffect {
                    source: value(f, "source")?.into(),
                    save,
                    dc: value(f, "dc")?.parse().map_err(|_| "Invalid save DC")?,
                    expires: value(f, "expires")?
                        .parse()
                        .map_err(|_| "Invalid expiration")?,
                    ended: false,
                },
                f.contains_key("ongoing_mind_affecting"),
            )
        }
        "knight_land_movement_clear" => e.clear_land_movement(d),
        "knight_land_movement" => {
            let optional = |key: &str| -> Result<Option<u32>, String> {
                f.get(key)
                    .filter(|value| !value.trim().is_empty())
                    .map(|value| value.parse().map_err(|_| "Invalid speed".to_string()))
                    .transpose()
            };
            e.record_land_movement(
                d,
                pcgen_core::movement::LandMovementContext {
                    load: serde_json::from_value(serde_json::Value::String(
                        value(f, "load")?.into(),
                    ))
                    .map_err(|_| "Invalid load category")?,
                    standard_reduced_speed: optional("reduced_speed")?,
                    other_speed_cap: optional("other_speed_cap")?,
                    effective_armor_override: f
                        .get("armor_override")
                        .filter(|value| !value.is_empty())
                        .map(|value| {
                            serde_json::from_value(serde_json::Value::String(value.clone()))
                                .map_err(|_| "Invalid armor category")
                        })
                        .transpose()?,
                    ignores_armor_slowing: f.contains_key("ignore_armor"),
                    ignores_load_slowing: f.contains_key("ignore_load"),
                },
            )
        }
        "knight_shield_block" => {
            e.designate_shield_block(d, value(f, "opponent")?, f.contains_key("own_action"))
        }
        "knight_foe_turn" => e.begin_knight_foe_turn(
            d,
            value(f, "opponent")?,
            value(f, "turn_id")?,
            f.contains_key("started_threatened"),
        ),
        "knight_ac" => {
            let opponent = value(f, "opponent")?;
            let ac = e.knight_ac_against(d, opponent, f.contains_key("touch"))?;
            query(true,vec![format!("Knight AC against {opponent}: {ac}. This query uses normal, not flat-footed, defenses.")])
        }
        "knight_terrain" => {
            let cost = e.knight_terrain_cost(
                d,
                value(f, "opponent")?,
                value(f, "turn_id")?,
                number(f, "base_feet")?,
                f.contains_key("threatened"),
                f.contains_key("difficult"),
            )?;
            query(true,vec![format!("Movement cost {} feet; difficult terrain {}; permits five-foot step {}; permits charge/run {}. This query does not move the actor.",
                cost.movement_feet,cost.difficult_terrain,cost.permits_five_foot_step,cost.permits_charge_or_run)])
        }
        "knight_foe_turn_end" => {
            e.end_knight_foe_turn(d, value(f, "opponent")?, value(f, "turn_id")?)
        }
        "knight_path_plan" => {
            let steps: Vec<pcgen_core::knight_tumble::KnightPathStep> =
                serde_json::from_str(value(f, "steps")?)
                    .map_err(|error| format!("Invalid original path plan: {error}"))?;
            e.plan_knight_mixed_path(
                d,
                value(f, "event")?,
                value(f, "opponent")?,
                value(f, "turn_id")?,
                &steps,
                parse_tumble_speed(f)?,
                parse_tumble_task(f)?,
                f.contains_key("start_threatened"),
                value(f, "source")?,
                f.contains_key("before_roll"),
            )
        }
        "knight_land_path" => {
            let steps: Vec<pcgen_core::knight_tumble::KnightPathStep> =
                serde_json::from_str(value(f, "steps")?)
                    .map_err(|error| format!("Invalid actual land route: {error}"))?;
            e.move_knight_foe_path(
                d,
                value(f, "opponent")?,
                value(f, "turn_id")?,
                value(f, "event")?,
                &steps,
                value(f, "source")?,
                f.contains_key("move_available"),
                f.contains_key("ordinary_land"),
                f.contains_key("opportunities_resolved"),
            )
        }
        "knight_vigilant" => {
            let roll: u32 = number(f, "roll")?;
            let bonus: i32 = value(f, "bonus")?
                .parse()
                .map_err(|_| "Invalid Tumble modifier")?;
            if !(1..=20).contains(&roll) || !(-1000..=1000).contains(&bonus) {
                return Err("Supply a d20 and a bounded Tumble modifier".into());
            }
            let speed = match value(f, "tumble_speed")? {
                "half" => pcgen_core::knight_tumble::KnightTumbleSpeed::Half,
                "full" => pcgen_core::knight_tumble::KnightTumbleSpeed::Full,
                _ => return Err("Choose the actual pre-roll Tumble speed".into()),
            };
            let task = match value(f, "tumble_task")? {
                "avoid_opportunity" => {
                    pcgen_core::knight_tumble::KnightTumbleTask::AvoidOpportunity
                }
                "through_knight_space" => {
                    pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace
                }
                _ => return Err("Choose the original pre-roll Tumble task".into()),
            };
            e.resolve_knight_tumble_for_task(
                d,
                value(f, "event")?,
                value(f, "opponent")?,
                value(f, "turn_id")?,
                number(f, "base_dc")?,
                roll,
                bonus,
                value(f, "ranks")?
                    .parse()
                    .map_err(|_| "Invalid actual Tumble ranks")?,
                value(f, "source")?,
                f.contains_key("actual_context"),
                speed,
                task,
            )
        }
        _ => Err("Unknown Knight defense operation".into()),
    }
}

fn parse_tumble_speed(
    f: &BTreeMap<String, String>,
) -> Result<pcgen_core::knight_tumble::KnightTumbleSpeed, String> {
    match value(f, "tumble_speed")? {
        "half" => Ok(pcgen_core::knight_tumble::KnightTumbleSpeed::Half),
        "full" => Ok(pcgen_core::knight_tumble::KnightTumbleSpeed::Full),
        _ => Err("Choose the original Tumble speed".into()),
    }
}
fn parse_tumble_task(
    f: &BTreeMap<String, String>,
) -> Result<pcgen_core::knight_tumble::KnightTumbleTask, String> {
    match value(f, "tumble_task")? {
        "avoid_opportunity" => Ok(pcgen_core::knight_tumble::KnightTumbleTask::AvoidOpportunity),
        "through_knight_space" => {
            Ok(pcgen_core::knight_tumble::KnightTumbleTask::ThroughKnightSpace)
        }
        _ => Err("Choose the original Tumble task".into()),
    }
}
