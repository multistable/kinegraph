// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller may send a listener and hold of it, each its user's to choose.

use std::time::Duration;

/// The bounds that a listener holds every caller to. Each is its user's, who says why it is what it is.
///
/// None covers the time that a caller takes to read its answer: one that never reads it holds its connection until the listener stops. And hyper keeps one of its own: a head of more than 100 headers is answered 431.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// The most bytes of a call's head, its line and headers together. A longer one is answered 431, as is one that reaches it with no end, and a caller that sent more may read a reset in the answer's place. At least 8,192, the smallest buffer that hyper reads a head into: with less, hyper panics at each connection, and its caller reads a reset.
    pub head: usize,
    /// The longest that a caller takes to send a whole head, from its connection: past it, the connection is closed with no answer.
    pub head_time: Duration,
    /// The most bytes of a call's body that are read, whole or off, before its answer. Past it the call is answered at once, and its caller may read a reset in the answer's place.
    pub body: usize,
    /// The longest that a caller takes to send the body that is read, from its head: past it, the connection is closed with no answer.
    pub body_time: Duration,
    /// The most connections held at once: past it, the next is accepted only when one has closed.
    pub connections: usize,
    /// The longest that a listener stopped to drain waits, once it accepts no more, for the calls in flight to end: past it, it drops them.
    pub drain_time: Duration,
}
