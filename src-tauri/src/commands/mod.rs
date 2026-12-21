use chrono::{Local, SecondsFormat};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::storage::{Database, ProviderAccountSummary, WorldClock};
use crate::vault::CredentialVault;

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

#[derive(Serialize)]
pub struct DesktopCapabilities {
    platform: &'static str,
    desktop_environment: Option<String>,
    tray_supported_by_build: bool,
    lifecycle_events: Vec<&'static str>,
    notes: Vec<&'static str>,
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
pub fn desktop_capabilities() -> DesktopCapabilities {
    let desktop_environment = std::env::var("XDG_CURRENT_DESKTOP")
        .or_else(|_| std::env::var("XDG_SESSION_DESKTOP"))
        .ok();
    let mut notes = Vec::new();
    if std::env::consts::OS == "linux" && desktop_environment.is_none() {
        notes.push("Desktop environment could not be detected; tray availability depends on the host session.");
    }
    if std::env::consts::OS == "linux" {
        notes.push("Linux tray behavior must be validated on the target desktop environment.");
    }
    DesktopCapabilities {
        platform: std::env::consts::OS,
        desktop_environment,
        tray_supported_by_build: true,
        lifecycle_events: vec!["system-resumed"],
        notes,
    }
}

#[tauri::command]
pub fn set_launch_at_login(enabled: bool, app: AppHandle) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let manager = app.autolaunch();
    (if enabled { manager.enable() } else { manager.disable() })
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn launch_at_login_enabled(app: AppHandle) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().map_err(|error| error.to_string())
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
pub fn update_world_clock(id: i64, custom_label: Option<String>, database: State<'_, Database>) -> Result<(), String> {
    database.update_world_clock(id, custom_label.as_deref())
}

#[tauri::command]
pub fn reorder_world_clocks(ids: Vec<i64>, database: State<'_, Database>) -> Result<(), String> {
    database.reorder_world_clocks(&ids)
}

#[tauri::command]
pub fn clock_hour_format(database: State<'_, Database>) -> Result<String, String> {
    database.clock_preference("hour_format", "24")
}

#[tauri::command]
pub fn set_clock_hour_format(format: String, database: State<'_, Database>) -> Result<(), String> {
    database.set_clock_preference("hour_format", &format)
}

#[tauri::command]
pub fn timezone_catalog() -> Vec<String> {
    chrono_tz::TZ_VARIANTS.iter().map(|zone| zone.name().to_string()).collect()
}

#[tauri::command]
pub fn delete_world_clock(id: i64, database: State<'_, Database>) -> Result<(), String> {
    database.delete_world_clock(id).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn store_credential(
    provider: String,
    account_id: String,
    secret: String,
    database: State<'_, Database>,
    vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<String, String> {
    let credential_ref = crate::vault::OsCredentialVault::new_reference();
    vault.store(&credential_ref, &secret)?;
    if let Err(error) = database.save_credential_reference(&provider, &account_id, &credential_ref) {
        let _ = vault.delete(&credential_ref);
        return Err(error);
    }
    Ok(credential_ref)
}

#[tauri::command]
pub fn delete_credential(
    provider: String,
    account_id: String,
    database: State<'_, Database>,
    vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<(), String> {
    let Some(credential_ref) = database.credential_reference(&provider, &account_id)? else {
        return Ok(());
    };
    vault.delete(&credential_ref)?;
    database.delete_credential_reference(&provider, &account_id)?;
    Ok(())
}

 
#[tauri::command]
pub fn connect_google_account(
    client_id: String,
    app: AppHandle,
    database: State<'_, Database>,
    vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<ProviderAccountSummary, String> {
    let (identity, token_bundle) = crate::google_oauth::authorize(&app, &client_id)?;

    // A Google OAuth client ID is a public application identifier, not a secret.
    database.set_app_preference("google_oauth_client_id", client_id.trim())?;

    let account_id = database.upsert_provider_account("google", &identity.subject, &identity.display_name)?;
    let credential_ref = crate::vault::OsCredentialVault::new_reference();
    vault.store(&credential_ref, &token_bundle)?;

    let previous_ref = database.credential_reference("google", &account_id)?;
    if let Err(error) = database.save_credential_reference("google", &account_id, &credential_ref) {
        let _ = vault.delete(&credential_ref);
        return Err(error);
    }
    if let Some(previous_ref) = previous_ref {
        let _ = vault.delete(&previous_ref);
    }

    database.list_provider_accounts("google")?
        .into_iter()
        .find(|account| account.id == account_id)
        .ok_or_else(|| "Google account connected but could not be loaded".to_string())
}

#[tauri::command]
pub fn list_google_accounts(
    database: State<'_, Database>,
) -> Result<Vec<ProviderAccountSummary>, String> {
    database.list_provider_accounts("google")
}
