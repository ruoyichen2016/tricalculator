//! Pack frame initialization, multi-book compilation orchestration, and second-pass linkers.

use super::entity_schema::TomlSpellListExtension;
use super::lower_classes::{lower_classes, lower_variants};
use super::lower_entities::{lower_feats, lower_races, lower_skills};
use super::lower_magic::{
    lower_invocations, lower_maneuvers, lower_mysteries, lower_powers, lower_soulmelds,
    lower_spells, lower_utterances, lower_vestiges,
};
use super::lower_world::{
    lower_companion_mods, lower_deities, lower_domains, lower_equipment, lower_equipment_modifiers,
    lower_templates,
};
use super::manifest_schema::{BookManifestFile, ConversionTableFile};
use super::migrate::MigrationTables;
use super::presets::{parse_core_lens_str, LoadedLensPreset};
use super::supersede::{book_sort_rank, edition_badge, format_citation, SupersessionIndex};
use crate::error::ImportError;
use pcgen_core::coords::{CutId, LensId};
use pcgen_core::facet_mask::CutSpec;
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::*;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const CORE_LENS_SOURCES: [(&str, &str); 4] = [
    (
        "dnd30.toml",
        include_str!("../../../../data/lenses/dnd30.toml"),
    ),
    (
        "dnd35.toml",
        include_str!("../../../../data/lenses/dnd35.toml"),
    ),
    (
        "pf1_core.toml",
        include_str!("../../../../data/lenses/pf1_core.toml"),
    ),
    (
        "pf1_unchained.toml",
        include_str!("../../../../data/lenses/pf1_unchained.toml"),
    ),
];

fn builtin_core_lenses_and_cuts() -> &'static (BTreeMap<LensId, RuleLens>, BTreeMap<CutId, CutSpec>)
{
    static CACHE: OnceLock<(BTreeMap<LensId, RuleLens>, BTreeMap<CutId, CutSpec>)> =
        OnceLock::new();
    CACHE.get_or_init(|| {
        let mut lenses = BTreeMap::new();
        let mut cuts = BTreeMap::new();
        for (label, source) in CORE_LENS_SOURCES {
            if let Ok(LoadedLensPreset { id, lens, cut, .. }) = parse_core_lens_str(label, source) {
                cuts.insert(cut.id.clone(), cut);
                lenses.insert(id, lens);
            }
        }
        if lenses.is_empty() {
            for lens in [
                RuleLens::dnd30(),
                RuleLens::dnd35(),
                RuleLens::pf1_core(),
                RuleLens::pf1_unchained(),
            ] {
                lenses.insert(lens.id.clone(), lens);
            }
        }
        (lenses, cuts)
    })
}

fn default_lens_for_ruleset(ruleset: &str) -> LensId {
    let lower = ruleset.trim().to_ascii_lowercase();
    if lower == "dnd30" || lower.starts_with("3.0") || lower == "30e" {
        LensId::new("dnd30")
    } else if lower == "pf1_unchained" || lower.contains("unchained") {
        LensId::new("pf1_unchained")
    } else if lower == "pf1" || lower == "pf1_core" || lower.contains("pathfinder") {
        LensId::new("pf1_core")
    } else {
        LensId::new("dnd35")
    }
}

pub(super) struct CompileContext<'a> {
    pub(super) ruleset: &'a str,
    pub(super) legacy_policy: LegacyPolicy,
    pub(super) migrations: MigrationTables<'a>,
    pub(super) supersessions: SupersessionIndex,
}

