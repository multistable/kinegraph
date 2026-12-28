`crates/cli/store/` is a server's store, as its settings name it: reached, its version read; for `migrate`, made where missing and moved forward by the moves that a host hands it; as a server starts, served by versions §3's table; or refused with the command line's reason (§5). [The row's hub](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **What SQLite meets on a store is refused in one place, `store::refusal`, as the command line's reason and `why` for it** (command line §5); `migrate` and `served` answer nothing else of it, and `Opened::refusal` gives it for what a host meets on the store that it took. Held, that each fault has its refusal, by `each_fault_is_the_command_line_s_refusal_of_it`; that the two answer nothing else, by a reader; that `Opened::refusal` gives it with the store's own path, `:memory:` for a store in memory, by `what_a_host_meets_on_a_store_that_it_took_is_refused_with_its_own_path`.
- **`store::served` is the store that a server serves as it starts, by versions §3's table**, which says each row; what the page does not say, the crate's own doc says, of `served`, `migrate` and `Opened::further` ([`src/lib.rs`](src/lib.rs)). Held, the table, by `a_store_at_the_build_s_version_or_the_next_is_served_as_it_stands`, `a_server_in_development_makes_and_moves_a_store_that_is_older_or_not_there`, `a_server_in_production_refuses_a_store_that_is_older_or_not_there` and `a_store_newer_than_the_next_is_refused_in_either_mode`; the `memory` store, by `a_store_in_memory_is_made_anew_and_moved_by_every_move`; a further connection, by `a_further_connection_to_a_store_in_memory_reaches_the_same_database`, `two_stores_in_memory_are_two_databases` and `a_further_connection_to_a_file_s_store_reads_what_the_first_wrote`; a refused store in the journal that it was in, by `a_store_that_a_server_refuses_is_left_as_it_was`, `a_newer_store_in_the_rollback_journal_is_refused_with_its_bytes_unchanged` and `a_store_refused_as_it_is_held_is_neither_read_opened_nor_moved`; what holding is handed, by `holding_is_handed_no_store_that_is_newer_than_the_next_not_there_or_in_memory`, and what SQLite meets there, by `what_sqlite_meets_as_a_store_is_held_is_its_refusal`; that a further connection is given the store's settings, and that `migrate` and `served` share their making and moving, by a reader.
- **Change this file in the change that adds a rule of the crate's own.**

## Commands

```sh
cargo test --package kinegraph-store  # a store reached, made, moved, served or refused
```
