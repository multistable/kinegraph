// SPDX-License-Identifier: Apache-2.0
//! What an expression gives, by the form of its tree, and what it reads.

use kinegraph_jsonata::{Expression, Gives, Missing, Read, Step, Type};
use serde_json::json;

/// Returns what `text` gives.
fn gives(text: &str) -> Gives {
    Expression::parse(text).unwrap().gives().clone()
}

/// Returns the keys `keys`, in order.
fn keys(keys: &[&str]) -> Vec<Step> {
    keys.iter()
        .map(|key| Step::Key((*key).to_owned()))
        .collect()
}

/// Returns the read of `steps` from the whole.
fn whole(steps: &[&str]) -> Gives {
    Gives::Read(Read {
        within: Vec::new(),
        steps: keys(steps),
    })
}

/// Returns the read of `steps` from what `within` reaches.
fn inside(within: &[&str], steps: &[&str]) -> Gives {
    Gives::Read(Read {
        within: keys(within),
        steps: keys(steps),
    })
}

/// A path of keys and indexes is a read of them, from the whole of the value, however it names the whole.
///
/// Scenario: `order.lines[-1].sku`, `$.order.lines[-1].sku` and `$$.order.lines[-1].sku`.
///
/// Expected behavior:
/// - each is the read of `order`, `lines`, the last item and `sku`, from the whole.
#[test]
fn a_path_of_keys_and_indexes_is_a_read_of_them() {
    let read = Gives::Read(Read {
        within: Vec::new(),
        steps: vec![
            Step::Key("order".to_owned()),
            Step::Key("lines".to_owned()),
            Step::Index(-1),
            Step::Key("sku".to_owned()),
        ],
    });

    for text in [
        "order.lines[-1].sku",
        "$.order.lines[-1].sku",
        "$$.order.lines[-1].sku",
    ] {
        assert_eq!(gives(text), read, "{text}");
    }
}

/// Each operator gives by its row: a test of equality, `and` and `or` a boolean, an ordering a boolean, a test of membership a boolean, arithmetic a number, and a joining text, each with its operands.
///
/// Scenario: `order.total = 1`, `a != b`, `a and b`, `a or b`, `order.total > 10`, `order.sku in ["a", "b"]`, `a + b`, `-a` and `a & "x"`.
///
/// Expected behavior:
/// - each gives the case of its row, with the reads and literals that it is worked out from.
#[test]
fn each_operator_gives_by_its_row() {
    let pairs = [
        (
            "order.total = 1",
            Gives::Boolean(Box::new([
                whole(&["order", "total"]),
                Gives::Literal(json!(1)),
            ])),
        ),
        (
            "a != b",
            Gives::Boolean(Box::new([whole(&["a"]), whole(&["b"])])),
        ),
        (
            "a and b",
            Gives::Boolean(Box::new([whole(&["a"]), whole(&["b"])])),
        ),
        (
            "a or b",
            Gives::Boolean(Box::new([whole(&["a"]), whole(&["b"])])),
        ),
        (
            "order.total > 10",
            Gives::Ordering(Box::new([
                whole(&["order", "total"]),
                Gives::Literal(json!(10)),
            ])),
        ),
        (
            "order.sku in [\"a\", \"b\"]",
            Gives::Membership(Box::new([
                whole(&["order", "sku"]),
                Gives::List(vec![Gives::Literal(json!("a")), Gives::Literal(json!("b"))]),
            ])),
        ),
        (
            "a + b",
            Gives::Arithmetic(vec![whole(&["a"]), whole(&["b"])]),
        ),
        ("-a", Gives::Arithmetic(vec![whole(&["a"])])),
        (
            "a & \"x\"",
            Gives::Joining(vec![whole(&["a"]), Gives::Literal(json!("x"))]),
        ),
    ];

    for (text, expected) in pairs {
        assert_eq!(gives(text), expected, "{text}");
    }
}

/// An object built with its keys written out gives each key with what it is given, and a list built item by item gives its items; an object with a key worked out gives anything.
///
/// Scenario: `{"total": order.total, "count": 1}`, `[order.total, 1]` and `{order.key: 1}`.
///
/// Expected behavior:
/// - the first gives each key with its read or its literal;
/// - the second gives the read and the literal as its items;
/// - the third gives anything, with the read of its key and its literal.
#[test]
fn a_built_object_and_a_built_list_give_what_they_are_built_of() {
    assert_eq!(
        gives("{\"total\": order.total, \"count\": 1}"),
        Gives::Object(vec![
            ("total".to_owned(), whole(&["order", "total"])),
            ("count".to_owned(), Gives::Literal(json!(1))),
        ])
    );
    assert_eq!(
        gives("[order.total, 1]"),
        Gives::List(vec![whole(&["order", "total"]), Gives::Literal(json!(1))])
    );
    assert_eq!(
        gives("{order.key: 1}"),
        Gives::Unknown(vec![whole(&["order", "key"]), Gives::Literal(json!(1))])
    );
}

