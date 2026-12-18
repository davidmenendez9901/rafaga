# Ráfaga

Open-source advanced download manager. One Rust engine shared by a desktop app (macOS first, Windows later), an Android app and browser extensions.

> **Status:** early development (Stage A — macOS). Not ready for use yet.

## Features (planned)

- Up to 16 connections per file with dynamic segment splitting.
- Pause and resume that survive restarts, network drops and reboots.
- HTTP/HTTPS, magnet links, `.torrent` files and Telegram files.
- Queue with priorities, schedules, speed limits and data caps.
- Browser capture from Chrome and Safari.

See [`plan.md`](plan.md) for the full roadmap.

## Building

Requirements: Rust (stable, see `rust-version` in `Cargo.toml`), Node 22+, pnpm.

```sh
cargo build --workspace
cargo run -p rafaga-cli
./scripts/check.sh   # same checks as CI
```

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Ráfaga is free software, licensed under the [GNU General Public License v3.0 or later](LICENSE).
It is provided **without any warranty**; see the license for details.
