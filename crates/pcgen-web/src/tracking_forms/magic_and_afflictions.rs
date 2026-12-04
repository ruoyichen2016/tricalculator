//! Detection concentration, spell resolution, SR, casting checks, and poison exposure forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render_detection_concentration(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.class_play
        .combat
        .tactics
        .spellthief_detect_magic
        .is_some()
        || d.class_play.combat.tactics.paladin_evil_detection.is_some()
        || d.class_play.spirit.spirit_detection.is_some()
    {
        out.push_str(
            "<details><summary>Detection concentration: environmental distraction</summary>",
        );
        begin(out, id, d.class_play.revision, "detection_environment");
        out.push_str("<label>Active detection<select name=detection>");
        if d.class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .is_some()
        {
            out.push_str("<option value=detect_magic>Detect Magic</option>");
        }
        if d.class_play.combat.tactics.paladin_evil_detection.is_some() {
            out.push_str("<option value=detect_evil>Detect Evil</option>");
        }
        if d.class_play.spirit.spirit_detection.is_some() {
            out.push_str("<option value=detect_spirits>Detect Spirits</option>");
        }
        out.push_str("</select></label><label>Distraction<select name=environment><option value=vigorous_motion>Vigorous motion</option><option value=violent_motion>Violent motion</option><option value=extraordinary_motion>Extraordinarily violent motion</option><option value=entangled>Entangled</option><option value=blinding_wind_rain>Blinding wind with rain/sleet</option><option value=wind_driven_debris>Wind-driven hail/dust/debris</option></select></label>");
        input(out, "Unique distraction event", "event", "", "text");
        input(out, "Actual scene evidence", "source", "", "text");
        input(out, "Concentration d20", "die", "", "number");
        out.push_str("<button>Resolve environmental interruption</button></form></details>");
        out.push_str("<details><summary>Detection concentration: distracting spell</summary>");
        begin(
            out,
            id,
            d.class_play.revision,
            "detection_spell_distraction",
        );
        out.push_str("<label>Active detection<select name=detection>");
        if d.class_play
            .combat
            .tactics
            .spellthief_detect_magic
            .is_some()
        {
            out.push_str("<option value=detect_magic>Detect Magic</option>");
        }
        if d.class_play.combat.tactics.paladin_evil_detection.is_some() {
            out.push_str("<option value=detect_evil>Detect Evil</option>");
        }
        if d.class_play.spirit.spirit_detection.is_some() {
            out.push_str("<option value=detect_spirits>Detect Spirits</option>");
        }
        out.push_str("</select></label>");
        input(
            out,
            "Resolved distracting casting identity",
            "source_casting",
            "",
            "text",
        );
        input(out, "Source effect round", "source_round", "0", "number");
        input(out, "Concentration d20", "die", "", "number");
        checked(
            out,
            "This non-damaging spell actually distracted the observer",
            "actual_distraction",
            false,
        );
        out.push_str("<button>Resolve source-spell distraction</button></form></details>");
    }
}

pub(super) fn render_spells_and_sr(out: &mut String, id: &str, d: &CharacterDraft) {
    render_rays_and_entropic(out, id, d);
    render_movement_acid_and_sr(out, id, d);
}

