// SPDX-License-Identifier: Apache-2.0
//! What an expression gives, and what it reads, worked out from its tree form by form.

use std::collections::HashSet;
use std::iter;
use std::sync::Arc;

use jsonata_core::ast::{AstNode, BinaryOp, PathStep, Stage, UnaryOp};
use jsonata_core::evaluator::Evaluator;
use jsonata_core::value::JValue;
use serde_json::Value;

use crate::path::{Step, index, plain};
use crate::read::{Read, Within};
use crate::tree::inside;

/// What an expression gives, by the form of its tree. Each case holds what it is worked
/// out from, its operands, and says what it demands of them; each operand says what it
/// gives in turn, so that every tree that the expression holds is reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Gives {
    /// A path of keys and indexes: the value at the read, and no value where the read
    /// finds none.
    Read(Read),
    /// A literal: itself, always.
    Literal(Value),
    /// A test that two values are equal or that they differ, or `and`, or `or`: a boolean,
    /// always. Its operands may be anything.
    Boolean(Box<[Gives; 2]>),
    /// An ordering: a boolean, and no value where an operand gives none. Its operands are
    /// two numbers or two texts.
    Ordering(Box<[Gives; 2]>),
    /// A test of membership, `in`: a boolean, always, which is false where either side
    /// gives no value. Its left side takes neither a list nor an object, since `JSONata`
    /// compares a list or an object there by what it is and not by its value; its right
    /// side may be anything.
    Membership(Box<[Gives; 2]>),
    /// Arithmetic: a number, and no value where an operand gives none. Its operands are
    /// numbers: two, or one after `-`.
    Arithmetic(Vec<Gives>),
    /// A joining of text, by `&` or by a template of `JSONata`'s: a text, always, in which
    /// an operand that gives no value is empty. Its operands may be anything.
    Joining(Vec<Gives>),
    /// An object built key by key, each key written as a text: each with what it is given,
    /// and left out where that gives no value. Its values may be anything.
    Object(Vec<(String, Gives)>),
    /// A list built item by item: each item, left out where it gives no value, and spread
    /// into the list where it gives a list and is no list built in its place. Its items may
    /// be anything.
    List(Vec<Gives>),
    /// One of `JSONata`'s functions, named and not called, or a regular expression: a
    /// function, which no value of JSON is.
    Function,
    /// Anything else, with its operands, which may be anything; this is the one list of what
    /// gives anything:
    /// - a call of a function, written or made by `~>`, whose operands are what names its
    ///   function where that is read, and its arguments, and those of a `~>` its left operand
    ///   and its right;
    /// - a path with a step that is no key, brackets that hold no number, or a name bound by
    ///   `@` or `#`; and `*`, `**` and `%`;
    /// - a `$name` that names none of `JSONata`'s functions, or one that the expression binds;
    /// - a condition; a block of no expression or of more than one; a range, `??`, `?:` and
    ///   `:=`; a grouping, a sort and a transform; an object with a key that is not written as
    ///   a text;
    /// - `undefined`, and a numeral that JSON cannot hold;
    /// - a read where what it reads from is not known, as within a transform;
    /// - any other form of `jsonata-core`'s tree.
    ///
    /// What a call is evaluated at, which its function may take for a first argument that the
    /// call leaves out, is no operand: at the root, [`Expression::calls`](crate::Expression::calls)
    /// tells the call; within a step, the path's read up to that step reads what the call
    /// stands at; and within a filter, the filter's read of what it stands at, whole.
    Unknown(Vec<Gives>),
}

impl Gives {
    /// Returns each read that it is worked out from, in the order of its tree. It holds
    /// every read that an evaluation can make, or a read of what holds it, as `x` holds
    /// `x.a`, but the root that a call at the root takes for its first argument, which the
    /// call tells; and it can hold one that no evaluation makes.
    #[must_use]
    pub fn reads(&self) -> Vec<&Read> {
        let mut reads = Vec::new();
        self.gather(&mut reads);
        reads
    }

