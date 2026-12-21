use chrono::{Local, SecondsFormat};
use serde::Serialize;
use tauri::{AppHandle, State};

use crate::storage::{CalendarSummary, Database, ProviderAccountSummary, WorldClock};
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


#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarSyncSummary {
    account_id: String,
    calendar_id: String,
    changed_events: usize,
    removed_events: usize,
    full_resync: bool,
}

async fn google_credentials(
    account_id: &str,
    database: &Database,
    vault: &crate::vault::OsCredentialVault,
) -> Result<(String, String), String> {
    use crate::vault::CredentialVault;
    let credential_ref = database.credential_reference("google", account_id)?
        .ok_or_else(|| "Google credentials are missing. Reconnect this account.".to_string())?;
    let serialized = vault.retrieve(&credential_ref)?;
    let client_id = database.app_preference("google_oauth_client_id")?
        .ok_or_else(|| "Google OAuth client ID is missing. Reconnect this account.".to_string())?;
    let (tokens, changed) = crate::google_oauth::refresh_if_needed(&client_id, &serialized).await
        .map_err(|error| {
            if error.contains("Reconnect") || error.contains("revoked") {
                let _ = database.set_provider_account_status(account_id, "reauth_required");
            }
            error
        })?;
    if changed {
        let serialized = serde_json::to_string(&tokens)
            .map_err(|_| "Could not serialize refreshed Google credentials".to_string())?;
        vault.store(&credential_ref, &serialized)?;
    }
    Ok((tokens.access_token, credential_ref))
}

fn google_error_message(error: crate::providers::ProviderError) -> String {
    use crate::providers::ProviderError::*;
    match error {
        AuthenticationRequired => "Google authorization expired. Reconnect this account.".into(),
        PermissionDenied => "Google denied calendar access. Check the account's calendar permissions.".into(),
        RateLimited { retry_after_seconds: Some(seconds) } => format!("Google is rate limiting Chronos. Retry in about {seconds} seconds."),
        RateLimited { retry_after_seconds: None } => "Google is rate limiting Chronos. Try again shortly.".into(),
        CursorInvalid => "Google sync cursor expired; a full resync is required.".into(),
        NetworkUnavailable => "Could not reach Google Calendar. Check your internet connection.".into(),
        ProviderUnavailable => "Google Calendar is temporarily unavailable. Try again later.".into(),
        InvalidResponse => "Google returned calendar data Chronos could not understand.".into(),
        UnsupportedOperation => "This Google Calendar operation is not supported.".into(),
        Other(message) => format!("Google Calendar error: {message}"),
    }
}

