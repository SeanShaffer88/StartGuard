//! The StartGuard window. `cfg(windows)` only: a plain Win32 GUI — category
//! combo, item list, Disable / Undo buttons, status line. No frameworks.

#![cfg(windows)]
#![allow(non_snake_case, clippy::upper_case_acronyms)] // Win32 names keep their SDK spelling

use crate::actions::{self, Item};
use crate::engine::Engine;
use crate::journal::{self, Journal};
use crate::model::{parse_tasks, ps_list_tasks_command};
use crate::platform;
use crate::win32::*;
use std::ffi::c_void;

#[link(name = "comctl32")]
extern "system" {
    fn InitCommonControls();
}

const WM_DESTROY: UINT = 0x0002;
const WM_COMMAND: UINT = 0x0111;
const WM_SIZE: UINT = 0x0005;
const CBN_SELCHANGE: UINT = 1;
const LVM_FIRST: UINT = 0x1000;
const LVM_INSERTCOLUMNW: UINT = LVM_FIRST + 97;
const LVM_INSERTITEMW: UINT = LVM_FIRST + 77;
const LVM_SETITEMTEXTW: UINT = LVM_FIRST + 116;
const LVM_DELETEALLITEMS: UINT = LVM_FIRST + 9;
const LVM_GETNEXTITEM: UINT = LVM_FIRST + 12;
const LVCF_TEXT: UINT = 0x0004;
const LVCF_WIDTH: UINT = 0x0002;
const LVIF_TEXT: UINT = 0x0001;
const LVNI_SELECTED: UINT = 0x0002;
const LVS_REPORT: UINT = 0x0001;
const WS_CHILD: DWORD = 0x4000_0000;
const WS_VISIBLE: DWORD = 0x1000_0000;
const WS_TABSTOP: DWORD = 0x0001_0000;
const WS_BORDER: DWORD = 0x0080_0000;
const CBS_DROPDOWNLIST: DWORD = 0x0003;
const BS_PUSHBUTTON: DWORD = 0x0000_0000;
const ES_LEFT: DWORD = 0;
const WS_OVERLAPPEDWINDOW: DWORD = 0x00CF_0000;
const CW_USEDEFAULT: i32 = 0x8000_0000u32 as i32;
const SW_SHOWDEFAULT: i32 = 10;
const ID_CMD_REFRESH: usize = 1001;
const ID_CMD_DISABLE: usize = 1002;
const ID_CMD_UNDO: usize = 1003;
const ID_COMBO: usize = 1004;
const ID_LIST: usize = 1005;
const ID_STATUS: usize = 1006;

#[repr(C)]
struct WNDCLASSEXW {
    cbSize: UINT,
    style: UINT,
    lpfnWndProc: Option<unsafe extern "system" fn(HWND, UINT, WPARAM, LPARAM) -> LRESULT>,
    cbClsExtra: i32,
    cbWndExtra: i32,
    hInstance: HINSTANCE,
    hIcon: HANDLE,
    hCursor: HANDLE,
    hbrBackground: HANDLE,
    lpszMenuName: *const u16,
    lpszClassName: *const u16,
    hIconSm: HANDLE,
}

#[repr(C)]
struct MSG {
    hwnd: HWND,
    message: UINT,
    wParam: WPARAM,
    lParam: LPARAM,
    time: DWORD,
    pt_x: i32,
    pt_y: i32,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(cls: *const WNDCLASSEXW) -> u16;
    fn CreateWindowExW(
        ex_style: DWORD,
        class_name: *const u16,
        title: *const u16,
        style: DWORD,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: HWND,
        menu: HANDLE,
        instance: HINSTANCE,
        param: *mut c_void,
    ) -> HWND;
    fn ShowWindow(hwnd: HWND, cmd: i32) -> BOOL;
    fn UpdateWindow(hwnd: HWND) -> BOOL;
    fn GetMessageW(msg: *mut MSG, hwnd: HWND, min: UINT, max: UINT) -> BOOL;
    fn TranslateMessage(msg: *const MSG) -> BOOL;
    fn DispatchMessageW(msg: *const MSG) -> LRESULT;
    fn DefWindowProcW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT;
    fn PostQuitMessage(code: i32);
    fn SendMessageW(hwnd: HWND, msg: UINT, w: WPARAM, l: LPARAM) -> LRESULT;
    fn SetWindowLongPtrW(hwnd: HWND, index: i32, value: isize) -> isize;
    fn GetWindowLongPtrW(hwnd: HWND, index: i32) -> isize;
    fn GetClientRect(hwnd: HWND, rect: *mut RECT) -> BOOL;
    fn LoadCursorW(instance: HINSTANCE, name: *const u16) -> HANDLE;
    fn LoadIconW(instance: HINSTANCE, name: *const u16) -> HANDLE;
    fn GetSysColorBrush(color: i32) -> HANDLE;
}

