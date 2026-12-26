`crates/contexts/runs/ports/kept-starts/` is the port by which the Temporal runner reads back the starts that were written, beside what `crates/contexts/runs/ports/kept-runs` keeps (Temporal runner §2, §8): what a start was kept with, which a run's program goes on from, and the starts of pending runs; and the suite that each adapter of it and of `kept-runs` passes, which `crates/utils/at-once` runs with no runtime; and, in its tests, `keeping.rs`, an adapter in memory of both ports, which the tests of the Temporal runner include by its path. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **What keeps the starts reads back what `kept-runs` kept, and keeps nothing of its own:** a start is read back as it was kept, in its space alone, until the write that ends its run; and the starts of pending runs, whose records are the ones written with them, are listed of every space in one list, in the order of the instants at which the starts were taken, compared as instants, then of their spaces, then of their runs' ids, the two compared byte by byte, as `Pending::order` gives it to every adapter. Held by the port's suite, which each adapter passes, handed two spaces of which the first byte by byte is the last with each hyphen left out, since it refuses others; and by `an_adapter_that_keeps_to_the_port_passes` and `an_adapter_with_a_fault_breaks_its_clause` over the adapter of the port's tests, which keeps its starts and records through the adapter of `kept-runs`' tests; of the order of two starts of one instant and one space, by `two_starts_of_one_instant_and_one_space_come_in_the_order_of_their_runs`; and, for a store that does not answer and one that holds what cannot be read, by the tests of each adapter of a store, which alone can make its store stop or plant in it what it cannot read: for runs' tables in SQLite, those of `crates/contexts/runs/infrastructure/runs-sqlite/tests/runs-sqlite/unreadable.rs` and `crates/contexts/runs/infrastructure/runs-sqlite/tests/runs-sqlite/unavailable.rs`.
- **Change this file in the change that adds a rule of the port's.**

## Commands

```sh
cargo test --package kinegraph-kept-starts  # the port's suite, against an adapter of both ports that keeps to them and each fault
```
