// SPDX-License-Identifier: Apache-2.0
//! runs' call `start`: `POST /v1/spaces/{space}/runs/start`, which needs the permission `start` there (API §7.1), and the reply that a start by name is given (starts §1 to §3).

use access::{Permission, Space};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_deployments::KeptDeployments;
use kept_runs::KeptRuns;
use output::{Context, Refusal};
use principals::Principal;
use requests::{BODY, Call, InSpace, json, problem};
use runner::{Clock, Runner};
use serde_json::{Map, Value};
use starting::{CheckedGraphs, NotStarted, start};

use crate::body;

/// The call `start`, as runs states it.
pub const START: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Runs,
        call: "start",
        permission: Permission::Start,
    },
    body: BODY,
};

/// Returns the reply to an admitted `start` in `space` of `principal` with `body`: the start's `verdict` and its `run`, as `start` answers it over `kept`, `deployments`, `graphs`, `runner` and `clock`, the principal being who started it.
///
/// A body that the call does not take is `malformed`, as the crate's head says. A start that its judging refuses is `start_refused`, with its step and its violation where it has one; where a port did not serve the call it is `unavailable`, and where what a port holds cannot be read back, `internal_error` (API §4, starts §2).
#[expect(
    clippy::too_many_arguments,
    reason = "each port is its own argument, as the use case takes them, beside the three that the request gives"
)]
pub async fn answer_start(
    principal: &Principal,
    space: &Space,
    body: &Map<String, Value>,
    kept: &impl KeptRuns,
    deployments: &impl KeptDeployments,
    graphs: &CheckedGraphs,
    runner: &impl Runner,
    clock: &impl Clock,
) -> Response<Full<Bytes>> {
    let body = match body::start(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    let started = start(
        kept,
        deployments,
        graphs,
        runner,
        clock,
        space,
        principal.name(),
        &body,
    )
    .await;
    match started {
        Ok(reply) => json(&reply),
        Err(NotStarted::Refused(refusal)) => problem(Refusal::StartRefused(refusal)),
        Err(NotStarted::Unavailable) => problem(Refusal::Unavailable),
        Err(NotStarted::Unreadable) => problem(Refusal::InternalError),
    }
}
