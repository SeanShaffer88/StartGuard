//! The undo journal. Pure logic plus file IO, tested off-Windows.
//!
//! Every change batch is recorded here before it is applied, with enough
//! detail to reverse each operation exactly. The journal is the app's
//! "undo" — it lives at `%ProgramData%\StartGuard\journal.json`.

use crate::json::{self, Value};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    StartupRegistry,
    StartupFolder,
    Service,
    Task,
}

impl OpKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            OpKind::StartupRegistry => "startup-registry",
            OpKind::StartupFolder => "startup-folder",
            OpKind::Service => "service",
            OpKind::Task => "task",
        }
    }

    fn from_str(s: &str) -> Option<OpKind> {
        Some(match s {
            "startup-registry" => OpKind::StartupRegistry,
            "startup-folder" => OpKind::StartupFolder,
            "service" => OpKind::Service,
            "task" => OpKind::Task,
            _ => return None,
        })
    }
}

/// One reversible operation. `fields` carries the kind-specific undo data
/// (original registry value bytes, original service start type, task
/// identity, ...), so undo never has to guess.
#[derive(Debug, Clone, PartialEq)]
pub struct JournalOp {
    pub kind: OpKind,
    /// Human-readable label shown in the UI, e.g. the item name.
    pub label: String,
    /// True if the batch disabled the item, false if it enabled it.
    pub disabled: bool,
    pub fields: Vec<(String, String)>,
}

impl JournalOp {
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn to_value(&self) -> Value {
        Value::Obj(vec![
            ("kind".into(), Value::Str(self.kind.as_str().into())),
            ("label".into(), Value::Str(self.label.clone())),
            ("disabled".into(), Value::Bool(self.disabled)),
            (
                "fields".into(),
                Value::Obj(
                    self.fields
                        .iter()
                        .map(|(k, v)| (k.clone(), Value::Str(v.clone())))
                        .collect(),
                ),
            ),
        ])
    }

