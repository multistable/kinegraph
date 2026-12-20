// SPDX-License-Identifier: Apache-2.0
//! The bounds of a text, and how deep its tree is counted.
//!
//! Depth is counted on the expression as `JSONata`'s grammar reads it. A literal and a
//! name are each 1 deep, and so is a path whose steps are names alone, however many it
//! has. Whatever else is one deeper than its deepest operand, and its operands are every
//! expression that the grammar reads inside it: an operator's sides, or its one side
//! where it takes one, as `-` does, so that `-1` is 2; a function's arguments; a built
//! object's keys and values; a built list's items; a condition's parts; a block's
//! expressions, where it holds more than one; a path's steps that are no names, such as
//! `(a + b)` in `(a + b).c`; and what stands between the brackets of a path's step, so
//! that `items[0].id` is 2. Parentheses around one expression add nothing. A chain of one
//! operator is grouped as the grammar groups it: `a & b & c` from the left, so it is 3,
//! and `a := b := c` from the right.

use std::iter;

use jsonata_core::ast::{AstNode, PathStep, Stage};

/// The most code points that a text may hold.
pub const MOST_CHARACTERS: usize = 8_192;

/// The most levels deep that a tree may be.
pub const MOST_DEPTH: usize = 64;

/// Returns how deep `node` is, but never more than one past `room`, which is all that a
/// caller asks of a tree deeper than it may be: so a tree is never walked further down
/// than `room`, however deep it goes.
pub(crate) fn depth(node: &AstNode, room: usize) -> usize {
    match node {
        AstNode::String(_)
        | AstNode::Name(_)
        | AstNode::Number(_)
        | AstNode::Boolean(_)
        | AstNode::Null
        | AstNode::Undefined
        | AstNode::Placeholder
        | AstNode::Regex {
            pattern: _,
            flags: _,
        }
        | AstNode::Variable(_)
        | AstNode::ParentVariable(_)
        | AstNode::Wildcard
        | AstNode::Descendant
        | AstNode::Parent(_) => 1,
        AstNode::Block(nodes) => match nodes.as_slice() {
            [one] => depth(one, room),
            none_or_more => above(room, none_or_more),
        },
        AstNode::FunctionApplication(node) => depth(node, room),
        AstNode::Path { steps } => above(room, steps.iter().flat_map(operands)),
        AstNode::Binary { op: _, lhs, rhs } => above(room, [&**lhs, &**rhs]),
        AstNode::Unary { op: _, operand } => above(room, [&**operand]),
        AstNode::Function {
            name: _,
            args,
            is_builtin: _,
        } => above(room, args),
        AstNode::Call { procedure, args } => above(room, iter::once(&**procedure).chain(args)),
        AstNode::Lambda {
            params: _,
            body,
            signature: _,
            thunk: _,
        } => above(room, [&**body]),
        AstNode::Array(items) | AstNode::ArrayGroup(items) | AstNode::Template(items) => {
            above(room, items)
        }
        AstNode::Object(pairs) => above(room, pairs.iter().flat_map(|(key, value)| [key, value])),
        AstNode::ObjectTransform { input, pattern } => above(
            room,
            iter::once(&**input).chain(pattern.iter().flat_map(|(key, value)| [key, value])),
        ),
        AstNode::Conditional {
            condition,
            then_branch,
            else_branch,
        } => above(
            room,
            [&**condition, &**then_branch]
                .into_iter()
                .chain(else_branch.as_deref()),
        ),
        AstNode::Sort { input, terms } => above(
            room,
            iter::once(&**input).chain(terms.iter().map(|(term, _)| term)),
        ),
        AstNode::Transform {
            location,
            update,
            delete,
        } => above(
            room,
            [&**location, &**update]
                .into_iter()
                .chain(delete.as_deref()),
        ),
    }
}

/// Returns how deep is what takes `operands`: one deeper than the deepest of them, and 1
/// where it takes none. As [`depth`], it never counts more than one past `room`.
fn above<'a>(room: usize, operands: impl IntoIterator<Item = &'a AstNode>) -> usize {
    let Some(left) = room.checked_sub(1) else {
        return 1;
    };
    1 + operands
        .into_iter()
        .map(|node| depth(node, left))
        .max()
        .unwrap_or(0)
}

/// Returns the operands of a path that `step` holds: the step itself where it is no
/// name, and what stands between each of its brackets.
fn operands(step: &PathStep) -> impl Iterator<Item = &AstNode> {
    let named = matches!(
        step.node,
        AstNode::Name(_)
            | AstNode::String(_)
            | AstNode::Variable(_)
            | AstNode::ParentVariable(_)
            | AstNode::Wildcard
            | AstNode::Descendant
            | AstNode::Parent(_)
    );
    let node = (!named).then_some(&step.node);
    let brackets = step.stages.iter().filter_map(|stage| match stage {
        Stage::Filter(inside) => Some(&**inside),
        Stage::KeepArray | Stage::Index(_) => None,
    });
    node.into_iter().chain(brackets)
}
