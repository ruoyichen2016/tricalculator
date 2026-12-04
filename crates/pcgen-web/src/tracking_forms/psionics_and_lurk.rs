//! Psionic reserve, negative-level power losses, and Lurk augment forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render_psionic_negative_levels(out: &mut String, id: &str, d: &CharacterDraft) {
    if !d.class_play.psionics.power_manifester_resources.is_empty()
        || !d.class_play.psionics.lurk_powers.is_empty()
        || !d.ardent_powers.is_empty()
        || !d.divine_mind_powers.is_empty()
        || !d.class_play.psionics.psionic_level_losses.is_empty()
    {
        out.push_str("<details><summary>Psionic negative-level power losses</summary><p>Current native timed drain consumes ordered highest-level accessible power choices. Expiry restores access without returning lost PP.</p>");
        if !d.class_play.psionics.lurk_powers.is_empty() {
            begin(out, id, d.class_play.revision, "lurk_power_cost");
            input(
                out,
                "Actually learned Lurk power name",
                "power_name",
                "",
                "text",
            );
            input(out, "Printed base PP cost", "base_pp_cost", "", "number");
            input(out, "Primary cost source", "source", "", "text");
            out.push_str("<button>Record learned power cost</button></form>");
        }
        if !d.divine_mind_powers.is_empty() {
            begin(out, id, d.class_play.revision, "divine_mind_power_cost");
            input(
                out,
                "Actually learned Divine Mind power ID",
                "power_name",
                "",
                "text",
            );
            input(out, "Printed base PP cost", "base_pp_cost", "", "number");
            input(out, "Primary cost source", "source", "", "text");
            out.push_str("<button>Record learned mantle power cost</button></form>");
        }
        begin(out, id, d.class_play.revision, "psionic_drain_choices");
        input(
            out,
            "Target ID (self for a sole Lurk, Ardent or Divine Mind track)",
            "target",
            "",
            "text",
        );
        input(out,"Ordered power resource IDs (space separated); self Lurk names or mantle power IDs (semicolon separated)","power_loss_resources","","text");
        input(out, "Choice source", "source", "", "text");
        out.push_str("<button>Record power-loss choices</button></form>");
        for known in d
            .class_play
            .psionics
            .lurk_powers
            .values()
            .filter(|known| known.class_level <= d.level_in_class("Lurk"))
        {
            let unavailable = d
                .class_play
                .psionics
                .psionic_level_losses
                .iter()
                .any(|loss| {
                    loss.target == "self"
                        && loss.resource == known.power
                        && loss.ended.is_none()
                        && loss.expires > d.class_play.scene.encounter.seconds
                });
            out.push_str(&format!("<p>Learned Lurk power {}: {}. Learning history retained.</p>",escape(&known.power),if unavailable {"temporarily inaccessible through recorded negative-level loss"} else {"no recorded negative-level access block; other manifestation prerequisites still apply"}));
        }
        for loss in &d.class_play.psionics.psionic_level_losses {
            out.push_str(&format!("<p>{}: power resource {}, level {}, {} PP lost, expiration {}. Source: {}. Choice: {}. End reason: {}</p>",escape(&loss.target),escape(&loss.resource),loss.power_level,loss.points_lost,loss.expires,escape(&loss.source),escape(&loss.choice_source),escape(loss.ended.as_deref().unwrap_or("Timed access block until expiration"))));
        }
        out.push_str("</details>");
    }
}

pub(super) fn render_lurk_early(out: &mut String, id: &str, d: &CharacterDraft) {
    render_lurk_stygian(out, id, d);
    render_lurk_power_drain(out, id, d);
}

