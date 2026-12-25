`crates/sdk/sdk/src/worker/` is the library's worker, with `src/worker.rs` above it: what carries a program's kinds, gives their lock file and serves them, the parts that it serves with, and its tests. [`crates/sdk/AGENTS.md`](../../../AGENTS.md) and the hubs above it hold for it too.

## Rules

- **A worker serves as the Python package's `worker` serves,** by twin tests of the same names, `crates/sdk/sdk/src/worker/tests/` and `crates/sdk/sdk/tests/sdk/worker.rs` against `python/kinegraph/tests/worker/`. A `take` refused for good, a reply to `take` refused whole, and a job not in form end the worker: it stops taking, drops the work that it holds, settles nothing and gives the refusal. What a `beat` or a `settle` meets ends its attempt alone, never the worker. The head of `crates/sdk/sdk/src/worker.rs` says the ways in which the two differ, each for its reason. Held by the twin tests.
- **A verdict of `beat` that the worker does not know ends the work as `stop` does; one of `settle` does nothing more, as `accepted` does; and so does a `beat` or a `settle` refused for good or whose reply is not read, as a reply whose verdict is known and that is not in that verdict's form is, and one whose `verdict` is no text.** Held by the twin tests `an_attempt_that_its_beat_ends_is_cancelled_and_holds_its_slot_until_its_work_ends`, `a_settlement_answered_with_a_later_verdict_ends_nothing_more_and_the_worker_goes_on`, `a_settlement_answered_violated_with_no_violation_ends_nothing_but_its_attempt`, `a_beat_answered_with_no_text_cancels_the_work_and_the_worker_goes_on`, `a_beat_refused_as_a_fault_of_the_servers_leaves_the_other_attempt_to_settle`, `a_settlement_refused_as_a_fault_of_the_servers_leaves_the_other_attempt_to_settle` and `a_beat_refused_for_good_after_the_work_ended_settles_nothing_and_says_so`, and a settlement whose `verdict` is no text by Rust's `a_settlement_answered_with_no_text_ends_nothing_more_and_the_worker_goes_on` and Python's `test_the_reader_of_a_reply_and_its_definition_agree_on_every_row`.
- **Change this file in the change that adds a rule of the worker's, or a word.**

## Language

Owns:

- **not carried**: said of a worker that gives no lock file, since a kind that it carries is not an effect or it carries two of one kind and version; `NotCarried` says which.
- **not run**: said of a worker that ended otherwise than at its stop; `NotRun` says why.
- **not served**: said of a worker whose server refused a `take` in a way that asking again does not mend, or handed it a job not in form; `NotRun::NotServed` carries the refusal as a leaf says it. [`python/AGENTS.md`](../../../../../python/AGENTS.md) reads it.
- **slot**: room for one attempt that a worker holds at once, which counts as the laws of `crates/sdk/sdk/src/worker.rs` say; `max_jobs` is how many a worker has. Not graphs' slot, a path in a template, nor conformance's, what asks one call's cases. [`python/AGENTS.md`](../../../../../python/AGENTS.md) reads it.