pub(super) fn empty_d20_pack(
    profile_title: &str,
    legacy_policy: LegacyPolicy,
    active_tiers: Vec<SourceTier>,
) -> CompiledRulePack {
    let mut pack = CompiledRulePack {
        maneuvers: BTreeMap::new(),
        header: CompiledPackHeader {
            game_mode: Some("35e".into()),
            sources: Vec::new(),
            rules_fingerprint: "gladius-raw".into(),
            data_ref: None,
            campaigns: vec![CampaignSource {
                name: profile_title.to_string(),
                key: Some(profile_title.to_string()),
                book_types: vec!["Core Rules".into(), "Supplement".into()],
                is_root: true,
            }],
            profile_title: Some(profile_title.to_string()),
            legacy_policy,
            active_tiers,
        },
        entities: Vec::new(),
        coverage: Default::default(),
        races: BTreeMap::new(),
        classes: BTreeMap::new(),
        skills: BTreeMap::new(),
        spells: BTreeMap::new(),
        equipment: BTreeMap::new(),
        equipment_modifiers: BTreeMap::new(),
        deities: BTreeMap::new(),
        domains: BTreeMap::new(),
        variants: BTreeMap::new(),
        kits: BTreeMap::new(),
        templates: BTreeMap::new(),
        abilities: BTreeMap::new(),
        ability_categories: BTreeMap::new(),
        creature_trait_records: BTreeMap::new(),
        companion_mods: BTreeMap::new(),
        sizes: BTreeMap::new(),
        stats: BTreeMap::new(),
        alignments: BTreeMap::new(),
        progressions: BTreeMap::new(),
        books: Vec::new(),
        edition_variants: Vec::new(),
        entity_books: BTreeMap::new(),
        entity_citations: BTreeMap::new(),
        powers: BTreeMap::new(),
        soulmelds: BTreeMap::new(),
        invocations: BTreeMap::new(),
        vestiges: BTreeMap::new(),
        mysteries: BTreeMap::new(),
        utterances: BTreeMap::new(),
        slot_trees: BTreeMap::new(),
        rule_lenses: builtin_core_lenses_and_cuts().0.clone(),
        skill_cuts: builtin_core_lenses_and_cuts().1.clone(),
        magic_tracks: BTreeMap::new(),
        lifted_class_skills: BTreeMap::new(),
        lifted_race_dr: BTreeMap::new(),
        default_lens_id: Some(LensId::new("dnd35")),
        mounted_extensions: Vec::new(),
        runtime_cache: Default::default(),
    };
    seed_standard_d20_frame(&mut pack);
    pack
}

pub(super) fn seed_standard_d20_frame(pack: &mut CompiledRulePack) {
    for (abbr, name) in [
        ("STR", "Strength"),
        ("DEX", "Dexterity"),
        ("CON", "Constitution"),
        ("INT", "Intelligence"),
        ("WIS", "Wisdom"),
        ("CHA", "Charisma"),
    ] {
        pack.stats
            .entry(abbr.into())
            .or_insert_with(|| StatDefinition {
                id: abbr.into(),
                name: name.into(),
                modifier_formula: Some("floor((SCORE-10)/2)".into()),
            });
    }
    for (abbr, name) in [
        ("LG", "Lawful Good"),
        ("NG", "Neutral Good"),
        ("CG", "Chaotic Good"),
        ("LN", "Lawful Neutral"),
        ("TN", "True Neutral"),
        ("CN", "Chaotic Neutral"),
        ("LE", "Lawful Evil"),
        ("NE", "Neutral Evil"),
        ("CE", "Chaotic Evil"),
    ] {
        pack.alignments
            .entry(abbr.into())
            .or_insert_with(|| AlignmentDefinition {
                id: abbr.into(),
                name: name.into(),
                valid_for_deity: Some(true),
                valid_for_follower: Some(true),
            });
    }
    for (idx, (abbr, name)) in [
        ("F", "Fine"),
        ("D", "Diminutive"),
        ("T", "Tiny"),
        ("S", "Small"),
        ("M", "Medium"),
        ("L", "Large"),
        ("H", "Huge"),
        ("G", "Gargantuan"),
        ("C", "Colossal"),
    ]
    .into_iter()
    .enumerate()
    {
        pack.sizes
            .entry(abbr.into())
            .or_insert_with(|| SizeDefinition {
                id: abbr.into(),
                name: name.into(),
                size_number: Some(format!("{:03}", (idx + 1) * 10)),
            });
    }
    pack.ability_categories
        .entry("feat".into())
        .or_insert_with(|| AbilityCategoryDefinition {
            choice_restrictions: Default::default(),
            id: "feat".into(),
            name: "FEAT".into(),
            category: Some("FEAT".into()),
            type_tags: Vec::new(),
            ability_list: Vec::new(),
            pool: None,
        });
}

