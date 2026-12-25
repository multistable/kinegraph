// SPDX-License-Identifier: Apache-2.0
//! What `describe` gives of a name's senses (command line §7): each [`Sense`] is an object with one member, named for its kind, and [`Senses`] are the senses of one name, at least one.
//!
//! A reason's sense is the reason as `GET /v1/reasons/{reason}` answers it, a [`ReasonItem`], or, of a reason of the program's own, a [`ProgramReasonItem`], which holds the same members but `status`, its `title` being its message (command line §2). A rule's is a [`RuleItem`], as `contracts/rules.json` holds the rule; an event's an [`EventSense`]; a setting's a [`SettingSense`]; and a word's a [`WordSense`], whose `part` a row of contexts §3 alone holds. A sense refuses only what tells its kinds apart, the member of each other kind: a sense of a kind that a later build adds is an object of one member of another name, and what a sense holds is read past as every member is (versions §2).

use std::borrow::Cow;

use graphs::{LOWER_WORDS_PATTERN, Rule};
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::problem::REASON_PATTERN;
use crate::{Answers, Code, EventName, ProgramReason, ReasonItem};

/// One sense of a name: an object with one member, named for its kind (command line §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(transform = sense_later)]
pub enum Sense {
    /// Of a reason: the program's own, or the API's.
    Reason(ReasonSense),
    /// Of a finding's rule.
    Rule(RuleItem),
    /// Of an event of a leaf that stays.
    Event(EventSense),
    /// Of a setting that a server reads.
    Setting(SettingSense),
    /// Of a word of the language.
    Word(WordSense),
}

/// Adds to the senses the case of one that a later build gives: an object of one member, named for none of this build's kinds.
fn sense_later(schema: &mut Schema) {
    let Some(Value::Array(cases)) = schema.get_mut("oneOf") else {
        return;
    };
    let kinds: Map<String, Value> = (cases.iter())
        .filter_map(|case| case.pointer("/required/0").and_then(Value::as_str))
        .map(|kind| (kind.to_owned(), Value::Bool(false)))
        .collect();
    cases.push(json!({
        "type": "object",
        "title": "SenseLater",
        "description": "Of a case that a later build adds: a sense of another kind, under the one member that names that kind (command line §7).",
        "properties": kinds,
        "minProperties": 1,
        "maxProperties": 1,
    }));
}

/// The sense of a reason: the API's, as `GET /v1/reasons/{reason}` answers it, or the program's own, which holds no `status`. `status` tells the two apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(transform = one_of)]
pub enum ReasonSense {
    /// A reason of the API's (API §4).
    Api(ReasonItem),
    /// A reason of the program's own (command line §5).
    Program(ProgramReasonItem),
}

/// States a reason's two cases as one of them: the program's own holds no `status`, and the API's holds one.
fn one_of(schema: &mut Schema) {
    if let Some(cases) = schema.remove("anyOf") {
        schema.insert("oneOf".to_owned(), cases);
    }
}

/// A reason of the program's own, with what a refusal of it says each time: the members of what `GET /v1/reasons/{reason}` answers of a reason of the API's, but `status`, which no refusal of the program's own has and which tells it apart from a reason of the API's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(transform = no_status)]
pub struct ProgramReasonItem {
    /// The reason's name.
    #[schemars(with = "String", pattern(REASON_PATTERN))]
    reason: ProgramReason,
    /// Its code, which sets the exit class.
    code: Code,
    /// Its sentence: its message, the same at every refusal for it (command line §2).
    title: &'static str,
    /// The keys that a refusal of it holds in its details.
    details: &'static [&'static str],
    /// Who can clear a refusal for it.
    answers: Answers,
    /// What to do next.
    fix: &'static str,
}

/// Refuses `status` in a reason of the program's own, which tells it apart from a reason of the API's.
fn no_status(schema: &mut Schema) {
    if let Some(Value::Object(members)) = schema.get_mut("properties") {
        members.insert("status".to_owned(), Value::Bool(false));
    }
}

