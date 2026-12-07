use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use pcgen_builder::CreateSpell;
use pcgen_output::OutputFormat;
use pcgen_tex::SheetTheme;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Rule-source selection for commands that always require a real rule pack
/// (no built-in demo engine fallback).
#[derive(Debug, Args)]
pub(crate) struct PackSourceArgs {
    /// Path to a `.pcc` campaign or RAW `.toml` rule profile.
    #[arg(long, conflicts_with = "rule_profile")]
    pub(crate) pcc: Option<PathBuf>,
    /// Built-in RAW rule profile (`wotc_official`, `wotc_canonical_35e`, `bahamut_inclusive`,
    /// `pf1_core`, `pf1_unchained`, `pf35_hybrid`) or path to a `.toml` / `.pcc` rule source.
    #[arg(long = "rule-profile", alias = "profile", conflicts_with = "pcc")]
    pub(crate) rule_profile: Option<String>,
    /// Opt-in declarative extension pack directory or pack ID under `extensions/<id>`; repeatable.
    #[arg(long = "extension")]
    pub(crate) extensions: Vec<String>,
    /// Explicit active rule lens ID (core tabletop or mounted extension lens).
    #[arg(long = "lens")]
    pub(crate) lens: Option<String>,
}

/// Rule-source selection for evaluation and export commands.
///
/// Defaults to the self-contained RAW TOML profile (`data/profiles/wotc_official.toml`).
/// Never silently falls back to the built-in 2-class demo engine; pass `--demo`
/// explicitly to evaluate with the demo engine.
#[derive(Debug, Args)]
pub(crate) struct EvalRuleSourceArgs {
    /// Path to a `.pcc` campaign or RAW `.toml` rule profile.
    #[arg(long, conflicts_with_all = ["rule_profile", "demo"])]
    pub(crate) pcc: Option<PathBuf>,
    /// Built-in RAW rule profile (`wotc_official`, `wotc_canonical_35e`, `bahamut_inclusive`,
    /// `pf1_core`, `pf1_unchained`, `pf35_hybrid`) or path to a `.toml` / `.pcc` rule source.
    #[arg(long = "rule-profile", alias = "profile", conflicts_with_all = ["pcc", "demo"])]
    pub(crate) rule_profile: Option<String>,
    /// Explicitly evaluate with the built-in 2-class demo engine (Fighter/Wizard only).
    #[arg(long, conflicts_with_all = ["pcc", "rule_profile"])]
    pub(crate) demo: bool,
    /// Opt-in declarative extension pack directory or pack ID under `extensions/<id>`; repeatable.
    #[arg(long = "extension")]
    pub(crate) extensions: Vec<String>,
    /// Explicit active rule lens ID (core tabletop or mounted extension lens).
    #[arg(long = "lens")]
    pub(crate) lens: Option<String>,
}

/// Visual theme for `--format tex` and `--format pdf` character sheet export.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum)]
pub(crate) enum CliSheetTheme {
    /// Warm ivory Neo-Arcane aesthetic (`#FAF6EE`, default).
    #[default]
    #[value(name = "neo-arcane")]
    NeoArcane,
    /// Print-friendly pure white Ink-Saver aesthetic (`#FFFFFF`).
    #[value(name = "ink-saver")]
    InkSaver,
}

impl From<CliSheetTheme> for SheetTheme {
    fn from(value: CliSheetTheme) -> Self {
        match value {
            CliSheetTheme::NeoArcane => SheetTheme::NeoArcane,
            CliSheetTheme::InkSaver => SheetTheme::InkSaver,
        }
    }
}

/// Output format for subcommands that render either plain text or JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum TextOrJsonFormat {
    #[value(alias = "txt", alias = "plain")]
    Text,
    Json,
}

/// Output format for `compare-lenses`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CompareLensesFormat {
    #[value(alias = "txt", alias = "plain")]
    Text,
    #[value(alias = "md")]
    Markdown,
    Json,
}

/// Output format for character-sheet evaluation and export subcommands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CliOutputFormat {
    /// Plain text character sheet (aliases: txt, plain).
    #[value(alias = "txt", alias = "plain")]
    Text,
    /// Markdown character sheet (alias: md).
    #[value(alias = "md")]
    Markdown,
    /// CSV summary table.
    Csv,
    /// Structured snapshot JSON.
    Json,
    /// Print-ready HTML character sheet (alias: htm).
    #[value(alias = "htm")]
    Html,
    /// Standard D&D 3.5e statblock (alias: sb).
    #[value(alias = "sb")]
    Statblock,
    /// Foundry VTT D35E actor JSON (aliases: foundry, foundry_vtt, d35e).
    #[value(
        name = "foundry-vtt",
        alias = "foundry",
        alias = "foundry_vtt",
        alias = "d35e"
    )]
    FoundryVtt,
    /// 4-page LuaLaTeX character sheet source (alias: latex).
    #[value(alias = "latex")]
    Tex,
    /// 4-page sandboxed LuaLaTeX PDF character sheet.
    Pdf,
}

impl CliOutputFormat {
    pub(crate) const fn to_output_format(self) -> Option<OutputFormat> {
        match self {
            CliOutputFormat::Text => Some(OutputFormat::Text),
            CliOutputFormat::Markdown => Some(OutputFormat::Markdown),
            CliOutputFormat::Csv => Some(OutputFormat::Csv),
            CliOutputFormat::Json => Some(OutputFormat::Json),
            CliOutputFormat::Html => Some(OutputFormat::Html),
            CliOutputFormat::Statblock => Some(OutputFormat::Statblock),
            CliOutputFormat::FoundryVtt => Some(OutputFormat::FoundryVtt),
            CliOutputFormat::Tex | CliOutputFormat::Pdf => None,
        }
    }
}

