//! Viewer-side encrypted session lifecycle and RPC exchange.

use anyhow::{bail, ensure, Context, Result};
use std::time::Duration;
use tokio::{net::TcpStream, time::timeout};

use nexus_core::{Channel, Message, Permissions};

use crate::{
    network::resolve_target_ip,
    state::{AppState, SharedApp, PORT},
    storage::upsert_device,
};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(8);
const AUTH_RESPONSE_TIMEOUT: Duration = Duration::from_secs(65);
const RPC_TIMEOUT: Duration = Duration::from_secs(12);
const BYE_TIMEOUT: Duration = Duration::from_secs(1);

/// Establishes an encrypted Noise connection to a literal IP or LAN 9-digit ID and awaits consent.
pub async fn connect_to_host(
    app: &SharedApp,
    address: String,
    code: String,
) -> Result<Permissions> {
    let ip = resolve_target_ip(&address).await?;
    let key = nexus_core::pairing_key(&code)?;

    let mut slot = app.viewer.lock().await;
    ensure!(slot.is_none(), "Desconecta la sesión actual primero");

    let socket = timeout(CONNECT_TIMEOUT, TcpStream::connect((ip, PORT)))
        .await
        .with_context(|| {
            format!(
                "No se pudo conectar con {ip}:{PORT} (tiempo agotado). Verifica que el receptor esté iniciado y que el firewall de Windows permita NexusDesk en la red privada."
            )
        })??;
    let mut channel = timeout(CONNECT_TIMEOUT, Channel::handshake(socket, &key, true)).await??;

    let name = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "NexusDesk".into());
    channel.send(&Message::Hello { name }).await?;

    let response = timeout(AUTH_RESPONSE_TIMEOUT, channel.recv()).await??;
    let Message::Accepted(permissions) = response else {
        bail!("El receptor rechazó la sesión");
    };

    upsert_device(&app.lock_inner()?.db, &ip.to_string())?;
    *slot = Some(channel);
    Ok(permissions)
}

/// Sends one request over the active viewer session and clears the session on transport/timeout failure.
pub async fn exchange_message(app: &AppState, request: Message) -> Result<Message> {
    let mut slot = app.viewer.lock().await;
    let channel = slot.as_mut().context("No hay sesión activa")?;

    let result = timeout(RPC_TIMEOUT, async {
        channel.send(&request).await?;
        channel.recv().await
    })
    .await;

    match result {
        Ok(Ok(Message::Error(err_msg))) => bail!(err_msg),
        Ok(Ok(message)) => Ok(message),
        Ok(Err(error)) => {
            *slot = None;
            Err(error)
        }
        Err(elapsed) => {
            *slot = None;
            Err(elapsed.into())
        }
    }
}

/// Gracefully notifies the remote host (best effort) and clears the active viewer channel.
pub async fn disconnect_viewer(app: &AppState) {
    if let Some(mut channel) = app.viewer.lock().await.take() {
        let _ = timeout(BYE_TIMEOUT, channel.send(&Message::Bye)).await;
    }
}