/// A call of `JSONata`'s function gives what the function gives, with its arguments: the value on the left of `~>` first, and what the call is evaluated at where it leaves out the first.
///
/// Scenario: `$string(order.total)`, `order.total ~> $string()`, `order.total ~> $string`, and `order.lines.$string()`.
///
/// Expected behavior:
/// - the first three are a call of `$string`, which gives text and gives none where an argument gives none, with the read of `order.total` as its argument;
/// - the last gives anything, with the read of `order.lines` and the call of `$string` on each of its items.
#[test]
fn a_call_gives_what_its_function_gives() {
    for text in [
        "$string(order.total)",
        "order.total ~> $string()",
        "order.total ~> $string",
    ] {
        let Gives::Call(function, arguments) = gives(text) else {
            panic!("{text} is no call");
        };
        assert_eq!(
            (function.name, function.gives, function.missing),
            ("string", Type::Text, Missing::WhereAnArgumentMayBe),
            "{text}"
        );
        assert_eq!(arguments, vec![whole(&["order", "total"])], "{text}");
    }

    let Gives::Unknown(operands) = gives("order.lines.$string()") else {
        panic!("the path that calls is known");
    };
    let [read, Gives::Call(function, arguments)] = operands.as_slice() else {
        panic!("{operands:?}");
    };
    assert_eq!(*read, whole(&["order", "lines"]));
    assert_eq!(function.name, "string");
    assert_eq!(*arguments, vec![inside(&["order", "lines"], &[])]);
}

/// A parameter that takes a list of a type is given a read as it is written, so that the check can take a read that steps through a list by a key as the list of what the items give.
///
/// Scenario: `$sum(order.lines.price)`.
///
/// Expected behavior:
/// - it is a call of `$sum`, whose one parameter takes a list of numbers, with the read of `order.lines.price` as its argument.
#[test]
fn a_parameter_that_takes_a_list_is_given_the_read_as_it_is_written() {
    let Gives::Call(function, arguments) = gives("$sum(order.lines.price)") else {
        panic!("the sum is no call");
    };

    assert_eq!(function.name, "sum");
    assert_eq!(
        function
            .parameters
            .iter()
            .map(|parameter| parameter.takes)
            .collect::<Vec<_>>(),
        [Type::List(&Type::Number)]
    );
    assert_eq!(arguments, vec![whole(&["order", "lines", "price"])]);
}

/// A name that the expression binds is no call of `JSONata`'s function of that name, and a function named and not called gives a function.
///
/// Scenario: `($string := $uppercase; $string(a))`, `$string` alone, and `/a+/`.
///
/// Expected behavior:
/// - the first gives anything;
/// - the second and the third give a function.
#[test]
fn a_bound_name_is_no_call_and_a_named_function_gives_a_function() {
    assert!(matches!(
        gives("($string := $uppercase; $string(a))"),
        Gives::Unknown(_)
    ));
    assert_eq!(gives("$string"), Gives::Function);
    assert_eq!(gives("/a+/"), Gives::Function);
}

/// What an expression reads is each read that it is worked out from: a filter reads within each item of what it filters, and a step that is no key ends the read.
///
/// Scenario: `order.lines[price > 10].sku`, `order.*.total`, and `a ? b.c : 1`.
///
/// Expected behavior:
/// - the first reads `price` within each item of `order.lines`, and `order.lines.sku`;
/// - the second reads `order` alone;
/// - the third reads `a` and `b.c`.
#[test]
fn an_expression_reads_what_it_is_worked_out_from() {
    let reads = |text: &str| -> Vec<Read> {
        Expression::parse(text)
            .unwrap()
            .reads()
            .into_iter()
            .cloned()
            .collect()
    };
    let read = |gives: Gives| {
        let Gives::Read(read) = gives else {
            panic!("{gives:?} is no read");
        };
        read
    };

    assert_eq!(
        reads("order.lines[price > 10].sku"),
        vec![
            read(inside(&["order", "lines"], &["price"])),
            read(whole(&["order", "lines", "sku"])),
        ]
    );
    assert_eq!(reads("order.*.total"), vec![read(whole(&["order"]))]);
    assert_eq!(
        reads("a ? b.c : 1"),
        vec![read(whole(&["a"])), read(whole(&["b", "c"]))]
    );
}
