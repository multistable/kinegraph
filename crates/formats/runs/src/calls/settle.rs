// SPDX-License-Identifier: Apache-2.0
//! `settle`: a worker says how an attempt ended, with a result or a failure, and is told what became of it (worker §3).

use std::borrow::Cow;
use std::num::NonZeroU32;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Serialize, Serializer};
use serde_json::Value;

use graphs::One;

use crate::{Failure, Violation};

/// The body of `settle`.
#[derive(Clone, Debug, PartialEq)]
pub struct Settle {
    /// The job's key, as the worker was handed it.
    pub key: String,
    /// The attempt's number, as the worker was handed it.
    pub attempt: NonZeroU32,
    /// How the attempt ended.
    pub settlement: Settlement,
}

/// How an attempt ended, as its worker says.
#[derive(Clone, Debug, PartialEq)]
pub enum Settlement {
    /// The work succeeded. Of an effect, the result is the payload that its node emits on `main`.
    Result(Value),
    /// The work did not succeed.
    Failure(Failure),
}

/// What `settle` answers: what became of the settlement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettleReply {
    /// The attempt is settled as the worker said.
    Accepted,
    /// The attempt had ended before the settlement arrived, and the settlement changes nothing.
    Ended,
    /// The engine never handed the attempt out, and the settlement changes nothing.
    Unknown,
    /// What was settled did not pass, and the attempt failed with `result.violated` or `failure.violated`.
    Violated(Violation),
}

/// The body of `settle`: an attempt, and exactly one of a result and a failure.
#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Settle")]
enum WrittenSettle<'a> {
    /// An attempt whose work succeeded.
    Result(SettleResult<'a>),
    /// An attempt whose work did not succeed.
    Failure(SettleFailure<'a>),
}

/// The body of `settle` for an attempt whose work succeeded.
#[derive(Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
struct SettleResult<'a> {
    /// The protocol's version, which is `1`.
    protocol: One,
    /// The job's key, as the worker was handed it.
    key: &'a str,
    /// The attempt's number, as the worker was handed it.
    attempt: NonZeroU32,
    /// What the work gave. Of an effect, the payload that its node emits on `main`.
    result: &'a Value,
}

/// The body of `settle` for an attempt whose work did not succeed.
#[derive(Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
struct SettleFailure<'a> {
    /// The protocol's version, which is `1`.
    protocol: One,
    /// The job's key, as the worker was handed it.
    key: &'a str,
    /// The attempt's number, as the worker was handed it.
    attempt: NonZeroU32,
    /// Why the work did not succeed.
    failure: &'a Failure,
}

/// What `settle` answers.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "SettleReply")]
#[schemars(extend(
    "if" = {"properties": {"verdict": {"const": "violated"}}},
    "then" = {"required": ["violation"]},
    "else" = {"not": {"required": ["violation"]}},
))]
struct WrittenReply<'a> {
    /// What became of the settlement.
    verdict: SettleVerdict,
    /// Why what was settled did not pass, beside `violated` alone.
    #[serde(skip_serializing_if = "Option::is_none")]
    violation: Option<&'a Violation>,
}

/// What became of a settlement.
#[derive(Clone, Copy, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum SettleVerdict {
    /// The attempt is settled as the worker said.
    Accepted,
    /// The attempt had ended before the settlement arrived, and the settlement changes nothing.
    Ended,
    /// The engine never handed the attempt out, and the settlement changes nothing.
    Unknown,
    /// What was settled did not pass, and the attempt failed.
    Violated,
}

impl Serialize for Settle {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (key, attempt) = (self.key.as_str(), self.attempt);
        let written = match &self.settlement {
            Settlement::Result(result) => WrittenSettle::Result(SettleResult {
                protocol: One,
                key,
                attempt,
                result,
            }),
            Settlement::Failure(failure) => WrittenSettle::Failure(SettleFailure {
                protocol: One,
                key,
                attempt,
                failure,
            }),
        };
        written.serialize(serializer)
    }
}

impl JsonSchema for Settle {
    fn schema_name() -> Cow<'static, str> {
        WrittenSettle::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        WrittenSettle::json_schema(generator)
    }
}

impl Serialize for SettleReply {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (verdict, violation) = match self {
            Self::Accepted => (SettleVerdict::Accepted, None),
            Self::Ended => (SettleVerdict::Ended, None),
            Self::Unknown => (SettleVerdict::Unknown, None),
            Self::Violated(violation) => (SettleVerdict::Violated, Some(violation)),
        };
        WrittenReply { verdict, violation }.serialize(serializer)
    }
}

impl JsonSchema for SettleReply {
    fn schema_name() -> Cow<'static, str> {
        WrittenReply::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        WrittenReply::json_schema(generator)
    }
}