fn render_lurk_stygian(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Lurk") >= 12 || d.class_play.psionics.lurk_stygian.is_some() {
        out.push_str("<details><summary>Lurk Stygian Weapon</summary><p>Complete Psionic pp.15–16, 101–102. Standalone or combined augment; effective selection level 14. Resistance handling is externally resolved with a source.</p>");
        begin(out, id, d.class_play.revision, "lurk_stygian_activate");
        input(
            out,
            "Duration enhancement PP (complete groups of four)",
            "stygian_points",
            "0",
            "number",
        );
        input(out, "Activation source", "source", "", "text");
        out.push_str("<button>Activate Stygian Weapon</button></form>");
        if let Some(pending) = &d.class_play.psionics.lurk_stygian {
            out.push_str(&format!(
                "<p>Pending through second {}; {} PP paid. Source: {}</p>",
                pending.expires,
                pending.power_points,
                escape(&pending.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_stygian_resistance");
            input(out, "Actual target ID", "target", "", "text");
            input(out, "Actual negative-level d4", "stygian_die", "", "number");
            input(
                out,
                "Actual current target power resistance",
                "actual_pr",
                "0",
                "number",
            );
            input(out, "Actual resistance d20", "pr_die", "", "number");
            checked(
                out,
                "Campaign ruling applies the referenced power resistance rule using native Lurk ML",
                "stygian_reference_policy",
                false,
            );
            input(
                out,
                "Actual PR and campaign ruling source",
                "source",
                "",
                "text",
            );
            out.push_str("<button>Calculate and record resistance check</button></form>");
            begin(out, id, d.class_play.revision, "lurk_stygian_prepare");
            input(out, "Actual target ID", "target", "", "text");
            input(out, "Actual negative-level d4", "stygian_die", "", "number");
            checked(
                out,
                "Actual source-resolved resistance permits this effect",
                "stygian_resistance_passed",
                false,
            );
            input(
                out,
                "Resistance and roll source (including any Ex/power cross-reference ruling)",
                "source",
                "",
                "text",
            );
            out.push_str("<button>Record impact evidence</button></form>");
            begin(out, id, d.class_play.revision, "lurk_stygian_end");
            input(out, "Reason/source", "source", "", "text");
            out.push_str("<button>End without refund</button></form>");
        }
        out.push_str("</details>");
    }
}

fn render_lurk_power_drain(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Lurk") >= 9
        || d.class_play.psionics.lurk_power_drain.is_some()
        || !d.class_play.psionics.lurk_drained_points.is_empty()
    {
        out.push_str("<details><summary>Lurk Power Drain</summary><p>Complete Psionic pp.15–16. Standalone or combined activation; melee weapon delivery. Record current target PP through the external psionic evidence form, including zero.</p>");
        begin(out, id, d.class_play.revision, "lurk_power_drain_activate");
        checked(
            out,
            "Greater Power Drain (effective selection level 20)",
            "greater_drain",
            false,
        );
        input(out, "Activation source", "source", "", "text");
        out.push_str("<button>Activate Power Drain</button></form>");
        if let Some(pending) = &d.class_play.psionics.lurk_power_drain {
            out.push_str(&format!(
                "<p>Pending greater {} through second {}. Source: {}</p>",
                pending.greater,
                pending.expires,
                escape(&pending.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_power_drain_end");
            input(out, "Reason/source", "source", "", "text");
            out.push_str("<button>End pending Power Drain</button></form>");
        }
        for payment in &d.class_play.psionics.lurk_point_payments {
            out.push_str(&format!("<p>Second {}, turn {:?}: {} temporary PP and {} ordinary PP paid. Purpose/source: {}</p>",payment.seconds,payment.turn,payment.temporary_paid,payment.ordinary_paid,escape(&payment.purpose)));
        }
        for pool in &d.class_play.psionics.lurk_drained_points {
            out.push_str(&format!("<p>Target {}: drained {}, remaining {}, usable only during own turn {}; expires at its end. Source: {}</p>",escape(&pool.target),pool.drained,pool.remaining,pool.usable_turn,escape(&pool.source)));
        }
        out.push_str("</details>");
    }
}

pub(super) fn render_lurk_augments(out: &mut String, id: &str, d: &CharacterDraft) {
    render_lurk_weapon_augments(out, id, d);
    render_lurk_focus_and_status(out, id, d);
    render_lurk_combined_augments(out, id, d);
    render_lurk_mental_and_solid(out, id, d);
}

fn render_lurk_weapon_augments(out: &mut String, id: &str, d: &CharacterDraft) {
    if let Some(augment) = &d.class_play.psionics.lurk_aligned_attack {
        out.push_str(&format!("<details><summary>Pending Lurk Aligned Attack</summary><p>Aspect {}; owner alignment at activation {}; expires at second {}; activation turn {:?}. Source: {}</p>",escape(&augment.alignment),escape(&augment.owner_alignment),augment.expires,augment.activated_turn,escape(&augment.source)));
        begin(out, id, d.class_play.revision, "lurk_aligned_end");
        input(
            out,
            "Actual reason the pending effect ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if d.level_in_class("Lurk") >= 11 || d.class_play.psionics.lurk_ghost_touch.is_some() {
        out.push_str("<details><summary>Lurk Ghost Touch augment</summary><p>One swift action and daily augment use, no PP. The next supported melee weapon attack gains ghost touch. Concealment and precision/critical immunity remain separate; no weapon enhancement or unrelated DR bypass is granted.</p>");
        if let Some(augment) = &d.class_play.psionics.lurk_ghost_touch {
            out.push_str(&format!(
                "<p>Pending through second {}; activation turn {:?}. Source: {}</p>",
                augment.expires,
                augment.activated_turn,
                escape(&augment.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_ghost_end");
            input(
                out,
                "Actual reason the pending augment ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form>");
        }
        begin(out, id, d.class_play.revision, "lurk_ghost_activate");
        input(
            out,
            "Actual Ghost Touch activation source",
            "lurk_source",
            "",
            "text",
        );
        out.push_str("<button>Activate Ghost Touch</button></form></details>");
    }
    for (name, action, pending) in [
        (
            "Sneak Attack Undead",
            "lurk_undead_end",
            d.class_play
                .psionics
                .lurk_sneak_undead
                .as_ref()
                .map(|a| (a.expires, a.activated_turn, a.source.as_str())),
        ),
        (
            "Sneak Attack Constructs",
            "lurk_constructs_end",
            d.class_play
                .psionics
                .lurk_sneak_constructs
                .as_ref()
                .map(|a| (a.expires, a.activated_turn, a.source.as_str())),
        ),
    ] {
        if let Some((expires, turn, source)) = pending {
            out.push_str(&format!("<details><summary>Lurk {name}</summary><p>Recorded expiry {expires}, activation turn {turn:?}. Expired effects grant no benefit. Source: {}</p>",escape(source)));
            begin(out, id, d.class_play.revision, action);
            input(
                out,
                "Actual reason this precision exception ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form></details>");
        }
    }
    if let Some(augment) = &d.class_play.psionics.lurk_ignore_concealment {
        out.push_str(&format!("<details><summary>Lurk Ignore Concealment</summary><p>Expiry {}, activation turn {:?}; expired records provide no benefit. Source: {}</p><p>Native visual miss chance is ignored on the next melee weapon attack. Nonvisual wards, incorporeality and Sneak Attack concealment restrictions remain.</p>",augment.expires,augment.activated_turn,escape(&augment.source)));
        begin(
            out,
            id,
            d.class_play.revision,
            "lurk_ignore_concealment_end",
        );
        input(
            out,
            "Actual reason this augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if d.level_in_class("Lurk") >= 8 || d.class_play.psionics.lurk_deceptive_strike.is_some() {
        out.push_str("<details><summary>Lurk Deceptive Strike</summary><p>Record current defenses before the attack. Uncanny Dodge requires Lurk level at least four higher than the target's effective Rogue level. This augment grants no automatic hit or precision dice.</p>");
        if let Some(a) = &d.class_play.psionics.lurk_deceptive_strike {
            out.push_str(&format!(
                "<p>Expiry {}, activation turn {:?}. Source: {}</p>",
                a.expires,
                a.activated_turn,
                escape(&a.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_deceptive_end");
            input(
                out,
                "Actual reason this augment ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form>");
        }
        begin(out, id, d.class_play.revision, "lurk_deceptive_defense");
        input(out, "Target actor ID", "target", "", "text");
        input(
            out,
            "Dodge bonus included in current normal AC",
            "included_dodge",
            "0",
            "number",
        );
        checked(out, "Target has Uncanny Dodge", "uncanny_dodge", false);
        input(
            out,
            "Effective Rogue level (zero without Uncanny Dodge)",
            "effective_rogue_level",
            "0",
            "number",
        );
        input(out, "Current target defense source", "source", "", "text");
        out.push_str("<button>Record current defenses without attacking</button></form></details>");
    }
    if let Some(a) = &d.class_play.psionics.lurk_planar_attack {
        out.push_str(&format!("<details><summary>Lurk Planar Attack</summary><p>Selected {} creatures; {} PP; expiry {}. Source: {}</p><p>Record current target alignment and one result per extra d6 before delivery. A matching target requires two dice plus one per PP; a nonmatching target requires no dice. A miss consumes the effect.</p>",escape(&a.alignment),a.power_points,a.expires,escape(&a.source)));
        begin(out, id, d.class_play.revision, "lurk_planar_roll");
        input(out, "Target actor ID", "target", "", "text");
        out.push_str("<label>Actual target moral alignment<select name=target_alignment><option value=good>Good</option><option value=evil>Evil</option><option value=neutral>Neutral</option></select></label>");
        input(
            out,
            "Planar Attack d6 results, space separated (blank for nonmatching target)",
            "planar_dice",
            "",
            "text",
        );
        input(
            out,
            "Current target alignment and roll source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Record Planar Attack target and dice</button></form>");
        begin(out, id, d.class_play.revision, "lurk_planar_end");
        input(
            out,
            "Actual reason this augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
}

fn render_lurk_focus_and_status(out: &mut String, id: &str, d: &CharacterDraft) {
    if let Some(a) = &d.class_play.psionics.lurk_unfocusing {
        out.push_str(&format!("<details><summary>Lurk Unfocusing Strike</summary><p>{} PP paid; expiry {}. Source: {}</p><p>Prepare current target focus evidence and an actual Will d20. The next supported melee hit resolves DC 10 + current Intelligence modifier + one per two PP. Ranged Lurk Augment does not include this ability.</p>",a.power_points,a.expires,escape(&a.source)));
        begin(out, id, d.class_play.revision, "lurk_unfocusing_prepare");
        input(out, "Target actor ID", "target", "", "text");
        input(out, "Actual target Will d20", "will_die", "", "number");
        checked(
            out,
            "Target actually has psionic focus",
            "target_focused",
            false,
        );
        input(
            out,
            "Current focus evidence and die source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Prepare Unfocusing Strike evidence</button></form>");
        begin(out, id, d.class_play.revision, "lurk_unfocusing_end");
        input(
            out,
            "Actual reason this augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if d.level_in_class("Lurk") > 0 || !d.class_play.psionics.external_psionic_focus.is_empty() {
        out.push_str("<details><summary>External psionic reserve and focus evidence</summary><p>Reconcile actual external state before Unfocusing Strike. This does not grant PP, a native meditation or an action. A recorded lost focus requires an actually resolved new acquisition.</p>");
        for (target, record) in &d.class_play.psionics.external_psionic_focus {
            out.push_str(&format!(
                "<p>{}: focus {}, actual PP {:?}, second {}. Source: {}</p>",
                escape(target),
                record.focused,
                record.available,
                record.seconds,
                escape(&record.source)
            ));
        }
        begin(out, id, d.class_play.revision, "external_psionic_focus");
        input(out, "External target actor ID", "target", "", "text");
        input(
            out,
            "Actual current remaining PP",
            "actual_pp",
            "0",
            "number",
        );
        checked(
            out,
            "Actor actually has psionic focus",
            "actual_focus",
            false,
        );
        checked(
            out,
            "A new actual focus acquisition after prior loss was resolved externally",
            "actual_acquisition",
            false,
        );
        input(
            out,
            "Current reserve/focus evidence and acquisition source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Reconcile actual external psionic state</button></form></details>");
    }
    if let Some(a) = &d.class_play.psionics.lurk_stunning {
        out.push_str(&format!("<details><summary>Lurk Stunning Attack</summary><p>{} PP paid; expiry {}. Source: {}</p><p>Next melee hit: Fortitude DC 10 + Intelligence modifier + one per two PP, or stunned for one round. Dire Stun, when acquired with its prerequisite, adds two to DC and one round to duration. This is distinct from Stunning Fist.</p>",a.power_points,a.expires,escape(&a.source)));
        begin(out, id, d.class_play.revision, "lurk_stunning_prepare");
        input(out, "Target actor ID", "target", "", "text");
        input(out, "Actual target Fortitude d20", "fort_die", "", "number");
        input(out, "Current save evidence source", "source", "", "text");
        out.push_str("<button>Prepare Stunning Attack save</button></form>");
        begin(out, id, d.class_play.revision, "lurk_stunning_end");
        input(
            out,
            "Actual reason this augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End without refund</button></form></details>");
    }
    if !d.class_play.psionics.synaptic_blocks.is_empty() {
        out.push_str("<details><summary>Synaptic Disconnect target effects</summary><p>Active effects block hooked spell, power, spell-like and psi-like activations. They do not suppress existing effects or supernatural abilities. Expired source records remain as history.</p>");
        for effect in &d.class_play.psionics.synaptic_blocks {
            let active = effect.active(
                d.class_play.scene.encounter.seconds,
                d.class_play
                    .combat
                    .tactics
                    .reactive_actions
                    .as_ref()
                    .map(|turn| turn.turn),
            );
            out.push_str(&format!(
                "<p>{}: {}; ends before own turn {:?}, fallback second {}. Source: {}</p>",
                escape(&effect.target),
                if active { "Active" } else { "Expired" },
                effect.ends_on_turn,
                effect.expires,
                escape(&effect.source)
            ));
        }
        out.push_str("</details>");
    }
    if let Some(a) = &d.class_play.psionics.lurk_synaptic {
        out.push_str(&format!("<details><summary>Lurk Synaptic Disconnect</summary><p>{} PP paid; expiry {}. Source: {}</p><p>Failed Will blocks new spells, powers, spell-like and psi-like abilities for one round; supernatural abilities remain separate.</p>",a.power_points,a.expires,escape(&a.source)));
        begin(out, id, d.class_play.revision, "lurk_synaptic_prepare");
        input(out, "Target actor ID", "target", "", "text");
        input(out, "Actual target Will d20", "will_die", "", "number");
        input(out, "Current save source", "source", "", "text");
        out.push_str("<button>Prepare Synaptic Disconnect save</button></form>");
        begin(out, id, d.class_play.revision, "lurk_synaptic_end");
        input(
            out,
            "Actual reason the pending augment ends",
            "lurk_reason",
            "",
            "text",
        );
        out.push_str("<button>End pending activation without refund</button></form></details>");
    }
}

fn render_lurk_combined_augments(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Lurk") >= 1 {
        if let Some(augment) = &d.class_play.psionics.lurk_extra_sneak {
            out.push_str(&format!("<details><summary>Lurk Additional Sneak Attack</summary><p>Recorded +{}d6; {} PP paid; expires at second {}, activation turn {:?}. Expired records provide no dice. Source: {}</p><p>Queue combined Sneak Attack dice after activation. Augment dice do not require focus; class Psionic Sneak Attack dice do. Native melee weapon delivery requires a qualifying precision attack.</p>",augment.dice,augment.power_points,augment.expires,augment.activated_turn,escape(&augment.source)));
            begin(out, id, d.class_play.revision, "lurk_extra_sneak_end");
            input(
                out,
                "Actual reason the pending augment ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form></details>");
        }
        out.push_str("<details><summary>Lurk combined augment activation</summary><p>Select distinct implemented augments: at most two from Lurk 10, three from Lurk 18. One swift action pays one daily use per selection and the combined PP cost. All share the next attack. Lurk Augment, Ranged supports the implemented weapon augments within 30 feet, including precision exceptions and Deceptive Strike. Ranged precision still requires denied Dexterity and normal precision eligibility; flanking alone does not qualify. Lurk Master raises only the selectable augment level by two; Lurk Augment, Extra adds three daily uses. Actual class level still controls simultaneous selections, PP spending and effect scaling. The native activation checks selected feat eligibility.</p>");
        begin(out, id, d.class_play.revision, "lurk_augments_activate");
        checked(
            out,
            "Include Synaptic Disconnect (Lurk 17)",
            "select_synaptic",
            false,
        );
        input(
            out,
            "Synaptic Disconnect PP (complete pairs)",
            "synaptic_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Stunning Attack (Lurk 3, melee only)",
            "select_lurk_stunning",
            false,
        );
        input(
            out,
            "Stunning Attack PP (complete pairs)",
            "stunning_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Stygian Weapon (effective selection level 14, melee only)",
            "select_stygian",
            false,
        );
        input(
            out,
            "Stygian Weapon enhancement PP (complete groups of four)",
            "combined_stygian_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Power Drain (effective selection level 11, melee only)",
            "select_power_drain",
            false,
        );
        checked(
            out,
            "Use Greater Power Drain instead (effective selection level 20)",
            "select_greater_drain",
            false,
        );
        checked(
            out,
            "Include Unfocusing Strike (Lurk 1, melee only)",
            "select_unfocusing",
            false,
        );
        input(
            out,
            "Unfocusing Strike PP (complete pairs)",
            "unfocusing_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Additional Sneak Attack (Lurk 1)",
            "select_extra_sneak",
            d.level_in_class("Lurk") < 3,
        );
        input(
            out,
            "Additional Sneak Attack PP (complete pairs)",
            "extra_sneak_points",
            "0",
            "number",
        );
        checked(
            out,
            "Include Solid Strike (Lurk 3)",
            "select_solid",
            d.level_in_class("Lurk") >= 3,
        );
        checked(
            out,
            "Include Mental Assault",
            "select_mental",
            d.level_in_class("Lurk") >= 10,
        );
        checked(
            out,
            "Include Sneak Attack Undead (Lurk 8)",
            "select_undead",
            false,
        );
        checked(
            out,
            "Include Sneak Attack Constructs (Lurk 14)",
            "select_constructs",
            false,
        );
        checked(out, "Include Ghost Touch (Lurk 11)", "select_ghost", false);
        checked(
            out,
            "Include Ignore Concealment (Lurk 5)",
            "select_ignore_concealment",
            false,
        );
        checked(
            out,
            "Include Deceptive Strike (Lurk 8)",
            "select_deceptive",
            false,
        );
        checked(
            out,
            "Include Planar Attack (Lurk 17)",
            "select_planar",
            false,
        );
        input(out, "Planar Attack PP", "planar_points", "0", "number");
        out.push_str("<label>Planar Attack affects<select name=planar_alignment><option value=good>Good creatures</option><option value=evil>Evil creatures</option></select></label>");
        out.push_str("<label>Optional Aligned Attack (Lurk 11)<select name=aligned_attack><option value=''>Do not select</option><option value=good>Good</option><option value=evil>Evil</option></select></label>");
        input(out, "Solid Strike PP", "solid_points", "0", "number");
        input(
            out,
            "Mental Assault PP (complete pairs)",
            "mental_points",
            "0",
            "number",
        );
        out.push_str("<label>Mental Assault ability<select name=lurk_ability><option value=INT>Intelligence</option><option value=WIS>Wisdom</option></select></label>");
        input(
            out,
            "Actual combined activation source",
            "lurk_source",
            "",
            "text",
        );
        out.push_str("<button>Activate selected augments</button></form></details>");
    }
}

fn render_lurk_mental_and_solid(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Lurk") >= 5 || d.class_play.psionics.lurk_mental_assault.is_some() {
        out.push_str("<details><summary>Lurk Mental Assault</summary><p>Choose Intelligence or Wisdom damage now. One swift action and daily augment use; two ability damage plus one per two actual PP. A miss or one-round expiration wastes the effect. Native melee weapon delivery is supported.</p>");
        if let Some(augment) = &d.class_play.psionics.lurk_mental_assault {
            out.push_str(&format!(
                "<p>Pending {} {} damage; {} PP paid; expires at second {}. Source: {}</p>",
                augment.damage,
                escape(&augment.ability),
                augment.power_points,
                augment.expires,
                escape(&augment.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_mental_end");
            input(
                out,
                "Actual reason this effect ends",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form>");
        }
        begin(out, id, d.class_play.revision, "lurk_mental_activate");
        out.push_str("<label>Ability damaged<select name=lurk_ability><option value=INT>Intelligence</option><option value=WIS>Wisdom</option></select></label>");
        input(
            out,
            "Actual PP to spend (complete pairs, zero permitted)",
            "lurk_points",
            "0",
            "number",
        );
        input(out, "Actual activation source", "lurk_source", "", "text");
        out.push_str("<button>Activate Mental Assault</button></form></details>");
    }
    if d.level_in_class("Lurk") > 0 || !d.class_play.psionics.lurk_powers.is_empty() {
        out.push_str("<details><summary>Lurk powers learned by level</summary><p>Choose one power at each acquired Lurk level. Earlier learning requires sourced Intelligence from that acquisition; listing a power does not execute its effect.</p>");
        for (slot, record) in &d.class_play.psionics.lurk_powers {
            out.push_str(&format!(
                "<p>Lurk {} / character {}: {} (level {}), Intelligence {}. Source: {}</p>",
                slot,
                record.character_level,
                escape(&record.power),
                record.power_level,
                record.intelligence,
                escape(&record.source)
            ));
        }
        begin(out, id, d.class_play.revision, "lurk_power_learn");
        input(
            out,
            "Acquired Lurk learning level",
            "lurk_learning_level",
            "",
            "number",
        );
        out.push_str("<label>Printed Lurk power<select name=lurk_power>");
        for (name, level) in pcgen_core::lurk::power_catalog() {
            out.push_str(&format!(
                "<option value=\"{}\">{} (level {})</option>",
                escape(name),
                escape(name),
                level
            ));
        }
        out.push_str("</select></label>");
        input(
            out,
            "Intelligence at acquisition",
            "lurk_learning_intelligence",
            "",
            "number",
        );
        input(
            out,
            "Actual acquisition and Intelligence source",
            "lurk_learning_source",
            "",
            "text",
        );
        checked(
            out,
            "For an earlier level, I confirm this acquisition-time Intelligence",
            "lurk_historical_confirmed",
            false,
        );
        out.push_str("<button>Learn Lurk power</button></form></details>");
    }
    if d.level_in_class("Lurk") >= 3 || d.class_play.psionics.lurk_solid_strike.is_some() {
        out.push_str("<details><summary>Lurk Solid Strike</summary><p>One swift action and daily augment use; +2 flat melee damage, plus one per actual PP spent. The next attack or one-round expiration consumes the benefit. No focus is spent directly; spending the last PP can end focus.</p>");
        out.push_str(&format!(
            "<p>Augment uses spent today: {}.</p>",
            d.class_play
                .scene
                .resources
                .daily
                .get("lurk_augments")
                .copied()
                .unwrap_or(0)
        ));
        if let Some(augment) = &d.class_play.psionics.lurk_solid_strike {
            out.push_str(&format!(
                "<p>Pending +{} damage; {} PP spent; expires at second {}. Source: {}</p>",
                augment.damage,
                augment.power_points,
                augment.expires,
                escape(&augment.source)
            ));
            begin(out, id, d.class_play.revision, "lurk_solid_end");
            input(
                out,
                "Actual reason for ending the pending effect",
                "lurk_reason",
                "",
                "text",
            );
            out.push_str("<button>End without refund</button></form>");
        }
        begin(out, id, d.class_play.revision, "lurk_solid_activate");
        input(
            out,
            "Actual PP to spend (zero permitted)",
            "lurk_points",
            "0",
            "number",
        );
        input(out, "Activation source", "lurk_source", "", "text");
        out.push_str("<button>Activate Solid Strike</button></form></details>");
    }
}

pub(super) fn render_psionic_reserve(out: &mut String, id: &str, d: &CharacterDraft) {
    let has_psionics = d.class_play.psionics.psionic_reserve.is_some()
        || d.class_play.psionics.psionic_focus.is_some()
        || d.class_levels().iter().any(|c| {
            [
                "Psion",
                "Psychic Warrior",
                "Wilder",
                "Soulknife",
                "Lurk",
                "Ardent",
                "Divine Mind",
                "Erudite",
            ]
            .iter()
            .any(|p| c.class_id.eq_ignore_ascii_case(p))
        })
        || d.abilities
            .iter()
            .any(|(_, f)| f.contains("Talent") || f.contains("Psionic"));
    if has_psionics {
        out.push_str("<details><summary>Actual psionic reserve and focus</summary>");
        if let Some(reserve) = &d.class_play.psionics.psionic_reserve {
            out.push_str(&format!(
                "<p>Actual shared reserve: {} power points, recorded at {}. {}</p>",
                reserve.available,
                reserve.seconds,
                escape(&reserve.source)
            ));
        }
        out.push_str(&format!(
            "<p>Native psionic focus recorded: {}.</p>",
            d.class_play.psionics.psionic_focus.is_some()
        ));
        if let Some(focus) = &d.class_play.psionics.psionic_focus {
            out.push_str(&format!(
                "<p>Elements mantle choice for this focus: {:?}.</p>",
                focus.element
            ));
        }
        begin(out, id, d.class_play.revision, "psionic_reserve_record");
        input(
            out,
            "Actual remaining shared power points",
            "available",
            "0",
            "number",
        );
        input(
            out,
            "Actual reserve and prior spending/recovery evidence",
            "source",
            "",
            "text",
        );
        checked(
            out,
            "These power points actually remain; no recovery is requested",
            "actual_reserve",
            false,
        );
        out.push_str("<button>Record actual remaining reserve</button></form>");
        begin(out, id, d.class_play.revision, "psionic_focus_gain");
        out.push_str("<label>Elements mantle alignment at focus gain<select name=mantle_element><option value=\"\">No Elements mantle</option><option value=air>Air</option><option value=earth>Earth</option><option value=fire>Fire</option><option value=water>Water</option></select></label>");
        input(out, "Concentration d20", "die", "", "number");
        input(
            out,
            "Actual provoking meditation and distraction source",
            "source",
            "",
            "text",
        );
        checked(out,"Actual opportunity attacks and distractions are resolved and the full-round action is available","actual_context",false);
        out.push_str("<label>Optional pre-roll Fate granted ability<select name=fate_mantle_class><option value=\"\">Do not expend</option><option value=Ardent>Ardent Fate mantle</option><option value=\"Divine Mind\">Divine Mind Fate mantle</option></select></label><p>Requires an existing actual focus to spend and the current campaign day. Success creates a new focus; failure still spends the old focus and daily use. Clear any pending Repose declaration first.</p><button>Attempt psionic focus</button></form></details>");
    }
}
