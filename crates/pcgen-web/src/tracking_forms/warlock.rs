//! Warlock invocations, Imbue Item, suppression, resilience, and resistance forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Warlock") > 0 {
        render_sustained_invocations(out, id, d);
        render_acquisition_and_imbue(out, id, d);
        render_suppression_and_defenses(out, id, d);
    }
}

fn render_sustained_invocations(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Warlock sustained invocations</summary>");
    render_blast_delivery(out, id, d);
    render_sustained_controls(out, id, d);
    out.push_str("</details>");
}

fn render_blast_delivery(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

fn render_sustained_controls(out: &mut String, id: &str, d: &CharacterDraft) {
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
    out.push_str("<button>Resolve Spiderwalk traversal and web immunity profile</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "warlock_fell_flight_profile",
    );
    out.push_str("<button>Resolve current Fell Flight speed and maneuverability</button></form>");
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
        d.class_play.combat.tactics.warlock_invocations_suppressed,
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
    for (name, effect) in &d.class_play.combat.tactics.warlock_skill_invocations {
        out.push_str(&format!(
            "<p>{}: original CL {}, expires at second {}.</p>",
            escape(name),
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
}

fn render_acquisition_and_imbue(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Warlock invocation acquisition</summary><p>Record choices in acquisition order. An optional replacement must be the same or a lower grade than the old invocation. Learning does not activate an effect.</p>");
    begin(out, id, d.class_play.revision, "warlock_invocation_learn");
    out.push_str("<label>New invocation<select name=\"learned_invocation\">");
    for (name, grade) in pcgen_core::warlock::invocation_catalog() {
        let name = escape(name);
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
            escape(&choice.learned)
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
                escape(&attempt.project),
                escape(&attempt.spell),
                attempt.total,
                attempt.dc,
                attempt.succeeded,
                attempt.character_level
            ));
        }
        out.push_str("</details>");
    }
}

fn render_suppression_and_defenses(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Warlock supernatural suppression</summary>");
    begin(out, id, d.class_play.revision, "warlock_suppression");
    checked(
        out,
        "Supernatural features suppressed",
        "suppressed",
        d.class_play.combat.tactics.warlock_supernatural_suppressed,
    );
    out.push_str("<button>Record Warlock suppression</button></form></details>");
    if d.level_in_class("Warlock") >= 8 {
        out.push_str("<details><summary>Fiendish Resilience</summary>");
        begin(out, id, d.class_play.revision, "warlock_resilience_start");
        out.push_str("<button>Activate daily resilience as a free action</button></form>");
        if let Some(effect) = &d.class_play.combat.tactics.warlock_resilience {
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
