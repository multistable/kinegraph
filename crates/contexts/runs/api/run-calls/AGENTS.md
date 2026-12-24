`crates/contexts/runs/api/run-calls/` is runs' calls `start` and `read` as a server is asked them (API §6, §7.1): a body read and the use case's answer replied. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A body is held to its call's published schema by the one validator before its type reads it, in one place:** what the schema refuses is `malformed` with the first violation; a label's text past a value's bound, which it cannot state, is judged by `Labels`. Held by `every_body_that_a_reader_refuses_is_malformed_at_its_place`, `a_body_at_each_bound_is_read` and `of_two_texts_past_the_bound_the_first_name_is_refused`.
- **What a use case gives is replied as API §4 says:** a reply as JSON, `read`'s as its bytes; `start_refused`, `not_found`, `unavailable` and `internal_error`. Held by `a_start_is_replied_to_with_its_verdict_and_its_run`, `a_start_that_its_judging_refuses_is_start_refused`, `a_port_s_fault_replies_to_the_start_as_unavailable_or_internal_error`, `a_read_is_replied_to_with_the_bytes_that_the_use_case_writes` and `a_run_not_in_the_space_is_not_found_and_a_fault_unavailable_or_internal_error`.
- **A `read` that waits holds a place of `Holds` until it is answered or dropped,** and finds none free as `unavailable` with `Retry-After: 15`, nothing done. Held by `a_read_that_waits_holds_a_place_until_it_is_answered_or_dropped` and `a_read_that_waits_for_nothing_takes_no_place`.
- **Change this file in the change that adds a call, or a rule of its own.**
