use std::path::Path;
use std::str::FromStr;
use std::sync::Mutex;

use chrono_tz::Tz;
use rusqlite::{params, Connection};
use serde::Serialize;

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
        let connection = Connection::open(path)?;
        connection.execute_batch(include_str!("../../migrations/001_initial.sql"))?;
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
    fn rejects_invalid_timezones_and_duplicate_zones() {
        let database = Database::new(":memory:").expect("in-memory database should initialize");
        assert!(database.add_world_clock("Nowhere", "Not/A_Timezone", None).is_err());

        database
            .add_world_clock("Bengaluru", "Asia/Kolkata", None)
            .expect("first timezone should be accepted");
        assert!(database.add_world_clock("Mumbai", "Asia/Kolkata", None).is_err());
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
}
