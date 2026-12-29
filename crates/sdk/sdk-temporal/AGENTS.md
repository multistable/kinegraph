`crates/sdk/sdk-temporal/` is `kinegraph-sdk-temporal`, what a worker written in Rust needs to serve the Temporal runner ([worker page](../../../docs/spec/worker.md) §5): what it is told of Temporal, judged where it starts. [`crates/sdk/AGENTS.md`](../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A worker is told Temporal as a server is** (settings §2), by the five rows' variables, and what its code names wins over a variable, which is then not read. It does not start where settings §4 would refuse a server told the same. Held by `each_row_is_read_from_its_variable`, `what_the_code_names_wins_over_the_variable_which_is_then_not_read`, `each_other_row_refuses_a_variable_that_it_does_not_take`, `what_the_code_names_that_its_row_does_not_take_refuses_the_start` and `a_file_where_tls_is_off_refuses_the_start`.
- **Of several refusals the first of the command line's order is given** (command line §5): a variable's, then an argument's, then that no space is named. Held by `each_refusal_of_the_start_comes_in_the_command_line_s_order` and `no_address_refuses_the_start_before_no_space`.
- **No refusal repeats a path, or what a variable or an argument holds.** Held by `a_ca_or_an_api_key_file_that_cannot_be_read_is_refused` and `a_variable_that_its_row_does_not_take_refuses_the_start`.
- **A refusal is a plain value,** what it is of and its sentence, which the library makes its `NotStarted` of. Held by a reader.
- **A test that is the twin of one of `python/kinegraph/tests/sdk/temporal/` bears its name.** Held by a reader.
- **Change this file in the change that adds a rule of the crate's, or a word.**

## Language

Reads **row** as settings §2 writes one, a setting with its variable, and **namespace of kinds** and **Temporal namespace** from the [settings page](../../../docs/spec/settings.md).

Owns:

- **told**, of a worker: what it takes from its variables and from its code of how it reaches Temporal and where it asks for jobs, judged; `NotTold` says why what it is told refuses its start.

## Commands

```sh
cargo test --package kinegraph-sdk-temporal  # what a worker is told
```
