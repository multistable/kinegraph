// SPDX-License-Identifier: Apache-2.0
//! What an expression takes whole (document §4, §7 item 15; types §2.4): nothing of what it is
//! given but by the key of a source; no read stops at `steps` or at a node, or steps on from one
//! but by the key that follows; and a call at the whole is written by its function's own name
//! and does not take that whole for its first argument, or is refused as not checked where the
//! types of its arguments decide.

use jsonata::{Bounds, Expression};
use serde_json::{Value, json};

use super::{EVENT_ELSEWHERE, SECRET_ELSEWHERE, after_a_start, edge, expr, no_path, transform};
use crate::document::{checked, found};

/// The finding of `$` at the whole, followed at once by no key.
const CONTEXT: &str = "A read names a source: \"$\" at the whole of what an expression is given \
                       is followed at once by the key of one, as in $.input, and this one is not.";

/// The finding of `$$` followed at once by no key.
const ROOT: &str = "A read names a source: \"$$\" is followed at once by the key of one, as in \
                    $$.input, and this one is not.";

/// The finding of `*` at the whole.
const WILDCARD: &str = "A read names a source: \"*\" stands within a step, and not at the whole \
                        of what an expression is given, and this one stands there.";

/// The finding of `**` at the whole.
const DESCENDANTS: &str = "A read names a source: \"**\" stands within a step, and not at the \
                           whole of what an expression is given, and this one stands there.";

/// The finding of `%`.
const PARENT: &str = "An expression writes no \"%\" as a step: it reads what holds the value \
                      that it is at, and so can climb out of a source.";

/// The finding of a call at the whole that names no function of `JSONata`'s by its own name.
const OTHERWISE: &str = "A call at the whole of what an expression is given names one of \
                         JSONata's functions by its own name, which the expression binds to \
                         nothing, and this one does not: the check follows no other name or \
                         expression to its function.";

/// Returns the finding of a call of `name` at the whole that takes that whole for its first
/// argument.
fn takes(name: &str) -> String {
    format!(
        "A call at the whole of what an expression is given writes each argument that its \
         function requires, each where its parameter stands, so that it does not take that whole \
         for its first argument, and this call of ${name} takes it (types §2.4)."
    )
}

/// Returns the finding of a call of `name` at the whole whose arguments' types decide whether
/// it takes that whole.
fn not_checked(name: &str) -> String {
    format!(
        "This build does not check whether this call of ${name} takes the whole of what the \
         expression is given for its first argument, which the types of its arguments decide \
         (types §2.4). Written as a step after a value, as in input.text.${name}(…), the call \
         never takes the whole: it works on that value, or on its first argument where the \
         arguments written fit its function's places from the first; and a read in its \
         arguments starts within that value, so a source is read there after $$."
    )
}

/// Returns the finding of a read that stops at `steps`, or steps on from it by an index, as
/// `how` says.
fn steps_alone(how: &str) -> String {
    format!(
        "\"steps\" alone is no source: a read names a node's id at once after it, and this one {how}."
    )
}

/// Returns the finding of a read that stops at a node, or steps on from it by an index, as
/// `how` says.
fn node_alone(how: &str) -> String {
    format!(
        "A node is no source alone: a read names one of its fields at once after its id, and \
         this one {how}."
    )
}

/// Returns the findings of `b`'s value, a list of the expressions `texts`, in a document of a
/// start, a literal transform `a` after it and `b` after `a`, and `edges` beside those two; none
/// where it is taken.
fn findings_of(texts: &[&str], edges: &[Value]) -> Vec<(String, String)> {
    let value: Value = texts.iter().map(|text| expr(text)).collect();
    let nodes = [transform("a", &json!(1)), transform("b", &value)];
    let mut all = vec![edge("start", "a")];
    all.extend_from_slice(edges);
    checked(&after_a_start(&nodes, &all, None))
        .err()
        .unwrap_or_default()
}

/// Returns the place of the item `index` of `b`'s value.
fn at(index: usize) -> String {
    format!("/nodes/2/with/value/{index}")
}

