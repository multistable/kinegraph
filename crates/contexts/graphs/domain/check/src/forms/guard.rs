// SPDX-License-Identifier: Apache-2.0
//! A guard (document §4), judged where it stands and given as it was judged: an expression,
//! written as one with `lang` beside it or not, or a predicate, an object with the key `op`.
//!
//! A predicate is built within the bounds of a predicate and of a pattern (bounds §2): each
//! subject a path, parsed within the bounds of an expression; each value of the form that its
//! operator takes, a literal holding no object with `$expr`; `and` and `or` joining two
//! predicates or more. A predicate past its depth is found at the one that would be one level
//! too deep, and what joins it is not judged again. A guard in CEL is refused, since this build
//! does not check one.

use graphs::Rule;
use graphs::bounds::{MOST_PATTERN_BUILT, MOST_PATTERN_CHARACTERS, MOST_PREDICATE_DEPTH};
use jsonata::Path;
use pointer::Pointer;
use predicate::{Bounds, Comparand, Pattern, Predicate, Refusal, Test};
use serde_json::{Map, Value};

use super::takes::{self, Because, Takes};
use super::{bounds, expression, grouped, refused};
use crate::findings::{Findings, Object, Refused};
use crate::graph::Guard;

/// An operator of a predicate, by what stands beside it (document §4).
#[derive(Debug, Clone, Copy)]
enum Operator {
    /// `and`.
    And,
    /// `or`.
    Or,
    /// `not`.
    Not,
    /// A test of a subject against what stands beside it.
    Tests(Against),
}

/// What a test of a subject stands against, and so which test it is.
#[derive(Debug, Clone, Copy)]
enum Against {
    /// `equals`, `not_equals`, `contains` or `not_contains`: a literal.
    Literal(fn(Value) -> Test),
    /// One of the four comparisons: a number or a text.
    Comparand(fn(Comparand) -> Test),
    /// `in` or `not_in`: a list of literals.
    Literals(fn(Vec<Value>) -> Test),
    /// `starts_with` or `ends_with`: a text.
    Text(fn(String) -> Test),
    /// `matches`: a pattern.
    Pattern,
    /// The last six: nothing.
    Nothing(fn() -> Test),
}

