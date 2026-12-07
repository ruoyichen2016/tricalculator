//! Complete Divine p.8: actual class-level, source-bound resistance choices.
use crate::{class_play::PlayResult, CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::{
    class_play::{CastEffect, DeityFavorDurationRuling, FavoredSoulResistanceChoice, Protections},
    magic::Energy,
    CompiledEntity, CompiledRulePack,
};
pub(crate) use pcgen_engine_core::play_queries::favored_soul::{
    damage_reduction, favored_weapon, flight, validate_resistance_choices,
};
use pcgen_engine_core::play_queries::favored_soul::{law_axis, moral_axis};

const DEITYS_FAVOR_POOL: &str = "Deity's Favor";

#[derive(Debug, Clone, Copy)]
struct FavoredSoulWeaponBonusSpec<'a> {
    slot_levels: &'a [u32],
    expected: &'a str,
    requires_focus: bool,
    bonus: i32,
    bab: i32,
}

struct FavorRecipientContext<'a> {
    casting: &'a str,
    cast: &'a CastEffect,
    now: u64,
    amount: i64,
    expires: u64,
    duration_ruling: Option<&'a DeityFavorDurationRuling>,
}

fn normalize_expired_temporary_pools(
    normalized: &mut CharacterDraft,
    targets: &std::collections::BTreeSet<String>,
    now: u64,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    for target in targets {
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
                return Err(EngineError::rule_failure(
                    "Negative temporary HP pool requires reconciliation",
                ));
            }
            let hp = normalized
                .class_play
                .scene
                .health
                .get_mut(target)
                .ok_or_else(|| EngineError::missing_evidence("Register recipient actual HP"))?;
            let next = hp
                .temporary
                .checked_sub(remaining)
                .filter(|value| *value >= 0)
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "Expired temporary HP exceed actual temporary HP; reconcile the source ledger first",
                    )
                })?;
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
            facts.push(format!(
                "{target}: expired {name} pool removed before Deity's Favor; {remaining} remaining temporary HP removed"
            ));
        }
    }
    Ok(())
}

