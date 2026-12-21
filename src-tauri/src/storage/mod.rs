use std::path::Path;
use std::str::FromStr;
use std::sync::Mutex;

use chrono_tz::Tz;
use chrono::SecondsFormat;
use crate::domain::{CalendarEvent, EventStatus, EventTime, ProviderCalendar, ProviderEventIdentity, ResponseStatus};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;


#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderAccountSummary {
    pub id: String,
    pub provider: String,
    pub display_name: String,
    pub status: String,
    pub last_synced_at: Option<String>,
}


#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSummary {
    pub id: String,
    pub account_id: String,
    pub provider_calendar_id: String,
    pub name: String,
    pub color: Option<String>,
    pub is_primary: bool,
    pub is_selected: bool,
    pub sync_status: String,
    pub last_synced_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldClock {
    pub id: i64,
    pub timezone_id: String,
    pub city_label: String,
    pub custom_label: Option<String>,
    pub sort_order: i64,
}

pub struct Database {
    connection: Mutex<Connection>,
}

const CURRENT_SCHEMA_VERSION: i64 = 5;

fn migrate(connection: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    let current_version: i64 =
        connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if current_version > CURRENT_SCHEMA_VERSION {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!(
                "Database schema version {current_version} is newer than this Chronos build supports (maximum {CURRENT_SCHEMA_VERSION})"
            ),
        )
        .into());
    }

    // Each migration and its user_version update commit together. If a migration
    // fails, SQLite rolls back the DDL and leaves the previous version intact.
    let migrations = [
        (1_i64, include_str!("../../migrations/001_initial.sql")),
        (2_i64, include_str!("../../migrations/002_credentials.sql")),
        (3_i64, include_str!("../../migrations/003_world_clock.sql")),
        (4_i64, include_str!("../../migrations/004_calendar_core.sql")),
        (5_i64, include_str!("../../migrations/005_app_preferences.sql")),
    ];

    for (target_version, sql) in migrations {
        let version: i64 =
            connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version >= target_version {
            continue;
        }

        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", target_version)?;
        transaction.commit()?;
    }

    Ok(())
}

