# The Temporal runner

How Temporal carries a run: what Temporal keeps and what the server's store keeps, how each occurrence arrives and each command is carried out, what a worker and a mounted process meet on Temporal's queues, and how a long run goes on. This page builds on [the machine](machine.md), whose commands a runner carries out; on [the worker protocol](worker.md), which says what a job's work is handed and gives back; and on [the manifest](manifest.md), which says what a mounted process is. It uses their words and those of the [foundations](foundations.md). Its reader is whoever runs a server on Temporal, writes a worker or a mounted process for one, or writes the runner.

Temporal has words of its own, and some of them are kinegraph's words with another meaning. §12 lists them, and says how this page writes each.

## 1. What Temporal keeps, and what the store keeps

A server whose runner is Temporal works in one *Temporal namespace*. Its [settings](settings.md) name the address, the Temporal namespace, the file that holds the API key that proves the server to Temporal, the queues, and the worker deployment and the build (§2, §5, §7). It has its store as any server has, and each of the two keeps what the other does not:

| Kept by | What |
|---|---|
| Temporal | each live run's occurrences since its last snapshot, with the order in which the run's program takes them (§3); and each job, timer and mounted process that is open |
| the store | every revision; each start, with its key, and for a live run its `started` and the instant at which the start was taken (§8); each live run's last snapshot, with the pieces of one that is being written; each run's record; and what releases, intake and access keep |

**How far a run has got is Temporal's to say.** A run goes on from what Temporal kept and from its last snapshot (foundations, statement 3). Its record is written from its state after each step and decides nothing (record §1). **Which run a key names is the store's to say,** for as long as that run's record is kept (starts §3), which may be longer than Temporal keeps a run that has ended.

A store is one runner's ([local runner](local.md) §1). The first server that serves a store writes its runner there, under this runner as under the local one, and a server of this runner does not start on a store that the local runner has served.

While the store cannot be reached, no start is taken, and a live run goes on: the writes of its record wait, and are made when the store is back. While Temporal cannot be reached, a start is still taken, and its run starts when Temporal is back (§2).

**A server whose worker of Temporal's is refused ends.** Where Temporal's library does not make the server's worker of Temporal's, or ends it, the runner can carry out no command of the server's runs, and the server ends: its `end` event holds the reason `runner_refused` (command line §5), with what the runner said. A Temporal that cannot be reached is no such case: the server tries again, as above.

## 2. A run is a program

One *program* of Temporal's carries a run. Its type is `kinegraph.run`: kinegraph's own code, which drives the machine. Its id is the space's name, `/` and the run's id, so the runs of two spaces never meet, and a person who looks at Temporal finds a space's runs by the head of their ids. It runs on the *server's queue*, which the settings name, and the server's own workers of Temporal's carry it.

**A start is written, and then carried out.** The server judges a start (starts §2). In one transaction of its store it finds that the start's key, where it has one, names no run, and writes the start: the run's id, its key, the `started` occurrence that it judged, and the run's record as it stands before the first step, with the status `pending`. Two starts with one key that arrive at one instant meet in that transaction, and one of them is written (starts §3). Then the server starts the run's program for what it wrote, and asks Temporal to refuse a second program with that id, whether the first is live or has ended. Temporal would otherwise let an id be used again once its program has ended. So a start that is carried out twice counts once. Temporal refuses for as long as it keeps a program that ended, and by then the run is `pending` no longer (§8), so nothing carries its start out again.

A start that was written is carried out: at once, by the server that wrote it, and where that did not happen, by the runner's look at its runs (§8). So a start that was answered `started` runs. One whose reply was lost runs too, and its sender, who sends it again with its key, is answered with that run (starts §3).

**A program's first execution is handed the run's name alone:** its space and its id. Its first act reads what the start wrote (§8). A later execution is handed the name of the snapshot that it goes on from (§7).

**A called run is a run like any other.** A call's `start_run` is a start with the called run's key (machine §4), judged and written as every start is. Nothing of Temporal's ties a called run to its caller: the machine's own commands stop it, send to it and hear from it (§4).

## 3. How an occurrence arrives

The program takes one occurrence at a time, in the order in which Temporal's library hands them to it. Temporal's history fixes that order, and it is not always the order in which they stand in the history: within one task of Temporal's, signals and updates come before the ends of timers and of activities and before Temporal's own request that the program be cancelled. Signals among themselves keep the order in which they stand in the history. An occurrence arrives (foundations, statement 3) when the library hands it to the program: the handed order is the order in which this runner records occurrences (foundations §2.4), and a program that is carried on from its history is handed them in the same order again. So where a person's answer and the timer that ends its window come in one task, the answer is taken first, whichever of the two stands first in the history. `now` is the program's time as Temporal gives it when the program takes the occurrence. Temporal keeps that time in the program's history, so a program that is carried on from its history reads the same instant again. `started` alone has the instant at which its start was taken (starts §1), which the reading of the start gives (§8), however late the start is carried out. A timer is to an instant (§4), so one that the first step sets ends at that instant, as it would had the start been carried out at once, and at once where the instant has passed.

