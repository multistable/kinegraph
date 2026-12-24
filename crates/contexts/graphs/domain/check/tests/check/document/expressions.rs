// SPDX-License-Identifier: Apache-2.0
//! Each value at a position that takes an expression, by its form (document §4), and each
//! expression judged before a graph is made (bounds §2, §6, B2; document §7, 10 and 12): parsed
//! as `JSONata` within its bounds, and refused where it writes what it may not, with the place in
//! its text where `JSONata` stopped; a literal text that is a path from a source refused, with
//! the expression meant.

use graphs::Rule;
use json_strategies::values;
use kinegraph_check::{DurationSeconds, Shape, parse};
use pointer::Pointer;
use proptest::prop_assert_eq;
use proptest::test_runner::TestRunner;
use serde_json::{Value, json};

use crate::document::{
    NO_EXPRESSION, changed, checked, document, form, found, pinged, refused_with,
};

/// Where the first transform's value stands in the [`document`].
const VALUE: &str = "/nodes/1/with/value";

/// Returns the [`document`] whose first transform's value is `{"$expr": text}`.
fn expressed(text: &str) -> Value {
    changed(document(), VALUE, Some(json!({"$expr": text})))
}

/// Returns `text` nested in `levels` lists, each of which is one level of an expression's tree.
fn lists(text: &str, levels: usize) -> String {
    format!("{}{text}{}", "[".repeat(levels), "]".repeat(levels))
}

/// A value at a position that takes an expression is given by its form at each position: an
/// object or a list in which an expression stands, member by member or item by item, and a
/// literal whole wherever none stands inside.
///
/// Scenario: the first transform's value is an object of an expression, a list of a number and an
/// expression, and an object of a number; the output is a list of `true`.
///
/// Expected behavior:
/// - the value is an object by form, by key: an expression, a list by form of a literal and an
///   expression, and a literal object;
/// - the output is a literal list.
#[test]
fn a_value_is_given_by_its_form_at_each_position() {
    let value = json!({"a": {"$expr": "input.a"}, "b": [1, {"$expr": "input.b"}], "c": {"d": 1}});
    let document = changed(document(), VALUE, Some(value));
    let document = changed(document, "/output", Some(json!([true])));
    let graph = checked(&document).unwrap();
    let Shape::Transform(amount) = graph.nodes()[1].shape() else {
        panic!("amount is no transform");
    };
    let expected = json!({"object": [
        ["a", {"expression": "input.a"}],
        ["b", {"list": [{"literal": 1}, {"expression": "input.b"}]}],
        ["c", {"literal": {"d": 1}}]
    ]});
    assert_eq!(form(amount.value()), expected);
    assert_eq!(graph.output().map(form), Some(json!({"literal": [true]})));
}

/// A value gives each expression in it with its position: the value itself where it is one, and
/// each in an object or a list at its own, the members by their keys' order and the items by
/// theirs; a literal gives none.
///
/// Scenario: the first transform's value is an object whose key `b` holds a list of a number, an
/// expression and an object of an expression, and whose key `a` holds an expression, beside a
/// literal object at `c`; its value is given from `/value`; then the value is one expression,
/// and then a number.
///
/// Expected behavior:
/// - the object gives `input.a` at `/value/a`, `input.b` at `/value/b/1` and `input.c` at
///   `/value/b/2/d`, in that order;
/// - the expression gives itself at `/value`;
/// - the number gives none.
#[test]
fn a_value_gives_each_expression_in_it_at_its_position() {
    let at = Pointer::root().key("value");
    let given = |value: Value| -> Vec<(String, String)> {
        let graph = checked(&changed(document(), VALUE, Some(value))).unwrap();
        let Shape::Transform(amount) = graph.nodes()[1].shape() else {
            panic!("amount is no transform");
        };
        (amount.value().expressions(&at))
            .map(|(at, expression)| (at.as_str().to_owned(), expression.text().to_owned()))
            .collect()
    };
    let object = json!({
        "b": [1, {"$expr": "input.b"}, {"d": {"$expr": "input.c"}}],
        "a": {"$expr": "input.a"},
        "c": {"d": 1}
    });
    let pairs = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        (pairs.iter())
            .map(|(at, text)| ((*at).to_owned(), (*text).to_owned()))
            .collect()
    };
    let expected = [
        ("/value/a", "input.a"),
        ("/value/b/1", "input.b"),
        ("/value/b/2/d", "input.c"),
    ];
    assert_eq!(given(object), pairs(&expected));
    let one = json!({"$expr": "input.a"});
    assert_eq!(given(one), pairs(&[("/value", "input.a")]));
    assert_eq!(given(json!(1)), pairs(&[]));
}

