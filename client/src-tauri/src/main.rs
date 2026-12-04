#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod files;
mod host;
mod input;
mod network;
mod screen;
mod state;
mod storage;
mod updater;
mod viewer;

#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex};
use tauri::Manager;
use tokio::sync::Mutex as AsyncMutex;

use state::{new_pairing_code, AppState, InnerState};
use storage::{get_or_create_device_id, init_db, resolve_data_dir};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let dir = resolve_data_dir(app)?;
            let inbox = dir.join("Received");
            std::fs::create_dir_all(&inbox)?;

            let db = init_db(&dir.join("nexusdesk.db"))?;
            let id = get_or_create_device_id(&db)?;

            let shared = Arc::new(AppState {
                inner: Mutex::new(InnerState {
                    id,
                    code: new_pairing_code(),
                    listening: false,
                    pending: None,
                    decision: None,
                    active: None,
                    db,
                }),
                listener: AsyncMutex::new(None),
                viewer: AsyncMutex::new(None),
                inbox,
            });
            app.manage(shared.clone());
            tauri::async_runtime::spawn(async move {
                let _ = host::start_host_listener(shared).await;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::rotate_code,
            commands::consent,
            commands::start_host,
            commands::stop_host,
            commands::connect,
            commands::frame,
            commands::heartbeat,
            commands::remote_input,
            commands::disconnect,
            commands::transfer,
            commands::list_remote_files,
            commands::clipboard,
            commands::device_update,
            commands::check_update,
            commands::install_update
        ])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar NexusDesk");
}
