// SPDX-License-Identifier: Apache-2.0
//! The worker's calls `take`, `beat` and `settle`, as API §7.1 and worker §3 state them: each a call in a space that needs the permission `work`, [`TAKE`], [`BEAT`] and [`SETTLE`], and what answers one that access's judge admitted, [`answer_take`], [`answer_beat`] and [`answer_settle`], each through the local runner, which alone hands out the jobs that a worker takes (worker §5).
//!
//! An admitted body's `protocol` is judged before anything else of it, and a version that this build does not speak is `version_unspoken` (API §3, step 5). The body is then held to its call's definition in the worker's published schema by the one validator before its type reads it, so a body that the call does not take is `malformed` with the first violation, in the validator's words (types §2.5); the schema states all that a body can break. What the runner gives is then the reply, or the problem of why it gave none: `unavailable` where asking again may be answered, and `internal_error` where what the call needs cannot be read back (API §4, local §7). A `take` that waits is counted among the requests held open, and refused with when to ask again where as many are held open as there may be, the runner not asked (API §6).

mod beat;
mod body;
mod settle;
mod take;

use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use output::Refusal;
use requests::problem;
use runner_local::NotAnswered;

pub use beat::{BEAT, answer_beat};
pub use settle::{SETTLE, answer_settle};
pub use take::{TAKE, answer_take};

/// Returns the problem of why the runner gave a `beat` or a `settle` no reply (API §4): `unavailable`, and `internal_error` where what the call needs cannot be read back, which the runner says in its own lines, so nothing more is said of it here.
fn unanswered(not_answered: NotAnswered) -> Response<Full<Bytes>> {
    match not_answered {
        NotAnswered::Unavailable => problem(Refusal::Unavailable),
        NotAnswered::Unreadable => problem(Refusal::InternalError),
    }
}
