use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use pcgen_builder::{
    create_draft_with_engine, level_up_draft, preview_level_up, starting_gold_for_class,
    CharacterRepository, CreateRequest, CreateSpell, LevelUpLane, LevelUpRequest,
    NativeSaveEnvelope,
};
use pcgen_core::{
    AdvancementFrame, AdvancementLane, AttackProgression, ClassDefinition, CompiledRulePack,
    RaceDefinition, SaveProgression,
};
use pcgen_engine::{CharacterDraft, ClassProgress, Engine};
use pcgen_import::{
    compile_pcc, compile_pcc_cached, default_cache_dir, draft_from_pcg,
    load_or_compile_rule_source, lower_records, parse_pcg_draft_file,
};
use pcgen_output::{render, render_json, render_text, OutputFormat};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const DEFAULT_RULE_PROFILE_REL: &str = "data/profiles/wotc_official.toml";

/// Rule-source selection for commands that always require a real rule pack
/// (no built-in demo engine fallback).
#[derive(Debug, Args)]
struct PackSourceArgs {
    /// Path to a `.pcc` campaign or RAW `.toml` rule profile.
    #[arg(long, conflicts_with = "rule_profile")]
    pcc: Option<PathBuf>,
    /// Built-in RAW rule profile (`wotc_official`, `wotc_canonical_35e`, `bahamut_inclusive`)
    /// or path to a `.toml` / `.pcc` rule source.
    #[arg(long = "rule-profile", alias = "profile", conflicts_with = "pcc")]
    rule_profile: Option<String>,
}

/// Rule-source selection for evaluation and export commands.
///
/// Defaults to the self-contained RAW TOML profile (`data/profiles/wotc_official.toml`).
/// Never silently falls back to the built-in 2-class demo engine; pass `--demo`
/// explicitly to evaluate with the demo engine.
#[derive(Debug, Args)]
struct EvalRuleSourceArgs {
    /// Path to a `.pcc` campaign or RAW `.toml` rule profile.
    #[arg(long, conflicts_with_all = ["rule_profile", "demo"])]
    pcc: Option<PathBuf>,
    /// Built-in RAW rule profile (`wotc_official`, `wotc_canonical_35e`, `bahamut_inclusive`)
    /// or path to a `.toml` / `.pcc` rule source.
    #[arg(long = "rule-profile", alias = "profile", conflicts_with_all = ["pcc", "demo"])]
    rule_profile: Option<String>,
    /// Explicitly evaluate with the built-in 2-class demo engine (Fighter/Wizard only).
    #[arg(long, conflicts_with_all = ["pcc", "rule_profile"])]
    demo: bool,
}

/// Output format for subcommands that render either plain text or JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum TextOrJsonFormat {
    #[value(alias = "txt", alias = "plain")]
    Text,
    Json,
}

/// Output format for character-sheet evaluation and export subcommands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum CliOutputFormat {
    #[value(alias = "txt", alias = "plain")]
    Text,
    #[value(alias = "md")]
    Markdown,
    Csv,
    Json,
    #[value(alias = "htm")]
    Html,
}

impl From<CliOutputFormat> for OutputFormat {
    fn from(value: CliOutputFormat) -> Self {
        match value {
            CliOutputFormat::Text => OutputFormat::Text,
            CliOutputFormat::Markdown => OutputFormat::Markdown,
            CliOutputFormat::Csv => OutputFormat::Csv,
            CliOutputFormat::Json => OutputFormat::Json,
            CliOutputFormat::Html => OutputFormat::Html,
        }
    }
}

#[derive(Debug, Parser)]
#[command(name = "pcgen", version, about = "PCGen-Rust character engine")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// CLI subcommands.
///
/// The `Create` variant is much larger than the others, but this is a one-shot
/// argv DTO, so the stack footprint does not matter; boxing the fields would
/// only make the clap derive less readable.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Subcommand)]
enum Command {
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
    ImportReport {
        pcc: PathBuf,
        #[arg(long)]
        json: bool,
        /// Print the unsupported/legacy tag histograms instead of the summary.
        #[arg(long)]
        histogram: bool,
        /// How many tags to show in the histogram (0 = all).
        #[arg(long, default_value_t = 0)]
        top: usize,
    },
    /// List creature templates available in a `.pcc` campaign.
    ListTemplates {
        #[arg(long)]
        pcc: PathBuf,
        /// Case-insensitive substring filter on template id or name.
        #[arg(long)]
        search: Option<String>,
        /// Only templates carrying this type tag (case-insensitive); repeatable.
        #[arg(long = "type-tag")]
        type_tags: Vec<String>,
        /// Include CR / hit die / level adjustments / tags in the text output.
        #[arg(long)]
        with_details: bool,
        #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Text)]
        format: TextOrJsonFormat,
    },
    /// List archetype / substitution variants and whether their `REPLACES`
    /// targets actually resolve against the class's own feature lines.
    ListVariants {
        #[arg(long)]
        pcc: PathBuf,
        /// Case-insensitive substring filter on variant id or name.
        #[arg(long)]
        search: Option<String>,
        /// Only variants applying to this class (case-insensitive).
        #[arg(long = "class")]
        class_id: Option<String>,
        #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Text)]
        format: TextOrJsonFormat,
    },
    /// Parse a `.pcg` file into draft JSON.
    ParsePcg {
        pcg: PathBuf,
        #[arg(long, value_enum, ignore_case = true, default_value_t = TextOrJsonFormat::Json)]
        format: TextOrJsonFormat,
    },
    /// Recalculate a `.pcg` against a rule pack (defaults to `data/profiles/wotc_official.toml`).
    Recalculate {
        #[command(flatten)]
        rules: PackSourceArgs,
        pcg: PathBuf,
        #[arg(long)]
        summary: bool,
        #[arg(long, value_enum, ignore_case = true, default_value_t = CliOutputFormat::Json)]
        format: CliOutputFormat,
    },
    /// Export a `.pcg` character to text, Markdown, CSV, JSON, or HTML
    /// (defaults to `data/profiles/wotc_official.toml`; pass `--demo` explicitly for the built-in demo engine).
    Export {
        pcg: PathBuf,
        #[command(flatten)]
        rules: EvalRuleSourceArgs,
        #[arg(long, value_enum, ignore_case = true, default_value_t = CliOutputFormat::Text)]
        format: CliOutputFormat,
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
    Create {
        #[command(flatten)]
        rules: PackSourceArgs,
        #[arg(long)]
        name: String,
        #[arg(long)]
        race: String,
        #[arg(long = "class")]
        class_id: String,
        #[arg(long, default_value_t = 1)]
        level: u32,
        #[arg(long, default_value = "")]
        alignment: String,
        /// Apply a creature template by id or name; repeat per template.
        #[arg(long = "template")]
        templates: Vec<String>,
        /// Stat assignment, e.g. `STR=14`; repeat per ability.
        #[arg(long = "stat")]
        stats: Vec<String>,
        /// Validate stats against the 3.5e DMG point-buy budget.
        #[arg(long)]
        point_buy: Option<u32>,
        /// Skill ranks, e.g. `Climb=4`; repeat per skill.
        #[arg(long = "skill")]
        skills: Vec<String>,
        /// Ability selection, e.g. `FEAT=Power Attack`.
        #[arg(long = "ability")]
        abilities: Vec<String>,
        /// Spell selection, e.g. `Magic Missile` or `Magic Missile=1`.
        #[arg(long = "spell", value_parser = parse_spell_arg)]
        spells: Vec<CreateSpell>,
        #[arg(long = "equipment")]
        equipment: Vec<String>,
        /// Starting gold budget; equipment cost must fit.
        #[arg(long)]
        equipment_budget: Option<f64>,
        /// Use the class's deterministic average starting gold as budget.
        #[arg(long)]
        starting_gold: bool,
        #[arg(long)]
        deity: Option<String>,
        #[arg(long = "domain")]
        domains: Vec<String>,
        #[arg(long, value_enum, ignore_case = true, default_value_t = CliOutputFormat::Json)]
        format: CliOutputFormat,
        /// Write a native save envelope instead of printing the snapshot.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Apply one level to a native save envelope
    /// (defaults to `data/profiles/wotc_official.toml`).
    LevelUp {
        /// Native save envelope JSON written by `pcgen create`.
        draft: PathBuf,
        #[command(flatten)]
        rules: PackSourceArgs,
        #[arg(long = "class")]
        class_id: String,
        /// Explicit HP gained; when omitted, use the class HD average.
        #[arg(long)]
        hp: Option<i32>,
        #[arg(long = "skill")]
        skills: Vec<String>,
        #[arg(long = "ability")]
        abilities: Vec<String>,
        #[arg(long = "spell", value_parser = parse_spell_arg)]
        spells: Vec<CreateSpell>,
        /// Apply an additional creature template by id or name; repeat per template.
        #[arg(long = "template")]
        templates: Vec<String>,
        /// Replace the template list with `--template` instead of appending.
        #[arg(long)]
        replace_templates: bool,
        /// Archetype / alternate ability variant id applied to this level.
        #[arg(long)]
        archetype: Option<String>,
        /// Substitution-level variant id applied to this level.
        #[arg(long)]
        substitution_level: Option<String>,
        /// Subclass / specialty selection applied to this level.
        #[arg(long)]
        subclass: Option<String>,
        /// Extra Gestalt/multiclass lane, e.g. `--lane Wizard`; repeatable.
        #[arg(long = "lane")]
        lanes: Vec<String>,
        /// HP gained for the matching `--lane` (same order); repeatable.
        #[arg(long = "lane-hp")]
        lane_hp: Vec<i32>,
        /// Archetype id for the matching `--lane` (same order); repeatable.
        #[arg(long = "lane-archetype")]
        lane_archetype: Vec<String>,
        /// Substitution-level variant id for the matching `--lane`; repeatable.
        #[arg(long = "lane-substitution")]
        lane_substitution: Vec<String>,
        /// Subclass selection for the matching `--lane`; repeatable.
        #[arg(long = "lane-subclass")]
        lane_subclass: Vec<String>,
        /// Print the resulting snapshot without writing the save.
        #[arg(long)]
        preview: bool,
        /// Write the updated envelope here; otherwise print JSON to stdout.
        #[arg(long)]
        out: Option<PathBuf>,
    },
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
    ImportBundle {
        /// Bundle JSON file written by `export-all`.
        bundle: PathBuf,
        /// Directory to write `<id>.json` saves into.
        dir: PathBuf,
        /// Only import characters matching this `.pcc` or `.toml` rule source's fingerprint.
        #[arg(long, conflicts_with = "rule_profile")]
        pcc: Option<PathBuf>,
        /// Only import characters matching this built-in rule profile or `.toml` path's fingerprint.
        #[arg(long = "rule-profile", alias = "profile", conflicts_with = "pcc")]
        rule_profile: Option<String>,
        /// Print the fingerprint groups in the bundle instead of importing.
        #[arg(long)]
        list_groups: bool,
    },
    /// Delete one or more native characters from a directory.
    Delete {
        /// Directory holding `<id>.json` character saves.
        dir: PathBuf,
        /// Character id to delete; repeatable.
        #[arg(long = "id")]
        ids: Vec<String>,
        /// Delete every character in the directory.
        #[arg(long)]
        all: bool,
        /// List what would be deleted without removing anything.
        #[arg(long)]
        dry_run: bool,
    },
}

fn named_rule_profile_rel(slug: &str) -> Option<&'static str> {
    match slug.trim().to_ascii_lowercase().as_str() {
        "wotc_official" => Some(DEFAULT_RULE_PROFILE_REL),
        "wotc_canonical_35e" => Some("data/profiles/wotc_canonical_35e.toml"),
        "bahamut_inclusive" => Some("data/profiles/bahamut_inclusive.toml"),
        _ => None,
    }
}

fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|val| val.trim().to_string())
        .filter(|val| !val.is_empty())
}

