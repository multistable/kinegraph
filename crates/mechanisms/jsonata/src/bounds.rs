// SPDX-License-Identifier: Apache-2.0
//! The bounds of a text, and how deep its tree is counted.
//!
//! Depth is counted on the expression as `JSONata`'s grammar reads it. A literal, a name
//! and a variable are each 1 deep, `$` and `$$` among the variables, and so is a path whose
//! steps are each a name, a variable, `*`, `**` or `%`, however many it has. Whatever else
//! is one deeper than its deepest operand, and 1 deep where it has none. Its operands are
//! every expression that the grammar reads inside it: an operator's one side or two, so
//! that `-1` is 2; a function's arguments and what names the function, so that `$f()` is
//! 2; a built object's keys and values; a built list's items; a condition's parts; the
//! expressions of a block of more than one; a path's other steps, such as `(a + b)` in
//! `(a + b).c`; and what stands between the brackets of a path's step, so that
//! `items[0].id` is 2. Parentheses around one expression add nothing, so `(a).b` is a
//! path of names. A chain of one operator is grouped as the grammar groups it: `a & b & c`
//! from the left, so it is 3, and `$a := $b := c` from the right. A binding with `@` or
//! `#` adds nothing: a step that carries one is counted as the step alone, and one with
//! `@` that stands on no step of a path binds nothing. So `a.b@$x.c` is 1, `[1]@$v` is 2,
//! and `[1]#$i`, a path whose one step is a list, is 3.
//!
//! The count is taken on the tree that `jsonata-core` gives, which its parser has passed
//! over once: where that pass has put a step in parentheses, or moved a binding onto a
//! step, the count reads them back as the text wrote them.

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
        AstNode::Path { steps } => path(room, steps),
        AstNode::Binary { op: _, lhs, rhs } => above(room, [&**lhs, &**rhs]),
        AstNode::Unary { op: _, operand } => above(room, [&**operand]),
        AstNode::Function {
            name: _,
            args,
            is_builtin: _,
        } => above(room, args).max(NAMED.min(room + 1)),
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

/// How deep a call is, at the least: what names its function is an operand of it.
const NAMED: usize = 2;

/// One step of a path as the text writes it: what it is, with parentheses around one
/// expression taken away, whether a binding stands on it, and its stages.
struct Written<'a> {
    /// What the step is.
    node: &'a AstNode,
    /// Whether a binding, with `@` or `#`, stands on it. A binding adds nothing, but a
    /// step alone that carries one is a path.
    bound: bool,
    /// What it holds between brackets, and how it keeps or counts its items.
    stages: &'a [Stage],
}

/// Returns how deep the path of `steps` is. A step alone, with nothing between brackets
/// and no binding on it, is no path, and is as deep as the step is.
fn path(room: usize, steps: &[PathStep]) -> usize {
    let mut written = Vec::new();
    unfold(steps, &mut written);
    if let [alone] = written.as_slice()
        && alone.brackets().next().is_none()
        && !alone.bound
    {
        return step(room, alone).unwrap_or(1);
    }
    let Some(left) = room.checked_sub(1) else {
        return 1;
    };
    1 + written
        .iter()
        .flat_map(|written| {
            step(left, written)
                .into_iter()
                .chain(written.brackets().map(|inside| depth(inside, left)))
        })
        .max()
        .unwrap_or(0)
}

/// Puts the steps of `steps` in `written` as the text writes them. A step that is a path
/// in parentheses, with nothing between brackets after it, is the steps of that path,
/// whatever binding it carries.
fn unfold<'a>(steps: &'a [PathStep], written: &mut Vec<Written<'a>>) {
    for step in steps {
        let node = bare(&step.node);
        if let AstNode::Path { steps: inner } = node
            && step.stages.is_empty()
        {
            unfold(inner, written);
        } else {
            written.push(Written {
                node,
                bound: bound(step),
                stages: &step.stages,
            });
        }
    }
}

/// Returns whether a binding, with `@` or `#`, stands on `step`.
fn bound(step: &PathStep) -> bool {
    step.focus.is_some()
        || step.index_var.is_some()
        || step
            .stages
            .iter()
            .any(|stage| matches!(stage, Stage::Index(_)))
}

/// Returns `node` with the parentheses around one expression taken away, and the
/// application of a step, which is the parentheses of `a.(b)`.
fn bare(node: &AstNode) -> &AstNode {
    if let AstNode::FunctionApplication(inner) = node {
        return bare(inner);
    }
    if let AstNode::Block(nodes) = node
        && let [one] = nodes.as_slice()
    {
        return bare(one);
    }
    node
}

impl Written<'_> {
    /// Returns what stands between the step's brackets.
    fn brackets(&self) -> impl Iterator<Item = &AstNode> {
        self.stages.iter().filter_map(|stage| match stage {
            Stage::Filter(inside) => Some(&**inside),
            Stage::KeepArray | Stage::Index(_) => None,
        })
    }
}

/// Returns how deep `written` is as an operand of its path: `None` where it is a name,
/// which is no operand, and else as deep as what it is, since a binding on it adds
/// nothing. As [`depth`], it never counts more than one past `room`.
fn step(room: usize, written: &Written<'_>) -> Option<usize> {
    let named = matches!(
        written.node,
        AstNode::Name(_)
            | AstNode::String(_)
            | AstNode::Variable(_)
            | AstNode::ParentVariable(_)
            | AstNode::Wildcard
            | AstNode::Descendant
            | AstNode::Parent(_)
    );
    (!named).then(|| depth(written.node, room))
}
