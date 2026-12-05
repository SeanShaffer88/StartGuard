#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    {
        std::process::exit(startguard::ui::run());
    }
    #[cfg(not(windows))]
    {
        eprintln!("StartGuard is a Windows application; the engine and GUI only run on Windows.");
        eprintln!(
            "The pure logic (JSON, models, journal, plans) is covered by `cargo test` on any OS."
        );
        std::process::exit(2);
    }
}
