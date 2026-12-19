//! Optional logon re-apply: install a silent copy under LocalAppData and
//! register that fixed path in the current-user Run key (no admin needed).

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegGetValueW, RegSetValueExW, HKEY_CURRENT_USER,
    KEY_READ, KEY_WRITE, REG_CREATE_KEY_DISPOSITION, REG_OPTION_NON_VOLATILE, REG_SZ,
    REG_VALUE_TYPE, RRF_RT_REG_SZ,
};

use crate::constants::{
    app_home, data_dir, installed_exe_path, legacy_app_home, LEGACY_NAME, RUN_VALUE_NAME,
};
use crate::update::current_version;

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn append_startup_log(line: &str) {
    let dir = data_dir();
    let _ = fs::create_dir_all(&dir);
    let path = dir.join("startup.log");
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{}", line);
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(aa), Ok(bb)) => aa == bb,
        _ => a == b,
    }
}

/// Remove the "downloaded from the internet" mark (the `:Zone.Identifier`
/// stream). `fs::copy` carries it over from the browser download, and with it
/// Windows shows "Do you want to run this file?" at every sign-in.
pub fn strip_motw(path: &Path) {
    let mut stream = path.as_os_str().to_owned();
    stream.push(":Zone.Identifier");
    // Usually absent; only log when there was one to remove.
    if fs::remove_file(&stream).is_ok() {
        append_startup_log(&format!("Removed the downloaded-file mark from {}", path.display()));
    }
}

fn version_file() -> PathBuf {
    app_home().join("installed-version.txt")
}

/// Version of the LocalAppData copy: read from the exe's own version
/// resource, falling back to the version we recorded when installing it.
pub fn installed_version() -> Option<semver::Version> {
    let dest = installed_exe_path();
    if !dest.exists() {
        return None;
    }
    exe_file_version(&dest).or_else(|| {
        let text = fs::read_to_string(version_file()).ok()?;
        semver::Version::parse(text.trim()).ok()
    })
}

/// FileVersion from an exe's VS_FIXEDFILEINFO (tauri-build embeds it).
fn exe_file_version(path: &Path) -> Option<semver::Version> {
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
    };
    let wpath = wide(&path.to_string_lossy());
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(wpath.as_ptr()), None);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        GetFileVersionInfoW(PCWSTR(wpath.as_ptr()), 0, size, buf.as_mut_ptr() as *mut _).ok()?;
        let mut info: *mut std::ffi::c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let root = wide("\\");
        if !VerQueryValueW(buf.as_ptr() as *const _, PCWSTR(root.as_ptr()), &mut info, &mut len).as_bool()
            || info.is_null()
            || (len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let fixed = &*(info as *const VS_FIXEDFILEINFO);
        if fixed.dwFileVersionMS == 0 && fixed.dwFileVersionLS == 0 {
            return None;
        }
        Some(semver::Version::new(
            (fixed.dwFileVersionMS >> 16) as u64,
            (fixed.dwFileVersionMS & 0xFFFF) as u64,
            (fixed.dwFileVersionLS >> 16) as u64,
        ))
    }
}

pub fn record_installed_version(version: &semver::Version) {
    let _ = fs::write(version_file(), version.to_string());
}

/// Swap in a new exe at `dest`. A running exe cannot be overwritten or
/// deleted, but it can be renamed, so the old file moves aside to `.old`
/// and is cleaned up on a later start.
pub fn replace_exe(dest: &Path, write_new: impl FnOnce(&Path) -> std::io::Result<()>) -> Result<(), String> {
    // Unique per process: the UI and the sign-in copy may update at once.
    let tmp = dest.with_extension(format!("exe.{}.new", std::process::id()));
    let _ = fs::remove_file(&tmp);
    write_new(&tmp).map_err(|e| format!("Could not write {}: {e}", tmp.display()))?;
    strip_motw(&tmp);

    if dest.exists() {
        let mut old = dest.with_extension("exe.old");
        if old.exists() && fs::remove_file(&old).is_err() {
            // An earlier .old is still running; pick a fresh name.
            old = dest.with_extension(format!("exe.{}.old", std::process::id()));
        }
        if let Err(e) = fs::rename(dest, &old) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Could not move the old copy aside ({}): {e}", dest.display()));
        }
        if let Err(e) = fs::rename(&tmp, dest) {
            let _ = fs::rename(&old, dest);
            return Err(format!("Could not install {}: {e}", dest.display()));
        }
        let _ = fs::remove_file(&old); // Fails while the old copy runs; fine.
    } else {
        fs::rename(&tmp, dest).map_err(|e| format!("Could not install {}: {e}", dest.display()))?;
    }
    Ok(())
}

