mod commands;
mod domain;
mod providers;
mod google_oauth;
mod google_calendar;
mod microsoft_oauth;
mod microsoft_calendar;
mod apple_eventkit;
mod storage;
mod vault;
mod security;

use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    Emitter, Manager, WindowEvent,
};

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let database = storage::Database::new(app_data_dir.join("chronos.sqlite"))?;
            app.manage(database);
            app.manage(vault::OsCredentialVault::default());

            let open = MenuItem::with_id(app, "open", "Open Chronos", true, None::<&str>)?;
            let separator = PredefinedMenuItem::separator(app)?;
            let quit = MenuItem::with_id(app, "quit", "Quit Chronos", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &separator, &quit])?;
            let decoder = png::Decoder::new(std::io::Cursor::new(include_bytes!("../icons/icon.png")));
            let mut reader = decoder.read_info()?;
            let buffer_size = reader.output_buffer_size().ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid tray icon PNG"))?;
            let mut pixels = vec![0; buffer_size];
            let info = reader.next_frame(&mut pixels)?;
            let icon = Image::new_owned(pixels[..info.buffer_size()].to_vec(), info.width, info.height);

            TrayIconBuilder::with_id("chronos-tray")
                .icon(icon)
                .tooltip("Chronos")
                .menu(&menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::system_clock,
            commands::desktop_capabilities,
            commands::set_launch_at_login,
            commands::launch_at_login_enabled,
            commands::list_world_clocks,
            commands::add_world_clock,
            commands::delete_world_clock,
            commands::update_world_clock,
            commands::reorder_world_clocks,
            commands::clock_hour_format,
            commands::set_clock_hour_format,
            commands::timezone_catalog,
            commands::store_credential,
            commands::delete_credential,
            commands::connect_google_account,
            commands::list_google_accounts,
            commands::disconnect_google_account,
            commands::list_google_calendars,
            commands::set_google_calendar_selected,
            commands::sync_google_calendar,
            commands::sync_selected_google_calendars,
            commands::connect_microsoft_account,
            commands::list_microsoft_accounts,
            commands::disconnect_microsoft_account,
            commands::list_microsoft_calendars,
            commands::set_microsoft_calendar_selected,
            commands::sync_microsoft_calendar,
            commands::connect_apple_account,
            commands::list_apple_accounts,
            commands::list_apple_calendars,
            commands::set_apple_calendar_selected,
            commands::sync_apple_calendar,
            commands::disconnect_apple_account,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Chronos");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Resumed = event {
            let _ = app_handle.emit("chronos://system-resumed", ());
        }
    });
}
