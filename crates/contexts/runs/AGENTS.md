`crates/contexts/runs/` is the context runs: what happens when a graph runs. Its page is [`docs/spec/runs.md`](../../../docs/spec/runs.md), and its machine's [`docs/spec/machine.md`](../../../docs/spec/machine.md). The hubs above it hold for it too.

## Rules

- **runs uses releases, graphs and access, and no context above it.** Held by the check `map`.
- **The machine reads no clock, draws nothing at random and opens no connection** (law L1): `domain/machine` takes only the dependencies that its manifest names, each with what it is for. Held by a reader.
- **A join answers by the table of foundations §2.2, from the state of each in-edge alone, and every combination of states has an answer** (law L8). The table is one match over the six joins. Held by `every_join_answers_every_combination_of_up_to_four_in_edges`.
- **An edge has a state only once the firing that it reads has settled, and a join waits until each of its in-edges has one:** an in-edge whose firing has not settled is never read as not taken. Held by `an_edge_has_no_state_while_its_firing_has_not_settled` and `a_join_waits_while_an_in_edge_has_no_state`.
- **An edge's state is read from the firing and the port that it leaves,** as foundations §2.2 says. Held by `an_edge_reads_a_settled_firing_by_the_port_that_it_leaves`.
- **A guard that cannot be evaluated fails what it guards,** and is never read as false: an edge's guard fails the edge's target. A guard is read only where the edge would be taken were it to hold. Held by `a_guard_that_cannot_be_evaluated_fails_the_edge_s_target`.
- **A firing's phase moves only forward:** from pending, through running or not, to one settled phase, which never changes (law L3). Held by `five_phases_are_settled`, `a_phase_moves_only_forward` and `a_firing_settles_once_whatever_it_is_asked_to_move_to`.
- **A behaviour of the engine that kinegraph replaces is ported as [the porting guide](../../../docs/guide/porting.md) says:** from the pages, with each difference named. Held by a reader.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `domain/machine`: the machine's pure core: what a node's join comes to, the state of an edge, and the phase of a firing (foundations §2.2, §2.3).

## Language

Owns the words that [its page](../../../docs/spec/runs.md) lists, each as the page that it names defines it. In the code, `EdgeState` is an edge's state.

Reads from below, in graphs' sense: **node**, **edge**, **port**, **join** and **guard**.

What it never says, and what it says at a boundary instead, are its page's.

## Commands

```sh
cargo test --package kinegraph-machine  # the checks of the machine's core
```
