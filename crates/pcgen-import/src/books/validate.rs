//! Integrity, `.lst`-trap, playability, and catalog parity validation for TOML rulebooks.

use super::entity_schema::{TomlClassKind, TomlRace, TomlSpell};
use super::expand_monsters::{count_expanded_parametric_races, expand_book_parametric_races};
use super::manifest_schema::{BookManifestFile, CatalogBookEntry};
use crate::error::ImportError;
use pcgen_core::monster_progression::DRAGON_AGE_CATEGORIES;
use pcgen_core::slot_algebra::{validate_slot_path, SlotPartition};
use pcgen_core::{RaceBranchAxis, RacePlayability, RewriteStage};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

fn has_version_suffix(value: &str) -> bool {
    value
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| !tok.is_empty())
        .any(|tok| {
            let lower = tok.to_ascii_lowercase();
            lower == "v1" || lower == "v2" || lower.ends_with("v1") || lower.ends_with("v2")
        })
}

fn contains_lst_header_or_dummy(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.contains("sourcelong:")
        || lower.contains("sourceshort:")
        || lower.contains("sourcepage:")
        || lower.contains("a dummy entry")
}

fn contains_name_placeholder(value: &str) -> bool {
    value.to_ascii_lowercase().contains("[name]")
}

fn check_clean_text(context: &str, value: &str) -> Result<(), ImportError> {
    if contains_lst_header_or_dummy(value) {
        return Err(ImportError::validation(format!(
            "{context}: raw PCGen .lst header/dummy artifact detected in '{value}'"
        )));
    }
    if contains_name_placeholder(value) {
        return Err(ImportError::validation(format!(
            "{context}: unexpanded [NAME] placeholder detected in '{value}'"
        )));
    }
    Ok(())
}

fn is_monster_hd_pseudo_class(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "aberration"
            | "animal"
            | "construct"
            | "dragon"
            | "elemental"
            | "fey"
            | "giant"
            | "humanoid"
            | "magical beast"
            | "monstrous humanoid"
            | "ooze"
            | "outsider"
            | "plant"
            | "undead"
            | "vermin"
            | "<none>"
    ) || lower.starts_with("companion (")
}

fn is_hidden_spell_carrier(name: &str) -> bool {
    let trimmed = name.trim();
    let lower = trimmed.to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "precocious spells" | "corrupted spells" | "epic spells" | "psispell" | "ardent mantle"
    ) || lower.starts_with("ex-")
        || lower.starts_with("ex ")
        || lower.starts_with("companion (")
        || lower.contains("spells (")
        || lower.ends_with(" spells")
        || trimmed.contains('<')
        || trimmed.contains('>')
}

fn is_non_vancian_subsystem_spell(spell: &TomlSpell) -> Option<&'static str> {
    if spell.is_psionic {
        return Some(
            "is_psionic = true is forbidden in [[spells]]; move psionic powers to [[powers]]",
        );
    }
    let school_lower = spell.school.trim().to_ascii_lowercase();
    if matches!(
        school_lower.as_str(),
        "maneuver"
            | "stance"
            | "vestige"
            | "mystery"
            | "shadow mystery"
            | "utterance"
            | "invocation"
            | "soulmeld"
            | "psionic"
            | "psionics"
            | "clairsentience"
            | "metacreativity"
            | "psychokinesis"
            | "psychometabolism"
            | "psychoportation"
            | "telepathy"
            | "desert wind"
            | "devoted spirit"
            | "diamond mind"
            | "iron heart"
            | "setting sun"
            | "shadow hand"
            | "stone dragon"
            | "tiger claw"
            | "white raven"
            | "evolving mind"
            | "crafted tool"
            | "perfected map"
    ) {
        return Some("non-Vancian subsystem school is forbidden in [[spells]]");
    }
    if spell.descriptors.iter().any(|d| {
        matches!(
            d.trim().to_ascii_lowercase().as_str(),
            "vestige"
                | "mystery"
                | "shadow mystery"
                | "utterance"
                | "invocation"
                | "soulmeld"
                | "maneuver"
                | "stance"
                | "psionic"
                | "incarnum"
        )
    }) {
        return Some("non-Vancian subsystem descriptor is forbidden in [[spells]]");
    }
    if spell.class_levels.keys().any(|k| {
        matches!(
            k.trim().to_ascii_lowercase().as_str(),
            "crusader"
                | "swordsage"
                | "warblade"
                | "binder"
                | "shadowcaster"
                | "truenamer"
                | "warlock"
                | "dragonfire adept"
                | "incarnate"
                | "soulborn"
                | "totemist"
                | "psion"
                | "wilder"
                | "psychic warrior"
                | "lurk"
                | "ardent"
                | "divine mind"
                | "erudite"
        )
    }) {
        return Some("non-Vancian subsystem class list is forbidden in [[spells]]");
    }
    None
}

