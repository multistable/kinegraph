`crates/utils/` is the row `utils`: plumbing that carries no policy ([`crates/map.toml`](../map.toml)). [`crates/AGENTS.md`](../AGENTS.md) holds for it too.

## Rules

- **A `Pointer` holds a text that RFC 6901 writes, and no other:** empty, or steps each led by `/`, with `~` followed by `0` or `1` alone. It is built from keys and indexes, read through its parse, which serde reads it with too, or read leniently, which holds the RFC's text of the steps that it read; and its schema's pattern, as the `regex` crate reads it, takes the texts that the parse reads. Held by `a_text_that_does_not_start_with_a_slash_is_refused`, `a_tilde_that_escapes_nothing_is_refused_at_its_byte`, `a_pointer_is_written_as_its_text_and_read_through_the_parse`, `the_lenient_reading_takes_a_tilde_that_escapes_nothing_as_itself` and `the_pattern_takes_what_the_parse_reads`.
- **A pointer reads back as the steps that built it, as text,** `~1` read before `~0`, as the RFC orders them. Held by `a_pointer_reads_back_as_its_steps_and_is_read_from_its_text` and `a_step_reads_its_escapes_in_the_rfc_s_order`.
- **A kind found is one of seven, each written as its word and read back from it:** JSON's six, `null`, `boolean`, `number`, `string`, `array` and `object`, and `missing`. A value is found as its own kind, and a word that is none of the seven is refused. Held by `each_value_is_found_as_its_kind`, `each_kind_is_written_as_its_word_and_read_back`, `a_word_that_is_none_of_the_seven_is_refused` and `the_schema_lists_the_seven_words`.
- **A step is an index only as the RFC writes one:** `0`, or digits with no sign and no leading zero. Held by `a_text_that_the_rfc_writes_as_no_index_is_none`.
- **A bracket or a brace opens a level of nesting only outside texts in double quotes,** inside which a backslash escapes the byte after it; a closing bracket or brace closes one level, whichever opened it. Held by `what_stands_inside_a_text_opens_nothing`, `a_closed_level_is_counted_no_more` and `a_level_past_the_bound_is_found_where_it_opens`.
- **How deep what is read may nest is stated once, `nesting::DEEPEST`, which cites its page (bounds §1);** a reader gives it, never a number of its own, as the check and the reader of a request's body do. Held, for the number, by `a_body_nests_no_deeper_than_256` and `a_file_nested_as_deep_as_the_bound_is_parsed`; that each of the two gives `DEEPEST` and no number of its own, and the citation, by a reader.
- **A double is made a JSON number in one place, `crates/utils/number`, by types §2.6:** whole where it has no fraction and its magnitude is at most 2^53, `-0` as `0`, else the double, and none where it is not finite; the check's parse and `jsonata`'s values, literals and path indexes each read it, and no other arithmetic enters the crate. Held, for the rule, by `a_double_with_no_fraction_within_2_53_is_a_whole_number`, `a_double_with_a_fraction_or_past_2_53_is_the_double_itself` and `a_double_that_is_not_finite_is_no_json_number`; that it is written once and read by those four, by a reader.
- **SQLite's library is named by `crates/utils/sqlite` alone, its one wrapper in `deny.toml`, which gives SQLite's own types again under its name and makes none again;** who may read it, [`layers.md`](../../.agents/skills/architecture/references/layers.md) says (question 3). Held, that a crate which the library's line does not name is refused, by `a_dependency_is_held_to_the_policy` over `deny.toml`; that the line names `kinegraph-sqlite` alone, and that it makes none of SQLite's types again, by a reader.
- **A database's version is its `user_version`, the count of moves applied to it, and only `forward` writes it:** each move past the version, in order, whole, with the version's step, in a transaction that takes the write lock at its start; a version past the moves given, or below 0, is refused and left as it is. Held by `each_move_is_made_in_order_and_the_version_is_their_count`, `a_database_goes_on_from_its_version`, `a_move_that_fails_is_made_not_at_all`, `a_version_that_the_moves_did_not_write_is_refused` and `two_that_move_one_database_at_once_make_each_move_once`; that only `forward` writes it, by a reader.
- **A move runs with `foreign_keys = OFF`, as SQLite's page on changing a table asks, and is rolled back as `Dangling` where `PRAGMA foreign_key_check` then finds a row whose reference names no row; `forward` gives `foreign_keys = ON` back, read back, on every way out.** Held by `a_move_rebuilds_a_table_that_another_references_and_every_row_is_kept` and `a_move_that_leaves_a_reference_to_no_row_is_refused`.
- **A connection to a file takes its busy time first, then the write-ahead log, `synchronous = FULL` and `foreign_keys = ON`, and reads each back;** one in memory takes `foreign_keys = ON`. Held by `a_missing_file_is_made_with_its_folders_and_opened_with_its_settings` and `a_database_in_memory_is_at_version_0_with_foreign_keys`; the busy time first, by `an_opening_of_a_file_held_whole_is_busy_after_its_busy_time`; the reading back, by `a_journal_that_reads_back_as_another_is_unsettled`, and of the two settings whose values are the build's own defaults, by a reader.
- **An opening waits the busy time, and says what it met by its fault:** an ask for the write-ahead log that SQLite answers busy at once waits for the write lock and asks again; a file that can be read and not written is `Refused`. Held by `an_opening_waits_for_a_write_lock_that_another_holds_and_lets_go`, `an_opening_of_a_file_held_whole_is_busy_after_its_busy_time` and `a_file_that_the_system_lets_be_read_and_not_written_is_refused`; SQLite's answer that a database is read-only, read as a refusal, by a reader, since such a file is refused before SQLite gives that answer.
- **A write holds the write lock from its start, and a read reads one state throughout.** Held by `a_write_holds_the_write_lock_from_its_start` and `a_read_reads_one_state_throughout`.
- **Change this file in the change that adds a crate to the row, or a rule of its own.**

