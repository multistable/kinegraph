// SPDX-License-Identifier: Apache-2.0
//! The schemas of runs' calls `start`, `read` and `message`, of the worker's three calls, and of releases' calls `deploy`, `plan` and `deployment`: the types from which [`generated`](crate::generated) writes their files, with the definitions of each that a client sends, and each file's schema as it states it, opened as `generated` writes it, so that whatever holds a call's body to its schema holds it to exactly what its file states.

use std::borrow::Cow;

use releases::{Deploy, DeployReply, Deployment, DeploymentBody, PlanReply};
use runs::{
    Beat, BeatReplyRead, MessageBody, MessageReply, Read, ReadReply, SecretNotFound, Settle,
    SettleReplyRead, Start, StartReply, Take, TakeReply, Violation,
};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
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

/// Returns the schema of runs' call `message` (API §7.1), as JSON: the one from which `contracts/schemas/message.v1.json` is written, opened, its body under `$defs/MessageBody` as its type gives it and its reply under `$defs/MessageReply`, so that whatever holds a body to its schema holds it to exactly what the file states.
///
/// # Examples
///
/// ```
/// use kinegraph_output::message_schema;
///
/// let schema = message_schema();
/// assert_eq!(schema["$defs"]["MessageBody"]["additionalProperties"], false);
/// assert_eq!(schema["$defs"]["MessageBody"]["properties"]["id"]["maxLength"], 128);
/// ```
#[must_use]
pub fn message_schema() -> Value {
    published("contracts/schemas/message.v1.json")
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

/// Returns the schema of releases' call `plan` (API §7.2, deployments §6), as JSON: the one from which `contracts/schemas/plan.v1.json` is written, opened, its body under `$defs/Deploy`, the body of `deploy`, which is what a deployment is given, with the two ways of stating a workflow under `$defs/StatedWorkflow`, and its reply under `$defs/PlanReply`, so that whatever holds a body to its schema holds it to exactly what the file states.
///
/// # Examples
///
/// ```
/// use kinegraph_output::plan_schema;
///
/// let schema = plan_schema();
/// assert_eq!(schema["$defs"]["Deploy"]["additionalProperties"], false);
/// assert_eq!(schema["$defs"]["PlanReply"]["anyOf"].as_array().map(Vec::len), Some(2));
/// ```
#[must_use]
pub fn plan_schema() -> Value {
    published("contracts/schemas/plan.v1.json")
}

/// Returns the schema of releases' call `deployment` (API §7.2), as JSON: the one from which `contracts/schemas/deployment.v1.json` is written, opened, its body under `$defs/DeploymentBody` as its type gives it and its reply under `$defs/Deployment`, so that whatever holds a body to its schema holds it to exactly what the file states.
///
/// # Examples
///
/// ```
/// use kinegraph_output::deployment_schema;
///
/// let schema = deployment_schema();
/// assert_eq!(schema["$defs"]["DeploymentBody"]["additionalProperties"], false);
/// assert_eq!(schema["$defs"]["DeploymentBody"]["required"], serde_json::json!(["number"]));
/// ```
#[must_use]
pub fn deployment_schema() -> Value {
    published("contracts/schemas/deployment.v1.json")
}

/// Returns the schema of the reply whose file is `path`, opened as [`generated`](crate::generated) writes it, as JSON; null where no reply's file is `path`, which each caller here names.
fn published(path: &str) -> Value {
    (replies().into_iter())
        .find(|reply| reply.path == path)
        .and_then(|reply| serde_json::from_str(&opened(&reply.schema, reply.sent)).ok())
        .unwrap_or(Value::Null)
}

/// The definitions of `deploy`'s file that a client sends, which stay as they are: the body, and the two ways in which it states a workflow.
pub(super) const DEPLOY_SENT: &[&str] = &["Deploy", "StatedWorkflow"];

/// The definitions of `plan`'s file that a client sends, which stay as they are: the body, which is `deploy`'s, and the two ways in which it states a workflow.
pub(super) const PLAN_SENT: &[&str] = &["Deploy", "StatedWorkflow"];

/// The definitions of `deployment`'s file that a client sends, which stay as they are: the body.
pub(super) const DEPLOYMENT_SENT: &[&str] = &["DeploymentBody"];

/// The definitions of the worker's file that a worker sends, which stay as they are: the three bodies, each with the objects that only they hold, and the details that a library writes as a failure's, which the engine judges (errors §3.1, §4).
pub(super) const WORKER_SENT: &[&str] = &[
    "Take",
    "KindAndVersion",
    "Beat",
    "Settle",
    "SettleResult",
    "SettleFailure",
    "Failure",
    "SecretNotFound",
    "Violation",
];

/// The worker's three calls, which one file states: the body of each and its reply, each under `$defs`, where a reader takes the one that it reads or writes. Each reply is stated as a worker reads it, through the types of what it reads. The details of `secret.not_found` and of `given.violated`, a violation, which a worker's library writes as a failure's, stand under `$defs` too, and in no call.
pub(super) struct WorkerCalls;

impl JsonSchema for WorkerCalls {
    fn schema_name() -> Cow<'static, str> {
        "WorkerCalls".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let calls = json_schema!({
            "description": "What a worker and the engine say to each other in the worker's three calls, `take`, `beat` and `settle` (worker §3, API §7.1): the body of each and its reply, each under `$defs`. A body or a reply is judged by the definition of its own; any of them passes this one. A reply is read past a member that the worker does not know (API §9), and takes a word that a later build adds to a set, and a later case of what `settle` answers (versions §2); a body holds no member that its call does not take (API §1). Under `$defs` too, and in no call, stand the details of `secret.not_found` and of `given.violated`, a violation (errors §3.1), which a worker's library writes as a failure's `details`, each exact.",
            "anyOf": [
                generator.subschema_for::<Take>(),
                generator.subschema_for::<TakeReply>(),
                generator.subschema_for::<Beat>(),
                generator.subschema_for::<BeatReplyRead>(),
                generator.subschema_for::<Settle>(),
                generator.subschema_for::<SettleReplyRead>(),
            ],
        });
        // Stated under `$defs` alone, after the calls: a failure's details are no call's body, so the root does not take them.
        let _ = generator.subschema_for::<SecretNotFound>();
        let _ = generator.subschema_for::<Violation>();
        calls
    }
}

