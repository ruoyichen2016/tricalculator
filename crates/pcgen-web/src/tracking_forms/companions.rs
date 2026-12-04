//! Dark Companion and familiar encounter forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render_dark_companion(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Hexblade") >= 4 || d.class_play.companions.dark_companion.is_some() {
        out.push_str("<details><summary>Dark Companion — PHB II p.47</summary><p>Replaces the Hexblade familiar at level 4. Creation requires 24 hours and 100 gp magical materials. Additional movement budgets, elevation and automatic return-square selection remain unfinished. Magical interactions require their actual externally resolved outcome.</p>");
        if d.class_play.companions.dark_companion.is_none() {
            begin(out, id, d.class_play.revision, "dark_companion_select");
            input(
                out,
                "Actual level-4 replacement source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Historical selection actually occurred at Hexblade 4",
                "historical",
                false,
            );
            out.push_str("<button>Select familiar replacement</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "dark_companion_move");
            input(out, "Actual destination x", "companion_x", "0", "number");
            input(out, "Actual destination y", "companion_y", "0", "number");
            input(
                out,
                "Current owner movement mode (walk, fly, swim, climb, etc.)",
                "movement_mode",
                "walk",
                "text",
            );
            input(
                out,
                "Actual path length in feet",
                "path_feet",
                "5",
                "number",
            );
            input(
                out,
                "Actual route, terrain and line-of-effect source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Route resolved with continuous line of effect; no unresolved elevation",
                "actual_route",
                false,
            );
            out.push_str("<p>One ordinary speed allowance during the owner's turn; additional moves and mixed-mode budgets remain unsupported. No owner move action is spent.</p><button>Move Dark Companion</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_recall");
            input(
                out,
                "Actual adjacent recall square x",
                "companion_x",
                "0",
                "number",
            );
            input(
                out,
                "Actual adjacent recall square y",
                "companion_y",
                "0",
                "number",
            );
            input(
                out,
                "Recall trigger and adjacent square source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Actual line of effect lost (immediate recall)",
                "line_of_effect_lost",
                false,
            );
            out.push_str("<p>Otherwise requires the recorded native start-turn distance trigger; moving beyond 120 feet during a turn is insufficient.</p><button>Resolve mandatory recall</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_magic");
            out.push_str("<label>Actual magical outcome<select name=magic_kind><option value=suppress>Suppress</option><option value=resume>End recorded suppression</option><option value=dispel>Dispel; return due in 24 hours</option></select></label>");
            input(
                out,
                "Stable magical cause ID (legacy for an older single cause)",
                "suppression_cause",
                "legacy",
                "text",
            );
            input(
                out,
                "Actual resolved outcome and cause source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Actual magical interaction resolved externally",
                "actual_magic",
                false,
            );
            out.push_str("<button>Record magical outcome</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_reform");
            input(
                out,
                "Actual adjacent return square x",
                "companion_x",
                "0",
                "number",
            );
            input(
                out,
                "Actual adjacent return square y",
                "companion_y",
                "0",
                "number",
            );
            input(out, "Return-square source", "source", "", "text");
            checked(
                out,
                "Actual mandatory return square established",
                "actual_return",
                false,
            );
            out.push_str("<button>Resolve mandatory return when timer is due</button></form>");
            if let Some(companion) = &d.class_play.companions.dark_companion {
                for (cause, source) in &companion.suppression_causes {
                    out.push_str(&format!(
                        "<p>Active suppression {}: {}</p>",
                        escape(cause),
                        escape(source)
                    ));
                }
                if companion.suppression_causes.is_empty() {
                    if let Some(source) = &companion.suppressed {
                        out.push_str(&format!("<p>Legacy suppression: {}</p>", escape(source)));
                    }
                }
                for (index, ritual) in companion
                    .prior_rituals
                    .iter()
                    .chain(companion.ritual.iter())
                    .enumerate()
                {
                    out.push_str(&format!("<p>Creation {}: started {}, ready {}, completed {}, interrupted {}. Material source: {}</p>",index+1,ritual.started,ritual.ready,ritual.completed,escape(ritual.interrupted.as_deref().unwrap_or("none")),escape(&ritual.payment_source)));
                }
            }
            begin(out, id, d.class_play.revision, "dark_companion_interrupt");
            input(out, "Actual interruption source", "source", "", "text");
            checked(
                out,
                "Creation actually interrupted",
                "actual_interruption",
                false,
            );
            out.push_str("<button>Record creation interruption</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_begin");
            input(
                out,
                "Actual material expenditure and creation source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "100 gp magical materials actually paid externally",
                "materials_paid",
                false,
            );
            out.push_str("<button>Begin 24-hour creation</button></form>");
            begin(out, id, d.class_play.revision, "dark_companion_complete");
            input(out, "Adjacent square x", "companion_x", "0", "number");
            input(out, "Adjacent square y", "companion_y", "0", "number");
            input(out, "Actual completion source", "source", "", "text");
            checked(
                out,
                "Original creation completed uninterrupted",
                "uninterrupted",
                false,
            );
            out.push_str("<button>Complete creation after elapsed time</button></form>");
        }
        out.push_str("</details>");
    }
}

