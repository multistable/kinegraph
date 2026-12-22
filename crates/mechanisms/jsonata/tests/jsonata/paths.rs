// SPDX-License-Identifier: Apache-2.0
//! Which texts are paths, and the steps that each reads; which are refused as no path; and what is said of a text that is no expression.

use std::hash::{BuildHasher, RandomState};

use kinegraph_jsonata::{Path, Refusal, Step, Unread};

use crate::BOUNDS;

/// Returns a key step.
fn key(name: &str) -> Step {
    Step::Key(name.to_owned())
}

/// A path reads its keys and indexes in the order that they are written, with an index from the end where it is negative.
///
/// Scenario: a path into the first item of a list and through it, one with a key in backticks, one with two indexes on one key, and one with a negative index.
///
/// Expected behavior:
/// - each gives its keys and indexes, in order;
/// - the key in backticks is given without them.
#[test]
fn a_path_reads_its_keys_and_indexes_in_order() {
    let cases = [
        (
            "order.lines[0].sku",
            vec![key("order"), key("lines"), Step::Index(0), key("sku")],
        ),
        (
            "orders.`order-1`.total",
            vec![key("orders"), key("order-1"), key("total")],
        ),
        ("a[0][2]", vec![key("a"), Step::Index(0), Step::Index(2)]),
        ("items[-1]", vec![key("items"), Step::Index(-1)]),
    ];

    for (text, steps) in cases {
        assert_eq!(Path::parse(text, BOUNDS).unwrap().steps(), steps, "{text}");
    }
}

/// `$` at the start of a path names the whole of what it reads from, so the path with it and the path without it are one.
///
/// Scenario: `$.order.total` and `order.total`.
///
/// Expected behavior:
/// - the two are equal;
/// - each reads `order`, then `total`.
#[test]
fn a_path_from_the_whole_is_the_path_without_it() {
    let with = Path::parse("$.order.total", BOUNDS).unwrap();
    let without = Path::parse("order.total", BOUNDS).unwrap();

    assert_eq!(with, without);
    assert_eq!(with.steps(), [key("order"), key("total")]);
}

/// Two paths are equal where they read the same keys and indexes, and equal paths hash alike; paths that read others are unequal.
///
/// Scenario: `$.order.lines[0]` and `order.lines[0]`; then `order.lines[0]` beside `orders.lines[0]`, `order.line[0]` and `order.lines[1]`, each of which differs from it at one step alone, and beside `order.lines` and `lines[0]`.
///
/// Expected behavior:
/// - the first two are equal, and hash alike;
/// - `order.lines[0]` is equal to none of the others.
#[test]
fn equal_paths_hash_alike_and_other_paths_are_unequal() {
    let state = RandomState::new();
    let with = Path::parse("$.order.lines[0]", BOUNDS).unwrap();
    let without = Path::parse("order.lines[0]", BOUNDS).unwrap();

    assert_eq!(with, without);
    assert_eq!(state.hash_one(&with), state.hash_one(&without));
    for other in [
        "orders.lines[0]",
        "order.line[0]",
        "order.lines[1]",
        "order.lines",
        "lines[0]",
    ] {
        assert_ne!(without, Path::parse(other, BOUNDS).unwrap(), "{other}");
    }
}

/// An expression that is more than keys and indexes is no path.
///
/// Scenario: expressions of each other form that a path's grammar shares: an operator, a call, a filter, an index that is no whole number, a wildcard, the descendants, `$` alone or with an index, a variable, the parent, a binding, a kept list, a step in parentheses, a grouping, a sort, a literal and a built list.
///
/// Expected behavior:
/// - each is refused as no path.
#[test]
fn an_expression_that_is_more_than_keys_and_indexes_is_no_path() {
    let texts = [
        "a + b",
        "$string(a)",
        "a[b > 1]",
        "a[1.5]",
        "a[x]",
        "a[--1]",
        "a.*",
        "a.**.b",
        "$",
        "$[0]",
        "$[0].a",
        "$.$",
        "$$.a",
        "$x.a",
        "a.%.b",
        "a@$x.b",
        "a#$i.b",
        "a[]",
        "(a).b",
        "a.(b)",
        "a{\"k\": b}",
        "a^(b)",
        "\"a\"",
        "1",
        "[a]",
    ];

    for text in texts {
        assert_eq!(
            Path::parse(text, BOUNDS).err(),
            Some(Refusal::NoPath),
            "{text}"
        );
    }
}

