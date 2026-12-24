# The worker protocol

How the work that the machine asks for reaches the code that does it, and how its result or its failure comes back. This page builds on [the machine](machine.md), which asks for work with `run` and takes its result or its failure as `attempt_settled`, and on [the manifest](manifest.md), which says what a kind's work takes and gives. It uses their words and those of the [foundations](foundations.md). A kind's author rarely reads this page: the library that a kind's code is written with speaks the protocol. Its reader is whoever writes such a library, or a runner.

## 1. A worker and a job

A worker takes jobs and does their work, and it carries the code of some kinds. A job is a firing's work, one turn of a process, work of a kind that a process asked for (machine §5.11), or the upkeep of a provider's subscriptions ([providers](providers.md) §5), and it is tried in attempts (foundations §5). What a worker is handed is one attempt at a job. The work of a mounted process is a job too, and no worker is handed it (§5).

A worker asks for jobs of the kinds that it carries, each by its name and version, in one space. A provider's worker may ask by namespace ([providers](providers.md) §4). There is no registration: a worker is known for as long as it asks, and one that stops asking is forgotten. Any worker that carries a kind and version may take any job of it in that space. No worker is refused for the build that it runs, and no worker sends a manifest (manifest §5). A worker may ask for a kind that no live document names: it waits, and is handed nothing.

## 2. What a worker is handed

| Field | What it holds |
|---|---|
| `key` | the job's key (machine §4), a text that is the same for every attempt at the job. Work that must happen once is made safe to repeat by it |
| `attempt` | the attempt's number, from 1. With `key` it names this attempt in the calls that follow |
| `kind`, `version` | which code is asked for |
| `run`, `node`, `tag` | the run and the firing that the work is for, which a worker writes in its logs, the tag as its SHA-256 ([security](security.md) §4) |
| `space` | the run's space, and for a job of upkeep the space whose subscriptions it keeps. A worker that asks in one space has said it; one behind a queue that serves several reads it here ([Temporal runner](temporal.md) §5) |
| `namespace` | on a job of upkeep alone, the provider's namespace, in place of `kind`, `version`, `run`, `node` and `tag` ([providers](providers.md) §5) |
| `given` | what the work is given (below) |
| `connection` | the connection that the node names, where it names one, and for an asked job the one that the node's item for its kind names ([providers](providers.md) §3) |
| `secrets` | the secrets that the configuration reads (below) |
| `deadline` | the instant by which the attempt must be settled |
| `trace` | the trace under which the runner asked for this attempt, as the W3C's Trace Context writes one, so that the worker's spans join it. It is the runner's own, and no part of the run's state |

**What the work is given.** `given` holds `config`: the node's configuration as it was resolved when the firing started (machine §5.2), the same at every attempt and at every turn, and for an asked job the configuration that machine §5.11 makes. For a turn of a process it holds two things more: `state`, which is what the process kept, and null at its first turn; and `event`, an object that holds one of five keys and no other of them. `started` holds an empty object. `message` holds the message's `name` and `payload`. `timer` holds the timer's `name`, as the turn that set it gave it. `job` holds an asked job's `id`, and either its `payload` or its `error`. `approval` holds an asked approval's `id`, and either its `answer`, `approved` or `rejected`, with `resolved_by`, `comment` and `resolved_at` as an approval node emits them (kinds §6), or `expired_at`, an instant. A question's `answer` is `provided` or `declined` in their place (machine §5.6), and with `provided` the key holds `value` too, which passes the question's `answer_schema`. Which of the five keys an `event` holds is a word of a closed set, and so is the word of an event's `answer` (versions §2): nothing beside the word tells a process what to do with what it is given, and a turn that gives a result has taken its event for good, since no later turn is given it (machine §5.4). Of the five, `started` alone answers nothing that the process stated or asked for: each of the other four answers a message that its kind's manifest states, or what a turn of the process set or asked for (manifest §3, machine §5.4, §5.8, §5.11), so no turn takes an event that its kind did not state or that no turn before it set or asked for. A worker that is handed an `event` that holds none of the keys that it knows, or an `answer` whose word it does not know, settles the attempt with a failure and gives no result, since an attempt at a turn that fails gives nothing and another attempt is given the same event (machine §5.4). Where the process's manifest holds `node_kinds`, `given` also holds `kinds`: an object with a key for each kind that the node names in that field, written as a node's `kind` is, whose value is an object of that kind's `description` and its `config` (manifest §1).

