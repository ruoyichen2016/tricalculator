//! Read-only `ClassPlay` / `CharacterDraft` queries (class_features).

pub mod class_features {
    use crate::CharacterDraft;

    use pcgen_core::CompiledRulePack;
    use serde::Serialize;

    pub fn validate_class_choices(
        pack: &CompiledRulePack,
        pack_index: &crate::effects::PackEffectIndex,
        d: &CharacterDraft,
    ) -> Vec<String> {
        let mut errors = vec![];
        errors.extend(crate::play_queries::rogue_strike::lurk_learning_errors(d));
        if let Err(error) = crate::play_queries::favored_soul::validate_resistance_choices(d) {
            errors.push(error.to_string());
        }
        if d.warlock_energy_resistance
            .is_some_and(|choices| !crate::play_queries::warlock::valid_energy_choices(&choices))
        {
            errors.push("Warlock energy resistance requires two different types: acid, cold, electricity, fire or sonic".into());
        }
        if crate::magic::has_battle_caster(pack, d)
            && !crate::engine::effective_class_levels(pack, d)
                .iter()
                .any(|level| {
                    crate::magic::base_armored_casting_rank(pack, &level.class_id, level.level) > 0
                })
        {
            errors.push("Battle Caster requires an existing class ability to ignore arcane spell failure from armor; armor proficiency alone does not qualify".into());
        }
        for level in crate::engine::effective_class_levels(pack, d) {
            if let Some(m) = crate::magic::class_magic_with_index(pack, pack_index, &level.class_id)
            {
                for rule in m.choices.iter().filter(|r| r.at_level <= level.level) {
                    let chosen = d
                        .choices
                        .get(&rule.key)
                        .and_then(|v| rule.options.iter().find(|o| &o.value == v));
                    match chosen {
                        None => errors.push(format!("{}: choose {}", level.class_id, rule.label)),
                        Some(o)
                            if !o.alignments.is_empty()
                                && !o
                                    .alignments
                                    .iter()
                                    .any(|a| a.eq_ignore_ascii_case(&d.alignment))
                            // Ex-Dragon Shaman is a playable class-standing state,
                            // not malformed data that invalidates unrelated classes.
                            && !level.class_id.eq_ignore_ascii_case("Dragon Shaman") =>
                        {
                            errors.push(format!("{}: alignment incompatible with {}; class powers unavailable until its required restoration",level.class_id,o.value));
                        }
                        _ => {}
                    }
                }
            }
        }
        errors
    }

