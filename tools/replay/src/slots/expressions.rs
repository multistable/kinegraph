// SPDX-License-Identifier: Apache-2.0
//! The slots of set 3, expressions, for the calls of `JSONata`: `validate_jsonata` reads a text as this engine reads an expression, and `evaluate_jsonata` reads it and evaluates it over a context.
//!
//! A text is read within the bounds that the check gives an expression (bounds §2). One that is refused is the refusal `JsonataValidationError`, and an evaluation that fails is `JsonataEvaluationError`, the names that the cases record; what an evaluation does not give is answered as `null`, as the cases record what is missing.
//!
//! A value goes to the engine as the engine's own reader of JSON reads the line of it, and comes back as the engine's own writer of JSON writes it: the slot adds no rule of its own for a number's form. It states no type of its answer, since no value of this engine is a whole number past 2 to the 53rd with all its digits written, nor anything else that JSON cannot say.
//!
//! A question out of its call's form, which lacks what the call takes, holds it in another form, or holds what the call does not take, is answered with a refusal whose words open with [`OUT_OF_FORM`], which no engine's error is named, so that the slot says it and not the engine; the engine is not asked.

use graphs::bounds::{MOST_EXPRESSION_CHARACTERS, MOST_EXPRESSION_DEPTH};
use jsonata::{Bounds, Expression};
use serde_json::Value;

use crate::json::Json;
use crate::line::line;
use crate::slots::{Answer, Returned};

/// The bounds that the check gives an expression (bounds §2).
const BOUNDS: Bounds = Bounds {
    characters: MOST_EXPRESSION_CHARACTERS,
    depth: MOST_EXPRESSION_DEPTH,
};

/// The error of a text that this engine refuses to read.
const VALIDATION: &str = "JsonataValidationError";

/// The error of an evaluation that fails.
const EVALUATION: &str = "JsonataEvaluationError";

/// The opening of every refusal of a question out of its call's form.
const OUT_OF_FORM: &str = "the question is out of form:";

/// What stands for a member that a question lacks, which is never read, since such a question is refused first.
static LACKING: Json = Json::Null;

/// Asks `validate_jsonata`: whether `expression` is a text that this engine reads, answered as `null`.
pub(super) fn validate(arguments: &Json) -> Answer {
    let call = "validate_jsonata";
    let [expression] = match held(arguments, call, ["expression"]) {
        Ok(members) => members,
        Err(refused) => return refused,
    };
    let Some(text) = expression.text() else {
        return out_of_form("its `expression` is no text", call);
    };
    match read(text) {
        Ok(_) => returned(Json::Null),
        Err(refused) => refused,
    }
}

/// Asks `evaluate_jsonata`: the value of `expression` over `context`.
pub(super) fn evaluate(arguments: &Json) -> Answer {
    let call = "evaluate_jsonata";
    let [expression, context] = match held(arguments, call, ["expression", "context"]) {
        Ok(members) => members,
        Err(refused) => return refused,
    };
    let Some(text) = expression.text() else {
        return out_of_form("its `expression` is no text", call);
    };
    let context = match serde_json::from_str::<Value>(&line(context)) {
        Ok(context) => context,
        Err(unread) => {
            return out_of_form(
                &format!("this engine's reader of JSON does not read its `context`: {unread}"),
                call,
            );
        }
    };
    let expression = match read(text) {
        Ok(expression) => expression,
        Err(refused) => return refused,
    };
    match expression.evaluate(&context) {
        Ok(Some(value)) => returned(written(&value)),
        Ok(None) => returned(Json::Null),
        Err(_) => Answer::Refused(EVALUATION.to_owned()),
    }
}

/// Returns the members `names` of the question `arguments` of `call`, in that order; the refusal of a question out of form where it lacks one of them, or holds another.
fn held<'a, const N: usize>(
    arguments: &'a Json,
    call: &str,
    names: [&str; N],
) -> Result<[&'a Json; N], Answer> {
    let members = arguments.members().unwrap_or_default();
    if let Some((name, _)) = members
        .iter()
        .find(|(name, _)| !names.contains(&name.as_str()))
    {
        return Err(out_of_form(
            &format!("it holds the member `{name}`, which the call does not take"),
            call,
        ));
    }
    if let Some(name) = names.iter().find(|name| arguments.get(name).is_none()) {
        return Err(out_of_form(&format!("it lacks the member `{name}`"), call));
    }
    Ok(names.map(|name| arguments.get(name).unwrap_or(&LACKING)))
}

/// Returns the expression that `text` is, read as this engine reads one; the refusal `JsonataValidationError` where it does not read it.
fn read(text: &str) -> Result<Expression, Answer> {
    Expression::parse(text, BOUNDS).map_err(|_| Answer::Refused(VALIDATION.to_owned()))
}

/// Returns what JSON this engine's value is, as its own writer writes it: each number as the text that `serde_json` writes, which its `Display` gives by the same formatter, and each object's members in their order.
fn written(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(boolean) => Json::Bool(*boolean),
        Value::Number(number) => Json::Number(number.to_string()),
        Value::String(text) => Json::Text(text.clone()),
        Value::Array(items) => Json::Array(items.iter().map(written).collect()),
        Value::Object(members) => Json::Object(
            members
                .iter()
                .map(|(name, member)| (name.clone(), written(member)))
                .collect(),
        ),
    }
}

/// Returns the answer of a call that returned `value`, and said nothing else of it.
fn returned(value: Json) -> Answer {
    Answer::Returned(Returned {
        value,
        left: Vec::new(),
        types: Vec::new(),
        drawn: Vec::new(),
    })
}

/// Returns the refusal of a question of `call` that is out of form, as `what` says.
fn out_of_form(what: &str, call: &str) -> Answer {
    Answer::Refused(format!("{OUT_OF_FORM} {what}, so `{call}` is not asked"))
}
