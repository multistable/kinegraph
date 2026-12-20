`crates/mechanisms/` holds closed formal machinery: a language and its evaluator, each as it would be in any other program. [`crates/AGENTS.md`](../AGENTS.md) holds for it too.

## Rules

- **A mechanism knows no word of kinegraph:** its code, its tests and its examples speak its own language, of keys, indexes and values. Held by a reader.
- **A mechanism imports `utils` alone,** and no other mechanism. Held by the check `map`.
- **A text is parsed once, and the tree that the parse gave is the one evaluated,** by the evaluator of `jsonata-core` that walks a tree, never by the form that it compiles a tree to. Held by a reader.
- **A text past a bound is refused before anything of it is evaluated:** an expression of more than 8,192 code points, or whose tree is more than 64 deep. Held by `a_text_is_refused_one_code_point_past_its_bound`, `an_expression_is_refused_one_level_past_its_bound` and `a_text_nested_as_far_as_its_length_allows_is_refused`.
- **`jsonata-core`'s parser reads no text nested more than 1,000 levels,** as it counts them, each parenthesis, `.` and `[` among them: such a text is unread, with the code `U1002`, whatever its depth. Held by `a_text_nested_past_the_parser_s_limit_is_unread`.
- **Depth is counted on the expression as `JSONata`'s grammar reads it,** as the head of `crates/mechanisms/jsonata/src/bounds.rs` says, and on no program's tree. Held by `each_form_stands_above_its_operand_as_the_grammar_reads_it`, `a_path_counts_one_where_its_steps_are_names_alone`, `the_name_of_a_called_function_is_an_operand`, `a_binding_adds_nothing` and `a_chain_of_one_operator_is_grouped_as_the_grammar_groups_it`.
- **An expression writes neither `??` nor `?:`:** `jsonata-core` groups each otherwise than `JSONata`'s grammar, so one text would give two values; a condition in parentheses says what either would. Held by `an_expression_that_writes_either_operator_is_refused` and `a_mark_that_is_no_operator_is_parsed`, the condition by `a_condition_in_parentheses_gives_what_either_operator_gives` and `a_condition_in_parentheses_is_parsed_alone_or_as_an_operand`, and the crate's values of today by `the_crate_reads_either_operator_otherwise_than_the_grammar`.
- **A path is read as `JSONata` reads it, from an object:** a negative index counts from the end, an index into a value that is no list reads it as a list of one, and equal paths read the same value and hash alike. Held by `an_index_counts_from_the_start_or_from_the_end`, `an_index_into_a_value_that_is_no_list_reads_it_as_a_list_of_one`, `a_path_reads_the_value_at_its_keys` for equal paths' value, and `equal_paths_hash_alike_and_other_paths_are_unequal` for their hash.
- **What is missing is `None`, and never null,** in every value that a mechanism gives, and inside one it is left out. Held by `a_missing_value_is_none_and_a_null_is_null` and `what_is_missing_inside_a_value_is_left_out`.
- **Change this file in the change that adds a mechanism, or a word to its language.**

## Map

- `crates/mechanisms/jsonata`: `JSONata` and the paths that it writes: the bounds of a text, which expressions are paths and what each reads, and the evaluation of a path over JSON.

## Language

Owns, each in `JSONata`'s own sense:

- **expression**: a text that `JSONata` reads, parsed into a tree within the bounds.
- **path**: an expression that is one key or more, each with indexes or none. `$` at its start names the whole of what it reads from, and adds no step.
- **step**, of a path: one key or one index.
- **depth**: how many levels a tree counts, from the whole expression, which is 1, down to its deepest operand.
- **missing**: no value at all, which `JSONata` calls undefined.
- **refusal**: why a text is refused, before anything of it is evaluated: it is long, deep, unread, writes an operator that it may not, or is no path.
- **failure**: why an evaluation gives no value: `JSONata` stopped, or the value holds what JSON cannot hold, a function or a number that is not finite.

Never says:

- **undefined**, of a value: it is missing, and `None`.
- **null**, of a missing value: null is a value that is there.

## Commands

```sh
cargo test --package kinegraph-jsonata  # the crate's tests
```