/// A text in which `JSONata` reads no expression is refused with what `JSONata` says of it: its code, and where in the text it stopped, where that is less than the whole text.
///
/// Scenario: a path with a number as a step, of a letter within ASCII and of one beyond it; an operator with nothing after it; a bracket that closes nothing; and a string literal that is never closed.
///
/// Expected behavior:
/// - each is refused as unread, with `JSONata`'s code: `S0213`, `S0207`, `S0201` and `S0101`;
/// - the operator and the bracket say where `JSONata` stopped, in code points; the others, whose span is the whole text, say no place.
#[test]
fn a_text_that_is_no_expression_is_refused_with_what_jsonata_says() {
    let texts = ["a.0", "é.0", "a +", "a ] 1", "\"ab"];

    let said: Vec<_> = texts
        .into_iter()
        .map(|text| match Path::parse(text, BOUNDS).err() {
            Some(Refusal::Unread(Unread { code, at })) => (text, code, at),
            other => panic!("{text} is refused as {other:?}"),
        })
        .collect();

    let code = |code: &str| Some(code.to_owned());
    assert_eq!(
        said,
        [
            ("a.0", code("S0213"), None),
            ("é.0", code("S0213"), None),
            ("a +", code("S0207"), Some(3..3)),
            ("a ] 1", code("S0201"), Some(2..3)),
            ("\"ab", code("S0101"), None),
        ]
    );
}

/// A path is read on any thread, and shared between threads.
///
/// Scenario: a path parsed on the check's thread, and its steps read on another.
///
/// Expected behavior:
/// - the other thread reads the same steps.
#[test]
fn a_path_is_shared_between_threads() {
    let path = Path::parse("order.total", BOUNDS).unwrap();

    let steps = std::thread::scope(|scope| scope.spawn(|| path.steps().to_vec()).join().unwrap());

    assert_eq!(steps, [key("order"), key("total")]);
}

/// A step is written as a path writes it, and a path reads it back: a key that is a plain name
/// as it is, any other key between backticks, the four words that `JSONata` reads as values
/// among them, and an index between brackets.
///
/// Scenario: the keys `a`, `_t`, `t1`, `T`, `and`, `or`, `in`, `function`, `true`, `false`,
/// `null`, `undefined`, `t-1`, `1t` and `a b`, and the indexes 0 and -1, each written after
/// `steps`; and `steps.true` as written.
///
/// Expected behavior:
/// - `a`, `_t`, `t1`, `T`, `and`, `or`, `in` and `function` are written as they are, the others
///   between backticks, and the indexes as `[0]` and `[-1]`;
/// - each written path is read back as `steps` and the step;
/// - `steps.true` is refused with `S0213`, since `true` there is a value.
#[test]
fn a_step_is_written_as_a_path_reads_it_back() {
    let written = |step: &Step| step.to_string();
    let keys = [
        ("a", "a"),
        ("_t", "_t"),
        ("t1", "t1"),
        ("T", "T"),
        ("and", "and"),
        ("or", "or"),
        ("in", "in"),
        ("function", "function"),
        ("true", "`true`"),
        ("false", "`false`"),
        ("null", "`null`"),
        ("undefined", "`undefined`"),
        ("t-1", "`t-1`"),
        ("1t", "`1t`"),
        ("a b", "`a b`"),
    ];
    let steps = (keys.iter())
        .map(|(name, form)| (key(name), (*form).to_owned()))
        .chain([
            (Step::Index(0), "[0]".to_owned()),
            (Step::Index(-1), "[-1]".to_owned()),
        ]);
    for (step, form) in steps {
        assert_eq!(written(&step), form);
        let joined = match step {
            Step::Key(_) => format!("steps.{form}"),
            Step::Index(_) => format!("steps{form}"),
        };
        let path = Path::parse(&joined, BOUNDS).unwrap();
        assert_eq!(path.steps(), [key("steps"), step], "{joined}");
    }
    let refused = Path::parse("steps.true", BOUNDS).err();
    assert!(
        matches!(&refused, Some(Refusal::Unread(Unread { code, at: None })) if code.as_deref() == Some("S0213")),
        "{refused:?}"
    );
}