const GWLP_USERDATA: i32 = -21;
const COLOR_WINDOW: i32 = 5;
const IDC_ARROW: u16 = 32512;

#[repr(C)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct LVITEMW {
    mask: UINT,
    iItem: i32,
    iSubItem: i32,
    state: UINT,
    stateMask: UINT,
    pszText: *mut u16,
    cchTextMax: i32,
    iImage: i32,
    lParam: LPARAM,
    iIndent: i32,
    iGroupId: i32,
    cColumns: UINT,
    puTile: *mut UINT,
    piColFmt: *mut i32,
    iGroup: i32,
}

#[repr(C)]
struct LVCOLUMNW {
    mask: UINT,
    fmt: i32,
    cx: i32,
    pszText: *mut u16,
    cchTextMax: i32,
    iSubItem: i32,
    iImage: i32,
    iOrder: i32,
    cxMin: i32,
    cxDefault: i32,
    cxIdeal: i32,
}

struct State {
    engine: Engine,
    journal: Journal,
    journal_path: std::path::PathBuf,
    items: Vec<Item>,
    hwnd_list: HWND,
    hwnd_status: HWND,
    hwnd_combo: HWND,
}

fn set_status(state: &State, text: &str) {
    let w = wide(text);
    unsafe {
        SendMessageW(
            state.hwnd_status,
            0x0001, /*WM_SETTEXT*/
            0,
            w.as_ptr() as LPARAM,
        )
    };
}

