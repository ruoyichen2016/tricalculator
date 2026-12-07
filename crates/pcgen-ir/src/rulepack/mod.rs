//! Lowering of raw records into the runtime `CompiledRulePack`.

mod effects;
mod metadata;
mod predicate;
mod tag_parsers;

#[cfg(test)]
mod tests;

pub use effects::lower_bonus_effect;
pub use pcgen_core::pack::{CompiledPackHeader, CompiledRulePack, ImportReport};

#[allow(unused_imports)]
pub(crate) use effects::GrantShape;
pub(crate) use effects::{expand_ability_grants, lower_define, parse_grant_shape};
pub(crate) use tag_parsers::{
    parse_added_domains, parse_damage_reduction, parse_exchange_level, parse_natural_attacks,
    parse_prohibited_spell,
};

use crate::patches::PatchOperation;
use crate::source::RawRecord;
use crate::typed::{build_typed_definitions, parse_creature_traits};
use pcgen_core::{
    CompiledEntity, Effect, EffectPhase, EntityId, Predicate, Provenance, RuleCoverage,
    TemporaryValue, TypedDefinitions,
};
use std::collections::BTreeSet;

/// Lower records into the runtime IR.
///
/// The first cut preserves legacy tags and creates stable IDs.  Tag-specific
/// lowering (`BONUS`, `PRE*`, `ABILITY`, ...) plugs into this function during
/// migration; unknown data is never silently discarded.
pub fn lower_records(
    game_mode: Option<String>,
    sources: Vec<String>,
    records: &[RawRecord],
) -> (CompiledRulePack, ImportReport) {
    let ruleset = game_mode.as_deref().unwrap_or("unknown");
    let mut coverage = RuleCoverage::default();
    let mut entities = Vec::new();
    let mut current_class: Option<String> = None;

    for record in records {
        entities.push(lower_record(
            ruleset,
            record,
            &mut current_class,
            &mut coverage,
        ));
    }

    merge_ability_mod_entities(&mut entities);

    let typed = build_typed_definitions(records);
    let typed_digest = typed_digest(&typed);
    let rules_fingerprint = pcgen_core::rules_fingerprint(&pcgen_core::RuleFingerprintInput {
        game_mode: game_mode.as_deref().unwrap_or("unknown"),
        sources: &sources,
        entities: &entities,
        progressions: &typed.progressions,
        classes: &typed.classes,
        variants: &typed.variants,
        typed_digest: &typed_digest,
    });
    let spell_effects = entities
        .iter()
        .filter(|entity| {
            matches!(
                entity.category,
                pcgen_core::EntityCategory::Spell | pcgen_core::EntityCategory::Domain
            )
        })
        .map(|entity| entity.effects.len())
        .sum();
    let psionic_effects = entities
        .iter()
        .filter(|entity| {
            entity.category == pcgen_core::EntityCategory::Spell && spell_is_psionic(&typed, entity)
        })
        .map(|entity| entity.effects.len())
        .sum();
    let pack = CompiledRulePack {
        maneuvers: Default::default(),
        header: CompiledPackHeader {
            game_mode,
            sources,
            rules_fingerprint,
            data_ref: None,
            // Filled in by the `.pcc` loader, which is the only place that knows
            // the include graph; lowering sees records, not campaigns.
            campaigns: Vec::new(),
            profile_title: None,
            legacy_policy: Default::default(),
            active_tiers: Vec::new(),
        },
        entities,
        coverage: coverage.clone(),
        races: typed.races,
        classes: typed.classes,
        skills: typed.skills,
        spells: typed.spells,
        equipment: typed.equipment,
        equipment_modifiers: typed.equipment_modifiers,
        deities: typed.deities,
        domains: typed.domains,
        variants: typed.variants,
        kits: typed.kits,
        templates: typed.templates,
        abilities: typed.abilities,
        ability_categories: typed.ability_categories,
        creature_trait_records: typed.creature_trait_records,
        companion_mods: typed.companion_mods,
        sizes: typed.sizes,
        stats: typed.stats,
        alignments: typed.alignments,
        progressions: typed.progressions,
        books: Vec::new(),
        edition_variants: Vec::new(),
        entity_books: Default::default(),
        entity_citations: Default::default(),
        powers: Default::default(),
        soulmelds: Default::default(),
        invocations: Default::default(),
        vestiges: Default::default(),
        mysteries: Default::default(),
        utterances: Default::default(),
        slot_trees: Default::default(),
        rule_lenses: Default::default(),
        skill_cuts: Default::default(),
        magic_tracks: Default::default(),
        lifted_class_skills: Default::default(),
        lifted_race_dr: Default::default(),
        default_lens_id: None,
        mounted_extensions: Vec::new(),
        runtime_cache: Default::default(),
    };
    let report = ImportReport {
        coverage,
        patch_operations: 0,
        diagnostics: 0,
        error_diagnostics: 0,
        spell_effects,
        psionic_effects,
    };
    (pack, report)
}

