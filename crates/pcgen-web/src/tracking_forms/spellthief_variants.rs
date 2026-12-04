//! Spellthief Dragon 344/353 substitution and transferred spell energy forms.
use crate::forms::{begin, checked, input};
use crate::ui::escape;
use pcgen_engine::CharacterDraft;

pub(super) fn render_variants(out: &mut String, id: &str, d: &CharacterDraft) {
    render_eldritch_erosion_and_transfers(out, id, d);
    render_trickster_and_hamper(out, id, d);
    render_spellskill(out, id, d);
    render_cursed_blow(out, id, d);
    render_spelleater(out, id, d);
}

fn render_eldritch_erosion_and_transfers(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") > 0
        || d.level_in_class("Rogue") > 0
        || d.level_in_class("Ninja") > 0
        || d.level_in_class("Scout") > 0
        || !d
            .class_play
            .martial_stealth
            .eldritch_erosion_effects
            .is_empty()
    {
        out.push_str("<details><summary>Dragon 344: Eldritch Erosion</summary><p>Requires the acquired Dragon 344 feat and a queued qualifying precision attack. Sacrifice two remaining damage dice from the chosen ability and retain at least one. A successful attack reduces spell resistance by 5, minimum 1, for one minute. Further applications refresh the duration. This is separate from the Complete Scoundrel version.</p>");
        if let Some(declaration) = &d.class_play.martial_stealth.eldritch_erosion_attack {
            out.push_str(&format!(
                "<p>Declared against {} at second {}, using {:?}. {}</p>",
                escape(&declaration.target),
                declaration.declared,
                declaration.precision,
                escape(&declaration.source)
            ));
            begin(out, id, d.class_play.revision, "eldritch_erosion_clear");
            out.push_str("<button>Clear pending Eldritch Erosion</button></form>");
        } else {
            begin(out, id, d.class_play.revision, "eldritch_erosion_queue");
            input(
                out,
                "Precision attack target actor ID",
                "target",
                "",
                "text",
            );
            out.push_str("<label>Damage dice to sacrifice<select name=precision><option value=sneak_attack>Sneak Attack</option><option value=sudden_strike>Sudden Strike</option><option value=skirmish>Skirmish</option></select></label>");
            input(
                out,
                "Actual attack declaration source",
                "source",
                "",
                "text",
            );
            checked(
                out,
                "Declare before rolling the actual attack",
                "before_attack_roll",
                false,
            );
            out.push_str("<button>Declare Eldritch Erosion</button></form>");
        }
        for (target, effect) in d
            .class_play
            .martial_stealth
            .eldritch_erosion_effects
            .iter()
            .filter(|(_, effect)| effect.expires > d.class_play.scene.encounter.seconds)
        {
            out.push_str(&format!("<p>{}: spell resistance -5, minimum 1; {} seconds remain. Forgone {:?} dice {:?}. {}</p>",escape(target),effect.expires-d.class_play.scene.encounter.seconds,effect.precision,effect.forgone_dice,escape(&effect.source)));
        }
        out.push_str("<p>Payments mixing different precision abilities, ranged delivery and overlapping SR theft still require separate resolution.</p></details>");
    }
    if !d
        .class_play
        .combat
        .tactics
        .transferred_casting_levels
        .is_empty()
    {
        out.push_str("<details><summary>Transferred spell energy: casting levels</summary>");
        for (casting, record) in &d.class_play.combat.tactics.transferred_casting_levels {
            out.push_str(&format!("<p>{}: {} from {}, original caster level {}. {} used {} at second {}: casting baseline {}, final caster level {}. Converted to an own spell: {}.</p>",escape(casting),escape(&record.donor_spell),escape(&record.owner),record.donor_caster_level,escape(&record.actor),escape(&record.resource),record.seconds,record.base_caster_level,record.effective_caster_level,record.converted_own_spell));
            if let Some(hamper) = &record.hamper_magic {
                out.push_str(&format!(
                    "<p>Hamper Magic at casting: caster level -{}, expires at {}. {}</p>",
                    hamper.caster_level_reduction,
                    hamper.expires,
                    escape(&hamper.adjudication)
                ));
            }
        }
        out.push_str("</details>");
    }
}

