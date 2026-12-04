//! Shared supersession, source-tier priority, citation, and provenance helpers.
//!
//! Centralizes the cross-book supersession index and per-entity override/variant
//! resolution previously duplicated across all eight entity compilation loops.

use super::manifest_schema::BookManifestFile;
use pcgen_core::{
    CompiledRulePack, EditionVariantRecord, LegacyPolicy, SourceCitation, SourceTier,
};
use std::collections::BTreeMap;

pub(super) fn book_sort_rank(tier: SourceTier, legacy_policy: LegacyPolicy) -> u8 {
    if legacy_policy == LegacyPolicy::LegacyPrimary && tier == SourceTier::WotcLegacy {
        return 0;
    }
    match tier {
        SourceTier::WotcCore => 1,
        SourceTier::WotcSupplement => 2,
        SourceTier::WotcSetting => 3,
        SourceTier::DragonMagazine => 4,
        SourceTier::WotcLegacy => 5,
        SourceTier::LicensedSetting => 6,
        SourceTier::ThirdParty => 7,
        SourceTier::Homebrew => 8,
    }
}

pub(super) fn edition_badge(edition: &str) -> &str {
    if edition.starts_with("3.0") {
        "3.0e"
    } else {
        edition
    }
}

pub(super) fn format_citation(book: &BookManifestFile, page: Option<u32>) -> String {
    SourceCitation {
        book: book.id.clone(),
        page,
        errata: book.errata.clone(),
        notes: None,
    }
    .display_with_title(&book.title)
}

pub(super) fn record_provenance(
    pack: &mut CompiledRulePack,
    kind: &str,
    effective_id: &str,
    book_id: &str,
    citation: String,
) {
    let key = format!("{kind}:{effective_id}");
    pack.entity_books.insert(key.clone(), book_id.to_string());
    pack.entity_citations.insert(key, citation);
}

/// Pre-collected index of explicitly declared `<book>:<kind>:<id>` supersession targets.
#[derive(Debug, Default)]
pub(super) struct SupersessionIndex {
    targets: BTreeMap<String, String>,
}

