//! General encounter combat, maneuver, status, and turn-action forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render_initiative(out: &mut String, id: &str, d: &CharacterDraft) {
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
    for (event, check) in &d.class_play.scene.native_initiative_checks {
        out.push_str(&format!(
            "<p>{}: d20 {} {:+} = {}; second {}; {}</p>",
            escape(event),
            check.die,
            check.modifier,
            check.total,
            check.seconds,
            escape(&check.source)
        ));
    }
    out.push_str("</details>");
}

pub(super) fn render_grapple_and_feint(out: &mut String, id: &str, d: &CharacterDraft) {
    render_grapple_escape(out, id, d);
    render_feint_ac(out, id, d);
}

fn render_grapple_escape(out: &mut String, id: &str, d: &CharacterDraft) {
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
    for (event, result) in &d.class_play.combat.grapple_escapes {
        if result.request.spend_freedom_focus {
            out.push_str(&format!(
                "<p>Freedom mantle focus spent: +{} to this check.</p>",
                result.freedom_mantle
            ));
        }
        if let Some(source) = &result.freedom_source {
            out.push_str(&format!(
                "<p>Freedom source: {}, baseline ML {}. {}</p>",
                escape(&source.class_id),
                source.manifester_level,
                escape(&source.acquisition_source)
            ));
        }
        out.push_str(&format!("<p>{}: Escape Artist {} (modifier {}), escaped {}, released {} condition records at second {}. {}</p>",escape(event),result.total,result.modifier,result.passed,result.released.len(),result.seconds,escape(&result.request.source)));
        for (actor, total) in &result.opposed {
            out.push_str(&format!(
                "<p>Holding opponent {}: final Escape Artist {} vs grapple total {}.</p>",
                escape(actor),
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
                    escape(&entry.actor),
                    entry.rerolls
                ));
            }
        }
    }
    out.push_str("</details>");
}

fn render_feint_ac(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

pub(super) fn render_incorporeal_melee(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Melee against an incorporeal target</summary><p>Queue a separate percentile for an ordinary magical melee weapon. Incorporeal damage-ignore is separate from concealment and Blind-Fight. Ghost Strike, active Ghost Warrior ghost touch and Weaken Spirits remove the relevant defense without requiring an unnecessary roll.</p>");
    begin(out, id, d.class_play.revision, "incorporeal_melee_queue");
    input(out, "Registered incorporeal target", "target", "", "text");
    input(out, "Damage-ignore percentile (1–100)", "die", "", "number");
    out.push_str("<button>Queue for next melee attack</button></form>");
    begin(out, id, d.class_play.revision, "incorporeal_melee_clear");
    out.push_str("<button>Clear pending percentile</button></form></details>");
}

pub(super) fn render_flanking(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

pub(super) fn render_melee_modes(out: &mut String, id: &str, d: &CharacterDraft) {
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
    for (weapon, choice) in &d.class_play.combat.tactics.next_weapon_finesse {
        out.push_str(&format!(
            "<p>Pending Weapon Finesse: {}, shield penalty -{}. {}</p>",
            escape(weapon),
            choice.shield_check_penalty,
            escape(&choice.source)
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
    for (weapon, sequence) in &d.class_play.combat.tactics.weapon_finesse_sequences {
        let modes = sequence
            .iter()
            .map(|choice| if choice.is_some() { "DEX" } else { "STR" })
            .collect::<Vec<_>>()
            .join(", ");
        out.push_str(&format!("<p>Pending ordered choices for {}: {}. Supported routine endings and the tracked own-turn end clear unused sequence entries. The single-attack form with its finesse box unchecked also clears them.</p>",escape(weapon),modes));
    }
    begin(out, id, d.class_play.revision, "melee_damage_mode");
    out.push_str("<label>Selected melee weapon damage mode<select name=damage_mode><option value=lethal>Lethal</option><option value=nonlethal>Nonlethal</option></select></label><p>Changing the weapon's normal damage type gives -4 on the attack; Monk unarmed attacks choose either without that penalty. Lethal weapons converted to nonlethal do not gain nonlethal Sneak Attack.</p><button>Select mode for equipped melee weapon</button></form></details>");
}

pub(super) fn render_confusion_and_brimstone(out: &mut String, id: &str, d: &CharacterDraft) {
    render_confusion(out, id, d);
    render_brimstone_and_blind_melee(out, id, d);
}

fn render_confusion(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

fn render_brimstone_and_blind_melee(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

pub(super) fn render_reactive_actions(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Actual turns and recorded actions</summary><p>Initialize before reactions occur. Off-turn immediate use prevents swift/immediate actions until after the next own turn. Immediate actions cannot be used while flat-footed. Record actual turn boundaries; advancing seconds does not repay this debt. Supported class casting, willing theft and stolen spell/SLA activation record standard/full-round expenditure and constrain subsequent supported actions. The encounter-wide action budget remains incomplete.</p>");
    if let Some(ledger) = &d.class_play.combat.tactics.reactive_actions {
        out.push_str(&format!(
            "<p>Own turn {}; open {}; swift spent {}; blocked through own turn {:?}.</p>",
            ledger.turn, ledger.own_turn_open, ledger.swift_used, ledger.blocked_through_turn
        ));
        out.push_str(&format!("<p>Native Dimension Door/Abundant Step post-use action lock: {}. Stored own-turn identity {:?}; beginning the next actual own turn releases a tracked lock, advancing seconds alone does not.</p>",d.class_play.martial_stealth.dimension_door_action_turn==Some(ledger.turn),d.class_play.martial_stealth.dimension_door_action_turn));
        let moves = d
            .class_play
            .combat
            .tactics
            .own_move_actions
            .filter(|(turn, _)| *turn == ledger.turn)
            .map_or(0, |(_, count)| count);
        out.push_str(&format!("<p>Standard action recorded this turn: {}. Recorded move-action portions: {}. Charge recorded this turn: {}. SR-lowering standard action recorded this turn: {}.</p>",d.class_play.combat.tactics.own_standard_action_turn==Some(ledger.turn),moves,d.class_play.combat.tactics.native_charge_turn==Some(ledger.turn),d.class_play.combat.tactics.lowered_spell_resistance_turn==Some(ledger.turn)));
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
}
