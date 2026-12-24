`crates/contexts/runs/` is the context runs: what happens when a graph runs. Its page is [`docs/spec/runs.md`](../../../docs/spec/runs.md), and its machine's [`docs/spec/machine.md`](../../../docs/spec/machine.md). The hubs above it hold for it too.

## Rules

- **runs uses releases, graphs and access, and no context above it.** Held by the check `map`.
- **The machine reads no clock, draws nothing at random and opens no connection** (law L1): `domain/machine` takes only the dependencies that its manifest names, each with what it is for. Held by a reader.
- **`apply` is the one step of machine §1, and what this build does not carry out is refused once, at a run's start, and whole:** a node's or an edge's guard, a wait's length that is an expression, a `value_schema`, an effect's `exhausted: hold`, and an expression that reads by its keys what this build does not give, each named in `NotCarriedOut` by its place, an expression or a predicate's subject in a switch's guard by its position (held by nothing: no checked graph reaches it), before any state exists; the step never reads one as something else. The set of graphs refused is a limit of the build and only shrinks. Held by `a_start_is_refused_with_each_thing_that_this_build_does_not_carry_out`, `a_configuration_s_object_or_list_is_worked_out_at_each_position_inside_it`, `a_refusal_names_each_thing_in_one_sentence` and `an_effect_is_refused_where_this_build_does_not_carry_it_out`. Of the reads, the check refuses every one but a secret's, whole, in an effect's configuration, so a checked graph brings none of the others to the machine: a mapping's, a transform's value's, the output's and a switch's guard's; the check's tests hold that, `a_node_s_expression_reads_only_what_its_node_may_read`, `a_switch_s_guard_reads_only_what_its_node_may_read`, `the_output_reads_the_input_and_the_nodes_alone` and `a_trigger_s_mapping_reads_event_alone`.
- **The machine reads a value by the form that the check gave it** (`check::Formed`), each expression parsed: it neither looks for `$expr` nor parses a text. Held by a reader.
- **A quiet run ends with the first status of foundations §2.3's list that applies, worked out by `ending` from the state that the step ends it from,** and the step asks `finish`: stalled, `run.unanswered_failure`, `run.no_output`, or completed with the output worked out. A run that does not complete settles what is left: a pending firing as skipped, a running one as failed with `run.ended`. Held by `a_quiet_run_with_a_pending_firing_fails_as_stalled_naming_its_nodes_in_order`, `a_quiet_run_with_every_firing_settled_completes`, `an_expression_that_fails_fails_its_firing`, `an_output_that_cannot_be_worked_out_fails_the_run`, `an_end_that_does_not_complete_settles_what_is_left` and `the_status_worked_out_again_is_the_one_stored`.
- **A step holds laws L1 to L4 and L9 to L11 over generated documents of transforms, switches under each mode, with a default port and with none, waits and effects,** each open timer's and job's firing running among them: `the_same_arguments_give_the_same_step`, `applying_the_occurrences_again_gives_the_state`, `the_log_only_grows_and_no_phase_moves_back`, `a_duplicate_changes_nothing`, `a_run_that_is_not_final_has_a_timer_or_a_job_open`, `a_completed_run_has_every_firing_settled` and `the_status_worked_out_again_is_the_one_stored`. L10's second half is held over a run that completes in its start and one that completes on its wait's timer, by `the_end_of_a_run_that_completes_settles_no_firing`.
- **A behaviour of the engine that kinegraph replaces is ported as [the porting guide](../../../docs/guide/porting.md) says:** from the pages, with each difference named. Held by a reader.
- **What keeps a start keeps the record that the machine's `record_at_start` gives:** numbered 1, the run's own fields alone, `pending`, with no edition and nothing open; the run's first step makes it `running`, numbered 2, and gives it its edition. Held by `a_start_writes_a_pending_record_and_its_first_step_a_running_one`; that the port's own driver numbers its record so, by `the_driver_numbers_its_record_from_the_start_s_write`.
- **What keeps the runs judges nothing:** a record is kept as the texts of its parts and read back byte for byte, a write is ordered, and a start is kept all of it or none of it. Held by the port's suite, which each adapter passes, and by `an_adapter_that_keeps_to_the_port_passes` and `an_adapter_with_a_fault_breaks_its_clause` over the adapter of the port's tests.
- **What keeps a live run keeps a step, or a hand-out, whole only while the record's number is the one that its write was made from, and nothing of it otherwise;** the write is the next after that number by its type, a run's occurrences are numbered in the order recorded, from 2 after the start's `started`, and a run that ended keeps nothing that it went on from. Held by the port's suite, which each adapter passes, and by `an_adapter_that_keeps_to_the_port_passes_both_suites` and `an_adapter_with_a_fault_breaks_its_clause` over the adapter of the port's tests.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `ports/kept-runs`: the port by which runs keeps the runs of each space, a start with its key and a run's record as the texts of its parts, written in order; the suite that each adapter passes, which `crates/utils/at-once` runs with no runtime; and, in its tests, `keeping.rs`, an adapter in memory that the tests of its callers include by its path.
- `ports/kept-live-runs`: the port by which the local runner keeps what a live run goes on from, its occurrences, its open attempts and its timers, and writes the run's record with each step and each hand-out; and the suite that each adapter of it and of `ports/kept-runs` passes, which walks the runners' fixture by the machine's own steps.
- `domain/machine`: the machine's pure core: how a start is judged before it becomes a `started` (starts §2); `apply`, the step (machine §1, §5.1, §5.2, §5.3, §5.5, §5.10), an effect's attempts among it; the values that a run reads and its output (document §4, §6); what a node's join comes to, the state of an edge, and how a firing's phase moves (foundations §2.2, §2.3); the keys that it makes (machine §4); and a run's record, written as its start is kept and worked out after each step (record §1, §2). Its rules are [its own hub](domain/machine/AGENTS.md)'s.
- `ports/runner`: what runs asks of a runner, `Runner`, which a runner of `processes` implements; and the suite that each runner's tests run (foundations §3, L13; a reader holds that each runner's do), so far the rehearsal's, over the documents and the manifest of `cases/`.

## Language

Owns the words that [its page](../../../docs/spec/runs.md) lists, each as the page that it names defines it.

Reads from below, in graphs' sense: **node**, **edge**, **port**, **join** and **guard**. The layer `ports` and its traits are the code's sense of port (contexts §3).

What it never says, and what it says at a boundary instead, are its page's.

## Commands

```sh
cargo test --package kinegraph-machine  # the checks of the machine's core and its step
cargo test --package kinegraph-kept-runs  # the port's suite, against an adapter that keeps to it and each fault
cargo test --package kinegraph-kept-live-runs  # the live runs' port: its writes, and its suite against an adapter of both ports and each fault
cargo test --package kinegraph-runner  # the runners' suite, over the machine's own steps
```