fn render_rays_and_entropic(out: &mut String, id: &str, d: &CharacterDraft) {
    out.push_str("<details><summary>Rays, Magic Missile, Shield &amp; spell resistance</summary>");
    begin(out, id, d.class_play.revision, "single_ray_deliver");
    input(
        out,
        "Visual concealment percent (0-50)",
        "ray_visual_chance",
        "0",
        "number",
    );
    out.push_str("<p>The separate concealment field below is the nonvisual or unclassified chance. Blindsight can remove the visual component only; use the highest remaining chance once.</p>");
    input(
        out,
        "Native single-ray casting event ID",
        "blast_casting",
        "",
        "text",
    );
    input(out, "Target actor ID", "target", "", "text");
    for (label, key, default) in [
        ("Attack d20", "blast_attack", ""),
        ("Critical confirmation d20", "blast_confirmation", ""),
        ("Concealment percent", "blast_concealment", "0"),
        ("Concealment percentile", "blast_concealment_die", ""),
        ("Incorporeal percentile", "blast_incorporeal_die", ""),
        ("SR d20", "blast_sr", ""),
        ("Damage total", "blast_damage", ""),
    ] {
        input(out, label, key, default, "number");
    }
    checked(out, "Target is engaged in melee", "target_in_melee", false);
    checked(out, "Target lowered spell resistance", "sr_lowered", false);
    input(
        out,
        "Ordinary ray effect roll: d6 penalty, d4 drain or critical 2d4 total",
        "ray_effect_die",
        "",
        "number",
    );
    out.push_str("<button>Deliver one native single ray</button></form>");
    begin(out, id, d.class_play.revision, "drain_recovery_choices");
    out.push_str("<label>Victim's spell-recovery loss tracks, one class|level per line<textarea name=recovery_loss_choices></textarea></label><button>Queue recovery capacity choices</button></form>");
    begin(out, id, d.class_play.revision, "drain_prepared_choices");
    input(
        out,
        "Drained caster ID (self or registered external caster)",
        "target",
        "",
        "text",
    );
    out.push_str("<label>Victim's loss choices, one per line: self class|spell or class|level; external prepared copy ID<textarea name=prepared_loss_choices></textarea></label><button>Queue prepared spell losses for energy drain</button></form>");
    begin(out, id, d.class_play.revision, "external_spell_effect");
    input(
        out,
        "Successful committed external spell attempt ID",
        "external_attempt",
        "",
        "text",
    );
    checked(
        out,
        "This spell requires a single ranged attack roll",
        "external_ranged_attack",
        false,
    );
    input(
        out,
        "Ranged attack target actor ID",
        "external_target",
        "self",
        "text",
    );
    checked(
        out,
        "Externally resolved attack roll hit before miss chances",
        "external_attack_hit",
        false,
    );
    out.push_str("<label>Path from the actual external caster to the target<select name=external_attack_path><option value=clear>Clear</option><option value=obscured>Obscured, line of effect remains</option><option value=solid>Solid barrier</option><option value=transparent_solid>Transparent solid barrier</option></select></label>");
    out.push_str("<button>Create native effect from spent external spell</button></form>");
    begin(out, id, d.class_play.revision, "entropic_ranged_spell");
    input(
        out,
        "Incoming registered spell event ID",
        "incoming_casting",
        "",
        "text",
    );
    checked(
        out,
        "Effect requires a ranged attack roll against self",
        "requires_ranged_attack",
        false,
    );
    checked(
        out,
        "Ranged attack would otherwise hit",
        "otherwise_hit",
        false,
    );
    input(
        out,
        "Entropic Warding percentile",
        "ward_percentile",
        "",
        "number",
    );
    out.push_str("<button>Resolve incoming ranged spell deflection</button></form>");
    begin(out, id, d.class_play.revision, "entropic_trail_segment");
    input(
        out,
        "New journey segment identity",
        "trail_segment",
        "",
        "text",
    );
    out.push_str("<button>Record segment traversed under Entropic Warding</button></form>");
    begin(out, id, d.class_play.revision, "entropic_scent");
    checked(
        out,
        "Follow a scent trail rather than detect a nearby creature",
        "scent_tracking",
        false,
    );
    input(
        out,
        "Journey segment identity when tracking",
        "trail_segment",
        "",
        "text",
    );
    checked(
        out,
        "Ordinary scent rules succeeded",
        "ordinary_scent_success",
        false,
    );
    out.push_str("<button>Apply Entropic Warding scent interaction</button></form>");
}

