// SPDX-License-Identifier: Apache-2.0
//! `deployment`: one deployment of a space, asked by its number and answered whole, with its evidence (API §7.2, deployments §5, §7).
//!
//! A deployment is written with its number; `made_by`, the name of the principal that made it; `made_at`, the server's clock as it took the request; `prune`; `labels`, where it has any; `evidence`, where it was given one, an empty object among them; and its changes, in the order of their workflows' names. The body is read as a server reads it, from an object alone: a member that the call does not take is refused, and `number` is read as the whole number that it is where it is written with a zero fraction (types §2.6). Its schema states its bounds, 1 to 4,294,967,295, the most of a published number held in 32 bits (types §2.6), and its type reads every body that the schema passes.

use std::num::NonZeroU32;

use graphs::Instant;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Change, Labels};

/// The body of `deployment`: the number of the deployment that is asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(deny_unknown_fields)]
pub struct DeploymentBody {
    /// The deployment's number in its space, from 1 (deployments §7). One that names no deployment of the space is `not_found` (API §3).
    #[serde(deserialize_with = "number::read_whole")]
    pub number: NonZeroU32,
}

/// A deployment that was made, as it is kept and read back whole (API §7.2, deployments §5): what `deployment` answers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Deployment {
    /// The deployment's number in its space: the deployments of a space are numbered in the order in which they were made, from 1 and with no gap (deployments §7).
    pub number: NonZeroU32,
    /// The name of the principal that made it (principals §2).
    pub made_by: String,
    /// When it was made: the server's clock as it took the request (deployments §5), an instant as types §2.6 writes one.
    pub made_at: Instant,
    /// Whether it pruned (deployments §2).
    pub prune: bool,
    /// Its labels, as they were given (deployments §2). Left out where it has none.
    #[serde(default, skip_serializing_if = "Labels::is_empty")]
    pub labels: Labels,
    /// Its evidence, the value that it was given (deployments §2). Left out where none was given; an empty object that was given is written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Map<String, Value>>,
    /// The changes that it made, in the order of their workflows' names (deployments §7). A deployment that changed nothing has none.
    pub changes: Vec<Change>,
}
