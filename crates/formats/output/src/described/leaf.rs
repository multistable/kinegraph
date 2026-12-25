// SPDX-License-Identifier: Apache-2.0
//! A leaf's description: what `kinegraph describe <path>` gives under `leaf`, and `<path> --help` too (command line §7).
//!
//! It is made by [`LeafDescription::new`] alone, from its [`Leaf`], and holds what the page asks of each field. Its path is lower-case words of letters, digits and hyphens, one space apart; it has at most three examples, and none of a leaf whose effect is `destructive` holds `--yes`; an option that states an effect of its own, as `x-effect` in its schema in `parameters`, states one of the three, and more than the leaf's, and `out` states none, since it writes a file of the caller's and changes no effect. Whether the leaf asks a server, and whether it stays, are each a closed sum, [`Asks`] and [`Lasting`], so a leaf that asks no server holds no permission, a leaf that stays holds no time limit, and one that does not stay holds no events; a leaf's events are a set, written in the order in which the page lists them. A leaf that stays gives no result, since it writes events and never a result's line, so `result` is the schema's name of a leaf that does not stay, which [`ResultSchema::of`] takes from a [`LeafResult`] alone. The schema of a description states the two sums too: a leaf that stays asks its events, `ready` and `end` among them, one that does not stay asks a result and a time limit, and one that asks no server states no permission. What one case of the type's schema refuses of the other's members, the published file reads past, since `stays` tells the two apart and a later build of version 1 may add a member to either (command line §3 item 2). That the fields are §7's is held by `a_leafs_fields_are_section_7s`.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::num::NonZeroU32;

use access::Permission;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::described::effect::Effect;
use crate::described::error::LeafError;
use crate::{EventName, LeafResult};

/// A leaf's description.
#[derive(Clone, Debug, PartialEq)]
pub struct LeafDescription {
    /// What it was made from.
    leaf: Leaf,
}

/// What a leaf's description is made from, each field as §7's table states it.
#[derive(Clone, Debug, PartialEq)]
pub struct Leaf {
    /// The leaf's path in the tree.
    pub path: String,
    /// What the leaf does, as an order, in one sentence.
    pub description: String,
    /// The form of an invocation of the leaf, with each argument written `<name>` and each part that may be left out in square brackets.
    pub template: String,
    /// The JSON Schema of the leaf's `args`: each positional argument and each option, by its name.
    pub parameters: Map<String, Value>,
    /// Invocations that the leaf takes as they are written, at most three.
    pub examples: Vec<String>,
    /// What the leaf does to what it works on.
    pub effect: Effect,
    /// Whether the leaf's result, or its events, hold content that a run, a delivery or an upkeep carried (command line §11).
    pub untrusted: bool,
    /// Whether the leaf asks a server, and the permissions that its calls need.
    pub asks: Asks,
    /// Whether the leaf finishes, within its time and with its result, or stays, with its events.
    pub lasting: Lasting,
    /// The reasons that an invocation of the leaf can meet.
    pub errors: Vec<LeafError>,
}

/// Whether a leaf asks a server (command line §6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asks {
    /// It works where it is, and asks no server.
    NoServer,
    /// It makes calls of the API.
    Server {
        /// The permissions that its calls need (principals §3).
        permissions: Vec<Permission>,
    },
}

/// Whether a leaf finishes, or stays (command line §1 item 5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lasting {
    /// It finishes, with one line.
    Finishes {
        /// The name of the schema of its result.
        result: ResultSchema,
        /// How long it may take in all, in whole seconds, across every call that it makes.
        timeout_seconds: NonZeroU32,
    },
    /// It stays, and writes events.
    Stays {
        /// The names of the events that it writes, each once, in the order in which the page lists them.
        events: BTreeSet<EventName>,
    },
}

/// The name of the schema of a leaf's result: its file among the published schemas, and after it `#/$defs/<Name>` where the result is a definition in that file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultSchema(&'static str);

impl ResultSchema {
    /// Returns the name of the schema of the result `R`.
    #[must_use]
    pub const fn of<R: LeafResult>() -> Self {
        Self(R::SCHEMA)
    }

    /// Returns the name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.0
    }
}