| Occurrence | How it reaches the run's program |
|---|---|
| `started` | read from the store as the program's first act (§2, §8) |
| `attempt_settled` | the end of the job's activity (§5); of the work of a mounted process, its program's word that it ended, or the runner's own settlement at the deadline (§6) |
| `timer_fired` | a timer of Temporal's |
| `emitted` | a signal from the program of a mounted process (§6), or from the program of a called run |
| `called_run_ended` | a signal from the called run's program as it ends; or what the call's start gave back, where the start was refused |
| `emitting_stopped` | a signal from the caller's program |
| `message` | an update from the server, which took the request ([API](api.md) §7.1); or a signal from the program of the run whose message edge sent it |
| `answered`, `hold_answered` | an update from the server, which took the answer |
| `stop_requested` | a signal from the server or from the caller's program; or Temporal's own request that the program be cancelled, which the runner takes as a request to stop |

An occurrence that arrives twice has one id, and the machine takes the first (L4), but for an `answered` that changed nothing, whose id is not taken (machine §2). A signal or an update to a program that has ended is refused by Temporal and changes nothing, as an occurrence for a run that has ended changes nothing (machine §5.10).

**What the server answers.** A `message` and an `answer` (API §7.1) are answered with what the machine made of them. The server carries each to the run's program as an *update* of Temporal's, which is a signal whose sender waits to be answered. The program takes the occurrence, and answers the update with what the step made of it: the message's verdict, or whether the answer counted, and the violation where a question's value did not pass (machine §5.6). Where Temporal says that the run's program has ended, the server answers as the API page says of a run that has ended: `run_ended` for a message, and `not_open` for an answer. Where Temporal refuses an update because too many of the program's are open, or because the execution has had too many, the server answers `unavailable` (API §4): nothing was taken, and the sender sends again (API §8). A `stop` waits for nothing of the machine's: the server sends the signal, and answers with the status of the run's record. Where a run's start was written and its program is not there yet (§2), each of the three is answered `unavailable`. Where the record shows a run as `running` and Temporal has no program for it, live or ended, §8 says what the runner writes: each of the three is then answered as of a run that has ended, and `unavailable` where the runner wrote nothing.

## 4. How a command is carried out

| Command | What the runner asks of Temporal |
|---|---|
| `run` | an activity (§5); for the work of a mounted process, the start of its program (§6) |
| `cancel` | that the activity be cancelled; for the work of a mounted process, that its program be cancelled, by its id |
| `set_timer`, `cancel_timer` | a timer until the instant, and its cancellation |
| `start_run` | an activity of the server's own, on the server's queue, which takes the start (§2) and answers with the called run, or with why the start was refused |
| `stop_run` | a signal to the called run's program, which takes it as `stop_requested` |
| `send` | a signal to the called run's program, which takes it as `message`; or the signal `kinegraph.message` to the program of a mounted process (§6) |
| `emit_to_caller` | a signal to the caller's program, which takes it as `emitted` |
| `stop_emitting` | a signal to the called run's program, which takes it as `emitting_stopped`; or the signal `kinegraph.stop_emitting` to the program of a mounted process (§6) |
| `ask`, `withdraw` | nothing: the record's write for the step says that the approval is open, and then that it is not (record §2.6), and the window is a timer of the machine's |
| `finish` | the end of the program, once its last write of the record is answered (§8) |

The runner issues a step's commands in the machine's order (machine §6).

**A command for a called run or for a mounted process waits for its start.** `stop_run`, `send` and `stop_emitting` for a called run are carried out once its `start_run` is answered. `cancel`, `send` and `stop_emitting` for a mounted process are carried out once Temporal has said that its program started.

**Where Temporal takes an id, the runner gives one that is made from a key of the machine's, or one fixed id for what a program asks once, and gives an answer's update none.** An activity's id is the key of its command, which for a `run` is the attempt's key, and the id of a mounted process's program holds its job's key (§6). The id of the write of a snapshot's piece is `snapshot/`, the snapshot's number, `/` and the piece's number, and the id of its reading is `snapshot-read/` and the same two numbers (§7). The id of the reading of a run's start is `start-read`: a program asks for it once (§8). A key that is given as an id is written as its SHA-256 in lower-case hexadecimal, since a key may hold an id from outside the run, of any length, and Temporal's ids have a limit. An update that carries an answer goes without one of the runner's, so that Temporal's client library gives it a random id, which no other update has, and Temporal treats no answer as another's repeat. It is the machine that makes a later answer change nothing (machine §2, §5.9). No id is the number that a library of Temporal's would count for itself. A timer of Temporal's takes no id, which the next rule covers.

