//! Integration tests for `pcgen_builder`'s repository locking, history stacks,
//! ID validation, bundle export/import, and atomic replacement recovery.

use pcgen_builder::{
    filter_by_fingerprint, group_by_fingerprint, sanitize_id, summary, validate_bundle,
    validate_bundle_fingerprint, BuilderError, CharacterRepository, NativeSaveEnvelope,
    APPLICATION_VERSION, SAVE_SCHEMA,
};
use pcgen_engine_core::CharacterDraft;
use pcgen_import::PcgClassLevel as DraftClassLevel;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const REPOSITORY_LOCK_FILE: &str = ".repository.lock";
const HELPER_TEST_NAME: &str = "integration_cross_process_lock_helper";

struct TempRootGuard(PathBuf);

impl TempRootGuard {
    fn new(label: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "pcgen-builder-it-{label}-{stamp}-{}-{seq}",
            std::process::id()
        ));
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRootGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct ChildGuard(Option<Child>);

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self(Some(child))
    }

    fn child_mut(&mut self) -> &mut Child {
        self.0.as_mut().expect("child already waited")
    }

    fn wait(mut self) -> ExitStatus {
        self.0
            .take()
            .expect("child already waited")
            .wait()
            .expect("wait on helper child")
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn sample_character(id: &str, name: &str, class_id: &str, level: u32) -> CharacterDraft {
    CharacterDraft {
        id: id.to_string(),
        name: name.to_string(),
        race_id: "Human".to_string(),
        advancement: pcgen_import::advancement_from_class_levels(&[DraftClassLevel {
            class_id: class_id.to_string(),
            level,
            hit_points_gained: 0,
            hit_points_by_level: Vec::new(),
            experience_gained: 0,
        }]),
        ..CharacterDraft::default()
    }
}

fn sample_envelope(
    id: &str,
    name: &str,
    class_id: &str,
    level: u32,
    fingerprint: &str,
) -> NativeSaveEnvelope {
    NativeSaveEnvelope::new(
        sample_character(id, name, class_id, level),
        fingerprint,
        Some("test-pack".to_string()),
    )
}

fn assert_lock_available(root: &Path) {
    let lock_path = root.join(REPOSITORY_LOCK_FILE);
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&lock_path)
        .expect("open repository lock file");
    file.try_lock()
        .expect("repository lock must be unlocked after operation completes");
    file.unlock().expect("unlock probe lock");
}

fn assert_no_temp_files(dir: &Path) {
    if !dir.exists() {
        return;
    }
    for entry in fs::read_dir(dir).expect("read directory") {
        let name = entry
            .expect("dir entry")
            .file_name()
            .to_string_lossy()
            .into_owned();
        assert!(
            !name.ends_with(".tmp"),
            "unexpected leftover temp file {name:?} in {}",
            dir.display()
        );
    }
}

fn spawn_helper(root: &Path, mode: &str, worker_id: u32, steps: u32) -> Child {
    let exe = std::env::current_exe().expect("resolve integration test binary");
    Command::new(exe)
        .args([
            "--exact",
            HELPER_TEST_NAME,
            "--nocapture",
            "--test-threads=1",
        ])
        .env("PCGEN_IT_LOCK_ROOT", root)
        .env("PCGEN_IT_LOCK_MODE", mode)
        .env("PCGEN_IT_LOCK_WORKER", worker_id.to_string())
        .env("PCGEN_IT_LOCK_STEPS", steps.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn integration lock helper")
}

fn wait_for_marker(stdout: &mut BufReader<std::process::ChildStdout>, marker: &str) {
    let mut line = String::new();
    loop {
        line.clear();
        let bytes = stdout.read_line(&mut line).expect("read helper stdout");
        assert!(bytes > 0, "helper exited before emitting {marker:?}");
        if line.contains(marker) {
            return;
        }
    }
}

#[test]
fn integration_cross_process_lock_helper() {
    let Some(root) = std::env::var_os("PCGEN_IT_LOCK_ROOT") else {
        return;
    };
    let root = PathBuf::from(root);
    let mode = std::env::var("PCGEN_IT_LOCK_MODE").unwrap_or_default();
    let lock_path = root.join(REPOSITORY_LOCK_FILE);

    match mode.as_str() {
        "hold-exclusive" => {
            fs::create_dir_all(&root).unwrap();
            let file = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&lock_path)
                .unwrap();
            file.lock().unwrap();
            println!("\nIT_LOCK_HELD");
            std::io::stdout().flush().unwrap();
            let mut line = String::new();
            let _ = std::io::stdin().lock().read_line(&mut line);
            file.unlock().unwrap();
        }
        "hold-shared" => {
            fs::create_dir_all(&root).unwrap();
            let file = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(&lock_path)
                .unwrap();
            file.lock_shared().unwrap();
            println!("\nIT_LOCK_HELD");
            std::io::stdout().flush().unwrap();
            let mut line = String::new();
            let _ = std::io::stdin().lock().read_line(&mut line);
            file.unlock().unwrap();
        }
        "contend-saves" => {
            let worker = std::env::var("PCGEN_IT_LOCK_WORKER")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);
            let steps = std::env::var("PCGEN_IT_LOCK_STEPS")
                .ok()
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(6);
            let repo = CharacterRepository::new(&root);
            for step in 1..=steps {
                let env = sample_envelope(
                    "shared",
                    &format!("Proc{worker}-{step}"),
                    "Fighter",
                    step,
                    "fp",
                );
                repo.save(&env).unwrap();
            }
        }
        other => panic!("unexpected integration helper mode: {other:?}"),
    }
}

