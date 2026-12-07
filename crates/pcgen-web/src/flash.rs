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
    pub notice_badge: Option<crate::forms::NoticeBadge>,
    pub cast_plan: Option<pcgen_engine::execution::CastPlan>,
    pub raw_html: String,
    pub form_fields: Option<BTreeMap<String, String>>,
    pub restore_form: Option<(&'static str, serde_json::Value)>,
}

impl FlashEntry {
    pub(crate) fn ok(message: impl Into<String>) -> Self {
        let message = message.into();
        let badge = crate::forms::NoticeBadge::from_notice(&message, false);
        Self {
            message,
            is_error: false,
            decision_status: Some(badge.decision_status()),
            notice_badge: Some(badge),
            ..Default::default()
        }
    }

    pub(crate) fn from_form_error(prefix: &str, err: &crate::forms::FormError) -> Self {
        let message = if prefix.is_empty() {
            err.to_string()
        } else {
            format!("{prefix}: {err}")
        };
        Self {
            message,
            is_error: true,
            decision_status: Some(err.decision_status()),
            notice_badge: Some(err.notice_badge()),
            ..Default::default()
        }
    }

    pub(crate) fn blocking_failed(prefix: &str, err: &tokio::task::JoinError) -> Self {
        let message = if prefix.is_empty() {
            format!("blocking task failed: {err}")
        } else {
            format!("{prefix}: blocking task failed: {err}")
        };
        Self {
            message,
            is_error: true,
            decision_status: Some(pcgen_core::build::DecisionStatus::Failed),
            notice_badge: Some(crate::forms::NoticeBadge::Rejected),
            ..Default::default()
        }
    }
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