fn render_trickster_and_hamper(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") > 0 {
        out.push_str("<details><summary>Spellthief magazine sources and implementation boundaries</summary><p>Magazine substitutions are optional replacements, not automatic errata. Source inclusion does not establish complete execution. Dragon 344 ambush feats remain separately selected feats with their own prerequisites and costs.</p>");
        for definition in pcgen_core::spelltheft::dragon_353_substitutions() {
            let pages = definition
                .printed_pages
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let selected = d.spellthief_substitutions.contains(&definition.option);
            out.push_str(&format!("<details><summary>{}: {}</summary><p><a href=\"{}\">Dragon #{}, {} — {}, printed pages {}</a></p><p>Replacement level: {}. {}</p><p>{}</p><p>Replaced features:</p><ul>",
            escape(definition.option.name()),if selected {"Selected"} else {"Not selected"},
            escape(&definition.source_url),definition.source_issue,
            escape(&definition.source_title),escape(&definition.source_author),
            escape(&pages),definition.selection_level,
            if selected {"This selection remains subject to its acquisition and compatibility rules."} else {"Reaching this level does not select the substitution."},
            escape(&definition.rule_summary)));
            for replaced in &definition.replaced_rules {
                out.push_str(&format!("<li>{}</li>", escape(replaced)));
            }
            out.push_str(
                "</ul><p>Implementation boundaries and unresolved source wording:</p><ul>",
            );
            for boundary in &definition.unresolved_rules {
                out.push_str(&format!("<li>{}</li>", escape(boundary)));
            }
            out.push_str("</ul></details>");
        }
        out.push_str("</details>");
        out.push_str("<details><summary>Dragon 353: Trickster</summary>");
        if d.spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
        {
            out.push_str("<p>Trickster selected: two fewer base skill points per Spellthief level, reduced class skills, no Spellthief Trapfinding, initial 1d6 Sneak Attack only, Bard daily/known spell capacities and combined lists. Other classes retain their own contributions.</p>");
        } else if d.total_level() == 1 && d.build_history.is_none() {
            begin(out, id, d.class_play.revision, "trickster_select");
            checked(out,"Replace skill points, listed class skills, Trapfinding, later Sneak Attack increases and casting progression before allocating skills or spells","replace_trickster_features",false);
            out.push_str("<button>Select Trickster at creation</button></form>");
        } else {
            out.push_str("<p>Historical or later multiclass Trickster acquisition requires advancement integration.</p>");
        }
        out.push_str("</details>");
    }
    if d.level_in_class("Spellthief") >= 3 {
        out.push_str("<details><summary>Dragon 353: Hamper Magic</summary>");
        if !d
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::HamperMagic)
        {
            begin(out, id, d.class_play.revision, "hamper_magic_select");
            checked(out,"Selected at Spellthief 3, replacing Steal Energy Resistance and level-5 Steal Spell-Like Ability","replace_at_three",false);
            out.push_str("<button>Select Hamper Magic</button></form>");
        } else {
            out.push_str("<p>Queue Sneak Attack first. Forgo distinct dice on the next qualifying weapon hit. Spell/SLA caster level reduction lasts one round per Spellthief level; a separate Will save governs supernatural use. Overlapping applications require external resolution.</p>");
            begin(out, id, d.class_play.revision, "hamper_magic_queue");
            input(out, "Target actor ID", "target", "", "text");
            input(
                out,
                "Sneak Attack dice forgone",
                "dice_forgone",
                "1",
                "number",
            );
            input(out, "Target Will d20", "will_die", "10", "number");
            out.push_str("<p>The target's registered Will defenses and current native modifiers are resolved on the hit; no separate save bonus is entered here.</p>");
            input(
                out,
                "External ability-type and SR adjudication",
                "adjudication",
                "",
                "text",
            );
            out.push_str("<button>Declare Hamper Magic</button></form>");
        }
        out.push_str("</details>");
    }
}