fn compile_book_into_pack<'a>(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &'a BookManifestFile,
    pending_spell_extensions: &mut Vec<(String, String, &'a TomlSpellListExtension)>,
) -> Result<usize, ImportError> {
    let badge = edition_badge(&book.edition);
    let mut entity_count = 0usize;

    // 1. Skills
    entity_count += lower_skills(pack, ctx, book, badge);
    // 2. Races
    entity_count += lower_races(pack, ctx, book, badge)?;
    // 3. Domains, Deities, Equipment, Equipment Modifiers, Templates, Companion Mods
    entity_count += lower_domains(pack, book)?;
    entity_count += lower_deities(pack, book);
    entity_count += lower_equipment(pack, ctx, book, badge);
    entity_count += lower_equipment_modifiers(pack, ctx, book, badge);
    entity_count += lower_templates(pack, ctx, book, badge);
    entity_count += lower_companion_mods(pack, ctx, book);
    // 4. Spells (pure Vancian) + Subsystem Collections
    entity_count += lower_spells(pack, ctx, book, badge);
    for ext in &book.spell_list_extensions {
        pending_spell_extensions.push((book.id.clone(), format_citation(book, ext.page), ext));
    }
    entity_count += lower_powers(pack, book);
    entity_count += lower_soulmelds(pack, book);
    entity_count += lower_invocations(pack, book);
    entity_count += lower_vestiges(pack, book);
    entity_count += lower_mysteries(pack, book);
    entity_count += lower_utterances(pack, book);
    // 5. Martial Maneuvers & Stances (never stuffed into spells!)
    entity_count += lower_maneuvers(pack, book);
    // 6. Feats
    entity_count += lower_feats(pack, ctx, book, badge);
    // 7. Classes (Base, NPC, Prestige, Racial Paragon, Monster Progression + Edition Variants)
    entity_count += lower_classes(pack, ctx, book, badge)?;
    // 8. Declarative Class Variants / ACFs / Substitution Levels
    entity_count += lower_variants(pack, ctx, book);

    Ok(entity_count)
}

fn update_book_summary(
    summaries: &mut Vec<BookSummary>,
    book: &BookManifestFile,
    entity_count: usize,
) -> Result<(), ImportError> {
    if let Some(existing) = summaries.iter_mut().find(|s| s.id == book.id) {
        if let Some(book_stage) = book.stage {
            if book_stage != existing.stage {
                return Err(ImportError::validation(format!(
                    "book '{}': stage {:?} mismatches catalog stage {:?}",
                    book.id, book_stage, existing.stage
                )));
            }
        }
        existing.authored_entities = entity_count;
        existing.active_in_profile = true;
        if existing.zh_title.is_none() {
            existing.zh_title = book.zh_title.clone();
        }
    } else {
        summaries.push(BookSummary {
            id: book.id.clone(),
            title: book.title.clone(),
            zh_title: book.zh_title.clone(),
            publisher: book.publisher.clone(),
            edition: book.edition.clone(),
            tier: book.tier,
            setting: book.setting.clone(),
            umbrella: false,
            bahamut_pcc: book.bahamut_pcc.clone(),
            lst_files: 0,
            stage: book.stage.unwrap_or(RewriteStage::InProgress),
            authored_entities: entity_count,
            active_in_profile: true,
        });
    }
    Ok(())
}

/// Second pass: resolve cross-book class `bonus_feats` after all books' feats are loaded.
fn resolve_cross_book_bonus_feats(pack: &mut CompiledRulePack) {
    let pending_bonus_feats: Vec<_> = pack
        .entities
        .iter()
        .enumerate()
        .filter_map(|(index, entity)| {
            if entity.category != EntityCategory::Class {
                return None;
            }
            entity
                .metadata
                .class_magic
                .as_ref()
                .filter(|magic| !magic.bonus_feats.is_empty())
                .map(|magic| (index, entity.name.clone(), magic.bonus_feats.clone()))
        })
        .collect();
    for (index, class_name, grants) in pending_bonus_feats {
        for grant in grants {
            let Some(feat_id) = pack
                .entities
                .iter()
                .find(|e| {
                    e.name.eq_ignore_ascii_case(&grant.feat)
                        && matches!(e.category, EntityCategory::Feat | EntityCategory::Ability)
                })
                .map(|e| e.id.clone())
            else {
                continue;
            };
            let class_entity = &mut pack.entities[index];
            let source = class_entity.source.clone();
            class_entity.effects.push(Effect {
                phase: EffectPhase::Class,
                condition: Some(Predicate::ClassRequirement {
                    specs: vec![ClassSpec::Class {
                        class_id: class_name.clone(),
                        min_level: grant.level,
                    }],
                    min_count: 1,
                }),
                action: EffectAction::Grant {
                    entity: feat_id,
                    ignore_prerequisites: true,
                },
                source: Provenance::new(&source, "Automatic class bonus feat"),
            });
        }
    }
}

