//! Lowering passes for skills, races, and feats/abilities.

use super::compile::CompileContext;
use super::entity_schema::TomlFeat;
use super::expand_monsters::{expand_book_parametric_races, ExpandedBookRace};
use super::lift::grades::lift_damage_reduction;
use super::lift::lift_race;
use super::lift::skills::SourceDialect;
use super::manifest_schema::BookManifestFile;
use super::supersede::{
    format_citation, record_provenance, SupersessionOutcome, SupersessionRequest,
};
use super::validate::resolve_race_playability;
use crate::error::ImportError;
use crate::native::FeatChoice;
use pcgen_core::*;
use std::collections::BTreeMap;

pub(super) fn lower_skills(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
) -> usize {
    let mut count = 0usize;
    for skill in &book.skills {
        let citation = format_citation(book, skill.page);
        let already_present = pack.skills.contains_key(&skill.id)
            || (ctx.legacy_policy != LegacyPolicy::LegacyPrimary
                && book.edition.starts_with("3.0")
                && ctx.migrations.has_migrated_skill(&skill.id));

        let outcome = ctx.supersessions.resolve(
            pack,
            ctx.legacy_policy,
            SupersessionRequest {
                book_id: &book.id,
                edition_badge: badge,
                kind: "skill",
                id: &skill.id,
                name: &skill.name,
                citation: &citation,
                already_present,
            },
            || {
                format!(
                    "Key ability: {} · Trained only: {} · Armor check: {}",
                    skill.key_stat, skill.trained_only, skill.armor_check
                )
            },
        );

        match outcome {
            SupersessionOutcome::Skipped => continue,
            SupersessionOutcome::Variant { .. } => {
                count += 1;
                continue;
            }
            SupersessionOutcome::Canonical { .. } => {}
        }

        let mut def = SkillDefinition::new(&skill.id, &skill.name);
        def.key_stat = Some(skill.key_stat.clone());
        def.trained_only = skill.trained_only;
        def.armor_check = skill.armor_check;
        def.type_tags = skill.type_tags.clone();
        record_provenance(pack, "skill", &skill.id, &book.id, citation);
        pack.skills.insert(skill.id.clone(), def);
        count += 1;
    }
    count
}

