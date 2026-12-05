//! StartGuard — a GUI for the WinRecovery.dll engine.
//!
//! Pure logic (JSON parsing, item models, the undo journal, action plans)
//! lives in modules that compile and test on any OS. Everything that
//! touches Win32 or the engine DLL is `cfg(windows)`-gated.

pub mod actions;
pub mod engine;
pub mod journal;
pub mod json;
pub mod model;

#[cfg(windows)]
pub mod platform;
#[cfg(windows)]
pub mod ui;
#[cfg(windows)]
pub mod win32;
