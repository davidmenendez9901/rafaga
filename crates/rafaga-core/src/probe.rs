//! Remote file probing (`Range: bytes=0-0`) and file-name detection.

use percent_encoding::percent_decode_str;
use reqwest::header::{self, HeaderMap};
use reqwest::{Client, RequestBuilder, StatusCode, Url};

use crate::db::RequestOptions;
use crate::error::{Error, Result};

/// Adds the per-download headers to a request.
pub(crate) fn with_headers(mut req: RequestBuilder, opts: &RequestOptions) -> RequestBuilder {
    if let Some(v) = &opts.referer {
        req = req.header(header::REFERER, v);
    }
    if let Some(v) = &opts.user_agent {
        req = req.header(header::USER_AGENT, v);
    }
    if let Some(v) = &opts.cookies {
        req = req.header(header::COOKIE, v);
    }
    req
}

/// What we learned about a remote file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteInfo {
    /// URL after redirects.
    pub final_url: String,
    pub total_size: Option<u64>,
    pub accepts_ranges: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    /// Sanitized file name from `Content-Disposition` or the URL.
    pub file_name: String,
    /// `Content-Type` without parameters, lower case.
    pub content_type: Option<String>,
}

impl RemoteInfo {
    /// True when the server answered with an HTML page although `name`
    /// says a file was expected (`report.pdf`, `setup.zip`): usually a login
    /// or error page. A name without an extension, or an HTML one, is fine.
    pub fn is_web_page_instead_of(&self, name: &str) -> bool {
        let html = self
            .content_type
            .as_deref()
            .is_some_and(|t| t == "text/html" || t == "application/xhtml+xml");
        let ext = std::path::Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);
        html && ext.is_some_and(|e| {
            !matches!(
                e.as_str(),
                "html" | "htm" | "xhtml" | "shtml" | "php" | "asp" | "aspx" | "jsp"
            )
        })
    }
}

/// Probes `url` with a one-byte range request.
pub async fn probe(client: &Client, url: &str, opts: &RequestOptions) -> Result<RemoteInfo> {
    let parsed = Url::parse(url).map_err(|e| Error::InvalidUrl(format!("{url}: {e}")))?;
    let resp = with_headers(client.get(parsed), opts)
        .header(header::RANGE, "bytes=0-0")
        .send()
        .await?;
    let status = resp.status();
    if !status.is_success() {
        // A busy server (429/503) is worth waiting for: callers retry
        // `Throttled`, honoring Retry-After. Others are final here.
        return Err(match status.as_u16() {
            code @ (429 | 503) => Error::Throttled {
                status: code,
                retry_after: crate::retry::parse_retry_after(
                    resp.headers().get(header::RETRY_AFTER),
                ),
            },
            code => Error::Status(code),
        });
    }
    let headers = resp.headers();
    let (total_size, accepts_ranges) = if status == StatusCode::PARTIAL_CONTENT {
        (content_range_total(headers), true)
    } else {
        (header_u64(headers, header::CONTENT_LENGTH), false)
    };
    let final_url = resp.url().clone();
    let file_name = header_str(headers, header::CONTENT_DISPOSITION)
        .and_then(|v| filename_from_disposition(&v))
        .or_else(|| filename_from_url(&final_url))
        .map(|n| sanitize_file_name(&n))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "download".to_string());
    Ok(RemoteInfo {
        final_url: final_url.to_string(),
        total_size,
        accepts_ranges,
        etag: header_str(headers, header::ETAG),
        last_modified: header_str(headers, header::LAST_MODIFIED),
        file_name,
        content_type: header_str(headers, header::CONTENT_TYPE)
            .and_then(|v| v.split(';').next().map(|t| t.trim().to_ascii_lowercase()))
            .filter(|t| !t.is_empty()),
    })
}

fn header_str(h: &HeaderMap, name: header::HeaderName) -> Option<String> {
    h.get(name)?.to_str().ok().map(|s| s.trim().to_string())
}

fn header_u64(h: &HeaderMap, name: header::HeaderName) -> Option<u64> {
    header_str(h, name)?.parse().ok()
}

/// `Content-Range: bytes 0-0/12345` → 12345 (`*` → unknown).
fn content_range_total(h: &HeaderMap) -> Option<u64> {
    header_str(h, header::CONTENT_RANGE)?
        .rsplit_once('/')?
        .1
        .trim()
        .parse()
        .ok()
}

