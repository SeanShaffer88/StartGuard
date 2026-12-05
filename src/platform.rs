//! Windows platform operations: elevation, registry, SCM, PowerShell.
//! `cfg(windows)` only; the pure decision logic lives in `model`/`actions`
//! and is tested off-Windows.

#![cfg(windows)]

use crate::model::Root;
use crate::win32::*;
use std::ffi::c_void;

pub fn is_elevated() -> bool {
    unsafe {
        let mut token: HANDLE = NULL;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret = 0u32;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION_CLASS,
            &mut elevation as *mut _ as *mut c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as DWORD,
            &mut ret,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Relaunches the current exe elevated via the shell `runas` verb.
/// Returns true if a relaunch was requested.
pub fn relaunch_elevated() -> bool {
    unsafe {
        let mut exe = [0u16; 1024];
        let len = GetModuleFileNameW(NULL, exe.as_mut_ptr(), exe.len() as DWORD);
        if len == 0 {
            return false;
        }
        let exe_path = String::from_utf16_lossy(&exe[..len as usize]);
        let runas = wide("runas");
        let file = wide(&exe_path);
        let result = ShellExecuteW(
            NULL,
            runas.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOW,
        );
        // ShellExecuteW returns a value > 32 on success.
        (result as isize) > 32
    }
}

fn root_handle(root: Root) -> HKEY {
    match root {
        Root::Hklm => HKEY_LOCAL_MACHINE,
        Root::Hkcu => HKEY_CURRENT_USER,
    }
}

/// Opens `root\subkey` for read+write.
pub fn reg_open(root: Root, subkey: &str, write: bool) -> Result<HKEY, String> {
    let access = if write { KEY_ALL_ACCESS } else { KEY_READ };
    let sub = wide(subkey);
    let mut out: HKEY = NULL;
    let rc = unsafe { RegOpenKeyExW(root_handle(root), sub.as_ptr(), 0, access, &mut out) };
    if rc != ERROR_SUCCESS {
        return Err(format!("RegOpenKeyExW({}) failed: {}", subkey, rc));
    }
    Ok(out)
}

/// Reads a registry value as (type, raw bytes, display string).
pub(crate) fn reg_read_value(key: HKEY, name: &str) -> Result<(DWORD, Vec<u8>, String), String> {
    let wname = wide(name);
    unsafe {
        let mut value_type: DWORD = 0;
        let mut size: DWORD = 0;
        let rc = RegQueryValueExW(
            key,
            wname.as_ptr(),
            std::ptr::null_mut(),
            &mut value_type,
            std::ptr::null_mut(),
            &mut size,
        );
        if rc != ERROR_SUCCESS {
            return Err(format!("RegQueryValueExW({}) failed: {}", name, rc));
        }
        let mut buf = vec![0u8; size as usize];
        let rc = RegQueryValueExW(
            key,
            wname.as_ptr(),
            std::ptr::null_mut(),
            &mut value_type,
            buf.as_mut_ptr(),
            &mut size,
        );
        if rc != ERROR_SUCCESS {
            return Err(format!("RegQueryValueExW({}) read failed: {}", name, rc));
        }
        buf.truncate(size as usize);
        let text = match value_type {
            REG_SZ | REG_EXPAND_SZ => {
                let units: Vec<u16> = buf
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let trimmed: Vec<u16> = match units.iter().position(|&u| u == 0) {
                    Some(i) => units[..i].to_vec(),
                    None => units,
                };
                String::from_utf16_lossy(&trimmed)
            }
            REG_DWORD => buf
                .get(..4)
                .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]).to_string())
                .unwrap_or_default(),
            _ => format!("<{} bytes>", buf.len()),
        };
        Ok((value_type, buf, text))
    }
}

