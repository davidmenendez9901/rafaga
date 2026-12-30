//! Mark-of-the-Web: tells Windows a file came from the internet, as browsers
//! do, so SmartScreen and Office's Protected View check it on first open.
//! It is an NTFS alternate data stream next to the file's content.

use std::io;
use std::path::{Path, PathBuf};

/// Zone 3 is "Internet". The address is left out on purpose (links can
/// carry session tokens); `about:internet` is what browsers write then.
pub const ZONE_INTERNET: &str = "[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=about:internet\r\n";

/// The stream's path: `file.exe:Zone.Identifier`.
pub fn stream_path(file: &Path) -> PathBuf {
    let mut p = file.as_os_str().to_owned();
    p.push(":Zone.Identifier");
    p.into()
}

/// Whether the file already has the mark.
pub fn is_marked(file: &Path) -> bool {
    std::fs::metadata(stream_path(file)).is_ok()
}

/// Marks `path`, or every file under it when it is a folder (torrents).
/// Goes on after a failure and returns the first one: drives without
/// streams (FAT32, exFAT) cannot hold the mark.
#[cfg(windows)]
pub fn mark(path: &Path) -> io::Result<()> {
    if !std::fs::symlink_metadata(path)?.is_dir() {
        return std::fs::write(stream_path(path), ZONE_INTERNET);
    }
    let mut result = Ok(());
    for entry in std::fs::read_dir(path)? {
        let entry = entry?;
        // Links could lead out of the download's folder.
        if !entry.file_type()?.is_symlink() {
            result = result.and(mark(&entry.path()));
        }
    }
    result
}

#[cfg(not(windows))]
pub fn mark(_path: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn marks_files_and_folders_without_touching_the_content() {
        let dir = tempfile::tempdir().unwrap();
        let inner = dir.path().join("Película ñ").join("sub");
        std::fs::create_dir_all(&inner).unwrap();
        let files = [dir.path().join("a.exe"), inner.join("b.bin")];
        for f in &files {
            std::fs::write(f, b"content").unwrap();
        }
        assert!(!is_marked(&files[0]));
        mark(dir.path()).unwrap();
        assert!(is_marked(&files[0]));
        for f in &files {
            assert_eq!(std::fs::read(f).unwrap(), b"content");
            assert_eq!(
                std::fs::read_to_string(stream_path(f)).unwrap(),
                ZONE_INTERNET
            );
        }
        assert!(mark(&dir.path().join("missing")).is_err());
    }
}