/// An expression takes nothing of what it is given but by the key of a source: `$` at the
/// whole and `$$` anywhere are followed at once by one, with no index and no parenthesis
/// between; `*` and `**` stand within a step; and `%` stands nowhere. Within a step, `$` is the
/// step's item, and `$$` with the keys after it reads the whole again, judged as any read.
///
/// Scenario: `b`'s value reads `$`, `$[0].secrets`, `($).input`, `( $x := $; $x.secrets.k )`,
/// `$$`, `input.items[$$ = 1]`, `*`, `**` and `input.%`; and `$.input.cents`, `$$.input.cents`,
/// `input.*`, `input.items[$ = 1]` and `input.items[$$.input.n = $]`; then, after a first step,
/// `input.$$.secrets.k`, `input.$$.event`, `input.$$.steps`, `input.$$.steps.a` and
/// `input.$$.steps.ghost.output`; then `$[].input`, `$$[].input`, `$#$i.input` and
/// `$$#$i.input`.
///
/// Expected behavior:
/// - each of the first nine is refused at its own position: `$` at the first four, the second
///   also as a secret read elsewhere; `$$` at the next two; then `*`, `**` and `%`;
/// - nothing of the next five;
/// - each of the last five is refused as its read is from the whole: a secret read elsewhere,
///   `event` read elsewhere, `steps` alone, a node alone, and a node that no path leads from;
/// - each of the four after them as `$` or `$$` followed by no key at once, `[]` or `#`
///   standing between.
#[test]
fn an_expression_takes_no_value_whole_but_by_the_key_of_a_source() {
    let texts = [
        "$",
        "$[0].secrets",
        "($).input",
        "( $x := $; $x.secrets.k )",
        "$$",
        "input.items[$$ = 1]",
        "*",
        "**",
        "input.%",
        "$.input.cents",
        "$$.input.cents",
        "input.*",
        "input.items[$ = 1]",
        "input.items[$$.input.n = $]",
        "input.$$.secrets.k",
        "input.$$.event",
        "input.$$.steps",
        "input.$$.steps.a",
        "input.$$.steps.ghost.output",
        "$[].input",
        "$$[].input",
        "$#$i.input",
        "$$#$i.input",
    ];
    assert_eq!(
        findings_of(&texts, &[edge("a", "b")]),
        [
            found(&at(0), CONTEXT),
            found(&at(1), CONTEXT),
            found(&at(1), SECRET_ELSEWHERE),
            found(&at(2), CONTEXT),
            found(&at(3), CONTEXT),
            found(&at(4), ROOT),
            found(&at(5), ROOT),
            found(&at(6), WILDCARD),
            found(&at(7), DESCENDANTS),
            found(&at(8), PARENT),
            found(&at(14), SECRET_ELSEWHERE),
            found(&at(15), EVENT_ELSEWHERE),
            found(&at(16), &steps_alone("names none")),
            found(&at(17), &node_alone("names none")),
            found(&at(18), &no_path("ghost")),
            found(&at(19), CONTEXT),
            found(&at(20), ROOT),
            found(&at(21), CONTEXT),
            found(&at(22), ROOT),
        ]
    );
}

