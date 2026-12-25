`crates/contexts/runs/` is the context runs: what happens when a graph runs. Its page is [`docs/spec/runs.md`](../../../docs/spec/runs.md), and its machine's [`docs/spec/machine.md`](../../../docs/spec/machine.md). The hubs above it hold for it too.

## Rules

- **runs uses releases, graphs and access, and no context above it.** Held by the check `map`.
- **The machine reads no clock, draws nothing at random and opens no connection** (law L1): `domain/machine` takes only the dependencies that its manifest names, each with what it is for. Held by a reader.
- **`apply` is the one step of machine §1, and what this build does not carry out is refused once, at a run's start, and whole:** a node's or an edge's guard, a wait's length that is an expression, a `value_schema`, an effect's `exhausted: hold`, and an expression that reads by its keys what this build does not give, each named in `NotCarriedOut` by its place, an expression or a predicate's subject in a switch's guard by its position (held by nothing: no checked graph reaches it), before any state exists; the step never reads one as something else. The set of graphs refused is a limit of the build and only shrinks. Held by `a_start_is_refused_with_each_thing_that_this_build_does_not_carry_out`, `a_configuration_s_object_or_list_is_worked_out_at_each_position_inside_it`, `a_refusal_names_each_thing_in_one_sentence` and `an_effect_is_refused_where_this_build_does_not_carry_it_out`. Of the reads, the check refuses every one but a secret's, whole, in an effect's configuration, so a checked graph brings none of the others to the machine: a mapping's, a transform's value's, the output's and a switch's guard's; the check's tests hold that, which [its forms' hub](../graphs/domain/check/src/forms/AGENTS.md) names.
- **The machine reads a value by the form that the check gave it** (`check::Formed`), each expression parsed: it neither looks for `$expr` nor parses a text. Held by a reader.
- **A quiet run ends with the first status of foundations §2.3's list that applies, worked out by `ending` from the state that the step ends it from,** and the step asks `finish`: stalled, `run.unanswered_failure`, `run.no_output`, or completed with the output worked out. A run that does not complete settles what is left: a pending firing as skipped, a running one as failed with `run.ended`. Held by `a_quiet_run_with_a_pending_firing_fails_as_stalled_naming_its_nodes_in_order`, `a_quiet_run_with_every_firing_settled_completes`, `an_expression_that_fails_fails_its_firing`, `an_output_that_cannot_be_worked_out_fails_the_run`, `an_end_that_does_not_complete_settles_what_is_left` and `the_status_worked_out_again_is_the_one_stored`.
- **A step holds laws L1 to L4 and L9 to L11 over generated documents of transforms, switches under each mode, with a default port and with none, waits and effects,** each open timer's and job's firing running among them: `the_same_arguments_give_the_same_step`, `applying_the_occurrences_again_gives_the_state`, `the_log_only_grows_and_no_phase_moves_back`, `a_duplicate_changes_nothing`, `a_run_that_is_not_final_has_a_timer_or_a_job_open`, `a_completed_run_has_every_firing_settled` and `the_status_worked_out_again_is_the_one_stored`. L10's second half is held over a run that completes in its start and one that completes on its wait's timer, by `the_end_of_a_run_that_completes_settles_no_firing`.
- **A behaviour of the engine that kinegraph replaces is ported as [the porting guide](../../../docs/guide/porting.md) says:** from the pages, with each difference named. Held by a reader.
- **What keeps a start keeps the record that the machine's `record_at_start` gives:** numbered 1, the run's own fields alone, `pending`, with no edition and nothing open; the run's first step makes it `running`, numbered 2, and gives it its edition. Held by `a_start_writes_a_pending_record_and_its_first_step_a_running_one`; that the port's own driver numbers its record so, by `the_driver_numbers_its_record_from_the_start_s_write`.
- **Runs reads the server's clock through `Clock` alone:** `now` is its instant, and `until(at)` ends at or after `at`, never before it, and wakes the task that awaits it; no code of runs calls `std::time::Instant::now` or `std::thread::sleep`; outside its tests, runs reads `std::time::SystemTime::now` once, in `wall` of `infrastructure/runs-clock`, the server's clock, and the clock's own test reads it too, to judge that clock. Held by the clock's suite, which a clock that the test moves passes and each clock planted with a fault breaks, and what a move of that clock wakes, each by the tests in `crates/contexts/runs/ports/runner/tests/runner/clock.rs`; that each call of the three is marked where it is made, by the workspace's setting `disallowed-methods` in `clippy.toml`; and that `wall` is the one read outside the tests, by a reader. Any other read of a clock by runs' own code, std's `elapsed` and tokio's `time` among them, is held by a reader. The machine's `jsonata` reads a clock beneath it, as each evaluation starts, and the machine's manifest says why no value shows it.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- [`processes/runner-local`](processes/runner-local/AGENTS.md): the local runner.
- [`api/run-calls`](api/run-calls/AGENTS.md): `start` and `read` as calls.
- [`api/worker-calls`](api/worker-calls/AGENTS.md): `take`, `beat` and `settle` as calls.
- [`application/starting`](application/starting/AGENTS.md): what runs' calls `start` and `read` ask, a start judged and kept and a record read, held where the caller waits; the map of checked graphs that a start reads, and the waiters of held `read`s.
- [`ports/kept-runs`](ports/kept-runs/AGENTS.md): the port by which runs keeps the runs of each space, and the suite that each adapter passes.
- [`ports/kept-live-runs`](ports/kept-live-runs/AGENTS.md): the port by which the local runner keeps what a live run goes on from, and the suite that each adapter of it and of `ports/kept-runs` passes.
- [`infrastructure/runs-clock`](infrastructure/runs-clock/AGENTS.md): the server's clock, `SystemClock`, the adapter of `Clock` read from the system's time, whose wait reads it again at least each 60 seconds.
- [`infrastructure/runs-sqlite`](infrastructure/runs-sqlite/AGENTS.md): runs' tables in SQLite, the move that makes them, and the adapter of `ports/kept-runs` and of `ports/kept-live-runs`, with the rules of its own hub.
- `domain/machine`: the machine's pure core: how a start is judged before it becomes a `started` (starts §2); `apply`, the step (machine §1, §5.1, §5.2, §5.3, §5.5, §5.10), an effect's attempts among it; `settled`, which judges a worker's settlement as the step does, before a runner records it; the values that a run reads and its output (document §4, §6); what a node's join comes to, the state of an edge, and how a firing's phase moves (foundations §2.2, §2.3); the keys that it makes (machine §4); and a run's record, written as its start is kept, worked out after each step, and given by a hand-out the attempt's instant and its worker, where it has one (record §1, §2). Its rules are [its own hub](domain/machine/AGENTS.md)'s.
- `ports/runner`: what runs asks of a runner, `Runner`, which a runner of `processes` implements; and the suite that each runner's tests run (foundations §3, L13; a reader holds that each runner's do), the rehearsal's and the local runner's, over the fixture `cases/`. Beside them `Clock`, through which runs reads the server's clock and waits on it: a port, since it gives runs' `Instant` and something outside implements it; its suite, `clock::suite`; and, in its tests, `moved.rs`, a clock that the test moves, which a test of what takes a `Clock` includes by its path.

## Language

Owns the words that [its page](../../../docs/spec/runs.md) lists, each as the page that it names defines it.

Reads from below, in graphs' sense: **node**, **edge**, **port**, **join** and **guard**. The layer `ports` and its traits are the code's sense of port (contexts §3).

What it never says, and what it says at a boundary instead, are its page's.

## Commands

```sh
cargo test --package kinegraph-machine  # the checks of the machine's core and its step
cargo test --package kinegraph-runner  # the runners' suite, over the machine's own steps, and the clock's
```
