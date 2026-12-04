//! Lowering passes for classes (base, NPC, prestige, paragon, monster, edition variants) and ACFs.

use super::compile::CompileContext;
use super::entity_schema::TomlClass;
use super::manifest_schema::BookManifestFile;
use super::supersede::{format_citation, record_provenance, SupersessionRequest};
use crate::error::ImportError;
use crate::native::power_name;
use pcgen_core::build::FeatureCoverage;
use pcgen_core::magic::{ClassMagic, FeatureLevel};
use pcgen_core::*;
use std::collections::{BTreeMap, BTreeSet};

fn class_variant_summary(cls: &TomlClass) -> String {
    if cls.description.is_empty() {
        format!(
            "d{} HD · {} skill pts/lvl · {:?} BAB",
            cls.hit_die, cls.skill_points, cls.attack
        )
    } else {
        cls.description.clone()
    }
}

fn register_class_edition_variant(
    pack: &mut CompiledRulePack,
    book: &BookManifestFile,
    cls: &TomlClass,
    badge: &str,
    canonical_id: &str,
) -> String {
    let canonical_short = canonical_id
        .rsplit_once(':')
        .map(|(_, s)| s.to_string())
        .unwrap_or_else(|| cls.id.clone());
    let mut vdef = VariantDefinition::new(
        format!(
            "{}:edition_variant:{}",
            book.id,
            cls.id.to_ascii_lowercase().replace(' ', "_")
        ),
        format!("{} ({badge} Printing)", cls.name),
    );
    vdef.applies_to = Some(canonical_short.clone());
    vdef.kind = Some("edition_variant".into());
    vdef.summary = class_variant_summary(cls);
    vdef.grants = cls
        .features
        .iter()
        .map(|f| format!("{}|PRECLASS:1,{canonical_short}={}", f.name, f.level))
        .collect();
    pack.variants.insert(vdef.id.clone(), vdef);
    canonical_short
}

fn apply_class_casting_and_features(
    class: &mut ClassDefinition,
    cls: &TomlClass,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    effective_name: &str,
) -> ClassMagic {
    if let Some(casting) = &cls.casting {
        class.spellcasting_ability = Some(casting.ability.clone());
        class.casting_type = casting.mode;
        class.spell_power = casting.power;
        class.spell_type = power_name(casting.power).into();
        class.spell_slots = casting
            .slots
            .iter()
            .map(|row| (row.level, row.slots.clone()))
            .collect();
        class.spells_known = casting
            .known
            .iter()
            .map(|row| (row.level, row.slots.clone()))
            .collect();
    }
    for row in &cls.advancement {
        class
            .level_spellcaster_advance
            .entry(row.level)
            .or_default()
            .push(row.scope.name().into());
    }

    let mut magic =
        ctx.migrations
            .migrate_class_magic(&cls.magic, &book.edition, ctx.legacy_policy);
    if !cls.features.is_empty() {
        let mut prog: Vec<FeatureLevel> = cls
            .features
            .iter()
            .map(|f| FeatureLevel {
                level: f.level,
                name: f.name.clone(),
                summary: f.summary.clone(),
                coverage: FeatureCoverage {
                    data: f.data,
                    qualification: f.qualification,
                    execution: f.execution,
                    note: f.note.clone(),
                },
            })
            .collect();
        prog.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.name.cmp(&b.name)));
        magic.progression.extend(prog);
    }
    let mut anchor_by_level_name = BTreeMap::<(u32, String), String>::new();
    for f in &cls.features {
        if let Some(anc) = &f.anchor {
            anchor_by_level_name.insert((f.level, f.name.clone()), anc.clone());
        }
    }
    for fl in &magic.progression {
        let anc = anchor_by_level_name.get(&(fl.level, fl.name.clone()));
        class
            .level_abilities
            .entry(fl.level)
            .or_default()
            .push(ClassGrant {
                pool: Some(format!("{effective_name} Class Feature")),
                feature: format!("{effective_name} ~ {}", fl.name),
                mode: GrantMode::Automatic,
                unless_replaced: anc.into_iter().cloned().collect(),
                unless_category: anc.map(|_| "ACF".into()),
                guards: Vec::new(),
            });
    }
    magic
}

struct ClassFeatPoolContext<'a> {
    effective_id: &'a str,
    effective_name: &'a str,
    citation: &'a str,
    badge: &'a str,
    is_superseded: bool,
}