**A step's commands are checked when a history is read again.** The id of a step's record write (§8) holds the step's number and a digest of the step's commands in their order. A build that would issue a step's commands otherwise than the history holds makes another id. Temporal's library then refuses to carry the program on, and the run waits for a build that agrees. Nothing is issued twice, and nothing in another order (E1).

## 5. A job is an activity

**Which queue.** A job goes to the queue that the settings name for the namespace of its kind (document §2). The name may hold the space, written as the settings page says (§2), so that each space has workers of its own. Where it does not, one queue serves every space, and a worker reads the job's `space` (worker §2). Where the settings name no queue for a namespace, the queue has the namespace's own name. The upkeep of a provider's subscriptions (providers §5) is for no run: a program of the server's own asks for each job of it, on the queue of the provider's namespace. That program runs on the server's queue. Its type is `kinegraph.upkeep`, as its activity's is, and its id is `kinegraph.upkeep/` and the job's key, written as §4 says. No run's program has such an id, since a space's name holds no dot (principals §1). A kind of kinegraph's own that a worker does ([pack](pack.md) §1, [agent](agent.md)) has no namespace: its jobs go to the server's queue, and the server's own workers of Temporal's do them.

**Which type.** An activity's type is the kind as a node writes it, such as `shop.refund@1`, at every attempt and at every turn. Upkeep's is `kinegraph.upkeep`. Temporal hands a worker any activity of a queue that it asks on, whatever its type. So each worker that asks on a namespace's queue carries every kind and version of that namespace that a live run may still ask for, which are those that the run's own revision names, whether that revision is still live or not (starts §1), and, where the namespace is a provider's, its upkeep. A worker's library names to Temporal's library one type for each kind and version that it carries, a provider's worker one for each of its whole catalogue (providers §4) and upkeep's, and Temporal's library hands it the activities of those types. An activity of any other type that reaches the worker is failed at once by Temporal's library, as an application failure of the type `NotFoundError`, which is no error type (errors §2). The runner reads a failure of that type by its type alone, and settles the attempt as `attempt.no_worker` (errors §3.1): no worker that carries its kind and version was handed it (worker §4), and so what is true of what was deployed is not said of a kind's code.

**What a worker is handed** is the activity's one argument: an object with the fields of the worker page (§2), without `deadline`. The worker's library reads the deadline from Temporal, which keeps the instant at which the attempt started. Where the library cannot read the argument as that object, it says so in its log, gives nothing back and sends no heartbeat, and the attempt ends as one that nobody settles ends (worker §4): it is lost, or it has passed its deadline, as the table below says of each. What it cannot read is that one activity's, and the worker goes on. Where the library can read the job, what the kind's own types refuse of what the work is given fails the attempt, as the worker page says (§2), with the error `given.violated` (errors §3.1).

**One `run` is one attempt of Temporal's.** The runner asks Temporal to try each activity once. Whether there is another attempt is the machine's to decide (machine §5.3), and each is a new activity under the next attempt's key (E3). An attempt that must not start before an instant waits for a timer first.

What the worker page says of an attempt (§4) is kept by Temporal's own limits:

| The worker page says | Under Temporal |
|---|---|
| an attempt is handed out | Temporal keeps that a worker started the activity |
| a worker beats at least every 30 seconds, and an attempt with no beat for 90 seconds is lost | the worker's library has the activity's heartbeat sent at least that often. Temporal ends an activity with none for 90 seconds, and the runner settles the attempt as `attempt.lost`. Where a worker stops with work that it has not ended, its library gives nothing back for that work, as a worker that dies gives nothing back, and the attempt ends in the same way: lost, or past its deadline (worker §4) |
| an attempt ends by its deadline | Temporal ends an activity that has run for the attempt's `timeout_seconds` (worker §4), and the runner settles the attempt as `attempt.timed_out` |
| an attempt that no worker is handed waits that long | Temporal ends an activity that no worker started in the attempt's `timeout_seconds` (worker §4), and the runner settles the attempt as `attempt.no_worker` |
| a cancelled attempt is told `stop` at its next beat | the worker is told at its next heartbeat that the activity is cancelled. It ends the work and settles nothing, as a worker that is told `stop` does (worker §4), and its library answers Temporal that the activity is cancelled, which is no result and no failure of the worker page's |
| a `beat` for an attempt that has ended is answered `stop` | a worker whose attempt ended as lost or past its deadline while its work went on is told too: at its next heartbeat, which Temporal answers as one for an activity that it no longer has, or before it where Temporal's library counts either limit itself. It ends the work and settles nothing, as for a cancel (above), and what its library then answers Temporal changes nothing, since an attempt ends once (worker §4) |