    /// Puts each read that it is worked out from in `reads`, in order.
    fn gather<'a>(&'a self, reads: &mut Vec<&'a Read>) {
        match self {
            Self::Read(read) => reads.push(read),
            Self::Literal(_) | Self::Function => {}
            Self::Boolean(operands) | Self::Ordering(operands) | Self::Membership(operands) => {
                for operand in &**operands {
                    operand.gather(reads);
                }
            }
            Self::Arithmetic(operands)
            | Self::Joining(operands)
            | Self::List(operands)
            | Self::Unknown(operands) => {
                for operand in operands {
                    operand.gather(reads);
                }
            }
            Self::Object(fields) => {
                for (_, value) in fields {
                    value.gather(reads);
                }
            }
        }
    }
}

/// Returns what `tree` gives, evaluated over the whole of a value.
pub(crate) fn gives(tree: &AstNode) -> Gives {
    Walk::of(tree).gives(tree, &Some(Within::default()))
}

/// Where a tree is evaluated: at what a read reaches, or at a place that is not known, as
/// inside a transform or after a step that is no key.
type At = Option<Within>;

/// A walk over a tree, which knows the names that the expression binds, so that a bound
/// name is not taken for `JSONata`'s function of that name.
pub(crate) struct Walk {
    /// The names that the expression binds.
    bound: HashSet<String>,
}

impl Walk {
    /// Returns the walk over `tree`, which knows the names that it binds.
    pub(crate) fn of(tree: &AstNode) -> Self {
        Self { bound: bound(tree) }
    }

    /// Returns whether the expression binds `name`.
    pub(crate) fn binds(&self, name: &str) -> bool {
        self.bound.contains(name)
    }

    /// Returns what `node` gives, evaluated at `at`.
    pub(crate) fn gives(&self, node: &AstNode, at: &At) -> Gives {
        match node {
            AstNode::String(text) => Gives::Literal(Value::String(text.clone())),
            AstNode::Number(number) => literal(*number),
            AstNode::Boolean(boolean) => Gives::Literal(Value::Bool(*boolean)),
            AstNode::Null => Gives::Literal(Value::Null),
            AstNode::Regex {
                pattern: _,
                flags: _,
            } => Gives::Function,
            AstNode::Name(key) => read(at, vec![Step::Key(key.clone())]),
            AstNode::Variable(name) if name.is_empty() => read(at, Vec::new()),
            AstNode::Variable(name) if self.function(name) => Gives::Function,
            AstNode::ParentVariable(name) if name.is_empty() => {
                read(&Some(Within::default()), Vec::new())
            }
            AstNode::Wildcard | AstNode::Descendant => Gives::Unknown(vec![read(at, Vec::new())]),
            AstNode::Parent(_) => Gives::Unknown(vec![read(&Some(Within::default()), Vec::new())]),
            AstNode::Path { steps } => self.path(steps, at),
            AstNode::Binary { op, lhs, rhs } => self.binary(*op, lhs, rhs, at),
            AstNode::Unary {
                op: UnaryOp::Negate,
                operand,
            } => Gives::Arithmetic(vec![self.gives(operand, at)]),
            AstNode::Function {
                name,
                args,
                is_builtin,
            } => {
                let named = (!is_builtin).then(|| read(at, vec![Step::Key(name.clone())]));
                self.call(named, args, at)
            }
            AstNode::Call { procedure, args } => {
                self.call(Some(self.gives(procedure, at)), args, at)
            }
            AstNode::Array(items) | AstNode::ArrayGroup(items) => Gives::List(self.all(items, at)),
            AstNode::Template(parts) => Gives::Joining(self.all(parts, at)),
            AstNode::Object(pairs) => self.object(pairs, at),
            AstNode::ObjectTransform { input, pattern } => self.over(
                input,
                pattern.iter().flat_map(|(key, value)| [key, value]),
                at,
            ),
            AstNode::Sort { input, terms } => {
                self.over(input, terms.iter().map(|(term, _)| term), at)
            }
            AstNode::Block(nodes) => match nodes.as_slice() {
                [one] => self.gives(one, at),
                none_or_more => Gives::Unknown(self.all(none_or_more, at)),
            },
            AstNode::FunctionApplication(inner) => self.gives(inner, at),
            AstNode::Transform {
                location: _,
                update: _,
                delete: _,
            } => Gives::Unknown(self.all(inside(node), &None)),
            AstNode::Variable(_)
            | AstNode::ParentVariable(_)
            | AstNode::Unary {
                op: UnaryOp::Not,
                operand: _,
            }
            | AstNode::Conditional {
                condition: _,
                then_branch: _,
                else_branch: _,
            }
            | AstNode::Undefined
            | AstNode::Placeholder
            | AstNode::Lambda {
                params: _,
                body: _,
                signature: _,
                thunk: _,
            } => Gives::Unknown(self.all(inside(node), at)),
        }
    }