**A job of upkeep is for no firing.** Its `given` is what the providers page states ([providers](providers.md) §5). It names no connection and reads no secret. Where this page speaks of the node's `retry` and `timeout_seconds`, it has what a node has where nothing states them (document §2), and the worker that it waits for is one that said its namespace.

**A secret travels as a name and a position.** `secrets` is a list with one object for each read of a secret in the configuration: `name`, the secret's name, and `at`, the JSON Pointer (RFC 6901) into `config` of the position that the read fills. In `config` that position holds null. A turn of a process is given no secret that is read inside the items of the field that its kind's manifest marks with `node_kinds`: each such position holds null in its `config`, and no object of its `secrets` names it. That secret is the asked job's, at its position in that job's configuration (machine §5.11). The worker's library finds each secret's value where the worker runs (below), and puts it at its position before it calls the kind's code, at every attempt and at every turn. So the machine never has a secret's value (L17), and nothing inside `config` says "this is a secret": data that came from outside the run cannot ask for one.

**A secret's value is a file.** The variable `KINEGRAPH_SECRETS` names a folder to the library; one that is empty names none, and a path that is not absolute is read as a server reads one ([settings](settings.md) §1). Under it each space has a folder of the space's name, and in that folder each secret is a file of the secret's name: the secret `shop_key` of a job in the space `shop` is the file `<folder>/shop/shop_key`. A secret's name is written as a space's name is (document §4), so neither holds a `/` or a `.`, and no name leads out of its space's folder. The library opens the file by that path at every attempt and at every turn, following a link where the path holds one, and reads it whole. It lists no folder, and it keeps no value from one read to the next, so a secret that is changed in its file is the next attempt's. The library reads no secret's value from a variable, and it refuses no file for who else may read it. A server finds the secrets of the work that it does itself, and those of its door, in the same way, under the folder that its setting `secrets` names ([settings](settings.md) §2).

**The value is the file's text,** read as UTF-8. Where the file ends with `\r\n`, or else with `\n`, and holds no other `\n`, the value is the text before that ending: a key that an editor closed with a line ending is the key alone. Any other file gives everything that it holds, so a key of several lines keeps each of its line endings. Nothing else is left out: a space at either end is part of the value, and so is a byte-order mark. A file that is not UTF-8 gives no value.

**A worker is trusted by every space whose jobs it takes.** The folders keep a document of one space from naming a secret of another: the library reads the folder of the job's space and no other. They do not keep a kind's code from another space's secrets: a worker that takes the jobs of several spaces ([Temporal runner](temporal.md) §5) can read the folder of each, and so can every kind that it carries. Where spaces do not trust each other's kinds, each has workers of its own, whose folder of secrets holds that space's folder alone.

The machine validates a configuration with each such position counted as text (document §4). Once the values are in, the library reads the configuration into the type that the kind's code takes, and holds it to no schema: what the type refuses, the library refuses. The engine did not see a secret's text, so what the kind's schema states of it is held here by the type alone, where the kind's author has the type hold it (manifest §5), and by nothing where the type does not. A configuration that the type refuses fails the attempt, and so does a secret of which the library finds no value: its error says what was not there (§4, [errors](errors.md) §3.1). Where it finds no value of several, the error is of the first of them in the order of `secrets`.

**What a worker gives back is withheld.** Before a result or a failure leaves the worker, the library *withholds*: in every text of it, the keys of its objects among them, each value of a secret that the attempt was given is replaced by the text `[withheld]`. Where values overlap in a text, all that they cover is withheld as one. Where two keys of one object are one key once withheld, the later of the two stays, with its value. So a process cannot keep a secret in its `state`, and has no need to, since each turn is given it again.

Withholding finds a value as it was given, of four characters or more. It does not find one that the code changed, by encoding it or by cutting it, nor a shorter one. Nor does it find a value that an error's text holds in a changed form: a language may write a value into the text of an error with its line feeds and its quote marks escaped, and a library may cut it. So a kind's code puts no secret in what it gives back, and lets no error that holds one leave it. That rule is the code's to keep and a reader's to check, and withholding is the net under it. What a worker settles is the result or the failure as withheld, and it is held so (§3): where withholding changed what a schema bounds, or what is stated for an error type, the reply to the `settle` may be `violated`.

