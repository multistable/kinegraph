`crates/contexts/rehearsals/` is the context rehearsals: what would happen, if a scenario's graph ran on the machine with stand-ins for the work of its nodes, with what arrives at stated times and with a clock that it holds. Its page is [`docs/spec/rehearsals.md`](../../../docs/spec/rehearsals.md), and its file's is [`docs/spec/scenario.md`](../../../docs/spec/scenario.md). The hubs above it hold for it too.

## Rules

- **rehearsals uses runs, releases, graphs and access, and no context above it; intake is a stranger to it.** Held by the check `map`.
- **A rehearsal reads no clock, draws nothing at random and opens no connection:** `domain/rehearsal` is handed the texts that it reads, a scenario's, its document's and its project's lock file's, and takes only the dependencies that its manifest names, each with what it is for. Held by a reader.
- **A scenario is held to scenario §6's five items in their order, and its refusal says what the first that it does not meet finds:** of item 1 the check's findings of the file (held by `a_file_from_which_no_value_can_be_read_is_refused_with_the_check_s_findings`), or the one violation that describes the scenario as a value (`a_scenario_that_does_not_pass_its_schema_is_refused_with_its_first_violation`); of item 2 that its document cannot be read (`a_document_that_cannot_be_read_is_refused_at_document`), or the check's findings of it beside the lock file (`a_document_or_a_lock_file_that_the_check_refuses_is_refused_with_its_findings`); of items 3 to 5, read together, each thing, in the order of the scenario's fields (`items_three_to_five_say_each_thing_in_the_order_of_the_scenario_s_fields`, and `an_expectation_names_a_node_a_port_and_an_edge_that_the_document_has` for tokens before receipts), a list's entries in its order (`an_effect_s_error_is_of_a_type_that_its_attempt_can_fail_with`, for a stand-in's attempts) and stand-ins by their nodes' ids compared byte by byte (`items_three_to_five_say_each_thing_in_the_order_of_the_scenario_s_fields` and `a_stand_in_is_for_a_node_that_takes_one_in_its_shape`).
- **A scenario's value is held to its published schema, `output::scenario_schema`, before its type reads it, so an author is never told what the type's reading says:** a value that the schema takes and the type does not read is a fault of the program's own (`NotRead::Fault`). The reader judges one thing that the schema cannot state, an `at` that names no instant (a day that the calendar lacks, an hour past 23, a minute or a second past 59), as `malformed`. The schema asked first is held by `a_scenario_that_does_not_pass_its_schema_is_refused_with_its_first_violation`, and the calendar by `a_day_that_the_calendar_lacks_is_malformed_at_at`; the fault, which no input is known to reach, by a reader. A second fault (`Fault::NotMade`) is a stand-in's `error` that the engine makes, whose details the machine's judge passes and the format's refuses; no input is known to reach it either. Held by `the_machine_and_a_made_failure_agree_on_its_details`, and that the reader asks the machine first by `an_effect_s_error_is_refused_with_the_machine_s_violation_of_its_details`.
- **An event or a payload written `null` is the null, and one left out is none** (types §2.6). Held by `an_event_or_a_payload_written_null_is_held_as_the_null`, and in the formats by `a_value_written_null_is_the_null_and_one_left_out_is_none`.
- **A stand-in's `error` is held to the error types that the published language says an attempt can fail with, and its details by the machine, as a run's are; and one that settles as a failure that the engine made to what its type's row says of another attempt, by `runs::Made::new`:** the reader judges none of the three again, and reads the row's word only to write the violation of a refusal that `Made::new` made. Held by `an_effect_s_error_is_of_a_type_that_its_attempt_can_fail_with`, `an_effect_s_error_is_refused_with_the_machine_s_violation_of_its_details`, `an_error_that_the_engine_makes_says_of_another_attempt_what_its_row_says` and `an_error_that_a_worker_gives_says_either_of_another_attempt`.
- **Nothing is refused for what this build does not carry out:** that is the rehearsal's to answer, once and whole. Held by a reader. Two exceptions are a checked graph's to decide: the check refuses a message edge, so every expected receipt is `unknown_edge` until it checks one; and it refuses a kind that states `connection`, so every `connection.not_found` is `error_refused`. The first is held by `an_expectation_names_a_node_a_port_and_an_edge_that_the_document_has`, and the second by `an_effect_s_error_is_of_a_type_that_its_attempt_can_fail_with`.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `domain/rehearsal`: a rehearsal's pure core. So far, the reader of a scenario (scenario §1, §6): `read`, which reads a scenario's file (item 1), and `fit`, which holds it to its document's checked graph (items 2 to 5) and gives the trigger that its run starts from.

## Language

Owns the words that [its page](../../../docs/spec/rehearsals.md) lists, and those that [the scenario page](../../../docs/spec/scenario.md) §8 defines, each as its page defines it.

What it reads from below, what it never says, and what it says instead, are its page's.

## Commands

```sh
cargo test --package kinegraph-rehearsal  # the reader of a scenario, item by item
```
