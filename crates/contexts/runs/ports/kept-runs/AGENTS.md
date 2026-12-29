`crates/contexts/runs/ports/kept-runs/` is the port by which runs keeps the runs of each space, a start with its key and a run's record as the texts of its parts, written in order; `NextWrite`, the write of a live run's record that is the next after the record that it was made from, and of its run; `whole` and `counted`, a number of the record as a store keeps a whole number, and back; the suite that each adapter passes, which `crates/utils/at-once` runs with no runtime, and beside it `suite_start` and `numbered`, the start that the suite keeps and the number of a write that it makes, with which `kept-starts`' suite makes its own; and, in its tests, `keeping.rs`, an adapter in memory that the tests of its callers include by its path, and `stepped.rs`, a run of the runners' thin workflow stepped once, which the tests of `kept-live-runs` include too. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **What keeps the runs judges nothing:** a record is kept as the texts of its parts and read back byte for byte, a write is ordered, and a start or a write is kept all of it or none of it: one answered `NotKept::Unavailable` too, though that answer does not say which. Held by the port's suite, which each adapter passes, and by `an_adapter_that_keeps_to_the_port_passes` and `an_adapter_with_a_fault_breaks_its_clause` over the adapter of the port's tests; and, for the four things that the suite cannot hold, which the head of `crates/contexts/runs/ports/kept-runs/src/lib.rs` lists, by each adapter's own tests: among them two starts at once with one key, with two connections to its store, since the suite awaits each start before the next (law S1); and that a start or a write whose store fails it part of the way through is kept whole or not at all.
- **A write of a live run's record is the next after its record, and of its run, by its type:** what makes it so is checked once, where a `NextWrite` is made. Held by `a_write_that_changes_nothing_or_is_the_next_is_made` and `a_write_that_is_not_the_next_after_its_record_is_refused`, in `crates/contexts/runs/ports/kept-runs/tests/kept-runs/next.rs`.
- **Change this file in the change that adds a rule of the port's.**

## Commands

```sh
cargo test --package kinegraph-kept-runs  # the write of a live run's record, a number as a store keeps it, a read's refusal as a write's, and the port's suite against an adapter that keeps to it and each fault
```
