//! Native, read-only Apple Calendar adapter.
//!
//! EventKit is compiled only for macOS. Other platforms expose explicit
//! unsupported responses so the Tauri command surface remains stable.
#[cfg(target_os = "macos")]
mod platform {
    use chrono::{DateTime, NaiveDate, Utc};
    use eventkit::prelude::*;

    use crate::domain::{CalendarEvent, EventStatus, EventTime, ProviderCalendar, ProviderEventIdentity};

    fn store() -> Result<EKEventStore, String> {
        EKEventStore::new().map_err(|error| format!("Could not initialize Apple Calendar: {error}"))
    }

    fn require_full_access() -> Result<(), String> {
        match EKEventStore::authorization_status(EKEntityType::Event) {
            EKAuthorizationStatus::FullAccess => Ok(()),
            EKAuthorizationStatus::NotDetermined => Err("Apple Calendar access has not been granted. Connect Apple Calendar to approve access.".into()),
            EKAuthorizationStatus::Denied => Err("Apple Calendar access was denied. Enable Chronos under System Settings → Privacy & Security → Calendars.".into()),
            EKAuthorizationStatus::Restricted => Err("Apple Calendar access is restricted by macOS or device policy.".into()),
            EKAuthorizationStatus::WriteOnly => Err("Chronos needs full calendar access to read events. Write-only access is not sufficient.".into()),
            status => Err(format!("Apple Calendar permission is unavailable ({status:?}). Check System Settings → Privacy & Security → Calendars.")),
        }
    }

    pub fn request_access() -> Result<(), String> {
        let store = store()?;
        let granted = store.request_full_access_to_events()
            .map_err(|error| format!("Could not request Apple Calendar access: {error}"))?;
        if granted {
            Ok(())
        } else {
            Err("Apple Calendar access was not granted. You can enable it later in System Settings → Privacy & Security → Calendars.".into())
        }
    }

    pub fn list_calendars() -> Result<Vec<ProviderCalendar>, String> {
        require_full_access()?;
        let store = store()?;
        let calendars = store.calendars_for_entity_type(EKEntityType::Event)
            .map_err(|error| format!("Could not read Apple calendars: {error}"))?;
        Ok(calendars.into_iter().map(|calendar| ProviderCalendar {
            provider_calendar_id: calendar.identifier,
            name: calendar.title,
            description: None,
            color: calendar.color,
            access_role: None,
            is_primary: false,
        }).collect())
    }

    fn parse_instant(value: &str) -> Result<DateTime<Utc>, String> {
        DateTime::parse_from_rfc3339(value)
            .map(|date| date.with_timezone(&Utc))
            .map_err(|_| "Apple Calendar returned an event date Chronos could not parse.".into())
    }

    fn parse_all_day(value: &str) -> Result<NaiveDate, String> {
        let date = value.get(..10).ok_or_else(|| "Apple Calendar returned an invalid all-day event date.".to_string())?;
        NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| "Apple Calendar returned an invalid all-day event date.".into())
    }

    pub fn fetch_events(account_id: &str, calendar_id: &str) -> Result<Vec<CalendarEvent>, String> {
        require_full_access()?;
        let store = store()?;
        let calendars = store.calendars_for_entity_type(EKEntityType::Event)
            .map_err(|error| format!("Could not read Apple calendars: {error}"))?;
        let calendar = calendars.iter().find(|item| item.identifier == calendar_id)
            .ok_or_else(|| "This Apple calendar is no longer available. Refresh the calendar list.".to_string())?;

        // EventKit limits a single predicate to four years. Keep the snapshot
        // window bounded and deterministic for full-snapshot reconciliation.
        let now = Utc::now();
        let start = (now - chrono::Duration::days(365)).to_rfc3339();
        let end = (now + chrono::Duration::days(730)).to_rfc3339();
        let predicate = store.predicate_for_events(start, end, Some(std::slice::from_ref(calendar)));
        let events = store.events_matching(&predicate)
            .map_err(|error| format!("Could not fetch Apple Calendar events: {error}"))?;

        let mapped = events.into_iter().filter_map(|event| {
            let provider_event_id = event.identifier.clone()
                .or_else(|| event.calendar_item_identifier.clone())?;
            let time = if event.all_day {
                let start_date = match parse_all_day(&event.start_date) { Ok(value) => value, Err(_) => return None };
                let end_date_exclusive = match parse_all_day(&event.end_date) { Ok(value) => value, Err(_) => return None };
                EventTime::AllDay { start_date, end_date_exclusive }
            } else {
                let start_at_utc = match parse_instant(&event.start_date) { Ok(value) => value, Err(_) => return None };
                let end_at_utc = match parse_instant(&event.end_date) { Ok(value) => value, Err(_) => return None };
                EventTime::Timed {
                    start_at_utc,
                    end_at_utc,
                    timezone_id: event.time_zone_identifier.clone()
                        .filter(|zone| zone.parse::<chrono_tz::Tz>().is_ok()),
                }
            };
            if time.validate().is_err() { return None; }

            let status = match event.status {
                EKEventStatus::Canceled => EventStatus::Cancelled,
                EKEventStatus::Tentative => EventStatus::Tentative,
                _ => EventStatus::Confirmed,
            };
            let occurrence_id = event.occurrence_date.clone().unwrap_or_default();
            let recurring_event_id = if event.recurrence_rules.is_empty() {
                None
            } else {
                event.calendar_item_external_identifier.clone()
            };
            let provider_updated_at = event.last_modified_date.as_deref()
                .and_then(|value| DateTime::parse_from_rfc3339(value).ok())
                .map(|value| value.with_timezone(&Utc));

            Some(CalendarEvent {
                identity: ProviderEventIdentity {
                    account_id: account_id.to_owned(),
                    calendar_id: calendar_id.to_owned(),
                    provider_event_id,
                    occurrence_id,
                },
                recurring_event_id,
                title: event.title,
                description: event.notes,
                time,
                status,
                response_status: None,
                location: event.location,
                meeting_url: event.url,
                provider_version: event.last_modified_date.clone(),
                provider_updated_at,
            })
        }).collect::<Vec<_>>();
        Ok(mapped)
    }
}

#[cfg(target_os = "macos")]
pub use platform::{fetch_events, list_calendars, request_access};

#[cfg(not(target_os = "macos"))]
pub fn request_access() -> Result<(), String> {
    Err("Apple Calendar integration is available only in the macOS desktop app.".into())
}
#[cfg(not(target_os = "macos"))]
pub fn list_calendars() -> Result<Vec<crate::domain::ProviderCalendar>, String> {
    Err("Apple Calendar integration is available only in the macOS desktop app.".into())
}
#[cfg(not(target_os = "macos"))]
pub fn fetch_events(_account_id: &str, _calendar_id: &str) -> Result<Vec<crate::domain::CalendarEvent>, String> {
    Err("Apple Calendar integration is available only in the macOS desktop app.".into())
}
