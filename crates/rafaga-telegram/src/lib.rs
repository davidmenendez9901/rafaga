//! Telegram support (plan Sprints 14–16). This part does not depend on the
//! MTProto library (grammers or TDLib, see `docs/telegram.md`): links, the
//! protected-content rule, `FLOOD_WAIT` handling and the block plan.

pub mod flood;
pub mod link;
pub mod parts;
pub mod protect;

pub use link::{MessageLink, parse as parse_link};
pub use protect::Protection;
