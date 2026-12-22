`crates/mechanisms/jsonata/` is the mechanism of `JSONata`, as the row's map says. The row's hub, [`crates/mechanisms/AGENTS.md`](../AGENTS.md), holds for it too.

## Rules

- **A text is parsed once, and the tree that the parse gave is the one evaluated,** by the evaluator of `jsonata-core` that walks a tree, never by the form that it compiles a tree to. Held by a reader.
- **A text past a bound that its caller gives is refused before anything of it is evaluated:** one of more code points, or whose tree is deeper. Held by `a_text_is_refused_one_code_point_past_its_bound`, `an_expression_is_refused_one_level_past_its_bound` and `a_text_nested_as_far_as_its_length_allows_is_refused`.
- **`jsonata-core`'s parser reads no text nested more than 1,000 levels,** as it counts them, each parenthesis, `.` and `[` among them: such a text is unread, with the code `U1002`, whatever its depth. Held by `a_text_nested_past_the_parser_s_limit_is_unread`.
- **An expression does with a missing operand as `JSONata` does:** `=`, `!=` and `in` are false, an ordering and arithmetic give no value, and a joining takes it as empty text. Held by `equality_and_difference_are_false_where_an_operand_is_missing`, `a_test_of_membership_compares_by_the_one_equality` and `an_ordering_and_arithmetic_give_no_value_and_a_joining_takes_empty_text`.
- **Depth is counted on the expression as `JSONata`'s grammar reads it,** as bounds §2 says, and on no program's tree. Held by `each_form_stands_above_its_operand_as_the_grammar_reads_it`, `a_path_counts_one_where_its_steps_are_names_alone`, `the_name_of_a_called_function_is_an_operand`, `a_binding_adds_nothing` and `a_chain_of_one_operator_is_grouped_as_the_grammar_groups_it`.
- **A `:=` whose left side is no `$name` is unread, with the code `S0212`,** as `JSONata`'s parser refuses it, and so are `$$` and a name with `[]` on the left, which `JSONata` reads and `jsonata-core` cannot bind: `jsonata-core`'s parser reads each, and its evaluator stops at it. A `$name@$other` on the left is read as a bind of `$name`, where `JSONata` refuses the text: `jsonata-core` drops a focus that stands on no step of a path. Held by `a_bind_of_no_name_is_refused_as_jsonata_s_parser_refuses_it`, and the crate's values of today by `the_crate_reads_a_focus_bind_as_a_bind_of_its_name`.
- **An expression writes neither `??` nor `?:`:** `jsonata-core` groups each otherwise than `JSONata`'s grammar, so one text would give two values; a condition in parentheses says what either would. Held by `an_expression_that_writes_either_operator_is_refused` and `a_mark_that_is_no_operator_is_parsed`, the condition by `a_condition_in_parentheses_gives_what_either_operator_gives` and `a_condition_in_parentheses_is_parsed_alone_or_as_an_operand`, and the crate's values of today by `the_crate_reads_either_operator_otherwise_than_the_grammar`.
- **An expression writes no function, and names none that evaluates a text, reads the clock or draws at random:** `function`, `λ` and `?` for an argument are refused, and so is any name of `$eval`, `$now`, `$millis`, `$random` or `$shuffle`; `$toMillis` is called with one argument alone, written between its parentheses, and stands nowhere in the right operand of a `~>`. Held by `an_expression_that_writes_a_function_is_refused`, `an_expression_that_applies_a_function_in_part_is_refused`, `an_expression_that_names_a_function_that_is_never_named_is_refused`, `to_millis_is_called_with_one_argument_alone` and `a_text_is_given_the_first_of_its_refusals`.
- **A date and a time that state no offset are read in UTC,** whatever the zone of the machine. Held by `a_date_and_a_time_are_read_alike_in_each_zone`.
- **A transform is a function until `~>` applies it:** alone it fails as a function, and applied it gives the changed copy. Held by `a_transform_that_is_not_applied_fails_as_a_function` and `a_transform_applied_with_the_chain_operator_gives_the_changed_value`.
- **What an expression gives is one case of a closed set, worked out from its tree before it is evaluated:** each case says where it gives no value and what it takes of each operand, and a call of a function, written or made by `~>`, gives anything, with each read that it may make. What an expression reads holds every read that an evaluation can make, or a read of what holds it, as `x` holds `x.a`, and it can hold one that no evaluation makes; a read within a path's brackets shares the path, so what the reads hold grows as the text does. Held by `each_operator_gives_by_its_row`, `a_call_gives_anything_with_each_read_that_it_may_make`, `a_built_object_and_a_built_list_give_what_they_are_built_of`, `a_bound_name_is_no_function_and_a_named_function_gives_a_function`, `a_path_of_keys_and_indexes_is_a_read_of_them`, `an_expression_reads_what_it_is_worked_out_from`, `a_read_is_equal_and_hashes_alike_by_its_keys_and_indexes` and `a_read_within_brackets_shares_the_path_that_it_stands_in`.
- **A path is read as `JSONata` reads it, from an object, and never fails over a value of JSON:** a negative index counts from the end, an index into a value that is no list reads it as a list of one, equal paths read the same value and hash alike, and a read gives a value or nothing; but an object that holds `__tuple__: true` is read as `jsonata-core`'s own tuple, so `a.x` over `{"a": {"@": {"x": 9}, "__tuple__": true, "x": 3}}` reads 9 where `JSONata` reads 3. Held by `no_path_fails_over_any_value_of_json`, the tuple by `an_object_that_holds_tuple_true_is_read_as_the_crate_s_tuple`, `a_path_reads_the_value_at_its_keys`, `an_index_counts_from_the_start_or_from_the_end`, `an_index_into_a_value_that_is_no_list_reads_it_as_a_list_of_one`, and, for equal paths, `equal_paths_hash_alike_and_other_paths_are_unequal`.
- **Change this file in the change that adds a rule or a word of `JSONata`'s.**

## Language

Owns, in `JSONata`'s sense:

- **expression**: a text that `JSONata` reads, parsed into a tree within the bounds.
- **path**: an expression that is one key or more, each with indexes or none. `$` at its start names the whole of what it reads from, and adds no step.
- **step**, of a path: one key or one index.
- **read**, of an expression: as types §2.2 has one. Here it is keys and indexes from the whole of the value, or from within each item that other keys and indexes reach.
- **gives**: what an expression gives, by the rows of types §2.4. Here each row is one case of a closed set.
- **function**: one of `JSONata`'s functions, which an expression names with `$` and `jsonata-core` evaluates, or a regular expression. No value of JSON is one.
- **unread**, of a text: `JSONata` reads no expression in it, with its code and where it stopped, where it says them. Not a schema's unread.
- **depth**: how many levels a tree counts, from the whole expression, which is 1, down to its deepest operand. Not a predicate's depth.
- **test**: in an expression, `=`, `!=` or `in` (types §2.4). Not a predicate's test, nor a test of the code.
- **failure**: why an evaluation gives no value: `JSONata` stopped, or the value holds what JSON cannot hold, a function or a number that is not finite.

## Commands

```sh
cargo test --package kinegraph-jsonata  # the checks of JSONata and its paths
```
