//! Riding relationships and reactive defense against recorded weapon hits.
use super::{
    forms::{begin, checked, input, number, value},
    ui::escape,
};
use pcgen_engine::{class_play::PlayResult, CharacterDraft, Engine};
use std::collections::BTreeMap;
pub(super) fn render(out: &mut String, id: &str, d: &CharacterDraft) {
    if d.level_in_class("Spirit Shaman") < 9
        && d.level_in_class("Knight") < 2
        && d.level_in_class("Monk") < 2
        && d.level_in_class("Ninja") < 6
        && d.class_play.combat.tactics.riding_mount.is_none()
        && d.class_play.combat.tactics.incoming_weapon_hits.is_empty()
        && !d.abilities.iter().any(|(_, name)| {
            [
                "mounted_combat",
                "Mounted Combat",
                "deflect_arrows",
                "Deflect Arrows",
            ]
            .iter()
            .any(|feat| name.eq_ignore_ascii_case(feat))
        })
    {
        return;
    }
    out.push_str("<details><summary>Incoming weapon hits and defensive reactions</summary><p>Record a confirmed hit before reactions and damage. Riding relationships apply only to Mounted Combat.</p>");
    if let Some(turn) = d.class_play.combat.tactics.reactive_actions.as_ref() {
        out.push_str(&format!("<p>Mounted Combat attempt already spent in recorded round {}: {}. A failed Ride check also spends that round's attempt; passing seconds does not refresh it.</p>",turn.turn,d.class_play.combat.mounted_combat_used_turn==Some(turn.turn)));
    }
    if d.level_in_class("Knight") >= 6 {
        out.push_str("<fieldset><legend>Shield Ally</legend><p>Requires native own-turn tracking. Activation spends an actual immediate action and its swift-action cost/debt. New protection ends when the knight's next actual own turn begins; advancing six seconds does not refresh the action or end this turn-bound effect.</p>");
        begin(out, id, d.class_play.revision, "shield_ally_activate");
        input(
            out,
            "Adjacent allied actor ID",
            "ally",
            d.class_play
                .combat
                .tactics
                .shield_ally
                .as_ref()
                .map(|protection| protection.ally.as_str())
                .unwrap_or(""),
            "text",
        );
        checked(
            out,
            "This is an actual available immediate-action window",
            "immediate_available",
            false,
        );
        out.push_str("<label>Table ruling for damage reduction<select name=mitigation required><option value=\"\">Choose an agreed ruling</option><option value=after_ally_dr>Apply ally DR, then divide damage; no second DR</option><option value=before_recipient_dr>Divide raw damage, then apply each recipient's DR</option></select></label><button>Activate Shield Ally</button></form>");
        if let Some(protection) = &d.class_play.combat.tactics.shield_ally {
            out.push_str(&format!("<p>Protected ally: {}; ends at actual own turn {:?}; legacy-only expiration fallback: {} seconds; DR ruling: {:?}.</p>",escape(&protection.ally),protection.ends_on_own_turn,protection.expires,protection.mitigation));
            begin(out, id, d.class_play.revision, "shield_ally_end_turn");
            out.push_str("<button>End protection at knight's next turn</button></form>");
        }
        out.push_str("</fieldset>");
        if let Some(turn) = d.class_play.combat.tactics.shield_ally_full_turn {
            out.push_str(&format!("<p>Improved Shield Ally full absorption committed in tracked own-turn cycle {turn}. More half-absorption choices remain possible while protection is active.</p>"));
        }
    }
    begin(out, id, d.class_play.revision, "record_riding_mount");
    input(
        out,
        "Current mount ID (blank to record dismount)",
        "mount",
        d.class_play
            .combat
            .tactics
            .riding_mount
            .as_deref()
            .unwrap_or(""),
        "text",
    );
    out.push_str("<button>Record riding relationship</button></form>");
    begin(out, id, d.class_play.revision, "incoming_weapon_hit");
    for (label, key) in [
        ("Unique confirmed hit ID", "hit_id"),
        ("Attacker ID", "attacker"),
        ("Target ID", "target"),
    ] {
        input(out, label, key, "", "text");
    }
    input(
        out,
        "Opponent's attack check total",
        "attack_total",
        "",
        "number",
    );
    checked(out, "Ranged weapon hit (otherwise melee)", "ranged", false);
    for (key, label) in [
        ("bludgeoning", "Bludgeoning"),
        ("piercing", "Piercing"),
        ("slashing", "Slashing"),
        ("magic", "Magic"),
        ("epic", "Epic"),
        ("silver", "Silver"),
        ("cold_iron", "Cold iron"),
        ("adamantine", "Adamantine"),
        ("good", "Good"),
        ("evil", "Evil"),
        ("lawful", "Lawful"),
        ("chaotic", "Chaotic"),
    ] {
        checked(out, label, key, false);
    }
    out.push_str("<button>Record confirmed weapon hit before damage</button></form>");
    for (hit_id, hit) in &d.class_play.combat.tactics.incoming_weapon_hits {
        if !hit.cancelled
            && hit.resolved_damage.is_some()
            && hit
                .energy_shield
                .as_ref()
                .is_some_and(|shield| !shield.resolved)
        {
            begin(out, id, d.class_play.revision, "draconic_energy_shield");
            out.push_str(&format!("<input type=hidden name=hit_id value=\"{}\"><p>Energy Shield contact for hit {}.</p>",escape(hit_id),escape(hit_id)));
            out.push_str("<label>Confirmed weapon contact<select name=contact><option value=natural_weapon>Natural weapon</option><option value=nonreach_melee_weapon>Melee weapon without reach</option><option value=reach_melee_weapon>Reach melee weapon (no retaliation)</option></select></label><button>Resolve Energy Shield contact once</button></form>");
        }
        if hit.resolved_damage.is_some() {
            continue;
        }
        out.push_str(&format!("<fieldset><legend>Hit {}</legend><p>{} hits {} with attack total {}. Cancelled: {}.</p>",escape(hit_id),escape(&hit.attacker),escape(&hit.target),hit.attack_total,hit.cancelled));
        let miss_pending = !hit.ki_dodge_checked
            && (hit.ninja_invisibility
                || hit.ninja_ki_miss_chance > 0
                || hit.entropic_ward
                || hit.hexblade_unluck);
        if !hit.cancelled
            && !hit.ki_dodge_checked
            && (hit.ninja_invisibility
                || hit.ninja_ki_miss_chance > 0
                || hit.entropic_ward
                || hit.hexblade_unluck)
        {
            begin(out, id, d.class_play.revision, "ninja_ki_dodge_check");
            out.push_str(&format!(
                "<input type=hidden name=hit_id value=\"{}\">",
                escape(hit_id)
            ));
            input(
                out,
                "Single concealment percentile roll",
                "percentile",
                "",
                "number",
            );
            input(
                out,
                "Other concealment remaining after attacker senses (0-50%)",
                "other_concealment",
                "0",
                "number",
            );
            checked(
                out,
                "Attacker has effective True Seeing against this target",
                "true_seeing",
                false,
            );
            checked(out,"Attacker otherwise defeats this invisibility (effective See Invisibility or precise sense)","bypass_invisible",false);
            checked(
                out,
                "Attacker has Blind-Fight (reroll only on melee concealment miss)",
                "blind_fight",
                false,
            );
            input(
                out,
                "Blind-Fight percentile reroll if first melee roll misses",
                "reroll",
                "",
                "number",
            );
            out.push_str("<button>Resolve recorded concealment, warding or unluck</button></form>");
        }
        if !hit.cancelled
            && !miss_pending
            && hit
                .spirit_form_defense
                .as_ref()
                .is_some_and(|defense| !defense.resolved)
        {
            begin(out, id, d.class_play.revision, "spirit_form_weapon_defense");
            input(out, "Actual incoming hit", "hit_id", hit_id, "text");
            checked(
                out,
                "Actual source weapon has ghost touch",
                "ghost_touch",
                false,
            );
            input(
                out,
                "Separate incorporeal percentile, only when required",
                "die",
                "",
                "number",
            );
            input(
                out,
                "Weapon/source and ghost-touch presence/absence evidence",
                "source",
                "",
                "text",
            );
            out.push_str(
                "<button>Resolve captured Spirit Form weapon defense once</button></form>",
            );
        }
        if !hit.cancelled
            && !miss_pending
            && hit
                .spirit_form_defense
                .as_ref()
                .is_some_and(|defense| defense.resolved && (defense.immune || defense.ignored))
        {
            begin(out, id, d.class_play.revision, "spirit_form_weapon_zero");
            input(
                out,
                "Resolved immune/damage-ignored weapon hit",
                "hit_id",
                hit_id,
                "text",
            );
            out.push_str(
                "<button>Close Spirit Form weapon damage at zero</button></form></fieldset>",
            );
            continue;
        }
        if !hit.cancelled
            && !miss_pending
            && hit.target == "self"
            && hit.source == pcgen_core::tactics::PhysicalWeaponSource::Ranged
        {
            begin(out, id, d.class_play.revision, "deflect_arrows");
            out.push_str(&format!("<input type=hidden name=attack_id value=\"{}\"><input type=hidden name=attacker value=\"{}\"><input type=hidden name=would_hit value=on>",escape(hit_id),escape(&hit.attacker)));
            for (label, key) in [
                ("At least one hand holds nothing", "free_hand"),
                ("Aware of this attack", "aware"),
                ("Currently flat-footed", "flat_footed"),
                ("Unusually massive ranged weapon", "massive"),
                ("Attack generated by a spell effect", "spell_generated"),
            ] {
                checked(out, label, key, false);
            }
            out.push_str("<button>Deflect this pending hit (active feat required)</button></form>");
        }
        if !hit.cancelled
            && !miss_pending
            && !hit.mounted_combat_attempted
            && d.class_play.combat.tactics.riding_mount.as_deref() == Some(hit.target.as_str())
        {
            begin(out, id, d.class_play.revision, "mounted_combat_reaction");
            out.push_str(&format!(
                "<input type=hidden name=hit_id value=\"{}\">",
                escape(hit_id)
            ));
            input(out, "Ride d20", "ride_die", "", "number");
            out.push_str("<button>Try Mounted Combat reaction</button></form>");
        }
        if !hit.cancelled
            && !miss_pending
            && d.level_in_class("Knight") >= 6
            && hit.shield_ally_absorption.is_none()
            && d.class_play
                .combat
                .tactics
                .shield_ally
                .as_ref()
                .is_some_and(|protection| protection.ally == hit.target)
        {
            begin(out, id, d.class_play.revision, "shield_ally_commit");
            out.push_str(&format!("<input type=hidden name=hit_id value=\"{}\"><label>Absorption before damage dice<select name=share><option value=half>Half</option>",escape(hit_id)));
            let full_available = d
                .class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| {
                    d.class_play.combat.tactics.shield_ally_full_turn != Some(turn.turn)
                })
                && d.class_play.combat.tactics.shield_ally_next_full
                    <= d.class_play.scene.encounter.seconds;
            if d.level_in_class("Knight") >= 14 && full_available {
                out.push_str("<option value=all>All (once per round)</option>");
            }
            out.push_str(
                "</select></label><button>Commit absorption before rolling damage</button></form>",
            );
        }
        if let Some(absorption) = &hit.shield_ally_absorption {
            out.push_str(&format!(
                "<p>Committed absorption: {:?}; DR ruling: {:?}.</p>",
                absorption.share, absorption.mitigation
            ));
        }
        begin(
            out,
            id,
            d.class_play.revision,
            if hit.cancelled {
                "incoming_weapon_cancelled_close"
            } else {
                "incoming_weapon_damage"
            },
        );
        out.push_str(&format!(
            "<input type=hidden name=hit_id value=\"{}\">",
            escape(hit_id)
        ));
        if hit.cancelled {
            out.push_str("<button>Close cancelled hit without damage</button></form>");
        } else {
            for (label, key, default) in [
                (
                    "Base weapon damage dice count (exclude precision extras)",
                    "dice_count",
                    "1",
                ),
                ("Die sides", "die_sides", "6"),
                (
                    "Base dice total, including confirmed critical dice",
                    "dice_total",
                    "",
                ),
                (
                    "Base flat damage bonus (exclude precision extras)",
                    "flat_bonus",
                    "0",
                ),
                (
                    "Target massive-damage Fortitude d20, if needed",
                    "massive",
                    "",
                ),
            ] {
                input(out, label, key, default, "number");
            }
            if hit.target == "self" && hit.shield_ally_absorption.is_none() {
                checked(
                    out,
                    "Attempt acquired Defensive Roll on this potentially lethal hit",
                    "defensive_roll",
                    false,
                );
                input(
                    out,
                    "Defensive Roll Reflex d20",
                    "defensive_die",
                    "",
                    "number",
                );
                checked(out, "Aware of this attack", "defensive_aware", false);
                checked(
                    out,
                    "Denied Dexterity against this attack",
                    "defensive_denied",
                    false,
                );
            }
            for (prefix, label) in [
                ("sneak", "Sneak Attack"),
                ("sudden", "Sudden Strike"),
                ("favored", "Favored Enemy"),
            ] {
                checked(
                    out,
                    &format!("Include separately qualified {label} damage"),
                    &format!("{prefix}_enabled"),
                    false,
                );
                for (suffix,text,default) in [("count","dice count (Favored Enemy: zero)","0"),("sides","die sides","6"),("total","dice total (never critical-multiplied)","0"),("flat","flat extra damage (Favored Enemy includes confirmed critical contribution)","0")] {
                    input(out,&format!("{label} {text}"),&format!("{prefix}_{suffix}"),default,"number");
                }
            }
            if hit.shield_ally_absorption.is_some() {
                input(
                    out,
                    "Knight massive-damage Fortitude d20, if needed",
                    "shield_massive",
                    "",
                    "number",
                );
            }
            out.push_str("<button>Apply this hit's physical damage once</button></form>");
        }
        out.push_str("</fieldset>");
    }
    out.push_str("</details>");
}
pub(super) fn execute(
    e: &Engine,
    d: &CharacterDraft,
    f: &BTreeMap<String, String>,
) -> Result<PlayResult, String> {
    match value(f, "op")? {
        "shield_ally_activate" => {
            let mitigation = match value(f, "mitigation")? {
                "after_ally_dr" => pcgen_core::tactics::ShieldAllyMitigation::AfterAllyDr,
                "before_recipient_dr" => {
                    pcgen_core::tactics::ShieldAllyMitigation::BeforeRecipientDr
                }
                _ => return Err("Choose the table's DR ordering ruling".into()),
            };
            e.activate_shield_ally(
                d,
                value(f, "ally")?,
                mitigation,
                f.contains_key("immediate_available"),
            )
        }
        "shield_ally_end_turn" => e.end_shield_ally_at_next_turn(d),
        "shield_ally_commit" => {
            let share = match value(f, "share")? {
                "half" => pcgen_core::tactics::ShieldAllyShare::Half,
                "all" => pcgen_core::tactics::ShieldAllyShare::All,
                _ => return Err("Choose half or all absorption".into()),
            };
            e.commit_shield_ally(d, value(f, "hit_id")?, share)
        }
        "spirit_form_weapon_zero" => {
            let hit_id = value(f, "hit_id")?;
            if !d
                .class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(hit_id)
                .and_then(|hit| hit.spirit_form_defense.as_ref())
                .is_some_and(|defense| defense.resolved && (defense.immune || defense.ignored))
            {
                return Err(
                    "Resolve actual Spirit Form immunity/damage-ignore before zero closure".into(),
                );
            }
            e.resolve_incoming_weapon_damage(
                d,
                hit_id,
                &pcgen_core::tactics::IncomingWeaponDamage {
                    defensive_roll: None,
                    precision: vec![],
                    dice_count: 0,
                    die_sides: 0,
                    dice_total: 0,
                    flat_bonus: 0,
                    massive_roll: None,
                    shield_ally_massive_roll: None,
                },
            )
        }
        "spirit_form_weapon_defense" => {
            let die = f
                .get("die")
                .filter(|v| !v.trim().is_empty())
                .map(|v| {
                    v.parse::<u32>()
                        .map_err(|_| "Invalid incorporeal percentile")
                })
                .transpose()?;
            e.resolve_spirit_form_weapon_defense(
                d,
                value(f, "hit_id")?,
                f.contains_key("ghost_touch"),
                die,
                value(f, "source")?,
            )
        }
        "record_riding_mount" => e.record_riding_mount(
            d,
            f.get("mount")
                .map(|value| value.trim())
                .filter(|value| !value.is_empty()),
        ),
        "incoming_weapon_hit" => {
            let mut traits = vec![];
            for key in [
                "bludgeoning",
                "piercing",
                "slashing",
                "magic",
                "epic",
                "silver",
                "cold_iron",
                "adamantine",
                "good",
                "evil",
                "lawful",
                "chaotic",
            ] {
                if f.contains_key(key) {
                    traits.push(
                        serde_json::from_value(serde_json::Value::String(key.into()))
                            .map_err(|_| "Invalid weapon trait")?,
                    );
                }
            }
            e.record_incoming_weapon_hit(
                d,
                value(f, "hit_id")?,
                value(f, "attacker")?,
                value(f, "target")?,
                value(f, "attack_total")?
                    .parse()
                    .map_err(|_| "Invalid attack total")?,
                if f.contains_key("ranged") {
                    pcgen_core::tactics::PhysicalWeaponSource::Ranged
                } else {
                    pcgen_core::tactics::PhysicalWeaponSource::Melee
                },
                traits,
            )
        }
        "mounted_combat_reaction" => {
            e.mounted_combat_reaction(d, value(f, "hit_id")?, number(f, "ride_die")?)
        }
        "incoming_weapon_cancelled_close" => {
            let hit_id = value(f, "hit_id")?;
            if !d
                .class_play
                .combat
                .tactics
                .incoming_weapon_hits
                .get(hit_id)
                .is_some_and(|hit| hit.cancelled)
            {
                return Err("This hit is not cancelled".into());
            }
            e.resolve_incoming_weapon_damage(
                d,
                hit_id,
                &pcgen_core::tactics::IncomingWeaponDamage {
                    defensive_roll: None,
                    precision: vec![],
                    dice_count: 0,
                    die_sides: 0,
                    dice_total: 0,
                    flat_bonus: 0,
                    massive_roll: None,
                    shield_ally_massive_roll: None,
                },
            )
        }
        "incoming_weapon_damage" => e.resolve_incoming_weapon_damage(
            d,
            value(f, "hit_id")?,
            &pcgen_core::tactics::IncomingWeaponDamage {
                defensive_roll: if f.contains_key("defensive_roll") {
                    Some(pcgen_core::tactics::IncomingDefensiveRoll {
                        reflex_roll: number(f, "defensive_die")?,
                        aware: f.contains_key("defensive_aware"),
                        denied_dexterity: f.contains_key("defensive_denied"),
                    })
                } else {
                    None
                },
                precision: {
                    use pcgen_core::tactics::{IncomingPrecisionDamage, PrecisionDamageKind};
                    let mut components = vec![];
                    for (prefix, kind) in [
                        ("sneak", PrecisionDamageKind::SneakAttack),
                        ("sudden", PrecisionDamageKind::SuddenStrike),
                        ("favored", PrecisionDamageKind::FavoredEnemy),
                    ] {
                        if f.contains_key(&format!("{prefix}_enabled")) {
                            components.push(IncomingPrecisionDamage {
                                kind,
                                dice_count: number(f, &format!("{prefix}_count"))?,
                                die_sides: number(f, &format!("{prefix}_sides"))?,
                                dice_total: value(f, &format!("{prefix}_total"))?
                                    .parse()
                                    .map_err(|_| "Invalid extra damage total")?,
                                flat_bonus: value(f, &format!("{prefix}_flat"))?
                                    .parse()
                                    .map_err(|_| "Invalid extra damage bonus")?,
                            });
                        }
                    }
                    components
                },
                dice_count: number(f, "dice_count")?,
                die_sides: number(f, "die_sides")?,
                dice_total: value(f, "dice_total")?
                    .parse()
                    .map_err(|_| "Invalid damage dice total")?,
                flat_bonus: value(f, "flat_bonus")?
                    .parse()
                    .map_err(|_| "Invalid damage bonus")?,
                massive_roll: f
                    .get("massive")
                    .filter(|value| !value.is_empty())
                    .map(|value| value.parse().map_err(|_| "Invalid massive-damage die"))
                    .transpose()?,
                shield_ally_massive_roll: f
                    .get("shield_massive")
                    .filter(|value| !value.is_empty())
                    .map(|value| {
                        value
                            .parse()
                            .map_err(|_| "Invalid knight massive-damage die")
                    })
                    .transpose()?,
            },
        ),
        _ => Err("Unknown mounted combat operation".into()),
    }
}
