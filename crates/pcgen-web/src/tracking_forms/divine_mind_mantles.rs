//! Divine Mind mantle-specific aura action forms.
use crate::form_spec::{
    FieldBuilder, FieldDef as F, FormCtx, FormSpec, StatusList, ENERGY_OPTIONS,
};
use pcgen_engine::CharacterDraft;

const WEAPON_SOURCES: &[(&str, &str)] = &[("melee", "Melee"), ("ranged", "Ranged")];
const INITIAL_ATTITUDES: &[(&str, &str)] = &[
    ("hostile", "Hostile"),
    ("unfriendly", "Unfriendly"),
    ("indifferent", "Indifferent"),
    ("friendly", "Friendly"),
    ("helpful", "Helpful"),
];
const PHYSICAL_ABILITIES: &[(&str, &str)] = &[
    ("strength", "Strength"),
    ("dexterity", "Dexterity"),
    ("constitution", "Constitution"),
];
const SENSE_CHOICES: &[(&str, &str)] = &[
    ("low_light_vision", "Low-light vision"),
    ("darkvision", "Darkvision 60 feet"),
    (
        "double_low_light_vision",
        "Double existing low-light vision (requires both senses)",
    ),
    (
        "extend_darkvision",
        "Extend existing darkvision 30 feet (requires both senses)",
    ),
];
const MANTLE_CLASSES: &[(&str, &str)] = &[
    ("", "Use the sole acquired source"),
    ("Ardent", "Ardent"),
    ("Divine Mind", "Divine Mind"),
];
const HEALING_AURAS: &[(&str, &str)] = &[
    ("creation", "Creation (constructs)"),
    ("natural_world", "Natural World (animals, plants, fey)"),
];
const PERCEPTION_CHECKS: &[(&str, &str)] = &[
    ("initiative", "Initiative"),
    ("listen", "Listen"),
    ("spot", "Spot"),
];

pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    let mut ui = FormCtx::new(out, id, d.class_play.revision);
    render_aura_suppression_and_ally_attack(&mut ui, d);
    render_rushed_diplomacy(&mut ui, d);
    render_physical_power_and_sense(&mut ui, d);
    render_energy_force_and_healing(&mut ui, d);
    render_ally_perception(&mut ui, d);
    render_time_mantle(&mut ui, d);
    render_alignment_resistance_and_knowledge(&mut ui, d);
    render_deception_and_physical_checks(&mut ui);
    render_mindlink_death_planar(&mut ui, d);
}

fn render_aura_suppression_and_ally_attack(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "divine_mind_aura_suppression",
        "Record aura suppression state",
        &[
            F::Check("Aura is actually suppressed", "suppressed"),
            F::Text("Suppression or restoration source", "source"),
        ],
    );
    ui.form(
        FormSpec::new(
            "divine_mind_ally_weapon_attack",
            "Resolve allied weapon attack with current aura morale",
        )
        .defs(&[
            F::Text("Unique ally attack event", "event"),
            F::Text("Allied attacker actor ID (not self)", "attacker"),
            F::Text("Defender actor ID", "target"),
            F::Num("Actual attack d20", "die"),
            F::Num("Complete attack bonus before aura adjustment", "attack_bonus"),
            F::Num("Complete AC before aura adjustment", "armor_class"),
            F::NumVal(
                "Attack morale already included in attack bonus",
                "included_attack_morale",
                "0",
            ),
            F::NumVal("Highest other current attack morale", "other_attack_morale", "0"),
            F::NumVal(
                "Defense morale already included in AC",
                "included_defense_morale",
                "0",
            ),
            F::NumVal(
                "Highest other current defense morale",
                "other_defense_morale",
                "0",
            ),
            F::NumVal(
                "Damage morale already included, before critical multiplication",
                "included_damage_morale",
                "0",
            ),
            F::NumVal("Highest other current damage morale", "other_damage_morale", "0"),
            F::NumVal(
                "Actual confirmed critical multiplier (1 for ordinary hit)",
                "critical_multiplier",
                "1",
            ),
            F::Text("Actual attack, defense and morale provenance", "source"),
            F::NumVal(
                "Justice aura already included in complete attack bonus",
                "included_justice_bonus",
                "0",
            ),
            F::NumVal(
                "Pain aura damage already included, before critical multiplication (0 or 1)",
                "included_pain_bonus",
                "0",
            ),
            F::Sel("Weapon delivery", "weapon_source", WEAPON_SOURCES),
            F::Check("Bludgeoning", "bludgeoning"),
            F::Check("Piercing", "piercing"),
            F::Check("Slashing", "slashing"),
            F::Check(
                "Actual action, reach, concealment, critical confirmation and complete morale provenance are resolved",
                "actual_context",
            ),
            F::Check(
                "Actual wielded weapon, not natural or unarmed (eligible for Energy aura)",
                "wielded_weapon",
            ),
            F::Note(
                "Later weapon damage inputs must exclude the separately saved Energy aura packet.",
            ),
        ])
        .footer(
            "On a hit, use the same event ID for reactions and damage. Enter complete damage including its originally included morale; the frozen replacement is applied once before DR.",
        ),
    );
    let mut attacks = StatusList::new();
    for (event, record) in &d.class_play.psionics.divine_mind_ally_attacks {
        if let Some((energy, amount)) = record.energy {
            attacks.push_item(format!(
                "{event}: frozen Energy aura {energy:?} +{amount}, before energy defenses."
            ));
        }
        attacks.push_item(format!(
            "{event}: {} vs {}; attack {} vs AC {}, hit {}; frozen damage adjustment {}. {}",
            record.attacker,
            record.target,
            record.attack_total,
            record.armor_class,
            record.hit,
            record.damage_adjustment,
            record.source
        ));
    }
    attacks.render_paragraphs(ui.out);
}

