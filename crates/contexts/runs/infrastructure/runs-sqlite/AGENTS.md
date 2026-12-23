`crates/contexts/runs/infrastructure/runs-sqlite/` is runs' tables in a SQLite database: the move that makes them, and the adapter over them of `ports/kept-runs`. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **runs' tables are its own:** `MAKE_TABLES`, the move that a host lists, makes four `STRICT` tables and the index of the parts' order, each named for runs. Held by `every_name_that_runs_move_makes_is_runs_own`; that each is strict, by `each_table_refuses_what_its_types_checks_and_keys_do_not_admit`.
- **The tables refuse what their types, `CHECK`s and keys do not admit, and nothing more:** a value of another type than its column's, a number or a `changed` below 1, an ended mark other than 0 or 1, a digest not of deployments §1's form, an empty key, a key, a `started` or a part of no run kept, a NULL in any column, and a second row of one key. Held by `each_table_refuses_what_its_types_checks_and_keys_do_not_admit`.
- **Beside the parts' texts, the tables keep the record's number, the start's key, the revision's digest and the ended mark, and the start's `started` with its instant until the run ends;** the adapter reads no member of a text. Held by a reader; that the end takes the `started` away and the digest and the key stay, by `the_run_s_end_marks_it_and_takes_its_first_occurrence_away`.
- **The adapter runs over a connection that `sqlite::make`, `sqlite::open` or `sqlite::memory` gave.** `Tables::new` takes any connection, so this is held by a reader.
- **A start finds the run that its key names and keeps in one transaction that takes the write lock at its start, and keeps all of it or none of it; a write reads the record's number and keeps by the ordered rule in one such transaction.** Held by `a_start_finds_and_keeps_in_one_transaction`, `of_two_started_at_once_with_one_key_one_is_kept_and_the_other_named`, `two_writes_of_one_run_at_once_end_as_the_ordered_rule_says` and `a_write_whose_number_sqlite_refuses_keeps_nothing`.
- **Parts are given by kind, then place, then name, byte by byte.** Held by `parts_are_given_byte_by_byte_by_kind_place_and_name`.
- **Every statement of the tables is the store's module's (`src/store`):** the module of the local runner's own port calls its four functions over a transaction, the record's write, the run's end and the two reads, and names none of these tables. A function that nothing calls yet carries an `expect(dead_code)` outside its tests, which fails the build once it is called. Held by each function's tests in `crates/contexts/runs/infrastructure/runs-sqlite/src/store/tests.rs`; that no other module names a table, by a reader.
- **The head states the statements of each call; `calls.rs` counts the port's calls of one run with them.** A change of a call's statements changes both. Held by `one_run_makes_one_call_for_each_start_write_and_read`, and the head by a reader.
- **A call answers `Unreadable` where what the database holds cannot be read back as it was kept, a row, a table or a column that is gone, a damaged page or a file that is no database, the first time and each time after, and `Unavailable` where SQLite fails it otherwise, or a number is past 2⁶³ − 1, or a start's run is kept already, and never panics on a row.** Held by the tests of `crates/contexts/runs/infrastructure/runs-sqlite/tests/runs-sqlite/unreadable.rs` and `crates/contexts/runs/infrastructure/runs-sqlite/tests/runs-sqlite/unavailable.rs`.
- **Change this file in the change that adds a rule of the crate's own, or a word to its language.**

## Language

Reads **move** and **version**, of a database, as [`crates/utils/sqlite`](../../../../utils/sqlite/AGENTS.md) reads them. Owns no word of its own.

## Commands

```sh
cargo test --package kinegraph-runs-sqlite  # the port's suite over SQLite, the one step of a start, the order of parts, the calls of a run, and its tables
```
