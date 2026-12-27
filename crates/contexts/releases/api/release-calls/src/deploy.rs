// SPDX-License-Identifier: Apache-2.0
//! releases' call `deploy`: `POST /v1/spaces/{space}/releases/deploy`, which needs the permission `deploy` there (API §7.2), and the reply that a deployment is given (deployments §3, §5 to §8).

use access::{Permission, Space};
use deploying::{NotDeployed, deploy};
use graphs::Instant;
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_deployments::KeptDeployments;
use output::{Context, Refusal};
use requests::{Call, InSpace, json, problem};
use serde_json::{Map, Value};

use crate::body;

/// The most bytes of a body of `deploy` and of `plan`: 16,777,216, since each carries a space's documents and their manifests, where every other call takes [`requests::BODY`] (API §1).
pub const DEPLOYMENT_BODY: usize = 16_777_216;

/// The call `deploy`, as releases states it.
pub const DEPLOY: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Releases,
        call: "deploy",
        permission: Permission::Deploy,
    },
    body: DEPLOYMENT_BODY,
};

/// Returns the reply to an admitted `deploy` in `space` with `body`, made by the principal named `made_by` at `made_at`, the server's clock as it took the request: the deployment's `number` and its `changes`, as `deploy` answers it over `kept`, which keeps it whole.
///
/// A body that the call does not take is `malformed`, as the crate's head says. A deployment that a stage refuses is `deployment_refused`, with the refusal whole, its stage and its reasons, as its details; where what keeps the deployments did not serve the call it is `unavailable`; and where what it holds, or what the deployment wrote of a stated object, is not read back as it was kept, a fault of the server's own, `internal_error`, which the server says once at `error`, naming the space and nothing of the body (API §4, deployments §8).
pub async fn answer_deploy(
    space: &Space,
    made_by: &str,
    made_at: Instant,
    body: &Map<String, Value>,
    kept: &impl KeptDeployments,
) -> Response<Full<Bytes>> {
    let body = match body::deploy(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    match deploy(kept, space, &body, made_by, made_at).await {
        Ok(reply) => json(&reply),
        Err(NotDeployed::Refused(refusal)) => problem(Refusal::DeploymentRefused(refusal)),
        Err(NotDeployed::Unavailable) => problem(Refusal::Unavailable),
        Err(NotDeployed::Unreadable) => {
            log::error!(
                "a deployment in the space `{}` was not made: what keeps the deployments, or what the deployment wrote of a stated object, was not read back as it was kept, a fault of the server's own",
                space.as_str()
            );
            problem(Refusal::InternalError)
        }
    }
}
