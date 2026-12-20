// SPDX-License-Identifier: Apache-2.0
//! What an expression may not write. A function, or the name of one of `JSONata`'s
//! functions that evaluates a text, reads the clock or draws at random: so the same reads
//! give the same value, wherever and whenever an expression is evaluated. And `??` and
//! `?:`: `JSONata`'s grammar reads the right side of each as all that follows it, and binds
//! each above `and` and `or`, where `jsonata-core` binds each below them and groups a chain
//! of them from the left, so one text would give two values.

use jsonata_core::ast::{AstNode, BinaryOp, Stage};

use crate::failure::Refusal;
use crate::tree::inside;

/// The functions that an expression never names: `$eval` evaluates a text, `$now` and
/// `$millis` read the clock, and `$random` and `$shuffle` draw at random.
const NEVER_NAMED: [&str; 5] = ["eval", "now", "millis", "random", "shuffle"];

/// The function that an expression names only as a call that writes one argument alone
/// between its parentheses, and that is never the function that `~>` calls, which gives
/// it one more: with a second argument, a picture, it takes from the clock each part of a
/// date above the largest that the picture gives.
const ONE_ARGUMENT: &str = "toMillis";

/// Returns why `tree` is refused, where it is: the first thing that it may not write that
/// a walk finds, from the root of the tree down, and from left to right.
pub(crate) fn refused(tree: &AstNode) -> Option<Refusal> {
    let mut trees = vec![tree];
    while let Some(tree) = trees.pop() {
        if let Some(refusal) = refusal(tree) {
            return Some(refusal);
        }
        trees.extend(inside(tree).into_iter().rev());
    }
    None
}

/// Returns why `tree` itself is refused, apart from the trees that it holds, where it is.
fn refusal(tree: &AstNode) -> Option<Refusal> {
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
        && (never(name) || (name == ONE_ARGUMENT && args.len() != 1))
    {
        return Some(named(name));
    }
    if let AstNode::Binary {
        op: BinaryOp::ChainPipe,
        lhs: _,
        rhs,
    } = tree
        && let AstNode::Function {
            name,
            args: _,
            is_builtin: true,
        } = &**rhs
        && name == ONE_ARGUMENT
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
