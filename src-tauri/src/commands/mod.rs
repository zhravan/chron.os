use chrono::{Local, SecondsFormat};
use serde::Serialize;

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
