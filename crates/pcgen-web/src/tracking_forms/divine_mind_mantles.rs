//! Divine Mind mantle-specific aura action forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    render_attack_and_diplomacy(out, id, d);
    render_physical_sense_energy_force_healing(out, id, d);
    render_perception_and_time_mantle(out, id, d);
    render_knowledge_and_physical_checks(out, id, d);
    render_mindlink_death_planar(out, id, d);
}

fn render_attack_and_diplomacy(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(
        out,
        id,
        d.class_play.revision,
        "divine_mind_aura_suppression",
    );
    checked(out, "Aura is actually suppressed", "suppressed", false);
    input(
        out,
        "Suppression or restoration source",
        "source",
        "",
        "text",
    );
    out.push_str("<button>Record aura suppression state</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "divine_mind_ally_weapon_attack",
    );
    for (label, key, default, kind) in [
        ("Unique ally attack event", "event", "", "text"),
        (
            "Allied attacker actor ID (not self)",
            "attacker",
            "",
            "text",
        ),
        ("Defender actor ID", "target", "", "text"),
        ("Actual attack d20", "die", "", "number"),
        (
            "Complete attack bonus before aura adjustment",
            "attack_bonus",
            "",
            "number",
        ),
        (
            "Complete AC before aura adjustment",
            "armor_class",
            "",
            "number",
        ),
        (
            "Attack morale already included in attack bonus",
            "included_attack_morale",
            "0",
            "number",
        ),
        (
            "Highest other current attack morale",
            "other_attack_morale",
            "0",
            "number",
        ),
        (
            "Defense morale already included in AC",
            "included_defense_morale",
            "0",
            "number",
        ),
        (
            "Highest other current defense morale",
            "other_defense_morale",
            "0",
            "number",
        ),
        (
            "Damage morale already included, before critical multiplication",
            "included_damage_morale",
            "0",
            "number",
        ),
        (
            "Highest other current damage morale",
            "other_damage_morale",
            "0",
            "number",
        ),
        (
            "Actual confirmed critical multiplier (1 for ordinary hit)",
            "critical_multiplier",
            "1",
            "number",
        ),
        (
            "Actual attack, defense and morale provenance",
            "source",
            "",
            "text",
        ),
    ] {
        input(out, label, key, default, kind);
    }
    input(
        out,
        "Justice aura already included in complete attack bonus",
        "included_justice_bonus",
        "0",
        "number",
    );
    input(
        out,
        "Pain aura damage already included, before critical multiplication (0 or 1)",
        "included_pain_bonus",
        "0",
        "number",
    );
    out.push_str("<label>Weapon delivery<select name=weapon_source><option value=melee>Melee</option><option value=ranged>Ranged</option></select></label>");
    for (label, key) in [
        ("Bludgeoning", "bludgeoning"),
        ("Piercing", "piercing"),
        ("Slashing", "slashing"),
    ] {
        checked(out, label, key, false);
    }
    checked(out,"Actual action, reach, concealment, critical confirmation and complete morale provenance are resolved","actual_context",false);
    checked(
        out,
        "Actual wielded weapon, not natural or unarmed (eligible for Energy aura)",
        "wielded_weapon",
        false,
    );
    out.push_str(
        "<p>Later weapon damage inputs must exclude the separately saved Energy aura packet.</p>",
    );
    out.push_str("<p>On a hit, use the same event ID for reactions and damage. Enter complete damage including its originally included morale; the frozen replacement is applied once before DR.</p><button>Resolve allied weapon attack with current aura morale</button></form>");
    for (event, record) in &d.class_play.psionics.divine_mind_ally_attacks {
        if let Some((energy, amount)) = record.energy {
            out.push_str(&format!(
                "<p>{}: frozen Energy aura {:?} +{}, before energy defenses.</p>",
                escape(event),
                energy,
                amount
            ));
        }
        out.push_str(&format!(
            "<p>{}: {} vs {}; attack {} vs AC {}, hit {}; frozen damage adjustment {}. {}</p>",
            escape(event),
            escape(&record.attacker),
            escape(&record.target),
            record.attack_total,
            record.armor_class,
            record.hit,
            record.damage_adjustment,
            escape(&record.source)
        ));
    }
    begin(
        out,
        id,
        d.class_play.revision,
        "communication_rushed_diplomacy",
    );
    for (label, key, default, kind) in [
        ("Unique rushed interaction ID", "event", "", "text"),
        ("Registered interlocutor actor ID", "target", "", "text"),
        ("Diplomacy d20", "die", "", "number"),
        (
            "Interlocutor languages, comma-separated",
            "target_languages",
            "",
            "text",
        ),
        (
            "Actual conversation and renewed-attempt permission source",
            "source",
            "",
            "text",
        ),
    ] {
        input(out, label, key, default, kind);
    }
    out.push_str("<label>Actual initial attitude<select name=initial><option value=hostile>Hostile</option><option value=unfriendly>Unfriendly</option><option value=indifferent>Indifferent</option><option value=friendly>Friendly</option><option value=helpful>Helpful</option></select></label>");
    checked(
        out,
        "Both participants can actually hear this conversation",
        "audible",
        false,
    );
    checked(
        out,
        "The real interaction and any repeat-attempt permission are established",
        "actual_context",
        false,
    );
    out.push_str("<button>Spend full-round action on rushed Diplomacy</button></form>");
    for result in d.class_play.scene.rushed_diplomacy.values() {
        out.push_str(&format!(
            "<p>{}: Diplomacy {}, {:?} to {:?}. {}</p>",
            escape(&result.event),
            result.total,
            result.initial,
            result.result,
            escape(&result.source)
        ));
    }
}

