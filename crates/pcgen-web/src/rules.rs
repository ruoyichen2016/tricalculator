//! Immutable runtime packs backed by in-memory `RwLock` + persistent binary `.gladpack` snapshots,
//! invalidated by compiler build fingerprint and transitive source file stamps.

use pcgen_engine::Engine;
use pcgen_import::{
    default_cache_dir, dependencies_current, load_or_compile_rule_source, DepStamp,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, OnceLock, RwLock,
    },
    time::Instant,
};

/// Cooldown window between repeated `stat()` sweeps over large (1,000+ file) `.pcc` graphs.
const STAMP_VERIFY_COOLDOWN_MS: u64 = 2_000;

fn monotonic_ms() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let start = EPOCH.get_or_init(Instant::now);
    start.elapsed().as_millis() as u64
}

struct Entry {
    engine: Arc<Engine>,
    dependencies: Vec<DepStamp>,
    last_verified_ms: AtomicU64,
}

pub(crate) struct RuleStore {
    entries: RwLock<HashMap<PathBuf, Arc<Entry>>>,
    cache_dir: Option<PathBuf>,
}

impl Default for RuleStore {
    fn default() -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
            cache_dir: default_cache_dir(),
        }
    }
}

impl RuleStore {
    pub fn load(&self, path: &Path) -> Result<Arc<Engine>, String> {
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let now = monotonic_ms();

        let cached = {
            let entries = self
                .entries
                .read()
                .map_err(|_| "rule store lock poisoned".to_string())?;
            entries.get(&canonical).cloned()
        };

        if let Some(entry) = cached {
            let prev = entry.last_verified_ms.load(Ordering::Relaxed);
            if now.saturating_sub(prev) < STAMP_VERIFY_COOLDOWN_MS {
                return Ok(entry.engine.clone());
            }
            if dependencies_current(&entry.dependencies) {
                entry.last_verified_ms.store(now, Ordering::Relaxed);
                return Ok(entry.engine.clone());
            }
        }

        let loaded = load_or_compile_rule_source(&canonical, self.cache_dir.as_deref())?;
        let engine = Arc::new(Engine::new(loaded.pack));
        engine.warm_index();

        let verified_at = monotonic_ms();
        let mut entries = self
            .entries
            .write()
            .map_err(|_| "rule store lock poisoned".to_string())?;
        entries.insert(
            canonical,
            Arc::new(Entry {
                engine: engine.clone(),
                dependencies: loaded.dependencies,
                last_verified_ms: AtomicU64::new(verified_at),
            }),
        );
        Ok(engine)
    }
}
