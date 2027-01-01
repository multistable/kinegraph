`crates/utils/` is the row `utils`: plumbing that carries no policy ([`crates/map.toml`](../map.toml)). [`crates/AGENTS.md`](../AGENTS.md) holds for it too.

## Rules

- **A `Pointer` holds a text that RFC 6901 writes, and no other:** empty, or steps each led by `/`, with `~` followed by `0` or `1` alone. It is built from keys and indexes, read through its parse, which serde reads it with too, or read leniently, which holds the RFC's text of the steps that it read; and its schema's pattern, as the `regex` crate reads it, takes the texts that the parse reads. Held by `a_text_that_does_not_start_with_a_slash_is_refused`, `a_tilde_that_escapes_nothing_is_refused_at_its_byte`, `a_pointer_is_written_as_its_text_and_read_through_the_parse`, `the_lenient_reading_takes_a_tilde_that_escapes_nothing_as_itself` and `the_pattern_takes_what_the_parse_reads`.
- **A pointer reads back as the steps that built it, as text,** `~1` read before `~0`, as the RFC orders them. Held by `a_pointer_reads_back_as_its_steps_and_is_read_from_its_text` and `a_step_reads_its_escapes_in_the_rfc_s_order`.
- **A kind found is one of seven, each written as its word and read back from it:** JSON's six, `null`, `boolean`, `number`, `string`, `array` and `object`, and `missing`. A value is found as its own kind, and a word that is none of the seven is refused. Held by `each_value_is_found_as_its_kind`, `each_kind_is_written_as_its_word_and_read_back`, `a_word_that_is_none_of_the_seven_is_refused` and `the_schema_lists_the_seven_words`.
- **A step is an index only as the RFC writes one:** `0`, or digits with no sign and no leading zero. Held by `a_text_that_the_rfc_writes_as_no_index_is_none`.
- **A bracket or a brace opens a level of nesting only outside texts in double quotes,** inside which a backslash escapes the byte after it; a closing bracket or brace closes one level, whichever opened it. Held by `what_stands_inside_a_text_opens_nothing`, `a_closed_level_is_counted_no_more` and `a_level_past_the_bound_is_found_where_it_opens`.
- **How deep what is read may nest is stated once, `nesting::DEEPEST` (bounds §1), and a text that may hold a value is read within it by `nesting::read_json` alone,** which counts by `past` with `serde_json`'s lower limit off; a writer that counts, and the check, whose parser is another, give `DEEPEST` to `past`, never a number of theirs. Held, for the number, by `a_body_nests_no_deeper_than_256` and `a_file_nested_as_deep_as_the_bound_is_parsed`; for the function, by `a_text_as_deep_as_the_bound_is_read_and_one_level_more_is_too_deep`; that every such reader calls it, and the citation, by a reader.
- **A key named twice in one object is found in bytes by `nesting::twice` alone, the first whose second naming comes first;** the check's parse and the referee find one in the walk that makes their value. Held by `the_first_key_named_twice_is_found_where_it_stands`, `none_is_found_where_each_object_names_a_key_once` and `none_is_found_in_a_text_that_is_no_json`.
- **`own_members_only` makes each case of a schema's `oneOf` refuse a member that another case states and it does not, and changes nothing else:** it gives each case `false` for each such member, once, where two other cases state it; a case's own members, a member that the cases share, a member that no case states, a case that has nothing to refuse and a schema with no `oneOf` are left as they are; and applied twice it gives what once gives. Held by `each_case_refuses_a_member_that_another_case_states_and_it_does_not`, `a_member_that_both_cases_state_is_left`, `a_member_that_two_of_three_cases_state_is_refused_by_the_third`, `a_case_with_nothing_to_refuse_is_left_as_it_is`, `a_schema_with_no_list_of_cases_is_left_as_it_is`, `a_case_with_no_properties_gains_them_and_one_that_is_no_object_is_left` and `applied_twice_it_gives_what_once_gives`.
- **An exchange holds of its callers only what every one of them does, each by its page,** as the head of `crates/utils/exchange/src/lib.rs` lists, and installs nothing for the process. Its address, variables, credential, certificates and exchange are held by the library's twin tests: `crates/sdk/sdk/tests/sdk/server/told.rs`, `crates/sdk/sdk/tests/sdk/server/reached.rs` and `crates/sdk/sdk/tests/sdk/server/calls.rs`; a document's place and reading, by its own tests; that it holds no other rule of a caller's, by a reader.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `crates/utils/at-once`: what runs a future that is ready when it is first asked, with no runtime: a port's suite, or a caller of a port, over an adapter that answers at once.
- `crates/utils/exchange`: a server's address, and the sentence of its form; the variables that tell a caller its server, its space and its credential; a credential read from a variable or a file and judged; the certificates that verify a server; a call's path; a document's place; and the exchange, a `POST`, or a `GET` read to a bound, over TCP, TLS and HTTP/1.1, what fails said apart. Its tests' `giving.rs` is a test's own server.
- `crates/utils/found`: the kind of value found at a position: one of JSON's six, or missing, each written as its word.
- `crates/utils/json-strategies`: the values that properties over JSON are checked over: values of every form (null, booleans, finite doubles, whole numbers of 64 bits, texts, lists and objects), nested three deep; pairs made equal by construction; pairs of two types that look alike; and a value changed at one position.
- `crates/utils/listen`: the HTTP listener that holds every caller to its bounds, and how many requests a server holds open.
- `crates/utils/nesting`: how deep JSON's bytes nest: the bracket or the brace that opens the first level past a bound, counted outside texts in double quotes; `DEEPEST`, the bound on how deep what is read may nest; `read_json`, which reads a JSON text within it; and `twice`, which finds the first key named twice in one of its objects.
- [`crates/utils/number`](number/AGENTS.md): what a double is as a JSON number, what whole number a JSON number is, and what a count from 1 is in 32 bits, by types §2.6; and `MOST_AGREED`, the most of a published number not held in 32 bits, which a reader or a writer reads there, never a number of its own.
- `crates/utils/own-members`: what makes each case of a schema's `oneOf` refuse a member that another case states and it does not.
- `crates/utils/pointer`: a JSON Pointer, as RFC 6901 writes one: built from keys and indexes, read from its text (or leniently, as a JSON Schema package writes a reference's target), and read back as its steps.
- [`crates/utils/postgres`](postgres/AGENTS.md): the one crate that names Postgres's library: where a database is, as typed values; a pool of its connections, each verified where it is encrypted and given its password as it is made; what stands where a store would be, its version and the moves that take it forward; and its transactions, whose statements go together.
- [`crates/utils/reach`](reach/AGENTS.md): the forms of a host and a port that a program is told, what a refusal says that a text, a boolean and a path are, the probe of a file that it is told, and how it tries again to reach Temporal.
- [`crates/utils/sqlite`](sqlite/AGENTS.md): the one crate that names SQLite's library: a database opened on a file, in memory or in memory shared by its name, with its settings read back, its version, the moves that take it forward, and its two transactions.
- `crates/utils/ui-files`: the files of the web page, embedded when the program is built.

## Language

Owns, each in RFC 6901's sense:

- **pointer**: a JSON Pointer, from the whole of a value down to one value in it. The empty pointer is the whole value.
- **step**, of a pointer: one key of an object or one index of a list, which the RFC calls a reference token. Its text does not tell a key from an index.
- **lenient reading**, of a pointer's text: its steps read as the RFC reads them, but for a `~` that escapes nothing, which is read as itself with the character after it. It is for the paths that a JSON Schema package writes, where the place of a keyword reached through a reference holds the reference's target as the schema wrote it, and for no other text.

Owns, in HTTP's sense:

- **exchange**: one request to a server and its reply, over a connection of its own that closes after the reply; the **peer** is the server at its other end, with what verifies it.

Owns, in JSON's sense:

- **found**: the kind of value at a position: one of JSON's six, or `missing` where no value stands. Its words are the names that JSON Schema gives the six types.
- **unread**, of a JSON text: why `read_json` reads no value of it: too deep, where it nests past `DEEPEST`, or not read, where it is no JSON, holds more than one value, or holds no value of what was asked for. Not another hub's unread.

Owns, in JSON Schema's sense:

- **case**, of a `oneOf`: one of the schemas that it lists. A case **states** a member where its `properties` name it.

Reads **nests**, of a value, as the [bounds](../../docs/spec/bounds.md) page defines it, and counts it in JSON's bytes outside texts in double quotes.

Owns, in the sense of the checks of properties over JSON:

- **twins**: two values equal by construction: a whole number as `n` or `n.0` on each side, each side chosen on its own, and an object's keys in reverse order on the other side; all else the same.
- **lookalikes**: pairs of values of two types that an equality which changes a value's type to compare it would take as equal, and the one equality never does: a boolean and a number, a text and the value that it writes, null and a value that is false or empty, a list of one item and the item, and an empty object and an empty list.
- **changed**, of a value: changed at one position: a leaf in its type or its value, a list or an object in its length or in one of its items or fields, or any of them in its type. It is equal to the value no more where each number in it is less than 2^53 in size and no object in it holds `"~": null`, as in every value that twins gives, since a number of 2^53 or more may lose the `1.0` added to it, and such an object is the same with `"~": null` added again.

## Commands

```sh
cargo test --package kinegraph-<folder>  # the tests of the row's crate in crates/utils/<folder>
```