fn render_rushed_diplomacy(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "communication_rushed_diplomacy",
        "Spend full-round action on rushed Diplomacy",
        &[
            F::Text("Unique rushed interaction ID", "event"),
            F::Text("Registered interlocutor actor ID", "target"),
            F::Num("Diplomacy d20", "die"),
            F::Text(
                "Interlocutor languages, comma-separated",
                "target_languages",
            ),
            F::Text(
                "Actual conversation and renewed-attempt permission source",
                "source",
            ),
            F::Sel("Actual initial attitude", "initial", INITIAL_ATTITUDES),
            F::Check(
                "Both participants can actually hear this conversation",
                "audible",
            ),
            F::Check(
                "The real interaction and any repeat-attempt permission are established",
                "actual_context",
            ),
        ],
    );
    ui.status_items(d.class_play.scene.rushed_diplomacy.values().map(|result| {
        format!(
            "{}: Diplomacy {}, {:?} to {:?}. {}",
            result.event, result.total, result.initial, result.result, result.source
        )
    }));
}

fn render_physical_power_and_sense(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "physical_power_mantle",
        "Spend focus for one-round +2 ability bonus",
        &[
            F::Sel(
                "Physical Power ability",
                "physical_ability",
                PHYSICAL_ABILITIES,
            ),
            F::Text("Actual free-action circumstances", "source"),
            F::Check(
                "Actual own-turn free action and psionic focus are available",
                "actual_action",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .psionics
            .physical_power_boosts
            .iter()
            .map(|effect| {
                format!(
                    "Physical Power {} +2: {} through {}, before own turn {}; ended {:?}; actual HP contribution {}. {}",
                    effect.ability.key(),
                    effect.started,
                    effect.expires,
                    effect.expires_before_turn,
                    effect.ended,
                    effect.hp_bonus,
                    effect.source
                )
            }),
    );
    if d.class_play.psionics.divine_mind_sense.is_none() {
        ui.form_defs(
            "divine_mind_sense",
            "Record mantle sense choice",
            &[
                F::Sel(
                    "Light and Darkness acquisition choice",
                    "sense_choice",
                    SENSE_CHOICES,
                ),
                F::Text("Actual mantle acquisition source", "source"),
            ],
        );
    }
    if let Some(record) = &d.class_play.psionics.divine_mind_sense {
        ui.p(format!(
            "Light and Darkness {:?}, selected at character level {}; baseline low-light multiplier {}, darkvision {} feet. {}",
            record.choice,
            record.character_level,
            record.low_light_multiplier,
            record.darkvision_feet,
            record.source
        ));
        if let Some(acquisition) = &d.class_play.psionics.divine_mind_sense_acquisition {
            ui.p(format!(
                "Original Divine Mind mantle slot {}, patron {}, acquired at character level {}. {}",
                acquisition.slot,
                acquisition.mantle.deity,
                acquisition.mantle.character_level,
                acquisition.mantle.source
            ));
        } else {
            ui.p(
                "Legacy sense choice: original mantle acquisition provenance was not captured. No source has been reconstructed.",
            );
        }
    }
    ui.form(
        FormSpec::new(
            "divine_mind_sense_visibility",
            "Resolve mantle vision observation",
        )
        .defs(&[
            F::Text("Observed target actor ID", "target"),
            F::Text(
                "Radial light source actor or object ID (blank for no light)",
                "light_source",
            ),
            F::NumVal("Bright radius for ordinary vision, feet", "bright", "0"),
            F::NumVal(
                "Shadowy outer radius for ordinary vision, feet",
                "shadowy",
                "0",
            ),
            F::Check("Target is invisible", "invisible"),
            F::Check(
                "Target is otherwise visible; hiding, light path and other obstructions are resolved",
                "otherwise_visible",
            ),
            F::Text(
                "Actual ordinary illumination and visibility source",
                "source",
            ),
        ])
        .footer(
            "For ordinary light only; magical darkness requires its specific effect rules. This observation reports illumination concealment without replacing an attack's concealment input.",
        ),
    );
}

fn render_energy_force_and_healing(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "energy_mantle_resistance",
        "Spend focus and standard action for resistance",
        &[
            F::Sel(
                "Granting Energy mantle class",
                "energy_class",
                MANTLE_CLASSES,
            ),
            F::Sel(
                "Energy mantle resistance type",
                "energy_type",
                ENERGY_OPTIONS,
            ),
            F::Text("Actual mantle use source", "source"),
            F::Check(
                "Actual standard action and native focus are available",
                "actual_action",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .psionics
            .energy_mantle_resistance
            .iter()
            .map(|effect| {
                format!(
                    "Energy mantle {:?} resistance {}: {} through {}. {}",
                    effect.energy, effect.amount, effect.started, effect.expires, effect.source
                )
            }),
    );
    ui.form_defs(
        "divine_mind_force",
        "Spend move action and focus for Force aura",
        &[
            F::Text("Actual Force aura action source", "source"),
            F::Check(
                "An actual move action and native focus are available",
                "actual_action",
            ),
        ],
    );
    let mut grants = StatusList::new();
    for grant in &d.class_play.psionics.divine_mind_force_grants {
        grants.push_item(format!(
            "Force grant at second {}, emitter turn {}. {}",
            grant.seconds, grant.turn, grant.source
        ));
        for (actor, used) in &grant.recipients {
            grants.push_item(format!("{actor}: next attack consumed at {used:?}."));
        }
    }
    grants.render_paragraphs(ui.out);
    ui.form_defs(
        "divine_mind_aura_healing",
        "Resolve elapsed aura healing",
        &[
            F::Sel("Healing aura", "healing_aura", HEALING_AURAS),
            F::Text("Recipient actor ID, any allegiance", "target"),
            F::Num("Continuous exposure began at actual second", "started"),
            F::Text(
                "Actual uninterrupted exposure and injury history source",
                "source",
            ),
            F::Check(
                "Eligibility and exposure remained continuous; no intervening injury, healing or change needs earlier event resolution",
                "actual_continuous",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .psionics
            .divine_mind_aura_healing
            .iter()
            .map(|record| {
                format!(
                    "{:?}: {} settled {} through {}, {} one-point intervals. {}",
                    record.aura,
                    record.target,
                    record.started,
                    record.through,
                    record.points,
                    record.source
                )
            }),
    );
}

fn render_ally_perception(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "divine_mind_ally_perception",
        "Resolve allied perception check",
        &[
            F::Text("Unique perception check event", "event"),
            F::Text("Allied checking actor ID (not self)", "actor"),
            F::Num("Actual d20", "die"),
            F::Num("Complete current modifier before morale adjustment", "modifier"),
            F::NumVal("Morale already included in modifier", "included_morale", "0"),
            F::NumVal("Highest other current morale bonus", "other_morale", "0"),
            F::Num("Actual fixed DC (optional; blank for initiative)", "dc"),
            F::Text("Actual check and modifier source", "source"),
            F::Sel("Check", "check_kind", PERCEPTION_CHECKS),
            F::NumVal(
                "Time-aura initiative bonus already included (0–2; zero for Listen/Spot)",
                "included_time_bonus",
                "0",
            ),
            F::Check(
                "This actual ordinary-sense check and all other modifier circumstances are resolved",
                "actual_context",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .psionics
            .divine_mind_perception_checks
            .iter()
            .map(|(event, result)| {
                format!(
                    "{event}: {} {:?}, total {}, DC {:?}, passed {:?}; ordinary sensory failure {}. {}",
                    result.actor,
                    result.kind,
                    result.total,
                    result.dc,
                    result.passed,
                    result.sensory_failure,
                    result.source
                )
            }),
    );
}

fn render_time_mantle(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "divine_mind_time_save_baseline",
        "Record Time-aura Reflex provenance",
        &[
            F::Text("Registered recipient actor ID", "target"),
            F::NumVal(
                "Time aura bonus already included in registered Reflex total (0 or 1)",
                "included",
                "0",
            ),
            F::Text("Actual complete-save provenance", "source"),
            F::Check(
                "This is the contribution in the currently registered complete Reflex total",
                "actual_total",
            ),
        ],
    );
    ui.form(
        FormSpec::new(
            "time_mantle_delay_weapon",
            "Delay this weapon damage using Time mantle",
        )
        .defs(&[
            F::Text("Current direct incoming weapon hit ID on self", "hit"),
            F::Text("Actual unsuppressed damaging trigger source", "source"),
            F::Check(
                "Actual unsuppressed Time mantle and damaging attack trigger are confirmed",
                "actual_context",
            ),
        ])
        .footer(
            "Requires native focus, a tracked immediate action, the unused daily ability, living self and no temporary HP at impact. Resolve the bound hit's original defenses and damage before advancing time.",
        ),
    );
    for (hit, record) in &d.class_play.psionics.time_mantle_damage {
        render_time_mantle_record(ui, d, hit, record);
    }
}

fn render_time_mantle_record(
    ui: &mut FormCtx,
    d: &CharacterDraft,
    hit: &str,
    record: &pcgen_core::magic::TimeMantleDelayedDamage,
) {
    if let Some(declaration) = &record.deferred_survival {
        ui.p(format!(
            "Original survival declaration deferred with hit {hit} from second {}. Source {}. Original order {:?}; renew intact-body evidence and settlement ordering at the deadline. No survival use has been spent by deferring this choice.",
            declaration.seconds, declaration.source, declaration.challenge_order
        ));
    }
    ui.p(format!(
        "Time delayed hit {hit}: activated {}, due {}, final damage {:?}, settled {:?}. {}",
        record.activated, record.due, record.damage, record.resolved, record.source
    ));
    if let Some(original) = &record.original_attack {
        ui.p(format!(
            "Original attack: {} against {}; registered {:?}. Original Knight {}, lawful {}, Fighting Challenge {}, Test of Mettle {}, prior Mettle reward {}.",
            original.attacker,
            original.target,
            original.registered_seconds,
            original.knight_level,
            original.lawful_knight,
            original.fighting_challenge,
            original.test_of_mettle,
            original.mettle_reward_used
        ));
    }
    if let Some(settlement) = &record.knight_settlement {
        ui.p(format!(
            "Delayed Knight defeat: HP {} to {}, second {}, eligibility {:?}.",
            settlement.before, settlement.after, settlement.seconds, settlement.status
        ));
        if let Some(context) = &settlement.context {
            ui.p(format!(
                "Settlement eligibility before challenge consequences: Knight {}, lawful {}, Fighting Challenge {}, Test of Mettle {}, prior Mettle reward {}.",
                context.knight_level,
                context.lawful_knight,
                context.fighting_challenge,
                context.test_of_mettle,
                context.mettle_reward_used
            ));
        }
        if let Some(resolution) = &settlement.resolution {
            ui.p(format!(
                "Resource-only {:?} ruling: uses lost {}, reward {}, second {}; source {}.",
                resolution.choice,
                resolution.lost_uses,
                resolution.gained_use,
                resolution.seconds,
                resolution.source
            ));
        } else if settlement.status
            != pcgen_core::magic::TimeKnightSettlementStatus::MatchingContext
        {
            ui.p(
                "Challenge resource loss/reward remains unresolved. Applied HP damage is already settled and must not be replayed to resolve this source interaction.",
            );
        }
        if settlement.status == pcgen_core::magic::TimeKnightSettlementStatus::ChangedContext
            && settlement.resolution.is_none()
            && settlement.seconds == d.class_play.scene.encounter.seconds
        {
            ui.form(
                FormSpec::new("time_knight_reconcile", "Settle challenge resources only")
                    .text("Delayed hit ID", "hit", hit)
                    .defs(&[
                        F::Text("Eligibility ruling: impact or settlement", "choice"),
                        F::Text("Actual source for the timing ruling", "source"),
                        F::Check(
                            "This timing interpretation was actually adjudicated",
                            "actual_ruling",
                        ),
                    ]),
            );
        }
    }
    if record.damage.is_some() && record.resolved.is_none() {
        if d.level_in_class("Knight") >= 20 && record.due == d.class_play.scene.encounter.seconds {
            ui.form(
                FormSpec::new(
                    "loyal_death_time",
                    "Declare Loyal Beyond Death for due damage",
                )
                .text("Original delayed hit", "hit", hit)
                .defs(&[
                    F::Text("Actual intact-body survival source", "source"),
                    F::Check("Body actually intact at delayed injury", "body_intact"),
                ]),
            );
        }
        ui.action_hidden(
            "time_mantle_damage_resolve",
            "Apply due frozen damage once",
            &[("hit", hit)],
        );
    }
}

fn render_alignment_resistance_and_knowledge(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "divine_mind_source_alignment",
        "Record source alignment for Law/Chaos saves",
        &[
            F::Text("Actual source creature actor ID (not self)", "actor"),
            F::Text("Actual source creature alignment", "alignment"),
            F::Text("Alignment evidence", "source"),
            F::Check(
                "This is the actual source creature's current alignment",
                "actual",
            ),
        ],
    );
    ui.form_defs(
        "divine_mind_resistance_baseline",
        "Record included resistance components",
        &[
            F::Text("Recipient actor ID", "target"),
            F::NumVal("Resistance already included in Fortitude", "fortitude", "0"),
            F::NumVal("Resistance already included in Reflex", "reflex", "0"),
            F::NumVal("Resistance already included in Will", "will", "0"),
            F::Text("Actual complete-save resistance provenance", "source"),
            F::Check(
                "Entered complete saves exclude conditional Law/Chaos aura bonuses",
                "conditional_excluded",
            ),
        ],
    );
    ui.form(
        FormSpec::new("divine_mind_knowledge", "Resolve Knowledge question")
            .defs(&[
                F::Text("Stable actual lore-question identity", "question"),
                F::TextVal("Checking actor ID (self or ally)", "actor", "self"),
                F::Text("Native Knowledge subskill name", "skill"),
                F::Num("Actual d20", "die"),
                F::NumVal("Actual question DC", "dc", "10"),
                F::NumVal(
                    "Ally's actual skill ranks (self uses native ranks)",
                    "actual_ranks",
                    "0",
                ),
                F::NumVal(
                    "Ally's complete modifier (self uses native calculation)",
                    "modifier",
                    "0",
                ),
                F::NumVal(
                    "This Knowledge aura already included in ally modifier",
                    "included_aura",
                    "0",
                ),
                F::Text("Question, DC and actual modifier provenance", "source"),
                F::Check(
                    "Spend self Knowledge mantle focus for +5 on this one check (loses focused training)",
                    "spend_knowledge_focus",
                ),
            ])
            .custom(crate::fate_granted_forms::knowledge_choice)
            .check(
                "Question identity, DC, actual ally ranks/modifiers and ordinary check circumstances are confirmed",
                "actual_context",
            )
            .footer(
                "Untrained checks cannot attempt DC above 10 unless self retains the focused Knowledge mantle training grant. Spending focus removes that training benefit; the +5 does not grant ranks. The aura alone does not grant training. A recorded question cannot be retried by the same creature in the same field; use stable actual question identities.",
            ),
    );
    ui.status_items(
        d.class_play
            .psionics
            .divine_mind_knowledge_checks
            .values()
            .map(|result| {
                format!(
                    "{}: {} {}, total {} vs DC {}, passed {}. {}",
                    result.question,
                    result.actor,
                    result.skill,
                    result.total,
                    result.dc,
                    result.passed,
                    result.source
                )
            }),
    );
}

fn render_deception_and_physical_checks(ui: &mut FormCtx) {
    ui.form_defs(
        "divine_mind_deception_feint",
        "Resolve Deception-aura feint",
        &[
            F::Text(
                "Feint action: standard, move or swift (blank uses fastest granted)",
                "feint_action",
            ),
            F::Text("Target actor ID", "target"),
            F::Num("Bluff d20", "die"),
            F::Num("Target Sense Motive d20", "opposed_die"),
            F::Check(
                "Spend native psionic focus to feint as a move action",
                "spend_focus",
            ),
            F::Text("Actual feint context source", "source"),
            F::Check(
                "Actual target defenses, skill circumstances and action availability are established",
                "actual_context",
            ),
        ],
    );
    ui.form_defs(
        "physical_power_check",
        "Resolve opposed Physical Power check",
        &[
            F::Text("Unique actual opposed event", "event"),
            F::TextVal("Checking actor ID", "actor", "self"),
            F::Text("Opponent actor ID", "opponent"),
            F::Num("Actual d20", "die"),
            F::Num("Opponent d20", "opposed_die"),
            F::NumVal("Complete check modifier", "modifier", "0"),
            F::NumVal("Complete opponent modifier", "opposing_modifier", "0"),
            F::NumVal("Physical Power already included", "included_aura", "0"),
            F::NumVal(
                "Actual Strength score (opposed Strength ties)",
                "strength",
                "10",
            ),
            F::NumVal("Opponent Strength score", "opposing_strength", "10"),
            F::Text("Actual check and physical context", "source"),
            F::Check(
                "This is an opposed Strength check to resist a bull rush",
                "resist_bull_rush",
            ),
            F::NumVal(
                "Elements earth bonus already included (0 or 4)",
                "included_earth",
                "0",
            ),
            F::Check(
                "Use Escape Artist against grapple (not a grapple/Strength check)",
                "escape_artist",
            ),
            F::Check(
                "Spend self Freedom mantle focus on this actual grapple resistance/escape roll",
                "spend_freedom_focus",
            ),
            F::Sel(
                "Freedom source (focus expenditure only)",
                "freedom_class",
                MANTLE_CLASSES,
            ),
            F::Check(
                "Spend self's standard action to break a pin sourced to the opponent actor ID; success still leaves self grappling",
                "execute_pin_escape",
            ),
            F::Note(
                "Native pin escape derives self's Escape Artist total from the character, including armor check penalty and current Freedom once. The entered own modifier and included Freedom are used only in check-only mode. The opponent's complete grapple modifier still requires actual source evidence.",
            ),
            F::Check("This check resists or escapes a grapple", "resist_or_escape"),
            F::NumVal(
                "Freedom bonus already included (grapple resistance/escape or Escape Artist)",
                "included_freedom",
                "0",
            ),
            F::Check(
                "This is a grapple check (otherwise opposed Strength)",
                "grapple",
            ),
            F::Check(
                "Physical prerequisites, action availability and current complete modifiers are resolved",
                "actual_context",
            ),
        ],
    );
}

fn render_mindlink_death_planar(ui: &mut FormCtx, d: &CharacterDraft) {
    ui.form_defs(
        "aura_mindlink_exchange",
        "Record in-game mindlink exchange",
        &[
            F::Text("Unique in-game exchange ID", "event"),
            F::Text("Sender actor ID", "sender"),
            F::Text("Recipient actor ID", "recipient"),
            F::Text("Actual in-game telepathic message", "message"),
            F::Text("Actual exchange source", "source"),
            F::Check(
                "This communication actually occurs between the in-game participants",
                "actual_exchange",
            ),
        ],
    );
    ui.status_items(d.class_play.psionics.aura_mindlink_exchanges.iter().map(
        |(event, exchange)| {
            format!(
                "{event}: {} to {} at {}: {}. {}",
                exchange.sender,
                exchange.recipient,
                exchange.seconds,
                exchange.message,
                exchange.source
            )
        },
    ));
    ui.form_defs(
        "death_aura_observe",
        "Observe creature state through Death aura",
        &[
            F::Text("Unique actual observation", "event"),
            F::Text("Observer actor ID", "observer"),
            F::Text("Known target creature actor ID", "target"),
            F::Text("Actual observation and underlying body/HP source", "source"),
            F::Check(
                "This is an actual known registered target; observation circumstances are established",
                "actual_target",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .psionics
            .death_aura_observations
            .iter()
            .map(|(event, result)| {
                format!(
                    "{event}: {} observes {} at {}: {}. {}",
                    result.observer, result.target, result.seconds, result.condition, result.source
                )
            }),
    );
    ui.form_defs(
        "planar_aura_pinpoint",
        "Pinpoint outsider or extraplanar creature",
        &[
            F::Text("Unique actual scan event", "event"),
            F::Text("Actual creature actor ID", "target"),
            F::Text("Actual creature and scan source", "source"),
            F::Check(
                "This is an actual registered creature in the scene",
                "actual_creature",
            ),
        ],
    );
    ui.status_items(
        d.class_play
            .psionics
            .planar_aura_locations
            .iter()
            .map(|(event, result)| {
                format!(
                    "{event}: {} at ({}, {}) at second {}. {}",
                    result.target, result.x, result.y, result.seconds, result.source
                )
            }),
    );
}
