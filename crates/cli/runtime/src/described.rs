// SPDX-License-Identifier: Apache-2.0
//! What `describe` answers: the program's description, that of the leaf whose path it is given, or the refusal of a name that is neither (command line §5, §7).
//!
//! Its `args` holds the words of the name, one space apart, as `name`, and is `{}` where no word is given. Of the six kinds of names that command line §7 lists, it answers a leaf's path alone, and refuses any other name as `unknown_leaf`. After the program's description, the next actions describe each leaf, in the order of the tree; after a leaf's, the next action describes the program. `<path> --help` and `kinegraph --help` are answered as `describe` is.

use output::{Described, Line, PROGRAM, Program, Ran, Unwritten};
use serde_json::{Map, Value};

use crate::Tree;
use crate::actions::{describe_leaf, describe_program};
use crate::cut::carried;
use crate::misread::{Misread, unknown_name};

/// The path of the leaf `describe`.
pub(crate) const DESCRIBE: &str = "describe";

/// Returns what `describe` answers for `name`, the words that it was given, one space apart: `program` where it was given none, and the leaf whose path it is.
///
/// # Errors
///
/// [`Misread`], with `unknown_leaf`, where `name` is no leaf's path.
pub fn describe(tree: &Tree, program: Program, name: Option<&str>) -> Result<Described, Misread> {
    match name {
        None => Ok(Described::Program { program }),
        Some(name) => (tree.leaf(name).cloned())
            .map(|leaf| Described::Leaf {
                leaf: Box::new(leaf),
                senses: None,
            })
            .ok_or_else(|| unknown_name(tree, name)),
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
