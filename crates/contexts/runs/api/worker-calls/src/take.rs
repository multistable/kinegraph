// SPDX-License-Identifier: Apache-2.0
//! The worker's call `take`: `POST /v1/spaces/{space}/runs/take`, which needs the permission `work` there (API §7.1), and the reply of the attempts that the worker is handed, held open where its body asks for a wait, and counted among the requests held open (API §6).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use listen::Holds;
use output::{Context, Refusal};
use requests::{BODY, Call, InSpace, RETRY_AFTER_SECONDS, json, problem, unavailable_retry_after};
use runner_local::LocalRunner;
use runs::WaitSeconds;
use serde_json::{Map, Value};

use crate::body;

/// The call `take`, as runs states it.
pub const TAKE: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Runs,
        call: "take",
        permission: Permission::Work,
    },
    body: BODY,
};

/// Returns the reply to an admitted `take` in `space` with `body`: the attempts that `runner` hands the worker, which may be none, at once where one may be, and otherwise once one is, or once the body's `wait_seconds` are up (worker §3).
///
/// A body that the call does not take is `version_unspoken` or `malformed`, as the crate's head says. A `take` whose `wait_seconds` is more than 0 is counted among the requests held open, `holds`, from before the runner is asked until it is answered or dropped. Where as many are held open as there may be, it is refused at once as `unavailable` with `Retry-After: 15`, and the runner is not asked, so nothing is handed out (API §6); one that waits for nothing is counted by nothing. Where the runner gives no reply, it is `unavailable`, with no `Retry-After` (API §4).
pub async fn answer_take(
    space: &Space,
    body: &Map<String, Value>,
    runner: &LocalRunner,
    holds: &Holds,
) -> Response<Full<Bytes>> {
    let body = match body::take(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    let wait = body.wait_seconds.unwrap_or(WaitSeconds::ZERO);
    let counted = (!wait.duration().is_zero()).then(|| holds.hold());
    if let Some(None) = counted {
        return unavailable_retry_after(RETRY_AFTER_SECONDS);
    }
    let taken = runner.take(space, &body).await;
    drop(counted);
    match taken {
        Ok(reply) => json(&reply),
        Err(_) => problem(Refusal::Unavailable),
    }
}
