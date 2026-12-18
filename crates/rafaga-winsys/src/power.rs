//! Sleep or shut down Windows when the queue finishes (the countdown runs
//! in the app first).

/// Program and arguments for each action.
///
/// Sleep goes through `SetSuspendState` in PowerShell rather than
/// `rundll32 powrprof.dll,SetSuspendState`, which hibernates instead of
/// sleeping whenever hibernation is enabled. Shutdown has no delay: the
/// user already had the app's countdown to cancel it.
pub fn command(shutdown: bool) -> (&'static str, &'static [&'static str]) {
    if shutdown {
        ("shutdown.exe", &["/s", "/t", "0"])
    } else {
        (
            "powershell.exe",
            &[
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; \
                 [void][System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)",
            ],
        )
    }
}

/// Runs the action; the error is the program's message.
#[cfg(windows)]
pub fn run(shutdown: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    /// No console window flashes up.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let (program, args) = command(shutdown);
    let out = std::process::Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        Err(if err.is_empty() {
            format!("{program} exited with {}", out.status)
        } else {
            err
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutdown_is_immediate_and_sleep_never_hibernates() {
        assert_eq!(command(true), ("shutdown.exe", &["/s", "/t", "0"][..]));
        let (program, args) = command(false);
        assert_eq!(program, "powershell.exe");
        assert!(args.last().unwrap().contains("'Suspend'"));
        assert!(!args.iter().any(|a| a.contains("rundll32")));
    }
}
