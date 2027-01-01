// SPDX-License-Identifier: Apache-2.0
//! runs' call `message`: `POST /v1/spaces/{space}/runs/message`, which needs the permission `message` there (API §7.1), and the reply of what the machine made of the message (foundations §2.5).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_deployments::KeptDeployments;
use kept_runs::KeptRuns;
use output::Context;
use principals::Principal;
use requests::{BODY, Call, InSpace, json, problem};
use runner::Runner;
use serde_json::{Map, Value};
use starting::{CheckedGraphs, message};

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

/// Returns the reply to an admitted `message` in `space` of `principal` with `body`: the message's `verdict`, and the `violation` beside `violated`, as `message` answers it over `kept`, `deployments`, `graphs` and `runner`, the principal being who sent it.
///
/// A body that the call does not take is `malformed`, as the crate's head says: one for a process, which names its `node`, its `tag` and the message's `name`, among them. Each verdict is a reply of 200, `run_ended` among them (API §7.1). A run that is not in the space is `not_found`; where what keeps the runs or the runner did not serve the call it is `unavailable`, and where what one of them holds cannot be read back, `internal_error` (API §4). A message that is answered `unavailable` or `internal_error` may have been taken: sent again with its id, it is answered `duplicate` where it was (API §8).
pub async fn answer_message(
    principal: &Principal,
    space: &Space,
    body: &Map<String, Value>,
    kept: &impl KeptRuns,
    deployments: &impl KeptDeployments,
    graphs: &CheckedGraphs,
    runner: &impl Runner,
) -> Response<Full<Bytes>> {
    let body = match body::message(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    let sender = principal.name();
    match message(kept, deployments, graphs, runner, space, sender, body).await {
        Ok(reply) => json(&reply),
        Err(not_replied) => refused(not_replied),
    }
}
