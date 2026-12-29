fn main() {
    // `rafaga-host` ships inside the app as a Tauri sidecar, declared only in
    // tauri.bundle.conf.json (`pnpm app:dev` / `pnpm app:build`, which run
    // `pnpm build:host` first). Declared in tauri.conf.json, every plain
    // `cargo build`/`cargo test` would copy the sidecar over
    // target/<profile>/rafaga-host, the binary rafaga-host's own tests run.
    tauri_build::build();
}
