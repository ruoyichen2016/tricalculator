//! Sourcebook governance, publisher tiering, and edition-variant metadata.
//!
//! Used across native TOML rulebooks, campaign profiles, and hybrid packs so
//! official WotC 3.5e/3.0e and Dragon Magazine content is prioritized cleanly
//! while third-party OGL and homebrew sources remain distinguishable and opt-in,
//! and superseded printings/editions can be preserved as explicit variants.

use serde::{Deserialize, Serialize};

/// Canonical authority tier of a rulebook or campaign manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceTier {
    /// Core 3.5e rulebooks and authoritative compendiums (PHB, DMG, MM, SC, MIC).
    WotcCore,
    /// Official WotC 3.5e rule supplements (Complete, Races, ToB, MoI, ToM, XPH, UA, etc.).
    WotcSupplement,
    /// Official WotC 3.5e campaign settings (Forgotten Realms, Eberron, Dragonlance, OA, Ghostwalk).
    WotcSetting,
    /// Official WotC 3.0e books and adventures, converted via 3.5e update rules or preserved as variants.
    WotcLegacy,
    /// Official Paizo *Dragon Magazine* issues and *Dragon Compendium*.
    DragonMagazine,
    /// Officially licensed campaign settings (e.g. Sword & Sorcery *Ravenloft*).
    LicensedSetting,
    /// Published third-party d20/OGL supplements (Green Ronin, Malhavoc Press, etc.).
    ThirdParty,
    /// Designer/community homebrew and custom compilations.
    Homebrew,
}

impl SourceTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::WotcCore => "WotC 3.5e Core & Compendiums",
            Self::WotcSupplement => "WotC 3.5e Supplements",
            Self::WotcSetting => "WotC Official Settings",
            Self::WotcLegacy => "WotC 3.0e Official (Adapted)",
            Self::DragonMagazine => "Dragon Magazine (Official)",
            Self::LicensedSetting => "Licensed Settings",
            Self::ThirdParty => "Third-Party OGL",
            Self::Homebrew => "Homebrew & Custom",
        }
    }

    pub fn short_badge(self) -> &'static str {
        match self {
            Self::WotcCore => "WotC Core 3.5e",
            Self::WotcSupplement => "WotC 3.5e",
            Self::WotcSetting => "WotC Setting",
            Self::WotcLegacy => "WotC 3.0e",
            Self::DragonMagazine => "Dragon Mag",
            Self::LicensedSetting => "Licensed",
            Self::ThirdParty => "3rd-Party",
            Self::Homebrew => "Homebrew",
        }
    }

    /// True for the official focus corpus (WotC 3.5e/3.0e + official Dragon Magazine).
    pub fn is_official_focus(self) -> bool {
        matches!(
            self,
            Self::WotcCore
                | Self::WotcSupplement
                | Self::WotcSetting
                | Self::WotcLegacy
                | Self::DragonMagazine
        )
    }
}

/// How older printings or 3.0e versions are handled when a 3.5e canonical rule supersedes them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegacyPolicy {
    /// Canonical 3.5e + Errata holds the primary identity; superseded 3.0e / earlier printings
    /// are preserved alongside it as inspectable and selectable edition variants.
    #[default]
    SupersedeToVariant,
    /// Only the latest canonical rule is exposed; superseded printings are omitted.
    StrictCanonical,
    /// Retain original 3.0e / initial printing rules without 3.5e supersession.
    LegacyPrimary,
}

/// RAW rewrite lifecycle stage of a catalogued sourcebook.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RewriteStage {
    /// Fully authored in native RAW TOML with page citations.
    Rewritten,
    /// Partially authored in native RAW TOML; remaining entries in progress.
    InProgress,
    /// Catalogued from Bahamut manifest with tier & publisher provenance, awaiting RAW rewrite.
    #[default]
    Indexed,
}

impl RewriteStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Rewritten => "RAW TOML Ready",
            Self::InProgress => "In Progress",
            Self::Indexed => "Catalogued",
        }
    }
}

/// Explicit page-level RAW citation attached to a rule definition.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceCitation {
    pub book: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errata: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl SourceCitation {
    pub fn display_with_title(&self, book_title: &str) -> String {
        let mut out = book_title.to_string();
        if let Some(page) = self.page {
            out.push_str(&format!(", p.{page}"));
        }
        if let Some(errata) = &self.errata {
            out.push_str(&format!(" (Errata {errata})"));
        }
        out
    }
}

/// Runtime summary of a sourcebook participating in (or catalogued for) a rule pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookSummary {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zh_title: Option<String>,
    pub publisher: String,
    pub edition: String,
    pub tier: SourceTier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setting: Option<String>,
    #[serde(default)]
    pub umbrella: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bahamut_pcc: Option<String>,
    #[serde(default)]
    pub lst_files: usize,
    #[serde(default)]
    pub stage: RewriteStage,
    #[serde(default)]
    pub authored_entities: usize,
    #[serde(default)]
    pub active_in_profile: bool,
}

/// Record of an older 3.0e or pre-compendium printing preserved as an edition variant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditionVariantRecord {
    pub variant_id: String,
    pub canonical_id: String,
    pub kind: String,
    pub name: String,
    pub edition_label: String,
    pub book_id: String,
    pub citation: String,
    pub summary: String,
}
