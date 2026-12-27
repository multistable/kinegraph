// SPDX-License-Identifier: Apache-2.0
//! The slots of set 3 for the calls of `JSONata`: `validate_jsonata` reads a text as this engine reads an expression, and `evaluate_jsonata` evaluates it over a context, each asked a question of the test's own in the form of a case's `in`.

use graphs::bounds::MOST_EXPRESSION_DEPTH;
use replay::{Answer, Json, Returned, Slot};

use crate::stand_in::{number, object, text};

/// Returns the slot of set 3 for `call`.
fn slot(call: &str) -> Slot {
    replay::engine(3, call).unwrap()
}

/// Returns the value that `answer` returned, where it says nothing else of it: no argument left, no type and no id drawn.
fn value(answer: Answer) -> Json {
    let Answer::Returned(Returned {
        value,
        left,
        types,
        drawn,
    }) = answer
    else {
        panic!("the slot refused: {answer:?}");
    };
    assert!(left.is_empty() && types.is_empty() && drawn.is_empty());
    value
}

/// Returns the error that `answer` refused with.
fn error(answer: Answer) -> String {
    let Answer::Refused(error) = answer else {
        panic!("the slot returned: {answer:?}");
    };
    error
}

/// Returns what `validate_jsonata` answers of `expression`.
fn validated(expression: &str) -> Answer {
    slot("validate_jsonata")(&object(&[("expression", text(expression))]))
}

/// Returns an expression `depth` deep by this engine's count of depth: lists within lists around `1`, `1` being 1 deep and each list a level above what it holds.
fn lists(depth: usize) -> String {
    format!("{}1{}", "[".repeat(depth - 1), "]".repeat(depth - 1))
}

/// Returns what `evaluate_jsonata` answers of `expression` over `context`.
fn evaluated(expression: &str, context: Json) -> Answer {
    slot("evaluate_jsonata")(&object(&[
        ("expression", text(expression)),
        ("context", context),
    ]))
}

/// A text that this engine reads is answered as `null`.
///
/// Scenario: `validate_jsonata` is asked `a.b[0] & "x"`, a text of 8,192 code points, the most that an expression holds, and lists within lists 64 deep, `MOST_EXPRESSION_DEPTH`, the deepest that an expression's tree is.
///
/// Expected behavior:
/// - each is answered as `null`, with nothing else said of it.
#[test]
fn a_text_that_this_engine_reads_is_answered_as_null() {
    for expression in [
        "a.b[0] & \"x\"".to_owned(),
        "a".repeat(8_192),
        lists(MOST_EXPRESSION_DEPTH),
    ] {
        assert_eq!(value(validated(&expression)), Json::Null, "{expression}");
    }
}

/// A text that this engine does not read is refused as `JsonataValidationError`: one that is no expression, one that names a function that it may not, and one past the bounds that the check gives an expression.
///
/// Scenario: `validate_jsonata` is asked `1 +`, `$now()`, a text of 8,193 code points, and lists within lists 65 deep, a level past `MOST_EXPRESSION_DEPTH`.
///
/// Expected behavior:
/// - each is refused with the error `JsonataValidationError`.
#[test]
fn a_text_that_this_engine_does_not_read_is_refused() {
    for expression in [
        "1 +".to_owned(),
        "$now()".to_owned(),
        "a".repeat(8_193),
        lists(MOST_EXPRESSION_DEPTH + 1),
    ] {
        assert_eq!(
            error(validated(&expression)),
            "JsonataValidationError",
            "{expression}"
        );
    }
}

/// A value that an expression gives is answered as it is, texts past ASCII among it.
///
/// Scenario: `evaluate_jsonata` is asked `a.b` over an object whose `a.b` is a list of a number, a text past ASCII, a boolean and `null`.
///
/// Expected behavior:
/// - the answer is that list, with nothing else said of it.
#[test]
fn a_value_is_answered_as_it_is() {
    let list = Json::Array(vec![
        number("1"),
        text("café"),
        Json::Bool(true),
        Json::Null,
    ]);
    let context = object(&[("a", object(&[("b", list.clone())]))]);

    assert_eq!(value(evaluated("a.b", context)), list);
}

/// What an expression does not give is answered as `null`, as the cases record what is missing.
///
/// Scenario: `evaluate_jsonata` is asked `nothing.here` over an empty object.
///
/// Expected behavior:
/// - the answer is `null`, with nothing else said of it.
#[test]
fn what_is_missing_is_answered_as_null() {
    assert_eq!(value(evaluated("nothing.here", object(&[]))), Json::Null);
}

/// A text that does not read is refused as `JsonataValidationError` when it is asked to be evaluated, and nothing of it is evaluated.
///
/// Scenario: `evaluate_jsonata` is asked `1 +` over an empty object.
///
/// Expected behavior:
/// - it is refused with the error `JsonataValidationError`.
#[test]
fn a_text_that_does_not_read_is_refused_before_it_is_evaluated() {
    assert_eq!(
        error(evaluated("1 +", object(&[]))),
        "JsonataValidationError"
    );
}

