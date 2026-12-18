//! Hard rule 1 (plan.md §3): content whose sender or chat turned on
//! "Restrict saving content" (`noforwards`) is never downloaded, with any
//! build and any `api_id`. The library adapter fills [`Protection`] from
//! the raw message and chat; this module only decides.

/// The `noforwards` flags that apply to one message.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Protection {
    /// `message.noforwards`: set on the message itself.
    pub message: bool,
    /// `channel.noforwards` / `chat.noforwards`: set for the whole chat.
    pub chat: bool,
    /// The chat was not available to read its flags (e.g. a `min` channel):
    /// unknown is treated as protected until it can be checked.
    pub chat_unknown: bool,
}

impl Protection {
    pub fn is_protected(&self) -> bool {
        self.message || self.chat || self.chat_unknown
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_flag_or_unknown_chat_protects() {
        assert!(!Protection::default().is_protected());
        for p in [
            Protection {
                message: true,
                ..Default::default()
            },
            Protection {
                chat: true,
                ..Default::default()
            },
            Protection {
                chat_unknown: true,
                ..Default::default()
            },
        ] {
            assert!(p.is_protected(), "{p:?}");
        }
    }
}
