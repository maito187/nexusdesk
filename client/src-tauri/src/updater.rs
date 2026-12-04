//! One-click application updates from GitHub Releases with size and SHA-256 verification.

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::{Path, PathBuf},
    process::Command as StdCommand,
};
use tokio::process::Command;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES_API: &str = "https://api.github.com/repos/maito187/nexusdesk/releases/latest";
const ALLOWED_DOWNLOAD_PREFIX: &str = "https://github.com/maito187/nexusdesk/releases/download/";
const INSTALLER_ASSET_NAME: &str = "NexusDesk-Setup.exe";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MIN_INSTALLER_BYTES: u64 = 100_000;
const MAX_INSTALLER_BYTES: u64 = 200 * 1024 * 1024;

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub notes: String,
    pub release_url: String,
    pub available: bool,
    pub installable: bool,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<GithubAsset>,
}

/// Parses a version string such as `v0.1.2` or `0.1.2` into `(major, minor, patch)`.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Returns `true` when `latest` represents a strictly newer version than `current`.
pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(next), Some(curr)) => next > curr,
        _ => false,
    }
}

/// Extracts a lowercase hex SHA-256 from GitHub's `sha256:<hex>` asset digest format.
pub fn parse_sha256_digest(raw: &str) -> Option<String> {
    let hex = raw.trim().strip_prefix("sha256:")?.to_ascii_lowercase();
    (hex.len() == 64 && hex.chars().all(|c| c.is_ascii_hexdigit())).then_some(hex)
}

fn select_installer_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case(INSTALLER_ASSET_NAME))
}

fn curl() -> Command {
    let mut command = Command::new("curl.exe");
    command.creation_flags(CREATE_NO_WINDOW);
    command
}

async fn fetch_latest_release() -> Result<GithubRelease> {
    let output = curl()
        .args([
            "-fsSL",
            "--retry",
            "2",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: NexusDesk/{CURRENT_VERSION}"),
            RELEASES_API,
        ])
        .output()
        .await
        .context("No se pudo ejecutar curl.exe para consultar actualizaciones")?;

    ensure!(
        output.status.success(),
        "No se pudo consultar GitHub (revisa tu conexión a Internet o inténtalo más tarde)"
    );

    let release: GithubRelease =
        serde_json::from_slice(&output.stdout).context("Respuesta de GitHub inválida")?;
    ensure!(
        !release.draft && !release.prerelease,
        "La última publicación no es una versión estable"
    );
    Ok(release)
}

/// Queries GitHub Releases for the latest stable NexusDesk release.
pub async fn check_for_update() -> Result<UpdateInfo> {
    let release = fetch_latest_release().await?;
    let installable = select_installer_asset(&release.assets).is_some();

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: release
            .tag_name
            .trim()
            .trim_start_matches(['v', 'V'])
            .to_string(),
        release_name: release
            .name
            .clone()
            .unwrap_or_else(|| release.tag_name.clone()),
        notes: release.body.unwrap_or_default(),
        release_url: release.html_url,
        available: is_newer_version(&release.tag_name, CURRENT_VERSION),
        installable,
    })
}

fn sha256_file(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

fn update_dir() -> Result<PathBuf> {
    let dir = std::env::temp_dir().join("NexusDesk-Update");
    std::fs::create_dir_all(&dir)?;
    // Remove installers left over from earlier attempts; locked files are skipped.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    Ok(dir)
}

/// Re-resolves the latest release, downloads and verifies its installer, then runs it (`/P /R`).
pub async fn download_and_launch_installer(app: &tauri::AppHandle) -> Result<()> {
    let release = fetch_latest_release().await?;
    ensure!(
        is_newer_version(&release.tag_name, CURRENT_VERSION),
        "Ya tienes la última versión (v{CURRENT_VERSION})"
    );

    let asset = select_installer_asset(&release.assets)
        .context("La nueva versión no incluye el instalador NexusDesk-Setup.exe")?;
    ensure!(
        asset
            .browser_download_url
            .starts_with(ALLOWED_DOWNLOAD_PREFIX),
        "URL de descarga no autorizada"
    );
    ensure!(
        (MIN_INSTALLER_BYTES..=MAX_INSTALLER_BYTES).contains(&asset.size),
        "Tamaño del instalador publicado inválido"
    );

    let version = release.tag_name.trim().trim_start_matches(['v', 'V']);
    ensure!(
        parse_semver(version).is_some(),
        "Versión publicada inválida"
    );
    let target_path = update_dir()?.join(format!("NexusDesk-Setup-{version}.exe"));
    let target_str = target_path
        .to_str()
        .context("Ruta temporal inválida para el instalador")?;

    let output = curl()
        .args([
            "-fsSL",
            "--retry",
            "2",
            "--max-time",
            "300",
            "-H",
            &format!("User-Agent: NexusDesk/{CURRENT_VERSION}"),
            "-o",
            target_str,
            &asset.browser_download_url,
        ])
        .output()
        .await
        .context("No se pudo iniciar la descarga de la actualización")?;

    let verify = || -> Result<()> {
        ensure!(
            output.status.success(),
            "Falló la descarga del instalador desde GitHub"
        );
        let size = std::fs::metadata(&target_path)?.len();
        ensure!(
            size == asset.size,
            "El instalador descargado está incompleto ({size} de {} bytes)",
            asset.size
        );
        if let Some(expected) = asset.digest.as_deref().and_then(parse_sha256_digest) {
            let actual = sha256_file(&target_path)?;
            ensure!(
                actual == expected,
                "La verificación SHA-256 del instalador falló"
            );
        }
        Ok(())
    };

    if let Err(error) = verify() {
        let _ = std::fs::remove_file(&target_path);
        return Err(error);
    }

    if let Err(error) = StdCommand::new(&target_path).args(["/P", "/R"]).spawn() {
        bail!("No se pudo iniciar el instalador de actualización: {error}");
    }

    // Close so the installer can replace NexusDesk.exe; it relaunches the app when done (`/R`).
    app.exit(0);
    Ok(())
}