/// An evaluation that fails is refused as `JsonataEvaluationError`: where `JSONata` stops, and where the value is one that JSON cannot hold.
///
/// Scenario: `evaluate_jsonata` is asked `1 + "a"`, and `$sum`, a function, over an empty object.
///
/// Expected behavior:
/// - each is refused with the error `JsonataEvaluationError`.
#[test]
fn an_evaluation_that_fails_is_refused() {
    for expression in ["1 + \"a\"", "$sum"] {
        assert_eq!(
            error(evaluated(expression, object(&[]))),
            "JsonataEvaluationError",
            "{expression}"
        );
    }
}

/// A number goes to this engine as its own reader of JSON reads it, and comes back as its own writer writes it, and the slot says no type of it: a whole number, one with a fraction, one with an exponent, and one past 2 to the 53rd, which this engine holds as a double.
///
/// Scenario: `evaluate_jsonata` is asked `n` over an object whose `n` is, in turn, `3`, `2.5`, `1e+21`, `1e-07`, `1E3`, `9007199254740993` and `12345678901234567890123`.
///
/// Expected behavior:
/// - each is answered as this engine writes it: `3`, `2.5`, `1e+21`, `1e-7`, `1000`, `9007199254740992` and `1.2345678901234568e+22`;
/// - no type is said of any.
#[test]
fn a_number_is_read_and_written_by_this_engine_s_own_json() {
    let forms = [
        ("3", "3"),
        ("2.5", "2.5"),
        ("1e+21", "1e+21"),
        ("1e-07", "1e-7"),
        ("1E3", "1000"),
        ("9007199254740993", "9007199254740992"),
        ("12345678901234567890123", "1.2345678901234568e+22"),
    ];

    for (asked, written) in forms {
        let context = object(&[("n", number(asked))]);
        assert_eq!(value(evaluated("n", context)), number(written), "{asked}");
    }
}

/// An object's keys keep their order, both ways between the question and this engine.
///
/// Scenario: `evaluate_jsonata` is asked `$` over an object whose keys are `z` and `a`, the second holding an object whose keys are `y` and `b`.
///
/// Expected behavior:
/// - the answer is the same object, its keys and those within it in their order.
#[test]
fn an_object_keeps_its_keys_in_their_order() {
    let context = object(&[
        ("z", number("1")),
        ("a", object(&[("y", number("2")), ("b", number("3"))])),
    ]);

    assert_eq!(value(evaluated("$", context.clone())), context);
}

/// A question out of its call's form is refused by the slot, in words that no engine's error is named, and the engine is not asked.
///
/// Scenario: each question holds `1 +`, which this engine refuses to read, as its `expression`, or holds no text there: `validate_jsonata` is asked one that holds another member; `evaluate_jsonata` one that lacks its context, one whose context is a number past every double, and one whose expression is a number.
///
/// Expected behavior:
/// - each is refused with words that open with `the question is out of form:`, and say what is wrong.
#[test]
fn a_question_out_of_form_is_refused_by_the_slot_and_the_engine_is_not_asked() {
    let questions = [
        (
            "validate_jsonata",
            object(&[("expression", text("1 +")), ("more", Json::Null)]),
            "it holds the member `more`, which the call does not take",
        ),
        (
            "evaluate_jsonata",
            object(&[("expression", text("1 +"))]),
            "it lacks the member `context`",
        ),
        (
            "evaluate_jsonata",
            object(&[("expression", text("1 +")), ("context", number("1e400"))]),
            "this engine's reader of JSON does not read its `context`",
        ),
        (
            "evaluate_jsonata",
            object(&[("expression", number("1")), ("context", object(&[]))]),
            "its `expression` is no text",
        ),
    ];

    for (call, question, says) in questions {
        let refused = error(slot(call)(&question));
        assert!(
            refused.starts_with("the question is out of form: ") && refused.contains(says),
            "{refused}"
        );
    }
}

/// The slots of `validate_jsonata` and `evaluate_jsonata` are filled for set 3 and for no other set, and another call of set 3 is open.
///
/// Scenario: the engine's slots are asked for each of the two calls in each set from 1 to 10, and for `evaluate_cel` in set 3.
///
/// Expected behavior:
/// - each of the two calls has a slot in set 3 alone;
/// - `evaluate_cel` has none.
#[test]
fn the_two_slots_are_filled_for_set_three_alone() {
    for call in ["validate_jsonata", "evaluate_jsonata"] {
        let filled: Vec<usize> = (1..=10)
            .filter(|set| replay::engine(*set, call).is_some())
            .collect();
        assert_eq!(filled, [3], "{call}");
    }
    assert!(replay::engine(3, "evaluate_cel").is_none());
}