/// Delete `*.old` / `*.new` leftovers from earlier swaps (best effort).
pub fn cleanup_leftovers() {
    let mut dirs = vec![app_home()];
    if let Some(dir) = env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(dir);
    }
    for dir in dirs {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            let ours = name.starts_with("windows insider watermark remover")
                || name.starts_with("windows-insider-watermark-remover")
                || name.starts_with("windows watermark remover")
                || name.starts_with("windows-watermark-remover");
            if ours && (name.ends_with(".old") || name.ends_with(".new")) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// Copy the running exe into the fixed LocalAppData location (unless we already
/// are that file, or that file is a newer version). Returns the installed path.
pub fn install_startup_exe() -> Result<PathBuf, String> {
    let dest = installed_exe_path();
    let src = env::current_exe().map_err(|e| e.to_string())?;

    fs::create_dir_all(app_home())
        .map_err(|e| format!("Could not create the app folder under Local AppData: {e}"))?;

    if dest.exists() && paths_equal(&src, &dest) {
        append_startup_log(&format!("Already running from installed copy: {}", dest.display()));
        strip_motw(&dest);
        return Ok(dest);
    }

    let mine = current_version();
    if dest.exists() {
        if let Some(theirs) = installed_version() {
            if theirs > mine {
                append_startup_log(&format!(
                    "Installed copy is newer ({theirs} > {mine}); leaving it in place."
                ));
                strip_motw(&dest);
                return Ok(dest);
            }
        }
    }

    replace_exe(&dest, |tmp| fs::copy(&src, tmp).map(|_| ()))?;
    record_installed_version(&mine);
    append_startup_log(&format!("Installed silent copy {mine} as {}", dest.display()));
    Ok(dest)
}

fn run_command_for_path(exe: &Path) -> String {
    // Quote the path; keep --apply outside the quotes so Windows passes it as argv.
    format!("\"{}\" --apply", exe.to_string_lossy())
}

pub fn is_logon_run_enabled() -> bool {
    let Some(value) = read_run_value() else {
        return false;
    };
    // Only treat as enabled if the registered file still exists.
    if let Some(path) = exe_path_from_run_value(&value) {
        if path.exists() {
            return true;
        }
        append_startup_log(&format!(
            "Startup entry points to missing file ({}); clearing.",
            path.display()
        ));
        let _ = clear_run_value();
        return false;
    }
    // Unparseable but present — still show as on; enable will repair.
    true
}

fn exe_path_from_run_value(value: &str) -> Option<PathBuf> {
    let trimmed = value.trim();
    if let Some(rest) = trimmed.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some(PathBuf::from(&rest[..end]));
    }
    let path = trimmed
        .split_whitespace()
        .next()
        .unwrap_or(trimmed);
    if path.is_empty() {
        None
    } else {
        Some(PathBuf::from(path))
    }
}

fn read_run_value() -> Option<String> {
    read_run_value_named(RUN_VALUE_NAME)
}

fn read_run_value_named(value_name: &str) -> Option<String> {
    let mut subkey = wide(RUN_SUBKEY);
    let mut name = wide(value_name);
    let mut data = vec![0u16; 1024];
    let mut data_size = (data.len() * 2) as u32;
    let mut data_type = REG_VALUE_TYPE::default();
    unsafe {
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_mut_ptr()),
            PCWSTR(name.as_mut_ptr()),
            RRF_RT_REG_SZ,
            Some(&mut data_type),
            Some(data.as_mut_ptr() as *mut _),
            Some(&mut data_size),
        );
        if status != ERROR_SUCCESS {
            return None;
        }
    }
    let chars = (data_size as usize / 2).saturating_sub(1);
    Some(String::from_utf16_lossy(&data[..chars]))
}

pub fn set_logon_run(enabled: bool) -> Result<(), String> {
    if enabled {
        enable_logon_run()
    } else {
        disable_logon_run()
    }
}

