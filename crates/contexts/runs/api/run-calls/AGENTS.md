`crates/contexts/runs/api/run-calls/` is runs' calls `start` and `read` as a server is asked them (API §6, §7.1): a body read and the use case's answer replied. [The runs hub](../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A body is held to its call's published schema by the one validator before its type reads it, in one place:** what the schema refuses is `malformed` with the first violation; a label's text past a value's bound, which it cannot state, is judged by `Labels`. Held by `every_body_that_a_reader_refuses_is_malformed_at_its_place`, `a_body_at_each_bound_is_read` and `of_two_texts_past_the_bound_the_first_name_is_refused`.
- **What a use case gives is replied as API §4 says:** a reply as JSON, `read`'s as its bytes; `start_refused`, `not_found`, `unavailable` and `internal_error`. Held by the tests of `starts.rs` and `reads.rs`.
- **A `read` that waits holds a place of `Holds` until it is answered or dropped,** and finds none free as `unavailable` with `Retry-After: 15`, nothing done. Held by `a_read_that_waits_holds_a_place_until_it_is_answered_or_dropped` and `a_read_that_waits_for_nothing_takes_no_place`.
- **Change this file in the change that adds a call, or a rule of its own.**
