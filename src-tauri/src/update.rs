//! Self-update from GitHub Releases, no signing key needed.
//!
//! Asks the GitHub API for the latest release, downloads its
//! `Windows-Insider-Watermark-Remover.exe` over HTTPS, and checks it against the
//! SHA-256 digest GitHub records for that asset. Trust rests on HTTPS to
//! github.com and on the repository's GitHub account.

use std::fs;
use std::io::Read;
use std::path::Path;
use std::time::{Duration, SystemTime};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::constants::{app_home, installed_exe_path};
use crate::net;
use crate::startup::{append_startup_log, record_installed_version, replace_exe};

const LATEST_API: &str =
    "https://api.github.com/repos/artechio/windows-watermark-remover/releases/latest";
/// The second entry keeps updates working if the repository is renamed to
/// match the app (GitHub redirects the API call, not the download URL check).
const ALLOWED_URL_PREFIXES: [&str; 2] = [
    "https://github.com/artechio/windows-watermark-remover/releases/download/",
    "https://github.com/artechio/windows-insider-watermark-remover/releases/download/",
];
const ASSET_NAME: &str = "Windows-Insider-Watermark-Remover.exe";
/// Asset name used before 2.6.0, accepted as a fallback.
const LEGACY_ASSET_NAME: &str = "Windows-Watermark-Remover.exe";

/// How often the silent sign-in copy looks for a new release.
const BACKGROUND_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Deserialize)]
struct ApiRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Deserialize)]
struct ApiAsset {
    name: String,
    browser_download_url: String,
    /// "sha256:<hex>", recorded by GitHub when the file was uploaded.
    #[serde(default)]
    digest: Option<String>,
}

#[derive(Clone)]
pub struct Manifest {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub sha256: String,
}

pub fn current_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("crate version is semver")
}

pub fn supported() -> bool {
    true
}

fn fetch_latest() -> Result<Option<ApiRelease>, String> {
    let resp = net::agent(Duration::from_secs(15))?
        .get(LATEST_API)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .call();
    let resp = match resp {
        Ok(r) => r,
        Err(ureq::Error::Status(404, _)) => return Ok(None), // No release yet.
        Err(ureq::Error::Status(code, _)) => return Err(format!("GitHub answered HTTP {code}.")),
        Err(e) => return Err(format!("Network error: {e}")),
    };
    let mut body = Vec::new();
    resp.into_reader()
        .take(2 << 20)
        .read_to_end(&mut body)
        .map_err(|e| format!("Update info interrupted: {e}"))?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|e| format!("Update info is unreadable: {e}"))
}

/// `Ok(Some(..))` when a newer release than this exe is published.
pub fn check() -> Result<Option<Manifest>, String> {
    let Some(release) = fetch_latest()? else {
        return Ok(None);
    };
    let version = release.tag_name.trim().trim_start_matches('v').to_string();
    let latest = semver::Version::parse(&version)
        .map_err(|e| format!("Release tag {} is not a version: {e}", release.tag_name))?;
    if latest <= current_version() {
        return Ok(None);
    }
    let mut assets = release.assets;
    let pick = assets
        .iter()
        .position(|a| a.name.eq_ignore_ascii_case(ASSET_NAME))
        .or_else(|| assets.iter().position(|a| a.name.eq_ignore_ascii_case(LEGACY_ASSET_NAME)))
        .ok_or_else(|| format!("Release {} has no {ASSET_NAME}.", release.tag_name))?;
    let asset = assets.swap_remove(pick);
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| format!("Release {} has no checksum for {ASSET_NAME}.", release.tag_name))?;
    Ok(Some(Manifest {
        version,
        notes: release.body.unwrap_or_default(),
        url: asset.browser_download_url,
        sha256,
    }))
}

pub fn manifest_version(m: &Manifest) -> semver::Version {
    semver::Version::parse(&m.version).unwrap_or_else(|_| current_version())
}

/// Download the release exe and check it. Nothing touches disk until it passes.
pub fn download_verified(m: &Manifest) -> Result<Vec<u8>, String> {
    if !ALLOWED_URL_PREFIXES.iter().any(|p| m.url.starts_with(p)) {
        return Err("Update points outside this project's releases; ignoring it.".into());
    }
    let bin = net::get_bytes(&m.url, Duration::from_secs(60), 100 << 20)?
        .ok_or_else(|| "The update file is missing from the release.".to_string())?;
    let actual: String = Sha256::digest(&bin).iter().map(|b| format!("{b:02x}")).collect();
    if actual != m.sha256 {
        return Err("The downloaded update is damaged (checksum mismatch). Not installing it.".into());
    }
    if !bin.starts_with(b"MZ") {
        return Err("The update is not a Windows program.".into());
    }
    Ok(bin)
}

fn write_bytes(bin: &[u8]) -> impl FnOnce(&Path) -> std::io::Result<()> + '_ {
    move |tmp| fs::write(tmp, bin)
}

/// Install a verified update over `target` (the running exe is fine).
pub fn install_to(target: &Path, bin: &[u8]) -> Result<(), String> {
    replace_exe(target, write_bytes(bin))
}

/// Sign-in path: at most once a day, quietly update the LocalAppData copy.
/// Runs after the watermark work is done, so it never delays sign-in.
pub fn background_update_installed_copy() {
    let stamp = app_home().join("last-update-check");
    let fresh = fs::metadata(&stamp)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < BACKGROUND_INTERVAL);
    if fresh {
        return;
    }

    let result = check().and_then(|found| {
        let Some(m) = found else {
            append_startup_log("Update check: already up to date.");
            return Ok(());
        };
        append_startup_log(&format!("Update check: {} is available, downloading…", m.version));
        let bin = download_verified(&m)?;
        let dest = installed_exe_path();
        install_to(&dest, &bin)?;
        record_installed_version(&manifest_version(&m));
        append_startup_log(&format!("Updated the sign-in copy to {}.", m.version));
        Ok(())
    });
    match result {
        // Stamp only on success, so a failed download is retried next sign-in.
        Ok(()) => {
            let _ = fs::write(&stamp, b"");
        }
        Err(err) => append_startup_log(&format!("Update check failed: {err}")),
    }
}
