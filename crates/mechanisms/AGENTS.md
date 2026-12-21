`crates/mechanisms/` holds closed formal machinery: a language and its evaluator, each as it would be in any other program. [`crates/AGENTS.md`](../AGENTS.md) holds for it too.

## Rules

- **A mechanism knows no word of kinegraph:** its code, the code that checks it and its examples speak its own language, of keys, indexes and values. Held by a reader.
- **A mechanism imports `utils` alone,** and no other mechanism. Held by the check `map`.
- **A text is parsed once, and the tree that the parse gave is the one evaluated,** by the evaluator of `jsonata-core` that walks a tree, never by the form that it compiles a tree to. Held by a reader.
- **A text past a bound is refused before anything of it is evaluated:** an expression of more than 8,192 code points, or whose tree is more than 64 deep. Held by `a_text_is_refused_one_code_point_past_its_bound`, `an_expression_is_refused_one_level_past_its_bound` and `a_text_nested_as_far_as_its_length_allows_is_refused`.
- **`jsonata-core`'s parser reads no text nested more than 1,000 levels,** as it counts them, each parenthesis, `.` and `[` among them: such a text is unread, with the code `U1002`, whatever its depth. Held by `a_text_nested_past_the_parser_s_limit_is_unread`.
- **A predicate past its bound is never built:** one more than 64 deep is refused as it is built, and so is a pattern of more than 8,192 code points, one that builds to more than 10,485,760 bytes as the `regex` crate counts what it builds of a pattern, or one that the crate does not read. Held by `a_predicate_is_refused_one_level_past_its_bound`, `a_pattern_is_refused_one_code_point_past_its_bound`, `a_pattern_is_refused_where_it_builds_past_its_bound` and `a_pattern_that_the_regex_crate_does_not_read_is_refused`.
- **Values are equal in one way, and none changes its type to be compared:** `true` equals no number, `"1"` equals no number, and `1` equals `1.0`. Held by `values_made_equal_are_equal_by_every_test_that_compares`, `a_value_changed_at_one_position_is_equal_by_no_test` and `no_value_changes_its_type_to_be_compared`.
- **A predicate compares a missing subject as null,** and its tests of presence tell the two apart. Held by `a_missing_subject_is_compared_as_null_and_is_not_there`.
- **A predicate's subject is the caller's:** the caller chooses its type and reads its value, and a predicate imports no language that writes one. Held by a reader.
- **Depth is counted on the expression as `JSONata`'s grammar reads it,** as the head of `crates/mechanisms/jsonata/src/bounds.rs` says, and on no program's tree. Held by `each_form_stands_above_its_operand_as_the_grammar_reads_it`, `a_path_counts_one_where_its_steps_are_names_alone`, `the_name_of_a_called_function_is_an_operand`, `a_binding_adds_nothing` and `a_chain_of_one_operator_is_grouped_as_the_grammar_groups_it`.
- **An expression writes neither `??` nor `?:`:** `jsonata-core` groups each otherwise than `JSONata`'s grammar, so one text would give two values; a condition in parentheses says what either would. Held by `an_expression_that_writes_either_operator_is_refused` and `a_mark_that_is_no_operator_is_parsed`, the condition by `a_condition_in_parentheses_gives_what_either_operator_gives` and `a_condition_in_parentheses_is_parsed_alone_or_as_an_operand`, and the crate's values of today by `the_crate_reads_either_operator_otherwise_than_the_grammar`.
- **A path is read as `JSONata` reads it, from an object:** a negative index counts from the end, an index into a value that is no list reads it as a list of one, and equal paths read the same value and hash alike. Held by `a_path_reads_the_value_at_its_keys`, `an_index_counts_from_the_start_or_from_the_end`, `an_index_into_a_value_that_is_no_list_reads_it_as_a_list_of_one`, and, for equal paths, `equal_paths_hash_alike_and_other_paths_are_unequal`.
- **What is missing is `None`, and never null,** in every value that a mechanism gives, and inside one it is left out. Held by `a_missing_value_is_none_and_a_null_is_null` and `what_is_missing_inside_a_value_is_left_out`.
- **A value has one canonical form, as RFC 8785 writes it, and a canonical form read back is written the same:** a number is written as the double nearest to it, so `1` and `1.0` are written alike and a whole number past 2^53 as that double. Held by `the_sample_of_the_rfc_is_written_as_its_bytes`, `each_double_of_appendix_b_is_written_as_its_row_says`, `keys_are_ordered_by_utf_16_code_units_and_not_by_code_points`, `a_whole_number_past_2_53_is_written_as_the_nearest_double` and `a_canonical_form_read_back_is_written_the_same`.
- **Change this file in the change that adds a mechanism, or a word to its language.**

## Map

- `crates/mechanisms/canonical`: RFC 8785's canonical form of a JSON value: one function from a value to its bytes, the only place that names the package that writes them.
- `crates/mechanisms/jsonata`: `JSONata` and the paths that it writes: the bounds of a text, which expressions are paths and what each reads, and the evaluation of a path over JSON.
- `crates/mechanisms/predicate`: predicates: tests of subjects joined by `and`, `or` and `not`, the one equality of values, and patterns as the `regex` crate reads them.

## Language

Owns, each in its language's own sense, `JSONata`'s, the predicates' or RFC 8785's:

- **expression**: a text that `JSONata` reads, parsed into a tree within the bounds.
- **path**: an expression that is one key or more, each with indexes or none. `$` at its start names the whole of what it reads from, and adds no step.
- **step**, of a path: one key or one index.
- **depth**: how many levels a tree counts, from the whole expression, which is 1, down to its deepest operand. Of a predicate: a test is 1 deep, and what joins others is one deeper than the deepest of them.
- **missing**: no value at all, which `JSONata` calls undefined.
- **predicate**: as the document page states one (§4). Here it is built over subjects of a type that the caller chooses, within its bound.
- **subject**: what a test tests (document §8). Here it is of a type that the caller chooses, whose value the caller reads.
- **test**, of a subject: one of the nineteen operators that test a subject, with what stands beside it, such as `equals 1`. Not a test of the code.
- **pattern**: a regular expression as the `regex` crate reads one, found anywhere in a text.
- **refusal**: why a text, a predicate or a pattern is refused, before anything of it is evaluated: it is long, deep, unread, writes an operator that it may not, or is no path, or it is a pattern that builds past its bound.
- **failure**: why an evaluation gives no value: `JSONata` stopped, or the value holds what JSON cannot hold, a function or a number that is not finite.
- **canonical form**: the one written form of a JSON value, as RFC 8785 gives it: the sense of document §1, said of any value.
- **unwritten**: why a value has no canonical form: it holds a number that no finite double holds.

Never says:

- **undefined**, of a value: it is missing, and `None`.
- **null**, of a missing value: null is a value that is there.

## Commands

```sh
cargo test --package kinegraph-canonical  # the checks of the canonical form
cargo test --package kinegraph-jsonata  # the checks of JSONata and its paths
cargo test --package kinegraph-predicate  # the checks of predicates
```