pub(super) fn resolve_playability(
    kind: &str,
    id: &str,
    playability: Option<RacePlayability>,
    playable: Option<bool>,
) -> Result<RacePlayability, ImportError> {
    if let (Some(explicit), Some(playable)) = (playability, playable) {
        match (explicit, playable) {
            (RacePlayability::Playable, false) => {
                return Err(ImportError::validation(format!(
                    "{kind} '{id}': playability = 'playable' conflicts with playable = false"
                )));
            }
            (RacePlayability::NonPlayable, true) => {
                return Err(ImportError::validation(format!(
                    "{kind} '{id}': playability = 'non_playable' conflicts with playable = true"
                )));
            }
            _ => {}
        }
    }
    Ok(playability.unwrap_or(if playable == Some(false) {
        RacePlayability::NonPlayable
    } else {
        RacePlayability::Playable
    }))
}

pub(super) fn resolve_race_playability(race: &TomlRace) -> Result<RacePlayability, ImportError> {
    resolve_playability("race", &race.id, race.playability, race.playable)
}

fn has_non_playable_la_marker(name: &str, summary: &str) -> bool {
    let combined = format!("{name} {summary}").to_ascii_lowercase();
    combined.contains("la: —")
        || combined.contains("la —")
        || combined.contains("la:—")
        || combined.contains("la: -")
        || combined.contains("la:-")
        || combined.contains("non-playable")
        || combined.contains("nonplayable")
}

struct PlayabilityCheck<'a> {
    book_id: &'a str,
    kind: &'a str,
    id: &'a str,
    name: &'a str,
    summary: &'a str,
    playability: Option<RacePlayability>,
    playable: Option<bool>,
    level_adjustment: Option<i32>,
}

fn validate_playability_and_la(check: PlayabilityCheck<'_>) -> Result<(), ImportError> {
    let resolved = resolve_playability(check.kind, check.id, check.playability, check.playable)?;
    if resolved == RacePlayability::NonPlayable && check.level_adjustment.is_some() {
        return Err(ImportError::validation(format!(
            "book '{}' {} '{}': NonPlayable {} must not set level_adjustment (omit for LA: —)",
            check.book_id, check.kind, check.id, check.kind
        )));
    }
    if let Some(la) = check.level_adjustment {
        if la < 0 {
            return Err(ImportError::validation(format!(
                "book '{}' {} '{}': negative level_adjustment ({la}) is invalid",
                check.book_id, check.kind, check.id
            )));
        }
    }
    if resolved == RacePlayability::Playable
        && check.level_adjustment.unwrap_or(0) == 0
        && has_non_playable_la_marker(check.name, check.summary)
    {
        return Err(ImportError::validation(format!(
            "book '{}' {} '{}': LA: — / NonPlayable marker cannot be paired with Playable LA 0",
            check.book_id, check.kind, check.id
        )));
    }
    Ok(())
}

