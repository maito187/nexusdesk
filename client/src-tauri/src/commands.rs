//! Tauri IPC command handlers exposed to the React frontend.

use anyhow::{bail, ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::time::Instant;
use tauri::{ipc::Response, State};

use nexus_core::{Message, Permissions};

use crate::{
    files::{read_limited, save_file},
    host::{start_host_listener, stop_host_listener},
    network::local_ipv4_addresses,
    state::{
        err_string, new_pairing_code, ConnectResult, SessionStatus, SharedApp, CLIPBOARD_LIMIT,
    },
    storage::{list_devices, update_device_record},
    updater::{check_for_update, download_and_launch_installer, UpdateInfo},
    viewer::{connect_to_host, disconnect_viewer, exchange_message},
};

#[tauri::command]
pub fn status(app: State<'_, SharedApp>) -> std::result::Result<SessionStatus, String> {
    let inner = app.lock_inner().map_err(err_string)?;
    Ok(SessionStatus {
        id: inner.id.clone(),
        code: inner.code.clone(),
        local_ips: local_ipv4_addresses(),
        listening: inner.listening,
        pending: inner.pending.clone(),
        active: inner.active.clone(),
        inbox: app.inbox.display().to_string(),
        devices: list_devices(&inner.db).map_err(err_string)?,
    })
}

#[tauri::command]
pub fn rotate_code(app: State<'_, SharedApp>) -> std::result::Result<(), String> {
    app.lock_inner().map_err(err_string)?.code = new_pairing_code();
    Ok(())
}

#[tauri::command]
pub fn consent(
    app: State<'_, SharedApp>,
    permissions: Option<Permissions>,
) -> std::result::Result<(), String> {
    let mut inner = app.lock_inner().map_err(err_string)?;
    let tx = inner.decision.take().ok_or("La solicitud ya caducó")?;
    inner.pending = None;
    tx.send(permissions)
        .map_err(|_| "La solicitud ya caducó".to_string())
}

#[tauri::command]
pub async fn start_host(app: State<'_, SharedApp>) -> std::result::Result<(), String> {
    start_host_listener(app.inner().clone())
        .await
        .map_err(err_string)
}

#[tauri::command]
pub async fn stop_host(app: State<'_, SharedApp>) -> std::result::Result<(), String> {
    stop_host_listener(app.inner()).await.map_err(err_string)?;
    start_host_listener(app.inner().clone())
        .await
        .map_err(err_string)
}

#[tauri::command]
pub async fn connect(
    app: State<'_, SharedApp>,
    address: Option<String>,
    code: String,
) -> std::result::Result<ConnectResult, String> {
    connect_to_host(app.inner(), address, code)
        .await
        .map_err(err_string)
}

#[tauri::command]
pub async fn frame(app: State<'_, SharedApp>) -> std::result::Result<Response, String> {
    let start = Instant::now();
    match exchange_message(&app, Message::Frame)
        .await
        .map_err(err_string)?
    {
        Message::Image {
            jpeg,
            width,
            height,
        } => {
            let roundtrip_ms = start.elapsed().as_millis().min(u32::MAX as u128) as u32;
            let mut packet = Vec::with_capacity(12 + jpeg.len());
            packet.extend_from_slice(&width.to_le_bytes());
            packet.extend_from_slice(&height.to_le_bytes());
            packet.extend_from_slice(&roundtrip_ms.to_le_bytes());
            packet.extend_from_slice(&jpeg);
            Ok(Response::new(packet))
        }
        Message::Ok => Ok(Response::new(Vec::new())),
        _ => Err("Respuesta de pantalla inválida".into()),
    }
}

#[tauri::command]
pub async fn heartbeat(app: State<'_, SharedApp>) -> std::result::Result<(), String> {
    exchange_message(&app, Message::Ping)
        .await
        .map_err(err_string)?;
    Ok(())
}

#[tauri::command]
pub async fn remote_input(
    app: State<'_, SharedApp>,
    message: Message,
) -> std::result::Result<(), String> {
    if !matches!(message, Message::Key { .. } | Message::Pointer { .. }) {
        return Err("Entrada inválida".into());
    }
    exchange_message(&app, message).await.map_err(err_string)?;
    Ok(())
}

#[tauri::command]
pub async fn disconnect(app: State<'_, SharedApp>) -> std::result::Result<(), String> {
    disconnect_viewer(&app).await;
    Ok(())
}

#[tauri::command]
pub async fn transfer(
    app: State<'_, SharedApp>,
    receive: Option<String>,
) -> std::result::Result<String, String> {
    let result: Result<String> = async {
        if let Some(name) = receive {
            let response = exchange_message(&app, Message::GetFile(name)).await?;
            let Message::File {
                name,
                bytes,
                sha256,
            } = response
            else {
                bail!("Respuesta inválida");
            };
            save_file(&app.inbox, &name, &bytes, &sha256)?;
            Ok(format!("Recibido en {}", app.inbox.join(name).display()))
        } else {
            let selected = rfd::AsyncFileDialog::new()
                .pick_file()
                .await
                .context("Selección cancelada")?;
            let name = selected.file_name();
            ensure!(nexus_core::safe_name(&name), "Nombre no permitido");
            let bytes = read_limited(selected.path())?;
            let sha256 = hex::encode(Sha256::digest(&bytes));
            exchange_message(
                &app,
                Message::PutFile {
                    name,
                    bytes,
                    sha256,
                },
            )
            .await?;
            Ok("Archivo enviado y verificado con SHA-256".into())
        }
    }
    .await;
    result.map_err(err_string)
}

#[tauri::command]
pub async fn list_remote_files(
    app: State<'_, SharedApp>,
) -> std::result::Result<Vec<String>, String> {
    match exchange_message(&app, Message::ListFiles)
        .await
        .map_err(err_string)?
    {
        Message::Files(names) => Ok(names),
        _ => Err("Respuesta inválida".into()),
    }
}

#[tauri::command]
pub async fn clipboard(app: State<'_, SharedApp>, send: bool) -> std::result::Result<(), String> {
    let result: Result<()> = async {
        if send {
            let text = arboard::Clipboard::new()?.get_text()?;
            ensure!(text.len() <= CLIPBOARD_LIMIT, "Texto demasiado grande");
            exchange_message(&app, Message::ClipboardSet(text)).await?;
        } else if let Message::Text(text) = exchange_message(&app, Message::ClipboardGet).await? {
            arboard::Clipboard::new()?.set_text(text)?;
        } else {
            bail!("Respuesta inválida");
        }
        Ok(())
    }
    .await;
    result.map_err(err_string)
}

#[tauri::command]
pub fn device_update(
    app: State<'_, SharedApp>,
    address: String,
    name: Option<String>,
    favorite: Option<bool>,
    delete: bool,
) -> std::result::Result<(), String> {
    let inner = app.lock_inner().map_err(err_string)?;
    update_device_record(&inner.db, &address, name.as_deref(), favorite, delete).map_err(err_string)
}

#[tauri::command]
pub async fn check_update() -> std::result::Result<UpdateInfo, String> {
    check_for_update().await.map_err(err_string)
}

#[tauri::command]
pub async fn install_update(
    app: tauri::AppHandle,
    download_url: String,
    asset_name: String,
) -> std::result::Result<(), String> {
    download_and_launch_installer(&app, &download_url, &asset_name)
        .await
        .map_err(err_string)
}
