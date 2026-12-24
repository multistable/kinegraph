// SPDX-License-Identifier: Apache-2.0
//! runs' call `read`: `POST /v1/spaces/{space}/runs/read`, which needs the permission `read` there (API §7.1), and the reply of a run's record or of an update, held where its body asks for a wait (API §6).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_runs::KeptRuns;
use listen::Holds;
use output::{Context, Refusal};
use requests::{BODY, Call, InSpace, json, problem, unavailable_retry_after};
use runner::Clock;
use serde_json::value::RawValue;
use serde_json::{Map, Value};
use starting::{NotReplied, Waiters, read};

use crate::body;

/// The call `read`, as runs states it.
pub const READ: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Runs,
        call: "read",
        permission: Permission::Read,
    },
    body: BODY,
};

/// How long a held request that finds no place free is told to wait before it asks again, in seconds (API §6).
const RETRY_AFTER_SECONDS: u32 = 15;

/// Returns the reply to an admitted `read` in `space` with `body`: the record, or the update after `after`, as `read` answers it over `kept`, `waiters` and `clock`, written as the bytes that it gives.
///
/// A body that the call does not take is `malformed`, as the crate's head says. A `read` whose `wait_seconds` is more than 0 holds one place of `holds` from then until it is answered or dropped; where none is free it is refused at once as `unavailable`, with `Retry-After: 15`, and nothing of it is done (API §6). A run that is not in the space is `not_found`; where what keeps the runs did not serve the call it is `unavailable`, and where what it holds cannot be read back, or its reply is not JSON, `internal_error` (API §4).
pub async fn answer_read(
    space: &Space,
    body: &Map<String, Value>,
    kept: &impl KeptRuns,
    waiters: &Waiters,
    clock: &impl Clock,
    holds: &Holds,
) -> Response<Full<Bytes>> {
    let body = match body::read(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    let waits = body.wait_seconds.is_some_and(|wait| wait.seconds() > 0);
    let held = match waits.then(|| holds.hold()) {
        None => None,
        Some(Some(held)) => Some(held),
        Some(None) => return unavailable_retry_after(RETRY_AFTER_SECONDS),
    };
    let replied = read(kept, waiters, clock, space, &body).await;
    drop(held);
    match replied {
        Ok(text) => match RawValue::from_string(text) {
            Ok(reply) => json(&reply),
            Err(_) => {
                log::error!("a reply of `read` that the use case wrote is not JSON");
                problem(Refusal::InternalError)
            }
        },
        Err(NotReplied::NotFound) => problem(Refusal::NotFound),
        Err(NotReplied::Unavailable) => problem(Refusal::Unavailable),
        Err(NotReplied::Unreadable) => problem(Refusal::InternalError),
    }
}
