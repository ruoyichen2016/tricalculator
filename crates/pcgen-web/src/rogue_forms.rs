//! Delayed Rogue defense actions.
use super::{
    forms::{begin, input},
    ui::escape,
};
use pcgen_engine::CharacterDraft;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    render_traps(out, id, d);
    out.push_str("<details><summary>Natural temporary ability-damage recovery</summary><p>Advance one actual day: one point per damaged ability, or two with complete bed rest. Resolve intervening hazards and source-specific recovery restrictions first. Existing native clock boundaries remain required.</p>");
    begin(out, id, d.class_play.revision, "ability_recovery_day");
    out.push_str("<label>Actual recovering actor IDs (one per line, up to six)<textarea name=recovery_target>self</textarea></label>");
    input(
        out,
        "Recovery eligibility and actual interval source",
        "recovery_source",
        "",
        "text",
    );
    super::forms::checked(
        out,
        "Complete bed rest throughout this day",
        "recovery_bed_rest",
        false,
    );
    super::forms::checked(
        out,
        "Ordinary recovery permitted and intervening effects resolved",
        "recovery_allowed",
        false,
    );
    super::forms::checked(
        out,
        "Self provides full-day long-term care to these separate patients",
        "recovery_care",
        false,
    );
    super::forms::checked(
        out,
        "Suitable supplies/access and eight hours of healer light activity confirmed",
        "recovery_care_conditions",
        false,
    );
    out.push_str("<label>Actual Heal d20 by patient ID (JSON; required only for care)<textarea name=recovery_care_rolls>{}</textarea></label><p>Successful DC 15 care doubles complete-bed-rest recovery. Each patient has its own check; failed care retains ordinary recovery. The healer cannot be a patient. This path advances one day for the whole group.</p>");
    out.push_str("<button>Complete one recovery day</button></form>");
    for day in &d.class_play.scene.ability_recovery_days {
        out.push_str(&format!(
            "<p>{}: seconds {}–{}, complete bed rest {}, restored {:?}, care {:?}.</p>",
            escape(&day.target),
            day.started,
            day.completed,
            day.complete_bed_rest,
            day.restored,
            day.care
        ));
    }
    out.push_str("</details>");
    if !d.class_play.martial_stealth.traps.is_empty()
        || !d.class_play.martial_stealth.trap_weapon_attacks.is_empty()
    {
        out.push_str("<details><summary>Mechanical trap weapon attack</summary><p>Record the actual enabled mechanical trap and its registered scene-object launcher. Supply current AC after all other situational effects, excluding Trap Sense. This resolves the attack; use its event ID for native incoming-weapon damage if it hits.</p>");
        for (event, attack) in &d.class_play.martial_stealth.trap_weapon_attacks {
            out.push_str(&format!(
                "<p>{}: trap {}, attack {} vs AC {} (Trap Sense dodge +{}), hit {}; second {}.</p>",
                escape(event),
                escape(&attack.request.trap),
                attack.attack_total,
                attack.armor_class,
                attack.trap_sense_dodge,
                attack.hit,
                attack.seconds
            ));
        }
        begin(out, id, d.class_play.revision, "trap_weapon_attack");
        for (label, key, default, kind) in [
            (
                "Unique actual attack event",
                "trap_attack_event",
                "",
                "text",
            ),
            ("Registered trap ID", "trap", "", "text"),
            (
                "Registered object launcher ID",
                "trap_source_actor",
                "",
                "text",
            ),
            (
                "Actual attack and AC source",
                "trap_attack_source",
                "",
                "text",
            ),
            ("Attack d20", "trap_attack_die", "", "number"),
            (
                "Trap attack modifier",
                "trap_attack_modifier",
                "0",
                "number",
            ),
            (
                "Current baseline AC excluding Trap Sense",
                "trap_baseline_ac",
                "10",
                "number",
            ),
        ] {
            input(out, label, key, default, kind);
        }
        super::forms::checked(
            out,
            "Denied Dexterity against this attack",
            "denied_dexterity",
            false,
        );
        super::forms::checked(out, "Ranged weapon delivery", "trap_attack_ranged", true);
        out.push_str("<label>Actual weapon traits (JSON)<textarea name=trap_weapon_traits>[\"piercing\"]</textarea></label><button>Resolve trap attack</button></form></details>");
    }
    if d.level_in_class("Barbarian") >= 2
        || d.level_in_class("Rogue") >= 4
        || d.level_in_class("Scout") >= 2
    {
        out.push_str("<details><summary>PHB/CAd Improved Uncanny Dodge</summary><p>Determine the flanking restriction from Barbarian, Rogue and Scout grants. Other causes of denied Dexterity can still permit sneak attack.</p>");
        begin(out, id, d.class_play.revision, "core_uncanny_flanking");
        input(
            out,
            "Attacker's actual Rogue class levels",
            "rogue_levels",
            "",
            "number",
        );
        out.push_str("<button>Determine PHB/CAd flanking restriction</button></form></details>");
    }
    if d.level_in_class("Barbarian") >= 3 || d.level_in_class("Rogue") >= 3 {
        out.push_str("<details><summary>Trap Sense defense</summary><p>Core I Barbarian and Rogue bonuses stack separately. This resolves a defense result; apply the trap's consequences separately.</p>");
        begin(out, id, d.class_play.revision, "trap_sense_defense");
        input(out, "Registered trap ID", "trap", "", "text");
        super::forms::checked(
            out,
            "Denied Dexterity to AC against this trap attack",
            "denied_dexterity",
            false,
        );
        input(
            out,
            "Reflex d20 (optional; leave both fields blank for AC bonus only)",
            "roll",
            "",
            "number",
        );
        input(out, "Trap Reflex DC (optional)", "dc", "", "number");
        out.push_str("<button>Resolve Trap Sense defense</button></form></details>");
    }
    out.push_str("<details><summary>Skill Mastery choices</summary><p>Record each acquired selection once, at acquisition. Enter one skill per line; the required count uses current Intelligence when recorded. Existing selections cannot be overwritten and later Intelligence changes do not change their skills.</p>");
    for (slot, selection) in &d.skill_mastery {
        out.push_str(&format!(
            "<p>Selection {slot}: {}</p>",
            escape(&selection.skills.join(", "))
        ));
    }
    begin(out, id, d.class_play.revision, "skill_mastery_select");
    input(out, "Acquired selection number", "selection", "1", "number");
    if d.build_history.is_some() {
        input(
            out,
            "Original character level of the Rogue special-ability acquisition",
            "mastery_level",
            "10",
            "number",
        );
        out.push_str("<p>Historical capacity uses the recorded original level and ability choices. Current equipment and future Intelligence do not establish original capacity.</p>");
    }
    out.push_str("<label>Skills<textarea name=skills></textarea></label><button>Record mastery selection</button></form></details>");
    out.push_str("<details><summary>Skill check total</summary><p>This calculates the skill total. Task-specific prerequisites and results still apply.</p>");
    begin(out, id, d.class_play.revision, "skill_total");
    input(out, "Skill", "skill", "", "text");
    input(out, "D20 (leave blank to take 10)", "die", "", "number");
    super::forms::checked(out, "Threatened or distracted", "distracted", false);
    out.push_str("<button>Calculate total</button></form></details>");

    out.push_str("<details><summary>Defensive Roll</summary><p>Use before applying an incoming weapon hit or ordinary blow that would reduce HP to zero or less. Enter damage after other mitigation. This action applies damage once.</p>");
    begin(out, id, d.class_play.revision, "defensive_roll");
    input(out, "Incoming damage", "damage", "", "number");
    input(out, "Reflex d20", "reflex", "", "number");
    input(
        out,
        "Massive damage Fortitude d20, if needed",
        "massive",
        "",
        "number",
    );
    super::forms::checked(out, "Aware of the blow", "aware", false);
    super::forms::checked(out, "Denied Dexterity bonus", "denied_dexterity", false);
    out.push_str("<select name=damage_source><option value=weapon_or_blow>Weapon or ordinary blow</option><option value=spell>Spell</option><option value=special_ability>Special ability</option></select><button>Roll with the blow</button></form></details>");

    for (key, r) in d
        .class_play
        .martial_stealth
        .slippery_mind
        .iter()
        .filter(|(_, r)| !r.resolved)
    {
        out.push_str(&format!("<details><summary>Slippery Mind: {}</summary><p>Retry due at encounter second {}; original DC {}.</p>",escape(&r.casting),r.due_seconds,r.dc));
        out.push_str("<p>Resolve at the one-round boundary or explicitly forgo this optional chance; it cannot be saved for a later turn.</p>");
        begin(out, id, d.class_play.revision, "slippery_mind_forgo");
        out.push_str(&format!("<input type=hidden name=retry value=\"{}\"><button>Forgo this Slippery Mind retry</button></form>",escape(key)));
        if d.level_in_class("Swashbuckler") >= 11 {
            begin(
                out,
                id,
                d.class_play.revision,
                "swashbuckler_lucky_slippery",
            );
            out.push_str(&format!(
                "<input type=hidden name=retry value=\"{}\">",
                escape(key)
            ));
            input(
                out,
                "Optional Lucky replacement d20 for a failed retry (shared daily use)",
                "lucky_reroll",
                "",
                "number",
            );
            out.push_str("<button>Queue conditional Lucky for this due retry</button></form>");
        }
        begin(out, id, d.class_play.revision, "slippery_mind");
        out.push_str(&format!(
            "<input type=hidden name=retry value=\"{}\">",
            escape(key)
        ));
        input(out, "Saving throw d20", "roll", "", "number");
        out.push_str("<button>Use the one retry</button></form></details>");
    }
}