struct LoweredRecordTags {
    effects: Vec<Effect>,
    requirements: Vec<Predicate>,
    unsupported_tags: Vec<String>,
    temporary_value: Option<TemporaryValue>,
}

fn lower_record(
    ruleset: &str,
    record: &RawRecord,
    current_class: &mut Option<String>,
    coverage: &mut RuleCoverage,
) -> CompiledEntity {
    let category = record.category.to_ascii_uppercase();
    // `SUBCLASS:` / `SUBCLASSLEVEL:` rows sit between a class header and its
    // level rows and refine the current class.  They are not headers of
    // their own: treating them as such moved `current_class` onto the
    // specialty, so every following level row was keyed
    // `<specialty>#<level>` instead of `<class>#<level>` and its class
    // features never activated for the class.  The RSRD Wizard, whose eight
    // schools precede its level rows, lost every class feature that way.
    let is_class_header = crate::typed::is_class_header_row(record)
        && !record.name.contains(".MOD")
        && !record.name.contains(".COPY=");
    if is_class_header {
        *current_class = Some(record.key.clone());
    }
    let (effective_category, effective_key) =
        if category == "CLASS" && crate::typed::class_level_of_name(&record.name).is_some() {
            let level = record.name.trim().split(':').next().unwrap_or("").trim();
            (
                "CLASS_LEVEL".to_string(),
                format!("{}#{level}", current_class.as_deref().unwrap_or("?")),
            )
        } else {
            (record.category.clone(), record.key.clone())
        };

    let id = EntityId::from_pcgen(
        ruleset,
        record.source.source_id.as_str(),
        &effective_category,
        &effective_key,
    );
    // `CATEGORY:` on ABILITY / ABILITYCATEGORY declares the ability pool
    // and is consumed here rather than reported as legacy.
    let ability_category = if matches!(effective_category.as_str(), "ABILITY" | "ABILITYCATEGORY") {
        record
            .tags
            .iter()
            .find(|tag| tag.name.eq_ignore_ascii_case("CATEGORY"))
            .map(|tag| tag.value.trim().to_string())
            .filter(|value| !value.is_empty())
    } else {
        None
    };

    // `TYPE:Archetype` / `TYPE:Substitution*` marks an ABILITY as a
    // variant; `parse_variant` then consumes its `APPLIESTO`, `REPLACES`
    // and `GRANTS` tags.  Those must not also be reported as legacy.
    let variant_record = effective_category.eq_ignore_ascii_case("ABILITY")
        && crate::typed::is_variant_record(record);
    let is_consumed = |tag_name: &str| {
        metadata::consumed_legacy_tag(&effective_category, tag_name)
            || (variant_record
                && matches!(
                    tag_name.to_ascii_uppercase().as_str(),
                    "APPLIESTO" | "REPLACES" | "GRANTS"
                ))
    };

    let legacy_tags: Vec<String> = record
        .tags
        .iter()
        .filter(|tag| !known_tag(&tag.name) && !is_consumed(&tag.name))
        .map(|tag| format!("{}:{}", tag.name, tag.value))
        .collect();
    for tag in record
        .tags
        .iter()
        .filter(|tag| !known_tag(&tag.name) && !is_consumed(&tag.name))
    {
        coverage.record_legacy_tag(&tag.name);
    }
    let provenance = Provenance::new(
        record.source.path.display().to_string(),
        format!("PCGen {} definition", category),
    )
    .with_line(record.source.line);
    let phase = phase_for_category(&effective_category);

    let lowered = lower_record_tags(record, phase, &provenance, current_class.as_deref());
    let known = record
        .tags
        .iter()
        .filter(|tag| known_tag(&tag.name))
        .count();
    for entry in &lowered.unsupported_tags {
        let tag_name = entry.split(':').next().unwrap_or(entry.as_str());
        coverage.record_unsupported_tag(tag_name);
    }
    coverage.record_entity(
        &effective_category,
        lowered.effects.len(),
        legacy_tags.len(),
        lowered.unsupported_tags.len(),
    );
    coverage.record_tags(&effective_category, record.tags.len(), known);
    coverage.record_effect_actions(&effective_category, &lowered.effects);
    let mut traits = pcgen_core::CreatureTraits::default();
    parse_creature_traits(record, &mut traits);
    let entity_metadata = metadata::parse_entity_metadata(record);
    CompiledEntity {
        id,
        category: pcgen_core::EntityCategory::from_pcgen(&effective_category),
        name: record.name.clone(),
        type_tags: record
            .tags
            .iter()
            .filter(|tag| tag.name.eq_ignore_ascii_case("TYPE"))
            .flat_map(|tag| tag.value.split(['.', ',', '|']))
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect(),
        effects: lowered.effects,
        requirements: lowered.requirements,
        legacy_tags,
        unsupported_tags: lowered.unsupported_tags,
        source: record.source.path.display().to_string(),
        ability_category,
        temporary_value: lowered.temporary_value,
        facts: tag_parsers::parse_facts(record),
        traits,
        metadata: entity_metadata,
    }
}

