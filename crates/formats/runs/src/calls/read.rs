// SPDX-License-Identifier: Apache-2.0
//! `read`: a caller asks for a run's record, or for what changed in it after a number, and may ask the server to hold the request until there is something (API §6, §7.1).
//!
//! The body is read as a server reads it, as `start`'s is: a member that the call does not take is refused, and so is one in another form, null among them. A wait with no `after` is refused too, since the page makes it `malformed` (API §7.1), and the schema states the same by `dependentRequired`.
//!
//! The reply holds the record's number, the run's own fields where they are in it, and the seven lists of the record's other parts, each written where it is empty (API §7.1). Of the parts in those lists, this build writes firings and tokens (record §2.2, §2.4); messages, receipts, what a process asked for and the summaries of turns are each read past by a client as a part of a form that a later edition states (API §9), and this build's reply holds none of them: each of their five lists, `messages`, `receipts`, `asked_jobs`, `asked_approvals` and `turn_summaries`, is an [`Unwritten`], which its type writes `[]`; its schema states a list and no more, so that a client takes the parts that a later build writes there.
//!
//! A server writes the reply from the texts that its store keeps of the record's parts, [`ReadReply::written_from`], and never reads a part back: each text goes out as it was kept, so a member that a later build wrote in a part is passed on whole. [`ReadReply`] is the reply's schema, and the value that its writer's tests lay beside it.

use std::borrow::Cow;
use std::num::NonZeroU64;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::Error as _;
use serde::ser::SerializeSeq as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;

use crate::record::{Firing, PartKind, PartText, Run, Token};
use crate::{RunId, WaitSeconds};

/// The body of `read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
#[schemars(extend("dependentRequired" = {"wait_seconds": ["after"]}))]
pub struct Read {
    /// The id of the run whose record is read.
    pub run: RunId,
    /// A record's number. Given, the reply is the update after it: what changed after that number alone (record §7). Left out, the reply is the whole record.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub after: Option<NonZeroU64>,
    /// How long the server holds the request until the record's number is greater than `after`, in seconds (API §6). It is given only with `after`. Left out, the server holds it for none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wait_seconds: Option<WaitSeconds>,
}

/// The body of `read`, as it is written, before a wait with no `after` is refused.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    /// The run's id.
    run: RunId,
    /// The record's number after which the reply holds what changed.
    #[serde(default, deserialize_with = "super::present")]
    after: Option<NonZeroU64>,
    /// How long the server is to hold the request.
    #[serde(default, deserialize_with = "super::present")]
    wait_seconds: Option<WaitSeconds>,
}

impl<'de> Deserialize<'de> for Read {
    /// Reads a body that gives `after` wherever it gives `wait_seconds`, and refuses one that does not.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Written {
            run,
            after,
            wait_seconds,
        } = Written::deserialize(deserializer)?;
        if after.is_none() && wait_seconds.is_some() {
            return Err(D::Error::custom("`wait_seconds` with no `after`"));
        }
        Ok(Self {
            run,
            after,
            wait_seconds,
        })
    }
}

/// What `read` answers: the record, or the update after a number (API §7.1). The two are written alike.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct ReadReply {
    /// The record's number.
    pub number: NonZeroU64,
    /// The run's own fields, with their `changed` (record §2.1). Left out of an update where they did not change after its `after`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<Run>,
    /// The firings that the reply holds (record §2.2).
    pub firings: Vec<Firing>,
    /// The tokens that the reply holds (record §2.4).
    pub tokens: Vec<Token>,
    /// The messages that the reply holds (record §2.5). This build writes none.
    pub messages: Unwritten,
    /// The receipts that the reply holds (record §2.5). This build writes none.
    pub receipts: Unwritten,
    /// The jobs that a process asked for, which the reply holds (record §2.7). This build writes none.
    pub asked_jobs: Unwritten,
    /// The approvals that a process asked for, which the reply holds (record §2.7). This build writes none.
    pub asked_approvals: Unwritten,
    /// The summaries of turns that the reply holds (record §2.8). This build writes none.
    pub turn_summaries: Unwritten,
}

