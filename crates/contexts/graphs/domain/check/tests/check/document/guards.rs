// SPDX-License-Identifier: Apache-2.0
//! Each guard judged before a graph is made (document §5, bounds §2, §6, B2): an expression in
//! `JSONata`, or a predicate built within its bounds, each subject a path and each value of the
//! form that its operator takes.

use graphs::{Name, Rule};
use serde_json::{Value, json};

use crate::document::{NO_EXPRESSION, changed, checked, document, found, guarded, refused_with};

/// Where the last transform's guard stands in the [`document`].
const WHEN: &str = "/nodes/4/when";

/// Returns the [`document`] whose last transform is guarded by `guard`.
fn guarded_by(guard: Value) -> Value {
    changed(document(), WHEN, Some(guard))
}

/// Returns a predicate that tests `input.a`, within `levels - 1` predicates `not`, so that it is
/// `levels` deep.
fn negated(levels: usize) -> Value {
    (1..levels).fold(
        json!({"op": "exists", "subject": "input.a"}),
        |inner, _| json!({"op": "not", "condition": inner}),
    )
}

/// A guard is judged where it stands, on a node, on an edge and on a case, and each is given by
/// its form.
///
/// Scenario: the last transform is guarded by a predicate that joins three tests with `and`, one
/// of them under `not`; the edge from the wait by an expression; and the switch's case by a
/// predicate `matches`.
///
/// Expected behavior:
/// - the graph gives each guard by its form: the node's a predicate of the subjects `input.a`,
///   `input.b` and `input.c[0]`, the edge's an expression, the case's a predicate of
///   `steps.amount.output.value`.
#[test]
fn a_guard_is_judged_where_it_stands_and_given_by_its_form() {
    let node = json!({"op": "and", "conditions": [
        {"op": "equals", "subject": "input.a", "value": {"k": [1, "x"]}},
        {"op": "not", "condition": {"op": "in", "subject": "input.b", "value": [1, 2]}},
        {"op": "greater_than", "subject": "input.c[0]", "value": 3}
    ]});
    let case = json!({"op": "matches", "subject": "steps.amount.output.value", "value": "^1"});
    let document = guarded_by(node);
    let document = changed(document, "/edges/4/when", Some(json!({"$expr": "true"})));
    let document = changed(document, "/nodes/2/with/cases/0/when", Some(case));
    let graph = checked(&document).unwrap();
    let done = graph.nodes()[4].when().map(guarded);
    let subjects = json!({"predicate": ["input.a", "input.b", "input.c.[0]"]});
    assert_eq!(done, Some(subjects));
    let done = Name("done".to_owned());
    let mut entering = graph.in_edges(&done);
    let edge = entering.find(|edge| edge.from().0 == "hold").unwrap();
    let edge = edge.when().map(guarded);
    assert_eq!(edge, Some(json!({"expression": "true"})));
    let kinegraph_check::Shape::Choice(route) = graph.nodes()[2].shape() else {
        panic!("route is no choice");
    };
    let case = guarded(route.cases()[0].when());
    assert_eq!(case, json!({"predicate": ["steps.amount.output.value"]}));
}

/// A guard that is neither an expression nor a predicate is refused at it, and so is an
/// expression that is not read. An expression that names its language with `lang` is no
/// expression, whatever language it names.
///
/// Scenario: the last transform's guard is in turn `true`; an object of neither `$expr` nor
/// `op`; an object of `$expr` and another key, `with`, then `lang` with `jsonata`, then `lang`
/// with `cel`; an object whose `$expr` is no text, `5`; an object of `$expr` and `op`, with
/// `equals`, which stands nearest to a predicate; and the expression `input.a >`.
///
/// Expected behavior:
/// - each is refused with one finding, at the guard, which says what a guard is, or where
///   `JSONata` stopped; an object with `$expr` that is no expression is found as at every other
///   place, as no expression.
#[test]
fn a_guard_that_is_neither_or_not_read_is_refused() {
    let refusals = [
        (
            json!(true),
            Rule::WrongForm,
            "A guard is an expression or a predicate, and this value is neither.",
        ),
        (
            json!({"subject": "input.a"}),
            Rule::WrongForm,
            "A guard is an expression, with the key \"$expr\", or a predicate, with the key \
             \"op\", and this object holds neither.",
        ),
        (
            json!({"$expr": "true", "with": 1}),
            Rule::WrongForm,
            NO_EXPRESSION,
        ),
        (
            json!({"$expr": "input.a > 1", "lang": "jsonata"}),
            Rule::WrongForm,
            NO_EXPRESSION,
        ),
        (
            json!({"$expr": "input.a > 1", "lang": "cel"}),
            Rule::WrongForm,
            NO_EXPRESSION,
        ),
        (json!({"$expr": 5}), Rule::WrongForm, NO_EXPRESSION),
        (
            json!({"$expr": "input.a", "op": "equals"}),
            Rule::WrongForm,
            NO_EXPRESSION,
        ),
        (
            json!({"$expr": "input.a >"}),
            Rule::NotParsed,
            "JSONata reads no expression in this text, and stops at its end (S0207).",
        ),
    ];
    for (guard, rule, message) in refusals {
        assert_eq!(
            checked(&guarded_by(guard.clone())).unwrap_err(),
            [found(WHEN, rule, message)],
            "{guard}"
        );
    }
}

