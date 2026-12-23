// SPDX-License-Identifier: Apache-2.0
//! What an expression takes whole, judged wherever it stands (document §4, §7 item 15; types
//! §2.4): it takes nothing of what it is given but by the key of a source. `$` at the whole and
//! `$$` anywhere are followed at once by a key, `*` and `**` stand within a step and not at the
//! whole, and `%` stands nowhere, as [`Expression::whole`] tells each place that takes a value
//! whole. A call that stands at the whole is written by the own name of one of `JSONata`'s
//! functions, and does not take the whole for its first argument, as its
//! [`jsonata::Signature`] answers from what each argument may hold ([`holds`]). The call is
//! refused as not checked where the answer turns on an argument that this build does not type:
//! a read, which may hold any value of JSON or none, and what the mechanism gives as anything,
//! which may hold a function too, as [`Gives::Unknown`] lists it; a call and a condition are
//! two examples. Only a function with a parameter that takes the context can be so refused,
//! and the finding tells the way on: written as a step after a value, the call never takes the
//! whole, and works on that value or on its first argument (types §2.4).
//! `steps` alone is no source, and neither is a node: [`stops`] judges a read that takes either
//! whole, as a filter, `[]`, `#`, a grouping, an order, a wildcard and a call written as a step
//! after it each read it, or steps on from it by an index, and `reads.rs` what else a read
//! names.

use graphs::Rule;
use jsonata::{Call, Expression, Function, Gives, Step, TakesContext, Type, Types, Whole};
use pointer::Pointer;

use crate::findings::Findings;

/// What is no source alone, so that a read neither stops at it nor steps on from it but by
/// the key that follows (document §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Alone {
    /// `steps`, which a node's id follows.
    Steps,
    /// A node, which one of its fields follows.
    Node,
}

/// Returns the rule and the sentence of the finding of a read that steps on by `next` from what
/// is no source `alone`: none where `next` is a key.
pub(super) fn stops(alone: Alone, next: Option<&Step>) -> Option<(Rule, String)> {
    let alone = match alone {
        Alone::Steps => "\"steps\" alone is no source: a read names a node's id at once after it",
        Alone::Node => {
            "A node is no source alone: a read names one of its fields at once after its id"
        }
    };
    let message = match next {
        Some(Step::Key(_)) => return None,
        Some(Step::Index(_)) => format!("{alone}, and this one writes an index there."),
        None => format!("{alone}, and this one names none."),
    };
    Some((Rule::NoSource, message))
}

/// Adds a finding at `at` of each place at which `expression` takes a value whole, and of each
/// call at the whole that takes it, may take it, or is written otherwise than by its function's
/// own name.
pub(crate) fn judge(findings: &mut Findings, at: &Pointer, expression: &Expression) {
    for place in expression.whole() {
        findings.add(at.clone(), Rule::NoSource, taken(place).to_owned());
    }
    for call in expression.calls() {
        if let Some((rule, message)) = called(&call) {
            findings.add(at.clone(), rule, message);
        }
    }
}

/// Returns the finding of a place that takes `place` whole.
const fn taken(place: Whole) -> &'static str {
    match place {
        Whole::Context => {
            "A read names a source: \"$\" at the whole of what an expression is given is \
             followed at once by the key of one, as in $.input, and this one is not."
        }
        Whole::Root => {
            "A read names a source: \"$$\" is followed at once by the key of one, as in \
             $$.input, and this one is not."
        }
        Whole::Wildcard => {
            "A read names a source: \"*\" stands within a step, and not at the whole of what \
             an expression is given, and this one stands there."
        }
        Whole::Descendants => {
            "A read names a source: \"**\" stands within a step, and not at the whole of what \
             an expression is given, and this one stands there."
        }
        Whole::Parent => {
            "An expression writes no \"%\" as a step: it reads what holds the value that it is \
             at, and so can climb out of a source."
        }
    }
}

/// Returns the rule and the sentence of the finding of `call`, which stands at the whole of what
/// an expression is given, where its function takes that whole for its first argument, may take
/// it, which this build does not check, or is not one of `JSONata`'s written by its own name;
/// none where it is one that takes it not.
fn called(call: &Call) -> Option<(Rule, String)> {
    let Function::Own(signature) = call.function() else {
        let message = "A call at the whole of what an expression is given names one of JSONata's \
                       functions by its own name, which the expression binds to nothing, and \
                       this one does not: the check follows no other name or expression to its \
                       function.";
        return Some((Rule::ExpressionNotAllowed, message.to_owned()));
    };
    let written: Vec<Types> = call.given().iter().map(holds).collect();
    let name = signature.name();
    match signature.takes_context(&written) {
        TakesContext::No => None,
        TakesContext::Yes => Some((
            Rule::NoSource,
            format!(
                "A call at the whole of what an expression is given writes each argument that its \
             function requires, each where its parameter stands, so that it does not take that \
             whole for its first argument, and this call of ${name} takes it (types §2.4)."
            ),
        )),
        TakesContext::Undecided => Some((
            Rule::NotChecked,
            format!(
                "This build does not check whether this call of ${name} takes the whole of what \
             the expression is given for its first argument, which the types of its arguments \
             decide (types §2.4). Written as a step after a value, as in \
             input.text.${name}(…), the call never takes the whole: it works on that value, or \
             on its first argument where the arguments written fit its function's places from \
             the first; and a read in its arguments starts within that value, so a source is \
             read there after $$."
            ),
        )),
    }
}

/// Returns what an argument that gives `given` may hold, as the mechanism says it: a literal,
/// its own type; one of `JSONata`'s functions named and not called, a function; a read, any
/// value of JSON or none, since it reads the value that the expression is given; each form
/// that always gives one type, that type, and none too where it says that it may give none;
/// and anything else, anything, a function among them.
fn holds(given: &Gives) -> Types {
    match given {
        Gives::Literal(value) => Types::of(value),
        Gives::Function => Type::Function.into(),
        Gives::Read(_) => Types::JSON,
        Gives::Boolean(_) | Gives::Membership(_) => Type::Boolean.into(),
        Gives::Ordering(_) => Types::from_iter([Type::Boolean, Type::Missing]),
        Gives::Arithmetic(_) => Types::from_iter([Type::Number, Type::Missing]),
        Gives::Joining(_) => Type::String.into(),
        Gives::Object(_) => Type::Object.into(),
        Gives::List(_) => Type::Array.into(),
        Gives::Unknown(_) => Types::ANY,
    }
}