fn apply_class_feat_pools(
    pack: &mut CompiledRulePack,
    class: &mut ClassDefinition,
    entity: &mut CompiledEntity,
    cls: &TomlClass,
    pool_ctx: ClassFeatPoolContext<'_>,
) {
    for pool in &cls.feat_pools {
        let pool_id = if pool_ctx.is_superseded {
            format!("{}_{}", pool.id, pool_ctx.badge.replace('.', ""))
        } else {
            pool.id.clone()
        };
        let mut track_levels = pool.levels.clone();
        track_levels.sort_unstable();
        track_levels.dedup();
        class.bonus_feat_tracks.push(BonusFeatTrack {
            id: pool_id.clone(),
            name: pool.name.clone(),
            levels: track_levels,
            allowed_types: pool.allowed_types.clone(),
            allowed_feats: pool.allowed_feats.clone(),
        });
        let variable = format!("NativePool_{pool_id}");
        let class_variable = formula_vocab::class_level_variable(pool_ctx.effective_id);
        let expression = pool
            .levels
            .iter()
            .map(|level| format!("if({class_variable}>={level},1,0)"))
            .collect::<Vec<_>>()
            .join("+");
        let pool_category = if pool.id == "rogue_special_ability"
            || pool
                .allowed_types
                .iter()
                .any(|t| t == "RogueSpecialAbility")
        {
            "rogue_special_ability"
        } else {
            "FEAT"
        };
        pack.ability_categories.insert(
            pool_id.clone(),
            AbilityCategoryDefinition {
                choice_restrictions: pool.choice_restrictions.clone(),
                id: pool_id,
                name: pool.name.clone(),
                category: Some(pool_category.into()),
                type_tags: pool.allowed_types.clone(),
                ability_list: pool.allowed_feats.clone(),
                pool: Some(variable.clone()),
            },
        );
        entity.effects.push(Effect {
            phase: EffectPhase::Class,
            condition: None,
            action: EffectAction::DefineVariable {
                name: variable,
                expression,
            },
            source: Provenance::new(
                pool_ctx.citation,
                format!("{} feat pool", pool_ctx.effective_name),
            ),
        });
    }
}

fn apply_class_bonus_feat_tracks(
    class: &mut ClassDefinition,
    book_id: &str,
    cls: &TomlClass,
    effective_id: &str,
    badge: &str,
    is_superseded: bool,
) -> Result<(), ImportError> {
    for track in &cls.bonus_feat_tracks {
        if track.id.trim().is_empty() {
            return Err(ImportError::validation(format!(
                "{book_id}: bonus_feat_tracks entry on class `{effective_id}` has an empty id"
            )));
        }
        if track
            .levels
            .iter()
            .any(|level| *level == 0 || *level > cls.max_level)
        {
            return Err(ImportError::validation(format!(
                "{book_id}: bonus_feat_tracks `{}` on class `{effective_id}` has level outside 1..={}",
                track.id, cls.max_level
            )));
        }
        let unique: BTreeSet<u32> = track.levels.iter().copied().collect();
        if unique.len() != track.levels.len() {
            return Err(ImportError::validation(format!(
                "{book_id}: bonus_feat_tracks `{}` on class `{effective_id}` contains duplicate levels",
                track.id
            )));
        }
        let track_id = if is_superseded {
            format!("{}_{}", track.id, badge.replace('.', ""))
        } else {
            track.id.clone()
        };
        if class
            .bonus_feat_tracks
            .iter()
            .any(|existing| existing.id.eq_ignore_ascii_case(&track_id))
        {
            return Err(ImportError::duplicate(format!(
                "{book_id}: duplicate bonus_feat_tracks id `{track_id}` on class `{effective_id}`"
            )));
        }
        class.bonus_feat_tracks.push(BonusFeatTrack {
            id: track_id,
            name: track.name.clone(),
            levels: unique.into_iter().collect(),
            allowed_types: track.allowed_types.clone(),
            allowed_feats: track.allowed_feats.clone(),
        });
    }
    Ok(())
}

fn register_class_sudden_grants(
    pack: &mut CompiledRulePack,
    magic: &ClassMagic,
    effective_id: &str,
    effective_name: &str,
) {
    for grant in &magic.sudden_grants {
        let id = format!(
            "{}_sudden_{}",
            effective_id.to_lowercase().replace(' ', "_"),
            grant.level
        );
        pack.ability_categories.insert(
            id.clone(),
            AbilityCategoryDefinition {
                choice_restrictions: Default::default(),
                id,
                name: format!("{effective_name} {} replacement", grant.level),
                category: Some("FEAT".into()),
                type_tags: vec!["Metamagic".into()],
                ability_list: Vec::new(),
                pool: Some("0".into()),
            },
        );
    }
}