## 3. The three calls

A worker makes three calls. Each names the space, and carries the protocol's version, which is `1`. The engine refuses a version that it does not speak, with the versions that it does.

| Call | What the worker says | What the engine replies |
|---|---|---|
| `take` | the kinds and versions that it carries, how many jobs it will take, and how long it will wait for one; and its name and its build, which the engine shows beside what the worker took and reads for nothing else | the jobs, which may be none |
| `beat` | an attempt, by its `key` and `attempt` | `go_on`; `stop`, where the attempt has ended; or `unknown` |
| `settle` | an attempt, and either a `result` or a `failure` | `accepted`; `ended`; `unknown`; or `violated`, with the violation |

`unknown` answers a `beat` or a `settle` that names an attempt that the engine never handed out. It changes nothing, and a worker that is told it ends the work and settles nothing.

A worker that does not know the verdict of a `beat` ends its work on the attempt and settles nothing, as for `stop`. One that does not know the verdict of a `settle` does nothing more for the attempt, as for `accepted`.

**A result** of an effect is its `payload`, which is what the node emits on `main`. A result of a turn holds `state`, the state to keep; `emissions`, a list of objects with a `port` and a `payload`, in the order in which the turn made them; and `timers`, with `set`, a list of objects with a `name` and either `until`, an instant, or `duration_seconds`, a whole number of seconds, zero or more, counted from `now` of the step that takes the result (machine §1), and `cancel`, a list of names. A timer whose instant is not after that `now` fires at once, as one whose instant has come. It may hold two more lists, of what the turn asks for (machine §5.11). `jobs` holds objects with an `id`, a text of 1 to 128 characters; a `kind`, written as a node's `kind` is; and `with`, an object. `approvals` holds objects with an `id`, as a job's; a `title`, a text of at least one character; `context`, a text, which may be left out; `window_seconds`, an integer from 60 to 2,592,000, which may be left out; and `answer_schema`, a schema as machine §5.11 holds one, which may be left out. An approval that holds one is a question (machine §5.11). A result may hold `model` too, which says what the turn's asking of a model used: `name`, a text, the model's name as the reply gave it, which may be left out; `input_tokens` and `output_tokens`, whole numbers, zero or more, the tokens that the reply counted of what the model was given and of what it gave back; and `reply`, a text of at least one character, the kind's own word for how the reply ended, which the engine holds to no list ([agent](agent.md) §3 states `agent@1`'s four). A `model` in this form decides nothing else in the run, and the run's record keeps it in the turn's summary ([record](record.md) §2.8).

**A failure** is an error with `retryable`, which is false where another attempt could not help, and `retry_after_seconds`, where what failed said how long to wait ([errors](errors.md) §1). Where a worker settles a firing's attempt, or an asked job's, with it, its error type is one that the kind's manifest states, or one of those that a library or a provider makes (errors §4).

Each reply to a `settle` says what became of it. `accepted` means that the attempt is settled as the worker said. `ended` means that the attempt had ended before the settlement arrived (§4), and the settlement changes nothing. `violated` means that what was settled did not pass. A result is held to a schema: an effect's payload to its port's; a turn's state to the manifest's `state`, its timers and its `model` to the form above, and what it asks for to that form and to machine §5.11; an emission to its port's and, on `failed`, to the errors that its kind states (errors §4); and an upkeep's result to the form of its two lists ([providers](providers.md) §5). A failure is held to what is stated for its error type (errors §4), and one that settles an attempt at an upkeep's job as errors §3.4 says. The attempt is then a failed one, with the error `result.violated` or `failure.violated` (errors §3.1, machine §5.3), and the reply tells the worker why.

## 4. What each side may rely on

**An attempt is handed out at most once, and a job may be tried in more than one attempt.** An attempt is *handed out* at the instant at which the engine records that it answers a `take` with it, and the record is made before the reply leaves. Where the reply is lost on its way, no worker has the attempt, and it ends as lost (below). So the work of an attempt is started at most once, and the work of a job may be started once for each attempt, and left half done by any of them. A kind's code makes what it does safe to repeat by the job's `key`, which every attempt carries. `"attempts": 1` on a node means that the machine asks for one attempt, so the work is started at most once, unless a person runs a held firing again (machine §5.3).

