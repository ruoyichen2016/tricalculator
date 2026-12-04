//! Monk, Knight, Swashbuckler, Rogue, Ninja, and Scout encounter forms.
use super::ops::parse_impairments;
use crate::forms::{begin, checked, input, number};
use crate::ui::escape;
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;

pub(super) fn render_monk(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Monk") >= 11
        || !d
            .class_play
            .martial_stealth
            .monk_diamond_body_suppressions
            .is_empty()
    {
        out.push_str("<details><summary>Diamond Body poison-immunity suppression</summary><p>Record actual sources affecting this supernatural immunity. Independent poison immunity remains separate; prior resolved poison stages are not recreated.</p>");
        for source in &d.class_play.martial_stealth.monk_diamond_body_suppressions {
            out.push_str(&format!("<p>{}</p>", escape(source)));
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
    if d.level_in_class("Monk") >= 4
        || !d
            .class_play
            .martial_stealth
            .monk_ki_strike_suppressions
            .is_empty()
    {
        out.push_str("<details><summary>Ki Strike suppression</summary><p>Record the actual source affecting this supernatural ability. Removing one preserves other sources. Ki Strike's magic/lawful traits are DR bypass, not a weapon enhancement or an independent incorporeal-contact grant.</p>");
        for source in &d.class_play.martial_stealth.monk_ki_strike_suppressions {
            out.push_str(&format!("<p>{}</p>", escape(source)));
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
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| actor.creature_type.eq_ignore_ascii_case("humanoid"))
    {
        out.push_str("<details><summary>Magical-type capstone precedence</summary><p>Perfect Self and Spirit Who Walks conflict for this original humanoid. Record an actual table ruling before a type-restricted effect; no automatic official priority is assumed.</p>");
        for ruling in &d.class_play.scene.magical_type_precedence {
            out.push_str(&format!(
                "<p>Second {}, {:?}, original type {}; source {}.</p>",
                ruling.seconds,
                ruling.priority,
                escape(&ruling.original_type),
                escape(&ruling.source)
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
}

pub(super) fn render_knight_defeats(out: &mut String, d: &CharacterDraft) {
    if !d.class_play.combat.knight_defeats.is_empty() {
        out.push_str("<details><summary>Knight: recorded HP defeat consequences</summary>");
        for (event, defeat) in &d.class_play.combat.knight_defeats {
            out.push_str(&format!("<p>{}: source {}, HP {} to {}, second {}; challenge uses lost {}, daily Mettle reward {}. {}</p>",escape(event),escape(&defeat.attacker),defeat.before,defeat.after,defeat.seconds,defeat.lost_uses,defeat.gained_use,escape(&defeat.source)));
        }
        for (event, defeat) in &d.class_play.combat.knight_defeats {
            out.push_str(&format!(
                "<p>{}: original attack target {}.</p>",
                escape(event),
                escape(
                    defeat
                        .original_target
                        .as_deref()
                        .unwrap_or("Legacy record: original target was not captured")
                )
            ));
        }
        out.push_str("</details>");
    }
}

pub(super) fn render_swashbuckler(out: &mut String, id: &str, d: &CharacterDraft) {
    render_swashbuckler_dodge(out, id, d);
    render_swashbuckler_lucky(out, id, d);
}

fn render_swashbuckler_dodge(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Swashbuckler") >= 5 {
        out.push_str("<details><summary>Swashbuckler Dodge opponent</summary><p>This class designation is separate from the Dodge feat and applies only against the selected opponent's melee attacks.</p>");
        if let Some(target) = &d.class_play.combat.tactics.swashbuckler_dodge_target {
            out.push_str("<p>Selected opponent: ");
            out.push_str(&escape(target));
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
        for (event, result) in &d.class_play.combat.tactics.swashbuckler_defenses {
            out.push_str(&format!(
                "<p>{}: {} attacked at {}; d20 {} + {} vs AC {}, class dodge {}, hit {}. {}</p>",
                escape(event),
                escape(&result.attacker),
                result.seconds,
                result.die,
                result.attack_bonus,
                result.resolved_ac,
                result.actual_class_bonus,
                result.hit,
                escape(&result.source)
            ));
        }
        out.push_str("</details>");
    }
}

fn render_swashbuckler_lucky(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

pub(super) fn render_rogue(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

pub(super) fn render_ninja(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Ninja") > 0 {
        render_ninja_poison_and_sudden_strike(out, id, d);
        render_ninja_ghost_abilities(out, id, d);
        render_ninja_ki_and_leap(out, id, d);
    }
}

fn render_ninja_poison_and_sudden_strike(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

fn render_ninja_ghost_abilities(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

fn render_ninja_ki_and_leap(out: &mut String, id: &str, d: &CharacterDraft) {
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
        if let Some(effect) = &d.class_play.combat.tactics.ninja_ghost_effect {
            out.push_str(&format!("<p>Ghost effect {:?}; expires at encounter second {}. Resolve any ethereal return before further actions. Ghost Walk can be dismissed early with a standard action.</p>",effect.mode,effect.expires));
            begin(out, id, d.class_play.revision, "ninja_ghost_end");
            let actor = d.class_play.scene.actors.get("self");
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
            checked(
                out,
                "If shunted, original space is obstructed and destination is nearest open space",
                "nearest",
                false,
            );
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
        if let Some(effect) = &d.class_play.combat.tactics.ninja_ghost_strike {
            out.push_str(&format!("<p>Pending Ghost Strike ends with own turn {}; current own turn {}; turn open: {}.</p>",effect.last_turn,d.class_play.combat.tactics.ninja_turn,d.class_play.combat.tactics.ninja_turn_open));
        }
    }
    out.push_str(&format!("<p>Daily ki uses spent: {}. Capacity is half Ninja level (minimum 1) plus the current positive Wisdom modifier. Unspent ki grants the native Will bonus.</p>",d.class_play.scene.resources.daily.get("ninja_ki").copied().unwrap_or(0)));
    begin(out, id, d.class_play.revision, "ninja_ki_suppression");
    checked(
        out,
        "Ninja supernatural powers currently suppressed",
        "suppressed",
        d.class_play.combat.tactics.ninja_ki_suppressed,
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

pub(super) fn render_scout(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    render_scout_core(out, id, d, engine);
    render_scout_flawless_stride(out, id, d);
}

fn render_scout_core(out: &mut String, id: &str, d: &CharacterDraft, engine: &Engine) {
    if d.level_in_class("Scout") > 0
        || d.class_play
            .martial_stealth
            .scout_battle_save_baseline
            .is_some()
    {
        out.push_str("<details><summary>Scout Battle Fortitude save baseline</summary><p>Bind the entered self Fortitude total to its included Battle Fortitude and highest other competence bonus. Current armor/load changes adjust only the overlapping contribution. Rebind when the entered total or other competence sources change. Unbound saves retain their entered values.</p>");
        if let Some(baseline) = &d.class_play.martial_stealth.scout_battle_save_baseline {
            out.push_str(&format!("<p>Entered Fortitude {:+}; included Battle Fortitude {}; other competence {}; bound at second {}. Source: {}</p>",baseline.entered_fortitude,baseline.included_battle_fortitude,baseline.other_competence,baseline.seconds,escape(&baseline.source)));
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
                        format!(" ({})", escape(name))
                    }
                    Some(pcgen_core::tactics::ClassFeatChoice::Crossbow { kind }) => {
                        format!(" ({kind:?} crossbow)")
                    }
                    Some(pcgen_core::tactics::ClassFeatChoice::School { name }) => {
                        format!(" ({})", escape(name))
                    }
                    None => String::new(),
                };
                out.push_str(&format!(
                    "<p>Scout {slot}: {}{target}, recorded at character level {}.</p>",
                    escape(&choice.feat_name),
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
}

fn render_scout_flawless_stride(out: &mut String, id: &str, d: &CharacterDraft) {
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
}

pub(super) fn execute_scout_flawless_stride(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let impairments = parse_impairments(f);
    e.scout_flawless_stride(
        d,
        number(f, "cost")?,
        f.contains_key("slowing"),
        f.contains_key("climb_swim"),
        f.contains_key("magical"),
        number(f, "damage")?,
        &impairments,
    )
}