pub(super) struct SupersessionRequest<'a> {
    pub(super) book_id: &'a str,
    pub(super) edition_badge: &'a str,
    pub(super) kind: &'a str,
    pub(super) id: &'a str,
    pub(super) name: &'a str,
    pub(super) citation: &'a str,
    pub(super) already_present: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SupersessionOutcome {
    /// Entry was superseded under `LegacyPolicy::StrictCanonical` and is omitted.
    Skipped,
    /// Entry is compiled as the canonical definition.
    Canonical {
        qualified: String,
        effective_id: String,
        effective_name: String,
    },
    /// Entry was superseded under `SupersedeToVariant` or `LegacyPrimary`, and an
    /// `EditionVariantRecord` was appended to `pack.edition_variants`.
    Variant {
        qualified: String,
        canonical_id: String,
        effective_id: String,
        effective_name: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ResolvedEntity {
    pub(super) qualified: String,
    pub(super) effective_id: String,
    pub(super) effective_name: String,
    pub(super) superseded_canonical_id: Option<String>,
}

impl SupersessionOutcome {
    pub(super) fn into_resolved(self) -> Option<ResolvedEntity> {
        match self {
            Self::Skipped => None,
            Self::Canonical {
                qualified,
                effective_id,
                effective_name,
            } => Some(ResolvedEntity {
                qualified,
                effective_id,
                effective_name,
                superseded_canonical_id: None,
            }),
            Self::Variant {
                qualified,
                canonical_id,
                effective_id,
                effective_name,
            } => Some(ResolvedEntity {
                qualified,
                effective_id,
                effective_name,
                superseded_canonical_id: Some(canonical_id),
            }),
        }
    }
}

impl SupersessionIndex {
    /// Collects all explicit `supersedes` targets across books in deterministic sort order.
    /// In `LegacyPrimary` mode, explicit supersessions are disabled so legacy printings remain canonical.
    pub(super) fn collect(books: &[BookManifestFile], legacy_policy: LegacyPolicy) -> Self {
        let mut index = Self::default();
        if legacy_policy == LegacyPolicy::LegacyPrimary {
            return index;
        }
        for book in books {
            index.register_kind(
                &book.id,
                "skill",
                book.skills
                    .iter()
                    .map(|s| (s.id.as_str(), s.supersedes.as_slice())),
            );
            index.register_kind(
                &book.id,
                "race",
                book.races
                    .iter()
                    .map(|r| (r.id.as_str(), r.supersedes.as_slice())),
            );
            index.register_kind(
                &book.id,
                "feat",
                book.feats
                    .iter()
                    .map(|f| (f.id.as_str(), f.supersedes.as_slice())),
            );
            index.register_kind(
                &book.id,
                "spell",
                book.spells
                    .iter()
                    .map(|sp| (sp.id.as_str(), sp.supersedes.as_slice())),
            );
            index.register_kind(
                &book.id,
                "class",
                book.classes
                    .iter()
                    .map(|c| (c.id.as_str(), c.supersedes.as_slice())),
            );
            index.register_kind(
                &book.id,
                "template",
                book.templates
                    .iter()
                    .map(|t| (t.id.as_str(), t.supersedes.as_slice())),
            );
            index.register_kind(
                &book.id,
                "equipment",
                book.equipment
                    .iter()
                    .map(|eq| (eq.id.as_str(), eq.supersedes.as_slice())),
            );
            index.register_kind(
                &book.id,
                "equipmod",
                book.equipment_modifiers
                    .iter()
                    .map(|em| (em.id.as_str(), em.supersedes.as_slice())),
            );
        }
        index
    }

    fn register_kind<'a>(
        &mut self,
        book_id: &str,
        kind: &str,
        entries: impl Iterator<Item = (&'a str, &'a [String])>,
    ) {
        for (entry_id, supersedes) in entries {
            for old in supersedes {
                self.targets.insert(
                    old.to_ascii_lowercase(),
                    format!("{book_id}:{kind}:{entry_id}"),
                );
            }
        }
    }

    pub(super) fn lookup(&self, qualified: &str) -> Option<&String> {
        self.targets.get(&qualified.to_ascii_lowercase())
    }

    /// Resolves whether an incoming book entity is canonical, skipped under `StrictCanonical`,
    /// or demoted to an edition variant (recording an [`EditionVariantRecord`] in `pack`).
    pub(super) fn resolve(
        &self,
        pack: &mut CompiledRulePack,
        legacy_policy: LegacyPolicy,
        req: SupersessionRequest<'_>,
        summary_fn: impl FnOnce() -> String,
    ) -> SupersessionOutcome {
        let qualified = format!("{}:{}:{}", req.book_id, req.kind, req.id);
        let explicit_canonical = self.lookup(&qualified);
        let is_superseded = explicit_canonical.is_some() || req.already_present;

        if !is_superseded {
            return SupersessionOutcome::Canonical {
                qualified,
                effective_id: req.id.to_string(),
                effective_name: req.name.to_string(),
            };
        }

        if legacy_policy == LegacyPolicy::StrictCanonical {
            return SupersessionOutcome::Skipped;
        }

        let canonical_id = explicit_canonical
            .cloned()
            .unwrap_or_else(|| format!("canonical:{}:{}", req.kind, req.id));
        let effective_id = format!("{} ({})", req.id, req.edition_badge);
        let effective_name = format!("{} ({})", req.name, req.edition_badge);

        pack.edition_variants.push(EditionVariantRecord {
            variant_id: qualified.clone(),
            canonical_id: canonical_id.clone(),
            kind: req.kind.into(),
            name: effective_name.clone(),
            edition_label: req.edition_badge.into(),
            book_id: req.book_id.into(),
            citation: req.citation.into(),
            summary: summary_fn(),
        });

        SupersessionOutcome::Variant {
            qualified,
            canonical_id,
            effective_id,
            effective_name,
        }
    }
}