**An attempt ends once.** It ends when a worker settles it, when the engine settles it as failed by one of the three rules below, or when it is cancelled. The first of these counts. A `settle` for an attempt that has ended is answered `ended`, and a `beat` for one is answered `stop`.

**A job is not handed out early.** Where the machine named an instant before which an attempt must not start (machine §5.3), no worker is handed it before then.

**A worker holds an attempt while it beats.** A worker says `beat` for an attempt at least every 30 seconds until it settles it. An attempt with no beat for 90 seconds, counted from the instant at which it was handed out and then from each beat, is *lost*: the engine settles it as failed.

**An attempt's `timeout_seconds` is its node's** (document §2). An asked job has no node of its own, and its attempts count by its kind's manifest's `timeout_seconds`, and by document §2's value where the manifest states none (machine §5.11).

**An attempt ends by its deadline.** `deadline` is the instant at which the attempt was handed out and its `timeout_seconds` after it. The engine settles as failed an attempt that has not ended by then.

**An attempt that no worker is handed waits.** It waits for a worker that carries its kind and version for its `timeout_seconds`, counted from the instant at which it may start (its `ready_at`, [record](record.md) §2.3). Then the engine settles it as failed. The wait and the deadline are two limits of that one length: an attempt may wait that long, and then take that long.

**A cancelled attempt is told at its next beat.** The machine's `cancel` ends the attempt, and reaches the worker as `stop`. A worker that is told `stop` ends the work as soon as it can and settles nothing. What it had already done stays done: the key is what keeps a later attempt from doing it twice.

**Not every error of an attempt is the kind's own.** The engine makes some, by the three rules above among others, and the worker's library makes some: where the kind's code ends in an error that it did not give as a failure, where the kind's own type refuses the configuration with its secrets in (§2), and where it finds no secret of a name that the configuration reads. [Errors](errors.md) §3.1 names each, with its details and whether another attempt may be made (machine §5.3). A node may name any of them among its `non_retryable_error_types` (document §2).

## 5. Over HTTP, and over a runner's own queues

The local runner serves the three calls over HTTP, as requests of a worker to the engine ([local runner](local.md) §4). `take` is a request that the engine holds open for as long as the worker said it would wait, at most 60 seconds, and answers as soon as it has a job. Where the server already holds as many requests open as it may, it refuses the `take` at once as `unavailable`, and the worker's library asks once more at once with `wait_seconds` 0, which holds nothing open and so is not refused for what the server holds (API §6), and asks with a wait again after the time that the refusal gives. So what fills the bound slows a worker by up to that time, and an attempt whose `timeout_seconds` is shorter may end with no worker handed it, as `attempt.no_worker` (§4). A worker presents a credential with every call, and what that credential may take is access's to say. The [API](api.md) page says how each call is written (§7.1).

**Over HTTP a worker is told its server, its space and its credential as a leaf is** ([command line](cli.md) §6): by the variables of that page's table, with what the table gives where a variable says nothing. The code that starts a worker may name the server and the space, and what it names wins over the variable, as an option does. The credential has no such place: it comes from its variable or its file alone, and the library reads it again for each call, so that a credential that is changed in its file needs no new start. Where what it then reads would refuse a leaf, it presents the credential that it read last, and never none. Such a worker needs a space, and it does not start where what it is told would refuse a leaf that needs one (command line §5). It sends no `Origin` header, and it verifies an `https://` server as a leaf does.

The Temporal runner hands jobs to workers through Temporal's own queues, and a worker for it is built with Temporal's library. It gives each `run` one attempt of Temporal's: Temporal's own way of trying work again never stands in for the machine's (§4). What a worker is handed and what it gives back are the same, field for field, so a kind's code is the same on both. The [Temporal runner](temporal.md) page says how each is written there (§5).

The work of a mounted process is handed out by none of the three calls (manifest §1). The runner that its manifest names starts it, as a program of that runner's own, records each emission that it makes, and settles its one attempt when it ends. Of what §4 says of an attempt, this much is said of it. The attempt is handed out at the instant at which its runner starts the program. No beat is asked of it, so it is never lost. It waits for no worker, so `attempt.no_worker` is never made for it. Its deadline counts from that start, and a `cancel` reaches the program by its runner's own means. It ends once, as §4 says, and the first of these counts: its runner settles it when the program ends, the engine settles it as failed at its deadline, or it is cancelled. The program is handed its configuration as a worker is, with each secret as a name and a position and no value (§2). It is written with kinegraph's library for its runner. That library finds each secret's value as a worker's library does (§2), puts it in where the work is done, and withholds it from what the program emits, as a worker's library does of a result. It makes the errors that a worker's library makes, and the attempt fails with the one that it made (§4). Under any other runner the attempt is settled at once as failed, with `attempt.no_runner`. How the Temporal runner starts such a program, and what the two say to each other, [its page](temporal.md) says (§6).