fn check_entity_clean(
    book_id: &str,
    kind: &str,
    id: &str,
    name: &str,
    summary: &str,
) -> Result<(), ImportError> {
    if has_version_suffix(id) {
        return Err(ImportError::validation(format!(
            "book '{book_id}' {kind} '{id}': version suffix (v1/v2) is forbidden in id"
        )));
    }
    check_clean_text(&format!("book '{book_id}' {kind} '{id}' id"), id)?;
    check_clean_text(&format!("book '{book_id}' {kind} '{id}' name"), name)?;
    check_clean_text(&format!("book '{book_id}' {kind} '{id}' summary"), summary)?;
    Ok(())
}

fn validate_book_header_and_paths(
    book: &BookManifestFile,
    file_paths: &[PathBuf],
) -> Result<(), ImportError> {
    if has_version_suffix(&book.format) || book.format.contains("/1") || book.format.contains("/2")
    {
        return Err(ImportError::validation(format!(
            "book '{}': versioned format '{}' is forbidden (must be versionless)",
            book.id, book.format
        )));
    }
    if has_version_suffix(&book.id) {
        return Err(ImportError::validation(format!(
            "book '{}': version suffix (v1/v2) is forbidden in book id",
            book.id
        )));
    }
    for path in file_paths {
        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if has_version_suffix(name) {
                return Err(ImportError::validation(format!(
                    "book '{}': version suffix (v1/v2) is forbidden in file '{}'",
                    book.id,
                    path.display()
                )));
            }
            if name == "book.toml" {
                if let Some(dir_name) = path
                    .parent()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                {
                    if has_version_suffix(dir_name) {
                        return Err(ImportError::validation(format!(
                            "book '{}': version suffix (v1/v2) is forbidden in directory '{}'",
                            book.id, dir_name
                        )));
                    }
                }
            }
        }
    }
    check_clean_text("book.id", &book.id)?;
    check_clean_text("book.title", &book.title)?;
    Ok(())
}

fn validate_book_races(book: &BookManifestFile) -> Result<(), ImportError> {
    let mut seen_race_ids: BTreeSet<String> = BTreeSet::new();
    for r in &book.races {
        let lower_id = r.id.trim().to_ascii_lowercase();
        if !seen_race_ids.insert(lower_id) {
            return Err(ImportError::validation(format!(
                "book '{}': duplicate race id '{}'",
                book.id, r.id
            )));
        }
        check_entity_clean(&book.id, "race", &r.id, &r.name, &r.summary)?;
        validate_playability_and_la(PlayabilityCheck {
            book_id: &book.id,
            kind: "race",
            id: &r.id,
            name: &r.name,
            summary: &r.summary,
            playability: r.playability,
            playable: r.playable,
            level_adjustment: r.level_adjustment,
        })?;
        validate_racial_hd(&book.id, &r.id, r.racial_hd.unwrap_or(0), r.racial_hit_die)?;
        validate_race_ancestry_and_traits(&book.id, r)?;
    }

    for dragon in &book.true_dragons {
        if dragon.tiers.len() != DRAGON_AGE_CATEGORIES.len() {
            return Err(ImportError::validation(format!(
                "book '{}' true_dragon '{}': expected {} canonical age categories, found {}",
                book.id,
                dragon.species_name,
                DRAGON_AGE_CATEGORIES.len(),
                dragon.tiers.len()
            )));
        }
    }

    for row in expand_book_parametric_races(book)? {
        let race = &row.expanded.race;
        let lower_id = race.id.trim().to_ascii_lowercase();
        if !seen_race_ids.insert(lower_id) {
            return Err(ImportError::validation(format!(
                "book '{}': duplicate race id '{}' across [[races]] and parametric monster specs",
                book.id, race.id
            )));
        }
        check_entity_clean(
            &book.id,
            "race",
            &race.id,
            &race.name,
            &row.expanded.summary,
        )?;
        validate_playability_and_la(PlayabilityCheck {
            book_id: &book.id,
            kind: "race",
            id: &race.id,
            name: &race.name,
            summary: &row.expanded.summary,
            playability: Some(row.resolved_playability),
            playable: row.raw_playable,
            level_adjustment: row.raw_level_adjustment,
        })?;
        validate_racial_hd(&book.id, &race.id, race.racial_hd, race.racial_hit_die)?;
        if race.branch_axis != RaceBranchAxis::MonsterAgeTier {
            return Err(ImportError::validation(format!(
                "book '{}' expanded race '{}': expected branch_axis MonsterAgeTier, found {:?}",
                book.id, race.id, race.branch_axis
            )));
        }
        if race.progression_ref.is_none() {
            return Err(ImportError::validation(format!(
                "book '{}' expanded race '{}': missing MonsterProgressionRef provenance",
                book.id, race.id
            )));
        }
        if race
            .species_family
            .as_deref()
            .is_none_or(|fam| fam.trim().is_empty())
        {
            return Err(ImportError::validation(format!(
                "book '{}' expanded race '{}': missing non-empty species_family",
                book.id, race.id
            )));
        }
    }
    Ok(())
}

