// SPDX-License-Identifier: Apache-2.0
//! The forms in which a document writes a value (document §4), judged where they stand, each
//! judgment giving what it judged: a value at a position that takes an expression, by its form;
//! an expression, parsed as `JSONata` within the bounds of an expression (bounds §2) and refused
//! where it writes what it may not (document §7, 10 and 12); a template, as `template.rs` says; and
//! a guard, as `guard.rs` says.
//! What a position takes against the form of the value written there is one table, in
//! `takes.rs`, by which a core kind's field, that of a kind with a manifest and a predicate's value
//! are judged.
//!
//! What each read names, against the sources that its reader may read, and where a secret is
//! read, are judged in `reads.rs`, once the document's nodes and edges were read, by the edges that
//! lead to a reader, which `links.rs` walks (types §2.2; document §7, 11 and 14), and what an
//! expression takes whole in `whole.rs` (item 15). What an expression gives is not judged here: a
//! firing fails where a value given does not fit.

mod guard;
mod links;
pub(crate) mod reads;
pub(crate) mod takes;
mod template;
mod whole;

use std::fmt::Display;

use graphs::Rule;
use graphs::bounds::{MOST_EXPRESSION_CHARACTERS, MOST_EXPRESSION_DEPTH};
use jsonata::{Bounds, Path, Refusal, Step};
use pointer::Pointer;
use serde_json::{Map, Value};

use crate::findings::{Findings, Refused};
use crate::graph::{Expression, Formed};

pub(crate) use guard::guard;
use takes::{Because, Takes};

/// What a value is written as, where an expression may be asked for (document §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    /// A literal: any value but an object with the key `$expr`.
    Literal,
    /// An expression: an object with the one key `$expr`, whose value is text.
    Expression,
    /// An object with the key `$expr` that is no expression, and so no literal either: one with
    /// another key, or whose `$expr` is not text.
    NoExpression,
}

/// The finding of an object with the key `$expr` that is no expression.
const NO_EXPRESSION: &str = "An expression is an object with the one key \"$expr\", \
                                        whose value is text, and this object, which holds \
                                        \"$expr\", is not one.";

/// The sources that a path starts at (document §4), by which a literal text that is a path
/// from one is told from any other text, and a read that starts at none is refused.
const SOURCES: [&str; 7] = ["input", "steps", "now", "run", "space", "secrets", "event"];

/// Returns what `value` is written as: a literal, an expression, or an object with the key
/// `$expr` that is neither (document §4).
pub(crate) fn form(value: &Value) -> Form {
    match value.as_object() {
        Some(object) if object.contains_key("$expr") => {
            let text = object.get("$expr").is_some_and(Value::is_string);
            if object.len() == 1 && text {
                Form::Expression
            } else {
                Form::NoExpression
            }
        }
        Some(_) | None => Form::Literal,
    }
}

/// Returns the field `key` of `object`, at `at`, as `judge` gives it: none where it is left
/// out, and refused where `judge` refuses it.
pub(crate) fn optional<T>(
    findings: &mut Findings,
    at: &Pointer,
    object: &Map<String, Value>,
    key: &str,
    judge: impl FnOnce(&mut Findings, &Pointer, &Value) -> Result<T, Refused>,
) -> Result<Option<T>, Refused> {
    object
        .get(key)
        .map(|value| judge(findings, &at.key(key), value))
        .transpose()
}

