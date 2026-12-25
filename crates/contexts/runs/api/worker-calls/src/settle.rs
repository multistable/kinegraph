// SPDX-License-Identifier: Apache-2.0
//! The worker's call `settle`: `POST /v1/spaces/{space}/runs/settle`, which needs the permission `work` there (API §7.1), and the reply of what became of the settlement (worker §3).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use output::Context;
use requests::{BODY, Call, InSpace, json, problem};
use runner_local::LocalRunner;
use serde_json::{Map, Value};

use crate::body;

/// The call `settle`, as runs states it.
pub const SETTLE: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Runs,
        call: "settle",
        permission: Permission::Work,
    },
    body: BODY,
};

/// Returns the reply to an admitted `settle` in `space` with `body`: its verdict, `accepted`, `ended`, `unknown` or `violated` with its violation beside it, as `runner` answers it once the machine has judged the settlement.
///
/// A body that the call does not take is `version_unspoken` or `malformed`, as the crate's head says. Where the runner gives no reply, the call is `unavailable` where asking again may be answered, and `internal_error` where what it needs of the attempt or of its run cannot be read back, or that run is set aside (API §4, local §7), which the runner says already, so nothing more is said of it here.
pub async fn answer_settle(
    space: &Space,
    body: &Map<String, Value>,
    runner: &LocalRunner,
) -> Response<Full<Bytes>> {
    let body = match body::settle(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    match runner.settle(space, &body).await {
        Ok(reply) => json(&reply),
        Err(not_answered) => crate::unanswered(not_answered),
    }
}
