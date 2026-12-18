//! Checksum verification of completed files.

use std::sync::Arc;

use md5::Md5;
use sha2::{Digest, Sha256};

use crate::db::{Checksum, ChecksumAlgo};
use crate::error::{Error, Result};
use crate::storage::Storage;

/// Hashes the whole storage target and compares it with `expected`.
pub(crate) fn verify(storage: Arc<dyn Storage>, expected: &Checksum) -> Result<()> {
    let actual = match expected.algo {
        ChecksumAlgo::Sha256 => hash::<Sha256>(&*storage)?,
        ChecksumAlgo::Md5 => hash::<Md5>(&*storage)?,
    };
    if actual.eq_ignore_ascii_case(&expected.hex) {
        Ok(())
    } else {
        Err(Error::ChecksumMismatch {
            algo: expected.algo.as_str(),
            expected: expected.hex.clone(),
            actual,
        })
    }
}

fn hash<D: Digest>(storage: &dyn Storage) -> Result<String> {
    let mut hasher = D::new();
    let mut buf = vec![0u8; 1024 * 1024];
    let mut offset = 0;
    loop {
        let n = storage.read_at(offset, &mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        offset += n as u64;
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{FsBackend, StorageBackend};

    #[test]
    fn verifies_known_digests() {
        let tmp = tempfile::tempdir().unwrap();
        let s = FsBackend.open(&tmp.path().join("f")).unwrap();
        s.write_at(0, b"abc").unwrap();
        let sha = Checksum {
            algo: ChecksumAlgo::Sha256,
            hex: "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD".into(),
        };
        verify(s.clone(), &sha).unwrap();
        let md5 = Checksum {
            algo: ChecksumAlgo::Md5,
            hex: "900150983cd24fb0d6963f7d28e17f72".into(),
        };
        verify(s.clone(), &md5).unwrap();
        let bad = Checksum {
            algo: ChecksumAlgo::Md5,
            hex: "00".into(),
        };
        assert!(matches!(
            verify(s, &bad),
            Err(Error::ChecksumMismatch { .. })
        ));
    }
}
