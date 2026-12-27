// SPDX-License-Identifier: Apache-2.0
//! An expression is refused where it writes a function, calls one in part, or names one of `JSONata`'s functions that evaluates a text, reads the clock or draws at random; and where a `:=` binds no name, as `JSONata`'s parser refuses it, though a focus bind on the left is taken as a bind of its name; where `$$` is bound by `@` or `#`; and where a `..` is no item of a list, or is one that `JSONata` and `jsonata-core` group otherwise.

use kinegraph_jsonata::{Expression, Refusal, Unread};
use serde_json::json;

use crate::BOUNDS;
use crate::texts::lists;

/// Returns why `text` is refused, where it is.
fn refusal(text: &str) -> Option<Refusal> {
    Expression::parse(text, BOUNDS).err()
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
/// Scenario: each of `$eval`, `$now`, `$millis`, `$random` and `$shuffle`, called, named on the right of `~>`, given to another name by `:=`, bound by `@` in a path, and bound by `#` after a key and after a filter.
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
            format!("items#{name}.id"),
            format!("items[x]#{name}"),
        ] {
            assert_eq!(refusal(&text), Some(names(name)), "{text}");
        }
    }
}

/// A name of a function that is never named, or `$toMillis`, bound by the first of two binds of one step, is refused as a bind of it alone is, though the tree that the parse gives keeps the later bind alone; two binds of other names are parsed, and so is a text that writes such a bind within a string.
///
/// Scenario: each of `$eval`, `$now`, `$millis`, `$random`, `$shuffle` and `$toMillis`, bound by `@` and then `@$y`, and by `#` and then `#$i`, on one step; then `items@$a@$y.x`, `items#$a#$i.x`, and `items@$a@$y.x & "@$now@$y"`.
///
/// Expected behavior:
/// - each of the first twelve is refused as one that names the function, with its name;
/// - the last three are parsed.
#[test]
fn a_name_bound_first_of_two_binds_is_refused() {
    for name in [
        "$eval",
        "$now",
        "$millis",
        "$random",
        "$shuffle",
        "$toMillis",
    ] {
        for text in [format!("items@{name}@$y.x"), format!("items#{name}#$i.x")] {
            assert_eq!(refusal(&text), Some(names(name)), "{text}");
        }
    }
    for text in [
        "items@$a@$y.x",
        "items#$a#$i.x",
        "items@$a@$y.x & \"@$now@$y\"",
    ] {
        assert_eq!(refusal(text), None, "{text}");
    }
}