fn validate_racial_hd(
    book_id: &str,
    race_id: &str,
    rhd: u32,
    racial_hit_die: Option<u32>,
) -> Result<(), ImportError> {
    if rhd > 0 {
        match racial_hit_die {
            Some(4 | 6 | 8 | 10 | 12) => Ok(()),
            other => Err(ImportError::validation(format!(
                "book '{book_id}' race '{race_id}': racial_hd = {rhd} requires valid racial_hit_die (4/6/8/10/12), found {other:?}"
            ))),
        }
    } else if racial_hit_die.is_some() {
        Err(ImportError::validation(format!(
            "book '{book_id}' race '{race_id}': racial_hit_die set without positive racial_hd"
        )))
    } else {
        Ok(())
    }
}

fn validate_race_ancestry_and_traits(book_id: &str, r: &TomlRace) -> Result<(), ImportError> {
    if r.branch_axis == RaceBranchAxis::Base && r.species_family.is_some() {
        return Err(ImportError::validation(format!(
            "book '{book_id}' race '{}': Base race must omit species_family (canonical root convention)",
            r.id
        )));
    }
    if r.branch_axis != RaceBranchAxis::Base
        && r.species_family
            .as_deref()
            .is_none_or(|fam| fam.trim().is_empty())
    {
        return Err(ImportError::validation(format!(
            "book '{book_id}' race '{}': derived branch {:?} requires non-empty species_family",
            r.id, r.branch_axis
        )));
    }
    let mut trait_paths = BTreeSet::new();
    for slot_def in &r.racial_traits {
        match validate_slot_path(&slot_def.slot) {
            Ok(SlotPartition::Traits) => {
                if !trait_paths.insert(slot_def.slot.clone()) {
                    return Err(ImportError::validation(format!(
                        "book '{book_id}' race '{}': duplicate racial trait slot '{}'",
                        r.id, slot_def.slot
                    )));
                }
            }
            Ok(other) => {
                return Err(ImportError::validation(format!(
                    "book '{book_id}' race '{}': racial trait '{}' must use 'traits.*' partition, found '{}'",
                    r.id,
                    slot_def.slot,
                    other.root_segment()
                )));
            }
            Err(err) => {
                return Err(ImportError::validation(format!(
                    "book '{book_id}' race '{}': invalid racial trait slot '{}': {err}",
                    r.id, slot_def.slot
                )));
            }
        }
    }
    for art in &r.alternate_racial_traits {
        if let Err(err) = art.to_slot_patch() {
            return Err(ImportError::validation(format!(
                "book '{book_id}' race '{}' ART '{}': {err}",
                r.id, art.id
            )));
        }
        for replaced in &art.replaces {
            if !trait_paths.contains(replaced) {
                return Err(ImportError::validation(format!(
                    "book '{book_id}' race '{}' ART '{}': replaces unknown trait slot '{}'",
                    r.id, art.id, replaced
                )));
            }
        }
    }
    Ok(())
}

