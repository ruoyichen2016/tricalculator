//! Immutable runtime packs backed by in-memory `RwLock` + persistent binary `.gladpack` snapshots,
//! invalidated by compiler build fingerprint and transitive source file stamps.

use crate::forms::{FormError, FormResult};
use pcgen_engine::Engine;
use pcgen_import::{
    default_cache_dir, dependencies_current, load_or_compile_rule_source, DepStamp,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, OnceLock, RwLock,
    },
    time::Instant,
};

/// Cooldown window between repeated `stat()` sweeps over large (1,000+ file) `.pcc` graphs.
const STAMP_VERIFY_COOLDOWN_MS: u64 = 2_000;
/// Maximum number of distinct compiled rule packs kept resident in memory.
const MAX_CACHED_PACKS: usize = 16;

fn monotonic_ms() -> u64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let start = EPOCH.get_or_init(Instant::now);
    start.elapsed().as_millis() as u64
}

struct Entry {
    engine: Arc<Engine>,
    dependencies: Vec<DepStamp>,
    last_verified_ms: AtomicU64,
    last_used_ms: AtomicU64,
}

pub(crate) struct RuleStore {
    entries: RwLock<HashMap<PathBuf, Arc<Entry>>>,
    inflight: Mutex<HashMap<PathBuf, Arc<Mutex<()>>>>,
    cache_dir: Option<PathBuf>,
}

impl Default for RuleStore {
    fn default() -> Self {
        Self {
            entries: RwLock::new(HashMap::new()),
            inflight: Mutex::new(HashMap::new()),
            cache_dir: default_cache_dir(),
        }
    }
}

impl RuleStore {
    fn key_lock(&self, canonical: &Path) -> Arc<Mutex<()>> {
        let mut guard = self.inflight.lock().unwrap_or_else(|p| p.into_inner());
        guard
            .entry(canonical.to_path_buf())
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    fn try_cached(&self, canonical: &Path, now: u64) -> Option<Arc<Engine>> {
        let cached = {
            let entries = self.entries.read().unwrap_or_else(|p| p.into_inner());
            entries.get(canonical).cloned()
        }?;
        let prev = cached.last_verified_ms.load(Ordering::Relaxed);
        if now.saturating_sub(prev) < STAMP_VERIFY_COOLDOWN_MS {
            cached.last_used_ms.store(now, Ordering::Relaxed);
            return Some(cached.engine.clone());
        }
        if dependencies_current(&cached.dependencies) {
            cached.last_verified_ms.store(now, Ordering::Relaxed);
            cached.last_used_ms.store(now, Ordering::Relaxed);
            return Some(cached.engine.clone());
        }
        None
    }

    pub fn load(&self, path: &Path) -> FormResult<Arc<Engine>> {
        let label = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("rule source");
        let canonical = path
            .canonicalize()
            .map_err(|error| FormError::not_found(format!("{label}: {error}")))?;
        let now = monotonic_ms();

        if let Some(engine) = self.try_cached(&canonical, now) {
            return Ok(engine);
        }

        // Single-flight compile per canonical rule path so concurrent cache misses
        // share one compilation instead of duplicating CPU and memory work.
        let flight_lock = self.key_lock(&canonical);
        let _flight = flight_lock.lock().unwrap_or_else(|p| p.into_inner());

        let recheck_now = monotonic_ms();
        if let Some(engine) = self.try_cached(&canonical, recheck_now) {
            return Ok(engine);
        }

        let loaded = load_or_compile_rule_source(&canonical, self.cache_dir.as_deref())
            .map_err(FormError::rule_data)?;
        let engine = Arc::new(Engine::new(loaded.pack));
        engine.warm_index();

        let verified_at = monotonic_ms();
        let mut entries = self.entries.write().unwrap_or_else(|p| p.into_inner());
        if entries.len() >= MAX_CACHED_PACKS && !entries.contains_key(&canonical) {
            if let Some(oldest_key) = entries
                .iter()
                .min_by_key(|(_, e)| e.last_used_ms.load(Ordering::Relaxed))
                .map(|(k, _)| k.clone())
            {
                entries.remove(&oldest_key);
            }
        }
        entries.insert(
            canonical,
            Arc::new(Entry {
                engine: engine.clone(),
                dependencies: loaded.dependencies,
                last_verified_ms: AtomicU64::new(verified_at),
                last_used_ms: AtomicU64::new(verified_at),
            }),
        );
        Ok(engine)
    }
}
