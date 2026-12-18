# The worker protocol

How the work that the machine asks for reaches the code that does it, and how the answer comes back. This page builds on [the machine](machine.md), which asks for work with `run` and takes its answer as `attempt_settled`, and on [the manifest](manifest.md), which says what a kind's work takes and gives. It uses their words and those of the [foundations](foundations.md). A kind's author rarely reads this page: the library that a kind's code is written with speaks the protocol. Its reader is whoever writes such a library, or a runner.

## 1. A worker and a job

A *worker* is a program that takes jobs and does their work. It carries the code of some kinds. A *job* is a firing's work, or one turn of a process (machine §4). A job is tried in *attempts*, and what a worker is handed is one attempt at a job.

A worker asks for jobs of the kinds that it carries, each by its name and version, in one space. There is no registration: a worker is known for as long as it asks, and one that stops asking is forgotten. Any worker that carries a kind and version may take any job of it. No worker is refused for the build that it runs, and no worker sends a manifest (manifest §5).

## 2. What a worker is handed

| Field | What it holds |
|---|---|
| `key` | the job's key (machine §4), a text that is the same for every attempt at the job. Work that must happen once is made safe to repeat by it |
| `attempt` | the attempt's number, from 1. With `key` it names this attempt in the calls that follow |
| `kind`, `version` | which code is asked for |
| `run`, `node`, `tag` | the run and the firing that the work is for, which a worker writes in its logs |
| `given` | what the work is given (below) |
| `secrets` | the secrets that the configuration reads (below) |
| `deadline` | the instant by which the attempt must be settled |
| `trace` | the trace under which the runner asked for this attempt, as the W3C's Trace Context writes one, so that the worker's spans join it. It is the runner's own, and no part of the run's state |

**What the work is given.** For an effect, `given` holds `config`: the node's configuration with its reads resolved. For a turn of a process, it holds `state`, which is what the process kept, and null at its first turn; and `event`, an object with exactly one of three keys. `started` holds the node's `config`. `message` holds the message's `name` and `payload`. `timer` holds the timer's `name`, as the turn that set it gave it.

**A secret travels as a name and a position.** `secrets` is a list with one object for each read of a secret in the configuration: `name`, the secret's name, and `at`, the JSON Pointer (RFC 6901) into `config` of the position that the read fills. In `config` that position holds null. The worker's library looks each name up where the worker runs, in its environment or in a file, and puts the value at its position before it calls the kind's code. So no value of a secret passes through the engine (L17), and nothing inside `config` says "this is a secret": data that came from outside the run cannot ask for one.

The machine validates a configuration with each such position counted as text (document §4). The library validates it again once the values are in. A value that does not pass, and a name that the worker cannot find, fail the attempt, with an error that allows no other.

**What a worker gives back holds no secret.** Before a result or a failure leaves the worker, the library *withholds*: in every text of it, each value of four characters or more of a secret that the job read is replaced by the text `[withheld]`.

## 3. The three calls

A worker makes three calls. Each carries the protocol's version, which is `1`, and the engine refuses a version that it does not speak, with the versions that it does.

| Call | What the worker says | What the engine answers |
|---|---|---|
| `take` | the kinds and versions that it carries, how many jobs it will take, and how long it will wait for one; and its name and its build, which the engine shows beside what the worker took and reads for nothing else | the jobs, which may be none |
| `beat` | an attempt, by its `key` and `attempt` | `go_on`, or `stop` where the attempt was cancelled or is settled |
| `settle` | an attempt, and either a `result` or a `failure` | `accepted`; `already_settled`; or, of a result alone, `violated`, with the violation |

**A result** of an effect is its `payload`, which is what the node emits on `main`. A result of a turn holds `state`, the state to keep; `emissions`, a list of objects with a `port` and a `payload`, in the order in which the turn made them; and `timers`, with `set`, a list of objects with a `name` and either `until`, an instant, or `duration_seconds`, and `cancel`, a list of names.

**A failure** holds an error's `type`, `message` and `details` (document §4); `retryable`, which is false where another attempt could not help; and `retry_after_seconds`, where what failed said how long to wait.

Each answer to a `settle` says what became of it. `accepted` means that the attempt is settled as the worker said. `already_settled` means that the attempt was settled before, and the first settlement stands. `violated` means that the result did not pass a schema: an effect's payload against its port's, a turn's state against the manifest's `state`, or an emission against its port's. The attempt is then a failed one, with the violation as its error (machine §5.3), and the answer tells the worker why.