/// The call `start` of runs (API §7.1), which one file states: its body and its reply, each under `$defs`, where a reader takes the one that it reads or writes.
pub(super) struct StartCall;

impl JsonSchema for StartCall {
    fn schema_name() -> Cow<'static, str> {
        "StartCall".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The call `start` of runs (API §7.1, starts §1 to §3): its body, `Start`, and its reply, `StartReply`, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one.",
            "anyOf": [
                generator.subschema_for::<Start>(),
                generator.subschema_for::<StartReply>(),
            ],
        })
    }
}

/// The call `deploy` of releases (API §7.2), which one file states, as `start`'s file states that call: its body and its reply, each under `$defs`, where a reader takes the one that it reads or writes. Its refusal, `deployment_refused`, stands under the problem's file.
pub(super) struct DeployCall;

impl JsonSchema for DeployCall {
    fn schema_name() -> Cow<'static, str> {
        "DeployCall".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The call `deploy` of releases (API §7.2; deployments §2, §5 to §7): its body, `Deploy`, and its reply, `DeployReply`, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one. A body holds no member that the call does not take (API §1); a reply's object takes a member that it does not state, which a client reads past (API §9). The refusal of a deployment, `deployment_refused`, is a problem's (`problem.v1.json`).",
            "anyOf": [
                generator.subschema_for::<Deploy>(),
                generator.subschema_for::<DeployReply>(),
            ],
        })
    }
}

/// The call `plan` of releases (API §7.2), which one file states, as `deploy`'s file states that call: its body, which is `deploy`'s, and its reply, each under `$defs`, where a reader takes the one that it reads or writes.
pub(super) struct PlanCall;

impl JsonSchema for PlanCall {
    fn schema_name() -> Cow<'static, str> {
        "PlanCall".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The call `plan` of releases (API §7.2; deployments §6): its body, `Deploy`, which is what a deployment is given, as `deploy` takes it, and its reply, `PlanReply`, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one. A body holds no member that the call does not take (API §1). A reply holds `changes`, those that the deployment would make, or `refusal`, the one that it would get, written as `deployment_refused`'s details are (`problem.v1.json`), and is told apart by which it holds.",
            "anyOf": [
                generator.subschema_for::<Deploy>(),
                generator.subschema_for::<PlanReply>(),
            ],
        })
    }
}

/// The call `deployment` of releases (API §7.2), which one file states: its body and its reply, each under `$defs`, where a reader takes the one that it reads or writes.
pub(super) struct DeploymentCall;

impl JsonSchema for DeploymentCall {
    fn schema_name() -> Cow<'static, str> {
        "DeploymentCall".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The call `deployment` of releases (API §7.2; deployments §5, §7): its body, `DeploymentBody`, and its reply, `Deployment`, the deployment whole, with its evidence, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one. A body holds no member that the call does not take (API §1); a reply's object takes a member that it does not state, which a client reads past (API §9).",
            "anyOf": [
                generator.subschema_for::<DeploymentBody>(),
                generator.subschema_for::<Deployment>(),
            ],
        })
    }
}

/// The call `read` of runs (API §7.1), which one file states: its body and its reply, each under `$defs`, where a reader takes the one that it reads or writes.
pub(super) struct ReadCall;

impl JsonSchema for ReadCall {
    fn schema_name() -> Cow<'static, str> {
        "ReadCall".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The call `read` of runs (API §6, §7.1): its body, `Read`, and its reply, `ReadReply`, the record or an update, with the parts of a record as `record.v1.json` states them, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one. A reply's object takes a member that it does not state, which a client reads past (API §9).",
            "anyOf": [
                generator.subschema_for::<Read>(),
                generator.subschema_for::<ReadReply>(),
            ],
        })
    }
}

/// The call `message` of runs (API §7.1), which one file states: its body and its reply, each under `$defs`, where a reader takes the one that it reads or writes.
pub(super) struct MessageCall;

impl JsonSchema for MessageCall {
    fn schema_name() -> Cow<'static, str> {
        "MessageCall".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The call `message` of runs (API §7.1, foundations §2.5): its body, `MessageBody`, a message for a receive of the run, and its reply, `MessageReply`, the verdict with the violation beside `violated`, each under `$defs`. A body or a reply is judged by the definition of its own; either passes this one. A body holds no member that the call does not take (API §1); a reply's object takes a member that it does not state, which a client reads past (API §9).",
            "anyOf": [
                generator.subschema_for::<MessageBody>(),
                generator.subschema_for::<MessageReply>(),
            ],
        })
    }
}
