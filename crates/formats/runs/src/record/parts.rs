// SPDX-License-Identifier: Apache-2.0
//! A record's parts as a store keeps them (record §7), and a write of a record as its runner sends one.
//!
//! A store keeps each part as the text that was written of it, a [`PartText`], with its kind, what names it among the parts of its kind, where it stands among them, and the number of the write that last changed it. It reads no member of a text and knows no kind by name, so a member that a later build adds to a part, and a kind of part that a later build writes, cost a store nothing: what it was given, it gives back. [`Record::parts`] makes the texts of a record, and [`Record::from_parts`] reads a record back from them.
//!
//! A part's name and its place are texts that a store compares byte by byte, and nothing reads a part out of them. The run's own fields are the one part of their kind, and both are empty. A firing's are its node, a space and its tag: no node's id holds a space (document §2), so the firings of one node stand together, in the byte order of their tags. A token's name is its id, and its place its position in the order in which the machine took the tokens, written in twenty digits: a token never changes (law 3), and a run's tokens only grow, so a token's place never moves. A message's name and its place are both its position in the order in which the machine took the messages, written so: two messages of a run may hold one id, and a run's messages only grow.
//!
//! A [`RecordWrite`] is what a runner sends of its record after a step: the record's number, each part changed after the last write that the runner knows was made, and whether the record shows the run ended (record §1, R1 and R4). [`RecordWrite::of`] makes one.

use std::borrow::Cow;
use std::num::NonZeroU64;

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::{Firing, Message, Record, Run, Status, Token};
use crate::calls::one_object;

/// The kind of a record's part: the name of the list in which `read` writes it (API §7.1), or `run` for the run's own fields.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartKind(Cow<'static, str>);

impl PartKind {
    /// The run's own fields (record §2.1), which `read` writes under `run`.
    pub const RUN: Self = Self(Cow::Borrowed("run"));
    /// A firing (record §2.2).
    pub const FIRINGS: Self = Self(Cow::Borrowed("firings"));
    /// A token (record §2.4).
    pub const TOKENS: Self = Self(Cow::Borrowed("tokens"));
    /// A message (record §2.5).
    pub const MESSAGES: Self = Self(Cow::Borrowed("messages"));
    /// A receipt (record §2.5), which no runner of this build writes.
    pub const RECEIPTS: Self = Self(Cow::Borrowed("receipts"));
    /// A job that a process asked for (record §2.7), which no runner of this build writes.
    pub const ASKED_JOBS: Self = Self(Cow::Borrowed("asked_jobs"));
    /// An approval that a process asked for (record §2.7), which no runner of this build writes.
    pub const ASKED_APPROVALS: Self = Self(Cow::Borrowed("asked_approvals"));
    /// A summary of a turn (record §2.8), which no runner of this build writes.
    pub const TURN_SUMMARIES: Self = Self(Cow::Borrowed("turn_summaries"));

    /// Returns the kind that `text` names, as a store reads one back: any text, since a later build may write a kind that this one does not name.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::record::PartKind;
    ///
    /// assert_eq!(PartKind::new("firings".to_owned()), PartKind::FIRINGS);
    /// assert_eq!(PartKind::new("messages".to_owned()).as_str(), "messages");
    /// ```
    #[must_use]
    pub const fn new(text: String) -> Self {
        Self(Cow::Owned(text))
    }

    /// Returns the kind's name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One part of a record as a store keeps it (record §7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartText {
    /// The kind of the part.
    pub kind: PartKind,
    /// What names the part among the parts of its kind: unique among them, and the same at every write of the part.
    pub name: String,
    /// Where the part stands among the parts of its kind, compared byte by byte.
    pub place: String,
    /// The record's number at the write that last changed the part.
    pub changed: NonZeroU64,
    /// The part, written as one JSON object, as the record writes it.
    pub text: String,
}

impl PartText {
    /// Returns the part's place in the order of a record's parts: its kind, then its place, then its name, each compared byte by byte.
    #[must_use]
    pub fn order(&self) -> (&str, &str, &str) {
        (self.kind.as_str(), &self.place, &self.name)
    }
}

/// What a runner sends of its record at one write (record §1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordWrite {
    /// The record's number after the write.
    pub number: NonZeroU64,
    /// Each part that changed after the last write that the runner knows was made, each once, and no other.
    pub parts: Vec<PartText>,
    /// Whether the record shows the run ended. After such a write, no runner writes the record again (R4).
    pub ends: bool,
}

