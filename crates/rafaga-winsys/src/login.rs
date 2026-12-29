//! "Open at login" through the per-user `Run` key, the same switch Task
//! Manager's Startup tab and Settings › Apps › Startup show.

use std::path::Path;

/// Programs started at login for this user.
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Where Task Manager / Settings record that the user turned an entry off.
pub const APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Our value name in both keys.
pub const VALUE_NAME: &str = "Ráfaga";

/// The `Run` value: the exe path, quoted because it has spaces.
pub fn command_line(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Whether Task Manager lets the entry run. No record means it does; the
/// record's first byte is even (2, 6) when on and odd (3, 7) when off.
pub fn approved(record: Option<&[u8]>) -> bool {
    match record.and_then(|r| r.first()) {
        Some(b) => b % 2 == 0,
        None => true,
    }
}

/// Whether the app starts at login: our `Run` value exists and Task
/// Manager has not switched it off.
#[cfg(windows)]
pub fn enabled() -> bool {
    use windows_registry::CURRENT_USER;
    let present = CURRENT_USER
        .open(RUN_KEY)
        .and_then(|k| k.get_string(VALUE_NAME))
        .is_ok();
    let record = CURRENT_USER
        .open(APPROVED_KEY)
        .and_then(|k| k.get_bytes(VALUE_NAME))
        .ok();
    present && approved(record.as_deref())
}

/// Turns starting at login on (for `exe`) or off. Turning it on also clears
/// a Task Manager "disabled" record, so the user's choice here wins.
#[cfg(windows)]
pub fn set(exe: &Path, on: bool) -> std::io::Result<()> {
    use std::io::Error;
    use windows_registry::CURRENT_USER;
    let run = CURRENT_USER.create(RUN_KEY).map_err(Error::other)?;
    if on {
        run.set_string(VALUE_NAME, command_line(exe))
            .map_err(Error::other)?;
        clear_approved();
    } else if run.get_string(VALUE_NAME).is_ok() {
        run.remove_value(VALUE_NAME).map_err(Error::other)?;
    }
    Ok(())
}

/// Removes the entry when `exe` is uninstalled, unless it starts another
/// copy of Ráfaga.
#[cfg(windows)]
pub fn unregister(exe: &Path) {
    use windows_registry::CURRENT_USER;
    let ours = CURRENT_USER
        .open(RUN_KEY)
        .and_then(|k| k.get_string(VALUE_NAME))
        .is_ok_and(|cmd| cmd == command_line(exe));
    if ours && set(exe, false).is_ok() {
        clear_approved();
    }
}

/// Forgets Task Manager's on/off record, if there is one. `Key::open` is
/// read-only, so write access is asked for.
#[cfg(windows)]
fn clear_approved() {
    let key = windows_registry::CURRENT_USER
        .options()
        .read()
        .write()
        .open(APPROVED_KEY);
    if let Ok(k) = key {
        let _ = k.remove_value(VALUE_NAME);
    }
}

/// Opens Settings › Apps › Startup.
#[cfg(windows)]
pub fn open_settings() {
    let _ = std::process::Command::new("explorer.exe")
        .arg("ms-settings:startupapps")
        .spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_is_quoted() {
        let exe = Path::new("Program Files").join("Ráfaga").join("Ráfaga.exe");
        assert_eq!(command_line(&exe), format!("\"{}\"", exe.display()));
    }

    #[test]
    fn task_manager_records_are_read_by_parity() {
        assert!(approved(None));
        assert!(approved(Some(&[])));
        assert!(approved(Some(&[2, 0, 0, 0])));
        assert!(approved(Some(&[6])));
        assert!(!approved(Some(&[3, 0, 0, 0])));
        assert!(!approved(Some(&[7])));
    }
}
