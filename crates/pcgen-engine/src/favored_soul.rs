//! Complete Divine p.8: actual class-level, source-bound resistance choices.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{
    class_play::{FavoredSoulResistanceChoice, Protections},
    magic::Energy,
};
/// Native chassis proficiency, independent of bonus feat acquisition.
pub(crate) fn favored_weapon(
    pack: &pcgen_core::CompiledRulePack,
    d: &CharacterDraft,
) -> Result<Option<String>, String> {
    if d.level_in_class("Favored Soul") == 0 {
        return Ok(None);
    }
    let deity = d
        .deity
        .as_deref()
        .or_else(|| {
            d.advancement.iter().rev().find_map(|frame| {
                frame
                    .lanes
                    .iter()
                    .find(|lane| lane.class_id.eq_ignore_ascii_case("Favored Soul"))
                    .and_then(|lane| lane.deity.as_deref())
            })
        })
        .ok_or(
            "Record the Favored Soul's actual deity before deriving its favored-weapon proficiency",
        )?;
    let definition = pack
        .deities
        .iter()
        .find(|(id, definition)| {
            id.eq_ignore_ascii_case(deity)
                || definition.id.eq_ignore_ascii_case(deity)
                || definition.name.eq_ignore_ascii_case(deity)
        })
        .map(|(_, definition)| definition)
        .ok_or("The Favored Soul deity is not in the native catalog")?;
    if definition.valid_for_deity == Some(false) || definition.valid_for_follower == Some(false) {
        return Err("The selected Favored Soul deity is not available to this follower".into());
    }
    let weapon = definition
        .favored_weapon
        .as_ref()
        .filter(|weapon| !weapon.trim().is_empty())
        .ok_or("The selected deity lacks an identified favored weapon")?;
    Ok(Some(weapon.trim().into()))
}
pub(crate) fn faith_errors(pack: &pcgen_core::CompiledRulePack, d: &CharacterDraft) -> Vec<String> {
    if d.level_in_class("Favored Soul") == 0 {
        return vec![];
    }
    let deity = d.deity.as_deref().or_else(|| {
        d.advancement.iter().rev().find_map(|frame| {
            frame
                .lanes
                .iter()
                .find(|lane| lane.class_id.eq_ignore_ascii_case("Favored Soul"))
                .and_then(|lane| lane.deity.as_deref())
        })
    });
    let Some(deity) = deity else {
        return vec![];
    };
    let Some(definition) = pack
        .deities
        .iter()
        .find(|(id, definition)| {
            id.eq_ignore_ascii_case(deity)
                || definition.id.eq_ignore_ascii_case(deity)
                || definition.name.eq_ignore_ascii_case(deity)
        })
        .map(|(_, definition)| definition)
    else {
        return vec!["Favored Soul deity is not in the native catalog".into()];
    };
    let neutral = |alignment: &str| {
        matches!(
            alignment.trim().to_ascii_uppercase().as_str(),
            "N" | "TN" | "NN" | "NEUTRAL" | "TRUE NEUTRAL"
        )
    };
    if neutral(&d.alignment)
        && definition
            .alignment
            .as_ref()
            .is_none_or(|alignment| !neutral(alignment))
    {
        return vec!["A true-neutral Favored Soul requires a true-neutral deity with known alignment (Complete Divine p.7)".into()];
    }
    vec![]
}
pub(crate) fn validate_resistance_choices(d: &CharacterDraft) -> Result<(), String> {
    let mut selected = std::collections::BTreeSet::new();
    for (level, choice) in &d.class_play.divine.favored_soul_resistances {
        if ![5, 10, 15].contains(level)
            || choice.source.trim().is_empty()
            || choice.source.len() > 1000
            || !selected.insert(choice.energy)
        {
            return Err("Favored Soul resistance choices require distinct energy types at levels 5, 10 and 15 with bounded sources".into());
        }
    }
    if let Some(source) = &d.class_play.divine.favored_soul_deitys_favor {
        if source.trim().is_empty()
            || source.len() > 1000
            || !d.class_play.divine.favored_soul_weapon_feats.is_empty()
            || !d
                .class_play
                .divine
                .favored_soul_alternative_feats
                .is_empty()
        {
            return Err("Deity's Favor requires a source and cannot coexist with either replaced weapon bonus feat slot".into());
        }
    }
    Ok(())
}
pub(crate) fn add_energy_resistance(
    d: &CharacterDraft,
    protections: &mut Protections,
) -> Result<(), String> {
    validate_resistance_choices(d)?;
    let level = d.level_in_class("Favored Soul");
    for (_, choice) in d
        .class_play
        .divine
        .favored_soul_resistances
        .iter()
        .filter(|(at, _)| **at <= level)
    {
        let amount = protections.resistance.entry(choice.energy).or_default();
        *amount = (*amount).max(10);
    }
    Ok(())
}
fn law_axis(d: &CharacterDraft) -> Result<i32, String> {
    match d.alignment.trim().to_ascii_uppercase().as_str() {
        "LG" | "LN" | "LE" | "LAWFUL GOOD" | "LAWFUL NEUTRAL" | "LAWFUL EVIL" => Ok(1),
        "CG" | "CN" | "CE" | "CHAOTIC GOOD" | "CHAOTIC NEUTRAL" | "CHAOTIC EVIL" => Ok(-1),
        "NG" | "N" | "TN" | "NN" | "NE" | "NEUTRAL GOOD" | "TRUE NEUTRAL" | "NEUTRAL"
        | "NEUTRAL EVIL" => Ok(0),
        _ => Err("Record a recognized alignment for Favored Soul capstone DR".into()),
    }
}
pub(crate) fn damage_reduction(
    d: &CharacterDraft,
) -> Result<Option<pcgen_core::combat::PhysicalReduction>, String> {
    if let Some(choice) = &d.class_play.divine.favored_soul_dr_choice {
        if !matches!(choice.bypass.as_str(), "silver" | "cold_iron")
            || choice.source.trim().is_empty()
            || choice.source.len() > 1000
        {
            return Err("Invalid Favored Soul DR choice or source".into());
        }
    }
    if d.level_in_class("Favored Soul") < 20
        || d.class_play.divine.favored_soul_suppression.is_some()
    {
        return Ok(None);
    }
    use pcgen_core::combat::WeaponTrait;
    let bypass = match law_axis(d)? {
        1 => WeaponTrait::Silver,
        -1 => WeaponTrait::ColdIron,
        _ => match d
            .class_play
            .divine
            .favored_soul_dr_choice
            .as_ref()
            .ok_or("Choose silver or cold iron for neutral-axis Favored Soul 20 DR")?
            .bypass
            .as_str()
        {
            "silver" => WeaponTrait::Silver,
            _ => WeaponTrait::ColdIron,
        },
    };
    Ok(Some(pcgen_core::combat::PhysicalReduction {
        amount: 10,
        bypass: vec![vec![bypass]],
    }))
}
fn moral_axis(d: &CharacterDraft) -> Result<i32, String> {
    match d.alignment.trim().to_ascii_uppercase().as_str() {
        "LG" | "NG" | "CG" | "LAWFUL GOOD" | "NEUTRAL GOOD" | "CHAOTIC GOOD" => Ok(1),
        "LE" | "NE" | "CE" | "LAWFUL EVIL" | "NEUTRAL EVIL" | "CHAOTIC EVIL" => Ok(-1),
        "LN" | "N" | "TN" | "NN" | "CN" | "LAWFUL NEUTRAL" | "TRUE NEUTRAL" | "NEUTRAL"
        | "CHAOTIC NEUTRAL" => Ok(0),
        _ => Err("Record a recognized moral alignment for Favored Soul wings".into()),
    }
}
pub(crate) fn flight(
    d: &CharacterDraft,
) -> Result<Option<pcgen_core::movement::PermanentWingFlight>, String> {
    if let Some(choice) = &d.class_play.divine.favored_soul_wing_choice {
        if !matches!(choice.appearance.as_str(), "feathered" | "batlike")
            || choice.source.trim().is_empty()
            || choice.source.len() > 1000
        {
            return Err("Invalid Favored Soul wing appearance/source".into());
        }
    }
    if d.level_in_class("Favored Soul") < 17 {
        return Ok(None);
    }
    let load = d
        .class_play
        .combat
        .land_movement
        .as_ref()
        .ok_or("Record current carried load for permanent Favored Soul flight")?
        .load;
    let blocked = load != pcgen_core::movement::LoadCategory::Light;
    let appearance = match moral_axis(d)? {
        1 => Some("feathered".into()),
        -1 => Some("batlike".into()),
        _ => d
            .class_play
            .divine
            .favored_soul_wing_choice
            .as_ref()
            .map(|choice| choice.appearance.clone()),
    };
    Ok(Some(pcgen_core::movement::PermanentWingFlight {
        speed_feet: if blocked { 0 } else { 60 },
        good_maneuverability: true,
        load_prevents_flight: blocked,
        appearance,
    }))
}
impl Engine {
    pub fn apply_deitys_favor(
        &self,
        d: &CharacterDraft,
        casting: &str,
        targets: std::collections::BTreeSet<String>,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.apply_deitys_favor_with_duration_ruling(d, casting, targets, source, None)
    }