/// Why a leaf's description is not made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotALeaf {
    /// The path is not lower-case words of letters, digits and hyphens, one space apart.
    Path,
    /// It has more than three examples.
    Examples,
    /// It stays, and does not write both `ready` and `end`.
    Events,
    /// The option, by its name, states an effect of its own that is none of the three, or no more than the leaf's; or it is `out`, which writes a file of the caller's and changes no effect, and states one.
    OptionEffect(String),
    /// An example of a leaf whose effect is `destructive` holds `--yes`.
    ExampleConfirms,
}

impl std::fmt::Display for NotALeaf {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Path => formatter.write_str(
                "a leaf's path is lower-case words of letters, digits and hyphens, one space apart",
            ),
            Self::Examples => formatter.write_str("a leaf has at most three examples"),
            Self::Events => formatter.write_str("a leaf that stays writes `ready` and `end`"),
            Self::OptionEffect(option) => write!(
                formatter,
                "the option `{option}` states an effect that is none of the three, or no more than the leaf's, or is `out`, which writes a file of the caller's and changes no effect"
            ),
            Self::ExampleConfirms => formatter
                .write_str("an example of a leaf whose effect is `destructive` holds `--yes`"),
        }
    }
}

impl std::error::Error for NotALeaf {}

/// The most examples that a leaf has.
const EXAMPLES: usize = 3;

impl LeafDescription {
    /// Returns the description of `leaf`.
    ///
    /// # Errors
    ///
    /// [`NotALeaf`] where a field is not what §7 asks of it.
    pub fn new(leaf: Leaf) -> Result<Self, NotALeaf> {
        if !is_path(&leaf.path) {
            return Err(NotALeaf::Path);
        }
        if leaf.examples.len() > EXAMPLES {
            return Err(NotALeaf::Examples);
        }
        if leaf.effect == Effect::Destructive
            && leaf.examples.iter().any(|example| confirms(example))
        {
            return Err(NotALeaf::ExampleConfirms);
        }
        match &leaf.lasting {
            Lasting::Stays { events }
                if !(events.contains(&EventName::Ready) && events.contains(&EventName::End)) =>
            {
                return Err(NotALeaf::Events);
            }
            Lasting::Stays { events: _ }
            | Lasting::Finishes {
                result: _,
                timeout_seconds: _,
            } => {}
        }
        if let Some(option) = an_option_doing_no_more(&leaf.parameters, leaf.effect) {
            return Err(NotALeaf::OptionEffect(option));
        }
        Ok(Self { leaf })
    }

    /// Returns what the description was made from.
    #[must_use]
    pub const fn leaf(&self) -> &Leaf {
        &self.leaf
    }
}

/// Returns whether `path` is lower-case words of letters, digits and hyphens, one space apart.
fn is_path(path: &str) -> bool {
    !path.is_empty()
        && path.split(' ').all(|word| {
            !word.is_empty()
                && word
                    .chars()
                    .all(|character| matches!(character, 'a'..='z' | '0'..='9' | '-'))
        })
}

/// Returns whether `example` holds `--yes` among its words.
fn confirms(example: &str) -> bool {
    example.split(' ').any(|word| word == "--yes")
}

/// Returns the first option of `parameters` whose schema states an effect of its own that is none of the three, or no more than `effect`, or that is `out`, which writes a file of the caller's and changes no effect (command line §7).
fn an_option_doing_no_more(parameters: &Map<String, Value>, effect: Effect) -> Option<String> {
    let options = parameters.get("properties").and_then(Value::as_object)?;
    options.iter().find_map(|(name, schema)| {
        let stated = schema.get(Effect::KEYWORD)?;
        let more = stated
            .as_str()
            .and_then(Effect::named)
            .is_some_and(|stated| stated > effect);
        (name == "out" || !more).then(|| name.clone())
    })
}

