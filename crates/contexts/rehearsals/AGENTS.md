`crates/contexts/rehearsals/` is the context rehearsals: what would happen, if a scenario's graph ran on the machine with stand-ins for the world outside and a clock that it holds. Its page is [`docs/spec/rehearsals.md`](../../../docs/spec/rehearsals.md), and its file's is [`docs/spec/scenario.md`](../../../docs/spec/scenario.md). The hubs above it hold for it too.

## Rules

- **rehearsals uses runs, releases, graphs and access, and no context above it; intake is a stranger to it.** Held by the check `map`.
- **A rehearsal reads no clock, draws nothing at random and opens no connection:** `domain/rehearsal` is handed the texts that it reads, a scenario's, its document's and its project's lock file's, and takes only the dependencies that its manifest names, each with what it is for. Held by a reader.
- **A scenario is held to scenario §6's five items in their order, and its refusal says what the first that it does not meet finds:** of item 1 the check's findings of the file, or the one violation that describes the scenario as a value; of item 2 that its document cannot be read, or the check's findings of it beside the lock file; of items 3 to 5, read together, each thing, in the order of the scenario's fields, a list's entries in its order and stand-ins by their nodes' ids compared byte by byte. Held by `a_file_from_which_no_value_can_be_read_is_refused_with_the_check_s_findings`, `a_scenario_that_does_not_pass_its_schema_is_refused_with_its_first_violation`, `a_document_that_cannot_be_read_is_refused_at_document`, `a_document_or_a_lock_file_that_the_check_refuses_is_refused_with_its_findings` and `items_three_to_five_say_each_thing_in_the_order_of_the_scenario_s_fields`.
- **A scenario's value is held to its published schema, `output::scenario_schema`, before its type reads it, so an author is never told what the type's reading says:** a value that the schema takes and the type does not read is a fault of the program's own (`NotRead::Fault`). The reader judges one thing that the schema cannot state, a day that the calendar lacks at `at`, as `malformed`. Held by `the_formats_scenarios_and_the_page_s_example_are_read_as_they_are_written`, `a_day_that_the_calendar_lacks_is_malformed_at_at` and `a_wait_too_long_to_hold_is_a_fault_until_the_schema_states_a_maximum`.
- **An event or a payload written `null` is the null, and one left out is none** (types §2.6). Held by `an_event_or_a_payload_written_null_is_held_as_the_null`.
- **A stand-in's `error` is held to the error types that the published language says an attempt can fail with, and its details by the machine, as a run's are;** the reader states neither again. Held by `an_effect_s_error_is_of_a_type_that_its_attempt_can_fail_with` and `an_effect_s_error_is_refused_with_the_machine_s_violation_of_its_details`.
- **Nothing is refused for what this build does not carry out:** that is the rehearsal's to answer, once and whole. A receipt's edge is the one exception that a checked graph decides: the check refuses a message edge, so every expected receipt is `unknown_edge` until it checks one.
- **Change this file in the change that adds a crate to the context, or a rule of its own.**

## Map

- `domain/rehearsal`: a rehearsal's pure core. So far, the reader of a scenario (scenario §1, §6): `read`, which reads a scenario's file (item 1), and `fit`, which holds it to its document's checked graph (items 2 to 5) and gives the trigger that its run starts from.

## Language

Owns the words that [its page](../../../docs/spec/rehearsals.md) lists: **rehearsal**, **scenario**, **stand-in**, **held clock**, **expectation** and **difference**; and, as [the scenario page](../../../docs/spec/scenario.md) §8 defines them, **arrival** of a scenario, **due** and **pass** of a scenario.

Reads from below: runs' machine and its words, and the calls by which a run is steered; graphs' checked graphs, with the manifests of the kinds that they name; and releases' revision.

Never says what scenario §8 lists as never said: not stub, mock or fixture, but stand-in; not simulate, but rehearse; not virtual time or fake clock, but the held clock; not delivery of what a scenario sends, but arrival; not assertion, but expectation; and not failure of a scenario, but a difference, a refusal, or a rehearsal that stopped as `unanswered` or `refused`.

## Commands

```sh
cargo test --package kinegraph-rehearsal  # the reader of a scenario, item by item
```
