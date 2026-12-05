//! Hand-declared Win32 bindings. `cfg(windows)` only.
//!
//! Zero-dependency rule, same as the WinRecovery.dll collection: no
//! windows-sys crate. Only the functions StartGuard actually calls are
//! declared, with the exact ABI of the Windows SDK headers.

#![cfg(windows)]
#![allow(
    non_snake_case,
    non_camel_case_types,
    clippy::upper_case_acronyms,
    dead_code
)]

use std::ffi::c_void;

pub type HANDLE = *mut c_void;
pub type HMODULE = *mut c_void;
pub type HWND = *mut c_void;
pub type HINSTANCE = *mut c_void;
pub type HKEY = *mut c_void;
pub type FARPROC = *mut c_void;
pub type WPARAM = usize;
pub type LPARAM = isize;
pub type LRESULT = isize;
pub type BOOL = i32;
pub type DWORD = u32;
pub type WORD = u16;
pub type UINT = u32;
pub type LSTATUS = i32;

pub const NULL: HANDLE = std::ptr::null_mut();

pub const TRUE: BOOL = 1;
pub const FALSE: BOOL = 0;

pub const TOKEN_QUERY: DWORD = 0x0008;
pub const TOKEN_ELEVATION_CLASS: u32 = 20;

#[repr(C)]
pub struct TOKEN_ELEVATION {
    pub TokenIsElevated: DWORD,
}

pub const SW_SHOW: i32 = 5;
pub const SW_HIDE: i32 = 0;

pub const HKEY_LOCAL_MACHINE: HKEY = 0x80000002usize as HKEY;
pub const HKEY_CURRENT_USER: HKEY = 0x80000001usize as HKEY;

pub const KEY_READ: DWORD = 0x20019;
pub const KEY_WRITE: DWORD = 0x20006;
pub const KEY_ALL_ACCESS: DWORD = 0xF003F;
pub const REG_OPTION_NON_VOLATILE: DWORD = 0;
pub const REG_SZ: DWORD = 1;
pub const REG_EXPAND_SZ: DWORD = 2;
pub const REG_DWORD: DWORD = 4;
pub const ERROR_SUCCESS: LSTATUS = 0;
pub const ERROR_FILE_NOT_FOUND: LSTATUS = 2;

pub const SC_MANAGER_ALL_ACCESS: DWORD = 0xF003F;
pub const SERVICE_ALL_ACCESS: DWORD = 0xF01FF;
pub const SERVICE_QUERY_CONFIG: DWORD = 0x0001;
pub const SERVICE_QUERY_STATUS: DWORD = 0x0004;
pub const SERVICE_CHANGE_CONFIG: DWORD = 0x0002;
pub const SERVICE_CONTROL_STOP: DWORD = 0x00000001;
pub const SERVICE_NO_CHANGE: DWORD = 0xFFFF_FFFF;
pub const SERVICE_DISABLED: DWORD = 0x00000004;
pub const SERVICE_STOPPED: DWORD = 0x00000001;
pub const SERVICE_RUNNING: DWORD = 0x00000004;

pub const GENERIC_READ: DWORD = 0x8000_0000;
pub const GENERIC_WRITE: DWORD = 0x4000_0000;
pub const OPEN_EXISTING: DWORD = 3;
pub const CREATE_ALWAYS: DWORD = 2;
pub const FILE_ATTRIBUTE_NORMAL: DWORD = 0x80;
pub const STARTF_USESTDHANDLES: DWORD = 0x0000_0100;
pub const INFINITE: DWORD = 0xFFFF_FFFF;

#[repr(C)]
pub struct SECURITY_ATTRIBUTES {
    pub nLength: DWORD,
    pub lpSecurityDescriptor: *mut c_void,
    pub bInheritHandle: BOOL,
}

#[repr(C)]
pub struct PROCESS_INFORMATION {
    pub hProcess: HANDLE,
    pub hThread: HANDLE,
    pub dwProcessId: DWORD,
    pub dwThreadId: DWORD,
}

