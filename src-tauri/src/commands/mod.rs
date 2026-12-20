use chrono::{Local, SecondsFormat};
use serde::Serialize;
use tauri::State;

use crate::storage::{Database, WorldClock};

#[derive(Serialize)]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    platform: &'static str,
}

#[derive(Serialize)]
pub struct SystemClock {
    now_utc: String,
    timezone: String,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "Chronos",
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
    }
}

#[tauri::command]
pub fn system_clock() -> SystemClock {
    let now = Local::now();
    SystemClock {
        now_utc: now.to_rfc3339_opts(SecondsFormat::Millis, true),
        timezone: now.offset().to_string(),
    }
}

#[tauri::command]
pub fn list_world_clocks(database: State<'_, Database>) -> Result<Vec<WorldClock>, String> {
    database.list_world_clocks().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn add_world_clock(
    city_label: String,
    timezone_id: String,
    custom_label: Option<String>,
    database: State<'_, Database>,
) -> Result<WorldClock, String> {
    database
        .add_world_clock(&city_label, &timezone_id, custom_label.as_deref())
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn delete_world_clock(id: i64, database: State<'_, Database>) -> Result<(), String> {
    database.delete_world_clock(id).map_err(|error| error.to_string())
}