impl Database {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let mut connection = Connection::open(path)?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut connection)?;
        Ok(Self {
            connection: Mutex::new(connection),
        })
    }

    pub fn list_world_clocks(&self) -> Result<Vec<WorldClock>, String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let mut statement = connection
            .prepare(
                "SELECT id, timezone_id, city_label, custom_label, sort_order
                 FROM world_clocks ORDER BY sort_order ASC, id ASC",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([], |row| {
                Ok(WorldClock {
                    id: row.get(0)?,
                    timezone_id: row.get(1)?,
                    city_label: row.get(2)?,
                    custom_label: row.get(3)?,
                    sort_order: row.get(4)?,
                })
            })
            .map_err(|error| error.to_string())?;

        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|error| error.to_string())
    }

    pub fn add_world_clock(
        &self,
        city_label: &str,
        timezone_id: &str,
        custom_label: Option<&str>,
    ) -> Result<WorldClock, String> {
        let city_label = city_label.trim();
        let timezone_id = timezone_id.trim();

        if city_label.is_empty() {
            return Err("City name cannot be empty".to_string());
        }
        if Tz::from_str(timezone_id).is_err() {
            return Err(format!("'{timezone_id}' is not a valid IANA timezone"));
        }

        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let next_order: i64 = connection
            .query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM world_clocks",
                [],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;

        connection
            .execute(
                "INSERT INTO world_clocks (timezone_id, city_label, custom_label, sort_order)
                 VALUES (?1, ?2, ?3, ?4)",
                params![timezone_id, city_label, custom_label, next_order],
            )
            .map_err(|error| {
                if error.to_string().contains("UNIQUE constraint failed") {
                    "That timezone is already pinned".to_string()
                } else {
                    error.to_string()
                }
            })?;

        let id = connection.last_insert_rowid();
        connection
            .query_row(
                "SELECT id, timezone_id, city_label, custom_label, sort_order
                 FROM world_clocks WHERE id = ?1",
                [id],
                |row| {
                    Ok(WorldClock {
                        id: row.get(0)?,
                        timezone_id: row.get(1)?,
                        city_label: row.get(2)?,
                        custom_label: row.get(3)?,
                        sort_order: row.get(4)?,
                    })
                },
            )
            .map_err(|error| error.to_string())
    }

    pub fn update_world_clock(&self, id: i64, custom_label: Option<&str>) -> Result<(), String> {
        let label = custom_label.map(str::trim).filter(|value| !value.is_empty());
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let changed = connection.execute("UPDATE world_clocks SET custom_label = ?1 WHERE id = ?2", params![label, id]).map_err(|error| error.to_string())?;
        if changed == 0 { return Err("World clock not found".into()); }
        Ok(())
    }

    pub fn reorder_world_clocks(&self, ids: &[i64]) -> Result<(), String> {
        let mut connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let transaction = connection.transaction().map_err(|error| error.to_string())?;
        let count: i64 = transaction.query_row("SELECT COUNT(*) FROM world_clocks", [], |row| row.get(0)).map_err(|error| error.to_string())?;
        if count as usize != ids.len() { return Err("Reorder must include every pinned clock exactly once".into()); }
        let mut seen = std::collections::HashSet::new();
        if ids.iter().any(|id| !seen.insert(*id)) { return Err("Reorder contains duplicate clock IDs".into()); }
        for (position, id) in ids.iter().enumerate() {
            let changed = transaction.execute("UPDATE world_clocks SET sort_order = ?1 WHERE id = ?2", params![position as i64, id]).map_err(|error| error.to_string())?;
            if changed == 0 { return Err("Reorder contains an unknown clock".into()); }
        }
        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn clock_preference(&self, key: &str, default: &str) -> Result<String, String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        connection.query_row("SELECT value FROM clock_preferences WHERE key = ?1", [key], |row| row.get(0))
            .optional().map(|value| value.unwrap_or_else(|| default.to_string())).map_err(|error| error.to_string())
    }

    pub fn set_clock_preference(&self, key: &str, value: &str) -> Result<(), String> {
        if key != "hour_format" || !["12", "24"].contains(&value) { return Err("Unsupported clock preference".into()); }
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        connection.execute("INSERT INTO clock_preferences(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value", params![key, value]).map_err(|error| error.to_string())?;
        Ok(())
    }

    pub fn save_credential_reference(
        &self,
        provider: &str,
        account_id: &str,
        credential_ref: &str,
    ) -> Result<(), String> {
        let provider = provider.trim();
        let account_id = account_id.trim();
        if provider.is_empty() || account_id.is_empty() || credential_ref.is_empty() {
            return Err("Provider, account and credential reference are required".to_string());
        }
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        connection.execute(
            "INSERT INTO integration_credentials (provider, account_id, credential_ref)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(provider, account_id) DO UPDATE SET
               credential_ref = excluded.credential_ref,
               updated_at = CURRENT_TIMESTAMP",
            params![provider, account_id, credential_ref],
        ).map_err(|_| "Could not persist credential reference".to_string())?;
        Ok(())
    }

    pub fn credential_reference(&self, provider: &str, account_id: &str) -> Result<Option<String>, String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        connection.query_row(
            "SELECT credential_ref FROM integration_credentials WHERE provider = ?1 AND account_id = ?2",
            params![provider, account_id],
            |row| row.get(0),
        ).optional().map_err(|_| "Could not read credential reference".to_string())
    }

    pub fn delete_credential_reference(&self, provider: &str, account_id: &str) -> Result<Option<String>, String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let credential_ref = connection.query_row(
            "SELECT credential_ref FROM integration_credentials WHERE provider = ?1 AND account_id = ?2",
            params![provider, account_id],
            |row| row.get::<_, String>(0),
        ).optional().map_err(|_| "Could not read credential reference".to_string())?;
        if credential_ref.is_some() {
            connection.execute(
                "DELETE FROM integration_credentials WHERE provider = ?1 AND account_id = ?2",
                params![provider, account_id],
            ).map_err(|_| "Could not remove credential reference".to_string())?;
        }
        Ok(credential_ref)
    }


    pub fn upsert_provider_account(
        &self, provider: &str, provider_subject_id: &str, display_name: &str,
    ) -> Result<String, String> {
        if provider.trim().is_empty() || provider_subject_id.trim().is_empty() || display_name.trim().is_empty() {
            return Err("Provider account identity and display name are required".into());
        }
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let existing: Option<String> = connection.query_row(
            "SELECT id FROM provider_accounts WHERE provider = ?1 AND provider_subject_id = ?2",
            params![provider, provider_subject_id], |row| row.get(0),
        ).optional().map_err(|_| "Could not look up provider account".to_string())?;
        let id = existing.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        connection.execute(
            "INSERT INTO provider_accounts (id, provider, provider_subject_id, display_name, status, last_authenticated_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 'connected', CURRENT_TIMESTAMP, CURRENT_TIMESTAMP)
             ON CONFLICT(provider, provider_subject_id) DO UPDATE SET
               display_name = excluded.display_name, status = 'connected',
               last_authenticated_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP",
            params![id, provider, provider_subject_id, display_name],
        ).map_err(|_| "Could not save provider account".to_string())?;
        Ok(id)
    }

    pub fn list_provider_accounts(&self, provider: &str) -> Result<Vec<ProviderAccountSummary>, String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let mut statement = connection.prepare(
            "SELECT id, provider, display_name, status, last_synced_at
             FROM provider_accounts WHERE provider = ?1 AND status != 'disconnected'
             ORDER BY display_name COLLATE NOCASE"
        ).map_err(|_| "Could not query provider accounts".to_string())?;
        let rows = statement.query_map([provider], |row| Ok(ProviderAccountSummary {
            id: row.get(0)?, provider: row.get(1)?, display_name: row.get(2)?,
            status: row.get(3)?, last_synced_at: row.get(4)?,
        })).map_err(|_| "Could not read provider accounts".to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|_| "Could not read provider accounts".to_string())
    }



    pub fn disconnect_provider_account(&self, account_id: &str) -> Result<(), String> {
        let mut connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let transaction = connection.transaction().map_err(|_| "Could not start account disconnect")?;
        let changed = transaction.execute(
            "UPDATE provider_accounts SET status = 'disconnected', updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [account_id],
        ).map_err(|_| "Could not disconnect provider account".to_string())?;
        if changed == 0 { return Err("Provider account not found".into()); }
        transaction.execute("DELETE FROM calendars WHERE account_id = ?1", [account_id])
            .map_err(|_| "Could not clear account calendars".to_string())?;
        transaction.commit().map_err(|_| "Could not commit account disconnect".to_string())?;
        Ok(())
    }

    pub fn set_provider_account_status(&self, account_id: &str, status: &str) -> Result<(), String> {
        if !matches!(status, "connected" | "reauth_required" | "disconnected" | "error") {
            return Err("Invalid provider account status".into());
        }
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let changed = connection.execute(
            "UPDATE provider_accounts SET status = ?1, updated_at = CURRENT_TIMESTAMP WHERE id = ?2",
            params![status, account_id],
        ).map_err(|_| "Could not update provider account status".to_string())?;
        if changed == 0 { return Err("Provider account not found".into()); }
        Ok(())
    }

    pub fn set_app_preference(&self, key: &str, value: &str) -> Result<(), String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        connection.execute(
            "INSERT INTO app_preferences(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = CURRENT_TIMESTAMP",
            params![key, value],
        ).map_err(|_| "Could not save application preference".to_string())?;
        Ok(())
    }

    pub fn app_preference(&self, key: &str) -> Result<Option<String>, String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        connection.query_row("SELECT value FROM app_preferences WHERE key = ?1", [key], |row| row.get(0))
            .optional().map_err(|_| "Could not read application preference".to_string())
    }


    pub fn save_provider_calendars(
        &self, account_id: &str, calendars: &[ProviderCalendar],
    ) -> Result<Vec<CalendarSummary>, String> {
        let mut connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let transaction = connection.transaction().map_err(|_| "Could not start calendar update")?;
        for calendar in calendars {
            let existing: Option<String> = transaction.query_row(
                "SELECT id FROM calendars WHERE account_id = ?1 AND provider_calendar_id = ?2",
                params![account_id, calendar.provider_calendar_id], |row| row.get(0),
            ).optional().map_err(|_| "Could not find saved calendar".to_string())?;
            let id = existing.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
            transaction.execute(
                "INSERT INTO calendars (id, account_id, provider_calendar_id, name, description, color, access_role, is_primary)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(account_id, provider_calendar_id) DO UPDATE SET
                   name = excluded.name, description = excluded.description, color = excluded.color,
                   access_role = excluded.access_role, is_primary = excluded.is_primary,
                   updated_at = CURRENT_TIMESTAMP",
                params![id, account_id, calendar.provider_calendar_id, calendar.name,
                    calendar.description, calendar.color, calendar.access_role, calendar.is_primary],
            ).map_err(|_| "Could not save calendar details".to_string())?;
        }
        transaction.commit().map_err(|_| "Could not commit calendar update".to_string())?;
        // Release the connection mutex before list_calendars acquires it.
        // std::sync::Mutex is not reentrant; retaining this guard deadlocks.
        drop(connection);
        self.list_calendars(account_id)
    }

    pub fn list_calendars(&self, account_id: &str) -> Result<Vec<CalendarSummary>, String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let mut statement = connection.prepare(
            "SELECT id, account_id, provider_calendar_id, name, color, is_primary, is_selected, sync_status, last_synced_at
             FROM calendars WHERE account_id = ?1 ORDER BY is_primary DESC, name COLLATE NOCASE"
        ).map_err(|_| "Could not query calendars".to_string())?;
        let rows = statement.query_map([account_id], |row| Ok(CalendarSummary {
            id: row.get(0)?, account_id: row.get(1)?, provider_calendar_id: row.get(2)?,
            name: row.get(3)?, color: row.get(4)?, is_primary: row.get::<_, i64>(5)? != 0,
            is_selected: row.get::<_, i64>(6)? != 0, sync_status: row.get(7)?, last_synced_at: row.get(8)?,
        })).map_err(|_| "Could not read calendars".to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|_| "Could not read calendars".to_string())
    }

    pub fn set_calendar_selected(&self, account_id: &str, calendar_id: &str, selected: bool) -> Result<(), String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let changed = connection.execute(
            "UPDATE calendars SET is_selected = ?1, sync_enabled = ?1, updated_at = CURRENT_TIMESTAMP
             WHERE account_id = ?2 AND id = ?3",
            params![selected, account_id, calendar_id],
        ).map_err(|_| "Could not update calendar selection".to_string())?;
        if changed == 0 { return Err("Calendar not found for this account".into()); }
        Ok(())
    }

    pub fn sync_cursor(&self, account_id: &str, calendar_id: &str, fingerprint: &str) -> Result<Option<String>, String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        connection.query_row(
            "SELECT cursor FROM sync_cursors WHERE account_id = ?1 AND calendar_id = ?2 AND query_fingerprint = ?3",
            params![account_id, calendar_id, fingerprint], |row| row.get(0),
        ).optional().map_err(|_| "Could not read calendar sync cursor".to_string())
    }

    pub fn persist_google_sync(
        &self, account_id: &str, local_calendar_id: &str, fingerprint: &str,
        events: &[CalendarEvent], removed: &[ProviderEventIdentity], next_cursor: &str,
    ) -> Result<(), String> {
        if next_cursor.is_empty() { return Err("Google did not return a sync cursor; sync was not committed".into()); }
        let mut connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let transaction = connection.transaction().map_err(|_| "Could not start calendar sync transaction")?;
        let existing_cursor: Option<String> = transaction.query_row(
            "SELECT cursor FROM sync_cursors WHERE account_id = ?1 AND calendar_id = ?2 AND query_fingerprint = ?3",
            params![account_id, local_calendar_id, fingerprint], |row| row.get(0),
        ).optional().map_err(|_| "Could not inspect previous sync cursor".to_string())?;
        if existing_cursor.is_none() {
            // A cursorless run is a complete initial/full snapshot. Replace the
            // old cache only after the provider has returned every page.
            transaction.execute("DELETE FROM events WHERE account_id = ?1 AND calendar_id = ?2",
                params![account_id, local_calendar_id])
                .map_err(|_| "Could not prepare full calendar resync".to_string())?;
        }
        for event in events {
            event.validate().map_err(|_| "Google returned an invalid calendar event")?;
            let (start_at, end_at, start_date, end_date, timezone, all_day) = match &event.time {
                EventTime::Timed { start_at_utc, end_at_utc, timezone_id } => (
                    Some(start_at_utc.to_rfc3339_opts(SecondsFormat::Millis, true)),
                    Some(end_at_utc.to_rfc3339_opts(SecondsFormat::Millis, true)),
                    None, None, timezone_id.clone(), 0_i64,
                ),
                EventTime::AllDay { start_date, end_date_exclusive } => (
                    None, None, Some(start_date.to_string()), Some(end_date_exclusive.to_string()), None, 1_i64,
                ),
            };
            let status = match event.status { EventStatus::Confirmed => "confirmed", EventStatus::Tentative => "tentative", EventStatus::Cancelled => "cancelled" };
            let response = event.response_status.map(|value| match value {
                ResponseStatus::NeedsAction => "needs_action", ResponseStatus::Accepted => "accepted",
                ResponseStatus::Declined => "declined", ResponseStatus::Tentative => "tentative",
                ResponseStatus::Organizer => "organizer",
            });
            let updated = event.provider_updated_at.map(|value| value.to_rfc3339_opts(SecondsFormat::Millis, true));
            transaction.execute(
                "INSERT INTO events (id, account_id, calendar_id, provider_event_id, occurrence_id, recurring_event_id,
                 title, description, start_at_utc, end_at_utc, start_date, end_date_exclusive, timezone_id, is_all_day,
                 status, response_status, location, meeting_url, provider_version, provider_updated_at, last_synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, CURRENT_TIMESTAMP)
                 ON CONFLICT(account_id, calendar_id, provider_event_id, occurrence_id) DO UPDATE SET
                 recurring_event_id = excluded.recurring_event_id, title = excluded.title, description = excluded.description,
                 start_at_utc = excluded.start_at_utc, end_at_utc = excluded.end_at_utc, start_date = excluded.start_date,
                 end_date_exclusive = excluded.end_date_exclusive, timezone_id = excluded.timezone_id,
                 is_all_day = excluded.is_all_day, status = excluded.status, response_status = excluded.response_status,
                 location = excluded.location, meeting_url = excluded.meeting_url, provider_version = excluded.provider_version,
                 provider_updated_at = excluded.provider_updated_at, last_synced_at = CURRENT_TIMESTAMP,
                 updated_at = CURRENT_TIMESTAMP",
                params![uuid::Uuid::new_v4().to_string(), account_id, local_calendar_id,
                    event.identity.provider_event_id, event.identity.occurrence_id, event.recurring_event_id,
                    event.title, event.description, start_at, end_at, start_date, end_date, timezone, all_day,
                    status, response, event.location, event.meeting_url, event.provider_version, updated],
            ).map_err(|_| "Could not save a synchronized calendar event".to_string())?;
        }
        for identity in removed {
            transaction.execute(
                "DELETE FROM events WHERE account_id = ?1 AND calendar_id = ?2 AND provider_event_id = ?3
                 AND (?4 = '' OR occurrence_id = ?4)",
                params![account_id, local_calendar_id, identity.provider_event_id, identity.occurrence_id],
            ).map_err(|_| "Could not remove a deleted calendar event".to_string())?;
        }
        transaction.execute(
            "INSERT INTO sync_cursors(account_id, calendar_id, query_fingerprint, cursor)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(account_id, calendar_id, query_fingerprint) DO UPDATE SET
               cursor = excluded.cursor, updated_at = CURRENT_TIMESTAMP",
            params![account_id, local_calendar_id, fingerprint, next_cursor],
        ).map_err(|_| "Could not save calendar sync cursor".to_string())?;
        transaction.execute(
            "UPDATE calendars SET sync_status = 'synced', last_synced_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
             WHERE id = ?1 AND account_id = ?2", params![local_calendar_id, account_id],
        ).map_err(|_| "Could not update calendar sync status".to_string())?;
        transaction.execute(
            "UPDATE provider_accounts SET last_synced_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
            [account_id],
        ).map_err(|_| "Could not update account sync status".to_string())?;
        transaction.commit().map_err(|_| "Could not commit calendar sync".to_string())?;
        Ok(())
    }

    pub fn clear_sync_cursor(&self, account_id: &str, calendar_id: &str, fingerprint: &str) -> Result<(), String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        connection.execute(
            "DELETE FROM sync_cursors WHERE account_id = ?1 AND calendar_id = ?2 AND query_fingerprint = ?3",
            params![account_id, calendar_id, fingerprint],
        ).map_err(|_| "Could not invalidate calendar sync cursor".to_string())?;
        Ok(())
    }

    pub fn delete_world_clock(&self, id: i64) -> Result<(), String> {
        let connection = self.connection.lock().map_err(|_| "Database lock poisoned")?;
        let changed = connection
            .execute("DELETE FROM world_clocks WHERE id = ?1", [id])
            .map_err(|error| error.to_string())?;
        if changed == 0 {
            return Err("World clock not found".to_string());
        }
        Ok(())
    }
}


