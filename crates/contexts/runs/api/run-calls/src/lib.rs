// SPDX-License-Identifier: Apache-2.0
//! runs' calls `start` and `read`, as API §6 and §7.1 state them: each a call in a space, [`START`] and [`READ`], and what answers one that access's judge admitted, [`answer_start`] and [`answer_read`].
//!
//! An admitted body is held to its call's published schema by the one validator before its type reads it, so a body that the call does not take is `malformed` with the first violation, in the validator's words (types §2.5): of a body that the schema passes, the one rule that it cannot state, a label's text past a value's bound, is judged by the run's labels' own type, and nothing else of the body is judged before its type reads it. What the use case gives is then the reply, the reply of `read` as the bytes that it writes, or the problem of its reason: `start_refused`, `not_found`, `unavailable` and `internal_error` (API §4). A `read` that waits is counted among the requests held open; it is judged as every request is, and then refused with when to ask again where as many are held open as there may be (API §3, §6).

mod body;
mod read;
mod start;

pub use read::{READ, answer_read};
pub use start::{START, answer_start};
