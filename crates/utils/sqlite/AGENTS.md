`crates/utils/sqlite/` is the one crate that names SQLite's library: a database opened on a file or in memory with its settings read back, its version, the moves that take it forward, and its two transactions. [`crates/utils/AGENTS.md`](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **SQLite's library is named by `crates/utils/sqlite` alone, its one wrapper in `deny.toml`, which gives SQLite's own types again under its name and makes none again;** who may read it, [`layers.md`](../../../.agents/skills/architecture/references/layers.md) says (question 3). Held, that another crate is refused, by `a_dependency_is_held_to_the_policy`; that the line names it alone, and that it makes no type again, by a reader.
- **A database's version is its `user_version`, the count of moves applied to it, and only `forward` writes it:** each move past the version, in order, whole, with the version's step, in a transaction that takes the write lock at its start; a version past the moves given, or below 0, is refused and left as it is. Held by `each_move_is_made_in_order_and_the_version_is_their_count`, `a_database_goes_on_from_its_version`, `a_move_that_fails_is_made_not_at_all`, `a_version_that_the_moves_did_not_write_is_refused` and `two_that_move_one_database_at_once_make_each_move_once`; that only `forward` writes it, by a reader.
- **A move's text may begin or end no transaction:** while it runs, SQLite's authorizer refuses such a statement, so the move is `Failed` and nothing of it is made; a savepoint is allowed, and `forward` leaves the connection no authorizer. Held by `a_move_that_begins_or_ends_a_transaction_is_made_not_at_all`.
- **A move runs with `foreign_keys = OFF`, as SQLite's page on changing a table asks, and is rolled back as `Dangling` where `PRAGMA foreign_key_check` then finds a row that references no row, one there before the move too, so such a database is moved no further until the row is mended; `forward` gives `foreign_keys = ON` back, read back, on every way out.** Held by `a_move_rebuilds_a_table_that_another_references_and_every_row_is_kept`, `a_move_that_leaves_a_reference_to_no_row_is_refused` and `a_database_that_holds_a_reference_to_no_row_is_moved_no_further_until_it_is_mended`.
- **A connection to a file takes its busy time first, then the write-ahead log, `synchronous = FULL` and `foreign_keys = ON`, and reads each back;** one in memory takes `foreign_keys = ON`. Held by `a_missing_file_is_made_with_its_folders_and_opened_with_its_settings` and `a_database_in_memory_is_at_version_0_with_foreign_keys`; the busy time first, by `an_opening_of_a_file_held_whole_is_busy_after_its_busy_time`; the reading back, by `a_journal_that_reads_back_as_another_is_unsettled`, and of the two settings whose values are the build's own defaults, by a reader.
- **An opening waits the busy time, and says what it met by its fault:** an ask for the write-ahead log that SQLite answers busy at once waits for the write lock and asks again; a file that can be read and not written, or in a folder that cannot be searched, is `Refused`. Held by `an_opening_waits_for_a_write_lock_that_another_holds_and_lets_go`, `an_opening_of_a_file_held_whole_is_busy_after_its_busy_time`, `a_file_that_the_system_lets_be_read_and_not_written_is_refused` and `a_file_in_a_folder_that_the_system_refuses_is_refused`; SQLite's answer that a database is read-only, read as a refusal, by a reader, since such a file is refused before SQLite gives that answer.
- **A write holds the write lock from its start, and a read reads one state throughout.** Held by `a_write_holds_the_write_lock_from_its_start` and `a_read_reads_one_state_throughout`.
- **Change this file in the change that adds a rule of the crate's own, or a word to its language.**

## Language

Reads **move** and **version**, of a database, in the sense that the [versions](../../../docs/spec/versions.md) page gives them of a store (§3): a move takes a database from one version to the next. That `crates/utils/sqlite` keeps the version as the count of moves applied, one move for each version, is its own statement, not the page's.

## Commands

```sh
cargo test --package kinegraph-sqlite  # the checks of the crate that names SQLite's library
```