    /// Returns selected additional spells only after validating their acquisition level.
    pub fn learned_spells(
        pack: &CompiledRulePack,
        pack_index: &crate::effects::PackEffectIndex,
        draft: &CharacterDraft,
        track: &str,
    ) -> crate::EngineResult<Vec<(String, u32)>> {
        use crate::EngineError;
        let mut result = vec![];
        for class in crate::engine::effective_class_levels(pack, draft) {
            if !class.class_id.eq_ignore_ascii_case(track) {
                continue;
            }
            let Some(m) = crate::magic::class_magic_with_index(pack, pack_index, track) else {
                continue;
            };
            let Some(learning) = &m.advanced_learning else {
                continue;
            };
            for level in &learning.levels {
                let key = format!("{track}.AdvancedLearning.{level}");
                let Some(name) = draft.choices.get(&key) else {
                    continue;
                };
                if *level > class.level {
                    return Err(EngineError::rule_failure(format!(
                        "Advanced Learning at level {level} is not acquired"
                    )));
                }
                let spell = pack
                    .spells
                    .values()
                    .find(|s| s.name.eq_ignore_ascii_case(name.trim()))
                    .ok_or_else(|| {
                        EngineError::invalid_input(format!(
                            "Unknown Advanced Learning spell: {name}"
                        ))
                    })?;
                if spell
                    .class_levels
                    .keys()
                    .any(|id| id.eq_ignore_ascii_case(track))
                {
                    return Err(EngineError::rule_failure(
                        "Advanced Learning must add a spell outside the existing class list",
                    ));
                }
                let wizard_level = spell
                    .class_levels
                    .iter()
                    .filter(|(id, _)| {
                        learning
                            .lists
                            .iter()
                            .any(|list| list.eq_ignore_ascii_case(id))
                    })
                    .map(|(_, n)| *n)
                    .min()
                    .ok_or_else(|| {
                        EngineError::rule_failure(
                            "Advanced Learning spell is not on an eligible source list",
                        )
                    })?;
                if !learning
                    .schools
                    .iter()
                    .any(|school| school.eq_ignore_ascii_case(&spell.school))
                {
                    return Err(EngineError::rule_failure(format!(
                        "Advanced Learning requires one of these schools: {}",
                        learning.schools.join(", ")
                    )));
                }
                let acquired = draft
                    .advancement
                    .iter()
                    .position(|f| {
                        f.lanes.iter().any(|l| {
                            l.class_id.eq_ignore_ascii_case(track) && l.class_level == *level
                        })
                    })
                    .ok_or_else(|| {
                        EngineError::missing_evidence(
                            "Advanced Learning acquisition frame is unavailable",
                        )
                    })?;
                let mut before = draft.clone();
                before.advancement.truncate(acquired + 1);
                let mut errors = vec![];
                let progression = crate::magic::casting_levels(pack, &before, &mut errors);
                if !errors.is_empty() {
                    return Err(EngineError::missing_evidence(errors.join("; ")));
                }
                let cl = progression.get(track).ok_or_else(|| {
                    EngineError::missing_evidence("Learning casting progression unavailable")
                })?;
                let definition = pack
                    .classes
                    .values()
                    .find(|c| c.id.eq_ignore_ascii_case(track))
                    .ok_or_else(|| EngineError::rule_data("Learning class unavailable"))?;
                let maximum = definition
                    .spell_slots
                    .get(cl)
                    .and_then(|r| r.len().checked_sub(1))
                    .ok_or_else(|| EngineError::rule_data("Learning spell levels unavailable"))?;
                if wizard_level as usize > maximum {
                    return Err(EngineError::rule_failure(format!(
                        "{name} exceeds the spell level known when Advanced Learning was acquired"
                    )));
                }
                if result.iter().any(|(n, _)| n == &spell.name) {
                    return Err(EngineError::rule_failure(
                        "Advanced Learning cannot add the same spell twice",
                    ));
                }
                result.push((spell.name.clone(), wizard_level));
            }
        }
        Ok(result)
    }

    #[derive(Debug, Clone, Serialize)]
    pub struct SuddenReplacement {
        pub pool: String,
        pub class_id: String,
        pub class_level: u32,
        pub character_level: u32,
        pub granted_feat: String,
        pub available: bool,
        pub selected: Option<String>,
    }

    pub fn sudden_pool(class: &str, level: u32) -> String {
        format!("{}_sudden_{level}", class.to_lowercase().replace(' ', "_"))
    }

    pub fn same_feat(a: &str, b: &str) -> bool {
        a.trim().to_ascii_lowercase().replace(' ', "_")
            == b.trim().to_ascii_lowercase().replace(' ', "_")
    }

    pub fn selected_level(
        pack: &CompiledRulePack,
        draft: &CharacterDraft,
        pool: &str,
        name: &str,
    ) -> Option<u32> {
        for class in &pack.entities {
            if let Some(m) = &class.metadata.class_magic {
                for g in &m.sudden_grants {
                    if pool.eq_ignore_ascii_case(&sudden_pool(&class.name, g.level)) {
                        return draft
                            .advancement
                            .iter()
                            .find(|f| {
                                f.lanes.iter().any(|l| {
                                    l.class_id.eq_ignore_ascii_case(&class.name)
                                        && l.class_level == g.level
                                })
                            })
                            .map(|f| f.character_level);
                    }
                }
            }
        }
        draft
            .feat_acquired_at
            .iter()
            .find(|(n, _)| same_feat(n, name))
            .map(|(_, n)| *n)
    }

