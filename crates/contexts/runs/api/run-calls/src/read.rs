// SPDX-License-Identifier: Apache-2.0
//! runs' call `read`: `POST /v1/spaces/{space}/runs/read`, which needs the permission `read` there (API §7.1), and the reply of a run's record or of an update, held open where its body asks for a wait, and counted among the requests held open (API §6).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_runs::KeptRuns;
use listen::Holds;
use output::{Context, Refusal};
use requests::{BODY, Call, InSpace, json, problem, unavailable_retry_after};
use runner::Clock;
use runs::{Read, WaitSeconds};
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

/// How long a request that would be held open past as many as there may be is told to wait before it asks again, in seconds (API §6).
const RETRY_AFTER_SECONDS: u32 = 15;

/// Returns the reply to an admitted `read` in `space` with `body`: the record, or the update after `after`, as `read` answers it over `kept`, `waiters` and `clock`, written as the bytes that it gives.
///
/// A body that the call does not take is `malformed`, as the crate's head says. A `read` whose `wait_seconds` is more than 0 is counted among the requests held open, `holds`, from then until it is answered or dropped. It is judged as every request is (API §3) before it is refused for their number: where as many are held open as there may be, its run is read once with no wait, and the request is answered what that read refuses, or, where it finds the run, refused at once as `unavailable` with `Retry-After: 15`, nothing of it waited for (API §6). A run that is not in the space is `not_found`; where what keeps the runs did not serve the call it is `unavailable`, and where what it holds cannot be read back, or its reply is not JSON, `internal_error` (API §4).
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
    let wait = body.wait_seconds.unwrap_or(WaitSeconds::ZERO);
    let waits = !wait.duration().is_zero();
    let counted = waits.then(|| holds.hold());
    if let Some(None) = counted {
        let judged = Read {
            wait_seconds: None,
            ..body
        };
        return match read(kept, waiters, clock, space, &judged).await {
            Ok(_) => unavailable_retry_after(RETRY_AFTER_SECONDS),
            Err(not_replied) => refused(not_replied),
        };
    }
    let replied = read(kept, waiters, clock, space, &body).await;
    drop(counted);
    match replied {
        Ok(text) => {
            let Ok(reply) = RawValue::from_string(text) else {
                log::error!("a reply of `read` that the use case wrote is not JSON");
                return problem(Refusal::InternalError);
            };
            json(&reply)
        }
        Err(not_replied) => refused(not_replied),
    }
}

/// Returns the problem of what the use case did not reply (API §4).
fn refused(not_replied: NotReplied) -> Response<Full<Bytes>> {
    match not_replied {
        NotReplied::NotFound => problem(Refusal::NotFound),
        NotReplied::Unavailable => problem(Refusal::Unavailable),
        NotReplied::Unreadable => problem(Refusal::InternalError),
    }
}
