// SPDX-License-Identifier: Apache-2.0
//! How deep a tree is counted: on the expression as `JSONata`'s grammar reads it, each form at a known depth above what it takes.

use kinegraph_jsonata::{Expression, MOST_DEPTH, Refusal};

use crate::texts::{lists, within};

/// Where a form takes its operand, in the forms below.
const HOLE: &str = "◊";

/// Each form that takes an operand, with how many levels it stands above the operand at its hole.
const FORMS: [(&str, usize); 32] = [
    ("◊ + 1", 1),
    ("1 + ◊", 1),
    ("$x := ◊", 1),
    ("-◊", 1),
    ("$string(◊)", 1),
    ("$f(1, ◊)", 1),
    ("(a)(◊)", 1),
    ("(◊)(1)", 1),
    ("function($x) { ◊ }", 1),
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
    ("a.(◊)", 1),
    ("a.[◊]", 2),
    ("(◊)", 0),
    ("((((◊))))", 0),
    ("(1; ◊)", 1),
    ("(◊; 1)", 1),
];

/// Paths, each with how deep it is: 1 where its steps are names alone, however many it has, and a step in parentheses is the step.
const PATHS: [(&str, usize); 19] = [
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
];

/// Texts in which a binding, or the name of a called function, is an operand, each with how deep it is.
const OPERANDS: [(&str, usize); 10] = [
    ("a@$x.b", 3),
    ("a#$i.b", 3),
    ("a[0]#$i", 3),
    ("[1]#$i", 3),
    ("$f()", 2),
    ("$f(1)", 2),
    ("$string()", 2),
    ("($string)()", 2),
    ("$string(a)", 2),
    ("()", 1),
];

/// Chains that the grammar groups from the right, each with how deep it is: the right side of `??`, `?:` and `:=` is all that follows the operator.
const RIGHTWARD: [(&str, usize); 5] = [
    ("a ?? b ?? (c & d & e)", 5),
    ("a ?: b ?: (c & d & e)", 5),
    ("a ?? b ?: (c & d & e)", 5),
    ("$a := $b := (c & d & e)", 5),
    ("(a ?? b) ?? (c & d & e)", 4),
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
        let at = form.replace(HOLE, &lists(MOST_DEPTH - above));
        let past = form.replace(HOLE, &lists(MOST_DEPTH + 1 - above));

        assert_eq!(Expression::parse(&at).err(), None, "{form}");
        assert_eq!(
            Expression::parse(&past).err(),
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
        let at = within("[", path, "]", MOST_DEPTH - deep);
        let past = within("[", path, "]", MOST_DEPTH + 1 - deep);

        assert_eq!(Expression::parse(&at).err(), None, "{path}");
        assert_eq!(
            Expression::parse(&past).err(),
            Some(Refusal::Deep),
            "{path}"
        );
    }
}

/// A binding with `@` or `#` is an operator with one side, the step that it stands on, and what names a called function is an operand of the call, so that `$f()` is 2 and an empty block is 1.
///
/// Scenario: each text within as many lists as make the whole 64 deep, and within one list more.
///
/// Expected behavior:
/// - each text within the first is parsed;
/// - each within the second is refused as deep.
#[test]
fn a_binding_and_the_name_of_a_called_function_are_each_an_operand() {
    for (text, deep) in OPERANDS {
        let at = within("[", text, "]", MOST_DEPTH - deep);
        let past = within("[", text, "]", MOST_DEPTH + 1 - deep);

        assert_eq!(Expression::parse(&at).err(), None, "{text}");
        assert_eq!(
            Expression::parse(&past).err(),
            Some(Refusal::Deep),
            "{text}"
        );
    }
}

/// A chain of `??`, of `?:` or of `:=` is grouped from the right, as the grammar reads the right side of each as all that follows it, however the parser of `jsonata-core` groups it; and parentheses group it as they are written.
///
/// Scenario: each chain within as many lists as make the whole 64 deep, and within one list more.
///
/// Expected behavior:
/// - each chain within the first is parsed;
/// - each within the second is refused as deep.
#[test]
fn a_chain_whose_right_side_is_all_that_follows_is_grouped_from_the_right() {
    for (text, deep) in RIGHTWARD {
        let at = within("[", text, "]", MOST_DEPTH - deep);
        let past = within("[", text, "]", MOST_DEPTH + 1 - deep);

        assert_eq!(Expression::parse(&at).err(), None, "{text}");
        assert_eq!(
            Expression::parse(&past).err(),
            Some(Refusal::Deep),
            "{text}"
        );
    }
}

/// A chain of one operator is grouped as the grammar groups it: `&` from the left, so that `a & b & c` is 3, and `:=` from the right.
///
/// Scenario: within 61 lists, `a & b & c` and `a & b & c & d`; then lists at the right end of `a & b & ◊` and of `$a := $b := ◊`, as deep as make the whole 64 deep where `&` is grouped from the left and `:=` from the right, and a level deeper.
///
/// Expected behavior:
/// - `a & b & c` within 61 lists is parsed, and `a & b & c & d` is refused as deep;
/// - each chain around the first lists is parsed, and each around the second is refused as deep.
#[test]
fn a_chain_of_one_operator_is_grouped_as_the_grammar_groups_it() {
    let texts = [
        within("[", "a & b & c", "]", MOST_DEPTH - 3),
        within("[", "a & b & c & d", "]", MOST_DEPTH - 3),
        format!("a & b & {}", lists(MOST_DEPTH - 1)),
        format!("a & b & {}", lists(MOST_DEPTH)),
        format!("$a := $b := {}", lists(MOST_DEPTH - 2)),
        format!("$a := $b := {}", lists(MOST_DEPTH - 1)),
    ];

    let refused: Vec<_> = texts
        .iter()
        .map(|text| Expression::parse(text).err())
        .collect();

    let deep = Some(Refusal::Deep);
    assert_eq!(
        refused,
        [None, deep.clone(), None, deep.clone(), None, deep]
    );
}