/// A predicate is refused where it is not of its form: each fault at its own position.
///
/// Scenario: the last transform's guard is a predicate `and` whose conditions are, in turn: a
/// test of `op` `near`; `or` of one condition; `not` whose condition is a text; a test whose
/// subject is no path; one whose value is an expression; `less_than` against `true`; `in`
/// against a text; `starts_with` with no `value` and a field it does not take; `matches`
/// against a text that the regex crate does not read; and an `and`, an `or` and a `not`, each
/// well formed but for a field more that it does not take: `condition` beside the first two,
/// and `conditions` beside the third, each the other's own.
///
/// Expected behavior:
/// - one finding for each, at the field that is wrong, in the order written.
#[test]
fn a_predicate_not_of_its_form_is_refused_at_each_fault() {
    let there = json!({"op": "exists", "subject": "input.a"});
    let guard = json!({"op": "and", "conditions": [
        {"op": "near", "subject": "input.a"},
        {"op": "or", "conditions": [{"op": "exists", "subject": "input.a"}]},
        {"op": "not", "condition": "input.a"},
        {"op": "exists", "subject": "input.a + 1"},
        {"op": "equals", "subject": "input.a", "value": {"$expr": "input.b"}},
        {"op": "less_than", "subject": "input.a", "value": true},
        {"op": "in", "subject": "input.a", "value": "ab"},
        {"op": "starts_with", "subject": "input.a", "prefix": "a"},
        {"op": "matches", "subject": "input.a", "value": "("},
        {"op": "and", "conditions": [there, there], "condition": there},
        {"op": "or", "conditions": [there, there], "condition": there},
        {"op": "not", "condition": there, "conditions": [there, there]}
    ]});
    let at = |index: usize, field: &str| format!("{WHEN}/conditions/{index}{field}");
    let not_taken = |index: usize, field: &str| {
        let message = format!("A predicate takes no field \"{field}\".");
        let at = at(index, &format!("/{field}"));
        found(&at, Rule::FieldNotTaken, &message)
    };
    let refused = refused_with(WHEN, Some(guard));
    let operators = "\"op\" is one of and, or, not, equals, not_equals, greater_than, \
                     greater_than_or_equal, less_than, less_than_or_equal, in, not_in, contains, \
                     not_contains, starts_with, ends_with, matches, exists, not_exists, is_null, \
                     is_not_null, is_truthy, is_falsy, and this value is none of them.";
    assert_eq!(
        refused,
        [
            found(&at(0, "/op"), Rule::NotOneOf, operators),
            found(
                &at(1, "/conditions"),
                Rule::OutOfBounds,
                "\"and\" and \"or\" join a list of two predicates or more, and this value is not \
                 one."
            ),
            found(
                &at(2, "/condition"),
                Rule::WrongForm,
                "A condition is a predicate, an object with the key \"op\", and this value is \
                 not one."
            ),
            found(
                &at(3, "/subject"),
                Rule::WrongForm,
                "A subject is a path, keys and indexes alone, and this expression is more."
            ),
            found(
                &at(4, "/value"),
                Rule::ExpressionNotTaken,
                "A predicate's value is a literal, and this object is an expression."
            ),
            found(
                &at(5, "/value"),
                Rule::WrongForm,
                "A comparison orders its subject against a number or a text, and this value is \
                 neither."
            ),
            found(
                &at(6, "/value"),
                Rule::WrongForm,
                "\"in\" and \"not_in\" look in a list of literals, and this value is no list."
            ),
            found(
                &at(7, ""),
                Rule::FieldNotStated,
                "A predicate states \"value\", and this one does not."
            ),
            not_taken(7, "prefix"),
            found(
                &at(8, "/value"),
                Rule::NotParsed,
                "The regex crate reads no pattern in this text."
            ),
            not_taken(9, "condition"),
            not_taken(10, "condition"),
            not_taken(11, "conditions"),
        ]
    );
}

/// A predicate's subject is a path, and an empty text is none: it is refused as a text in which no
/// expression is read.
///
/// Scenario: the last transform's guard is the predicate `exists` of the subject `""`.
///
/// Expected behavior:
/// - it is refused with one finding, at the subject.
#[test]
fn a_predicate_whose_subject_is_an_empty_text_is_refused_at_it() {
    let message = "JSONata reads no expression in this text (S0207).";
    assert_eq!(
        refused_with(WHEN, Some(json!({"op": "exists", "subject": ""}))),
        [found(&format!("{WHEN}/subject"), Rule::NotParsed, message)]
    );
}

