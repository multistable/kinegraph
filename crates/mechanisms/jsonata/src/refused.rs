// SPDX-License-Identifier: Apache-2.0
//! What an expression may not write: `??` and `?:`. `JSONata`'s grammar reads the right
//! side of each as all that follows it, and binds each above `and` and `or`, where
//! `jsonata-core` binds each below them and groups a chain of them from the left: so one
//! text would give two values.

use jsonata_core::ast::{AstNode, BinaryOp};

use crate::failure::Refusal;
use crate::tree::inside;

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
    let AstNode::Binary { op, lhs: _, rhs: _ } = tree else {
        return None;
    };
    unwritten(*op).map(|operator| Refusal::WritesOperator {
        operator: operator.to_owned(),
    })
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
