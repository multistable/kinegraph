`crates/contexts/releases/infrastructure/releases-postgres/` is releases' tables in a schema of a Postgres database: the moves that make them, and the adapter over them of `ports/kept-deployments` and of access's `deployed-spaces`. [The releases hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **releases' tables are its own, and its moves are the twin's, one for one:** `make_tables` and `keep_deployments`, which a host lists in that order in the places of those of [`releases-sqlite`](../releases-sqlite/AGENTS.md), make ten tables, each named for releases, so a store's version says the same of either kind. Held by `every_name_that_releases_moves_make_is_releases_own`; that the two kinds' tables hold the same, by a reader.
- **A move of releases' keeps to the rule of a move of [`crates/utils/postgres`](../../../../utils/postgres/AGENTS.md):** read it there before you write one. Held by a reader.
- **The tables refuse what their checks and keys do not admit, and nothing more, and their types leave no way to write the rest:** the crate's head lists both. Held by `each_table_refuses_what_its_types_checks_and_keys_do_not_admit`, and each table's key, column by column, by `each_table_is_keyed_by_the_columns_that_name_its_row`.
- **Each text by which a row is found or a read is ordered is declared `COLLATE "C"`,** so names are ordered as their bytes compare in a database of any collation. Held by `every_text_of_a_key_is_compared_byte_by_byte`, and by the port's suite where the database's own collation is a language's.
- **A keep compares and keeps in one transaction, whose insert of the next number, on the key of the space and the number, lets one of two through, and keeps all of it or none of it.** Held by `of_two_kept_at_once_over_one_number_one_is_kept_and_the_other_has_moved`, `nothing_of_a_keep_is_read_before_all_of_it_is_kept`, `a_keep_that_the_database_refuses_at_any_table_keeps_nothing` and `a_deployment_with_a_text_that_the_database_refuses_leaves_the_space_as_it_was`; that one that has moved leaves its connection clean, by `a_keep_that_has_moved_gives_its_connection_back`.
- **Each call that reads opens one read of the wrapper and ends it, in one call of its transaction,** so it reads one state of the rows: `reading.rs`'s `read` alone opens one. Of `live`, held by `what_is_live_is_read_as_of_one_deployment`; of the others, whose later statements read nothing that a second state would change, by a reader.
- **Each fault of the wrapper is one of the port's two words, by the table of the crate's head, matched case by case, and a row that does not hold what was kept is `Unreadable`, and never panics the adapter;** access's port answers the spaces the same. `Unreadable` is held by `a_row_that_the_adapter_cannot_read_is_answered_as_unreadable`, `a_deployment_that_the_adapter_cannot_read_is_answered_as_unreadable` and `a_call_over_what_is_not_as_the_moves_made_it_is_unreadable_each_time`. `Unavailable` is held by `each_call_that_waits_past_the_pool_s_time_is_unavailable`, `each_call_with_no_database_to_reach_is_unavailable`, `a_read_ended_as_a_deadlock_is_unavailable` and `a_keep_over_the_largest_number_is_unavailable_and_keeps_nothing`. The codes that tell the two apart are held by `each_code_is_answered_as_the_word_that_says_its_cause`.
- **A keep that answers `Unavailable` may have been kept, where its connection was lost after its `COMMIT` was sent;** whole then, and the next keep over the same `after` has moved. Held by `a_keep_whose_commit_is_not_answered_is_kept_whole_or_not_at_all`.
- **A deployment that has its number and no row of who made it is read back as none, and its number stays taken.** Held by `a_deployment_with_no_row_of_who_made_it_reads_as_none`.
- **A statement names each table with the schema, sets nothing for the session, and binds its values as texts, whole numbers, truths and lists of them:** `Value` is the closed set. That none is written into a statement's text, by a reader.
- **Two facts of the database bound what a keep can write, and a keep of what is past either is refused by the database, keeps nothing of the deployment and answers `Unavailable`:** Postgres keeps no text that holds U+0000; and a row of an index holds 2,704 bytes at most, counted once Postgres has compressed its texts, with the rest of the row's key beside a workflow's name, so a long name is refused where it takes such a row past that. The first is held by `each_table_refuses_what_its_types_checks_and_keys_do_not_admit` and `a_deployment_with_a_text_that_the_database_refuses_leaves_the_space_as_it_was`; the second by no case.
- **Change this file in the change that adds a rule of the crate's own, or a word to its language.**

## Language

Reads **move** and **version**, of a store, as [`crates/utils/postgres`](../../../../utils/postgres/AGENTS.md) reads them. Owns no word of its own.

## Commands

```sh
KINEGRAPH_TEST_POSTGRES_URL=postgresql://kinegraph@127.0.0.1:5432/kinegraph cargo test --package kinegraph-releases-postgres  # both ports' suites over Postgres, the one step of a keep, the one state of a read, and its tables
```
