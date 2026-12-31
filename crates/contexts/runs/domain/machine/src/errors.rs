// SPDX-License-Identifier: Apache-2.0
//! The errors that the machine makes, one maker for each, with its sentence and its `details` as errors §3 states them. A sentence is for a person and holds no value taken from a payload (errors §1).

use graphs::{AnotherAttempt, EngineErrorType, Name};
use pointer::Pointer;
use runs::{Error, Failure, Status, Violation};
use serde_json::{Map, Value, json};

/// Returns `nodes`, the ids of nodes in the order given, as the `details` of a run's error hold them (errors §3.3).
fn nodes_details(nodes: &[Name]) -> Map<String, Value> {
    let nodes = nodes
        .iter()
        .map(|node| Value::String(node.0.clone()))
        .collect();
    Map::from_iter([("nodes".to_owned(), Value::Array(nodes))])
}

/// Returns `position`, a JSON Pointer into the document, as the `details` of an error hold it (errors §3.1, §3.3).
fn position_details(position: &Pointer) -> Map<String, Value> {
    Map::from_iter([(
        "position".to_owned(),
        Value::String(position.as_str().to_owned()),
    )])
}

/// Returns the error of a run that stalled: nothing more could happen and a firing was not settled (errors §3.3, law L9). Its `details` hold `nodes`, the ids of the nodes that hold such a firing, pending or running, in the document's order, as `nodes` is given.
pub(crate) fn stalled(nodes: &[Name]) -> Error {
    Error {
        error_type: EngineErrorType::RunStalled.error_type(),
        message: "Nothing more could happen, and a firing was not settled.".to_owned(),
        details: Some(nodes_details(nodes)),
    }
}

/// Returns the error of a run in which a firing failed, or a node that stays open closed on its port `failed`, and nothing answered for it (errors §3.3, foundations §2.3). Its `details` hold `nodes`, the ids of the nodes that hold such a firing, in the document's order, as `nodes` is given.
pub(crate) fn unanswered(nodes: &[Name]) -> Error {
    Error {
        error_type: EngineErrorType::RunUnansweredFailure.error_type(),
        message: "A firing failed, or a node closed on `failed`, and nothing answered for it."
            .to_owned(),
        details: Some(nodes_details(nodes)),
    }
}

/// Returns the error of a run that would complete and whose output could not be worked out (errors §3.3, foundations §2.3). Its `details` hold `position`, a JSON Pointer into the document to the value that could not be worked out.
pub(crate) fn no_output(position: &Pointer) -> Error {
    Error {
        error_type: EngineErrorType::RunNoOutput.error_type(),
        message: "The run would complete, and its output could not be worked out.".to_owned(),
        details: Some(position_details(position)),
    }
}

/// Returns the error of a firing one of whose expressions failed as it ran (errors §3.1, types §2.4). Its `details` hold `position`, a JSON Pointer into the document to the expression. The sentence holds nothing of what `JSONata` says of the failure, which can quote a value (errors §1).
pub(crate) fn expression_failed(position: &Pointer) -> Error {
    Error {
        error_type: EngineErrorType::ExpressionFailed.error_type(),
        message: "An expression of the node failed as it ran.".to_owned(),
        details: Some(position_details(position)),
    }
}

/// Returns the error of a firing that was still running when its run ended (errors §3.1, foundations §2.3). Its `details` hold `status`, the run's, as the run ended.
pub(crate) fn ended(status: Status) -> Error {
    Error {
        error_type: EngineErrorType::RunEnded.error_type(),
        message: "The firing was still running when its run ended.".to_owned(),
        details: Some(Map::from_iter([("status".to_owned(), json!(status))])),
    }
}

/// Returns the error of a firing whose configuration, with its reads resolved, is past a value's bound or does not pass its kind's `config` (errors §3.1, bounds §1, types §2.5). Its `details` are the violation, with `at` counted from the configuration.
pub(crate) fn config_violated(violation: &Violation) -> Error {
    Error {
        error_type: EngineErrorType::ConfigViolated.error_type(),
        message: "The node's configuration does not pass its kind's schema, or a value's bound."
            .to_owned(),
        details: Some(violation.details()),
    }
}

/// Returns the error of an attempt whose result is past a value's bound or does not pass the schema of `main` (errors §3.1, bounds §1, types §2.5). Its `details` are the violation, with `at` counted from the result.
pub(crate) fn result_violated(violation: &Violation) -> Error {
    Error {
        error_type: EngineErrorType::ResultViolated.error_type(),
        message: "The attempt's result does not pass the schema of its port, or a value's bound."
            .to_owned(),
        details: Some(violation.details()),
    }
}

/// Returns the error of a firing whose value for a port does not pass what types §2.5 holds it to (errors §3.1): a value that the engine worked out, a value's bound (bounds §1), which is all that this build holds one to; and the closing emission of a mounted process, the bound, its port's schema and, on `failed`, the errors that its kind states (errors §4). Its `details` are the violation, with `at` counted from the value that is held: a transform's value, a switch's whole emission, or an emission's payload.
pub(crate) fn emission_violated(violation: &Violation) -> Error {
    Error {
        error_type: EngineErrorType::EmissionViolated.error_type(),
        message:
            "A value for the node's port does not pass what the port takes, or a value's bound."
                .to_owned(),
        details: Some(violation.details()),
    }
}

/// Returns the failure of the attempt at the work of a mounted process that settled with nothing while its firing was open (errors §3.1, machine §5.3): its error, `closing.missing`, which has no `details`, and no other attempt, as its row says.
pub(crate) fn closing_missing() -> Failure {
    let engine_type = EngineErrorType::ClosingMissing;
    Failure {
        error: Error {
            error_type: engine_type.error_type(),
            message: "The work of the node ended, and had closed nothing.".to_owned(),
            details: None,
        },
        retryable: (engine_type
            .another_attempt()
            .and_then(AnotherAttempt::retryable))
        .unwrap_or_default(),
        retry_after_seconds: None,
    }
}

/// Returns the error of an attempt whose failure is past a value's bound or does not pass what its kind states (errors §3.1, §4, bounds §1). Its `details` are the violation, with `at` counted from the failure.
pub(crate) fn failure_violated(violation: &Violation) -> Error {
    Error {
        error_type: EngineErrorType::FailureViolated.error_type(),
        message: "The attempt's failure does not pass what its kind states, or a value's bound."
            .to_owned(),
        details: Some(violation.details()),
    }
}
