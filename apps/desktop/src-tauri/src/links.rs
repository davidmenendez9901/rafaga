//! Finding download links in the clipboard, in drops and in `.webloc` files.

use std::path::Path;

/// Longest text we look at (a clipboard can hold megabytes).
const MAX_LEN: usize = 8 * 1024;

/// Returns the http(s) link when `text` is exactly one link (surrounding
/// whitespace allowed). Anything else (prose, several links) is ignored so
/// we never nag about random copied text.
pub fn extract_url(text: &str) -> Option<String> {
    if text.len() > MAX_LEN {
        return None;
    }
    let t = text.trim();
    let lower = t.get(..8).unwrap_or(t).to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) {
        return None;
    }
    if t.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let host = t.split_once("://")?.1.split(['/', '?', '#']).next()?;
    if host.is_empty() {
        return None;
    }
    Some(t.to_owned())
}

/// Links from a `text/uri-list` (RFC 2483: one per line, `#` comments).
pub fn from_uri_list(list: &str) -> Vec<String> {
    list.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(extract_url)
        .collect()
}

/// The link inside a macOS `.webloc` file (XML or binary plist).
pub fn from_webloc(path: &Path) -> Option<String> {
    #[derive(serde::Deserialize)]
    struct Webloc {
        #[serde(rename = "URL")]
        url: String,
    }
    let w: Webloc = plist::from_file(path).ok()?;
    extract_url(&w.url)
}

/// A file name suggested by a browser: trimmed, no path parts; the engine
/// sanitizes the rest.
pub fn clean_name(name: &str) -> Option<String> {
    let base = name.rsplit(['/', '\\']).next().unwrap_or("").trim();
    (!base.is_empty() && base != "." && base != "..").then(|| base.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_links_only() {
        assert_eq!(
            extract_url("  https://example.com/a.iso \n").as_deref(),
            Some("https://example.com/a.iso")
        );
        assert!(extract_url("HTTP://EXAMPLE.COM/x").is_some());
        assert_eq!(extract_url("ftp://example.com/a"), None);
        assert_eq!(extract_url("see https://example.com/a"), None);
        assert_eq!(extract_url("https://a.com/x https://b.com/y"), None);
        assert_eq!(extract_url("https:///nohost"), None);
        assert_eq!(extract_url("javascript:alert(1)"), None);
        assert_eq!(
            extract_url(&format!("https://a.com/{}", "x".repeat(MAX_LEN))),
            None
        );
    }

    #[test]
    fn names_lose_paths() {
        assert_eq!(clean_name("../../etc/passwd").as_deref(), Some("passwd"));
        assert_eq!(clean_name("a\\b.zip").as_deref(), Some("b.zip"));
        assert_eq!(clean_name(" .. "), None);
        assert_eq!(clean_name(""), None);
    }

    #[test]
    fn uri_list() {
        let list = "# comment\r\nhttps://a.com/1\r\nfile:///tmp/x\r\nhttp://b.com/2\r\n";
        assert_eq!(
            from_uri_list(list),
            vec!["https://a.com/1", "http://b.com/2"]
        );
    }

    #[test]
    fn webloc_xml_and_binary() {
        let dir = std::env::temp_dir().join(format!("rafaga-webloc-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let xml = dir.join("a.webloc");
        std::fs::write(
            &xml,
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>URL</key><string>https://example.com/f.zip</string></dict></plist>"#,
        )
        .unwrap();
        assert_eq!(
            from_webloc(&xml).as_deref(),
            Some("https://example.com/f.zip")
        );

        let bin = dir.join("b.webloc");
        let mut d = plist::Dictionary::new();
        d.insert("URL".into(), "https://example.com/g.zip".into());
        plist::Value::Dictionary(d).to_file_binary(&bin).unwrap();
        assert_eq!(
            from_webloc(&bin).as_deref(),
            Some("https://example.com/g.zip")
        );

        assert_eq!(from_webloc(&dir.join("missing.webloc")), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