/// A value read by its form and written again is the value that the document wrote, as
/// `serde_json` compares values, which does not see the order of an object's members.
///
/// Scenario: for generated values, the first transform's value is an object that holds the
/// value, an expression, and a list of the value and an expression.
///
/// Expected behavior:
/// - the value that the graph gives, written again, equals the value that the parse read there.
#[test]
fn a_value_read_by_its_form_and_written_again_is_the_value_written() {
    TestRunner::default()
        .run(&values(), |generated| {
            let value = json!({
                "x": generated,
                "e": {"$expr": "input"},
                "l": [generated, {"$expr": "input.cents"}]
            });
            let text = changed(document(), VALUE, Some(value)).to_string();
            let parsed = parse(&text, None).unwrap();
            let graph = checked(parsed.value()).unwrap();
            let Shape::Transform(amount) = graph.nodes()[1].shape() else {
                panic!("amount is no transform");
            };
            prop_assert_eq!(
                &amount.value().written(),
                parsed.value().pointer(VALUE).unwrap()
            );
            Ok(())
        })
        .unwrap();
}

/// An expression of as many characters as its bound is parsed, and one of one more is refused,
/// at it.
///
/// Scenario: the first transform's value is a text literal in `JSONata` of 8,192 characters, and
/// then of 8,193, each a letter of two bytes.
///
/// Expected behavior:
/// - the first checks;
/// - the second is refused at the value, which holds 8,193 characters.
#[test]
fn an_expression_is_refused_one_character_past_its_bound() {
    let at = format!("\"{}\"", "é".repeat(8_190));
    let past = format!("\"{}\"", "é".repeat(8_191));
    assert!(checked(&expressed(&at)).is_ok());
    let message = "An expression holds 8,192 characters at most, and this one holds 8,193.";
    assert_eq!(
        checked(&expressed(&past)).unwrap_err(),
        [found(VALUE, Rule::OutOfBounds, message)]
    );
}

/// An expression whose tree is as deep as its bound is parsed, and one a level deeper is
/// refused, at it.
///
/// Scenario: the first transform's value is `1` within 63 lists, which is 64 deep, and then
/// within 64.
///
/// Expected behavior:
/// - the first checks;
/// - the second is refused at the value, as deeper than 64 levels.
#[test]
fn an_expression_is_refused_one_level_past_its_bound() {
    assert!(checked(&expressed(&lists("1", 63))).is_ok());
    let message = "An expression's tree is 64 levels deep at most, and this one's is deeper.";
    assert_eq!(
        checked(&expressed(&lists("1", 64))).unwrap_err(),
        [found(VALUE, Rule::OutOfBounds, message)]
    );
}

/// An expression that `JSONata` does not read, or that writes what an expression may not, is
/// refused at it, each in a sentence of ours; one that `JSONata` does not read with the place in
/// its text at which it stopped, counted in code points, where `JSONata` names less than the
/// whole text, and then its code.
///
/// Scenario: the first transform's value is in turn: `input.a + `, which ends too soon;
/// `"é" + `, which does too, after a character beyond ASCII; `input.a ] 1`, which writes a
/// bracket that closes nothing at its ninth character; `é ] 1`, which writes one at its third
/// character and fourth byte; `input.items.0`, whose fault `JSONata` names of the whole text; a
/// function written with `function`; `$sum(?, 1)`, which applies a function in part; a call of
/// `$now`; `$toMillis` with two arguments; `a ?? b`; and `a ?: b`.
///
/// Expected behavior:
/// - each is refused with one finding, at the value, which says what is wrong with it: of the
///   rule `not_parsed` for the first five, which `JSONata` does not read, and
///   `expression_not_allowed` for the others.
#[test]
fn an_expression_that_is_not_read_or_writes_what_it_may_not_is_refused_at_it() {
    let unread = [
        ("input.a + ", UNREAD),
        ("\"é\" + ", UNREAD),
        (
            "input.a ] 1",
            "JSONata reads no expression in this text, and stops at its character 9 (S0201).",
        ),
        (
            "é ] 1",
            "JSONata reads no expression in this text, and stops at its character 3 (S0201).",
        ),
        (
            "input.items.0",
            "JSONata reads no expression in this text (S0213).",
        ),
    ];
    let refusals = [
        (
            "function($x) { $x }",
            "An expression makes no function, and this one writes one, with \"function\" or \"λ\".",
        ),
        (
            "$sum(?, 1)",
            "An expression makes no function, and this one makes one by applying another in part, with \"?\" for an argument.",
        ),
        (
            "$now()",
            "An expression names none of JSONata's functions that evaluate a text, read the clock or draw at random, and this one names \"$now\".",
        ),
        (
            "$toMillis(\"2026\", \"[Y]\")",
            "An expression calls \"$toMillis\" with one argument alone, written between its parentheses, and nowhere in the right operand of a \"~>\", and this one does not.",
        ),
        (
            "a ?? b",
            "An expression writes neither \"??\" nor \"?:\", and this one writes \"??\": a condition in parentheses says what it would, as \"($exists(a) ? a : b)\" for \"a ?? b\".",
        ),
        (
            "a ?: b",
            "An expression writes neither \"??\" nor \"?:\", and this one writes \"?:\": a condition in parentheses says what it would, as \"(a ? a : b)\" for \"a ?: b\".",
        ),
    ];
    for (rule, texts) in [
        (Rule::NotParsed, &unread[..]),
        (Rule::ExpressionNotAllowed, &refusals[..]),
    ] {
        for &(text, message) in texts {
            assert_eq!(
                checked(&expressed(text)).unwrap_err(),
                [found(VALUE, rule, message)],
                "{text}"
            );
        }
    }
}