fn write_run_value(command: &str) -> Result<(), String> {
    let value: Vec<u16> = command.encode_utf16().chain(std::iter::once(0)).collect();
    let mut subkey = wide(RUN_SUBKEY);
    let mut name = wide(RUN_VALUE_NAME);

    unsafe {
        let mut hkey = Default::default();
        let mut disposition = REG_CREATE_KEY_DISPOSITION::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_mut_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            Some(&mut disposition),
        );
        if status != ERROR_SUCCESS {
            return Err(format!("Could not open startup settings ({status:?})"));
        }
        let bytes = (value.len() * 2) as u32;
        let set = RegSetValueExW(
            hkey,
            PCWSTR(name.as_mut_ptr()),
            0,
            REG_SZ,
            Some(std::slice::from_raw_parts(
                value.as_ptr() as *const u8,
                bytes as usize,
            )),
        );
        let _ = RegCloseKey(hkey);
        if set != ERROR_SUCCESS {
            return Err(format!("Could not save startup setting ({set:?})"));
        }
    }
    Ok(())
}

fn clear_run_value() -> Result<(), String> {
    clear_run_value_named(RUN_VALUE_NAME)
}

fn clear_run_value_named(value_name: &str) -> Result<(), String> {
    let mut subkey = wide(RUN_SUBKEY);
    let mut name = wide(value_name);
    unsafe {
        let mut hkey = Default::default();
        let mut disposition = REG_CREATE_KEY_DISPOSITION::default();
        let status = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_mut_ptr()),
            0,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_READ | KEY_WRITE,
            None,
            &mut hkey,
            Some(&mut disposition),
        );
        if status != ERROR_SUCCESS {
            return Err(format!("Could not open startup settings ({status:?})"));
        }
        let delete = RegDeleteValueW(hkey, PCWSTR(name.as_mut_ptr()));
        let _ = RegCloseKey(hkey);
        if delete != ERROR_SUCCESS && delete != ERROR_FILE_NOT_FOUND {
            return Err(format!("Could not clear startup setting ({delete:?})"));
        }
    }
    Ok(())
}

fn enable_logon_run() -> Result<(), String> {
    let dest = install_startup_exe()?;
    let command = run_command_for_path(&dest);
    append_startup_log(&format!("Enabling startup entry: {command}"));
    write_run_value(&command)?;
    Ok(())
}

fn disable_logon_run() -> Result<(), String> {
    append_startup_log("Disabling startup entry.");
    clear_run_value()?;

    let dest = installed_exe_path();
    if dest.exists() {
        match fs::remove_file(&dest) {
            Ok(()) => append_startup_log(&format!("Removed installed copy {}", dest.display())),
            Err(err) => append_startup_log(&format!(
                "Could not remove installed copy {}: {err}",
                dest.display()
            )),
        }
    }
    let _ = fs::remove_file(version_file());
    Ok(())
}

/// If sign-in reapply is on, refresh the LocalAppData copy from this exe and
/// point the Run key at it (repairs desktop/Downloads shortcuts that vanished).
pub fn refresh_startup_install_if_enabled() -> Result<(), String> {
    if read_run_value().is_none() {
        return Ok(());
    }
    let dest = install_startup_exe()?;
    let command = run_command_for_path(&dest);
    write_run_value(&command)?;
    append_startup_log(&format!("Refreshed startup entry: {command}"));
    Ok(())
}

/// Move a pre-2.6.0 install ("Windows Watermark Remover") to the new name:
/// keep the sign-in option on if it was on, carry over the saved fix so no
/// download is needed, then remove the old startup entry and folder.
/// Safe to call on every start; does nothing once migrated.
pub fn migrate_legacy_install() {
    let legacy_run = read_run_value_named(LEGACY_NAME).is_some();
    let old_home = legacy_app_home().filter(|p| p.exists());
    if !legacy_run && old_home.is_none() {
        return;
    }
    append_startup_log("Moving the older \"Windows Watermark Remover\" install to the new name.");

    if let Some(old) = &old_home {
        let _ = fs::create_dir_all(app_home());
        if let Ok(entries) = fs::read_dir(old) {
            for entry in entries.flatten() {
                let path = entry.path();
                let keep = path.extension().is_some_and(|e| e == "rva")
                    || entry.file_name() == "patterns.bin";
                let dest = app_home().join(entry.file_name());
                if keep && !dest.exists() {
                    let _ = fs::copy(&path, &dest);
                }
            }
        }
    }

    if legacy_run {
        // Turn the option on under the new name first, so a failure never
        // leaves the user with neither entry.
        let ok = read_run_value().is_some() || enable_logon_run().is_ok();
        if ok {
            let _ = clear_run_value_named(LEGACY_NAME);
        } else {
            append_startup_log("Could not move the sign-in option; keeping the old entry for now.");
            return;
        }
    }

    if let Some(old) = &old_home {
        // Fails while the old copy is still running; retried on the next start.
        if fs::remove_dir_all(old).is_ok() {
            append_startup_log("Removed the older install folder.");
        }
    }
}
