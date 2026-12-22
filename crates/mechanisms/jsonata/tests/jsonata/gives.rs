// SPDX-License-Identifier: Apache-2.0
//! What an expression gives, by the form of its tree, and what it reads.

use std::hash::{BuildHasher, RandomState};

use kinegraph_jsonata::{Expression, Gives, Read, Step};
use serde_json::json;

use crate::BOUNDS;

/// Returns what `text` gives.
fn gives(text: &str) -> Gives {
    Expression::parse(text, BOUNDS).unwrap().gives().clone()
}

/// Returns the keys `keys`, in order.
fn keys(keys: &[&str]) -> Vec<Step> {
    keys.iter()
        .map(|key| Step::Key((*key).to_owned()))
        .collect()
}

/// Returns the read of `steps` from the whole.
fn whole(steps: &[&str]) -> Gives {
    Gives::Read(Read::new(Vec::new(), keys(steps)))
}

/// Returns whether `gives` holds a function, itself or in any of its operands.
fn holds_a_function(gives: &Gives) -> bool {
    match gives {
        Gives::Function => true,
        Gives::Read(_) | Gives::Literal(_) => false,
        Gives::Boolean(operands) | Gives::Ordering(operands) | Gives::Membership(operands) => {
            operands.iter().any(holds_a_function)
        }
        Gives::Arithmetic(operands)
        | Gives::Joining(operands)
        | Gives::List(operands)
        | Gives::Unknown(operands) => operands.iter().any(holds_a_function),
        Gives::Object(fields) => fields.iter().any(|(_, value)| holds_a_function(value)),
    }
}

/// A path of keys and indexes is a read of them, from the whole of the value, however it names the whole; a path that binds a name by `#`, or keeps a list by `[]`, is none, and gives anything with the read of what the `#` or the `[]` stands at, whole, and that read. A read says the keys and indexes that lead from the whole to where it starts, and those that it reads from there.
///
/// Scenario: `order.lines[-1].sku`, `$.order.lines[-1].sku` and `$$.order.lines[-1].sku`; then `items#$i.id` and `items[].id`; then `items[0]#$i.id`, where `#` follows an index, and `items#$i[0].id`, where an index follows `#`; then the read of `price` in `order.lines[parts[price > 10]]`, which stands within two filters.
///
/// Expected behavior:
/// - each of the first three is the read of `order`, `lines`, the last item and `sku`, from the whole;
/// - each of the next two gives anything, with the read of `items`, whole, and that of `items.id`;
/// - `items[0]#$i.id` gives anything, with the read of `items[0]`, whole, where `#` stands, and that of `items[0].id`;
/// - `items#$i[0].id` gives anything, with the read of `items`, whole, where `#` stands before the index, and that of `items[0].id`;
/// - the last starts where `order.lines.parts` reaches, and reads `price` from there.
#[test]
fn a_path_of_keys_and_indexes_is_a_read_of_them() {
    let read = Gives::Read(Read::new(
        Vec::new(),
        vec![
            Step::Key("order".to_owned()),
            Step::Key("lines".to_owned()),
            Step::Index(-1),
            Step::Key("sku".to_owned()),
        ],
    ));

    for text in [
        "order.lines[-1].sku",
        "$.order.lines[-1].sku",
        "$$.order.lines[-1].sku",
    ] {
        assert_eq!(gives(text), read, "{text}");
    }
    let kept = Gives::Read(Read::new(keys(&["items"]), Vec::new()));
    for text in ["items#$i.id", "items[].id"] {
        assert_eq!(
            gives(text),
            Gives::Unknown(vec![kept.clone(), whole(&["items", "id"])]),
            "{text}"
        );
    }
    let first = vec![Step::Key("items".to_owned()), Step::Index(0)];
    let item = Gives::Read(Read::new(
        Vec::new(),
        [first.clone(), keys(&["id"])].concat(),
    ));
    assert_eq!(
        gives("items[0]#$i.id"),
        Gives::Unknown(vec![
            Gives::Read(Read::new(first, Vec::new())),
            item.clone()
        ])
    );
    assert_eq!(gives("items#$i[0].id"), Gives::Unknown(vec![kept, item]));
    let expression = Expression::parse("order.lines[parts[price > 10]]", BOUNDS).unwrap();
    let within = (expression.reads().into_iter())
        .find(|read| read.steps() == keys(&["price"]))
        .unwrap();

    assert_eq!(
        within.within().cloned().collect::<Vec<_>>(),
        keys(&["order", "lines", "parts"])
    );
    assert_eq!(within.steps(), keys(&["price"]));
}

