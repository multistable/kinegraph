// SPDX-License-Identifier: Apache-2.0
//! Evaluation of a tree over JSON, and the value that it gives, as JSON again.

use jsonata_core::ast::AstNode;
use jsonata_core::evaluator::Evaluator;
use jsonata_core::value::JValue;
use serde_json::{Map, Number, Value};

use crate::failure::Failure;

/// The largest whole number that a number of `JSONata` holds exactly, 2^53.
const EXACT: f64 = 9_007_199_254_740_992.0;

/// Returns the value of `tree` over `data`, by `JSONata`'s evaluator that walks the tree,
/// or `None` where it is missing. It takes `data` whole, since the evaluator reads a value
/// of its own.
pub(crate) fn evaluate(tree: &AstNode, data: Value) -> Result<Option<Value>, Failure> {
    let data = JValue::from(data);
    let value = Evaluator::new()
        .evaluate(tree, &data)
        .map_err(|error| Failure::Stopped {
            code: error.code().map(str::to_owned),
            message: error.message().to_owned(),
        })?;
    json(&value)
}

/// Returns `value` as JSON, or `None` where it is missing. What is missing inside a list
/// or an object is left out of it.
fn json(value: &JValue) -> Result<Option<Value>, Failure> {
    Ok(Some(match value {
        JValue::Undefined => return Ok(None),
        JValue::Null => Value::Null,
        JValue::Bool(boolean) => Value::Bool(*boolean),
        JValue::Number(number) => Value::Number(json_number(*number)?),
        JValue::String(text) => Value::String(text.to_string()),
        JValue::Array(items) => Value::Array(
            items
                .iter()
                .filter_map(|item| json(item).transpose())
                .collect::<Result<_, _>>()?,
        ),
        JValue::Object(fields) => Value::Object(
            fields
                .iter()
                .filter_map(|(key, field)| {
                    Some(json(field).transpose()?.map(|field| (key.clone(), field)))
                })
                .collect::<Result<Map<_, _>, _>>()?,
        ),
        JValue::Lambda(_)
        | JValue::Builtin { name: _ }
        | JValue::Regex {
            pattern: _,
            flags: _,
        } => return Err(Failure::Function),
    }))
}

/// Returns `number` as a JSON number: a whole one where `JSONata` holds it exactly, so that
/// `100` stays `100` and is never written `100.0`.
fn json_number(number: f64) -> Result<Number, Failure> {
    match whole(number) {
        Some(whole) => Ok(Number::from(whole)),
        None => Number::from_f64(number).ok_or(Failure::NotFinite),
    }
}

/// Returns `number` as a whole number, where it is one that `JSONata` holds exactly.
pub(crate) fn whole(number: f64) -> Option<i64> {
    if number.fract() != 0.0 || number.abs() > EXACT {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a whole number within 2^53 is an i64 exactly"
    )]
    let whole = number as i64;
    Some(whole)
}

