# The local runner

How one server carries its runs with its store and nothing else: what the store keeps of a live run, how each occurrence arrives and each command is carried out, how a worker's three calls are served, how a long run goes on, and what a server finds when it starts again. This page builds on [the machine](machine.md), whose commands a runner carries out; on [the worker protocol](worker.md), which says what a job's work is handed and gives back; and on [a run's record](record.md), which the runner writes. It uses their words and those of the [foundations](foundations.md). Its reader is whoever runs a server without Temporal, writes a worker for one, or writes the runner.

The [Temporal runner](temporal.md) carries runs for several servers at once. This runner is for one: a server in development, and a server in production that needs no second one.

## 1. One server, and its store

A server whose runner is local ([settings](settings.md) §2) keeps everything in its store. Every server's store keeps every revision, each start with its key, each run's record, and what releases, intake and access keep. Beside those, this runner's store holds for each live run:

| What | For what |
|---|---|
| the run's occurrences since its last snapshot, in the order in which they arrived, each with its instant | the run goes on from them (foundations, statement 3) |
| the run's last snapshot | the same |
| each attempt and each timer that is open | a worker is handed the one (§4), and the other fires when its instant comes (§2) |

**How far a run has got is the store's to say.** A server that starts again goes on from the store alone (§6).

**One server serves a store.** As it starts, a server whose runner is local asks its store for *sole use*, and has it for as long as it runs. A server does not start on a store of which another has sole use, and says so. Sole use is the store's own to keep: the store ends it when the server that had it is gone, however that server ended, so nobody clears it by hand. A server that finds, while it runs, that it has sole use no longer ends at once: another may have started.

**A store is one runner's.** The first server that serves a store writes its runner there. A server whose runner is the other does not start on that store, and says so, as it says of a store at a version that it does not serve (versions §3): the runs of the one runner are nothing that the other can go on from.

While the store cannot be reached, nothing is recorded and no step is made, and a request that needs the store is `unavailable` ([API](api.md) §4). No step is half done by then (§3). The same holds of whatever reads or writes runs while the server does not know whether a write of its runner was kept.

A store that is in memory is lost when its server stops, and its runs with it (settings §2). A server in production starts with no such store (settings §4).

## 2. How an occurrence arrives

An occurrence is first *recorded*, and then *taken*. To record it is to write it in the store with a number: a run's occurrences are numbered from 1, in the order in which the store wrote them. `now` is the server's clock as the occurrence is recorded, and it is written with it (machine §1). To take it is to make the machine's step for it (§3). A run's occurrences are taken one at a time, in the order of their numbers (foundations §2.4). Of what is due for a run at one instant, the runner records first that an attempt failed by a limit of its own (§4), then that a timer fired, and then what the server is sent. The steps of two runs wait for nothing of each other.

| Occurrence | What records it |
|---|---|
| `started` | the start, in the transaction that writes it (§3) |
| `attempt_settled` | a worker's `settle`; or the runner, for an attempt of the server's own work and for each attempt that the engine ends (§4) |
| `timer_fired` | the runner, once the server's clock has reached the timer's instant |
| `emitted` | the step of the called run that emitted (§3) |
| `called_run_ended` | the called run's last step; or the caller's own step, where the call's start was refused (§3) |
| `emitting_stopped` | the caller's step |
| `message` | the server, for a `message` that it is sent ([API](api.md) §7.1); or the step of the run whose message edge sent it |
| `answered`, `hold_answered` | the server, for an `answer` that it is sent |
| `stop_requested` | the server, for a `stop` that it is sent; or the caller's step |

An occurrence that arrives twice has one id, and the machine takes the first (L4), but for the two that take no id (machine §2). Nothing is recorded for a run that has ended: an occurrence would change nothing there (machine §5.10).

**What is recorded is taken.** An occurrence that the store holds for a live run is taken, however the server ends meanwhile (§6). The `started` of a start that the store kept while its answer to the server was lost is taken once a server next starts.

**What the server answers.** A `message` and an `answer` (API §7.1) are answered with what the machine made of them. The server records the occurrence, and answers once its step is made: with the message's verdict, or with whether the answer counted, and with the violation where a question's value did not pass (machine §5.6). For a run that has ended it answers as the API page says: `run_ended` for a message, and `not_open` for an answer. A `stop` waits for no step: the server records the occurrence, and answers with the status of the run's record.

## 3. A step is one transaction

The runner makes each step in one transaction of the store. In it, the runner marks the occurrence as taken, carries out every command of the step, in the machine's order (machine §6), and writes the run's record (record §1). Where the transaction does not end well, the store holds nothing of the step, and the occurrence is taken anew.

| Command | What the runner writes |
|---|---|
| `run` | the attempt, open, for a worker to be handed (§4). For the work of a mounted process it records the attempt's settlement instead, as failed with `attempt.no_runner`, written as a failure that the engine made (machine §2): no kind is mounted under this runner (manifest §1) |
| `cancel` | that the attempt has ended. A worker that has it is told `stop` at its next `beat` (worker §4) |
| `set_timer`, `cancel_timer` | the timer, with its instant; and its removal |
| `start_run` | the called run's start, which it judges as every start is judged (starts §2), with the called run's key (machine §4). Where the start is refused, it records `called_run_ended` for the caller, with why |
| `stop_run` | `stop_requested`, recorded for the called run |
| `send` | `message`, recorded for the called run |
| `emit_to_caller` | `emitted`, recorded for the caller |
| `stop_emitting` | `emitting_stopped`, recorded for the called run |
| `ask`, `withdraw` | nothing: the record's write for the step says that the approval is open, and then that it is not (record §2.6), and the window is a timer of the machine's |
| `finish` | the run's end (§5). Where the run was called, it records `called_run_ended` for the caller |

**A start is one transaction too.** The server judges a start (starts §2). In one transaction it finds that the start's key, where it has one, names no run, writes the start, records `started` for the new run, and writes the run's record as it stands before the first step, with the status `pending`, as the Temporal runner does (Temporal runner §2). Two starts with one key that arrive at one instant meet there, and one of them is written (starts §3). The run's first step follows as any step does.

**What a step records for another run is taken there.** A command for a called run, or for a caller, writes an occurrence for that run in this step's transaction, and that run takes it in a step of its own. So neither run waits inside a step of the other.

**The record is never behind.** Its write is in the step's transaction, so under this runner a record holds what its run's state holds after every step (R1, R2).

## 4. Jobs

A worker makes the three calls over HTTP (worker §3, §5), and the server answers each from the store.

**`take`.** A worker is handed an attempt that waits and may start (worker §4), in the worker's space, of a kind and version that the worker carries or of a namespace that it said ([providers](providers.md) §4). The server writes that the attempt is handed out, with the instant, before the reply leaves (worker §4), and in the same transaction it writes the run's record, whose attempt then names the worker and the instant (record §1, §2.3). Of the attempts that a worker may be handed, the one that has been able to start for longest goes first: the one whose `ready_at` is earliest (record §2.3). Where there is none, the server holds the request for as long as the worker said (API §6), and answers as soon as a step opens one.

**`beat` and `settle`.** A `beat` of an attempt that a worker was handed, that has not ended and that has passed none of its limits, writes anew which limit the attempt passes first, and when: the earlier of its deadline and 90 seconds after the beat's instant, where no beat of the attempt is later (worker §4). Any other `beat` writes nothing. A `settle` is validated as the worker page says (§3), and the server then records `attempt_settled` for the run: with the result, with the failure, or, where what was settled did not pass, with the violation, and for a failure also with what it said of another attempt ([errors](errors.md) §4). It answers `accepted` or `violated` once that is written. The first settlement of an attempt counts, and a later one is answered `ended`.

**What the engine ends.** The runner settles an attempt as failed once the server's clock has reached the instant at which the worker page says that it has failed (§4): as `attempt.lost`, 90 seconds after the attempt was handed out or after its latest beat; as `attempt.timed_out`, at its deadline; and as `attempt.no_worker`, where no worker was handed it in its `timeout_seconds` (worker §4). Each is an `attempt_settled` that the runner records. What is written with it is the server's clock as it is recorded, as with every occurrence (§2), and not the instant at which the attempt failed: a server that starts settles an attempt that failed while none ran (§6), and writes its own clock.

**The server's own work.** The server itself does the work of a kind of kinegraph's own that a worker does ([pack](pack.md) §1, [agent](agent.md)), and no worker is handed an attempt of it. Such an attempt is handed out at the instant at which the server begins it, and its record says that instant and names no worker (record §2.3). It ends by its deadline as any attempt does, and the runner records its settlement.

**Upkeep** (providers §5) is a job that a provider's worker is handed by its namespace, as it is handed any job. It is for no run, so nothing is recorded for one: the runner makes its next attempt by the rule that a firing's work has, and tells intake how the job ended, as the providers page says.

Which workers are seen, the API page says (§7.1).

## 5. A long run, and a run that ends

**A snapshot at every 500th occurrence.** The step that takes the 500th occurrence since the run's last snapshot, or since its start, writes a snapshot (machine §7) in the step's own transaction (§3). The snapshot replaces the one before it, and the occurrences up to it are removed. This is where the occurrences that a runner keeps of a run are cut (foundations §2.6). The number is the Temporal runner's (Temporal runner §7).

**A run that ends leaves its record.** The step that ends a run removes the run's occurrences and its snapshot: nothing goes on from them. The record holds what the state held (R2). The start stays for as long as the record does, so that its key names the run (starts §3).

**A run keeps its edition, whatever build serves.** A server that replaces another ([versions](versions.md) §5) goes on from the snapshots and the occurrences that the earlier one wrote. It makes each run's steps under the run's own edition (machine §1), and answers as that edition did (U2).

## 6. When a server starts again

A server that starts on a store that holds live runs goes on from the store alone. Whether the server before it was stopped or ended by force makes no difference: the store holds no step by half (§3).

- **Each run goes on** from its last snapshot and the occurrences that were taken after it (L2). Those are applied again for the state that they give, and nothing that their steps carried out is carried out again.
- **Each occurrence that was recorded and not taken is taken,** in the order of its number: the `started` of a start whose keeping the server before did not learn (§2) among them.
- **Each timer whose instant came while no server ran fires,** in the order of the instants.
- **Each attempt of the server's own work that was handed out is lost.** The server that did it is gone, so the runner settles the attempt as `attempt.lost` at once. One that was open and not yet begun is begun as any is (§4).
- **Every other attempt is where the instants put it.** The time while no server ran counts: an attempt whose latest beat is 90 seconds old is lost, one whose deadline has passed has timed out, and one that has waited for a worker for its `timeout_seconds` has failed for want of one (worker §4). A worker whose work went on meanwhile learns of it at its next `beat`, which is answered `stop`. The machine makes another attempt where its rule for retries allows one (machine §5.3, §5.11).
- **A request that the server held is gone** with the server that held it, and so is a stream: a `take`, a `read` that waited, and a `follow` (API §6). Its sender asks again.

**A first step that comes late is said.** Where the store answers that a run's first step is kept, more than a minute after the run's start, the server says so in one line of its log, at `warn`, with the run, its space and the seconds between the two. Where that answer is lost, the line is not said, then or after. A server that goes on says in its log that the store did not serve a call for the run.

## 7. An ending that the runner writes

Nothing ends a run from outside under this runner, so no run here is `terminated` or `timed_out` (foundations §2.3). One ending is the runner's to write. Where a step cannot be made, because the machine's own code fails at it, or because what the store holds of the run cannot be read, the runner writes the run as `failed`, with the error `engine.failed` and with `written_by` as `runner` (record §3). It ends each attempt and each timer of the run that was open, removes the run's occurrences and its snapshot, and, where the run was called, records `called_run_ended` for the caller, as the run's own end would have.

Where it is the run's record that cannot be read, or that does not agree with what the store keeps of the run's attempts, the runner cannot write that ending, nor anything else that writes the record: a record keeps what its run's state holds no longer, and each write of it comes after the one before (record §1). So it makes no step of the run and hands out no attempt of it. What is recorded for the run stays recorded, and is taken once a step can be made. The server says so in its log, at `error`, naming the space and the run (security §4), and it answers a request that needs a record that cannot be read, or a step of the run, as a fault of its own (`internal_error`, API §4). A server that starts tries again.

## 8. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does. L2 and L13 of the foundations hold this runner as they hold the Temporal one, and the runners' shared suite holds it to L13 and R2 as it holds every runner. The laws below are this runner's alone: this runner's suite holds them, and they are no part of the shared suite.

| # | Law | Held by |
|---|---|---|
| J1 | **A step is whole, or it is not there.** Of one step the store holds everything or nothing: that its occurrence was taken, what each of its commands wrote, the record's write, and its snapshot where one is due | this runner's suite, on a `sqlite` store and on a `postgres` one, with the server ended by force at every write of every step; so far `a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice`, on SQLite in memory, and `a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice_over_postgres`, on one `postgres` store, in which each server finds the ended runs of the servers before it; for the ending after the store kept a hand-out and before it is answered, by which the attempt is lost, `a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else`, on SQLite in memory, and `a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else_over_postgres`, on one `postgres` store; for servers of one run ended one after another at drawn writes, `a_server_ended_at_drawn_writes_takes_each_occurrence_once_and_in_its_order`, on SQLite in memory, and `a_server_ended_at_drawn_writes_takes_each_occurrence_once_and_in_its_order_over_postgres`, on one `postgres` store; none of the six ends a server within a call of the store, where a `postgres` store has a transaction open; and none holds anything of a snapshot, which this build of the runner does not write |
| J2 | **What was recorded is taken, once, in its order.** Every occurrence that the store holds for a live run is taken, in the order of its number, and none is taken twice, however often the server is ended meanwhile | this runner's suite, which ends the server at random and reads the order in which each run's occurrences were taken; so far `a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice`, on SQLite in memory, and `a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice_over_postgres`, on a `postgres` store, each of which ends the server at each write in turn; `a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else`, on SQLite in memory, and `a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else_over_postgres`, on a `postgres` store, each of which ends the server after each hand-out that the store kept, and reads the order too; `a_server_ended_at_drawn_writes_takes_each_occurrence_once_and_in_its_order`, on SQLite in memory, and `a_server_ended_at_drawn_writes_takes_each_occurrence_once_and_in_its_order_over_postgres`, on a `postgres` store, each of which ends a run's servers, one after another, two to five times, at writes drawn at random, before the store keeps the write or after, but never after a hand-out that the store kept, of runs that record four occurrences or five, in one kind of which two are recorded before either is taken; and `a_stopped_server_loses_no_step_and_the_next_goes_on_from_the_store` and `a_server_stopped_over_a_postgres_store_loses_no_step_and_the_next_goes_on_from_it`, through the program over a SQLite store in a file and over a `postgres` store, whose server is stopped once by a signal while it goes on with its runs, and so at no write by force; each of their runs holds one occurrence, so neither reads an order; and `a_run_kept_while_its_answer_was_lost_waits_for_the_next_server_and_its_repeat_is_a_duplicate`, through the program over a `postgres` store, of a run that is put in the store as a start whose answer was lost leaves it, and whose `started` the next server takes |
| J3 | **One server, of one runner.** While a server has sole use of a store, no other server makes a step of a run of that store, and no server of one runner starts on a store that the other has served | this runner's suite, which starts a second server on a `sqlite` store and on a `postgres` one while the first runs, and again after the first was ended by force; and which starts a server of each runner on a store that the other served; so far `a_server_does_not_start_on_a_store_that_the_other_runner_served_and_leaves_what_it_holds` and `a_server_of_the_temporal_runner_does_not_start_on_a_store_that_the_local_runner_served`, which start a server of each runner, through the program, over a SQLite store in a file in which the other runner is written; and `a_server_does_not_start_on_a_postgres_store_that_the_other_runner_has_served`, which starts a server of each runner, through the program, over a `postgres` store that names the other |

## 9. Words

| Word | Meaning |
|---|---|
| **recorded**, of an occurrence | written in the store for its run, with its number and its instant |
| **taken**, of an occurrence | applied by the machine, in a step that the store holds whole. The word is said of an occurrence alone here: a worker is *handed* an attempt, by the call that the worker page names `take` |
| **sole use**, of a store | that one server, and no other, makes the steps of its runs |

## Why

**Why a step is one transaction.** Everything that a step does under this runner is a write to one store: the occurrence, an attempt, a timer, a start, an occurrence for another run, the record. One transaction makes them one fact. So there is no instant at which a command was carried out and its step was not, and nothing has to be found and mended after a server ends.

**Why the store keeps occurrences, and not the state after each step.** A run's state has no bound ([bounds](bounds.md) §4), and writing it whole at every step would cost more with every step that the run makes. An occurrence costs what it brings. The snapshot at every 500th bounds what a server applies again to go on.

**Why 500.** It is the Temporal runner's number, and one number is less to know than two.

**Why one server.** A `take` and a `read` wait at the server, and are answered when a step makes what they wait for. With one server, the step and the wait are in one place. Two servers would each have to ask the store, over and over, what the other did. Whoever needs a second server has the Temporal runner, which is made for several.

**Why the time while no server ran counts.** A deadline is an instant, and the worker was handed it. A clock that stopped with the server would give the engine one deadline and the worker another. The machine tries lost work again where its rule for retries allows it (machine §5.3, §5.11), so a server's end costs an attempt, and no run.

**Why the server does the work of kinegraph's own kinds itself.** A server in development starts with nothing beside it (settings §5), and a workflow that sends one request must run there. So that work needs no worker to be started.
