`crates/contexts/runs/` is the context runs: what happens when a graph runs. Its page is [`docs/spec/runs.md`](../../../docs/spec/runs.md), and its machine's [`docs/spec/machine.md`](../../../docs/spec/machine.md). The hubs above it hold for it too.

## Rules

- **runs uses releases, graphs and access, and no context above it.** Held by the check `map`.
- **The machine reads no clock, draws nothing at random and opens no connection** (law L1): `domain/machine` takes only the dependencies that its manifest names, each with what it is for. Held by a reader.
- **A join judges by the table of foundations §2.2, from the state of each in-edge alone, and every combination of states has a judgment** (law L8). The table is one match over the six joins. Held by `each_join_judges_the_rows_written_out_from_the_page` and `every_join_judges_every_combination_of_up_to_four_in_edges`.
- **An edge that reads a firing has a state only once that firing has settled, and a join waits until each of its in-edges has one:** an in-edge whose firing has not settled is never read as not taken. Held by `an_edge_has_no_state_while_its_firing_has_not_settled` and `a_join_waits_while_an_in_edge_has_no_state`.
- **`edge_state` reads the state of an edge that reads a firing,** from that firing's phase and the port that the edge leaves, as foundations §2.2 says. An edge that reads a token, or nothing (foundations §2.1), is not read by `edge_state`. Held by `an_edge_reads_a_settled_firing_by_the_port_that_it_leaves`.
- **A guard that cannot be evaluated is never read as false:** `edge_state` hands its failure back. A guard is read only where the edge would be taken were it to hold. Held by `a_guard_that_cannot_be_evaluated_is_handed_back_where_it_is_read`.
- **A firing's phase moves only forward:** from pending, through running or not, to one settled phase, which never changes (law L3). A running firing never settles as `skipped` or `upstream_failed`, each of which says that no work was asked for. `move_phase` is the one move: every move of a phase that a step makes goes through it, by `advance`, which leaves a firing where it is where the move is not forward; the start makes firings and moves none. Held by `a_phase_moves_only_forward`, `a_firing_settles_once_whatever_it_is_asked_to_move_to` and `a_firing_moves_only_where_its_phase_goes_forward`. The seven phases, and which five are settled, are formats' runs' `Phase`, held there by `all_holds_every_phase_in_the_order_of_the_page` and `five_phases_are_settled`.
- **A key is the canonical form of the list of its parts, in the order of machine §4's table, and a key or a tag among its parts stands as the list of its own parts:** `root_tag`, `job_key`, `attempt_key`, `timer_key` and `finish_key`, each written through `canonical`'s `list`, `text` and `whole`, so the machine writes no bracket and no comma of its own. A key is canonical where the tag that it nests is, and the machine writes every tag. The keys' texts are held by `each_key_is_written_as_the_list_of_its_parts`, `a_timer_s_key_is_the_canonical_form_of_its_parts` and `a_run_s_id_of_any_characters_is_written_in_its_canonical_form`; that the machine writes no bracket or comma of its own, and every tag, by a reader.
- **`apply` is the one step of machine §1, and what this build does not carry out is refused once, at a run's start, and whole:** a guard, an expression, a `value_schema` and a node of a kind that it does not fire, each named by its place in `NotCarriedOut`, a node by its kind as the document writes it, before any state exists; the step never reads one as something else. The set is a limit of the build and only shrinks. Held by `a_start_is_refused_with_each_thing_that_this_build_does_not_carry_out` and `a_refusal_names_each_thing_in_one_sentence`.
- **A run's start gives every node of the root region that has a firing its firing under the root tag, by its shape:** the named trigger succeeds and emits on `main` an object of two keys, `event`, the event as it was delivered, and `matched_at`, the step's `now` (document §5), the other triggers are skipped, and every other is pending until its join answers. Held by `a_start_fires_its_trigger_and_skips_the_others`.
- **A wait fires by setting its timer, and settles on its `timer_fired`:** the step that fires it opens the timer, set to `now` and its `duration_seconds` later, and asks `set_timer`; the step that takes the timer's `timer_fired` closes it, takes its key, settles the wait as succeeded and emits `{resumed_at, waited_seconds}` on `main` (kinds §4). Held by `a_wait_sets_its_timer_and_holds_the_run_open`, `a_wait_s_timer_settles_it_and_emits_when_it_resumed_and_how_long_it_waited` and `a_wait_that_fires_in_a_timer_s_step_sets_its_timer_from_that_step_s_now`.
- **An occurrence that names nothing open in the run changes nothing and records no taken id, and one whose id was taken changes nothing** (machine §5.5, law L4). Held by `an_occurrence_that_names_nothing_open_changes_nothing`, `a_timer_that_fires_for_a_closed_firing_changes_nothing` and `a_duplicate_changes_nothing`.
- **A step's commands come in machine §6's order:** the firings that it starts under the root tag in the order of the document's nodes, whichever pass made each ready, and `finish` last. Held by `waits_set_their_timers_in_the_document_s_order` and `the_status_worked_out_again_is_the_one_stored`.
- **A quiet run ends with the first status of foundations §2.3's list that applies, worked out by `ending` from the state that the step ends it from,** and the step asks `finish`. A run that does not complete settles what is left: a pending firing as skipped, a running one as failed with `run.ended`. Held by `a_quiet_run_with_a_pending_firing_fails_as_stalled_naming_its_nodes_in_order`, `a_quiet_run_with_every_firing_settled_completes`, `an_end_that_does_not_complete_settles_what_is_left` and `the_status_worked_out_again_is_the_one_stored`.
- **A step holds laws L1 to L4, L9 and L10 over generated documents,** each open timer's firing running among them: `the_same_arguments_give_the_same_step`, `applying_the_occurrences_again_gives_the_state`, `the_log_only_grows_and_no_phase_moves_back`, `a_duplicate_changes_nothing`, `a_run_that_is_not_final_has_a_timer_open` and `a_completed_run_has_every_firing_settled`. L10's second half is held over a run that completes in its start and one that completes on its wait's timer, by `the_end_of_a_run_that_completes_settles_no_firing`.
- **A behaviour of the engine that kinegraph replaces is ported as [the porting guide](../../../docs/guide/porting.md) says:** from the pages, with each difference named. Held by a reader.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `domain/machine`: the machine's pure core: `apply`, the step (machine §1, §5.1, §5.2, §5.5, §5.10); what a node's join comes to, the state of an edge, and how a firing's phase moves (foundations §2.2, §2.3); and the keys that it makes (machine §4).

## Language

Owns the words that [its page](../../../docs/spec/runs.md) lists, each as the page that it names defines it. In the code, `EdgeState` is an edge's state, and a `Judgment` is what a join comes to, which law L8 calls its answer: "answer" is what a person gives.

Reads from below, in graphs' sense: **node**, **edge**, **port**, **join** and **guard**.

What it never says, and what it says at a boundary instead, are its page's.

## Commands

```sh
cargo test --package kinegraph-machine  # the checks of the machine's core and its step
```
