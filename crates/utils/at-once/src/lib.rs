// SPDX-License-Identifier: Apache-2.0
//! What runs a future at once, with no runtime: a port's suite, or a caller of a port, over an adapter that answers at once.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// Returns the output of `future` where it is ready when it is first asked, or none where it is not.
///
/// A test runs a port's suite, or what calls the port, with it over an adapter that answers at once, with no runtime.
///
/// # Examples
///
/// ```
/// use std::future::{pending, ready};
///
/// use kinegraph_at_once::at_once;
///
/// assert_eq!(at_once(ready(7)), Some(7));
/// assert_eq!(at_once(pending::<u8>()), None);
/// ```
pub fn at_once<F: Future>(future: F) -> Option<F::Output> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}