    pub fn sudden_slots_checked(
        pack: &CompiledRulePack,
        pack_index: &crate::effects::PackEffectIndex,
        draft: &CharacterDraft,
    ) -> crate::EngineResult<Vec<SuddenReplacement>> {
        use crate::EngineError;
        let mut slots = vec![];
        for class in crate::engine::effective_class_levels(pack, draft) {
            let Some(m) = crate::magic::class_magic_with_index(pack, pack_index, &class.class_id)
            else {
                continue;
            };
            for grant in m.sudden_grants.iter().filter(|g| g.level <= class.level) {
                let at = draft
                    .advancement
                    .iter()
                    .find(|f| {
                        f.lanes.iter().any(|l| {
                            l.class_id.eq_ignore_ascii_case(&class.class_id)
                                && l.class_level == grant.level
                        })
                    })
                    .ok_or_else(|| {
                        EngineError::missing_evidence("Sudden grant acquisition frame unavailable")
                    })?
                    .character_level;
                let pool = sudden_pool(&class.class_id, grant.level);
                let prior: Vec<_> = draft
                    .abilities
                    .iter()
                    .filter(|(_, n)| same_feat(n, &grant.feat))
                    .collect();
                let mut available = false;
                for (source, name) in prior {
                    let acquired = selected_level(pack, draft, source, name).ok_or_else(|| {
                        EngineError::missing_evidence(format!(
                            "Record when {name} was acquired before resolving its duplicate class grant"
                        ))
                    })?;
                    if acquired == 0 || acquired >= at {
                        return Err(EngineError::rule_failure(format!("{name} must have been acquired before character level {at}; it cannot be selected again after its automatic grant")));
                    }
                    available = true;
                }
                let selected: Vec<_> = draft
                    .abilities
                    .iter()
                    .filter(|(p, _)| p.eq_ignore_ascii_case(&pool))
                    .map(|(_, n)| n.clone())
                    .collect();
                if selected.len() > 1 || (!available && !selected.is_empty()) {
                    return Err(EngineError::rule_failure(format!(
                        "{pool}: no replacement slot available for this selection"
                    )));
                }
                if let Some(name) = selected.first() {
                    let feat = pack
                        .entities
                        .iter()
                        .find(|e| {
                            e.name.eq_ignore_ascii_case(name) || e.id.key.eq_ignore_ascii_case(name)
                        })
                        .ok_or_else(|| {
                            EngineError::invalid_input(format!("Unknown replacement feat {name}"))
                        })?;
                    if !feat
                        .type_tags
                        .iter()
                        .any(|t| t.eq_ignore_ascii_case("Metamagic"))
                    {
                        return Err(EngineError::rule_failure(format!(
                            "{name} is not a metamagic feat"
                        )));
                    }
                    if same_feat(name, &grant.feat) {
                        return Err(EngineError::rule_failure(
                            "Select a different metamagic feat for the replacement",
                        ));
                    }
                    if draft.abilities.iter().any(|(p, n)| {
                        !p.eq_ignore_ascii_case(&pool)
                            && same_feat(n, name)
                            && selected_level(pack, draft, p, n).is_some_and(|l| l <= at)
                    }) && !pack
                        .abilities
                        .get(&feat.id.key)
                        .is_some_and(|a| a.multi == Some(true))
                    {
                        return Err(EngineError::rule_failure(format!(
                            "{name} is already possessed"
                        )));
                    }
                }
                slots.push(SuddenReplacement {
                    pool,
                    class_id: class.class_id.clone(),
                    class_level: grant.level,
                    character_level: at,
                    granted_feat: grant.feat.clone(),
                    available,
                    selected: selected.first().cloned(),
                });
            }
        }
        Ok(slots)
    }

    pub fn sudden_slots(
        pack: &CompiledRulePack,
        pack_index: &crate::effects::PackEffectIndex,
        draft: &CharacterDraft,
    ) -> Result<Vec<SuddenReplacement>, String> {
        sudden_slots_checked(pack, pack_index, draft).map_err(Into::into)
    }

