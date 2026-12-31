`crates/mechanisms/` holds closed formal machinery, such as a language and its evaluator, each as it would be in any other program. [`crates/AGENTS.md`](../AGENTS.md) holds for it too.

## Rules

- **A mechanism knows no word of kinegraph:** its code, the code that checks it and its examples speak its own language, of keys, indexes and values. Held by a reader.
- **A mechanism imports `utils` alone,** and no other mechanism. Held by the check `map`.
- **Values are equal in one way, and none changes its type to be compared,** by a predicate's tests and by `=`, `!=` and `in` in an expression, `in` with a left side that is neither a list nor an object, as `Gives::Membership` says that its left side takes: `true` equals no number, `"1"` equals no number, and `1` equals `1.0`. Held by `values_made_equal_are_equal_by_every_test_that_compares`, `a_value_changed_at_one_position_is_equal_by_no_test`, `no_value_changes_its_type_to_be_compared`, `values_made_equal_are_equal_by_both_operators`, `a_value_changed_at_one_position_is_unequal_by_both_operators`, `no_value_changes_its_type_for_either_operator` and `a_test_of_membership_compares_by_the_one_equality`, and jsonata-core's value of today for an object on the left by `the_crate_compares_an_object_in_a_list_by_what_it_is`.
- **What is missing is `None`, and never null,** in every value that a mechanism gives, and inside one it is left out. Held by `a_missing_value_is_none_and_a_null_is_null`, `what_is_missing_inside_a_value_is_left_out` and `a_built_object_or_list_leaves_out_what_is_missing`.
- **Change this file in the change that adds a mechanism, a rule of the row or of two mechanisms, or a word that two mechanisms share;** a mechanism's own rules and words go in the hub in its folder.

## Map

- [`crates/mechanisms/canonical`](canonical/AGENTS.md): RFC 8785's canonical form: a JSON value's form as bytes, a text's and a whole number's as text, and a list's made from its items' forms; the only place that names the package that writes them.
- [`crates/mechanisms/jsonata`](jsonata/AGENTS.md): `JSONata` and the paths that it writes: the bounds of a text and what an expression may not write, what an expression gives and reads, where it takes a value whole and the signatures of its functions, which expressions are paths, and the evaluation of each over JSON.
- [`crates/mechanisms/predicate`](predicate/AGENTS.md): predicates: tests of subjects joined by `and`, `or` and `not`, the one equality of values, and patterns as the `regex` crate reads them.
- [`crates/mechanisms/template`](template/AGENTS.md): templates: a text with slots between `{{` and `}}`, taken apart into its texts and its slots, or refused where a slot is never closed.
- [`crates/mechanisms/validator`](validator/AGENTS.md): JSON Schema's validation, in the 2020-12 draft and Draft 7: what a value does not meet, and why a schema is not read.

## Language

Owns, each in one sense that two mechanisms share:

- **missing**: no value at all, which `JSONata` calls undefined.
- **refusal**: why a text, a predicate or a pattern is refused, before anything of it is evaluated: it is long, deep, unread, writes a function, calls one in part, names one that it may not, writes an operator that it may not, opens a slot that it never closes, or is no path, or it is a pattern that builds past its bound.

**test** and **depth** each have two senses, one owned by the hub of `crates/mechanisms/jsonata` and one by that of `crates/mechanisms/predicate`: neither is the row's.

**pattern** has two senses and **unread** three, each owned by its mechanism's hub; the row's **refusal** names the text's and the pattern's unread among its causes:

- **pattern**: a predicate's, bounded (bounds §2), owned by the hub of `crates/mechanisms/predicate`; and a schema's, unbounded (bounds §4), owned by that of `crates/mechanisms/validator`.
- **unread**: of a schema, owned by the hub of `crates/mechanisms/validator`; of a text, owned by that of `crates/mechanisms/jsonata`; and of a predicate's pattern, owned by that of `crates/mechanisms/predicate`.

Never says:

- **undefined**, of a value: it is missing, and `None`.
- **null**, of a missing value: null is a value that is there.
