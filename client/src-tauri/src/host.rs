//! Host TCP listener, Noise authentication, consent gating, and remote request dispatch.

use anyhow::{bail, ensure, Result};
use std::time::Duration;
use tokio::{
    net::{TcpListener, TcpStream},
    sync::oneshot,
    time::timeout,
};

use nexus_core::{Channel, Message, Permissions};

use crate::{
    files::{list_inbox_files, read_inbox_file, save_file},
    input::InputGuard,
    network::spawn_lan_discovery,
    screen::{capture_primary_screen, FrameUpdate, ScreenFeed},
    state::{
        new_pairing_code, AppState, HostTasks, PendingRequest, SharedApp, CLIPBOARD_LIMIT,
        MAX_NAME_LEN, PORT,
    },
    storage::record_audit,
};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(8);
const CONSENT_TIMEOUT: Duration = Duration::from_secs(60);
const SESSION_IO_TIMEOUT: Duration = Duration::from_secs(15);
const AUTH_THROTTLE: Duration = Duration::from_secs(1);

/// Ensures transient session state (`active`, `pending`, `decision`) is cleared if `serve_client` exits or aborts.
struct HostGuard(SharedApp);

impl Drop for HostGuard {
    fn drop(&mut self) {
        if let Ok(mut inner) = self.0.inner.lock() {
            inner.active = None;
            inner.pending = None;
            inner.decision = None;
        }
    }
}

/// Starts the single-session TCP host listener and LAN ID responder if not already running.
pub async fn start_host_listener(app: SharedApp) -> Result<()> {
    let mut handle = app.listener.lock().await;
    if handle.is_some() {
        return Ok(());
    }

    let listener = TcpListener::bind(("0.0.0.0", PORT)).await?;
    let device_id = {
        let mut inner = app.lock_inner()?;
        inner.listening = true;
        inner.id.clone()
    };

    let discovery = spawn_lan_discovery(app.clone(), device_id);
    let shared = app.clone();
    let listener_task = tokio::spawn(async move {
        // One host session at a time. Dropping this task also drops the connection and input guard.
        loop {
            let Ok((socket, peer)) = listener.accept().await else {
                break;
            };
            let _ = serve_client(socket, peer.to_string(), shared.clone()).await;
            tokio::time::sleep(AUTH_THROTTLE).await; // global authentication attempt throttle
        }
        if let Ok(mut inner) = shared.inner.lock() {
            inner.listening = false;
        }
    });

    *handle = Some(HostTasks {
        listener: listener_task,
        discovery,
    });

    Ok(())
}

/// Stops the host listener and discovery tasks, clears transient state, and rotates the pairing code.
pub async fn stop_host_listener(app: &SharedApp) -> Result<()> {
    if let Some(tasks) = app.listener.lock().await.take() {
        tasks.discovery.abort();
        tasks.listener.abort();
        let _ = tasks.discovery.await;
        let _ = tasks.listener.await;
    }

    let mut inner = app.lock_inner()?;
    inner.listening = false;
    inner.active = None;
    inner.pending = None;
    inner.decision = None;
    inner.code = new_pairing_code();
    Ok(())
}

