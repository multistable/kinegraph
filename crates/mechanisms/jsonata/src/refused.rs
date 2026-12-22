// SPDX-License-Identifier: Apache-2.0
//! What an expression may not write. A function, or the name of one of `JSONata`'s
//! functions that evaluates a text, reads the clock or draws at random: so the same reads
//! give the same value, wherever and whenever an expression is evaluated. And `??` and
//! `?:`: `JSONata`'s grammar reads the right side of each as all that follows it, and binds
//! each above `and` and `or`, where `jsonata-core` binds each below them and groups a chain
//! of them from the left, so one text would give two values. And, before what it may not
//! write and its depth are judged, a `:=` that binds no name: its left side is no `$name`,
//! which `JSONata`'s parser does not read, or is `$$` or a name with `[]`, which `jsonata-core`
//! cannot bind; it is refused as the parse refuses it, with `S0212`.

use jsonata_core::ast::{AstNode, BinaryOp, Stage};

use crate::failure::{Refusal, Unread};
use crate::tree::inside;

/// The functions that an expression never names: `$eval` evaluates a text, `$now` and
/// `$millis` read the clock, and `$random` and `$shuffle` draw at random.
const NEVER_NAMED: [&str; 5] = ["eval", "now", "millis", "random", "shuffle"];

/// The function that an expression names only as a call that writes one argument alone
/// between its parentheses, and that stands nowhere in the right operand of a `~>`, which
/// may give it one more: with a second argument, a picture, it takes from the clock each
/// part of a date above the largest that the picture gives.
const ONE_ARGUMENT: &str = "toMillis";

/// Where a tree stands, as the walk meets it: in the right operand of a `~>`, as the
/// parser groups the text, or elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stands {
    /// In the right operand of a `~>`, however deep.
    InRightOperand,
    /// Outside the right operand of every `~>`.
    Elsewhere,
}

/// Returns why `tree` is refused, where it is: the first thing that it may not write that
/// the walk meets. The walk goes depth first and from left to right, and meets each tree
/// before the trees that it holds: a path's names, bound by `@` and `#`, are its own, and
/// are met before its steps.
pub(crate) fn refused(tree: &AstNode) -> Option<Refusal> {
    let mut trees = vec![(tree, Stands::Elsewhere)];
    while let Some((tree, stands)) = trees.pop() {
        if let Some(refusal) = refusal(tree, stands) {
            return Some(refusal);
        }
        if let AstNode::Binary {
            op: BinaryOp::ChainPipe,
            lhs,
            rhs,
        } = tree
        {
            trees.extend([(&**rhs, Stands::InRightOperand), (&**lhs, stands)]);
        } else {
            trees.extend(inside(tree).into_iter().rev().map(|inner| (inner, stands)));
        }
    }
    None
}

/// Returns the refusal of `tree` where a `:=` in it binds no name: its left side is no
/// `$name`. `JSONata`'s parser reads no such text, with the code `S0212`; nor does
/// `jsonata-core`'s evaluator bind `$$` or a name with `[]`, which `JSONata` reads, so they
/// are refused alike. `jsonata-core`'s parser reads each, and its evaluator stops at it; so
/// it is refused as the parse would refuse it, before its depth and what it may not write
/// are judged. A `$name@$other` on the left is no such text here, where `JSONata` refuses it:
/// `jsonata-core`'s parse drops a focus that stands on no step of a path, so the tree holds a
/// bind of `$name`, as `the_crate_reads_a_focus_bind_as_a_bind_of_its_name`, among the
/// crate's tests of refusals, holds. Where the refusal stands in the text is not said: the tree carries no
/// place.
pub(crate) fn binds_no_name(tree: &AstNode) -> Option<Refusal> {
    let mut trees = vec![tree];
    while let Some(tree) = trees.pop() {
        if let AstNode::Binary {
            op: BinaryOp::ColonEqual,
            lhs,
            rhs: _,
        } = tree
            && !matches!(**lhs, AstNode::Variable(_))
        {
            return Some(Refusal::Unread(Unread {
                code: Some("S0212".to_owned()),
                at: None,
            }));
        }
        trees.extend(inside(tree));
    }
    None
}

/// Returns why `tree` itself is refused, apart from the trees that it holds, where it is,
/// as it `stands`.
fn refusal(tree: &AstNode, stands: Stands) -> Option<Refusal> {
    if let AstNode::Binary { op, lhs: _, rhs: _ } = tree
        && let Some(operator) = unwritten(*op)
    {
        return Some(Refusal::WritesOperator {
            operator: operator.to_owned(),
        });
    }
    if matches!(
        tree,
        AstNode::Lambda {
            params: _,
            body: _,
            signature: _,
            thunk: _,
        }
    ) {
        return Some(Refusal::WritesFunction);
    }
    if matches!(tree, AstNode::Placeholder) {
        return Some(Refusal::AppliesInPart);
    }
    if let AstNode::Variable(name) = tree
        && (never(name) || name == ONE_ARGUMENT)
    {
        return Some(named(name));
    }
    if let AstNode::Function {
        name,
        args,
        is_builtin: true,
    } = tree
        && (never(name)
            || (name == ONE_ARGUMENT && (args.len() != 1 || stands == Stands::InRightOperand)))
    {
        return Some(named(name));
    }
    let AstNode::Path { steps } = tree else {
        return None;
    };
    steps
        .iter()
        .flat_map(|step| {
            step.focus
                .iter()
                .chain(&step.index_var)
                .chain(step.stages.iter().filter_map(|stage| match stage {
                    Stage::Index(name) => Some(name),
                    Stage::Filter(_) | Stage::KeepArray => None,
                }))
        })
        .find(|name| never(name) || *name == ONE_ARGUMENT)
        .map(|name| named(name))
}

/// Returns whether `name` is of a function that an expression never names.
fn never(name: &str) -> bool {
    NEVER_NAMED.contains(&name)
}

/// Returns the refusal of an expression that names the function `name`.
fn named(name: &str) -> Refusal {
    Refusal::NamesFunction {
        name: format!("${name}"),
    }
}

/// Returns how `op` is written, where an expression may not write it.
fn unwritten(op: BinaryOp) -> Option<&'static str> {
    match op {
        BinaryOp::Coalesce => Some("??"),
        BinaryOp::Default => Some("?:"),
        BinaryOp::Add
        | BinaryOp::Subtract
        | BinaryOp::Multiply
        | BinaryOp::Divide
        | BinaryOp::Modulo
        | BinaryOp::Equal
        | BinaryOp::NotEqual
        | BinaryOp::LessThan
        | BinaryOp::LessThanOrEqual
        | BinaryOp::GreaterThan
        | BinaryOp::GreaterThanOrEqual
        | BinaryOp::And
        | BinaryOp::Or
        | BinaryOp::Concatenate
        | BinaryOp::Range
        | BinaryOp::In
        | BinaryOp::ColonEqual
        | BinaryOp::FocusBind
        | BinaryOp::IndexBind
        | BinaryOp::Map
        | BinaryOp::Filter
        | BinaryOp::KeepArray
        | BinaryOp::ChainPipe => None,
    }
}
