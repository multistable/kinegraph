`crates/contexts/runs/processes/runner-local/` is the local runner, as local §2, §3, §4 and §6 say, and §7's second paragraph of a run whose step cannot be made: one task that carries out every run of one server with its store, over `ports/kept-runs` and `ports/kept-live-runs`, releases' `ports/kept-deployments` and `ports/runner`'s `Clock`, and the `LocalRunner`, which implements `Runner`, through which a start is carried out and a worker's `take` and `settle` are answered. It settles no attempt as failed of itself: an attempt that is handed out stays handed out until a worker settles it, and one that no worker takes stays ready. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **The task alone writes what the runner writes, one thing of its queue at a time, each awaited whole, and gives the thread back to the runtime after each:** a step of one run, a firing of the timers whose instant came, a `take` or a `settle`. A run is in the queue once, goes on one step at a time in the order of its occurrences' numbers, and goes to the back of the queue after each step, so that two runs go on in turn. Held by `two_runs_whose_occurrences_come_at_once_go_on_in_turn`, `a_run_carried_out_again_is_stepped_once_for_each_occurrence` and `the_task_gives_the_thread_back_after_each_thing_that_it_does`; by the runners' suite, `the_local_runner_passes_the_runners_suite`; and by `a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice` (J1, J2), which drives each of that suite's five cases with the server ended by force at each write, before the store keeps it and after, but after a kept hand-out, whose attempt no worker then holds.
- **The task holds as many as `RUNS_HELD` runs in memory, and reads a run that it does not hold back from the store:** a hand-out reads the run's record alone, and a step its record, its occurrences and its revision's graph, through the map of checked graphs. Held by `the_task_goes_on_with_more_runs_than_it_holds`.
- **What the store answers, and a step that cannot be made, are answered as the crate's head says:** a step refused as not the next or as made from another record is made again from what the store holds; one refused because the run ended drops the run; a hand-out refused is left out of the reply, and a `take` of which none is handed out because the store did not serve is answered unavailable; what the store does not serve is tried again when the task next wakes, at most `TRIED_AGAIN` later; and a run whose step cannot be made (local §7) is set aside, takes no place in a `take`, and is said once at `error`. Held by `a_step_refused_as_behind_the_store_is_made_again_from_it`, `a_step_refused_as_ended_drops_the_run`, `a_hand_out_that_the_store_refuses_is_left_out_of_the_reply`, `a_call_that_the_store_does_not_serve_is_made_again_at_most_a_minute_later`, `a_run_whose_step_cannot_be_made_is_set_aside_until_a_server_starts`, `a_run_set_aside_takes_no_place_in_a_take`, `a_run_that_a_take_sets_aside_takes_no_place_in_it`, `a_settle_that_the_store_does_not_serve_is_unavailable` and `a_take_that_the_store_does_not_serve_is_unavailable`.
- **Change this file in the change that adds a rule of the runner's own.**

## Language

- **idle**, of the task: its queue is empty, it does nothing, and nothing that it waits for has come. `LocalRunner::idle` ends then, with the instant at which the task next wakes of itself.
- **set aside**, of a run: the task makes no step of it and hands out no attempt of it until a server starts (local §7).

## Commands

```sh
cargo test --package kinegraph-runner-local  # the local runner over runs' tables in SQLite, in memory, with the server ended at each write
```