fn missing_profile_action_hint(allow_demo_hint: bool) -> &'static str {
    if allow_demo_hint {
        "Pass `--rule-profile <wotc_official|wotc_canonical_35e|bahamut_inclusive|PATH>` or `--pcc <PATH>`, \
set `PCGEN_DATA_ROOT` to a directory containing `data/profiles/wotc_official.toml`, \
or pass `--demo` explicitly to evaluate with the built-in 2-class Fighter/Wizard demo engine."
    } else {
        "Pass `--rule-profile <wotc_official|wotc_canonical_35e|bahamut_inclusive|PATH>` or `--pcc <PATH>`, \
or set `PCGEN_DATA_ROOT` to a directory containing `data/profiles/wotc_official.toml`."
    }
}

fn resolve_relative_in_roots(
    rel: &str,
    explicit_data_root: Option<&Path>,
    cwd: Option<&Path>,
    exe: Option<&Path>,
    allow_demo_hint: bool,
) -> Result<PathBuf> {
    if let Some(root) = explicit_data_root {
        let candidate = root.join(rel);
        if candidate.is_file() {
            return Ok(candidate);
        }
        bail!(
            "rule profile `{rel}` not found at `{}` (from `PCGEN_DATA_ROOT={}`). {}",
            candidate.display(),
            root.display(),
            missing_profile_action_hint(allow_demo_hint)
        );
    }

    let mut searched = Vec::new();
    if let Some(dir) = cwd {
        for ancestor in dir.ancestors().take(6) {
            let candidate = ancestor.join(rel);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
        searched.push(format!("ancestors of cwd `{}`", dir.display()));
    }
    if let Some(exe_path) = exe {
        for ancestor in exe_path.ancestors().skip(1).take(6) {
            let candidate = ancestor.join(rel);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
        if let Some(exe_dir) = exe_path.parent() {
            searched.push(format!("ancestors of executable `{}`", exe_dir.display()));
        }
    }

    let where_checked = if searched.is_empty() {
        "no search roots available".to_string()
    } else {
        searched.join(" and ")
    };
    bail!(
        "default RAW rule profile `{rel}` not found (checked {where_checked}). {}",
        missing_profile_action_hint(allow_demo_hint)
    )
}

fn resolve_profile_spec(
    spec: &str,
    explicit_data_root: Option<&Path>,
    cwd: Option<&Path>,
    exe: Option<&Path>,
    allow_demo_hint: bool,
) -> Result<PathBuf> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        bail!(
            "rule profile cannot be empty. {}",
            missing_profile_action_hint(allow_demo_hint)
        );
    }
    if let Some(rel) = named_rule_profile_rel(trimmed) {
        return resolve_relative_in_roots(rel, explicit_data_root, cwd, exe, allow_demo_hint);
    }

    let path = Path::new(trimmed);
    if path.is_file() {
        return Ok(path.to_path_buf());
    }
    if path.is_relative() {
        if let Some(root) = explicit_data_root {
            let candidate = root.join(path);
            if candidate.is_file() {
                return Ok(candidate);
            }
        } else if let Some(dir) = cwd {
            let candidate = dir.join(path);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    bail!(
        "rule profile `{trimmed}` not found; pass an existing `.toml`/`.pcc` path or a built-in profile name \
(`wotc_official`, `wotc_canonical_35e`, `bahamut_inclusive`)."
    )
}

fn resolve_rule_source_path_with_env(
    pcc: Option<&Path>,
    rule_profile: Option<&str>,
    env_rule_profile: Option<&str>,
    explicit_data_root: Option<&Path>,
    cwd: Option<&Path>,
    exe: Option<&Path>,
    allow_demo_hint: bool,
) -> Result<PathBuf> {
    if let Some(path) = pcc {
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        if path.is_relative() {
            if let Some(root) = explicit_data_root {
                let candidate = root.join(path);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            } else if let Some(dir) = cwd {
                let candidate = dir.join(path);
                if candidate.is_file() {
                    return Ok(candidate);
                }
            }
        }
        bail!("rule source not found: {}", path.display());
    }

    if let Some(spec) = rule_profile {
        return resolve_profile_spec(spec, explicit_data_root, cwd, exe, allow_demo_hint);
    }

    if let Some(spec) = env_rule_profile {
        return resolve_profile_spec(spec, explicit_data_root, cwd, exe, allow_demo_hint);
    }

    resolve_relative_in_roots(
        DEFAULT_RULE_PROFILE_REL,
        explicit_data_root,
        cwd,
        exe,
        allow_demo_hint,
    )
}

fn resolve_rule_source_path(
    pcc: Option<&Path>,
    rule_profile: Option<&str>,
    allow_demo_hint: bool,
) -> Result<PathBuf> {
    let env_rule_profile = non_empty_env("PCGEN_RULE_PROFILE");
    let env_data_root = non_empty_env("PCGEN_DATA_ROOT").map(PathBuf::from);
    let cwd = std::env::current_dir().ok();
    let exe = std::env::current_exe().ok();
    resolve_rule_source_path_with_env(
        pcc,
        rule_profile,
        env_rule_profile.as_deref(),
        env_data_root.as_deref(),
        cwd.as_deref(),
        exe.as_deref(),
        allow_demo_hint,
    )
}

fn load_rule_source(path: &Path) -> Result<CompiledRulePack> {
    let cache_dir = default_cache_dir();
    let loaded = load_or_compile_rule_source(path, cache_dir.as_deref())
        .map_err(|err| anyhow::anyhow!("{err}"))
        .with_context(|| format!("failed to load rule source {}", path.display()))?;
    Ok(loaded.pack)
}

fn load_pack_from_args(
    pcc: Option<&Path>,
    rule_profile: Option<&str>,
    allow_demo_hint: bool,
) -> Result<(PathBuf, CompiledRulePack)> {
    let source_path = resolve_rule_source_path(pcc, rule_profile, allow_demo_hint)?;
    let pack = load_rule_source(&source_path)?;
    Ok((source_path, pack))
}

fn resolve_evaluation_engine(rules: &EvalRuleSourceArgs) -> Result<Engine> {
    if rules.demo {
        eprintln!(
            "[demo] evaluating with built-in 2-class demo engine (Fighter/Wizard only); \
pass `--rule-profile` or `--pcc` for full rules"
        );
        return Ok(demo_engine());
    }
    let (_, pack) = load_pack_from_args(rules.pcc.as_deref(), rules.rule_profile.as_deref(), true)?;
    Ok(Engine::new(pack))
}

/// Built-in 2-class demo engine (Fighter/Wizard only).
///
/// Strictly reserved for the explicit `pcgen demo` subcommand and explicit `--demo`
/// opt-in on evaluation/export commands — NEVER used as a silent fallback when a
/// real rule source is absent.
fn demo_engine() -> Engine {
    let (mut pack, _) = lower_records(Some("3e".to_string()), vec!["demo".to_string()], &[]);
    pack.races
        .insert("Human".to_string(), RaceDefinition::new("Human", "Human"));

    let mut fighter = ClassDefinition::new("Fighter", "Fighter");
    fighter.hit_die = "d10".to_string();
    fighter.attack_progression = AttackProgression::Full;
    fighter.fortitude = SaveProgression::Good;
    fighter.reflex = SaveProgression::Poor;
    fighter.will = SaveProgression::Poor;
    fighter.skill_points_per_level = 2;
    fighter.class_skills = vec!["Climb".to_string()];
    pack.classes.insert("Fighter".to_string(), fighter);

    let mut wizard = ClassDefinition::new("Wizard", "Wizard");
    wizard.hit_die = "d4".to_string();
    wizard.attack_progression = AttackProgression::Half;
    wizard.fortitude = SaveProgression::Poor;
    wizard.reflex = SaveProgression::Poor;
    wizard.will = SaveProgression::Good;
    wizard.skill_points_per_level = 2;
    wizard.class_skills = vec!["Spellcraft".to_string()];
    pack.classes.insert("Wizard".to_string(), wizard);

    let mut progressions = BTreeMap::new();
    progressions.insert(
        "Fighter".to_string(),
        ClassProgress {
            base_attack_bonus: vec![1, 2, 3, 4, 5],
            fortitude: vec![2, 3, 3, 4, 4],
            reflex: vec![0, 0, 1, 1, 1],
            will: vec![0, 0, 1, 1, 1],
            skill_points_per_level: 2,
            first_level_skill_points: 8,
            class_skills: vec!["Climb".to_string()],
            ..ClassProgress::default()
        },
    );
    progressions.insert(
        "Wizard".to_string(),
        ClassProgress {
            base_attack_bonus: vec![0, 1, 1, 2, 2],
            fortitude: vec![0, 0, 1, 1, 1],
            reflex: vec![0, 3, 3, 4, 4],
            will: vec![2, 3, 3, 4, 4],
            skill_points_per_level: 2,
            first_level_skill_points: 8,
            class_skills: vec!["Spellcraft".to_string()],
            ..ClassProgress::default()
        },
    );
    Engine::new(pack).with_progressions(progressions)
}

fn demo_draft() -> CharacterDraft {
    CharacterDraft {
        id: "demo".to_string(),
        name: "Gestalt Demo".to_string(),
        race_id: "Human".to_string(),
        campaign: "3e".to_string(),
        alignment: "N".to_string(),
        gender: String::new(),
        character_type: pcgen_engine::default_character_type(),
        stats: BTreeMap::from([
            ("STR".to_string(), 14),
            ("DEX".to_string(), 12),
            ("CON".to_string(), 14),
            ("INT".to_string(), 14),
            ("WIS".to_string(), 10),
            ("CHA".to_string(), 10),
        ]),
        advancement: vec![AdvancementFrame::new(
            1,
            vec![
                AdvancementLane::new("a", "Fighter", 1, 10, 0),
                AdvancementLane::new("b", "Wizard", 1, 4, 0),
            ],
        )],
        skills: BTreeMap::new(),
        spells: Vec::new(),
        equipment: Vec::new(),
        equipment_modifiers: BTreeMap::new(),
        equipment_base_items: BTreeMap::new(),
        equipment_display_names: BTreeMap::new(),
        equip_slots: BTreeMap::new(),
        abilities: Vec::new(),
        templates: Vec::new(),
        active_states: Vec::new(),
        choices: BTreeMap::new(),
        companions: Vec::new(),
        class_subclasses: BTreeMap::new(),
        deity: None,
        domains: Vec::new(),
        deity_domains: Vec::new(),
        ..CharacterDraft::default()
    }
}

/// Write a native save through the repository so the previous version is
/// backed up and `pcgen undo` can restore it.
/// Anchors the dataset opens for a class, for `REPLACES` targets that missed.
///
/// Guessing similarity between two names proved unreliable (`MonkAC` vs
/// `MonkBonusAC` have no useful edit distance, and word-overlap rules started
/// matching unrelated anchors), so instead of inventing a "near miss" verdict
/// this reports what the class actually offers.  A human can then decide
/// whether the target is a spelling disagreement or an anchor the dataset
/// never opened.
fn available_anchors(features: &[String], class_id: &str) -> Vec<String> {
    let prefix = pcgen_core::feature_match_key(class_id);
    let mut anchors: Vec<String> = Vec::new();
    for line in features {
        for segment in line.split([',', '|']) {
            let segment = segment.trim();
            let Some(tag) = segment
                .strip_prefix("TYPE.")
                .or_else(|| segment.strip_prefix("type."))
            else {
                continue;
            };
            // Only class-namespaced anchors are interesting here; drop the
            // generic quality words (`SpecialQuality`, `Extraordinary`).
            let lower = tag.to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "specialquality"
                    | "specialattack"
                    | "extraordinary"
                    | "supernatural"
                    | "spelllike"
                    | "classfeature"
                    | "classfeatures"
                    | "acf"
                    | "internal"
            ) {
                continue;
            }
            // Only anchors belonging to this class: the raw sweep sees every
            // class's guarded lines, and listing all of them buries the answer.
            if !prefix.is_empty() && !tag.to_ascii_lowercase().starts_with(&prefix) {
                continue;
            }
            if !anchors.iter().any(|existing| existing == tag) {
                anchors.push(tag.to_string());
            }
        }
    }
    anchors.sort();
    anchors
}

fn save_envelope(path: &std::path::Path, envelope: &NativeSaveEnvelope) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let root = path.parent().unwrap_or_else(|| std::path::Path::new("."));
    CharacterRepository::new(root)
        .with_live_path(path)
        .save(envelope)
        .with_context(|| format!("failed to write {}", path.display()))?;
    Ok(())
}