pub(crate) fn reg_write_value(
    key: HKEY,
    name: &str,
    value_type: DWORD,
    data: &[u8],
) -> Result<(), String> {
    let wname = wide(name);
    let rc = unsafe {
        RegSetValueExW(
            key,
            wname.as_ptr(),
            0,
            value_type,
            data.as_ptr(),
            data.len() as DWORD,
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW({}) failed: {}", name, rc));
    }
    Ok(())
}

pub(crate) fn reg_delete_value(key: HKEY, name: &str) -> Result<(), String> {
    let wname = wide(name);
    let rc = unsafe { RegDeleteValueW(key, wname.as_ptr()) };
    if rc != ERROR_SUCCESS && rc != ERROR_FILE_NOT_FOUND {
        return Err(format!("RegDeleteValueW({}) failed: {}", name, rc));
    }
    Ok(())
}

pub(crate) fn reg_close(key: HKEY) {
    unsafe { RegCloseKey(key) };
}

pub(crate) fn reg_create_subkey(key: HKEY, subkey: &str) -> Result<HKEY, String> {
    let wsub = wide(subkey);
    let mut out: HKEY = NULL;
    let rc = unsafe {
        RegCreateKeyExW(
            key,
            wsub.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_ALL_ACCESS,
            std::ptr::null_mut(),
            &mut out,
            std::ptr::null_mut(),
        )
    };
    if rc != ERROR_SUCCESS {
        return Err(format!("RegCreateKeyExW({}) failed: {}", subkey, rc));
    }
    Ok(out)
}

/// Runs a PowerShell command and captures stdout. Blocks until exit.
pub fn run_powershell(script: &str) -> Result<String, String> {
    let cmdline = format!(
        "powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"{}\"",
        script.replace('"', "\"\"")
    );
    let mut wcmd = wide(&cmdline);
    unsafe {
        let mut sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as DWORD,
            lpSecurityDescriptor: std::ptr::null_mut(),
            bInheritHandle: TRUE,
        };
        let mut read_end: HANDLE = NULL;
        let mut write_end: HANDLE = NULL;
        if CreatePipe(&mut read_end, &mut write_end, &mut sa, 0) == 0 {
            return Err("CreatePipe failed".into());
        }
        SetHandleInformation(read_end, HANDLE_FLAG_INHERIT, 0);

        let mut si: STARTUPINFOW = std::mem::zeroed();
        si.cb = std::mem::size_of::<STARTUPINFOW>() as DWORD;
        si.dwFlags = STARTF_USESTDHANDLES;
        si.hStdOutput = write_end;
        si.hStdError = write_end;
        let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
        let ok = CreateProcessW(
            std::ptr::null(),
            wcmd.as_mut_ptr(),
            &mut sa,
            &mut sa,
            TRUE,
            0,
            std::ptr::null(),
            std::ptr::null(),
            &mut si,
            &mut pi,
        );
        CloseHandle(write_end);
        if ok == 0 {
            CloseHandle(read_end);
            return Err(format!("CreateProcess failed: {}", last_error_string()));
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let mut got: DWORD = 0;
            let ok = ReadFile(
                read_end,
                buf.as_mut_ptr() as *mut c_void,
                buf.len() as DWORD,
                &mut got,
                std::ptr::null_mut(),
            );
            if ok == 0 || got == 0 {
                break;
            }
            out.extend_from_slice(&buf[..got as usize]);
        }
        WaitForSingleObject(pi.hProcess, INFINITE);
        let mut code: DWORD = 0;
        GetExitCodeProcess(pi.hProcess, &mut code);
        CloseHandle(read_end);
        CloseHandle(pi.hProcess);
        CloseHandle(pi.hThread);
        let text = String::from_utf8_lossy(&out).into_owned();
        if code != 0 {
            return Err(format!("powershell exited {}: {}", code, text.trim()));
        }
        Ok(text)
    }
}

/// SCM handle with all access.
pub fn scm_open() -> Result<HANDLE, String> {
    let h = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_ALL_ACCESS) };
    if h.is_null() {
        return Err(format!("OpenSCManager failed: {}", last_error_string()));
    }
    Ok(h)
}

pub(crate) fn service_open(mgr: HANDLE, name: &str) -> Result<HANDLE, String> {
    let w = wide(name);
    let h = unsafe { OpenServiceW(mgr, w.as_ptr(), SERVICE_ALL_ACCESS) };
    if h.is_null() {
        return Err(format!(
            "OpenServiceW({}) failed: {}",
            name,
            last_error_string()
        ));
    }
    Ok(h)
}

/// Current start type of a service (offset 4 in QUERY_SERVICE_CONFIGW).
pub(crate) fn service_start_type(svc: HANDLE) -> Result<DWORD, String> {
    unsafe {
        let mut buf = vec![0u8; 8192];
        let mut needed: DWORD = 0;
        let ok = QueryServiceConfigW(svc, buf.as_mut_ptr(), buf.len() as DWORD, &mut needed);
        if ok == 0 {
            return Err(format!(
                "QueryServiceConfigW failed: {}",
                last_error_string()
            ));
        }
        Ok(u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]))
    }
}

/// Current state of a service (offset 4 in SERVICE_STATUS).
pub(crate) fn service_state(svc: HANDLE) -> Result<DWORD, String> {
    unsafe {
        let mut buf = [0u8; 64];
        let ok = QueryServiceStatus(svc, buf.as_mut_ptr());
        if ok == 0 {
            return Err(format!(
                "QueryServiceStatus failed: {}",
                last_error_string()
            ));
        }
        Ok(u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]))
    }
}

pub(crate) fn service_set_start_type(svc: HANDLE, start_type: DWORD) -> Result<(), String> {
    let ok = unsafe {
        ChangeServiceConfigW(
            svc,
            SERVICE_NO_CHANGE,
            start_type,
            SERVICE_NO_CHANGE,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null(),
        )
    };
    if ok == 0 {
        return Err(format!(
            "ChangeServiceConfigW failed: {}",
            last_error_string()
        ));
    }
    Ok(())
}

pub(crate) fn service_stop(svc: HANDLE) -> Result<(), String> {
    unsafe {
        let mut status = [0u8; 64];
        let ok = ControlService(svc, SERVICE_CONTROL_STOP, status.as_mut_ptr());
        if ok == 0 {
            let err = last_error_string();
            // 1062 = service not started; stopping an already-stopped service
            // is success for our purposes.
            if !err.contains("1062") {
                return Err(format!("ControlService(STOP) failed: {}", err));
            }
        }
        // Wait for the stopped state, up to ~10s.
        for _ in 0..20 {
            let mut buf = [0u8; 64];
            if QueryServiceStatus(svc, buf.as_mut_ptr()) != 0 {
                let state = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
                if state == SERVICE_STOPPED {
                    return Ok(());
                }
            }
            Sleep(500);
        }
        Err("service did not stop within 10s".into())
    }
}