/// Second pass: apply `[[spell_list_extensions]]` after all books' spells are loaded.
fn apply_spell_list_extensions(
    pack: &mut CompiledRulePack,
    pending_spell_extensions: Vec<(String, String, &TomlSpellListExtension)>,
    summaries: &mut [BookSummary],
) {
    for (book_id, _citation, ext) in pending_spell_extensions {
        let target_key = if pack.spells.contains_key(&ext.spell) {
            Some(ext.spell.clone())
        } else {
            pack.spells
                .iter()
                .find(|(id, def)| {
                    id.eq_ignore_ascii_case(&ext.spell) || def.name.eq_ignore_ascii_case(&ext.spell)
                })
                .map(|(id, _)| id.clone())
        };
        let Some(key) = target_key else {
            // Gracefully skip missing target spells in partial profiles or standalone compiles.
            continue;
        };
        if let Some(spell) = pack.spells.get_mut(&key) {
            for (cls, &lvl) in &ext.class_levels {
                spell.class_levels.insert(cls.clone(), lvl);
            }
            for dom in &ext.domains {
                if !spell
                    .domains
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(dom))
                {
                    spell.domains.push(dom.clone());
                }
            }
            if let Some(min_lvl) = spell.class_levels.values().copied().min() {
                spell.level = min_lvl;
            }
            if let Some(summary) = summaries.iter_mut().find(|s| s.id == book_id) {
                summary.authored_entities += 1;
            }
        }
    }
}

pub(super) fn compile_books_into_pack(
    pack: &mut CompiledRulePack,
    ruleset: &str,
    legacy_policy: LegacyPolicy,
    conv: &ConversionTableFile,
    mut books: Vec<BookManifestFile>,
    mut summaries: Vec<BookSummary>,
) -> Result<(), ImportError> {
    books.sort_by(|a, b| {
        book_sort_rank(a.tier, legacy_policy)
            .cmp(&book_sort_rank(b.tier, legacy_policy))
            .then_with(|| a.id.cmp(&b.id))
    });

    let ctx = CompileContext {
        ruleset,
        legacy_policy,
        migrations: MigrationTables::from_conversion(conv),
        supersessions: SupersessionIndex::collect(&books, legacy_policy),
    };

    let mut fingerprint_parts = vec![pack.header.rules_fingerprint.clone()];
    let mut pending_spell_extensions: Vec<(String, String, &TomlSpellListExtension)> = Vec::new();

    for book in &books {
        let entity_count = compile_book_into_pack(pack, &ctx, book, &mut pending_spell_extensions)?;
        let serialized_book = toml::to_string(book)?;
        fingerprint_parts.push(serialized_book);
        update_book_summary(&mut summaries, book, entity_count)?;
    }

    resolve_cross_book_bonus_feats(pack);
    apply_spell_list_extensions(pack, pending_spell_extensions, &mut summaries);

    summaries.sort_by(|a, b| a.tier.cmp(&b.tier).then_with(|| a.title.cmp(&b.title)));
    pack.books = summaries;
    pack.default_lens_id = Some(default_lens_for_ruleset(ruleset));
    if pack.rule_lenses.is_empty() {
        let (lenses, cuts) = builtin_core_lenses_and_cuts();
        pack.rule_lenses = lenses.clone();
        pack.skill_cuts = cuts.clone();
    }
    let refs: Vec<&str> = fingerprint_parts.iter().map(String::as_str).collect();
    pack.header.rules_fingerprint = stable_fingerprint(refs);
    Ok(())
}
