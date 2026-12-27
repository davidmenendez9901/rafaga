//! Keeps the files the user did not select out of the download folder.
//!
//! Pieces span file boundaries, so downloading a selected file also fetches
//! the first or last bytes of its neighbours. librqbit's filesystem storage
//! creates every file of the torrent next to the download and writes those
//! bytes there: deselected `.txt`/`.url` files showed up anyway, and small
//! ones, which fit inside a shared piece, arrived complete. Like
//! qBittorrent's part files, this storage writes unselected files to
//! `<app data>/parts/<info hash>/<file index>` instead. Their bytes are
//! still there for hash checks and sharing; the download folder only gets
//! what the user chose. The selection is fixed when the torrent is added
//! (the app never changes it later).

use std::collections::HashSet;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};

use anyhow::Context;
use librqbit::storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage};
use librqbit::{ManagedTorrentShared, TorrentMetadata};

/// Folder holding a torrent's unselected files.
pub(crate) fn parts_dir(data_dir: &Path, info_hash: &str) -> PathBuf {
    data_dir.join("parts").join(info_hash)
}

#[derive(Clone)]
pub(crate) struct SplitStorageFactory {
    /// The torrent's folder in the user's downloads.
    pub output: PathBuf,
    /// Where unselected files go ([`parts_dir`]).
    pub parts: PathBuf,
    /// Selected file indices; `None` = all.
    pub selected: Option<HashSet<usize>>,
}

impl SplitStorageFactory {
    /// Where file `index` lives; `None` for padding files (zeros, never
    /// stored).
    fn path(&self, index: usize, relative: &Path, padding: bool) -> Option<PathBuf> {
        if padding {
            None
        } else if self.selected.as_ref().is_none_or(|s| s.contains(&index)) {
            Some(self.output.join(relative))
        } else {
            Some(self.parts.join(index.to_string()))
        }
    }
}

impl StorageFactory for SplitStorageFactory {
    type Storage = SplitStorage;

    fn create(
        &self,
        _shared: &ManagedTorrentShared,
        metadata: &TorrentMetadata,
    ) -> anyhow::Result<SplitStorage> {
        let paths = metadata
            .file_infos
            .iter()
            .enumerate()
            .map(|(i, f)| self.path(i, &f.relative_filename, f.attrs.padding))
            .collect();
        Ok(SplitStorage {
            output: self.output.clone(),
            parts: self.parts.clone(),
            paths,
            files: Vec::new(),
        })
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

pub(crate) struct SplitStorage {
    output: PathBuf,
    parts: PathBuf,
    paths: Vec<Option<PathBuf>>,
    /// Open files, by index; `None` for padding.
    files: Vec<Option<File>>,
}

impl SplitStorage {
    fn file(&self, id: usize) -> anyhow::Result<Option<&File>> {
        Ok(self.files.get(id).context("no such file")?.as_ref())
    }
}

impl TorrentStorage for SplitStorage {
    fn init(
        &mut self,
        _shared: &ManagedTorrentShared,
        _metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        let mut files = Vec::with_capacity(self.paths.len());
        for path in &self.paths {
            let Some(path) = path else {
                files.push(None);
                continue;
            };
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            // Never truncate: resuming re-checks what is already there.
            let f = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(path)
                .with_context(|| format!("error opening {path:?}"))?;
            files.push(Some(f));
        }
        self.files = files;
        Ok(())
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        match self.file(file_id)? {
            Some(f) => read_at(f, offset, buf),
            None => {
                buf.fill(0);
                Ok(())
            }
        }
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        match self.file(file_id)? {
            Some(f) => write_at(f, offset, buf),
            None => Ok(()),
        }
    }

    fn remove_file(&self, file_id: usize, _filename: &Path) -> anyhow::Result<()> {
        let Some(Some(path)) = self.paths.get(file_id) else {
            return Ok(());
        };
        std::fs::remove_file(path)?;
        if path.starts_with(&self.parts) {
            // Gone with its last file; fails harmlessly while others remain.
            let _ = std::fs::remove_dir(&self.parts);
        }
        Ok(())
    }

    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        let path = self.output.join(path);
        if !path.is_dir() {
            anyhow::bail!("cannot remove dir: {path:?} is not a directory")
        }
        if std::fs::read_dir(&path)?.next().is_none() {
            std::fs::remove_dir(&path).with_context(|| format!("error removing {path:?}"))?;
        }
        Ok(())
    }

    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        if let Some(f) = self.file(file_id)? {
            f.set_len(length)?;
        }
        Ok(())
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(Self {
            output: self.output.clone(),
            parts: self.parts.clone(),
            paths: self.paths.clone(),
            files: self
                .files
                .iter()
                .map(|f| f.as_ref().map(File::try_clone).transpose())
                .collect::<std::io::Result<_>>()?,
        }))
    }
}

#[cfg(unix)]
fn read_at(f: &File, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
    use std::os::unix::fs::FileExt;
    Ok(f.read_exact_at(buf, offset)?)
}

#[cfg(unix)]
fn write_at(f: &File, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
    use std::os::unix::fs::FileExt;
    Ok(f.write_all_at(buf, offset)?)
}

#[cfg(windows)]
fn read_at(f: &File, mut offset: u64, mut buf: &mut [u8]) -> anyhow::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let n = f.seek_read(buf, offset)?;
        if n == 0 {
            return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof).into());
        }
        buf = &mut buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(windows)]
fn write_at(f: &File, mut offset: u64, mut buf: &[u8]) -> anyhow::Result<()> {
    use std::os::windows::fs::FileExt;
    while !buf.is_empty() {
        let n = f.seek_write(buf, offset)?;
        if n == 0 {
            return Err(std::io::Error::from(std::io::ErrorKind::WriteZero).into());
        }
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unselected_files_go_to_the_parts_folder() {
        let f = SplitStorageFactory {
            output: "/dl/Show".into(),
            parts: "/data/parts/abc".into(),
            selected: Some([0, 2].into()),
        };
        assert_eq!(
            f.path(0, Path::new("video.mkv"), false),
            Some("/dl/Show/video.mkv".into())
        );
        assert_eq!(
            f.path(1, Path::new("readme.txt"), false),
            Some("/data/parts/abc/1".into())
        );
        assert_eq!(f.path(3, Path::new(".pad/1"), true), None);
        let all = SplitStorageFactory {
            selected: None,
            ..f
        };
        assert_eq!(
            all.path(1, Path::new("readme.txt"), false),
            Some("/dl/Show/readme.txt".into())
        );
    }
}
