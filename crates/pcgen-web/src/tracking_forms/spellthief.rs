//! Spellthief core spelltheft, Arcane Sight, Detect Magic, and Spellgrace forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render_core(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") > 0 {
        render_steal_effect_and_sla(out, id, d);
        render_steal_resistances(out, id, d);
        render_own_spells_and_steal_spell(out, id, d);
    }
    render_arcane_sight(out, id, d);
    render_detect_magic(out, id, d);
    render_spellgrace(out, id, d);
}

fn render_steal_effect_and_sla(out: &mut String, id: &str, d: &CharacterDraft) {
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
        checked(
            out,
            "Original caster could legally affect self, including body/type/immunity restrictions",
            "can_affect_self",
            false,
        );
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
        out.push_str(
            "<button>Declare next-attack spell-effect theft: forgo one distinct d6</button></form>",
        );
        begin(out, id, d.class_play.revision, "spelltheft_effect_clear");
        out.push_str("<button>Clear spell-effect theft declaration</button></form>");
        for (key, effect) in &d.class_play.combat.tactics.stolen_spell_effects {
            out.push_str(&format!("<p>Effect theft {}; source {}; original target {}; gained {}; returns by second {}.</p>",escape(key),escape(&effect.casting),escape(&effect.target),effect.gained,effect.returns_at));
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 5 {
        out.push_str("<details><summary>Steal Spell-Like Ability</summary><p>Spell-backed SLAs use separate original-owner resources. Maximum level is one-third Spellthief level. Transfer one currently usable charge; use it within one minute. The donor is blocked until that use is attempted or expires.</p>");
        crate::source_resource_forms::sla_registration(out, id, d);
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
        crate::source_resource_forms::sla_attempt(out, id, d);
        for (key, ability) in &d.class_play.combat.tactics.stolen_spell_like {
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
}

fn render_steal_resistances(out: &mut String, id: &str, d: &CharacterDraft) {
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
        for effect in &d.class_play.combat.tactics.stolen_spell_resistance {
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
        for effect in &d.class_play.combat.tactics.stolen_energy_resistance {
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
}

fn render_own_spells_and_steal_spell(out: &mut String, id: &str, d: &CharacterDraft) {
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
    crate::source_resource_forms::spells(out, id, d);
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
    out.push_str(
        "<label>Stored spell IDs to lose, one per line<textarea name=discard></textarea></label>",
    );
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
        if let Some(window) = &d.class_play.combat.tactics.immediate_absorption {
            out.push_str(&format!(
                "<p>Absorption reaction: {}, valid only at revision {} (current {}).</p>",
                escape(&window.spell_id),
                window.available_revision,
                d.class_play.revision
            ));
        }
    }
    input(
        out,
        "Optional own known Spellthief spell to cast using this energy (blank casts stolen spell)",
        "own_spell",
        "",
        "text",
    );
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
    for (id, spell) in &d.class_play.combat.tactics.stolen_spells {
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

fn render_arcane_sight(out: &mut String, id: &str, d: &CharacterDraft) {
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
        if let Some(effect) = &d.class_play.combat.tactics.spellthief_arcane_sight {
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
}

fn render_detect_magic(out: &mut String, id: &str, d: &CharacterDraft) {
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
        if let Some(session) = &d.class_play.combat.tactics.spellthief_detect_magic {
            if session.guide_source.is_some() {
                out.push_str("<p>Guide Magic maintains Detect Magic. Study reports use no shaman standard action or grapple/injury check; original maximum duration and staged information apply. Ownership handover is in the Spirit Shaman controls.</p>");
            }
            if session.rounds == 0
                && session.next_study.checked_sub(6) == Some(d.class_play.scene.encounter.seconds)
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
            out.push_str(&format!("<p>Source {}; caster level {}; completed study rounds {}; expires at second {}; next study at {}.</p>",escape(session.source_class.as_deref().unwrap_or("Spellthief")),session.caster_level,session.rounds,session.expires,session.next_study));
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
}

fn render_spellgrace(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") >= 2 {
        out.push_str("<details><summary>Spellthief Spellgrace</summary><p>Competence bonus against spells only: +1 at level 2, +2 at 11, +3 at 20. Native spell defenses include only the increase above existing competence save bonuses. Ordinary saves and spell-like sources receive no unconditional bonus.</p>");
        begin(out, id, d.class_play.revision, "spellthief_suppression");
        checked(
            out,
            "Spellthief supernatural abilities suppressed",
            "suppressed",
            d.class_play
                .combat
                .tactics
                .spellthief_supernatural_suppressed,
        );
        out.push_str("<button>Record supernatural suppression</button></form>");
        begin(out, id, d.class_play.revision, "spellthief_spellgrace");
        input(out, "Registered casting ID", "casting", "", "text");
        out.push_str(
            "<button>Show source-bound Spellgrace save increments</button></form></details>",
        );
    }
}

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
