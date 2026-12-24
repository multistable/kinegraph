`crates/contexts/runs/infrastructure/runs-sqlite/` is runs' tables in a SQLite database: the move that makes them, and the adapter over them of `ports/kept-runs`. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **runs' tables are its own:** `MAKE_TABLES`, the move that a host lists, makes four `STRICT` tables and the index of the parts' order, each named for runs. Held by `every_name_that_runs_move_makes_is_runs_own`; that each is strict, by `each_table_refuses_what_its_types_checks_and_keys_do_not_admit`.
- **The tables refuse what the crate's head lists under "What the tables hold", and nothing more,** a record's number or a part's `changed` outside 1 to 2⁶³ − 1 among it. Held by `each_table_refuses_what_its_types_checks_and_keys_do_not_admit`.
- **Beside the parts' texts, the tables keep the record's number, the start's key, the revision's digest and the ended mark, and the start's `started` with its instant until the run ends;** the adapter reads no member of a text. Held by a reader; that the end takes the `started` away and the digest and the key stay, by `the_run_s_end_marks_it_and_takes_its_first_occurrence_away`.
- **The adapter runs over a connection that `sqlite::make`, `sqlite::open` or `sqlite::memory` gave.** `Tables::new` takes any connection, so this is held by a reader.
- **A start is one step by its key's one `INSERT … ON CONFLICT DO NOTHING`, and keeps all of it or none of it; its transaction takes the write lock at its start; a write reads the record's number and keeps by the ordered rule in one transaction that takes the write lock at its start.** Held by `a_start_finds_and_keeps_in_one_transaction` and `of_two_started_at_once_with_one_key_one_is_kept_and_the_other_named`; that the start's transaction takes the write lock at its start, by a reader; the write, by `two_writes_of_one_run_at_once_end_as_the_ordered_rule_says` and `a_write_whose_number_sqlite_refuses_keeps_nothing`.
- **Parts are given by kind, then place, then name, byte by byte.** Held by `parts_are_given_byte_by_byte_by_kind_place_and_name`.
- **Every statement of the tables is the store's module's (`src/store`):** the module of the local runner's own port calls its four functions over a transaction, which the head of `src/store.rs` lists, and names none of these tables. A function that nothing calls yet carries an `expect(dead_code)` outside its tests. Held by each function's tests in `crates/contexts/runs/infrastructure/runs-sqlite/src/store/tests.rs`, of what each does; that the expectation fails the build once the function is called, by `rustc/unfulfilled_lint_expectations`, which the workspace denies; that no other module names a table, by a reader.
- **The head states the statements of each call.** Held by a reader.
- **A call answers `Unreadable` where what the database holds cannot be read back as it was kept, a row, a table or a column that is gone, a damaged page or a file that is no database, the first time and each time after, and `Unavailable` where SQLite fails it otherwise or a start's run is kept already, and never panics on a row; a start, or a write numbered greater than the record's of a run that has not ended, whose number or a part's `changed` is past 2⁶³ − 1, is unavailable.** Held by the tests of `crates/contexts/runs/infrastructure/runs-sqlite/tests/runs-sqlite/unreadable.rs` and `crates/contexts/runs/infrastructure/runs-sqlite/tests/runs-sqlite/unavailable.rs`; that a start's occurrence nested past the deepest nesting, or followed by more, is unreadable, by `a_started_nested_past_the_deepest_or_followed_by_more_is_unreadable`.
- **Change this file in the change that adds a rule of the crate's own, or a word to its language.**

## Language

Reads **move** and **version**, of a database, as [`crates/utils/sqlite`](../../../../utils/sqlite/AGENTS.md) reads them. Owns no word of its own.

## Commands

```sh
cargo test --package kinegraph-runs-sqlite  # the port's suite over SQLite, the one step of a start, the order of parts, and its tables
```
