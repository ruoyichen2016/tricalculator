use crate::args::{EvalRuleSourceArgs, PackSourceArgs};
use anyhow::{bail, Context, Result};
use pcgen_core::coords::LensId;
use pcgen_core::rule_lens::RuleLens;
use pcgen_core::{
    AdvancementFrame, AdvancementLane, AttackProgression, ClassDefinition, CompiledRulePack,
    RaceDefinition, SaveProgression,
};
use pcgen_engine_core::{CharacterDraft, ClassProgress, Engine};
use pcgen_import::books::extension_loader::{
    load_extension_pack, mount_extension_pack, resolve_extension_dir,
};
use pcgen_import::{default_cache_dir, load_or_compile_rule_source, lower_records};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) const DEFAULT_RULE_PROFILE_REL: &str = "data/profiles/wotc_official.toml";

fn named_rule_profile_rel(slug: &str) -> Option<&'static str> {
    match slug.trim().to_ascii_lowercase().as_str() {
        "wotc_official" => Some(DEFAULT_RULE_PROFILE_REL),
        "wotc_canonical_35e" => Some("data/profiles/wotc_canonical_35e.toml"),
        "bahamut_inclusive" => Some("data/profiles/bahamut_inclusive.toml"),
        "pf1_core" => Some("data/profiles/pf1_core.toml"),
        "pf1_unchained" => Some("data/profiles/pf1_unchained.toml"),
        "pf35_hybrid" => Some("data/profiles/pf35_hybrid.toml"),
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

fn collect_extension_search_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(env_root) = non_empty_env("PCGEN_DATA_ROOT") {
        roots.push(PathBuf::from(env_root));
    }
    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(6) {
            if !roots.iter().any(|existing| existing == ancestor) {
                roots.push(ancestor.to_path_buf());
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(6) {
            if !roots.iter().any(|existing| existing == ancestor) {
                roots.push(ancestor.to_path_buf());
            }
        }
    }
    roots
}

/// Mount opt-in `--extension <dir|id>` packs onto `pack` and optionally activate `--lens <id>`.
pub(crate) fn mount_extensions_and_lens(
    pack: &mut CompiledRulePack,
    extensions: &[String],
    lens: Option<&str>,
) -> Result<()> {
    let roots = collect_extension_search_roots();
    let root_refs: Vec<&Path> = roots.iter().map(PathBuf::as_path).collect();
    for spec in extensions {
        let dir = resolve_extension_dir(spec, &root_refs)
            .map_err(|err| anyhow::anyhow!("{err}"))
            .with_context(|| format!("failed to locate extension `{spec}`"))?;
        let loaded = load_extension_pack(&dir)
            .map_err(|err| anyhow::anyhow!("{err}"))
            .with_context(|| format!("failed to load extension from `{}`", dir.display()))?;
        mount_extension_pack(pack, &loaded)
            .map_err(|err| anyhow::anyhow!("{err}"))
            .with_context(|| format!("failed to mount extension `{}`", loaded.manifest.pack_id))?;
    }
    if let Some(raw_lens) = lens.map(str::trim).filter(|s| !s.is_empty()) {
        let lens_id = LensId::new(raw_lens);
        if !pack.rule_lenses.contains_key(&lens_id) {
            if pack.rule_lenses.is_empty() {
                bail!("unknown rule lens `{raw_lens}` (no rule lenses loaded in pack)");
            }
            let mut available: Vec<&str> = pack.rule_lenses.keys().map(LensId::as_str).collect();
            available.sort_unstable();
            bail!(
                "unknown rule lens `{raw_lens}` (available lenses: {})",
                available.join(", ")
            );
        }
        pack.default_lens_id = Some(lens_id);
    }
    Ok(())
}

pub(crate) fn load_pack_from_args(
    pcc: Option<&Path>,
    rule_profile: Option<&str>,
    allow_demo_hint: bool,
) -> Result<(PathBuf, CompiledRulePack)> {
    let source_path = resolve_rule_source_path(pcc, rule_profile, allow_demo_hint)?;
    let pack = load_rule_source(&source_path)?;
    Ok((source_path, pack))
}

pub(crate) fn load_pack_from_source_args(
    rules: &PackSourceArgs,
    allow_demo_hint: bool,
) -> Result<(PathBuf, CompiledRulePack)> {
    let (source_path, mut pack) = load_pack_from_args(
        rules.pcc.as_deref(),
        rules.rule_profile.as_deref(),
        allow_demo_hint,
    )?;
    mount_extensions_and_lens(&mut pack, &rules.extensions, rules.lens.as_deref())?;
    Ok((source_path, pack))
}

pub(crate) fn resolve_evaluation_engine(rules: &EvalRuleSourceArgs) -> Result<Engine> {
    if rules.demo {
        eprintln!(
            "[demo] evaluating with built-in 2-class demo engine (Fighter/Wizard only); \
pass `--rule-profile` or `--pcc` for full rules"
        );
        let base = demo_engine();
        if rules.extensions.is_empty() && rules.lens.is_none() {
            return Ok(base);
        }
        let mut pack = base.into_pack();
        mount_extensions_and_lens(&mut pack, &rules.extensions, rules.lens.as_deref())?;
        return Ok(Engine::new(pack));
    }
    let (_, mut pack) =
        load_pack_from_args(rules.pcc.as_deref(), rules.rule_profile.as_deref(), true)?;
    mount_extensions_and_lens(&mut pack, &rules.extensions, rules.lens.as_deref())?;
    Ok(Engine::new(pack))
}

/// Built-in 2-class demo engine (Fighter/Wizard only).
///
/// Strictly reserved for the explicit `pcgen demo` subcommand and explicit `--demo`
/// opt-in on evaluation/export commands — NEVER used as a silent fallback when a
/// real rule source is absent.
pub(crate) fn demo_engine() -> Engine {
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
    for lens in [
        RuleLens::dnd30(),
        RuleLens::dnd35(),
        RuleLens::pf1_core(),
        RuleLens::pf1_unchained(),
    ] {
        pack.rule_lenses.insert(lens.id.clone(), lens);
    }
    pack.default_lens_id = Some(LensId::new("dnd35"));
    Engine::new(pack).with_progressions(progressions)
}

pub(crate) fn demo_draft() -> CharacterDraft {
    CharacterDraft {
        id: "demo".to_string(),
        name: "Gestalt Demo".to_string(),
        race_id: "Human".to_string(),
        campaign: "3e".to_string(),
        alignment: "N".to_string(),
        gender: String::new(),
        character_type: pcgen_engine_core::default_character_type(),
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

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn demo_engine_evaluates_gestalt_demo_draft() {
        let snapshot = demo_engine().evaluate(&demo_draft());
        assert_eq!(snapshot.name, "Gestalt Demo");
        assert_eq!(snapshot.total_level, 1);
        assert_eq!(snapshot.base_attack_bonus, 1);
    }
}
