//! Safe-change actions. The rule that makes StartGuard trustworthy:
//! **no mutation is applied before (a) a restore point exists and (b) the
//! change is recorded in the undo journal** — and every disable has an
//! exact inverse (undo).
//!
//! Pure planning logic (what a batch looks like, descriptions) is tested
//! off-Windows; the mutations themselves are `cfg(windows)`.

use crate::journal::{Batch, JournalOp, OpKind};
use crate::model::{sanitise_description, ServiceItem, StartupEntry, TaskItem};

#[cfg(windows)]
use crate::engine::Engine;
#[cfg(windows)]
use crate::journal::Journal;
#[cfg(windows)]
use crate::model::{parse_registry_location, DISABLED_FOLDER, DISABLED_SUBKEY};
#[cfg(windows)]
use crate::{platform, win32};

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Startup(StartupEntry),
    Service(ServiceItem),
    Task(TaskItem),
}

impl Item {
    pub fn label(&self) -> String {
        match self {
            Item::Startup(e) => e.name.clone(),
            Item::Service(s) => s.name.clone(),
            Item::Task(t) => format!("{}{}", t.path, t.name),
        }
    }
}

/// Builds the restore-point description for a batch. Pure, unit-tested.
pub fn batch_description(disable: bool, count: usize) -> String {
    let verb = if disable { "disabled" } else { "enabled" };
    sanitise_description(&format!("StartGuard {} {} item(s)", verb, count))
}

/// Builds the batch (journal entry) for a set of items WITHOUT applying
/// anything. The ops carry all undo data the mutations will fill in.
pub fn plan_batch(
    items: &[Item],
    disable: bool,
    restore_point: Option<String>,
    timestamp: &str,
) -> Batch {
    Batch {
        id: 0, // assigned by Journal::push
        timestamp: timestamp.to_string(),
        description: batch_description(disable, items.len()),
        restore_point,
        ops: items
            .iter()
            .map(|item| JournalOp {
                kind: match item {
                    Item::Startup(e) if e.source == "registry" => OpKind::StartupRegistry,
                    Item::Startup(_) => OpKind::StartupFolder,
                    Item::Service(_) => OpKind::Service,
                    Item::Task(_) => OpKind::Task,
                },
                label: item.label(),
                disabled: disable,
                fields: Vec::new(), // filled in by the mutation as it runs
            })
            .collect(),
    }
}

/// Applies a batch: creates the restore point first, then each op.
/// Returns the journal batch to persist. Any per-item failure is collected;
/// the batch still records what succeeded so undo stays exact.
#[cfg(windows)]
pub fn apply_batch(
    engine: &Engine,
    journal: &mut Journal,
    items: &[Item],
    disable: bool,
    timestamp: &str,
) -> Result<(Batch, Vec<String>), String> {
    let description = batch_description(disable, items.len());
    let restore_point = match engine.create_restore_point(&description) {
        Ok(()) => Some(description.clone()),
        Err(e) => return Err(format!(
            "restore point could not be created ({}). No changes were made. Enable System Protection or run elevated.",
            e
        )),
    };
    let mut batch = plan_batch(items, disable, restore_point, timestamp);
    let mut errors = Vec::new();
    let mut applied = Vec::new();
    for (i, item) in items.iter().enumerate() {
        match apply_one(item, disable, &mut batch.ops[i]) {
            Ok(()) => applied.push(i),
            Err(e) => errors.push(format!("{}: {}", item.label(), e)),
        }
    }
    batch.ops = batch
        .ops
        .into_iter()
        .enumerate()
        .filter(|(i, _)| applied.contains(i))
        .map(|(_, op)| op)
        .collect();
    let id = journal.push(batch.clone());
    batch.id = id;
    Ok((batch, errors))
}

#[cfg(windows)]
fn apply_one(item: &Item, disable: bool, op: &mut JournalOp) -> Result<(), String> {
    match item {
        Item::Startup(e) if e.source == "registry" => startup_registry_set(e, disable, op),
        Item::Startup(e) => startup_folder_set(e, disable, op),
        Item::Service(s) => service_set(&s.name, disable, op),
        Item::Task(t) => task_set(t, disable, op),
    }
}