fn lower_single_class(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
    cls: &TomlClass,
) -> Result<bool, ImportError> {
    if cls.hit_die == 0 || cls.max_level == 0 {
        return Err(ImportError::validation(format!(
            "{}: invalid class hit_die or max_level",
            cls.id
        )));
    }
    let citation = format_citation(book, cls.page);
    let already_present = pack.classes.contains_key(&cls.id);
    let Some(resolved) = ctx
        .supersessions
        .resolve(
            pack,
            ctx.legacy_policy,
            SupersessionRequest {
                book_id: &book.id,
                edition_badge: badge,
                kind: "class",
                id: &cls.id,
                name: &cls.name,
                citation: &citation,
                already_present,
            },
            || class_variant_summary(cls),
        )
        .into_resolved()
    else {
        return Ok(false);
    };

    let is_superseded = resolved.superseded_canonical_id.is_some();
    let serves_as_canonical = resolved
        .superseded_canonical_id
        .as_deref()
        .map(|canonical_id| register_class_edition_variant(pack, book, cls, badge, canonical_id));

    let migrated_skills =
        ctx.migrations
            .migrate_skill_list(&cls.class_skills, &book.edition, ctx.legacy_policy);

    let mut class = ClassDefinition::new(&resolved.effective_id, &resolved.effective_name);
    class.description = cls.description.clone();
    class.hit_die = format!("d{}", cls.hit_die);
    class.max_level = cls.max_level;
    class.is_prestige = cls.kind.is_prestige();
    class.is_psionic = cls.psionic || cls.magic.psionic.is_some();
    class.requires_spellbook = cls.requires_spellbook;
    class.serves_as = serves_as_canonical;
    class.attack_progression = cls.attack;
    class.fortitude = cls.fortitude;
    class.reflex = cls.reflex;
    class.will = cls.will;
    class.skill_points_per_level = cls.skill_points;
    class.class_skills = migrated_skills;
    class.type_tags = cls.kind.type_tags();
    if let Some(psionic_meta) = &cls.magic.psionic {
        if !psionic_meta.ability.is_empty() && class.spellcasting_ability.is_none() {
            class.spellcasting_ability = Some(psionic_meta.ability.clone());
        }
    }

    let magic =
        apply_class_casting_and_features(&mut class, cls, ctx, book, &resolved.effective_name);

    let entity_id = EntityId::new(ctx.ruleset, &book.id, "class", &resolved.effective_id);
    let mut entity = CompiledEntity {
        id: entity_id,
        category: EntityCategory::Class,
        name: resolved.effective_name.clone(),
        type_tags: class.type_tags.clone(),
        effects: ctx
            .migrations
            .migrate_effects(&cls.effects, &book.edition, ctx.legacy_policy),
        requirements: ctx.migrations.migrate_predicates(
            &cls.requirements,
            &book.edition,
            ctx.legacy_policy,
        ),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: citation.clone(),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: CreatureTraits {
            spell_resistance: cls.spell_resistance.clone(),
            ..Default::default()
        },
        metadata: Default::default(),
    };
    entity
        .facts
        .insert("NativeRuleId".into(), resolved.qualified);
    entity.facts.insert("SourceBookId".into(), book.id.clone());
    entity
        .facts
        .insert("SourceTier".into(), book.tier.short_badge().into());
    if let Some(zh) = &cls.zh_name {
        entity.facts.insert("ZhName".into(), zh.clone());
    }
    if !cls.pending.is_empty() {
        entity
            .facts
            .insert("NativeRulePending".into(), cls.pending.join("; "));
    }

    apply_class_feat_pools(
        pack,
        &mut class,
        &mut entity,
        cls,
        ClassFeatPoolContext {
            effective_id: &resolved.effective_id,
            effective_name: &resolved.effective_name,
            citation: &citation,
            badge,
            is_superseded,
        },
    );
    apply_class_bonus_feat_tracks(
        &mut class,
        &book.id,
        cls,
        &resolved.effective_id,
        badge,
        is_superseded,
    )?;
    register_class_sudden_grants(
        pack,
        &magic,
        &resolved.effective_id,
        &resolved.effective_name,
    );

    entity.metadata.class_magic = Some(magic);
    pack.progressions.insert(
        resolved.effective_id.clone(),
        ClassProgression::from_class(&class),
    );
    record_provenance(pack, "class", &resolved.effective_id, &book.id, citation);
    pack.classes.insert(resolved.effective_id, class);
    pack.entities.push(entity);
    Ok(true)
}

pub(super) fn lower_classes(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
) -> Result<usize, ImportError> {
    let mut count = 0usize;
    for cls in &book.classes {
        if lower_single_class(pack, ctx, book, badge, cls)? {
            count += 1;
        }
    }
    Ok(count)
}

pub(super) fn lower_variants(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
) -> usize {
    let mut count = 0usize;
    for var in &book.variants {
        let citation = format_citation(book, var.page);
        let mut vdef = VariantDefinition::new(&var.id, &var.name);
        vdef.applies_to = Some(var.target_class.clone());
        vdef.replaces = var.replaces.clone();
        vdef.grants = var
            .grants
            .iter()
            .map(|g| format!("{}|PRECLASS:1,{}={}", g.name, var.target_class, g.level))
            .collect();
        vdef.class_skills = ctx.migrations.migrate_skill_list(
            &var.add_class_skills,
            &book.edition,
            ctx.legacy_policy,
        );
        vdef.effects =
            ctx.migrations
                .migrate_effects(&var.effects, &book.edition, ctx.legacy_policy);
        vdef.spellcaster_advance = var.spellcaster_advance;
        vdef.kind = Some(var.kind.clone());
        vdef.summary = var.summary.clone();
        vdef.override_hit_die = var.override_hit_die;
        vdef.override_attack = var.override_attack;
        vdef.override_skill_points = var.override_skill_points;
        record_provenance(pack, "variant", &var.id, &book.id, citation);
        pack.variants.insert(var.id.clone(), vdef);
        count += 1;
    }
    count
}