fn render_physical_sense_energy_force_healing(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(out, id, d.class_play.revision, "physical_power_mantle");
    out.push_str("<label>Physical Power ability<select name=physical_ability><option value=strength>Strength</option><option value=dexterity>Dexterity</option><option value=constitution>Constitution</option></select></label>");
    input(
        out,
        "Actual free-action circumstances",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "Actual own-turn free action and psionic focus are available",
        "actual_action",
        false,
    );
    out.push_str("<button>Spend focus for one-round +2 ability bonus</button></form>");
    for effect in &d.class_play.psionics.physical_power_boosts {
        out.push_str(&format!("<p>Physical Power {} +2: {} through {}, before own turn {}; ended {:?}; actual HP contribution {}. {}</p>",effect.ability.key(),effect.started,effect.expires,effect.expires_before_turn,effect.ended,effect.hp_bonus,escape(&effect.source)));
    }
    if d.class_play.psionics.divine_mind_sense.is_none() {
        begin(out, id, d.class_play.revision, "divine_mind_sense");
        out.push_str("<label>Light and Darkness acquisition choice<select name=sense_choice><option value=low_light_vision>Low-light vision</option><option value=darkvision>Darkvision 60 feet</option><option value=double_low_light_vision>Double existing low-light vision (requires both senses)</option><option value=extend_darkvision>Extend existing darkvision 30 feet (requires both senses)</option></select></label>");
        input(
            out,
            "Actual mantle acquisition source",
            "source",
            "",
            "text",
        );
        out.push_str("<button>Record mantle sense choice</button></form>");
    }
    if let Some(record) = &d.class_play.psionics.divine_mind_sense {
        out.push_str(&format!("<p>Light and Darkness {:?}, selected at character level {}; baseline low-light multiplier {}, darkvision {} feet. {}</p>",record.choice,record.character_level,record.low_light_multiplier,record.darkvision_feet,escape(&record.source)));
        if let Some(acquisition) = &d.class_play.psionics.divine_mind_sense_acquisition {
            out.push_str(&format!("<p>Original Divine Mind mantle slot {}, patron {}, acquired at character level {}. {}</p>",acquisition.slot,escape(&acquisition.mantle.deity),acquisition.mantle.character_level,escape(&acquisition.mantle.source)));
        } else {
            out.push_str("<p>Legacy sense choice: original mantle acquisition provenance was not captured. No source has been reconstructed.</p>");
        }
    }
    begin(
        out,
        id,
        d.class_play.revision,
        "divine_mind_sense_visibility",
    );
    input(out, "Observed target actor ID", "target", "", "text");
    input(
        out,
        "Radial light source actor or object ID (blank for no light)",
        "light_source",
        "",
        "text",
    );
    input(
        out,
        "Bright radius for ordinary vision, feet",
        "bright",
        "0",
        "number",
    );
    input(
        out,
        "Shadowy outer radius for ordinary vision, feet",
        "shadowy",
        "0",
        "number",
    );
    checked(out, "Target is invisible", "invisible", false);
    checked(
        out,
        "Target is otherwise visible; hiding, light path and other obstructions are resolved",
        "otherwise_visible",
        false,
    );
    input(
        out,
        "Actual ordinary illumination and visibility source",
        "source",
        "",
        "text",
    );
    out.push_str("<p>For ordinary light only; magical darkness requires its specific effect rules. This observation reports illumination concealment without replacing an attack's concealment input.</p><button>Resolve mantle vision observation</button></form>");
    begin(out, id, d.class_play.revision, "energy_mantle_resistance");
    out.push_str("<label>Granting Energy mantle class<select name=energy_class><option value=\"\">Use the sole acquired source</option><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
    out.push_str("<label>Energy mantle resistance type<select name=energy_type><option value=acid>Acid</option><option value=cold>Cold</option><option value=electricity>Electricity</option><option value=fire>Fire</option><option value=sonic>Sonic</option></select></label>");
    input(out, "Actual mantle use source", "source", "", "text");
    checked(
        out,
        "Actual standard action and native focus are available",
        "actual_action",
        false,
    );
    out.push_str("<button>Spend focus and standard action for resistance</button></form>");
    for effect in &d.class_play.psionics.energy_mantle_resistance {
        out.push_str(&format!(
            "<p>Energy mantle {:?} resistance {}: {} through {}. {}</p>",
            effect.energy,
            effect.amount,
            effect.started,
            effect.expires,
            escape(&effect.source)
        ));
    }
    begin(out, id, d.class_play.revision, "divine_mind_force");
    input(out, "Actual Force aura action source", "source", "", "text");
    checked(
        out,
        "An actual move action and native focus are available",
        "actual_action",
        false,
    );
    out.push_str("<button>Spend move action and focus for Force aura</button></form>");
    for grant in &d.class_play.psionics.divine_mind_force_grants {
        out.push_str(&format!(
            "<p>Force grant at second {}, emitter turn {}. {}</p>",
            grant.seconds,
            grant.turn,
            escape(&grant.source)
        ));
        for (actor, used) in &grant.recipients {
            out.push_str(&format!(
                "<p>{}: next attack consumed at {:?}.</p>",
                escape(actor),
                used
            ));
        }
    }
    begin(out, id, d.class_play.revision, "divine_mind_aura_healing");
    out.push_str("<label>Healing aura<select name=healing_aura><option value=creation>Creation (constructs)</option><option value=natural_world>Natural World (animals, plants, fey)</option></select></label>");
    input(
        out,
        "Recipient actor ID, any allegiance",
        "target",
        "",
        "text",
    );
    input(
        out,
        "Continuous exposure began at actual second",
        "started",
        "",
        "number",
    );
    input(
        out,
        "Actual uninterrupted exposure and injury history source",
        "source",
        "",
        "text",
    );
    checked(out,"Eligibility and exposure remained continuous; no intervening injury, healing or change needs earlier event resolution","actual_continuous",false);
    out.push_str("<button>Resolve elapsed aura healing</button></form>");
    for record in &d.class_play.psionics.divine_mind_aura_healing {
        out.push_str(&format!(
            "<p>{:?}: {} settled {} through {}, {} one-point intervals. {}</p>",
            record.aura,
            escape(&record.target),
            record.started,
            record.through,
            record.points,
            escape(&record.source)
        ));
    }
}

fn render_perception_and_time_mantle(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(
        out,
        id,
        d.class_play.revision,
        "divine_mind_ally_perception",
    );
    for (label, key, default, kind) in [
        ("Unique perception check event", "event", "", "text"),
        ("Allied checking actor ID (not self)", "actor", "", "text"),
        ("Actual d20", "die", "", "number"),
        (
            "Complete current modifier before morale adjustment",
            "modifier",
            "",
            "number",
        ),
        (
            "Morale already included in modifier",
            "included_morale",
            "0",
            "number",
        ),
        (
            "Highest other current morale bonus",
            "other_morale",
            "0",
            "number",
        ),
        (
            "Actual fixed DC (optional; blank for initiative)",
            "dc",
            "",
            "number",
        ),
        ("Actual check and modifier source", "source", "", "text"),
    ] {
        input(out, label, key, default, kind);
    }
    out.push_str("<label>Check<select name=check_kind><option value=initiative>Initiative</option><option value=listen>Listen</option><option value=spot>Spot</option></select></label>");
    input(
        out,
        "Time-aura initiative bonus already included (0–2; zero for Listen/Spot)",
        "included_time_bonus",
        "0",
        "number",
    );
    checked(
        out,
        "This actual ordinary-sense check and all other modifier circumstances are resolved",
        "actual_context",
        false,
    );
    out.push_str("<button>Resolve allied perception check</button></form>");
    for (event, result) in &d.class_play.psionics.divine_mind_perception_checks {
        out.push_str(&format!(
            "<p>{}: {} {:?}, total {}, DC {:?}, passed {:?}; ordinary sensory failure {}. {}</p>",
            escape(event),
            escape(&result.actor),
            result.kind,
            result.total,
            result.dc,
            result.passed,
            result.sensory_failure,
            escape(&result.source)
        ));
    }
    begin(
        out,
        id,
        d.class_play.revision,
        "divine_mind_time_save_baseline",
    );
    input(out, "Registered recipient actor ID", "target", "", "text");
    input(
        out,
        "Time aura bonus already included in registered Reflex total (0 or 1)",
        "included",
        "0",
        "number",
    );
    input(out, "Actual complete-save provenance", "source", "", "text");
    checked(
        out,
        "This is the contribution in the currently registered complete Reflex total",
        "actual_total",
        false,
    );
    out.push_str("<button>Record Time-aura Reflex provenance</button></form>");
    begin(out, id, d.class_play.revision, "time_mantle_delay_weapon");
    input(
        out,
        "Current direct incoming weapon hit ID on self",
        "hit",
        "",
        "text",
    );
    input(
        out,
        "Actual unsuppressed damaging trigger source",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "Actual unsuppressed Time mantle and damaging attack trigger are confirmed",
        "actual_context",
        false,
    );
    out.push_str("<p>Requires native focus, a tracked immediate action, the unused daily ability, living self and no temporary HP at impact. Resolve the bound hit's original defenses and damage before advancing time.</p><button>Delay this weapon damage using Time mantle</button></form>");
    for (hit, record) in &d.class_play.psionics.time_mantle_damage {
        if let Some(declaration) = &record.deferred_survival {
            out.push_str(&format!("<p>Original survival declaration deferred with hit {} from second {}. Source {}. Original order {:?}; renew intact-body evidence and settlement ordering at the deadline. No survival use has been spent by deferring this choice.</p>",escape(hit),declaration.seconds,escape(&declaration.source),declaration.challenge_order));
        }
        out.push_str(&format!(
            "<p>Time delayed hit {}: activated {}, due {}, final damage {:?}, settled {:?}. {}</p>",
            escape(hit),
            record.activated,
            record.due,
            record.damage,
            record.resolved,
            escape(&record.source)
        ));
        if let Some(original) = &record.original_attack {
            out.push_str(&format!("<p>Original attack: {} against {}; registered {:?}. Original Knight {}, lawful {}, Fighting Challenge {}, Test of Mettle {}, prior Mettle reward {}.</p>",escape(&original.attacker),escape(&original.target),original.registered_seconds,original.knight_level,original.lawful_knight,original.fighting_challenge,original.test_of_mettle,original.mettle_reward_used));
        }
        if let Some(settlement) = &record.knight_settlement {
            out.push_str(&format!(
                "<p>Delayed Knight defeat: HP {} to {}, second {}, eligibility {:?}.</p>",
                settlement.before, settlement.after, settlement.seconds, settlement.status
            ));
            if let Some(context) = &settlement.context {
                out.push_str(&format!("<p>Settlement eligibility before challenge consequences: Knight {}, lawful {}, Fighting Challenge {}, Test of Mettle {}, prior Mettle reward {}.</p>",context.knight_level,context.lawful_knight,context.fighting_challenge,context.test_of_mettle,context.mettle_reward_used));
            }
            if let Some(resolution) = &settlement.resolution {
                out.push_str(&format!("<p>Resource-only {:?} ruling: uses lost {}, reward {}, second {}; source {}.</p>",resolution.choice,resolution.lost_uses,resolution.gained_use,resolution.seconds,escape(&resolution.source)));
            } else if settlement.status
                != pcgen_core::magic::TimeKnightSettlementStatus::MatchingContext
            {
                out.push_str("<p>Challenge resource loss/reward remains unresolved. Applied HP damage is already settled and must not be replayed to resolve this source interaction.</p>");
            }
            if settlement.status == pcgen_core::magic::TimeKnightSettlementStatus::ChangedContext
                && settlement.resolution.is_none()
                && settlement.seconds == d.class_play.scene.encounter.seconds
            {
                begin(out, id, d.class_play.revision, "time_knight_reconcile");
                input(out, "Delayed hit ID", "hit", hit, "text");
                input(
                    out,
                    "Eligibility ruling: impact or settlement",
                    "choice",
                    "",
                    "text",
                );
                input(
                    out,
                    "Actual source for the timing ruling",
                    "source",
                    "",
                    "text",
                );
                checked(
                    out,
                    "This timing interpretation was actually adjudicated",
                    "actual_ruling",
                    false,
                );
                out.push_str("<button>Settle challenge resources only</button></form>");
            }
        }
        if record.damage.is_some() && record.resolved.is_none() {
            if d.level_in_class("Knight") >= 20
                && record.due == d.class_play.scene.encounter.seconds
            {
                begin(out, id, d.class_play.revision, "loyal_death_time");
                input(out, "Original delayed hit", "hit", hit, "text");
                input(
                    out,
                    "Actual intact-body survival source",
                    "source",
                    "",
                    "text",
                );
                checked(
                    out,
                    "Body actually intact at delayed injury",
                    "body_intact",
                    false,
                );
                out.push_str("<button>Declare Loyal Beyond Death for due damage</button></form>");
            }
            begin(out, id, d.class_play.revision, "time_mantle_damage_resolve");
            out.push_str(&format!(
                "<input type=hidden name=hit value=\"{}\">",
                escape(hit)
            ));
            out.push_str("<button>Apply due frozen damage once</button></form>");
        }
    }
}

fn render_knowledge_and_physical_checks(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(
        out,
        id,
        d.class_play.revision,
        "divine_mind_source_alignment",
    );
    input(
        out,
        "Actual source creature actor ID (not self)",
        "actor",
        "",
        "text",
    );
    input(
        out,
        "Actual source creature alignment",
        "alignment",
        "",
        "text",
    );
    input(out, "Alignment evidence", "source", "", "text");
    checked(
        out,
        "This is the actual source creature's current alignment",
        "actual",
        false,
    );
    out.push_str("<button>Record source alignment for Law/Chaos saves</button></form>");
    begin(
        out,
        id,
        d.class_play.revision,
        "divine_mind_resistance_baseline",
    );
    input(out, "Recipient actor ID", "target", "", "text");
    for (label, key) in [
        ("Resistance already included in Fortitude", "fortitude"),
        ("Resistance already included in Reflex", "reflex"),
        ("Resistance already included in Will", "will"),
    ] {
        input(out, label, key, "0", "number");
    }
    input(
        out,
        "Actual complete-save resistance provenance",
        "source",
        "",
        "text",
    );
    checked(
        out,
        "Entered complete saves exclude conditional Law/Chaos aura bonuses",
        "conditional_excluded",
        false,
    );
    out.push_str("<button>Record included resistance components</button></form>");
    begin(out, id, d.class_play.revision, "divine_mind_knowledge");
    for (label, key, default, kind) in [
        (
            "Stable actual lore-question identity",
            "question",
            "",
            "text",
        ),
        ("Checking actor ID (self or ally)", "actor", "self", "text"),
        ("Native Knowledge subskill name", "skill", "", "text"),
        ("Actual d20", "die", "", "number"),
        ("Actual question DC", "dc", "10", "number"),
        (
            "Ally's actual skill ranks (self uses native ranks)",
            "actual_ranks",
            "0",
            "number",
        ),
        (
            "Ally's complete modifier (self uses native calculation)",
            "modifier",
            "0",
            "number",
        ),
        (
            "This Knowledge aura already included in ally modifier",
            "included_aura",
            "0",
            "number",
        ),
        (
            "Question, DC and actual modifier provenance",
            "source",
            "",
            "text",
        ),
    ] {
        input(out, label, key, default, kind);
    }
    checked(
        out,
        "Spend self Knowledge mantle focus for +5 on this one check (loses focused training)",
        "spend_knowledge_focus",
        false,
    );
    crate::fate_granted_forms::knowledge_choice(out);
    checked(out,"Question identity, DC, actual ally ranks/modifiers and ordinary check circumstances are confirmed","actual_context",false);
    out.push_str("<p>Untrained checks cannot attempt DC above 10 unless self retains the focused Knowledge mantle training grant. Spending focus removes that training benefit; the +5 does not grant ranks. The aura alone does not grant training. A recorded question cannot be retried by the same creature in the same field; use stable actual question identities.</p><button>Resolve Knowledge question</button></form>");
    for result in d.class_play.psionics.divine_mind_knowledge_checks.values() {
        out.push_str(&format!(
            "<p>{}: {} {}, total {} vs DC {}, passed {}. {}</p>",
            escape(&result.question),
            escape(&result.actor),
            escape(&result.skill),
            result.total,
            result.dc,
            result.passed,
            escape(&result.source)
        ));
    }
    begin(
        out,
        id,
        d.class_play.revision,
        "divine_mind_deception_feint",
    );
    input(
        out,
        "Feint action: standard, move or swift (blank uses fastest granted)",
        "feint_action",
        "",
        "text",
    );
    input(out, "Target actor ID", "target", "", "text");
    input(out, "Bluff d20", "die", "", "number");
    input(out, "Target Sense Motive d20", "opposed_die", "", "number");
    checked(
        out,
        "Spend native psionic focus to feint as a move action",
        "spend_focus",
        false,
    );
    input(out, "Actual feint context source", "source", "", "text");
    checked(
        out,
        "Actual target defenses, skill circumstances and action availability are established",
        "actual_context",
        false,
    );
    out.push_str("<button>Resolve Deception-aura feint</button></form>");
    begin(out, id, d.class_play.revision, "physical_power_check");
    for (label, key, default, kind) in [
        ("Unique actual opposed event", "event", "", "text"),
        ("Checking actor ID", "actor", "self", "text"),
        ("Opponent actor ID", "opponent", "", "text"),
        ("Actual d20", "die", "", "number"),
        ("Opponent d20", "opposed_die", "", "number"),
        ("Complete check modifier", "modifier", "0", "number"),
        (
            "Complete opponent modifier",
            "opposing_modifier",
            "0",
            "number",
        ),
        (
            "Physical Power already included",
            "included_aura",
            "0",
            "number",
        ),
        (
            "Actual Strength score (opposed Strength ties)",
            "strength",
            "10",
            "number",
        ),
        (
            "Opponent Strength score",
            "opposing_strength",
            "10",
            "number",
        ),
        ("Actual check and physical context", "source", "", "text"),
    ] {
        input(out, label, key, default, kind);
    }
    checked(
        out,
        "This is an opposed Strength check to resist a bull rush",
        "resist_bull_rush",
        false,
    );
    input(
        out,
        "Elements earth bonus already included (0 or 4)",
        "included_earth",
        "0",
        "number",
    );
    checked(
        out,
        "Use Escape Artist against grapple (not a grapple/Strength check)",
        "escape_artist",
        false,
    );
    checked(
        out,
        "Spend self Freedom mantle focus on this actual grapple resistance/escape roll",
        "spend_freedom_focus",
        false,
    );
    out.push_str("<label>Freedom source (focus expenditure only)<select name=freedom_class><option value=\"\">Use the sole acquired source</option><option value=Ardent>Ardent</option><option value=\"Divine Mind\">Divine Mind</option></select></label>");
    checked(out,"Spend self's standard action to break a pin sourced to the opponent actor ID; success still leaves self grappling","execute_pin_escape",false);
    out.push_str("<p>Native pin escape derives self's Escape Artist total from the character, including armor check penalty and current Freedom once. The entered own modifier and included Freedom are used only in check-only mode. The opponent's complete grapple modifier still requires actual source evidence.</p>");
    checked(
        out,
        "This check resists or escapes a grapple",
        "resist_or_escape",
        false,
    );
    input(
        out,
        "Freedom bonus already included (grapple resistance/escape or Escape Artist)",
        "included_freedom",
        "0",
        "number",
    );
    checked(
        out,
        "This is a grapple check (otherwise opposed Strength)",
        "grapple",
        false,
    );
    checked(
        out,
        "Physical prerequisites, action availability and current complete modifiers are resolved",
        "actual_context",
        false,
    );
    out.push_str("<button>Resolve opposed Physical Power check</button></form>");
}

fn render_mindlink_death_planar(out: &mut String, id: &str, d: &CharacterDraft) {
    begin(out, id, d.class_play.revision, "aura_mindlink_exchange");
    for (label, key) in [
        ("Unique in-game exchange ID", "event"),
        ("Sender actor ID", "sender"),
        ("Recipient actor ID", "recipient"),
        ("Actual in-game telepathic message", "message"),
        ("Actual exchange source", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(
        out,
        "This communication actually occurs between the in-game participants",
        "actual_exchange",
        false,
    );
    out.push_str("<button>Record in-game mindlink exchange</button></form>");
    for (event, exchange) in &d.class_play.psionics.aura_mindlink_exchanges {
        out.push_str(&format!(
            "<p>{}: {} to {} at {}: {}. {}</p>",
            escape(event),
            escape(&exchange.sender),
            escape(&exchange.recipient),
            exchange.seconds,
            escape(&exchange.message),
            escape(&exchange.source)
        ));
    }
    begin(out, id, d.class_play.revision, "death_aura_observe");
    for (label, key) in [
        ("Unique actual observation", "event"),
        ("Observer actor ID", "observer"),
        ("Known target creature actor ID", "target"),
        ("Actual observation and underlying body/HP source", "source"),
    ] {
        input(out, label, key, "", "text");
    }
    checked(
        out,
        "This is an actual known registered target; observation circumstances are established",
        "actual_target",
        false,
    );
    out.push_str("<button>Observe creature state through Death aura</button></form>");
    for (event, result) in &d.class_play.psionics.death_aura_observations {
        out.push_str(&format!(
            "<p>{}: {} observes {} at {}: {}. {}</p>",
            escape(event),
            escape(&result.observer),
            escape(&result.target),
            result.seconds,
            escape(&result.condition),
            escape(&result.source)
        ));
    }
    begin(out, id, d.class_play.revision, "planar_aura_pinpoint");
    input(out, "Unique actual scan event", "event", "", "text");
    input(out, "Actual creature actor ID", "target", "", "text");
    input(out, "Actual creature and scan source", "source", "", "text");
    checked(
        out,
        "This is an actual registered creature in the scene",
        "actual_creature",
        false,
    );
    out.push_str("<button>Pinpoint outsider or extraplanar creature</button></form>");
    for (event, result) in &d.class_play.psionics.planar_aura_locations {
        out.push_str(&format!(
            "<p>{}: {} at ({}, {}) at second {}. {}</p>",
            escape(event),
            escape(&result.target),
            result.x,
            result.y,
            result.seconds,
            escape(&result.source)
        ));
    }
}
