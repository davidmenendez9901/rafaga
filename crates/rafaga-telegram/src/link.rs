//! `t.me` message links (what users paste or share).

/// Where a message lives, as a link names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageLink {
    /// A public channel or group: `t.me/<username>/<id>`.
    Public { username: String, message: i32 },
    /// A private channel or supergroup by its internal id:
    /// `t.me/c/<channel>/<id>` (the user must be a member).
    Private { channel: i64, message: i32 },
}

/// Parses `https://t.me/…`, `telegram.me/…`, `telegram.dog/…` and the
/// `tg://resolve?…` / `tg://privatepost?…` forms. Topic links
/// (`t.me/c/1/2/3`, `t.me/name/2/3`) name the message last. Query strings
/// such as `?single` or `?comment=` are ignored.
pub fn parse(link: &str) -> Option<MessageLink> {
    let link = link.trim();
    if let Some(rest) = strip_ci(link, "tg://") {
        return parse_tg(rest);
    }
    let rest = strip_ci(link, "https://")
        .or_else(|| strip_ci(link, "http://"))
        .unwrap_or(link);
    let (host, path) = rest.split_once('/')?;
    let host = host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if !matches!(host, "t.me" | "telegram.me" | "telegram.dog") {
        return None;
    }
    let path = path.split(['?', '#']).next()?;
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        ["c", channel, .., message] if parts.len() <= 4 => Some(MessageLink::Private {
            channel: positive(channel)?,
            message: positive(message)?,
        }),
        ["s", ..] | ["joinchat", ..] | ["addstickers", ..] | ["+", ..] => None,
        [username, .., message] if parts.len() <= 3 && valid_username(username) => {
            Some(MessageLink::Public {
                username: username.to_ascii_lowercase(),
                message: positive(message)?,
            })
        }
        _ => None,
    }
}

fn parse_tg(rest: &str) -> Option<MessageLink> {
    let (action, query) = rest.split_once('?')?;
    let get = |key: &str| {
        query
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v)
    };
    match action.to_ascii_lowercase().as_str() {
        "resolve" => {
            let username = get("domain")?;
            if !valid_username(username) {
                return None;
            }
            Some(MessageLink::Public {
                username: username.to_ascii_lowercase(),
                message: positive(get("post")?)?,
            })
        }
        "privatepost" => Some(MessageLink::Private {
            channel: positive(get("channel")?)?,
            message: positive(get("post")?)?,
        }),
        _ => None,
    }
}

fn strip_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &s[prefix.len()..])
}

fn positive<T: std::str::FromStr + PartialOrd + Default>(s: &str) -> Option<T> {
    s.parse().ok().filter(|n| *n > T::default())
}

/// Telegram usernames: 4–32 of `[A-Za-z0-9_]`, starting with a letter
/// (5 for new ones; 4 exist for old and collectible names).
fn valid_username(s: &str) -> bool {
    (4..=32).contains(&s.len())
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn public(u: &str, m: i32) -> Option<MessageLink> {
        Some(MessageLink::Public {
            username: u.into(),
            message: m,
        })
    }

    fn private(c: i64, m: i32) -> Option<MessageLink> {
        Some(MessageLink::Private {
            channel: c,
            message: m,
        })
    }

    #[test]
    fn public_links() {
        assert_eq!(parse("https://t.me/Durov/123"), public("durov", 123));
        assert_eq!(parse("t.me/durov/123?single"), public("durov", 123));
        assert_eq!(
            parse("https://www.telegram.me/durov/5#x"),
            public("durov", 5)
        );
        assert_eq!(parse("http://telegram.dog/durov/5/"), public("durov", 5));
        // Topic in a public forum: the message is last.
        assert_eq!(
            parse("https://t.me/somegroup/10/77"),
            public("somegroup", 77)
        );
        assert_eq!(
            parse("tg://resolve?domain=durov&post=9"),
            public("durov", 9)
        );
    }

    #[test]
    fn private_links() {
        assert_eq!(
            parse("https://t.me/c/1234567890/42"),
            private(1234567890, 42)
        );
        assert_eq!(
            parse("https://t.me/c/1234567890/7/42?thread=7"),
            private(1234567890, 42)
        );
        assert_eq!(parse("tg://privatepost?channel=55&post=3"), private(55, 3));
    }

    #[test]
    fn not_message_links() {
        for bad in [
            "",
            "https://t.me/durov",
            "https://t.me/+AbCdEf",
            "https://t.me/joinchat/AbCdEf",
            "https://t.me/s/durov/12",
            "https://t.me/addstickers/pack",
            "https://evil.example/t.me/durov/1",
            "https://t.me.evil.example/durov/1",
            "https://t.me/durov/0",
            "https://t.me/durov/-4",
            "https://t.me/durov/abc",
            "https://t.me/c/abc/1",
            "https://t.me/1abc/5",
            "https://t.me/a/5",
            "https://t.me/durov/1/2/3/4",
            "tg://resolve?domain=durov",
            "tg://msg?text=hi",
            "magnet:?xt=urn:btih:00",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }
}