#[test]
fn cross_process_exclusive_lock_blocks_readers_and_writers_until_released() {
    let guard = TempRootGuard::new("xproc-excl");
    let root = guard.path().to_path_buf();
    let repo = CharacterRepository::new(&root);
    repo.save(&sample_envelope("hero", "Hero V1", "Fighter", 1, "fp"))
        .unwrap();

    let mut child = ChildGuard::new(spawn_helper(&root, "hold-exclusive", 0, 0));
    let mut stdout = BufReader::new(child.child_mut().stdout.take().unwrap());
    wait_for_marker(&mut stdout, "IT_LOCK_HELD");

    let save_done = Arc::new(AtomicBool::new(false));
    let load_done = Arc::new(AtomicBool::new(false));
    let save_flag = Arc::clone(&save_done);
    let load_flag = Arc::clone(&load_done);
    let save_root = root.clone();
    let load_root = root.clone();

    let writer = std::thread::spawn(move || {
        let r = CharacterRepository::new(&save_root);
        r.save(&sample_envelope("hero", "Hero V2", "Fighter", 2, "fp"))
            .unwrap();
        save_flag.store(true, Ordering::Release);
    });
    let reader = std::thread::spawn(move || {
        let r = CharacterRepository::new(&load_root);
        let env = r.load("hero").unwrap();
        load_flag.store(true, Ordering::Release);
        env
    });

    std::thread::sleep(Duration::from_millis(60));
    assert!(!save_done.load(Ordering::Acquire));
    assert!(!load_done.load(Ordering::Acquire));

    {
        let mut stdin = child.child_mut().stdin.take().unwrap();
        writeln!(stdin, "GO").unwrap();
    }
    assert!(child.wait().success());

    writer.join().unwrap();
    let _ = reader.join().unwrap();
    assert!(save_done.load(Ordering::Acquire));
    assert!(load_done.load(Ordering::Acquire));
    assert_eq!(repo.load("hero").unwrap().character.total_level(), 2);
    assert_eq!(repo.history_depth("hero").unwrap(), 1);
    assert_no_temp_files(&root);
    assert_lock_available(&root);
}

#[test]
fn cross_process_shared_lock_permits_reads_and_blocks_replace_current() {
    let guard = TempRootGuard::new("xproc-shared");
    let root = guard.path().to_path_buf();
    let repo = CharacterRepository::new(&root);
    repo.save(&sample_envelope("hero", "Hero V1", "Fighter", 1, "fp"))
        .unwrap();

    let mut child = ChildGuard::new(spawn_helper(&root, "hold-shared", 0, 0));
    let mut stdout = BufReader::new(child.child_mut().stdout.take().unwrap());
    wait_for_marker(&mut stdout, "IT_LOCK_HELD");

    // Reads must not block while another process holds a shared lock.
    assert_eq!(repo.load("hero").unwrap().character.name, "Hero V1");
    assert_eq!(repo.list().unwrap().len(), 1);

    let replace_done = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&replace_done);
    let writer_root = root.clone();
    let writer = std::thread::spawn(move || {
        let r = CharacterRepository::new(&writer_root);
        r.replace_current(&sample_envelope(
            "hero",
            "Hero Replaced",
            "Fighter",
            3,
            "fp",
        ))
        .unwrap();
        flag.store(true, Ordering::Release);
    });

    std::thread::sleep(Duration::from_millis(60));
    assert!(!replace_done.load(Ordering::Acquire));

    {
        let mut stdin = child.child_mut().stdin.take().unwrap();
        writeln!(stdin, "GO").unwrap();
    }
    assert!(child.wait().success());

    writer.join().unwrap();
    assert_eq!(repo.load("hero").unwrap().character.name, "Hero Replaced");
    assert_eq!(repo.history_depth("hero").unwrap(), 0);
    assert_lock_available(&root);
}

