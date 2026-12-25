// SPDX-License-Identifier: Apache-2.0
//! The worker's call `beat`: `POST /v1/spaces/{space}/runs/beat`, which needs the permission `work` there (API §7.1), and the reply of whether the worker goes on with the attempt (worker §3, §4).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use output::Context;
use requests::{BODY, Call, InSpace, json, problem};
use runner_local::LocalRunner;
use serde_json::{Map, Value};

use crate::body;

/// The call `beat`, as runs states it.
pub const BEAT: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Runs,
        call: "beat",
        permission: Permission::Work,
    },
    body: BODY,
};

/// Returns the reply to an admitted `beat` in `space` with `body`: its verdict, `go_on`, `stop` or `unknown`, as `runner` answers it.
///
/// A body that the call does not take is `version_unspoken` or `malformed`, as the crate's head says. Where the runner gives no reply, the call is `unavailable` where asking again may be answered, and `internal_error` where what it needs of the attempt cannot be read back (API §4), which the runner says already, so nothing more is said of it here.
pub async fn answer_beat(
    space: &Space,
    body: &Map<String, Value>,
    runner: &LocalRunner,
) -> Response<Full<Bytes>> {
    let body = match body::beat(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    match runner.beat(space, &body).await {
        Ok(reply) => json(&reply),
        Err(not_answered) => crate::unanswered(not_answered),
    }
}
