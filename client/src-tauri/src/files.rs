//! Sandboxed file transfer operations scoped to the `Received` inbox directory.

use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

/// Maximum file size permitted per transfer in the LAN MVP (1 MiB).
pub const FILE_LIMIT: usize = 1024 * 1024;
const MAX_LISTED_FILES: usize = 1000;

/// Reads a file up to `FILE_LIMIT`, failing if it exceeds the MVP limit.
pub fn read_limited(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take((FILE_LIMIT + 1) as u64)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= FILE_LIMIT,
        "El MVP admite archivos de hasta 1 MiB"
    );
    Ok(bytes)
}

/// Writes `bytes` into `dir/name` only after verifying filename safety, size, SHA-256, and non-existence.
pub fn save_file(dir: &Path, name: &str, bytes: &[u8], expected_sha256: &str) -> Result<()> {
    ensure!(nexus_core::safe_name(name), "Nombre de archivo inválido");
    ensure!(
        bytes.len() <= FILE_LIMIT,
        "El MVP admite archivos de hasta 1 MiB"
    );
    ensure!(
        hex::encode(Sha256::digest(bytes)) == expected_sha256,
        "La verificación SHA-256 falló"
    );

    let path = dir.join(name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .context("El archivo ya existe o no se puede crear; no se sobrescribirá")?;

    if let Err(error) = file.write_all(bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(error.into());
    }

    Ok(())
}

/// Lists safe regular filenames inside `inbox` (up to `MAX_LISTED_FILES`).
pub fn list_inbox_files(inbox: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(inbox)?.take(MAX_LISTED_FILES) {
        let entry = entry?;
        if entry.file_type()?.is_file() {
            if let Some(name) = entry.file_name().to_str() {
                if nexus_core::safe_name(name) {
                    names.push(name.to_owned());
                }
            }
        }
    }
    Ok(names)
}

/// Reads a regular, non-symlink file from `inbox` and returns its bytes and lowercase SHA-256 hex digest.
pub fn read_inbox_file(inbox: &Path, name: &str) -> Result<(Vec<u8>, String)> {
    ensure!(nexus_core::safe_name(name), "Archivo no autorizado");
    let path = inbox.join(name);
    ensure!(
        !fs::symlink_metadata(&path)?.file_type().is_symlink(),
        "Enlaces no permitidos"
    );
    ensure!(
        path.canonicalize()?.parent() == Some(inbox.canonicalize()?.as_path()),
        "Ruta inválida"
    );

    let bytes = read_limited(&path)?;
    let sha256 = hex::encode(Sha256::digest(&bytes));
    Ok((bytes, sha256))
}
