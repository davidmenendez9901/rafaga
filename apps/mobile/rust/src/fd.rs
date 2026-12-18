//! Storage over file descriptors (plan.md §2a). On Android the app cannot
//! open shared storage by path: Kotlin opens the MediaStore entry or SAF
//! document, calls `ParcelFileDescriptor.detachFd()`, and hands the raw fd
//! to Rust, which then owns it. [`FdOpener`] is that round trip; the engine
//! still names targets by path, which the opener maps to its own documents.

use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::sync::Arc;

use rafaga_core::storage::{FileStorage, Storage, StorageBackend};

/// Opens and manages download targets on the platform's behalf.
pub trait FdOpener: Send + Sync {
    /// Opens (creating if needed, never truncating) the target for `path`,
    /// readable and writable.
    fn open(&self, path: &Path) -> io::Result<OwnedFd>;
    fn exists(&self, path: &Path) -> bool;
    /// Deletes the target; a missing one is not an error.
    fn remove(&self, path: &Path) -> io::Result<()>;
    fn available_space(&self, dir: &Path) -> io::Result<u64>;
}

/// A [`StorageBackend`] whose files come from an [`FdOpener`].
pub struct FdBackend {
    opener: Arc<dyn FdOpener>,
}

impl FdBackend {
    pub fn new(opener: Arc<dyn FdOpener>) -> Self {
        Self { opener }
    }
}

impl StorageBackend for FdBackend {
    fn open(&self, path: &Path) -> io::Result<Arc<dyn Storage>> {
        let fd = self.opener.open(path)?;
        Ok(Arc::new(FdStorage {
            inner: FileStorage::from_file(File::from(fd)),
        }))
    }

    fn available_space(&self, dir: &Path) -> io::Result<u64> {
        self.opener.available_space(dir)
    }

    fn exists(&self, path: &Path) -> bool {
        self.opener.exists(path)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.opener.remove(path)
    }
}

/// A file behind a descriptor. Growing it ahead of time (preallocation) is
/// best effort: some providers refuse `ftruncate` on their descriptors, and
/// positional writes extend the file anyway. Shrinking must still work.
pub struct FdStorage {
    inner: FileStorage,
}

impl Storage for FdStorage {
    fn write_at(&self, offset: u64, buf: &[u8]) -> io::Result<()> {
        self.inner.write_at(offset, buf)
    }

    fn read_at(&self, offset: u64, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read_at(offset, buf)
    }

    fn sync(&self) -> io::Result<()> {
        self.inner.sync()
    }

    fn set_len(&self, len: u64) -> io::Result<()> {
        match self.inner.set_len(len) {
            Err(e) if len >= self.inner.len()? => {
                tracing::debug!(error = %e, len, "preallocation refused; writing without it");
                Ok(())
            }
            other => other,
        }
    }

    fn len(&self) -> io::Result<u64> {
        self.inner.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;

    /// Opens plain files, the way a test stands in for Kotlin.
    struct TempOpener;

    impl FdOpener for TempOpener {
        fn open(&self, path: &Path) -> io::Result<OwnedFd> {
            let f = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(path)?;
            Ok(OwnedFd::from(f))
        }
        fn exists(&self, path: &Path) -> bool {
            path.exists()
        }
        fn remove(&self, path: &Path) -> io::Result<()> {
            std::fs::remove_file(path).or_else(|e| match e.kind() {
                io::ErrorKind::NotFound => Ok(()),
                _ => Err(e),
            })
        }
        fn available_space(&self, _dir: &Path) -> io::Result<u64> {
            Ok(u64::MAX)
        }
    }

    #[test]
    fn positional_writes_through_a_descriptor() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.bin");
        let backend = FdBackend::new(Arc::new(TempOpener));
        let s = backend.open(&path).unwrap();
        s.set_len(10).unwrap();
        s.write_at(6, b"wxyz").unwrap();
        s.write_at(0, b"abcdef").unwrap();
        s.sync().unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"abcdefwxyz");
        // Reopening never truncates.
        let again = backend.open(&path).unwrap();
        assert_eq!(again.len().unwrap(), 10);
        let mut buf = [0u8; 4];
        assert_eq!(again.read_at(6, &mut buf).unwrap(), 4);
        assert_eq!(&buf, b"wxyz");
        backend.remove(&path).unwrap();
        assert!(!backend.exists(&path));
        backend.remove(&path).unwrap();
    }

    #[test]
    fn refused_preallocation_is_tolerated_but_shrinking_is_not() {
        // A read-only descriptor refuses ftruncate, like some providers do.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ro.bin");
        std::fs::write(&path, b"12345").unwrap();
        let ro = File::open(&path).unwrap();
        let s = FdStorage {
            inner: FileStorage::from_file(ro),
        };
        s.set_len(100).unwrap();
        assert_eq!(s.len().unwrap(), 5);
        assert!(s.set_len(2).is_err());
    }
}