/// Authenticates one incoming peer, requests user consent, and serves authorized requests until disconnect.
pub async fn serve_client(socket: TcpStream, peer: String, app: SharedApp) -> Result<()> {
    let _guard = HostGuard(app.clone());
    let code = app.lock_inner()?.code.clone();
    let key = nexus_core::pairing_key(&code)?;

    let mut channel = timeout(HANDSHAKE_TIMEOUT, Channel::handshake(socket, &key, false)).await??;
    {
        let mut inner = app.lock_inner()?;
        ensure!(inner.code == code, "Código revocado");
        inner.code = new_pairing_code();
    }

    let hello = timeout(HANDSHAKE_TIMEOUT, channel.recv()).await??;
    let Message::Hello { name } = hello else {
        bail!("Se esperaba saludo");
    };
    ensure!(
        name.len() <= MAX_NAME_LEN && !name.chars().any(char::is_control),
        "Nombre inválido"
    );

    let rx = {
        let (tx, rx) = oneshot::channel();
        let mut inner = app.lock_inner()?;
        inner.pending = Some(PendingRequest {
            name: name.clone(),
            peer: peer.clone(),
        });
        inner.decision = Some(tx);
        rx
    };

    let Some(permissions) = timeout(CONSENT_TIMEOUT, rx).await?? else {
        channel.send(&Message::Denied).await?;
        return Ok(());
    };

    channel
        .send(&Message::Accepted(permissions.clone()))
        .await?;
    {
        let mut inner = app.lock_inner()?;
        inner.active = Some(format!("{name} · {peer}"));
        record_audit(&inner.db, &peer, "accepted")?;
    }

    let mut input = InputGuard::default();
    let mut screen_feed = permissions.screen.then(ScreenFeed::start);
    loop {
        let request = timeout(SESSION_IO_TIMEOUT, channel.recv()).await??;
        if matches!(request, Message::Bye) {
            break;
        }
        let response = if matches!(request, Message::Frame) && permissions.screen {
            match screen_feed
                .as_mut()
                .expect("screen feed initialized when screen permission is granted")
                .next_frame()
                .await
            {
                Ok(FrameUpdate::Image(frame)) => Message::Image {
                    jpeg: frame.jpeg.clone(),
                    width: frame.width,
                    height: frame.height,
                },
                Ok(FrameUpdate::Unchanged) => Message::Ok,
                Err(error) => Message::Error(error.to_string()),
            }
        } else {
            match handle_request(request, &permissions, &app, &mut input) {
                Ok(message) => message,
                Err(error) => Message::Error(error.to_string()),
            }
        };
        timeout(SESSION_IO_TIMEOUT, channel.send(&response)).await??;
    }

    let inner = app.lock_inner()?;
    record_audit(&inner.db, &peer, "disconnected")?;
    Ok(())
}

/// Validates session permissions for a single incoming protocol message and executes it.
pub fn handle_request(
    message: Message,
    permissions: &Permissions,
    app: &AppState,
    input: &mut InputGuard,
) -> Result<Message> {
    match message {
        Message::Ping => Ok(Message::Ok),
        Message::Frame => {
            ensure!(permissions.screen, "No se concedió permiso de pantalla");
            let (jpeg, width, height) = capture_primary_screen()?;
            Ok(Message::Image {
                jpeg,
                width,
                height,
            })
        }
        Message::Key { vk, down } => {
            ensure!(permissions.keyboard, "Teclado no autorizado");
            input.key(vk, down)?;
            Ok(Message::Ok)
        }
        Message::Pointer {
            x,
            y,
            button,
            down,
            wheel,
        } => {
            ensure!(permissions.mouse, "Ratón no autorizado");
            input.pointer(x, y, button, down, wheel)?;
            Ok(Message::Ok)
        }
        Message::ClipboardGet => {
            ensure!(permissions.clipboard, "Portapapeles no autorizado");
            let text = arboard::Clipboard::new()?.get_text()?;
            ensure!(text.len() <= CLIPBOARD_LIMIT, "Texto demasiado grande");
            Ok(Message::Text(text))
        }
        Message::ClipboardSet(text) => {
            ensure!(
                permissions.clipboard && text.len() <= CLIPBOARD_LIMIT,
                "Portapapeles no autorizado o texto demasiado grande"
            );
            arboard::Clipboard::new()?.set_text(text)?;
            Ok(Message::Ok)
        }
        Message::PutFile {
            name,
            bytes,
            sha256,
        } => {
            ensure!(permissions.files, "Archivos no autorizados");
            save_file(&app.inbox, &name, &bytes, &sha256)?;
            Ok(Message::Ok)
        }
        Message::ListFiles => {
            ensure!(permissions.files, "Archivos no autorizados");
            Ok(Message::Files(list_inbox_files(&app.inbox)?))
        }
        Message::GetFile(name) => {
            ensure!(permissions.files, "Archivo no autorizado");
            let (bytes, sha256) = read_inbox_file(&app.inbox, &name)?;
            Ok(Message::File {
                name,
                bytes,
                sha256,
            })
        }
        _ => bail!("Solicitud no válida para esta sesión"),
    }
}