impl From<ProgramReason> for ProgramReasonItem {
    fn from(reason: ProgramReason) -> Self {
        Self {
            reason,
            code: reason.code(),
            title: reason.message(),
            details: reason.details(),
            answers: reason.answers(),
            fix: reason.fix(),
        }
    }
}

/// A finding's rule, as `contracts/rules.json` holds it: its name, its title, its fix and its example (types §3).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RuleItem {
    /// The rule's name, as a finding writes it.
    #[schemars(with = "String", pattern(LOWER_WORDS_PATTERN))]
    rule: Rule,
    /// One sentence that says what was found.
    title: &'static str,
    /// One sentence that says how what was found is mended.
    fix: &'static str,
    /// What the check is given, as the texts of its files, and every finding that it makes of them: null where the rule's example is not JSON, which the format's tests refuse.
    example: Value,
}

impl From<Rule> for RuleItem {
    fn from(rule: Rule) -> Self {
        Self {
            rule,
            title: rule.title(),
            fix: rule.fix(),
            example: serde_json::from_str(rule.example()).unwrap_or(Value::Null),
        }
    }
}

/// An event of a leaf that stays: its name, and the sentence that the line's schema gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct EventSense {
    /// The event's name, as `event` writes it.
    event: EventName,
    /// The sentence that the line's schema gives the event.
    description: &'static str,
}

impl From<EventName> for EventSense {
    fn from(event: EventName) -> Self {
        Self {
            event,
            description: event.description(),
        }
    }
}

/// A setting that a server reads: its name as a file writes it, and what the row of settings §2 says of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SettingSense {
    /// The setting's name, as a file writes it.
    setting: String,
    /// What the setting's row of settings §2 says of it.
    description: String,
}

impl SettingSense {
    /// Returns the sense of the setting `setting`, of which its row says `description`.
    #[must_use]
    pub fn new(setting: &str, description: &str) -> Self {
        Self {
            setting: setting.to_owned(),
            description: description.to_owned(),
        }
    }
}

/// A row that gives a word a meaning: its first cell, its page, its part where it is a row of contexts §3, and what it says, each cell as it is written (command line §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct WordSense {
    /// The row's first cell, as it writes it.
    word: String,
    /// The file of the page whose row it is, such as `cli.md`.
    page: String,
    /// Of a row of contexts §3 alone: its second cell, as it writes it, which tells that word's senses apart there.
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<String>,
    /// What the row says: its cell as it is written, with its links, its bold and its code marks.
    meaning: String,
}

impl WordSense {
    /// Returns the sense that a row of `page` gives: its first cell `word`, its second `part` where it is a row of contexts §3, and its `meaning`.
    #[must_use]
    pub fn new(word: &str, page: &str, part: Option<&str>, meaning: &str) -> Self {
        Self {
            word: word.to_owned(),
            page: page.to_owned(),
            part: part.map(str::to_owned),
            meaning: meaning.to_owned(),
        }
    }
}

/// The senses of one name, in the order of command line §7: at least one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Senses(Vec<Sense>);

impl Senses {
    /// Returns the senses `senses`, where there is one at least.
    #[must_use]
    pub fn new(senses: Vec<Sense>) -> Option<Self> {
        (!senses.is_empty()).then_some(Self(senses))
    }

    /// Returns the senses, in their order.
    #[must_use]
    pub fn senses(&self) -> &[Sense] {
        &self.0
    }
}

impl JsonSchema for Senses {
    fn schema_name() -> Cow<'static, str> {
        "Senses".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut senses = generator.subschema_for::<Vec<Sense>>();
        senses.insert("minItems".to_owned(), json!(1));
        let said = "The senses of one name, at least one: a reason's first, then a rule's, an event's, a setting's and a word's, each kind in the order of its list (command line §7).";
        senses.insert("description".to_owned(), json!(said));
        senses
    }
}
