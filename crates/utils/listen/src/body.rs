// SPDX-License-Identifier: Apache-2.0
//! The body of a call: read whole and kept, or read off and thrown away, before the call is answered.
//!
//! A connection that closes with bytes of its caller's left unread is reset, and a caller that reads a reset in place of its answer cannot tell whether its call was taken. So a body is read to its end first, within its bounds, whether it is kept ([`whole`]) or not ([`read_off`]). One that is longer than its bound, by what it declares or by what came, is read no further: it is over, its call is answered at once, and its caller may read a reset. One that does not come whole in its time, or whose caller leaves, is cut off: its connection is closed with no answer.
//!
//! [`whole`] is that of <https://github.com/multistable/munus> at 031c632709eeb5ac6421ece55be3c2ac09a80eaa, held to one bound where munus reads to twice it.

use std::fmt;
use std::future::poll_fn;
use std::pin::pin;

use hyper::body::{Body, Buf as _};
use hyper::header::CONTENT_LENGTH;
use hyper::http::request::Parts;

use crate::Bounds;

/// A call cut off with no answer: its body did not come whole in its time, or its caller left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut;

impl fmt::Display for Cut {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the call's body did not come whole in its time")
    }
}

impl std::error::Error for Cut {}

/// What a body came to: its bytes, where it kept within its bound, or that it is past it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Came {
    /// The whole body, within its bound. An empty body is one of no bytes.
    Whole(Vec<u8>),
    /// More than its bound, by what its head declares or by what came.
    Over,
}

/// Whether a body's bytes are kept as they are read.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Keep {
    /// Kept, to be answered with.
    Bytes,
    /// Thrown away.
    Nothing,
}

/// Returns what the body `body` of the call whose head is `head` came to, read within `bounds`: its bytes, or that it is over [`Bounds::body`].
///
/// # Errors
///
/// [`Cut`] where the body does not come whole within [`Bounds::body_time`], or its caller leaves.
pub async fn whole<B: Body>(head: &Parts, body: B, bounds: &Bounds) -> Result<Came, Cut> {
    within(head, body, bounds, Keep::Bytes).await
}

/// Reads off the body `body` of the call whose head is `head`, and throws it away, within `bounds`, so that the call is answered on a connection with nothing left unread.
///
/// # Errors
///
/// [`Cut`] where the body does not come whole within [`Bounds::body_time`], or its caller leaves.
pub async fn read_off<B: Body>(head: &Parts, body: B, bounds: &Bounds) -> Result<(), Cut> {
    within(head, body, bounds, Keep::Nothing).await.map(|_| ())
}

/// Reads `body` to its end within `bounds`, keeping its bytes or not as `keep` says, and past [`Bounds::body`] reads no more; a body that declares more than that is not read.
async fn within<B: Body>(head: &Parts, body: B, bounds: &Bounds, keep: Keep) -> Result<Came, Cut> {
    let declared = (head.headers.get(CONTENT_LENGTH))
        .and_then(|length| length.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|length| length > u64::try_from(bounds.body).unwrap_or(u64::MAX)) {
        return Ok(Came::Over);
    }
    tokio::time::timeout(bounds.body_time, read(body, bounds.body, keep))
        .await
        .map_err(|_| Cut)?
}

/// Reads `body` to its end, keeping its bytes or not as `keep` says, and past `most` bytes reads no more.
async fn read<B: Body>(body: B, most: usize, keep: Keep) -> Result<Came, Cut> {
    let mut body = pin!(body);
    let mut kept = Vec::new();
    let mut came = 0_usize;
    while let Some(frame) = poll_fn(|context| body.as_mut().poll_frame(context)).await {
        let Ok(mut data) = frame.map_err(|_| Cut)?.into_data() else {
            continue;
        };
        came = came.saturating_add(data.remaining());
        if came > most {
            return Ok(Came::Over);
        }
        while data.has_remaining() {
            let chunk = data.chunk();
            let length = chunk.len();
            if keep == Keep::Bytes {
                kept.extend_from_slice(chunk);
            }
            data.advance(length);
        }
    }
    Ok(Came::Whole(kept))
}