fn render_traps(out: &mut String, id: &str, d: &CharacterDraft) {
    use super::forms::checked;
    out.push_str("<details><summary>Traps (GM controls)</summary><p>Secret checks expose their result here. Resolve work time and triggered effects separately.</p>");
    begin(out, id, d.class_play.revision, "register_trap");
    input(out, "Trap ID", "trap", "", "text");
    input(out, "Search DC", "search_dc", "20", "number");
    input(out, "Disable DC", "disable_dc", "20", "number");
    checked(out, "Magical", "magical", false);
    checked(out, "Can be disarmed", "disarmable", true);
    out.push_str("<button>Register trap</button></form>");
    for (key, t) in &d.class_play.martial_stealth.traps {
        begin(out, id, d.class_play.revision, "trap_skill");
        out.push_str(&format!("<p>{}: discovered {}; disabled {}; bypass {}; triggered {}</p><input type=hidden name=trap value=\"{}\">",escape(key),t.discovered,t.disabled,t.party_can_bypass,t.triggered,escape(key)));
        out.push_str("<select name=trap_action><option>search</option><option>disable</option><option>bypass</option></select>");
        input(
            out,
            "Secret d20 (blank declares taking 10)",
            "roll",
            "",
            "number",
        );
        checked(
            out,
            "Threatened or distracted (taking 10 requires matching Skill Mastery)",
            "distracted",
            true,
        );
        checked(
            out,
            "Resolve tools and advance uninterrupted work time",
            "resolve_work",
            true,
        );
        checked(
            out,
            "No intervening hazard, combat event or interruption during this work",
            "uninterrupted",
            false,
        );
        out.push_str("<label>Actual available tools<select name=tools><option value=improvised>Improvised (-2)</option><option value=ordinary>Ordinary thieves' tools</option><option value=masterwork>Masterwork thieves' tools (+2)</option></select></label><label>Device complexity<select name=complexity><option value=difficult>Difficult (2d4 rounds)</option><option value=wicked>Wicked (2d4 rounds)</option><option value=tricky>Tricky (1d4 rounds)</option><option value=simple>Simple (1 round)</option></select></label>");
        input(
            out,
            "Tool modifier already included in skill total (-2 to +2)",
            "included_tools",
            "0",
            "number",
        );
        input(
            out,
            "Individual work-duration d4 results (blank for Search/simple device)",
            "time_dice",
            "",
            "text",
        );
        checked(
            out,
            "Leave no trace of tampering (+5 Disable Device DC)",
            "no_trace",
            false,
        );
        out.push_str("<button>Resolve trap check</button></form>");
    }
    out.push_str("</details>");
}