    pub fn validate_replacements(
        pack: &CompiledRulePack,
        pack_index: &crate::effects::PackEffectIndex,
        draft: &CharacterDraft,
    ) -> crate::EngineResult<()> {
        use crate::EngineError;
        for slot in sudden_slots_checked(pack, pack_index, draft)? {
            let Some(name) = slot.selected else {
                continue;
            };
            let mut before = draft.clone();
            before
                .advancement
                .retain(|f| f.character_level <= slot.character_level);
            before.abilities.retain(|(pool, name)| {
                !pool.eq_ignore_ascii_case(&slot.pool)
                    && selected_level(pack, draft, pool, name)
                        .is_some_and(|at| at <= slot.character_level)
            });
            let state = crate::effects::apply_effects_with_index(pack, &before, pack_index);
            if !state.diagnostics.is_empty() {
                return Err(EngineError::rule_failure(state.diagnostics.join("; ")));
            }
            let feat = pack
                .entities
                .iter()
                .find(|e| {
                    e.name.eq_ignore_ascii_case(&name) || e.id.key.eq_ignore_ascii_case(&name)
                })
                .ok_or_else(|| EngineError::rule_data("Replacement feat unavailable"))?;
            if feat
                .requirements
                .iter()
                .any(|p| crate::effects::predicate_result(Some(p), &before, &state) != Some(true))
            {
                return Err(EngineError::missing_evidence(format!(
                    "{name}: prerequisites not established at character level {}; record prerequisite feat acquisition levels",
                    slot.character_level
                )));
            }
        }
        Ok(())
    }

    pub fn validate_sudden_feats(
        pack: &CompiledRulePack,
        pack_index: &crate::effects::PackEffectIndex,
        draft: &CharacterDraft,
    ) -> crate::EngineResult<()> {
        use crate::EngineError;
        for (pool, name) in &draft.abilities {
            let Some(feat) = pack.entities.iter().find(|e| {
                e.metadata.sudden_rule.is_some()
                    && (e.name.eq_ignore_ascii_case(name) || e.id.key.eq_ignore_ascii_case(name))
            }) else {
                continue;
            };
            let mut before = draft.clone();
            if let Some(at) = selected_level(pack, draft, pool, name) {
                if at == 0 || at > draft.total_level() {
                    return Err(EngineError::invalid_input(format!(
                        "Invalid acquisition level for {name}"
                    )));
                }
                before.advancement.retain(|f| f.character_level <= at);
                before.abilities.retain(|(p, n)| {
                    !same_feat(n, name)
                        && selected_level(pack, draft, p, n).is_some_and(|level| level <= at)
                });
            } else {
                before.abilities.retain(|(_, n)| !same_feat(n, name));
            }
            let state = crate::effects::apply_effects_with_index(pack, &before, pack_index);
            if !state.diagnostics.is_empty() {
                return Err(EngineError::rule_failure(state.diagnostics.join("; ")));
            }
            if feat
                .requirements
                .iter()
                .any(|p| crate::effects::predicate_result(Some(p), &before, &state) != Some(true))
            {
                return Err(EngineError::rule_failure(format!(
                    "{name}: prerequisites are unmet or unavailable before selection"
                )));
            }
        }
        Ok(())
    }

    #[derive(Debug, Serialize)]
    pub struct ResolvedClassFeature {
        pub classification: Option<pcgen_core::magic::ClassAbilityClassification>,
        pub class_id: String,
        pub name: String,
        pub values: std::collections::BTreeMap<String, i32>,
        pub daily_uses: Option<u32>,
        pub resolution: Option<pcgen_core::magic::FeatureResolution>,
    }