/// What no path gives, and an expression may: a value that JSON cannot hold, a stop of
/// the evaluator, and what is missing inside a list or an object; and what the crate gives
/// where it is asked past the refusal of `??` and `?:`.
#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use jsonata_core::value::{JMap, JValue};
    use serde_json::{Value, json};

    use super::{evaluate, json};
    use crate::failure::Failure;
    use crate::{Bounds, Expression};

    /// A function, or a number that is not finite, is refused as a value, since JSON holds neither.
    ///
    /// Scenario: a built-in function, a regular expression, and a list that holds an infinite number.
    ///
    /// Expected behavior:
    /// - each function is refused as a function;
    /// - the list is refused as holding a number that is not finite.
    #[test]
    fn a_value_that_json_cannot_hold_is_refused() {
        let builtin = JValue::Builtin { name: "sum".into() };
        let pattern = JValue::Regex {
            pattern: "a".into(),
            flags: "".into(),
        };
        let infinite = JValue::from(vec![JValue::Number(1.0), JValue::Number(f64::INFINITY)]);

        assert_eq!(json(&builtin), Err(Failure::Function));
        assert_eq!(json(&pattern), Err(Failure::Function));
        assert_eq!(json(&infinite), Err(Failure::NotFinite));
    }

    /// What is missing inside a list or an object is left out of it, and is never null.
    ///
    /// Scenario: a list of a number and a missing value, and an object with one key whose value is there and one whose value is missing.
    ///
    /// Expected behavior:
    /// - the list holds the number alone;
    /// - the object holds the key whose value is there alone.
    #[test]
    fn what_is_missing_inside_a_value_is_left_out() {
        let list = JValue::from(vec![JValue::Number(1.0), JValue::Undefined]);
        let mut fields = JMap::default();
        fields.insert("there".to_owned(), JValue::Bool(true));
        fields.insert("missing".to_owned(), JValue::Undefined);

        assert_eq!(json(&list), Ok(Some(json!([1]))));
        assert_eq!(
            json(&JValue::Object(Rc::new(fields))),
            Ok(Some(json!({"there": true})))
        );
    }

    /// Where the evaluator stops, its code and its words are given.
    ///
    /// Scenario: a text added to a number, which `JSONata` refuses as it evaluates.
    ///
    /// Expected behavior:
    /// - the evaluation stops with the code `T2002`, and words that open with it.
    #[test]
    fn a_stop_of_the_evaluator_gives_its_code_and_its_words() {
        let expression = Expression::parse(
            "1 + \"a\"",
            Bounds {
                characters: 8_192,
                depth: 64,
            },
        )
        .unwrap();

        let Err(Failure::Stopped { code, message }) = evaluate(expression.tree(), json!(null))
        else {
            panic!("the evaluation did not stop");
        };

        assert_eq!(code.as_deref(), Some("T2002"));
        assert!(message.starts_with("T2002"), "{message}");
    }

    /// A condition in parentheses gives what either operator gives, alone, where the crate and `JSONata` read the operator alike: `($exists(a) ? a : b)` for `a ?? b`, and `(a ? a : b)` for `a ?: b`. This asks the crate directly, past the refusal.
    ///
    /// Scenario: each operator and its condition, over objects in which `a` is null, is not there, is false, is 0, is an empty list and is a text, each with a `b`.
    ///
    /// Expected behavior:
    /// - each operator and its condition give the same, over each object;
    /// - where `a` is a text, each gives it.
    #[test]
    fn a_condition_in_parentheses_gives_what_either_operator_gives() {
        let evaluated = |text: &str, data: &Value| {
            evaluate(&jsonata_core::parser::parse(text).unwrap(), data.clone()).unwrap()
        };

        for data in [
            json!({"a": null, "b": "B"}),
            json!({"b": "B"}),
            json!({"a": false, "b": "B"}),
            json!({"a": 0, "b": "B"}),
            json!({"a": [], "b": "B"}),
            json!({"a": "A", "b": "B"}),
        ] {
            for (operator, condition) in [
                ("a ?? b", "($exists(a) ? a : b)"),
                ("a ?: b", "(a ? a : b)"),
            ] {
                assert_eq!(
                    evaluated(operator, &data),
                    evaluated(condition, &data),
                    "{operator} over {data}"
                );
            }
        }
        let truthy = json!({"a": "A", "b": "B"});
        for text in ["a ?? b", "($exists(a) ? a : b)", "a ?: b", "(a ? a : b)"] {
            assert_eq!(evaluated(text, &truthy), Some(json!("A")), "{text}");
        }
    }

    /// `jsonata-core` reads `$x@$y := 1` as a bind of `$x`, where `JSONata`'s parser refuses the text with `S0212`: its pass after the parse drops a focus bind that stands on no step of a path, so the tree holds a plain bind. This asks the crate directly and holds its values of today; a release that refuses the text makes this check fail.
    ///
    /// Scenario: `$x@$y := 1`, and a block that binds so and then reads `$y`, each parsed and evaluated by the crate over an empty object.
    ///
    /// Expected behavior:
    /// - `$x@$y := 1` gives 1;
    /// - the block gives nothing: `$y` is never bound.
    #[test]
    fn the_crate_reads_a_focus_bind_as_a_bind_of_its_name() {
        let evaluated =
            |text: &str| evaluate(&jsonata_core::parser::parse(text).unwrap(), json!({})).unwrap();

        // `JSONata`: S0212, for each.
        assert_eq!(evaluated("$x@$y := 1"), Some(json!(1)));
        assert_eq!(evaluated("($x@$y := 1; $y)"), None);
    }

    /// `jsonata-core` reads `??` and `?:` otherwise than `JSONata`'s grammar, which is why an expression may not write them: this asks the crate directly, past the refusal, and holds its values of today. A release of the crate that gives `JSONata`'s values, which stand beside each line below, is the day the two may be admitted, and this check then fails.
    ///
    /// Scenario: `a ?? b ?: c` over three objects in which `a` is there and falsy, and `a or b ?? c` over an object that holds `c` alone, each parsed and evaluated by the crate.
    ///
    /// Expected behavior:
    /// - `a ?? b ?: c` gives `"C"` over each, where `JSONata` gives `a`;
    /// - `a or b ?? c` gives false, where `JSONata` gives true.
    #[test]
    fn the_crate_reads_either_operator_otherwise_than_the_grammar() {
        let evaluated = |text: &str, data: Value| {
            evaluate(&jsonata_core::parser::parse(text).unwrap(), data).unwrap()
        };

        // `JSONata`: false, 0 and "".
        for data in [
            json!({"a": false, "b": true, "c": "C"}),
            json!({"a": 0, "b": "B", "c": "C"}),
            json!({"a": "", "b": 0, "c": "C"}),
        ] {
            assert_eq!(evaluated("a ?? b ?: c", data), Some(json!("C")));
        }
        // `JSONata`: true.
        assert_eq!(
            evaluated("a or b ?? c", json!({"c": true})),
            Some(json!(false))
        );
    }
}
