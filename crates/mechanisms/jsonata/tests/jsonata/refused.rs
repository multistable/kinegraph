// SPDX-License-Identifier: Apache-2.0
//! An expression is refused where it writes a function, calls one in part, or names one of `JSONata`'s functions that evaluates a text, reads the clock or draws at random.

use kinegraph_jsonata::{Expression, MOST_CHARACTERS, MOST_DEPTH, Refusal};

use crate::texts::lists;

/// Returns why `text` is refused, where it is.
fn refusal(text: &str) -> Option<Refusal> {
    Expression::parse(text).err()
}

/// Returns the refusal of an expression that names `name`.
fn names(name: &str) -> Refusal {
    Refusal::NamesFunction {
        name: name.to_owned(),
    }
}

/// An expression that writes a function is refused, in each of the two ways that `JSONata` writes one.
///
/// Scenario: a function written with `function`, one written with `λ`, and one written inside a call.
///
/// Expected behavior:
/// - each is refused as one that writes a function.
#[test]
fn an_expression_that_writes_a_function_is_refused() {
    for text in [
        "function($x) { $x + 1 }",
        "λ($x) { $x }",
        "$map(items, function($item) { $item.id })",
    ] {
        assert_eq!(refusal(text), Some(Refusal::WritesFunction), "{text}");
    }
}

/// An expression that calls a function with `?` for an argument is refused, since such a call makes a function.
///
/// Scenario: `$substring(?, 0, 1)`.
///
/// Expected behavior:
/// - it is refused as one that applies a function in part.
#[test]
fn an_expression_that_applies_a_function_in_part_is_refused() {
    assert_eq!(refusal("$substring(?, 0, 1)"), Some(Refusal::AppliesInPart));
}

/// An expression that names a function which evaluates a text, reads the clock or draws at random is refused, whether it calls the function, names it as a value, or binds the name.
///
/// Scenario: each of `$eval`, `$now`, `$millis`, `$random` and `$shuffle`, called, named on the right of `~>`, given to another name by `:=`, and bound by `@` in a path.
///
/// Expected behavior:
/// - each is refused as one that names the function, with its name.
#[test]
fn an_expression_that_names_a_function_that_is_never_named_is_refused() {
    for name in ["$eval", "$now", "$millis", "$random", "$shuffle"] {
        for text in [
            format!("{name}()"),
            format!("items ~> {name}"),
            format!("($f := {name}; 1)"),
            format!("items@{name}.id"),
        ] {
            assert_eq!(refusal(&text), Some(names(name)), "{text}");
        }
    }
}

/// `$toMillis` is refused, but where a call writes one argument alone between its parentheses and is not the function that `~>` calls: with none, with two, called by `~>`, or named as a value.
///
/// Scenario: `$toMillis()`, `$toMillis(at, "[Y0001]")`, `at ~> $toMillis()`, `at ~> $toMillis`, `($f := $toMillis; $f(at))`; then `$toMillis(at)`, and `at ~> $string($toMillis(other))`, in which `~>` calls `$string`.
///
/// Expected behavior:
/// - each of the first five is refused as one that names `$toMillis`;
/// - the last two are parsed.
#[test]
fn to_millis_is_called_with_one_argument_alone() {
    for text in [
        "$toMillis()",
        "$toMillis(at, \"[Y0001]\")",
        "at ~> $toMillis()",
        "at ~> $toMillis",
        "($f := $toMillis; $f(at))",
    ] {
        assert_eq!(refusal(text), Some(names("$toMillis")), "{text}");
    }
    assert_eq!(refusal("$toMillis(at)"), None);
    assert_eq!(refusal("at ~> $string($toMillis(other))"), None);
}

/// A name that is no function of `JSONata`'s may be bound and called, and so may a function of `JSONata`'s that reads no clock and draws nothing at random.
///
/// Scenario: `$string(total)`, `($now2 := 1; $now2)`, `now()` written without `$`, and `items ~> $count`.
///
/// Expected behavior:
/// - each is parsed.
#[test]
fn other_names_and_functions_are_parsed() {
    for text in [
        "$string(total)",
        "($now2 := 1; $now2)",
        "now()",
        "items ~> $count",
    ] {
        assert_eq!(refusal(text), None, "{text}");
    }
}

/// The first refusal is the one that a text is given: one too long before one unread, one unread before one too deep, and one too deep before what the text may not write, of which the first is the one that a walk from the root down and from left to right meets.
///
/// Scenario: a text one past its length that names `$now`; an unread text that names `$now`; around lists as deep as make the whole 64 deep, and a level deeper, a sum with a call of `$now` and a function written with `function`; then a function whose body writes `??`, `$now()` on either side of `??`, and a list of `$now()` and of `a ?? b`.
///
/// Expected behavior:
/// - the first is refused as too long, and the second as unread;
/// - each around the first lists is refused for the function, and each around the second as deep;
/// - the function is refused as one written, each `??` that `$now()` stands beside as the operator, and the list for `$now`.
#[test]
fn a_text_is_given_the_first_of_its_refusals() {
    let long = format!("$now() + {}", "1".repeat(MOST_CHARACTERS));
    let refused = [
        ("$now() + ◊", Some(names("$now"))),
        ("function($x) { ◊ }", Some(Refusal::WritesFunction)),
    ];

    assert!(matches!(
        refusal(&long),
        Some(Refusal::Long { characters: _ })
    ));
    assert!(matches!(refusal("$now() +"), Some(Refusal::Unread(_))));
    for (form, at) in refused {
        let at_bound = form.replace('◊', &lists(MOST_DEPTH - 1));
        let past = form.replace('◊', &lists(MOST_DEPTH));
        assert_eq!(refusal(&at_bound), at, "{form}");
        assert_eq!(refusal(&past), Some(Refusal::Deep), "{form}");
    }
    let coalesces = Refusal::WritesOperator {
        operator: "??".to_owned(),
    };
    assert_eq!(
        refusal("function($x) { $x ?? 1 }"),
        Some(Refusal::WritesFunction)
    );
    assert_eq!(refusal("a ?? $now()"), Some(coalesces.clone()));
    assert_eq!(refusal("$now() ?? a"), Some(coalesces));
    assert_eq!(refusal("[$now(), a ?? b]"), Some(names("$now")));
}