impl ReadReply {
    /// Returns the reply written from the parts that a store keeps of a record numbered `number`, `parts`, in the order given: `number`; `run`, the text of the part of the run's own fields, where it is among them; and the seven lists, each with the text of each part of its kind, each written where it is empty. Each text goes out as it was kept, and is read as nothing but one JSON value, so the reply is the record's, or the update's, as [`ReadReply`] writes it, with each member that a later build wrote in a part passed on: a part's text is the part that the reply holds, written by the same type, under the kind that names its list, with no wrapper and in the same order, which the machine's `the_reply_written_from_kept_texts_is_the_typed_reply` holds over generated records. A part of a kind that names none of the seven lists, nor the run's own fields, is left out, since the reply has no member for it.
    ///
    /// # Errors
    ///
    /// [`NotJson`] where a part's text is not one JSON value, or nests deeper than [`nesting::DEEPEST`]: it is not what was kept.
    pub fn written_from(number: NonZeroU64, parts: &[PartText]) -> Result<String, NotJson> {
        let mut kept = Kept {
            number,
            run: None,
            firings: Vec::new(),
            tokens: Vec::new(),
            messages: Vec::new(),
            receipts: Vec::new(),
            asked_jobs: Vec::new(),
            asked_approvals: Vec::new(),
            turn_summaries: Vec::new(),
        };
        for part in parts {
            let text = one_value(&part.text)?;
            let list = match part.kind.as_str() {
                kind if kind == PartKind::RUN.as_str() => {
                    kept.run = Some(text);
                    continue;
                }
                kind if kind == PartKind::FIRINGS.as_str() => &mut kept.firings,
                kind if kind == PartKind::TOKENS.as_str() => &mut kept.tokens,
                "messages" => &mut kept.messages,
                "receipts" => &mut kept.receipts,
                "asked_jobs" => &mut kept.asked_jobs,
                "asked_approvals" => &mut kept.asked_approvals,
                "turn_summaries" => &mut kept.turn_summaries,
                _ => continue,
            };
            list.push(text);
        }
        serde_json::to_string(&kept).map_err(|_| NotJson)
    }
}

/// Why a reply is not written from a record's kept parts: a part's text is not one JSON value, or nests deeper than anything that is read may, so it is not what was kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotJson;

/// The reply as [`ReadReply::written_from`] writes it: each part as its kept text, in [`ReadReply`]'s order of members.
#[derive(Serialize)]
struct Kept<'t> {
    /// The record's number.
    number: NonZeroU64,
    /// The text of the run's own fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    run: Option<&'t RawValue>,
    /// The texts of the firings.
    firings: Vec<&'t RawValue>,
    /// The texts of the tokens.
    tokens: Vec<&'t RawValue>,
    /// The texts of the messages.
    messages: Vec<&'t RawValue>,
    /// The texts of the receipts.
    receipts: Vec<&'t RawValue>,
    /// The texts of the jobs that a process asked for.
    asked_jobs: Vec<&'t RawValue>,
    /// The texts of the approvals that a process asked for.
    asked_approvals: Vec<&'t RawValue>,
    /// The texts of the summaries of turns.
    turn_summaries: Vec<&'t RawValue>,
}

/// Returns `text` as one JSON value, as it is written, or [`NotJson`] where it is not one, or nests deeper than [`nesting::DEEPEST`]. Its nesting is counted first, so that it is read with `serde_json`'s own bound on depth switched off, which is lower.
fn one_value(text: &str) -> Result<&RawValue, NotJson> {
    if nesting::past(text.as_bytes(), nesting::DEEPEST).is_some() {
        return Err(NotJson);
    }
    let mut reader = serde_json::Deserializer::from_str(text);
    reader.disable_recursion_limit();
    let value = <&RawValue>::deserialize(&mut reader).map_err(|_| NotJson)?;
    reader.end().map_err(|_| NotJson)?;
    Ok(value)
}

/// A list of a record's parts that this build does not write: it is written `[]`, and holds nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Unwritten;

impl Serialize for Unwritten {
    /// Writes the empty list.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_seq(Some(0))?.end()
    }
}

impl JsonSchema for Unwritten {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "Unwritten".into()
    }

    /// States a list and no more, in place: a later build writes parts there, which a client reads past (API §9). The member that holds one says which parts it is the list of.
    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "array"})
    }
}