    fn from_value(v: &Value) -> Option<JournalOp> {
        let kind = OpKind::from_str(v.get("kind")?.as_str()?)?;
        let label = v.get("label").and_then(Value::as_str)?.to_string();
        let disabled = v.get("disabled").and_then(Value::as_bool).unwrap_or(true);
        let mut fields = Vec::new();
        if let Some(Value::Obj(fs)) = v.get("fields") {
            for (k, val) in fs {
                fields.push((k.clone(), val.as_str()?.to_string()));
            }
        }
        Some(JournalOp {
            kind,
            label,
            disabled,
            fields,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub id: u64,
    pub timestamp: String,
    pub description: String,
    /// Description of the restore point created before the batch, if any.
    pub restore_point: Option<String>,
    pub ops: Vec<JournalOp>,
}

impl Batch {
    fn to_value(&self) -> Value {
        Value::Obj(vec![
            ("id".into(), Value::Num(self.id as f64)),
            (
                "timestamp".into(),
                Value::Str(self.timestamp.clone()),
            ),
            (
                "description".into(),
                Value::Str(self.description.clone()),
            ),
            (
                "restore_point".into(),
                match &self.restore_point {
                    Some(d) => Value::Str(d.clone()),
                    None => Value::Null,
                },
            ),
            (
                "ops".into(),
                Value::Arr(self.ops.iter().map(JournalOp::to_value).collect()),
            ),
        ])
    }

    fn from_value(v: &Value) -> Option<Batch> {
        let mut ops = Vec::new();
        if let Some(Value::Arr(items)) = v.get("ops") {
            for item in items {
                ops.push(JournalOp::from_value(item)?);
            }
        }
        Some(Batch {
            id: v.get("id").and_then(Value::as_num)? as u64,
            timestamp: v.get("timestamp").and_then(Value::as_str)?.to_string(),
            description: v
                .get("description")
                .and_then(Value::as_str)?
                .to_string(),
            restore_point: v
                .get("restore_point")
                .and_then(Value::as_str)
                .map(|s| s.to_string()),
            ops,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Journal {
    pub batches: Vec<Batch>,
    pub next_id: u64,
}

impl Journal {
    pub fn new() -> Journal {
        Journal {
            batches: Vec::new(),
            next_id: 1,
        }
    }

    /// Appends a batch, assigning it the next id. Returns the id.
    pub fn push(&mut self, mut batch: Batch) -> u64 {
        batch.id = self.next_id;
        self.next_id += 1;
        let id = batch.id;
        self.batches.push(batch);
        id
    }

    /// The most recent batch, if any — the one Undo reverts.
    pub fn last(&self) -> Option<&Batch> {
        self.batches.last()
    }

    /// Removes the most recent batch (called after it has been undone).
    pub fn pop_last(&mut self) -> Option<Batch> {
        self.batches.pop()
    }

    pub fn to_json(&self) -> String {
        json::to_string(&Value::Obj(vec![
            ("next_id".into(), Value::Num(self.next_id as f64)),
            (
                "batches".into(),
                Value::Arr(self.batches.iter().map(Batch::to_value).collect()),
            ),
        ]))
    }

    pub fn from_json(text: &str) -> Result<Journal, String> {
        let v = json::parse(text)?;
        let next_id = v
            .get("next_id")
            .and_then(Value::as_num)
            .unwrap_or(1.0) as u64;
        let mut batches = Vec::new();
        if let Some(Value::Arr(items)) = v.get("batches") {
            for item in items {
                batches.push(Batch::from_value(item).ok_or("invalid batch entry")?);
            }
        }
        Ok(Journal { batches, next_id })
    }

    pub fn load(path: &Path) -> Result<Journal, String> {
        match fs::read_to_string(path) {
            Ok(text) => Journal::from_json(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Journal::new()),
            Err(e) => Err(format!("cannot read {}: {}", path.display(), e)),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {}", parent.display(), e))?;
        }
        fs::write(path, self.to_json())
            .map_err(|e| format!("cannot write {}: {}", path.display(), e))
    }
}

/// Default journal location on Windows: `%ProgramData%\StartGuard\journal.json`.
#[cfg(windows)]
pub fn default_path() -> std::path::PathBuf {
    let program_data = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".into());
    std::path::PathBuf::from(program_data)
        .join("StartGuard")
        .join("journal.json")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_batch() -> Batch {
        Batch {
            id: 0,
            timestamp: "2026-12-05 10:00".into(),
            description: "Disabled 2 items".into(),
            restore_point: Some("StartGuard disabled 2 items".into()),
            ops: vec![
                JournalOp {
                    kind: OpKind::Service,
                    label: "spooler".into(),
                    disabled: true,
                    fields: vec![
                        ("name".into(), "spooler".into()),
                        ("start_type".into(), "2".into()),
                        ("was_running".into(), "1".into()),
                    ],
                },
                JournalOp {
                    kind: OpKind::Task,
                    label: "Backup".into(),
                    disabled: true,
                    fields: vec![
                        ("path".into(), "\\".into()),
                        ("name".into(), "Backup".into()),
                    ],
                },
            ],
        }
    }

    #[test]
    fn journal_roundtrips_through_json() {
        let mut j = Journal::new();
        let id = j.push(sample_batch());
        assert_eq!(id, 1);
        let text = j.to_json();
        let j2 = Journal::from_json(&text).unwrap();
        assert_eq!(j, j2);
        assert_eq!(j2.last().unwrap().ops[0].field("start_type"), Some("2"));
    }

    #[test]
    fn pop_last_returns_newest_first() {
        let mut j = Journal::new();
        j.push(sample_batch());
        let mut b2 = sample_batch();
        b2.description = "second".into();
        j.push(b2);
        assert_eq!(j.pop_last().unwrap().description, "second");
        assert_eq!(j.last().unwrap().description, "Disabled 2 items");
    }

    #[test]
    fn missing_file_loads_as_empty() {
        let j = Journal::load(Path::new("/nonexistent/dir/journal.json")).unwrap();
        assert!(j.batches.is_empty());
        assert_eq!(j.next_id, 1);
    }

    #[test]
    fn corrupt_file_is_an_error_not_a_panic() {
        assert!(Journal::from_json("{not json").is_err());
    }
}
