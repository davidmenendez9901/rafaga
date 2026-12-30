// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The Windows uninstaller runs this before it deletes the app.
    #[cfg(windows)]
    if std::env::args().nth(1).as_deref() == Some("--unregister") {
        rafaga_desktop::unregister();
        return;
    }
    rafaga_desktop::run();
}
