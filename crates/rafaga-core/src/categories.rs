//! File categories by extension, used to sort downloads into folders.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Video,
    Music,
    Programs,
    Documents,
    Archives,
}

impl Category {
    pub const ALL: [Category; 5] = [
        Category::Video,
        Category::Music,
        Category::Programs,
        Category::Documents,
        Category::Archives,
    ];

    /// Default sub-folder name inside the download folder.
    pub fn folder_name(self) -> &'static str {
        match self {
            Category::Video => "Video",
            Category::Music => "Music",
            Category::Programs => "Programs",
            Category::Documents => "Documents",
            Category::Archives => "Archives",
        }
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            Category::Video => &[
                "mp4", "mkv", "avi", "mov", "webm", "m4v", "wmv", "flv", "mpg", "mpeg", "3gp", "ts",
            ],
            Category::Music => &[
                "mp3", "flac", "wav", "aac", "m4a", "ogg", "opus", "wma", "aiff", "alac",
            ],
            Category::Programs => &[
                "dmg", "pkg", "exe", "msi", "app", "apk", "aab", "deb", "rpm", "appimage", "msix",
            ],
            Category::Documents => &[
                "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "txt",
                "rtf", "epub", "csv", "pages", "numbers", "key", "md",
            ],
            Category::Archives => &[
                "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "iso", "lz", "cab",
            ],
        }
    }

    /// Category of a file name by its extension, if it has a known one.
    pub fn of(file_name: &str) -> Option<Category> {
        let (_, ext) = file_name.rsplit_once('.')?;
        let ext = ext.to_ascii_lowercase();
        Category::ALL
            .into_iter()
            .find(|c| c.extensions().contains(&ext.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_by_extension() {
        assert_eq!(Category::of("movie.MKV"), Some(Category::Video));
        assert_eq!(Category::of("song.flac"), Some(Category::Music));
        assert_eq!(Category::of("Setup.dmg"), Some(Category::Programs));
        assert_eq!(Category::of("report.final.pdf"), Some(Category::Documents));
        assert_eq!(Category::of("backup.tar.gz"), Some(Category::Archives));
        assert_eq!(Category::of("README"), None);
        assert_eq!(Category::of("photo.jpg"), None);
    }

    #[test]
    fn every_extension_belongs_to_one_category() {
        let mut seen = std::collections::HashSet::new();
        for c in Category::ALL {
            for e in c.extensions() {
                assert!(seen.insert(*e), "{e} is listed twice");
            }
        }
    }
}