    pub fn resolve_feature_values_checked(
        pack: &CompiledRulePack,
        d: &CharacterDraft,
        stats: &std::collections::BTreeMap<String, i32>,
    ) -> crate::EngineResult<Vec<ResolvedClassFeature>> {
        use crate::EngineError;
        let mut out = vec![];
        for l in crate::engine::effective_class_levels(pack, d) {
            if l.class_id.eq_ignore_ascii_case("Dragon Shaman")
                && !crate::play_queries::dragon_aura::compatible_totem(pack, d)
            {
                continue;
            }
            let Some(m) = crate::magic::class_magic(pack, &l.class_id) else {
                continue;
            };
            if l.class_id.eq_ignore_ascii_case("Spellthief") && l.level > 0 {
                out.push(ResolvedClassFeature {
                    classification: None,
                    class_id: l.class_id.clone(),
                    name: "Sneak Attack".into(),
                    values: std::collections::BTreeMap::from([(
                        "dice".into(),
                        crate::play_queries::spellthief::sneak_attack_dice(d) as i32,
                    )]),
                    daily_uses: None,
                    resolution: None,
                });
            }
            if l.class_id.eq_ignore_ascii_case("Bard")
                && d.class_play.bard.bardic_knack_source.is_some()
                && d.level_in_class("Bard") > 0
            {
                out.push(ResolvedClassFeature {
                    classification: None,
                    class_id: l.class_id.clone(),
                    name: "Bardic Knack".into(),
                    values: std::collections::BTreeMap::from([(
                        "substitute_ranks".into(),
                        d.level_in_class("Bard").div_ceil(2) as i32,
                    )]),
                    daily_uses: None,
                    resolution: None,
                });
            }
            if l.class_id.eq_ignore_ascii_case("Hexblade")
                && d.class_play.companions.dark_companion.is_some()
                && d.level_in_class("Hexblade") >= 4
            {
                out.push(ResolvedClassFeature {
                    classification: None,
                    class_id: l.class_id.clone(),
                    name: "Dark Companion".into(),
                    values: std::collections::BTreeMap::from([(
                        "spell_level".into(),
                        (d.level_in_class("Hexblade") / 4) as i32,
                    )]),
                    daily_uses: None,
                    resolution: None,
                });
            }
            if l.class_id.eq_ignore_ascii_case("Cleric") {
                if d.class_play.divine.cleric_war_weapon.is_some() {
                    let grant = crate::play_queries::cleric_war::active_grant(d);
                    out.push(ResolvedClassFeature {
                        classification: None,
                        class_id: l.class_id.clone(),
                        name: "War Domain Favored Weapon".into(),
                        values: std::collections::BTreeMap::from([
                            ("source_active".into(), if grant.is_some() { 1 } else { 0 }),
                            (
                                "martial_proficiency_granted".into(),
                                if grant.is_some_and(|record| record.martial_feat.is_some()) {
                                    1
                                } else {
                                    0
                                },
                            ),
                        ]),
                        daily_uses: None,
                        resolution: None,
                    });
                }
                if let Some(choice) = &d.class_play.divine.spontaneous_domain_casting {
                    out.push(ResolvedClassFeature {
                        classification: None,
                        class_id: l.class_id.clone(),
                        name: "Spontaneous Domain Casting".into(),
                        values: std::collections::BTreeMap::from([(
                            "selected_domain_accessible".into(),
                            if d.domains
                                .iter()
                                .any(|domain| domain.eq_ignore_ascii_case(&choice.domain))
                            {
                                1
                            } else {
                                0
                            },
                        )]),
                        daily_uses: None,
                        resolution: None,
                    });
                }
            }
            let mut vars = std::collections::HashMap::from([(
                "CLASSLEVEL".into(),
                (l.level as i32
                    - crate::play_queries::necromancy::negative_levels(&d.class_play, "self"))
                .max(0),
            )]);
            for (key, score) in stats {
                vars.insert(key.clone(), (score - 10).div_euclid(2));
            }
            for f in m.feature_values.iter().filter(|f| f.at_level <= l.level) {
                if l.class_id.eq_ignore_ascii_case("Bard")
                    && d.class_play.bard.bardic_knack_source.is_some()
                    && f.name.eq_ignore_ascii_case("Bardic Knowledge")
                {
                    continue;
                }
                if l.class_id.eq_ignore_ascii_case("Hexblade")
                    && d.class_play.companions.dark_companion.is_some()
                    && f.name.eq_ignore_ascii_case("Familiar")
                {
                    continue;
                }
                if l.class_id.eq_ignore_ascii_case("Favored Soul")
                    && d.class_play.divine.favored_soul_deitys_favor.is_some()
                    && matches!(
                        f.name.as_str(),
                        "Deity's Weapon Focus" | "Deity's Weapon Specialization"
                    )
                {
                    continue;
                }

                let eval = |formula: &str| {
                    pcgen_formula::Formula::parse(formula)
                        .and_then(|f| f.eval_i32(&vars))
                        .map_err(|e| {
                            EngineError::formula(format!(
                                "{} / {} / {formula}: {e}",
                                l.class_id, f.name
                            ))
                        })
                };
                let values = f
                    .values
                    .iter()
                    .map(|(k, v)| eval(v).map(|n| (k.clone(), n)))
                    .collect::<crate::EngineResult<_>>()?;
                let daily_uses = f
                    .daily_uses
                    .as_ref()
                    .map(|n| {
                        eval(n).and_then(|n| {
                            u32::try_from(n).map_err(|_| {
                                EngineError::rule_failure("Negative resource allowance")
                            })
                        })
                    })
                    .transpose()?;
                out.push(ResolvedClassFeature {
                    classification: f.classification.clone(),
                    class_id: l.class_id.clone(),
                    name: f.name.clone(),
                    values,
                    daily_uses,
                    resolution: f.resolution.clone(),
                });
            }
        }
        Ok(out)
    }