fn render_spellskill(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") >= 4 {
        use pcgen_core::spelltheft::{SpellskillPair, SpellthiefSubstitution};
        out.push_str("<details><summary>Dragon 353: Spellskill</summary>");
        if !d
            .spellthief_substitutions
            .contains(&SpellthiefSubstitution::Spellskill)
        {
            if d.spellthief_substitutions
                .contains(&SpellthiefSubstitution::Trickster)
            {
                out.push_str("<p>Spellskill conflicts with Trickster.</p>");
            } else {
                begin(out, id, d.class_play.revision, "spellskill_select");
                checked(out,"This character replaced native Spellthief casting with Spellskill at Spellthief level 4","replace_casting_at_four",false);
                out.push_str("<button>Select Spellskill</button></form>");
            }
        } else {
            let used = d
                .class_play
                .scene
                .resources
                .daily
                .get("spellskill")
                .copied()
                .unwrap_or(0);
            out.push_str(&format!("<p>Daily uses: {used}/{}. Enhancement +{}; duration {} minutes. Only one skill pair can be active. Stolen-spell casting remains available.</p>",d.level_in_class("Spellthief")/2,d.level_in_class("Spellthief")/3,d.level_in_class("Spellthief")));
            if let Some(effect) = d
                .class_play
                .martial_stealth
                .spellskill
                .as_ref()
                .filter(|effect| effect.expires > d.class_play.scene.encounter.seconds)
            {
                out.push_str(&format!(
                    "<p>{}: {}; enhancement +{}; {} seconds remaining. Action ruling: {:?}. {}</p>",
                    if effect.suppressed() {
                        "Suppressed"
                    } else {
                        "Active"
                    },
                    escape(&effect.pair.skills().join(" / ")),
                    effect.bonus,
                    effect.expires - d.class_play.scene.encounter.seconds,
                    effect.activation_action,
                    escape(&effect.activation_source)
                ));
                begin(out, id, d.class_play.revision, "spellskill_suppression");
                checked(
                    out,
                    "The current Spellskill effect is suppressed",
                    "spellskill_suppressed",
                    effect.suppressed(),
                );
                input(
                    out,
                    "Ruling and current cause of suppression or resumption",
                    "suppression_source",
                    "",
                    "text",
                );
                checked(
                    out,
                    "This change has actually occurred; the original duration continues",
                    "actual_spellskill_suppression",
                    false,
                );
                out.push_str("<button>Record Spellskill suppression change</button></form>");
                for change in &effect.suppression_changes {
                    out.push_str(&format!(
                        "<p>Second {}: {}. {}</p>",
                        change.seconds,
                        if change.suppressed {
                            "Suppressed"
                        } else {
                            "Resumed"
                        },
                        escape(&change.source)
                    ));
                }
            }
            begin(out, id, d.class_play.revision, "spellskill_activate");
            out.push_str("<label>Skill pair<select name=pair>");
            for (pair, key) in [
                (SpellskillPair::Stealth, "stealth"),
                (SpellskillPair::Mechanisms, "mechanisms"),
                (SpellskillPair::Observation, "observation"),
                (SpellskillPair::Acrobatics, "acrobatics"),
            ] {
                if d.level_in_class("Spellthief") >= pair.minimum_level() {
                    out.push_str(&format!(
                        "<option value={key}>{}</option>",
                        escape(&pair.skills().join(" / "))
                    ));
                }
            }
            out.push_str("</select></label>");
            out.push_str("<label>Action from your table's ruling<select name=activation_action><option value=externally_resolved>Already resolved separately</option><option value=free>Free action</option><option value=swift>Swift action</option><option value=immediate>Immediate action</option><option value=move>Move action</option><option value=standard>Standard action</option><option value=full_round>Full-round action</option></select></label><p>The article does not specify the activation action or ability type. Choosing an action spends it now; choose already resolved only if it has been handled separately.</p>");
            input(
                out,
                "Activation ruling and source",
                "activation_source",
                "",
                "text",
            );
            checked(out,"The actual activation circumstances, including interruptions and any required components, are resolved","actual_spellskill_context",false);
            out.push_str("<button>Activate Spellskill</button></form>");
        }
        out.push_str("</details>");
    }
}