A rehearsal hands out no job: it answers for a kind from the kind's examples, or from what its scenario says (manifest §4).

## 6. Words

These add to the words of the pages that this one builds on.

| Word | Meaning |
|---|---|
| **handed out**, of an attempt | recorded by the engine as the reply to a worker's `take`; of an attempt at the work of a mounted process, started by its runner |
| **beat** | a worker's word that it still holds an attempt |
| **lost**, of an attempt | with no beat for 90 seconds |
| **ended**, of an attempt | settled, by a worker, by the runner of a mounted process or by the engine, or cancelled |
| **withheld**, of a secret's value | replaced by the text `[withheld]` in what leaves a worker, or the work of a mounted process |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| register, of a worker | a worker asks for jobs, and is known while it asks |
| heartbeat, of an attempt | beat |
| lease, visibility timeout | a worker holds an attempt while it beats |
| poll | take |

## Why

**Why a worker asks and is not called.** A worker that is called must have an address that the engine can reach, and the engine must be told of it and of every change to it. A worker that asks needs only a way out, runs wherever its secrets are, and can be many or none without the engine being told.

**Why there is no registration.** A list of workers that the engine keeps is a second statement of what the workers themselves say each time they ask. It would have to be kept true when a worker dies without saying so, which is the usual way.

**Why an attempt is handed out at most once.** A network cannot say whether a lost reply was lost on the way out or on the way back, so no engine can promise that work is done exactly once. It can promise that an attempt is never handed out twice, or that one is never lost, and not both. This one promises the first. The machine already tries a job again, by its rule for retries (`retry`), which an author may write. A second way of repeating work, beneath that rule, would be one that no author could turn off.

**Why an attempt is named by the job's key and a number.** Both are the machine's own (machine §4), so the calls need no name that the protocol would have to make and keep.

**Why the configuration comes at every turn.** A process that had to keep its configuration would keep it in its state, and its secrets with it, and the state is the engine's. Given again at each turn, the configuration needs no keeping, and the state holds only what changes.

**Why the engine sets the beat and the limit.** A worker that chose its own limit would have to tell the engine, and the engine would have to keep a limit for each worker. Two numbers that are the same everywhere need no telling.

**Why a result that does not pass is told to the worker.** The attempt has failed either way, and the machine decides what follows. The worker's own log is where the author of the kind looks first, and the violation there says which field was wrong.

**Why a secret travels as a name and a position.** A value that passed through the engine would be in its state, in its records and in whatever reads them. A name can be kept anywhere, and the value is read only where the work is done. The position stands beside the configuration and not inside it because what is inside may have come from anyone: a mark in the data that asked for a secret could be written by whoever sent the data. The position decides which field a secret fills, and nothing more. Where a kind's code then sends it is the code's, and a document that gives such a kind an address from a run's data sends the secret to that address.

**Why a worker's library reads a configuration into the kind's type, and holds it to no schema.** The code takes the type, so a value that the type refuses cannot be handed to it, whatever a schema says. A validator in each language that a library is written in would be a second reading of one schema, and two readings differ wherever a keyword leaves room, as the dialect of a pattern does. The engine has held the configuration to its schema already, at every position but a secret's text, so a second validator would be there for that text alone. So a kind's schema has one validator, the engine's, and a worker has the type that the schema was made from.

**Why a secret's value is a file, in a folder for each space.** A variable is handed on to every program that the worker starts, and stays as it was for as long as the worker runs. A file can be handed to the worker alone and changed with no new start, and a cluster can hand a secret to a program so. A folder for each space is what keeps one space's documents from another's secrets, on a worker and on the server alike. A name is in lower case because some file systems take `Key` and `key` for one file and others do not, so two names that differ in case alone would be one secret on one machine and two on another. And one closing line ending is left out because many editors write one after a key that has none, while the line endings of a key of several lines are part of the key.
