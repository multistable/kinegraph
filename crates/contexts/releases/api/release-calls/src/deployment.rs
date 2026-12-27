// SPDX-License-Identifier: Apache-2.0
//! releases' call `deployment`: `POST /v1/spaces/{space}/releases/deployment`, which needs the permission `read` there (API §7.2), and the reply of one deployment, whole, with its evidence (deployments §5).

use access::{Permission, Space};
use deploying::{NotAnswered, deployment};
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use kept_deployments::KeptDeployments;
use output::{Context, Refusal};
use requests::{BODY, Call, InSpace, json, problem};
use serde_json::{Map, Value};

use crate::body;

/// The call `deployment`, as releases states it.
pub const DEPLOYMENT: Call<InSpace> = Call {
    route: InSpace {
        context: Context::Releases,
        call: "deployment",
        permission: Permission::Read,
    },
    body: BODY,
};

/// Returns the reply to an admitted `deployment` in `space` with `body`: the deployment of its `number`, as `deployment` answers it over `kept`.
///
/// A body that the call does not take is `malformed`, as the crate's head says. A number under which the space kept no deployment is `not_found`, as is one kept by a build before deployments were kept whole; where what keeps the deployments did not serve the call it is `unavailable`; and where what it holds is not read back as it was kept, a fault of the server's own, `internal_error`, which the server says once at `error`, naming the space (API §4).
pub async fn answer_deployment(
    space: &Space,
    body: &Map<String, Value>,
    kept: &impl KeptDeployments,
) -> Response<Full<Bytes>> {
    let body = match body::deployment(body) {
        Ok(body) => body,
        Err(refusal) => return problem(refusal),
    };
    match deployment(kept, space, &body).await {
        Ok(deployment) => json(&deployment),
        Err(NotAnswered::NotFound) => problem(Refusal::NotFound),
        Err(NotAnswered::Unavailable) => problem(Refusal::Unavailable),
        Err(NotAnswered::Unreadable) => {
            log::error!(
                "a deployment of the space `{}` was not read back: what keeps the deployments is not read back as it was kept, a fault of the server's own",
                space.as_str()
            );
            problem(Refusal::InternalError)
        }
    }
}