**What a worker gives back.** The activity's result is the `result` of a `settle` (worker §3). A failure is an application failure of Temporal's: its type is the error's `type`, its message the `message`, and its one detail the `details`; it is marked as not to be tried again where `retryable` is false, and its delay before a next try is `retry_after_seconds`. A delay of Temporal's is a `Duration` of protobuf's, whose range ends at 315,576,000,000 seconds, and the worker's library writes a longer wait as that most. The instant before which the next attempt must not start is then the last instant either way (types §2.6), and the attempt's `failure` shows the most.

The runner alone validates a result or a failure, when it arrives, and one that does not pass fails the attempt as `result.violated` or `failure.violated` (worker §3). No reply goes back to a worker here, so `ended` and `unknown` have no place, and no worker is told of a violation: the attempt's `failure` shows it (record §2.3), in the run's record for as long as the record keeps that attempt. Of a job of upkeep, only the error of its last attempt shows, in the subscriptions that providers §5 names.

## 6. A mounted process is a program

The work of a mounted process (manifest §1) is a program of Temporal's that its author wrote. The runner starts one for the firing's `run`:

| Of the program | What it is |
|---|---|
| its type | the kind as a node writes it, such as `shop.pack@1` |
| its queue | the queue of its kind's namespace (§5) |
| its id | the id of the run's program, `/` and the job's key (§4) |
| its one argument | an object with `key`, the job's key; `space`, `kind`, `version`, `run`, `node` and `tag`; `given`, which holds `config`; `connection`, `secrets` and `trace`: each as a worker is handed it (worker §2) |
| its limit of time | how long the job may take (machine §3), as Temporal's limit on the program from its start to its last end, however often it continues as new |

**It speaks to the run's program by signal, and is spoken to by signal.** The run's program has the id that §2 gives, which the argument's `space` and `run` make.

| Signal | From | It carries | What it is |
|---|---|---|---|
| `kinegraph.emission` | the program | `job`, the job's key; `id`; `port`; `payload` | one emission, which the run takes as `emitted`. `id` is the emitter's own and no other emission of the run has it: the library makes it from the job's key and the emission's number in the program |
| `kinegraph.ended` | the program | `job`; and `failure`, where it failed, written as a `settle`'s is (worker §3) | the program's last word: its one attempt settles, with nothing or with the failure |
| `kinegraph.message` | the run's program | `id`, `name`, `payload` | a message of the process's own that was admitted (machine §5.8) |
| `kinegraph.stop_emitting` | the run's program | `port` | the port is at its cap (machine §5.7) |

The program is written with kinegraph's library for Temporal (worker §5), which sends the two signals and waits for Temporal's word that Temporal has each for the run's program before it sends the next, so that the run's program is handed them in the order in which the program made them (§3). It says `kinegraph.ended` however the author's code ends: with nothing where the code returned, and with the `failure` where it ended in an error, whether the code gave the failure or the library caught the error, which it gives as `attempt.crashed` ([errors](errors.md) §3.1). What the program returns to Temporal is read by no one.

**It ends in one of three ways,** as the worker page says (§5). It says `kinegraph.ended`. Or the runner settles its attempt as `attempt.timed_out` at the deadline, by a timer of the run's own, which each execution sets again (§7), and cancels the program. Or the machine's `cancel` ends it: the runner asks Temporal to cancel the program by its id, and a program that has ended already is not there to cancel. A process that closes by an emission is cancelled so (machine §6), and its `kinegraph.ended`, if it comes, finds the firing closed and changes nothing (machine §5.3).

**It outlives an execution of the run's program.** The runner starts it so that Temporal leaves it alone when the execution that started it ends, and that execution does not end before Temporal has said that the program started (§7). So a run that continues as new (§7) keeps its mounted processes, and reaches each by its id. A program that someone ends by force, so that it says nothing, is learnt of at its deadline. Where the run's own program is ended by force, its mounted processes go on to their limits of time, and nothing hears them.

## 7. A long run

Temporal carries a program on from its *history*, the list that Temporal keeps for the program, and a history may not grow without end. So a run's program runs in *executions*, one after another. Where an execution has taken 500 occurrences or has lasted a day, or sooner where Temporal says that its history is long and the execution has taken an occurrence, the program *continues as new*: it saves a snapshot (machine §7), and its next execution starts from it with a history of its own. This is where the occurrences that a runner keeps of a run are cut (foundations §2.6). The day is counted by a timer that each execution sets for itself as it begins.

**It continues only when it has drained.** The program continues as new once Temporal has answered everything that the execution asked of it: every activity has ended, which is each job, each write of the record and each `start_run`, and Temporal has said of each mounted process's program that it started. Temporal would drop what an open activity gave back, and it promises to start a program only once it has said that it did. A mounted process that has started and a called run are programs of their own, and are not waited for.