    pub fn resolve_feature_values(
        pack: &CompiledRulePack,
        d: &CharacterDraft,
        stats: &std::collections::BTreeMap<String, i32>,
    ) -> Result<Vec<ResolvedClassFeature>, String> {
        resolve_feature_values_checked(pack, d, stats).map_err(Into::into)
    }
}

pub mod wizard_specialization {
    use crate::{CharacterDraft, EngineError, EngineResult};

    pub const SCHOOLS: [&str; 8] = [
        "Abjuration",
        "Conjuration",
        "Divination",
        "Enchantment",
        "Evocation",
        "Illusion",
        "Necromancy",
        "Transmutation",
    ];

    pub fn canonical(name: &str) -> EngineResult<String> {
        SCHOOLS
            .iter()
            .find(|school| school.eq_ignore_ascii_case(name.trim()))
            .map(|school| school.to_string())
            .ok_or_else(|| {
                EngineError::invalid_input(
                    "Choose one of the eight actual schools; Universal is not a specialty",
                )
            })
    }

    pub fn choices(d: &CharacterDraft) -> EngineResult<(Option<String>, Vec<String>)> {
        let Some(record) = &d.class_play.arcane.wizard_specialization else {
            return Ok((None, Vec::new()));
        };
        if record.source.trim().is_empty() || record.source.len() > 1000 {
            return Err(EngineError::missing_evidence(
                "Wizard school selection requires its actual bounded source",
            ));
        }
        let school = record.school.as_deref().map(canonical).transpose()?;
        let prohibited = record
            .prohibited
            .iter()
            .map(|school| canonical(school))
            .collect::<EngineResult<Vec<_>>>()?;
        let unique = prohibited.iter().collect::<std::collections::BTreeSet<_>>();
        let required = match school.as_deref() {
            None => 0,
            Some("Divination") => 1,
            Some(_) => 2,
        };
        if prohibited.len() != required
            || unique.len() != required
            || prohibited
                .iter()
                .any(|ban| ban == "Divination" || Some(ban) == school.as_ref())
        {
            return Err(EngineError::rule_failure("A generalist bans no school; a Diviner bans one, other specialists two distinct schools, excluding Divination and their specialty"));
        }
        Ok((school, prohibited))
    }
}
