# Changelog

All notable changes to StartGuard are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
uses semantic versioning.

## [0.1.0] — 2026-12-05

Foundation release: a GUI for the
[WinRecovery.dll](https://github.com/SeanShaffer88/WinRecovery) engine —
startup apps, services, and scheduled tasks, with safe disable, a restore
point before every change, and undo.

### Added

- Zero-dependency Rust Win32 GUI (hand-declared bindings in `src/win32.rs`,
  no frameworks): category list for Startup apps / Services / Scheduled
  tasks, with Refresh, Disable selected, and Undo last change.
- Runtime engine binding (`src/engine.rs`): `winrecovery.dll` is loaded with
  `LoadLibraryW` — no link-time dependency; put the DLL next to
  `startguard.exe`. Scheduled tasks are enumerated via PowerShell
  `Get-ScheduledTask`.
- Trust rules: a restore point via `wr_create_restore_point` is created
  **before** any mutation (if it cannot be created, nothing is changed and
  the app says why), every batch is confirmed in a dialog, and every change
  is recorded with exact undo data in `%ProgramData%\StartGuard\journal.json`.
- Per-type disable/undo: registry startup values move to a
  `StartGuardDisabled` subkey of their own Run key and back; Startup-folder
  shortcuts move to a `StartGuard-disabled` subfolder and back; services get
  their start type set via SCM (stopped first if running) and restored; tasks
  via `Disable/Enable-ScheduledTask`.
- The app relaunches itself elevated via `runas` when started without
  administrator rights.

### Verification status

- **Verified** — pure logic off-Windows: JSON parsing of the engine's exact
  output shapes, item models, undo-journal round-trip, batch planning;
  22/22 tests passing (`cargo test --locked`).
- **Partially verified** — Windows-target compile from a non-Windows host:
  `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings`,
  `cargo check --target x86_64-pc-windows-msvc --all-targets`, all clean.
  Compile-verification is not runtime verification.
- **Unverified** — the GUI and live mutations on a real Windows machine.
  v0.1.0 is a foundation build; on-machine verification is the release gate.
