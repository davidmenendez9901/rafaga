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
//! what the user chose. When the user skips a file later, or includes it
//! again, [`FilePool::relocate`] moves it between the two folders (the
//! torrent is paused meanwhile).
//!
//! Files are opened when first read or written and kept in a small pool
//! ([`FilePool`]), not all at once: a season pack has hundreds of files,
//! and macOS lets an app opened from the Dock have only 256 open
//! ("Too many open files").

use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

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
    /// Selected file indices when the torrent was added; `None` = all.
    /// Only for the first storage: later the pool knows where files are.
    pub selected: Option<HashSet<usize>>,
    /// The torrent's open files, shared with the runner (which moves them
    /// when the selection changes) and kept across re-adds.
    pub pool: Arc<FilePool>,
}

impl SplitStorageFactory {
    /// Where file `index` lives; `None` for padding files (zeros, never
    /// stored).
    fn path(&self, index: usize, relative: &Path, padding: bool) -> Option<PathBuf> {
        (!padding).then(|| {
            file_path(
                &self.output,
                &self.parts,
                index,
                relative,
                self.selected.as_ref().is_none_or(|s| s.contains(&index)),
            )
        })
    }
}

/// A file's path inside the torrent, as used on disk. librqbit refuses `..`
/// and separators inside names, which is enough elsewhere.
#[cfg(not(windows))]
pub(crate) fn safe_path(relative: &Path) -> PathBuf {
    relative.to_path_buf()
}

/// On Windows, `C:` leaves the folder it is joined to, `.. ` is read as
/// `..`, `a:b` is a stream of `a`, and `?` or `NUL` cannot be files. Valid
/// names stay as they are.
#[cfg(windows)]
pub(crate) fn safe_path(relative: &Path) -> PathBuf {
    use std::path::Component;
    relative
        .components()
        .filter(|c| !matches!(c, Component::RootDir | Component::CurDir))
        .map(|c| safe_name(&c.as_os_str().to_string_lossy()))
        .collect()
}

#[cfg(windows)]
fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    let stem = clean.split('.').next().unwrap_or("").trim_end();
    let stem = stem.to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (["COM", "LPT"].iter().any(|d| stem.starts_with(d))
            && stem.len() == 4
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if clean.is_empty() || device {
        format!("_{clean}")
    } else {
        clean.to_owned()
    }
}

/// Where file `index` lives: in the download folder when selected, else in
/// the torrent's parts folder.
pub(crate) fn file_path(
    output: &Path,
    parts: &Path,
    index: usize,
    relative: &Path,
    selected: bool,
) -> PathBuf {
    if selected {
        output.join(relative)
    } else {
        parts.join(index.to_string())
    }
}

/// Moves a file, also across disks (copy, then delete). Nothing to do if it
/// does not exist yet.
pub(crate) fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if from == to || !from.exists() {
        return Ok(());
    }
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            let copied = std::fs::copy(from, to).and_then(|_| std::fs::remove_file(from));
            if copied.is_err() {
                // `from` stays the file; do not leave a second copy.
                let _ = std::fs::remove_file(to);
            }
            copied
        }
        // Anything else (on Windows, a player has the file open) would fail
        // after a copy too, and that copy can be gigabytes.
        r => r,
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
            .map(|(i, f)| self.path(i, &safe_path(&f.relative_filename), f.attrs.padding))
            .collect();
        self.pool.reset(paths);
        Ok(SplitStorage {
            output: self.output.clone(),
            parts: self.parts.clone(),
            files: self.pool.clone(),
        })
    }

    fn clone_box(&self) -> BoxStorageFactory {
        self.clone().boxed()
    }
}

pub(crate) struct SplitStorage {
    output: PathBuf,
    parts: PathBuf,
    files: Arc<FilePool>,
}

/// How many of a torrent's files stay open at once.
const OPEN_FILES: usize = 32;

/// A torrent's files, opened on first use and kept open up to a fixed
/// number; the least recently used one is closed to make room. Handles are
/// shared (`Arc`), so a file closed here while another thread still reads
/// it closes when that read ends.
#[derive(Default)]
pub(crate) struct FilePool {
    capacity: usize,
    open: Mutex<Open>,
}

