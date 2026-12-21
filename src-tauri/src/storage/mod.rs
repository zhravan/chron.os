use std::path::Path;
use std::str::FromStr;
use std::sync::Mutex;

use chrono_tz::Tz;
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

impl Database {
    pub fn new(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let mut connection = Connection::open(path)?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version < 1 {
            let transaction = connection.transaction()?;
            transaction.execute_batch(include_str!("../../migrations/001_initial.sql"))?;
            transaction.pragma_update(None, "user_version", 1)?;
            transaction.commit()?;
        }
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version < 2 {
            let transaction = connection.transaction()?;
            transaction.execute_batch(include_str!("../../migrations/002_credentials.sql"))?;
            transaction.pragma_update(None, "user_version", 2)?;
            transaction.commit()?;
        }
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version < 3 {
            let transaction = connection.transaction()?;
            transaction.execute_batch(include_str!("../../migrations/003_world_clock.sql"))?;
            transaction.pragma_update(None, "user_version", 3)?;
            transaction.commit()?;
        }

        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version < 4 {
            let transaction = connection.transaction()?;
            transaction.execute_batch(include_str!("../../migrations/004_calendar_core.sql"))?;
            transaction.pragma_update(None, "user_version", 4)?;
            transaction.commit()?;
        }
        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version < 5 {
            let transaction = connection.transaction()?;
            transaction.execute_batch(include_str!("../../migrations/005_app_preferences.sql"))?;
            transaction.pragma_update(None, "user_version", 5)?;
            transaction.commit()?;
        }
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
        let database = Database::new(":memory:").expect("first migration should run");
        drop(database);
        let database = Database::new(":memory:").expect("fresh database should migrate again");
        database.save_credential_reference("microsoft", "account-2", "opaque-ref-456")
            .expect("credential table should exist");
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

}
