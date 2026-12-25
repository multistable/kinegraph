`crates/contexts/runs/ports/kept-runs/` is the port by which runs keeps the runs of each space, a start with its key and a run's record as the texts of its parts, written in order; the suite that each adapter passes, which `crates/utils/at-once` runs with no runtime; and, in its tests, `keeping.rs`, an adapter in memory that the tests of its callers include by its path. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **What keeps the runs judges nothing:** a record is kept as the texts of its parts and read back byte for byte, a write is ordered, and a start is kept all of it or none of it. Held by the port's suite, which each adapter passes, and by `an_adapter_that_keeps_to_the_port_passes` and `an_adapter_with_a_fault_breaks_its_clause` over the adapter of the port's tests; and, for two starts at once with one key, by each adapter's own tests with two connections to its store, since the suite awaits each start before the next (law S1).
- **Change this file in the change that adds a rule of the port's.**

## Commands

```sh
cargo test --package kinegraph-kept-runs  # the port's suite, against an adapter that keeps to it and each fault
```
