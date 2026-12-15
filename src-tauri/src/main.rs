// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod config;
mod menu;

use tracing_subscriber::EnvFilter;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_env("HEADSPACE_LOG").unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(config::AppConfig::load())
        .menu(menu::build)
        .on_menu_event(|app, event| menu::forward_event(app, event.id().as_ref()))
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            config::settings_get,
            config::settings_save,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Headspace");
}
