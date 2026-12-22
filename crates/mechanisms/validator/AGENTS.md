`crates/mechanisms/validator/` is the mechanism of JSON Schema's validation, as the row's map says: a schema of the 2020-12 draft or of Draft 7 is read once, and a value is given every keyword of it that it does not meet. The row's hub, [`crates/mechanisms/AGENTS.md`](../AGENTS.md), holds for it too.

## Rules

- **What a value does not meet comes in one order, and the first is the one that describes the value:** by `at`, then by `keyword_at`, each compared step by step: a step written as a whole number with no leading zero, a list's index or an object's key alike, is read as that number and comes before every other step, and the rest come by their text; then by `keyword`'s text, and then an unmet whose keyword this schema writes before one that a draft's own schema writes. Two unmets that tie there are equal, since `found` is read from the value at `at`, and no order of keys, in the schema or in the value, changes the list. Held by `what_a_value_does_not_meet_comes_by_pointer_into_the_value_then_into_the_schema`, `at_one_place_the_keyword_then_this_schema_s_order` and `no_order_of_keys_changes_what_a_value_does_not_meet`.
- **Each keyword is validated as JSON Schema says, and an unmet one carries where it stands in the value and in the schema, the keyword's own value and the kind of the value at `at`, and never the value:** under `propertyNames`, `at` is the object, and `propertyNames: false` gives one unmet for the object, whatever its keys; and `unevaluatedItems` gives one unmet at the list. What is found is read from the value at `at` for every keyword alike, or is `missing` where no value stands there. Held by `each_keyword_of_the_language_passes_its_type_and_refuses_another`, `each_refinement_passes_a_value_within_it_and_refuses_one_past_it`, `each_other_keyword_passes_a_value_and_refuses_another`, `a_schema_that_names_no_type_takes_every_value`, `property_names_gives_the_object_and_its_kind` and `unevaluated_items_gives_one_unmet_at_the_list`.
- **A key that is not there is missing at the key, and a key that holds null is there.** Held by `a_required_key_that_is_not_there_is_missing_at_the_key`, `a_key_that_holds_null_is_there_and_one_that_is_not_fails_only_what_requires_it` and `a_key_that_another_requires_is_missing_at_the_key`.
- **`1` and `1.0` are one value, and no value changes its type to be validated.** Held by `a_whole_number_written_with_a_fraction_is_an_integer`, `one_and_one_point_zero_are_one_value` and `no_value_changes_its_type_to_be_validated`.
- **A schema is read in the 2020-12 draft, or in Draft 7 where its `$schema` names it, and in no other draft;** a schema written to either takes the same values. A 2020-12 schema judges Draft 7's `dependencies` too, as the package keeps it: the 2020-12 draft lists it as deprecated, and an implementation may keep it. Held by `a_schema_is_read_in_the_two_drafts_and_no_other`, `a_schema_written_to_either_draft_takes_the_same_values` and `a_key_that_another_requires_is_missing_at_the_key`.
- **`format`, `contentMediaType` and `contentEncoding` refuse no value, in either draft.** Held by `format_refuses_no_value_in_either_draft` and `the_content_keywords_refuse_no_value_in_either_draft`.
- **Only the root states `$schema` and `$id`,** so that every keyword stands at a pointer from the root: below it, either is unread. The package finds the subschemas, so a key named `$id` is no `$id`. Held by `only_the_root_states_its_draft_and_its_id`.
- **A reference resolves inside the schema or the schema is unread, and nothing is fetched:** the package is built with every feature off. A reference to a draft's own schema resolves, since the package holds it; what a schema may reference is the caller's to refuse. Held by `a_reference_that_does_not_resolve_inside_the_schema_is_unread`, which names a schema in a file that is there, `a_reference_into_the_schema_resolves` and `a_reference_to_a_draft_s_own_schema_resolves_into_that_schema`; that nothing is fetched over a network, by a reader of the crate's manifest, whose line for the package turns every feature off.
- **A pattern that the package compiles is read as the `regex` crate reads one, as a predicate's is,** with no translation from ECMA-262, and one that the crate does not read is unread. The package compiles a pattern where a value can meet it: not one in `$defs` that no `$ref` names, nor in an `if` with neither `then` nor `else`. Held by `a_pattern_that_the_regex_crate_does_not_read_is_unread`, `a_pattern_is_read_as_the_regex_crate_reads_one` and `a_pattern_that_nothing_compiles_leaves_the_schema_read`.
- **A schema that its draft's own schema refuses is unread,** which the package judges as it reads it, and so is one whose root states an `$id` that is no URI. Held by `a_schema_that_its_draft_refuses_is_unread`.
- **No answer depends on the package's seed.** The package seeds its hash maps from the system once in each process (`ahash` with `runtime-rng`, which cannot be switched off), and what is unmet comes in the total order above, so the order in which the package gives it changes nothing. Held by `no_order_of_keys_changes_what_a_value_does_not_meet` and `at_one_place_the_keyword_then_this_schema_s_order`.
- **The package's kinds of error are matched in full,** where a schema is read and where a value is validated, so that a version that adds one is not built until it has its case. Held by the compiler.
- **A subschema is validated within the whole schema that holds it:** by its own keywords alone, each `$ref` resolving as in the whole, and each unmet pointing into the whole; a pointer to no subschema gives no validator. Held by `a_subschema_is_judged_by_its_own_keywords_alone`, `a_reference_in_a_subschema_resolves_as_in_the_whole`, `a_subschema_is_found_whatever_its_key_holds` and `a_pointer_to_no_subschema_gives_no_validator`.
- **What an unmet keyword expected is said once, in one phrase of ours,** which never quotes the package, and by the keyword's name where the schema does not hold its value. Held by `each_keyword_that_a_value_does_not_meet_says_what_it_expected`.
- **A value's size and depth are not judged here:** a caller judges its bounds before it asks. Held by a reader.
- **Change this file in the change that adds a rule or a word of the validator's.**

## Language

Owns, in the validator's sense:

- **validator**: a schema read once, against which values are validated.
- **unmet**, of a keyword: one that a value does not meet, with where it stands in the value and in the schema, what the schema holds there and the kind of value found.
- **expectation**, of an unmet keyword: what it expected, as one phrase.
- **unread**, of a schema: why it cannot be read: a draft that is not read, an `$id` below its root, a reference that does not resolve inside it, a pattern that the package compiles and the `regex` crate does not read, or a schema that its draft's own schema refuses or whose root `$id` is no URI.

Reads from below: **found**, the kind of the value at a place, from `crates/utils/found`; and a **pointer**, its **steps** and its **lenient reading**, from `crates/utils/pointer`.

## Commands

```sh
cargo test --package kinegraph-validator  # the checks of the validator
```
