//! Proof that the endpoint is the real app (Windows pipes).
//!
//! Pipe names are visible to every local user, and after a crash the pipe
//! file still names the old pipe, which anyone could then create. So the
//! file also carries a random key, readable only from the user's profile.
//! Before sending anything, the client sends a fresh nonce; the server must
//! answer with HMAC-SHA256(key, nonce). An impostor cannot, so the client
//! drops the connection and the host starts the app instead.

use std::io::{self, Read, Write};

use sha2::{Digest, Sha256};

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 32;
pub type Key = [u8; KEY_LEN];

/// Cryptographically random bytes from the OS.
pub fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).expect("the OS random source is available");
    out
}

/// HMAC-SHA256 (RFC 2104) with a key of at most one block.
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    assert!(key.len() <= BLOCK, "long keys are not used here");
    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for (i, k) in key.iter().enumerate() {
        ipad[i] ^= k;
        opad[i] ^= k;
    }
    let inner = Sha256::new()
        .chain_update(ipad)
        .chain_update(msg)
        .finalize();
    Sha256::new()
        .chain_update(opad)
        .chain_update(inner)
        .finalize()
        .into()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Lowercase hex of exactly `N` bytes.
pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.as_bytes();
    if s.len() != 2 * N {
        return None;
    }
    let digit = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    };
    let mut out = [0u8; N];
    for (i, [hi, lo]) in s.as_chunks::<2>().0.iter().enumerate() {
        out[i] = (digit(*hi)? << 4) | digit(*lo)?;
    }
    Some(out)
}

/// The server's answer to `nonce`, as sent on the wire (hex).
pub fn proof(key: &Key, nonce: &[u8; NONCE_LEN]) -> String {
    hex(&hmac_sha256(key, nonce))
}

/// Constant-time check of a received proof.
pub fn verify(key: &Key, nonce: &[u8; NONCE_LEN], received: &str) -> bool {
    let Some(got) = unhex::<32>(received.trim()) else {
        return false;
    };
    let want = hmac_sha256(key, nonce);
    got.iter().zip(want).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// Reads one line of at most `max` bytes, byte by byte so nothing after the
/// newline is consumed.
pub fn read_line_limited(r: &mut impl Read, max: usize) -> io::Result<String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        if r.read(&mut byte)? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if byte[0] == b'\n' {
            break;
        }
        if line.len() == max {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
        }
        line.push(byte[0]);
    }
    String::from_utf8(line).map_err(|_| io::ErrorKind::InvalidData.into())
}

/// Client side: challenge the server and check its answer.
pub fn challenge(stream: &mut (impl Read + Write), key: &Key) -> io::Result<()> {
    let nonce = random::<NONCE_LEN>();
    stream.write_all(format!("{}\n", hex(&nonce)).as_bytes())?;
    stream.flush()?;
    let answer = read_line_limited(stream, 2 * 32 + 2)?;
    if verify(key, &nonce, &answer) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "the endpoint is not Ráfaga",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_matches_rfc_4231() {
        // Test case 2.
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        // Test case 1: 20 bytes of 0x0b.
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn proofs_verify_only_with_the_key() {
        let key = random::<KEY_LEN>();
        let nonce = random::<NONCE_LEN>();
        let p = proof(&key, &nonce);
        assert!(verify(&key, &nonce, &p));
        assert!(verify(&key, &nonce, &format!("{p}\r")));
        assert!(!verify(&random::<KEY_LEN>(), &nonce, &p));
        assert!(!verify(&key, &random::<NONCE_LEN>(), &p));
        assert!(!verify(&key, &nonce, "zz"));
        assert!(!verify(&key, &nonce, &p.to_uppercase()));
    }

    #[test]
    fn hex_round_trips() {
        let b = random::<16>();
        assert_eq!(unhex::<16>(&hex(&b)), Some(b));
        assert_eq!(unhex::<2>("abc"), None);
        assert_eq!(unhex::<1>("g0"), None);
    }

    #[test]
    fn lines_are_bounded_and_nothing_extra_is_read() {
        let mut r: &[u8] = b"abc\nrest";
        assert_eq!(read_line_limited(&mut r, 10).unwrap(), "abc");
        assert_eq!(r, b"rest");
        let mut long: &[u8] = b"abcdef\n";
        assert!(read_line_limited(&mut long, 3).is_err());
        let mut eof: &[u8] = b"abc";
        assert!(read_line_limited(&mut eof, 10).is_err());
    }
}
