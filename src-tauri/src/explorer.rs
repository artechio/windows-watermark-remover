use std::ffi::c_void;
use std::mem::size_of;

use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, FALSE, HANDLE, HMODULE};
use windows::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    EnumProcessModulesEx, GetModuleFileNameExW, LIST_MODULES_ALL,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_OPERATION, PROCESS_VM_READ, PROCESS_VM_WRITE,
};

use crate::constants::{EXPLORER_PATH, SHELL32_PATH};

/// Wait (up to ~60 s) for any Explorer process. Polls a cheap process snapshot.
pub fn wait_for_explorer() {
    for _ in 0..240 {
        if !explorer_pids().is_empty() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// True once the Program Manager desktop window exists.
pub fn desktop_ready() -> bool {
    use windows::core::s;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowA;
    unsafe { FindWindowA(s!("Progman"), s!("Program Manager")).0 != 0 }
}

/// PIDs of C:\Windows\explorer.exe processes for any user we can see.
/// A Toolhelp snapshot costs about a millisecond, unlike a full process
/// inventory, so it is fine to call often during sign-in.
pub fn explorer_pids() -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                if name.eq_ignore_ascii_case("explorer.exe") && is_system_explorer(entry.th32ProcessID)
                {
                    out.push(entry.th32ProcessID);
                }
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out.sort_unstable();
    out
}

/// Confirm the image path is the real Windows Explorer, not a look-alike name.
unsafe fn is_system_explorer(pid: u32) -> bool {
    let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid) else {
        return false;
    };
    let mut buf = [0u16; 1024];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len)
        .is_ok();
    let _ = CloseHandle(handle);
    ok && String::from_utf16_lossy(&buf[..len as usize]).eq_ignore_ascii_case(EXPLORER_PATH)
}

pub unsafe fn open_explorer(pid: u32) -> Result<HANDLE, String> {
    OpenProcess(
        PROCESS_QUERY_INFORMATION | PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE,
        FALSE,
        pid,
    )
    .map_err(|e| e.to_string())
}

pub unsafe fn shell32_base(handle: HANDLE) -> Result<u64, String> {
    let mut modules = [HMODULE::default(); 1024];
    let mut needed = 0u32;
    EnumProcessModulesEx(
        handle,
        modules.as_mut_ptr(),
        (modules.len() * size_of::<HMODULE>()) as u32,
        &mut needed,
        LIST_MODULES_ALL,
    )
    .map_err(|e| e.to_string())?;
    let count = (needed as usize) / size_of::<HMODULE>();
    let mut path_buf = [0u16; 260];
    for module in modules.iter().take(count) {
        let n = GetModuleFileNameExW(handle, *module, &mut path_buf);
        if n == 0 {
            continue;
        }
        let path = String::from_utf16_lossy(&path_buf[..n as usize]);
        if path.eq_ignore_ascii_case(SHELL32_PATH) {
            return Ok(module.0 as u64);
        }
    }
    Err("shell32.dll not mapped in explorer".into())
}

pub unsafe fn verify_rva(handle: HANDLE, base: u64, rva: u32, expected: &[u8]) -> bool {
    let mut buf = vec![0u8; expected.len()];
    let mut read = 0usize;
    let ok = ReadProcessMemory(
        handle,
        (base + rva as u64) as *const c_void,
        buf.as_mut_ptr() as *mut c_void,
        buf.len(),
        Some(&mut read),
    );
    ok.is_ok() && read == expected.len() && buf == expected
}

pub unsafe fn close(handle: HANDLE) {
    let _ = CloseHandle(handle);
}
