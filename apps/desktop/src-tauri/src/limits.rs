//! Raises the soft open-file limit at startup. Apps opened from the Dock
//! get 256 on macOS, and every download connection and torrent peer is an
//! open socket. Torrent files themselves are opened a few at a time
//! (`rafaga-torrent` storage), so this is margin, not the fix.

/// What we ask for; macOS refuses more than `kern.maxfilesperproc`.
#[cfg(unix)]
const WANTED: u64 = 10_240;

#[cfg(unix)]
pub fn raise_open_files() {
    // getrlimit/setrlimit have no safe std wrapper; both take a pointer to
    // a value on our stack and nothing else.
    #![allow(unsafe_code)]
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: valid pointer to a stack value.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } != 0 {
        return;
    }
    let target = (WANTED as libc::rlim_t).min(lim.rlim_max);
    if lim.rlim_cur >= target {
        return;
    }
    lim.rlim_cur = target;
    // SAFETY: as above. A refusal leaves the old limit; nothing to do.
    let _ = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &lim) };
}

#[cfg(not(unix))]
pub fn raise_open_files() {}