/// Returns the operators, by name (document §4).
fn operators() -> [(&'static str, Operator); 22] {
    [
        ("and", Operator::And),
        ("or", Operator::Or),
        ("not", Operator::Not),
        ("equals", Operator::Tests(Against::Literal(Test::Equals))),
        (
            "not_equals",
            Operator::Tests(Against::Literal(Test::NotEquals)),
        ),
        (
            "greater_than",
            Operator::Tests(Against::Comparand(Test::GreaterThan)),
        ),
        (
            "greater_than_or_equal",
            Operator::Tests(Against::Comparand(Test::GreaterThanOrEqual)),
        ),
        (
            "less_than",
            Operator::Tests(Against::Comparand(Test::LessThan)),
        ),
        (
            "less_than_or_equal",
            Operator::Tests(Against::Comparand(Test::LessThanOrEqual)),
        ),
        ("in", Operator::Tests(Against::Literals(Test::In))),
        ("not_in", Operator::Tests(Against::Literals(Test::NotIn))),
        (
            "contains",
            Operator::Tests(Against::Literal(Test::Contains)),
        ),
        (
            "not_contains",
            Operator::Tests(Against::Literal(Test::NotContains)),
        ),
        (
            "starts_with",
            Operator::Tests(Against::Text(Test::StartsWith)),
        ),
        ("ends_with", Operator::Tests(Against::Text(Test::EndsWith))),
        ("matches", Operator::Tests(Against::Pattern)),
        ("exists", Operator::Tests(Against::Nothing(|| Test::Exists))),
        (
            "not_exists",
            Operator::Tests(Against::Nothing(|| Test::NotExists)),
        ),
        (
            "is_null",
            Operator::Tests(Against::Nothing(|| Test::IsNull)),
        ),
        (
            "is_not_null",
            Operator::Tests(Against::Nothing(|| Test::IsNotNull)),
        ),
        (
            "is_truthy",
            Operator::Tests(Against::Nothing(|| Test::IsTruthy)),
        ),
        (
            "is_falsy",
            Operator::Tests(Against::Nothing(|| Test::IsFalsy)),
        ),
    ]
}

/// Returns the guard that `value`, at `at`, writes, as judged; refused, with a finding at each
/// fault, where it is neither an expression nor a predicate, or either is refused.
pub(crate) fn guard(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Result<Guard, Refused> {
    let Some(object) = value.as_object() else {
        let message = "A guard is an expression or a predicate, and this value is neither.";
        return Err(findings.add(at.clone(), Rule::WrongForm, message.to_owned()));
    };
    if object.contains_key("$expr") {
        return guard_expression(findings, at, object);
    }
    if object.contains_key("op") {
        return predicate(findings, at, object).map(Guard::Predicate);
    }
    let message = "A guard is an expression, with the key \"$expr\", or a predicate, with the key \
                   \"op\", and this object holds neither.";
    Err(findings.add(at.clone(), Rule::WrongForm, message.to_owned()))
}

/// Returns the guard that `object`, at `at`, an object with the key `$expr`, writes: an
/// expression in `JSONata`, which `lang` may say. Refused, with a finding, where it holds another
/// key, its `$expr` is not text, or `lang` says CEL or no language.
fn guard_expression(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
) -> Result<Guard, Refused> {
    let text = object.get("$expr").and_then(Value::as_str);
    let others = object.keys().any(|key| key != "$expr" && key != "lang");
    let (Some(text), false) = (text, others) else {
        let message = "A guard's expression is an object with the key \"$expr\", whose value is \
                       text, and \"lang\" beside it or not, and this object, which holds \
                       \"$expr\", is not one.";
        return Err(findings.add(at.clone(), Rule::WrongForm, message.to_owned()));
    };
    match object.get("lang").map(Value::as_str) {
        None | Some(Some("jsonata")) => {}
        Some(Some("cel")) => {
            let message = "This build does not check a guard in CEL.";
            return Err(findings.add(at.key("lang"), Rule::NotChecked, message.to_owned()));
        }
        Some(_) => {
            let message = "\"lang\" is one of jsonata, cel, and this value is none of them.";
            return Err(findings.add(at.key("lang"), Rule::NotOneOf, message.to_owned()));
        }
    }
    expression(findings, at, text).map(Guard::Expression)
}

/// Returns the predicate that `object`, at `at`, writes, as judged and built; refused, with a
/// finding at each fault.
fn predicate(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
) -> Result<Predicate<Path>, Refused> {
    let operator = findings.required_one_of(at, object, Object::Predicate, "op", &operators())?;
    let built = match operator {
        Operator::And | Operator::Or => {
            findings.takes(at, object, Object::Predicate, &["op", "conditions"]);
            let conditions = findings.required(at, object, Object::Predicate, "conditions")?;
            let conditions = joined(findings, &at.key("conditions"), conditions)?;
            if matches!(operator, Operator::And) {
                Predicate::and(conditions, predicate_bounds())
            } else {
                Predicate::or(conditions, predicate_bounds())
            }
        }
        Operator::Not => {
            findings.takes(at, object, Object::Predicate, &["op", "condition"]);
            let condition = findings.required(at, object, Object::Predicate, "condition")?;
            let condition = condition_of(findings, &at.key("condition"), condition)?;
            Predicate::not(condition, predicate_bounds())
        }
        Operator::Tests(against) => return test(findings, at, object, against),
    };
    built.map_err(|refusal| {
        let (rule, message) = predicate_refused(&refusal);
        findings.add(at.clone(), rule, message)
    })
}

/// Returns the predicates that `value`, at `at`, the conditions of `and` or `or`, lists, each
/// judged; refused, with a finding, where it is no list, or a list of fewer than two.
fn joined(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Result<Vec<Predicate<Path>>, Refused> {
    let Some(conditions) = value.as_array().filter(|conditions| conditions.len() >= 2) else {
        let rule = if value.is_array() {
            Rule::OutOfBounds
        } else {
            Rule::WrongForm
        };
        let message = "\"and\" and \"or\" join a list of two predicates or more, and this value is \
                       not one.";
        return Err(findings.add(at.clone(), rule, message.to_owned()));
    };
    let conditions: Vec<_> = conditions
        .iter()
        .enumerate()
        .map(|(index, condition)| condition_of(findings, &at.index(index), condition))
        .collect();
    conditions.into_iter().collect()
}

/// Returns the predicate that `value`, at `at`, a condition that a predicate joins, writes.
fn condition_of(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Result<Predicate<Path>, Refused> {
    let Some(object) = value.as_object().filter(|object| object.contains_key("op")) else {
        let message = "A condition is a predicate, an object with the key \"op\", and this value \
                       is not one.";
        return Err(findings.add(at.clone(), Rule::WrongForm, message.to_owned()));
    };
    predicate(findings, at, object)
}

/// Returns the test of a subject that `object`, at `at`, writes, by what it stands `against`.
fn test(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    against: Against,
) -> Result<Predicate<Path>, Refused> {
    let takes: &[&str] = match against {
        Against::Nothing(_) => &["op", "subject"],
        Against::Literal(_)
        | Against::Comparand(_)
        | Against::Literals(_)
        | Against::Text(_)
        | Against::Pattern => &["op", "subject", "value"],
    };
    findings.takes(at, object, Object::Predicate, takes);
    let subject = findings.required(at, object, Object::Predicate, "subject");
    let subject = subject.and_then(|subject| path(findings, &at.key("subject"), subject));
    let test = match against {
        Against::Nothing(test) => Ok(test()),
        Against::Literal(_)
        | Against::Comparand(_)
        | Against::Literals(_)
        | Against::Text(_)
        | Against::Pattern => {
            let value = findings.required(at, object, Object::Predicate, "value");
            value.and_then(|value| beside(findings, &at.key("value"), value, against))
        }
    };
    Ok(Predicate::test(subject?, test?))
}

/// Returns the path that `value`, at `at`, a predicate's subject, writes; refused, with a
/// finding, where it is no text, or no path within the bounds of an expression.
fn path(findings: &mut Findings, at: &Pointer, value: &Value) -> Result<Path, Refused> {
    let text = findings.text(at, value)?;
    Path::parse(text, bounds()).map_err(|refusal| {
        let (rule, message) = refused(&refusal, text);
        findings.add(at.clone(), rule, message)
    })
}

/// Returns the test that `value`, at `at`, the value beside a predicate's subject, makes, of
/// the form that it stands `against`; refused, with a finding, where it is not of that form.
fn beside(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
    against: Against,
) -> Result<Test, Refused> {
    match against {
        Against::Literal(test) => literal(findings, at, value).map(|()| test(value.clone())),
        Against::Comparand(test) => {
            let comparand = match value {
                Value::Number(number) => Comparand::Number(number.clone()),
                Value::String(written) => Comparand::Text(written.clone()),
                Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => {
                    let message = "A comparison orders its subject against a number or a text, \
                                   and this value is neither.";
                    return Err(findings.add(at.clone(), Rule::WrongForm, message.to_owned()));
                }
            };
            Ok(test(comparand))
        }
        Against::Literals(test) => {
            let Some(items) = value.as_array() else {
                let message = "\"in\" and \"not_in\" look in a list of literals, and this value \
                               is no list.";
                return Err(findings.add(at.clone(), Rule::WrongForm, message.to_owned()));
            };
            let literals = items
                .iter()
                .enumerate()
                .map(|(index, item)| literal(findings, &at.index(index), item));
            every(literals.collect()).map(|()| test(items.clone()))
        }
        Against::Text(test) => findings.text(at, value).map(|text| test(text.to_owned())),
        Against::Pattern => {
            let text = findings.text(at, value)?;
            Pattern::new(text, predicate_bounds())
                .map_err(|refusal| {
                    let (rule, message) = predicate_refused(&refusal);
                    findings.add(at.clone(), rule, message)
                })
                .map(Test::Matches)
        }
        Against::Nothing(test) => Ok(test()),
    }
}

/// Judges `value`, at `at`, as a literal, which holds no object with the key `$expr` at any
/// position: refused, with a finding at each that it holds (document §4).
fn literal(findings: &mut Findings, at: &Pointer, value: &Value) -> Result<(), Refused> {
    let literal = Takes::Literal(Because::Predicate);
    takes::formed(findings, at, value, literal, None).map(|_| ())
}

/// Returns the first refusal of `judged`, each of which was judged in full before it is asked;
/// nothing where none is refused.
fn every(judged: Vec<Result<(), Refused>>) -> Result<(), Refused> {
    judged.into_iter().collect()
}

/// Returns the bounds of a predicate and of a pattern (bounds §2).
fn predicate_bounds() -> Bounds {
    Bounds {
        depth: MOST_PREDICATE_DEPTH,
        characters: MOST_PATTERN_CHARACTERS,
        built: MOST_PATTERN_BUILT,
    }
}

/// Returns the rule and the sentence of a predicate's or a pattern's `refusal`: past a bound, or
/// not read.
fn predicate_refused(refusal: &Refusal) -> (Rule, String) {
    let rule = match refusal {
        Refusal::Deep | Refusal::Long { characters: _ } | Refusal::Large => Rule::OutOfBounds,
        Refusal::Unread => Rule::NotParsed,
    };
    let message = match refusal {
        Refusal::Deep => format!(
            "A predicate is {MOST_PREDICATE_DEPTH} levels deep at most, counted through the \
             predicates that it joins, and this one is deeper."
        ),
        Refusal::Long { characters } => format!(
            "A pattern holds {} characters at most, and this one holds {}.",
            grouped(MOST_PATTERN_CHARACTERS),
            grouped(*characters)
        ),
        Refusal::Large => format!(
            "A pattern builds to {} bytes at most, as the regex crate counts what it builds, and \
             this one builds to more.",
            grouped(MOST_PATTERN_BUILT)
        ),
        Refusal::Unread => "The regex crate reads no pattern in this text.".to_owned(),
    };
    (rule, message)
}