**While it drains, it keeps back what would open something new.** A `run` or a `start_run` that a step asks for is *kept back*, and so is each command that waits for a start that is kept back (§4): a `stop_run`, a `send` or a `stop_emitting` for that called run, and a `send` or a `stop_emitting` for that mounted process. The next execution issues them all, in the order in which they were asked. A `cancel` for a `run` that is kept back drops it, with what was kept back behind it: the attempt never began, and nothing is asked of Temporal for any of them. Every other command is carried out as it is asked. An occurrence that arrives while the program drains is taken by this execution or by the next, and none is lost.

**A drain lasts as long as the open jobs may.** An attempt may wait for a worker for its `timeout_seconds` and then take that long (worker §4), and a write of the record waits for the store. Meanwhile the execution takes what arrives, and its history grows. Temporal ends a program whose history goes past Temporal's own limit of length or of size, and the look writes such a run as `terminated` (§8). What stays open for long is a wait, a called run or a mounted process, and no execution waits for one of those.

**The snapshot is kept in the store, and goes there in pieces.** A run's state has no bound that would hold it under Temporal's limit on what is handed over in one piece ([bounds](bounds.md) §5). The execution writes the snapshot to the store, and with it what the runner itself holds: each command that is kept back, in the order in which it was asked, and the deadline of each mounted process that is open (§6). What is written is one JSON object, and its canonical form (document §1) is cut into *pieces* of 1,048,576 bytes, the last one shorter, and the execution writes the pieces one after another, each by an activity on the server's queue, so that nothing that the program asks of Temporal at one time holds more than one. A run's snapshots are numbered from 1 in the order in which they are written, and a snapshot's pieces likewise. The write of a snapshot's last piece removes the snapshot before it: nothing goes on from that one. The next execution is handed the name of what was written: the run, the snapshot's number, how many pieces it has, and the digest of the whole. It reads the pieces before its first step, one after another, each by an activity on the server's queue, sets each open timer and each deadline again, since each is to an instant, and issues what was kept back. Where the digest differs, the program does not go on: it fails (§8).

Reading a large snapshot makes a long history by itself. So an execution that has taken no occurrence does not continue as new on Temporal's word that its history is long: the next execution would read the same snapshot, and take nothing either.

**An execution keeps the build that began it, and a run keeps its edition.** As they start, the server's workers of Temporal's tell Temporal their *worker deployment* and their *build*, which the settings give (settings §2). Temporal gives an execution's work to workers of Temporal's, of the build that began it: its steps, and every activity on the server's queue, a job of one of kinegraph's own kinds among them (§5). A job on any other queue goes to whichever worker takes that queue. Temporal begins a run's first execution on the build that is *current* in the worker deployment. At each continue as new the runner asks Temporal to begin the next execution on the current build too: left alone, Temporal would begin it on the build of the execution before. So a history is read again only by the build that made it. A new build has to agree with an old one about what crosses between them alone: a snapshot with what is written beside it, and what one program, or the server, sends another ([versions](versions.md) §3). The edition is in the snapshot and does not change (machine §1), and a build carries every edition (versions §2).

**Whoever runs the servers makes a build current,** with Temporal's own tools. A server in development makes its own build current as it starts. While a worker deployment has no current build, no execution begins. A build's servers stay for as long as an execution that began on that build lives, and Temporal shows which builds those are (versions §5). Nobody moves an execution to another build, though Temporal lets a person do it: that build would read a history that it did not make.

## 8. The record, and an ending from outside

**The program reads its start** as its first act, by an activity on the server's queue, which the server's own workers of Temporal's do. Its type is `kinegraph.start_read`, and its id is `start-read` (§4). It gives back the `started` occurrence that the start wrote (§2), the instant at which the start was taken (starts §1), the digest of the run's revision (deployments §1), and what the runner saw of the start, which the run's record holds (record §1) and which each of the program's writes of the record carries: the workflow's name, the start's key, who started the run and its labels. It writes nothing. A reading that the store does not answer whole fails, and Temporal tries it again until it is answered. Where the store keeps no such start, the program ends and issues nothing.

**The program asks for each write of the record** (record §1) after each step, as an activity on the server's queue, which the server's own workers of Temporal's do. Its type is `kinegraph.record_write`. The writes take effect in the order of their steps. Temporal tries a write again until it is made: the write is the runner's own, and safe to make twice. A program neither continues as new nor ends while a write is unanswered, so when a run has ended by the machine, its record holds what its state held (R2). The one case apart is a write that the store does not make: where it keeps no run of the name, or the run's end is written and the write is numbered past it (R4), the server answers so, and the program ends there, with nothing more issued and no other write waited for, since none of them would change what the store keeps. The write that says that a run has ended removes every piece of the run's snapshots, those of one that was never written whole among them, and what the store kept of the run's start for its program to read, the `started` (§2) and the instant at which the start was taken (starts §1), and so does the runner wherever it writes an ending itself (below): nothing goes on from them.

