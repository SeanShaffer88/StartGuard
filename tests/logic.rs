//! Off-Windows integration tests for StartGuard's pure logic: the JSON the
//! engine returns, the item models, the undo journal, and batch planning.

use startguard::actions::{batch_description, plan_batch, Item};
use startguard::journal::{Journal, OpKind};
use startguard::model::{
    parse_registry_location, parse_services, parse_startup_entries, parse_tasks, Root,
    DISABLED_FOLDER, DISABLED_SUBKEY,
};

#[test]
fn engine_startup_json_parses() {
    let raw = r#"[
        {"name":"OneDrive","command":"%localappdata%\\Microsoft\\OneDrive\\OneDrive.exe /background","location":"HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run","source":"registry"},
        {"name":"notes.lnk","command":"C:\\Users\\me\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\notes.lnk","location":"C:\\Users\\me\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\Startup","source":"folder"}
    ]"#;
    let entries = parse_startup_entries(raw).unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].source, "registry");
    assert_eq!(entries[1].source, "folder");
    let (root, sub) = parse_registry_location(&entries[0].location).unwrap();
    assert_eq!(root, Root::Hklm);
    assert!(sub.ends_with("Run"));
}

#[test]
fn engine_services_json_parses() {
    let raw = r#"[
        {"name":"Spooler","display_name":"Print Spooler","state":"running","process_id":2104,"is_driver":false},
        {"name":"WdFilter","display_name":"Windows Defender","state":"running","process_id":0,"is_driver":true}
    ]"#;
    let services = parse_services(raw).unwrap();
    assert_eq!(services[0].process_id, 2104);
    assert!(services[1].is_driver);
}

#[test]
fn powershell_task_json_parses_single_and_many() {
    let single = parse_tasks(r#"{"TaskName":"Backup","TaskPath":"\\","State":"Enabled"}"#).unwrap();
    assert_eq!(single.len(), 1);
    let many = parse_tasks(
        r#"[{"TaskName":"A","TaskPath":"\\","State":"Disabled"},{"TaskName":"B","TaskPath":"\\Vendor\\","State":"Ready"}]"#,
    )
    .unwrap();
    assert_eq!(many.len(), 2);
    assert!(many[0].is_disabled());
    assert!(!many[1].is_disabled());
}

#[test]
fn planned_batch_is_undoable_by_construction() {
    let items = vec![
        Item::Service(startguard::model::ServiceItem {
            name: "Spooler".into(),
            display_name: "Print Spooler".into(),
            state: "running".into(),
            process_id: 2104,
            is_driver: false,
        }),
        Item::Task(startguard::model::TaskItem {
            name: "Backup".into(),
            path: "\\".into(),
            state: "Enabled".into(),
        }),
    ];
    let batch = plan_batch(&items, true, Some("rp".into()), "2026-12-05 10:00");
    assert_eq!(batch.ops[0].kind, OpKind::Service);
    assert_eq!(batch.ops[1].kind, OpKind::Task);
    assert_eq!(batch_description(true, 2), "StartGuard disabled 2 item(s)");

    let mut journal = Journal::new();
    let id = journal.push(batch.clone());
    assert_eq!(id, 1);
    let mut batch = batch;
    batch.id = id; // Journal::push assigns the id, as apply_batch relies on
    let restored = Journal::from_json(&journal.to_json()).unwrap();
    assert_eq!(restored.last().unwrap(), &batch);
}

#[test]
fn disabled_paths_are_single_sourced() {
    assert_eq!(DISABLED_SUBKEY, "StartGuardDisabled");
    assert_eq!(DISABLED_FOLDER, "StartGuard-disabled");
}