#[tauri::command]
pub async fn list_google_calendars(
    account_id: String,
    database: State<'_, Database>,
    vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<Vec<CalendarSummary>, String> {
    let (access_token, _) = google_credentials(&account_id, &database, &vault).await?;
    let calendars = crate::google_calendar::GoogleCalendarApi::default()
        .list_calendars(&access_token).await.map_err(google_error_message)?;
    database.save_provider_calendars(&account_id, &calendars)
}

#[tauri::command]
pub fn set_google_calendar_selected(
    account_id: String,
    calendar_id: String,
    selected: bool,
    database: State<'_, Database>,
) -> Result<(), String> {
    database.set_calendar_selected(&account_id, &calendar_id, selected)
}

async fn sync_one_google_calendar(
    account_id: String,
    calendar_id: String,
    database: &Database,
    vault: &crate::vault::OsCredentialVault,
) -> Result<CalendarSyncSummary, String> {
    let (access_token, _) = google_credentials(&account_id, database, vault).await?;
    let calendars = database.list_calendars(&account_id)?;
    let calendar = calendars.into_iter().find(|item| item.id == calendar_id)
        .ok_or_else(|| "Calendar not found for this Google account".to_string())?;
    if !calendar.is_selected {
        return Err("Select this calendar before syncing it".into());
    }
    let provider_calendar = crate::domain::ProviderCalendar {
        provider_calendar_id: calendar.provider_calendar_id.clone(),
        name: calendar.name.clone(),
        description: None,
        color: calendar.color.clone(),
        access_role: None,
        is_primary: calendar.is_primary,
    };
    let fingerprint = crate::google_calendar::SYNC_QUERY_FINGERPRINT;
    let cursor = database.sync_cursor(&account_id, &calendar_id, fingerprint)?;
    let mut full_resync = cursor.is_none();
    let api = crate::google_calendar::GoogleCalendarApi::default();
    let batch = match api.sync_calendar(&access_token, &account_id, &provider_calendar, cursor.as_deref()).await {
        Ok(batch) => batch,
        Err(crate::providers::ProviderError::CursorInvalid) if cursor.is_some() => {
            database.clear_sync_cursor(&account_id, &calendar_id, fingerprint)?;
            full_resync = true;
            api.sync_calendar(&access_token, &account_id, &provider_calendar, None).await
                .map_err(google_error_message)?
        }
        Err(error) => {
            if matches!(&error, crate::providers::ProviderError::AuthenticationRequired) {
                let _ = database.set_provider_account_status(&account_id, "reauth_required");
            }
            return Err(google_error_message(error));
        }
    };
    let next_cursor = batch.next_cursor.as_deref()
        .ok_or_else(|| "Google did not return a sync cursor; existing local data was left unchanged".to_string())?;
    let changed_events = batch.changed_events.len();
    let removed_events = batch.removed_events.len();
    database.persist_google_sync(
        &account_id, &calendar_id, fingerprint,
        &batch.changed_events, &batch.removed_events, next_cursor,
    )?;
    Ok(CalendarSyncSummary {
        account_id, calendar_id, changed_events, removed_events, full_resync,
    })
}


#[tauri::command]
pub async fn sync_google_calendar(
    account_id: String,
    calendar_id: String,
    database: State<'_, Database>,
    vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<CalendarSyncSummary, String> {
    sync_one_google_calendar(account_id, calendar_id, &database, &vault).await
}

#[tauri::command]
pub async fn sync_selected_google_calendars(
    account_id: String,
    database: State<'_, Database>,
    vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<Vec<CalendarSyncSummary>, String> {
    let calendars = database.list_calendars(&account_id)?;
    let mut results = Vec::new();
    for calendar in calendars.into_iter().filter(|item| item.is_selected) {
        results.push(sync_one_google_calendar(
            account_id.clone(), calendar.id, &database, &vault,
        ).await?);
    }
    Ok(results)
}



#[tauri::command]
pub fn connect_microsoft_account(
    client_id: String,
    app: AppHandle,
    database: State<'_, Database>,
    vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<ProviderAccountSummary, String> {
    let (identity, token_bundle) = crate::microsoft_oauth::authorize(&app, &client_id)?;
    database.set_app_preference("microsoft_oauth_client_id", client_id.trim())?;
    let account_id = database.upsert_provider_account("microsoft", &identity.subject, &identity.display_name)?;
    let credential_ref = crate::vault::OsCredentialVault::new_reference();
    vault.store(&credential_ref, &token_bundle)?;
    let previous_ref = database.credential_reference("microsoft", &account_id)?;
    if let Err(error) = database.save_credential_reference("microsoft", &account_id, &credential_ref) {
        let _ = vault.delete(&credential_ref);
        return Err(error);
    }
    if let Some(previous_ref) = previous_ref { let _ = vault.delete(&previous_ref); }
    database.list_provider_accounts("microsoft")?.into_iter().find(|account| account.id == account_id)
        .ok_or_else(|| "Microsoft account connected but could not be loaded".to_string())
}

#[tauri::command]
pub fn list_microsoft_accounts(database: State<'_, Database>) -> Result<Vec<ProviderAccountSummary>, String> {
    database.list_provider_accounts("microsoft")
}

async fn microsoft_credentials(
    account_id: &str, database: &Database, vault: &crate::vault::OsCredentialVault,
) -> Result<String, String> {
    use crate::vault::CredentialVault;
    let credential_ref = database.credential_reference("microsoft", account_id)?
        .ok_or_else(|| "Microsoft credentials are missing. Reconnect this account.".to_string())?;
    let serialized = vault.retrieve(&credential_ref)?;
    let client_id = database.app_preference("microsoft_oauth_client_id")?
        .ok_or_else(|| "Microsoft application ID is missing. Reconnect this account.".to_string())?;
    let (tokens, changed) = crate::microsoft_oauth::refresh_if_needed(&client_id, &serialized).await
        .map_err(|error| {
            if error.contains("Reconnect") || error.contains("revoked") {
                let _ = database.set_provider_account_status(account_id, "reauth_required");
            }
            error
        })?;
    if changed {
        let serialized = serde_json::to_string(&tokens).map_err(|_| "Could not serialize refreshed Microsoft credentials".to_string())?;
        vault.store(&credential_ref, &serialized)?;
    }
    Ok(tokens.access_token)
}

fn microsoft_error_message(error: crate::providers::ProviderError) -> String {
    use crate::providers::ProviderError::*;
    match error {
        AuthenticationRequired => "Microsoft authorization expired. Reconnect this account.".into(),
        PermissionDenied => "Microsoft denied calendar access. Check the account's calendar permissions.".into(),
        RateLimited { retry_after_seconds: Some(seconds) } => format!("Microsoft Graph is rate limiting Chronos. Retry in about {seconds} seconds."),
        RateLimited { retry_after_seconds: None } => "Microsoft Graph is rate limiting Chronos. Try again shortly.".into(),
        CursorInvalid => "Microsoft calendar delta state expired; a full resync is required.".into(),
        NetworkUnavailable => "Could not reach Microsoft Graph. Check your internet connection.".into(),
        ProviderUnavailable => "Microsoft Graph is temporarily unavailable. Try again later.".into(),
        InvalidResponse => "Microsoft Graph returned calendar data Chronos could not understand.".into(),
        UnsupportedOperation => "This Microsoft Calendar operation is not supported.".into(),
        Other(message) => format!("Microsoft Graph error: {message}"),
    }
}

#[tauri::command]
pub async fn list_microsoft_calendars(
    account_id: String, database: State<'_, Database>, vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<Vec<CalendarSummary>, String> {
    let token = microsoft_credentials(&account_id, &database, &vault).await?;
    let calendars = crate::microsoft_calendar::MicrosoftCalendarApi::default()
        .list_calendars(&token).await.map_err(microsoft_error_message)?;
    database.save_provider_calendars(&account_id, &calendars)
}

#[tauri::command]
pub fn set_microsoft_calendar_selected(
    account_id: String, calendar_id: String, selected: bool, database: State<'_, Database>,
) -> Result<(), String> {
    database.set_calendar_selected(&account_id, &calendar_id, selected)
}

async fn sync_one_microsoft_calendar(
    account_id: String, calendar_id: String, database: &Database, vault: &crate::vault::OsCredentialVault,
) -> Result<CalendarSyncSummary, String> {
    let token = microsoft_credentials(&account_id, database, vault).await?;
    let calendars = database.list_calendars(&account_id)?;
    let calendar = calendars.into_iter().find(|item| item.id == calendar_id)
        .ok_or_else(|| "Calendar not found for this Microsoft account".to_string())?;
    if !calendar.is_selected { return Err("Select this calendar before syncing it".into()); }
    let provider_calendar = crate::domain::ProviderCalendar {
        provider_calendar_id: calendar.provider_calendar_id.clone(), name: calendar.name.clone(),
        description: None, color: calendar.color.clone(), access_role: None, is_primary: calendar.is_primary,
    };
    let fingerprint = crate::microsoft_calendar::SYNC_QUERY_FINGERPRINT;
    let cursor = database.sync_cursor(&account_id, &calendar_id, fingerprint)?;
    let mut full_resync = cursor.is_none();
    let api = crate::microsoft_calendar::MicrosoftCalendarApi::default();
    let batch = match api.sync_calendar(&token, &account_id, &provider_calendar, cursor.as_deref()).await {
        Ok(batch) => batch,
        Err(crate::providers::ProviderError::CursorInvalid) if cursor.is_some() => {
            database.clear_sync_cursor(&account_id, &calendar_id, fingerprint)?;
            full_resync = true;
            api.sync_calendar(&token, &account_id, &provider_calendar, None).await.map_err(microsoft_error_message)?
        }
        Err(error) => {
            if matches!(&error, crate::providers::ProviderError::AuthenticationRequired) {
                let _ = database.set_provider_account_status(&account_id, "reauth_required");
            }
            return Err(microsoft_error_message(error));
        }
    };
    let next_cursor = batch.next_cursor.as_deref()
        .ok_or_else(|| "Microsoft Graph did not return a delta link; existing local data was left unchanged".to_string())?;
    let changed_events = batch.changed_events.len();
    let removed_events = batch.removed_events.len();
    database.persist_google_sync(&account_id, &calendar_id, fingerprint, &batch.changed_events, &batch.removed_events, next_cursor)?;
    Ok(CalendarSyncSummary { account_id, calendar_id, changed_events, removed_events, full_resync })
}

#[tauri::command]
pub async fn sync_microsoft_calendar(
    account_id: String, calendar_id: String, database: State<'_, Database>, vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<CalendarSyncSummary, String> {
    sync_one_microsoft_calendar(account_id, calendar_id, &database, &vault).await
}

#[tauri::command]
pub async fn disconnect_microsoft_account(
    account_id: String, database: State<'_, Database>, vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<(), String> {
    use crate::vault::CredentialVault;
    if let Some(reference) = database.credential_reference("microsoft", &account_id)? {
        let serialized = vault.retrieve(&reference)?;
        crate::microsoft_oauth::revoke_tokens(&serialized).await?;
        vault.delete(&reference)?;
        database.delete_credential_reference("microsoft", &account_id)?;
    }
    database.disconnect_provider_account(&account_id)
}

#[tauri::command]
pub async fn disconnect_google_account(
    account_id: String,
    database: State<'_, Database>,
    vault: State<'_, crate::vault::OsCredentialVault>,
) -> Result<(), String> {
    use crate::vault::CredentialVault;
    let credential_ref = database.credential_reference("google", &account_id)?;
    if let Some(reference) = credential_ref {
        let serialized = vault.retrieve(&reference)?;
        crate::google_oauth::revoke_tokens(&serialized).await?;
        vault.delete(&reference)?;
        database.delete_credential_reference("google", &account_id)?;
    }
    database.disconnect_provider_account(&account_id)
}


const APPLE_EVENTKIT_SYNC_FINGERPRINT: &str = "apple-eventkit-v1:full-snapshot:365d-back-730d-forward";

fn require_apple_account(account_id: &str, database: &Database) -> Result<(), String> {
    if database.list_provider_accounts("apple_eventkit")?.iter().any(|account| account.id == account_id) {
        Ok(())
    } else {
        Err("Apple Calendar is not connected on this Mac. Connect it again to continue.".into())
    }
}

#[tauri::command]
pub fn connect_apple_account(database: State<'_, Database>) -> Result<ProviderAccountSummary, String> {
    crate::apple_eventkit::request_access()?;
    let account_id = database.upsert_provider_account(
        "apple_eventkit",
        "local-event-store",
        "Apple Calendar (This Mac)",
    )?;
    database.list_provider_accounts("apple_eventkit")?
        .into_iter()
        .find(|account| account.id == account_id)
        .ok_or_else(|| "Apple Calendar access was granted but the local account could not be loaded.".into())
}

#[tauri::command]
pub fn list_apple_accounts(database: State<'_, Database>) -> Result<Vec<ProviderAccountSummary>, String> {
    database.list_provider_accounts("apple_eventkit")
}

#[tauri::command]
pub fn list_apple_calendars(
    account_id: String,
    database: State<'_, Database>,
) -> Result<Vec<CalendarSummary>, String> {
    require_apple_account(&account_id, &database)?;
    let calendars = crate::apple_eventkit::list_calendars()?;
    database.save_provider_calendars(&account_id, &calendars)
}

#[tauri::command]
pub fn set_apple_calendar_selected(
    account_id: String,
    calendar_id: String,
    selected: bool,
    database: State<'_, Database>,
) -> Result<(), String> {
    require_apple_account(&account_id, &database)?;
    database.set_calendar_selected(&account_id, &calendar_id, selected)
}

#[tauri::command]
pub fn sync_apple_calendar(
    account_id: String,
    calendar_id: String,
    database: State<'_, Database>,
) -> Result<CalendarSyncSummary, String> {
    require_apple_account(&account_id, &database)?;
    let calendar = database.list_calendars(&account_id)?
        .into_iter()
        .find(|item| item.id == calendar_id)
        .ok_or_else(|| "Apple calendar not found. Refresh the calendar list.".to_string())?;
    if !calendar.is_selected {
        return Err("Select this Apple calendar before syncing it.".into());
    }

    // EventKit has no durable delta token. Fetch a bounded full snapshot and
    // atomically replace the cached events so deletions and edits are reflected.
    let events = crate::apple_eventkit::fetch_events(&account_id, &calendar.provider_calendar_id)?;
    database.clear_sync_cursor(&account_id, &calendar_id, APPLE_EVENTKIT_SYNC_FINGERPRINT)?;
    let changed_events = events.len();
    let next_cursor = chrono::Utc::now().to_rfc3339();
    database.persist_google_sync(
        &account_id,
        &calendar_id,
        APPLE_EVENTKIT_SYNC_FINGERPRINT,
        &events,
        &[],
        &next_cursor,
    )?;

    Ok(CalendarSyncSummary {
        account_id,
        calendar_id,
        changed_events,
        removed_events: 0,
        full_resync: true,
    })
}

#[tauri::command]
pub fn disconnect_apple_account(
    account_id: String,
    database: State<'_, Database>,
) -> Result<(), String> {
    require_apple_account(&account_id, &database)?;
    // This removes Chronos' local cache only; it does not remove calendars or
    // events from the user's macOS Calendar database.
    database.disconnect_provider_account(&account_id)
}