#[derive(Debug, Args)]
pub(crate) struct ImportReportArgs {
    pub(crate) pcc: PathBuf,
    #[arg(long)]
    pub(crate) json: bool,
    /// Print the unsupported/legacy tag histograms instead of the summary.
    #[arg(long)]
    pub(crate) histogram: bool,
    /// How many tags to show in the histogram (0 = all).
    #[arg(long, default_value_t = 0)]
    pub(crate) top: usize,
}

#[derive(Debug, Args)]
pub(crate) struct ListRacesArgs {
    #[command(flatten)]
    pub(crate) rules: PackSourceArgs,
    /// Case-insensitive substring filter on race id, name, or species family.
    #[arg(long)]
    pub(crate) search: Option<String>,
    /// Include MonsterAgeTier, PrebakedTemplate, and non-playable races.
    #[arg(long = "include-monsters")]
    pub(crate) include_monsters: bool,
    #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Text)]
    pub(crate) format: TextOrJsonFormat,
}

#[derive(Debug, Args)]
pub(crate) struct ListTemplatesArgs {
    #[arg(long)]
    pub(crate) pcc: PathBuf,
    /// Case-insensitive substring filter on template id or name.
    #[arg(long)]
    pub(crate) search: Option<String>,
    /// Only templates carrying this type tag (case-insensitive); repeatable.
    #[arg(long = "type-tag")]
    pub(crate) type_tags: Vec<String>,
    /// Include CR / hit die / level adjustments / tags in the text output.
    #[arg(long)]
    pub(crate) with_details: bool,
    #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Text)]
    pub(crate) format: TextOrJsonFormat,
}

#[derive(Debug, Args)]
pub(crate) struct ListVariantsArgs {
    #[arg(long)]
    pub(crate) pcc: PathBuf,
    /// Case-insensitive substring filter on variant id or name.
    #[arg(long)]
    pub(crate) search: Option<String>,
    /// Only variants applying to this class (case-insensitive).
    #[arg(long = "class")]
    pub(crate) class_id: Option<String>,
    #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Text)]
    pub(crate) format: TextOrJsonFormat,
}

