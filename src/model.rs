//! Item models and parsers for the three categories StartGuard manages.
//! Pure logic: every parser runs off-Windows under test.

use crate::json::{self, Value};

#[derive(Debug, Clone, PartialEq)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    /// Registry key path (`HKLM\...\Run`) or Startup folder path.
    pub location: String,
    /// `registry` or `folder` — the exact strings WinRecovery emits.
    pub source: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ServiceItem {
    pub name: String,
    pub display_name: String,
    pub state: String,
    pub process_id: u32,
    pub is_driver: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskItem {
    pub name: String,
    pub path: String,
    pub state: String,
}

impl TaskItem {
    pub fn is_disabled(&self) -> bool {
        self.state.eq_ignore_ascii_case("disabled")
    }
}

fn str_field(obj: &Value, key: &str) -> String {
    obj.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn parse_array_lenient(v: &Value) -> &[Value] {
    // ConvertTo-Json emits a bare object when there is exactly one item.
    match v {
        Value::Arr(items) => items,
        single @ Value::Obj(_) => std::slice::from_ref(single),
        _ => &[],
    }
}

pub fn parse_startup_entries(json_text: &str) -> Result<Vec<StartupEntry>, String> {
    let v = json::parse(json_text)?;
    let mut out = Vec::new();
    for item in parse_array_lenient(&v) {
        out.push(StartupEntry {
            name: str_field(item, "name"),
            command: str_field(item, "command"),
            location: str_field(item, "location"),
            source: str_field(item, "source"),
        });
    }
    Ok(out)
}

pub fn parse_services(json_text: &str) -> Result<Vec<ServiceItem>, String> {
    let v = json::parse(json_text)?;
    let mut out = Vec::new();
    for item in parse_array_lenient(&v) {
        out.push(ServiceItem {
            name: str_field(item, "name"),
            display_name: str_field(item, "display_name"),
            state: str_field(item, "state"),
            process_id: item
                .get("process_id")
                .and_then(Value::as_num)
                .unwrap_or(0.0) as u32,
            is_driver: item
                .get("is_driver")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });
    }
    Ok(out)
}

/// Parses `Get-ScheduledTask | Select-Object TaskName,TaskPath,State |
/// ConvertTo-Json` output.
pub fn parse_tasks(json_text: &str) -> Result<Vec<TaskItem>, String> {
    let v = json::parse(json_text)?;
    let mut out = Vec::new();
    for item in parse_array_lenient(&v) {
        out.push(TaskItem {
            name: str_field(item, "TaskName"),
            path: str_field(item, "TaskPath"),
            state: str_field(item, "State"),
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Root {
    Hklm,
    Hkcu,
}

/// Splits a WinRecovery startup `location` like
/// `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run` into its root and
/// subkey. Returns `None` for folder sources.
pub fn parse_registry_location(location: &str) -> Option<(Root, String)> {
    let (root, rest) = if let Some(r) = location.strip_prefix("HKLM\\") {
        (Root::Hklm, r.to_string())
    } else if let Some(r) = location.strip_prefix("HKCU\\") {
        (Root::Hkcu, r.to_string())
    } else {
        return None;
    };
    if rest.is_empty() {
        return None;
    }
    Some((root, rest))
}

/// The registry subkey StartGuard moves disabled values into, relative to
/// the entry's own key. Kept as a single constant so disable and undo can
/// never disagree about where the backup lives.
pub const DISABLED_SUBKEY: &str = "StartGuardDisabled";

/// Subfolder of a Startup folder that disabled shortcuts are moved into.
/// Windows only launches items directly in the Startup folder, not in
/// subfolders, so moving a shortcut here disables it.
pub const DISABLED_FOLDER: &str = "StartGuard-disabled";

/// Builds the PowerShell command that enumerates scheduled tasks as JSON.
pub fn ps_list_tasks_command() -> String {
    "Get-ScheduledTask | Select-Object TaskName,TaskPath,State | ConvertTo-Json -Compress"
        .to_string()
}

/// Builds the PowerShell command that disables one scheduled task.
pub fn ps_set_task_enabled_command(path: &str, name: &str, enabled: bool) -> String {
    let verb = if enabled {
        "Enable-ScheduledTask"
    } else {
        "Disable-ScheduledTask"
    };
    format!(
        "{} -TaskPath '{}' -TaskName '{}'",
        verb,
        path.replace('\'', "''"),
        name.replace('\'', "''")
    )
}

/// Sanitises a restore-point description the way the engine expects:
/// alphanumerics and ` -_.()`, truncated at 60 characters.
pub fn sanitise_description(raw: &str) -> String {
    let mut out: String = raw
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '(' | ')'))
        .take(60)
        .collect();
    if out.trim().is_empty() {
        out = "StartGuard change".to_string();
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_three_categories() {
        let startup = parse_startup_entries(
            r#"[{"name":"A","command":"a.exe","location":"HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run","source":"registry"}]"#,
        )
        .unwrap();
        assert_eq!(startup[0].source, "registry");

        let services = parse_services(
            r#"[{"name":"s","display_name":"S","state":"stopped","process_id":0,"is_driver":true}]"#,
        )
        .unwrap();
        assert!(services[0].is_driver);

        let tasks = parse_tasks(r#"{"TaskName":"T","TaskPath":"\\","State":"Disabled"}"#).unwrap();
        assert_eq!(tasks.len(), 1);
        assert!(tasks[0].is_disabled());
    }

    #[test]
    fn registry_location_parsing() {
        let (root, sub) =
            parse_registry_location("HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run")
                .unwrap();
        assert_eq!(root, Root::Hklm);
        assert_eq!(sub, "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run");
        assert!(parse_registry_location("C:\\Users\\x\\Startup").is_none());
        assert!(parse_registry_location("HKCU\\").is_none());
    }

    #[test]
    fn task_commands_quote_safely() {
        let cmd = ps_set_task_enabled_command("\\", "evil'; Remove-Item C:\\ -Recurse", false);
        assert!(cmd.contains("evil''; Remove-Item C:\\ -Recurse"));
        assert!(cmd.starts_with("Disable-ScheduledTask"));
        let cmd2 = ps_set_task_enabled_command("\\", "T", true);
        assert!(cmd2.starts_with("Enable-ScheduledTask"));
    }

    #[test]
    fn description_sanitiser_matches_engine_rules() {
        assert_eq!(sanitise_description("StartGuard: disabled é 中 €"), "StartGuard disabled é 中");
        assert_eq!(sanitise_description("   "), "StartGuard change");
        assert!(sanitise_description(&"x".repeat(100)).len() <= 60);
    }
}
