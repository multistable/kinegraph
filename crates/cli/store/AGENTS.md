`crates/cli/store/` is a server's store, as its settings name it: reached, its version read; for `migrate`, made where missing and moved forward by the moves that a host hands it; as a server starts, served by versions §3's table; or refused with the command line's reason (§5). A `postgres` store is `migrate`'s alone here: no server is given one. [The row's hub](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **What SQLite meets on a store is refused in one place, `store::refusal`, as the command line's reason and `why` for it** (command line §5); `migrate` and `served` answer nothing else of it, and `Opened::refusal` gives it for what a host meets on the store that it took. Held, that each fault has its refusal, by `each_fault_is_the_command_line_s_refusal_of_it`; that the two answer nothing else, by a reader; that `Opened::refusal` gives it with the store's own path, `:memory:` for a store in memory, by `what_a_host_meets_on_a_store_that_it_took_is_refused_with_its_own_path`.
- **What Postgres meets on a store is refused in one place, `store::database_refusal`,** by the same rows, and `migrate_database` answers nothing else of it; what the database said is held under the keys of the row alone. Held, that each fault has its refusal, by `what_postgres_does_not_answer_is_a_store_that_is_unreachable` and `what_postgres_refuses_is_the_command_line_s_refusal_of_it`; over a database, by `a_database_that_refuses_a_store_is_refused_by_what_it_answers` and `a_move_of_a_postgres_store_that_is_not_made_is_refused_by_its_cause`; that `migrate_database` answers nothing else, by a reader.
- **`store::served` is the store that a server serves as it starts, by versions §3's table**, which says each row; what the page does not say, the crate's own doc says ([`src/lib.rs`](src/lib.rs)). Held, the table, by `a_store_at_the_build_s_version_or_the_next_is_served_as_it_stands`, `a_server_in_development_makes_and_moves_a_store_that_is_older_or_not_there`, `a_server_in_production_refuses_a_store_that_is_older_or_not_there` and `a_store_newer_than_the_next_is_refused_in_either_mode`; a refused store in the journal that it was in, by `a_store_that_a_server_refuses_is_left_as_it_was` and `a_store_refused_as_it_is_held_is_neither_read_opened_nor_moved`; that a further connection is given the store's settings, and that `migrate` and `served` share their making and moving, by a reader.
- **Change this file in the change that adds a rule of the crate's own.**

## Commands

```sh
KINEGRAPH_TEST_POSTGRES_URL=postgresql://kinegraph@127.0.0.1:5432/kinegraph cargo test --package kinegraph-store  # a store reached, made, moved, served or refused
```
