mod commands;
mod domain;
mod storage;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;
            let database = storage::Database::new(app_data_dir.join("chronos.sqlite"))?;
            app.manage(database);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::system_clock,
            commands::list_world_clocks,
            commands::add_world_clock,
            commands::delete_world_clock,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Chronos");
}
