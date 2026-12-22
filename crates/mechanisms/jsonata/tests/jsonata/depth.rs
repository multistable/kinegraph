// SPDX-License-Identifier: Apache-2.0
//! How deep a tree is counted: on the expression as `JSONata`'s grammar reads it, each form at a known depth above what it takes.

use kinegraph_jsonata::{Expression, Refusal};

use crate::BOUNDS;
use crate::texts::{lists, within};

/// Where a form takes its operand, in the forms below.
const HOLE: &str = "◊";

/// Each form that takes an operand, with how many levels it stands above the operand at its hole.
const FORMS: [(&str, usize); 33] = [
    ("◊ + 1", 1),
    ("1 + ◊", 1),
    ("$x := ◊", 1),
    ("-◊", 1),
    ("$string(◊)", 1),
    ("$f(1, ◊)", 1),
    ("(a)(◊)", 1),
    ("(◊)(1)", 1),
    ("[1, ◊]", 1),
    ("{\"k\": ◊}", 1),
    ("{◊: 1}", 1),
    ("a{\"k\": ◊}", 1),
    ("(◊){\"k\": 1}", 1),
    ("◊ ? 1 : 1", 1),
    ("a ? ◊ : 1", 1),
    ("a ? 1 : ◊", 1),
    ("a ? ◊", 1),
    ("a^(◊)", 1),
    ("(◊)^(a)", 1),
    ("|◊|{\"k\": 1}|", 1),
    ("|a|{\"k\": 1}, ◊|", 1),
    ("«x{◊}x»", 1),
    ("a[◊]", 1),
    ("a.b[0][◊].c", 1),
    ("(◊).c", 1),
    ("(a.b)[◊]", 1),
    ("(a[0])[◊]", 1),
    ("a.(◊)", 1),
    ("a.[◊]", 2),
    ("(◊)", 0),
    ("((((◊))))", 0),
    ("(1; ◊)", 1),
    ("(◊; 1)", 1),
];

/// Paths, each with how deep it is: 1 where its steps are names alone, however many it has, and a step in parentheses is the step, with the brackets after it.
const PATHS: [(&str, usize); 22] = [
    ("a", 1),
    ("a.b.c.d.e.f.g.h.i.j.k.l.m.n.o.p.q.r.s.t.u.v.w.x.y.z", 1),
    ("$.a.b", 1),
    ("$x.a", 1),
    ("a.*.b", 1),
    ("a.**.b", 1),
    ("a.%.b", 1),
    ("`a b`.c", 1),
    ("\"a\".b", 1),
    ("items[0].id", 2),
    ("a[0][1].b.c", 2),
    ("items[-1]", 3),
    ("(a).b", 1),
    ("a.(b)", 1),
    ("($).a", 1),
    ("((a)).b", 1),
    ("(a.b).c", 1),
    ("a.(b.c).d", 1),
    ("(a[0]).b", 2),
    ("(a[0])[1]", 2),
    ("(a[0].b)[1].c", 2),
    ("(a.b)[].c", 1),
];

/// Texts with a called function, whose name is an operand, each with how deep it is.
const OPERANDS: [(&str, usize); 6] = [
    ("$f()", 2),
    ("$f(1)", 2),
    ("$string()", 2),
    ("($string)()", 2),
    ("$string(a)", 2),
    ("()", 1),
];

/// Texts with a binding, each beside itself with the binding taken out, and how deep both are.
const BINDINGS: [(&str, &str, usize); 9] = [
    ("a@$x.b", "a.b", 1),
    ("a#$i.b", "a.b", 1),
    ("a.b@$x.c", "a.b.c", 1),
    ("(a.b)@$x.c", "(a.b).c", 1),
    ("a[0]#$i", "a[0]", 2),
    ("[1]#$i", "[1]", 2),
    ("[1]@$v", "[1]", 2),
    ("(a + b)#$i", "a + b", 2),
    ("(a + b)@$x", "a + b", 2),
];

/// Each form stands as many levels above its operand as the grammar says: one for an operator, a call, a built list or object, a condition, a sort, a transform, a template, a block of more than one expression and a step's brackets; none for parentheses around one expression.
///
/// Scenario: each form, around an operand of lists exactly so deep that the whole is 64 deep, and around one a level deeper.
///
/// Expected behavior:
/// - the form around the first operand is parsed;
/// - the form around the second is refused as deep.
#[test]
fn each_form_stands_above_its_operand_as_the_grammar_reads_it() {
    for (form, above) in FORMS {
        let at = form.replace(HOLE, &lists(BOUNDS.depth - above));
        let past = form.replace(HOLE, &lists(BOUNDS.depth + 1 - above));

        assert_eq!(Expression::parse(&at, BOUNDS).err(), None, "{form}");
        assert_eq!(
            Expression::parse(&past, BOUNDS).err(),
            Some(Refusal::Deep),
            "{form}"
        );
    }
}