/// `steps` alone is no source, and neither is a node: no read stops at either, and none steps
/// on from one but by the key that follows, in an expression and in a predicate's subject.
///
/// Scenario: `b`'s value reads `steps`, `steps.a`, `steps.a[0].output`, `steps[0].a`,
/// `$keys(steps)`, `steps.a.(output)`, `steps.a[output = 1]` and `$$.steps.a`; then
/// `steps.a.output`, `steps.a.output[0]` and `steps.a.error.code`; then, each working something
/// out against `steps` or a node, a filter (`steps[true].a.output`, `steps.a[true].output`,
/// `steps[$string() = ""].a.output`, `steps.a[$lookup("output") = 1].output`,
/// `$$.steps[true].a.output`, `input.$$.steps[true].a.output`), a grouping
/// (`steps{"k": $string()}`, `steps.a{"k": $string()}`), an order
/// (`steps^($string()).a.output`, `steps.a^(output).output`), a transform
/// (`steps ~> |a|{"x": 1}|`), a wildcard (`steps.*.output`, `steps.a.*`), descendants
/// (`steps.**.output`), a focus (`steps@$s.a.output`) and a call as a step (`steps.$string()`,
/// `steps.a.$keys()`); then `[]` and `#` on `steps` and on a node (`steps[].a.output`,
/// `steps#$i.a.output`, `steps.a[].output`, `steps.a#$i.output`); and last `[]` and `#` within
/// a source, after its path has begun (`steps.a.output[]`, `steps.a.output.lines#$i.sku`,
/// `input.orders[]`). The edge from `a` to `b` is guarded by the predicate
/// `{"op": "exists", "subject": "steps.a"}`.
///
/// Expected behavior:
/// - `steps` and `$keys(steps)` are refused as stopping at `steps`, and `steps[0].a` as stepping
///   on from it by an index;
/// - `steps.a`, `steps.a.(output)`, `steps.a[output = 1]` and `$$.steps.a` as stopping at the
///   node, the filter's `output` reading the node's field, and `steps.a[0].output` as stepping
///   on from it by an index;
/// - nothing of the next three;
/// - each of the next seventeen as stopping at `steps` or at the node that it works on: a
///   filter, a grouping, an order, a transform, a wildcard, descendants, a focus and a call
///   each read it whole;
/// - each of the next four as stopping at `steps` or at the node, since `[]` and `#` read it
///   whole and stand between it and the key that follows;
/// - nothing of the last three;
/// - the predicate's subject as stopping at the node, at `/edges/1/when/subject`.
#[test]
fn a_read_neither_stops_at_steps_or_a_node_nor_steps_on_from_one_but_by_the_key_that_follows() {
    let texts = [
        "steps",
        "steps.a",
        "steps.a[0].output",
        "steps[0].a",
        "$keys(steps)",
        "steps.a.(output)",
        "steps.a[output = 1]",
        "$$.steps.a",
        "steps.a.output",
        "steps.a.output[0]",
        "steps.a.error.code",
        "steps[true].a.output",
        "steps.a[true].output",
        "steps[$string() = \"\"].a.output",
        "steps.a[$lookup(\"output\") = 1].output",
        "$$.steps[true].a.output",
        "input.$$.steps[true].a.output",
        "steps{\"k\": $string()}",
        "steps.a{\"k\": $string()}",
        "steps^($string()).a.output",
        "steps.a^(output).output",
        "steps ~> |a|{\"x\": 1}|",
        "steps.*.output",
        "steps.a.*",
        "steps.**.output",
        "steps@$s.a.output",
        "steps.$string()",
        "steps.a.$keys()",
        "steps[].a.output",
        "steps#$i.a.output",
        "steps.a[].output",
        "steps.a#$i.output",
        "steps.a.output[]",
        "steps.a.output.lines#$i.sku",
        "input.orders[]",
    ];
    let guarded = json!({
        "from": "a",
        "to": "b",
        "when": {"op": "exists", "subject": "steps.a"}
    });
    let none = || node_alone("names none");
    assert_eq!(
        findings_of(&texts, &[guarded]),
        [
            found(&at(0), &steps_alone("names none")),
            found(&at(1), &none()),
            found(&at(2), &node_alone("writes an index there")),
            found(&at(3), &steps_alone("writes an index there")),
            found(&at(4), &steps_alone("names none")),
            found(&at(5), &none()),
            found(&at(6), &none()),
            found(&at(7), &none()),
            found(&at(11), &steps_alone("names none")),
            found(&at(12), &none()),
            found(&at(13), &steps_alone("names none")),
            found(&at(14), &none()),
            found(&at(15), &steps_alone("names none")),
            found(&at(16), &steps_alone("names none")),
            found(&at(17), &steps_alone("names none")),
            found(&at(18), &none()),
            found(&at(19), &steps_alone("names none")),
            found(&at(20), &none()),
            found(&at(21), &steps_alone("names none")),
            found(&at(22), &steps_alone("names none")),
            found(&at(23), &none()),
            found(&at(24), &steps_alone("names none")),
            found(&at(25), &steps_alone("names none")),
            found(&at(26), &steps_alone("names none")),
            found(&at(27), &none()),
            found(&at(28), &steps_alone("names none")),
            found(&at(29), &steps_alone("names none")),
            found(&at(30), &none()),
            found(&at(31), &none()),
            found("/edges/1/when/subject", &none()),
        ]
    );
}

