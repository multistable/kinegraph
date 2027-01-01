// SPDX-License-Identifier: Apache-2.0
//! runs' calls `start`, `read` and `message`, as API §6 and §7.1 state them: each a call in a space, [`START`], [`READ`] and [`MESSAGE`], and what answers one that access's judge admitted, [`answer_start`], [`answer_read`] and [`answer_message`].
//!
//! An admitted body is held to its call's published schema by the one validator before its type reads it, so a body that the call does not take is `malformed` with the first violation, in the validator's words (types §2.5): of a body that the schema passes, the one rule that it cannot state, a label's text past a value's bound, is judged by the run's labels' own type, and nothing else of the body is judged before its type reads it. What the use case gives is then the reply, the reply of `read` as the bytes that it writes, or the problem of its reason: `start_refused`, `not_found`, `unavailable` and `internal_error` (API §4). A message's sender is the principal that asks, and each of its verdicts is a reply of 200, `violated` and `run_ended` among them. A `read` that waits is counted among the requests held open; it is judged as every request is, and then refused with when to ask again where as many are held open as there may be (API §3, §6).

mod body;
mod message;
mod read;
mod start;

pub use message::{MESSAGE, answer_message};
pub use read::{READ, answer_read};
pub use start::{START, answer_start};