#[cfg(test)]
mod tests {
    use super::Database;

    #[test]
    fn persists_and_lists_world_clocks() {
        let database = Database::new(":memory:").expect("in-memory database should initialize");
        let created = database
            .add_world_clock("Bengaluru", "Asia/Kolkata", Some("Home"))
            .expect("valid timezone should be accepted");

        let clocks = database.list_world_clocks().expect("clocks should load");
        assert_eq!(clocks.len(), 1);
        assert_eq!(clocks[0].id, created.id);
        assert_eq!(clocks[0].city_label, "Bengaluru");
        assert_eq!(clocks[0].custom_label.as_deref(), Some("Home"));
    }

    #[test]
    fn accepts_multiple_cities_in_the_same_timezone() {
        let database = Database::new(":memory:").expect("in-memory database should initialize");
        assert!(database.add_world_clock("Nowhere", "Not/A_Timezone", None).is_err());

        database
            .add_world_clock("Bengaluru", "Asia/Kolkata", None)
            .expect("first timezone should be accepted");
        database.add_world_clock("Mumbai", "Asia/Kolkata", None).expect("same timezone can have multiple city labels");
    }

    #[test]
    fn updates_labels_reorders_and_persists_preferences() {
        let database = Database::new(":memory:").unwrap();
        let first = database.add_world_clock("Bengaluru", "Asia/Kolkata", None).unwrap();
        let second = database.add_world_clock("London", "Europe/London", None).unwrap();
        database.update_world_clock(first.id, Some("Home")).unwrap();
        database.reorder_world_clocks(&[second.id, first.id]).unwrap();
        let clocks = database.list_world_clocks().unwrap();
        assert_eq!(clocks[0].id, second.id);
        assert_eq!(clocks[1].custom_label.as_deref(), Some("Home"));
        assert_eq!(database.clock_preference("hour_format", "24").unwrap(), "24");
        database.set_clock_preference("hour_format", "12").unwrap();
        assert_eq!(database.clock_preference("hour_format", "24").unwrap(), "12");
    }