pub(super) fn defensive(
    e: &pcgen_engine::Engine,
    d: &CharacterDraft,
    f: &std::collections::BTreeMap<String, String>,
) -> Result<pcgen_engine::class_play::PlayResult, String> {
    use super::forms::{number, value};
    let source =
        serde_json::from_value(serde_json::Value::String(value(f, "damage_source")?.into()))
            .map_err(|_| "Invalid damage source")?;
    e.defensive_roll(
        d,
        &pcgen_core::rogue::DefensiveRollRequest {
            damage: value(f, "damage")?.parse().map_err(|_| "Invalid damage")?,
            source,
            aware: f.contains_key("aware"),
            denied_dexterity: f.contains_key("denied_dexterity"),
            reflex_roll: number(f, "reflex")?,
            massive_damage_roll: f
                .get("massive")
                .filter(|s| !s.is_empty())
                .map(|s| s.parse().map_err(|_| "Invalid massive damage roll"))
                .transpose()?,
        },
    )
}

pub(super) fn mastery(
    e: &pcgen_engine::Engine,
    d: &CharacterDraft,
    f: &std::collections::BTreeMap<String, String>,
) -> Result<CharacterDraft, String> {
    let skills = super::forms::value(f, "skills")?
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let selection = super::forms::number(f, "selection")?;
    let mut updated = if d.build_history.is_some() {
        e.select_historical_rogue_skill_mastery(
            d,
            super::forms::number(f, "mastery_level")?,
            selection,
            &skills,
        )?
    } else {
        e.select_rogue_skill_mastery(d, selection, &skills)?
    };
    updated.class_play.revision = updated
        .class_play
        .revision
        .checked_add(1)
        .ok_or("Revision overflow")?;
    Ok(updated)
}
pub(super) fn skill_total(
    e: &pcgen_engine::Engine,
    d: &CharacterDraft,
    f: &std::collections::BTreeMap<String, String>,
) -> Result<pcgen_engine::class_play::PlayResult, String> {
    let die = f
        .get("die")
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().map_err(|_| "Invalid d20"))
        .transpose()?;
    let total = e.skill_check_total(
        d,
        super::forms::value(f, "skill")?,
        die,
        f.contains_key("distracted"),
    )?;
    let mut state = d.class_play.clone();
    state.revision = state.revision.checked_add(1).ok_or("Revision overflow")?;
    Ok(pcgen_engine::class_play::PlayResult {
        state,
        success: true,
        facts: vec![format!(
            "Skill total: {total}. Resolve the specific task using its normal requirements."
        )],
    })
}
