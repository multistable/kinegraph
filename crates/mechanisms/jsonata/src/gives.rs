// SPDX-License-Identifier: Apache-2.0
//! What an expression gives, and what it reads, worked out from its tree form by form.

use std::collections::HashSet;
use std::iter;

use jsonata_core::ast::{AstNode, BinaryOp, PathStep, Stage, UnaryOp};
use serde_json::{Number, Value};

use crate::functions::{Function, Passed, function};
use crate::path::{Step, index, plain};
use crate::tree::inside;
use crate::value::whole;

/// One place at which an expression reads from the value that it is evaluated over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Read {
    /// The keys and indexes that lead from the whole of the value to what the read starts
    /// from: each value that they reach, and each item of a list among those, as inside a
    /// step's brackets. Empty where it starts from the whole.
    pub within: Vec<Step>,
    /// The keys and indexes read from there, in order. Empty where the read is of what it
    /// starts from, as `$` is.
    pub steps: Vec<Step>,
}

impl Read {
    /// Returns the keys and indexes that lead from the whole to what the read reaches.
    fn place(&self) -> Vec<Step> {
        self.within.iter().chain(&self.steps).cloned().collect()
    }
}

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
    /// gives no value. Its left operand is a value that is neither a list nor an object,
    /// since `JSONata` compares a list or an object there by what it is and not by its
    /// value; its right operand may be anything.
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
    /// A call of one of `JSONata`'s functions, which gives what the function gives, with
    /// its arguments in order: the context first, where the call leaves out a first
    /// parameter that the context stands for. Each argument is what its parameter takes.
    Call(&'static Function, Vec<Gives>),
    /// One of `JSONata`'s functions, named and not called, or a regular expression: a
    /// function, which no value of JSON is.
    Function,
    /// Anything else, with its operands, which may be anything.
    Unknown(Vec<Gives>),
}

impl Gives {
    /// Returns each read that it is worked out from, in the order of its tree.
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
            | Self::Call(_, operands)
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
    Walk { bound: bound(tree) }.gives(tree, Some(&[]))
}

/// Where a tree is evaluated: at what these keys and indexes reach from the whole, or at a
/// place that is not known, as inside a transform or after a step that is no key.
type At<'a> = Option<&'a [Step]>;

/// A walk over a tree, which knows the names that the expression binds, so that a call of
/// one is not taken for a call of `JSONata`'s function of that name.
struct Walk {
    /// The names that the expression binds.
    bound: HashSet<String>,
}

