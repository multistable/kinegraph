// SPDX-License-Identifier: Apache-2.0
//! Where an expression takes a value whole, and the calls that stand at the root, with what each argument gives.

use kinegraph_jsonata::{Expression, Failure, Function, Gives, Signature, Whole};
use serde_json::json;

use crate::BOUNDS;

/// Returns each place at which `text` takes a value whole.
fn whole(text: &str) -> Vec<Whole> {
    Expression::parse(text, BOUNDS).unwrap().whole()
}

/// A call as these checks compare it: its function, and what each argument gives.
type Told = (Function, Vec<Gives>);

/// Returns each call of `text` at the root, by its function and what each argument gives.
fn calls(text: &str) -> Vec<Told> {
    Expression::parse(text, BOUNDS)
        .unwrap()
        .calls()
        .into_iter()
        .map(|call| (call.function(), call.given().to_vec()))
        .collect()
}

/// Returns what `text` gives.
fn gives(text: &str) -> Gives {
    Expression::parse(text, BOUNDS).unwrap().gives().clone()
}

/// Returns `JSONata`'s function `name`, written by its own name.
fn own(name: &str) -> Function {
    Function::Own(Signature::of(name).unwrap())
}

/// `$` at the root takes it whole where no key follows it at once, and an index, a filter or a parenthesis between breaks that; `$$` does so wherever it stands, `*` and `**` at the root, and `%` anywhere. Within a step, `$`, `*` and `**` stand at the step's item, which is not the root.
///
/// Scenario: `$`, `$$`, `*`, `**` and `%` at the root and within steps, alone, followed by a key, an index or a step that is no key, in parentheses, bound to a name, as an argument, on either side of `~>`, binding its item or its index to a name before a key, and in a grouping's value.
///
/// Expected behavior:
/// - each text gives its places in the order of its tree, and a text that takes no value whole gives none: a `$` that binds `@` or `#` takes the root whole though a key follows it, and a `$` in a grouping's value stands at an item.
#[test]
fn each_place_that_takes_a_value_whole_is_told() {
    let cases: [(&str, &[Whole]); 25] = [
        ("$", &[Whole::Context]),
        ("$.secrets", &[]),
        ("$[0]", &[Whole::Context]),
        ("$[0].secrets", &[Whole::Context]),
        ("($).secrets", &[Whole::Context]),
        ("$.*", &[Whole::Context]),
        ("$keys($)", &[Whole::Context]),
        ("( $x := $; $x.secrets.k )", &[Whole::Context]),
        ("secrets ~> $string($)", &[Whole::Context]),
        ("a.$", &[]),
        ("$$", &[Whole::Root]),
        ("$$.secrets", &[]),
        ("$$[0].secrets", &[Whole::Root]),
        ("a.$$", &[Whole::Root]),
        ("$ = $$", &[Whole::Context, Whole::Root]),
        ("*", &[Whole::Wildcard]),
        ("*.secrets", &[Whole::Wildcard]),
        ("a.*", &[]),
        ("**", &[Whole::Descendants]),
        ("a.**", &[]),
        ("a.b.%", &[Whole::Parent]),
        ("a^($)", &[]),
        ("$@$x.a", &[Whole::Context]),
        ("$#$i.a", &[Whole::Context]),
        ("a{\"k\": $}", &[]),
    ];

    for (text, places) in cases {
        assert_eq!(whole(text), places, "{text}");
    }
}

/// Within a filter, `$` is the item that the filter tests, and `$$` is the root.
///
/// Scenario: `steps[$ = "a"]`, then `steps[$$ = "a"]`.
///
/// Expected behavior:
/// - the first takes no value whole;
/// - the second takes the root whole.
#[test]
fn a_filter_that_reads_its_item_takes_nothing_whole_and_one_that_reads_the_root_takes_it() {
    assert_eq!(whole("steps[$ = \"a\"]"), []);
    assert_eq!(whole("steps[$$ = \"a\"]"), [Whole::Root]);
}