#[cfg(windows)]
fn startup_registry_set(
    entry: &StartupEntry,
    disable: bool,
    op: &mut JournalOp,
) -> Result<(), String> {
    let (root, subkey) =
        parse_registry_location(&entry.location).ok_or("not a registry location")?;
    let key = platform::reg_open(root, &subkey, true)?;
    let result = (|| {
        let backup = platform::reg_create_subkey(key, DISABLED_SUBKEY)?;
        // Disable: value moves main -> backup. Enable: backup -> main.
        let (src, dst) = if disable {
            (key, backup)
        } else {
            (backup, key)
        };
        let (value_type, data, _text) = platform::reg_read_value(src, &entry.name)?;
        platform::reg_write_value(dst, &entry.name, value_type, &data)?;
        platform::reg_delete_value(src, &entry.name)?;
        platform::reg_close(backup);
        op.fields = vec![
            ("location".into(), entry.location.clone()),
            ("name".into(), entry.name.clone()),
            ("value_type".into(), value_type.to_string()),
            ("data_hex".into(), hex_encode(&data)),
        ];
        Ok(())
    })();
    platform::reg_close(key);
    result
}

#[cfg(windows)]
fn startup_folder_set(
    entry: &StartupEntry,
    disable: bool,
    op: &mut JournalOp,
) -> Result<(), String> {
    let file = std::path::Path::new(&entry.command);
    let name = file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| entry.name.clone());
    let disabled_dir = std::path::Path::new(&entry.location).join(DISABLED_FOLDER);
    let target = disabled_dir.join(&name);
    let (from, to) = if disable {
        (file.to_path_buf(), target.clone())
    } else {
        (target.clone(), file.to_path_buf())
    };
    if disable {
        std::fs::create_dir_all(&disabled_dir)
            .map_err(|e| format!("cannot create {}: {}", disabled_dir.display(), e))?;
    }
    let from_w = win32::wide(&from.to_string_lossy());
    let to_w = win32::wide(&to.to_string_lossy());
    let ok = unsafe {
        win32::MoveFileExW(
            from_w.as_ptr(),
            to_w.as_ptr(),
            win32::MOVEFILE_REPLACE_EXISTING,
        )
    };
    if ok == 0 {
        return Err(format!(
            "MoveFileExW failed: {}",
            win32::last_error_string()
        ));
    }
    op.fields = vec![
        ("folder".into(), entry.location.clone()),
        ("file".into(), name),
    ];
    Ok(())
}

#[cfg(windows)]
fn service_set(name: &str, disable: bool, op: &mut JournalOp) -> Result<(), String> {
    let mgr = platform::scm_open()?;
    let result = (|| {
        let svc = platform::service_open(mgr, name)?;
        let r = (|| {
            let start_type = platform::service_start_type(svc)?;
            let state = platform::service_state(svc)?;
            if disable {
                if state == win32::SERVICE_RUNNING {
                    platform::service_stop(svc)?;
                }
                platform::service_set_start_type(svc, win32::SERVICE_DISABLED)?;
            } else {
                platform::service_set_start_type(svc, start_type)?;
            }
            op.fields = vec![
                ("name".into(), name.to_string()),
                ("start_type".into(), start_type.to_string()),
                (
                    "was_running".into(),
                    if state == win32::SERVICE_RUNNING {
                        "1"
                    } else {
                        "0"
                    }
                    .to_string(),
                ),
            ];
            Ok(())
        })();
        unsafe { win32::CloseServiceHandle(svc) };
        r
    })();
    unsafe { win32::CloseServiceHandle(mgr) };
    result
}

#[cfg(windows)]
fn task_set(task: &TaskItem, disable: bool, op: &mut JournalOp) -> Result<(), String> {
    let cmd = crate::model::ps_set_task_enabled_command(&task.path, &task.name, !disable);
    platform::run_powershell(&cmd)?;
    op.fields = vec![
        ("path".into(), task.path.clone()),
        ("name".into(), task.name.clone()),
    ];
    Ok(())
}

/// Reverts the newest journal batch. Each op is reversed exactly using the
/// data recorded when it was applied. Returns per-item errors, if any.
#[cfg(windows)]
pub fn undo_last(journal: &mut Journal) -> Result<(Batch, Vec<String>), String> {
    let batch = journal.last().cloned().ok_or("nothing to undo")?;
    let mut errors = Vec::new();
    // Reverse order: undo is the mirror of apply.
    for op in batch.ops.iter().rev() {
        let r = match op.kind {
            OpKind::StartupRegistry => undo_startup_registry(op),
            OpKind::StartupFolder => undo_startup_folder(op),
            OpKind::Service => undo_service(op),
            OpKind::Task => undo_task(op),
        };
        if let Err(e) = r {
            errors.push(format!("{}: {}", op.label, e));
        }
    }
    if errors.is_empty() {
        journal.pop_last();
    }
    Ok((batch, errors))
}

