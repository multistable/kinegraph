// SPDX-License-Identifier: Apache-2.0
//! What an expression takes of the value that it is evaluated over, beside its reads:
//! each place that takes a context or the root whole, and each call that stands at the
//! root, which its function may take for its first argument.

use jsonata_core::ast::{AstNode, BinaryOp, PathStep};

use crate::gives::{Gives, Walk};
use crate::read::Within;
use crate::signature::Signature;
use crate::tree::{brackets, inside};

/// A place at which an expression takes a value whole, and not by a key: the root, which
/// is the value that it is evaluated over, or a context at the root, which is the root
/// itself, as it is outside every step of a path but the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Whole {
    /// `$` at the root, followed at once by no key. Within a step, `$` is the item that
    /// the step stands at, which is not the root.
    Context,
    /// `$$`, wherever it stands, followed at once by no key.
    Root,
    /// `*` at the root.
    Wildcard,
    /// `**` at the root.
    Descendants,
    /// `%`, wherever it stands: it may reach the root.
    Parent,
}

/// A call that stands at the root, written or made by `~>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The function that it calls.
    function: Function,
    /// What each argument gives, the value of a `~>` first.
    given: Vec<Gives>,
}

impl Call {
    /// Returns the function that it calls.
    #[must_use]
    pub const fn function(&self) -> Function {
        self.function
    }

    /// Returns what each argument gives, at the root: the value of a `~>` first, and the
    /// arguments written between the parentheses after it.
    #[must_use]
    pub fn given(&self) -> &[Gives] {
        &self.given
    }
}

/// The function that a call calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    /// One of `JSONata`'s, written by its own name, which the expression binds to nothing.
    Own(&'static Signature),
    /// Any other: a name that the expression binds, or what an expression gives.
    Otherwise,
}

/// Where a tree stands: at the root, or within a step, where its context is an item.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stands {
    /// At the root, outside every step of a path but the first.
    Root,
    /// Within a step, a filter, a sort's term, a grouping's keys and values, a transform or
    /// a function.
    Inside,
}

/// What a walk over an expression finds.
pub(crate) struct Places {
    /// The walk that works out what an argument gives.
    walk: Walk,
    /// Each place that takes a value whole, in the order of the tree.
    pub(crate) whole: Vec<Whole>,
    /// Each call at the root, in the order of the tree: each before what it holds.
    pub(crate) calls: Vec<Call>,
}

impl Places {
    /// Returns what a walk over `tree` finds.
    pub(crate) fn of(tree: &AstNode) -> Self {
        let mut places = Self {
            walk: Walk::of(tree),
            whole: Vec::new(),
            calls: Vec::new(),
        };
        places.visit(tree, Stands::Root);
        places
    }

    /// Visits `node`, which stands where `stands` says.
    fn visit(&mut self, node: &AstNode, stands: Stands) {
        let root = stands == Stands::Root;
        match node {
            AstNode::Variable(name) if name.is_empty() && root => self.whole.push(Whole::Context),
            AstNode::ParentVariable(name) if name.is_empty() => self.whole.push(Whole::Root),
            AstNode::Wildcard if root => self.whole.push(Whole::Wildcard),
            AstNode::Descendant if root => self.whole.push(Whole::Descendants),
            AstNode::Parent(_) => self.whole.push(Whole::Parent),
            AstNode::Path { steps } => self.path(steps, stands),
            AstNode::Function {
                name,
                args,
                is_builtin: _,
            } => self.apply(self.own(name), None, None, args, stands),
            AstNode::Call { procedure, args } => {
                self.apply(Function::Otherwise, None, Some(procedure), args, stands);
            }
            AstNode::Binary {
                op: BinaryOp::ChainPipe,
                lhs,
                rhs,
            } => self.chain(lhs, rhs, stands),
            AstNode::Sort { input, terms } => {
                self.visit(input, stands);
                self.all(terms.iter().map(|(term, _)| term), Stands::Inside);
            }
            AstNode::ObjectTransform { input, pattern } => {
                self.visit(input, stands);
                self.all(
                    pattern.iter().flat_map(|(key, value)| [key, value]),
                    Stands::Inside,
                );
            }
            AstNode::Transform {
                location: _,
                update: _,
                delete: _,
            }
            | AstNode::Lambda {
                params: _,
                body: _,
                signature: _,
                thunk: _,
            } => self.all(inside(node), Stands::Inside),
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
            | AstNode::Binary {
                op: _,
                lhs: _,
                rhs: _,
            }
            | AstNode::Unary { op: _, operand: _ }
            | AstNode::Array(_)
            | AstNode::ArrayGroup(_)
            | AstNode::Template(_)
            | AstNode::Block(_)
            | AstNode::Object(_)
            | AstNode::Conditional {
                condition: _,
                then_branch: _,
                else_branch: _,
            }
            | AstNode::FunctionApplication(_) => self.all(inside(node), stands),
        }
    }

