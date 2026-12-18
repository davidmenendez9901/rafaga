//! `rafaga-host`: the browsers' Native Messaging host for Ráfaga.

use std::process::ExitCode;
use std::time::Duration;

use rafaga_host::{SocketApp, caller_allowed, run};

fn main() -> ExitCode {
    // The browser names the calling extension in the arguments. Anything
    // else (another extension, a user running it by hand) is refused.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !caller_allowed(&args) {
        eprintln!("rafaga-host: caller {args:?} is not an allowed extension");
        return ExitCode::from(2);
    }
    let app = SocketApp {
        endpoint: rafaga_ipc::default_socket_path,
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