fn validate_deitys_favor_recipients(
    d: &CharacterDraft,
    targets: &std::collections::BTreeSet<String>,
    ctx: &FavorRecipientContext<'_>,
    facts: &mut Vec<String>,
) -> EngineResult<std::collections::BTreeMap<String, (String, bool)>> {
    let mut spell_choices = std::collections::BTreeMap::new();
    for target in targets {
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register the selected ally"))?;
        if actor.dead || target != "self" && !actor.allied {
            return Err(EngineError::rule_failure(
                "Choose a surviving actual ally, including self if affected",
            ));
        }
        let affected = ctx.cast.resolved.iter().any(|(event, outcome)| {
            let target_matches = event.split_once(':').is_some_and(|(_, id)| id == target);
            target_matches
                && matches!(outcome.effect.as_str(), "full" | "half")
                && !outcome.resisted
                && d.class_play
                    .scene
                    .spell_defense_times
                    .get(ctx.casting)
                    .and_then(|times| times.get(event))
                    == Some(&ctx.now)
        });
        if !affected {
            return Err(EngineError::rule_failure(
                "Each chosen ally needs a current actual full/half spell outcome, not merely a declared target or resisted/negated result",
            ));
        }
        let hp = d
            .class_play
            .scene
            .health
            .get(target)
            .ok_or_else(|| EngineError::missing_evidence("Register recipient actual HP"))?;
        let entries = d.class_play.combat.combat_state.temporary.get(target);
        let old = entries
            .and_then(|entries| entries.get(DEITYS_FAVOR_POOL))
            .filter(|pool| pool.expires > ctx.now)
            .map_or(0, |pool| pool.remaining);
        let other = hp
            .temporary
            .checked_sub(old)
            .ok_or_else(|| EngineError::overflow("Reconcile actual temporary HP sources first"))?;
        if other < 0 {
            return Err(EngineError::rule_failure(
                "Recorded Favor HP exceed actual temporary HP; reconcile the source ledger first",
            ));
        }
        let grant = d
            .class_play
            .combat
            .combat_state
            .spell_temporary_grants
            .get(ctx.casting)
            .and_then(|grants| grants.get(target));
        if let Some(grant) = grant.filter(|grant| grant.amount > 0) {
            let pool = entries
                .and_then(|entries| entries.get(&grant.pool))
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "The spell's recorded temporary HP pool is no longer present",
                    )
                })?;
            if grant.seconds != ctx.now
                || grant.expires <= ctx.now
                || grant.prior_remaining != 0
                || grant.resulting_remaining != grant.amount
                || grant.resulting_expires != grant.expires
                || pool.remaining != grant.amount
                || pool.expires != grant.expires
                || old != 0
                || other != grant.amount
            {
                return Err(EngineError::rule_failure(
                    "The spell's temporary HP overlap includes previous or changed pools; resolve their source history before applying Favor",
                ));
            }
            let keep_spell = if grant.amount == ctx.amount && grant.expires != ctx.expires {
                let ruling = ctx.duration_ruling.ok_or_else(|| {
                    EngineError::needs_ruling(
                        "Equal spell/Favor temporary HP with different durations require an explicit duration ruling",
                    )
                })?;
                facts.push(format!(
                    "{target}: equal-value duration ruling selects {}; source: {}",
                    ruling.selected, ruling.source
                ));
                ruling.selected == "spell"
            } else {
                grant.amount >= ctx.amount
            };
            spell_choices.insert(target.clone(), (grant.pool.clone(), keep_spell));
        } else if ctx.amount > 0 && other > 0 {
            return Err(EngineError::missing_evidence(
                "Other temporary HP lack an unchanged grant from this actual casting; their overlap cannot be inferred",
            ));
        }
    }
    Ok(spell_choices)
}

fn validate_repeated_alternative_feat(
    pack: &CompiledRulePack,
    d: &CharacterDraft,
    feat: &CompiledEntity,
    skill_focus: bool,
    deity_levels: &[u32],
    choice: &Option<pcgen_core::tactics::ClassFeatChoice>,
) -> EngineResult<()> {
    if !crate::effects::ability_matches_draft(pack, d, feat) {
        return Ok(());
    }
    if !skill_focus {
        return Err(EngineError::rule_failure(
            "The alternative feat is already possessed; its repeatable acquisition requires a source-specific rule",
        ));
    }
    let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(pack);
    let dragon_slots = crate::bonus_feats::dragon_shaman_skill_focus_levels(pack);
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
        return Err(EngineError::missing_evidence(
            "Mixed-source repeated Skill Focus still requires complete target provenance before another acquisition",
        ));
    }
    if d.class_play
        .divine
        .favored_soul_alternative_feats
        .values()
        .any(|record| {
            record.acquisition.feat_id == feat.id.key && record.acquisition.choice == *choice
        })
    {
        return Err(EngineError::rule_failure(
            "Skill Focus cannot be selected again for the same skill",
        ));
    }
    Ok(())
}

