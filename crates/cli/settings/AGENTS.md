`crates/cli/settings/` is a server's settings, read once as it starts (settings §1–§4): the table of settings, the file walked strictly, the identity providers and the listed credentials, the store and the runner, each with its rules, and the rules over several settings; what a worker's program is told so that it serves that runner (worker §5); and what a start does not take, handed to the program as its refusal (command line §5). `serve` and `migrate` take a store of any kind, by `read`, and `dev` too, by `read_in_project`, beside every other setting. [The row's hub](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A setting is one row of `src/table.rs`,** with the name, the variable and the option that settings §2 gives it, and the type that its value is read into, which says what it takes. A host takes the options from that table, and writes them nowhere else. Held by `each_setting_is_named_as_the_page_names_it`, and in the host by `serve_takes_the_options_of_the_settings_table`.
- **The schema of the file is written from that table too:** `contracts/schemas/settings.v1.json`, by the generator of `crates/formats/output`, as `src/takes/schema.rs` gives it. It refuses nothing that a start takes; the chart's check holds the chart's values to it. Held by `the_schema_and_a_start_agree_of_what_each_setting_takes`, and by the check `schemas`.
- **A start says every refusal that it finds,** not the first alone (settings §4), and judges a rule only over settings that were read. Held by `settings_with_several_faults_are_refused_with_every_one`.
- **A refusal names its setting as the file writes it, and the layer that gave it,** says the change to make, and never repeats the value that it refuses. Held by a reader.
- **The rules of a `postgres` store's settings stand in `src/postgres.rs`:** its address, read into the parts that a connection takes, the bounds of the others, and the verified connection that production asks for (settings §2). No setting holds a password: `store.password_file` names the file of it. Held by `a_postgres_store_s_address_is_of_the_page_s_form`, `a_postgres_store_s_schema_pool_and_timeout_are_bounded` and `a_postgres_store_has_its_database_verified_in_production`.
- **Change this file in the change that adds a rule of the crate's own.**

## Commands

```sh
cargo test --package kinegraph-settings  # the table, the file, the rules and the refusals of a server's settings
```