/// A leaf's description, as `describe` writes it: §7's fields in the table's order, each that the table gives "where" something holds only where it does.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "LeafDescription", transform = section_7s_rules)]
struct Written<'a> {
    /// The leaf's path in the tree: lower-case words of letters, digits and hyphens, one space apart.
    #[schemars(regex(pattern = r"^[a-z0-9-]+( [a-z0-9-]+)*$"))]
    path: &'a str,
    /// What the leaf does, as an order, in one sentence.
    description: &'a str,
    /// The form of an invocation of the leaf, with each argument written `<name>` and each part that may be left out in square brackets.
    template: &'a str,
    /// The JSON Schema of the leaf's `args`: each positional argument and each option, by its name. An option whose schema is a boolean is a switch, and one that makes the leaf do more states its effect as `x-effect`.
    parameters: &'a Map<String, Value>,
    /// The name of the schema of the leaf's result, written as a schema's `$ref` writes one. A leaf that stays gives no result.
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<&'static str>,
    /// Invocations that the leaf takes as they are written.
    #[schemars(length(max = EXAMPLES))]
    examples: &'a [String],
    /// What the leaf does to what it works on.
    effect: Effect,
    /// Present where the leaf's result, or its events, hold content that a run, a delivery or an upkeep carried.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[schemars(extend("const" = true))]
    untrusted: bool,
    /// The permissions that the leaf's calls need, and none for a leaf that asks no server.
    permissions: &'a [Permission],
    /// How long the leaf may take in all, in whole seconds, across every call that it makes. A leaf that stays states none.
    #[serde(skip_serializing_if = "Option::is_none")]
    timeout_seconds: Option<NonZeroU32>,
    /// Whether the leaf asks a server.
    server: bool,
    /// Whether the leaf stays.
    stays: bool,
    /// Of a leaf that stays: the names of the events that it writes, each once, in the order in which the page lists them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(extend("uniqueItems" = true))]
    events: Vec<EventName>,
    /// The reasons that an invocation of the leaf can meet.
    errors: &'a [LeafError],
}

/// Gives the schema of a leaf's description §7's two rules on what a leaf states: a leaf that stays states `events`, `ready` and `end` among them, and neither `result` nor `timeout_seconds`, and one that does not stay states those two and no `events`; and a leaf that asks no server states no permission. The refusals of each case of the other's members are the type's: the published file reads them past, since `stays` tells the cases apart, and keeps what each case asks.
///
/// Two of §7's rules are held by [`LeafDescription::new`] alone, since each judges the text of a member and not its presence: no example of a destructive leaf holds `--yes`, and no parameter `out` states `x-effect`.
fn section_7s_rules(schema: &mut Schema) {
    let ready_and_end =
        json!({"allOf": [{"contains": {"const": "ready"}}, {"contains": {"const": "end"}}]});
    let lasting = json!([
        {"properties": {"stays": {"const": true}, "events": ready_and_end, "result": false, "timeout_seconds": false}, "required": ["events"]},
        {"properties": {"stays": {"const": false}, "events": false}, "required": ["result", "timeout_seconds"]},
    ]);
    schema.insert("oneOf".to_owned(), lasting);
    let no_server = json!({"properties": {"server": {"const": false}}, "required": ["server"]});
    schema.insert("if".to_owned(), no_server);
    let no_permission = json!({"properties": {"permissions": {"maxItems": 0}}});
    schema.insert("then".to_owned(), no_permission);
}

impl<'a> From<&'a Leaf> for Written<'a> {
    fn from(leaf: &'a Leaf) -> Self {
        let Leaf {
            path,
            description,
            template,
            parameters,
            examples,
            effect,
            untrusted,
            asks,
            lasting,
            errors,
        } = leaf;
        let (server, permissions): (bool, &[Permission]) = match asks {
            Asks::NoServer => (false, &[]),
            Asks::Server { permissions } => (true, permissions),
        };
        let (result, timeout_seconds, events) = match lasting {
            Lasting::Finishes {
                result,
                timeout_seconds,
            } => (Some(result.name()), Some(*timeout_seconds), Vec::new()),
            Lasting::Stays { events } => (None, None, events.iter().copied().collect()),
        };
        Self {
            path,
            description,
            template,
            parameters,
            result,
            examples,
            effect: *effect,
            untrusted: *untrusted,
            permissions,
            timeout_seconds,
            server,
            stays: matches!(lasting, Lasting::Stays { events: _ }),
            events,
            errors,
        }
    }
}

impl Serialize for LeafDescription {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Written::from(&self.leaf).serialize(serializer)
    }
}

impl JsonSchema for LeafDescription {
    fn schema_name() -> Cow<'static, str> {
        Written::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        Written::json_schema(generator)
    }
}