/// A call at the whole names one of `JSONata`'s functions by its own name, and writes each
/// argument that its function requires, each where its parameter stands, so that it does not
/// take that whole for its first argument; the value that a `~>` gives is its first argument.
/// A call within a step takes the step's item, and is no such call.
///
/// Scenario: `b`'s value is `"secrets" ~> $lookup()`, `"steps" ~> $lookup()`,
/// `$lookup("secrets")`, `$string()`, `$keys($)`, `$each($string)`,
/// `$each(( $f := $string; $f ))`, `( $f := $keys; $f() )`, `$keys(input)`, `input ~> $keys()`
/// and `input.$keys()`.
///
/// Expected behavior:
/// - the three calls of `$lookup` are refused as taking the whole, which `$lookup` reads at the
///   key that its one argument names, and so are `$string()` and `$each($string)`, whose one
///   argument is a function and fits only `$each`'s second parameter, and so is `$each` with a
///   block, which may give anything, a function among them;
/// - `$keys($)` is refused for its `$`, and its call is taken: its argument fits from the first;
/// - the call of a bound name is refused as no function's own name;
/// - nothing of the last three.
#[test]
fn a_call_at_the_whole_names_its_function_and_does_not_take_that_whole() {
    let texts = [
        "\"secrets\" ~> $lookup()",
        "\"steps\" ~> $lookup()",
        "$lookup(\"secrets\")",
        "$string()",
        "$keys($)",
        "$each($string)",
        "$each(( $f := $string; $f ))",
        "( $f := $keys; $f() )",
        "$keys(input)",
        "input ~> $keys()",
        "input.$keys()",
    ];
    assert_eq!(
        findings_of(&texts, &[edge("a", "b")]),
        [
            found(&at(0), &takes("lookup")),
            found(&at(1), &takes("lookup")),
            found(&at(2), &takes("lookup")),
            found(&at(3), &takes("string")),
            found(&at(4), CONTEXT),
            found(&at(5), &takes("each")),
            found(&at(6), &takes("each")),
            found(&at(7), OTHERWISE),
        ]
    );
}

/// Until reads and what the mechanism gives as anything are typed, a call at the whole whose
/// answer turns on such an argument is refused as not checked, with the way to write it as a
/// step after its value; one whose answer does not is taken, and so is each written that way
/// (types §2.4).
///
/// Scenario: `b`'s value calls, over `input.p` and `input.q`, `$substring(p, 0, 3)`,
/// `$uppercase(p)`, `$round(p)`, `$number(p)`, `$string(p)`, `$toMillis(p)`, `$split(p, ",")`,
/// `$pad(p, 5)`, `$formatNumber(p, "#")`, `$contains(p, "a")`, `$replace(p, "a", "b")`,
/// `$match(p, /re/)`, `$lookup(p, "k")`, `$exists(p)`, `$each(p)`, `$string(now)` and
/// `$number("x")`; then each function refused below, written as a step after `input.p` with
/// `$$.input.q` for `q`; and `$substring(p, 2)`, `$fromMillis(p)`, `$fromMillis(p, "[Y]")`,
/// `$pad(p, q)`, `$formatNumber(p, q)`, `$split(p, q)`, `$replace(p, "a", q)`,
/// `$substring($string(1), 2)`, `$substring($uppercase(p), 2)`,
/// `$match($string(p), $string(q))` and `$sift($string(p), $string(q))`.
///
/// Expected behavior:
/// - each of the last eleven is refused as not checked, naming its function, the last four
///   since a call is an argument that this build does not type;
/// - nothing of the first seventeen, whose arguments fit their parameters from the first for
///   every type that they may hold, or from the second for none: a read is never a function;
/// - nothing of the nine written as a step.
#[test]
fn a_call_whose_arguments_types_decide_whether_it_takes_the_whole_is_refused_as_not_checked() {
    let decided = [
        "$substring(input.p, 0, 3)",
        "$uppercase(input.p)",
        "$round(input.p)",
        "$number(input.p)",
        "$string(input.p)",
        "$toMillis(input.p)",
        "$split(input.p, \",\")",
        "$pad(input.p, 5)",
        "$formatNumber(input.p, \"#\")",
        "$contains(input.p, \"a\")",
        "$replace(input.p, \"a\", \"b\")",
        "$match(input.p, /re/)",
        "$lookup(input.p, \"k\")",
        "$exists(input.p)",
        "$each(input.p)",
        "$string(now)",
        "$number(\"x\")",
        "input.p.$substring(2)",
        "input.p.$fromMillis()",
        "input.p.$fromMillis(\"[Y]\")",
        "input.p.$pad($$.input.q)",
        "input.p.$formatNumber($$.input.q)",
        "input.p.$split($$.input.q)",
        "input.p.$replace(\"a\", $$.input.q)",
        "input.p.$match($string($$.input.q))",
        "input.p.$sift($string($$.input.q))",
    ];
    let undecided = [
        ("$substring(input.p, 2)", "substring"),
        ("$fromMillis(input.p)", "fromMillis"),
        ("$fromMillis(input.p, \"[Y]\")", "fromMillis"),
        ("$pad(input.p, input.q)", "pad"),
        ("$formatNumber(input.p, input.q)", "formatNumber"),
        ("$split(input.p, input.q)", "split"),
        ("$replace(input.p, \"a\", input.q)", "replace"),
        ("$substring($string(1), 2)", "substring"),
        ("$substring($uppercase(input.p), 2)", "substring"),
        ("$match($string(input.p), $string(input.q))", "match"),
        ("$sift($string(input.p), $string(input.q))", "sift"),
    ];
    let texts: Vec<&str> = (decided.iter().copied())
        .chain(undecided.iter().map(|(text, _)| *text))
        .collect();
    let expected: Vec<_> = (undecided.iter().enumerate())
        .map(|(index, (_, name))| found(&at(decided.len() + index), &not_checked(name)))
        .collect();
    assert_eq!(findings_of(&texts, &[edge("a", "b")]), expected);
}

