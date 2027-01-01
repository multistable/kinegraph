# The kept histories

Each file holds the history of one run's program, `kinegraph.run`, as Temporal kept it, of an invented workflow about a shop. `every_kept_history_is_gone_on_from`, in [`src/program/tests.rs`](../src/program/tests.rs), goes on from each with no server, as a worker does that takes a program up from its history. Where the program asks Temporal for anything else than a history holds, or in another order, the test names its file: a server of that build carries no live run of such a history on ([law E1](../../../../../../docs/spec/temporal.md#11-laws)).

Temporal's library compares the kind of each command, the id and the type of an activity and of a program that is started, and a timer by its number alone. So a history is kept for what is asked and in which order, and not for what its values are.

## What each holds

The test reads this list beside the folder, and names a file that one of the two holds and the other does not.

- `no_message.json`: a wait of 5 seconds, two mounted processes, and a receive that is handed nothing. The wait's timer ended and the first process emitted in one task, which a second worker took from the history; a third took the emission of the second process, by which the run ended.
- `wait_and_retry.json`: a wait of 6 seconds, and beside it a job whose first attempt failed and whose second, after a wait of a second, gave its result. The run did nothing else until the timer of its wait ended.
- `two_jobs.json`: two jobs that one step asked for, `deposit` and then `fee`. `fee` ended first.
- `mounted_processes.json`: two mounted processes. `pair` emitted twice and said that it ended: it closed by its first emission, at which its program was asked to be cancelled, and the other two signals changed nothing. `late` said nothing: at its deadline, after 4 seconds, its attempt timed out and its program was asked to be cancelled, by which the run ended.
- `messages.json`: a wait of 3 seconds, which kept the run open, and a receive with a job after it, and a transform after the job. Three messages came, each in a task of its own: one that was admitted, whose job and transform followed; the same one again, a duplicate; and one that the receive's schema refused.
- `failed_run.json`: a job whose first attempt failed with a failure that allows no other, and for which nothing answers, and a wait of 2 seconds, open as it failed. The run failed once the timer of the wait ended.

## What a file holds

- `document` and `manifests`: the texts of the run's revision, and `revision`, its digest;
- `history`: `{"events": [...]}`, the events of the program.

None holds what Temporal kept of who carried the program: the names of its clients and workers, the ids of their requests and the workers' build.

## How one is recorded

By a test of this crate's `tests/runner-temporal`, written for it and not kept, on the build whose history is wanted. It carries the run as the other tests do, reads the events of the program with the rig's `history`, and writes them with serde beside the document, the manifests and the digest, each member that is null left out. Each `identity` and each `request_id` is then emptied and each `worker_version` left out, and every other text is read for a name of the machine, of its user or of a path. The file goes here, with its line in the list above, and no code.