    pub fn apply_deitys_favor_with_duration_ruling(
        &self,
        d: &CharacterDraft,
        casting: &str,
        targets: std::collections::BTreeSet<String>,
        source: &str,
        equal_duration: Option<(&str, &str)>,
    ) -> Result<PlayResult, String> {
        let duration_ruling=equal_duration.map(|(selected,evidence)| {
            if !matches!(selected,"spell"|"favor") || evidence.trim().is_empty() || evidence.len()>1000 {
                return Err("Equal-value duration ruling requires spell or favor and a bounded ruling source".to_owned());
            }
            Ok(pcgen_core::class_play::DeityFavorDurationRuling {selected:selected.into(),source:evidence.trim().into()})
        }).transpose()?;
        let focus_level = crate::bonus_feats::favored_soul_weapon_focus_levels(self.pack())
            .first()
            .copied()
            .ok_or("Favored Soul deity weapon feat track is absent from the active rules")?;
        let spec_level = crate::bonus_feats::favored_soul_weapon_specialization_levels(self.pack())
            .first()
            .copied()
            .ok_or(
                "Favored Soul deity weapon specialization track is absent from the active rules",
            )?;
        let class_level = d.level_in_class("Favored Soul");
        if class_level < focus_level
            || d.class_play.divine.favored_soul_deitys_favor.is_none()
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Select Deity's Favor and record the actual spell benefit source".into());
        }
        if d.class_play.divine.deity_favor_uses.contains_key(casting) {
            return Err("Deity's Favor recipients were already chosen for this casting".into());
        }
        if targets.is_empty()
            || targets.len() > 1000
            || class_level < spec_level && targets.len() > 1
        {
            return Err(format!(
                "Choose one affected ally; actual Favored Soul {spec_level} permits multiple affected allies"
            ));
        }
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or("Select an actual native Favored Soul spell casting")?;
        if cast.source_class.as_deref() != Some("Favored Soul")
            || cast.caster_actor.as_deref().unwrap_or("self") != "self"
            || !matches!(&cast.origin, pcgen_core::class_play::EffectOrigin::Spell)
            || cast.donor_source_class.is_some()
        {
            return Err("Deity's Favor requires an own Favored Soul spell, not an SLA, power or directly transferred donor spell".into());
        }
        if cast.round != 1 {
            return Err(
                "Deity's Favor requires the initial spell resolution, not a later recurring round"
                    .into(),
            );
        }
        let level = cast
            .original_effective_spell_level
            .or(cast.original_base_spell_level)
            .ok_or("The actual casting lacks original spell-level evidence")?;
        if level > 9 {
            return Err("Unsupported Deity's Favor spell level".into());
        }
        let now = d.class_play.scene.encounter.seconds;
        let amount = i64::from(level) * 3;
        let expires = now
            .checked_add(u64::from(level) * 60)
            .ok_or("Deity's Favor duration overflow")?;
        const POOL: &str = "Deity's Favor";
        // Normalize only the selected recipients' expired pools. All changes stay
        // private until every recipient and casting condition has succeeded.
        let mut normalized = d.clone();
        let mut facts = vec![];
        for target in &targets {
            let expired: Vec<_> = normalized
                .class_play
                .combat
                .combat_state
                .temporary
                .get(target)
                .into_iter()
                .flat_map(|entries| entries.iter())
                .filter(|(_, pool)| pool.expires <= now)
                .map(|(name, pool)| (name.clone(), pool.remaining))
                .collect();
            for (name, remaining) in expired {
                if remaining < 0 {
                    return Err("Negative temporary HP pool requires reconciliation".into());
                }
                let hp = normalized
                    .class_play
                    .scene
                    .health
                    .get_mut(target)
                    .ok_or("Register recipient actual HP")?;
                let next=hp.temporary.checked_sub(remaining).filter(|value|*value>=0)
                    .ok_or("Expired temporary HP exceed actual temporary HP; reconcile the source ledger first")?;
                hp.temporary = next;
                if let Some(entries) = normalized
                    .class_play
                    .combat
                    .combat_state
                    .temporary
                    .get_mut(target)
                {
                    entries.remove(&name);
                }
                facts.push(format!("{target}: expired {name} pool removed before Deity's Favor; {remaining} remaining temporary HP removed"));
            }
        }
        let d = &normalized;
        let mut spell_choices = std::collections::BTreeMap::new();
        for target in &targets {
            let actor = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Register the selected ally")?;
            if actor.dead || target != "self" && !actor.allied {
                return Err("Choose a surviving actual ally, including self if affected")?;
            }
            let affected = cast.resolved.iter().any(|(event, outcome)| {
                let target_matches = event.split_once(':').is_some_and(|(_, id)| id == target);
                target_matches
                    && matches!(outcome.effect.as_str(), "full" | "half")
                    && !outcome.resisted
                    && d.class_play
                        .scene
                        .spell_defense_times
                        .get(casting)
                        .and_then(|times| times.get(event))
                        == Some(&now)
            });
            if !affected {
                return Err("Each chosen ally needs a current actual full/half spell outcome, not merely a declared target or resisted/negated result".into());
            }
            let hp = d
                .class_play
                .scene
                .health
                .get(target)
                .ok_or("Register recipient actual HP")?;
            let entries = d.class_play.combat.combat_state.temporary.get(target);
            let old = entries
                .and_then(|entries| entries.get(POOL))
                .filter(|pool| pool.expires > now)
                .map_or(0, |pool| pool.remaining);
            let other = hp
                .temporary
                .checked_sub(old)
                .ok_or("Reconcile actual temporary HP sources first")?;
            if other < 0 {
                return Err("Recorded Favor HP exceed actual temporary HP; reconcile the source ledger first".into());
            }
            let grant = d
                .class_play
                .combat
                .combat_state
                .spell_temporary_grants
                .get(casting)
                .and_then(|grants| grants.get(target));
            if let Some(grant) = grant.filter(|grant| grant.amount > 0) {
                let pool = entries
                    .and_then(|entries| entries.get(&grant.pool))
                    .ok_or("The spell's recorded temporary HP pool is no longer present")?;
                if grant.seconds != now
                    || grant.expires <= now
                    || grant.prior_remaining != 0
                    || grant.resulting_remaining != grant.amount
                    || grant.resulting_expires != grant.expires
                    || pool.remaining != grant.amount
                    || pool.expires != grant.expires
                    || old != 0
                    || other != grant.amount
                {
                    return Err("The spell's temporary HP overlap includes previous or changed pools; resolve their source history before applying Favor".into());
                }
                let keep_spell = if grant.amount == amount && grant.expires != expires {
                    let ruling=duration_ruling.as_ref().ok_or("Equal spell/Favor temporary HP with different durations require an explicit duration ruling")?;
                    facts.push(format!(
                        "{target}: equal-value duration ruling selects {}; source: {}",
                        ruling.selected, ruling.source
                    ));
                    ruling.selected == "spell"
                } else {
                    grant.amount >= amount
                };
                spell_choices.insert(target.clone(), (grant.pool.clone(), keep_spell));
            } else if amount > 0 && other > 0 {
                return Err("Other temporary HP lack an unchanged grant from this actual casting; their overlap cannot be inferred".into());
            }
        }
        let mut state = d.class_play.clone();
        for target in &targets {
            if let Some((spell_pool, keep_spell)) = spell_choices.get(target) {
                if *keep_spell {
                    facts.push(format!("{target}: retained this casting's {spell_pool} amount and duration; no additional Favor pool granted"));
                    continue;
                }
                let removed = state
                    .combat
                    .combat_state
                    .temporary
                    .get_mut(target)
                    .and_then(|entries| entries.remove(spell_pool))
                    .ok_or("Spell temporary HP pool disappeared during Favor application")?;
                let hp = state
                    .scene
                    .health
                    .get_mut(target)
                    .ok_or("Recipient HP unavailable")?;
                hp.temporary = hp
                    .temporary
                    .checked_sub(removed.remaining)
                    .filter(|value| *value >= 0)
                    .ok_or("Spell/Favor temporary HP reconciliation failed")?;
                facts.push(format!("{target}: selected Favor amount replaces this casting's {spell_pool}; its shorter or longer spell duration is not transferred"));
            }
            if amount > 0 {
                crate::combat::apply_temporary(
                    &mut state, target, POOL, amount, expires, &mut facts,
                )?;
            }
        }
        state.divine.deity_favor_uses.insert(
            casting.into(),
            pcgen_core::class_play::DeityFavorUse {
                equal_duration_ruling: duration_ruling,
                targets,
                seconds: now,
                spell_level: level,
                actual_class_level: class_level,
                source: source.trim().into(),
            },
        );
        facts.push(format!("Deity's Favor from {casting}: {amount} potential temporary HP with new expiration {expires}; a retained equal/larger same-source pool keeps its existing expiration. Actual class level {class_level}, effective spell level {level}. No new casting, action, spell slot or ability use spent. Source: {source}"));
        crate::feature_resolution::finish(state, true, facts)
    }

    pub fn select_favored_soul_deitys_favor(
        &self,
        d: &CharacterDraft,
        source: &str,
        historical_confirmed: bool,
    ) -> Result<PlayResult, String> {
        let focus_level = crate::bonus_feats::favored_soul_weapon_focus_levels(self.pack())
            .first()
            .copied()
            .ok_or("Favored Soul deity weapon feat track is absent from the active rules")?;
        if d.level_in_class("Favored Soul") < focus_level
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(format!(
                "Deity's Favor requires actual Favored Soul {focus_level} and a source"
            ));
        }
        if d.class_play.divine.favored_soul_deitys_favor.is_some() {
            return Err("Deity's Favor is already selected".into());
        }
        if !d.class_play.divine.favored_soul_weapon_feats.is_empty()
            || !d
                .class_play
                .divine
                .favored_soul_alternative_feats
                .is_empty()
        {
            return Err("Deity's Favor replaces both deity weapon bonus slots; existing original or alternative grants require historical retraining resolution first".into());
        }
        if d.level_in_class("Favored Soul") > focus_level && !historical_confirmed {
            return Err(format!(
                "Confirm this sourced replacement was selected at Favored Soul {focus_level}; this operation does not retrain later acquired feats"
            ));
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_deitys_favor = Some(source.trim().into());
        crate::feature_resolution::finish(state,true,vec![format!("Deity's Favor selected instead of both deity weapon feat grants. Deity favored-weapon proficiency remains; no temporary HP, spell or action granted. Source: {source}")])
    }

    pub(crate) fn favored_soul_weapon_focus_bonus(
        &self,
        d: &CharacterDraft,
        weapon: &pcgen_core::EquipmentDefinition,
        bab: i32,
    ) -> i32 {
        let levels = crate::bonus_feats::favored_soul_weapon_focus_levels(self.pack());
        self.favored_soul_weapon_bonus_for_levels(d, weapon, levels, "Weapon Focus", false, 1, bab)
    }

    pub(crate) fn favored_soul_weapon_specialization_bonus(
        &self,
        d: &CharacterDraft,
        weapon: &pcgen_core::EquipmentDefinition,
        bab: i32,
    ) -> i32 {
        let levels = crate::bonus_feats::favored_soul_weapon_specialization_levels(self.pack());
        self.favored_soul_weapon_bonus_for_levels(
            d,
            weapon,
            levels,
            "Weapon Specialization",
            true,
            2,
            bab,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn favored_soul_weapon_bonus_for_levels(
        &self,
        d: &CharacterDraft,
        weapon: &pcgen_core::EquipmentDefinition,
        slot_levels: &[u32],
        expected: &str,
        requires_focus: bool,
        bonus: i32,
        bab: i32,
    ) -> i32 {
        if d.class_play.divine.favored_soul_deitys_favor.is_some() || bab < 1 {
            return 0;
        }
        let class_level = d.level_in_class("Favored Soul");
        let Some(record) = slot_levels
            .iter()
            .copied()
            .filter(|at| class_level >= *at)
            .find_map(|at| d.class_play.divine.favored_soul_weapon_feats.get(&at))
        else {
            return 0;
        };
        if record.source.trim().is_empty()
            || !record.feat_name.eq_ignore_ascii_case(expected)
            || !(record.weapon.eq_ignore_ascii_case(&weapon.name)
                || weapon
                    .proficiency
                    .as_ref()
                    .is_some_and(|name| name.eq_ignore_ascii_case(&record.weapon)))
        {
            return 0;
        }
        if !self.pack().entities.iter().any(|entity| {
            entity.category == pcgen_core::EntityCategory::Feat
                && entity.id.key == record.feat_id
                && entity.name.eq_ignore_ascii_case(expected)
        }) {
            return 0;
        }
        let effects = self.apply_effects(d);
        let normalize = |name: &str| name.trim().to_ascii_lowercase().replace(' ', "_");
        let proficient = effects
            .weapon_proficiencies
            .contains(&normalize(&weapon.name))
            || weapon
                .proficiency
                .as_ref()
                .is_some_and(|name| effects.weapon_proficiencies.contains(&normalize(name)));
        if !proficient {
            return 0;
        }
        if requires_focus {
            let focus = self.pack().entities.iter().any(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case("Weapon Focus")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            });
            let matched = effects
                .choice_bindings
                .get("weapon_focus")
                .is_some_and(|choices| {
                    choices.iter().any(|name| {
                        name.eq_ignore_ascii_case(&weapon.name)
                            || weapon
                                .proficiency
                                .as_ref()
                                .is_some_and(|proficiency| name.eq_ignore_ascii_case(proficiency))
                    })
                });
            if !focus || !matched {
                return 0;
            }
        }
        bonus
    }

    pub fn acquire_favored_soul_alternative_feat(
        &self,
        d: &CharacterDraft,
        at: u32,
        name: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        self.acquire_favored_soul_alternative_feat_with_skill(d, at, name, None, source)
    }
    pub fn acquire_favored_soul_alternative_feat_with_skill(
        &self,
        d: &CharacterDraft,
        at: u32,
        name: &str,
        skill: Option<&str>,
        source: &str,
    ) -> Result<PlayResult, String> {
        if d.class_play.divine.favored_soul_deitys_favor.is_some() {
            return Err(
                "Deity's Favor replaces this original and alternative bonus feat slot".into(),
            );
        }
        let deity_levels = crate::bonus_feats::favored_soul_deity_weapon_levels(self.pack());
        let Some((original, key)) =
            crate::bonus_feats::favored_soul_deity_weapon_feat_for_level(self.pack(), at)
        else {
            return Err("Choose an acquired Favored Soul deity-weapon slot and source".into());
        };
        if d.level_in_class("Favored Soul") < at || source.trim().is_empty() || source.len() > 1000
        {
            return Err("Choose an acquired Favored Soul deity-weapon slot and source".into());
        }
        if d.class_play
            .divine
            .favored_soul_weapon_feats
            .contains_key(&at)
            || d.class_play
                .divine
                .favored_soul_alternative_feats
                .contains_key(&at)
        {
            return Err("This class bonus feat slot is already spent".into());
        }
        let frame = d
            .advancement
            .iter()
            .find(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Favored Soul") && lane.class_level == at
                })
            })
            .ok_or("The Favored Soul acquisition frame is unavailable")?;
        if frame.character_level != d.total_level() {
            return Err("Historical alternative-feat acquisition requires its original ability, skill, BAB and feat snapshot; current later prerequisites cannot qualify it".into());
        }
        let weapon = favored_weapon(self.pack(), d)?.ok_or("Acquire Favored Soul first")?;
        let original_entity = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case(original)
            })
            .ok_or("Original weapon feat unavailable")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !crate::effects::ability_matches_draft(self.pack(), d, original_entity)
            || !snapshot.choice_bindings.get(key).is_some_and(|choices| {
                choices
                    .iter()
                    .any(|choice| choice.eq_ignore_ascii_case(&weapon))
            })
        {
            return Err("An alternative requires the original feat already possessed for the deity's favored weapon before this acquisition".into());
        }
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && (entity.name.eq_ignore_ascii_case(name)
                        || entity.id.key.eq_ignore_ascii_case(name))
            })
            .ok_or("Select a cataloged alternative feat")?;
        let skill_focus = feat.name.eq_ignore_ascii_case("Skill Focus");
        let choice = if skill_focus {
            let skill = skill.ok_or("Select the actual catalog skill for Skill Focus")?;
            let definition = self
                .pack()
                .skills
                .values()
                .find(|definition| {
                    definition.id.eq_ignore_ascii_case(skill)
                        || definition.name.eq_ignore_ascii_case(skill)
                })
                .ok_or("Unknown Skill Focus skill")?;
            Some(pcgen_core::tactics::ClassFeatChoice::Skill {
                name: definition.name.clone(),
            })
        } else {
            if skill.is_some() {
                return Err("This alternative does not accept a skill target".into());
            }
            None
        };
        if crate::effects::ability_matches_draft(self.pack(), d, feat) {
            if !skill_focus {
                return Err("The alternative feat is already possessed; its repeatable acquisition requires a source-specific rule".into());
            }
            let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(self.pack());
            let dragon_slots = crate::bonus_feats::dragon_shaman_skill_focus_levels(self.pack());
            let native_prior = d
                .class_play
                .divine
                .favored_soul_alternative_feats
                .iter()
                .any(|(level, record)| {
                    deity_levels.contains(level)
                        && d.level_in_class("Favored Soul") >= *level
                        && record.acquisition.feat_id == feat.id.key
                });
            let general_prior = d.abilities.iter().any(|(_, id)| {
                id.eq_ignore_ascii_case(&feat.id.key) || id.eq_ignore_ascii_case(&feat.name)
            });
            let other_class_prior = d.scout_bonus_feats.iter().any(|(level, record)| {
                scout_slots.contains(level)
                    && d.level_in_class("Scout") >= *level
                    && record.feat_name.eq_ignore_ascii_case("Skill Focus")
            }) || d.dragon_skill_focus.iter().any(|(level, _)| {
                dragon_slots.contains(level) && d.level_in_class("Dragon Shaman") >= *level
            });
            if !native_prior || general_prior || other_class_prior {
                return Err("Mixed-source repeated Skill Focus still requires complete target provenance before another acquisition".into());
            }
            if d.class_play
                .divine
                .favored_soul_alternative_feats
                .values()
                .any(|record| {
                    record.acquisition.feat_id == feat.id.key && record.acquisition.choice == choice
                })
            {
                return Err("Skill Focus cannot be selected again for the same skill".into());
            }
        }
        if !skill_focus
            && feat
                .effects
                .iter()
                .any(|effect| matches!(&effect.action, pcgen_core::EffectAction::Choose { .. }))
        {
            return Err(
                "This alternative needs a target-choice binding not yet supported by this resolver"
                    .into(),
            );
        }
        let state = self.apply_effects(d);
        let mut qualified = d.clone();
        qualified.stats = snapshot.stats.clone();
        for requirement in &feat.requirements {
            match crate::effects::predicate_result(Some(requirement), &qualified, &state) {
                Some(true) => {}
                Some(false) => {
                    return Err(
                        "The alternative feat prerequisite is not met at acquisition".into(),
                    )
                }
                None => {
                    return Err(
                        "The alternative feat prerequisite is unresolved at acquisition".into(),
                    )
                }
            }
        }
        let mut play = d.class_play.clone();
        play.divine.favored_soul_alternative_feats.insert(
            at,
            pcgen_core::class_play::FavoredSoulAlternativeFeat {
                original_feat: original.into(),
                weapon: weapon.clone(),
                source: source.trim().into(),
                acquisition: pcgen_core::tactics::ClassFeatAcquisition {
                    choice,
                    feat_id: feat.id.key.clone(),
                    feat_name: feat.name.clone(),
                    recorded_character_level: d.total_level(),
                    scores_at_recording: snapshot.stats,
                    bab_at_recording: snapshot.base_attack_bonus,
                    skill_ranks_at_recording: d.skills.clone(),
                    held_abilities_at_recording: state.active_abilities,
                },
            },
        );
        crate::feature_resolution::finish(play,true,vec![format!("Favored Soul {at}: {} selected instead of already possessed {original} ({weapon}); acquisition prerequisites and prior abilities captured. No general feat slot spent. Source: {source}",feat.name)])
    }

    pub fn acquire_favored_soul_weapon_feat(
        &self,
        d: &CharacterDraft,
        at: u32,
        source: &str,
        historical_confirmed: bool,
    ) -> Result<PlayResult, String> {
        if d.class_play.divine.favored_soul_deitys_favor.is_some() {
            return Err("Deity's Favor replaces both deity weapon feat grants".into());
        }
        let deity_levels = crate::bonus_feats::favored_soul_deity_weapon_levels(self.pack());
        let Some((name, key)) =
            crate::bonus_feats::favored_soul_deity_weapon_feat_for_level(self.pack(), at)
        else {
            return Err(format!(
                "Choose acquired Favored Soul level {} and a source for the deity weapon feat",
                crate::bonus_feats::format_level_list(&deity_levels, "or")
            ));
        };
        if d.level_in_class("Favored Soul") < at || source.trim().is_empty() || source.len() > 1000
        {
            return Err(format!(
                "Choose acquired Favored Soul level {} and a source for the deity weapon feat",
                crate::bonus_feats::format_level_list(&deity_levels, "or")
            ));
        }
        if d.class_play
            .divine
            .favored_soul_weapon_feats
            .contains_key(&at)
            || d.class_play
                .divine
                .favored_soul_alternative_feats
                .contains_key(&at)
        {
            return Err("This acquired deity weapon feat is already recorded".into());
        }
        if d.level_in_class("Favored Soul") > at && !historical_confirmed {
            return Err(
                "Confirm that this deity and favored weapon match the actual earlier acquisition",
            )?;
        }
        let weapon = favored_weapon(self.pack(), d)?.ok_or("Acquire Favored Soul first")?;
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case(name)
            })
            .ok_or("The corresponding native feat is unavailable")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if crate::effects::ability_matches_draft(self.pack(), d, feat)
            && snapshot
                .choice_bindings
                .get(key)
                .is_none_or(|choices| choices.is_empty())
        {
            return Err("Resolve the existing weapon feat target before determining whether the deity weapon feat is already possessed".into());
        }
        let already = crate::effects::ability_matches_draft(self.pack(), d, feat)
            && snapshot.choice_bindings.get(key).is_some_and(|choices| {
                choices
                    .iter()
                    .any(|choice| choice.eq_ignore_ascii_case(&weapon))
            });
        if already {
            return Err("The matching weapon feat is already possessed; the source permits another feat, whose conditional acquisition needs its separate resolver".into());
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_weapon_feats.insert(
            at,
            pcgen_core::class_play::FavoredSoulWeaponFeat {
                feat_id: feat.id.key.clone(),
                feat_name: name.into(),
                weapon: weapon.clone(),
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Favored Soul {at}: {name} for {weapon} acquired as the class's deity-weapon grant. No general feat slot, action or resource spent. Source: {source}")])
    }

    pub fn favored_soul_flight(
        &self,
        d: &CharacterDraft,
    ) -> Result<pcgen_core::movement::PermanentWingFlight, String> {
        flight(d)?.ok_or("Permanent wings require actual Favored Soul 17".into())
    }
    pub fn select_favored_soul_wings(
        &self,
        d: &CharacterDraft,
        appearance: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Favored Soul") < 17
            || moral_axis(d)? != 0
            || !matches!(appearance, "feathered" | "batlike")
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("A Favored Soul 17 neither good nor evil chooses feathered or batlike wings with a source".into());
        }
        if d.class_play.divine.favored_soul_wing_choice.is_some() {
            return Err(
                "Wing appearance has already been chosen; ordinary reselection is not permitted"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_wing_choice =
            Some(pcgen_core::class_play::FavoredSoulWingChoice {
                appearance: appearance.into(),
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec![format!("Favored Soul neutral moral-axis wings: {appearance}. Permanent extraordinary wings; no duration, action, spell slot or PP expenditure. Source: {source}")])
    }

    pub fn select_favored_soul_dr(
        &self,
        d: &CharacterDraft,
        bypass: &str,
        source: &str,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Favored Soul") < 20
            || law_axis(d)? != 0
            || !matches!(bypass, "silver" | "cold_iron")
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("A Favored Soul 20 neither lawful nor chaotic chooses silver or cold iron with a source".into());
        }
        if d.class_play.divine.favored_soul_dr_choice.is_some() {
            return Err(
                "The capstone DR choice is already recorded; ordinary reselection is not permitted"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_dr_choice = Some(pcgen_core::class_play::FavoredSoulDrChoice {
            bypass: bypass.into(),
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Favored Soul neutral-axis capstone DR choice: 10/{bypass}. No action or resource spent. Source: {source}")])
    }
    pub fn record_favored_soul_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err("Record the actual supernatural suppression or resumption cause".into());
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_suppression = if suppressed {
            Some(source.trim().into())
        } else {
            None
        };
        crate::feature_resolution::finish(state,true,vec![format!("Favored Soul supernatural DR suppression {suppressed}. Extraordinary resistance choices remain. No automatic antimagic detection or resource recovery. Source: {source}")])
    }

    pub fn select_favored_soul_resistance(
        &self,
        d: &CharacterDraft,
        at: u32,
        energy: Energy,
        source: &str,
        historical_confirmed: bool,
    ) -> Result<PlayResult, String> {
        validate_resistance_choices(d)?;
        if ![5, 10, 15].contains(&at)
            || d.level_in_class("Favored Soul") < at
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Choose an acquired actual Favored Soul level 5, 10 or 15 and source".into(),
            );
        }
        if d.class_play
            .divine
            .favored_soul_resistances
            .contains_key(&at)
            || d.class_play
                .divine
                .favored_soul_resistances
                .values()
                .any(|choice| choice.energy == energy)
        {
            return Err(
                "An acquired resistance choice cannot be overwritten or repeat another chosen type"
                    .into(),
            );
        }
        if d.level_in_class("Favored Soul") > at && !historical_confirmed {
            return Err("Confirm the sourced historical choice when recording an earlier Favored Soul acquisition".into());
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_resistances.insert(
            at,
            FavoredSoulResistanceChoice {
                energy,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Favored Soul {at}: resistance 10 to {energy:?} selected. No action, recovery or resource spent; casting advancement alone grants no choice. Source: {source}")])
    }
    pub fn require_favored_soul_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<(), String> {
        if before.class_play.divine.favored_soul_resistances
            != after.class_play.divine.favored_soul_resistances
            || before.class_play.divine.favored_soul_weapon_feats
                != after.class_play.divine.favored_soul_weapon_feats
            || before.class_play.divine.favored_soul_alternative_feats
                != after.class_play.divine.favored_soul_alternative_feats
            || before.class_play.divine.favored_soul_deitys_favor
                != after.class_play.divine.favored_soul_deitys_favor
            || before.class_play.divine.deity_favor_uses != after.class_play.divine.deity_favor_uses
            || before.class_play.divine.favored_soul_wing_choice
                != after.class_play.divine.favored_soul_wing_choice
            || before.class_play.divine.favored_soul_dr_choice
                != after.class_play.divine.favored_soul_dr_choice
            || before.class_play.divine.favored_soul_suppression
                != after.class_play.divine.favored_soul_suppression
        {
            return Err("Use native Favored Soul resistance acquisition; ordinary editing cannot rewrite permanent choices".into());
        }
        Ok(())
    }
}