fn lower_record_tags(
    record: &RawRecord,
    phase: EffectPhase,
    provenance: &Provenance,
    current_class: Option<&str>,
) -> LoweredRecordTags {
    let mut effects = Vec::new();
    let mut requirements = Vec::new();
    let mut unsupported_tags = Vec::new();
    let mut temporary_value = None;
    for tag in &record.tags {
        let upper = tag.name.to_ascii_uppercase();
        if upper == "BONUS" {
            match effects::lower_bonus(tag, phase, provenance, current_class) {
                Some(effect) => {
                    if effects::condition_has_unsupported_predicate(effect.condition.as_ref()) {
                        unsupported_tags.push(format!("BONUS:{}", tag.value));
                    }
                    effects.push(effect);
                }
                None => unsupported_tags.push(format!("BONUS:{}", tag.value)),
            }
        } else if upper == "TEMPBONUS" {
            match effects::lower_temp_bonus(record, tag, phase, provenance, current_class) {
                Some(effect) => {
                    if effects::condition_has_unsupported_predicate(effect.condition.as_ref()) {
                        unsupported_tags.push(format!("TEMPBONUS:{}", tag.value));
                    }
                    effects.push(effect);
                }
                None => unsupported_tags.push(format!("TEMPBONUS:{}", tag.value)),
            }
        } else if upper == "TEMPVALUE" {
            match effects::parse_temporary_value(tag) {
                Some(value) => temporary_value = Some(value),
                None => unsupported_tags.push(format!("TEMPVALUE:{}", tag.value)),
            }
        } else if upper == "DEFINE" || upper == "VAR" {
            match lower_define(tag) {
                Some(effect) => effects.push(effect),
                None => unsupported_tags.push(format!("{}:{}", tag.name, tag.value)),
            }
        } else if upper == "ABILITY" || upper == "AUTO" {
            let values = if upper == "ABILITY" {
                expand_ability_grants(&tag.value)
            } else {
                vec![tag.value.clone()]
            };
            for value in values {
                let mut row = tag.clone();
                row.value = value;
                match effects::lower_grant(record, &row) {
                    Some(effect) => effects.push(effect),
                    None => unsupported_tags.push(format!("{}:{}", row.name, row.value)),
                }
            }
        } else if upper == "CHOOSE" {
            match effects::lower_choose(tag) {
                Some(effect) => effects.push(effect),
                None => unsupported_tags.push(format!("CHOOSE:{}", tag.value)),
            }
        } else if upper == "SA" || upper == "SAB" {
            match effects::lower_special_ability(tag, phase, provenance, &mut effects) {
                Some(()) => {}
                None => unsupported_tags.push(format!("{}:{}", tag.name, tag.value)),
            }
        } else if crate::tags::is_predicate_tag(&upper) {
            match predicate::parse_predicate(&format!("{}:{}", tag.name, tag.value)) {
                Some(pred) => requirements.push(pred),
                None => unsupported_tags.push(format!("{}:{}", tag.name, tag.value)),
            }
        }
    }
    LoweredRecordTags {
        effects,
        requirements,
        unsupported_tags,
        temporary_value,
    }
}

fn phase_for_category(category: &str) -> EffectPhase {
    match category.to_ascii_uppercase().as_str() {
        "RACE" => EffectPhase::Race,
        "CLASS" | "CLASS_LEVEL" => EffectPhase::Class,
        "TEMPLATE" => EffectPhase::Template,
        "ABILITY" | "FEAT" => EffectPhase::Feat,
        "EQUIPMENT" | "EQUIPMOD" => EffectPhase::Equipment,
        "DEITY" | "DOMAIN" => EffectPhase::Faith,
        _ => EffectPhase::Global,
    }
}

fn known_tag(name: &str) -> bool {
    crate::tags::is_known_tag(&name.to_ascii_uppercase())
}

pub fn patch_count(operations: &[PatchOperation]) -> usize {
    operations.len()
}

/// Collect distinct categories present in a pack.
pub fn categories(pack: &CompiledRulePack) -> BTreeSet<String> {
    pack.entities
        .iter()
        .map(|entity| entity.category.as_str().to_string())
        .collect()
}

