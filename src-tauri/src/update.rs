//! Self-update from GitHub Releases.
//!
//! The release workflow publishes `latest.json` next to the exe:
//! `{ "version": "2.6.0", "notes": "...", "url": "<exe url>", "signature": "<base64 .minisig>" }`.
//! The exe is only installed if its minisign signature matches the public key
//! baked in at build time (`WWR_UPDATE_PUBKEY`, as printed by
//! `npx tauri signer generate`). Builds without that key never self-update.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use base64::Engine;
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

use crate::constants::{app_home, installed_exe_path};
use crate::net;
use crate::startup::{append_startup_log, record_installed_version, replace_exe};

const MANIFEST_URL: &str =
    "https://github.com/artechio/windows-watermark-remover/releases/latest/download/latest.json";
const ALLOWED_URL_PREFIX: &str = "https://github.com/artechio/windows-watermark-remover/releases/download/";
const PUBKEY: Option<&str> = option_env!("WWR_UPDATE_PUBKEY");

/// How often the silent sign-in copy looks for a new release.
const BACKGROUND_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Deserialize, Clone)]
pub struct Manifest {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    pub url: String,
    pub signature: String,
}

pub fn current_version() -> semver::Version {
    semver::Version::parse(env!("CARGO_PKG_VERSION")).expect("crate version is semver")
}

fn pubkey() -> Option<&'static str> {
    PUBKEY.map(str::trim).filter(|k| !k.is_empty())
}

pub fn supported() -> bool {
    pubkey().is_some()
}

/// `Ok(Some(..))` when a newer release than this exe is published.
pub fn check() -> Result<Option<Manifest>, String> {
    if !supported() {
        return Ok(None);
    }
    let Some(body) = net::get_bytes(MANIFEST_URL, Duration::from_secs(15), 64 * 1024)? else {
        return Ok(None); // No release with a manifest yet.
    };
    let manifest: Manifest =
        serde_json::from_slice(&body).map_err(|e| format!("Update info is unreadable: {e}"))?;
    let latest = semver::Version::parse(manifest.version.trim().trim_start_matches('v'))
        .map_err(|e| format!("Update version is unreadable: {e}"))?;
    Ok((latest > current_version()).then_some(manifest))
}

pub fn manifest_version(m: &Manifest) -> semver::Version {
    semver::Version::parse(m.version.trim().trim_start_matches('v')).unwrap_or_else(|_| current_version())
}

/// Download the release exe and check its signature. Nothing touches disk
/// until the signature is good.
pub fn download_verified(m: &Manifest) -> Result<Vec<u8>, String> {
    if !m.url.starts_with(ALLOWED_URL_PREFIX) {
        return Err("Update points outside this project's releases; ignoring it.".into());
    }
    let bin = net::get_bytes(&m.url, Duration::from_secs(60), 100 << 20)?
        .ok_or_else(|| "The update file is missing from the release.".to_string())?;
    verify(&bin, &m.signature)?;
    if !bin.starts_with(b"MZ") {
        return Err("The update is not a Windows program.".into());
    }
    Ok(bin)
}

fn b64_text(s: &str) -> Result<String, String> {
    let raw = base64::engine::general_purpose::STANDARD
        .decode(s.trim())
        .map_err(|e| format!("bad base64: {e}"))?;
    String::from_utf8(raw).map_err(|e| format!("bad text: {e}"))
}

fn verify(bin: &[u8], signature_b64: &str) -> Result<(), String> {
    let key = pubkey().ok_or("This build has no update key.")?;
    let pk = PublicKey::decode(&b64_text(key)?).map_err(|e| format!("Update key is unreadable: {e}"))?;
    let sig = Signature::decode(&b64_text(signature_b64)?)
        .map_err(|e| format!("Update signature is unreadable: {e}"))?;
    pk.verify(bin, &sig, true)
        .map_err(|_| "The update's signature does not match. Not installing it.".to_string())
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
    if !supported() {
        return;
    }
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