/// An operator that tests its subject against nothing takes no value: one beside it is refused.
///
/// Scenario: the last transform's guard is `and` of a test of `input.a` by each of the six
/// operators `exists`, `not_exists`, `is_null`, `is_not_null`, `is_truthy` and `is_falsy`, each
/// with the `value` `true` beside its subject.
///
/// Expected behavior:
/// - one finding for each, at its `value`, as a field that a predicate does not take.
#[test]
fn a_value_beside_an_operator_that_takes_none_is_refused_at_it() {
    let operators = [
        "exists",
        "not_exists",
        "is_null",
        "is_not_null",
        "is_truthy",
        "is_falsy",
    ];
    let conditions = operators.map(|op| json!({"op": op, "subject": "input.a", "value": true}));
    let message = "A predicate takes no field \"value\".";
    let expected: Vec<_> = (0..operators.len())
        .map(|index| format!("{WHEN}/conditions/{index}/value"))
        .map(|at| found(&at, Rule::FieldNotTaken, message))
        .collect();
    assert_eq!(
        refused_with(WHEN, Some(json!({"op": "and", "conditions": conditions}))),
        expected
    );
}

/// A predicate's value is a literal at every position inside it: an expression nested in it is
/// refused where it stands.
///
/// Scenario: the last transform's guard is `and` of `equals` against `{"k": [{"$expr":
/// "input.b"}]}`, and of `in` a list whose second item is `{"k": {"$expr": "input.c"}}`.
///
/// Expected behavior:
/// - two findings, each at the inner expression's own position.
#[test]
fn a_predicate_s_value_holds_no_expression_at_any_position() {
    let guard = json!({"op": "and", "conditions": [
        {"op": "equals", "subject": "input.a", "value": {"k": [{"$expr": "input.b"}]}},
        {"op": "in", "subject": "input.a", "value": [1, {"k": {"$expr": "input.c"}}]}
    ]});
    let message = "A predicate's value is a literal, and this object is an expression.";
    assert_eq!(
        refused_with(WHEN, Some(guard)),
        [
            found(
                &format!("{WHEN}/conditions/0/value/k/0"),
                Rule::ExpressionNotTaken,
                message
            ),
            found(
                &format!("{WHEN}/conditions/1/value/1/k"),
                Rule::ExpressionNotTaken,
                message
            ),
        ]
    );
}

/// A predicate as deep as its bound is built, and one a level deeper is refused, at it.
///
/// Scenario: the last transform's guard is a test within 63 predicates `not`, 64 deep, and then
/// within 64.
///
/// Expected behavior:
/// - the first checks;
/// - the second is refused at the guard, as deeper than 64 levels.
#[test]
fn a_predicate_is_refused_one_level_past_its_bound() {
    assert!(checked(&guarded_by(negated(64))).is_ok());
    let message = "A predicate is 64 levels deep at most, counted through the predicates that \
                   it joins, and this one is deeper.";
    assert_eq!(
        checked(&guarded_by(negated(65))).unwrap_err(),
        [found(WHEN, Rule::OutOfBounds, message)]
    );
}

/// A pattern of as many characters as its bound is built, and one of one more is refused; a
/// pattern that builds to within its bound is built, and one that builds to more is refused;
/// each at the pattern.
///
/// Scenario: the last transform's guard is `matches` against `a` written 8,192 times, then 8,193
/// times; then against `\w{200}c` and `\w{300}c`, each of a few characters.
///
/// Expected behavior:
/// - the pattern at its bound of characters and the one that builds to within its bound check;
/// - the other two are each refused at the pattern, the one by its characters, the other by
///   what it builds to.
#[test]
fn a_pattern_is_refused_past_its_bounds() {
    let matches = |pattern: &str| {
        guarded_by(json!({"op": "matches", "subject": "input.a", "value": pattern}))
    };
    let at = format!("{WHEN}/value");
    assert!(checked(&matches(&"a".repeat(8_192))).is_ok());
    let long = "A pattern holds 8,192 characters at most, and this one holds 8,193.";
    assert_eq!(
        checked(&matches(&"a".repeat(8_193))).unwrap_err(),
        [found(&at, Rule::OutOfBounds, long)]
    );
    assert!(checked(&matches(r"\w{200}c")).is_ok());
    let large = "A pattern builds to 10,485,760 bytes at most, as the regex crate counts what it \
                 builds, and this one builds to more.";
    assert_eq!(
        checked(&matches(r"\w{300}c")).unwrap_err(),
        [found(&at, Rule::OutOfBounds, large)]
    );
}