/// Returns `value`, at `at`, a field that takes an expression whatever its kind, by its form, as
/// [`takes::formed`] judges it: no schema says what a position inside it takes, so each takes an
/// expression too.
pub(crate) fn value(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Result<Formed, Refused> {
    takes::formed(findings, at, value, Takes::Expression, None)
}

/// Returns `value`, at `at`, a field that holds a schema, which a document writes as a literal
/// with no object with `$expr` at any position inside it.
pub(crate) fn schema(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Result<Map<String, Value>, Refused> {
    let literal = Takes::Literal(Because::Schema);
    takes::formed(findings, at, value, literal, None)?;
    findings.schema(at, value)
}

/// Returns the expression that `value`, at `at`, an object of the form of an expression,
/// writes, parsed as [`expression`] parses it.
pub(crate) fn expressed(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Result<Expression, Refused> {
    let text = value
        .get("$expr")
        .and_then(Value::as_str)
        .unwrap_or_default();
    expression(findings, at, text)
}

/// Returns the expression that `value`, at `at`, writes, where it is of the form of one, parsed
/// as [`expressed`] parses it; none where it is a literal; and refused, with a finding, where it
/// is an object with the key `$expr` that is no expression.
pub(crate) fn expression_of(
    findings: &mut Findings,
    at: &Pointer,
    value: &Value,
) -> Result<Option<Expression>, Refused> {
    match form(value) {
        Form::Literal => Ok(None),
        Form::Expression => expressed(findings, at, value).map(Some),
        Form::NoExpression => Err(no_expression(findings, at)),
    }
}

/// Adds the finding of an object with the key `$expr` that is no expression, at `at`, and
/// returns the refusal that it makes.
fn no_expression(findings: &mut Findings, at: &Pointer) -> Refused {
    findings.add(at.clone(), Rule::WrongForm, NO_EXPRESSION.to_owned())
}

/// Returns the finding of `text`, a literal text at a position that takes an expression, as one
/// that takes a template does, where it opens with `$.` and is nothing but a path from a source: a text is never read as an
/// expression, and the finding writes the one meant (document §4). None of any other text.
pub(crate) fn path_text(text: &str) -> Option<String> {
    let path = text.strip_prefix("$.")?.trim();
    let parsed = Path::parse(text, bounds()).ok()?;
    let from_a_source = parsed
        .steps()
        .first()
        .is_some_and(|step| matches!(step, Step::Key(key) if SOURCES.contains(&key.as_str())));
    from_a_source.then(|| {
        let meant = Value::from(path);
        format!(
            "A text is never read as an expression, and this one is a path from a source: write \
             the expression {{\"$expr\": {meant}}}."
        )
    })
}

/// Returns the expression whose text is `text`, at `at`, parsed as `JSONata` within the bounds of
/// an expression; refused, with a finding at it, where `JSONata` refuses it.
pub(crate) fn expression(
    findings: &mut Findings,
    at: &Pointer,
    text: &str,
) -> Result<Expression, Refused> {
    match jsonata::Expression::parse(text, bounds()) {
        Ok(parsed) => Ok(Expression {
            text: text.to_owned(),
            parsed,
        }),
        Err(refusal) => {
            let (rule, message) = refused(&refusal, text);
            Err(findings.add(at.clone(), rule, message))
        }
    }
}

/// Returns the bounds of an expression (bounds §2).
pub(crate) fn bounds() -> Bounds {
    Bounds {
        characters: MOST_EXPRESSION_CHARACTERS,
        depth: MOST_EXPRESSION_DEPTH,
    }
}

/// Returns the rule and the sentence of the `refusal` of an expression whose text is `text`.
pub(crate) fn refused(refusal: &Refusal, text: &str) -> (Rule, String) {
    let rule = match refusal {
        Refusal::Long { characters: _ } | Refusal::Deep => Rule::OutOfBounds,
        Refusal::Unread(_) => Rule::NotParsed,
        Refusal::WritesFunction
        | Refusal::AppliesInPart
        | Refusal::NamesFunction { name: _ }
        | Refusal::WritesOperator { operator: _ } => Rule::ExpressionNotAllowed,
        Refusal::NoPath => Rule::WrongForm,
    };
    (rule, sentence(refusal, text))
}

/// Returns the sentence of the `refusal` of an expression whose text is `text`, which is ours
/// alone: of a text that `JSONata` does not read, the place where it stopped, where it says, by
/// the character from 1 or as the text's end, and then its code, where it gives one.
fn sentence(refusal: &Refusal, text: &str) -> String {
    match refusal {
        Refusal::Long { characters } => format!(
            "An expression holds {} characters at most, and this one holds {}.",
            grouped(MOST_EXPRESSION_CHARACTERS),
            grouped(*characters)
        ),
        Refusal::Deep => format!(
            "An expression's tree is {MOST_EXPRESSION_DEPTH} levels deep at most, and this one's \
             is deeper."
        ),
        Refusal::Unread(unread) => {
            let place = match &unread.at {
                Some(at) if at.start >= text.chars().count() => ", and stops at its end".to_owned(),
                Some(at) => format!(", and stops at its character {}", at.start + 1),
                None => String::new(),
            };
            let code = unread
                .code
                .as_ref()
                .map_or_else(String::new, |code| format!(" ({code})"));
            format!("JSONata reads no expression in this text{place}{code}.")
        }
        Refusal::WritesFunction => "An expression makes no function, and this one writes one, \
                                    with \"function\" or \"λ\"."
            .to_owned(),
        Refusal::AppliesInPart => "An expression makes no function, and this one makes one by \
                                   applying another in part, with \"?\" for an argument."
            .to_owned(),
        Refusal::NamesFunction { name } if name == "$toMillis" => {
            "An expression calls \"$toMillis\" with one argument alone, written between its \
             parentheses, and nowhere in the right operand of a \"~>\", and this one does not."
                .to_owned()
        }
        Refusal::NamesFunction { name } => format!(
            "An expression names none of JSONata's functions that evaluate a text, read the clock \
             or draw at random, and this one names {}.",
            Value::from(name.as_str())
        ),
        Refusal::WritesOperator { operator } => {
            let (written, meant) = if operator == "??" {
                ("a ?? b", "($exists(a) ? a : b)")
            } else {
                ("a ?: b", "(a ? a : b)")
            };
            format!(
                "An expression writes neither \"??\" nor \"?:\", and this one writes {}: a \
                 condition in parentheses says what it would, as {} for {}.",
                Value::from(operator.as_str()),
                Value::from(meant),
                Value::from(written)
            )
        }
        Refusal::NoPath => "A subject is a path, keys and indexes alone, and this expression is \
                            more."
            .to_owned(),
    }
}

/// Returns `number`, a whole number, written with a comma between each group of three digits,
/// as the pages write a bound.
pub(crate) fn grouped(number: impl Display) -> String {
    let digits = number.to_string();
    let mut written = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            written.push(',');
        }
        written.push(digit);
    }
    written
}
