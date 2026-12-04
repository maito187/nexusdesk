//! Shared application state, protocol DTOs, and pairing code helpers.

use anyhow::{anyhow, Result};
use rand::RngCore;
use rusqlite::Connection;
use serde::Serialize;
use std::{
    fmt::Display,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};
use tokio::{
    sync::{oneshot, Mutex as AsyncMutex},
    task::JoinHandle,
};

use nexus_core::{Channel, Permissions};

/// Default TCP port used for direct LAN / Tailscale connections.
pub const PORT: u16 = 47990;

/// Maximum UTF-8 byte length allowed for clipboard synchronization.
pub const CLIPBOARD_LIMIT: usize = 65_536;

/// Maximum length allowed for peer and device display names.
pub const MAX_NAME_LEN: usize = 100;

#[derive(Clone, Serialize)]
pub struct PendingRequest {
    pub name: String,
    pub peer: String,
}

#[derive(Clone, Serialize)]
pub struct DeviceRecord {
    pub address: String,
    pub name: String,
    pub last_seen: String,
    pub favorite: bool,
}

#[derive(Serialize)]
pub struct SessionStatus {
    pub id: String,
    pub code: String,
    pub local_ips: Vec<String>,
    pub listening: bool,
    pub pending: Option<PendingRequest>,
    pub active: Option<String>,
    pub inbox: String,
    pub devices: Vec<DeviceRecord>,
}

pub struct HostTasks {
    pub listener: JoinHandle<()>,
    pub discovery: JoinHandle<()>,
}

#[derive(Serialize)]
pub struct FramePayload {
    pub data: String,
    pub width: u32,
    pub height: u32,
    pub roundtrip_ms: u128,
    pub jpeg_bytes: usize,
}

pub struct InnerState {
    pub id: String,
    pub code: String,
    pub listening: bool,
    pub pending: Option<PendingRequest>,
    pub decision: Option<oneshot::Sender<Option<Permissions>>>,
    pub active: Option<String>,
    pub db: Connection,
}

pub struct AppState {
    pub inner: Mutex<InnerState>,
    pub listener: AsyncMutex<Option<HostTasks>>,
    pub viewer: AsyncMutex<Option<Channel>>,
    pub inbox: PathBuf,
}

pub type SharedApp = Arc<AppState>;

impl AppState {
    /// Acquires the synchronous state mutex and maps lock poisoning to an `anyhow::Error`.
    pub fn lock_inner(&self) -> Result<MutexGuard<'_, InnerState>> {
        self.inner
            .lock()
            .map_err(|_| anyhow!("El estado interno está bloqueado por un error previo"))
    }
}

/// Generates a fresh 128-bit random pairing code encoded as 32 lowercase hex characters.
pub fn new_pairing_code() -> String {
    let mut bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Converts any displayable error into a `String` for Tauri command responses.
pub fn err_string(error: impl Display) -> String {
    error.to_string()
}