fn validate_book_classes(book: &BookManifestFile) -> Result<(), ImportError> {
    for c in &book.classes {
        check_entity_clean(&book.id, "class", &c.id, &c.name, &c.description)?;
        if matches!(
            c.kind,
            TomlClassKind::Base | TomlClassKind::Npc | TomlClassKind::Prestige
        ) && (is_monster_hd_pseudo_class(&c.id) || is_monster_hd_pseudo_class(&c.name))
        {
            return Err(ImportError::validation(format!(
                "book '{}' class '{}': monster HD pseudo-class is forbidden in base/npc/prestige classes",
                book.id, c.id
            )));
        }
        if is_hidden_spell_carrier(&c.id) || is_hidden_spell_carrier(&c.name) {
            return Err(ImportError::validation(format!(
                "book '{}' class '{}': hidden spell-list carrier is forbidden in [[classes]]",
                book.id, c.id
            )));
        }
    }
    Ok(())
}

/// Validates a parsed [`BookManifestFile`] and its constituent TOML file paths against
/// known `.lst` conversion traps, race playability invariants, and versionless naming rules.
pub fn validate_book_integrity(
    book: &BookManifestFile,
    file_paths: &[PathBuf],
) -> Result<(), ImportError> {
    validate_book_integrity_typed(book, file_paths)
}

pub(super) fn validate_book_integrity_typed(
    book: &BookManifestFile,
    file_paths: &[PathBuf],
) -> Result<(), ImportError> {
    validate_book_header_and_paths(book, file_paths)?;

    for s in &book.skills {
        check_entity_clean(&book.id, "skill", &s.id, &s.name, "")?;
    }
    validate_book_races(book)?;
    for f in &book.feats {
        check_entity_clean(&book.id, "feat", &f.id, &f.name, &f.summary)?;
    }
    for sp in &book.spells {
        check_entity_clean(&book.id, "spell", &sp.id, &sp.name, &sp.summary)?;
        if let Some(reason) = is_non_vancian_subsystem_spell(sp) {
            return Err(ImportError::validation(format!(
                "book '{}' spell '{}': {reason}",
                book.id, sp.id
            )));
        }
    }
    for p in &book.powers {
        check_entity_clean(&book.id, "power", &p.id, &p.name, &p.summary)?;
    }
    for sm in &book.soulmelds {
        check_entity_clean(&book.id, "soulmeld", &sm.id, &sm.name, &sm.summary)?;
    }
    for inv in &book.invocations {
        check_entity_clean(&book.id, "invocation", &inv.id, &inv.name, &inv.summary)?;
    }
    for v in &book.vestiges {
        check_entity_clean(&book.id, "vestige", &v.id, &v.name, &v.summary)?;
    }
    for m in &book.mysteries {
        check_entity_clean(&book.id, "mystery", &m.id, &m.name, &m.summary)?;
    }
    for u in &book.utterances {
        check_entity_clean(&book.id, "utterance", &u.id, &u.name, &u.summary)?;
    }
    for m in &book.maneuvers {
        check_entity_clean(&book.id, "maneuver", &m.id, &m.name, &m.summary)?;
    }
    validate_book_classes(book)?;
    for v in &book.variants {
        check_entity_clean(&book.id, "variant", &v.id, &v.name, &v.summary)?;
    }
    for t in &book.templates {
        check_entity_clean(&book.id, "template", &t.id, &t.name, &t.summary)?;
        validate_playability_and_la(PlayabilityCheck {
            book_id: &book.id,
            kind: "template",
            id: &t.id,
            name: &t.name,
            summary: &t.summary,
            playability: t.playability,
            playable: t.playable,
            level_adjustment: t.level_adjustment,
        })?;
    }
    for d in &book.domains {
        check_entity_clean(&book.id, "domain", &d.id, &d.name, "")?;
    }
    for d in &book.deities {
        check_entity_clean(&book.id, "deity", &d.id, &d.name, "")?;
    }
    for eq in &book.equipment {
        check_entity_clean(&book.id, "equipment", &eq.id, &eq.name, &eq.summary)?;
    }
    for em in &book.equipment_modifiers {
        check_entity_clean(
            &book.id,
            "equipment_modifier",
            &em.id,
            &em.name,
            &em.summary,
        )?;
    }
    for cm in &book.companion_mods {
        check_entity_clean(&book.id, "companion_mod", &cm.id, &cm.companion_type, "")?;
    }
    for ext in &book.spell_list_extensions {
        check_clean_text(
            &format!("book '{}' spell_list_extension", book.id),
            &ext.spell,
        )?;
    }
    Ok(())
}

