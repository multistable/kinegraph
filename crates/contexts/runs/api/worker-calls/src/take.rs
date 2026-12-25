// SPDX-License-Identifier: Apache-2.0
//! The worker's call `take`: `POST /v1/spaces/{space}/runs/take`, which needs the permission `work` there (API §7.1), and the reply of the attempts that the worker is handed, held open where its body asks for a wait, and counted among the requests held open (API §6).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use listen::{HeldOpen, Holds};
use output::{Context, Refusal};
use requests::{BODY, Call, InSpace, RETRY_AFTER_SECONDS, json, problem, unavailable_retry_after};
use runner_local::LocalRunner;
use runs::{Take, WaitSeconds};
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
/// A body that the call does not take is `version_unspoken` or `malformed`, as the crate's head says. A `take` whose `wait_seconds` is more than 0 is counted among the requests held open, `holds`, from before the runner is asked until it is answered or dropped. Where as many are held open as there may be, it is refused at once as `unavailable` with `Retry-After: 15`, and the runner is not asked, so nothing is handed out (API §6): the body is read and counted by a function that is not given the runner, and the runner is asked only with what the count gave; one that waits for nothing is counted by nothing. Where the runner gives no reply, it is `unavailable`, with no `Retry-After` (API §4).
pub async fn answer_take(
    space: &Space,
    body: &Map<String, Value>,
    runner: &LocalRunner,
    holds: &Holds,
) -> Response<Full<Bytes>> {
    match counted(body, holds) {
        Ok((body, held)) => taken(space, &body, runner, held).await,
        Err(Uncounted::Refused(refusal)) => problem(refusal),
        Err(Uncounted::Full) => unavailable_retry_after(RETRY_AFTER_SECONDS),
    }
}

/// Why a `take` is not counted, and so not asked of the runner.
enum Uncounted {
    /// Its body is not one that the call takes.
    Refused(Refusal),
    /// As many requests are held open as there may be.
    Full,
}

/// Returns the `take` that `body` holds, read, with its place among the requests held open, `holds`, where it waits a second or more, and none where it waits for nothing.
///
/// It is not given the runner, and the read body comes out of it only with what the count gave, so no runner is asked of a `take` before it is counted.
///
/// # Errors
///
/// [`Uncounted::Refused`] where the call does not take the body, and [`Uncounted::Full`] where as many requests are held open as there may be.
fn counted<'h>(
    body: &Map<String, Value>,
    holds: &'h Holds,
) -> Result<(Take, Option<HeldOpen<'h>>), Uncounted> {
    let body = body::take(body).map_err(Uncounted::Refused)?;
    let wait = body.wait_seconds.unwrap_or(WaitSeconds::ZERO);
    if wait.duration().is_zero() {
        return Ok((body, None));
    }
    match holds.hold() {
        Some(held) => Ok((body, Some(held))),
        None => Err(Uncounted::Full),
    }
}

/// Returns the reply to `body`, a `take` in `space` that [`counted`] let through, as `runner` answers it: `held`, its place among the requests held open that the count gave, is kept until the runner answers.
async fn taken(
    space: &Space,
    body: &Take,
    runner: &LocalRunner,
    held: Option<HeldOpen<'_>>,
) -> Response<Full<Bytes>> {
    let taken = runner.take(space, body).await;
    drop(held);
    match taken {
        Ok(reply) => json(&reply),
        Err(_) => problem(Refusal::Unavailable),
    }
}