/// The finding of a text that ends where `JSONata` stopped.
const UNREAD: &str = "JSONata reads no expression in this text, and stops at its end (S0207).";

/// An expression stands at any position inside a value that takes one, and is judged there; an
/// object with `$expr` that is no expression is refused wherever it stands.
///
/// Scenario: the first transform's value is an object whose member `a` is a list whose second
/// item is an expression that writes `??`, and whose member `b` is an object of `$expr` and a
/// second key.
///
/// Expected behavior:
/// - two findings: the expression, at its own position, and the object that is no expression,
///   at its own.
#[test]
fn an_expression_inside_a_value_is_judged_where_it_stands() {
    let value = json!({"a": [1, {"$expr": "a ?? b"}], "b": {"$expr": "a", "x": 1}});
    let operator = "An expression writes neither \"??\" nor \"?:\", and this one writes \"??\": a \
                    condition in parentheses says what it would, as \"($exists(a) ? a : b)\" for \
                    \"a ?? b\".";
    assert_eq!(
        refused_with(VALUE, Some(value)),
        [
            found(
                "/nodes/1/with/value/a/1",
                Rule::ExpressionNotAllowed,
                operator
            ),
            found("/nodes/1/with/value/b", Rule::WrongForm, NO_EXPRESSION),
        ]
    );
}

/// A literal text at a position that takes an expression, which opens with `$.` and is nothing
/// but a path from a source, is refused, and the finding writes the expression meant; any other
/// text is a literal.
///
/// Scenario: the first transform's value is `$.input.order_id`; then an object whose member is
/// `$.steps.amount.output`; then `$.order.id`, a path from no source, and `$.input + 1`, which is
/// more than a path; the wait's length is `$.input.seconds`; the output is `$. now`; and the
/// first transform's value is in turn `$.run.id`, `$.space`, `$.secrets.key` and `$.event.id`.
///
/// Expected behavior:
/// - each path from a source, of each of the seven, is refused where it stands, with the
///   expression meant;
/// - `$.order.id` and `$.input + 1` check, each a literal.
#[test]
fn a_literal_text_that_is_a_path_from_a_source_is_refused_with_the_expression_meant() {
    let meant = |path: &str| {
        format!(
            "A text is never read as an expression, and this one is a path from a source: write \
             the expression {{\"$expr\": \"{path}\"}}."
        )
    };
    assert_eq!(
        refused_with(VALUE, Some(json!("$.input.order_id"))),
        [found(VALUE, Rule::PathAsText, &meant("input.order_id"))]
    );
    let value = json!({"total": "$.steps.amount.output"});
    assert_eq!(
        refused_with(VALUE, Some(value)),
        [found(
            "/nodes/1/with/value/total",
            Rule::PathAsText,
            &meant("steps.amount.output")
        )]
    );
    let at = "/nodes/3/with/duration_seconds";
    assert_eq!(
        refused_with(at, Some(json!("$.input.seconds"))),
        [found(at, Rule::PathAsText, &meant("input.seconds"))]
    );
    assert_eq!(
        refused_with("/output", Some(json!("$. now"))),
        [found("/output", Rule::PathAsText, &meant("now"))]
    );
    for path in ["run.id", "space", "secrets.key", "event.id"] {
        let written = format!("$.{path}");
        assert_eq!(
            refused_with(VALUE, Some(json!(written))),
            [found(VALUE, Rule::PathAsText, &meant(path))]
        );
    }
    for text in ["$.order.id", "$.input + 1"] {
        let graph = checked(&changed(document(), VALUE, Some(json!(text)))).unwrap();
        let Shape::Transform(amount) = graph.nodes()[1].shape() else {
            panic!("amount is no transform");
        };
        assert_eq!(form(amount.value()), json!({"literal": text}), "{text}");
    }
}