impl Record {
    /// Returns the texts of each of the record's parts: the run's own fields, then each firing, each token and each message, in the record's order.
    #[must_use]
    pub fn parts(&self) -> Vec<PartText> {
        let run = text(PartKind::RUN, String::new(), String::new(), &self.run);
        let firings = self.firings.iter().map(|firing| {
            let name = format!("{} {}", firing.node.0, firing.tag.0);
            text(PartKind::FIRINGS, name.clone(), name, firing)
        });
        let tokens = (0_u64..).zip(&self.tokens).map(|(position, token)| {
            text(
                PartKind::TOKENS,
                token.id.0.clone(),
                format!("{position:020}"),
                token,
            )
        });
        let messages = (0_u64..).zip(&self.messages).map(|(position, message)| {
            let name = format!("{position:020}");
            text(PartKind::MESSAGES, name.clone(), name, message)
        });
        let mut parts = vec![run];
        parts.extend(firings);
        parts.extend(tokens);
        parts.extend(messages);
        parts
    }
}

impl Record {
    /// Returns the record numbered `number` whose parts are `parts`, the parts of one record as a store keeps them, in any order: its firings, its tokens and its messages stand in the order of their places, and a member of a part's text that no case holds is read past, but for a second member of what a message is for or of who sent it: a [`MessageFor`](crate::MessageFor) and a [`Sender`](crate::Sender) are each told apart by their one member, so a part with a second is [`NotARecord::Unreadable`]. Each part is held to what [`Record::parts`] writes of it beside its text, from what was read from the text: its name, its place and its `changed`. What it cannot tell: parts that are left out and leave no gap, such as a firing or the last tokens or messages, read as a smaller record; and a part of another run's record that stands where its own text says reads as a part of this one, since a part names no run.
    ///
    /// # Errors
    ///
    /// [`NotARecord::UnknownKind`], [`NotARecord::Unreadable`], [`NotARecord::Misplaced`] and [`NotARecord::NotOneRun`], each where its own doc says. Where the parts hold more than one fault, which is named is not stated.
    pub fn from_parts(number: NonZeroU64, parts: &[PartText]) -> Result<Self, NotARecord> {
        let mut ordered: Vec<&PartText> = parts.iter().collect();
        ordered.sort_by(|one, other| one.order().cmp(&other.order()));
        let mut run = None;
        let mut firings = Vec::new();
        let mut tokens = Vec::new();
        let mut messages = Vec::new();
        for part in &ordered {
            if part.kind == PartKind::RUN {
                let read: Run = read(part)?;
                if read.edition.is_none() && read.status != Status::Pending {
                    return Err(NotARecord::Unreadable(PartKind::RUN));
                }
                if run.replace(read).is_some() {
                    return Err(NotARecord::NotOneRun);
                }
            } else if part.kind == PartKind::FIRINGS {
                firings.push(read::<Firing>(part)?);
            } else if part.kind == PartKind::TOKENS {
                tokens.push(read::<Token>(part)?);
            } else if part.kind == PartKind::MESSAGES {
                messages.push(read::<Message>(part)?);
            } else {
                return Err(NotARecord::UnknownKind(part.kind.clone()));
            }
        }
        let next = ordered.iter().skip(1);
        if let Some((twice, _)) = (ordered.iter().zip(next))
            .find(|(one, other)| (&one.kind, &one.place) == (&other.kind, &other.place))
        {
            return Err(NotARecord::Misplaced(twice.kind.clone()));
        }
        if let Some(later) = ordered.iter().find(|part| part.changed > number) {
            return Err(NotARecord::Misplaced(later.kind.clone()));
        }
        let record = Self {
            number,
            run: run.ok_or(NotARecord::NotOneRun)?,
            firings,
            tokens,
            messages,
        };
        let written = record.parts();
        let stands = |of: &[&PartText], kind: &PartKind| {
            let given = (of.iter()).filter(|part| part.kind == *kind);
            let made = (written.iter()).filter(|part| part.kind == *kind);
            given
                .map(|part| (&part.name, &part.place, part.changed))
                .eq(made.map(|part| (&part.name, &part.place, part.changed)))
        };
        match [
            PartKind::RUN,
            PartKind::FIRINGS,
            PartKind::TOKENS,
            PartKind::MESSAGES,
        ]
        .into_iter()
        .find(|kind| !stands(&ordered, kind))
        {
            Some(kind) => Err(NotARecord::Misplaced(kind)),
            None => Ok(record),
        }
    }
}

