// SPDX-License-Identifier: Apache-2.0
//! The schemas of runs' calls `start` and `read`, of the worker's three calls, and of releases' call `deploy`, as their files state them, opened as [`generated`](crate::generated) writes them, so that whatever holds a call's body to its schema holds it to exactly what its file states.

use serde_json::Value;

use super::replies;
use crate::open::opened;

/// Returns the schema of runs' call `start` (API §7.1, starts §1 to §3), as JSON: the one from which `contracts/schemas/start.v1.json` is written, opened, its body under `$defs/Start` as its type gives it and its reply under `$defs/StartReply`, so that whatever holds a body to its schema holds it to exactly what the file states.
///
/// # Examples
///
/// ```
/// use kinegraph_output::start_schema;
///
/// let schema = start_schema();
/// assert_eq!(schema["$defs"]["Start"]["additionalProperties"], false);
/// assert_eq!(schema["$defs"]["Start"]["required"], serde_json::json!(["workflow"]));
/// ```
#[must_use]
pub fn start_schema() -> Value {
    published("contracts/schemas/start.v1.json")
}

/// Returns the schema of runs' call `read` (API §6, §7.1), as JSON: the one from which `contracts/schemas/read.v1.json` is written, opened, its body under `$defs/Read` as its type gives it and its reply under `$defs/ReadReply`, so that whatever holds a body to its schema holds it to exactly what the file states.
///
/// # Examples
///
/// ```
/// use kinegraph_output::read_schema;
///
/// let schema = read_schema();
/// assert_eq!(schema["$defs"]["Read"]["additionalProperties"], false);
/// assert_eq!(schema["$defs"]["Read"]["properties"]["after"]["maximum"], 9_007_199_254_740_991_u64);
/// ```
#[must_use]
pub fn read_schema() -> Value {
    published("contracts/schemas/read.v1.json")
}

/// Returns the schema of the worker's three calls, `take`, `beat` and `settle` (API §7.1, worker §3), as JSON: the one from which `contracts/schemas/worker.v1.json` is written, opened, each body under `$defs` by its call's name as its type gives it, `Take`, `Beat` and `Settle`, and each reply as a worker reads it, so that whatever holds a body to its schema holds it to exactly what the file states.
///
/// # Examples
///
/// ```
/// use kinegraph_output::worker_schema;
///
/// let schema = worker_schema();
/// assert_eq!(schema["$defs"]["Beat"]["additionalProperties"], false);
/// assert_eq!(schema["$defs"]["Take"]["properties"]["max_jobs"]["maximum"], 100);
/// ```
#[must_use]
pub fn worker_schema() -> Value {
    published("contracts/schemas/worker.v1.json")
}

/// Returns the schema of releases' call `deploy` (API §7.2, deployments §2), as JSON: the one from which `contracts/schemas/deploy.v1.json` is written, opened, its body under `$defs/Deploy` as its type gives it, with the two ways of stating a workflow under `$defs/StatedWorkflow`, and its reply under `$defs/DeployReply`, so that whatever holds a body to its schema holds it to exactly what the file states.
///
/// # Examples
///
/// ```
/// use kinegraph_output::deploy_schema;
///
/// let schema = deploy_schema();
/// assert_eq!(schema["$defs"]["Deploy"]["additionalProperties"], false);
/// assert_eq!(schema["$defs"]["Deploy"]["required"], serde_json::json!(["workflows"]));
/// ```
#[must_use]
pub fn deploy_schema() -> Value {
    published("contracts/schemas/deploy.v1.json")
}

/// Returns the schema of the reply whose file is `path`, opened as [`generated`](crate::generated) writes it, as JSON; null where no reply's file is `path`, which each caller here names.
fn published(path: &str) -> Value {
    (replies().into_iter())
        .find(|reply| reply.path == path)
        .and_then(|reply| serde_json::from_str(&opened(&reply.schema, reply.sent)).ok())
        .unwrap_or(Value::Null)
}
