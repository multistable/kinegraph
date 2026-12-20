// SPDX-License-Identifier: Apache-2.0
//! The bounds of a text, and how deep its tree is counted.
//!
//! Depth is counted on the expression as `JSONata`'s grammar reads it. A literal, a name
//! and a variable are each 1 deep, `$` and `$$` among the variables, and so is a path whose
//! steps are each a name, a variable, `*`, `**` or `%`, however many it has. Whatever else is one deeper than its deepest operand, and 1 deep where it has
//! none. Its operands are every expression that the grammar reads inside it: an
//! operator's sides, or its one side where it takes one, as `-` does, so that `-1` is 2,
//! and as a binding with `@` or `#` does, whose side is the step that it stands on; a
//! function's arguments and what names the function, so that `$f()` is 2; a built
//! object's keys and values; a built list's items; a condition's parts; a block's
//! expressions, where it holds more than one; a path's steps that are no names, such as
//! `(a + b)` in `(a + b).c`; and what stands between the brackets of a path's step, so
//! that `items[0].id` is 2. Parentheses around one expression add nothing, so `(a).b` is
//! a path of names. A chain of one operator is grouped as the grammar groups it:
//! `a & b & c` from the left, so it is 3, and `$a := $b := c`, `a ?? b ?? c` and
//! `a ?: b ?: c` from the right.
//!
//! The count is taken on the tree that `jsonata-core` gives, which its parser has passed
//! over once: where that pass has put a step in parentheses, or moved a binding onto a
//! step, the count reads them back as the text wrote them. Its parser groups a chain of
//! `??` and `?:` from the left, and the count groups it again from the right, as the
//! grammar reads the right side of each as all that follows it.

use std::iter;

use jsonata_core::ast::{AstNode, BinaryOp, PathStep, Stage};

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
        AstNode::Binary { op, lhs, rhs } if coalescing(*op) => rightward(room, lhs, rhs),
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

/// Returns whether `op` is `??` or `?:`, whose right side the grammar reads as all that
/// follows it.
fn coalescing(op: BinaryOp) -> bool {
    matches!(op, BinaryOp::Coalesce | BinaryOp::Default)
}

/// Returns how deep is the chain of `??` and `?:` whose last operator joins `lhs` and
/// `rhs`, grouped from the right, whatever way the tree groups it: so `a ?? b ?? c` is
/// `a ?? (b ?? c)`, and the last two operands stand under every operator of the chain. As
/// [`depth`], it never counts more than one past `room`.
fn rightward(room: usize, lhs: &AstNode, rhs: &AstNode) -> usize {
    let mut others = Vec::new();
    let mut first = lhs;
    while let AstNode::Binary { op, lhs, rhs } = first
        && coalescing(*op)
    {
        others.push(&**rhs);
        first = lhs;
    }
    others.push(first);
    let Some(under_all) = room.checked_sub(others.len()) else {
        return room + 1;
    };
    let mut deep = depth(rhs, under_all);
    for (left, operand) in iter::zip(under_all.., others) {
        deep = 1 + depth(operand, left).max(deep);
    }
    deep
}

/// How deep a call is, at the least: what names its function is an operand of it.
const NAMED: usize = 2;

/// One step of a path as the text writes it: what it is, with parentheses around one
/// expression taken away, how many bindings stand on it, and its stages.
struct Written<'a> {
    /// What the step is.
    node: &'a AstNode,
    /// How many bindings, with `@` or `#`, stand on it.
    bindings: usize,
    /// What it holds between brackets, and how it keeps or counts its items.
    stages: &'a [Stage],
}

/// Returns how deep the path of `steps` is. A step alone, with nothing between brackets,
/// is no path, and is as deep as the step is.
fn path(room: usize, steps: &[PathStep]) -> usize {
    let mut written = Vec::new();
    unfold(steps, &mut written);
    if let [alone] = written.as_slice()
        && alone.brackets().next().is_none()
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
/// in parentheses, with nothing on it, is the steps of that path.
fn unfold<'a>(steps: &'a [PathStep], written: &mut Vec<Written<'a>>) {
    for step in steps {
        let node = bare(&step.node);
        let bindings = usize::from(step.focus.is_some())
            + usize::from(step.index_var.is_some())
            + step
                .stages
                .iter()
                .filter(|stage| matches!(stage, Stage::Index(_)))
                .count();
        if let AstNode::Path { steps: inner } = node
            && bindings == 0
            && step.stages.is_empty()
        {
            unfold(inner, written);
        } else {
            written.push(Written {
                node,
                bindings,
                stages: &step.stages,
            });
        }
    }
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

/// Returns how deep `written` is as an operand of its path: `None` where it is a name with
/// no binding on it, which is no operand; and else as deep as what it is, with one more
/// for each binding on it. As [`depth`], it never counts more than one past `room`.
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
    if named && written.bindings == 0 {
        return None;
    }
    Some(match room.checked_sub(written.bindings) {
        None => room + 1,
        Some(_) if named => written.bindings + 1,
        Some(left) => written.bindings + depth(written.node, left),
    })
}