#[test]
fn cross_process_and_multithreaded_saves_serialize_without_loss() {
    let guard = TempRootGuard::new("xproc-contend");
    let root = guard.path().to_path_buf();
    let child_workers = 2u32;
    let steps_per_worker = 6u32;

    let mut children: Vec<Child> = (1..=child_workers)
        .map(|w| spawn_helper(&root, "contend-saves", w, steps_per_worker))
        .collect();

    let mut threads = Vec::new();
    for thread_id in 0..2u32 {
        let root_clone = root.clone();
        threads.push(std::thread::spawn(move || {
            let repo = CharacterRepository::new(&root_clone);
            for step in 1..=steps_per_worker {
                let env = sample_envelope(
                    "shared",
                    &format!("Thread{thread_id}-{step}"),
                    "Fighter",
                    step,
                    "fp",
                );
                repo.save(&env).unwrap();
                let _ = repo.list().unwrap();
            }
        }));
    }

    for thread in threads {
        thread.join().unwrap();
    }
    for child in children.drain(..) {
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "child failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let repo = CharacterRepository::new(&root);
    let total_writes = ((child_workers + 2) * steps_per_worker) as usize;
    assert_eq!(repo.load("shared").unwrap().character.id, "shared");
    assert_eq!(repo.history_depth("shared").unwrap(), total_writes - 1);
    assert_no_temp_files(&root);
    assert_no_temp_files(&root.join(".history").join("shared"));
    assert_lock_available(&root);
}

#[test]
fn save_vs_replace_current_history_semantics() {
    let guard = TempRootGuard::new("save-vs-replace");
    let repo = CharacterRepository::new(guard.path());

    // Initial save creates live file with no undo history.
    repo.save(&sample_envelope("hero", "Level 1", "Fighter", 1, "fp"))
        .unwrap();
    assert_eq!(repo.history_depth("hero").unwrap(), 0);
    assert_eq!(repo.redo_depth("hero").unwrap(), 0);

    // Second save pushes level 1 to undo history.
    repo.save(&sample_envelope("hero", "Level 2", "Fighter", 2, "fp"))
        .unwrap();
    assert_eq!(repo.history_depth("hero").unwrap(), 1);

    // Undo creates a redo entry (level 2) and leaves live at level 1.
    repo.undo("hero").unwrap();
    assert_eq!(repo.history_depth("hero").unwrap(), 0);
    assert_eq!(repo.redo_depth("hero").unwrap(), 1);
    assert_eq!(repo.load("hero").unwrap().character.total_level(), 1);

    // replace_current overwrites live file without pushing undo OR clearing redo.
    repo.replace_current(&sample_envelope(
        "hero",
        "Workbench Edit",
        "Wizard",
        4,
        "fp",
    ))
    .unwrap();
    let loaded = repo.load("hero").unwrap();
    assert_eq!(loaded.character.name, "Workbench Edit");
    assert_eq!(loaded.character.total_level(), 4);
    assert_eq!(repo.history_depth("hero").unwrap(), 0);
    assert_eq!(repo.redo_depth("hero").unwrap(), 1);

    // Subsequent save pushes the replaced live version to undo AND clears redo.
    repo.save(&sample_envelope("hero", "Committed", "Wizard", 5, "fp"))
        .unwrap();
    assert_eq!(repo.history_depth("hero").unwrap(), 1);
    assert_eq!(repo.redo_depth("hero").unwrap(), 0);
    assert_eq!(
        repo.peek_undo("hero").unwrap().character.name,
        "Workbench Edit"
    );
}

#[test]
fn undo_redo_restore_stacks_and_diff_summaries() {
    let guard = TempRootGuard::new("history-stacks");
    let repo = CharacterRepository::new(guard.path());

    let mut v1 = sample_character("hero", "V1", "Fighter", 1);
    v1.templates.push("Celestial".to_string());
    v1.abilities
        .push(("FEAT".to_string(), "Toughness".to_string()));
    repo.save(&NativeSaveEnvelope::new(v1, "fp", None)).unwrap();

    let mut v2 = sample_character("hero", "V2", "Wizard", 3);
    v2.templates.push("Fiendish".to_string());
    v2.abilities
        .push(("FEAT".to_string(), "Power Attack".to_string()));
    repo.save(&NativeSaveEnvelope::new(v2, "fp", None)).unwrap();

    let v3 = sample_character("hero", "V3", "Wizard", 5);
    repo.save(&NativeSaveEnvelope::new(v3, "fp", None)).unwrap();

    // Undo stack has V1 (idx 1) and V2 (idx 2); live is V3.
    let hist = repo.history("hero").unwrap();
    assert_eq!(hist.len(), 2);
    assert_eq!(hist[0].index, 1);
    assert_eq!(hist[0].stack, "undo");
    assert_eq!(hist[0].summary.level_delta, -4);
    assert_eq!(hist[0].summary.classes_removed, vec!["Fighter".to_string()]);
    assert_eq!(hist[0].summary.classes_added, vec!["Wizard".to_string()]);
    assert_eq!(
        hist[0].summary.templates_removed,
        vec!["celestial".to_string()]
    );
    assert_eq!(
        hist[0].summary.abilities_removed,
        vec!["FEAT: Toughness".to_string()]
    );

    // Step back once -> live is V2, undo has [V1], redo has [V3].
    let undone = repo.undo("hero").unwrap();
    assert_eq!(undone.character.name, "V2");
    assert_eq!(repo.peek_undo("hero").unwrap().character.name, "V1");
    assert_eq!(repo.peek_redo("hero").unwrap().character.name, "V3");

    let hist = repo.history("hero").unwrap();
    assert_eq!(hist.len(), 2);
    assert_eq!(hist[0].stack, "undo");
    assert_eq!(hist[0].name, "V1");
    assert_eq!(hist[1].stack, "redo");
    assert_eq!(hist[1].name, "V3");
    assert_eq!(hist[1].summary.level_delta, 2);

    // Restore directly from redo stack (index = undo_len + 1 = 2 -> V3).
    let jumped_redo = repo.restore_version("hero", 2).unwrap();
    assert_eq!(jumped_redo.character.name, "V3");
    assert_eq!(repo.load("hero").unwrap().character.name, "V3");
    // Previous live (V2) was pushed onto the redo stack.
    assert_eq!(repo.peek_redo("hero").unwrap().character.name, "V2");

    // Restore directly from undo stack (index = 1 -> V1).
    let jumped_undo = repo.restore_version("hero", 1).unwrap();
    assert_eq!(jumped_undo.character.name, "V1");
    assert_eq!(repo.load("hero").unwrap().character.name, "V1");
    assert_eq!(repo.peek_undo("hero").unwrap().character.name, "V3");

    // Invalid indices return NotFound.
    assert!(matches!(
        repo.restore_version("hero", 0),
        Err(BuilderError::NotFound(_))
    ));
    assert!(matches!(
        repo.restore_version("hero", 99),
        Err(BuilderError::NotFound(_))
    ));

    // Delete cleans up live file as well as both undo and redo directories.
    repo.delete("hero").unwrap();
    assert!(matches!(repo.load("hero"), Err(BuilderError::NotFound(_))));
    assert_eq!(repo.history_depth("hero").unwrap(), 0);
    assert_eq!(repo.redo_depth("hero").unwrap(), 0);
    assert!(repo.history("hero").unwrap().is_empty());
}

#[test]
fn rejects_invalid_ids_dot_prefix_redo_suffix_and_empty() {
    let guard = TempRootGuard::new("invalid-ids");
    let repo = CharacterRepository::new(guard.path());
    // Seed a valid character so root exists and lock paths are exercised.
    repo.save(&sample_envelope("valid-hero", "Valid", "Fighter", 1, "fp"))
        .unwrap();

    let invalid_ids = [
        "",
        "   ",
        ".",
        "..",
        ".hidden",
        " .leading-dot",
        ".repository.lock",
        "hero.redo",
        "nested.name.redo",
        "hero.redo  ",
    ];

    for bad in invalid_ids {
        assert!(
            matches!(sanitize_id(bad), Err(BuilderError::InvalidId(_))),
            "sanitize_id should reject {bad:?}"
        );
        let env = sample_envelope(bad, "Bad", "Fighter", 1, "fp");
        assert!(matches!(repo.save(&env), Err(BuilderError::InvalidId(_))));
        assert!(matches!(
            repo.replace_current(&env),
            Err(BuilderError::InvalidId(_))
        ));
        assert!(matches!(repo.load(bad), Err(BuilderError::InvalidId(_))));
        assert!(matches!(repo.delete(bad), Err(BuilderError::InvalidId(_))));
        assert!(matches!(repo.history(bad), Err(BuilderError::InvalidId(_))));
        assert!(matches!(
            repo.history_depth(bad),
            Err(BuilderError::InvalidId(_))
        ));
        assert!(matches!(
            repo.can_undo(bad),
            Err(BuilderError::InvalidId(_))
        ));
        assert!(matches!(
            repo.peek_undo(bad),
            Err(BuilderError::InvalidId(_))
        ));
        assert!(matches!(repo.undo(bad), Err(BuilderError::InvalidId(_))));
        assert!(matches!(
            repo.redo_depth(bad),
            Err(BuilderError::InvalidId(_))
        ));
        assert!(matches!(
            repo.can_redo(bad),
            Err(BuilderError::InvalidId(_))
        ));
        assert!(matches!(
            repo.peek_redo(bad),
            Err(BuilderError::InvalidId(_))
        ));
        assert!(matches!(repo.redo(bad), Err(BuilderError::InvalidId(_))));
        assert!(matches!(
            repo.restore_version(bad, 1),
            Err(BuilderError::InvalidId(_))
        ));
    }

    // Valid IDs with spaces or punctuation sanitize cleanly and persist.
    assert_eq!(sanitize_id("Sir Lancelot!").unwrap(), "Sir_Lancelot_");
    let spaced = sample_envelope("Sir Lancelot!", "Sir Lancelot", "Fighter", 2, "fp");
    repo.save(&spaced).unwrap();
    let loaded = repo.load("Sir Lancelot!").unwrap();
    assert_eq!(loaded.character.name, "Sir Lancelot");
    assert_lock_available(guard.path());
}

#[test]
fn bundle_export_validation_filtering_and_import_round_trip() {
    let src_guard = TempRootGuard::new("bundle-src");
    let dst_guard = TempRootGuard::new("bundle-dst");
    let src_repo = CharacterRepository::new(src_guard.path());
    let dst_repo = CharacterRepository::new(dst_guard.path());

    let c1 = sample_envelope("alice", "Alice", "Fighter", 3, "fp-campaign-a")
        .with_pcc(Some("rsrd.pcc".to_string()));
    let c2 = sample_envelope("bob", "Bob", "Wizard", 4, "fp-campaign-a");
    let c3 = sample_envelope("carol", "Carol", "Rogue", 2, "fp-campaign-b");
    for env in [&c1, &c2, &c3] {
        src_repo.save(env).unwrap();
    }

    // Export all characters from source repository into a JSON bundle.
    let exported: Vec<NativeSaveEnvelope> = src_repo
        .list()
        .unwrap()
        .into_iter()
        .map(|item| src_repo.load(&item.id).unwrap())
        .collect();
    assert_eq!(exported.len(), 3);

    // Inject one future-schema and one older-app-version entry to test diagnostics.
    let mut future = sample_envelope("future", "Future", "Fighter", 1, "fp-campaign-a");
    future.schema = SAVE_SCHEMA + 5;
    let mut older_app = sample_envelope("legacy", "Legacy", "Fighter", 1, "fp-campaign-a");
    older_app.application_version = "0.0.1-old".to_string();

    let mut bundle = exported;
    bundle.push(future);
    bundle.push(older_app);

    let json = serde_json::to_vec_pretty(&bundle).unwrap();
    let decoded: Vec<NativeSaveEnvelope> = serde_json::from_slice(&json).unwrap();

    // Unscoped validation catches schema + app version mismatches.
    let base_report = validate_bundle(&decoded);
    assert_eq!(base_report.unsupported, vec!["future".to_string()]);
    assert_eq!(base_report.version_mismatch, vec!["legacy".to_string()]);
    assert!(base_report.fingerprint_mismatch.is_empty());
    assert!(!base_report.is_compatible());

    // Campaign-scoped validation also flags fingerprint mismatches.
    let fp_report = validate_bundle_fingerprint(&decoded, "fp-campaign-a");
    assert_eq!(fp_report.unsupported, vec!["future".to_string()]);
    assert_eq!(fp_report.fingerprint_mismatch, vec!["carol".to_string()]);
    assert_eq!(fp_report.version_mismatch, vec!["legacy".to_string()]);
    assert_eq!(fp_report.warnings().len(), 3);

    let groups = group_by_fingerprint(&decoded);
    assert_eq!(
        groups.get("fp-campaign-b"),
        Some(&vec!["carol".to_string()])
    );
    assert_eq!(groups.get("fp-campaign-a").map(Vec::len), Some(4));

    // Filter to matching campaign + supported schema and import into destination.
    let compatible: Vec<NativeSaveEnvelope> = filter_by_fingerprint(decoded, "fp-campaign-a")
        .into_iter()
        .filter(|env| env.schema == SAVE_SCHEMA && env.application_version == APPLICATION_VERSION)
        .collect();
    assert_eq!(compatible.len(), 2);
    assert!(validate_bundle_fingerprint(&compatible, "fp-campaign-a").is_compatible());
    assert!(validate_bundle_fingerprint(&compatible, "fp-campaign-a")
        .warnings()
        .is_empty());

    for env in &compatible {
        dst_repo.save(env).unwrap();
    }
    let imported_list = dst_repo.list().unwrap();
    assert_eq!(imported_list.len(), 2);
    assert_eq!(imported_list[0], summary(&c1));
    assert_eq!(imported_list[1], summary(&c2));
    assert_eq!(dst_repo.load("alice").unwrap(), c1);
    assert_eq!(dst_repo.load("bob").unwrap(), c2);
}

#[test]
fn atomic_replacement_recovery_cleans_up_temp_files_and_preserves_good_data() {
    let guard = TempRootGuard::new("atomic-recovery");
    let root = guard.path();
    let repo = CharacterRepository::new(root);

    let original = sample_envelope("hero", "Original Hero", "Fighter", 2, "fp");
    repo.save(&original).unwrap();

    // Simulate stray temp artifacts from a prior crashed writer plus a corrupt sidecar JSON.
    fs::write(root.join(".hero.json.99999.1.tmp"), b"{partial crash").unwrap();
    fs::write(root.join("corrupt.json"), b"{not valid json").unwrap();

    // Listing ignores stray temp files and corrupt JSON, still returning valid characters.
    let summaries = repo.list().unwrap();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].id, "hero");

    // Loading the corrupt character fails cleanly without wedging the repository lock.
    assert!(matches!(repo.load("corrupt"), Err(BuilderError::Json(_))));
    assert_lock_available(root);

    // Force an atomic rename failure using a pinned live path that is an existing directory:
    // `write_file_atomic` creates a temp file, fails on `rename(tmp, dir)`, cleans up the
    // temp file, and releases the lock.
    let blocking_dir = root.join("blocked-target");
    fs::create_dir_all(&blocking_dir).unwrap();
    let failing_repo = CharacterRepository::new(root).with_live_path(&blocking_dir);
    let err = failing_repo
        .replace_current(&sample_envelope("blocked", "Blocked", "Fighter", 1, "fp"))
        .unwrap_err();
    assert!(matches!(err, BuilderError::Io(_)));
    assert_lock_available(root);
    // The failed write must not leave any `.blocked-target.*.tmp` behind.
    for entry in fs::read_dir(root).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        assert!(
            !name.starts_with(".blocked-target."),
            "failed atomic write left temp file behind: {name}"
        );
    }

    // Existing valid character remains intact and can still be atomically updated.
    assert_eq!(repo.load("hero").unwrap(), original);
    let updated = sample_envelope("hero", "Recovered Hero", "Fighter", 3, "fp");
    repo.replace_current(&updated).unwrap();
    assert_eq!(repo.load("hero").unwrap(), updated);
    assert_lock_available(root);
}
