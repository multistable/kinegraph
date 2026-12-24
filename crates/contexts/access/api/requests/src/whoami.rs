// SPDX-License-Identifier: Apache-2.0
//! access's own call: `POST /v1/access/whoami`, which needs no permission and takes nothing (API §7.4).
//!
//! It names no space, so nothing is judged of it after its credential and its body.

use crate::{BODY, Call, Method, Outside, json, problem};
use deployed_spaces::{DeployedSpaces, NotRead};
use found::Found;
use http_body_util::Full;
use hyper::Response;
use hyper::body::Bytes;
use output::{MalformedDetails, MalformedFound, Refusal};
use pointer::Pointer;
use principals::Principal;
use serde_json::{Map, Value};

/// The call `whoami`, as access states it.
pub const WHOAMI: Call<Outside> = Call {
    route: Outside {
        method: Method::Post,
        path: "/v1/access/whoami",
        permission: None,
    },
    body: BODY,
};

/// Returns the reply to an admitted `whoami` of `principal` with `body`: the principal, and its role in each space that its credential is for, asking `deployed` for the spaces in which something was deployed where the credential is for every space.
///
/// A body that holds a member is `malformed`, at its first member. Where the port does not say the spaces, the request is `unavailable` where what keeps the deployments did not serve the call, and `internal_error` where what it holds of them cannot be read back (API §4).
pub async fn answer_whoami(
    principal: &Principal,
    body: &Map<String, Value>,
    deployed: &impl DeployedSpaces,
) -> Response<Full<Bytes>> {
    if let Some((member, value)) = body.iter().next() {
        return problem(Refusal::Malformed(MalformedDetails {
            at: Pointer::root().key(member),
            expected: "no member".to_owned(),
            found: MalformedFound::Kind(Found::of(value)),
        }));
    }
    match whoami::whoami(principal, deployed).await {
        Ok(answer) => json(&answer),
        Err(NotRead::Unavailable) => problem(Refusal::Unavailable),
        Err(NotRead::Unreadable) => problem(Refusal::InternalError),
    }
}