#[repr(C)]
pub struct STARTUPINFOW {
    pub cb: DWORD,
    pub lpReserved: *mut u16,
    pub lpDesktop: *mut u16,
    pub lpTitle: *mut u16,
    pub dwX: DWORD,
    pub dwY: DWORD,
    pub dwXSize: DWORD,
    pub dwYSize: DWORD,
    pub dwXCountChars: DWORD,
    pub dwYCountChars: DWORD,
    pub dwFillAttribute: DWORD,
    pub dwFlags: DWORD,
    pub wShowWindow: WORD,
    pub cbReserved2: WORD,
    pub lpReserved2: *mut u8,
    pub hStdInput: HANDLE,
    pub hStdOutput: HANDLE,
    pub hStdError: HANDLE,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn LoadLibraryW(name: *const u16) -> HMODULE;
    pub fn FreeLibrary(module: HMODULE) -> BOOL;
    pub fn GetProcAddress(module: HMODULE, name: *const std::ffi::c_char) -> FARPROC;
    pub fn GetLastError() -> DWORD;
    pub fn CloseHandle(handle: HANDLE) -> BOOL;
    pub fn GetCurrentProcess() -> HANDLE;
    pub fn OpenProcessToken(process: HANDLE, access: DWORD, token: *mut HANDLE) -> BOOL;
    pub fn GetTokenInformation(
        token: HANDLE,
        class: u32,
        info: *mut c_void,
        info_len: DWORD,
        ret_len: *mut DWORD,
    ) -> BOOL;
    pub fn ShellExecuteW(
        hwnd: HWND,
        verb: *const u16,
        file: *const u16,
        args: *const u16,
        dir: *const u16,
        show: i32,
    ) -> HINSTANCE;
    pub fn GetModuleFileNameW(module: HMODULE, buf: *mut u16, size: DWORD) -> DWORD;
    pub fn CreateProcessW(
        app: *const u16,
        cmdline: *mut u16,
        process_attrs: *mut SECURITY_ATTRIBUTES,
        thread_attrs: *mut SECURITY_ATTRIBUTES,
        inherit: BOOL,
        flags: DWORD,
        env: *const c_void,
        dir: *const u16,
        startup: *mut STARTUPINFOW,
        info: *mut PROCESS_INFORMATION,
    ) -> BOOL;
    pub fn CreatePipe(
        read: *mut HANDLE,
        write: *mut HANDLE,
        attrs: *mut SECURITY_ATTRIBUTES,
        size: DWORD,
    ) -> BOOL;
    pub fn SetHandleInformation(handle: HANDLE, mask: DWORD, flags: DWORD) -> BOOL;
    pub fn ReadFile(
        file: HANDLE,
        buf: *mut c_void,
        want: DWORD,
        got: *mut DWORD,
        overlapped: *mut c_void,
    ) -> BOOL;
    pub fn WriteFile(
        file: HANDLE,
        buf: *const c_void,
        want: DWORD,
        wrote: *mut DWORD,
        overlapped: *mut c_void,
    ) -> BOOL;
    pub fn WaitForSingleObject(handle: HANDLE, millis: DWORD) -> DWORD;
    pub fn GetExitCodeProcess(process: HANDLE, code: *mut DWORD) -> BOOL;
    pub fn TerminateProcess(process: HANDLE, code: UINT) -> BOOL;
    pub fn Sleep(millis: DWORD);
    pub fn MoveFileExW(from: *const u16, to: *const u16, flags: DWORD) -> BOOL;
}

pub const HANDLE_FLAG_INHERIT: DWORD = 0x0000_0001;
pub const MOVEFILE_REPLACE_EXISTING: DWORD = 0x0000_0001;

#[link(name = "advapi32")]
extern "system" {
    pub fn RegOpenKeyExW(
        hkey: HKEY,
        subkey: *const u16,
        options: DWORD,
        access: DWORD,
        result: *mut HKEY,
    ) -> LSTATUS;
    pub fn RegCreateKeyExW(
        hkey: HKEY,
        subkey: *const u16,
        reserved: DWORD,
        class: *const u16,
        options: DWORD,
        access: DWORD,
        attrs: *mut SECURITY_ATTRIBUTES,
        result: *mut HKEY,
        disposition: *mut DWORD,
    ) -> LSTATUS;
    pub fn RegQueryValueExW(
        hkey: HKEY,
        name: *const u16,
        reserved: *mut DWORD,
        value_type: *mut DWORD,
        data: *mut u8,
        size: *mut DWORD,
    ) -> LSTATUS;
    pub fn RegSetValueExW(
        hkey: HKEY,
        name: *const u16,
        reserved: DWORD,
        value_type: DWORD,
        data: *const u8,
        size: DWORD,
    ) -> LSTATUS;
    pub fn RegDeleteValueW(hkey: HKEY, name: *const u16) -> LSTATUS;
    pub fn RegCloseKey(hkey: HKEY) -> LSTATUS;
    pub fn OpenSCManagerW(machine: *const u16, database: *const u16, access: DWORD) -> HANDLE;
    pub fn OpenServiceW(mgr: HANDLE, name: *const u16, access: DWORD) -> HANDLE;
    pub fn QueryServiceConfigW(
        service: HANDLE,
        buf: *mut u8,
        size: DWORD,
        needed: *mut DWORD,
    ) -> BOOL;
    pub fn QueryServiceStatus(service: HANDLE, status: *mut u8) -> BOOL;
    pub fn ChangeServiceConfigW(
        service: HANDLE,
        service_type: DWORD,
        start_type: DWORD,
        error_control: DWORD,
        binary_path: *const u16,
        load_order_group: *const u16,
        tag_id: *mut DWORD,
        dependencies: *const u16,
        start_name: *const u16,
        password: *const u16,
        display_name: *const u16,
    ) -> BOOL;
    pub fn ControlService(service: HANDLE, control: DWORD, status: *mut u8) -> BOOL;
    pub fn CloseServiceHandle(handle: HANDLE) -> BOOL;
}

#[link(name = "user32")]
extern "system" {
    pub fn MessageBoxW(hwnd: HWND, text: *const u16, caption: *const u16, kind: UINT) -> i32;
}

pub const MB_OK: UINT = 0x0000_0000;
pub const MB_OKCANCEL: UINT = 0x0000_0001;
pub const MB_ICONWARNING: UINT = 0x0000_0030;
pub const MB_ICONERROR: UINT = 0x0000_0010;
pub const MB_ICONINFORMATION: UINT = 0x0000_0040;
pub const IDOK: i32 = 1;
pub const IDCANCEL: i32 = 2;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn last_error_string() -> String {
    format!("error {}", unsafe { GetLastError() })
}

/// Reads a NUL-terminated UTF-16 string from a raw pointer.
///
/// # Safety
/// `ptr` must be null or point to a valid NUL-terminated UTF-16 buffer.
pub unsafe fn string_from_wide(ptr: *const u16) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let mut len = 0usize;
    while *ptr.add(len) != 0 {
        len += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len))
}
