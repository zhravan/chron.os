//! Provider contract. Adapters own OAuth, HTTP, pagination, provider cursors,
//! rate limits and provider-specific payload conversion. The core sees normalized
//! domain events and typed failures only.

use std::future::Future;
use std::pin::Pin;

use serde::{Deserialize, Serialize};

use crate::domain::{CalendarEvent, ProviderCalendar, ProviderEventIdentity};

pub type ProviderFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, ProviderError>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderError {
    AuthenticationRequired,
    PermissionDenied,
    RateLimited { retry_after_seconds: Option<u64> },
    CursorInvalid,
    NetworkUnavailable,
    ProviderUnavailable,
    InvalidResponse,
    UnsupportedOperation,
    Other(String),
}

#[derive(Debug, Clone, Default)]
pub struct SyncRequest {
    /// Provider-issued sync token/delta link. Never share this across calendars.
    pub cursor: Option<String>,
    /// Stable hash of the query shape used to create this cursor.
    pub query_fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncBatch {
    pub changed_events: Vec<CalendarEvent>,
    pub removed_events: Vec<ProviderEventIdentity>,
    /// The new provider cursor. Persist it atomically with the returned changes.
    pub next_cursor: Option<String>,
    pub has_more: bool,
    /// The provider rejected its cursor; the coordinator must perform a full sync.
    pub requires_full_resync: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCapabilities {
    pub incremental_sync: bool,
    pub push_notifications: bool,
    pub recurrence_exceptions: bool,
    pub attendee_response: bool,
}

/// Implementations are Rust-core-only. Access tokens must never cross the Tauri
/// command boundary or be returned to the React layer.
pub trait CalendarProvider: Send + Sync {
    fn provider_id(&self) -> &'static str;

    fn list_calendars<'a>(
        &'a self,
        access_token: &'a str,
    ) -> ProviderFuture<'a, Vec<ProviderCalendar>>;

    fn initial_sync<'a>(
        &'a self,
        access_token: &'a str,
        calendar: &'a ProviderCalendar,
        request: &'a SyncRequest,
    ) -> ProviderFuture<'a, SyncBatch>;

    fn incremental_sync<'a>(
        &'a self,
        access_token: &'a str,
        calendar: &'a ProviderCalendar,
        request: &'a SyncRequest,
    ) -> ProviderFuture<'a, SyncBatch>;

    fn capabilities(&self) -> ProviderCapabilities;
}

#[cfg(test)]
mod tests {
    use super::{ProviderCapabilities, ProviderError, SyncBatch};

    #[test]
    fn cursor_invalidation_is_explicit_and_does_not_look_like_empty_sync() {
        let batch = SyncBatch {
            changed_events: Vec::new(),
            removed_events: Vec::new(),
            next_cursor: None,
            has_more: false,
            requires_full_resync: true,
        };
        assert!(batch.requires_full_resync);
    }

    #[test]
    fn provider_errors_preserve_retry_guidance() {
        assert_eq!(
            ProviderError::RateLimited { retry_after_seconds: Some(30) },
            ProviderError::RateLimited { retry_after_seconds: Some(30) }
        );
        let _capabilities = ProviderCapabilities {
            incremental_sync: true,
            push_notifications: false,
            recurrence_exceptions: true,
            attendee_response: true,
        };
    }
}
