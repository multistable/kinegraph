// SPDX-License-Identifier: Apache-2.0
//! A guard (document §4, foundations §2.2): an expression in `JSONata` that gives a boolean, or a predicate over paths, read over what its reader reads. A guard that cannot be evaluated is neither true nor false: it fails what it guards.

use std::convert::Infallible;

use check::Guard;
use jsonata::Path;
use pointer::Pointer;
use predicate::Predicate;
use serde_json::{Map, Value};

use crate::values::Failed;

/// Returns the position of the guard of the case at `case` in the `cases` of the choice of the node at `place` in the document's `nodes`: `/nodes/<place>/with/cases/<case>/when`.
pub(crate) fn case_position(place: usize, case: usize) -> Pointer {
    Pointer::root()
        .key("nodes")
        .index(place)
        .key("with")
        .key("cases")
        .index(case)
        .key("when")
}

/// Returns whether `guard`, which stands at `at`, holds over `sources`, what its reader reads: an expression where it gives `true` or `false`, and a predicate as its own evaluator reads it, each subject a path read from `sources` (document §4).
///
/// # Errors
///
/// Returns `at` where the guard is an expression that cannot be evaluated: one that fails as it runs, or that gives no value or a value that is no boolean (types §2.4, §2.6). A predicate never fails: each of its paths reads a value or nothing.
pub(crate) fn holds(
    guard: &Guard,
    at: &Pointer,
    sources: &Map<String, Value>,
) -> Result<bool, Failed> {
    match guard {
        Guard::Expression(expression) => (expression.parsed())
            .evaluate(&Value::Object(sources.clone()))
            .ok()
            .flatten()
            .and_then(|value| value.as_bool())
            .ok_or_else(|| Failed {
                position: at.clone(),
            }),
        Guard::Predicate(predicate) => Ok(predicate_holds(predicate, sources)),
    }
}

/// Returns whether `predicate` holds over `sources`, each of its paths read as a value or nothing.
fn predicate_holds(predicate: &Predicate<Path>, sources: &Map<String, Value>) -> bool {
    let held = predicate.holds(&mut |path: &Path| Ok::<_, Infallible>(path.evaluate(sources)));
    match held {
        Ok(held) => held,
        Err(never) => match never {},
    }
}
