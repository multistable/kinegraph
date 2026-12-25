// SPDX-License-Identifier: Apache-2.0
//! `read`: a caller asks for a run's record, or for what changed in it after a number, and may ask the server to hold the request until there is something (API §6, §7.1).
//!
//! The body is read as a server reads it, as `start`'s is, from an object alone: a member that the call does not take is refused, and so is one in another form, null among them; `after` and `wait_seconds` are each read as the whole number where they are written with a zero fraction (types §2.6), and the schema states the most of each: of `after`, a record's number, 2^53, the most to which every reader holds a whole number exactly (types §2.6), and its type reads every body that the schema passes. A wait with no `after` is refused too, since the page makes it `malformed` (API §7.1), and the schema states the same by `dependentRequired`.
//!
//! The reply holds the record's number, the run's own fields where they are in it, and the seven lists of the record's other parts, each written where it is empty (API §7.1). Of the parts in those lists, this build writes firings and tokens (record §2.2, §2.4); messages, receipts, what a process asked for and the summaries of turns are each read past by a client as a part of a form that a later edition states (API §9), and no runner of this build writes one; where a store keeps one, the reply holds it as it was kept. In [`ReadReply`], each of their five lists, `messages`, `receipts`, `asked_jobs`, `asked_approvals` and `turn_summaries`, is a [`NotYetWritten`], which its type writes `[]`; its schema states a list and no more, so that a client takes the parts that a later build writes there.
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

/// The most of `after` that the schema states: 2^53, [`number::MOST_WHOLE`], the most to which a reader that holds a number as a double holds every whole number exactly (types §2.6).
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "2^53 is a whole number past 0 that a u64 holds exactly"
)]
const MOST_AFTER: u64 = number::MOST_WHOLE as u64;

/// The body of `read`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
#[schemars(extend("dependentRequired" = {"wait_seconds": ["after"]}))]
pub struct Read {
    /// The id of the run whose record is read.
    pub run: RunId,
    /// A record's number. Given, the reply is the update after it: what changed after that number alone (record §7). Left out, the reply is the whole record.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(range(max = MOST_AFTER))]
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
    #[serde(default, deserialize_with = "super::present_whole")]
    after: Option<NonZeroU64>,
    /// How long the server is to hold the request.
    #[serde(default, deserialize_with = "crate::present")]
    wait_seconds: Option<WaitSeconds>,
}

impl<'de> Deserialize<'de> for Read {
    /// Reads a body from an object alone that gives `after` wherever it gives `wait_seconds`, and refuses one that does not.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Written {
            run,
            after,
            wait_seconds,
        } = super::object(deserializer)?;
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
    /// The messages that the reply holds (record §2.5). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept.
    pub messages: NotYetWritten,
    /// The receipts that the reply holds (record §2.5). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept.
    pub receipts: NotYetWritten,
    /// The jobs that a process asked for, which the reply holds (record §2.7). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept.
    pub asked_jobs: NotYetWritten,
    /// The approvals that a process asked for, which the reply holds (record §2.7). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept.
    pub asked_approvals: NotYetWritten,
    /// The summaries of turns that the reply holds (record §2.8). No runner of this build writes one; where a store keeps one, the reply holds it as it was kept.
    pub turn_summaries: NotYetWritten,
}

impl ReadReply {
    /// Returns the reply written from the parts that a store keeps of a record numbered `number`, `parts`, in the order in which the store gives them: `number`; `run`, the text of the part of the run's own fields, where it is among them; and the seven lists, each with the text of each part of its kind, in the order given, each written where it is empty. A part of a kind that names none of the seven lists, nor the run's own fields, is left out before its text is read, since the reply has no member for it. Each other part's text goes out as it was kept, read as nothing but one JSON object: what it holds is written as it stands, the spacing within it too, and white space before and after it is not written. So the reply is the record's, or the update's, as [`ReadReply`] writes it, with each member that a later build wrote in a part passed on: a part's text is the part that the reply holds, written by the same type, under the kind that names its list, with no wrapper, and a store gives the parts of each list in the order in which the reply holds them; the machine's `the_reply_written_from_kept_texts_is_the_typed_reply` holds both over generated records, their parts in a store's order.
    ///
    /// # Errors
    ///
    /// [`Unwritten`] where the text of a part that the reply holds is not one JSON object, or where the reply would nest deeper than [`nesting::DEEPEST`]: such a text is not what a runner wrote.
    pub fn written_from(number: NonZeroU64, parts: &[PartText]) -> Result<String, Unwritten> {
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
            match kept.place(&part.kind) {
                Some(Place::Run(run)) => *run = Some(one_object(&part.text)?),
                Some(Place::List(list)) => list.push(one_object(&part.text)?),
                None => {}
            }
        }
        let reply = serde_json::to_string(&kept).map_err(|_| Unwritten)?;
        if nesting::past(reply.as_bytes(), nesting::DEEPEST).is_some() {
            return Err(Unwritten);
        }
        Ok(reply)
    }
}

/// Why a reply is not written from a record's kept parts: a part's text is not one JSON object, or the reply would nest deeper than anything that is read may (bounds §1). Such a text is not what a runner wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unwritten;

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

/// Where a part of a kind stands in the reply: as the run's own fields, or in a list.
enum Place<'k, 't> {
    /// The run's own fields.
    Run(&'k mut Option<&'t RawValue>),
    /// One of the seven lists.
    List(&'k mut Vec<&'t RawValue>),
}

impl<'t> Kept<'t> {
    /// Returns where a part of `kind` stands in the reply, or none where `kind` names none of the seven lists, nor the run's own fields.
    fn place(&mut self, kind: &PartKind) -> Option<Place<'_, 't>> {
        if *kind == PartKind::RUN {
            return Some(Place::Run(&mut self.run));
        }
        [
            (PartKind::FIRINGS, &mut self.firings),
            (PartKind::TOKENS, &mut self.tokens),
            (PartKind::MESSAGES, &mut self.messages),
            (PartKind::RECEIPTS, &mut self.receipts),
            (PartKind::ASKED_JOBS, &mut self.asked_jobs),
            (PartKind::ASKED_APPROVALS, &mut self.asked_approvals),
            (PartKind::TURN_SUMMARIES, &mut self.turn_summaries),
        ]
        .into_iter()
        .find(|(list, _)| list == kind)
        .map(|(_, texts)| Place::List(texts))
    }
}

/// Returns `text` as the one JSON object that it writes, with no white space before or after it, or [`Unwritten`] where it writes no one JSON object: the one judgment of a kept part's text as JSON, which [`ReadReply::written_from`] and [`Record::from_parts`](crate::record::Record::from_parts) each make. It judges neither whether an object names a key twice nor how deep it nests: [`ReadReply::written_from`] judges the depth once, on the reply that holds the text.
pub(crate) fn one_object(text: &str) -> Result<&RawValue, Unwritten> {
    let value: &RawValue = serde_json::from_str(text).map_err(|_| Unwritten)?;
    if value.get().starts_with('{') {
        Ok(value)
    } else {
        Err(Unwritten)
    }
}

/// A list of a record's parts that this build does not write yet: it is written `[]`, and holds nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NotYetWritten;

impl Serialize for NotYetWritten {
    /// Writes the empty list.
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_seq(Some(0))?.end()
    }
}

impl JsonSchema for NotYetWritten {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        "NotYetWritten".into()
    }

    /// States a list and no more, in place: a later build writes parts there, which a client reads past (API §9). The member that holds one says which parts it is the list of.
    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({"type": "array"})
    }
}
