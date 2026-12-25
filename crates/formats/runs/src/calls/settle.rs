// SPDX-License-Identifier: Apache-2.0
//! `settle`: a worker says how an attempt ended, with a result or a failure, and is told what became of it (worker §3).

use std::borrow::Cow;
use std::num::NonZeroU32;
use std::time::Duration;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as _, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use graphs::{ErrorType, One};

use crate::{Error, Failure, JobKey, Violation};

/// The body of `settle`.
#[derive(Clone, Debug, PartialEq)]
pub struct Settle {
    /// The job's key, as the worker was handed it.
    pub key: JobKey,
    /// The attempt's number, as the worker was handed it.
    pub attempt: NonZeroU32,
    /// How the attempt ended.
    pub settlement: Settlement,
}

/// How an attempt ended, as its worker says. Outside `settle`'s body, such as in `attempt_settled`, it is written as an object of exactly one member, either a `result` or a `failure`, as worker §3 gives `settle` one of the two. It is told apart by that one member, so it is not read past a second one, known or not: an object of two members is refused.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Settlement {
    /// The work succeeded. Of an effect, the result is the payload that its node emits on `main`.
    Result(Value),
    /// The work did not succeed.
    Failure(Failure),
}

/// What `settle` answers: what became of the settlement. It is read through the form that it is written in: a verdict that is none of the four is refused, and so is `violated` with no violation beside it.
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
    key: &'a JobKey,
    /// The attempt's number, as the worker was handed it.
    #[schemars(range(max = u32::MAX))]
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
    key: &'a JobKey,
    /// The attempt's number, as the worker was handed it.
    #[schemars(range(max = u32::MAX))]
    attempt: NonZeroU32,
    /// Why the work did not succeed.
    failure: &'a Failure,
}

/// The body of `settle`, as it is written, before one of a result and a failure is taken from it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadSettle {
    protocol: One,
    key: JobKey,
    #[serde(deserialize_with = "number::read_whole")]
    attempt: NonZeroU32,
    #[serde(default, deserialize_with = "crate::present")]
    result: Option<Value>,
    #[serde(default, deserialize_with = "super::present_object")]
    failure: Option<ReadFailure>,
}

/// A failure as the body of `settle` holds it: with no member that its schema does not state, where a [`Failure`] read alone reads past one. Its error type is read as [`ErrorType::written`] takes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReadFailure {
    #[serde(rename = "type", deserialize_with = "error_type")]
    error_type: ErrorType,
    message: String,
    #[serde(default, deserialize_with = "crate::present")]
    details: Option<Map<String, Value>>,
    retryable: bool,
    #[serde(default, deserialize_with = "crate::failure::from_seconds")]
    retry_after_seconds: Option<Duration>,
}

/// Reads an error type through [`ErrorType::written`], so a text that it does not take is refused.
fn error_type<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ErrorType, D::Error> {
    let text = Cow::<str>::deserialize(deserializer)?;
    ErrorType::written(&text).ok_or_else(|| D::Error::custom("not an error type"))
}

impl From<ReadFailure> for Failure {
    fn from(read: ReadFailure) -> Self {
        let ReadFailure {
            error_type,
            message,
            details,
            retryable,
            retry_after_seconds,
        } = read;
        Self {
            error: Error {
                error_type,
                message,
                details,
            },
            retryable,
            retry_after_seconds,
        }
    }
}

impl<'de> Deserialize<'de> for Settle {
    /// Reads a body from an object alone, through the form that it is written in: with each member that the call takes in the form that its schema states and no other member, the failure's own among them. It refuses one that holds both a result and a failure, or neither.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let ReadSettle {
            protocol: One,
            key,
            attempt,
            result,
            failure,
        } = super::object(deserializer)?;
        let settlement = match (result, failure) {
            (Some(result), None) => Settlement::Result(result),
            (None, Some(failure)) => Settlement::Failure(failure.into()),
            (Some(_), Some(_)) => return Err(D::Error::custom("both a result and a failure")),
            (None, None) => return Err(D::Error::custom("neither a result nor a failure")),
        };
        Ok(Self {
            key,
            attempt,
            settlement,
        })
    }
}

/// What `settle` answers: a verdict, and the violation beside `violated` alone.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(
    untagged,
    expecting = "a verdict of `settle`: `accepted`, `ended`, `unknown`, or `violated` beside a violation"
)]
#[schemars(rename = "SettleReply")]
enum WrittenReply<'a> {
    /// A settlement that was taken, or that changes nothing.
    Verdict(SettleReplyVerdict),
    /// A settlement that did not pass.
    Violated(SettleReplyViolated<'a>),
}

/// What `settle` answers where the settlement was taken, or changes nothing.
#[derive(Serialize, Deserialize, JsonSchema)]
struct SettleReplyVerdict {
    /// What became of the settlement.
    verdict: SettleVerdict,
}

/// What `settle` answers where what was settled did not pass.
#[derive(Serialize, Deserialize, JsonSchema)]
struct SettleReplyViolated<'a> {
    /// `violated`: what was settled did not pass, and the attempt failed.
    verdict: Violated,
    /// Why what was settled did not pass.
    violation: Cow<'a, Violation>,
}

/// What became of a settlement that was taken, or that changes nothing.
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum SettleVerdict {
    /// The attempt is settled as the worker said.
    Accepted,
    /// The attempt had ended before the settlement arrived, and the settlement changes nothing.
    Ended,
    /// The engine never handed the attempt out, and the settlement changes nothing.
    Unknown,
}

/// The verdict `violated`, written as its one text.
#[derive(Clone, Copy)]
struct Violated;

impl Serialize for Violated {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str("violated")
    }
}

impl<'de> Deserialize<'de> for Violated {
    /// Reads the one text `violated`, and refuses every other.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = Cow::<str>::deserialize(deserializer)?;
        if text == "violated" {
            Ok(Self)
        } else {
            Err(D::Error::invalid_value(
                Unexpected::Str(&text),
                &"`violated`",
            ))
        }
    }
}

impl JsonSchema for Violated {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Violated".into()
    }

    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "string", "const": "violated"})
    }
}

impl Serialize for Settle {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (key, attempt) = (&self.key, self.attempt);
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
        let verdict = |verdict| WrittenReply::Verdict(SettleReplyVerdict { verdict });
        let written = match self {
            Self::Accepted => verdict(SettleVerdict::Accepted),
            Self::Ended => verdict(SettleVerdict::Ended),
            Self::Unknown => verdict(SettleVerdict::Unknown),
            Self::Violated(violation) => WrittenReply::Violated(SettleReplyViolated {
                verdict: Violated,
                violation: Cow::Borrowed(violation),
            }),
        };
        written.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for SettleReply {
    /// Reads a reply through the form that it is written in.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match WrittenReply::deserialize(deserializer)? {
            WrittenReply::Verdict(SettleReplyVerdict { verdict }) => match verdict {
                SettleVerdict::Accepted => Self::Accepted,
                SettleVerdict::Ended => Self::Ended,
                SettleVerdict::Unknown => Self::Unknown,
            },
            WrittenReply::Violated(SettleReplyViolated { violation, .. }) => {
                Self::Violated(violation.into_owned())
            }
        })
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