fn count_book_authored_entities(book: &BookManifestFile) -> usize {
    book.skills.len()
        + book.races.len()
        + count_expanded_parametric_races(book)
        + book.feats.len()
        + book.spells.len()
        + book.powers.len()
        + book.soulmelds.len()
        + book.invocations.len()
        + book.vestiges.len()
        + book.mysteries.len()
        + book.utterances.len()
        + book.maneuvers.len()
        + book.classes.len()
        + book.variants.len()
        + book.templates.len()
        + book.domains.len()
        + book.deities.len()
        + book.equipment.len()
        + book.equipment_modifiers.len()
        + book.companion_mods.len()
        + book.spell_list_extensions.len()
}

fn check_book_supersedes_targets<'a>(
    book_id: &str,
    kind_label: &str,
    entries: impl Iterator<Item = (&'a str, &'a [String])>,
    catalog_by_id: &BTreeMap<&str, &CatalogBookEntry>,
) -> Result<(), ImportError> {
    for (entry_id, list) in entries {
        for target in list {
            let parts: Vec<&str> = target.split(':').collect();
            if parts.len() != 3 || parts.iter().any(|p| p.trim().is_empty()) {
                return Err(ImportError::validation(format!(
                    "book '{book_id}' {kind_label} '{entry_id}': malformed supersedes target '{target}' (expected '<book>:<kind>:<id>')"
                )));
            }
            if !catalog_by_id.contains_key(parts[0]) {
                return Err(ImportError::missing(format!(
                    "book '{book_id}' {kind_label} '{entry_id}': supersedes target '{target}' references unknown catalog book '{}'",
                    parts[0]
                )));
            }
        }
    }
    Ok(())
}

/// Validates parity between `bahamut_sources.toml` catalog entries and discovered `data/books/*/book.toml` manifests.
pub fn validate_catalog_parity(
    catalog: &[CatalogBookEntry],
    books: &[(PathBuf, BookManifestFile)],
) -> Result<(), ImportError> {
    validate_catalog_parity_typed(catalog, books)
}

