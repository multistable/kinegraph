// SPDX-License-Identifier: Apache-2.0
//! releases' call `deploy`, as API §7.2 states it: a call in a space that needs the permission `deploy`, [`DEPLOY`], whose body is read within [`DEPLOYMENT_BODY`], and what answers one that access's judge admitted, [`answer_deploy`], through the use case `deploy` over what keeps the deployments.
//!
//! An admitted body is validated against the definition of `deploy`'s body in its published schema by the one validator, and only then read by its type, by access's reader of a body, so a body that the call does not take is `malformed` with the first violation, in the validator's words (types §2.5): `prune`, `labels` and `evidence` among them, which this build does not take. The schema states all that a body can break before the deployment's stages judge it; a body carries no `protocol` (API §3, step 5). What the use case gives is then the reply, its number and its changes, or the problem of why it gave none: `deployment_refused`, with the refusal whole as its details; `unavailable`, with no `Retry-After`, where what keeps the deployments did not serve the call; and `internal_error` where what it holds, or what the deployment wrote of a stated object, is not read back as it was kept (API §4).

mod body;
mod deploy;

pub use deploy::{DEPLOY, DEPLOYMENT_BODY, answer_deploy};
