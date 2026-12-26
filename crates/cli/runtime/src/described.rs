// SPDX-License-Identifier: Apache-2.0
//! What `describe` answers: the program's description, or what a name means, or the refusal of a name of none of the six kinds that command line §7 lists (command line §5, §7).
//!
//! Its `args` holds the words of the name, one space apart, as `name`, and is `{}` where no word is given. A name of the six kinds is answered: a leaf's path with the leaf's description under `leaf`, and the senses of its words beside it where they are also a name of another kind; any other name with its senses alone. A name of none of the six is refused as `unknown_leaf`. After the program's description, the next actions describe each leaf, in the order of the tree; after a leaf's, or after a name's senses, the next action describes the program. `<path> --help` and `kinegraph --help` are answered as `describe` is.

use output::{Described, Line, PROGRAM, Program, Ran, Unwritten};
use serde_json::{Map, Value};

use crate::actions::{describe_leaf, describe_program};
use crate::given::carried;
use crate::misread::{Misread, unknown_name};
use crate::{Names, Tree};

/// The path of the leaf `describe`.
pub const DESCRIBE: &str = "describe";

/// Returns what `describe` answers for `name`, the words that it was given, one space apart: `program` where it was given none; the leaf whose path it is, with the senses of its words beside it where `names` give them any; and the senses alone of a name of another kind.
///
/// # Errors
///
/// [`Misread`], with `unknown_leaf`, where `name` is a name of none of the six kinds of `names`.
pub fn describe(
    names: &Names<'_>,
    program: Program,
    name: Option<&str>,
) -> Result<Described, Misread> {
    let Some(name) = name else {
        return Ok(Described::Program { program });
    };
    let senses = names.senses(name);
    match (names.tree().leaf(name), senses) {
        (Some(leaf), senses) => Ok(Described::Leaf {
            leaf: Box::new(leaf.clone()),
            senses,
        }),
        (None, Some(senses)) => Ok(Described::Senses { senses }),
        (None, None) => Err(unknown_name(names, name)),
    }
}

/// Returns the line of `described`, what `describe` answers for `name`, with `name` in its `args`, and its next actions: each leaf's description after the program's, and the program's after a leaf's or a name's senses.
///
/// # Errors
///
/// [`Unwritten::NotJson`] where the description cannot be written as JSON, which would be a fault of the program.
pub fn description_line(
    tree: &Tree,
    name: Option<&str>,
    described: &Described,
) -> Result<Line, Unwritten> {
    let next_actions = match described {
        Described::Program { program: _ } => (tree.leaves().iter())
            .map(|leaf| describe_leaf(&leaf.leaf().path))
            .collect(),
        Described::Leaf { leaf: _, senses: _ } | Described::Senses { senses: _ } => {
            vec![describe_program()]
        }
    };
    let args = name.map_or_else(Map::new, |name| named(Value::String(name.to_owned())));
    let ran = Ran::of(carried(&args), described)?;
    Ok(Line::of_result(
        format!("{PROGRAM} {DESCRIBE}"),
        ran,
        next_actions,
    ))
}

/// Returns the arguments of `describe` that hold `name`.
pub(crate) fn named(name: Value) -> Map<String, Value> {
    Map::from_iter([("name".to_owned(), name)])
}
