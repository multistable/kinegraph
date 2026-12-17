// SPDX-License-Identifier: Apache-2.0
//! The body of a call, read off and thrown away before the call is answered.
//!
//! A connection that closes with bytes of its caller's left unread is reset, and a caller that reads a reset in place of its answer cannot tell whether its call was taken. So a body is read to its end first, within its bounds. One that is longer than its bound, by what it declares or by what came, is read no further: its call is answered at once, and its caller may read a reset. One that does not come whole in its time, or whose caller leaves, is cut off: its connection is closed with no answer.

use std::fmt;
use std::future::poll_fn;
use std::pin::pin;

use hyper::body::{Body as _, Incoming};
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

/// Reads off the body `body` of the call whose head is `head`, and throws it away, within `bounds`, so that the call is answered on a connection with nothing left unread.
///
/// # Errors
///
/// [`Cut`] where the body does not come whole within [`Bounds::body_time`], or its caller leaves.
pub async fn read_off(head: &Parts, body: Incoming, bounds: &Bounds) -> Result<(), Cut> {
    let declared = (head.headers.get(CONTENT_LENGTH))
        .and_then(|length| length.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|length| length > u64::try_from(bounds.body).unwrap_or(u64::MAX)) {
        return Ok(());
    }
    tokio::time::timeout(bounds.body_time, read(body, bounds.body))
        .await
        .map_err(|_| Cut)?
}

/// Reads `body` to its end, and past `most` bytes reads no more.
async fn read(body: Incoming, most: usize) -> Result<(), Cut> {
    let mut body = pin!(body);
    let mut came = 0_usize;
    while let Some(frame) = poll_fn(|context| body.as_mut().poll_frame(context)).await {
        if let Ok(data) = frame.map_err(|_| Cut)?.into_data() {
            came = came.saturating_add(data.len());
        }
        if came > most {
            break;
        }
    }
    Ok(())
}
