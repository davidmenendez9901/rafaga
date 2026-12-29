//! Keeps downloads pointing at their files when the app's folder moves.
//!
//! The database stores absolute paths. iOS gives an app a new container
//! path on reinstall and on every update, and moves the files with it: a
//! download whose old folder is gone and whose file sits under the current
//! download folder is pointed there.

use std::path::Path;

use rafaga_core::db::Db;

/// Rewrites the paths of downloads whose folder no longer exists but whose
/// file is in `download_dir`. Returns how many moved.
pub fn follow_moved_folder(db: &Db, download_dir: &Path) -> usize {
    let Ok(rows) = db.list() else { return 0 };
    let mut moved = 0;
    for d in rows {
        let old = d.file_path.as_path();
        let (Some(parent), Some(name)) = (old.parent(), old.file_name()) else {
            continue;
        };
        if parent == download_dir || parent.exists() {
            continue;
        }
        let new = download_dir.join(name);
        if new.exists() && db.set_file_path(d.id, &new).is_ok() {
            moved += 1;
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use rafaga_core::db::{NewDownload, RequestOptions};

    fn row(db: &Db, path: &Path) -> i64 {
        db.insert_download(&NewDownload {
            url: "https://example.com/a.bin".into(),
            file_path: path.to_path_buf(),
            total_size: Some(3),
            accepts_ranges: true,
            etag: None,
            last_modified: None,
            checksum: None,
            request: RequestOptions::default(),
        })
        .unwrap()
    }

    #[test]
    fn a_moved_container_keeps_its_downloads() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("t.db")).unwrap();
        let now = dir.path().join("NEW/Documents/Ráfaga");
        std::fs::create_dir_all(&now).unwrap();
        std::fs::write(now.join("a.bin"), b"abc").unwrap();
        let gone = dir.path().join("OLD/Documents/Ráfaga");
        let moved = row(&db, &gone.join("a.bin"));
        // The old folder is gone but nothing of this name is here: left alone.
        let missing = row(&db, &gone.join("b.bin"));
        // A folder that still exists (Android, or a file the user deleted):
        // left alone.
        let kept_dir = dir.path().join("Download");
        std::fs::create_dir_all(&kept_dir).unwrap();
        let kept = row(&db, &kept_dir.join("a.bin"));

        assert_eq!(follow_moved_folder(&db, &now), 1);
        let path = |id| db.get(id).unwrap().unwrap().file_path;
        assert_eq!(path(moved), now.join("a.bin"));
        assert_eq!(path(missing), gone.join("b.bin"));
        assert_eq!(path(kept), kept_dir.join("a.bin"));
    }
}