/// `$toMillis` is refused, but where it is called with one argument alone, written between its parentheses, and stands nowhere in the right operand of a `~>`, as the parser groups the text: so it is refused with none, with two, named and not called, passed on, and anywhere in the right operand of a `~>`; and a call of it that stands outside that operand is parsed, wherever it stands in the text.
///
/// Scenario: `$toMillis()`, `$toMillis(at, "[Y0001]")`, `($f := $toMillis; $f(at))` and `$each(o, $toMillis)`; then on the right of `~>`, `$toMillis`, `$toMillis()`, `$toMillis(pic)` alone and followed by `[]`, `[0]`, `[true]` and `{"k": 1}`, `($toMillis(y))`, and `$string($toMillis(y))`; then `$toMillis(at)`, `$toMillis(at) ~> $string()`, `[a ~> $trim(), $toMillis(b)]`, `(a ~> $trim) & $string($toMillis(b))`, and `a ~> $trim() = $toMillis(b)`, in which `=` groups to the left.
///
/// Expected behavior:
/// - each of the first thirteen is refused as one that names `$toMillis`;
/// - the last five are parsed.
#[test]
fn to_millis_is_called_with_one_argument_alone() {
    for text in [
        "$toMillis()",
        "$toMillis(at, \"[Y0001]\")",
        "($f := $toMillis; $f(at))",
        "$each(o, $toMillis)",
        "at ~> $toMillis",
        "at ~> $toMillis()",
        "at ~> $toMillis(pic)",
        "at ~> $toMillis(pic)[]",
        "at ~> $toMillis(pic)[0]",
        "at ~> $toMillis(pic)[true]",
        "at ~> $toMillis(pic){\"k\": 1}",
        "x ~> ($toMillis(y))",
        "x ~> $string($toMillis(y))",
    ] {
        assert_eq!(refusal(text), Some(names("$toMillis")), "{text}");
    }
    for text in [
        "$toMillis(at)",
        "$toMillis(at) ~> $string()",
        "[a ~> $trim(), $toMillis(b)]",
        "(a ~> $trim) & $string($toMillis(b))",
        "a ~> $trim() = $toMillis(b)",
    ] {
        assert_eq!(refusal(text), None, "{text}");
    }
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

/// The first refusal is the one that a text is given: one too long before one unread, one unread before one too deep, and one too deep before what the text may not write, of which the first is the one that the walk meets, depth first and from left to right, each tree before the trees that it holds, and a path's names before its steps; then a name that the first of two binds of one step binds. A `..` that is no item of a list is unread, so it comes before the depth and what the text may not write.
///
/// Scenario: a text one past its length that names `$now`; an unread text that names `$now`; around lists as deep as make the whole 64 deep, and a level deeper, a sum with a call of `$now` and a function written with `function`; then a function whose body writes `??`, `$now()` on either side of `??`, a list of `$now()` and of `a ?? b`, the same with `$now()` a list deeper, `$now().a@$random`, a list of `(a ?? b)` and of a function, `$now() ~> $random()` and `$random() ~> $now()`; then `$random() & items@$now@$y.x` and `a ?? items@$now@$y.x`, whose step binds `$now` first of two binds; a list of a function and of `a[1..2]`; and `a[1..2] + ◊` around lists as deep as make the whole 64 deep, and a level deeper.
///
/// Expected behavior:
/// - the first is refused as too long, and the second as unread;
/// - each around the first lists is refused for the function, and each around the second as deep;
/// - the function is refused as one written, each `??` that `$now()` stands beside as the operator, and each list that opens with `$now()` for `$now`, however deep it stands;
/// - the path is refused for `$random`, the name that it binds, and the last list as the operator;
/// - each `~>` is refused for the name on its left;
/// - the first bind of two is refused for `$random` and the second for `??`, which the walk meets before `$now`;
/// - the list of a function and the sum around each of the lists are refused as unread, with no code and no place.
#[test]
fn a_text_is_given_the_first_of_its_refusals() {
    let long = format!("$now() + {}", "1".repeat(BOUNDS.characters));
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
        let at_bound = form.replace('◊', &lists(BOUNDS.depth - 1));
        let past = form.replace('◊', &lists(BOUNDS.depth));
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
    assert_eq!(refusal("$now() ?? a"), Some(coalesces.clone()));
    assert_eq!(refusal("[$now(), a ?? b]"), Some(names("$now")));
    assert_eq!(refusal("[[$now()], a ?? b]"), Some(names("$now")));
    assert_eq!(refusal("$now().a@$random"), Some(names("$random")));
    assert_eq!(
        refusal("[(a ?? b), function($x) { 1 }]"),
        Some(coalesces.clone())
    );
    assert_eq!(refusal("$now() ~> $random()"), Some(names("$now")));
    assert_eq!(refusal("$random() ~> $now()"), Some(names("$random")));
    assert_eq!(
        refusal("$random() & items@$now@$y.x"),
        Some(names("$random"))
    );
    assert_eq!(refusal("a ?? items@$now@$y.x"), Some(coalesces));
    let unread = Refusal::Unread(Unread {
        code: None,
        at: None,
    });
    assert_eq!(
        refusal("[function($x) { 1 }, a[1..2]]"),
        Some(unread.clone())
    );
    for depth in [BOUNDS.depth - 1, BOUNDS.depth] {
        let text = format!("a[1..2] + {}", lists(depth));
        assert_eq!(refusal(&text), Some(unread.clone()), "{depth}");
    }
}

/// A `:=` whose left side is no `$name` is refused as `JSONata`'s parser refuses it, with the code `S0212`, and so are `$$` and a name with `[]` on the left, which `JSONata` reads and `jsonata-core` cannot bind, before the depth and what the text may not write are judged; one whose left side is a `$name` is parsed.
///
/// Scenario: `a := 1`; a bind to a path inside a block; a bind to a text inside a list; one of no name beside a function; one of no name past the depth's bound; `$$ := 1` and `$x[] := 1`; and `$x := 1`, and a block that binds `$x` and reads it.
///
/// Expected behavior:
/// - each of the first seven is refused as unread, with the code `S0212`, and no place;
/// - the last two are parsed.
#[test]
fn a_bind_of_no_name_is_refused_as_jsonata_s_parser_refuses_it() {
    let unbound = Refusal::Unread(Unread {
        code: Some("S0212".to_owned()),
        at: None,
    });
    let deep = format!("[a := 1, {}]", lists(BOUNDS.depth));
    for text in [
        "a := 1",
        "($x := 1; a.b := 2)",
        "[1, (\"x\" := 2)]",
        "function($y) { a := $y }",
        &deep,
        "$$ := 1",
        "$x[] := 1",
    ] {
        assert_eq!(refusal(text), Some(unbound.clone()), "{text}");
    }
    for text in ["$x := 1", "($x := 2; $x + 1)"] {
        assert_eq!(refusal(text), None, "{text}");
    }
}

/// A focus or an index bind of `$$`, `x@$$` or `x#$$`, is unread, with the code `S0214` and the place of `$$`: `jsonata-core`'s parser refuses each, where `JSONata` reads each as a bind of the name `$`, and binding `$$` is refused as it is by `:=`.
///
/// Scenario: `x@$$.a`, `x#$$.a` and `x[0]#$$.a`.
///
/// Expected behavior:
/// - each is refused as unread, with the code `S0214`, at the code points of `$$`.
#[test]
fn a_root_bound_by_at_or_hash_is_unread() {
    for (text, at) in [("x@$$.a", 2..4), ("x#$$.a", 2..4), ("x[0]#$$.a", 5..7)] {
        let unread = Refusal::Unread(Unread {
            code: Some("S0214".to_owned()),
            at: Some(at),
        });
        assert_eq!(refusal(text), Some(unread), "{text}");
    }
}

/// A `..` is read as an item of a list alone, as `JSONata`'s array constructor reads it: elsewhere it is unread, with no code and no place, and so is one that `JSONata` and `jsonata-core` group otherwise, beside a `:=`, a condition's `?` or `:`, `??` or `?:`.
///
/// Scenario: `input.data.items[1..2]`, `input..data`, `[1..2..3]`, `[(1..2)]`, `[$x := 1..3]`, `[c ? 1 : 2..3]`, `[c ? 1..3]`, `[1..2 ? 3 : 4]`, `[x ?? 1..3]` and `[x ?: 1..3]`; then `[1..2]`, `x.[1..2]`, `[0, 1..2, 5]` and `[(c ? 1 : 2)..3]`.
///
/// Expected behavior:
/// - each of the first ten is refused as unread, with no code and no place;
/// - the last four are parsed.
#[test]
fn a_range_outside_a_list_is_unread() {
    let unread = Refusal::Unread(Unread {
        code: None,
        at: None,
    });
    for text in [
        "input.data.items[1..2]",
        "input..data",
        "[1..2..3]",
        "[(1..2)]",
        "[$x := 1..3]",
        "[c ? 1 : 2..3]",
        "[c ? 1..3]",
        "[1..2 ? 3 : 4]",
        "[x ?? 1..3]",
        "[x ?: 1..3]",
    ] {
        assert_eq!(refusal(text), Some(unread.clone()), "{text}");
    }
    for text in ["[1..2]", "x.[1..2]", "[0, 1..2, 5]", "[(c ? 1 : 2)..3]"] {
        assert_eq!(refusal(text), None, "{text}");
    }
}

/// `jsonata-core` reads `$x@$y := 1` as a bind of `$x`, where `JSONata`'s parser refuses the text with `S0212`: its pass after the parse drops a focus bind that stands on no step of a path, so the tree holds a plain bind, and an expression takes it. This holds the crate's values of today through the expression; a release that refuses the text makes this check fail.
///
/// Scenario: `$x@$y := 1`, and a block that binds so and then reads `$y`, each parsed as an expression and evaluated over an empty object.
///
/// Expected behavior:
/// - `$x@$y := 1` is taken, and gives 1;
/// - the block is taken, and gives nothing: `$y` is never bound.
#[test]
fn the_crate_reads_a_focus_bind_as_a_bind_of_its_name() {
    let evaluated = |text: &str| {
        Expression::parse(text, BOUNDS)
            .unwrap()
            .evaluate(&json!({}))
    };

    // `JSONata`: S0212, for each.
    assert_eq!(evaluated("$x@$y := 1"), Ok(Some(json!(1))));
    assert_eq!(evaluated("($x@$y := 1; $y)"), Ok(None));
}