fn commit_deitys_favor_pools(
    state: &mut pcgen_core::class_play::ClassPlay,
    targets: &std::collections::BTreeSet<String>,
    spell_choices: &std::collections::BTreeMap<String, (String, bool)>,
    amount: i64,
    expires: u64,
    facts: &mut Vec<String>,
) -> EngineResult<()> {
    for target in targets {
        if let Some((spell_pool, keep_spell)) = spell_choices.get(target) {
            if *keep_spell {
                facts.push(format!(
                    "{target}: retained this casting's {spell_pool} amount and duration; no additional Favor pool granted"
                ));
                continue;
            }
            let removed = state
                .combat
                .combat_state
                .temporary
                .get_mut(target)
                .and_then(|entries| entries.remove(spell_pool))
                .ok_or_else(|| {
                    EngineError::rule_failure(
                        "Spell temporary HP pool disappeared during Favor application",
                    )
                })?;
            let hp = state
                .scene
                .health
                .get_mut(target)
                .ok_or_else(|| EngineError::missing_evidence("Recipient HP unavailable"))?;
            hp.temporary = hp
                .temporary
                .checked_sub(removed.remaining)
                .filter(|value| *value >= 0)
                .ok_or_else(|| {
                    EngineError::rule_failure("Spell/Favor temporary HP reconciliation failed")
                })?;
            facts.push(format!(
                "{target}: selected Favor amount replaces this casting's {spell_pool}; its shorter or longer spell duration is not transferred"
            ));
        }
        if amount > 0 {
            crate::combat::apply_temporary(
                state,
                target,
                DEITYS_FAVOR_POOL,
                amount,
                expires,
                facts,
            )?;
        }
    }
    Ok(())
}

fn resolve_alternative_feat_choice(
    pack: &CompiledRulePack,
    skill_focus: bool,
    skill: Option<&str>,
) -> EngineResult<Option<pcgen_core::tactics::ClassFeatChoice>> {
    if !skill_focus {
        if skill.is_some() {
            return Err(EngineError::invalid_input(
                "This alternative does not accept a skill target",
            ));
        }
        return Ok(None);
    }
    let skill = skill.ok_or_else(|| {
        EngineError::invalid_input("Select the actual catalog skill for Skill Focus")
    })?;
    let definition = pack
        .skills
        .values()
        .find(|definition| {
            definition.id.eq_ignore_ascii_case(skill) || definition.name.eq_ignore_ascii_case(skill)
        })
        .ok_or_else(|| EngineError::invalid_input("Unknown Skill Focus skill"))?;
    Ok(Some(pcgen_core::tactics::ClassFeatChoice::Skill {
        name: definition.name.clone(),
    }))
}

