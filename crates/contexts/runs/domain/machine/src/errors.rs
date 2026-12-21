// SPDX-License-Identifier: Apache-2.0
//! The errors that the machine makes, one maker for each, with its sentence and its `details` as errors §3 states them. A sentence is for a person and holds no value taken from a payload (errors §1).

use graphs::{EngineErrorType, Name};
use runs::{Error, Status};
use serde_json::{Map, Value, json};

/// Returns the error of a run that stalled: nothing more could happen and a firing was not settled (errors §3.3, law L9). Its `details` hold `nodes`, the ids of the nodes that hold such a firing, pending or running, in the document's order, as `nodes` is given.
pub(crate) fn stalled(nodes: &[Name]) -> Error {
    let nodes = nodes
        .iter()
        .map(|node| Value::String(node.0.clone()))
        .collect();
    Error {
        error_type: EngineErrorType::RunStalled.error_type(),
        message: "Nothing more could happen, and a firing was not settled.".to_owned(),
        details: Some(Map::from_iter([("nodes".to_owned(), Value::Array(nodes))])),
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