**A run's graph does not cross Temporal.** The machine steps over the checked graph of the run's revision (machine §1), and the program takes it, by the revision's digest, from the server that carries it. A server that holds no graph that it checked of that revision in the space reads the revision's kept texts and checks them, as it does those of the live revision that a start runs (deployments §3), whether the run's revision is still live or not. The reading of a start has the server do so before it answers, and is not answered where the server cannot have the graph: Temporal tries it again, and the run waits for a server that has it. A server that is handed a task of a program whose graph it does not hold begins to read the revision and, without waiting for that, fails the task with nothing issued; Temporal hands the task again.

**The runner looks at its runs** every 5 minutes, since two things happen where no program is there to say so:

| What it finds | What it does |
|---|---|
| a start that was written, whose run is `pending`, and of which Temporal has no program, live or ended | it starts the program (§2) |
| a program that Temporal ended otherwise than by the program's own end | it writes the run's status, with `written_by` as `runner` (record §3): `terminated`, where someone, or Temporal itself, ended the program by force; `timed_out`, where a limit of time that someone set on it ran out; and `failed`, with the error `engine.failed`, where the program itself failed. Where the run was called, it tells the caller's program that the called run ended, as the run's own end would have |

The look is the server's own work, and no program of Temporal's. Where several servers serve, each looks, and what a look does is safe to do twice.

**A run that Temporal no longer has.** A record can show a run as `running` of which Temporal has no program, live or ended, as where the program was deleted. The look does not search for such a run. The server finds one where it carries a `message`, an `answer` or a `stop` to the run's program (§3) and Temporal answers that it has none. Where the run started more than an hour before that request, the runner writes the run as `failed`, as ended at that request's instant, with the error `engine.lost` ([errors](errors.md) §3.3) and with `written_by` as `runner` (record §3), and, where the run was called, it tells the caller's program that the called run ended, as the run's own end would have. No step takes the request, so the record holds nothing of it but that ending. Where the run started an hour before or less, it writes nothing. What it writes is safe to write twice.

The runner sets no limit of time on a run's program: a run lasts for as long as it waits for something (foundations §2.6).

## 9. The workers that are seen

No worker makes the three calls here, so `workers` ([API](api.md) §7.1) is answered from Temporal. For a space, it holds each worker that Temporal says is asking on a queue to which a job of one of the space's live workflows would go (§5). Of each it says `name`, the name that the worker gave Temporal; `build`, where the worker told Temporal one; `namespaces`, the namespaces of kinds whose queue that is; and `seen_at`, the instant at which Temporal last heard it ask. It says no `kinds`: Temporal does not say which types a worker carries. A worker is seen for as long as Temporal lists it.

## 10. Values

A value crosses Temporal as one JSON text, in the form that Temporal's libraries call plain JSON. The runner writes each in the canonical form (document §1) and reads one as one JSON text of which, as of a request's body (API §1, §4), no object names a key twice and nothing nests deeper than 256 (bounds §1). An empty text is no JSON text. A result or a failure that is no such text does not pass (§5). The runner never has a library of Temporal's turn a value into a type of its own on the way, so a number arrives as the types page says a number is (types §2.6). What is not a value, such as a number that is not finite, is refused where it is made, as on any runner.

## 11. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does. L2 and L13 of the foundations hold this runner as they hold the local one, and the runners' shared suite holds it to L13 and R2 as it holds every runner. The laws below are this runner's alone: this runner's suite holds them, and they are no part of the shared suite.

