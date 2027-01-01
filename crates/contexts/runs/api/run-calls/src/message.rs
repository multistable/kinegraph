// SPDX-License-Identifier: Apache-2.0
//! runs' call `message`: `POST /v1/spaces/{space}/runs/message`, which needs the permission `message` there (API §7.1), and the reply of what the machine made of the message (foundations §2.5).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_runs::KeptRuns;
use output::Context;
use principals::Principal;
use requests::{BODY, Call, InSpace, json, problem};
use runner::Runner;
use serde_json::{Map, Value};
use starting::message;

use crate::body;
use crate::read::refused;

/// The call `message`, as runs states it.
pub const MESSAGE: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Runs,
        call: "message",
        permission: Permission::Message,
    },
    body: BODY,
};

/// Returns the reply to an admitted `message` in `space` of `principal` with `body`: the message's `verdict`, and the `violation` beside `violated`, as `message` answers it over `kept` and `runner`, the principal being who sent it.
///
/// A body that the call does not take is `malformed`, as the crate's head says, and no run is looked up for it: one for a process, which names its `node`, its `tag` and the message's `name`, among them, and one whose payload is past a value's bound (bounds §1). Each verdict is a reply of 200, `run_ended` among them (API §7.1). A run that is not in the space is `not_found`; where what keeps the runs or the runner did not serve the call it is `unavailable`, and where what one of them holds cannot be read back, `internal_error` (API §4). A message that is answered `unavailable` or `internal_error` may have been taken: sent again with its id, it is given the first verdict that applies then, `duplicate` where it was taken and the run has not ended and was not asked to stop, and `run_ended` where it has ended or was asked to stop since (API §8).
pub async fn answer_message(
    principal: &Principal,
    space: &Space,
    body: &Map<String, Value>,
    kept: &impl KeptRuns,
    runner: &impl Runner,
) -> Response<Full<Bytes>> {
    let body = match body::message(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    match message(kept, runner, space, principal.name(), body).await {
        Ok(reply) => json(&reply),
        Err(not_replied) => refused(not_replied),
    }
}