/// Each operator gives by its row: a test of equality, `and` and `or` a boolean, an ordering a boolean, a test of membership a boolean, arithmetic a number, and a joining, by `&` or by a template, text, each with its operands; a literal among them gives itself.
///
/// Scenario: `order.total = 1`, `a = true`, `a != null`, `a != b`, `a and b`, `a or b`, `order.total > 10`, `order.sku in ["a", "b"]`, `a + b`, `-a`, `a & "x"` and `<<{a}x>>`.
///
/// Expected behavior:
/// - each gives the case of its row, with the reads and literals that it is worked out from, `true` and `null` among them.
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
            "a = true",
            Gives::Boolean(Box::new([whole(&["a"]), Gives::Literal(json!(true))])),
        ),
        (
            "a != null",
            Gives::Boolean(Box::new([whole(&["a"]), Gives::Literal(json!(null))])),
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
        (
            "<<{a}x>>",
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

/// A call of a function, written or made by `~>`, gives anything, with what names its function where that is read, its arguments, and the left operand of the `~>`. What it is evaluated at, which a function may take for a first argument that the call leaves out, is no operand: a call at the root tells it, within a step the path's read up to that step reads it, and within a filter the filter's read of what it stands at, whole.
///
/// Scenario: `$string(order.total)`, `order.total ~> $string()`, `order.total ~> $string`, `order.lines.$string()`, `string(total)` without its `$`, and `(order.format)(total)`, which calls what a path gives.
///
/// Expected behavior:
/// - the first gives the read of `order.total` alone;
/// - the second gives the read of `order.total`, and the call with nothing;
/// - the third gives the read of `order.total`, and the function;
/// - the fourth gives the read of `order.lines`, and the call with nothing;
/// - the fifth gives the read of `string` and of `total`;
/// - the last gives the read of `order.format` and of `total`.
#[test]
fn a_call_gives_anything_with_what_names_its_function_and_its_arguments() {
    let pairs = [
        (
            "$string(order.total)",
            Gives::Unknown(vec![whole(&["order", "total"])]),
        ),
        (
            "order.total ~> $string()",
            Gives::Unknown(vec![whole(&["order", "total"]), Gives::Unknown(Vec::new())]),
        ),
        (
            "order.total ~> $string",
            Gives::Unknown(vec![whole(&["order", "total"]), Gives::Function]),
        ),
        (
            "order.lines.$string()",
            Gives::Unknown(vec![whole(&["order", "lines"]), Gives::Unknown(Vec::new())]),
        ),
        (
            "string(total)",
            Gives::Unknown(vec![whole(&["string"]), whole(&["total"])]),
        ),
        (
            "(order.format)(total)",
            Gives::Unknown(vec![whole(&["order", "format"]), whole(&["total"])]),
        ),
    ];

    for (text, expected) in pairs {
        assert_eq!(gives(text), expected, "{text}");
    }
}

/// A name that the expression binds is no function of `JSONata`'s, however it is bound, and a function named and not called gives a function, as a regular expression does; a name that is neither gives anything.
///
/// Scenario: `$string` bound by `:=`, by `@`, by `#` after a key and by `#` after a filter, and named after; each text again with `$other` bound in its place; then `$string` alone, `/a+/` and `$other` alone.
///
/// Expected behavior:
/// - each text that binds `$string` holds no function;
/// - each that binds `$other` holds one;
/// - `$string` and `/a+/` give a function, and `$other` gives anything.
#[test]
fn a_bound_name_is_no_function_and_a_named_function_gives_a_function() {
    for form in [
        "($◊ := 1; $string)",
        "items@$◊.$string",
        "items#$◊.$string",
        "items[x]#$◊.$string",
    ] {
        let bound = form.replace('◊', "string");
        let other = form.replace('◊', "other");

        assert!(!holds_a_function(&gives(&bound)), "{bound}");
        assert!(holds_a_function(&gives(&other)), "{other}");
    }
    assert_eq!(gives("$string"), Gives::Function);
    assert_eq!(gives("/a+/"), Gives::Function);
    assert_eq!(gives("$other"), Gives::Unknown(Vec::new()));
}

/// A read as the reads check writes it: the keys that lead from the whole to where the read starts, and the keys that it reads from there.
type Written = (&'static [&'static str], &'static [&'static str]);

/// Each text that the reads check reads, with each of its reads, in order.
const READS: [(&str, &[Written]); 17] = [
    (
        "order.lines[price > 10].sku",
        &[
            (&["order", "lines"], &[]),
            (&["order", "lines"], &["price"]),
            (&[], &["order", "lines", "sku"]),
        ],
    ),
    (
        "order.lines[parts[price > 10]].sku",
        &[
            (&["order", "lines"], &[]),
            (&["order", "lines", "parts"], &[]),
            (&["order", "lines", "parts"], &["price"]),
            (&["order", "lines"], &["parts"]),
            (&[], &["order", "lines", "sku"]),
        ],
    ),
    ("order.*.total", &[(&[], &["order"]), (&["order"], &[])]),
    ("*.a", &[(&[], &[])]),
    ("**.a", &[(&[], &[])]),
    ("o.b.%.c", &[(&[], &["o", "b"]), (&[], &[])]),
    ("o.%", &[(&[], &["o"]), (&[], &[])]),
    (
        "o.b[%.c = 7]",
        &[(&["o", "b"], &[]), (&[], &[]), (&[], &["o", "b"])],
    ),
    ("x@$v.a", &[(&[], &[]), (&[], &["x"])]),
    ("x.y@$v.a", &[(&[], &["x"]), (&["x"], &["y"])]),
    ("a ? b.c : 1", &[(&[], &["a"]), (&[], &["b", "c"])]),
    (
        "x[$$.a > 0]",
        &[(&["x"], &[]), (&[], &["a"]), (&[], &["x"])],
    ),
    ("x[$string()].y", &[(&["x"], &[]), (&[], &["x", "y"])]),
    ("x.$.a", &[(&[], &["x", "a"])]),
    ("x.$$.a", &[(&[], &["x"]), (&[], &["a"])]),
    ("x^(a)", &[(&[], &["x"]), (&["x"], &["a"])]),
    (
        "x{a: b}",
        &[(&[], &["x"]), (&["x"], &["a"]), (&["x"], &["b"])],
    ),
];