/// A call at the root is told with its function, `JSONata`'s own where it is written with `$` by a name that the expression binds to nothing, and with what each argument gives at the root, the value of a `~>` first; the call that the right side of a `~>` makes is found as `jsonata-core` finds it, through filters and `[]` on its one step that binds no name, and a grouping's input, which are not evaluated; a function that a `~>` applies with no parentheses, and a call within a step, a filter, a sort's term or a grouping's value, is not told.
///
/// Scenario: `$keys(steps)`, `"secrets" ~> $lookup()`, `steps ~> $keys`, `$string($keys(x))`, `($keys := $string; $keys(x))`, `x ~> |a|{}|`, `(x)(1)`, `"abc" ~> $substring(1)[0]`, `"abc" ~> $substring(1)[]`, `"abc" ~> $substring(1){"k": $}`, `"abc" ~> $substring(1)#$i`, `substring(5)`, `a.$string()`, `a[$string() = "b"]`, `a^($string())` and `a{"k": $string()}`.
///
/// Expected behavior:
/// - `$keys(steps)` calls `$keys` with the read of `steps`, and `"secrets" ~> $lookup()` calls `$lookup` with the text;
/// - `steps ~> $keys` and `x ~> |a|{}|` tell no call: each applies a function's value, which is given null for its context;
/// - `$string($keys(x))` calls `$string` with what `$keys(x)` gives, and then `$keys` with the read of `x`;
/// - a bound `$keys`, what a parenthesis gives and `substring` without `$` are other functions, with their arguments;
/// - `"abc" ~> $substring(1)[0]`, `"abc" ~> $substring(1)[]` and `"abc" ~> $substring(1){"k": $}` each call `$substring` once, with the text and 1;
/// - `"abc" ~> $substring(1)#$i`, whose one step binds a name, is not unwrapped: it calls `$substring` at the root with 1 alone, and the `~>` applies what that gives;
/// - the last four tell no call.
#[test]
fn a_call_at_the_root_is_told_with_its_function_and_what_each_argument_gives() {
    let cases: [(&str, Vec<Told>); 16] = [
        ("$keys(steps)", vec![(own("keys"), vec![gives("steps")])]),
        (
            "\"secrets\" ~> $lookup()",
            vec![(own("lookup"), vec![gives("\"secrets\"")])],
        ),
        ("steps ~> $keys", Vec::new()),
        (
            "$string($keys(x))",
            vec![
                (own("string"), vec![gives("$keys(x)")]),
                (own("keys"), vec![gives("x")]),
            ],
        ),
        (
            "($keys := $string; $keys(x))",
            vec![(Function::Otherwise, vec![gives("x")])],
        ),
        ("x ~> |a|{}|", Vec::new()),
        ("(x)(1)", vec![(Function::Otherwise, vec![gives("1")])]),
        (
            "\"abc\" ~> $substring(1)[0]",
            vec![(own("substring"), vec![gives("\"abc\""), gives("1")])],
        ),
        (
            "\"abc\" ~> $substring(1)[]",
            vec![(own("substring"), vec![gives("\"abc\""), gives("1")])],
        ),
        (
            "\"abc\" ~> $substring(1){\"k\": $}",
            vec![(own("substring"), vec![gives("\"abc\""), gives("1")])],
        ),
        (
            "\"abc\" ~> $substring(1)#$i",
            vec![(own("substring"), vec![gives("1")])],
        ),
        (
            "substring(5)",
            vec![(Function::Otherwise, vec![gives("5")])],
        ),
        ("a.$string()", Vec::new()),
        ("a[$string() = \"b\"]", Vec::new()),
        ("a^($string())", Vec::new()),
        ("a{\"k\": $string()}", Vec::new()),
    ];

    for (text, told) in cases {
        assert_eq!(calls(text), told, "{text}");
    }
}

/// A function that a `~>` applies with no parentheses is given null for its context, never the root, and so takes nothing of it; with parentheses, it is a call that takes the root; and a call on a step that binds a name is evaluated at the root, which it takes, before the `~>` applies what it gives.
///
/// Scenario: over `{"k": 1}`, `"k" ~> $lookup` and `"k" ~> $lookup()`; and `"abc" ~> $substring(1)#$i`.
///
/// Expected behavior:
/// - `"k" ~> $lookup` gives nothing, as `$lookup(null, "k")` does;
/// - `"k" ~> $lookup()` gives 1, as `$lookup($, "k")` does;
/// - `"abc" ~> $substring(1)#$i` stops with `T0411`: `$substring` is given the root, an object, for its first argument.
#[test]
fn a_function_that_a_chain_applies_without_parentheses_is_given_null_and_not_the_root() {
    let data = json!({"k": 1});
    let evaluate = |text: &str| Expression::parse(text, BOUNDS).unwrap().evaluate(&data);

    assert_eq!(evaluate("\"k\" ~> $lookup"), Ok(None));
    assert_eq!(evaluate("$lookup(null, \"k\")"), Ok(None));
    assert_eq!(evaluate("\"k\" ~> $lookup()"), Ok(Some(json!(1))));
    assert!(matches!(
        evaluate("\"abc\" ~> $substring(1)#$i"),
        Err(Failure::Stopped { code: Some(code), message: _ }) if code == "T0411"
    ));
}
