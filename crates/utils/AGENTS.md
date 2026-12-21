`crates/utils/` is the row `utils`: plumbing that carries no policy ([`crates/map.toml`](../map.toml)). [`crates/AGENTS.md`](../AGENTS.md) holds for it too.

## Rules

- **A `Pointer` holds a text that RFC 6901 writes, and no other:** empty, or steps each led by `/`, with `~` followed by `0` or `1` alone. It is built from keys and indexes, or read through its parse, which serde reads it with too, and its schema's pattern, as ECMA-262 reads it, takes the texts that the parse reads. Held by `a_text_that_does_not_start_with_a_slash_is_refused`, `a_tilde_that_escapes_nothing_is_refused_at_its_byte`, `a_pointer_is_written_as_its_text_and_read_through_the_parse` and `the_pattern_takes_what_the_parse_reads`.
- **A pointer reads back as the steps that built it, as text,** `~1` read before `~0`, as the RFC orders them. Held by `a_pointer_reads_back_as_its_steps_and_is_read_from_its_text` and `a_step_reads_its_escapes_in_the_rfc_s_order`.
- **A kind found is one of seven, each written as its word and read back from it:** JSON's six, `null`, `boolean`, `number`, `string`, `array` and `object`, and `missing`. A value is found as its own kind, and a word that is none of the seven is refused. Held by `each_value_is_found_as_its_kind`, `each_kind_is_written_as_its_word_and_read_back`, `a_word_that_is_none_of_the_seven_is_refused` and `the_schema_lists_the_seven_words`.
- **A step is an index only as the RFC writes one:** `0`, or digits with no sign and no leading zero. Held by `a_text_that_the_rfc_writes_as_no_index_is_none`.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `crates/utils/found`: the kind of value found at a position: one of JSON's six, or missing, each written as its word.
- `crates/utils/json-strategies`: the values that properties over JSON are checked over: pairs made equal by construction, and a value changed at one position.
- `crates/utils/listen`: the HTTP listener that holds every caller to its bounds.
- `crates/utils/pointer`: a JSON Pointer, as RFC 6901 writes one: built from keys and indexes, read from its text, and read back as its steps.
- `crates/utils/ui-files`: the files of the web page, embedded when the program is built.

## Language

Owns, each in RFC 6901's sense:

- **pointer**: a JSON Pointer, from the whole of a value down to one value in it. The empty pointer is the whole value.
- **step**, of a pointer: one key of an object or one index of a list, which the RFC calls a reference token. Its text does not tell a key from an index.

Owns, in JSON's sense:

- **found**: the kind of value at a position: one of JSON's six, or `missing` where no value stands. Its words are the names that JSON Schema gives the six types.

Owns, in the sense of the checks of properties over JSON:

- **twins**: two values equal by construction: a whole number as `n` or `n.0` on each side, each side chosen on its own, and an object's keys in reverse order on the other side; all else the same.
- **changed**, of a value: changed at one position, so that it is equal to it no more: a leaf in its type or its value, a list or an object in its length or in one of its items or fields, or any of them in its type.

## Commands

```sh
cargo test --package kinegraph-found    # the checks of a kind found
cargo test --package kinegraph-pointer  # the checks of a pointer
```
