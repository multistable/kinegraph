// SPDX-License-Identifier: Apache-2.0
//! The tests of how a worker reaches its server, the twins of the Python package's `test_server*.py`, which call the test server of `aids/desk.rs`, and the beat that they ask of it.

mod calls;
mod desk_judges;
mod reached;
mod read_past;
mod told;

use crate::aids::given::{beat_body, ran};
use kinegraph_sdk::{Answered, Context, Refused, Server};
use runs::BeatReply;

/// Returns what the server answers to one `beat`, on a runtime of its own.
pub(crate) fn beat(at: &Server, hold_seconds: u32) -> Result<Answered<BeatReply>, Refused> {
    ran(at.call(Context::Runs, "beat", &beat_body(), hold_seconds))
}