    /// Returns what a grouping or a sort of `input` gives, evaluated at `at`: anything, with
    /// what `input` gives and what each of `each` gives, evaluated at each item of it.
    fn over<'a>(
        &self,
        input: &AstNode,
        each: impl IntoIterator<Item = &'a AstNode>,
        at: &At,
    ) -> Gives {
        let input = self.gives(input, at);
        let items = items(&input);
        Gives::Unknown(iter::once(input).chain(self.all(each, &items)).collect())
    }

    /// Returns what each of `nodes` gives, evaluated at `at`.
    fn all<'a>(&self, nodes: impl IntoIterator<Item = &'a AstNode>, at: &At) -> Vec<Gives> {
        nodes.into_iter().map(|node| self.gives(node, at)).collect()
    }

    /// Returns whether `name` is of one of `JSONata`'s functions, as `jsonata-core`
    /// evaluates a name that nothing binds, where the expression binds no name of it.
    fn function(&self, name: &str) -> bool {
        !self.binds(name)
            && Evaluator::new()
                .evaluate(&AstNode::Variable(name.to_owned()), &JValue::Null)
                .is_ok_and(|value| value.is_builtin())
    }

    /// Returns what `lhs` and `rhs`, joined by `op`, give, evaluated at `at`.
    fn binary(&self, op: BinaryOp, lhs: &AstNode, rhs: &AstNode, at: &At) -> Gives {
        let [lhs, rhs] = [lhs, rhs].map(|side| self.gives(side, at));
        match op {
            BinaryOp::Add
            | BinaryOp::Subtract
            | BinaryOp::Multiply
            | BinaryOp::Divide
            | BinaryOp::Modulo => Gives::Arithmetic(vec![lhs, rhs]),
            BinaryOp::Equal | BinaryOp::NotEqual | BinaryOp::And | BinaryOp::Or => {
                Gives::Boolean(Box::new([lhs, rhs]))
            }
            BinaryOp::LessThan
            | BinaryOp::LessThanOrEqual
            | BinaryOp::GreaterThan
            | BinaryOp::GreaterThanOrEqual => Gives::Ordering(Box::new([lhs, rhs])),
            BinaryOp::In => Gives::Membership(Box::new([lhs, rhs])),
            BinaryOp::Concatenate => Gives::Joining(vec![lhs, rhs]),
            BinaryOp::Range
            | BinaryOp::ColonEqual
            | BinaryOp::Coalesce
            | BinaryOp::Default
            | BinaryOp::ChainPipe
            | BinaryOp::FocusBind
            | BinaryOp::IndexBind
            | BinaryOp::Map
            | BinaryOp::Filter
            | BinaryOp::KeepArray => Gives::Unknown(vec![lhs, rhs]),
        }
    }

    /// Returns what a call gives, with `args`, evaluated at `at`, where `named` is what
    /// names its function, where that is read: anything, with `named` and what each argument
    /// gives.
    fn call(&self, named: Option<Gives>, args: &[AstNode], at: &At) -> Gives {
        Gives::Unknown(named.into_iter().chain(self.all(args, at)).collect())
    }

    /// Returns what an object built of `pairs` gives, evaluated at `at`: each key with what
    /// it is given, where each key is written as a text, and anything else.
    fn object(&self, pairs: &[(AstNode, AstNode)], at: &At) -> Gives {
        let written: Option<Vec<_>> = pairs
            .iter()
            .map(|(key, value)| {
                let AstNode::String(key) = key else {
                    return None;
                };
                Some((key.clone(), self.gives(value, at)))
            })
            .collect();
        written.map_or_else(
            || Gives::Unknown(self.all(pairs.iter().flat_map(|(key, value)| [key, value]), at)),
            Gives::Object,
        )
    }

    /// Returns what a path of `steps` gives, evaluated at `at`: its read, where its steps
    /// are keys and indexes alone; and else anything, with the read as far as it goes, what
    /// each step through which it does not go on gives where that step stands, and what
    /// stands between its brackets. What stands between brackets is evaluated within the
    /// read, which it shares; a filter that is no index works out its condition against what
    /// it stands at, so it gives the read of that, whole, beside what its condition gives, and
    /// `[]` and `#`, which keep what they stand at a list or number its items, each give the
    /// read of that, whole, too. `*` and `**` give the read of where they stand, `%` the read
    /// of the whole, which it may reach from a path that holds its own; a step that binds
    /// `@` ends the read at its input, from which the steps after it read; and `$$` after the
    /// first step, where it binds no name by `@`, ends the read so far and opens a read of the
    /// whole, which goes on through the keys and indexes after it, as it does where `$$`
    /// stands first.
    fn path(&self, steps: &[PathStep], at: &At) -> Gives {
        let mut reading = reach(steps, at).map(Arc::new);
        let mut count = 0;
        let mut operands = Vec::new();
        let mut keys_alone = true;
        for (number, step) in steps.iter().enumerate() {
            keys_alone &= plain(step);
            let node = &step.node;
            if number > 0 && whole_again(step) {
                keys_alone = false;
                operands.extend(reading.take().map(ended));
                reading = (steps.get(number..))
                    .and_then(|rest| reach(rest, at))
                    .map(Arc::new);
                count = 0;
            } else if !goes_on(step, number) {
                keys_alone = false;
                let here = if number == 0 {
                    at.clone()
                } else {
                    reading.as_ref().map(|read| Within::part(read, count))
                };
                operands.extend(reading.take().map(ended));
                operands.push(self.gives(node, &here));
            } else if matches!(node, AstNode::Name(_)) {
                count += 1;
            }
            if step.index_var.is_some() {
                let here = reading.as_ref().map(|read| Within::part(read, count));
                operands.push(read(&here, Vec::new()));
            }
            for stage in &step.stages {
                match stage {
                    Stage::Filter(between) if index(between).is_some() => count += 1,
                    Stage::Filter(between) => {
                        keys_alone = false;
                        let here = reading.as_ref().map(|read| Within::part(read, count));
                        operands.push(read(&here, Vec::new()));
                        operands.push(self.gives(between, &here));
                    }
                    Stage::KeepArray | Stage::Index(_) => {
                        keys_alone = false;
                        let here = reading.as_ref().map(|read| Within::part(read, count));
                        operands.push(read(&here, Vec::new()));
                    }
                }
            }
        }
        if let Some(read) = reading.map(ended) {
            if keys_alone {
                return read;
            }
            operands.push(read);
        }
        Gives::Unknown(operands)
    }
}

