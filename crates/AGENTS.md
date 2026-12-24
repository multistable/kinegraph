`crates/` is the Rust workspace: the program `kinegraph`, the published language, and what both are built from. The root hub holds for it too. `tools/xtask` is in the workspace, and [`tools/AGENTS.md`](../tools/AGENTS.md) is its hub.

## Rules

- **Where a crate goes, and what it may use,** is [`architecture`](../.agents/skills/architecture/SKILL.md)'s. Held by a reader.
- **A crate's folder is its place:** `crates/<row>/<crate>`, and `crates/contexts/<context>/<layer>/<crate>` in the row `contexts`. Open [`crates/map.toml`](map.toml) before you add or move one: it lists the rows, the contexts and the layers from top to bottom, says what each holds, and gives the exceptions that the order cannot show. Held by a reader.
- **A crate imports downward only.** Held by `the_map_refuses_what_imports_against_it_and_allows_the_rest`.
- **The contexts are the map's six,** and the program's description names the same six, in the same order, as the map block of [`docs/spec/contexts.md`](../docs/spec/contexts.md) does, with strangers on one line. Held by `the_answer_and_the_map_agree` and `the_map_refuses_what_imports_against_it_and_allows_the_rest`.
- **A name is in the map before it has code, and only what has code gets a folder.** Held by a reader.
- **A crate is named for its folder:** its package is `kinegraph-<folder>`, and the program's is `kinegraph`. A crate of the row `cli` but `settings` and `store` is `kinegraph-cli-<folder>`, since a folder there may bear a context's name. Held by a reader.
- **The lints are set once,** in `[workspace.lints]` of the root `Cargo.toml`, with their thresholds in `clippy.toml`. A crate takes them with `[lints] workspace = true`, and sets none of its own. Held by the check `crate-lints`; that it sets none of its own, by a reader.
- **A crate's tests are one program,** `tests/<crate>/main.rs` in its folder, with a file beside it for each behaviour, and they ask through what the crate publishes. A test that can only ask a private item stands beside it in `src`, in `#[cfg(test)] mod tests`. Held by a reader, who weighs whether it had to.
- **`contracts/` is written from the types of `crates/formats`,** by the generator of `crates/formats/output`, never by hand. Held by the check `schemas`.
- **Change this file in the change that adds a row, or a crate that neither a line below nor another hub maps.**

## Map

- A folder that holds an `AGENTS.md`: mapped by that hub.
- `crates/formats/<context>`: a context's published language.
- `crates/formats/output`: what the program says of itself and of a refusal.
- `crates/hosts/kinegraph`: the program.
- [`crates/sdk/`](sdk/AGENTS.md): the row `sdk`, what a kind's work is written with in Rust.

## Language

Owns:

- **row**: a folder of `crates/` whose crates import only from the rows below it.
- **layer**: one of a context's six folders, from `api` down to `domain`.
- **crate**: one package of the workspace, at its place.
- **`KINEGRAPH_TEST_POSTGRES_URL`**: the address of a Postgres that the stores' suites may use for their tests. In CI the member `crates` alone has one.

## Commands

```sh
cargo xtask verify --member crates  # every check of the workspace
cargo test --package kinegraph-listen  # one crate's tests
cargo run --package kinegraph-output --example schemas  # writes contracts/ again
```