/// A path counts 1, however many steps it takes, where each is a name: a key, `$`, a variable, `*`, `**` or `%`; and one more than what stands between its brackets where a step has them, so that `items[0].id` is 2.
///
/// Scenario: each path within as many lists as make the whole 64 deep, and within one list more.
///
/// Expected behavior:
/// - each path within the first is parsed;
/// - each within the second is refused as deep.
#[test]
fn a_path_counts_one_where_its_steps_are_names_alone() {
    for (path, deep) in PATHS {
        let at = within("[", path, "]", BOUNDS.depth - deep);
        let past = within("[", path, "]", BOUNDS.depth + 1 - deep);

        assert_eq!(Expression::parse(&at, BOUNDS).err(), None, "{path}");
        assert_eq!(
            Expression::parse(&past, BOUNDS).err(),
            Some(Refusal::Deep),
            "{path}"
        );
    }
}

/// What names a called function is an operand of the call, so that `$f()` is 2, and an empty block is 1.
///
/// Scenario: each text within as many lists as make the whole 64 deep, and within one list more.
///
/// Expected behavior:
/// - each text within the first is parsed;
/// - each within the second is refused as deep.
#[test]
fn the_name_of_a_called_function_is_an_operand() {
    for (text, deep) in OPERANDS {
        let at = within("[", text, "]", BOUNDS.depth - deep);
        let past = within("[", text, "]", BOUNDS.depth + 1 - deep);

        assert_eq!(Expression::parse(&at, BOUNDS).err(), None, "{text}");
        assert_eq!(
            Expression::parse(&past, BOUNDS).err(),
            Some(Refusal::Deep),
            "{text}"
        );
    }
}

/// A binding with `@` or `#` adds nothing: a text with a binding is as deep as the same text with the binding taken out, whatever the parser makes of the step that carries it.
///
/// Scenario: each text with a binding, and the same text without it, within as many lists as make the whole 64 deep where it is as deep as the table says, and within one list more.
///
/// Expected behavior:
/// - each text, with the binding and without it, is parsed within the first;
/// - each is refused as deep within the second, so the two are equally deep.
#[test]
fn a_binding_adds_nothing() {
    for (with, without, deep) in BINDINGS {
        for text in [with, without] {
            let at = within("[", text, "]", BOUNDS.depth - deep);
            let past = within("[", text, "]", BOUNDS.depth + 1 - deep);

            assert_eq!(Expression::parse(&at, BOUNDS).err(), None, "{text}");
            assert_eq!(
                Expression::parse(&past, BOUNDS).err(),
                Some(Refusal::Deep),
                "{text}"
            );
        }
    }
}

/// A chain of one operator is grouped as the grammar groups it: `&` from the left, so that `a & b & c` is 3, and `:=` from the right, so that `$a := $b := (c & d & e)` is 5.
///
/// Scenario: within 61 lists, `a & b & c` and `a & b & c & d`; then lists at the right end of `a & b & ◊` and of `$a := $b := ◊`, as deep as make the whole 64 deep where `&` is grouped from the left and `:=` from the right, and a level deeper; then `$a := $b := (c & d & e)` within 59 lists and within 60.
///
/// Expected behavior:
/// - `a & b & c` within 61 lists is parsed, and `a & b & c & d` is refused as deep;
/// - each chain around the first lists is parsed, and each around the second is refused as deep;
/// - the last chain within 59 lists is parsed, and within 60 is refused as deep.
#[test]
fn a_chain_of_one_operator_is_grouped_as_the_grammar_groups_it() {
    let texts = [
        within("[", "a & b & c", "]", BOUNDS.depth - 3),
        within("[", "a & b & c & d", "]", BOUNDS.depth - 3),
        format!("a & b & {}", lists(BOUNDS.depth - 1)),
        format!("a & b & {}", lists(BOUNDS.depth)),
        format!("$a := $b := {}", lists(BOUNDS.depth - 2)),
        format!("$a := $b := {}", lists(BOUNDS.depth - 1)),
        within("[", "$a := $b := (c & d & e)", "]", BOUNDS.depth - 5),
        within("[", "$a := $b := (c & d & e)", "]", BOUNDS.depth - 4),
    ];

    let refused: Vec<_> = texts
        .iter()
        .map(|text| Expression::parse(text, BOUNDS).err())
        .collect();

    let deep = Some(Refusal::Deep);
    assert_eq!(
        refused,
        [
            None,
            deep.clone(),
            None,
            deep.clone(),
            None,
            deep.clone(),
            None,
            deep
        ]
    );
}
