`crates/contexts/runs/infrastructure/runs-clock/` is the server's clock, read from the system's time: `SystemClock`, the adapter of the clock of `ports/runner`, which the host hands runs' use cases and the runner as one value. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **`now` is the system's time, to the nanosecond, and `until` ends once the system's time has reached its instant, never before,** as the port's clock suite holds every clock to. Held by `the_server_s_clock_passes_the_clock_s_suite`.
- **A wait reads the system's time again at least each `READ_AGAIN`, 60 seconds,** since tokio's timer does not count the time that a machine sleeps: a wait that slept its whole span at once would end late by as long as the machine slept. Held by `a_wait_reads_the_system_s_time_again_at_least_each_60_seconds`.
- **Change this file in the change that adds a rule of the crate's own.**

## Language

Reads **the server's clock** as local §2 and §6 read it. Owns no word of its own.

## Commands

```sh
cargo test --package kinegraph-runs-clock  # the clock's suite over the system's time, and a wait over a machine that slept
```