    /// Visits each of `nodes`, which stand where `stands` says.
    fn all<'a>(&mut self, nodes: impl IntoIterator<Item = &'a AstNode>, stands: Stands) {
        for node in nodes {
            self.visit(node, stands);
        }
    }

    /// Visits a path of `steps`: its first step stands where the path does, and each step
    /// after it, and what stands between its brackets, stands within it. `$` and `$$` take
    /// their value whole where no key follows them at once, an index or a filter between.
    fn path(&mut self, steps: &[PathStep], stands: Stands) {
        for (number, step) in steps.iter().enumerate() {
            let keyed = step.stages.is_empty()
                && step.focus.is_none()
                && step.index_var.is_none()
                && steps
                    .get(number + 1)
                    .is_some_and(|next| matches!(next.node, AstNode::Name(_)));
            let node = &step.node;
            if matches!(node, AstNode::Variable(name) if name.is_empty()) {
                if stands == Stands::Root && number == 0 && !keyed {
                    self.whole.push(Whole::Context);
                }
            } else if matches!(node, AstNode::ParentVariable(name) if name.is_empty()) {
                if !keyed {
                    self.whole.push(Whole::Root);
                }
            } else {
                self.visit(node, if number == 0 { stands } else { Stands::Inside });
            }
            self.all(brackets(&step.stages), Stands::Inside);
        }
    }

    /// Visits `lhs ~> rhs`, which calls what `rhs` names with the value of `lhs` first,
    /// and the arguments that `rhs` writes after it.
    fn chain(&mut self, lhs: &AstNode, rhs: &AstNode, stands: Stands) {
        let (function, args, procedure): (Function, &[AstNode], Option<&AstNode>) = match rhs {
            AstNode::Function {
                name,
                args,
                is_builtin: _,
            } => (self.own(name), args, None),
            AstNode::Call { procedure, args } => (Function::Otherwise, args, Some(procedure)),
            AstNode::Variable(name) if !name.is_empty() => (self.own(name), &[], None),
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
            | AstNode::Parent(_)
            | AstNode::Path { steps: _ }
            | AstNode::Binary {
                op: _,
                lhs: _,
                rhs: _,
            }
            | AstNode::Unary { op: _, operand: _ }
            | AstNode::Lambda {
                params: _,
                body: _,
                signature: _,
                thunk: _,
            }
            | AstNode::Array(_)
            | AstNode::ArrayGroup(_)
            | AstNode::Template(_)
            | AstNode::Block(_)
            | AstNode::Object(_)
            | AstNode::ObjectTransform {
                input: _,
                pattern: _,
            }
            | AstNode::Conditional {
                condition: _,
                then_branch: _,
                else_branch: _,
            }
            | AstNode::FunctionApplication(_)
            | AstNode::Sort { input: _, terms: _ }
            | AstNode::Transform {
                location: _,
                update: _,
                delete: _,
            } => (Function::Otherwise, &[], Some(rhs)),
        };
        self.apply(function, Some(lhs), procedure, args, stands);
    }

    /// Visits a call of `function`, by `procedure` where an expression gives it, with
    /// `first`, the value of a `~>`, before `args`, and notes it where it stands at the root.
    fn apply(
        &mut self,
        function: Function,
        first: Option<&AstNode>,
        procedure: Option<&AstNode>,
        args: &[AstNode],
        stands: Stands,
    ) {
        if stands == Stands::Root {
            self.call(function, first, args);
        }
        self.all(first.into_iter().chain(procedure).chain(args), stands);
    }

    /// Notes a call at the root of `function`, with `first`, the value of a `~>`, before
    /// `args`.
    fn call(&mut self, function: Function, first: Option<&AstNode>, args: &[AstNode]) {
        let root = Some(Within::default());
        let given = first
            .into_iter()
            .chain(args)
            .map(|arg| self.walk.gives(arg, &root))
            .collect();
        self.calls.push(Call { function, given });
    }

    /// Returns the function that `name` names: one of `JSONata`'s, where the expression
    /// binds no name of it.
    fn own(&self, name: &str) -> Function {
        Signature::of(name)
            .filter(|_| !self.walk.binds(name))
            .map_or(Function::Otherwise, Function::Own)
    }
}