#[derive(Debug, Args)]
pub(crate) struct RecalculateArgs {
    #[command(flatten)]
    pub(crate) rules: PackSourceArgs,
    pub(crate) pcg: PathBuf,
    #[arg(long)]
    pub(crate) summary: bool,
    #[arg(long, value_enum, ignore_case = true, default_value_t = CliOutputFormat::Json)]
    pub(crate) format: CliOutputFormat,
    /// Visual theme for `--format tex` / `--format pdf` (default: `neo-arcane`).
    #[arg(long, value_enum, ignore_case = true, default_value_t = CliSheetTheme::NeoArcane)]
    pub(crate) theme: CliSheetTheme,
    /// Optional output file path (recommended for `--format pdf`).
    #[arg(long)]
    pub(crate) out: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct CreateArgs {
    #[command(flatten)]
    pub(crate) rules: PackSourceArgs,
    #[arg(long)]
    pub(crate) name: String,
    #[arg(long)]
    pub(crate) race: String,
    #[arg(long = "class")]
    pub(crate) class_id: String,
    #[arg(long, default_value_t = 1)]
    pub(crate) level: u32,
    #[arg(long, default_value = "")]
    pub(crate) alignment: String,
    /// Apply a creature template by id or name; repeat per template.
    #[arg(long = "template")]
    pub(crate) templates: Vec<String>,
    /// Apply an acquired template at a character level (`<TEMPLATE_ID>@<LEVEL>`); repeatable.
    #[arg(long = "acquired-template")]
    pub(crate) acquired_templates: Vec<String>,
    /// Apply an Alternate Racial Trait (ART) by id or name; repeatable.
    #[arg(long = "racial-trait")]
    pub(crate) racial_traits: Vec<String>,
    /// Archetype / alternate ability variant id applied to the class; repeatable for multi-archetype stacking.
    #[arg(long = "archetype")]
    pub(crate) archetypes: Vec<String>,
    /// Per-level fractional Favored Class Bonus, e.g. `rogue:hp`, `rogue:skill`,
    /// `rogue:talent=1/6`, or `rogue:talent=1/6:slot:features.rogue.talents`; repeatable.
    #[arg(long = "fcb")]
    pub(crate) fcbs: Vec<String>,
    /// Stat assignment, e.g. `STR=14`; repeat per ability.
    #[arg(long = "stat")]
    pub(crate) stats: Vec<String>,
    /// Validate stats against the 3.5e DMG point-buy budget.
    #[arg(long)]
    pub(crate) point_buy: Option<u32>,
    /// Skill ranks, e.g. `Climb=4`; repeat per skill.
    #[arg(long = "skill")]
    pub(crate) skills: Vec<String>,
    /// Ability selection, e.g. `FEAT=Power Attack`.
    #[arg(long = "ability")]
    pub(crate) abilities: Vec<String>,
    /// Spell selection, e.g. `Magic Missile` or `Magic Missile=1`.
    #[arg(long = "spell", value_parser = parse_spell_arg)]
    pub(crate) spells: Vec<CreateSpell>,
    #[arg(long = "equipment")]
    pub(crate) equipment: Vec<String>,
    /// Starting gold budget; equipment cost must fit.
    #[arg(long)]
    pub(crate) equipment_budget: Option<f64>,
    /// Use the class's deterministic average starting gold as budget.
    #[arg(long)]
    pub(crate) starting_gold: bool,
    #[arg(long)]
    pub(crate) deity: Option<String>,
    #[arg(long = "domain")]
    pub(crate) domains: Vec<String>,
    #[arg(long, value_enum, ignore_case = true, default_value_t = CliOutputFormat::Json)]
    pub(crate) format: CliOutputFormat,
    /// Visual theme for `--format tex` / `--format pdf` (default: `neo-arcane`).
    #[arg(long, value_enum, ignore_case = true, default_value_t = CliSheetTheme::NeoArcane)]
    pub(crate) theme: CliSheetTheme,
    /// Preview ART ⊗ conflict check and resolved CreatureBody without writing a save.
    #[arg(long)]
    pub(crate) preview: bool,
    /// Write a native save envelope instead of printing the snapshot.
    #[arg(long)]
    pub(crate) out: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct LevelUpArgs {
    /// Native save envelope JSON written by `pcgen create`.
    pub(crate) draft: PathBuf,
    #[command(flatten)]
    pub(crate) rules: PackSourceArgs,
    #[arg(long = "class")]
    pub(crate) class_id: String,
    /// Explicit HP gained; when omitted, use the class HD average.
    #[arg(long)]
    pub(crate) hp: Option<i32>,
    #[arg(long = "skill")]
    pub(crate) skills: Vec<String>,
    #[arg(long = "ability")]
    pub(crate) abilities: Vec<String>,
    #[arg(long = "spell", value_parser = parse_spell_arg)]
    pub(crate) spells: Vec<CreateSpell>,
    /// Apply an additional creature template by id or name; repeat per template.
    #[arg(long = "template")]
    pub(crate) templates: Vec<String>,
    /// Replace the template list with `--template` instead of appending.
    #[arg(long)]
    pub(crate) replace_templates: bool,
    /// Apply an acquired template at a character level (`<TEMPLATE_ID>@<LEVEL>`); repeatable.
    #[arg(long = "acquired-template")]
    pub(crate) acquired_templates: Vec<String>,
    /// Apply an Alternate Racial Trait (ART) by id or name; repeatable.
    #[arg(long = "racial-trait")]
    pub(crate) racial_traits: Vec<String>,
    /// Archetype / alternate ability variant id applied to this level; repeatable for multi-archetype stacking.
    #[arg(long = "archetype")]
    pub(crate) archetypes: Vec<String>,
    /// Fractional Favored Class Bonus for this level, e.g. `rogue:hp`, `rogue:skill`,
    /// `rogue:talent=1/6`, or `rogue:talent=1/6:slot:features.rogue.talents`; repeatable.
    #[arg(long = "fcb")]
    pub(crate) fcbs: Vec<String>,
    /// Substitution-level variant id applied to this level.
    #[arg(long)]
    pub(crate) substitution_level: Option<String>,
    /// Subclass / specialty selection applied to this level.
    #[arg(long)]
    pub(crate) subclass: Option<String>,
    /// Extra Gestalt/multiclass lane, e.g. `--lane Wizard`; repeatable.
    #[arg(long = "lane")]
    pub(crate) lanes: Vec<String>,
    /// HP gained for the matching `--lane` (same order); repeatable.
    #[arg(long = "lane-hp")]
    pub(crate) lane_hp: Vec<i32>,
    /// Archetype id for the matching `--lane` (same order); repeatable.
    #[arg(long = "lane-archetype")]
    pub(crate) lane_archetype: Vec<String>,
    /// Substitution-level variant id for the matching `--lane`; repeatable.
    #[arg(long = "lane-substitution")]
    pub(crate) lane_substitution: Vec<String>,
    /// Subclass selection for the matching `--lane`; repeatable.
    #[arg(long = "lane-subclass")]
    pub(crate) lane_subclass: Vec<String>,
    /// Print the resulting snapshot without writing the save.
    #[arg(long)]
    pub(crate) preview: bool,
    /// Write the updated envelope here; otherwise print JSON to stdout.
    #[arg(long)]
    pub(crate) out: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub(crate) struct ImportBundleArgs {
    /// Bundle JSON file written by `export-all`.
    pub(crate) bundle: PathBuf,
    /// Directory to write `<id>.json` saves into.
    pub(crate) dir: PathBuf,
    /// Only import characters matching this `.pcc` or `.toml` rule source's fingerprint.
    #[arg(long, conflicts_with = "rule_profile")]
    pub(crate) pcc: Option<PathBuf>,
    /// Only import characters matching this built-in rule profile or `.toml` path's fingerprint.
    #[arg(long = "rule-profile", alias = "profile", conflicts_with = "pcc")]
    pub(crate) rule_profile: Option<String>,
    /// Print the fingerprint groups in the bundle instead of importing.
    #[arg(long)]
    pub(crate) list_groups: bool,
}

#[derive(Debug, Args)]
pub(crate) struct DeleteArgs {
    /// Directory holding `<id>.json` character saves.
    pub(crate) dir: PathBuf,
    /// Character id to delete; repeatable.
    #[arg(long = "id")]
    pub(crate) ids: Vec<String>,
    /// Delete every character in the directory.
    #[arg(long)]
    pub(crate) all: bool,
    /// List what would be deleted without removing anything.
    #[arg(long)]
    pub(crate) dry_run: bool,
}

#[derive(Debug, Args)]
pub(crate) struct MigrateSaveArgs {
    /// Input native save file, bundle JSON, or character repository directory.
    #[arg(long = "in", value_name = "PATH")]
    pub(crate) input: PathBuf,
    /// Destination file or directory path (conflicts with --in-place).
    #[arg(long = "out", value_name = "PATH", conflicts_with = "in_place")]
    pub(crate) out: Option<PathBuf>,
    /// Rewrite migrated files in place (conflicts with --out).
    #[arg(long = "in-place", conflicts_with = "out")]
    pub(crate) in_place: bool,
    /// Inspect and report migrations without writing any files.
    #[arg(long = "dry-run")]
    pub(crate) dry_run: bool,
    /// Emit structured JSON summary output instead of plain text.
    #[arg(long = "json")]
    pub(crate) json: bool,
}

#[derive(Debug, Args)]
pub(crate) struct CompareLensesArgs {
    /// Path to a `.json`/`.pcg` character save or character ID inside `--characters-dir`.
    pub(crate) target: String,
    #[command(flatten)]
    pub(crate) rules: EvalRuleSourceArgs,
    /// Comma-separated rule lens IDs to compare side by side.
    #[arg(long = "lenses", default_value = "dnd35,pf1_core,pf1_unchained")]
    pub(crate) lenses: String,
    /// External lens JSON or TOML file to include in the comparison; repeatable.
    #[arg(long = "lens-file", value_name = "PATH")]
    pub(crate) lens_files: Vec<PathBuf>,
    /// Directory containing `<id>.json` saves when `<target>` is passed as a character ID.
    #[arg(long = "characters-dir", value_name = "DIR")]
    pub(crate) characters_dir: Option<PathBuf>,
    /// Only emit rows whose values differ across the selected lenses.
    #[arg(long = "only-changes")]
    pub(crate) only_changes: bool,
    /// Output format (`text`, `markdown`, or `json`).
    #[arg(long, value_enum, ignore_case = true, default_value_t = CompareLensesFormat::Text)]
    pub(crate) format: CompareLensesFormat,
}

#[derive(Debug, Args)]
pub(crate) struct ImportFoundryArgs {
    /// Path to a FoundryVTT D35E or PF1 character Actor JSON file.
    pub(crate) actor: PathBuf,
    /// Output native save envelope path (`SAVE_SCHEMA = 3`).
    #[arg(long)]
    pub(crate) out: PathBuf,
    /// Optional rule profile slug or `.toml`/`.pcc` path (defaults to detected system profile).
    #[arg(long = "rule-profile", alias = "profile")]
    pub(crate) rule_profile: Option<String>,
    /// Optional explicit character ID override.
    #[arg(long)]
    pub(crate) id: Option<String>,
}

/// Rest cadence for `pcgen play rest`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum RestKind {
    Encounter,
    Daily,
}

/// Wield grip and attack delivery topology for `pcgen play wield`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PlayWieldTopology {
    #[value(name = "one-handed")]
    OneHanded,
    #[value(name = "two-handed")]
    TwoHanded,
    #[value(name = "two-weapon-primary")]
    TwoWeaponPrimary,
    #[value(name = "two-weapon-offhand")]
    TwoWeaponOffhand,
    #[value(name = "thrown")]
    Thrown,
    #[value(name = "ranged")]
    Ranged,
}

/// Aura consent stance for `pcgen play aura`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PlayAuraConsent {
    #[value(alias = "accept_external")]
    Accept,
    #[value(name = "use-own-rage", alias = "use_own_rage_stats")]
    UseOwnRage,
    Decline,
}

