// SPDX-License-Identifier: Apache-2.0
//! Where each value of a graph stands in its document, as a JSON Pointer (types §3): a node by
//! its place in the document's `nodes`, which is its place in [`Graph::nodes`](super::Graph::nodes);
//! a field of its configuration, a transform's value and a case's guard within it; and the
//! document's output. An expression that the graph gives carries no place, so the check's reads
//! of a node's values and of the output, and the machine, each build a position here, and a
//! finding of a read and a failure at one value point at one place. A node's own guard is the
//! node's position with `when`. Of those that build a position here, only the reads point at it,
//! since the machine names the node. A field's name is written as RFC 6901 writes a token; a
//! position inside a value is built from the value's by its form.

use pointer::Pointer;

/// Returns the position of the node at `place` in the document's `nodes`: `/nodes/<place>`.
#[must_use]
pub fn node(place: usize) -> Pointer {
    Pointer::root().key("nodes").index(place)
}

/// Returns the position of the field `field` of the configuration of the node at `place`:
/// `/nodes/<place>/with/<field>`.
#[must_use]
pub fn field(place: usize, field: &str) -> Pointer {
    node(place).key("with").key(field)
}

/// Returns the position of the value of the transform at `place`: `/nodes/<place>/with/value`.
#[must_use]
pub fn transform_value(place: usize) -> Pointer {
    field(place, "value")
}

/// Returns the position of the guard of the case at `case` in the `cases` of the choice at
/// `place`: `/nodes/<place>/with/cases/<case>/when`.
#[must_use]
pub fn case_guard(place: usize, case: usize) -> Pointer {
    field(place, "cases").index(case).key("when")
}

/// Returns the position of the document's `output`: `/output`.
#[must_use]
pub fn output() -> Pointer {
    Pointer::root().key("output")
}