#[derive(Default)]
struct Open {
    /// Where each file lives, by index; `None` for padding (zeros, never
    /// stored).
    paths: Vec<Option<PathBuf>>,
    files: HashMap<usize, (Arc<File>, u64)>,
    /// Deleted with the torrent: never opened (so never created) again.
    removed: HashSet<usize>,
    tick: u64,
}

impl FilePool {
    pub(crate) fn new(paths: Vec<Option<PathBuf>>) -> Self {
        Self::with_capacity(paths, OPEN_FILES)
    }

    pub(crate) fn with_capacity(paths: Vec<Option<PathBuf>>, capacity: usize) -> Self {
        Self {
            capacity: capacity.max(1),
            open: Mutex::new(Open {
                paths,
                ..Default::default()
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The torrent's storage was created (again); closes every file.
    ///
    /// Once known, the pool's paths win over `paths`: they follow every
    /// [`relocate`](Self::relocate), while librqbit may re-create storage
    /// (restart after an error) through a factory that still holds the
    /// selection it was added with.
    pub(crate) fn reset(&self, paths: Vec<Option<PathBuf>>) {
        let mut open = self.lock();
        open.files.clear();
        open.removed.clear();
        if open.paths.len() != paths.len() {
            open.paths = paths;
        }
    }

    /// Whether the torrent was added this session (the paths are known).
    pub(crate) fn is_set(&self) -> bool {
        !self.lock().paths.is_empty()
    }

    pub(crate) fn path(&self, id: usize) -> anyhow::Result<Option<PathBuf>> {
        Ok(self.lock().paths.get(id).context("no such file")?.clone())
    }

    /// Creates the folders every file needs (opens nothing).
    pub(crate) fn create_dirs(&self) -> anyhow::Result<()> {
        let dirs: HashSet<PathBuf> = self
            .lock()
            .paths
            .iter()
            .flatten()
            .filter_map(|p| p.parent().map(Path::to_path_buf))
            .collect();
        for dir in dirs {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    /// Moves file `id` to `to` (closing it first) and uses it there from now
    /// on. Padding stays where it is (nowhere).
    pub(crate) fn relocate(&self, id: usize, to: PathBuf) -> std::io::Result<()> {
        let mut open = self.lock();
        let Some(Some(from)) = open.paths.get(id).cloned() else {
            return Ok(());
        };
        open.files.remove(&id);
        move_file(&from, &to)?;
        open.paths[id] = Some(to);
        Ok(())
    }

    /// File `id`, opened (and created if missing) on first use; `None` for
    /// padding.
    pub(crate) fn get(&self, id: usize) -> anyhow::Result<Option<Arc<File>>> {
        let mut open = self.lock();
        let Some(path) = open.paths.get(id).context("no such file")?.clone() else {
            return Ok(None);
        };
        // librqbit may still be checking or sharing a torrent it deletes.
        anyhow::ensure!(!open.removed.contains(&id), "{path:?} was deleted");
        open.tick += 1;
        let tick = open.tick;
        if let Some((file, used)) = open.files.get_mut(&id) {
            *used = tick;
            return Ok(Some(file.clone()));
        }
        if open.files.len() >= self.capacity {
            let oldest = open
                .files
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(&i, _)| i);
            if let Some(oldest) = oldest {
                open.files.remove(&oldest);
            }
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Never truncate: resuming re-checks what is already there.
        let file = Arc::new(
            OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(&path)
                .with_context(|| format!("error opening {path:?}"))?,
        );
        open.files.insert(id, (file.clone(), tick));
        Ok(Some(file))
    }

    /// Like [`get`](Self::get), but falls back to a read-only handle (not
    /// kept) when the file cannot be opened for writing: on Windows, while a
    /// program that does not share writing has it open.
    fn get_to_read(&self, id: usize) -> anyhow::Result<Option<Arc<File>>> {
        self.get(id).or_else(|e| match self.path(id)? {
            Some(path) => File::open(path).map(|f| Some(Arc::new(f))).map_err(|_| e),
            None => Err(e),
        })
    }

    /// Closes file `id` (before another program opens it: Windows refuses that
    /// while it is open for writing).
    pub(crate) fn close(&self, id: usize) {
        self.lock().files.remove(&id);
    }

    /// Closes file `id` for good, before deleting it.
    pub(crate) fn mark_removed(&self, id: usize) {
        let mut open = self.lock();
        open.files.remove(&id);
        open.removed.insert(id);
    }

    #[cfg(test)]
    pub(crate) fn open_count(&self) -> usize {
        self.lock().files.len()
    }
}

impl TorrentStorage for SplitStorage {
    fn init(
        &mut self,
        _shared: &ManagedTorrentShared,
        _metadata: &TorrentMetadata,
    ) -> anyhow::Result<()> {
        self.files.create_dirs()
    }

    fn pread_exact(&self, file_id: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        match self.files.get_to_read(file_id)? {
            Some(f) => read_at(&f, offset, buf),
            None => {
                buf.fill(0);
                Ok(())
            }
        }
    }

    fn pwrite_all(&self, file_id: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        match self.files.get(file_id)? {
            Some(f) => write_at(&f, offset, buf),
            None => Ok(()),
        }
    }

    fn remove_file(&self, file_id: usize, _filename: &Path) -> anyhow::Result<()> {
        let Some(path) = self.files.path(file_id)? else {
            return Ok(());
        };
        self.files.mark_removed(file_id);
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            r => r?,
        }
        if path.starts_with(&self.parts) {
            // Gone with its last file; fails harmlessly while others remain.
            let _ = std::fs::remove_dir(&self.parts);
        }
        Ok(())
    }

    fn remove_directory_if_empty(&self, path: &Path) -> anyhow::Result<()> {
        let path = self.output.join(safe_path(path));
        if !path.is_dir() {
            anyhow::bail!("cannot remove dir: {path:?} is not a directory")
        }
        if std::fs::read_dir(&path)?.next().is_none() {
            std::fs::remove_dir(&path).with_context(|| format!("error removing {path:?}"))?;
        }
        Ok(())
    }

    fn ensure_file_length(&self, file_id: usize, length: u64) -> anyhow::Result<()> {
        if let Some(f) = self.files.get(file_id)? {
            f.set_len(length)?;
        }
        Ok(())
    }

    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        // Same pool: the runner relocates files through it.
        Ok(Box::new(Self {
            output: self.output.clone(),
            parts: self.parts.clone(),
            files: self.files.clone(),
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
            pool: Default::default(),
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

    #[test]
    fn keeps_only_a_few_files_open() {
        let dir = tempfile::tempdir().unwrap();
        let paths: Vec<_> = (0..200)
            .map(|i| Some(dir.path().join(format!("s{}/e{i}.bin", i % 7))))
            .chain([None])
            .collect();
        let pool = FilePool::with_capacity(paths, 8);
        pool.create_dirs().unwrap();
        for round in 0..2u8 {
            for i in 0..200 {
                let f = pool.get(i).unwrap().unwrap();
                if round == 0 {
                    write_at(&f, 0, &[i as u8, 1]).unwrap();
                } else {
                    let mut b = [0; 2];
                    read_at(&f, 0, &mut b).unwrap();
                    assert_eq!(b, [i as u8, 1]);
                }
                assert!(pool.open_count() <= 8);
            }
        }
        assert!(pool.get(200).unwrap().is_none(), "padding is never opened");
        pool.close(3);
        std::fs::remove_file(dir.path().join("s3/e3.bin")).unwrap();
    }

    #[test]
    fn a_deleted_file_is_not_created_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("e1.mkv");
        let paths = vec![Some(path.clone())];
        let storage = SplitStorage {
            output: dir.path().into(),
            parts: dir.path().join("parts"),
            files: Arc::new(FilePool::new(paths.clone())),
        };
        storage.pwrite_all(0, 0, b"abc").unwrap();
        storage.remove_file(0, Path::new("e1.mkv")).unwrap();
        // The check that runs when a torrent is added may still be reading.
        assert!(storage.pread_exact(0, 0, &mut [0; 3]).is_err());
        assert!(storage.ensure_file_length(0, 3).is_err());
        assert!(!path.exists());
        // Added again: it can be downloaded again.
        storage.files.reset(paths);
        storage.pwrite_all(0, 0, b"abc").unwrap();
        assert!(path.exists());
    }

    #[test]
    fn relocated_files_keep_their_bytes_and_are_used_there() {
        let dir = tempfile::tempdir().unwrap();
        let shown = dir.path().join("dl/Show/S01/e1.mkv");
        let part = dir.path().join("parts/abc/0");
        let pool = FilePool::with_capacity(vec![Some(shown.clone()), None], 4);
        write_at(&pool.get(0).unwrap().unwrap(), 3, b"abc").unwrap();
        // Skipped: out of the download folder, into the parts folder.
        pool.relocate(0, part.clone()).unwrap();
        assert!(!shown.exists());
        assert_eq!(std::fs::read(&part).unwrap(), b"\0\0\0abc");
        write_at(&pool.get(0).unwrap().unwrap(), 0, b"xyz").unwrap();
        // Included again: back, with what arrived meanwhile.
        pool.relocate(0, shown.clone()).unwrap();
        assert!(!part.exists());
        assert_eq!(std::fs::read(&shown).unwrap(), b"xyzabc");
        assert_eq!(pool.path(0).unwrap(), Some(shown));
        // Padding and files never written are fine.
        pool.relocate(1, dir.path().join("x")).unwrap();
        let fresh = FilePool::with_capacity(vec![Some(dir.path().join("none"))], 4);
        fresh.relocate(0, dir.path().join("moved")).unwrap();
        assert_eq!(fresh.path(0).unwrap(), Some(dir.path().join("moved")));
    }

    /// A program that reads a file without sharing writing (many do).
    #[cfg(windows)]
    #[test]
    fn a_file_open_in_another_program_is_still_read_and_never_copied() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let dir = tempfile::tempdir().unwrap();
        let shown = dir.path().join("dl/e1.mkv");
        let part = dir.path().join("parts/abc/0");
        let pool = FilePool::with_capacity(vec![Some(shown.clone())], 4);
        write_at(&pool.get(0).unwrap().unwrap(), 0, b"abc").unwrap();
        let open = || {
            OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ)
                .open(&shown)
        };
        assert!(open().is_err(), "we still have it open for writing");
        pool.close(0);
        let player = open().unwrap();
        assert!(pool.get(0).is_err());
        let mut buf = [0; 3];
        read_at(&pool.get_to_read(0).unwrap().unwrap(), 0, &mut buf).unwrap();
        assert_eq!(&buf, b"abc");
        // Skipping it fails and leaves everything as it was.
        assert!(pool.relocate(0, part.clone()).is_err());
        assert!(!part.exists(), "copy left behind");
        assert_eq!(pool.path(0).unwrap(), Some(shown.clone()));
        drop(player);
        pool.relocate(0, part.clone()).unwrap();
        assert_eq!(std::fs::read(&part).unwrap(), b"abc");
    }

    #[test]
    fn storage_created_again_keeps_moved_files_where_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let shown = dir.path().join("dl/e1.mkv");
        let part = dir.path().join("parts/abc/0");
        let pool = FilePool::with_capacity(vec![Some(shown.clone())], 4);
        write_at(&pool.get(0).unwrap().unwrap(), 0, b"abc").unwrap();
        pool.relocate(0, part.clone()).unwrap();
        // librqbit restarts the torrent after an error through the factory it
        // was added with, whose selection still has the file in the folder.
        pool.reset(vec![Some(shown.clone())]);
        assert_eq!(pool.path(0).unwrap(), Some(part.clone()));
        write_at(&pool.get(0).unwrap().unwrap(), 3, b"d").unwrap();
        assert!(!shown.exists());
        assert_eq!(std::fs::read(&part).unwrap(), b"abcd");
    }
}
