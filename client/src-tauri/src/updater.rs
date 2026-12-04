//! Manual one-click application update checks and NSIS installer execution via GitHub Releases.

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command as StdCommand;
use tokio::process::Command;

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES_API: &str = "https://api.github.com/repos/maito187/nexusdesk/releases/latest";
const ALLOWED_DOWNLOAD_PREFIX: &str = "https://github.com/maito187/nexusdesk/releases/download/";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const MIN_INSTALLER_BYTES: u64 = 100_000;

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub release_name: String,
    pub notes: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub asset_size: Option<u64>,
    pub release_url: String,
    pub available: bool,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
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

fn select_installer_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    assets
        .iter()
        .find(|asset| asset.name.eq_ignore_ascii_case("NexusDesk-Setup.exe"))
        .or_else(|| {
            assets
                .iter()
                .find(|asset| asset.name.to_ascii_lowercase().ends_with(".exe"))
        })
}

/// Queries GitHub Releases for the latest NexusDesk release metadata.
pub async fn check_for_update() -> Result<UpdateInfo> {
    let user_agent = format!("NexusDesk/{CURRENT_VERSION}");
    let output = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-fsSL",
            "--max-time",
            "12",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: {user_agent}"),
            RELEASES_API,
        ])
        .output()
        .await
        .context("No se pudo ejecutar curl.exe para consultar actualizaciones")?;

    ensure!(
        output.status.success(),
        "No se pudo consultar GitHub Releases (revisa tu conexión a Internet)"
    );

    let release: GithubRelease =
        serde_json::from_slice(&output.stdout).context("Respuesta de actualización inválida")?;
    let latest_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let available = is_newer_version(&release.tag_name, CURRENT_VERSION);
    let asset = select_installer_asset(&release.assets);

    Ok(UpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version,
        release_name: release.name.unwrap_or_else(|| release.tag_name.clone()),
        notes: release.body.unwrap_or_default(),
        download_url: asset.map(|item| item.browser_download_url.clone()),
        asset_name: asset.map(|item| item.name.clone()),
        asset_size: asset.map(|item| item.size),
        release_url: release.html_url,
        available,
    })
}

/// Downloads the verified GitHub Release installer and launches it in passive relaunch mode (`/P /R`).
pub async fn download_and_launch_installer(
    app: &tauri::AppHandle,
    download_url: &str,
    asset_name: &str,
) -> Result<()> {
    ensure!(
        download_url.starts_with(ALLOWED_DOWNLOAD_PREFIX),
        "URL de descarga no autorizada"
    );
    ensure!(
        nexus_core::safe_name(asset_name) && asset_name.to_ascii_lowercase().ends_with(".exe"),
        "Nombre de instalador inválido"
    );

    let target_path = std::env::temp_dir().join(format!("nexusdesk-update-{asset_name}"));
    if target_path.exists() {
        let _ = std::fs::remove_file(&target_path);
    }

    let target_str = target_path
        .to_str()
        .context("Ruta temporal inválida para el instalador")?;
    let user_agent = format!("NexusDesk/{CURRENT_VERSION}");

    let output = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-fsSL",
            "--max-time",
            "120",
            "-H",
            &format!("User-Agent: {user_agent}"),
            "-o",
            target_str,
            download_url,
        ])
        .output()
        .await
        .context("No se pudo iniciar la descarga de la actualización")?;

    if !output.status.success() {
        let _ = std::fs::remove_file(&target_path);
        bail!("Falló la descarga del instalador desde GitHub");
    }

    let metadata = std::fs::metadata(&target_path)?;
    ensure!(
        metadata.len() >= MIN_INSTALLER_BYTES,
        "El instalador descargado está incompleto"
    );

    StdCommand::new(&target_path)
        .args(["/P", "/R"])
        .spawn()
        .context("No se pudo iniciar el instalador de actualización")?;

    app.exit(0);
    Ok(())
}
