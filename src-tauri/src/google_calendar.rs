//! Google Calendar REST adapter: pagination, delta cursors, error translation,
//! and lossless mapping of timed/all-day and recurring event instances.

use chrono::{DateTime, NaiveDate, Utc};
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::Deserialize;

use crate::{
    domain::{CalendarEvent, EventStatus, EventTime, ProviderCalendar, ProviderEventIdentity, ResponseStatus},
    providers::{ProviderError, SyncBatch},
};

const API_ROOT: &str = "https://www.googleapis.com/calendar/v3";
pub const SYNC_QUERY_FINGERPRINT: &str = "google-events-v1:singleEvents=false;showDeleted=true;maxResults=2500";

#[derive(Clone)]
pub struct GoogleCalendarApi {
    client: reqwest::Client,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CalendarListResponse { items: Option<Vec<CalendarItem>>, next_page_token: Option<String> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CalendarItem {
    id: String,
    summary: Option<String>,
    description: Option<String>,
    background_color: Option<String>,
    access_role: Option<String>,
    primary: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventsResponse { items: Option<Vec<GoogleEvent>>, next_page_token: Option<String>, next_sync_token: Option<String> }

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct GoogleEvent {
    id: String,
    status: Option<String>,
    summary: Option<String>,
    description: Option<String>,
    location: Option<String>,
    html_link: Option<String>,
    hangout_link: Option<String>,
    start: Option<EventDateTime>,
    end: Option<EventDateTime>,
    original_start_time: Option<EventDateTime>,
    recurring_event_id: Option<String>,
    updated: Option<String>,
    etag: Option<String>,
    attendees: Option<Vec<GoogleAttendee>>,
    conference_data: Option<ConferenceData>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct EventDateTime { date_time: Option<String>, date: Option<String>, time_zone: Option<String> }
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct GoogleAttendee { #[serde(rename = "self")] self_: Option<bool>, organizer: Option<bool>, response_status: Option<String> }
#[derive(Deserialize, Clone)]
struct ConferenceData { entry_points: Option<Vec<ConferenceEntryPoint>> }
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ConferenceEntryPoint { entry_point_type: Option<String>, uri: Option<String> }

impl Default for GoogleCalendarApi {
    fn default() -> Self { Self { client: reqwest::Client::new() } }
}

impl GoogleCalendarApi {
    pub async fn list_calendars(&self, access_token: &str) -> Result<Vec<ProviderCalendar>, ProviderError> {
        let mut result = Vec::new();
        let mut page_token: Option<String> = None;
        loop {
            let mut request = self.client.get(format!("{API_ROOT}/users/me/calendarList"))
                .bearer_auth(access_token).query(&[("maxResults", "250")]);
            if let Some(token) = &page_token { request = request.query(&[("pageToken", token.as_str())]); }
            let response = request.send().await.map_err(|_| ProviderError::NetworkUnavailable)?;
            let page = decode_response::<CalendarListResponse>(response).await?;
            result.extend(page.items.unwrap_or_default().into_iter().map(|item| ProviderCalendar {
                provider_calendar_id: item.id,
                name: item.summary.unwrap_or_else(|| "Untitled calendar".into()),
                description: item.description,
                color: item.background_color,
                access_role: item.access_role,
                is_primary: item.primary.unwrap_or(false),
            }));
            page_token = page.next_page_token;
            if page_token.is_none() { break; }
        }
        Ok(result)
    }

    pub async fn sync_calendar(
        &self,
        access_token: &str,
        account_id: &str,
        calendar: &ProviderCalendar,
        cursor: Option<&str>,
    ) -> Result<SyncBatch, ProviderError> {
        let mut events = Vec::new();
        let mut removed = Vec::new();
        let mut page_token: Option<String> = None;
        let mut next_sync_token: Option<String> = None;
        loop {
            let mut request = self.client
                .get(format!("{API_ROOT}/calendars/{}/events", utf8_percent_encode(&calendar.provider_calendar_id, NON_ALPHANUMERIC)))
                .bearer_auth(access_token)
                .query(&[("maxResults", "2500"), ("showDeleted", "true"), ("singleEvents", "false")]);
            if let Some(cursor) = cursor { request = request.query(&[("syncToken", cursor)]); }
            if let Some(token) = &page_token { request = request.query(&[("pageToken", token)]); }
            let response = request.send().await.map_err(|_| ProviderError::NetworkUnavailable)?;
            let page = decode_response::<EventsResponse>(response).await?;
            for item in page.items.unwrap_or_default() {
                let identity = event_identity(account_id, &calendar.provider_calendar_id, &item);
                if item.status.as_deref() == Some("cancelled") {
                    removed.push(identity);
                } else if let Some(event) = map_event(account_id, &calendar.provider_calendar_id, item)? {
                    events.push(event);
                }
            }
            page_token = page.next_page_token;
            if page_token.is_none() {
                next_sync_token = page.next_sync_token;
                break;
            }
        }
        Ok(SyncBatch {
            changed_events: events,
            removed_events: removed,
            next_cursor: next_sync_token,
            has_more: false,
            requires_full_resync: false,
        })
    }
}

async fn decode_response<T: for<'de> Deserialize<'de>>(
    response: reqwest::Response,
) -> Result<T, ProviderError> {
    let status = response.status();
    if status.is_success() {
        return response.json::<T>().await.map_err(|_| ProviderError::InvalidResponse);
    }
    if status == reqwest::StatusCode::GONE { return Err(ProviderError::CursorInvalid); }
    if status == reqwest::StatusCode::UNAUTHORIZED { return Err(ProviderError::AuthenticationRequired); }
    if status == reqwest::StatusCode::FORBIDDEN { return Err(ProviderError::PermissionDenied); }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        let retry = response.headers().get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok()).and_then(|value| value.parse::<u64>().ok());
        return Err(ProviderError::RateLimited { retry_after_seconds: retry });
    }
    if status.is_server_error() { return Err(ProviderError::ProviderUnavailable); }
    Err(ProviderError::Other(format!("Google Calendar returned HTTP {}", status.as_u16())))
}

fn event_identity(account_id: &str, calendar_id: &str, event: &GoogleEvent) -> ProviderEventIdentity {
    ProviderEventIdentity {
        account_id: account_id.to_string(),
        calendar_id: calendar_id.to_string(),
        provider_event_id: event.id.clone(),
        occurrence_id: event.original_start_time.as_ref().map(format_event_date).unwrap_or_default(),
    }
}

fn format_event_date(value: &EventDateTime) -> String {
    value.date_time.clone().or_else(|| value.date.clone()).unwrap_or_default()
}

fn map_event(account_id: &str, calendar_id: &str, item: GoogleEvent) -> Result<Option<CalendarEvent>, ProviderError> {
    let start = item.start.as_ref().ok_or(ProviderError::InvalidResponse)?;
    let end = item.end.as_ref().ok_or(ProviderError::InvalidResponse)?;
    let time = match (&start.date_time, &end.date_time, &start.date, &end.date) {
        (Some(start), Some(end), _, _) => {
            let start_at_utc = DateTime::parse_from_rfc3339(start).map_err(|_| ProviderError::InvalidResponse)?.with_timezone(&Utc);
            let end_at_utc = DateTime::parse_from_rfc3339(end).map_err(|_| ProviderError::InvalidResponse)?.with_timezone(&Utc);
            EventTime::Timed { start_at_utc, end_at_utc, timezone_id: item.start.as_ref().and_then(|value| value.time_zone.clone()) }
        }
        (_, _, Some(start), Some(end)) => EventTime::AllDay {
            start_date: NaiveDate::parse_from_str(start, "%Y-%m-%d").map_err(|_| ProviderError::InvalidResponse)?,
            end_date_exclusive: NaiveDate::parse_from_str(end, "%Y-%m-%d").map_err(|_| ProviderError::InvalidResponse)?,
        },
        _ => return Err(ProviderError::InvalidResponse),
    };
    time.validate().map_err(|_| ProviderError::InvalidResponse)?;
    let status = match item.status.as_deref() {
        Some("tentative") => EventStatus::Tentative,
        Some("cancelled") => EventStatus::Cancelled,
        _ => EventStatus::Confirmed,
    };
    let response_status = item.attendees.as_ref().and_then(|attendees| attendees.iter().find(|attendee| attendee.self_.unwrap_or(false)))
        .and_then(|attendee| {
            if attendee.organizer.unwrap_or(false) { return Some(ResponseStatus::Organizer); }
            match attendee.response_status.as_deref() {
                Some("accepted") => Some(ResponseStatus::Accepted),
                Some("declined") => Some(ResponseStatus::Declined),
                Some("tentative") => Some(ResponseStatus::Tentative),
                Some("needsAction") => Some(ResponseStatus::NeedsAction),
                _ => None,
            }
        });
    let meeting_url = item.hangout_link.or_else(|| item.conference_data.and_then(|data| data.entry_points
        .unwrap_or_default().into_iter().find(|entry| entry.entry_point_type.as_deref() == Some("video"))
        .and_then(|entry| entry.uri))).or(item.html_link);
    let updated = item.updated.as_deref().and_then(|value| DateTime::parse_from_rfc3339(value).ok()).map(|value| value.with_timezone(&Utc));
    Ok(Some(CalendarEvent {
        identity: event_identity(account_id, calendar_id, &item),
        recurring_event_id: item.recurring_event_id,
        title: item.summary.unwrap_or_else(|| "(No title)".into()),
        description: item.description,
        time,
        status,
        response_status,
        location: item.location,
        meeting_url,
        provider_version: item.etag,
        provider_updated_at: updated,
    }))
}

#[cfg(test)]
mod tests {
    use super::{map_event, event_identity, EventDateTime, GoogleEvent};
    #[test]
    fn recurring_occurrences_keep_original_start_identity() {
        let event = GoogleEvent {
            id: "instance-id".into(), status: Some("cancelled".into()), summary: None, description: None,
            location: None, html_link: None, hangout_link: None, start: None, end: None,
            original_start_time: Some(EventDateTime { date_time: Some("2026-12-21T10:00:00+05:30".into()), date: None, time_zone: Some("Asia/Kolkata".into()) }),
            recurring_event_id: Some("series-id".into()), updated: None, etag: None, attendees: None, conference_data: None,
        };
        let identity = event_identity("account", "calendar", &event);
        assert_eq!(identity.occurrence_id, "2026-12-21T10:00:00+05:30");
        assert_eq!(identity.provider_event_id, "instance-id");
    }

    #[test]
    fn all_day_events_use_exclusive_end_date() {
        let event = GoogleEvent {
            id: "all-day".into(), status: Some("confirmed".into()), summary: Some("Holiday".into()), description: None,
            location: None, html_link: None, hangout_link: None,
            start: Some(EventDateTime { date_time: None, date: Some("2026-12-21".into()), time_zone: None }),
            end: Some(EventDateTime { date_time: None, date: Some("2026-12-22".into()), time_zone: None }),
            original_start_time: None, recurring_event_id: None, updated: None, etag: None, attendees: None, conference_data: None,
        };
        let mapped = map_event("a", "c", event).unwrap().unwrap();
        assert!(matches!(mapped.time, crate::domain::EventTime::AllDay { .. }));
    }
}