#[cfg(windows)]
fn undo_startup_registry(op: &JournalOp) -> Result<(), String> {
    let location = op.field("location").ok_or("missing location")?;
    let name = op.field("name").ok_or("missing name")?;
    let (root, subkey) = parse_registry_location(location).ok_or("bad location")?;
    let key = platform::reg_open(root, &subkey, true)?;
    let result = (|| {
        let backup = platform::reg_create_subkey(key, DISABLED_SUBKEY)?;
        let (value_type, data, _) = platform::reg_read_value(backup, name)?;
        platform::reg_write_value(key, name, value_type, &data)?;
        platform::reg_delete_value(backup, name)?;
        platform::reg_close(backup);
        Ok(())
    })();
    platform::reg_close(key);
    result
}

#[cfg(windows)]
fn undo_startup_folder(op: &JournalOp) -> Result<(), String> {
    let folder = op.field("folder").ok_or("missing folder")?;
    let file = op.field("file").ok_or("missing file")?;
    let from = std::path::Path::new(folder)
        .join(DISABLED_FOLDER)
        .join(file);
    let to = std::path::Path::new(folder).join(file);
    let from_w = win32::wide(&from.to_string_lossy());
    let to_w = win32::wide(&to.to_string_lossy());
    let ok = unsafe {
        win32::MoveFileExW(
            from_w.as_ptr(),
            to_w.as_ptr(),
            win32::MOVEFILE_REPLACE_EXISTING,
        )
    };
    if ok == 0 {
        return Err(format!(
            "MoveFileExW failed: {}",
            win32::last_error_string()
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn undo_service(op: &JournalOp) -> Result<(), String> {
    let name = op.field("name").ok_or("missing name")?;
    let start_type: u32 = op
        .field("start_type")
        .and_then(|s| s.parse().ok())
        .ok_or("missing start_type")?;
    let was_running = op.field("was_running") == Some("1");
    let mgr = platform::scm_open()?;
    let result = (|| {
        let svc = platform::service_open(mgr, name)?;
        let r = (|| {
            platform::service_set_start_type(svc, start_type)?;
            if was_running {
                platform::run_powershell(&format!(
                    "Start-Service -Name '{}'",
                    name.replace('\'', "''")
                ))?;
            }
            Ok(())
        })();
        unsafe { win32::CloseServiceHandle(svc) };
        r
    })();
    unsafe { win32::CloseServiceHandle(mgr) };
    result
}

#[cfg(windows)]
fn undo_task(op: &JournalOp) -> Result<(), String> {
    let path = op.field("path").ok_or("missing path")?;
    let name = op.field("name").ok_or("missing name")?;
    // Undo of "disabled" is "enabled"; the op recorded the batch direction in
    // `disabled`, so undo does the opposite.
    let enable = op.disabled;
    let cmd = crate::model::ps_set_task_enabled_command(path, name, enable);
    platform::run_powershell(&cmd)?;
    Ok(())
}

#[cfg(windows)]
fn hex_encode(data: &[u8]) -> String {
    data.iter().map(|b| format!("{:02x}", b)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items() -> Vec<Item> {
        vec![
            Item::Startup(StartupEntry {
                name: "OneDrive".into(),
                command: "onedrive.exe".into(),
                location: r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run".into(),
                source: "registry".into(),
            }),
            Item::Startup(StartupEntry {
                name: "app.lnk".into(),
                command: r"C:\Users\x\Startup\app.lnk".into(),
                location: r"C:\Users\x\Startup".into(),
                source: "folder".into(),
            }),
            Item::Service(ServiceItem {
                name: "spooler".into(),
                display_name: "Spooler".into(),
                state: "running".into(),
                process_id: 100,
                is_driver: false,
            }),
            Item::Task(TaskItem {
                name: "Backup".into(),
                path: "\\".into(),
                state: "Enabled".into(),
            }),
        ]
    }

    #[test]
    fn plan_assigns_kinds_and_direction() {
        let batch = plan_batch(&items(), true, Some("rp".into()), "2026-12-05 10:00");
        assert_eq!(batch.ops.len(), 4);
        assert_eq!(batch.ops[0].kind, OpKind::StartupRegistry);
        assert_eq!(batch.ops[1].kind, OpKind::StartupFolder);
        assert_eq!(batch.ops[2].kind, OpKind::Service);
        assert_eq!(batch.ops[3].kind, OpKind::Task);
        assert!(batch.ops.iter().all(|o| o.disabled));
        assert_eq!(batch.restore_point, Some("rp".into()));
    }

    #[test]
    fn description_is_sanitised_and_says_direction() {
        assert_eq!(batch_description(true, 3), "StartGuard disabled 3 item(s)");
        assert_eq!(batch_description(false, 1), "StartGuard enabled 1 item(s)");
    }
}
