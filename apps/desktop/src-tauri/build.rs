use std::path::PathBuf;

fn main() {
    // `rafaga-host` ships inside the app as a Tauri sidecar. tauri-build
    // insists the file exists; `pnpm build:host` (run before `tauri build`
    // and `tauri dev`) puts the real binary there. For plain `cargo build`
    // / clippy / tests, an empty placeholder keeps the build working; the
    // release script refuses a bundle that contains it.
    let triple = std::env::var("TARGET").expect("TARGET");
    let ext = if triple.contains("windows") {
        ".exe"
    } else {
        ""
    };
    let dir = PathBuf::from("binaries");
    let host = dir.join(format!("rafaga-host-{triple}{ext}"));
    if !host.exists() {
        std::fs::create_dir_all(&dir).expect("create binaries/");
        std::fs::write(&host, b"").expect("write sidecar placeholder");
    }
    tauri_build::build();
}