## 4. What each side may rely on

**An attempt may reach a worker more than once, and a job is tried in more than one attempt.** An answer can be lost, and so can a worker or a runner. So a kind's code makes what it does safe to repeat, by the job's `key`, which every attempt carries. `"attempts": 1` on a node means that the machine asks for no second attempt. It does not mean that the work is done at most once.

**The first settlement of an attempt counts.** Where two workers hold one attempt, each may settle it, and the second is answered `already_settled`.

**A job is not handed out early.** Where the machine named an instant before which an attempt must not start (machine §5.3), no worker is handed it before then.

**A worker holds an attempt while it beats.** A worker says `beat` for an attempt at least every 30 seconds until it settles it. An attempt with no beat for 90 seconds is *lost*: it is settled as failed, and the machine's rule for another attempt decides what follows. A `settle` that arrives after that is answered `already_settled`.

**An attempt ends by its deadline.** `deadline` is the instant at which the attempt was handed out and the node's `timeout_seconds` after it (document §2). An attempt that is not settled by then is settled as failed, and the worker is told `stop` at its next `beat`.

**An attempt that no worker takes waits.** It waits for a worker that carries its kind and version for the node's `timeout_seconds`, from the instant at which it may start. Then it is settled as failed.

**A cancelled attempt is told at its next beat.** The machine's `cancel` reaches the worker as `stop`. A worker that is told `stop` ends the work as soon as it can and settles nothing. What it had already done stays done: the key is what keeps a later attempt from doing it twice.

**The protocol makes three errors of its own:** of an attempt that was lost, of one that passed its deadline, and of one that no worker took. Each has a type of its own, and each allows another attempt. A node that must not repeat after one of them names its type among its `non_retryable_error_types` (document §2).

## 5. Over HTTP, and over a runner's own queues

The local runner serves the three calls over HTTP, as requests of a worker to the engine. `take` is a request that the engine holds open for as long as the worker said it would wait, at most 60 seconds, and answers as soon as it has a job. A worker presents a credential with every call, and what that credential may take is access's to say.

The Temporal runner hands jobs to workers through Temporal's own queues, and a worker for it is built with Temporal's library. What a worker is handed and what it gives back are the same, field for field, so a kind's code is the same on both.

A rehearsal hands out no job: it answers for a kind from the kind's examples, or from what its scenario says (manifest §4).

## 6. Words

These add to the words of the pages that this one builds on.

| Word | Meaning |
|---|---|
| **beat** | a worker's word that it still holds an attempt |
| **lost**, of an attempt | with no beat for 90 seconds |
| **withheld**, of a secret's value | replaced by the text `[withheld]` in what leaves a worker |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| register, of a worker | a worker asks for jobs, and is known while it asks |
| heartbeat | beat |
| lease, visibility timeout | a worker holds an attempt while it beats |
| poll | take |

## Why

**Why a worker asks and is not called.** A worker that is called must have an address that the engine can reach, and the engine must be told of it and of every change to it. A worker that asks needs only a way out, runs wherever its secrets are, and can be many or none without the engine being told.

**Why there is no registration.** A list of workers that the engine keeps is a second statement of what the workers themselves say each time they ask. It would have to be kept true when a worker dies without saying so, which is the usual way.

**Why work may be done twice.** A network cannot say whether a lost answer was lost on the way out or on the way back. An engine that promised to hand each job out once would be promising what it cannot know. It promises the key, and the code makes the work safe to repeat.

**Why an attempt is named by the job's key and a number.** Both are the machine's own (machine §4), so the calls need no name that the protocol would have to make and keep.

**Why the engine sets the beat and the limit.** A worker that chose its own limit would have to tell the engine, and the engine would have to keep a limit for each worker. Two numbers that are the same everywhere need no telling.

**Why a result that does not pass is told to the worker.** The attempt has failed either way, and the machine decides what follows. The worker's own log is where the author of the kind looks first, and the violation there says which field was wrong.

**Why a secret travels as a name and a position.** A value that passed through the engine would be in its state, in its records and in whatever reads them. A name can be kept anywhere, and the value is read only where the work is done. The position stands beside the configuration and not inside it because what is inside may have come from anyone: a mark in the data that asked for a secret could be written by whoever sent the data.
