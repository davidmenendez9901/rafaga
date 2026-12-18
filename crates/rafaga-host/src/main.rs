//! `rafaga-host`: Chrome's Native Messaging host for Ráfaga.

use std::process::ExitCode;
use std::time::Duration;

use rafaga_host::{SocketApp, origin_allowed, run};

fn main() -> ExitCode {
    // Chrome: argv[1] is the calling extension's origin. Anything else
    // (another extension, a user running it by hand) is refused.
    let origin = std::env::args().nth(1).unwrap_or_default();
    if !origin_allowed(&origin) {
        eprintln!("rafaga-host: caller {origin:?} is not an allowed extension");
        return ExitCode::from(2);
    }
    let Some(socket) = rafaga_ipc::default_socket_path() else {
        eprintln!("rafaga-host: no data directory");
        return ExitCode::from(1);
    };
    let app = SocketApp {
        socket: &socket,
        timeout: Duration::from_secs(30),
    };
    match run(
        &app,
        &mut std::io::stdin().lock(),
        &mut std::io::stdout().lock(),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rafaga-host: {e}");
            ExitCode::from(1)
        }
    }
}