pub(super) fn validate_catalog_parity_typed(
    catalog: &[CatalogBookEntry],
    books: &[(PathBuf, BookManifestFile)],
) -> Result<(), ImportError> {
    let catalog_by_id: BTreeMap<&str, &CatalogBookEntry> =
        catalog.iter().map(|c| (c.id.as_str(), c)).collect();
    let mut seen_books: BTreeMap<&str, &BookManifestFile> = BTreeMap::new();

    for (path, book) in books {
        if path.file_name().and_then(|n| n.to_str()) == Some("book.toml") {
            if let Some(dir_name) = path
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|s| s.to_str())
            {
                if dir_name != book.id {
                    return Err(ImportError::validation(format!(
                        "{}: book.id '{}' does not match parent directory '{}'",
                        path.display(),
                        book.id,
                        dir_name
                    )));
                }
            }
        }
        let cat = catalog_by_id.get(book.id.as_str()).ok_or_else(|| {
            ImportError::missing(format!(
                "{}: book '{}' is missing from source catalog",
                path.display(),
                book.id
            ))
        })?;
        if book.tier != cat.tier {
            return Err(ImportError::validation(format!(
                "book '{}': tier {:?} mismatches catalog tier {:?}",
                book.id, book.tier, cat.tier
            )));
        }
        if book.edition != cat.edition {
            return Err(ImportError::validation(format!(
                "book '{}': edition '{}' mismatches catalog edition '{}'",
                book.id, book.edition, cat.edition
            )));
        }
        if book.publisher != cat.publisher {
            return Err(ImportError::validation(format!(
                "book '{}': publisher '{}' mismatches catalog publisher '{}'",
                book.id, book.publisher, cat.publisher
            )));
        }
        if let Some(book_stage) = book.stage {
            if book_stage != cat.stage {
                return Err(ImportError::validation(format!(
                    "book '{}': stage {:?} mismatches catalog stage {:?}",
                    book.id, book_stage, cat.stage
                )));
            }
        }
        let authored = count_book_authored_entities(book);
        if authored > 0 && cat.stage == RewriteStage::Indexed {
            return Err(ImportError::validation(format!(
                "book '{}': has {authored} authored entities but catalog stage is still 'indexed'",
                book.id
            )));
        }

        check_book_supersedes_targets(
            &book.id,
            "skill",
            book.skills
                .iter()
                .map(|s| (s.id.as_str(), s.supersedes.as_slice())),
            &catalog_by_id,
        )?;
        check_book_supersedes_targets(
            &book.id,
            "race",
            book.races
                .iter()
                .map(|r| (r.id.as_str(), r.supersedes.as_slice())),
            &catalog_by_id,
        )?;
        check_book_supersedes_targets(
            &book.id,
            "feat",
            book.feats
                .iter()
                .map(|f| (f.id.as_str(), f.supersedes.as_slice())),
            &catalog_by_id,
        )?;
        check_book_supersedes_targets(
            &book.id,
            "spell",
            book.spells
                .iter()
                .map(|sp| (sp.id.as_str(), sp.supersedes.as_slice())),
            &catalog_by_id,
        )?;
        check_book_supersedes_targets(
            &book.id,
            "class",
            book.classes
                .iter()
                .map(|c| (c.id.as_str(), c.supersedes.as_slice())),
            &catalog_by_id,
        )?;
        check_book_supersedes_targets(
            &book.id,
            "template",
            book.templates
                .iter()
                .map(|t| (t.id.as_str(), t.supersedes.as_slice())),
            &catalog_by_id,
        )?;
        check_book_supersedes_targets(
            &book.id,
            "equipment",
            book.equipment
                .iter()
                .map(|eq| (eq.id.as_str(), eq.supersedes.as_slice())),
            &catalog_by_id,
        )?;
        check_book_supersedes_targets(
            &book.id,
            "equipment_modifier",
            book.equipment_modifiers
                .iter()
                .map(|em| (em.id.as_str(), em.supersedes.as_slice())),
            &catalog_by_id,
        )?;

        seen_books.insert(book.id.as_str(), book);
    }

    for cat in catalog {
        if matches!(
            cat.stage,
            RewriteStage::Rewritten | RewriteStage::InProgress
        ) {
            let book = seen_books.get(cat.id.as_str()).ok_or_else(|| {
                ImportError::missing(format!(
                    "catalog entry '{}' has stage {:?} but no data/books/{}/book.toml exists",
                    cat.id, cat.stage, cat.id
                ))
            })?;
            if count_book_authored_entities(book) == 0 {
                return Err(ImportError::validation(format!(
                    "catalog entry '{}' has stage {:?} but zero authored entities",
                    cat.id, cat.stage
                )));
            }
        }
    }

    Ok(())
}