/// Pair repeatable `--lane` classes with repeatable `--lane-hp` values.
fn build_lanes(
    classes: &[String],
    hit_points: &[i32],
    archetypes: &[String],
    substitutions: &[String],
    subclasses: &[String],
) -> Vec<LevelUpLane> {
    let non_empty = |values: &[String], index: usize| {
        values
            .get(index)
            .filter(|value| !value.trim().is_empty())
            .cloned()
    };
    classes
        .iter()
        .enumerate()
        .map(|(index, class_id)| LevelUpLane {
            class_id: class_id.clone(),
            hp_gained: hit_points.get(index).copied(),
            archetype: non_empty(archetypes, index),
            substitution_level: non_empty(substitutions, index),
            subclass: non_empty(subclasses, index),
        })
        .collect()
}

fn parse_pairs(values: &[String]) -> Result<BTreeMap<String, i32>> {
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

fn parse_skill_pairs(values: &[String]) -> Result<BTreeMap<String, f64>> {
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

fn parse_key_value_pairs(values: &[String]) -> Result<Vec<(String, String)>> {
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

fn parse_spell_arg(value: &str) -> Result<CreateSpell> {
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

/// Restore the default `SIGPIPE` behaviour on Unix so that piping output into
/// e.g. `head` terminates quietly instead of panicking on a failed `println!`.
#[cfg(unix)]
fn reset_sigpipe() {
    // SAFETY: `signal` with `SIG_DFL` is async-signal-safe and has no Rust-level
    // invariants; it only restores the process default for `SIGPIPE`.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
}

#[cfg(not(unix))]
fn reset_sigpipe() {}

fn main() -> Result<()> {
    reset_sigpipe();
    let cli = Cli::parse();
    match cli.command {
        Command::Demo => {
            eprintln!(
                "[demo] rendering built-in Gestalt Demo with the 2-class demo engine (Fighter/Wizard only)"
            );
            let engine = demo_engine();
            let snapshot = engine.evaluate(&demo_draft());
            print!("{}", render_text(&snapshot));
        }
        Command::Transpile { pcc, out } => {
            let loaded = pcgen_import::load_pcc(&pcc)
                .with_context(|| format!("failed to import {}", pcc.display()))?;
            let patched = pcgen_import::apply_record_patches(&loaded.records);
            let (pack, _) =
                compile_pcc(&pcc).with_context(|| format!("failed to import {}", pcc.display()))?;
            let manifest =
                pcgen_transpile::write_pack(&out, &pack, &patched, &pcc.display().to_string())
                    .with_context(|| format!("failed to write pack to {}", out.display()))?;
            println!(
                "wrote pack `{}` to {} (format {})",
                manifest.name,
                out.display(),
                manifest.format
            );
            for (kind, count) in &manifest.counts {
                println!("  {kind:12} {count}");
            }
        }
        Command::PackInfo { pack, json } => {
            let loaded = pcgen_transpile::read_pack(&pack)
                .with_context(|| format!("failed to load pack {}", pack.display()))?;
            let runtime = &loaded.pack;
            if json {
                let value = serde_json::json!({
                    "manifest": loaded.manifest,
                    "entities": runtime.entities.len(),
                    "classes": runtime.classes.len(),
                    "races": runtime.races.len(),
                    "spells": runtime.spells.len(),
                    "abilities": runtime.abilities.len(),
                    "equipment": runtime.equipment.len(),
                    "variants": runtime.variants.len(),
                    "warnings": loaded.warnings.len(),
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!(
                    "pack      {} (format {})",
                    loaded.manifest.name, loaded.manifest.format
                );
                println!("source    {}", loaded.manifest.source.entry);
                println!("entities  {}", runtime.entities.len());
                println!("classes   {}", runtime.classes.len());
                println!("races     {}", runtime.races.len());
                println!("spells    {}", runtime.spells.len());
                println!("abilities {}", runtime.abilities.len());
                println!("equipment {}", runtime.equipment.len());
                println!("variants  {}", runtime.variants.len());
                println!("warnings  {}", loaded.warnings.len());
            }
        }
        Command::ImportReport {
            pcc,
            json,
            histogram,
            top,
        } => {
            let (pack, report) = compile_pcc_cached(&pcc)
                .with_context(|| format!("failed to import {}", pcc.display()))?;
            if histogram {
                let limit = if top == 0 { usize::MAX } else { top };
                let coverage = &report.coverage;
                println!(
                    "Semantic completion: {:.1}%  (lowered {} / (lowered {} + pending {}))",
                    coverage.semantic_completion() * 100.0,
                    coverage.lowered_effects,
                    coverage.lowered_effects,
                    coverage.semantic_pending(),
                );

                println!(
                    "\nPending legacy tags ({} distinct, {} occurrences):",
                    coverage.legacy_pending_by_tag.len(),
                    coverage.legacy_pending()
                );
                for (tag, count) in top_counts(&coverage.legacy_pending_by_tag, limit) {
                    println!("  {count:>6}  {tag}");
                }

                println!(
                    "\nPending unsupported tags ({} distinct, {} occurrences):",
                    coverage.unsupported_pending_by_tag.len(),
                    coverage.unsupported_pending()
                );
                for (tag, count) in top_counts(&coverage.unsupported_pending_by_tag, limit) {
                    println!("  {count:>6}  {tag}");
                }

                println!(
                    "\nAllowlisted tags ({} distinct, {} occurrences):",
                    coverage.legacy_allowlisted_by_tag.len()
                        + coverage.unsupported_allowlisted_by_tag.len(),
                    coverage.legacy_allowlisted() + coverage.unsupported_allowlisted()
                );
                for (tag, count) in top_counts(&coverage.legacy_allowlisted_by_tag, limit) {
                    println!("  {count:>6}  {tag}");
                }
                for (tag, count) in top_counts(&coverage.unsupported_allowlisted_by_tag, limit) {
                    println!("  {count:>6}  {tag}  (unsupported)");
                }
            } else if json {
                let value = serde_json::json!({
                    "provenance": {
                        "rules_fingerprint": pack.header.rules_fingerprint,
                        "data_ref": pack.header.data_ref,
                        "game_mode": pack.header.game_mode,
                    },
                    "coverage": report.coverage,
                    "patch_operations": report.patch_operations,
                    "diagnostics": report.diagnostics,
                    "error_diagnostics": report.error_diagnostics,
                    "races": pack.races.len(),
                    "classes": pack.classes.len(),
                    "skills": pack.skills.len(),
                    "spells": pack.spells.len(),
                    "equipment": pack.equipment.len(),
                    "equipment_modifiers": pack.equipment_modifiers.len(),
                    "deities": pack.deities.len(),
                    "domains": pack.domains.len(),
                    "variants": pack.variants.len(),
                    "kits": pack.kits.len(),
                    "templates": pack.templates.len(),
                    "abilities": pack.abilities.len(),
                    "ability_categories": pack.ability_categories.len(),
                    "creature_trait_records": pack.creature_trait_records.len(),
                    "companion_mods": pack
                        .companion_mods
                        .values()
                        .map(|rows| rows.len())
                        .sum::<usize>(),
                    "sizes": pack.sizes.len(),
                    "stats": pack.stats.len(),
                    "alignments": pack.alignments.len(),
                    "spell_effects": report.spell_effects,
                    "psionic_effects": report.psionic_effects,
                    "progressions": pack.progressions.len(),
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("Rules fingerprint:   {}", pack.header.rules_fingerprint);
                if let Some(data_ref) = &pack.header.data_ref {
                    println!("Data ref:            {data_ref}");
                }
                println!("Entities:            {}", report.coverage.entities);
                println!("Lowered effects:     {}", report.coverage.lowered_effects);
                println!("Legacy tags:         {}", report.coverage.legacy_tags);
                println!("Unsupported tags:    {}", report.coverage.unsupported_tags);
                println!("Tag occurrences:     {}", report.coverage.tag_occurrences);
                println!(
                    "Known tag occurrences: {}",
                    report.coverage.known_tag_occurrences
                );
                println!("Pack entities:       {}", pack.entities.len());
                println!("Races:               {}", pack.races.len());
                println!("Classes:             {}", pack.classes.len());
                println!("Skills:              {}", pack.skills.len());
                println!("Spells:              {}", pack.spells.len());
                println!("Equipment:           {}", pack.equipment.len());
                println!("Equipment modifiers: {}", pack.equipment_modifiers.len());
                println!("Deities:             {}", pack.deities.len());
                println!("Domains:             {}", pack.domains.len());
                println!("Variants:            {}", pack.variants.len());
                println!("Progressions:        {}", pack.progressions.len());
                println!();
                for (category, coverage) in &report.coverage.by_category {
                    println!(
                        "  {category:<16} entities={:<6} tags={:<6} known={:<6} legacy={:<6}",
                        coverage.entities,
                        coverage.tag_occurrences,
                        coverage.known_tag_occurrences,
                        coverage.legacy_tags
                    );
                }
            }
        }
        Command::ListVariants {
            pcc,
            search,
            class_id,
            format,
        } => {
            let (pack, _) = compile_pcc_cached(&pcc)
                .with_context(|| format!("failed to import {}", pcc.display()))?;
            let needle = search.as_deref().map(str::to_lowercase);
            let matches: Vec<_> = pack
                .variants
                .values()
                .filter(|variant| {
                    if let Some(needle) = &needle {
                        if !variant.id.to_lowercase().contains(needle)
                            && !variant.name.to_lowercase().contains(needle)
                        {
                            return false;
                        }
                    }
                    if let Some(class_id) = &class_id {
                        if !variant
                            .applies_to
                            .as_deref()
                            .is_some_and(|applies| applies.eq_ignore_ascii_case(class_id))
                        {
                            return false;
                        }
                    }
                    true
                })
                .collect();

            // Resolve each `REPLACES` target against the anchors the pack
            // actually exposes.  This is the check that catches a variant which
            // parses fine but silently removes nothing.
            //
            // Anchors come from two sources:
            //   * the lowered pack (class level-ability rows and progressions,
            //     e.g. `Fighter ~ Bonus Feats`);
            //   * the raw records *before* `.MOD` merging, because PCGen
            //     attaches extra replaceable sub-features that way — the Bard's
            //     Bardic Music sub-abilities carry `TYPE.BardInspire*` on an
            //     `ABILITY:` tag of a `...Bardic Music.MOD` record, and those
            //     tags do not survive into the pack.
            // Raw `ABILITY:` tags only matter as anchors when they carry a
            // `TYPE.` guard, which is how PCGen marks a feature replaceable.
            let raw_anchor_lines: Vec<String> = {
                let records = pcgen_import::load_pcc(&pcc)
                    .map(|loaded| pcgen_import::apply_record_patches(&loaded.records))
                    .unwrap_or_default();
                records
                    .iter()
                    .flat_map(|record| {
                        record
                            .tags
                            .iter()
                            .filter(|tag| {
                                tag.name.eq_ignore_ascii_case("ABILITY")
                                    || tag.name.eq_ignore_ascii_case("AUTO")
                            })
                            .map(|tag| tag.value.clone())
                    })
                    // Keep only guarded lines: an unguarded `ABILITY:` is not
                    // an anchor, and its trailing predicate fragments were
                    // leaking into the anchor list as noise.
                    .filter(|value| {
                        value.contains("CATEGORY=ACF,TYPE.") || value.contains("TYPE.Archetype")
                    })
                    .collect()
            };
            let mut features_cache: std::collections::HashMap<String, Vec<String>> =
                std::collections::HashMap::new();
            let mut resolve = |variant: &pcgen_core::VariantDefinition| {
                let features = variant
                    .applies_to
                    .as_deref()
                    .map(|class_id| {
                        features_cache
                            .entry(class_id.to_ascii_lowercase())
                            .or_insert_with(|| {
                                let mut lines = Vec::new();
                                for key in [class_id.to_string(), format!("CLASS:{class_id}")] {
                                    if let Some(class) = pack.classes.get(&key) {
                                        // The grants live here and nowhere else;
                                        // the progression used to carry a copy.
                                        lines.extend(
                                            class
                                                .level_abilities
                                                .values()
                                                .flatten()
                                                .map(|grant| grant.render()),
                                        );
                                    }
                                }
                                // Anchors that only exist as raw `ABILITY:` tags
                                // (Bardic Music sub-features and friends).
                                lines.extend(raw_anchor_lines.iter().cloned());
                                lines
                            })
                            .clone()
                    })
                    .unwrap_or_default();
                let anchors =
                    available_anchors(&features, variant.applies_to.as_deref().unwrap_or_default());
                let targets = variant
                    .replace_targets()
                    .into_iter()
                    .map(|target| {
                        let resolved = features
                            .iter()
                            .any(|line| target.matches_feature_line(line));
                        let label = match &target {
                            pcgen_core::ReplaceTarget::TypeTag(tag) => format!("TYPE={tag}"),
                            pcgen_core::ReplaceTarget::Name(name) => name.clone(),
                        };
                        // Distinguish "this dataset never opened that anchor"
                        // from "an anchor exists that is nearly this name".
                        // The 3.5e supplement and the RSRD genuinely disagree
                        // on some spellings (`WizardBonusFeats` vs
                        // `WizardBonusFeat`), and lumping both under
                        // "unresolved" hides which is which.
                        let status = if resolved { "resolved" } else { "missing" };
                        (label, status)
                    })
                    .collect::<Vec<_>>();
                (targets, anchors)
            };

            match format {
                TextOrJsonFormat::Json => {
                    let rows: Vec<serde_json::Value> = matches
                        .iter()
                        .map(|variant| {
                            let (targets, anchors) = resolve(variant);
                            serde_json::json!({
                                "id": variant.id,
                                "name": variant.name,
                                "applies_to": variant.applies_to,
                                "replaces": variant.replaces,
                                "grants": variant.grants,
                                "grant_entries": variant
                                    .grant_entries()
                                    .iter()
                                    .map(|grant| serde_json::json!({
                                        "name": grant.name,
                                        "level": grant.level,
                                        "class_id": grant.class_id,
                                    }))
                                    .collect::<Vec<_>>(),
                                "class_skills": variant.class_skills,
                                "replace_targets": targets
                                    .iter()
                                    .map(|(label, status)| serde_json::json!({
                                        "target": label,
                                        "resolved": *status == "resolved",
                                    }))
                                    .collect::<Vec<_>>(),
                                "all_targets_resolved": targets
                                    .iter()
                                    .all(|(_, status)| *status == "resolved"),
                                // When something missed, show what the class does
                                // offer so the difference is inspectable.
                                "available_anchors": if targets
                                    .iter()
                                    .any(|(_, status)| *status != "resolved")
                                {
                                    serde_json::Value::Array(
                                        anchors
                                            .iter()
                                            .cloned()
                                            .map(serde_json::Value::String)
                                            .collect(),
                                    )
                                } else {
                                    serde_json::Value::Null
                                },
                            })
                        })
                        .collect();
                    println!("{}", serde_json::to_string_pretty(&rows)?);
                }
                TextOrJsonFormat::Text => {
                    println!("variants: {}", matches.len());
                    for variant in matches {
                        let (targets, anchors) = resolve(variant);
                        let missing: Vec<&String> = targets
                            .iter()
                            .filter(|(_, status)| *status != "resolved")
                            .map(|(label, _)| label)
                            .collect();
                        let status = if missing.is_empty() {
                            "ok".to_string()
                        } else {
                            // Say what the class does offer, rather than guessing
                            // which anchor was meant: the supplement and the RSRD
                            // disagree on some spellings, and a bare "unresolved"
                            // hides whether that is the case.
                            format!(
                                "MISSING({}) [class offers: {}]",
                                missing
                                    .iter()
                                    .map(|label| label.as_str())
                                    .collect::<Vec<_>>()
                                    .join(", "),
                                anchors.join(" ")
                            )
                        };
                        println!(
                            "{}\t{}\tapplies_to={}\treplaces={}\tgrants={}\t{}",
                            variant.id,
                            variant.name,
                            variant.applies_to.as_deref().unwrap_or("-"),
                            variant.replaces.len(),
                            // Show each grant with the level it is gained at, so an
                            // ungated grant (level 1) is visible at a glance.
                            variant
                                .grant_entries()
                                .iter()
                                .map(|grant| match grant.level {
                                    Some(level) => format!("{}@{}", grant.name, level),
                                    None => format!("{}@1", grant.name),
                                })
                                .collect::<Vec<_>>()
                                .join(","),
                            status
                        );
                    }
                }
            }
        }
        Command::ListTemplates {
            pcc,
            search,
            type_tags,
            with_details,
            format,
        } => {
            let (pack, _) = compile_pcc_cached(&pcc)
                .with_context(|| format!("failed to import {}", pcc.display()))?;
            let needle = search.as_deref().map(str::to_lowercase);
            let type_filters: Vec<String> =
                type_tags.iter().map(|tag| tag.to_lowercase()).collect();
            let matches: Vec<_> = pack
                .templates
                .values()
                .filter(|template| {
                    if let Some(needle) = &needle {
                        if !template.id.to_lowercase().contains(needle)
                            && !template.name.to_lowercase().contains(needle)
                        {
                            return false;
                        }
                    }
                    if !type_filters.is_empty()
                        && !template.type_tags.iter().any(|tag| {
                            type_filters
                                .iter()
                                .any(|filter| tag.eq_ignore_ascii_case(filter))
                        })
                    {
                        return false;
                    }
                    true
                })
                .collect();
            match format {
                TextOrJsonFormat::Json => {
                    let rows: Vec<serde_json::Value> = matches
                        .iter()
                        .map(|template| {
                            serde_json::json!({
                                "id": template.id,
                                "name": template.name,
                                "type_tags": template.type_tags,
                                "hit_die_override": template.hit_die_override,
                                "add_levels": template.add_levels,
                                "challenge_rating": template.traits.challenge_rating,
                                "damage_reduction": template.traits.damage_reduction,
                                "spell_resistance": template.traits.spell_resistance,
                                "stat_minimums": template.stat_minimums,
                            })
                        })
                        .collect();
                    println!("{}", serde_json::to_string_pretty(&rows)?);
                }
                TextOrJsonFormat::Text => {
                    println!("templates: {}", matches.len());
                    for template in matches {
                        if !with_details {
                            println!("{}\t{}", template.id, template.name);
                            continue;
                        }
                        let mut details = Vec::new();
                        if let Some(hit_die) = &template.hit_die_override {
                            details.push(format!("hitdie={hit_die}"));
                        }
                        if let Some(cr) = &template.traits.challenge_rating {
                            details.push(format!("cr={cr}"));
                        }
                        if !template.add_levels.is_empty() {
                            let levels = template
                                .add_levels
                                .iter()
                                .map(|(class, count)| format!("{class}+{count}"))
                                .collect::<Vec<_>>()
                                .join(",");
                            details.push(format!("addlevel={levels}"));
                        }
                        if !template.type_tags.is_empty() {
                            details.push(format!("tags={}", template.type_tags.join(",")));
                        }
                        if details.is_empty() {
                            println!("{}\t{}", template.id, template.name);
                        } else {
                            println!("{}\t{}\t{}", template.id, template.name, details.join(" "));
                        }
                    }
                }
            }
        }
        Command::ParsePcg { pcg, format } => {
            let draft = parse_pcg_draft_file(&pcg)
                .with_context(|| format!("failed to read {}", pcg.display()))?;
            match format {
                TextOrJsonFormat::Text => println!("{:#?}", draft),
                TextOrJsonFormat::Json => println!("{}", serde_json::to_string_pretty(&draft)?),
            }
        }
        Command::Recalculate {
            rules,
            pcg,
            summary,
            format,
        } => {
            let draft = parse_pcg_draft_file(&pcg)
                .with_context(|| format!("failed to read {}", pcg.display()))?;
            let (_, pack) =
                load_pack_from_args(rules.pcc.as_deref(), rules.rule_profile.as_deref(), false)?;
            let snapshot = Engine::new(pack).evaluate(&draft_from_pcg(draft));
            let output_format = OutputFormat::from(format);
            if summary && output_format == OutputFormat::Text {
                print!("{}", render_text(&snapshot));
            } else {
                print!("{}", render(&snapshot, output_format)?);
            }
        }
        Command::Export { pcg, rules, format } => {
            let draft = parse_pcg_draft_file(&pcg)
                .with_context(|| format!("failed to read {}", pcg.display()))?;
            let engine = resolve_evaluation_engine(&rules)?;
            let snapshot = engine.evaluate(&draft_from_pcg(draft));
            let output_format = OutputFormat::from(format);
            print!("{}", render(&snapshot, output_format)?);
        }
        Command::EvaluatePcg { pcg, rules, format } => {
            let draft = parse_pcg_draft_file(&pcg)
                .with_context(|| format!("failed to read {}", pcg.display()))?;
            let engine = resolve_evaluation_engine(&rules)?;
            let snapshot = engine.evaluate(&draft_from_pcg(draft));
            match format {
                TextOrJsonFormat::Json => println!("{}", render_json(&snapshot)?),
                TextOrJsonFormat::Text => print!("{}", render_text(&snapshot)),
            }
        }
        Command::Evaluate {
            draft,
            rules,
            format,
        } => {
            let text = std::fs::read_to_string(&draft)
                .with_context(|| format!("failed to read {}", draft.display()))?;
            let draft: CharacterDraft = serde_json::from_str(&text)
                .with_context(|| format!("failed to parse {}", draft.display()))?;
            let engine = resolve_evaluation_engine(&rules)?;
            let snapshot = engine.evaluate(&draft);
            match format {
                TextOrJsonFormat::Json => println!("{}", render_json(&snapshot)?),
                TextOrJsonFormat::Text => print!("{}", render_text(&snapshot)),
            }
        }
        Command::Create {
            rules,
            name,
            race,
            class_id,
            level,
            alignment,
            templates,
            stats,
            point_buy,
            skills,
            abilities,
            spells,
            equipment,
            equipment_budget,
            starting_gold,
            deity,
            domains,
            format,
            out,
        } => {
            let parsed_stats = parse_pairs(&stats)?;
            let parsed_skills = parse_skill_pairs(&skills)?;
            let parsed_abilities = parse_key_value_pairs(&abilities)?;
            let (source_path, pack) =
                load_pack_from_args(rules.pcc.as_deref(), rules.rule_profile.as_deref(), false)?;
            let class_gold = starting_gold.then(|| starting_gold_for_class(&class_id));
            let request = CreateRequest {
                id: String::new(),
                name,
                race,
                class_id,
                level,
                alignment,
                campaign: source_path.display().to_string(),
                stats: parsed_stats,
                point_buy_budget: point_buy,
                skills: parsed_skills,
                abilities: parsed_abilities,
                spells,
                equipment,
                equipment_budget: equipment_budget.or(class_gold),
                advancement: Vec::new(),
                templates,
                deity,
                domains,
            };
            let engine = Engine::new(pack);
            let draft = create_draft_with_engine(&engine, &request)?;
            if let Some(path) = out {
                let envelope = NativeSaveEnvelope::new(
                    draft,
                    engine.pack().header.rules_fingerprint.clone(),
                    engine.pack().header.data_ref.clone(),
                )
                .with_pcc(Some(source_path.display().to_string()));
                save_envelope(&path, &envelope)?;
                println!("{}", path.display());
            } else {
                let snapshot = engine.evaluate(&draft);
                let output_format = OutputFormat::from(format);
                print!("{}", render(&snapshot, output_format)?);
            }
        }
        Command::LevelUp {
            draft,
            rules,
            class_id,
            hp,
            skills,
            abilities,
            spells,
            templates,
            replace_templates,
            archetype,
            substitution_level,
            subclass,
            lanes,
            lane_hp,
            lane_archetype,
            lane_substitution,
            lane_subclass,
            preview,
            out,
        } => {
            let parsed_skills = parse_skill_pairs(&skills)?;
            let parsed_abilities = parse_key_value_pairs(&abilities)?;
            let text = std::fs::read_to_string(&draft)
                .with_context(|| format!("failed to read {}", draft.display()))?;
            let mut envelope: NativeSaveEnvelope = serde_json::from_str(&text)
                .with_context(|| format!("failed to parse {}", draft.display()))?;
            if envelope.schema != pcgen_builder::SAVE_SCHEMA {
                bail!(
                    "{}: unsupported save schema {} (supported: {})",
                    draft.display(),
                    envelope.schema,
                    pcgen_builder::SAVE_SCHEMA
                );
            }
            envelope
                .character
                .refresh_build_projection()
                .map_err(|error| anyhow::anyhow!("invalid build history: {error}"))?;
            let (source_path, pack) =
                load_pack_from_args(rules.pcc.as_deref(), rules.rule_profile.as_deref(), false)?;
            let request = LevelUpRequest {
                class_id,
                hp_gained: hp,
                skills: parsed_skills,
                abilities: parsed_abilities,
                spells,
                templates,
                replace_templates,
                archetype,
                substitution_level,
                subclass,
                lanes: build_lanes(
                    &lanes,
                    &lane_hp,
                    &lane_archetype,
                    &lane_substitution,
                    &lane_subclass,
                ),
            };
            if preview {
                let engine = Engine::new(pack);
                let before = engine.evaluate(&envelope.character);
                let preview_draft =
                    preview_level_up(engine.pack(), &envelope.character, &request, None)?;
                let after = engine.evaluate(&preview_draft);
                println!("{}", render_json(&after)?);
                eprintln!(
                    "delta: level {:+}  hp {:+}  bab {:+}  ac {:+}",
                    after.total_level as i64 - before.total_level as i64,
                    after.hit_points - before.hit_points,
                    after.base_attack_bonus - before.base_attack_bonus,
                    after.armor_class - before.armor_class
                );
                return Ok(());
            }
            level_up_draft(&pack, &mut envelope.character, &request)?;
            envelope.pcc = Some(source_path.display().to_string());
            envelope.rules_fingerprint = pack.header.rules_fingerprint.clone();
            envelope.data_ref = pack.header.data_ref.clone();
            if let Some(path) = out {
                save_envelope(&path, &envelope)?;
                println!("{}", path.display());
            } else {
                println!("{}", serde_json::to_string_pretty(&envelope)?);
            }
        }
        Command::Undo { draft, dry_run } => {
            let text = std::fs::read_to_string(&draft)
                .with_context(|| format!("failed to read {}", draft.display()))?;
            let envelope: NativeSaveEnvelope = serde_json::from_str(&text)
                .with_context(|| format!("failed to parse {}", draft.display()))?;
            let repository = CharacterRepository::new(
                draft.parent().unwrap_or_else(|| std::path::Path::new(".")),
            )
            .with_live_path(&draft);
            let id = envelope.character.id.clone();
            if !repository.can_undo(&id)? {
                bail!("no previous version for character: {id}");
            }
            if dry_run {
                let preview = repository.peek_undo(&id)?;
                println!("{}", serde_json::to_string_pretty(&preview)?);
            } else {
                let restored = repository.undo(&id)?;
                let remaining = repository.history_depth(&id).unwrap_or(0);
                println!(
                    "restored {} to level {} ({} more step(s) available)",
                    restored.character.name,
                    restored.character.total_level(),
                    remaining
                );
            }
        }
        Command::Redo { draft, dry_run } => {
            let text = std::fs::read_to_string(&draft)
                .with_context(|| format!("failed to read {}", draft.display()))?;
            let envelope: NativeSaveEnvelope = serde_json::from_str(&text)
                .with_context(|| format!("failed to parse {}", draft.display()))?;
            let repository = CharacterRepository::new(
                draft.parent().unwrap_or_else(|| std::path::Path::new(".")),
            )
            .with_live_path(&draft);
            let id = envelope.character.id.clone();
            if !repository.can_redo(&id)? {
                bail!("nothing to redo for character: {id}");
            }
            if dry_run {
                let preview = repository.peek_redo(&id)?;
                println!("{}", serde_json::to_string_pretty(&preview)?);
            } else {
                let reapplied = repository.redo(&id)?;
                let remaining = repository.redo_depth(&id).unwrap_or(0);
                println!(
                    "re-applied {} at level {} ({} more redo step(s) available)",
                    reapplied.character.name,
                    reapplied.character.total_level(),
                    remaining
                );
            }
        }
        Command::History { draft, format } => {
            let text = std::fs::read_to_string(&draft)
                .with_context(|| format!("failed to read {}", draft.display()))?;
            let envelope: NativeSaveEnvelope = serde_json::from_str(&text)
                .with_context(|| format!("failed to parse {}", draft.display()))?;
            let repository = CharacterRepository::new(
                draft.parent().unwrap_or_else(|| std::path::Path::new(".")),
            )
            .with_live_path(&draft);
            let id = envelope.character.id.clone();
            let versions = repository.history(&id)?;
            match format {
                TextOrJsonFormat::Json => {
                    println!("{}", serde_json::to_string_pretty(&versions)?);
                }
                TextOrJsonFormat::Text => {
                    println!(
                        "{}: {} revision(s) (undo {}, redo {})",
                        id,
                        versions.len(),
                        repository.history_depth(&id)?,
                        repository.redo_depth(&id)?
                    );
                    for version in &versions {
                        let summary = &version.summary;
                        let mut delta = Vec::new();
                        if summary.level_delta != 0 {
                            delta.push(format!("level {:+}", summary.level_delta));
                        }
                        if !summary.classes_removed.is_empty() {
                            delta.push(format!("-class {}", summary.classes_removed.join(",")));
                        }
                        if !summary.classes_added.is_empty() {
                            delta.push(format!("+class {}", summary.classes_added.join(",")));
                        }
                        if !summary.abilities_added.is_empty() {
                            delta.push(format!("+ability {}", summary.abilities_added.join("; ")));
                        }
                        if !summary.abilities_removed.is_empty() {
                            delta
                                .push(format!("-ability {}", summary.abilities_removed.join("; ")));
                        }
                        let delta = if delta.is_empty() {
                            String::new()
                        } else {
                            format!("  [{}]", delta.join(" "))
                        };
                        println!(
                            "  #{:<3} L{:<3} {:<5} {}{}",
                            version.index, version.total_level, version.stack, version.name, delta
                        );
                    }
                }
            }
        }
        Command::ExportAll { dir, out } => {
            let repository = CharacterRepository::new(&dir);
            let summaries = repository.list()?;
            let mut characters = Vec::new();
            for summary in &summaries {
                characters.push(repository.load(&summary.id)?);
            }
            let bundle = serde_json::json!({
                "schema": pcgen_builder::SAVE_SCHEMA,
                "application_version": pcgen_builder::APPLICATION_VERSION,
                "characters": characters,
            });
            let text = serde_json::to_string_pretty(&bundle)?;
            match out {
                Some(path) => {
                    if let Some(parent) = path.parent() {
                        std::fs::create_dir_all(parent)
                            .with_context(|| format!("failed to create {}", parent.display()))?;
                    }
                    std::fs::write(&path, text)
                        .with_context(|| format!("failed to write {}", path.display()))?;
                    println!(
                        "exported {} character(s) to {}",
                        characters.len(),
                        path.display()
                    );
                }
                None => println!("{text}"),
            }
        }
        Command::ImportBundle {
            bundle,
            dir,
            pcc,
            rule_profile,
            list_groups,
        } => {
            let text = std::fs::read_to_string(&bundle)
                .with_context(|| format!("failed to read {}", bundle.display()))?;
            let value: serde_json::Value = serde_json::from_str(&text)
                .with_context(|| format!("failed to parse {}", bundle.display()))?;
            let characters = value
                .get("characters")
                .and_then(|value| value.as_array())
                .with_context(|| "bundle has no `characters` array".to_string())?;
            let repository = CharacterRepository::new(&dir);
            let mut imported = 0usize;
            let mut envelopes = Vec::new();
            for character in characters {
                let envelope: NativeSaveEnvelope = serde_json::from_value(character.clone())
                    .with_context(|| {
                        format!("failed to parse a character in {}", bundle.display())
                    })?;
                envelopes.push(envelope);
            }
            if list_groups {
                for (fingerprint, ids) in pcgen_builder::group_by_fingerprint(&envelopes) {
                    println!("{fingerprint}: {}", ids.join(", "));
                }
                return Ok(());
            }
            if pcc.is_some() || rule_profile.is_some() {
                let (_, pack) =
                    load_pack_from_args(pcc.as_deref(), rule_profile.as_deref(), false)?;
                let before = envelopes.len();
                envelopes =
                    pcgen_builder::filter_by_fingerprint(envelopes, &pack.header.rules_fingerprint);
                println!(
                    "fingerprint filter kept {} of {} character(s)",
                    envelopes.len(),
                    before
                );
            }
            let report = pcgen_builder::validate_bundle(&envelopes);
            for warning in report.warnings() {
                eprintln!("warning: {warning}");
            }
            if !report.is_compatible() {
                bail!(
                    "bundle contains incompatible save schema for character(s): {}",
                    report.unsupported.join(", ")
                );
            }
            for envelope in &envelopes {
                repository.save(envelope)?;
                imported += 1;
            }
            println!("imported {imported} character(s) into {}", dir.display());
        }
        Command::Delete {
            dir,
            ids,
            all,
            dry_run,
        } => {
            let repository = CharacterRepository::new(&dir);
            let targets: Vec<String> = if all {
                repository
                    .list()?
                    .into_iter()
                    .map(|summary| summary.id)
                    .collect()
            } else {
                ids
            };
            if targets.is_empty() {
                bail!("nothing to delete: pass --id <id> or --all");
            }
            let mut deleted = 0usize;
            for id in &targets {
                if dry_run {
                    println!("would delete {id}");
                    continue;
                }
                match repository.delete(id) {
                    Ok(()) => {
                        deleted += 1;
                        println!("deleted {id}");
                    }
                    Err(pcgen_builder::BuilderError::NotFound(_)) => {
                        eprintln!("warning: no such character: {id}");
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            if dry_run {
                println!("{} character(s) would be deleted", targets.len());
            } else {
                println!("deleted {deleted} character(s)");
            }
        }
    }
    Ok(())
}

fn top_counts(
    histogram: &std::collections::BTreeMap<String, usize>,
    limit: usize,
) -> Vec<(&str, usize)> {
    let mut entries: Vec<(&str, usize)> = histogram
        .iter()
        .map(|(tag, count)| (tag.as_str(), *count))
        .collect();
    // Deterministic: sort by count desc, then tag name asc.
    entries.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    entries.truncate(limit);
    entries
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
            // Text-or-JSON subcommands also reject HTML/markdown formats.
            &["pcgen", "parse-pcg", "a.pcg", "--format", "html"],
            &["pcgen", "history", "hero.json", "--format", "markdown"],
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
        assert_eq!(
            OutputFormat::from(CliOutputFormat::Markdown),
            OutputFormat::Markdown
        );
        assert_eq!(
            OutputFormat::from(CliOutputFormat::Html),
            OutputFormat::Html
        );
        assert_eq!(OutputFormat::from(CliOutputFormat::Csv), OutputFormat::Csv);
        assert_eq!(
            OutputFormat::from(CliOutputFormat::Json),
            OutputFormat::Json
        );
        assert_eq!(
            OutputFormat::from(CliOutputFormat::Text),
            OutputFormat::Text
        );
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
        let Command::Create { spells, .. } = ok.command else {
            panic!("expected Create");
        };
        assert_eq!(spells.len(), 2);
        assert_eq!(spells[0].name, "Fireball");
        assert_eq!(spells[0].level, 3);
        assert_eq!(spells[1].name, "Detect Magic");
        assert_eq!(spells[1].level, 0);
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
        let Command::Recalculate { rules, .. } = recalc.command else {
            panic!("expected Recalculate");
        };
        assert!(rules.pcc.is_none());
        assert!(rules.rule_profile.is_none());
    }

    #[test]
    fn rule_source_resolution_errors_explicitly_when_profile_missing_without_demo_fallback() {
        // Use a synthetic root outside the workspace tree (`cargo-safe.sh` points `TMPDIR`
        // inside `.cache/tmp`, whose ancestors include the repository root).
        let empty = Path::new("/nonexistent-pcgen-cli-root/subdir");
        let fake_exe = empty.join("bin").join("pcgen");

        let err_with_demo = resolve_rule_source_path_with_env(
            None,
            None,
            None,
            None,
            Some(empty),
            Some(&fake_exe),
            true,
        )
        .expect_err("missing default profile must return error");
        let msg = err_with_demo.to_string();
        assert!(msg.contains(DEFAULT_RULE_PROFILE_REL), "msg={msg}");
        assert!(msg.contains("--rule-profile"), "msg={msg}");
        assert!(msg.contains("--pcc"), "msg={msg}");
        assert!(msg.contains("--demo"), "msg={msg}");

        let err_no_demo = resolve_rule_source_path_with_env(
            None,
            None,
            None,
            None,
            Some(empty),
            Some(&fake_exe),
            false,
        )
        .expect_err("missing default profile must return error");
        let msg_no_demo = err_no_demo.to_string();
        assert!(
            msg_no_demo.contains(DEFAULT_RULE_PROFILE_REL),
            "msg={msg_no_demo}"
        );
        assert!(!msg_no_demo.contains("--demo"), "msg={msg_no_demo}");

        // Explicit PCGEN_DATA_ROOT must NOT silently escape to cwd/exe ancestors.
        let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let err_data_root = resolve_rule_source_path_with_env(
            None,
            None,
            None,
            Some(empty),
            Some(&workspace_root),
            Some(&workspace_root.join("target/debug/pcgen")),
            true,
        )
        .expect_err("explicit empty PCGEN_DATA_ROOT must fail instead of falling back");
        assert!(
            err_data_root.to_string().contains("PCGEN_DATA_ROOT"),
            "err={err_data_root}"
        );

        // Named slugs resolve cleanly against the workspace root.
        for slug in ["wotc_official", "wotc_canonical_35e", "bahamut_inclusive"] {
            let resolved = resolve_rule_source_path_with_env(
                None,
                Some(slug),
                None,
                Some(&workspace_root),
                None,
                None,
                true,
            )
            .unwrap_or_else(|err| panic!("expected {slug} to resolve: {err}"));
            assert!(resolved.is_file(), "expected file {}", resolved.display());
        }

        // Unknown slug produces an actionable error listing built-in profiles.
        let unknown_err = resolve_rule_source_path_with_env(
            None,
            Some("no_such_profile"),
            None,
            Some(&workspace_root),
            None,
            None,
            true,
        )
        .expect_err("unknown profile must fail");
        let unknown_msg = unknown_err.to_string();
        assert!(
            unknown_msg.contains("wotc_official") && unknown_msg.contains("no_such_profile"),
            "msg={unknown_msg}"
        );
    }
}
