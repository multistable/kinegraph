// SPDX-License-Identifier: Apache-2.0
//! runs' calls `start` and `read` as a server is asked them (API §6, §7.1): each a call in a space, [`START`] and [`READ`], and what answers one that access's judge admitted, [`answer_start`] and [`answer_read`].
//!
//! An admitted body is held to its call's published schema by the one validator before its type reads it, so a body that the call does not take is `malformed` with the first violation, in the validator's words (types §2.5): of a body that the schema passes, the one rule that it cannot state, a label's text past a value's bound, is judged by the run's labels' own type, and nothing else of the body is judged before its type reads it. What the use case gives is then the reply, the reply of `read` as the bytes that it writes, or the problem of its reason: `start_refused`, `not_found`, `unavailable` and `internal_error` (API §4). A `read` that waits holds a place among those of the server's held requests, and is refused with when to ask again where none is free (API §6).

mod body;
mod read;
mod start;

pub use read::{READ, answer_read};
pub use start::{START, answer_start};
