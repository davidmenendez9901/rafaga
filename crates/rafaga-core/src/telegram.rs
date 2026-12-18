//! The seam between the queue and Telegram (`rafaga-telegram`). A Telegram
//! file is downloaded like an HTTP one, by segments over a
//! [`RangeSource`], so it shares resume, dynamic splitting, speed limits
//! and the data saver; the provider only resolves the stored link to a
//! source, checking first that saving is still allowed (hard rule 1).

use std::sync::Arc;

use crate::db::Download;
use crate::error::Result;
use crate::source::RangeSource;
use crate::torrent::BoxFuture;

pub trait TelegramProvider: Send + Sync {
    /// The source for a stored Telegram download. Fails with
    /// [`crate::Error::Protected`] if the message or its chat forbids
    /// saving, and with [`crate::Error::DifferentFile`] if the message now
    /// holds another file (size changed).
    fn open(&self, download: Download) -> BoxFuture<Result<Arc<dyn RangeSource>>>;
}