/// A wait's length that is an expression is parsed, and refused where it is not read; so is an
/// expression in an effect's configuration.
///
/// Scenario: the wait lasts `$now() + 1`; and a node of `shop.ping@1`, whose `config` takes an
/// expression at `note`, writes `a ?: b` there.
///
/// Expected behavior:
/// - the wait is refused at its length, which names `$now`;
/// - the effect is refused at its field, which writes `?:`.
#[test]
fn a_wait_s_and_an_effect_s_expressions_are_judged_where_they_stand() {
    let at = "/nodes/3/with/duration_seconds";
    let now = "An expression names none of JSONata's functions that evaluate a text, read the \
               clock or draw at random, and this one names \"$now\".";
    assert_eq!(
        refused_with(at, Some(json!({"$expr": "$now() + 1"}))),
        [found(at, Rule::ExpressionNotAllowed, now)]
    );
    let config = json!({"config": {
        "type": "object",
        "additionalProperties": false,
        "properties": {"note": {"type": "string", "x-takes": "expression"}}
    }});
    let refused = pinged(&json!({"with": {"note": {"$expr": "a ?: b"}}}), &config).unwrap_err();
    let operator = "An expression writes neither \"??\" nor \"?:\", and this one writes \"?:\": a \
                    condition in parentheses says what it would, as \"(a ? a : b)\" for \"a ?: \
                    b\".";
    assert_eq!(
        refused,
        [found(
            "/nodes/1/with/note",
            Rule::ExpressionNotAllowed,
            operator
        )]
    );
}

/// A wait's length that is an expression is given parsed, with its text.
///
/// Scenario: the wait lasts `input.seconds * 2`.
///
/// Expected behavior:
/// - its length is the expression of that text.
#[test]
fn a_wait_s_length_that_is_an_expression_is_given_parsed() {
    let at = "/nodes/3/with/duration_seconds";
    let document = changed(document(), at, Some(json!({"$expr": "input.seconds * 2"})));
    let graph = checked(&document).unwrap();
    let Shape::Wait(hold) = graph.nodes()[3].shape() else {
        panic!("hold is no wait");
    };
    let DurationSeconds::Expression(expression) = hold.duration_seconds() else {
        panic!("the wait lasts no expression");
    };
    assert_eq!(expression.text(), "input.seconds * 2");
    let data = json!({"input": {"seconds": 30}});
    assert_eq!(expression.parsed().evaluate(&data), Ok(Some(json!(60))));
}

/// Two documents that differ only in the order of an object's members, around an expression, give
/// equal graphs: a graph is of its document however it is written.
///
/// Scenario: the first transform's value is `{"a": {"$expr": "input.a"}, "b": 1}` in one
/// document, and `{"b": 1, "a": {"$expr": "input.a"}}` in another.
///
/// Expected behavior:
/// - the two graphs are equal.
#[test]
fn an_object_s_members_in_another_order_give_an_equal_graph() {
    let first = json!({"a": {"$expr": "input.a"}, "b": 1});
    let second = json!({"b": 1, "a": {"$expr": "input.a"}});
    let first = checked(&changed(document(), VALUE, Some(first))).unwrap();
    let second = checked(&changed(document(), VALUE, Some(second))).unwrap();
    assert_eq!(first, second);
}

/// Two expressions are equal where their texts are, and only there, whatever else they share.
///
/// Scenario: the first transform's value is `input.a` in one document, `input.a` in a second
/// and `input.b`, a text of as many characters, in a third.
///
/// Expected behavior:
/// - the first two values are equal;
/// - the first and the third are not.
#[test]
fn two_expressions_are_equal_where_their_texts_are() {
    let value = |text: &str| {
        let graph = checked(&expressed(text)).unwrap();
        let Shape::Transform(amount) = graph.nodes()[1].shape() else {
            panic!("amount is no transform");
        };
        amount.value().clone()
    };
    assert_eq!(value("input.a"), value("input.a"));
    assert_ne!(value("input.a"), value("input.b"));
}