/// Returns what a path's `read` gives, once nothing more stands within it.
fn ended(read: Arc<Read>) -> Gives {
    Gives::Read(Arc::unwrap_or_clone(read))
}

/// Returns whether a path's read goes on through `step`, its step at `number`, counted
/// from 0: through a key, `$`, and `$$` as the first, where the step binds no name by `@`;
/// the steps after one that does read from its input.
fn goes_on(step: &PathStep, number: usize) -> bool {
    let node = &step.node;
    (number == 0 && whole_again(step))
        || (step.focus.is_none()
            && (matches!(node, AstNode::Name(_))
                || matches!(node, AstNode::Variable(name) if name.is_empty())))
}

/// Returns whether `step` reads the whole again: `$$`, where it binds no name by `@`.
fn whole_again(step: &PathStep) -> bool {
    step.focus.is_none() && matches!(&step.node, AstNode::ParentVariable(name) if name.is_empty())
}

/// Returns the read of the keys and indexes that `steps` read from what `at` reaches, up
/// to the first step through which the read does not go on: none where the first is one
/// that binds no name by `@`, or where `at` is not known and the path opens with no `$$`.
fn reach(steps: &[PathStep], at: &At) -> Option<Read> {
    let first = steps.first()?;
    let within = if matches!(&first.node, AstNode::ParentVariable(name) if name.is_empty()) {
        Within::default()
    } else {
        at.clone()?
    };
    let mut read = Vec::new();
    for (number, step) in steps.iter().enumerate() {
        if !goes_on(step, number) {
            if number == 0 && step.focus.is_none() {
                return None;
            }
            break;
        }
        if let AstNode::Name(key) = &step.node {
            read.push(Step::Key(key.clone()));
        }
        read.extend(
            step.stages
                .iter()
                .filter_map(|stage| match stage {
                    Stage::Filter(between) => index(between),
                    Stage::Index(_) | Stage::KeepArray => None,
                })
                .map(Step::Index),
        );
    }
    Some(Read::at(within, read))
}