/// Extracts the file name from a `Content-Disposition` value, preferring the
/// RFC 5987 `filename*` form.
pub fn filename_from_disposition(value: &str) -> Option<String> {
    let mut plain = None;
    for part in split_params(value) {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let k = k.trim().to_ascii_lowercase();
        let v = v.trim();
        if k == "filename*" {
            // charset'lang'percent-encoded
            let encoded = v.splitn(3, '\'').nth(2).unwrap_or(v);
            let decoded = percent_decode_str(encoded.trim_matches('"'))
                .decode_utf8_lossy()
                .into_owned();
            if !decoded.is_empty() {
                return Some(decoded);
            }
        } else if k == "filename" {
            let unquoted = v
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .map(|s| s.replace("\\\"", "\""))
                .unwrap_or_else(|| v.to_string());
            plain = Some(unquoted);
        }
    }
    plain.filter(|s| !s.is_empty())
}

/// Splits on `;` outside double quotes.
fn split_params(value: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in value.char_indices() {
        match c {
            '\\' if quoted => escaped = !escaped,
            '"' if !escaped => quoted = !quoted,
            ';' if !quoted => {
                out.push(&value[start..i]);
                start = i + 1;
            }
            _ => escaped = false,
        }
        if c != '\\' {
            escaped = false;
        }
    }
    out.push(&value[start..]);
    out
}

fn filename_from_url(url: &Url) -> Option<String> {
    let last = url.path_segments()?.rev().find(|s| !s.is_empty())?;
    Some(percent_decode_str(last).decode_utf8_lossy().into_owned())
}

/// Makes a name safe to use as a single path component on macOS, Windows and Linux.
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned
        .trim()
        .trim_start_matches('.')
        .trim_end_matches(['.', ' ']);
    let mut out: String = trimmed.chars().take(200).collect();
    // Reserved device names on Windows.
    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    if reserved {
        out.insert(0, '_');
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn web_page_instead_of_a_file() {
        let info = |ct: Option<&str>| RemoteInfo {
            final_url: String::new(),
            total_size: None,
            accepts_ranges: false,
            etag: None,
            last_modified: None,
            file_name: String::new(),
            content_type: ct.map(str::to_string),
        };
        let html = info(Some("text/html"));
        assert!(html.is_web_page_instead_of("invoice.PDF"));
        assert!(html.is_web_page_instead_of("setup.zip"));
        assert!(!html.is_web_page_instead_of("page.html"));
        assert!(!html.is_web_page_instead_of("download"));
        assert!(!info(Some("application/pdf")).is_web_page_instead_of("invoice.pdf"));
        assert!(!info(None).is_web_page_instead_of("invoice.pdf"));
    }

    use super::*;

    #[test]
    fn disposition_forms() {
        assert_eq!(
            filename_from_disposition("attachment; filename=\"a b.zip\"").as_deref(),
            Some("a b.zip")
        );
        assert_eq!(
            filename_from_disposition("attachment; filename=plain.txt").as_deref(),
            Some("plain.txt")
        );
        assert_eq!(
            filename_from_disposition(
                "attachment; filename=\"fallback.txt\"; filename*=UTF-8''R%C3%A1faga%20v1.dmg"
            )
            .as_deref(),
            Some("Ráfaga v1.dmg")
        );
        assert_eq!(
            filename_from_disposition("attachment; filename=\"semi;colon.txt\"").as_deref(),
            Some("semi;colon.txt")
        );
        assert_eq!(filename_from_disposition("inline"), None);
    }

    #[test]
    fn url_names() {
        let u = Url::parse("https://x.org/dir/My%20File.iso?x=1").unwrap();
        assert_eq!(filename_from_url(&u).as_deref(), Some("My File.iso"));
        let u = Url::parse("https://x.org/dir/").unwrap();
        assert_eq!(filename_from_url(&u).as_deref(), Some("dir"));
        let u = Url::parse("https://x.org/").unwrap();
        assert_eq!(filename_from_url(&u), None);
    }

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize_file_name("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(sanitize_file_name("a:b*c?.txt"), "a_b_c_.txt");
        assert_eq!(sanitize_file_name("  .hidden. "), "hidden");
        assert_eq!(sanitize_file_name("con.txt"), "_con.txt");
        assert_eq!(sanitize_file_name("COM1"), "_COM1");
        assert_eq!(sanitize_file_name("console.log"), "console.log");
        assert_eq!(sanitize_file_name(&"x".repeat(300)).len(), 200);
    }
}
