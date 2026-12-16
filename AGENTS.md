# StartGuard — agent notes

- Zero dependencies is a design rule, same as the WinRecovery.dll collection: Win32 bindings are hand-declared in `src/win32.rs` (cfg(windows)-gated). Do not add windows-sys or any crate without a written justification in the PR.
- The engine is **not** linked: `src/engine.rs` loads `winrecovery.dll` at runtime with `LoadLibraryW`, so the app runs against whatever engine build sits next to `startguard.exe`.
- Pure logic (JSON, models, journal, batch planning) must stay compilable and testable off-Windows. Anything touching Win32 or the engine is `cfg(windows)`-gated; on other platforms those entry points return errors, never panic.
- Gate: `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --target x86_64-pc-windows-msvc --all-targets -- -D warnings`, `cargo test`, `cargo check --target x86_64-pc-windows-msvc --all-targets`.
- Never claim Windows runtime behavior is verified until it has run on a real Windows machine; compile-verification is not runtime verification. The GUI has **not** been run yet — label it Unverified in the README until it has.
- Safety rules that are the point of this app:
  - No mutation before a restore point exists (`wr_create_restore_point`) and the change is recorded in the undo journal (`%ProgramData%\StartGuard\journal.json`).
  - Every disable has an exact inverse; undo replays the recorded fields, never guesses.
  - Destructive-ish actions ask for confirmation; the restore-point failure path refuses to proceed and changes nothing.
  - The app requires elevation (it relaunches itself via `runas` if not elevated) because HKLM writes and SCM changes need it.
- Documentation names no third-party products beyond components actually called (PowerShell cmdlets, Windows APIs).

<!-- toolbox-contract:begin -->
## Toolbox handoff

Use the [shared Toolbox guide](https://github.com/SeanShaffer88/aitools/blob/main/docs/LOCAL-TOOLBOX.md) before planning a build, test, package check, or release check. Use the project's own instructions and pinned tool versions first.

- On a configured Windows workbench, run the local Toolbox status check and use the relevant Headroom preflight before a large job. For GateRunner, preview the project gate, review its commands and checkout, then run the reviewed gate. Without the workbench, use the same repository-native commands and report which Toolbox checks were not run.
- Delegate only named, reviewed checks. Pass the checkout and revision, the files or fixture, the expected result, and the evidence to return. Use Toolbox handoff for supported offline evidence checks. Do not give another worker release, publish, credential, or cleanup authority through a handoff.
- Reuse PublishPilot for release-file verification, PortableProfiles for portable launcher checks, and the project's documented tools for native tests. A helper result is evidence for that check only; it cannot waive any required project or release gate.
<!-- toolbox-contract:end -->