pub(super) fn lower_races(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
) -> Result<usize, ImportError> {
    let dialect = book
        .dialect
        .as_deref()
        .map(SourceDialect::from_edition_str)
        .unwrap_or_else(|| SourceDialect::from_edition_str(&book.edition));
    let mut count = 0usize;
    for race in &book.races {
        let playability = resolve_race_playability(race)?;
        let effective_la = match playability {
            RacePlayability::Playable => Some(race.level_adjustment.unwrap_or(0)),
            RacePlayability::CohortOnly => race.level_adjustment,
            RacePlayability::NonPlayable => None,
        };
        let la_label = match effective_la {
            Some(la) => format!("LA +{la}"),
            None => "LA: —".to_string(),
        };
        let citation = format_citation(book, race.page);
        let already_present = pack.races.contains_key(&race.id);
        let Some(resolved) = ctx
            .supersessions
            .resolve(
                pack,
                ctx.legacy_policy,
                SupersessionRequest {
                    book_id: &book.id,
                    edition_badge: badge,
                    kind: "race",
                    id: &race.id,
                    name: &race.name,
                    citation: &citation,
                    already_present,
                },
                || {
                    let rhd_note = race
                        .racial_hd
                        .filter(|&n| n > 0)
                        .map(|n| format!(" · {n} RHD"))
                        .unwrap_or_default();
                    format!(
                        "Size {} · Speed {} ft. · {la_label}{rhd_note}",
                        race.size, race.speed_feet
                    )
                },
            )
            .into_resolved()
        else {
            continue;
        };

        let mut def = RaceDefinition::new(&resolved.effective_id, &resolved.effective_name);
        def.size = race.size.clone();
        def.speed_feet = race.speed_feet;
        def.playability = playability;
        def.level_adjustment = effective_la;
        def.racial_hd = race.racial_hd.unwrap_or(0);
        def.racial_hit_die = race.racial_hit_die;
        def.ability_adjustments = race.ability_adjustments.clone();
        def.ability_rules = race.ability_rules.clone();
        def.species_family = race.species_family.clone();
        def.branch_axis = race.branch_axis;
        def.counts_as = race.counts_as.clone();
        def.racial_traits = race.racial_traits.clone();
        def.alternate_racial_traits = race.alternate_racial_traits.clone();
        def.favored_class = race.favored_class.clone();
        def.extra_skill_points_per_level = race.extra_skill_points_per_level;
        def.skill_multiplier = race.skill_multiplier;
        def.traits.race_type = Some(race.creature_type.clone());
        def.traits.subtypes = race.subtypes.clone();
        def.traits.vision = race.vision.clone();
        def.traits.damage_reduction = race
            .damage_reduction
            .iter()
            .map(|dr| {
                ctx.migrations.migrate_damage_reduction(
                    &dr.to_damage_reduction(),
                    &book.edition,
                    ctx.legacy_policy,
                )
            })
            .collect();
        def.type_tags = match playability {
            RacePlayability::Playable => vec!["PC".into(), race.creature_type.clone()],
            RacePlayability::CohortOnly => {
                vec!["CohortOnly".into(), race.creature_type.clone()]
            }
            RacePlayability::NonPlayable => {
                vec![
                    "NonPlayable".into(),
                    "Monster".into(),
                    race.creature_type.clone(),
                ]
            }
        };

        let mut entity = CompiledEntity {
            id: EntityId::new(ctx.ruleset, &book.id, "race", &resolved.effective_id),
            category: EntityCategory::Race,
            name: resolved.effective_name.clone(),
            type_tags: def.type_tags.clone(),
            effects: ctx.migrations.migrate_effects(
                &race.effects,
                &book.edition,
                ctx.legacy_policy,
            ),
            requirements: ctx.migrations.migrate_predicates(
                &race.requirements,
                &book.edition,
                ctx.legacy_policy,
            ),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: citation.clone(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: def.traits.clone(),
            metadata: Default::default(),
        };
        if race.bonus_first_level_feat {
            entity
                .facts
                .insert("BonusFirstLevelFeat".into(), "1".into());
        }
        let lifted_race = lift_race(dialect, race)?;
        if !lifted_race.damage_reduction.is_empty() {
            let entries: Vec<(i32, pcgen_core::abstract_values::BypassFormula)> = lifted_race
                .damage_reduction
                .into_iter()
                .map(|dr| (dr.amount as i32, dr.bypass))
                .collect();
            pack.lifted_race_dr
                .insert(resolved.effective_id.clone(), entries);
        }
        record_provenance(pack, "race", &resolved.effective_id, &book.id, citation);
        pack.races.insert(resolved.effective_id, def);
        pack.entities.push(entity);
        count += 1;
    }

    for expanded_row in expand_book_parametric_races(book)? {
        if lower_expanded_monster_race(pack, ctx, book, badge, dialect, expanded_row)? {
            count += 1;
        }
    }
    Ok(count)
}

fn lower_expanded_monster_race(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
    dialect: SourceDialect,
    row: ExpandedBookRace,
) -> Result<bool, ImportError> {
    let playability = row.resolved_playability;
    let effective_la = match playability {
        RacePlayability::Playable => Some(row.raw_level_adjustment.unwrap_or(0)),
        RacePlayability::CohortOnly => row.raw_level_adjustment,
        RacePlayability::NonPlayable => None,
    };
    let la_label = match effective_la {
        Some(la) => format!("LA +{la}"),
        None => "LA: —".to_string(),
    };
    let race = &row.expanded.race;
    let citation = format_citation(book, row.expanded.page);
    let already_present = pack.races.contains_key(&race.id);
    let Some(resolved) = ctx
        .supersessions
        .resolve(
            pack,
            ctx.legacy_policy,
            SupersessionRequest {
                book_id: &book.id,
                edition_badge: badge,
                kind: "race",
                id: &race.id,
                name: &race.name,
                citation: &citation,
                already_present,
            },
            || {
                let rhd_note = if race.racial_hd > 0 {
                    format!(" · {} RHD", race.racial_hd)
                } else {
                    String::new()
                };
                format!(
                    "Size {} · Speed {} ft. · {la_label}{rhd_note}",
                    race.size, race.speed_feet
                )
            },
        )
        .into_resolved()
    else {
        return Ok(false);
    };

    let creature_type = race
        .traits
        .race_type
        .clone()
        .unwrap_or_else(|| "Humanoid".to_string());
    let mut def = row.expanded.race;
    def.id = resolved.effective_id.clone();
    def.name = resolved.effective_name.clone();
    def.display_name = resolved.effective_name.clone();
    def.playability = playability;
    def.level_adjustment = effective_la;
    def.branch_axis = RaceBranchAxis::MonsterAgeTier;
    def.progression_ref = Some(row.expanded.progression_ref);
    def.traits.damage_reduction = row
        .raw_damage_reduction
        .iter()
        .map(|dr| {
            ctx.migrations.migrate_damage_reduction(
                &dr.to_damage_reduction(),
                &book.edition,
                ctx.legacy_policy,
            )
        })
        .collect();
    def.type_tags = match playability {
        RacePlayability::Playable => vec!["PC".into(), creature_type],
        RacePlayability::CohortOnly => vec!["CohortOnly".into(), creature_type],
        RacePlayability::NonPlayable => vec!["NonPlayable".into(), "Monster".into(), creature_type],
    };

    let entity = CompiledEntity {
        id: EntityId::new(ctx.ruleset, &book.id, "race", &resolved.effective_id),
        category: EntityCategory::Race,
        name: resolved.effective_name.clone(),
        type_tags: def.type_tags.clone(),
        effects: ctx.migrations.migrate_effects(
            &row.expanded.effects,
            &book.edition,
            ctx.legacy_policy,
        ),
        requirements: ctx.migrations.migrate_predicates(
            &row.expanded.requirements,
            &book.edition,
            ctx.legacy_policy,
        ),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: citation.clone(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: def.traits.clone(),
        metadata: Default::default(),
    };

    if !row.raw_damage_reduction.is_empty() {
        let mut entries = Vec::with_capacity(row.raw_damage_reduction.len());
        for dr in &row.raw_damage_reduction {
            let lifted = lift_damage_reduction(dialect, dr)?;
            entries.push((lifted.amount as i32, lifted.bypass));
        }
        pack.lifted_race_dr
            .insert(resolved.effective_id.clone(), entries);
    }

    record_provenance(pack, "race", &resolved.effective_id, &book.id, citation);
    pack.races.insert(resolved.effective_id, def);
    pack.entities.push(entity);
    Ok(true)
}

fn classify_feat_category(feat_types: &[String]) -> (&'static str, EntityCategory) {
    if feat_types.iter().any(|t| t == "Flaw") {
        ("Flaw", EntityCategory::Feat)
    } else if feat_types.iter().any(|t| t == "SpecialAbility") {
        ("Special Ability", EntityCategory::Ability)
    } else if feat_types.iter().any(|t| t == "RogueSpecialAbility") {
        ("rogue_special_ability", EntityCategory::Ability)
    } else {
        ("FEAT", EntityCategory::Feat)
    }
}

fn ensure_feat_ability_category(pack: &mut CompiledRulePack, category: &str) {
    if category == "Flaw" {
        pack.ability_categories
            .entry("flaw".into())
            .or_insert_with(|| AbilityCategoryDefinition {
                choice_restrictions: Default::default(),
                id: "flaw".into(),
                name: "Flaw".into(),
                category: Some("Flaw".into()),
                type_tags: vec!["Flaw".into()],
                ability_list: Vec::new(),
                pool: Some("2".into()),
            });
    } else if category == "Special Ability" {
        pack.ability_categories
            .entry("special_ability".into())
            .or_insert_with(|| AbilityCategoryDefinition {
                choice_restrictions: Default::default(),
                id: "special_ability".into(),
                name: "Special Ability".into(),
                category: Some("Special Ability".into()),
                type_tags: vec!["SpecialAbility".into()],
                ability_list: Vec::new(),
                pool: None,
            });
    }
}

fn build_feat_choose_spec(choice: Option<&FeatChoice>) -> Option<String> {
    choice.map(|choice| {
        if matches!(
            choice.category.to_ascii_uppercase().as_str(),
            "SCHOOLS" | "SPELLS" | "SKILLS" | "WEAPONPROF" | "ARMORPROF" | "SHIELDPROF" | "DOMAIN"
        ) {
            format!("{}|{}", choice.category, choice.types.join(","))
        } else {
            format!(
                "ABILITY|{}|TYPE={}",
                choice.category,
                choice.types.join(",")
            )
        }
    })
}

fn ensure_list_choice_effect(
    effects: &mut Vec<Effect>,
    choose_spec: Option<&str>,
    citation: &str,
    effective_name: &str,
) {
    let needs_list_choice = effects.iter().any(|e| match &e.action {
        EffectAction::Modify { modifier } => modifier.target.contains("%LIST"),
        EffectAction::ModifyFormula {
            target, expression, ..
        } => target.contains("%LIST") || expression.contains("%LIST"),
        EffectAction::ModifyVariable {
            names, expression, ..
        } => names.iter().any(|n| n.contains("%LIST")) || expression.contains("%LIST"),
        EffectAction::DefineVariable { name, expression } => {
            name.contains("%LIST") || expression.contains("%LIST")
        }
        _ => false,
    });
    if needs_list_choice {
        if let Some(spec) = choose_spec {
            if !effects
                .iter()
                .any(|e| matches!(e.action, EffectAction::Choose { .. }))
            {
                effects.insert(
                    0,
                    Effect {
                        phase: EffectPhase::Feat,
                        condition: None,
                        action: EffectAction::Choose {
                            spec: spec.to_string(),
                        },
                        source: Provenance::new(citation, format!("{effective_name} choice")),
                    },
                );
            }
        }
    }
}

fn lower_single_feat(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
    feat: &TomlFeat,
) -> bool {
    let citation = format_citation(book, feat.page);
    let already_present = pack.abilities.contains_key(&feat.id)
        || pack.entities.iter().any(|e| {
            matches!(e.category, EntityCategory::Feat | EntityCategory::Ability)
                && e.name.eq_ignore_ascii_case(&feat.name)
        });
    let Some(resolved) = ctx
        .supersessions
        .resolve(
            pack,
            ctx.legacy_policy,
            SupersessionRequest {
                book_id: &book.id,
                edition_badge: badge,
                kind: "feat",
                id: &feat.id,
                name: &feat.name,
                citation: &citation,
                already_present,
            },
            || feat.summary.clone(),
        )
        .into_resolved()
    else {
        return false;
    };

    let (category, entity_cat) = classify_feat_category(&feat.feat_types);
    ensure_feat_ability_category(pack, category);

    let entity_id = EntityId::new(
        ctx.ruleset,
        &book.id,
        if entity_cat == EntityCategory::Ability {
            "ability"
        } else {
            "feat"
        },
        &resolved.effective_id,
    );
    let choose_spec = build_feat_choose_spec(feat.choice.as_ref());
    let mut effects =
        ctx.migrations
            .migrate_effects(&feat.effects, &book.edition, ctx.legacy_policy);
    ensure_list_choice_effect(
        &mut effects,
        choose_spec.as_deref(),
        &citation,
        &resolved.effective_name,
    );

    let mut entity = CompiledEntity {
        id: entity_id.clone(),
        category: entity_cat,
        name: resolved.effective_name.clone(),
        type_tags: feat.feat_types.clone(),
        effects,
        requirements: ctx.migrations.migrate_predicates(
            &feat.requirements,
            &book.edition,
            ctx.legacy_policy,
        ),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: citation.clone(),
        ability_category: Some(category.into()),
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: Default::default(),
        metadata: Default::default(),
    };
    entity.metadata.spell_rule = feat.spell_rule;
    entity.metadata.metamagic_cost = feat.metamagic_cost;
    entity.metadata.sudden_rule = feat.sudden_rule;
    if category != "Special Ability" {
        entity
            .facts
            .insert("NativeRuleId".into(), resolved.qualified);
    }
    if !feat.summary.is_empty() {
        entity.facts.insert("Summary".into(), feat.summary.clone());
    }
    if !feat.pending.is_empty() {
        entity
            .facts
            .insert("NativeRulePending".into(), feat.pending.join("; "));
    }

    pack.abilities.insert(
        entity_id.key.clone(),
        AbilityDefinition {
            id: entity_id.key.clone(),
            name: resolved.effective_name.clone(),
            category: Some(category.into()),
            type_tags: feat.feat_types.clone(),
            stack: Some(feat.repeatable),
            multi: Some(feat.repeatable),
            choose: choose_spec,
        },
    );
    record_provenance(pack, "feat", &resolved.effective_id, &book.id, citation);
    pack.entities.push(entity);
    true
}

pub(super) fn lower_feats(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
) -> usize {
    let mut count = 0usize;
    for feat in &book.feats {
        if lower_single_feat(pack, ctx, book, badge, feat) {
            count += 1;
        }
    }
    count
}