pub(crate) fn add_energy_resistance(
    d: &CharacterDraft,
    protections: &mut Protections,
) -> EngineResult<()> {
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
impl Engine {
    pub fn apply_deitys_favor(
        &self,
        d: &CharacterDraft,
        casting: &str,
        targets: std::collections::BTreeSet<String>,
        source: &str,
    ) -> EngineResult<PlayResult> {
        self.apply_deitys_favor_with_duration_ruling(d, casting, targets, source, None)
    }

    pub fn apply_deitys_favor_with_duration_ruling(
        &self,
        d: &CharacterDraft,
        casting: &str,
        targets: std::collections::BTreeSet<String>,
        source: &str,
        equal_duration: Option<(&str, &str)>,
    ) -> EngineResult<PlayResult> {
        let mut next_ledger = d.encounter_ledger.clone();
        crate::primitives::timed::sync_ledger_clock_from_seconds(
            &mut next_ledger,
            d.class_play.scene.encounter.seconds,
        )?;
        let pool_id = pcgen_core::mechanisms::PoolId::new(
            crate::necromancy::ledger::FAVORED_SOUL_DEITYS_FAVOR_POOL_ID,
        );
        let _ = crate::necromancy::ledger::require_ledger_pool_available(
            &next_ledger,
            &pcgen_core::mechanisms::ActorId::new("self"),
            &pool_id,
            "No daily Deity's Favor uses remain in EncounterLedger",
        )?;
        let duration_ruling = equal_duration
            .map(|(selected, evidence)| {
                if !matches!(selected, "spell" | "favor")
                    || evidence.trim().is_empty()
                    || evidence.len() > 1000
                {
                    return Err(EngineError::invalid_input(
                        "Equal-value duration ruling requires spell or favor and a bounded ruling source",
                    ));
                }
                Ok(DeityFavorDurationRuling {
                    selected: selected.into(),
                    source: evidence.trim().into(),
                })
            })
            .transpose()?;
        let focus_level = crate::bonus_feats::favored_soul_weapon_focus_levels(self.pack())
            .first()
            .copied()
            .ok_or_else(|| {
                EngineError::rule_data(
                    "Favored Soul deity weapon feat track is absent from the active rules",
                )
            })?;
        let spec_level = crate::bonus_feats::favored_soul_weapon_specialization_levels(self.pack())
            .first()
            .copied()
            .ok_or_else(|| {
                EngineError::rule_data(
                    "Favored Soul deity weapon specialization track is absent from the active rules",
                )
            })?;
        let class_level = d.level_in_class("Favored Soul");
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Select Deity's Favor and record the actual spell benefit source",
            ));
        }
        if class_level < focus_level || d.class_play.divine.favored_soul_deitys_favor.is_none() {
            return Err(EngineError::rule_failure(
                "Select Deity's Favor and record the actual spell benefit source",
            ));
        }
        if d.class_play.divine.deity_favor_uses.contains_key(casting) {
            return Err(EngineError::rule_failure(
                "Deity's Favor recipients were already chosen for this casting",
            ));
        }
        if targets.is_empty()
            || targets.len() > 1000
            || class_level < spec_level && targets.len() > 1
        {
            return Err(EngineError::rule_failure(format!(
                "Choose one affected ally; actual Favored Soul {spec_level} permits multiple affected allies"
            )));
        }
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(casting)
            .ok_or_else(|| {
                EngineError::missing_evidence("Select an actual native Favored Soul spell casting")
            })?;
        if cast.source_class.as_deref() != Some("Favored Soul")
            || cast.caster_actor.as_deref().unwrap_or("self") != "self"
            || !matches!(&cast.origin, pcgen_core::class_play::EffectOrigin::Spell)
            || cast.donor_source_class.is_some()
        {
            return Err(EngineError::rule_failure(
                "Deity's Favor requires an own Favored Soul spell, not an SLA, power or directly transferred donor spell",
            ));
        }
        if cast.round != 1 {
            return Err(EngineError::rule_failure(
                "Deity's Favor requires the initial spell resolution, not a later recurring round",
            ));
        }
        let level = cast
            .original_effective_spell_level
            .or(cast.original_base_spell_level)
            .ok_or_else(|| {
                EngineError::missing_evidence(
                    "The actual casting lacks original spell-level evidence",
                )
            })?;
        if level > 9 {
            return Err(EngineError::invalid_input(
                "Unsupported Deity's Favor spell level",
            ));
        }
        let now = d.class_play.scene.encounter.seconds;
        let amount = i64::from(level) * 3;
        let expires = now
            .checked_add(u64::from(level) * 60)
            .ok_or_else(|| EngineError::overflow("Deity's Favor duration overflow"))?;
        // Normalize only the selected recipients' expired pools. All changes stay
        // private until every recipient and casting condition has succeeded.
        let mut normalized = d.clone();
        let mut facts = vec![];
        normalize_expired_temporary_pools(&mut normalized, &targets, now, &mut facts)?;
        let ctx = FavorRecipientContext {
            casting,
            cast,
            now,
            amount,
            expires,
            duration_ruling: duration_ruling.as_ref(),
        };
        let spell_choices =
            validate_deitys_favor_recipients(&normalized, &targets, &ctx, &mut facts)?;
        let mut state = normalized.class_play;
        commit_deitys_favor_pools(
            &mut state,
            &targets,
            &spell_choices,
            amount,
            expires,
            &mut facts,
        )?;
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
        facts.push(format!(
            "Deity's Favor from {casting}: {amount} potential temporary HP with new expiration {expires}; a retained equal/larger same-source pool keeps its existing expiration. Actual class level {class_level}, effective spell level {level}. No new casting, action, spell slot or ability use spent. Source: {source}"
        ));
        let mut play = crate::feature_resolution::finish(state, true, facts)?;
        let recorded = u32::try_from(play.state.divine.deity_favor_uses.len()).unwrap_or(u32::MAX);
        let _ = crate::necromancy::ledger::spend_or_sync_custom_daily_pool(
            &mut next_ledger,
            &mut play.state,
            &pool_id,
            crate::necromancy::ledger::DEITYS_FAVOR_MIRROR_KEY,
            recorded,
        )?;
        crate::necromancy::ledger::sync_divine_to_ledger(self, d, &play.state, &mut next_ledger)?;
        play.ledger = Some(next_ledger);
        Ok(play)
    }

    pub fn select_favored_soul_deitys_favor(
        &self,
        d: &CharacterDraft,
        source: &str,
        historical_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        let focus_level = crate::bonus_feats::favored_soul_weapon_focus_levels(self.pack())
            .first()
            .copied()
            .ok_or_else(|| {
                EngineError::rule_data(
                    "Favored Soul deity weapon feat track is absent from the active rules",
                )
            })?;
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(format!(
                "Deity's Favor requires actual Favored Soul {focus_level} and a source"
            )));
        }
        if d.level_in_class("Favored Soul") < focus_level {
            return Err(EngineError::rule_failure(format!(
                "Deity's Favor requires actual Favored Soul {focus_level} and a source"
            )));
        }
        if d.class_play.divine.favored_soul_deitys_favor.is_some() {
            return Err(EngineError::rule_failure(
                "Deity's Favor is already selected",
            ));
        }
        if !d.class_play.divine.favored_soul_weapon_feats.is_empty()
            || !d
                .class_play
                .divine
                .favored_soul_alternative_feats
                .is_empty()
        {
            return Err(EngineError::rule_failure(
                "Deity's Favor replaces both deity weapon bonus slots; existing original or alternative grants require historical retraining resolution first",
            ));
        }
        if d.level_in_class("Favored Soul") > focus_level && !historical_confirmed {
            return Err(EngineError::missing_evidence(format!(
                "Confirm this sourced replacement was selected at Favored Soul {focus_level}; this operation does not retrain later acquired feats"
            )));
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_deitys_favor = Some(source.trim().into());
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Deity's Favor selected instead of both deity weapon feat grants. Deity favored-weapon proficiency remains; no temporary HP, spell or action granted. Source: {source}"
            )],
        )
    }

    pub(crate) fn favored_soul_weapon_focus_bonus(
        &self,
        d: &CharacterDraft,
        weapon: &pcgen_core::EquipmentDefinition,
        bab: i32,
    ) -> i32 {
        let levels = crate::bonus_feats::favored_soul_weapon_focus_levels(self.pack());
        self.favored_soul_weapon_bonus_for_levels(
            d,
            weapon,
            FavoredSoulWeaponBonusSpec {
                slot_levels: levels,
                expected: "Weapon Focus",
                requires_focus: false,
                bonus: 1,
                bab,
            },
        )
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
            FavoredSoulWeaponBonusSpec {
                slot_levels: levels,
                expected: "Weapon Specialization",
                requires_focus: true,
                bonus: 2,
                bab,
            },
        )
    }

    fn favored_soul_weapon_bonus_for_levels(
        &self,
        d: &CharacterDraft,
        weapon: &pcgen_core::EquipmentDefinition,
        spec: FavoredSoulWeaponBonusSpec<'_>,
    ) -> i32 {
        let FavoredSoulWeaponBonusSpec {
            slot_levels,
            expected,
            requires_focus,
            bonus,
            bab,
        } = spec;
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
    ) -> EngineResult<PlayResult> {
        self.acquire_favored_soul_alternative_feat_with_skill(d, at, name, None, source)
    }
    pub fn acquire_favored_soul_alternative_feat_with_skill(
        &self,
        d: &CharacterDraft,
        at: u32,
        name: &str,
        skill: Option<&str>,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if d.class_play.divine.favored_soul_deitys_favor.is_some() {
            return Err(EngineError::rule_failure(
                "Deity's Favor replaces this original and alternative bonus feat slot",
            ));
        }
        let deity_levels = crate::bonus_feats::favored_soul_deity_weapon_levels(self.pack());
        let Some((original, key)) =
            crate::bonus_feats::favored_soul_deity_weapon_feat_for_level(self.pack(), at)
        else {
            return Err(EngineError::invalid_input(
                "Choose an acquired Favored Soul deity-weapon slot and source",
            ));
        };
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Choose an acquired Favored Soul deity-weapon slot and source",
            ));
        }
        if d.level_in_class("Favored Soul") < at {
            return Err(EngineError::rule_failure(
                "Choose an acquired Favored Soul deity-weapon slot and source",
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
            return Err(EngineError::rule_failure(
                "This class bonus feat slot is already spent",
            ));
        }
        let frame = d
            .advancement
            .iter()
            .find(|frame| {
                frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Favored Soul") && lane.class_level == at
                })
            })
            .ok_or_else(|| {
                EngineError::missing_evidence("The Favored Soul acquisition frame is unavailable")
            })?;
        if frame.character_level != d.total_level() {
            return Err(EngineError::missing_evidence(
                "Historical alternative-feat acquisition requires its original ability, skill, BAB and feat snapshot; current later prerequisites cannot qualify it",
            ));
        }
        let weapon = favored_weapon(self.pack(), d)?
            .ok_or_else(|| EngineError::rule_failure("Acquire Favored Soul first"))?;
        let original_entity = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case(original)
            })
            .ok_or_else(|| EngineError::rule_data("Original weapon feat unavailable"))?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if !crate::effects::ability_matches_draft(self.pack(), d, original_entity)
            || !snapshot.choice_bindings.get(key).is_some_and(|choices| {
                choices
                    .iter()
                    .any(|choice| choice.eq_ignore_ascii_case(&weapon))
            })
        {
            return Err(EngineError::rule_failure(
                "An alternative requires the original feat already possessed for the deity's favored weapon before this acquisition",
            ));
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
            .ok_or_else(|| EngineError::invalid_input("Select a cataloged alternative feat"))?;
        let skill_focus = feat.name.eq_ignore_ascii_case("Skill Focus");
        let choice = resolve_alternative_feat_choice(self.pack(), skill_focus, skill)?;
        validate_repeated_alternative_feat(
            self.pack(),
            d,
            feat,
            skill_focus,
            &deity_levels,
            &choice,
        )?;
        if !skill_focus
            && feat
                .effects
                .iter()
                .any(|effect| matches!(&effect.action, pcgen_core::EffectAction::Choose { .. }))
        {
            return Err(EngineError::not_implemented(
                "This alternative needs a target-choice binding not yet supported by this resolver",
            ));
        }
        let state = self.apply_effects(d);
        let mut qualified = d.clone();
        qualified.stats = snapshot.stats.clone();
        for requirement in &feat.requirements {
            match crate::effects::predicate_result(Some(requirement), &qualified, &state) {
                Some(true) => {}
                Some(false) => {
                    return Err(EngineError::rule_failure(
                        "The alternative feat prerequisite is not met at acquisition",
                    ));
                }
                None => {
                    return Err(EngineError::missing_evidence(
                        "The alternative feat prerequisite is unresolved at acquisition",
                    ));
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
        crate::feature_resolution::finish(
            play,
            true,
            vec![format!(
                "Favored Soul {at}: {} selected instead of already possessed {original} ({weapon}); acquisition prerequisites and prior abilities captured. No general feat slot spent. Source: {source}",
                feat.name
            )],
        )
    }

    pub fn acquire_favored_soul_weapon_feat(
        &self,
        d: &CharacterDraft,
        at: u32,
        source: &str,
        historical_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        if d.class_play.divine.favored_soul_deitys_favor.is_some() {
            return Err(EngineError::rule_failure(
                "Deity's Favor replaces both deity weapon feat grants",
            ));
        }
        let deity_levels = crate::bonus_feats::favored_soul_deity_weapon_levels(self.pack());
        let Some((name, key)) =
            crate::bonus_feats::favored_soul_deity_weapon_feat_for_level(self.pack(), at)
        else {
            return Err(EngineError::invalid_input(format!(
                "Choose acquired Favored Soul level {} and a source for the deity weapon feat",
                crate::bonus_feats::format_level_list(&deity_levels, "or")
            )));
        };
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(format!(
                "Choose acquired Favored Soul level {} and a source for the deity weapon feat",
                crate::bonus_feats::format_level_list(&deity_levels, "or")
            )));
        }
        if d.level_in_class("Favored Soul") < at {
            return Err(EngineError::rule_failure(format!(
                "Choose acquired Favored Soul level {} and a source for the deity weapon feat",
                crate::bonus_feats::format_level_list(&deity_levels, "or")
            )));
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
            return Err(EngineError::rule_failure(
                "This acquired deity weapon feat is already recorded",
            ));
        }
        if d.level_in_class("Favored Soul") > at && !historical_confirmed {
            return Err(EngineError::missing_evidence(
                "Confirm that this deity and favored weapon match the actual earlier acquisition",
            ));
        }
        let weapon = favored_weapon(self.pack(), d)?
            .ok_or_else(|| EngineError::rule_failure("Acquire Favored Soul first"))?;
        let feat = self
            .pack()
            .entities
            .iter()
            .find(|entity| {
                entity.category == pcgen_core::EntityCategory::Feat
                    && entity.name.eq_ignore_ascii_case(name)
            })
            .ok_or_else(|| {
                EngineError::rule_data("The corresponding native feat is unavailable")
            })?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(EngineError::rule_failure(snapshot.diagnostics.join("; ")));
        }
        if crate::effects::ability_matches_draft(self.pack(), d, feat)
            && snapshot
                .choice_bindings
                .get(key)
                .is_none_or(|choices| choices.is_empty())
        {
            return Err(EngineError::missing_evidence(
                "Resolve the existing weapon feat target before determining whether the deity weapon feat is already possessed",
            ));
        }
        let already = crate::effects::ability_matches_draft(self.pack(), d, feat)
            && snapshot.choice_bindings.get(key).is_some_and(|choices| {
                choices
                    .iter()
                    .any(|choice| choice.eq_ignore_ascii_case(&weapon))
            });
        if already {
            return Err(EngineError::rule_failure(
                "The matching weapon feat is already possessed; the source permits another feat, whose conditional acquisition needs its separate resolver",
            ));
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
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Favored Soul {at}: {name} for {weapon} acquired as the class's deity-weapon grant. No general feat slot, action or resource spent. Source: {source}"
            )],
        )
    }

    pub fn favored_soul_flight(
        &self,
        d: &CharacterDraft,
    ) -> EngineResult<pcgen_core::movement::PermanentWingFlight> {
        flight(d)?.ok_or_else(|| {
            EngineError::rule_failure("Permanent wings require actual Favored Soul 17")
        })
    }
    pub fn select_favored_soul_wings(
        &self,
        d: &CharacterDraft,
        appearance: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if !matches!(appearance, "feathered" | "batlike")
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "A Favored Soul 17 neither good nor evil chooses feathered or batlike wings with a source",
            ));
        }
        if d.level_in_class("Favored Soul") < 17 || moral_axis(d)? != 0 {
            return Err(EngineError::rule_failure(
                "A Favored Soul 17 neither good nor evil chooses feathered or batlike wings with a source",
            ));
        }
        if d.class_play.divine.favored_soul_wing_choice.is_some() {
            return Err(EngineError::rule_failure(
                "Wing appearance has already been chosen; ordinary reselection is not permitted",
            ));
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_wing_choice =
            Some(pcgen_core::class_play::FavoredSoulWingChoice {
                appearance: appearance.into(),
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Favored Soul neutral moral-axis wings: {appearance}. Permanent extraordinary wings; no duration, action, spell slot or PP expenditure. Source: {source}"
            )],
        )
    }

    pub fn select_favored_soul_dr(
        &self,
        d: &CharacterDraft,
        bypass: &str,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if !matches!(bypass, "silver" | "cold_iron")
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(EngineError::invalid_input(
                "A Favored Soul 20 neither lawful nor chaotic chooses silver or cold iron with a source",
            ));
        }
        if d.level_in_class("Favored Soul") < 20 || law_axis(d)? != 0 {
            return Err(EngineError::rule_failure(
                "A Favored Soul 20 neither lawful nor chaotic chooses silver or cold iron with a source",
            ));
        }
        if d.class_play.divine.favored_soul_dr_choice.is_some() {
            return Err(EngineError::rule_failure(
                "The capstone DR choice is already recorded; ordinary reselection is not permitted",
            ));
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_dr_choice = Some(pcgen_core::class_play::FavoredSoulDrChoice {
            bypass: bypass.into(),
            source: source.trim().into(),
        });
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Favored Soul neutral-axis capstone DR choice: 10/{bypass}. No action or resource spent. Source: {source}"
            )],
        )
    }
    pub fn record_favored_soul_suppression(
        &self,
        d: &CharacterDraft,
        suppressed: bool,
        source: &str,
    ) -> EngineResult<PlayResult> {
        if source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Record the actual supernatural suppression or resumption cause",
            ));
        }
        let state = d.class_play.clone();
        let mut ledger = d.encounter_ledger.clone();
        ledger.set_favored_soul_suppression(suppressed.then_some(source.trim()));
        crate::feature_resolution::finish_ledger(
            state,
            ledger,
            true,
            vec![format!(
                "Favored Soul supernatural DR suppression {suppressed}. Extraordinary resistance choices remain. No automatic antimagic detection or resource recovery. Source: {source}"
            )],
        )
    }

    pub fn select_favored_soul_resistance(
        &self,
        d: &CharacterDraft,
        at: u32,
        energy: Energy,
        source: &str,
        historical_confirmed: bool,
    ) -> EngineResult<PlayResult> {
        validate_resistance_choices(d)?;
        if ![5, 10, 15].contains(&at) || source.trim().is_empty() || source.len() > 1000 {
            return Err(EngineError::invalid_input(
                "Choose an acquired actual Favored Soul level 5, 10 or 15 and source",
            ));
        }
        if d.level_in_class("Favored Soul") < at {
            return Err(EngineError::rule_failure(
                "Choose an acquired actual Favored Soul level 5, 10 or 15 and source",
            ));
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
            return Err(EngineError::rule_failure(
                "An acquired resistance choice cannot be overwritten or repeat another chosen type",
            ));
        }
        if d.level_in_class("Favored Soul") > at && !historical_confirmed {
            return Err(EngineError::missing_evidence(
                "Confirm the sourced historical choice when recording an earlier Favored Soul acquisition",
            ));
        }
        let mut state = d.class_play.clone();
        state.divine.favored_soul_resistances.insert(
            at,
            FavoredSoulResistanceChoice {
                energy,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(
            state,
            true,
            vec![format!(
                "Favored Soul {at}: resistance 10 to {energy:?} selected. No action, recovery or resource spent; casting advancement alone grants no choice. Source: {source}"
            )],
        )
    }
    pub fn require_favored_soul_choice_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> EngineResult<()> {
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
            || before.encounter_ledger.favored_soul_suppression()
                != after.encounter_ledger.favored_soul_suppression()
        {
            return Err(EngineError::rule_failure(
                "Use native Favored Soul resistance acquisition; ordinary editing cannot rewrite permanent choices",
            ));
        }
        Ok(())
    }
}