/// The way on that a call refused as not checked is told holds of every function that can be
/// refused so: written as a step after a value, the call never takes the whole, and works on
/// that value, or on its first argument where the arguments written fit its function's places
/// from the first (types §2.4). Each pair is evaluated through the library.
///
/// Scenario: over an input of a text, a second text, a number of milliseconds, a number, a
/// list in a text and two objects, each of `$substring`, `$fromMillis`, `$pad`,
/// `$formatNumber`, `$split`, `$replace`, `$match` and `$sift` is written as a step after a
/// value, once with the arguments after the first and once with every argument from the first,
/// the second written with `$$` where it reads a source; and each is written again as a call
/// of what it should work on.
///
/// Expected behavior:
/// - each step with the arguments after the first gives what the call over the step's value
///   gives;
/// - each step with every argument from the first gives what the call over its first argument
///   gives.
#[test]
fn a_call_written_as_a_step_works_on_its_value_or_on_its_first_argument_and_never_the_whole() {
    let input = json!({"input": {
        "text": "abcdef",
        "p": "hello",
        "ms": 1_700_000_000_000_i64,
        "n": 1234.5,
        "csv": "a,b",
        "o": {"x": 1, "y": 0},
        "o2": {"z": 2, "w": 0}
    }});
    let pairs = [
        ("input.text.$substring(1)", "$substring(input.text, 1)"),
        (
            "input.text.$substring($$.input.p, 1, 2)",
            "$substring(input.p, 1, 2)",
        ),
        ("input.ms.$fromMillis()", "$fromMillis(input.ms)"),
        (
            "input.ms.$fromMillis(5, \"[Y]\")",
            "$fromMillis(5, \"[Y]\")",
        ),
        ("input.text.$pad(8)", "$pad(input.text, 8)"),
        (
            "input.text.$pad($$.input.p, 8, \"#\")",
            "$pad(input.p, 8, \"#\")",
        ),
        (
            "input.n.$formatNumber(\"#\")",
            "$formatNumber(input.n, \"#\")",
        ),
        ("input.n.$formatNumber(2, \"#\")", "$formatNumber(2, \"#\")"),
        ("input.csv.$split(\",\")", "$split(input.csv, \",\")"),
        ("input.csv.$split(\"x-y\", \"-\")", "$split(\"x-y\", \"-\")"),
        (
            "input.text.$replace(\"a\", \"z\")",
            "$replace(input.text, \"a\", \"z\")",
        ),
        (
            "input.text.$replace($$.input.p, \"l\", \"L\", 1)",
            "$replace(input.p, \"l\", \"L\", 1)",
        ),
        ("input.text.$match(/b/)", "$match(input.text, /b/)"),
        ("input.text.$match($$.input.p, /l/)", "$match(input.p, /l/)"),
        ("input.o.$sift($boolean)", "$sift(input.o, $boolean)"),
        (
            "input.o.$sift($$.input.o2, $boolean)",
            "$sift(input.o2, $boolean)",
        ),
    ];
    let bounds = Bounds {
        characters: 8_192,
        depth: 64,
    };
    let value = |text: &str| {
        let expression = Expression::parse(text, bounds).unwrap();
        expression.evaluate(&input).unwrap()
    };
    for (step, call) in pairs {
        let given = value(step);
        assert!(given.is_some(), "{step}");
        assert_eq!(given, value(call), "{step}");
    }
}
