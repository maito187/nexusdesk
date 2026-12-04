//! Local SQLite persistence for settings, device history, and session audit logs.

use anyhow::{ensure, Result};
use rand::RngCore;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use tauri::Manager;

use crate::state::{DeviceRecord, MAX_NAME_LEN};

const SCHEMA_SQL: &str = "
    PRAGMA journal_mode=WAL;
    CREATE TABLE IF NOT EXISTS settings(
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS devices(
        address TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        last_seen TEXT NOT NULL DEFAULT (datetime('now')),
        favorite INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE IF NOT EXISTS audit(
        id INTEGER PRIMARY KEY,
        peer TEXT NOT NULL,
        event TEXT NOT NULL,
        created TEXT NOT NULL DEFAULT (datetime('now'))
    );
";

/// Resolves the application data directory, preferring portable mode beside the executable.
pub fn resolve_data_dir(app: &tauri::App) -> Result<PathBuf> {
    let executable = std::env::current_exe()?;
    let executable_dir = executable
        .parent()
        .ok_or_else(|| anyhow::anyhow!("No se pudo determinar el directorio del ejecutable"))?;

    let dir = if executable_dir.join("nexusdesk-portable.flag").is_file() {
        executable_dir.join("data")
    } else {
        app.path().app_local_data_dir()?
    };

    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Opens (or creates) the SQLite database and initializes tables.
pub fn init_db(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.execute_batch(SCHEMA_SQL)?;
    Ok(db)
}

/// Returns the persisted 9-digit local identifier, generating one on first launch.
pub fn get_or_create_device_id(db: &Connection) -> Result<String> {
    let generated = (100_000_000 + rand::rngs::OsRng.next_u32() % 900_000_000).to_string();
    db.execute(
        "INSERT OR IGNORE INTO settings VALUES ('device_id', ?1)",
        [&generated],
    )?;
    let id = db.query_row(
        "SELECT value FROM settings WHERE key='device_id'",
        [],
        |row| row.get(0),
    )?;
    Ok(id)
}

/// Lists known remote devices ordered from most recently seen to oldest.
pub fn list_devices(db: &Connection) -> rusqlite::Result<Vec<DeviceRecord>> {
    db.prepare("SELECT address, name, last_seen, favorite FROM devices ORDER BY last_seen DESC")?
        .query_map([], |row| {
            Ok(DeviceRecord {
                address: row.get(0)?,
                name: row.get(1)?,
                last_seen: row.get(2)?,
                favorite: row.get(3)?,
            })
        })?
        .collect()
}

/// Inserts a device address into history or updates its `last_seen` timestamp.
pub fn upsert_device(db: &Connection, address: &str) -> Result<()> {
    db.execute(
        "INSERT INTO devices(address, name) VALUES (?1, ?1)
         ON CONFLICT(address) DO UPDATE SET last_seen = datetime('now')",
        [address],
    )?;
    Ok(())
}

/// Updates a device's custom name, favorite status, or removes it from history.
pub fn update_device_record(
    db: &Connection,
    address: &str,
    name: Option<&str>,
    favorite: Option<bool>,
    delete: bool,
) -> Result<()> {
    if delete {
        db.execute("DELETE FROM devices WHERE address=?1", [address])?;
        return Ok(());
    }

    if let Some(new_name) = name {
        ensure!(new_name.len() <= MAX_NAME_LEN, "Nombre demasiado largo");
        db.execute(
            "UPDATE devices SET name=?1 WHERE address=?2",
            params![new_name, address],
        )?;
    }

    if let Some(is_favorite) = favorite {
        db.execute(
            "UPDATE devices SET favorite=?1 WHERE address=?2",
            params![is_favorite, address],
        )?;
    }

    Ok(())
}

/// Appends an audit event for an incoming host session.
pub fn record_audit(db: &Connection, peer: &str, event: &str) -> Result<()> {
    db.execute(
        "INSERT INTO audit(peer, event) VALUES (?1, ?2)",
        params![peer, event],
    )?;
    Ok(())
}
