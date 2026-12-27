// SPDX-License-Identifier: Apache-2.0
//! What an expression may not write. A function, or the name of one of `JSONata`'s
//! functions that evaluates a text, reads the clock or draws at random: so the same reads
//! give the same value, wherever and whenever an expression is evaluated. And `??` and
//! `?:`: `JSONata`'s grammar reads the right side of each as all that follows it, and binds
//! each above `and` and `or`, where `jsonata-core` binds each below them and groups a chain
//! of them from the left, so one text would give two values. And, before what it may not
//! write and its depth are judged, a `:=` that binds no name: its left side is no `$name`,
//! which `JSONata`'s parser does not read, or is `$$` or a name with `[]`, which `jsonata-core`
//! cannot bind; it is refused as the parse refuses it, with `S0212`. And a name of those
//! functions bound by the first of two binds of one step, which the tree no longer holds: it
//! is found in the text's tokens. And, as unread, a `..` that is no item of a list, which
//! `JSONata`'s array constructor alone reads, or that the two parsers group otherwise.

use jsonata_core::ast::{AstNode, BinaryOp};
use jsonata_core::parser::{self, Token};

use crate::failure::{Refusal, Unread};
use crate::tree::{bound_by, inside};

/// The functions that an expression never names: `$eval` evaluates a text, `$now` and
/// `$millis` read the clock, and `$random` and `$shuffle` draw at random.
const NEVER_NAMED: [&str; 5] = ["eval", "now", "millis", "random", "shuffle"];

/// The function that an expression names only as a call that writes one argument alone
/// between its parentheses, and that stands nowhere in the right operand of a `~>`, which
/// may give it one more: with a second argument, a picture, it takes from the clock each
/// part of a date above the largest that the picture gives.
const ONE_ARGUMENT: &str = "toMillis";

/// Where a tree stands beside each `~>`, as the walk meets it: in the right operand of one,
/// as the parser groups the text, or elsewhere. Not where a tree stands beside a step, which
/// the walk of the places that take a value whole asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chain {
    /// In the right operand of a `~>`, however deep.
    InRightOperand,
    /// Outside the right operand of every `~>`.
    Elsewhere,
}

/// Where a tree stands beside a list, as the walk of the ranges meets it: an item of a list,
/// written between its brackets, or elsewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    /// An item of a list, `[…]` or `.[…]`, and no deeper.
    Item,
    /// Anywhere else.
    Elsewhere,
}

/// Returns why `tree` is refused, where it is: the first thing that it may not write that
/// the walk meets. The walk goes depth first and from left to right, and meets each tree
/// before the trees that it holds: a path's names, bound by `@` and `#`, are its own, and
/// are met before its steps.
pub(crate) fn refused(tree: &AstNode) -> Option<Refusal> {
    let mut trees = vec![(tree, Chain::Elsewhere)];
    while let Some((tree, chain)) = trees.pop() {
        if let Some(refusal) = refusal(tree, chain) {
            return Some(refusal);
        }
        if let AstNode::Binary {
            op: BinaryOp::ChainPipe,
            lhs,
            rhs,
        } = tree
        {
            trees.extend([(&**rhs, Chain::InRightOperand), (&**lhs, chain)]);
        } else {
            trees.extend(inside(tree).into_iter().rev().map(|inner| (inner, chain)));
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

/// Returns the refusal of a name of a function that an expression never names, or of
/// `$toMillis`, that `text` binds with `@` or `#` and that its tree no longer holds:
/// `jsonata-core`'s pass after its parse keeps the later of two binds of one step alone, as
/// `JSONata` does, so the name of the first is found in the tokens of the text, a mark and then
/// the name. The refusal is the one that a bind of the name alone is given. The tokens are
/// read only where the walk of the tree refused nothing and the text holds either mark, since
/// reading them parses the text a second time.
pub(crate) fn bound_and_dropped(text: &str) -> Option<Refusal> {
    if !text.contains(['@', '#']) {
        return None;
    }
    parser::trace(text)
        .tokens
        .windows(2)
        .find_map(|pair| match pair {
            [mark, bound] if matches!(mark.token, Token::At | Token::Hash) => {
                let Token::Variable(name) = &bound.token else {
                    return None;
                };
                (never(name) || name == ONE_ARGUMENT).then(|| named(name))
            }
            _ => None,
        })
}

/// Returns the refusal of `tree` where it holds a `..` that is no item of a list: `JSONata`'s
/// array constructor alone reads `..`, as an item, so `JSONata` reads no other, where
/// `jsonata-core` reads it as an operator in any operand. One that the two group otherwise is
/// refused too: `JSONata` reads the whole item before a `..` and the whole after it, where
/// `jsonata-core` binds `..` tighter than a `:=`, a condition's `?` and `:`, `??` and `?:`, its
/// only operators that bind no tighter than `..`, and so puts a `..` beside one under it.
/// `JSONata` reads `[$x := 1..3]` as `($x := 1)..3` and `[c ? 1 : 2..3]` as `(c ? 1 : 2)..3`,
/// where `jsonata-core` reads `$x := (1..3)` and `c ? 1 : (2..3)`, so one text would give two
/// values. Every other operator binds tighter than `..` in both, and the two group it alike.
/// The refusal holds no code: `JSONata` says
/// `S0201` of such a text at the root of its parse and `S0202` within brackets, by where its
/// own parse stops; nor a place, which the tree does not carry.
pub(crate) fn ranges_out_of_a_list(tree: &AstNode) -> Option<Refusal> {
    let mut trees = vec![(tree, Standing::Elsewhere)];
    while let Some((tree, standing)) = trees.pop() {
        if standing == Standing::Elsewhere
            && let AstNode::Binary {
                op: BinaryOp::Range,
                lhs: _,
                rhs: _,
            } = tree
        {
            return Some(Refusal::Unread(Unread {
                code: None,
                at: None,
            }));
        }
        let held = if matches!(tree, AstNode::Array(_) | AstNode::ArrayGroup(_)) {
            Standing::Item
        } else {
            Standing::Elsewhere
        };
        trees.extend(inside(tree).into_iter().map(|inner| (inner, held)));
    }
    None
}

/// Returns why `tree` itself is refused, apart from the trees that it holds, where it is
/// beside each `~>`, as `chain` says.
fn refusal(tree: &AstNode, chain: Chain) -> Option<Refusal> {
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
            || (name == ONE_ARGUMENT && (args.len() != 1 || chain == Chain::InRightOperand)))
    {
        return Some(named(name));
    }
    let AstNode::Path { steps } = tree else {
        return None;
    };
    steps
        .iter()
        .flat_map(bound_by)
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