impl Walk {
    /// Returns what `node` gives, evaluated at `at`.
    fn gives(&self, node: &AstNode, at: At<'_>) -> Gives {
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
            AstNode::Variable(name) => match self.function(name) {
                Some(_) => Gives::Function,
                None => Gives::Unknown(Vec::new()),
            },
            AstNode::ParentVariable(name) if name.is_empty() => read(Some(&[]), Vec::new()),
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
            } => self.call(is_builtin.then_some(name.as_str()), args, at),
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
            } => Gives::Unknown(self.all(inside(node), None)),
            AstNode::ParentVariable(_)
            | AstNode::Unary {
                op: UnaryOp::Not,
                operand: _,
            }
            | AstNode::Call {
                procedure: _,
                args: _,
            }
            | AstNode::Conditional {
                condition: _,
                then_branch: _,
                else_branch: _,
            }
            | AstNode::Undefined
            | AstNode::Placeholder
            | AstNode::Wildcard
            | AstNode::Descendant
            | AstNode::Parent(_)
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
        at: At<'_>,
    ) -> Gives {
        let input = self.gives(input, at);
        let items = items(&input);
        Gives::Unknown(
            iter::once(input)
                .chain(self.all(each, items.as_deref()))
                .collect(),
        )
    }

    /// Returns what each of `nodes` gives, evaluated at `at`.
    fn all<'a>(&self, nodes: impl IntoIterator<Item = &'a AstNode>, at: At<'_>) -> Vec<Gives> {
        nodes.into_iter().map(|node| self.gives(node, at)).collect()
    }

    /// Returns `JSONata`'s function named `name`, where the expression binds no name of it.
    fn function(&self, name: &str) -> Option<&'static Function> {
        function(name).filter(|_| !self.bound.contains(name))
    }

    /// Returns what `lhs` and `rhs`, joined by `op`, give, evaluated at `at`.
    fn binary(&self, op: BinaryOp, lhs: &AstNode, rhs: &AstNode, at: At<'_>) -> Gives {
        if matches!(op, BinaryOp::ChainPipe) {
            return self.chain(lhs, rhs, at);
        }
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

    /// Returns what `lhs ~> rhs` gives, evaluated at `at`: a call of `JSONata`'s function
    /// on the right, with what the left gives as its first argument.
    fn chain(&self, lhs: &AstNode, rhs: &AstNode, at: At<'_>) -> Gives {
        let first = self.gives(lhs, at);
        if let AstNode::Function {
            name,
            args,
            is_builtin: true,
        } = rhs
            && let Some(function) = self.function(name)
        {
            return Gives::Call(
                function,
                iter::once(first).chain(self.all(args, at)).collect(),
            );
        }
        if let AstNode::Variable(name) = rhs
            && let Some(function) = self.function(name)
        {
            return Gives::Call(function, vec![first]);
        }
        Gives::Unknown(vec![first, self.gives(rhs, at)])
    }

    /// Returns what a call gives, with `args`, evaluated at `at`, where `name` is the
    /// function that it names with its `$`, and `None` where it writes the name without
    /// one. A call that names no function of `JSONata`'s gives anything.
    fn call(&self, name: Option<&str>, args: &[AstNode], at: At<'_>) -> Gives {
        let mut arguments = self.all(args, at);
        let Some(function) = name.and_then(|name| self.function(name)) else {
            return Gives::Unknown(arguments);
        };
        let context = function
            .parameters
            .first()
            .is_some_and(|first| matches!(first.passed, Passed::OrContext));
        if context && args.len() < function.needed() {
            arguments.insert(0, read(at, Vec::new()));
        }
        Gives::Call(function, arguments)
    }

    /// Returns what an object built of `pairs` gives, evaluated at `at`: each key with what
    /// it is given, where each key is written as a text, and anything else.
    fn object(&self, pairs: &[(AstNode, AstNode)], at: At<'_>) -> Gives {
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
    /// are keys and indexes alone; and else anything, with what each step that is no key
    /// gives, what stands between its brackets, and the read as far as it is known.
    fn path(&self, steps: &[PathStep], at: At<'_>) -> Gives {
        let mut operands = Vec::new();
        let mut reached: Option<Read> = None;
        let mut keys_alone = true;
        for (number, step) in steps.iter().enumerate() {
            let first = number == 0;
            keys_alone &= plain(step);
            let node = &step.node;
            if let AstNode::Name(key) = node {
                if first {
                    reached = from(at);
                }
                if let Some(read) = &mut reached {
                    read.steps.push(Step::Key(key.clone()));
                }
            } else if let AstNode::Variable(name) = node
                && name.is_empty()
            {
                if first {
                    reached = from(at);
                }
            } else if let AstNode::ParentVariable(name) = node
                && name.is_empty()
                && first
            {
                reached = Some(Read::default());
            } else {
                keys_alone = false;
                let so_far = reached.take();
                let here = if first {
                    at.map(<[Step]>::to_vec)
                } else {
                    so_far.as_ref().map(Read::place)
                };
                operands.extend(so_far.map(Gives::Read));
                if !matches!(
                    node,
                    AstNode::Wildcard | AstNode::Descendant | AstNode::Parent(_)
                ) {
                    operands.push(self.gives(node, here.as_deref()));
                }
            }
            for stage in &step.stages {
                let Stage::Filter(between) = stage else {
                    keys_alone = false;
                    continue;
                };
                if let Some(number) = index(between) {
                    if let Some(read) = &mut reached {
                        read.steps.push(Step::Index(number));
                    }
                } else {
                    keys_alone = false;
                    let here = reached.as_ref().map(Read::place);
                    operands.push(self.gives(between, here.as_deref()));
                }
            }
        }
        if let Some(read) = reached {
            if keys_alone {
                return Gives::Read(read);
            }
            operands.push(Gives::Read(read));
        }
        Gives::Unknown(operands)
    }
}

/// Returns the read of `steps` from what `at` reaches, or anything where that is not known.
fn read(at: At<'_>, steps: Vec<Step>) -> Gives {
    from(at).map_or_else(
        || Gives::Unknown(Vec::new()),
        |mut read| {
            read.steps = steps;
            Gives::Read(read)
        },
    )
}

/// Returns the read that starts from what `at` reaches, with no step yet.
fn from(at: At<'_>) -> Option<Read> {
    at.map(|within| Read {
        within: within.to_vec(),
        steps: Vec::new(),
    })
}

/// Returns where the items of what `input` gives are, each of which a sort's terms and a
/// grouping's keys and values are evaluated at: known where `input` is a read.
fn items(input: &Gives) -> Option<Vec<Step>> {
    match input {
        Gives::Read(read) => Some(read.place()),
        Gives::Literal(_)
        | Gives::Boolean(_)
        | Gives::Ordering(_)
        | Gives::Membership(_)
        | Gives::Arithmetic(_)
        | Gives::Joining(_)
        | Gives::Object(_)
        | Gives::List(_)
        | Gives::Call(_, _)
        | Gives::Function
        | Gives::Unknown(_) => None,
    }
}

/// Returns the literal `number`, as a whole number where it is one.
fn literal(number: f64) -> Gives {
    whole(number)
        .map(Number::from)
        .or_else(|| Number::from_f64(number))
        .map_or_else(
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