pub(super) fn render_familiar_augment(out: &mut String, id: &str, d: &CharacterDraft) {
    if let Some(designation) = &d.class_play.companions.familiar_touch_designation {
        out.push_str(&format!("<p>Touch casting {} was assigned to familiar {} at {}. The master cannot also deliver it. Willing and ordinary corporeal unwilling delivery use the held-touch form with actual external action evidence; exceptional defenses and full turn tracking remain incomplete.</p>",escape(&designation.casting),escape(&designation.familiar),designation.seconds));
        if let Some(reason) = &designation.unavailable {
            out.push_str(&format!("<p>Current delivery unavailable: {}. Held spell data is retained; no transfer back to the master is inferred.</p>",escape(reason)));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "familiar_touch_object_contact",
        );
        input(
            out,
            "Registered ineligible object actor ID",
            "object",
            "",
            "text",
        );
        input(out, "Unique actual contact event ID", "event", "", "text");
        input(out, "Physical contact source", "source", "", "text");
        checked(
            out,
            "The designated familiar actually contacted this object incidentally",
            "actual_contact",
            false,
        );
        out.push_str("<label>Familiar-to-object physical path<select name=physical_path><option value=clear>Clear</option><option value=obscured>Obscured but physically clear</option><option value=blocked>Blocked</option></select></label><p>Only spells verified not to affect objects use this path. One touch is consumed; no object effect, movement or action is granted.</p><button>Record familiar incidental object contact</button></form>");
    }
    for (casting, session) in &d.class_play.companions.augment_familiar_sessions {
        out.push_str(&format!("<details><summary>Augment Familiar: {}</summary><p>Target: {}. Concentration through {}; tail length {} seconds; tail expiry {:?}. DR 5/magic, typed enhancement/resistance bonuses and native injury checks are connected. Familiar attacks/HP and other distractions still require integration.</p>",escape(casting),escape(&session.target),session.concentration_until,session.tail_seconds,session.tail_until));
        if let Some(source) = session
            .guide_source
            .as_ref()
            .filter(|_| session.tail_until.is_none())
        {
            out.push_str(&format!("<p>Guide Magic maintains this concentration without standard actions or shaman injury checks; source {}. Standard-action maintenance below returns ownership to the shaman.</p>",escape(source)));
        } else if d.level_in_class("Spirit Shaman") >= 10 && session.tail_until.is_none() {
            begin(out, id, d.class_play.revision, "augment_familiar_guide");
            input(out, "Casting", "casting", casting, "hidden");
            input(
                out,
                "Actual free-action guide assignment evidence",
                "source",
                "",
                "text",
            );
            checked(out, "Guide Magic is suppressed", "suppressed", false);
            out.push_str("<button>Assign spirit guide to this spell (free action)</button></form>");
        }
        begin(
            out,
            id,
            d.class_play.revision,
            "familiar_enhancement_baseline",
        );
        input(out, "Target", "target", &session.target, "hidden");
        for (label, key) in [
            (
                "Strength enhancement already included",
                "strength_enhancement",
            ),
            (
                "Dexterity enhancement already included",
                "dexterity_enhancement",
            ),
            (
                "Constitution enhancement already included",
                "constitution_enhancement",
            ),
        ] {
            input(out, label, key, "0", "number");
        }
        input(
            out,
            "Source of physical score components",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Recorded physical scores exclude native Augment Familiar bonuses",
            "native_bonus_excluded",
            false,
        );
        out.push_str("<p>Enhancement bonuses take the higher value. Damage and drain remain separate from these recorded scores.</p><button>Record enhancement components</button></form>");
        begin(
            out,
            id,
            d.class_play.revision,
            "familiar_resistance_baseline",
        );
        input(out, "Target", "target", &session.target, "hidden");
        for (label, key) in [
            (
                "Fortitude resistance already included",
                "fortitude_resistance",
            ),
            ("Reflex resistance already included", "reflex_resistance"),
            ("Will resistance already included", "will_resistance"),
        ] {
            input(out, label, key, "0", "number");
        }
        input(
            out,
            "Source of current save components",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "Recorded save totals exclude the native Augment Familiar contribution",
            "native_bonus_excluded",
            false,
        );
        out.push_str("<p>Resistance bonuses take the higher value. Re-record after changing save totals or the underlying resistance source; zero must be an actual fact.</p><button>Record resistance components</button></form>");
        for (index, injury) in session.injuries.iter().enumerate() {
            out.push_str(&format!(
                "<p>Injury {index} at {}: damage {}, continuous {}, maintained {:?}.</p>",
                injury.seconds, injury.damage, injury.continuous, injury.passed
            ));
            if injury.passed.is_none() && session.tail_until.is_none() {
                begin(out, id, d.class_play.revision, "augment_familiar_injury");
                input(out, "Casting", "casting", casting, "hidden");
                input(out, "Injury", "injury", &index.to_string(), "hidden");
                input(out, "Concentration d20", "die", "", "number");
                out.push_str("<button>Resolve current native injury</button></form>");
            }
        }
        if session.caster == "self" && session.tail_until.is_none() {
            if session.guide_source.is_none() {
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "augment_familiar_environment",
                );
                input(out, "Casting", "casting", casting, "hidden");
                out.push_str("<label>Actual environmental distraction<select name=environment><option value=vigorous_motion>Vigorous motion</option><option value=violent_motion>Violent motion</option><option value=extraordinary_motion>Extraordinarily violent motion</option><option value=entangled>Entangled</option><option value=blinding_wind_rain>Blinding wind and rain/sleet</option><option value=wind_driven_debris>Wind-driven hail, dust or debris</option></select></label>");
                input(out, "Unique actual event ID", "event", "", "text");
                input(out, "Scene evidence", "source", "", "text");
                input(out, "Concentration d20", "die", "", "number");
                out.push_str("<button>Resolve environmental distraction</button></form>");
                begin(
                    out,
                    id,
                    d.class_play.revision,
                    "augment_familiar_spell_distraction",
                );
                input(out, "Maintained casting", "casting", casting, "hidden");
                input(
                    out,
                    "Resolved distracting spell casting ID",
                    "source_casting",
                    "",
                    "text",
                );
                input(out, "Resolved spell round", "round", "0", "number");
                input(out, "Concentration d20", "die", "", "number");
                out.push_str("<p>The source must be a current nondamaging spell that actually affected self. Its resolved save DC sets the distraction DC; an event cannot be rerolled.</p><button>Resolve spell distraction</button></form>");
            }
            begin(out, id, d.class_play.revision, "augment_familiar_maintain");
            input(out, "Casting", "casting", casting, "hidden");
            out.push_str(if session.guide_source.is_some() {
                "<button>Return own concentration (standard action)</button></form>"
            } else {
                "<button>Maintain concentration with a standard action</button></form>"
            });
            begin(
                out,
                id,
                d.class_play.revision,
                "augment_familiar_grapple_maintain",
            );
            input(out, "Casting", "casting", casting, "hidden");
            input(
                out,
                "Grappling/pinned Concentration d20",
                "die",
                "",
                "number",
            );
            out.push_str("<p>Only while actually grappling, grappled or pinned. DC 20 plus the maintained spell's effective level. This maintains an existing spell; it does not cast it again. The standard action is spent on success or failure.</p><button>Attempt grappled concentration maintenance</button></form>");
            begin(out, id, d.class_play.revision, "augment_familiar_stop");
            input(out, "Casting", "casting", casting, "hidden");
            out.push_str("<button>Stop concentration and start duration tail</button></form>");
        }
        for check in &session.grapple_maintenance {
            out.push_str(&format!("<p>Grappled maintenance turn {}, second {}, pinned {}: d20 {}, total {} vs DC {}; maintained {}.</p>",check.turn,check.seconds,check.pinned,check.die,check.total,check.dc,check.passed));
        }
        out.push_str("</details>");
    }
}

