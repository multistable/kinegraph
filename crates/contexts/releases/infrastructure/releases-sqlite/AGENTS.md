`crates/contexts/releases/infrastructure/releases-sqlite/` is releases' tables in a SQLite database: the move that makes them, and the adapter over them of `ports/kept-deployments` and of access's `deployed-spaces`. [The releases hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **releases' tables are its own:** `MAKE_TABLES`, the move that a host lists, makes four `STRICT` tables and their indexes, each named for releases. Held by `every_name_that_releases_move_makes_is_releases_own`; that each is strict, by `each_table_refuses_what_its_types_checks_and_keys_do_not_admit`.
- **The tables refuse what their types, `CHECK`s and keys do not admit, and nothing more:** a value of another type than its column's, a deployment's number outside 1 to 2³² − 1, a digest not of deployments §1's form, a manifest's place below 0, a manifest or a live revision of no revision kept, a NULL in any column, and a second row of one key. Held by `each_table_refuses_what_its_types_checks_and_keys_do_not_admit`.
- **The adapter writes no row that its own reads refuse, nor one that the tables admit and no deployment makes:** a workflow's name and a space's name are each held by its type, and a revision's places run from 0 with no gap as it writes them; its reads check names and places; a space's numbers with no gap, and a deployment in the space of each live revision, are made by its writes alone. Held by `a_row_that_the_adapter_cannot_read_is_answered_as_unreadable`; the names, by their types; the numbers, by the port's suite; the rest, by a reader.
- **The adapter runs over a connection that `sqlite::make`, `sqlite::open` or `sqlite::memory` gave, or that `sqlite::SharedMemory` opened:** to a file in the write-ahead log, so that a writer does not stop a reader, with its busy time and `foreign_keys = ON`, or to a database in memory with `foreign_keys = ON` alone, or, where `SharedMemory` opened it, to one that the connections of one process share, with its busy time and then `foreign_keys = ON`. `Tables::new` takes any connection, so this is held by a reader.
- **A keep compares and keeps in one transaction that takes the write lock at its start, and keeps all of it or none of it.** Held by `a_keep_compares_and_keeps_in_one_transaction` and `a_keep_whose_live_revision_sqlite_refuses_keeps_nothing`; two keeps at once over one number, by `of_two_kept_at_once_over_one_number_one_is_kept_and_the_other_has_moved`.
- **What is live, and the revisions asked for, are each read as one state of the database.** Held by `what_is_live_is_read_as_of_one_deployment` and `the_revisions_asked_for_are_read_as_of_one_state`.
- **A call answers `Unreadable` where what the database holds cannot be read back as it was kept, a row, a table or a column that is gone, a damaged page or a file that is no database, the first time and each time after, and `Unavailable` where SQLite fails it otherwise, and never panics on a row;** access's port answers the spaces the same. `Unreadable` is held for each call by `a_row_that_the_adapter_cannot_read_is_answered_as_unreadable`, `each_call_over_a_table_that_is_gone_is_unreadable`, `a_column_that_is_gone_is_unreadable_each_time_it_is_asked`, `each_call_over_a_damaged_page_is_unreadable` and `each_call_over_a_file_that_is_no_database_is_unreadable`. `Unavailable` is held for each call, the reads and access's `spaces` among them, by `each_call_that_sqlite_interrupts_is_unavailable`; for a keep, also by `a_keep_that_waits_past_its_busy_time_is_unavailable_and_keeps_nothing`, `a_keep_whose_live_revision_sqlite_refuses_keeps_nothing` and `a_keep_over_the_largest_number_is_unavailable_and_keeps_nothing`.
- **Change this file in the change that adds a rule of the crate's own, or a word to its language.**

## Language

Reads **move** and **version**, of a database, as [`crates/utils/sqlite`](../../../../utils/sqlite/AGENTS.md) reads them. Owns no word of its own.

## Commands

```sh
cargo test --package kinegraph-releases-sqlite  # both ports' suites over SQLite, the one step of a keep, the one state of a read, and its tables
```