/// Returns the read of `steps` from what `at` reaches, or anything where that is not known.
fn read(at: &At, steps: Vec<Step>) -> Gives {
    at.clone().map_or_else(
        || Gives::Unknown(Vec::new()),
        |within| Gives::Read(Read::at(within, steps)),
    )
}

/// Returns where the items of what `input` gives are, each of which a sort's terms and a
/// grouping's keys and values are evaluated at: known where `input` is a read.
fn items(input: &Gives) -> At {
    match input {
        Gives::Read(read) => Some(Within::reached(read)),
        Gives::Literal(_)
        | Gives::Boolean(_)
        | Gives::Ordering(_)
        | Gives::Membership(_)
        | Gives::Arithmetic(_)
        | Gives::Joining(_)
        | Gives::Object(_)
        | Gives::List(_)
        | Gives::Function
        | Gives::Unknown(_) => None,
    }
}

/// Returns the literal `number`, as [`number::json`] makes a JSON number of it, and anything
/// where it makes none.
fn literal(number: f64) -> Gives {
    number::json(number).map_or_else(
        || Gives::Unknown(Vec::new()),
        |number| Gives::Literal(Value::Number(number)),
    )
}

/// Returns the names that `tree` binds: by `:=`, and by `@` and `#`.
fn bound(tree: &AstNode) -> HashSet<String> {
    let mut names = HashSet::new();
    let mut trees = vec![tree];
    while let Some(tree) = trees.pop() {
        if let AstNode::Binary {
            op: BinaryOp::ColonEqual,
            lhs,
            rhs: _,
        } = tree
            && let AstNode::Variable(name) = &**lhs
        {
            names.insert(name.clone());
        }
        if let AstNode::Path { steps } = tree {
            for step in steps {
                names.extend(step.focus.iter().chain(&step.index_var).cloned());
                names.extend(step.stages.iter().filter_map(|stage| match stage {
                    Stage::Index(name) => Some(name.clone()),
                    Stage::Filter(_) | Stage::KeepArray => None,
                }));
            }
        }
        trees.extend(inside(tree));
    }
    names
}
