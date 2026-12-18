//! Where a multi-connection download reads its byte ranges from. HTTP uses
//! one `Range` request per call; other protocols (Telegram) implement
//! [`RangeSource`] and get the same segments, dynamic splitting, resume,
//! speed limits and data saver as HTTP.

use std::sync::Arc;

use bytes::Bytes;
use futures_util::StreamExt;
use futures_util::stream::BoxStream;
use reqwest::{Client, StatusCode, header};

use crate::db::RequestOptions;
use crate::engine::status_error;
use crate::error::{Error, Result};
use crate::probe::with_headers;
use crate::torrent::BoxFuture;

/// The bytes of one range, in order; it may end early (the caller asks
/// again from where it stopped).
pub type ByteStream = BoxStream<'static, Result<Bytes>>;

pub trait RangeSource: Send + Sync {
    /// Opens bytes `from..=end` of the file. Errors follow the HTTP
    /// conventions of [`Error`]: retryable ones (non-HTTP sources use
    /// [`Error::Network`]) are retried with backoff, [`Error::Throttled`]
    /// makes the download use fewer connections. [`Error::Io`] means the
    /// disk and is not retried.
    fn open(&self, from: u64, end: u64) -> BoxFuture<Result<ByteStream>>;

    /// New segments start on multiples of this (Telegram serves fixed
    /// parts; a segment starting mid-part wastes the rest of that part).
    fn alignment(&self) -> u64 {
        1
    }
}

/// `GET` with a `Range` header; the answer must be `206 Partial Content`.
pub struct HttpSource {
    pub client: Client,
    pub url: String,
    pub request: RequestOptions,
}

impl RangeSource for HttpSource {
    fn open(&self, from: u64, end: u64) -> BoxFuture<Result<ByteStream>> {
        let req = with_headers(self.client.get(&self.url), &self.request)
            .header(header::RANGE, format!("bytes={from}-{end}"));
        Box::pin(async move {
            let resp = req.send().await?;
            match resp.status() {
                StatusCode::PARTIAL_CONTENT => {}
                s if s.is_success() => return Err(Error::RangeNotHonored),
                _ => return Err(status_error(&resp)),
            }
            Ok(resp.bytes_stream().map(|r| r.map_err(Error::from)).boxed())
        })
    }
}

impl<T: RangeSource + ?Sized> RangeSource for Arc<T> {
    fn open(&self, from: u64, end: u64) -> BoxFuture<Result<ByteStream>> {
        (**self).open(from, end)
    }

    fn alignment(&self) -> u64 {
        (**self).alignment()
    }
}