/// Why parts are not read back as a record (record §7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotARecord {
    /// A part of a kind that this build does not read: of a kind that a later build writes, or of one that this build names and no type of it holds.
    UnknownKind(PartKind),
    /// A part whose text is no JSON object or does not read as its kind's type, a status or a phase that this build does not know among them, and a member that a type of this crate reads named twice in one object; and a run past `pending` with no edition, which it holds from its first step (record §2.1). A member that no type reads is read past, named twice or not, but for the second one that [`Record::from_parts`] names. Within the object, a member is read as the crate's head says that a reader which serde derives here reads one, and a firing's work as its reader beside [`Firing`] says.
    Unreadable(PartKind),
    /// A part that is not kept as [`Record::parts`] writes it beside its text, by its name, its place or its `changed`; a part that changed after the record's number, which is that of the last write that changed the record (record §1); or two parts of a kind at one place.
    Misplaced(PartKind),
    /// No part of the run's own fields, or more than one.
    NotOneRun,
}

/// Returns the text of `part` read as a part of its kind: judged one JSON object by [`one_object`], then read as the kind's type from the text itself by [`read_json`](nesting::read_json), as deep as anything that is read may nest (bounds §1); or [`NotARecord::Unreadable`] of its kind.
fn read<T: DeserializeOwned>(part: &PartText) -> Result<T, NotARecord> {
    let unreadable = NotARecord::Unreadable(part.kind.clone());
    let object = one_object(&part.text).map_err(|_| unreadable.clone())?;
    nesting::read_json(object.get().as_bytes()).map_err(|_| unreadable)
}

impl RecordWrite {
    /// Returns the write of `record` that a runner sends when the last write that it knows was made is numbered `after`, or none where it knows of none: the record's number, each part changed after `after`, and whether the record shows the run ended.
    #[must_use]
    pub fn of(record: &Record, after: Option<NonZeroU64>) -> Self {
        let parts = (record.parts().into_iter())
            .filter(|part| after.is_none_or(|after| part.changed > after))
            .collect();
        Self {
            number: record.number,
            parts,
            ends: record.run.status.has_ended(),
        }
    }
}

/// A part of a record (record §7): the run's own fields, a firing, a token or a message, each of which says the number of the write that last changed it.
pub trait Part {
    /// Returns the number of the write that last changed the part.
    fn changed(&self) -> NonZeroU64;
}

/// A part of a record that a later write may change: the run's own fields and a firing. A token is none: "A token never changes (law 3)." (record §2.4), so it keeps the number of the write that made it, and nor is a message.
pub trait Changing: Part {
    /// Returns the part, saying that the write numbered `changed` last changed it.
    #[must_use]
    fn changed_at(self, changed: NonZeroU64) -> Self
    where
        Self: Sized;
}

impl Part for super::Run {
    fn changed(&self) -> NonZeroU64 {
        self.changed
    }
}

impl Changing for super::Run {
    fn changed_at(self, changed: NonZeroU64) -> Self {
        Self { changed, ..self }
    }
}

impl Part for super::Firing {
    fn changed(&self) -> NonZeroU64 {
        self.changed
    }
}

impl Changing for super::Firing {
    fn changed_at(self, changed: NonZeroU64) -> Self {
        Self { changed, ..self }
    }
}

impl Part for super::Token {
    fn changed(&self) -> NonZeroU64 {
        self.changed
    }
}

impl Part for super::Message {
    fn changed(&self) -> NonZeroU64 {
        self.changed
    }
}

/// Returns the text of `part` of the kind `kind`, named `name` and standing at `place`.
fn text(kind: PartKind, name: String, place: String, part: &(impl Part + Serialize)) -> PartText {
    PartText {
        kind,
        name,
        place,
        changed: part.changed(),
        // No part reaches the other arm: a part's maps are keyed by text, and serde_json writes every value that one holds. Held by the machine's `each_part_s_text_reads_back_as_the_part_written_as_a_value`, over generated records.
        text: serde_json::to_string(part).unwrap_or_default(),
    }
}
