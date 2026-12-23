// SPDX-License-Identifier: Apache-2.0
//! The trees that a tree holds, each one level down, and the names that a step of a path binds.

use std::iter;

use jsonata_core::ast::{AstNode, PathStep, Stage};

/// Returns the trees that `tree` holds one level down, in the order that the text writes
/// them: each step of a path, and what stands between its brackets, among them.
pub(crate) fn inside(tree: &AstNode) -> Vec<&AstNode> {
    match tree {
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
        | AstNode::Parent(_) => Vec::new(),
        AstNode::Path { steps } => steps
            .iter()
            .flat_map(|step| iter::once(&step.node).chain(brackets(&step.stages)))
            .collect(),
        AstNode::Binary { op: _, lhs, rhs } => vec![&**lhs, &**rhs],
        AstNode::Unary { op: _, operand } => vec![&**operand],
        AstNode::Function {
            name: _,
            args,
            is_builtin: _,
        } => args.iter().collect(),
        AstNode::Call { procedure, args } => iter::once(&**procedure).chain(args).collect(),
        AstNode::Lambda {
            params: _,
            body,
            signature: _,
            thunk: _,
        } => vec![&**body],
        AstNode::Array(items)
        | AstNode::ArrayGroup(items)
        | AstNode::Template(items)
        | AstNode::Block(items) => items.iter().collect(),
        AstNode::Object(pairs) => pairs.iter().flat_map(|(key, value)| [key, value]).collect(),
        AstNode::ObjectTransform { input, pattern } => iter::once(&**input)
            .chain(pattern.iter().flat_map(|(key, value)| [key, value]))
            .collect(),
        AstNode::Conditional {
            condition,
            then_branch,
            else_branch,
        } => [&**condition, &**then_branch]
            .into_iter()
            .chain(else_branch.as_deref())
            .collect(),
        AstNode::FunctionApplication(inner) => vec![&**inner],
        AstNode::Sort { input, terms } => iter::once(&**input)
            .chain(terms.iter().map(|(term, _)| term))
            .collect(),
        AstNode::Transform {
            location,
            update,
            delete,
        } => [&**location, &**update]
            .into_iter()
            .chain(delete.as_deref())
            .collect(),
    }
}

/// Returns the names that `step` binds: by `@`, then by `#` on the step, then by `#` after each
/// of its stages, in that order. The tree keeps no record of whether `@` or `#` was written
/// first on the step, so this is not always the order of the text.
pub(crate) fn bound_by(step: &PathStep) -> impl Iterator<Item = &String> {
    step.focus
        .iter()
        .chain(&step.index_var)
        .chain(step.stages.iter().filter_map(|stage| match stage {
            Stage::Index(name) => Some(name),
            Stage::Filter(_) | Stage::KeepArray => None,
        }))
}

/// Returns what stands between the brackets of a step, in `stages`, in the order that the
/// text writes them.
pub(crate) fn brackets<'a>(
    stages: impl IntoIterator<Item = &'a Stage>,
) -> impl Iterator<Item = &'a AstNode> {
    stages.into_iter().filter_map(|stage| match stage {
        Stage::Filter(inside) => Some(&**inside),
        Stage::KeepArray | Stage::Index(_) => None,
    })
}