## Map

- `crates/utils/at-once`: what runs a future that is ready when it is first asked, with no runtime: a port's suite, or a caller of a port, over an adapter that answers at once.
- `crates/utils/found`: the kind of value found at a position: one of JSON's six, or missing, each written as its word.
- `crates/utils/json-strategies`: the values that properties over JSON are checked over: values of every form (null, booleans, finite doubles, whole numbers of 64 bits, texts, lists and objects), nested three deep; pairs made equal by construction; pairs of two types that look alike; and a value changed at one position.
- `crates/utils/listen`: the HTTP listener that holds every caller to its bounds.
- `crates/utils/nesting`: how deep JSON's bytes nest: the bracket or the brace that opens the first level past a bound, counted outside texts in double quotes; and `DEEPEST`, the bound on how deep what is read may nest.
- `crates/utils/number`: what a double is as a JSON number, by types §2.6: whole where it has no fraction and its magnitude is at most 2^53, else the double, and none where it is not finite.
- `crates/utils/pointer`: a JSON Pointer, as RFC 6901 writes one: built from keys and indexes, read from its text (or leniently, as a JSON Schema package writes a reference's target), and read back as its steps.
- `crates/utils/sqlite`: the one crate that names SQLite's library: a database opened on a file or in memory with its settings read back, its version, the moves that take it forward, and its two transactions.
- `crates/utils/ui-files`: the files of the web page, embedded when the program is built.

## Language

Owns, each in RFC 6901's sense:

- **pointer**: a JSON Pointer, from the whole of a value down to one value in it. The empty pointer is the whole value.
- **step**, of a pointer: one key of an object or one index of a list, which the RFC calls a reference token. Its text does not tell a key from an index.
- **lenient reading**, of a pointer's text: its steps read as the RFC reads them, but for a `~` that escapes nothing, which is read as itself with the character after it. It is for the paths that a JSON Schema package writes, where the place of a keyword reached through a reference holds the reference's target as the schema wrote it, and for no other text.

Owns, in JSON's sense:

- **found**: the kind of value at a position: one of JSON's six, or `missing` where no value stands. Its words are the names that JSON Schema gives the six types.

Reads **move** and **version**, of a database, in the sense that the [versions](../../docs/spec/versions.md) page gives them of a store (§3): a move takes a database from one version to the next. That `crates/utils/sqlite` keeps the version as the count of moves applied, one move for each version, is its own statement, not the page's.

Reads **nests**, of a value, as the [bounds](../../docs/spec/bounds.md) page defines it, and counts it in JSON's bytes outside texts in double quotes.

Owns, in the sense of the checks of properties over JSON:

- **twins**: two values equal by construction: a whole number as `n` or `n.0` on each side, each side chosen on its own, and an object's keys in reverse order on the other side; all else the same.
- **lookalikes**: pairs of values of two types that an equality which changes a value's type to compare it would take as equal, and the one equality never does: a boolean and a number, a text and the value that it writes, null and a value that is false or empty, a list of one item and the item, and an empty object and an empty list.
- **changed**, of a value: changed at one position: a leaf in its type or its value, a list or an object in its length or in one of its items or fields, or any of them in its type. It is equal to the value no more where each number in it is less than 2^53 in size and no object in it holds `"~": null`, as in every value that twins gives, since a number of 2^53 or more may lose the `1.0` added to it, and such an object is the same with `"~": null` added again.

## Commands

```sh
cargo test --package kinegraph-at-once  # what runs a future at once
cargo test --package kinegraph-found    # the checks of a kind found
cargo test --package kinegraph-pointer  # the checks of a pointer
cargo test --package kinegraph-nesting  # the checks of nesting
cargo test --package kinegraph-sqlite   # the checks of the crate that names SQLite's library
```
