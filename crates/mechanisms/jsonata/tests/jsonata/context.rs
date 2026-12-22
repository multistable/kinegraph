// SPDX-License-Identifier: Apache-2.0
//! Where an expression takes a value whole, and the calls that stand at the root, with what each argument gives.

use kinegraph_jsonata::{Expression, Function, Gives, Signature, Whole};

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
/// Scenario: `$`, `$$`, `*`, `**` and `%` at the root and within steps, alone, followed by a key, an index or a step that is no key, in parentheses, bound to a name, as an argument and on either side of `~>`.
///
/// Expected behavior:
/// - each text gives its places in the order of its tree, and a text that takes no value whole gives none.
#[test]
fn each_place_that_takes_a_value_whole_is_told() {
    let cases: [(&str, &[Whole]); 22] = [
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

/// A call at the root is told with its function, `JSONata`'s own where it is written by a name that the expression binds to nothing, and with what each argument gives at the root, the value of a `~>` first; a call within a step, a filter or a sort's term is not told.
///
/// Scenario: `$keys(steps)`, `"secrets" ~> $lookup()`, `steps ~> $keys`, `$string($keys(x))`, `($keys := $string; $keys(x))`, `x ~> |a|{}|`, `(x)(1)`, `a.$string()`, `a[$string() = "b"]` and `a^($string())`.
///
/// Expected behavior:
/// - `$keys(steps)` and `steps ~> $keys` call `$keys` with the read of `steps`, and `"secrets" ~> $lookup()` calls `$lookup` with the text;
/// - `$string($keys(x))` calls `$string` with what `$keys(x)` gives, and then `$keys` with the read of `x`;
/// - a bound `$keys`, a transform and what a parenthesis gives are other functions, with their arguments;
/// - the last three tell no call.
#[test]
fn a_call_at_the_root_is_told_with_its_function_and_what_each_argument_gives() {
    let cases: [(&str, Vec<Told>); 10] = [
        ("$keys(steps)", vec![(own("keys"), vec![gives("steps")])]),
        (
            "\"secrets\" ~> $lookup()",
            vec![(own("lookup"), vec![gives("\"secrets\"")])],
        ),
        ("steps ~> $keys", vec![(own("keys"), vec![gives("steps")])]),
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
        ("x ~> |a|{}|", vec![(Function::Otherwise, vec![gives("x")])]),
        ("(x)(1)", vec![(Function::Otherwise, vec![gives("1")])]),
        ("a.$string()", Vec::new()),
        ("a[$string() = \"b\"]", Vec::new()),
        ("a^($string())", Vec::new()),
    ];

    for (text, told) in cases {
        assert_eq!(calls(text), told, "{text}");
    }
}
