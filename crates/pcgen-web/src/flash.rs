//! Bounded one-time server-side flash store and `303 See Other` PRG helpers.
//!
//! All HTML `POST` forms redirect with HTTP `303 See Other` so refreshing or
//! navigating back in the browser never re-submits a mutation or leaves the tab
//! stranded on a POST-only endpoint.

use axum::{
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};

const MAX_FLASH_ENTRIES: usize = 256;

#[derive(Default)]
pub(crate) struct FlashEntry {
    pub message: String,
    pub is_error: bool,
    pub decision_status: Option<pcgen_core::build::DecisionStatus>,
    pub cast_plan: Option<pcgen_engine::execution::CastPlan>,
    pub raw_html: String,
    pub form_fields: Option<BTreeMap<String, String>>,
    pub restore_form: Option<(&'static str, serde_json::Value)>,
}

pub(crate) struct FlashStore {
    next_id: AtomicU64,
    entries: Mutex<VecDeque<(u64, FlashEntry)>>,
}

impl Default for FlashStore {
    fn default() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            entries: Mutex::new(VecDeque::new()),
        }
    }
}

impl FlashStore {
    pub fn put(&self, entry: FlashEntry) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut guard) = self.entries.lock() {
            while guard.len() >= MAX_FLASH_ENTRIES {
                guard.pop_front();
            }
            guard.push_back((id, entry));
        }
        id
    }

    pub fn take(&self, token: Option<u64>) -> Option<FlashEntry> {
        let id = token?;
        let mut guard = self.entries.lock().ok()?;
        let pos = guard.iter().position(|(stored_id, _)| *stored_id == id)?;
        guard.remove(pos).map(|(_, entry)| entry)
    }
}

pub(crate) fn see_other(location: impl AsRef<str>) -> Response {
    (
        StatusCode::SEE_OTHER,
        [(header::LOCATION, location.as_ref())],
    )
        .into_response()
}

pub(crate) fn redirect_url<'a>(
    path: &str,
    params: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> String {
    let mut query = Vec::new();
    for (key, val) in params {
        if !val.is_empty() {
            query.push(format!("{}={}", super::ui::url(key), super::ui::url(val)));
        }
    }
    if query.is_empty() {
        path.to_string()
    } else {
        format!("{path}?{}", query.join("&"))
    }
}

pub(crate) fn redirect_form_map(path: &str, mut fields: BTreeMap<String, String>) -> Response {
    fields.insert("submitted".into(), "1".into());
    let pairs: Vec<(&str, &str)> = fields
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    see_other(redirect_url(path, pairs))
}