| # | Law | Held by |
|---|---|---|
| E1 | **An id is the machine's.** Every id that the runner gives Temporal but one is made from a run's id and from keys that are written as the machine writes one, the id of a step's record write from the step's commands, and the ids of the writes and of the readings of a snapshot's pieces from the snapshot's number and each piece's. The one is `start-read`, the fixed id of the reading of a run's start, which a program asks for first and once. A build that would issue a step's commands otherwise than a kept history holds does not go on from that history | this runner's suite, which reads kept histories again, with no Temporal server, with a build planted to issue two of a step's commands the other way round; and of the fixed id, a test of the runner's that reads a run's kept history and finds the reading of its start asked first and once, under that id; so far, of the fixed id, `the_reading_of_a_start_is_asked_first_and_once_under_its_id`, over the history of one run that it carries to its end; and of the ids alone, with no history read, `a_program_s_id_is_its_space_a_slash_and_its_run_s_id`, `a_key_s_id_is_the_sha_256_of_its_text_in_lower_case_hexadecimal`, `a_key_of_any_characters_gives_sixty_four_hexadecimal_digits`, `a_record_write_s_id_holds_the_step_s_number_and_the_digest_of_its_commands`, `two_commands_swapped_give_another_digest`, `a_piece_s_write_and_reading_have_ids_of_the_snapshot_s_number_and_the_piece_s`, `an_activity_has_its_attempt_s_options` and `the_reading_of_a_start_has_the_id_start_read` |
| E2 | **A written start runs, once.** A start that was written has exactly one program: where the server stopped before it started the program, where it stopped after, and where the start came twice at one instant | this runner's suite, with a stop of the server planted between the write and the start, with two starts of one key sent at one instant, and with a start carried out again after its run's program has ended; so far, of a server that stopped before it started the program, `a_start_that_no_server_carried_out_is_started_by_the_look_once` and `a_start_taken_while_temporal_is_away_runs_once_temporal_is_back`; of one that stopped after, the later looks of `a_start_that_no_server_carried_out_is_started_by_the_look_once`, and `a_start_carried_out_twice_counts_once`; and of two starts at one instant, none |
| E3 | **Temporal repeats no work.** Each attempt that a worker starts has an attempt's key of the machine's, and no worker starts one key twice | this runner's suite, which stops workers at random and counts the starts of each key; so far, of what is issued alone, with no worker stopped, `an_activity_has_its_attempt_s_options`, which finds an activity's id made of its attempt's key; and of what Temporal is told, `an_activity_is_scheduled_with_one_attempt`, which finds an activity scheduled with one attempt |
| E4 | **After its first hour, a run that Temporal no longer has ends at a `message`, an `answer` or a `stop`.** A run whose record shows `running`, that started more than an hour before, and of which Temporal has no program, live or ended, is written as `failed` with `engine.lost` by a `message`, an `answer` or a `stop` that the server carries to it; the look writes no run so, and neither does a request in the run's first hour | this runner's suite, which deletes the programs of three runs whose starts it plants more than an hour before, and of one that has just started, then runs the look, sends a different one of the three to each older run and each of the three to the one that has just started, and reads each record |
| E8 | **A job of a type that its worker does not name is no failure of a kind's code.** The runner settles its attempt as `attempt.no_worker` (§5) | this runner's suite, which hands a worker on Temporal a job of a type that it does not name, and reads how its attempt settled; so far, of the runner's reading, with no Temporal server, `not_found_error_is_no_worker` and `no_other_type_is_no_worker`; of the Python worker's library, which names one type for each kind and version that it carries and none that takes any type, `test_the_worker_names_one_type_for_each_kind_and_version_that_it_carries`, and of a handler that raises Temporal's own error of that type, `test_a_handler_that_raises_temporal_s_not_found_error_crashes_its_attempt`; and of a job of such a type that a worker on Temporal is handed, none |

## 12. Words

These add to the words of the pages that this one builds on. Temporal's own words are said here, on the one page whose reader has Temporal in front of them (machine §8): activity, signal, update, queue, history, task, heartbeat, continue as new, current where it is said of a build, and worker where it is said of Temporal's.

| Word | Meaning |
|---|---|
| **program**, of Temporal's | what Temporal calls a workflow: code that Temporal carries on from its history. It is always said so here, since a *workflow* is kinegraph's word for what a run runs, and a host and a worker are programs of another sort |
| **execution**, of a program of Temporal's | one stretch of a program, from its start, or from where it continued as new, to where it ends or continues as new. Temporal calls it a run |
| **Temporal namespace** | the part of a Temporal server that a kinegraph server works in. It is always said whole: a *namespace* is the part of a kind's name that says whose it is |
| **the server's queue** | the queue on which the server's own workers of Temporal's take a run's program, what the program asks of the store, which is the reading of its start, the record's writes, a call's starts and the writes and readings of a snapshot's pieces, and the work of kinegraph's own kinds |
| **task**, of Temporal's | what Temporal's library takes of a program's history at one time, whether Temporal hands it the history or it reads a kept one again: what the history holds since the last task that was completed, or since the program's start. A task that failed or ran out of time is not counted, and what it held is taken with the next. Temporal calls it a workflow task |
| **continue as new** | to end one execution and start the next from a snapshot |
| **piece**, of a snapshot | at most 1,048,576 bytes of what is written of a snapshot, in their order |
| **worker deployment** | Temporal's name for the builds of one server's workers of Temporal's, taken together. It is always said whole: a *deployment* is what puts a space's revisions live |
| **current**, of a build | the one build of a worker deployment on which Temporal begins executions |
| **drained**, of an execution | with nothing that it asked of Temporal left unanswered: no activity open, which is no job, no write of the record and no `start_run`, and no program of a mounted process whose start Temporal has not answered |
| **kept back**, of a command | asked for by a step while the execution drains, and issued by the next execution: a `run`, a `start_run`, and each command that waits for the start of one of those |
| **recorded**, of an occurrence | taken in by the run's program, in the order in which Temporal's library hands it (§3). The local runner's page says the word of its own runner |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| workflow, of Temporal's | a program of Temporal's |
| run, of Temporal's | an execution |
| child workflow | the program of a mounted process; a called run |

