# StartGuard

Prototype Windows tool for reviewing startup apps, services, and scheduled tasks.

**On this page:** [Start here](#start-here) · [Guide](#help-and-reference)

## Start here

Source only. No published app download. Changes to startup items and recovery have not been verified on a real Windows machine.

A GUI for the the WinRecovery.dll engine (no public project link available) engine:
**startup apps, services, and scheduled tasks — with safe disable, a restore point
before every change, and undo.** The engine is done; this is the app nobody else
makes trustworthy.

## Help and reference

<details>
<summary>Usage and troubleshooting</summary>

## What it does

- **Lists** startup entries (Run/RunOnce registry keys + Startup folders), Windows
  services, and scheduled tasks. Startup and services come from `winrecovery.dll`
  (loaded at runtime — put the DLL next to `startguard.exe`); tasks come from
  PowerShell's `Get-ScheduledTask`.
- **Safe disable**: selecting items and clicking *Disable selected* first creates a
  System Restore point via `wr_create_restore_point`, then records the change in an
  undo journal, then applies it. If the restore point cannot be created (System
  Protection off, not elevated), **nothing is changed** and the app says why.
- **Undo**: every batch is journaled at `%ProgramData%\StartGuard\journal.json`
  with the exact data needed to reverse it (original registry value, original
  service start type, task identity). *Undo last change* replays that — it never
  guesses.
- **Elevation**: the app needs admin for HKLM writes and SCM changes; if started
  unelevated it relaunches itself via `runas`.

## How "safe disable" works per item type

| Item | Disable | Undo |
|---|---|---|
| Registry startup entry | Value moved to a `StartGuardDisabled` subkey of its own Run key | Value moved back, backup removed |
| Startup-folder shortcut | File moved into a `StartGuard-disabled` subfolder (Windows does not launch subfolder items) | File moved back |
| Service | Stopped if running, start type set to Disabled via SCM | Start type restored; restarted if it was running |
| Scheduled task | `Disable-ScheduledTask` | `Enable-ScheduledTask` |

## Layout

- `src/json.rs` — dependency-free JSON parser/serializer (pure)
- `src/model.rs` — item models, engine-output parsers, safety constants (pure)
- `src/journal.rs` — undo journal, load/save (pure)
- `src/actions.rs` — batch planning (pure) + mutations/undo (Windows)
- `src/engine.rs` — runtime `LoadLibrary` binding to winrecovery.dll
- `src/platform.rs` — elevation, registry, SCM, PowerShell runner (Windows)
- `src/ui.rs` — the Win32 window (Windows)

## License

MIT — see [LICENSE](LICENSE).

</details>

<details>
<summary>Build, tests and automation</summary>

## Build

```sh
cargo build --release          # Windows GUI exe (windows_subsystem = "windows")
cargo test                     # pure-logic tests run on any OS
cargo check --target x86_64-pc-windows-msvc --all-targets
```

Zero dependencies by design: Win32 bindings are hand-declared in `src/win32.rs`,
and the engine is bound at runtime, so the exe's only import is Windows itself.

## Verification status

Labels follow the project standard: **Verified** (ran and passed),
**Partially verified** (ran, but does not cover live system state),
**Unverified** (has not run).

- **Verified** — pure logic off-Windows: JSON parsing of the engine's exact
  output shapes, item models, undo-journal round-trip, batch planning:
  `cargo test` (unit + integration), all passing.
- **Partially verified** — Windows-target compile from a non-Windows host
  (`cargo check`/`clippy --target x86_64-pc-windows-msvc`). Compile-verification
  is not runtime verification.
- **Unverified** — the GUI and the mutations on a real Windows machine: the
  window, list loading, disable/undo against live startup items, services, and
  tasks. No on-machine run has been recorded yet; v0.1.0 is a foundation build.

</details>