fn render_cursed_blow(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") >= 5 {
        out.push_str("<details><summary>Dragon 353: Cursed Blow</summary>");
        if !d
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::CursedBlow)
        {
            begin(out, id, d.class_play.revision, "cursed_blow_select");
            checked(out,"Replace the level-5 Sneak Attack increase; later Spellthief Sneak Attack remains one die lower","replace_sneak_at_five",false);
            out.push_str("<button>Select Cursed Blow</button></form>");
        }
        out.push_str("<p>The printed successful-save penalty equals the failed-save penalty, and the level-7 duration example conflicts with the level-round rule. The native path uses the literal equal penalty and level-round duration with explicit adjudication. Domain-only/prepared metamagic payment and complete ability-type interactions remain incomplete.</p>");
        if d.class_play
            .martial_stealth
            .cursed_blow_opportunity
            .as_ref()
            .is_some_and(|event| {
                event.available_revision == d.class_play.revision
                    && event.seconds == d.class_play.scene.encounter.seconds
            })
        {
            begin(out, id, d.class_play.revision, "cursed_blow_complete");
            input(
                out,
                "Casting class paying the slot",
                "payment_class",
                "Spellthief",
                "text",
            );
            input(
                out,
                "Prepared spell to sacrifice (blank for spontaneous payment)",
                "prepared_spell",
                "",
                "text",
            );
            input(out, "Unspent slot level (1–4)", "slot_level", "1", "number");
            input(out, "Target Will d20", "will_die", "", "number");
            input(out,"Adjudication: printed save/duration policy, ability classification and free-action timing","adjudication","","text");
            out.push_str("<button>Spend slot and complete Cursed Blow</button></form>");
        }
        out.push_str("</details>");
    }
}

fn render_spelleater(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spellthief") >= 7 {
        let selected = d
            .spellthief_substitutions
            .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Spelleater);
        out.push_str("<details><summary>Dragon 353: Spelleater</summary>");
        if !selected {
            begin(out, id, d.class_play.revision, "spelleater_select");
            checked(
                out,
                "Replace Absorb Spell with Spelleater for this character configuration",
                "replace_absorb",
                false,
            );
            out.push_str("<button>Select Spelleater</button></form>");
        } else {
            out.push_str("<p>Absorb Spell is replaced. Consume stored spell/SLA energy to heal twice its level as a swift action. At level 12, level-5+ stolen spells can instead neutralize poison, remove diseases or resolve the supported Restoration recovery components below. Experience-level restoration remains incomplete.</p>");
            for (key, level, spell_like) in d
                .class_play
                .combat
                .tactics
                .stolen_spells
                .iter()
                .filter(|(_, stored)| stored.expires > d.class_play.scene.encounter.seconds)
                .map(|(key, stored)| (key, stored.spell.level, false))
                .chain(
                    d.class_play
                        .combat
                        .tactics
                        .stolen_spell_like
                        .iter()
                        .filter(|(_, stored)| stored.expires > d.class_play.scene.encounter.seconds)
                        .map(|(key, stored)| (key, stored.ability.spell_level, true)),
                )
            {
                begin(out, id, d.class_play.revision, "spelleater_heal");
                out.push_str(&format!(
                    "<input type=hidden name=stored_id value=\"{}\">",
                    escape(key)
                ));
                if spell_like {
                    out.push_str("<input type=hidden name=spell_like value=1>");
                }
                out.push_str(&format!(
                    "<button>Consume {} for {} HP (swift action)</button></form>",
                    escape(key),
                    u64::from(level) * 2
                ));
                if !spell_like && level >= 5 && d.level_in_class("Spellthief") >= 12 {
                    begin(out, id, d.class_play.revision, "spelleater_remedy");
                    out.push_str(&format!(
                        "<input type=hidden name=stored_id value=\"{}\">",
                        escape(key)
                    ));
                    out.push_str("<label>Self remedy<select name=remedy><option value=neutralize_poison>Neutralize current poison</option><option value=remove_disease>Remove diseases</option></select></label><button>Consume spell for remedy (swift action)</button></form>");
                    begin(out, id, d.class_play.revision, "spelleater_restoration");
                    out.push_str(&format!(
                        "<input type=hidden name=stored_id value=\"{}\">",
                        escape(key)
                    ));
                    out.push_str("<p>Restoration recovery components: registered spell/SLA ability penalties, all temporary ability damage, all drain from one selected ability, negative levels, fatigue and exhaustion. Historical experience-level recovery and unrecognized magical penalty sources are not automated.</p><label>Ability drain to restore<select name=drained_ability><option value=\"\">No permanent ability drain</option>");
                    for ability in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
                        out.push_str(&format!("<option>{ability}</option>"));
                    }
                    out.push_str("</select></label>");
                    checked(out,"Unrecognized magical ability penalties and experience-level recovery resolved separately or absent","other_components_resolved",false);
                    out.push_str("<button>Consume spell for Restoration recovery components (swift action)</button></form>");
                }
            }
        }
        out.push_str("</details>");
    }
}