fn current_timestamp() -> String {
    // Local time as YYYY-MM-DD HH:MM — good enough for a journal label.
    #[cfg(windows)]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let days = secs / 86400;
        let rem = secs % 86400;
        let (y, m, d) = civil_from_days(days as i64);
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            y,
            m,
            d,
            rem / 3600,
            (rem % 3600) / 60
        )
    }
    #[cfg(not(windows))]
    {
        "2026-12-05 00:00".to_string()
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn load_items(state: &mut State, category: usize) -> Result<(), String> {
    let items = match category {
        0 => state
            .engine
            .list_startup_entries()?
            .into_iter()
            .map(Item::Startup)
            .collect(),
        1 => state
            .engine
            .list_services()?
            .into_iter()
            .filter(|s| !s.is_driver)
            .map(Item::Service)
            .collect(),
        _ => {
            let raw = platform::run_powershell(&ps_list_tasks_command())?;
            parse_tasks(&raw)?.into_iter().map(Item::Task).collect()
        }
    };
    state.items = items;
    Ok(())
}

fn populate_list(state: &State) {
    unsafe {
        SendMessageW(state.hwnd_list, LVM_DELETEALLITEMS, 0, 0);
        for (i, item) in state.items.iter().enumerate() {
            let (name, detail, status) = match item {
                Item::Startup(e) => (
                    e.name.clone(),
                    format!("{}  [{}]", e.command, e.location),
                    e.source.clone(),
                ),
                Item::Service(s) => (s.name.clone(), s.display_name.clone(), s.state.clone()),
                Item::Task(t) => (t.name.clone(), t.path.clone(), t.state.clone()),
            };
            let mut text = wide(&name);
            let mut lv = LVITEMW {
                mask: LVIF_TEXT,
                iItem: i as i32,
                iSubItem: 0,
                state: 0,
                stateMask: 0,
                pszText: text.as_mut_ptr(),
                cchTextMax: 0,
                iImage: 0,
                lParam: 0,
                iIndent: 0,
                iGroupId: 0,
                cColumns: 0,
                puTile: std::ptr::null_mut(),
                piColFmt: std::ptr::null_mut(),
                iGroup: 0,
            };
            SendMessageW(
                state.hwnd_list,
                LVM_INSERTITEMW,
                0,
                &mut lv as *mut _ as LPARAM,
            );
            for (col, val) in [(1usize, detail), (2, status)] {
                let mut w = wide(&val);
                let mut lv = LVITEMW {
                    mask: LVIF_TEXT,
                    iItem: i as i32,
                    iSubItem: col as i32,
                    state: 0,
                    stateMask: 0,
                    pszText: w.as_mut_ptr(),
                    cchTextMax: 0,
                    iImage: 0,
                    lParam: 0,
                    iIndent: 0,
                    iGroupId: 0,
                    cColumns: 0,
                    puTile: std::ptr::null_mut(),
                    piColFmt: std::ptr::null_mut(),
                    iGroup: 0,
                };
                SendMessageW(
                    state.hwnd_list,
                    LVM_SETITEMTEXTW,
                    i,
                    &mut lv as *mut _ as LPARAM,
                );
            }
        }
    }
}

fn selected_items(state: &State) -> Vec<Item> {
    let mut out = Vec::new();
    unsafe {
        let mut idx = SendMessageW(
            state.hwnd_list,
            LVM_GETNEXTITEM,
            -1isize as WPARAM,
            (LVNI_SELECTED << 16) as LPARAM,
        ) as i32;
        while idx >= 0 {
            if (idx as usize) < state.items.len() {
                out.push(state.items[idx as usize].clone());
            }
            idx = SendMessageW(
                state.hwnd_list,
                LVM_GETNEXTITEM,
                idx as WPARAM,
                (LVNI_SELECTED << 16) as LPARAM,
            ) as i32;
        }
    }
    out
}

fn on_disable(state: &mut State) {
    let sel = selected_items(state);
    if sel.is_empty() {
        set_status(state, "Select an item first.");
        return;
    }
    let labels: Vec<String> = sel.iter().map(|i| i.label()).collect();
    let question = format!(
        "Disable {} item(s)?\n\n{}\n\nA restore point is created first, and the change is recorded for Undo.",
        sel.len(),
        labels.join("\n")
    );
    let qw = wide(&question);
    let cap = wide("StartGuard — confirm disable");
    let answer = unsafe {
        MessageBoxW(
            NULL,
            qw.as_ptr(),
            cap.as_ptr(),
            MB_OKCANCEL | MB_ICONWARNING,
        )
    };
    if answer != IDOK {
        return;
    }
    match actions::apply_batch(
        &state.engine,
        &mut state.journal,
        &sel,
        true,
        &current_timestamp(),
    ) {
        Ok((batch, errors)) => {
            if let Err(e) = state.journal.save(&state.journal_path) {
                set_status(state, &format!("WARNING: journal save failed: {}", e));
            }
            let msg = if errors.is_empty() {
                format!(
                    "Disabled {} item(s). Restore point: {}. Undo available.",
                    batch.ops.len(),
                    batch.restore_point.as_deref().unwrap_or("-")
                )
            } else {
                format!(
                    "Disabled with {} error(s): {}",
                    errors.len(),
                    errors.join("; ")
                )
            };
            set_status(state, &msg);
        }
        Err(e) => {
            let w = wide(&e);
            let cap = wide("StartGuard — restore point failed");
            unsafe { MessageBoxW(NULL, w.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONERROR) };
            set_status(state, "No changes made.");
        }
    }
    let cat = current_category(state);
    let _ = load_items(state, cat);
    populate_list(state);
}

fn on_undo(state: &mut State) {
    match actions::undo_last(&mut state.journal) {
        Ok((batch, errors)) => {
            if let Err(e) = state.journal.save(&state.journal_path) {
                set_status(state, &format!("WARNING: journal save failed: {}", e));
            } else if errors.is_empty() {
                set_status(
                    state,
                    &format!(
                        "Undid: {} ({} item(s)).",
                        batch.description,
                        batch.ops.len()
                    ),
                );
            } else {
                set_status(state, &format!("Undo partial: {}", errors.join("; ")));
            }
        }
        Err(e) => set_status(state, &e),
    }
    let cat = current_category(state);
    let _ = load_items(state, cat);
    populate_list(state);
}

fn current_category(state: &State) -> usize {
    unsafe {
        let idx = SendMessageW(state.hwnd_combo, 0x0146 /*CB_GETCURSEL*/, 0, 0);
        if idx < 0 {
            0
        } else {
            idx as usize
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: UINT,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_SIZE => {
            let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
            if !state.is_null() {
                let s = &*state;
                let mut rc = RECT {
                    left: 0,
                    top: 0,
                    right: 0,
                    bottom: 0,
                };
                GetClientRect(hwnd, &mut rc);
                let h = rc.bottom - rc.top;
                SetWindowPos(
                    s.hwnd_combo,
                    NULL,
                    10,
                    10,
                    200,
                    24,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                SetWindowPos(
                    s.hwnd_list,
                    NULL,
                    10,
                    44,
                    rc.right - 20,
                    h - 44 - 70,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                SetWindowPos(
                    s.hwnd_status,
                    NULL,
                    10,
                    h - 26,
                    rc.right - 20,
                    20,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            0
        }
        WM_COMMAND => {
            let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
            if state.is_null() {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
            }
            let id = wparam & 0xFFFF;
            let code = (wparam >> 16) as UINT;
            match id {
                ID_CMD_REFRESH => {
                    let s = &mut *state;
                    let cat = current_category(s);
                    match load_items(s, cat) {
                        Ok(()) => {
                            populate_list(s);
                            set_status(
                                s,
                                &format!(
                                    "Loaded {} item(s). Engine {}.",
                                    s.items.len(),
                                    s.engine.version()
                                ),
                            );
                        }
                        Err(e) => set_status(s, &format!("Load failed: {}", e)),
                    }
                }
                ID_CMD_DISABLE => on_disable(&mut *state),
                ID_CMD_UNDO => on_undo(&mut *state),
                _ => {
                    if id == ID_COMBO && code == CBN_SELCHANGE {
                        let s = &mut *state;
                        let cat = current_category(s);
                        if load_items(s, cat).is_ok() {
                            populate_list(s);
                            set_status(s, &format!("Loaded {} item(s).", s.items.len()));
                        }
                    }
                }
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[link(name = "user32")]
extern "system" {
    fn SetWindowPos(hwnd: HWND, after: HWND, x: i32, y: i32, cx: i32, cy: i32, flags: UINT)
        -> BOOL;
}

const SWP_NOZORDER: UINT = 0x0004;
const SWP_NOACTIVATE: UINT = 0x0010;

pub fn run() -> i32 {
    unsafe {
        InitCommonControls();
        if !platform::is_elevated() {
            let note = wide("StartGuard needs administrator rights to change startup items, services, and tasks. Relaunching elevated...");
            let cap = wide("StartGuard");
            MessageBoxW(
                NULL,
                note.as_ptr(),
                cap.as_ptr(),
                MB_OK | MB_ICONINFORMATION,
            );
            if platform::relaunch_elevated() {
                return 0;
            }
            let err = wide("Could not relaunch elevated. Run StartGuard as administrator.");
            MessageBoxW(NULL, err.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONERROR);
            return 1;
        }
        let engine = match Engine::load() {
            Ok(e) => e,
            Err(e) => {
                let w = wide(&format!("Cannot start: {}", e));
                let cap = wide("StartGuard");
                MessageBoxW(NULL, w.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONERROR);
                return 1;
            }
        };
        let journal_path = journal::default_path();
        let journal = Journal::load(&journal_path).unwrap_or_default();

        let class_name = wide("StartGuardWnd");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as UINT,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: NULL,
            hIcon: LoadIconW(NULL, std::ptr::null()),
            hCursor: LoadCursorW(NULL, IDC_ARROW as *const u16),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: NULL,
        };
        RegisterClassExW(&wc);

        let title = wide("StartGuard — startup, services, scheduled tasks");
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            980,
            620,
            NULL,
            NULL,
            NULL,
            std::ptr::null_mut(),
        );
        if hwnd.is_null() {
            return 1;
        }

        let state = Box::new(State {
            engine,
            journal,
            journal_path,
            items: Vec::new(),
            hwnd_list: NULL,
            hwnd_status: NULL,
            hwnd_combo: NULL,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

        // Controls.
        let combo_class = wide("ComboBox");
        let list_class = wide("SysListView32");
        let btn_class = wide("Button");
        let static_class = wide("Static");
        let combo = CreateWindowExW(
            0,
            combo_class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | CBS_DROPDOWNLIST,
            10,
            10,
            200,
            200,
            hwnd,
            ID_COMBO as *mut c_void,
            NULL,
            std::ptr::null_mut(),
        );
        for label in ["Startup apps", "Services", "Scheduled tasks"] {
            let w = wide(label);
            SendMessageW(combo, 0x0143 /*CB_ADDSTRING*/, 0, w.as_ptr() as LPARAM);
        }
        SendMessageW(combo, 0x0146 /*CB_SETCURSEL*/, 0, 0);
        let list = CreateWindowExW(
            0,
            list_class.as_ptr(),
            std::ptr::null(),
            WS_CHILD | WS_VISIBLE | WS_BORDER | LVS_REPORT,
            10,
            44,
            940,
            440,
            hwnd,
            ID_LIST as *mut c_void,
            NULL,
            std::ptr::null_mut(),
        );
        for (i, (label, width)) in [("Name", 260i32), ("Details", 460), ("State / source", 160)]
            .iter()
            .enumerate()
        {
            let mut w = wide(label);
            let col = LVCOLUMNW {
                mask: LVCF_TEXT | LVCF_WIDTH,
                fmt: 0,
                cx: *width,
                pszText: w.as_mut_ptr(),
                cchTextMax: 0,
                iSubItem: i as i32,
                iImage: 0,
                iOrder: i as i32,
                cxMin: 0,
                cxDefault: 0,
                cxIdeal: 0,
            };
            SendMessageW(list, LVM_INSERTCOLUMNW, i, &col as *const _ as LPARAM);
        }
        let mk_btn = |id: usize, x: i32, label: &str| {
            let w = wide(label);
            CreateWindowExW(
                0,
                btn_class.as_ptr(),
                w.as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                x,
                500,
                150,
                28,
                hwnd,
                id as *mut c_void,
                NULL,
                std::ptr::null_mut(),
            )
        };
        mk_btn(ID_CMD_REFRESH, 10, "Refresh");
        mk_btn(ID_CMD_DISABLE, 170, "Disable selected");
        mk_btn(ID_CMD_UNDO, 330, "Undo last change");
        let status = CreateWindowExW(
            0,
            static_class.as_ptr(),
            wide("Ready.").as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_LEFT,
            10,
            540,
            940,
            20,
            hwnd,
            ID_STATUS as *mut c_void,
            NULL,
            std::ptr::null_mut(),
        );

        // Patch the state with control handles.
        let s = &mut *(GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State);
        s.hwnd_combo = combo;
        s.hwnd_list = list;
        s.hwnd_status = status;

        if load_items(s, 0).is_ok() {
            populate_list(s);
            set_status(
                s,
                &format!(
                    "Loaded {} startup item(s). Engine {}.",
                    s.items.len(),
                    s.engine.version()
                ),
            );
        } else {
            set_status(
                s,
                "Could not load startup items — is winrecovery.dll next to the exe?",
            );
        }

        ShowWindow(hwnd, SW_SHOWDEFAULT);
        UpdateWindow(hwnd);
        let mut m = MSG {
            hwnd: NULL,
            message: 0,
            wParam: 0,
            lParam: 0,
            time: 0,
            pt_x: 0,
            pt_y: 0,
        };
        while GetMessageW(&mut m, NULL, 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        0
    }
}
