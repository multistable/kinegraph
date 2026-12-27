// SPDX-License-Identifier: Apache-2.0
//! The leaves of runs that ask a server, in the order of command line §8: `runs start <workflow>`, which makes the call `start`, `runs read <run>`, which makes the call `read` (API §7.1), and `runs wait <run>`, which composes calls of `read`, held and asked again until the run has ended. The first two are each one call, and take the call's members by their own names (command line §8); `runs wait` takes `run`, the one member of `read` that it does not fill itself. Each takes `--server` and `--space` (command line §6), and `runs read` and `runs wait` take `--out` too.
//!
//! A leaf's words are judged in their order, each value by its form as the reader reads its word ([`Forms`]): `--server` is an address, an object an option's JSON text or a file, standard input given to one option alone, and a number a whole one within its call's bound, each as `invalid_argument`; then what it is told, `no_space` and `credential_unusable`; then, as it runs, within its time, the files that its options name, and its calls. The program takes `--server`, `--space` and `--out` out of the words, makes the client once and gives it to the leaf, which builds none ([`cli_client::Leaf`]); the leaf passes back its result, whole and as it is cut, and its next actions, and the program writes the file of `--out` and the line. A member that the call judges, a workflow's name, a key, a trigger or a run's id, is passed on as it is written, and the server refuses it as its call does. The reply of a leaf's one call is its result, as the JSON object that came, member for member (command line §6), and `runs wait`'s result is the reply of its last call, the run's whole record; a problem on any call is the leaf's refusal, carried whole (command line §5).
//!
//! Each next action asks the server that the leaf asked, about its space (command line §6). After `runs start`, it reads the run that the reply names; after `runs read`, where the record's run has not ended, it reads the record's next change, held for 60 seconds at most, and then describes the leaf; after `runs wait`, whose record is of a run that has ended, it describes the leaf. A record whose line would be past its bound, or nest deeper than anything read (command line §10), is cut to what fits a line: its number, the run's id, workflow, revision, status and the instants at which it started and ended, none of which holds content, and a count of each list in place of the list, with `result_cut`, by `runs read` and by `runs wait` alike; and the program writes it whole to the file that `--out` names.

mod read;
mod start;
mod wait;

use cli_client::{Client, Files, Met, Passed};
use cli_runtime::Expected;
use output::{LeafDescription, NotALeaf, PROGRAM};
use serde_json::{Map, Value, json};

/// The first word of the leaves of runs, and its sentence in the tree (command line §8).
pub const FIRST_WORD: (&str, &str) = ("runs", "Start the runs of a space, and read their records.");

/// A leaf of runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaf {
    /// `runs start <workflow>`, which starts a run of a workflow by its name.
    Start,
    /// `runs read <run>`, which reads a run's record.
    Read,
    /// `runs wait <run>`, which waits for a run to end, and gives its whole record.
    Wait,
}

impl Leaf {
    /// Every leaf of runs, in the order of the tree.
    pub const ALL: [Self; 3] = [Self::Start, Self::Read, Self::Wait];

    /// Returns the leaf's path.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Start => start::PATH,
            Self::Read => read::PATH,
            Self::Wait => wait::PATH,
        }
    }

    /// Returns the leaf whose path is `path`, where there is one.
    #[must_use]
    pub fn of(path: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|leaf| leaf.path() == path)
    }

    /// Returns the leaf's description.
    ///
    /// # Errors
    ///
    /// [`NotALeaf`] where the description is not what command line §7 asks of it, which is a fault of the program's.
    pub fn description(self) -> Result<LeafDescription, NotALeaf> {
        LeafDescription::new(match self {
            Self::Start => start::described(),
            Self::Read => read::described(),
            Self::Wait => wait::described(),
        })
    }
}

impl cli_client::Leaf for Leaf {
    /// Returns what the leaf passes back when it runs with `words` through `client`, with the caller's `files`, or what it met.
    fn ran(
        &self,
        words: &Map<String, Value>,
        client: &Client,
        files: &mut Files<'_>,
    ) -> impl Future<Output = Result<Passed, Box<Met>>> {
        let leaf = *self;
        async move {
            match leaf {
                Self::Start => start::ran(words, client, files).await,
                Self::Read => read::ran(words, client).await,
                Self::Wait => wait::ran(words, client).await,
            }
        }
    }
}

/// What judges the values of a leaf of runs by their forms as the reader reads their words, over one invocation's words, so that the leaf's words are judged in their order (command line §5): `--server` an address, an object an option's JSON text or an `@` form, standard input given to one option alone, and a number a whole one within its call's bound, which the arguments hold as the number; any other value as it is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Forms {
    /// Whether an option of the words read so far names standard input, `@-`.
    input: bool,
}

impl Forms {
    /// Returns the value of `leaf`'s argument of `member` that `value`, as its word is written, gives.
    ///
    /// # Errors
    ///
    /// What the value is to be, where it is not of its form.
    pub fn judged(&mut self, leaf: Leaf, member: &str, value: &str) -> Result<Value, Expected> {
        if let Some(judged) = cli_client::form(member, value) {
            return judged;
        }
        match leaf {
            Leaf::Start => start::judged(member, value, &mut self.input),
            Leaf::Read => read::judged(member, value),
            Leaf::Wait => Ok(Value::String(value.to_owned())),
        }
    }
}

/// Returns the text of an argument's value, as the reader gives every value that is no switch's.
fn text(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

/// The words with which each example of a leaf of runs ends: the development server, which `--server` names, so that an example taken as it is written asks that server and no other, and the space `shop` (command line §6).
const ASKED: &str = concat!(" --server ", exchange::development!(), " --space shop");

/// Returns a leaf's template: the program's name, `path` and `words`, then `--server` and `--space`, which every leaf that asks a server about a space takes.
fn template(path: &str, words: &str) -> String {
    format!("{PROGRAM} {path} {words} [--server <server>] [--space <space>]")
}

/// Returns the schema of a leaf's `args`: `properties`, then `server` and `space`, the space's form the one that `access::Space` states, with `required` among them, and no other member.
fn parameters(properties: Value, required: &[&str]) -> Map<String, Value> {
    let mut properties = match properties {
        Value::Object(properties) => properties,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    };
    properties.insert(
        "server".to_owned(),
        json!({"type": "string", "description": format!("The server's address: {}.", exchange::Address::FORM)}),
    );
    let space = schemars::schema_for!(access::Space);
    let form = |keyword: &str| space.get(keyword).cloned().unwrap_or_default();
    properties.insert(
        "space".to_owned(),
        json!({
            "type": "string",
            "pattern": form("pattern"),
            "maxLength": form("maxLength"),
            "description": format!("The space's name: {} (principals §1).", access::Space::FORM),
        }),
    );
    let schema = json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    });
    schema.as_object().cloned().unwrap_or_default()
}