#[derive(Debug, Args)]
pub(crate) struct PlayArgs {
    /// Directory containing `<id>.json` saves when `<save_or_id>` is passed as an ID.
    #[arg(long = "characters-dir", global = true, value_name = "DIR")]
    pub(crate) characters_dir: Option<PathBuf>,
    #[command(subcommand)]
    pub(crate) command: PlayCommand,
}

#[derive(Debug, Subcommand)]
pub(crate) enum PlayCommand {
    /// Inspect live EncounterLedger pools, clocks, marks, lockouts, leases, aura consents, and WieldTopology.
    Status {
        /// Path to a native save JSON or character ID inside `--characters-dir`.
        save_or_id: String,
        /// Emit structured JSON instead of plain text.
        #[arg(long)]
        json: bool,
    },
    /// Run an encounter or daily rest reset on EncounterLedger pools/leases and save atomically.
    Rest {
        /// Path to a native save JSON or character ID inside `--characters-dir`.
        save_or_id: String,
        /// Reset cadence (`encounter` or `daily`).
        #[arg(long, value_enum, ignore_case = true)]
        kind: RestKind,
    },
    /// Update active WieldTopology and print live attack, parry, and two-handed power eligibility.
    Wield {
        /// Path to a native save JSON or character ID inside `--characters-dir`.
        save_or_id: String,
        /// Weapon ID or name (e.g. `Longsword`, `Dagger`, `Rapier`, `Longbow`).
        #[arg(long)]
        weapon: String,
        /// Target grip and attack delivery topology.
        #[arg(long, value_enum, ignore_case = true)]
        topology: PlayWieldTopology,
    },
    /// Acquire or evict a Brawler Martial Flexibility combat feat lease with concurrency enforcement.
    Flex {
        /// Path to a native save JSON or character ID inside `--characters-dir`.
        save_or_id: String,
        /// Combat feat to acquire into a fresh timed overlay lease.
        #[arg(long, conflicts_with = "evict", required_unless_present = "evict")]
        acquire: Option<String>,
        /// Active lease ID (e.g. `1` or `lease:1`) to evict.
        #[arg(long, conflicts_with = "acquire", required_unless_present = "acquire")]
        evict: Option<String>,
        /// Explicit occupant IDs to evict when acquiring into a full multi-slot group.
        #[arg(long = "evict-id")]
        evict_ids: Vec<String>,
        /// Lease duration in rounds when acquiring (default: 10 = 1 minute).
        #[arg(long, default_value_t = 10)]
        duration: u32,
        /// Optional concurrency slot cap override (1..=4).
        #[arg(long)]
        cap: Option<u32>,
    },
    /// Update Skald (or projected) AuraConsent stance for a party ally in EncounterLedger.
    Aura {
        /// Path to a native save JSON or character ID inside `--characters-dir`.
        save_or_id: String,
        /// Ally actor ID (e.g. `valeros`, `self`).
        #[arg(long)]
        ally: String,
        /// Consent stance (`accept`, `decline`, or `use-own-rage`).
        #[arg(long, value_enum, ignore_case = true)]
        consent: PlayAuraConsent,
        /// Projected aura source key (defaults to `skald:inspired_rage`).
        #[arg(long, default_value = "skald:inspired_rage")]
        source: String,
    },
}