/// Merge PCGen ability `.MOD` records into their base entity.
///
/// The lowering pass is line-oriented, so a base ability header and its
/// following `.MOD` lines become separate entities.  In PCGen the `.MOD`
/// records modify the base ability; merging their effects makes the base key
/// resolve to the real implementation (e.g. `Halfling Racial Trait Default`).
fn merge_ability_mod_entities(entities: &mut [CompiledEntity]) {
    let mut merges: Vec<(usize, usize)> = Vec::new();
    for (mod_index, entity) in entities.iter().enumerate() {
        let Some(base_name) = entity.name.trim().strip_suffix(".MOD") else {
            continue;
        };
        let base_name = base_name.rsplit('|').next().unwrap_or(base_name).trim();
        let wanted = normalized_key(base_name);
        if let Some(base_index) = entities.iter().enumerate().find_map(|(index, candidate)| {
            if index == mod_index {
                return None;
            }
            let candidate_key = normalized_key(&candidate.id.key);
            let candidate_name = normalized_key(&candidate.name);
            (candidate_key == wanted || candidate_name == wanted).then_some(index)
        }) {
            merges.push((mod_index, base_index));
        }
    }
    for (mod_index, base_index) in merges {
        let effects = std::mem::take(&mut entities[mod_index].effects);
        let requirements = std::mem::take(&mut entities[mod_index].requirements);
        let legacy = std::mem::take(&mut entities[mod_index].legacy_tags);
        let unsupported = std::mem::take(&mut entities[mod_index].unsupported_tags);
        entities[base_index].effects.extend(effects);
        entities[base_index].requirements.extend(requirements);
        entities[base_index].legacy_tags.extend(legacy);
        entities[base_index].unsupported_tags.extend(unsupported);
    }
}

pub(super) fn normalized_key(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace(' ', "_")
}

fn spell_is_psionic(typed: &TypedDefinitions, entity: &CompiledEntity) -> bool {
    typed
        .spells
        .get(&entity.id.key)
        .or_else(|| {
            typed
                .spells
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(&entity.id.key))
                .map(|(_, spell)| spell)
        })
        .is_some_and(|spell| spell.is_psionic)
}

/// Digest of typed definitions that are not already covered by entities or
/// progressions.  Keeping it coarse avoids coupling `pcgen-core` to every
/// typed field while still invalidating a fingerprint when definitions change.
fn typed_digest(typed: &TypedDefinitions) -> String {
    let mut parts = Vec::new();
    for (key, race) in &typed.races {
        parts.push(format!(
            "race:{key}:{}",
            pcgen_core::fingerprint::race_ancestry_fingerprint(race)
        ));
    }
    for key in typed.classes.keys() {
        parts.push(format!("class:{key}"));
    }
    for key in typed.skills.keys() {
        parts.push(format!("skill:{key}"));
    }
    for key in typed.spells.keys() {
        parts.push(format!("spell:{key}"));
    }
    for key in typed.equipment.keys() {
        parts.push(format!("equipment:{key}"));
    }
    for key in typed.equipment_modifiers.keys() {
        parts.push(format!("equipment_modifier:{key}"));
    }
    for key in typed.deities.keys() {
        parts.push(format!("deity:{key}"));
    }
    for key in typed.domains.keys() {
        parts.push(format!("domain:{key}"));
    }
    for key in typed.kits.keys() {
        parts.push(format!("kit:{key}"));
    }
    for (key, template) in &typed.templates {
        parts.push(format!(
            "template:{key}:{}",
            pcgen_core::fingerprint::template_transform_fingerprint(
                &template.effective_transform()
            )
        ));
    }
    for key in typed.abilities.keys() {
        parts.push(format!("ability:{key}"));
    }
    for key in typed.ability_categories.keys() {
        parts.push(format!("ability-category:{key}"));
    }
    for key in typed.creature_trait_records.keys() {
        parts.push(format!("trait-record:{key}"));
    }
    for (key, rows) in &typed.companion_mods {
        parts.push(format!("companion-mod:{key}:{}", rows.len()));
        for row in rows {
            parts.push(format!(
                "companion-row:{}",
                pcgen_core::fingerprint::companion_mod_fingerprint(row)
            ));
        }
    }
    for key in typed.sizes.keys() {
        parts.push(format!("size:{key}"));
    }
    for key in typed.stats.keys() {
        parts.push(format!("stat:{key}"));
    }
    for key in typed.alignments.keys() {
        parts.push(format!("alignment:{key}"));
    }
    parts.push(format!("counts:{}", parts.len()));
    pcgen_core::hash_parts(&parts)
}
