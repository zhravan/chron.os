//! Provider-independent calendar domain types.
//! Keep Tauri, HTTP clients, SQLite and provider SDKs out of this module.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind { Google, Microsoft, CalDav, AppleEventKit }

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Microsoft => "microsoft",
            Self::CalDav => "caldav",
            Self::AppleEventKit => "apple_eventkit",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventTime {
    Timed { start_at_utc: DateTime<Utc>, end_at_utc: DateTime<Utc>, timezone_id: Option<String> },
    AllDay { start_date: NaiveDate, end_date_exclusive: NaiveDate },
}

impl EventTime {
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Timed { start_at_utc, end_at_utc, timezone_id } => {
                if end_at_utc <= start_at_utc { return Err("Event end must be after its start".into()); }
                if let Some(zone) = timezone_id {
                    if zone.parse::<chrono_tz::Tz>().is_err() { return Err(format!("Invalid IANA timezone: {zone}")); }
                }
            }
            Self::AllDay { start_date, end_date_exclusive } => {
                if end_date_exclusive <= start_date {
                    return Err("All-day event end date must be exclusive and after its start".into());
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventStatus { Confirmed, Tentative, Cancelled }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseStatus { NeedsAction, Accepted, Declined, Tentative, Organizer }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderEventIdentity {
    pub account_id: String,
    pub calendar_id: String,
    pub provider_event_id: String,
    /// Empty only for a non-recurring event. Recurring instances retain their
    /// provider occurrence identity so moved/cancelled exceptions stay distinct.
    pub occurrence_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarEvent {
    pub identity: ProviderEventIdentity,
    pub recurring_event_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub time: EventTime,
    pub status: EventStatus,
    pub response_status: Option<ResponseStatus>,
    pub location: Option<String>,
    pub meeting_url: Option<String>,
    pub provider_version: Option<String>,
    pub provider_updated_at: Option<DateTime<Utc>>,
}

impl CalendarEvent {
    pub fn validate(&self) -> Result<(), String> {
        let identity = &self.identity;
        if identity.account_id.trim().is_empty() || identity.calendar_id.trim().is_empty()
            || identity.provider_event_id.trim().is_empty() {
            return Err("Calendar event identity fields cannot be empty".into());
        }
        self.time.validate()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderCalendar {
    pub provider_calendar_id: String,
    pub name: String,
    pub description: Option<String>,
    pub color: Option<String>,
    pub access_role: Option<String>,
    pub is_primary: bool,
}

#[cfg(test)]
mod tests {
    use super::{CalendarEvent, EventStatus, EventTime, ProviderEventIdentity};
    use chrono::{NaiveDate, TimeZone, Utc};

    fn event(time: EventTime) -> CalendarEvent {
        CalendarEvent {
            identity: ProviderEventIdentity {
                account_id: "account-local-1".into(), calendar_id: "calendar-local-1".into(),
                provider_event_id: "provider-event-1".into(), occurrence_id: String::new(),
            },
            recurring_event_id: None, title: "Design review".into(), description: None, time,
            status: EventStatus::Confirmed, response_status: None, location: None,
            meeting_url: None, provider_version: None, provider_updated_at: None,
        }
    }

    #[test]
    fn timed_events_require_positive_duration_and_valid_timezone() {
        let start = Utc.with_ymd_and_hms(2026, 12, 21, 9, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2026, 12, 21, 10, 0, 0).unwrap();
        assert!(event(EventTime::Timed { start_at_utc: start, end_at_utc: end, timezone_id: Some("Asia/Kolkata".into()) }).validate().is_ok());
        assert!(event(EventTime::Timed { start_at_utc: end, end_at_utc: start, timezone_id: None }).validate().is_err());
        assert!(event(EventTime::Timed { start_at_utc: start, end_at_utc: end, timezone_id: Some("Mars/Olympus".into()) }).validate().is_err());
    }

    #[test]
    fn all_day_events_keep_date_only_exclusive_end_semantics() {
        let start = NaiveDate::from_ymd_opt(2026, 12, 21).unwrap();
        let next_day = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        assert!(event(EventTime::AllDay { start_date: start, end_date_exclusive: next_day }).validate().is_ok());
        assert!(event(EventTime::AllDay { start_date: start, end_date_exclusive: start }).validate().is_err());
    }

    #[test]
    fn provider_event_identity_requires_account_calendar_and_event_ids() {
        let mut value = event(EventTime::AllDay {
            start_date: NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
            end_date_exclusive: NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
        });
        assert!(value.validate().is_ok());
        value.identity.calendar_id.clear();
        assert!(value.validate().is_err());
    }
}