#[derive(Debug, Args)]
pub(crate) struct BatchExportArgs {
    /// Directory containing character save JSON files (legacy saves auto-migrated at boundary).
    pub(crate) dir: PathBuf,
    /// Output directory where per-character exports and `manifest.json` are written.
    #[arg(long = "out-dir")]
    pub(crate) out_dir: PathBuf,
    /// Comma-separated list of export formats (`text,markdown,json,html,statblock,foundry-vtt,tex,pdf`).
    #[arg(long, value_enum, value_delimiter = ',', ignore_case = true, num_args = 1.., required = true)]
    pub(crate) formats: Vec<CliOutputFormat>,
    #[command(flatten)]
    pub(crate) rules: PackSourceArgs,
    /// Visual theme for `tex` and `pdf` exports (`neo-arcane` or `ink-saver`).
    #[arg(long, value_enum, ignore_case = true, default_value_t = CliSheetTheme::NeoArcane)]
    pub(crate) theme: CliSheetTheme,
}

#[derive(Debug, Parser)]
#[command(name = "pcgen", version, about = "PCGen-Rust character engine")]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

/// CLI subcommands.
#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Render a built-in 2-class Gestalt demo snapshot (Fighter/Wizard only).
    Demo,
    /// Write a `.pcc` campaign to a normalised pack directory (build step).
    ///
    /// This is the expensive half: it interprets the PCGen data once and
    /// persists the result.  `pack-info` then loads that directory without
    /// interpreting any PCGen text.
    Transpile {
        #[arg(long)]
        pcc: PathBuf,
        /// Directory to write the pack into.
        #[arg(long)]
        out: PathBuf,
    },
    /// Load a persisted pack directory and report what it holds.
    PackInfo {
        #[arg(long)]
        pack: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Load a real `.pcc` graph and print raw import coverage.
    ImportReport(ImportReportArgs),
    /// List races grouped by species family and branch axis.
    ListRaces(ListRacesArgs),
    /// List creature templates available in a `.pcc` campaign.
    ListTemplates(ListTemplatesArgs),
    /// List archetype / substitution variants and whether their `REPLACES`
    /// targets actually resolve against the class's own feature lines.
    ListVariants(ListVariantsArgs),
    /// Parse a `.pcg` file into draft JSON.
    ParsePcg {
        pcg: PathBuf,
        #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Json)]
        format: TextOrJsonFormat,
    },
    /// Recalculate a `.pcg` against a rule pack (defaults to `data/profiles/wotc_official.toml`).
    Recalculate(RecalculateArgs),
    /// Export a `.pcg` or native `.json` character to text, Markdown, CSV, JSON, HTML, statblock,
    /// Foundry VTT JSON, LuaLaTeX `.tex`, or compiled `.pdf`
    /// (defaults to `data/profiles/wotc_official.toml`; pass `--demo` explicitly for the built-in demo engine).
    Export {
        pcg: PathBuf,
        #[command(flatten)]
        rules: EvalRuleSourceArgs,
        #[arg(long, value_enum, ignore_case = true, default_value_t = CliOutputFormat::Text)]
        format: CliOutputFormat,
        /// Visual theme for `--format tex` / `--format pdf` (default: `neo-arcane`).
        #[arg(long, value_enum, ignore_case = true, default_value_t = CliSheetTheme::NeoArcane)]
        theme: CliSheetTheme,
        /// Optional output file path (recommended for `--format pdf`).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Evaluate a draft `.pcg` file against a rule pack
    /// (defaults to `data/profiles/wotc_official.toml`; pass `--demo` explicitly for the built-in demo engine).
    EvaluatePcg {
        pcg: PathBuf,
        #[command(flatten)]
        rules: EvalRuleSourceArgs,
        #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Text)]
        format: TextOrJsonFormat,
    },
    /// Evaluate a CharacterDraft JSON file against a rule pack
    /// (defaults to `data/profiles/wotc_official.toml`; pass `--demo` explicitly for the built-in demo engine).
    Evaluate {
        draft: PathBuf,
        #[command(flatten)]
        rules: EvalRuleSourceArgs,
        #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Text)]
        format: TextOrJsonFormat,
    },
    /// Create a new character and optionally write a native save envelope
    /// (defaults to `data/profiles/wotc_official.toml`).
    Create(CreateArgs),
    /// Apply one level to a native save envelope
    /// (defaults to `data/profiles/wotc_official.toml`).
    LevelUp(LevelUpArgs),
    /// Restore the version of a native character saved before its last write.
    Undo {
        /// Native save envelope JSON (id is read from the character).
        draft: PathBuf,
        /// Print the restored envelope instead of writing it back.
        #[arg(long)]
        dry_run: bool,
    },
    /// Re-apply the most recently undone version of a native character.
    Redo {
        /// Native save envelope JSON (id is read from the character).
        draft: PathBuf,
        /// Print the re-applied envelope instead of writing it back.
        #[arg(long)]
        dry_run: bool,
    },
    /// List the saved revisions available to `undo` / `redo`.
    History {
        /// Native save envelope JSON (id is read from the character).
        draft: PathBuf,
        #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Text)]
        format: TextOrJsonFormat,
    },
    /// Bundle every native character under a directory into one JSON file.
    ExportAll {
        /// Directory holding `<id>.json` character saves.
        dir: PathBuf,
        /// Bundle path to write (defaults to stdout).
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Import a character bundle produced by `export-all`.
    ImportBundle(ImportBundleArgs),
    /// Delete one or more native characters from a directory.
    Delete(DeleteArgs),
    /// Migrate legacy native save files, bundles, or character directories to current SAVE_SCHEMA.
    MigrateSave(MigrateSaveArgs),
    /// Compare one character side by side across multiple RuleLenses (3.5e, PF1 Core, PF1 Unchained, custom).
    CompareLenses(CompareLensesArgs),
    /// Import a FoundryVTT D35E or PF1 character Actor JSON into a canonical SAVE_SCHEMA = 3 save.
    ImportFoundry(ImportFoundryArgs),
    /// Live tabletop EncounterLedger and WieldTopology play commands (status, rest, wield, flex, aura).
    Play(PlayArgs),
    /// Batch-export every character save in a directory across multiple output formats with a manifest.
    BatchExport(BatchExportArgs),
}

pub(crate) fn parse_pairs(values: &[String]) -> Result<BTreeMap<String, i32>> {
    let mut out = BTreeMap::new();
    for value in values {
        let Some((key, raw)) = value.split_once('=') else {
            bail!("expected KEY=VALUE, got {value:?}");
        };
        let key = key.trim().to_ascii_uppercase();
        if key.is_empty() {
            bail!("empty stat key in {value:?}");
        }
        let score: i32 = raw
            .trim()
            .parse()
            .with_context(|| format!("invalid stat value in {value:?}"))?;
        out.insert(key, score);
    }
    Ok(out)
}

pub(crate) fn parse_skill_pairs(values: &[String]) -> Result<BTreeMap<String, f64>> {
    let mut out = BTreeMap::new();
    for value in values {
        let Some((key, raw)) = value.split_once('=') else {
            bail!("expected SKILL=RANKS, got {value:?}");
        };
        let key = key.trim();
        if key.is_empty() {
            bail!("empty skill name in {value:?}");
        }
        let ranks: f64 = raw
            .trim()
            .parse()
            .with_context(|| format!("invalid skill rank in {value:?}"))?;
        if !ranks.is_finite() || ranks < 0.0 {
            bail!("invalid skill rank in {value:?}");
        }
        out.insert(key.to_string(), ranks);
    }
    Ok(out)
}

pub(crate) fn parse_key_value_pairs(values: &[String]) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for value in values {
        let Some((key, raw)) = value.split_once('=') else {
            bail!("expected CATEGORY=KEY, got {value:?}");
        };
        if key.trim().is_empty() || raw.trim().is_empty() {
            bail!("empty category or key in {value:?}");
        }
        out.push((key.trim().to_string(), raw.trim().to_string()));
    }
    Ok(out)
}

pub(crate) fn parse_spell_arg(value: &str) -> Result<CreateSpell> {
    let (name, level) = match value.split_once('=') {
        Some((name, raw)) => {
            let parsed = raw
                .trim()
                .parse::<u32>()
                .with_context(|| format!("invalid spell level in {value:?}"))?;
            (name.trim(), parsed)
        }
        None => (value.trim(), 0),
    };
    if name.is_empty() {
        bail!("empty spell name in {value:?}");
    }
    Ok(CreateSpell {
        name: name.to_string(),
        level,
        times_memorized: 1,
        book: None,
    })
}

pub(crate) fn parse_fcb_args(
    values: &[String],
    start_level: u32,
) -> Result<Vec<pcgen_core::decisions::FcbChoice>> {
    let mut out = Vec::with_capacity(values.len());
    for (idx, value) in values.iter().enumerate() {
        let default_level = start_level.saturating_add(idx as u32);
        let choice = pcgen_builder::parse_fcb_spec(value, default_level)
            .with_context(|| format!("invalid --fcb specification {value:?}"))?;
        out.push(choice);
    }
    Ok(out)
}

pub(crate) fn parse_acquired_template_args(
    values: &[String],
) -> Result<Vec<pcgen_core::creature_body::AcquiredTemplateStep>> {
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        let step = pcgen_builder::parse_acquired_template_spec(value)
            .with_context(|| format!("invalid --acquired-template specification {value:?}"))?;
        out.push(step);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_spell_arg_validates_level_and_name() {
        let leveled = parse_spell_arg("Fireball=3").unwrap();
        assert_eq!(leveled.name, "Fireball");
        assert_eq!(leveled.level, 3);

        let cantrip = parse_spell_arg("Detect Magic=0").unwrap();
        assert_eq!(cantrip.name, "Detect Magic");
        assert_eq!(cantrip.level, 0);

        let implicit = parse_spell_arg("Magic Missile").unwrap();
        assert_eq!(implicit.name, "Magic Missile");
        assert_eq!(implicit.level, 0);

        for invalid in [
            "Fireball=three",
            "Fireball=-1",
            "Fireball=",
            "Fireball=1=2",
            "=2",
            "",
            "   ",
        ] {
            assert!(
                parse_spell_arg(invalid).is_err(),
                "expected invalid spell {invalid:?} to fail instead of coercing to 0"
            );
        }
    }

    #[test]
    fn cli_rejects_invalid_format_across_all_subcommands() {
        let cases: &[&[&str]] = &[
            &[
                "pcgen",
                "list-templates",
                "--pcc",
                "a.pcc",
                "--format",
                "jsno",
            ],
            &[
                "pcgen",
                "list-variants",
                "--pcc",
                "a.pcc",
                "--format",
                "jsno",
            ],
            &["pcgen", "parse-pcg", "a.pcg", "--format", "jsno"],
            &[
                "pcgen",
                "recalculate",
                "--pcc",
                "a.pcc",
                "a.pcg",
                "--format",
                "jsno",
            ],
            &["pcgen", "export", "a.pcg", "--format", "jsno"],
            &["pcgen", "evaluate-pcg", "a.pcg", "--format", "jsno"],
            &["pcgen", "evaluate", "a.json", "--format", "jsno"],
            &[
                "pcgen", "create", "--pcc", "a.pcc", "--name", "Hero", "--race", "Human",
                "--class", "Fighter", "--format", "jsno",
            ],
            &[
                "pcgen",
                "create",
                "--pcc",
                "a.pcc",
                "--name",
                "Hero",
                "--race",
                "Human",
                "--class",
                "Fighter",
                "--format",
                "jsno",
                "--out",
                "hero.json",
            ],
            &["pcgen", "history", "hero.json", "--format", "jsno"],
            // Text-or-JSON subcommands also reject HTML/markdown/statblock/Foundry formats.
            &["pcgen", "parse-pcg", "a.pcg", "--format", "html"],
            &["pcgen", "history", "hero.json", "--format", "markdown"],
            &["pcgen", "evaluate", "hero.json", "--format", "statblock"],
            &["pcgen", "evaluate-pcg", "a.pcg", "--format", "foundry-vtt"],
        ];
        for argv in cases {
            assert!(
                Cli::try_parse_from(*argv).is_err(),
                "expected invalid --format to error for {argv:?}"
            );
        }
    }

    #[test]
    fn cli_accepts_valid_formats_case_insensitively_and_aliases() {
        let parsed = Cli::try_parse_from(["pcgen", "parse-pcg", "a.pcg", "--format", "JSON"])
            .expect("uppercase JSON should parse");
        assert!(matches!(
            parsed.command,
            Command::ParsePcg {
                format: TextOrJsonFormat::Json,
                ..
            }
        ));

        let parsed = Cli::try_parse_from(["pcgen", "history", "a.json", "--format", "txt"])
            .expect("txt alias should parse");
        assert!(matches!(
            parsed.command,
            Command::History {
                format: TextOrJsonFormat::Text,
                ..
            }
        ));

        let parsed = Cli::try_parse_from(["pcgen", "export", "a.pcg", "--format", "MD"])
            .expect("md alias should parse case-insensitively");
        assert!(matches!(
            parsed.command,
            Command::Export {
                format: CliOutputFormat::Markdown,
                ..
            }
        ));

        for alias in ["statblock", "STATBLOCK", "sb", "SB"] {
            let parsed = Cli::try_parse_from(["pcgen", "export", "a.pcg", "--format", alias])
                .unwrap_or_else(|e| panic!("expected {alias:?} to parse: {e}"));
            assert!(matches!(
                parsed.command,
                Command::Export {
                    format: CliOutputFormat::Statblock,
                    ..
                }
            ));
        }

        for alias in [
            "foundry-vtt",
            "FOUNDRY-VTT",
            "foundry",
            "foundry_vtt",
            "d35e",
            "D35E",
        ] {
            let parsed = Cli::try_parse_from(["pcgen", "export", "a.pcg", "--format", alias])
                .unwrap_or_else(|e| panic!("expected {alias:?} to parse: {e}"));
            assert!(matches!(
                parsed.command,
                Command::Export {
                    format: CliOutputFormat::FoundryVtt,
                    ..
                }
            ));
        }

        assert_eq!(
            CliOutputFormat::Markdown.to_output_format(),
            Some(OutputFormat::Markdown)
        );
        assert_eq!(
            CliOutputFormat::Html.to_output_format(),
            Some(OutputFormat::Html)
        );
        assert_eq!(
            CliOutputFormat::Csv.to_output_format(),
            Some(OutputFormat::Csv)
        );
        assert_eq!(
            CliOutputFormat::Json.to_output_format(),
            Some(OutputFormat::Json)
        );
        assert_eq!(
            CliOutputFormat::Text.to_output_format(),
            Some(OutputFormat::Text)
        );
        assert_eq!(
            CliOutputFormat::Statblock.to_output_format(),
            Some(OutputFormat::Statblock)
        );
        assert_eq!(
            CliOutputFormat::FoundryVtt.to_output_format(),
            Some(OutputFormat::FoundryVtt)
        );
        assert_eq!(CliOutputFormat::Tex.to_output_format(), None);
        assert_eq!(CliOutputFormat::Pdf.to_output_format(), None);

        let tex_parsed = match Cli::try_parse_from([
            "pcgen",
            "export",
            "a.pcg",
            "--format",
            "tex",
            "--theme",
            "ink-saver",
            "--extension",
            "sample_pack",
        ]) {
            Ok(parsed) => parsed,
            Err(err) => panic!("tex format + theme + extension should parse: {err}"),
        };
        let Command::Export {
            format,
            theme,
            rules,
            ..
        } = tex_parsed.command
        else {
            panic!("expected Export");
        };
        assert_eq!(format, CliOutputFormat::Tex);
        assert_eq!(theme, CliSheetTheme::InkSaver);
        assert_eq!(SheetTheme::from(theme), SheetTheme::InkSaver);
        assert_eq!(rules.extensions, vec!["sample_pack".to_string()]);

        let pdf_default = match Cli::try_parse_from(["pcgen", "export", "a.pcg", "--format", "pdf"])
        {
            Ok(parsed) => parsed,
            Err(err) => panic!("pdf format should default to neo-arcane: {err}"),
        };
        let Command::Export { format, theme, .. } = pdf_default.command else {
            panic!("expected Export");
        };
        assert_eq!(format, CliOutputFormat::Pdf);
        assert_eq!(theme, CliSheetTheme::NeoArcane);
        assert_eq!(SheetTheme::from(theme), SheetTheme::NeoArcane);
    }

    #[test]
    fn cli_rejects_invalid_spell_levels_on_create_and_level_up() {
        assert!(Cli::try_parse_from([
            "pcgen",
            "create",
            "--pcc",
            "a.pcc",
            "--name",
            "Hero",
            "--race",
            "Human",
            "--class",
            "Wizard",
            "--spell",
            "Fireball=three",
        ])
        .is_err());

        assert!(Cli::try_parse_from([
            "pcgen",
            "level-up",
            "hero.json",
            "--pcc",
            "a.pcc",
            "--class",
            "Wizard",
            "--spell",
            "Fireball=-1",
        ])
        .is_err());

        let ok = Cli::try_parse_from([
            "pcgen",
            "create",
            "--pcc",
            "a.pcc",
            "--name",
            "Hero",
            "--race",
            "Human",
            "--class",
            "Wizard",
            "--spell",
            "Fireball=3",
            "--spell",
            "Detect Magic",
        ])
        .expect("valid --spell flags should parse");
        let Command::Create(args) = ok.command else {
            panic!("expected Create");
        };
        assert_eq!(args.spells.len(), 2);
        assert_eq!(args.spells[0].name, "Fireball");
        assert_eq!(args.spells[0].level, 3);
        assert_eq!(args.spells[1].name, "Detect Magic");
        assert_eq!(args.spells[1].level, 0);
    }

    #[test]
    fn parse_pairs_and_skill_pairs_reject_malformed_inputs() {
        assert!(parse_pairs(&["=14".to_string()]).is_err());
        assert!(parse_pairs(&["STR=bad".to_string()]).is_err());
        assert!(parse_skill_pairs(&["=4".to_string()]).is_err());
        assert!(parse_skill_pairs(&["Climb=-1".to_string()]).is_err());
        assert!(parse_skill_pairs(&["Climb=NaN".to_string()]).is_err());
        assert!(parse_skill_pairs(&["Climb=inf".to_string()]).is_err());
        assert_eq!(
            parse_skill_pairs(&["Climb=4.5".to_string()]).unwrap()["Climb"],
            4.5
        );
    }

    #[test]
    fn parse_key_value_pairs_trims_and_rejects_empty_parts() {
        let parsed =
            parse_key_value_pairs(&[" FEAT = Power Attack ".to_string()]).expect("valid pair");
        assert_eq!(
            parsed,
            vec![("FEAT".to_string(), "Power Attack".to_string())]
        );
        for invalid in ["NO_EQUALS", "=Power Attack", "FEAT=", " = "] {
            assert!(
                parse_key_value_pairs(&[invalid.to_string()]).is_err(),
                "expected invalid pair {invalid:?} to fail"
            );
        }
    }

    #[test]
    fn cli_rejects_conflicting_rule_source_flags_and_disallows_demo_on_builder_commands() {
        let cases: &[&[&str]] = &[
            &["pcgen", "evaluate-pcg", "a.pcg", "--pcc", "x.pcc", "--demo"],
            &[
                "pcgen",
                "evaluate-pcg",
                "a.pcg",
                "--rule-profile",
                "wotc_official",
                "--demo",
            ],
            &[
                "pcgen",
                "evaluate-pcg",
                "a.pcg",
                "--pcc",
                "x.pcc",
                "--rule-profile",
                "wotc_official",
            ],
            &["pcgen", "export", "a.pcg", "--pcc", "x.pcc", "--demo"],
            &[
                "pcgen",
                "evaluate",
                "a.json",
                "--profile",
                "wotc_official",
                "--demo",
            ],
            &["pcgen", "recalculate", "a.pcg", "--demo"],
            &[
                "pcgen", "create", "--name", "Hero", "--race", "Human", "--class", "Fighter",
                "--demo",
            ],
            &[
                "pcgen",
                "level-up",
                "hero.json",
                "--class",
                "Fighter",
                "--demo",
            ],
            &[
                "pcgen",
                "import-bundle",
                "bundle.json",
                "dir",
                "--pcc",
                "x.pcc",
                "--rule-profile",
                "wotc_official",
            ],
        ];
        for argv in cases {
            assert!(
                Cli::try_parse_from(*argv).is_err(),
                "expected CLI parse error for {argv:?}"
            );
        }
    }

    #[test]
    fn cli_parses_rule_profile_alias_and_explicit_demo_flags() {
        let parsed = Cli::try_parse_from([
            "pcgen",
            "evaluate-pcg",
            "a.pcg",
            "--profile",
            "wotc_canonical_35e",
        ])
        .expect("--profile alias should parse");
        let Command::EvaluatePcg { rules, .. } = parsed.command else {
            panic!("expected EvaluatePcg");
        };
        assert_eq!(rules.rule_profile.as_deref(), Some("wotc_canonical_35e"));
        assert!(rules.pcc.is_none());
        assert!(!rules.demo);

        let demo_parsed = Cli::try_parse_from(["pcgen", "evaluate", "a.json", "--demo"])
            .expect("explicit --demo should parse");
        let Command::Evaluate { rules, .. } = demo_parsed.command else {
            panic!("expected Evaluate");
        };
        assert!(rules.demo);
        assert!(rules.pcc.is_none());
        assert!(rules.rule_profile.is_none());

        let recalc = Cli::try_parse_from(["pcgen", "recalculate", "a.pcg"])
            .expect("recalculate should allow default rule profile");
        let Command::Recalculate(args) = recalc.command else {
            panic!("expected Recalculate");
        };
        assert!(args.rules.pcc.is_none());
        assert!(args.rules.rule_profile.is_none());
    }

    #[test]
    fn cli_parses_fcb_and_repeatable_archetype_flags() {
        let create = match Cli::try_parse_from([
            "pcgen",
            "create",
            "--rule-profile",
            "pf1_core",
            "--name",
            "Merisiel",
            "--race",
            "Elf",
            "--class",
            "Rogue",
            "--level",
            "2",
            "--archetype",
            "Scout",
            "--archetype",
            "Knife Master",
            "--fcb",
            "rogue:hp",
            "--fcb",
            "rogue:talent=1/6:slot:features.rogue.talents",
        ]) {
            Ok(c) => c,
            Err(err) => panic!("expected create --fcb/--archetype to parse: {err}"),
        };
        let Command::Create(args) = create.command else {
            panic!("expected Command::Create");
        };
        assert_eq!(args.archetypes, vec!["Scout", "Knife Master"]);
        let parsed = match parse_fcb_args(&args.fcbs, 1) {
            Ok(v) => v,
            Err(err) => panic!("expected parse_fcb_args to succeed: {err}"),
        };
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].character_level, 1);
        assert_eq!(parsed[0].option_id.as_str(), "hp");
        assert_eq!(parsed[1].character_level, 2);
        assert_eq!(parsed[1].slope.numerator(), 1);
        assert_eq!(parsed[1].slope.denominator(), 6);

        let bad = parse_fcb_args(&["rogue:talent=2/5".to_string()], 1);
        assert!(bad.is_err());
    }
}