## Why

**Why Temporal keeps the occurrences and the store the rest.** Temporal is made to keep what arrived for a long-lived program and to carry it on after a crash, which is statement 3 of the foundations done by someone else. It is not made to be asked which run has a key after the run has ended, nor to hold a state of any size. Each keeps what it is good at, and nothing is kept twice but the record, which decides nothing.

**Why a start is written before it is carried out.** The store must say which run a key names, for longer than Temporal remembers. If the program were started first, a server that stopped between the two would leave a run that no key names, and a second start with that key would make another. Written first, the worst case is a start that is carried out late, and carrying one out twice counts once.

**Why the program is handed a name, and reads its start.** A start is carried out by the server that wrote it, or later by the look (§8), and each has the same thing to hand: the run's name. What the program goes on from is then what the store keeps of the start, its instant among it, whoever carried the start out and however late.

**Why a called run is no child.** Temporal can tie one program to another, so that the second ends with the first. The machine already says when a called run is stopped and what its caller hears, on every runner. A second tie beneath that one would end called runs by a rule that no page states.

**Why a message and an answer are updates.** A signal carries nothing back. What a message's verdict is, and whether an answer counted, are the machine's to say, at the step that takes them. An update is Temporal's way to wait for that step. The record says it too, but later, and it is no reply to the request that asked.

**Why every id that the runner gives comes from a key.** A library of Temporal's numbers what a program asks for in the order of asking, and reads a history again by those numbers. A build that asked for two jobs the other way round would then be handed each one's result or failure for the other, and say nothing. Ids from the machine's keys make that an error that Temporal reports. A timer has no id to give, which is why the record's write carries the digest of the whole step. One id comes from no key: `start-read`, of the reading of a run's start. That reading is the first thing that a program asks for, and it is asked once, so a fixed id tells it from everything else that a program asks for.

**Why Temporal tries nothing again.** The machine tries a job again by its rule for retries, which an author may write, and counts the attempts in the run's state. A second way of repeating work, beneath that rule, would be one that no author could turn off, and that no record showed.

**Why a job is an activity and a mounted process a program of its own.** An activity belongs to the execution that asked for it, and its result or its failure is dropped when that execution ends. A job is short, so an execution can wait for it. A mounted process may run for days while its run takes thousands of occurrences, so it cannot belong to one execution.

**Why a mounted process says that it ended.** Temporal tells an execution when a program that it started ends, and tells no later execution. A run that continued as new would never hear. So the program says so itself, by the means that it emits by, and the deadline covers the one that could not.

**Why the snapshot is in the store.** What Temporal hands a program has a limit of size, and a run's state holds every token that the run took in. A name is small, and the digest ties it to one state. The way to the store has the same limit, so the snapshot goes there in pieces: a run that had taken in much would otherwise end at its first continue as new, for nothing that its author wrote.

**Why an execution keeps its build.** Two builds that must read one history the same way must agree on every command that either ever issued, in its order. Two builds that meet only at a snapshot and at what they send each other must agree on those forms, and on nothing about how either got there.

**Why an execution lasts a day at most.** An execution that waits takes nothing, and would keep its build's servers running for as long as it waited, which may be weeks. A day costs each waiting run one snapshot, and lets a build go the day after the next one came.

**Why the id carries the space, and nothing else does.** A mark of Temporal's on each program would have to be made known to the Temporal namespace before the first run, by whoever runs it. The head of an id needs nothing made known, and finds the same runs.

**Why a graph does not cross Temporal.** A history would hold a revision's texts once for each execution, the check would run again each time a history is read, and a revision larger than what Temporal hands over in one piece could not run (bounds §5). A digest names one revision (deployments §1), and a history is read again only by the build that made it (§7), so the graph that a server checks is the one that the steps before were made over.

**Why no look searches for a run that Temporal no longer has.** A search for such a run would ask Temporal of every run that the store shows as `running`, at every look, so its cost would follow how many runs are live. It would also do most harm where it is wrong. A server whose settings name the wrong Temporal namespace finds no program for any of its runs. A look would write all of them as `failed` at once, which nothing takes back, where a request writes the one run that it was sent for. And a request comes where someone needs to know: a person who stops the run, or a sender whose message it was to take. The hour is a margin that was chosen, and it follows from nothing else on these pages.

**Why the runner looks at its runs.** A program that is ended by force runs no more code, so it cannot write its own ending, and a start whose server stopped has no program to write anything. Someone outside must see both. The look asks Temporal for the programs that it ended, and the store for the starts of pending runs, so its cost follows what went wrong and not how many runs are live.
