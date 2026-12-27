// SPDX-License-Identifier: Apache-2.0
//! releases' call `plan`: `POST /v1/spaces/{space}/releases/plan`, which needs the permission `plan` there (API §7.2), and the reply that a plan is given: the changes that its deployment would make, or the refusal that it would get, with status 200 either way (deployments §6).

use access::{Permission, Space};
use deploying::{NotPlanned, plan};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_deployments::KeptDeployments;
use output::{Context, Refusal};
use requests::{Call, InSpace, json, problem};
use serde_json::{Map, Value};

use crate::{DEPLOYMENT_BODY, body};

/// The call `plan`, as releases states it: its body is what a deployment is given, within the bound of `deploy`'s.
pub const PLAN: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Releases,
        call: "plan",
        permission: Permission::Plan,
    },
    body: DEPLOYMENT_BODY,
};

/// Returns the reply to an admitted `plan` in `space` with `body`: `changes`, those that the deployment given the same would make, or `refusal`, the one that it would get, as `plan` answers it over `kept`, which keeps nothing of it.
///
/// A body that the call does not take is `malformed`, as `deploy`'s is. A refusal is answered with status 200 and the refusal whole, its stage and its reasons, as `refusal`: the plan was made, and says what the deployment would be told (API §7.2). Where what keeps the deployments did not serve the call it is `unavailable`; and where what it holds, or what the plan wrote of a stated object, is not read back as it was kept, a fault of the server's own, `internal_error`, which the server says once at `error`, naming the space and nothing of the body (API §4).
pub async fn answer_plan(
    space: &Space,
    body: &Map<String, Value>,
    kept: &impl KeptDeployments,
) -> Response<Full<Bytes>> {
    let body = match body::plan(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    match plan(kept, space, &body).await {
        Ok(reply) => json(&reply),
        Err(NotPlanned::Unavailable) => problem(Refusal::Unavailable),
        Err(NotPlanned::Unreadable) => {
            log::error!(
                "a plan in the space `{}` was not made: what keeps the deployments, or what the plan wrote of a stated object, was not read back as it was kept, a fault of the server's own",
                space.as_str()
            );
            problem(Refusal::InternalError)
        }
    }
}