    #[test]
    fn deletes_world_clock() {
        let database = Database::new(":memory:").expect("in-memory database should initialize");
        let created = database
            .add_world_clock("London", "Europe/London", None)
            .expect("clock should be created");

        database.delete_world_clock(created.id).expect("clock should delete");
        assert!(database.list_world_clocks().expect("list should load").is_empty());
        assert!(database.delete_world_clock(created.id).is_err());
    }

    #[test]
    fn stores_only_opaque_credential_references_in_sqlite() {
        let database = Database::new(":memory:").expect("database should initialize");
        database.save_credential_reference("google", "account-1", "opaque-ref-123")
            .expect("reference should persist");
        assert_eq!(
            database.credential_reference("google", "account-1").unwrap().as_deref(),
            Some("opaque-ref-123")
        );
        assert_eq!(
            database.delete_credential_reference("google", "account-1").unwrap().as_deref(),
            Some("opaque-ref-123")
        );
        assert_eq!(database.credential_reference("google", "account-1").unwrap(), None);
    }

    #[test]
    fn migration_framework_is_idempotent() {
        let mut connection = rusqlite::Connection::open_in_memory().unwrap();
        super::migrate(&mut connection).expect("first migration should run");
        super::migrate(&mut connection).expect("rerunning migrations should be a no-op");
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
        assert_eq!(version, super::CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn migrations_upgrade_an_existing_database_from_an_older_version() {
        let mut connection = rusqlite::Connection::open_in_memory().unwrap();
        connection.execute_batch(include_str!("../../migrations/001_initial.sql")).unwrap();
        connection.pragma_update(None, "user_version", 1).unwrap();
        super::migrate(&mut connection).expect("older schema should upgrade");
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
        assert_eq!(version, super::CURRENT_SCHEMA_VERSION);
        let preferences_table: i64 = connection.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'app_preferences'",
            [], |row| row.get(0),
        ).unwrap();
        assert_eq!(preferences_table, 1);
    }

    #[test]
    fn refuses_to_open_a_database_from_a_newer_chronos_version() {
        let mut connection = rusqlite::Connection::open_in_memory().unwrap();
        connection.pragma_update(None, "user_version", super::CURRENT_SCHEMA_VERSION + 1).unwrap();
        assert!(super::migrate(&mut connection).is_err());
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
        assert_eq!(version, super::CURRENT_SCHEMA_VERSION + 1);
    }

    #[test]
    fn failed_migration_rolls_back_partial_schema_changes_and_can_retry() {
        let mut connection = rusqlite::Connection::open_in_memory().unwrap();
        for (version, migration) in [
            (1, include_str!("../../migrations/001_initial.sql")),
            (2, include_str!("../../migrations/002_credentials.sql")),
            (3, include_str!("../../migrations/003_world_clock.sql")),
        ] {
            connection.execute_batch(migration).unwrap();
            connection.pragma_update(None, "user_version", version).unwrap();
        }
        // Migration 004 creates provider_accounts before colliding with this table.
        connection.execute_batch("CREATE TABLE calendars (conflict INTEGER);").unwrap();

        assert!(super::migrate(&mut connection).is_err());
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
        assert_eq!(version, 3);
        let provider_accounts_exists: i64 = connection.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'provider_accounts'",
            [], |row| row.get(0),
        ).unwrap();
        assert_eq!(provider_accounts_exists, 0);

        connection.execute_batch("DROP TABLE calendars;").unwrap();
        super::migrate(&mut connection).expect("migration should succeed after conflict is removed");
        let upgraded_version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0)).unwrap();
        assert_eq!(upgraded_version, super::CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn calendar_core_migration_creates_provider_scoped_storage() {
        let database = Database::new(":memory:").expect("calendar migration should run");
        let connection = database.connection.lock().unwrap();
        let tables: i64 = connection.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name IN
             ('provider_accounts', 'calendars', 'events', 'sync_cursors')",
            [], |row| row.get(0),
        ).unwrap();
        assert_eq!(tables, 4);

        connection.execute(
            "INSERT INTO provider_accounts (id, provider, provider_subject_id, display_name)
             VALUES ('account-1', 'google', 'google-subject-1', 'Work')", [],
        ).unwrap();
        connection.execute(
            "INSERT INTO calendars (id, account_id, provider_calendar_id, name)
             VALUES ('calendar-1', 'account-1', 'primary', 'Primary')", [],
        ).unwrap();

        // A provider cursor is isolated by account, calendar and query fingerprint.
        connection.execute(
            "INSERT INTO sync_cursors (account_id, calendar_id, query_fingerprint, cursor)
             VALUES ('account-1', 'calendar-1', 'window-v1', 'cursor-a')", [],
        ).unwrap();
        assert!(connection.execute(
            "INSERT INTO sync_cursors (account_id, calendar_id, query_fingerprint, cursor)
             VALUES ('account-1', 'calendar-1', 'window-v1', 'cursor-b')", [],
        ).is_err());
        connection.execute(
            "INSERT INTO sync_cursors (account_id, calendar_id, query_fingerprint, cursor)
             VALUES ('account-1', 'calendar-1', 'window-v2', 'cursor-c')", [],
        ).unwrap();

        // All-day events use date ranges and cannot accidentally persist UTC instants.
        assert!(connection.execute(
            "INSERT INTO events (id, account_id, calendar_id, provider_event_id, title,
                start_at_utc, end_at_utc, is_all_day)
             VALUES ('event-invalid', 'account-1', 'calendar-1', 'evt-1', 'Invalid',
                '2026-12-21T00:00:00Z', '2026-12-22T00:00:00Z', 1)", [],
        ).is_err());
    }


    #[test]
    fn provider_account_upsert_is_idempotent_and_preferences_persist() {
        let database = Database::new(":memory:").expect("database should initialize");
        let first = database.upsert_provider_account("google", "google-subject-1", "Work").unwrap();
        let second = database.upsert_provider_account("google", "google-subject-1", "Work account").unwrap();
        assert_eq!(first, second);
        let accounts = database.list_provider_accounts("google").unwrap();
        assert_eq!(accounts.len(), 1);
        assert_eq!(accounts[0].display_name, "Work account");
        database.set_app_preference("google_oauth_client_id", "public-client-id.apps.googleusercontent.com").unwrap();
        assert_eq!(
            database.app_preference("google_oauth_client_id").unwrap().as_deref(),
            Some("public-client-id.apps.googleusercontent.com")
        );
    }


    #[test]
    fn calendar_selection_and_sync_cursor_are_scoped_to_account_and_calendar() {
        let database = Database::new(":memory:").unwrap();
        let account = database.upsert_provider_account("google", "subject-1", "Work").unwrap();
        let calendars = vec![
            crate::domain::ProviderCalendar { provider_calendar_id: "primary".into(), name: "Primary".into(),
                description: None, color: None, access_role: Some("owner".into()), is_primary: true },
            crate::domain::ProviderCalendar { provider_calendar_id: "team".into(), name: "Team".into(),
                description: None, color: None, access_role: Some("reader".into()), is_primary: false },
        ];
        let saved = database.save_provider_calendars(&account, &calendars).unwrap();
        assert_eq!(saved.len(), 2);
        database.set_calendar_selected(&account, &saved[1].id, false).unwrap();
        let listed = database.list_calendars(&account).unwrap();
        assert!(!listed.iter().find(|item| item.id == saved[1].id).unwrap().is_selected);
        assert_eq!(database.sync_cursor(&account, &saved[0].id, "query-v1").unwrap(), None);
    }

    #[test]
    fn full_google_sync_replaces_snapshot_and_incremental_sync_is_idempotent() {
        use crate::domain::{CalendarEvent, EventStatus, EventTime, ProviderEventIdentity};
        use chrono::NaiveDate;
        let database = Database::new(":memory:").unwrap();
        let account = database.upsert_provider_account("google", "subject-2", "Personal").unwrap();
        let calendar = crate::domain::ProviderCalendar {
            provider_calendar_id: "primary".into(), name: "Primary".into(), description: None,
            color: None, access_role: Some("owner".into()), is_primary: true,
        };
        let saved = database.save_provider_calendars(&account, &[calendar]).unwrap();
        let make_event = |event_id: &str, title: &str| CalendarEvent {
            identity: ProviderEventIdentity { account_id: account.clone(), calendar_id: "primary".into(),
                provider_event_id: event_id.into(), occurrence_id: String::new() },
            recurring_event_id: None, title: title.into(), description: None,
            time: EventTime::AllDay {
                start_date: NaiveDate::from_ymd_opt(2026, 12, 21).unwrap(),
                end_date_exclusive: NaiveDate::from_ymd_opt(2026, 12, 22).unwrap(),
            },
            status: EventStatus::Confirmed, response_status: None, location: None, meeting_url: None,
            provider_version: Some("v1".into()), provider_updated_at: None,
        };
        let first = make_event("event-1", "Old snapshot");
        database.persist_google_sync(&account, &saved[0].id, "query-v1", &[first], &[], "cursor-1").unwrap();
        database.persist_google_sync(&account, &saved[0].id, "query-v1", &[make_event("event-1", "Updated")], &[], "cursor-2").unwrap();
        {
            let connection = database.connection.lock().unwrap();
            let count: i64 = connection.query_row("SELECT COUNT(*) FROM events WHERE calendar_id = ?1", [&saved[0].id], |row| row.get(0)).unwrap();
            assert_eq!(count, 1);
        }
        database.clear_sync_cursor(&account, &saved[0].id, "query-v1").unwrap();
        database.persist_google_sync(&account, &saved[0].id, "query-v1", &[make_event("event-2", "Fresh snapshot")], &[], "cursor-3").unwrap();
        let connection = database.connection.lock().unwrap();
        let ids: Vec<String> = connection.prepare("SELECT provider_event_id FROM events WHERE calendar_id = ?1").unwrap()
            .query_map([&saved[0].id], |row| row.get(0)).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap();
        assert_eq!(ids, vec!["event-2"]);
    }

}
