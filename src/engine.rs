//! Runtime binding to the WinRecovery engine DLL.
//!
//! StartGuard loads `winrecovery.dll` with `LoadLibrary` at startup rather
//! than linking against it, so the app runs against whatever engine build
//! sits next to the exe (or on PATH). Only the entry points StartGuard uses
//! are resolved.

#[cfg(windows)]
use crate::model::{parse_services, parse_startup_entries, ServiceItem, StartupEntry};
#[cfg(not(windows))]
use crate::model::{ServiceItem, StartupEntry};

#[cfg(windows)]
use crate::win32;

#[cfg(windows)]
type WrVersion = unsafe extern "system" fn() -> *const std::ffi::c_char;
#[cfg(windows)]
type WrLastError = unsafe extern "system" fn() -> *const std::ffi::c_char;
#[cfg(windows)]
type WrLastErrorCode = unsafe extern "system" fn() -> std::ffi::c_int;
#[cfg(windows)]
type WrFreeString = unsafe extern "system" fn(*mut std::ffi::c_char);
#[cfg(windows)]
type WrListJson = unsafe extern "system" fn() -> *mut std::ffi::c_char;
#[cfg(windows)]
type WrCreateRestorePoint = unsafe extern "system" fn(*const std::ffi::c_char) -> std::ffi::c_int;

pub struct Engine {
    #[cfg(windows)]
    #[allow(dead_code)] // held so the DLL stays loaded for the app's lifetime
    handle: win32::HMODULE,
    #[cfg(windows)]
    wr_version: WrVersion,
    #[cfg(windows)]
    wr_last_error: WrLastError,
    #[cfg(windows)]
    wr_last_error_code: WrLastErrorCode,
    #[cfg(windows)]
    wr_free_string: WrFreeString,
    #[cfg(windows)]
    wr_list_startup_entries_json: WrListJson,
    #[cfg(windows)]
    wr_list_services_json: WrListJson,
    #[cfg(windows)]
    wr_create_restore_point: WrCreateRestorePoint,
}

#[cfg(windows)]
fn resolve<T>(handle: win32::HMODULE, name: &str) -> Result<T, String> {
    let cname = std::ffi::CString::new(name).unwrap();
    let ptr = unsafe { win32::GetProcAddress(handle, cname.as_ptr()) };
    if ptr.is_null() {
        return Err(format!("engine is missing export {}", name));
    }
    Ok(unsafe { std::mem::transmute_copy(&ptr) })
}

impl Engine {
    /// Loads `winrecovery.dll` from the application directory first, then
    /// from the system search path.
    pub fn load() -> Result<Engine, String> {
        #[cfg(windows)]
        {
            let name: Vec<u16> = "winrecovery.dll".encode_utf16().chain(Some(0)).collect();
            let handle = unsafe { win32::LoadLibraryW(name.as_ptr()) };
            if handle.is_null() {
                return Err(format!(
                    "cannot load winrecovery.dll ({}). Put it next to startguard.exe.",
                    win32::last_error_string()
                ));
            }
            Ok(Engine {
                handle,
                wr_version: resolve(handle, "wr_version")?,
                wr_last_error: resolve(handle, "wr_last_error")?,
                wr_last_error_code: resolve(handle, "wr_last_error_code")?,
                wr_free_string: resolve(handle, "wr_free_string")?,
                wr_list_startup_entries_json: resolve(handle, "wr_list_startup_entries_json")?,
                wr_list_services_json: resolve(handle, "wr_list_services_json")?,
                wr_create_restore_point: resolve(handle, "wr_create_restore_point")?,
            })
        }
        #[cfg(not(windows))]
        {
            Err("the WinRecovery engine is only available on Windows".to_string())
        }
    }

    #[cfg(windows)]
    fn last_error(&self) -> String {
        unsafe {
            let code = (self.wr_last_error_code)();
            let msg = (self.wr_last_error)();
            let text = if msg.is_null() {
                String::new()
            } else {
                std::ffi::CStr::from_ptr(msg).to_string_lossy().into_owned()
            };
            format!("WR_ERR_{}: {}", code, text)
        }
    }

    #[cfg(windows)]
    fn call_json(&self, f: WrListJson) -> Result<String, String> {
        unsafe {
            let ptr = f();
            if ptr.is_null() {
                return Err(self.last_error());
            }
            let s = std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned();
            (self.wr_free_string)(ptr);
            Ok(s)
        }
    }

    pub fn version(&self) -> String {
        #[cfg(windows)]
        unsafe {
            let p = (self.wr_version)();
            if p.is_null() {
                return "unknown".into();
            }
            std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
        }
        #[cfg(not(windows))]
        {
            "unavailable".into()
        }
    }

    pub fn list_startup_entries(&self) -> Result<Vec<StartupEntry>, String> {
        #[cfg(windows)]
        {
            let raw = self.call_json(self.wr_list_startup_entries_json)?;
            parse_startup_entries(&raw)
        }
        #[cfg(not(windows))]
        {
            Err("not on Windows".into())
        }
    }

    pub fn list_services(&self) -> Result<Vec<ServiceItem>, String> {
        #[cfg(windows)]
        {
            let raw = self.call_json(self.wr_list_services_json)?;
            parse_services(&raw)
        }
        #[cfg(not(windows))]
        {
            Err("not on Windows".into())
        }
    }

    /// Creates a restore point. Requires elevation and System Protection.
    pub fn create_restore_point(&self, description: &str) -> Result<(), String> {
        #[cfg(windows)]
        {
            let c = std::ffi::CString::new(description)
                .map_err(|_| "description contains a NUL".to_string())?;
            let rc = unsafe { (self.wr_create_restore_point)(c.as_ptr()) };
            if rc == 0 {
                Ok(())
            } else {
                Err(self.last_error())
            }
        }
        #[cfg(not(windows))]
        {
            let _ = description;
            Err("not on Windows".into())
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn engine_load_fails_cleanly_off_windows() {
        #[cfg(not(windows))]
        {
            match super::Engine::load() {
                Err(err) => assert!(err.contains("Windows")),
                Ok(_) => panic!("engine must not load off-Windows"),
            }
        }
    }
}