fn render_movement_acid_and_sr(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(out, id, d.class_play.revision, "stand_up_prone");
    input(out, "Standing actor ID", "target", "self", "text");
    checked(out, "Move action available", "move_available", false);
    checked(
        out,
        "Provoked standing-up reactions already resolved while prone, or none apply",
        "opportunities_resolved",
        false,
    );
    out.push_str("<button>Stand up from prone</button></form>");
    begin(out, id, d.class_play.revision, "actor_size_category");
    input(out, "External actor ID", "target", "", "text");
    out.push_str("<label>Current creature size<select name=creature_size><option value=fine>Fine</option><option value=diminutive>Diminutive</option><option value=tiny>Tiny</option><option value=small>Small</option><option value=medium>Medium</option><option value=large>Large</option><option value=huge>Huge</option><option value=gargantuan>Gargantuan</option><option value=colossal>Colossal</option></select></label><button>Record actual actor size</button></form>");
    begin(out, id, d.class_play.revision, "timed_level_restoration");
    input(out, "Restoration target actor ID", "target", "", "text");
    input(
        out,
        "Completed Restoration/Greater Restoration source event",
        "restoration_source",
        "",
        "text",
    );
    checked(
        out,
        "Restoration costs and delivery were already resolved externally",
        "completed_restoration",
        false,
    );
    out.push_str("<button>Record completed restoration of negative levels</button></form>");
    begin(out, id, d.class_play.revision, "vitriolic_acid");
    input(
        out,
        "Vitriolic acid source event ID",
        "acid_casting",
        "",
        "text",
    );
    input(
        out,
        "First subsequent acid d6",
        "acid_die_one",
        "",
        "number",
    );
    input(
        out,
        "Second subsequent acid d6",
        "acid_die_two",
        "",
        "number",
    );
    out.push_str("<button>Resolve due Vitriolic acid tick</button></form>");
    begin(out, id, d.class_play.revision, "magic_missile_allocate");
    input(
        out,
        "Magic Missile casting event ID",
        "missile_casting",
        "",
        "text",
    );
    out.push_str("<label>One target actor ID per missile, in order; first missile receives Edge<textarea name=\"missile_targets\"></textarea></label><label>Additional externally resolved Shield protection, one target actor ID per line (native active Shield is detected automatically)<textarea name=\"missile_shielded\"></textarea></label>");
    out.push_str("<label>External caster paths: one target ID | path per line (clear, obscured, solid or transparent_solid). Required for every distinct target of an external caster; self-cast spells use current scene paths.<textarea name=\"missile_source_paths\"></textarea></label>");
    checked(
        out,
        "All targets are visible and can be designated; none has total concealment",
        "visible_targets",
        false,
    );
    checked(
        out,
        "Applicable Shield effects were resolved for every target",
        "shield_status_resolved",
        false,
    );
    out.push_str("<button>Allocate every missile before defenses or damage</button></form>");
    begin(out, id, d.class_play.revision, "shield_dismiss");
    input(
        out,
        "Own active Shield casting event ID",
        "shield_casting",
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
    out.push_str("<button>Dismiss this Shield source</button></form>");
    begin(out, id, d.class_play.revision, "record_move_action");
    checked(
        out,
        "One move action was resolved outside a native movement operation",
        "actual_move_action",
        false,
    );
    out.push_str("<button>Record spent move action</button></form>");
    begin(out, id, d.class_play.revision, "lower_spell_resistance");
    checked(
        out,
        "Standard action available to lower own spell resistance until next own turn",
        "standard_available",
        false,
    );
    out.push_str("<button>Lower own spell resistance</button></form>");
    if !d.class_play.combat.tactics.pending_restored_sr.is_empty() {
        out.push_str("<p>Pending restored-SR checks from actual turn start:</p><ul>");
        for (casting, target) in &d.class_play.combat.tactics.pending_restored_sr {
            out.push_str("<li>");
            out.push_str(&escape(casting));
            out.push_str(" on ");
            out.push_str(&escape(target));
            out.push_str("</li>");
        }
        out.push_str("</ul>");
    }
    begin(out, id, d.class_play.revision, "restored_spell_resistance");
    input(
        out,
        "Ongoing casting first encountered while SR was lowered",
        "sr_casting",
        "",
        "text",
    );
    input(out, "Recipient actor ID", "target", "self", "text");
    input(
        out,
        "Original caster's later SR-check d20 (not needed for SR-style immunity)",
        "restored_sr_die",
        "",
        "number",
    );
    checked(
        out,
        "External recipient's SR returned on its actual next turn (self uses native turn record)",
        "external_resistance_up",
        false,
    );
    out.push_str("<button>Resolve the single later SR chance</button></form></details>");
}

pub(super) fn render_casting_checks(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.class_play
        .scene
        .encounter
        .conditions
        .iter()
        .any(|condition| condition.target == "self" && condition.name == "deafened")
        || d.class_play
            .combat
            .tactics
            .next_cast_deafness_roll
            .is_some()
    {
        out.push_str("<details><summary>Ordinary casting while deafened</summary><p>Verbal casting fails on percentile 1–20. A failed attempt spends its action, slots and preparation without creating an effect. Preview retains the roll; the next committed ordinary casting consumes it.</p>");
        if let Some(die) = d.class_play.combat.tactics.next_cast_deafness_roll {
            out.push_str(&format!("<p>Queued percentile: {die}.</p>"));
        } else {
            begin(out, id, d.class_play.revision, "cast_deafness_roll");
            input(out, "Deafness percentile (1–100)", "die", "", "number");
            out.push_str("<button>Queue casting deafness roll</button></form>");
        }
        out.push_str("</details>");
    }
    out.push_str("<details><summary>Grappled ordinary casting</summary><p>Only spells without somatic components and requiring at most one standard action are eligible. Required components must already be in hand. Concentration DC is 20 + effective spell level; Combat Casting applies.</p>");
    if let Some(check) = &d.class_play.combat.tactics.next_grappled_casting_check {
        out.push_str(&format!(
            "<p>Queued Concentration d20: {}; expend Repose focus on resolution: {}.</p>",
            check.die, check.spend_repose_focus
        ));
    } else {
        begin(out, id, d.class_play.revision, "grappled_casting_check");
        input(
            out,
            "Grapple casting Concentration d20",
            "die",
            "",
            "number",
        );
        checked(out,"Expend Repose mantle focus for +5 to this check; the focused passive +2 is not retained","spend_repose_focus",false);
        checked(
            out,
            "Any required components are already in hand (or none are required)",
            "components_in_hand",
            false,
        );
        out.push_str("<button>Queue grapple casting check</button></form>");
    }
    out.push_str("</details>");
    out.push_str("<details><summary>Ordinary casting arcane failure roll</summary><p>Queue a percentile when the casting preview reports a positive armor/shield failure chance. A failed attempt spends casting resources and creates no effect. One-round casting uses its own completion roll.</p>");
    if let Some(die) = d.class_play.combat.tactics.next_cast_arcane_failure_roll {
        out.push_str(&format!("<p>Queued percentile: {die}.</p>"));
    } else {
        begin(out, id, d.class_play.revision, "cast_arcane_failure_roll");
        input(
            out,
            "Arcane failure percentile (1–100)",
            "die",
            "",
            "number",
        );
        out.push_str("<button>Queue ordinary arcane failure roll</button></form>");
    }
    out.push_str("</details>");
}

pub(super) fn render_poison_exposures(out: &mut String, id: &str, d: &CharacterDraft) {
    if !d.class_play.combat.tactics.poison_exposures.is_empty() {
        out.push_str("<details><summary>Poison exposure stages</summary><p>Resolve initial Fortitude saves, then secondary saves one minute after exposure even when the initial save succeeded. Native profiles cover named contact or injury ability-damage poisons and Blue Whinnis / Drow Poison unconsciousness. For Bloodroot secondary damage, enter the Constitution d4 followed by the Wisdom d3; both components share one save. For a failed Blue Whinnis secondary save, enter one d3 for hours of unconsciousness. Drow Poison uses DC 13: initial failure causes unconsciousness until the one-minute secondary save; secondary failure uses two d4 for hours. Enter no effect dice for its initial stage. Temporary durations run from their actual stage onset, so late recording does not restart them. This temporary condition expires or ends when its poison is neutralized; unrelated unconsciousness remains independent.</p>");
        for (index, exposure) in d
            .class_play
            .combat
            .tactics
            .poison_exposures
            .iter()
            .enumerate()
        {
            let progress = d
                .class_play
                .combat
                .tactics
                .poison_progress
                .get(&index)
                .cloned()
                .unwrap_or_default();
            out.push_str(&format!("<p>Exposure {}: {} on {}; initial resolved: {}; secondary resolved: {}; secondary due at encounter second {}.</p>",index,escape(&exposure.poison.name),escape(&exposure.target),progress.initial_resolved,progress.secondary_resolved,exposure.seconds.saturating_add(60)));
            out.push_str("<details><summary>Record a source-resolved temporary poison effect</summary><p>Use only for an actual condition that remains now after resolving the toxin's saves, immunity and any earlier cures. This records the outcome; it does not resolve a poison stage. Do not enter HP damage, ability damage, drain or permanent effects here. Heal and Spelleater's Neutralize Poison can remove this linked temporary effect.</p>");
            begin(out, id, d.class_play.revision, "poison_temporary_condition");
            out.push_str(&format!(
                "<input type=hidden name=exposure value=\"{index}\">"
            ));
            out.push_str("<label>Actual condition<select name=condition>");
            for name in [
                "blinded",
                "deafened",
                "confused",
                "dazed",
                "dazzled",
                "exhausted",
                "fatigued",
                "nauseated",
                "sickened",
                "stunned",
                "paralyzed",
            ] {
                out.push_str(&format!("<option value=\"{name}\">{name}</option>"));
            }
            out.push_str("</select></label>");
            input(
                out,
                "Actual remaining duration in seconds",
                "remaining_seconds",
                "",
                "number",
            );
            input(
                out,
                "Toxin rule locator and resolved outcome source",
                "source",
                "",
                "text",
            );
            checked(out,"This condition actually remains now; saves, immunity and prior cures have been resolved","actual_effect",false);
            out.push_str("<button>Record linked temporary condition</button></form></details>");
            if !progress.secondary_resolved {
                begin(out, id, d.class_play.revision, "poison_ability_stage");
                input(
                    out,
                    "Exposure index",
                    "exposure",
                    &index.to_string(),
                    "number",
                );
                checked(
                    out,
                    "Resolve secondary stage",
                    "secondary",
                    progress.initial_resolved,
                );
                input(
                    out,
                    "Fortitude d20 (blank for immune targets)",
                    "die",
                    "",
                    "number",
                );
                input(out,"Individual damage or duration dice in printed effect order, separated by spaces (only on failed save)","dice","","text");
                input(
                    out,
                    "Additional poison-only save modifier, not already included",
                    "other_bonus",
                    "0",
                    "number",
                );
                out.push_str("<button>Resolve poison stage</button></form>");
            }
        }
        out.push_str("</details>");
    }
}
