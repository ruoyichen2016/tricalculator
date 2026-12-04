//! Native Druid form selection and resource transitions.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
fn trick_select(out: &mut String) {
    out.push_str("<label>Trick<select name=trick>");
    for (key, label) in pcgen_core::druid::COMPANION_TRICKS {
        out.push_str(&format!("<option value=\"{key}\">{label}</option>"));
    }
    out.push_str("</select></label>");
}
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft, e: &Engine) {
    if e.ascetic_mage_available(d) {
        out.push_str("<details><summary>Ascetic Mage spell sacrifice</summary>");
        begin(out, id, d.class_play.revision, "ascetic_mage_empower");
        input(out, "Daily casting track", "track", "", "text");
        input(
            out,
            "Known/prepared spell to sacrifice",
            "spell",
            "",
            "text",
        );
        out.push_str("<button>Sacrifice spell (swift action)</button></form></details>");
    }
    if d.class_play.divine.wild_shape.is_some() {
        out.push_str("<details><summary>Adjudicated forced Wild Shape return</summary>");
        begin(out, id, d.class_play.revision, "wild_shape_forced_return");
        input(out, "Forced-return event/source", "source", "", "text");
        checked(
            out,
            "The natural form has clear space and the return has been adjudicated",
            "natural_space_clear",
            false,
        );
        out.push_str("<p>Record an externally resolved ending; this does not use the voluntary standard-action return.</p><button>Record forced return</button></form></details>");
    }
    if !d.class_play.companions.companion_shared_spells.is_empty() {
        out.push_str("<details><summary>Companion and mount shared deliveries</summary>");
        for (casting, link) in &d.class_play.companions.companion_shared_spells {
            out.push_str(&format!(
                "<p>{}: recipient {}; ended {}.</p>",
                escape(casting),
                escape(&link.companion),
                link.ended
            ));
            if let Some(reason) = d
                .class_play
                .companions
                .companion_shared_end_reasons
                .get(casting)
            {
                out.push_str(&format!("<p>{}</p>", escape(reason)));
            }
            if !link.ended {
                begin(out, id, d.class_play.revision, "companion_shared_end");
                out.push_str(&format!(
                    "<input type=hidden name=casting value=\"{}\">",
                    escape(casting)
                ));
                input(out, "Adjudicated ending event/source", "source", "", "text");
                out.push_str("<button>Record this recipient delivery ended</button></form>");
            }
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Druid") > 0 {
        out.push_str("<details><summary>Druid standing</summary>");
        if let Some(fall) = &d.class_play.divine.druid_fall {
            out.push_str(&format!(
                "<p>Recorded loss: {:?}; {}</p>",
                fall.reason,
                escape(&fall.source_note)
            ));
            begin(out, id, d.class_play.revision, "druid_atonement");
            input(
                out,
                "Completed atonement source and resolution",
                "note",
                "",
                "text",
            );
            checked(
                out,
                "Appropriate atonement has been completed",
                "completed",
                false,
            );
            out.push_str("<button>Record completed atonement</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "druid_fall");
            out.push_str("<label>Adjudicated cause<select name=reason><option value=abandoned_nature>Abandoned reverence for nature</option><option value=prohibited_alignment>Changed to a prohibited alignment</option><option value=taught_druidic>Taught Druidic to a nondruid</option></select></label>");
            input(out, "Source and adjudication note", "note", "", "text");
            out.push_str("<button>Record loss of Druid abilities</button></form>");
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Druid prohibited armor and shield use</summary><p>Record an already resolved equipment event. Material, wooden/ironwood exceptions and actual donning/removal actions are scene facts. Stop recording prohibited use only after all offending armor and shields are removed; a 24-hour power lockout then remains.</p>");
        out.push_str(&format!("<p>Prohibited use ongoing: {}. Recorded lockout end: {:?}; current encounter second {}.</p>",d.class_play.divine.druid_prohibited_equipment_worn || d.class_play.divine.druid_equipment_uses.values().any(|item|item.prohibited()),d.class_play.divine.druid_equipment_lockout_until,d.class_play.scene.encounter.seconds));
        begin(out, id, d.class_play.revision, "druid_equipment_violation");
        checked(
            out,
            "Independent aggregate violation is ongoing (does not clear per-item evidence)",
            "prohibited_worn",
            d.class_play.divine.druid_prohibited_equipment_worn,
        );
        out.push_str("<button>Record aggregate equipment transition</button></form><p>Independent per-item evidence:</p><ul>");
        for (item, evidence) in &d.class_play.divine.druid_equipment_uses {
            out.push_str(&format!(
                "<li>{}: {:?}, {:?}, in use {}, prohibited {}. Source: {}</li>",
                escape(item),
                evidence.kind,
                evidence.material,
                evidence.in_use,
                evidence.prohibited(),
                escape(&evidence.source)
            ));
        }
        out.push_str("</ul>");
        begin(out, id, d.class_play.revision, "druid_equipment_use");
        input(
            out,
            "Stable item identity (reuse to update/remove from use)",
            "druid_item",
            "",
            "text",
        );
        input(
            out,
            "Source for actual material and use",
            "druid_item_source",
            "",
            "text",
        );
        out.push_str("<label>Kind<select name=druid_item_kind><option value=\"\">Choose</option><option value=armor>Armor</option><option value=shield>Shield</option></select></label><label>Actual material<select name=druid_item_material><option value=\"\">Choose</option><option value=metal>Metal</option><option value=wood>Wood (including functioning ironwood)</option><option value=other_nonmetal>Other nonmetal</option></select></label>");
        checked(
            out,
            "Actually wearing this armor or carrying this shield in use",
            "druid_item_in_use",
            false,
        );
        out.push_str("<p>Wood classification covers only the Druid material taboo; it does not grant armor/shield proficiency. Expiry of ironwood or another material change requires updated evidence.</p><button>Record item evidence</button></form></details>");
    }
    if d.level_in_class("Druid") >= 1 || d.level_in_class("Ranger") >= 4 {
        out.push_str("<details><summary>Animal companion configuration</summary><p>Record the character's current companion. Replacing a companion during play requires its own ceremony.</p>");
        if let Some(selection) = &d.animal_companion {
            out.push_str(&format!(
                "<p>{} companion record: {}.</p>",
                if d.class_play.companions.animal_companion_retired {
                    "Retired"
                } else {
                    "Current"
                },
                escape(&selection.species)
            ));
            out.push_str(&format!(
                "<p>Chosen bonus tricks: {}.</p>",
                escape(&format!("{:?}", selection.bonus_tricks))
            ));
            if !d.class_play.companions.animal_companion_retired {
                let base = selection.base_profile.as_ref();
                out.push_str("<details><summary>Companion base creature and bonus Hit Dice</summary><p>Enter the ordinary creature's statistics before companion adjustments.</p>");
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "animal_companion_base_profile",
                );
                input(
                    out,
                    "Creature source (book/page or URL)",
                    "base_source",
                    base.map(|profile| profile.source.as_str()).unwrap_or(""),
                    "text",
                );
                for (label, key, existing) in [
                    (
                        "Base Hit Dice",
                        "base_hd",
                        base.map(|profile| profile.hit_dice.to_string()),
                    ),
                    (
                        "Base hit points",
                        "base_hp",
                        base.map(|profile| profile.hit_points.to_string()),
                    ),
                    (
                        "Base attack bonus",
                        "base_bab",
                        base.map(|profile| profile.base_attack_bonus.to_string()),
                    ),
                    (
                        "Base Fortitude total",
                        "base_fortitude",
                        base.map(|profile| profile.fortitude.to_string()),
                    ),
                    (
                        "Base Reflex total",
                        "base_reflex",
                        base.map(|profile| profile.reflex.to_string()),
                    ),
                    (
                        "Base Will total",
                        "base_will",
                        base.map(|profile| profile.will.to_string()),
                    ),
                    (
                        "Base natural armor",
                        "base_natural_armor",
                        base.map(|profile| profile.natural_armor.to_string()),
                    ),
                ] {
                    input(out, label, key, existing.as_deref().unwrap_or(""), "number");
                }
                input(
                    out,
                    "Base normal AC",
                    "base_ac",
                    &base
                        .and_then(|profile| profile.armor_class)
                        .map(|value| value.to_string())
                        .unwrap_or_default(),
                    "number",
                );
                input(
                    out,
                    "Base touch AC",
                    "base_touch_ac",
                    &base
                        .and_then(|profile| profile.touch_armor_class)
                        .map(|value| value.to_string())
                        .unwrap_or_default(),
                    "number",
                );
                for score in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                    let existing = base
                        .and_then(|profile| profile.scores.get(score))
                        .map(|value| value.to_string())
                        .unwrap_or_default();
                    input(
                        out,
                        &format!("Base {score}"),
                        &format!("base_{score}"),
                        &existing,
                        "number",
                    );
                }
                let rolls = base
                    .map(|profile| {
                        profile
                            .bonus_hit_die_rolls
                            .iter()
                            .map(|roll| roll.to_string())
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .unwrap_or_default();
                input(
                    out,
                    "Individual bonus d8 rolls, separated by spaces",
                    "bonus_d8",
                    &rolls,
                    "text",
                );
                out.push_str(&format!("<label>Base creature feats, one name per line<textarea name=base_feats>{}</textarea></label>",escape(&base.map(|profile|profile.base_feats.join("\n")).unwrap_or_default())));
                out.push_str(&format!("<label>Creature class skills, one name per line<textarea name=base_class_skills>{}</textarea></label>",escape(&base.map(|profile|profile.class_skills.join("\n")).unwrap_or_default())));
                let ranks = base
                    .map(|profile| {
                        profile
                            .base_skill_ranks_half
                            .iter()
                            .map(|(name, half)| {
                                format!("{name}={}.{}", half / 2, if half % 2 == 0 { 0 } else { 5 })
                            })
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                out.push_str(&format!("<label>Base skill ranks, one Skill=rank per line (half ranks allowed)<textarea name=base_skill_ranks>{}</textarea></label>",escape(&ranks)));
                out.push_str("<button>Save base profile and derive growth</button></form>");
                if let (Some(base), Ok(growth)) = (base, e.animal_companion_growth(d, selection)) {
                    out.push_str(&format!(
                        "<p>Acquired ability increases: {}.</p>",
                        escape(&format!("{:?}", base.ability_increases))
                    ));
                    for hd in base.hit_dice + 1..=base.hit_dice + growth.bonus_hit_dice {
                        if hd % 4 != 0 || base.ability_increases.contains_key(&hd) {
                            continue;
                        }
                        begin(
                            out,
                            id,
                            d.class_play.revision,
                            "animal_companion_ability_increase",
                        );
                        out.push_str(&format!("<input type=hidden name=hit_dice value={hd}><label>Ability increase at total HD {hd}<select name=ability>"));
                        for key in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                            out.push_str(&format!("<option>{key}</option>"));
                        }
                        out.push_str("</select></label><button>Record acquired +1 ability increase</button></form>");
                    }
                    if let Some(hd) = (base.hit_dice + 1..=base.hit_dice + growth.bonus_hit_dice)
                        .find(|hd| !base.skill_allocations.contains_key(hd))
                    {
                        begin(out, id, d.class_play.revision, "animal_companion_skills");
                        out.push_str(&format!("<input type=hidden name=hit_dice value={hd}><p>Allocate skill points gained at total HD {hd}.</p><label>Purchases, one Skill=points per line<textarea name=purchases></textarea></label><button>Record skill-point purchases</button></form>"));
                    }
                    out.push_str(&format!(
                        "<p>Acquired feats: {}.</p>",
                        escape(
                            &base
                                .feat_acquisitions
                                .iter()
                                .map(|(hd, choice)| format!("HD {hd}: {}", choice.feat_id))
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    ));
                    if let Some(hd) = (base.hit_dice + 1..=base.hit_dice + growth.bonus_hit_dice)
                        .filter(|hd| hd % 3 == 0)
                        .find(|hd| !base.feat_acquisitions.contains_key(hd))
                    {
                        begin(out, id, d.class_play.revision, "animal_companion_feat");
                        out.push_str(&format!("<input type=hidden name=hit_dice value={hd}><p>Select the feat acquired at total HD {hd}.</p>"));
                        input(out, "Feat name or key", "feat", "", "text");
                        out.push_str("<button>Record acquired companion feat</button></form>");
                    }
                }
                match e.animal_companion_statistics(d, selection) {
                    Ok(Some(stats)) => {
                        out.push_str(&format!("<p>Before unassigned advancement choices: HD {}, HP {}, BAB {}, Fort {}, Ref {}, Will {}, natural armor {}. Additional skill points {} ({} unallocated), feat slots {} ({} unassigned), unassigned ability increases {}.</p>",
                            stats.total_hit_dice,stats.hit_points,stats.base_attack_bonus,stats.fortitude,stats.reflex,stats.will,stats.natural_armor,stats.additional_skill_points,stats.unallocated_skill_points,stats.additional_feat_slots,stats.unassigned_feat_slots,stats.unassigned_ability_increases));
                        let ranks = stats
                            .skill_ranks_half
                            .iter()
                            .map(|(name, half)| {
                                format!("{name} {}.{}", half / 2, if half % 2 == 0 { 0 } else { 5 })
                            })
                            .collect::<Vec<_>>()
                            .join(", ");
                        out.push_str(&format!("<p>Skill ranks: {}.</p>", escape(&ranks)));
                    }
                    Ok(None) => {}
                    Err(error) => out.push_str(&format!("<p>{}</p>", escape(&error))),
                }
                out.push_str("</details>");
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "animal_companion_synchronize",
                );
                out.push_str("<p>Replace the bound actor's base statistics with derived companion growth. Existing damage, temporary HP and afflictions are retained.</p><button>Synchronize companion scene statistics</button></form>");
                begin(out, id, d.class_play.revision, "animal_companion_trick");
                trick_select(out);
                checked(
                    out,
                    "Companion has scent (required for Track)",
                    "scent",
                    false,
                );
                out.push_str("<button>Add permanent bonus trick</button></form>");
                begin(out, id, d.class_play.revision, "animal_companion_handle");
                trick_select(out);
                input(out, "Handle Animal d20", "roll", "", "number");
                for (label, key) in [
                    ("Push rather than handle", "push"),
                    ("This trick is known from ordinary training", "trained"),
                    ("Companion receives the command", "received"),
                    ("Companion is physically capable of this task", "capable"),
                    (
                        "Companion has unrecorded injury or nonlethal damage",
                        "injured",
                    ),
                ] {
                    checked(out, label, key, false);
                }
                out.push_str("<button>Command animal companion</button></form>");
                if let Some(actor) = selection.actor_id.as_deref() {
                    begin(
                        out,
                        id,
                        d.class_play.revision,
                        "animal_companion_enchantment_save",
                    );
                    out.push_str(&format!(
                        "<input type=hidden name=companion_target value=\"{}\">",
                        escape(actor)
                    ));
                    input(out, "Nonspell enchantment Will save DC", "dc", "", "number");
                    input(out, "Companion save d20", "roll", "", "number");
                    out.push_str("<button>Resolve companion enchantment save</button></form>");
                }
            }
        }
        if let Some(ceremony) = &d.class_play.companions.companion_ceremony {
            out.push_str(&format!(
                "<p>Prayer for {} began at second {}. Earliest completion: {}.</p>",
                escape(&ceremony.selection.species),
                ceremony.started,
                ceremony.completes_at
            ));
            begin(
                out,
                id,
                d.class_play.revision,
                "animal_companion_ceremony_complete",
            );
            checked(
                out,
                "Prayer has continued uninterrupted for the entire ceremony",
                "uninterrupted",
                false,
            );
            out.push_str("<button>Complete companion ceremony</button></form>");
            begin(
                out,
                id,
                d.class_play.revision,
                "animal_companion_ceremony_interrupt",
            );
            out.push_str("<button>Record interruption of prayer</button></form>");
        }
        begin(out, id, d.class_play.revision, "animal_companion_configure");
        out.push_str("<label>Species<select name=species>");
        for (name, _, _, _) in pcgen_engine::animal_companion::CORE_ANIMAL_COMPANIONS {
            out.push_str(&format!(
                "<option{}>{}</option>",
                if d.animal_companion
                    .as_ref()
                    .is_some_and(|selection| selection.species == *name)
                {
                    " selected"
                } else {
                    ""
                },
                escape(name)
            ));
        }
        out.push_str("</select></label>");
        input(
            out,
            "Creature race key (optional)",
            "companion_race",
            d.animal_companion
                .as_ref()
                .and_then(|selection| selection.race_id.as_deref())
                .unwrap_or(""),
            "text",
        );
        input(
            out,
            "Companion scene actor ID (optional)",
            "companion_actor",
            d.animal_companion
                .as_ref()
                .and_then(|selection| selection.actor_id.as_deref())
                .unwrap_or(""),
            "text",
        );
        checked(
            out,
            "Campaign is wholly or partly aquatic",
            "aquatic_campaign",
            d.animal_companion
                .as_ref()
                .is_some_and(|selection| selection.aquatic_campaign),
        );
        out.push_str("<button name=companion_mode value=configure>Save existing companion configuration</button><button name=companion_mode value=ceremony>Release old companion and begin replacement prayer</button></form></details>");
    }
    if d.level_in_class("Druid") >= 13 {
        out.push_str("<details><summary>A Thousand Faces</summary><p>Minor physical alteration of the body in natural form. Possessions and voice do not change. Changing or voluntarily restoring appearance spends a standard action on the tracked actual own turn; automatic expiration spends no action.</p>");
        if let Some(effect) = &d.class_play.divine.thousand_faces {
            out.push_str(&format!(
                "<p>{} — expires at encounter second {}.</p>",
                escape(&effect.appearance.description),
                effect.expires
            ));
            begin(out, id, d.class_play.revision, "thousand_faces_end");
            out.push_str("<button>Restore natural appearance</button></form>");
        }
        begin(out, id, d.class_play.revision, "thousand_faces_change");
        input(out, "Body appearance description", "appearance", "", "text");
        input(
            out,
            "Height change in inches (-12 to 12)",
            "height_change",
            "0",
            "number",
        );
        checked(
            out,
            "The body's general type remains the same",
            "same_body_type",
            false,
        );
        checked(
            out,
            "Using this appearance to create a disguise",
            "disguise",
            false,
        );
        out.push_str("<button>Change body appearance</button></form></details>");
    }
    if d.level_in_class("Druid") < 5 {
        return;
    }
    out.push_str("<details><summary>Wild Shape</summary><p>Assuming a form, changing forms and voluntarily returning to natural form each spend a standard action without provoking. Automatic expiration or death reversion spends no action. A new transformation also spends its own daily-pool use.</p>");
    if let Some(shape) = &d.class_play.divine.wild_shape {
        out.push_str(&format!(
            "<p>Current form: {}. Expires at encounter second {}.</p>",
            escape(&shape.form.name),
            shape.expires
        ));
        begin(out, id, d.class_play.revision, "wild_shape_end");
        out.push_str("<button>Return to natural form</button></form>");
        if !shape.form.natural_attacks.is_empty() {
            begin(out, id, d.class_play.revision, "wild_shape_attacks");
            checked(
                out,
                "Use a full attack (otherwise exactly one attack)",
                "full_attack",
                false,
            );
            for (index, attack) in shape.form.natural_attacks.iter().enumerate() {
                for ordinal in 0..attack.count {
                    let prefix = format!("attack_{index}_{ordinal}");
                    out.push_str(&format!(
                        "<fieldset><legend>{} {}</legend>",
                        escape(&attack.name),
                        ordinal + 1
                    ));
                    for (label, key) in [
                        ("Target ID (blank to skip)", "target"),
                        ("Attack d20", "roll"),
                        ("Damage dice total", "damage"),
                        ("Confirmation d20", "confirm"),
                        ("Full critical dice total", "critical"),
                        ("Target massive-damage save d20", "massive"),
                    ] {
                        input(
                            out,
                            label,
                            &format!("{prefix}_{key}"),
                            "",
                            if key == "target" { "text" } else { "number" },
                        );
                    }
                    out.push_str("</fieldset>");
                }
            }
            out.push_str("<button>Resolve natural attacks</button></form>");
        }
    }
    begin(out, id, d.class_play.revision, "wild_shape_start");
    input(out, "Creature form name", "name", "", "text");
    input(
        out,
        "Creature source (book/page or URL)",
        "source",
        "",
        "text",
    );
    input(out, "Creature Hit Dice", "hit_dice", "", "number");
    input(
        out,
        "Form natural armor bonus",
        "natural_armor",
        "0",
        "number",
    );
    input(out, "Form natural reach in feet", "reach", "5", "number");
    for (label, key) in [
        ("Walk speed in feet (0 if immobile)", "walk"),
        ("Fly speed in feet (optional)", "fly"),
        ("Swim speed in feet (optional)", "swim"),
        ("Climb speed in feet (optional)", "climb"),
        ("Burrow speed in feet (optional)", "burrow"),
    ] {
        input(out, label, key, "", "number");
    }
    out.push_str("<label>Flight maneuverability<select name=maneuverability><option value=''>No flight</option><option value=clumsy>Clumsy</option><option value=poor>Poor</option><option value=average>Average</option><option value=good>Good</option><option value=perfect>Perfect</option></select></label>");
    checked(
        out,
        "Form can speak intelligibly (animal forms cannot)",
        "speech",
        false,
    );
    checked(out, "Form has humanlike hands", "hands", false);
    checked(out, "Form has the aquatic subtype", "aquatic", false);
    checked(
        out,
        "Form can physically use a spell-trigger device",
        "trigger_items",
        false,
    );
    for (label, key) in [
        ("Form Strength", "strength"),
        ("Form Dexterity", "dexterity"),
        ("Form Constitution", "constitution"),
    ] {
        input(out, label, key, "", "number");
    }
    out.push_str("<label>Form kind<select name=kind><option value=animal>Animal</option><option value=plant>Plant creature</option><option value=air_elemental>Air elemental</option><option value=earth_elemental>Earth elemental</option><option value=fire_elemental>Fire elemental</option><option value=water_elemental>Water elemental</option></select></label><label>Size<select name=size><option value=tiny>Tiny</option><option value=small>Small</option><option value=medium selected>Medium</option><option value=large>Large</option><option value=huge>Huge</option></select></label>");
    checked(out, "Familiar with this creature form", "familiar", false);
    checked(out, "Creature has a template", "templated", false);
    for index in 0..4 {
        out.push_str(&format!(
            "<fieldset><legend>Natural attack profile {}</legend>",
            index + 1
        ));
        input(
            out,
            "Attack name (blank if absent)",
            &format!("natural_{index}_name"),
            "",
            "text",
        );
        checked(
            out,
            "Primary natural weapon",
            &format!("natural_{index}_primary"),
            false,
        );
        for (label, key, default) in [
            ("Number of attacks", "count", "1"),
            ("Damage dice count", "dice", "1"),
            ("Die sides", "sides", "6"),
            ("Critical threat range width (1 means 20)", "range", "1"),
            ("Critical multiplier", "multiplier", "2"),
        ] {
            input(
                out,
                label,
                &format!("natural_{index}_{key}"),
                default,
                "number",
            );
        }
        for (label, key) in [
            ("Bludgeoning", "bludgeoning"),
            ("Piercing", "piercing"),
            ("Slashing", "slashing"),
        ] {
            checked(out, label, &format!("natural_{index}_{key}"), false);
        }
        out.push_str("</fieldset>");
    }
    out.push_str("<button>Record Wild Shape use</button></form></details>");
}
pub(super) fn configure_base(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<CharacterDraft, String> {
    let mut scores = BTreeMap::new();
    for score in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
        scores.insert(
            score.into(),
            value(f, &format!("base_{score}"))?
                .parse()
                .map_err(|_| "Invalid base ability score")?,
        );
    }
    let class_skills = value(f, "base_class_skills")?
        .lines()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();
    let mut base_skill_ranks_half = BTreeMap::new();
    for line in value(f, "base_skill_ranks")?
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        let (name, rank) = line
            .split_once('=')
            .ok_or("Use Skill=rank for each base rank")?;
        let (whole, fraction) = rank.trim().split_once('.').unwrap_or((rank.trim(), "0"));
        let half = whole
            .parse::<u32>()
            .map_err(|_| "Invalid base rank")?
            .checked_mul(2)
            .ok_or("Base rank overflow")?
            .checked_add(match fraction {
                "0" => 0,
                "5" => 1,
                _ => return Err("Skill ranks must use whole or half ranks".into()),
            })
            .ok_or("Base rank overflow")?;
        if base_skill_ranks_half
            .insert(name.trim().into(), half)
            .is_some()
        {
            return Err("Duplicate base skill rank".into());
        }
    }
    e.configure_companion_base_profile(
        d,
        pcgen_core::druid::CompanionBaseProfile {
            armor_class: f
                .get("base_ac")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid base AC"))
                .transpose()?,
            touch_armor_class: f
                .get("base_touch_ac")
                .filter(|value| !value.trim().is_empty())
                .map(|value| value.parse().map_err(|_| "Invalid base touch AC"))
                .transpose()?,
            base_feats: value(f, "base_feats")?
                .lines()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect(),
            feat_acquisitions: BTreeMap::new(),
            class_skills,
            base_skill_ranks_half,
            skill_allocations: BTreeMap::new(),
            ability_increases: BTreeMap::new(),
            source: value(f, "base_source")?.trim().into(),
            hit_dice: number(f, "base_hd")?,
            hit_points: value(f, "base_hp")?
                .parse()
                .map_err(|_| "Invalid base hit points")?,
            scores,
            base_attack_bonus: value(f, "base_bab")?
                .parse()
                .map_err(|_| "Invalid base attack bonus")?,
            fortitude: value(f, "base_fortitude")?
                .parse()
                .map_err(|_| "Invalid Fortitude total")?,
            reflex: value(f, "base_reflex")?
                .parse()
                .map_err(|_| "Invalid Reflex total")?,
            will: value(f, "base_will")?
                .parse()
                .map_err(|_| "Invalid Will total")?,
            natural_armor: number(f, "base_natural_armor")?,
            bonus_hit_die_rolls: value(f, "bonus_d8")?
                .split_whitespace()
                .map(|value| value.parse().map_err(|_| "Invalid bonus d8 roll"))
                .collect::<Result<Vec<_>, _>>()?,
        },
    )
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "ascetic_mage_empower" => e.empower_ascetic_mage(d, value(f, "track")?, value(f, "spell")?),
        "wild_shape_forced_return" => e.record_wild_shape_forced_return(
            d,
            value(f, "source")?,
            f.contains_key("natural_space_clear"),
        ),
        "companion_shared_end" => {
            e.record_shared_delivery_ended(d, value(f, "casting")?, value(f, "source")?)
        }
        "druid_fall" => e.record_druid_fall(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "reason")?.into()))
                .map_err(|_| "Invalid Druid loss reason")?,
            value(f, "note")?,
        ),
        "druid_atonement" => {
            e.record_druid_atonement(d, value(f, "note")?, f.contains_key("completed"))
        }
        "druid_equipment_use" => e.record_druid_equipment_use(
            d,
            value(f, "druid_item")?,
            pcgen_core::druid::DruidEquipmentUse {
                source: value(f, "druid_item_source")?.trim().into(),
                kind: serde_json::from_value(serde_json::Value::String(
                    value(f, "druid_item_kind")?.into(),
                ))
                .map_err(|_| "Choose armor or shield")?,
                material: serde_json::from_value(serde_json::Value::String(
                    value(f, "druid_item_material")?.into(),
                ))
                .map_err(|_| "Choose the actual material")?,
                in_use: f.contains_key("druid_item_in_use"),
            },
        ),
        "druid_equipment_violation" => {
            e.record_druid_prohibited_equipment(d, f.contains_key("prohibited_worn"))
        }
        "animal_companion_synchronize" => e.synchronize_animal_companion(d),
        "animal_companion_enchantment_save" => e.companion_enchantment_save(
            d,
            value(f, "companion_target")?,
            value(f, "dc")?.parse().map_err(|_| "Invalid save DC")?,
            number(f, "roll")?,
        ),
        "animal_companion_handle" => e.handle_animal_companion(
            d,
            serde_json::from_value(serde_json::Value::String(value(f, "trick")?.into()))
                .map_err(|_| "Invalid companion trick")?,
            number(f, "roll")?,
            f.contains_key("push"),
            f.contains_key("trained"),
            f.contains_key("received"),
            f.contains_key("capable"),
            f.contains_key("injured"),
        ),
        "animal_companion_ceremony_interrupt" => e.interrupt_companion_ceremony(d),
        "thousand_faces_end" => e.end_thousand_faces(d),
        "thousand_faces_change" => e.change_thousand_faces(
            d,
            pcgen_core::druid::ThousandFacesAppearance {
                description: value(f, "appearance")?.trim().into(),
                height_change_inches: value(f, "height_change")?
                    .parse()
                    .map_err(|_| "Invalid height change")?,
                same_body_type: f.contains_key("same_body_type"),
                used_as_disguise: f.contains_key("disguise"),
            },
        ),
        "wild_shape_attacks" => {
            let shape = d
                .class_play
                .divine
                .wild_shape
                .as_ref()
                .ok_or("No Wild Shape")?;
            let mut attacks = Vec::new();
            for (index, profile) in shape.form.natural_attacks.iter().enumerate() {
                for ordinal in 0..profile.count {
                    let prefix = format!("attack_{index}_{ordinal}");
                    let Some(target) = f
                        .get(&format!("{prefix}_target"))
                        .filter(|text| !text.trim().is_empty())
                    else {
                        continue;
                    };
                    let optional = |key: &str| -> Result<Option<u32>, String> {
                        f.get(&format!("{prefix}_{key}"))
                            .filter(|text| !text.trim().is_empty())
                            .map(|text| text.parse().map_err(|_| "Invalid attack die".to_string()))
                            .transpose()
                    };
                    attacks.push(pcgen_core::druid::ShapeStrike {
                        attack_index: index,
                        strike: pcgen_core::tactics::MeleeStrike {
                            target: target.trim().into(),
                            roll: number(f, &format!("{prefix}_roll"))?,
                            weapon_dice_roll: value(f, &format!("{prefix}_damage"))?
                                .parse()
                                .map_err(|_| "Invalid damage total")?,
                            confirmation_roll: optional("confirm")?,
                            critical_dice_roll: f
                                .get(&format!("{prefix}_critical"))
                                .filter(|text| !text.trim().is_empty())
                                .map(|text| text.parse().map_err(|_| "Invalid critical damage"))
                                .transpose()?,
                            spell: pcgen_core::class_play::DefenseRequest {
                                massive_roll: optional("massive")?,
                                ..Default::default()
                            },
                        },
                    });
                }
            }
            e.wild_shape_attacks(d, &attacks, f.contains_key("full_attack"))
        }
        "wild_shape_end" => e.end_wild_shape(d),
        "wild_shape_start" => {
            use pcgen_core::druid::{ShapeMovement, ShapeMovementMode};
            let mut speeds = BTreeMap::new();
            for mode in [
                ShapeMovementMode::Walk,
                ShapeMovementMode::Fly,
                ShapeMovementMode::Swim,
                ShapeMovementMode::Climb,
                ShapeMovementMode::Burrow,
            ] {
                if let Some(speed) = f.get(mode.key()).filter(|value| !value.trim().is_empty()) {
                    speeds.insert(mode, speed.parse().map_err(|_| "Invalid movement speed")?);
                }
            }
            let flight_maneuverability = f
                .get("maneuverability")
                .filter(|value| !value.is_empty())
                .map(|value| {
                    serde_json::from_value(serde_json::Value::String(value.clone()))
                        .map_err(|_| "Invalid flight maneuverability")
                })
                .transpose()?;
            let mut natural_attacks = Vec::new();
            for index in 0..4 {
                let Some(name) = f
                    .get(&format!("natural_{index}_name"))
                    .filter(|text| !text.trim().is_empty())
                else {
                    continue;
                };
                use pcgen_core::combat::WeaponTrait;
                let damage_types = [
                    ("bludgeoning", WeaponTrait::Bludgeoning),
                    ("piercing", WeaponTrait::Piercing),
                    ("slashing", WeaponTrait::Slashing),
                ]
                .into_iter()
                .filter(|(key, _)| f.contains_key(&format!("natural_{index}_{key}")))
                .map(|(_, kind)| kind)
                .collect();
                natural_attacks.push(pcgen_core::druid::ShapeNaturalAttack {
                    name: name.trim().into(),
                    primary: f.contains_key(&format!("natural_{index}_primary")),
                    count: number(f, &format!("natural_{index}_count"))?,
                    dice_count: number(f, &format!("natural_{index}_dice"))?,
                    die_sides: number(f, &format!("natural_{index}_sides"))?,
                    critical_range: number(f, &format!("natural_{index}_range"))?,
                    critical_multiplier: number(f, &format!("natural_{index}_multiplier"))?,
                    damage_types,
                });
            }
            e.start_wild_shape(
                d,
                pcgen_core::druid::WildShapeForm {
                    natural_attacks,
                    movement: Some(ShapeMovement {
                        speeds,
                        flight_maneuverability,
                    }),
                    anatomy: Some(pcgen_core::druid::ShapeAnatomy {
                        natural_armor: number(f, "natural_armor")?,
                        reach_feet: number(f, "reach")?,
                        aquatic: f.contains_key("aquatic"),
                        intelligible_speech: f.contains_key("speech"),
                        humanlike_hands: f.contains_key("hands"),
                        can_use_trigger_items: f.contains_key("trigger_items"),
                    }),
                    physical: Some(pcgen_core::druid::ShapePhysicalScores {
                        strength: value(f, "strength")?
                            .parse()
                            .map_err(|_| "Invalid form Strength")?,
                        dexterity: value(f, "dexterity")?
                            .parse()
                            .map_err(|_| "Invalid form Dexterity")?,
                        constitution: value(f, "constitution")?
                            .parse()
                            .map_err(|_| "Invalid form Constitution")?,
                    }),
                    name: value(f, "name")?.trim().into(),
                    source: value(f, "source")?.trim().into(),
                    hit_dice: number(f, "hit_dice")?,
                    familiar: f.contains_key("familiar"),
                    templated: f.contains_key("templated"),
                    kind: serde_json::from_value(serde_json::Value::String(
                        value(f, "kind")?.into(),
                    ))
                    .map_err(|_| "Invalid shape kind")?,
                    size: serde_json::from_value(serde_json::Value::String(
                        value(f, "size")?.into(),
                    ))
                    .map_err(|_| "Invalid shape size")?,
                },
            )
        }
        _ => Err("Unknown Druid action".into()),
    }
}
