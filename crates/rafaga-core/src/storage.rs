//! Storage abstraction (plan.md §2a). The engine never touches `std::fs`
//! directly: desktop uses [`FsBackend`]; Android will pass file descriptors.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::Arc;

/// A random-access target file.
pub trait Storage: Send + Sync {
    /// Writes all of `buf` at `offset`.
    fn write_at(&self, offset: u64, buf: &[u8]) -> io::Result<()>;
    /// Reads up to `buf.len()` bytes at `offset`; returns the number read (0 at EOF).
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize>;
    /// Makes written data durable (`fsync` of the data).
    fn sync(&self) -> io::Result<()>;
    /// Sets the file length (preallocation or truncation).
    fn set_len(&self, len: u64) -> io::Result<()>;
    /// Current file length.
    fn len(&self) -> io::Result<u64>;
    /// Whether the file is empty.
    fn is_empty(&self) -> io::Result<bool> {
        Ok(self.len()? == 0)
    }
}

/// Opens storage targets and reports free space.
pub trait StorageBackend: Send + Sync {
    /// Opens (creating if needed) the target at `path` for writing, without truncating.
    fn open(&self, path: &Path) -> io::Result<Arc<dyn Storage>>;
    /// Bytes available to the user in the directory `dir`.
    fn available_space(&self, dir: &Path) -> io::Result<u64>;
    /// Whether `path` already exists.
    fn exists(&self, path: &Path) -> bool;
    /// Deletes the target at `path`; missing files are not an error.
    fn remove(&self, path: &Path) -> io::Result<()>;
}

/// Desktop backend over the regular file system.
#[derive(Debug, Default, Clone, Copy)]
pub struct FsBackend;

impl StorageBackend for FsBackend {
    fn open(&self, path: &Path) -> io::Result<Arc<dyn Storage>> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        Ok(Arc::new(FileStorage { file }))
    }

    fn available_space(&self, dir: &Path) -> io::Result<u64> {
        // The directory may not exist yet: walk up to the nearest existing ancestor.
        let mut probe = dir;
        while !probe.exists() {
            match probe.parent() {
                Some(p) => probe = p,
                None => break,
            }
        }
        fs4::available_space(probe)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        match std::fs::remove_file(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }
}

/// A regular file with positional writes.
pub struct FileStorage {
    file: File,
}

impl FileStorage {
    /// Wraps an already open file (Android hands us descriptors).
    pub fn from_file(file: File) -> Self {
        Self { file }
    }
}

impl Storage for FileStorage {
    #[cfg(unix)]
    fn write_at(&self, offset: u64, buf: &[u8]) -> io::Result<()> {
        use std::os::unix::fs::FileExt;
        self.file.write_all_at(buf, offset)
    }

    #[cfg(windows)]
    fn write_at(&self, mut offset: u64, mut buf: &[u8]) -> io::Result<()> {
        use std::os::windows::fs::FileExt;
        while !buf.is_empty() {
            match self.file.seek_write(buf, offset) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    buf = &buf[n..];
                    offset += n as u64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    #[cfg(unix)]
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        use std::os::unix::fs::FileExt;
        self.file.read_at(buf, offset)
    }

    #[cfg(windows)]
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        use std::os::windows::fs::FileExt;
        self.file.seek_read(buf, offset)
    }

    fn sync(&self) -> io::Result<()> {
        self.file.sync_data()
    }

    fn set_len(&self, len: u64) -> io::Result<()> {
        self.file.set_len(len)
    }

    fn len(&self) -> io::Result<u64> {
        Ok(self.file.metadata()?.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positional_writes_out_of_order() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sub/file.bin");
        let s = FsBackend.open(&path).unwrap();
        s.set_len(10).unwrap();
        s.write_at(5, b"world").unwrap();
        s.write_at(0, b"hello").unwrap();
        s.sync().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"helloworld");
        assert_eq!(s.len().unwrap(), 10);
        let mut buf = [0u8; 5];
        assert_eq!(s.read_at(5, &mut buf).unwrap(), 5);
        assert_eq!(&buf, b"world");
    }

    #[test]
    fn reopen_does_not_truncate() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("f");
        FsBackend.open(&path).unwrap().write_at(0, b"abc").unwrap();
        let s = FsBackend.open(&path).unwrap();
        assert_eq!(s.len().unwrap(), 3);
    }

    #[test]
    fn available_space_on_missing_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let space = FsBackend
            .available_space(&tmp.path().join("does/not/exist"))
            .unwrap();
        assert!(space > 0);
    }

    #[test]
    fn remove_missing_is_ok() {
        let tmp = tempfile::tempdir().unwrap();
        FsBackend.remove(&tmp.path().join("nope")).unwrap();
    }
}
