//! Core class resources, cast-and-record, native illumination, Sacred Exorcist,
//! Incantatrix metamagic, Eldritch Tapestry, and scroll/reading forms.

use super::super::forms::{begin, check, checked, input, number, value};
use super::super::ui::escape;
use super::serde_form::{
    checkbox, deserialize_form, from_str, opt_from_str, parse_enum, parse_targets, roll, select,
    targets,
};
use pcgen_core::magic::{
    CastRequest, ClassActionRequest, FeatureResolution, MetamagicRequest, SpellRule,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use serde::de::{self, IntoDeserializer};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt::Write;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum CastingTapestryOp {
    DismissNativeIllumination,
    CastRecord,
    Refresh,
    AdvanceClass,
    Ability,
    MetamagicUse,
    StoreWeaving,
    ReleaseWeaving,
    CastDeafnessRoll,
    CastArcaneFailureRoll,
    GrappledCastingCheck,
    OrdinaryReading,
    ScrollCreatorDecipher,
    ScrollSpellcraftDecipher,
    MagicDomainScrollRegister,
}

/// Strongly-typed sub-dispatch for `op = "ability"`, tagged by the `"ability"` form field.
#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "ability", rename_all = "snake_case")]
pub(super) enum ClassAbilityForm {
    Wings {
        #[serde(deserialize_with = "from_str")]
        seconds: u32,
        #[serde(default, deserialize_with = "checkbox")]
        restricted: bool,
        #[serde(default, deserialize_with = "checkbox")]
        grappling: bool,
    },
    SacredSpell {
        spell: String,
    },
    Exorcism {
        #[serde(deserialize_with = "from_str")]
        roll: u32,
        #[serde(deserialize_with = "from_str")]
        hd: u32,
        #[serde(deserialize_with = "from_str")]
        cha: i32,
        #[serde(default)]
        victim: String,
        #[serde(default)]
        possessor: String,
    },
    Defense {
        target_kind: String,
        #[serde(default, deserialize_with = "checkbox")]
        desecrated: bool,
    },
    Tapestry {
        track: String,
        #[serde(deserialize_with = "opt_from_str")]
        roll: Option<u32>,
        #[serde(default, deserialize_with = "checkbox")]
        threatened: bool,
        #[serde(default, deserialize_with = "checkbox")]
        distracted: bool,
    },
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct RefreshForm {
    pub(super) period: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct AdvanceClassForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) seconds: u32,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct DismissIlluminationForm {
    pub(super) casting: String,
    pub(super) source: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct GrappledCastingForm {
    #[serde(deserialize_with = "from_str")]
    pub(super) die: u32,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) components_in_hand: bool,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) spend_repose_focus: bool,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
pub(super) struct MagicDomainScrollRegisterForm {
    pub(super) scroll_id: String,
    pub(super) inscription: String,
    pub(super) scroll_spell: String,
    #[serde(deserialize_with = "from_str")]
    pub(super) scroll_cl: u32,
    pub(super) source: String,
    #[serde(default, deserialize_with = "checkbox")]
    pub(super) actual_scroll: bool,
}

pub(super) fn render_core_casting(
    out: &mut String,
    id: &str,
    d: &CharacterDraft,
    engine: &Engine,
    show_all: bool,
) {
    let rev = d.class_play.revision;
    out.push_str("<section id=\"resources\"><h2>Class resources</h2><p>Saved expenditure. Daily refresh does not restore weekly abilities or end ongoing effects.</p>");
    let proficiencies = engine.class_proficiencies(d);
    if !proficiencies.is_empty() {
        out.push_str("<details><summary>Class-granted proficiencies</summary><ul>");
        for g in proficiencies {
            let _ = write!(
                out,
                "<li>Weapon groups: {} · Armor: {:?} · Shields: {:?}</li>",
                escape(&g.weapon_groups.join(", ")),
                g.armor,
                g.shields
            );
        }
        out.push_str("</ul></details>");
    }
    match engine.class_resources(d) {
        Ok(resources) => {
            out.push_str("<div class=\"table-scroll\"><table><thead><tr><th>Ability</th><th>Period</th><th>Allowance</th><th>Spent</th><th>Remaining</th></tr></thead><tbody>");
            if resources.is_empty() {
                out.push_str("<tr><td colspan=\"5\" class=\"muted\">No limited-use class abilities at this level.</td></tr>");
            }
            for r in &resources {
                let _ = write!(
                    out,
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    escape(&r.key),
                    escape(&r.period),
                    r.allowance,
                    r.spent,
                    r.remaining
                );
            }
            out.push_str("</tbody></table></div>");
            for r in resources
                .iter()
                .filter(|r| r.key == "Dispel Evil" || r.key == "Holy Aura")
            {
                begin(out, id, rev, "ability");
                let _ = write!(
                    out,
                    "<input type=\"hidden\" name=\"ability\" value=\"sacred_spell\"><input type=\"hidden\" name=\"spell\" value=\"{}\"><button>Use {}</button></form>",
                    escape(&r.key),
                    escape(&r.key)
                );
            }
            if resources.iter().any(|r| r.key == "Grow Wings") {
                begin(out, id, rev, "ability");
                out.push_str("<input type=\"hidden\" name=\"ability\" value=\"wings\"><h3>Grow Wings</h3><p>Record a completed flight interval; growing and dismissing each take a standard action.</p>");
                input(out, "Flight duration (seconds)", "seconds", "60", "number");
                check(out, "Wearing armor or restrictive clothing", "restricted");
                check(out, "Grappling when growing wings", "grappling");
                out.push_str("<button>Record flight time</button></form>");
            }
        }
        Err(e) => {
            let _ = write!(out, "<p class=\"error\">{}</p>", escape(&e));
        }
    }
    match engine.class_feature_values(d) {
        Ok(features) => {
            for f in features {
                let _ = write!(
                    out,
                    "<details><summary>{} · {}</summary><dl>",
                    escape(&f.class_id),
                    escape(&f.name)
                );
                if let Some(classification) = &f.classification {
                    let _ = write!(
                        out,
                        "<dt>Ability classification</dt><dd>{}</dd><dt>Classification source</dt><dd>{}</dd>",
                        classification.kind.label(),
                        escape(&classification.source)
                    );
                } else {
                    out.push_str("<dt>Ability classification</dt><dd>Not yet transcribed</dd>");
                }
                for (key, n) in f.values {
                    let _ = write!(
                        out,
                        "<dt>{}</dt><dd>{n}</dd>",
                        escape(&key.replace('_', " "))
                    );
                }
                out.push_str("</dl>");
                out.push_str("</details>");
            }
        }
        Err(e) => {
            let _ = write!(out, "<p class=\"error\">{}</p>", escape(&e));
        }
    }
    begin(out, id, rev, "refresh");
    select(
        out,
        "Refresh period",
        "period",
        &[
            ("day", "New daily ability period"),
            ("week", "New weekly ability period"),
            (
                "spells",
                "Spells recovered after required rest / preparation",
            ),
        ],
    );
    out.push_str("<button>Refresh resources</button></form>");
    begin(out, id, rev, "advance_class");
    input(
        out,
        "Seconds elapsed for tapestry and exorcism protection",
        "seconds",
        "60",
        "number",
    );
    out.push_str("<button>Advance durations</button></form></section>");
    let castable_tracks: Vec<String> = d
        .advancement
        .iter()
        .flat_map(|f| f.lanes.iter().map(|l| l.class_id.clone()))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|track| engine.spell_catalog(d, track).is_ok())
        .collect();
    let has_cast_history = !d.class_play.scene.native_illumination.is_empty()
        || !d.class_play.scene.resources.slots_spent.is_empty()
        || !d.class_play.scene.resources.sudden_spent.is_empty()
        || d.class_play.scene.resources.instant_spent > 0;
    if !castable_tracks.is_empty() || has_cast_history || !show_all {
        out.push_str("<section id=\"cast\"><h2>Cast & record</h2><p>Spell slots, Sudden feats and Instant Metamagic are spent from saved resources. Workbench previews do not spend resources.</p>");
        if castable_tracks.is_empty() {
            out.push_str(
                "<p class=\"muted\">No spellcasting tracks are active on this character.</p>",
            );
        }
        for track in castable_tracks {
            let Ok(catalog) = engine.spell_catalog(d, &track) else {
                continue;
            };
            begin(out, id, rev, "cast_record");
            out.push_str("<details><summary>Light and darkness on an object</summary><label>Use<select name=illumination_mode><option value=''>Ordinary spell delivery</option><option value=establish>Establish illumination on an object</option><option value=dispel>Dispel one opposing illumination effect</option></select></label>");
            input(
                out,
                "Illumination object actor ID (establish mode)",
                "illumination_anchor",
                "",
                "text",
            );
            input(
                out,
                "Opposing illumination casting ID (dispel mode)",
                "opposing_illumination",
                "",
                "text",
            );
            input(
                out,
                "Actual object contact and illumination circumstances",
                "illumination_source",
                "",
                "text",
            );
            out.push_str("<p>Supports Light, Daylight, Darkness and Deeper Darkness. The source object must be accessible within touch reach. A dispel attempt spends the casting even if the opposing spell is too powerful. Choose ordinary delivery for familiar or companion sharing.</p></details>");
            checked(
                out,
                "Completed non-touch spell targets/includes a perceived foe (ends Walk Unseen)",
                "invisibility_attack",
                false,
            );
            if track.eq_ignore_ascii_case("Cleric")
                && !d.class_play.divine.cleric_preparation_kinds.is_empty()
            {
                out.push_str("<label>Prepared slot origin<select name=cleric_prepared_origin><option value=''>Ordinary casting (uses recorded ordinary origin when available)</option><option value=ordinary>Recorded ordinary slot</option><option value=domain>Recorded domain slot</option></select></label>");
                input(
                    out,
                    "Actual prepared-slot spending source",
                    "cleric_prepared_source",
                    "",
                    "text",
                );
            }

            if track.eq_ignore_ascii_case("Cleric") {
                out.push_str("<details><summary>Cleric spontaneous conversion payment</summary><p>Choose the resulting cure/inflict spell, or the selected domain spell if Spontaneous Domain Casting replaced that ability. Supply a prepared ordinary-slot spell of the same or higher level below; record preparation origins first. Leave blank for normal prepared casting. The selected domain's level is used even if this spell has another ordinary Cleric level. Ordinary metamagic requires a sufficiently high sacrifice and spontaneous casting time; sharing and alternate payment/delivery combinations remain unsupported.</p>");
                input(
                    out,
                    "Ordinary prepared spell to surrender",
                    "domain_sacrifice",
                    "",
                    "text",
                );
                input(
                    out,
                    "Actual conversion and payment source",
                    "domain_conversion_source",
                    "",
                    "text",
                );
                out.push_str("<label>Sudden conversion timing ruling<select name=domain_sudden_timing><option value=''>No Sudden application</option><option value=no_delay>No additional spontaneous delay</option><option value=delay>Apply spontaneous delay</option></select></label>");
                input(
                    out,
                    "Source of Sudden conversion-time ruling",
                    "domain_sudden_source",
                    "",
                    "text",
                );
                out.push_str("</details>");
            }

            if d.class_play
                .companions
                .ordinary_familiar_health
                .keys()
                .any(|target| {
                    d.class_play
                        .combat
                        .tactics
                        .encounter_familiars
                        .get(target)
                        .is_some_and(|(master, _)| master == "self")
                })
            {
                input(
                    out,
                    "Designate familiar as toucher at casting (optional actor ID)",
                    "familiar_toucher",
                    "",
                    "text",
                );
                check(
                    out,
                    "Master and familiar are actually in contact at the time of casting",
                    "familiar_touch_contact",
                );
                out.push_str("<p>Familiar touch delivery uses the held-touch form with actual external standard-action evidence. Ordinary corporeal unwilling targets use the familiar attack fields; exceptional defenses remain incomplete. Do not combine designation with Share Spells modes. Another master spell dissipates the assigned charge.</p>");
                out.push_str("<label>Ordinary familiar spell delivery<select name=familiar_spell><option value=''>Ordinary casting</option><option value=share_self>Cast on self and share within five feet</option><option value=personal_instead>Cast Personal spell on familiar by touch instead</option></select></label><p>Share Self can include distinct animal companion and mount recipients in the same casting. Personal Instead selects one recipient.</p>");
            }
            if d.animal_companion.is_some() && !d.class_play.companions.animal_companion_retired {
                out.push_str("<label>Animal companion spell delivery<select name=companion_spell><option value=''>Ordinary casting</option><option value=share_self>Cast on self and share within five feet</option><option value=personal_instead>Cast Personal spell on companion by touch instead</option></select></label>");
            }
            if d.class_play.companions.paladin_mount.is_some() {
                out.push_str("<label>Special mount spell delivery<select name=mount_spell><option value=''>Ordinary casting</option><option value=share_self>Cast on self and share with called mount within five feet</option><option value=personal_instead>Cast Personal spell on called mount by touch instead</option></select></label>");
                if d.animal_companion.is_some() && !d.class_play.companions.animal_companion_retired
                {
                    out.push_str("<p>Select Share Self for both recipients to pay for one casting and share independently with each. Personal Instead selects one recipient.</p>");
                }
            }
            let _ = write!(
                out,
                "<h3>{}</h3><input type=\"hidden\" name=\"track\" value=\"{}\"><label>Spell<select name=\"spell\">",
                escape(&track),
                escape(&track)
            );
            for s in catalog.iter().filter(|s| s.known && !s.prohibited) {
                let _ = write!(
                    out,
                    "<option value=\"{}\">{} · level {}</option>",
                    escape(&s.spell),
                    escape(&s.spell),
                    s.level
                );
            }
            if track.eq_ignore_ascii_case("Cleric") {
                for record in d
                    .class_play
                    .divine
                    .cleric_preparation_kinds
                    .values()
                    .filter(|record| {
                        record.domain > 0
                            && !catalog.iter().any(|spell| {
                                spell.known
                                    && !spell.prohibited
                                    && spell.spell.eq_ignore_ascii_case(&record.spell)
                            })
                    })
                {
                    let _ = write!(
                        out,
                        "<option value=\"{}\">{} · domain preparation level {} · choose recorded domain slot</option>",
                        escape(&record.spell),
                        escape(&record.spell),
                        record.level
                    );
                }
            }
            out.push_str("</select></label><label>Target for Surprise Casting<select name=cast_target><option value=\"\">No specific target</option>");
            for target in d.class_play.scene.actors.keys() {
                let _ = write!(out, "<option>{}</option>", escape(target));
            }
            out.push_str(
                "</select></label><details><summary>Metamagic payment</summary><div class=\"grid\">",
            );
            for rule in [
                "empower", "enlarge", "extend", "maximize", "silent", "still", "widen", "quicken",
            ] {
                let _ = write!(out, "<fieldset><legend>{rule}</legend>");
                check(out, "Apply feat", &format!("apply_{rule}"));
                check(out, "Use Sudden feat", &format!("sudden_{rule}"));
                out.push_str("</fieldset>");
            }
            select(
                out,
                "Instant Metamagic (if acquired)",
                "instant",
                &[
                    ("", "None"),
                    ("empower", "Empower"),
                    ("enlarge", "Enlarge"),
                    ("extend", "Extend"),
                    ("maximize", "Maximize"),
                    ("silent", "Silent"),
                    ("still", "Still"),
                    ("widen", "Widen"),
                    ("quicken", "Quicken"),
                ],
            );
            out.push_str("</div></details>");
            if engine.class_feature_values(d).is_ok_and(|fs| {
                fs.iter().any(|f| {
                    f.class_id.eq_ignore_ascii_case("Duskblade")
                        && f.resolution == Some(FeatureResolution::QuickCast)
                })
            }) {
                check(out, "Use Quick Cast (swift action)", "quick_cast");
            }
            if engine
                .class_magic_entity(&track)
                .and_then(|e| e.metadata.class_magic.as_ref())
                .is_some_and(|m| m.cloaked_casting)
            {
                check(
                    out,
                    "Affected foe is denied its Dexterity bonus (Cloaked Casting)",
                    "target_denied_dex",
                );
                input(
                    out,
                    "Additional qualifying affected foes: actor=source; actor=source",
                    "cloaked_target_sources",
                    "",
                    "text",
                );
            }
            out.push_str("<button>Cast &amp; spend resources</button></form>");
        }
        if !d.class_play.scene.native_illumination.is_empty() {
            out.push_str("<details><summary>Illumination sources and dispel outcomes</summary>");
            for record in d.class_play.scene.native_illumination.values() {
                let active =
                    record.ended.is_none() && record.expires > d.class_play.scene.encounter.seconds;
                let _ = write!(
                    out,
                    "<p>{}: object {}, active {}, seconds {} through {}. {}</p>",
                    escape(&record.casting),
                    escape(&record.anchor),
                    active,
                    record.started,
                    record.expires,
                    escape(&record.source)
                );
                if let Some((seconds, reason)) = &record.ended {
                    let _ = write!(out, "<p>Ended at {}: {}</p>", seconds, escape(reason));
                }
                if active {
                    begin(out, id, rev, "dismiss_native_illumination");
                    input(
                        out,
                        "Illumination casting to dismiss",
                        "casting",
                        &record.casting,
                        "text",
                    );
                    input(out, "Actual dismissal circumstances", "source", "", "text");
                    out.push_str("<button>Dismiss illumination · standard action</button></form>");
                }
            }
            for record in d.class_play.scene.light_dispels.values() {
                let _ = write!(
                    out,
                    "<p>{} against {}: spell level {} + aura {} versus {}; dispelled {}. {}</p>",
                    escape(&record.counter_casting),
                    escape(&record.target_casting),
                    record.effective_level,
                    record.aura_bonus,
                    record.target_level,
                    record.dispelled,
                    escape(&record.source)
                );
            }
            out.push_str("</details>");
        }
        out.push_str("<details><summary>Saved spell expenditure</summary><ul>");
        for (track, slots) in &d.class_play.scene.resources.slots_spent {
            for (level, spent) in slots {
                let _ = write!(
                    out,
                    "<li>{}: level {} · {} slots spent</li>",
                    escape(track),
                    level,
                    spent
                );
            }
        }
        for (feat, spent) in &d.class_play.scene.resources.sudden_spent {
            let _ = write!(
                out,
                "<li>Sudden {}: {} uses spent today</li>",
                escape(feat),
                spent
            );
        }
        let _ = write!(
            out,
            "<li>Instant Metamagic: {} uses spent today</li></ul></details></section>",
            d.class_play.scene.resources.instant_spent
        );
    }
    if d.level_in_class("Sacred Exorcist") > 0 {
        out.push_str("<section><h2>Sacred Exorcist</h2>");
        begin(out, id, rev, "ability");
        out.push_str(
            "<input type=\"hidden\" name=\"ability\" value=\"exorcism\"><h3>Exorcism</h3><div class=\"grid\">",
        );
        for (label, name, val, kind) in [
            ("Victim ID", "victim", "", "text"),
            ("Possessor ID", "possessor", "", "text"),
            ("Your d20", "roll", "10", "number"),
            ("Possessor Hit Dice", "hd", "1", "number"),
            ("Possessor Charisma score", "cha", "10", "number"),
        ] {
            input(out, label, name, val, kind);
        }
        out.push_str("</div><button>Resolve full-round exorcism</button></form><h3>Protected victims</h3><ul>");
        for (victim, possessors) in &d.class_play.scene.resources.exorcised {
            for (possessor, time) in possessors {
                let _ = write!(
                    out,
                    "<li>{} protected from {} for {} seconds</li>",
                    escape(victim),
                    escape(possessor),
                    time
                );
            }
        }
        out.push_str("</ul>");
        begin(out, id, rev, "ability");
        out.push_str("<input type=\"hidden\" name=\"ability\" value=\"defense\"><h3>Situational modifiers</h3>");
        select(
            out,
            "Target kind",
            "target_kind",
            &[
                ("other", "Other"),
                ("undead", "Undead"),
                ("evil_outsider", "Evil outsider"),
            ],
        );
        check(
            out,
            "Consecrated Presence suppressed by Desecrate",
            "desecrated",
        );
        out.push_str("<button>Resolve modifiers</button></form></section>");
    }
    if d.level_in_class("Incantatrix") >= 2 {
        out.push_str("<section><h2>Incantatrix metamagic</h2><p>Each legal attempt spends one use, even on failure. The two abilities have independent daily pools.</p>");
        begin(out, id, rev, "metamagic_use");
        select(
            out,
            "Ability",
            "mode",
            &[
                ("cooperative", "Cooperative Metamagic"),
                ("effect", "Metamagic Effect"),
            ],
        );
        input(out, "Spell name", "spell", "", "text");
        input(
            out,
            "Original caster's spell list",
            "spell_list",
            "Wizard",
            "text",
        );
        select(
            out,
            "Apply metamagic",
            "apply",
            &[
                ("extend", "Extend"),
                ("empower", "Empower"),
                ("maximize", "Maximize"),
                ("enlarge", "Enlarge"),
                ("widen", "Widen"),
                ("persistent", "Persistent"),
            ],
        );
        out.push_str("<fieldset><legend>Already applied metamagic</legend>");
        for rule in [
            "extend",
            "empower",
            "maximize",
            "enlarge",
            "widen",
            "persistent",
            "silent",
            "still",
            "quicken",
        ] {
            check(out, rule, &format!("existing_{rule}"));
        }
        out.push_str("</fieldset>");
        input(
            out,
            "Spellcraft d20 (blank = take 10)",
            "roll",
            "",
            "number",
        );
        for (label, key) in [
            ("Threatened", "threatened"),
            ("Distracted", "distracted"),
            ("Adjacent to caster or effect", "adjacent"),
            ("Within the existing effect", "within"),
            ("Willing allied caster", "willing"),
            ("Action readied for ally's casting", "readied"),
            ("Spell effect already ongoing", "ongoing"),
        ] {
            check(out, label, key);
        }
        out.push_str("<button>Resolve &amp; spend an attempt</button></form></section>");
    }
}

pub(super) fn render_tapestry(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("War Weaver") == 0 {
        return;
    }
    let rev = d.class_play.revision;
    out.push_str("<section><h2>Eldritch Tapestry</h2>");
    begin(out, id, rev, "ability");
    out.push_str("<input type=\"hidden\" name=\"ability\" value=\"tapestry\"><p>A successful new weave replaces the old tapestry and its dormant spells. Failure leaves the existing tapestry intact.</p>");
    input(
        out,
        "Arcane casting track",
        "track",
        d.class_play
            .scene
            .resources
            .tapestry
            .as_ref()
            .map(|t| t.casting_track.as_str())
            .unwrap_or("Warmage"),
        "text",
    );
    targets(out, "members_", d, &[], None);
    input(
        out,
        "Craft (Weaving) d20 (blank = take 10)",
        "roll",
        "",
        "number",
    );
    for (label, key) in [("Threatened", "threatened"), ("Distracted", "distracted")] {
        check(out, label, key);
    }
    out.push_str("<button>Weave tapestry · 10 minutes</button></form>");
    if let Some(t) = &d.class_play.scene.resources.tapestry {
        let _ = write!(
            out,
            "<p>{} allies connected; {} seconds remain; {} dormant spells.</p>",
            t.members.len(),
            t.remaining_seconds,
            t.stored.len()
        );
        if d.level_in_class("War Weaver") >= 2 {
            begin(out, id, rev, "store_weaving");
            input(out, "Spell to store", "spell", "", "text");
            out.push_str("<label><input type=\"checkbox\" name=\"spellguard_touch\">Spellguard defensive personal arcane spell</label>");
            targets(out, "", d, &t.members, None);
            out.push_str("<p>Recipient range is checked at release. Components and XP are paid now for the selected recipients.</p><button>Cast into quiescent weaving</button></form>");
        }
        if !t.stored.is_empty() {
            begin(out, id, rev, "release_weaving");
            for (i, s) in t.stored.iter().enumerate() {
                let _ = write!(
                    out,
                    "<fieldset><legend>{}: {}</legend><p>CL {}; DC {}; range {:?}, {} feet; duration {}</p>",
                    i + 1,
                    escape(&s.spell),
                    s.caster_level,
                    s.save_dc,
                    s.range,
                    s.range_feet
                        .map(|n| n.to_string())
                        .unwrap_or_else(|| "unavailable".into()),
                    escape(s.duration.as_deref().unwrap_or("Unavailable"))
                );
                targets(
                    out,
                    &format!("s{i}_"),
                    d,
                    &s.targets.recipients,
                    s.targets.choice.as_deref(),
                );
                out.push_str("</fieldset>");
            }
            out.push_str("<button>Release ALL stored spells · move action</button></form>");
        }
    }
    out.push_str("</section>");
}

fn execute_cast_record(
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    let mut cloaked_target_sources = BTreeMap::new();
    for entry in f
        .get("cloaked_target_sources")
        .map(String::as_str)
        .unwrap_or("")
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
    {
        let (target, source) = entry.split_once('=').ok_or(
            "Cloaked target evidence must use actor=source entries separated by semicolons",
        )?;
        if cloaked_target_sources
            .insert(target.trim().to_owned(), source.trim().to_owned())
            .is_some()
        {
            return Err("Duplicate Cloaked Casting actor evidence".into());
        }
    }
    let mut request = CastRequest {
        cloaked_target_sources,
        quick_cast: f.contains_key("quick_cast"),
        target: f.get("cast_target").filter(|s| !s.is_empty()).cloned(),
        target_denied_dex: f.contains_key("target_denied_dex"),
        class_id: value(f, "track")?.into(),
        spell: value(f, "spell")?.into(),
        ..Default::default()
    };
    for name in [
        "empower", "enlarge", "extend", "maximize", "silent", "still", "widen", "quicken",
    ] {
        if f.contains_key(&format!("apply_{name}")) || f.contains_key(&format!("sudden_{name}")) {
            let rule = SpellRule::deserialize(name.into_deserializer())
                .map_err(|_: de::value::Error| "Unknown metamagic")?;
            request.metamagic.push(rule);
            if f.contains_key(&format!("sudden_{name}")) {
                request.sudden.push(rule);
            }
        }
    }
    let instant = value(f, "instant")?;
    if !instant.is_empty() {
        let rule = SpellRule::deserialize(instant.into_deserializer())
            .map_err(|_: de::value::Error| "Unknown metamagic")?;
        request.instant_metamagic = Some(rule);
        if !request.metamagic.contains(&rule) {
            request.metamagic.push(rule);
        }
    }
    if f.get("domain_sacrifice")
        .is_some_and(|name| !name.trim().is_empty())
        && ([
            "illumination_mode",
            "familiar_toucher",
            "familiar_spell",
            "companion_spell",
            "mount_spell",
        ]
        .iter()
        .any(|key| f.get(*key).is_some_and(|value| !value.trim().is_empty()))
            || f.contains_key("familiar_touch_contact"))
    {
        return Err("Domain conversion cannot be combined with another delivery path; its preparation payment must not be silently ignored".into());
    }
    if f.get("cleric_prepared_origin")
        .is_some_and(|value| !value.is_empty())
        && ([
            "domain_sacrifice",
            "illumination_mode",
            "familiar_toucher",
            "familiar_spell",
            "companion_spell",
            "mount_spell",
        ]
        .iter()
        .any(|key| f.get(*key).is_some_and(|value| !value.trim().is_empty()))
            || f.contains_key("familiar_touch_contact")
            || f.contains_key("invisibility_attack"))
    {
        return Err("Prepared-origin casting requires its own delivery path; do not combine it with conversion, sharing or alternate delivery")?;
    }
    if let Some(mode) = f.get("illumination_mode").filter(|value| !value.is_empty()) {
        if [
            "familiar_toucher",
            "familiar_spell",
            "companion_spell",
            "mount_spell",
        ]
        .iter()
        .any(|key| f.get(*key).is_some_and(|value| !value.trim().is_empty()))
            || f.contains_key("familiar_touch_contact")
            || f.contains_key("invisibility_attack")
        {
            return Err("Choose one delivery: direct illumination object touch or familiar/companion/mount delivery; the direct object operation is not a completed foe attack".into());
        }
        return match mode.as_str() {
            "establish" => engine.cast_native_illumination(
                d,
                &request,
                value(f, "illumination_anchor")?,
                value(f, "illumination_source")?,
            ),
            "dispel" => engine.cast_light_to_dispel(
                d,
                &request,
                value(f, "opposing_illumination")?,
                value(f, "illumination_source")?,
            ),
            _ => Err("Invalid illumination use".into()),
        };
    }
    if let Some(familiar) = f
        .get("familiar_toucher")
        .filter(|value| !value.trim().is_empty())
    {
        if ["familiar_spell", "companion_spell", "mount_spell"]
            .iter()
            .any(|key| f.get(*key).is_some_and(|value| !value.is_empty()))
            || f.contains_key("invisibility_attack")
        {
            return Err("Familiar touch designation uses its own casting path; simultaneous sharing and completed foe-attack classification are not implemented for this path".into());
        }
        engine.cast_familiar_touch_spell(
            d,
            &request,
            familiar.trim(),
            f.contains_key("familiar_touch_contact"),
        )
    } else if let Some(mode) = f.get("familiar_spell").filter(|value| !value.is_empty()) {
        if f.contains_key("invisibility_attack") {
            return Err("Familiar sharing is a self/companion delivery path; do not classify it as a completed foe-targeting spell".into());
        }
        let animal = f.get("companion_spell").filter(|value| !value.is_empty());
        let mount = f.get("mount_spell").filter(|value| !value.is_empty());
        if (animal.is_some() || mount.is_some())
            && (mode != "share_self"
                || animal.is_some_and(|value| value != "share_self")
                || mount.is_some_and(|value| value != "share_self"))
        {
            return Err(
                "Simultaneous sharing requires Share Self for every selected recipient".into(),
            );
        }
        let mode = parse_enum(f, "familiar_spell", "Invalid familiar spell mode")?;
        engine.cast_familiar_spell(d, &request, mode, animal.is_some(), mount.is_some())
    } else if let Some(mode) = f.get("mount_spell").filter(|value| !value.is_empty()) {
        if f.contains_key("invisibility_attack") {
            return Err("Mount sharing is a separate delivery path; do not classify its casting as a completed foe-targeting spell".into());
        }
        if let Some(companion_mode) = f.get("companion_spell").filter(|value| !value.is_empty()) {
            if mode != "share_self" || companion_mode != "share_self" {
                return Err("Simultaneous native sharing requires Share Self for both recipients; Personal Instead selects one recipient".into());
            }
            return engine.cast_companion_and_mount_spell(d, &request);
        }
        let mode = parse_enum(f, "mount_spell", "Invalid mount spell mode")?;
        engine.cast_paladin_mount_spell(d, &request, mode)
    } else if f
        .get("companion_spell")
        .is_some_and(|value| !value.is_empty())
    {
        if f.contains_key("invisibility_attack") {
            return Err("Companion sharing is a separate delivery path; do not classify its casting as a completed foe-targeting spell".into());
        }
        let mode = parse_enum(f, "companion_spell", "Invalid companion spell mode")?;
        engine.cast_companion_spell(d, &request, mode)
    } else if let Some(origin) = f
        .get("cleric_prepared_origin")
        .filter(|value| !value.is_empty())
    {
        let domain = match origin.as_str() {
            "ordinary" => false,
            "domain" => true,
            _ => return Err("Choose ordinary or domain prepared origin".into()),
        };
        engine.cast_cleric_prepared_origin(d, &request, domain, value(f, "cleric_prepared_source")?)
    } else if let Some(sacrifice) = f
        .get("domain_sacrifice")
        .filter(|name| !name.trim().is_empty())
    {
        if f.contains_key("invisibility_attack") {
            return Err("Domain conversion requires its own invisibility ordering integration; do not classify it through this ordinary-cast shortcut".into());
        }
        let timing = match f
            .get("domain_sudden_timing")
            .map(String::as_str)
            .unwrap_or("")
        {
            "" => None,
            "no_delay" => Some((true, value(f, "domain_sudden_source")?)),
            "delay" => Some((false, value(f, "domain_sudden_source")?)),
            _ => return Err("Invalid Sudden conversion timing ruling".into()),
        };
        if d.class_play.divine.spontaneous_domain_casting.is_some() {
            engine.cast_spontaneous_domain_with_sudden_timing(
                d,
                &request,
                sacrifice,
                value(f, "domain_conversion_source")?,
                timing,
            )
        } else {
            engine.cast_spontaneous_cleric_with_sudden_timing(
                d,
                &request,
                sacrifice,
                value(f, "domain_conversion_source")?,
                timing,
            )
        }
    } else {
        engine.cast_and_record_with_invisibility_attack(
            d,
            &request,
            f.contains_key("invisibility_attack"),
        )
    }
}

pub(super) fn execute(
    op: CastingTapestryOp,
    engine: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    use CastingTapestryOp as Op;
    match op {
        Op::DismissNativeIllumination => {
            let req: DismissIlluminationForm = deserialize_form(f)?;
            engine.dismiss_native_illumination(d, &req.casting, &req.source)
        }
        Op::CastRecord => execute_cast_record(engine, d, f),
        Op::Refresh => {
            let req: RefreshForm = deserialize_form(f)?;
            engine.refresh_class_resources(d, &req.period)
        }
        Op::AdvanceClass => {
            let req: AdvanceClassForm = deserialize_form(f)?;
            engine.advance_class_time(d, req.seconds)
        }
        Op::Ability => {
            let form: ClassAbilityForm = deserialize_form(f)?;
            let (request, victim, possessor) = match form {
                ClassAbilityForm::Wings {
                    seconds,
                    restricted,
                    grappling,
                } => (
                    ClassActionRequest::GrowWings {
                        spent_seconds: 0,
                        use_seconds: seconds,
                        armor_or_restrictive_clothing: restricted,
                        grappling,
                    },
                    String::new(),
                    String::new(),
                ),
                ClassAbilityForm::SacredSpell { spell } => (
                    ClassActionRequest::SacredSpell { spell, spent: 0 },
                    String::new(),
                    String::new(),
                ),
                ClassAbilityForm::Exorcism {
                    roll,
                    hd,
                    cha,
                    victim,
                    possessor,
                } => (
                    ClassActionRequest::Exorcism {
                        roll,
                        possessor_hit_dice: hd,
                        possessor_charisma: cha,
                    },
                    victim,
                    possessor,
                ),
                ClassAbilityForm::Defense {
                    target_kind,
                    desecrated,
                } => (
                    ClassActionRequest::SacredDefense {
                        target_kind,
                        desecrated,
                    },
                    String::new(),
                    String::new(),
                ),
                ClassAbilityForm::Tapestry {
                    track,
                    roll,
                    threatened,
                    distracted,
                } => (
                    ClassActionRequest::WeaveTapestry {
                        class_id: track,
                        roll,
                        threatened,
                        distracted,
                        members: parse_targets(f, "members_")?.recipients,
                    },
                    String::new(),
                    String::new(),
                ),
            };
            engine.use_class_ability(d, &request, &victim, &possessor)
        }
        Op::MetamagicUse => {
            let rule = |s: &str| {
                SpellRule::deserialize(s.into_deserializer())
                    .map_err(|_: de::value::Error| "Unknown metamagic".to_string())
            };
            let existing = f
                .keys()
                .filter_map(|s| s.strip_prefix("existing_"))
                .map(rule)
                .collect::<Result<Vec<_>, _>>()?;
            engine.use_metamagic_feature(
                d,
                &MetamagicRequest {
                    mode: parse_enum(f, "mode", "Unknown ability")?,
                    spell: value(f, "spell")?.into(),
                    spell_list: value(f, "spell_list")?.into(),
                    existing,
                    apply: rule(value(f, "apply")?)?,
                    inside_sanctum: false,
                    roll: roll(f)?,
                    threatened: f.contains_key("threatened"),
                    distracted: f.contains_key("distracted"),
                    spent: 0,
                    adjacent: f.contains_key("adjacent"),
                    within_effect: f.contains_key("within"),
                    willing_ally: f.contains_key("willing"),
                    readied_action: f.contains_key("readied"),
                    ongoing_effect: f.contains_key("ongoing"),
                },
            )
        }
        Op::StoreWeaving => engine.store_weaving(
            d,
            &CastRequest {
                spellguard_touch: f.contains_key("spellguard_touch"),
                class_id: d
                    .class_play
                    .scene
                    .resources
                    .tapestry
                    .as_ref()
                    .ok_or("No tapestry")?
                    .casting_track
                    .clone(),
                spell: value(f, "spell")?.into(),
                tapestry_targets: Some(parse_targets(f, "")?),
                ..Default::default()
            },
        ),
        Op::ReleaseWeaving => {
            let n = d
                .class_play
                .scene
                .resources
                .tapestry
                .as_ref()
                .ok_or("No tapestry")?
                .stored
                .len();
            let targets = (0..n)
                .map(|i| parse_targets(f, &format!("s{i}_")))
                .collect::<Result<Vec<_>, _>>()?;
            engine.release_weaving(d, &targets)
        }
        Op::CastDeafnessRoll => engine.queue_cast_deafness_roll(d, number(f, "die")?),
        Op::CastArcaneFailureRoll => engine.queue_cast_arcane_failure_roll(d, number(f, "die")?),
        Op::GrappledCastingCheck => {
            let req: GrappledCastingForm = deserialize_form(f)?;
            engine.queue_grappled_casting_check_with_repose(
                d,
                req.die,
                req.components_in_hand,
                req.spend_repose_focus,
            )
        }
        Op::OrdinaryReading => engine.record_ordinary_reading(
            d,
            value(f, "event")?,
            value(f, "document")?,
            value(f, "language")?,
            value(f, "source")?,
            f.contains_key("actual_reading"),
        ),
        Op::ScrollCreatorDecipher => engine.decipher_scroll_with_creator(
            d,
            value(f, "scroll_id")?,
            value(f, "creator")?,
            value(f, "source")?,
            f.contains_key("actual_creator"),
        ),
        Op::ScrollSpellcraftDecipher => engine.decipher_registered_scroll_check(
            d,
            value(f, "scroll_id")?,
            if f.contains_key("take_ten") {
                None
            } else {
                Some(number(f, "die")?)
            },
            !f.contains_key("actual_quiet"),
            f.contains_key("included_scroll_synergy"),
            value(f, "school_modifier")?
                .parse::<i32>()
                .map_err(|_| "Invalid specialist modifier".to_string())?,
            f.contains_key("included_school_modifier"),
            value(f, "source")?,
            f.contains_key("actual_reading"),
        ),
        Op::MagicDomainScrollRegister => {
            let req: MagicDomainScrollRegisterForm = deserialize_form(f)?;
            engine.register_magic_domain_scroll(
                d,
                &req.scroll_id,
                &req.inscription,
                &req.scroll_spell,
                req.scroll_cl,
                &req.source,
                req.actual_scroll,
            )
        }
    }
}