pub(super) fn render_encounter_familiar(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str(
        "<details><summary>Encounter familiar synchronization &amp; touch delivery</summary>",
    );
    begin(out, id, d.class_play.revision, "encounter_familiar");
    input(out, "Master actor ID", "master", "self", "text");
    input(out, "Familiar actor ID", "familiar", "", "text");
    input(
        out,
        "Existing familiar relationship source",
        "relationship_source",
        "",
        "text",
    );
    out.push_str("<button>Record encounter familiar relationship</button></form>");
    begin(out, id, d.class_play.revision, "familiar_growth_sync");
    input(
        out,
        "Ordinary encounter familiar actor ID",
        "familiar",
        "",
        "text",
    );
    input(
        out,
        "Intelligence base already included (blank to reuse binding)",
        "included_intelligence",
        "",
        "number",
    );
    input(
        out,
        "Familiar natural-armor adjustment already included (exclude species armor)",
        "included_familiar_armor",
        "",
        "number",
    );
    input(out, "Current growth component source", "source", "", "text");
    checked(
        out,
        "Registered raw scores/normal AC exclude native ability and condition adjustments",
        "native_adjustments_excluded",
        false,
    );
    out.push_str("<p>Uses the printed familiar level 1–20 table. Supply both actual components initially; leave both blank to reuse a current binding. Species armor, other bonuses and ability damage/drain remain separate; touch AC is unchanged.</p><button>Synchronize familiar Intelligence and natural armor</button></form>");
    begin(out, id, d.class_play.revision, "familiar_finesse_fact");
    input(out, "Ordinary familiar actor ID", "familiar", "", "text");
    input(out, "Actual feat possession source", "source", "", "text");
    checked(
        out,
        "The familiar actually has Weapon Finesse",
        "has_finesse",
        false,
    );
    out.push_str("<p>Record the familiar's own feat, including a supported animal bonus feat. This does not copy the master's feat or grant a new one.</p><button>Record familiar Weapon Finesse fact</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "familiar_touch_attack_terms",
    );
    input(out, "Familiar actor ID", "familiar", "", "text");
    checked(
        out,
        "Choose Dexterity through actual Weapon Finesse",
        "use_finesse",
        false,
    );
    out.push_str("<p>Spell melee touch uses Strength by default. The familiar's natural-weapon higher-ability rule does not automatically apply. This calculates base terms; unwilling attack resolution remains incomplete.</p><button>Calculate familiar spell touch terms</button></form>");
    begin(out, id, d.class_play.revision, "familiar_master_level");
    input(out, "External master actor ID", "master", "", "text");
    input(
        out,
        "Effective familiar progression level",
        "effective_familiar_level",
        "",
        "number",
    );
    input(out, "Familiar progression source", "source", "", "text");
    out.push_str("<p>Self uses its current derived familiar progression, including supported class stacking. External masters need the effective familiar level, not total character level or caster level. Ordinary familiars gain SR level + 5 beginning at effective level 11; stronger SR sources do not stack.</p><button>Record external familiar progression</button></form>");
    begin(out, id, d.class_play.revision, "familiar_master_base_saves");
    input(out, "External master actor ID", "master", "", "text");
    for (label, key) in [
        ("Master base Fortitude", "fortitude_base"),
        ("Master base Reflex", "reflex_base"),
        ("Master base Will", "will_base"),
    ] {
        input(out, label, key, "", "number");
    }
    input(out, "Base-save source", "source", "", "text");
    checked(
        out,
        "These are base saves only, excluding ability, items, feats and other bonuses",
        "base_only",
        false,
    );
    out.push_str("<p>Self uses native class progression. Another actor's final save total is not its base save.</p><button>Record external master base saves</button></form>");
    begin(out, id, d.class_play.revision, "familiar_save_terms");
    input(out, "Ordinary familiar actor ID", "familiar", "", "text");
    out.push_str("<p>Requires a sourced ordinary familiar profile. Compares master base saves with normal familiar bases 2/2/0, then uses the familiar's own CON/DEX/WIS. This explains terms without overwriting registered defense totals or duplicating native typed bonuses.</p><button>Calculate familiar save terms</button></form>");
    begin(out, id, d.class_play.revision, "familiar_save_sync");
    input(out, "Ordinary familiar actor ID", "familiar", "", "text");
    for (label, key) in [
        (
            "Fortitude base already included (blank to reuse binding)",
            "fortitude_included_base",
        ),
        ("Reflex base already included", "reflex_included_base"),
        ("Will base already included", "will_included_base"),
    ] {
        input(out, label, key, "", "number");
    }
    input(out, "Current included-base source", "source", "", "text");
    checked(
        out,
        "Registered totals exclude native ability/condition and Augment Familiar adjustments",
        "native_modifiers_excluded",
        false,
    );
    out.push_str("<p>Replaces only base save components. Supply all three components for initial or changed totals; leave all blank to reuse a current binding. Other registered bonuses and spell resistance remain unchanged.</p><button>Synchronize familiar base saves</button></form>");
    begin(out, id, d.class_play.revision, "familiar_attack_terms");
    input(out, "Familiar actor ID", "familiar", "", "text");
    out.push_str("<p>Uses the master's total base attack bonus, the familiar's higher current Strength/Dexterity modifier and its actual size. This calculates natural melee base terms; it does not execute an attack or replace the animal's damage.</p><button>Calculate familiar natural attack terms</button></form>");
    begin(out, id, d.class_play.revision, "ordinary_familiar_hp");
    input(out, "Ordinary familiar actor ID", "familiar", "", "text");
    input(
        out,
        "Ordinary familiar HP-rule source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "This is an ordinary familiar without a guardian/improved-familiar HP exception",
        "ordinary_confirmed",
        false,
    );
    out.push_str("<p>Record actual master/familiar HP and protections first. Maximum becomes floor(master non-temporary maximum / 2); existing missing HP and familiar temporary HP are preserved. This does not resurrect a dead actor or grant extra Constitution-based HP.</p><button>Synchronize ordinary familiar HP</button></form></details>");
}
