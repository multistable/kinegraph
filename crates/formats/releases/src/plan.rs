// SPDX-License-Identifier: Apache-2.0
//! `plan`: what a deployment would change, shown before it is made (deployments §6, API §7.2).
//!
//! A plan is given what a deployment is given, so its body is [`Deploy`](crate::Deploy), the one type of both, and it is read as that body is. It is answered with the changes that the deployment would make, or with the refusal that it would get: a plan that holds a refusal is answered with status 200, since the plan was made and says what the deployment would be told (API §7.2).

use schemars::JsonSchema;
use serde::Serialize;

use crate::{Change, Refusal};

/// What `plan` answers: the changes that the deployment given the same would make, or the refusal that it would get (deployments §6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(deny_unknown_fields)]
pub enum PlanReply {
    /// The deployment would be made, with these changes.
    Changes {
        /// The changes that it would make, in the order of their workflows' names (deployments §7). A deployment that would change nothing makes none.
        changes: Vec<Change>,
    },
    /// The deployment would be refused, with this refusal, as `deployment_refused` writes it (deployments §8).
    Refusal {
        /// The refusal: the stage that would refuse it, and every reason that the stage would find.
        refusal: Refusal,
    },
}