/// What an expression reads is each read that it is worked out from: a filter that is no index reads what it stands at, whole, since it works out its condition against it, and reads within each item of what it filters, however deep the filters stand, and so do a sort's terms and a grouping's keys and values; `$$` reads from the whole wherever it stands, and the keys after it with it, `$` within a path adds no step, and a step that is no key ends the read. `*` and `**` read the whole of where they stand, `%` the whole of the value, since it may reach past its own path, and a step that binds `@` ends the read at its input, from which the steps after it read.
///
/// Scenario: `order.lines[price > 10].sku`, `order.lines[parts[price > 10]].sku`, `order.*.total`, `*.a`, `**.a`, `o.b.%.c`, `o.%`, `o.b[%.c = 7]`, `x@$v.a`, `x.y@$v.a`, `a ? b.c : 1`, `x[$$.a > 0]`, `x[$string()].y`, `x.$.a`, `x.$$.a`, `x^(a)` and `x{a: b}`.
///
/// Expected behavior:
/// - the first reads `order.lines` whole, where its filter stands, `price` within each item of it, and `order.lines.sku`;
/// - the second reads `order.lines` whole, then `parts` whole within each item of it, `price` within each item of that, then `parts` within each item of `order.lines`, and `order.lines.sku`;
/// - `order.*.total` reads `order`, and the whole of each item of it, where `*` stands;
/// - `*.a` and `**.a` each read the whole;
/// - `o.b.%.c` reads `o.b`, then the whole, and `o.%` reads `o`, then the whole;
/// - `o.b[%.c = 7]` reads `o.b` whole, the whole, within the filter, and `o.b`;
/// - `x@$v.a` reads the whole, the input of its first step, then `x`;
/// - `x.y@$v.a` reads `x`, the input of the step that binds, then `y` within each item of it;
/// - `a ? b.c : 1` reads `a` and `b.c`;
/// - `x[$$.a > 0]` reads `x` whole, `a` from the whole, within the filter, and `x`;
/// - `x[$string()].y` reads `x` whole, which the call within the filter stands at, and `x.y`;
/// - `x.$.a` reads `x.a`;
/// - `x.$$.a` reads `x`, then `a` from the whole;
/// - `x^(a)` reads `x`, and `a` within each item of it;
/// - `x{a: b}` reads `x`, and `a` and `b` within each item of it.
#[test]
fn an_expression_reads_what_it_is_worked_out_from() {
    for (text, expected) in READS {
        let reads: Vec<Read> = Expression::parse(text, BOUNDS)
            .unwrap()
            .reads()
            .into_iter()
            .cloned()
            .collect();
        let expected: Vec<Read> = expected
            .iter()
            .map(|(within, steps)| Read::new(keys(within), keys(steps)))
            .collect();

        assert_eq!(reads, expected, "{text}");
    }
}

/// A read is equal to another, and hashes alike, by the keys and indexes that lead to what it starts from and by those that it reads from there, however it is held; the same keys and indexes read from another place make another read, and so do the same keys split otherwise between the two.
///
/// Scenario: the read of `price` in `order.lines[parts[price > 10]]`, which stands within two filters, and the same read built from its keys; then `price` read within each item of `order` and within each item of `items`; then `lines` read within each item of `order`, and `order.lines` read from the whole.
///
/// Expected behavior:
/// - the first two are equal, and hash alike;
/// - each of the other two pairs is unequal.
#[test]
fn a_read_is_equal_and_hashes_alike_by_its_keys_and_indexes() {
    let expression = Expression::parse("order.lines[parts[price > 10]]", BOUNDS).unwrap();
    let read = (expression.reads().into_iter())
        .find(|read| read.steps() == keys(&["price"]))
        .unwrap()
        .clone();
    let built = Read::new(keys(&["order", "lines", "parts"]), keys(&["price"]));
    let hasher = RandomState::new();

    assert_eq!(read, built);
    assert_eq!(hasher.hash_one(&read), hasher.hash_one(&built));
    assert_ne!(
        Read::new(keys(&["order"]), keys(&["price"])),
        Read::new(keys(&["items"]), keys(&["price"]))
    );
    assert_ne!(
        Read::new(keys(&["order"]), keys(&["lines"])),
        Read::new(Vec::new(), keys(&["order", "lines"]))
    );
}
