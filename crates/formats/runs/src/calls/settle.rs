// SPDX-License-Identifier: Apache-2.0
//! `settle`: a worker says how an attempt ended, with a result or a failure, and is told what became of it (worker §3).
//!
//! What `settle` answers, in the form that a server of `/v1` writes, is a [`SettleReply`], one of four verdicts, and a worker reads it through [`SettleReplyRead`]: a verdict that it does not know is read as that word, and the worker does nothing more for the attempt on it, as it does for `accepted` (worker §3); `violated` is read with its violation alone.

use std::borrow::Cow;
use std::num::NonZeroU32;
use std::time::Duration;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::value::{Error as TextError, StrDeserializer};
use serde::de::{Error as _, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;
use serde_json::{Map, Value};

use graphs::{ErrorType, One};

use super::Word;
use crate::{Error, Failure, JobKey, Violation, ViolationRead};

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

/// What `settle` answers, in the form that a server of `/v1` writes: what became of the settlement, one of four verdicts. A worker reads it as [`SettleReplyRead`].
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

/// What `settle` answers, in the form that a server of `/v1` writes: a verdict, and the violation beside `violated` alone.
#[derive(Serialize)]
#[serde(untagged)]
enum WrittenReply<'a> {
    /// A settlement that was taken, or that changes nothing.
    Verdict(SettleReplyVerdict),
    /// A settlement that did not pass.
    Violated(SettleReplyViolated<'a>),
}

/// What `settle` answers where the settlement was taken, or changes nothing.
#[derive(Serialize)]
struct SettleReplyVerdict {
    /// What became of the settlement.
    verdict: SettleVerdict,
}

/// What `settle` answers where what was settled did not pass.
#[derive(Serialize)]
struct SettleReplyViolated<'a> {
    /// `violated`: what was settled did not pass, and the attempt failed.
    verdict: Violated,
    /// Why what was settled did not pass.
    violation: &'a Violation,
}

/// What became of a settlement that was taken, or that changes nothing.
#[derive(Clone, Copy, Serialize, Deserialize)]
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
                violation,
            }),
        };
        written.serialize(serializer)
    }
}

/// What `settle` answers: what became of the settlement, as a worker reads it. A verdict that this build does not know is read as that word (versions §2), and `violated` with its violation alone: without one, or with one that is not in its form, the reply is refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SettleReplyRead {
    /// The attempt is settled as the worker said.
    Accepted,
    /// The attempt had ended before the settlement arrived, and the settlement changes nothing.
    Ended,
    /// The engine never handed the attempt out, and the settlement changes nothing.
    Unknown,
    /// What was settled did not pass, and the attempt failed with `result.violated` or `failure.violated`.
    Violated(ViolationRead),
    /// A verdict that a later build adds, as it was written: the worker does nothing more for the attempt, as for `accepted` (worker §3).
    Later(String),
}

/// What `settle` answers, as it is written, before its verdict says which case it is: the violation is kept as its text, so that it is read as a violation is, a key that it names twice among what that refuses.
#[derive(Deserialize)]
struct ReadReply {
    verdict: Word<SettleVerdict>,
    #[serde(default)]
    violation: Option<Box<RawValue>>,
}

impl<'de> Deserialize<'de> for SettleReplyRead {
    /// Reads a reply from an object alone, past a member that it does not know (API §9): a verdict of this build is its case, `violated` is read with the violation beside it, and any other text is a later verdict (versions §2). A reply whose `verdict` is no text is refused, and so is one of `violated` with no violation, or with one that is not in its form, which is no later verdict.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let ReadReply { verdict, violation } = super::object(deserializer)?;
        Ok(match verdict {
            Word::Known(SettleVerdict::Accepted) => Self::Accepted,
            Word::Known(SettleVerdict::Ended) => Self::Ended,
            Word::Known(SettleVerdict::Unknown) => Self::Unknown,
            Word::Later(word) if is_violated(&word) => {
                let violation = violation.ok_or_else(|| D::Error::missing_field("violation"))?;
                Self::Violated(serde_json::from_str(violation.get()).map_err(D::Error::custom)?)
            }
            Word::Later(word) => Self::Later(word),
        })
    }
}

/// Returns whether a verdict is `violated`, as [`Violated`] reads it.
fn is_violated(word: &str) -> bool {
    Violated::deserialize(StrDeserializer::<TextError>::new(word)).is_ok()
}

/// Returns the text that `word` is written as.
fn written<T: Serialize>(word: T) -> Value {
    serde_json::to_value(word).unwrap_or(Value::Null)
}

/// Returns a case of what `settle` answers: an object under its verdict, with its title and its description, which holds and requires the members of `held` beside it.
fn case(title: &str, verdict: &Value, held: &[(&str, Value)], description: &str) -> Value {
    let mut properties = Map::from_iter([(
        "verdict".to_owned(),
        serde_json::json!({"type": "string", "const": verdict}),
    )]);
    let mut required = vec![Value::from("verdict")];
    for (name, schema) in held {
        properties.insert((*name).to_owned(), schema.clone());
        required.push(Value::from(*name));
    }
    serde_json::json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "title": title,
        "description": description,
    })
}

impl JsonSchema for SettleReplyRead {
    fn schema_name() -> Cow<'static, str> {
        "SettleReply".into()
    }

    /// States the four cases of this build under their verdict, each titled; `violated` holds its violation, which it requires.
    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut violation = generator.subschema_for::<ViolationRead>();
        violation.insert(
            "description".to_owned(),
            "Why what was settled did not pass.".into(),
        );
        json_schema!({
            "description": "What `settle` answers: a verdict, and the violation beside `violated` alone.",
            "anyOf": [
                case(
                    "SettleReplyAccepted",
                    &written(SettleVerdict::Accepted),
                    &[],
                    "The attempt is settled as the worker said.",
                ),
                case(
                    "SettleReplyEnded",
                    &written(SettleVerdict::Ended),
                    &[],
                    "The attempt had ended before the settlement arrived, and the settlement changes nothing.",
                ),
                case(
                    "SettleReplyUnknown",
                    &written(SettleVerdict::Unknown),
                    &[],
                    "The engine never handed the attempt out, and the settlement changes nothing.",
                ),
                case(
                    "SettleReplyViolated",
                    &written(Violated),
                    &[("violation", violation.to_value())],
                    "What was settled did not pass, and the attempt failed with `result.violated` or `failure.violated`.",
                ),
            ],
        })
    }
}
