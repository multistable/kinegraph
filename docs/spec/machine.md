# The machine

What a run does with each thing that arrives: the one function that every runner drives, the occurrences that it takes, the commands that it asks for, and the keys by which a piece of work is known. This page builds on the [foundations](foundations.md) and uses their words, with those of [types](types.md), of [the document](document.md), of [the manifest](manifest.md) and of [the kinds](kinds.md). The foundations say what must be true of every run. This page says what goes in and what comes out, closely enough for a runner to be written against it.

## 1. The function

```
apply(graph, state, occurrence, now) → state, commands, and of a message or an answer what the step made of it
```

- `graph` is a checked graph with the manifests of the kinds that it names: a revision (manifest §5), given with the digest that names it ([deployments](deployments.md) §1).
- `state` is the run's state, and nothing where the run has not started.
- `occurrence` is one thing that happened to the run (§2).
- `now` is the instant at which the runner recorded the occurrence. The runner keeps it with the occurrence, so that applying the occurrences again gives the same answer.

The function reads nothing else (law 1). One call of it is a *step*. In a step the machine takes the occurrence in, and then fires every node that has become ready, and every node that those firings make ready, until no node is ready without another occurrence (foundations, statement 6). A node whose work the machine does itself settles inside the step: a trigger, a transform, a choice, a map, a collect.

Of a `message`, an `answered` and a `hold_answered`, the function gives one thing more: what the step made of the occurrence. Of a message that is its verdict (§5.8), and of an answer whether it counted (§5.3, §5.6). Where a message's payload, or the value that an answer gives a question, did not pass, it holds the violation (types §2.5). Where the occurrence is a request that the server took, the server answers the request with it ([local](local.md) §2, [temporal](temporal.md) §3). It follows from what the function reads, and from nothing else.

A run keeps one *edition* from its start, and its state names it. This page states edition `1`. The [versions](versions.md) page says what makes an edition new (§2).

## 2. Occurrences

Every occurrence carries an id. The id is made of parts, as a key is (§4), by whoever records the occurrence, and the table gives the parts. The first occurrence with an id is the one that counts: a later one with that id changes nothing, whatever it carries (law 4). An occurrence that is refused, or that changes nothing, takes no id: an emission or a message that is refused (foundations §2.5); an `answered` that changes nothing (§5.6, §5.9), so that the next answer to that approval is no duplicate of it; and an occurrence for what is not open, as a timer that fires, or an attempt that settles, for a firing that is closed (§5.5, §5.9). So where none with its id was taken before, what arrives with that id later is judged as if it were the first. A closing emission whose payload does not pass is none of these: it is taken, as a closing on `failed` (types §2.5).

An id's first part says where it is from. For an occurrence that the table names by one of the machine's own keys, it is the occurrence's kind. An emission's id and a message's id come from outside the run, and both are written with the one word `arrival` first. So a message that carries the id of an emission that was taken is its duplicate (foundations §2.5), and no id from outside the run meets one that the machine's parts make.

There are ten kinds:

| Occurrence | What happened | Its id | What it carries |
|---|---|---|---|
| `started` | the run started | the run's id | the trigger's id, the event, the input, the run's space, and the run's caller where it was called: the caller's run, node, tag and depth, and the names of the emits that the caller has a port for |
| `attempt_settled` | an attempt at a firing's work, at one turn of a process, or at a job that a process asked for, ended | the attempt's key | its result or its failure, and of a failure whether the engine made it |
| `timer_fired` | a timer's time came | the timer's key | |
| `emitted` | a firing that stays open emitted, outside a turn | the emission's id, which its emitter gave | the firing, the port and the payload |
| `called_run_ended` | the run that a call started ended, or could not be started | the called run's key | how it ended, and the output or the error |
| `emitting_stopped` | the run's caller said that its port for one of the run's emits is at its cap | the key of the caller's stop | the emit's name |
| `message` | a message arrived for the run | the message's id, which its sender gave | the receive's name, or the process's firing and the message's name; the payload; and who sent it |
| `answered` | a person answered an approval | the approval's key | the answer, with its value where it gives a question one, who gave it and their comment |
| `hold_answered` | a person answered a held firing | the key of the hold's timer | whether to run the firing again or to fail it, and who answered |
| `stop_requested` | the run was asked to stop | the run's id and the word `stop` | who asked |

**A start is judged before the run exists.** The same pure code that the machine is made of judges it: the event against the trigger's schema, the trigger's `key` where it has one, the trigger's mapping, and the input against the workflow's input schema (types §2.5). A start that does not pass is refused, and no run exists. One that passes becomes the run's first occurrence, unless its key names a run already. The [starts](starts.md) page says in which order a start is judged, and what a key does.

**A result** of an attempt at an effect's work is the payload for `main`. A result of a turn is five things: the state that the process keeps, the emissions that the turn made, in order, the timers that it set and cancelled, and the jobs and the approvals that it asked for (§5.11). A result may say too what the turn's asking of a model used ([worker](worker.md) §3). That is held to its form as the rest of a result is, and decides nothing else in the run; the run's record keeps it in the turn's summary ([record](record.md) §2.8). An attempt at the work of a mounted process (manifest §1) gives no result: it settles with nothing, or with a failure. **A failure** is an error, with whether another attempt may be made and how long to wait first, where the worker says so. A failure that a worker gave, or the program of a mounted process, is validated (§5.3). One that the engine made is taken as it stands. Its error is one of the six of errors §3.1 with which the engine or a runner fails an attempt, `attempt.lost`, `attempt.timed_out`, `attempt.no_worker`, `attempt.no_runner`, `result.violated` and `failure.violated`, and it says of another attempt what its row says.

**An `emitted`** comes from a called run, for each of its emits that the call has a port for, and from a process whose work runs outside the engine's own turns. The work of a mounted process emits in no other way.

## 3. Commands

A command asks the runner for one thing, and carries a key (§4), so that carrying it out twice counts once. No two commands of a run that ask for different things carry one key.

| Command | What it asks for | What it carries beside its key |
|---|---|---|
| `run` | one attempt at a firing's work, at a turn, or at a job that a process asked for | the job's key, the attempt's number, the firing's node and its tag, the kind and its version, what the work is given, the secrets that it reads, each by its name and its position in what the work is given, how long it may take, and the instant before which it must not start |
| `cancel` | that a job still at work be told to stop | |
| `set_timer`, `cancel_timer` | a timer, and its end | the instant |
| `start_run` | a run of another workflow | the workflow's name, the arguments, and the caller: this run, the call's node and tag, and the depth |
| `stop_run` | that a called run be asked to stop | |
| `send` | a message to a called run, or to the work of a mounted process | the called run or the job that it is for; the receive's name, or the message's name; and the payload |
| `emit_to_caller` | that an emit's payload be handed to the run's caller | the emit's name and the payload |
| `stop_emitting` | that the emitter of a port at its cap be told so | the port |
| `ask`, `withdraw` | an approval's request, and its end | the title, the context, a question's `answer_schema`, and the instant at which the window ends |
| `finish` | the end of the run | the final status, and the output or the error |

What an attempt at an effect's work is given is the node's configuration with its reads resolved, and what an attempt at a job that a process asked for is given is the configuration that §5.11 makes. A read of a secret is not resolved: its position is left empty, and the command names the secret and the position ([worker](worker.md) §2), save that a turn's command names no secret that worker §2 keeps from a turn. What a turn is given is the node's configuration too, the same at every turn, with the state that the process keeps and one event (§5.4). Where the process's manifest holds `node_kinds`, a turn is given too, for each kind that the node names in that field, the kind's `description` and its `config` (manifest §3). The work of a mounted process is given what an effect's is, with each secret as a name and a position: no runner hands a program a secret's value ([worker](worker.md) §5).

**The record is no command.** A runner writes a run's record from the state after each step, and the local runner writes it also as it hands an attempt out, which is no step ([record](record.md) §1). What a record holds, [its own page](record.md) says.

## 4. Keys

No key is made at random. Each is made of parts, in this order, and is written as the canonical form (document §1) of the JSON list of its parts. A part that is made of parts itself, a key or an id (§2), stands in that list as the list of its own parts, and never as the text of its written form. The root tag is then written `[]`, and the key of the run that a node `restock` called under the root tag, in a run whose id is the text `r1`, is written `["r1",["restock",[]]]`. So two runners that take the same occurrences make the same keys, whatever characters an id from outside the run holds:

| Key of | Its parts |
|---|---|
| a firing | the node's id and the tag |
| a tag | nothing, for the root tag; or the node, the port and the id of the token that made it, which the paragraph below the table gives |
| a job | the run's id, the firing, and for a process that takes turns the turn's number, from 1 |
| a job that a process asked for | the run's id, the firing, the word `asked`, and the id that its turn gave it |
| an attempt, which is the key of `run` | the job's key and the attempt's number, from 1, which never repeats for a job |
| a timer | the run's id, the firing, the timer's name, and its number among the timers of that name that the firing has set, from 1. The window of an approval that a process asked for has, in place of the number, the id that its turn gave the approval |
| a called run | the run's id and the call's firing |
| an approval | the firing of an approval node; and of an approval that a process asked for, the firing and the id that its turn gave it |
| a message that a message edge sends | the run's id, the message edge's id and the tag |
| a message that the work of a mounted process is sent | the job's key and the message's id |
| an emission that an emit hands over | the run's id and the emit's firing |
| a stop of an emitter | the called run's key, or the job's, and the port |
| the end of a run, which is the key of `finish` | the run's id and the word `finish` |

Every token has an id, and it is the id in the tag that the token makes, where it makes one. A token that an arrival made has the arrival's id, and so has the closing on `failed` that an emission makes whose payload does not pass (`emission.violated`, [errors](errors.md) §3.1). A map's item has its index. A turn's emission has the id that §5.4 gives it. Every other token has its firing's key and its port, since a firing emits there once: an effect's result, what the machine works out for a port, and the closing of a call, of an approval node or of a process on `failed`.

Two keys do two things. The attempt's key tells one `run` from the next, so that a runner carries each out once. The job's key is the same for every attempt of the job, and a worker that makes its effect safe to repeat by that key does it once, however many attempts are made: law 5 holds the machine to one firing, and the job's key holds the world to one effect.

A timer's name says what it is for. The machine's own are `wait` for a wait node, `window` for an approval, `straggler` for a collect and `hold` for a held firing. A process's own timer has the name that its turn gave, after the prefix `own.`, so it meets none of the machine's.

## 5. What a step does

### 5.1 The start

On `started` every node of the root region (foundations §2.1) but a receive, which has no firing (foundations §2.5), gets its firing under the root tag, and that firing is `pending`. The trigger that the occurrence names fires, succeeds, and emits its event on `main` with `now` as the instant at which it was taken. The workflow's other triggers settle as skipped (document §5). Then the step goes on as any other. Each such firing settles before the run is quiet (foundations §2.2); one that has not is a stall (law 9), and the run's error names its node (errors §3.3).

### 5.2 A firing that starts

A node fires under a tag once its join is satisfied there and its own guard holds (foundations §2.2). A collect has no join and no guard of its own, and fires when foundations §2.1 says. What the step then asks for depends on the node:

| The node is | The step |
|---|---|
| a trigger, a transform, a choice, a map, a collect | does the work itself, and settles the firing |
| an effect | asks `run` for attempt 1 |
| a process that takes turns | asks `run` for turn 1, with its start as the event |
| a mounted process | asks `run` for its work, which is tried once (§5.3) |
| a wait | asks `set_timer`; or, where its `until` has passed, settles the firing itself (kinds §4) |
| a call | asks `start_run` |
| an approval node | asks `ask`, and `set_timer` for its window |
| an emit | asks `emit_to_caller` where the run has a caller with a port of that name whose emitting has not been stopped, and settles the firing either way |

A node's configuration is resolved as its firing starts. One that cannot be resolved fails the firing with `expression.failed`, and one that does not pass its kind's schema, or a value's bound, with `config.violated` ([errors](errors.md) §3.1). Nothing is then asked for (types §2.5).

### 5.3 An attempt that settles

A result is validated against the schema of its port (types §2.5), and a result that does not pass is a failed attempt like any other, with `result.violated` as its error ([errors](errors.md) §3.1). A failure that a worker or a mounted program gave is validated too, against what its kind states (errors §4); one that the engine made is not (§2). On a result that passes, an effect's firing succeeds and emits on `main`.

On a failed attempt the node's `retry` decides (document §2). Another attempt is made where the failure allows one, its error type is not among `non_retryable_error_types`, and fewer than `attempts` attempts at the job have been made, counted from its first, or from the one with which a person last ran it again (below). Each turn of a process is a job of its own (§4), and has its own count. The step then asks `run` again, with the next number and with the instant before which it must not start: `now` and the wait, which is `first_seconds` before the second attempt that the job counts, and `factor` times longer before each one after. A longer wait that the failure itself names is taken instead.

Where no other attempt is made, the firing fails, or, where the node says `exhausted: hold`, it becomes a held firing: the step asks `set_timer` for the hold's window (`hold_seconds`), and the run waits for a person. `hold_answered` asks `cancel_timer` for that window. An answer and the window's end are two occurrences with two ids: whichever is recorded first ends the hold, and the other finds a firing that is held no longer and changes nothing (§5.9). With "run it again" the step asks `run` for the next attempt at the job whose attempts ran out, under its key. With "fail it", and when the window ends, the firing fails with its last error. Wherever this section says that a firing fails, one of a node that settles once settles as `failed`, and one of a node that stays open closes on its `failed` port, emitting the error there (foundations §2.3).

**The work of a mounted process is tried once.** A failed attempt at it fails the firing with its error, whatever the failure says of another attempt, and the firing is never held. One that settles with nothing while the firing is open fails it too, with the error `closing.missing` ([errors](errors.md) §3.1): the program ended, and had closed nothing. One that settles after its firing closed changes nothing (§5.9).

### 5.4 A turn that settles

An attempt at a turn that fails gives nothing: no state, no emission, no timer, and nothing asked for. Another attempt at it is given the same state and the same event.

On a result, the machine keeps the state that the turn gave, and then takes the turn's emissions in the order in which the turn made them, each by the rules of law 5. Each has an id of the machine's making: the job's key and the emission's number in the turn, from 1. It is the id in the tag of the token that the emission makes (§4), and it is no arrival's id, so no message can be its duplicate. An emission on a port that closes ends the firing: the emissions after it are refused, the firing's timers are cancelled, the timers that the turn set are not set, and nothing that it asked for is asked for. In a turn that does not close its firing, the timers that it cancelled are cancelled, those that it set are set, and what it asked for is asked for (§5.11).

A process takes one turn at a time, and each turn takes one event: the process's start, a message of its own, one of its own timers, or the end of a job or of an approval that it asked for (§5.11). An event that arrives while a turn is at work waits in the state, in the order of arrival, and the next turn starts when the one before it has settled. What still waits when the process closes is taken by no turn.

**An `emitted` for a process** is an emission that its work made outside a turn (§2), as the work of a mounted process makes every one of its own. It is judged by law 5 like any emission, and one that is taken is a token on its port, with the tag that the foundations give it (§2.1). One that is refused because its port is at its cap asks `stop_emitting`, as a call's does (§5.7), so that the work is told that the port takes no more. One on a port that closes ends the firing as a turn's closing emission does: the firing's timers are cancelled, and where a job of the process is at work, a turn or the work of a mounted process, the step asks `cancel` for it. That job's settlement then finds a firing that is closed, and changes nothing (§5.9).

### 5.5 A timer that fires

| The timer is | The step |
|---|---|
| a wait's | settles the firing as succeeded, and emits on `main` |
| an approval's window | closes an approval node on `timed_out`, or is an event for the next turn of the process that asked for the approval; and asks `withdraw` |
| a collect's `straggler` | fires the collect with what has settled, and cancels each item's firings that have not settled (§5.9) |
| a held firing's | fails the firing with its last error |
| a process's own | is an event for the process's next turn |

A timer that fires for a firing that is closed changes nothing.

### 5.6 An answer

`answered` closes an approval node on `approved` or on `rejected`, with who answered, their comment and `now`. Of an approval that a process asked for, it is an event for the process's next turn, with the same. Either way it asks `cancel_timer` for the approval's window. A held firing's answer is §5.3's.

A question (§5.11) has answers of its own: `provided`, with a value, and `declined`. Its event holds which, and the value. An `answered` that gives a question a value which does not pass its `answer_schema` changes nothing: the question stays open and its window runs on. The step says that the answer did not count, with the violation (§1), and whoever answered is told it ([API](api.md) §7.1). An `answered` that gives a question `approved` or `rejected`, or any other approval `provided` or `declined`, changes nothing either, as an answer to an approval that is not open does (§5.9).

### 5.7 A call and its run

An `emitted` for a call's port is judged by law 5 like any emission. One that is taken is a token on that port, with the tag that the foundations give it (§2.1). One that is refused because the port is at its cap asks `stop_emitting`, and the called run then takes `emitting_stopped`: its later emits of that name are handed to no one.

`called_run_ended` closes the call: on `completed`, with the called run's output, where that run ended as `completed`; and on `failed` in every other case, with an error whose error type says which (kinds §5). When a call's firing is cancelled, or the run ends while the called run is live, the step asks `stop_run`.

### 5.8 Messages

A message for one of the run's receives gets its verdict as the foundations say (§2.5). A message for a process gets one of four of the same verdicts: the run has ended or was asked to stop; the run has no such receive, which is the verdict where no open firing of that process takes a message of that name; its payload does not pass the schema that the process's kind declares; it is a duplicate. Any other is admitted. It is an event for the process's next turn, or, where the process is mounted, the step asks `send` for it, and the message is its work's to take.

A message edge sends at most once for each tag, in the step in which its port becomes active under that tag (foundations §2.5). The step asks `send` where the edge's guard holds, its payload can be worked out, and the called run is live. In every case it writes the edge's receipt.

### 5.9 What is closed

An occurrence for a firing that is closed changes nothing: an attempt that settles after its firing was cancelled, a called run that ends after its call was, an answer after the window ended. Of a job or an approval that a process asked for, an occurrence after its end changes nothing, though its firing is open: an answer after the window ended, or the window after the answer.

Where a collect fires before every item's work has settled, by its deadline or because its tolerance is broken (kinds §3), each firing of those items that has not settled is cancelled. For each, the step asks `cancel` for each of its jobs at work, `cancel_timer` for its timers, `stop_run` for its called run and `withdraw` for each of its open approvals, and a held firing among them is held no longer.

### 5.10 The end

After each step the machine asks whether the run is quiet: nothing is ready, and nothing is open, which is to say no job, no timer, no process, no called run, no approval and no held firing (law 9). A quiet run ends. Its final status is the first that applies of the foundations' list (§2.3), and where it is `completed` the machine works the output out (document §6). An output that cannot be worked out makes the status `failed` (foundations §2.3). The step asks `finish`.

On `stop_requested` the run ends in that step, as `cancelled`. The step asks `cancel` for each job at work, `cancel_timer` for each timer, `stop_run` for each called run and `withdraw` for each approval, settles each firing as the foundations say (§2.3), and asks `finish`. A second request changes nothing.

Once a run has ended, an occurrence changes nothing. A message alone still gets its verdict, which says that the run has ended (foundations §2.5).

### 5.11 What a process asks for

A turn of a process may ask for jobs and for approvals in its result ([worker](worker.md) §3), each with an id that the turn gives it. No two of a firing's asked jobs have one id, and no two of its asked approvals. A result that asks for a job of a kind which the node does not name in the field that its kind's manifest marks with `node_kinds` (manifest §3), or that gives an id which the firing's asked jobs, or its asked approvals, already hold, or which two of the result's own jobs, or two of its own approvals, share, does not pass: the attempt fails with `result.violated` (§5.3), and the violation points at that kind or that id in the result.

**An asked job** is of the kind that the turn gives, and the node's item for that kind is the one that names it. Its configuration is the item's `with`, as it was resolved when the firing started (§5.2), together with the `with` that the turn gives. What the turn gives is a value, and nothing in it is resolved. The job's secrets are those that the item's `with` reads, at their positions in the configuration (worker §2), and it acts under the item's connection (providers §3). Where the turn's `with` gives a field that the item's gives, or a position that the kind's manifest says takes a secret alone ([manifest](manifest.md) §2), or the configuration does not pass the kind's `config`, the job ends at once with `config.violated` as its error, and the violation points at that field or at what did not pass. Otherwise the step asks `run` for attempt 1. Each attempt settles as an attempt at an effect's work does (§5.3), by the kind's manifest: its result is held to the schema of the kind's `main`, and its `retry` decides, with the values of document §2 where it says nothing. Where no other attempt is made, the job ends with its last error. It is never held, whatever its manifest's `exhausted` says.

**An asked approval** is given its `title`, its `context` and its `window_seconds` by the turn, with what kinds §6 gives those fields of an approval node: their meaning, their bounds, and the value where one is left out. Each is a value, and nothing in it is resolved. The step asks `ask`, and `set_timer` for its window, the machine's timer `window` (§4).

**A question** is an asked approval that its turn gives an `answer_schema` too. The schema is held to what a schema in a document is held to (types §2.1). A result with one that is not so does not pass, as one with an id that the firing's asked approvals already hold does not: the attempt fails with `result.violated`, and the violation points at the schema. What this page says of an asked approval it says of a question, which differs in its answers alone (§5.6): a person gives it a value that passes the schema, or declines it. The `ask` carries the schema, and the state keeps it while the question is open (§7), so that the step which takes an answer validates its value.

**Each end is an event.** An asked job's result or its error, an answer to an asked approval (§5.6) and the end of its window (§5.5) are each an event for the process's next turn (§5.4).

**The firing's close ends them.** Where a firing closes, in any way, the step asks `cancel` for each job that it asked for and that is at work, and `withdraw` for each approval that it asked for and that is open.

## 6. The order of a step's commands

The foundations fix the order of what a step sends and fires (§2.4). Where the order below goes by the names of timers, it is the order in which the canonical form writes an object's keys (document §1). The whole order of one step's commands is:

1. what answers the occurrence for its own firing, in this order: where its process closed, the `cancel` of its own job that was at work when an `emitted` closed it, and then of each job that it asked for and that was at work, in the order in which it asked for them; the `cancel_timer` of a window or a hold that was answered, and where a process closed, of its timers in the order of their names, and of one name in the order of their numbers, but for the windows of the approvals that it asked for, which come after them in the order in which it asked for those approvals; the `withdraw` of an approval whose window ended, and of each approval that a process which closed had asked for and that was open, in the order in which it asked for them; where a turn did not close its firing, the timers that it cancelled and then those that it set, then the `run` of each job that it asked for, and then, for each approval that it asked for, its `ask` and then its `set_timer`, the timers, the jobs and the approvals each in the turn's order; a held firing's `set_timer`; the next attempt's `run`, or the process's next turn; the `send` of a message to the work of a mounted process; a `stop_emitting`;
2. what the step ends in other firings, where a collect fires early or the run is asked to stop: in the order of the document's nodes, and for one node in the order of its tags (foundations §2.4), each firing's `cancel`s, then its `cancel_timer`s, its `stop_run` and its `withdraw`s. Its `cancel`s are its own job's first, and then those of the jobs that it asked for, in the order in which it asked for them. Its `cancel_timer`s are those of its timers in the order of their names, and of one name in the order of their numbers, but for the windows of the approvals that it asked for, which come after them in the order in which it asked for those approvals. Its `withdraw`s come in the order in which it asked for the approvals;
3. the messages that the step sends, in the order of the document's message edges;
4. the firings that it starts under the root tag, in the order of the document's nodes, each with the commands of §5.2;
5. the firings that it starts under other tags, tag by tag;
6. the collects that it fires;
7. `finish`, where the run ends.

## 7. The state

A run's state is one value. It holds:

- the edition, and the revision that the run started from;
- the run's id, its space and the instant at which it started; the input, the trigger, and the caller where the run was called;
- every firing, by its key, with its phase, the ports that it made active, and its error;
- the log of tokens, each with its id, node, port, tag and payload;
- every id that was taken, so that a duplicate is known;
- what is open: each job, timer, called run, approval and held firing, by its key; with a timer, the instant at which it was set and the instant that it is set to; and with an open question its `answer_schema`;
- for each job that is open, and for the job of each held firing, the number of its newest attempt, and how many of its attempts §5.3 counts;
- for each open firing whose work a worker does, its configuration as it was resolved when the firing started, and for each open job that a process asked for, its configuration (§5.11);
- for each firing of a process, the ids that its turns gave the jobs and the approvals that they asked for, in the order in which they asked for them;
- for each process that takes turns, the state that it keeps, and the events that wait for its next turn;
- for each receive, how many messages it has admitted, and each message's verdict;
- each receipt of a message edge;
- the request to stop, where there is one, and the run's status.

A *snapshot* is that value, saved. A snapshot and the occurrences recorded after it give the state that all of the run's occurrences give (law 2), which is how a long run goes on from a snapshot where its occurrences are cut (foundations §2.6). The machine puts no secret's value in the state (law 17): a configuration that reads a secret is kept with that position empty, and with the name and the position of each of its reads beside it, those inside the field that its kind's manifest marks with `node_kinds` among them. It is handed over so, save that a turn's command names no secret that worker §2 keeps from a turn (§3), and the worker's library, or the library of a mounted process, puts the value in where the work is done ([worker](worker.md) §2, §5).

## 8. Words

These add to the words of the pages that this one builds on.

| Word | Meaning |
|---|---|
| **step**, of the machine | one call of the machine: one occurrence taken in, and everything that it makes ready fired |
| **turn** | one piece of a process's work: the state and one event go in, and the state, emissions, timers, and the jobs and the approvals that it asks for come out |
| **event**, of a process | what one turn takes (§5.4) |
| **asked**, of a job or an approval | one that a turn of a process asked for (§5.11). The command `ask` opens every approval, an approval node's too, and the record's field `asked` holds what every approval asks a person: its title and its context, and a question's `answer_schema` (record §2.2, §2.7) |
| **reached**, of a firing | its phase together with what that phase holds: the ports that a firing which succeeded made active, and the error of one that failed (§7). The phase is the name alone |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| signal, activity, child workflow | an occurrence, a job, a called run or the work of a mounted process: the words of one runner are that runner's, and the [Temporal runner](temporal.md) page says its own |
| queue, of work | what is ready, which the machine works out from the state |
| idempotency key | key |

## Why

**Why one function, and the start an occurrence.** A run's state is what applying its occurrences gives. With a second function for the start, there would be two ways into a state and two things to keep the same on every runner. The start is the first thing that happened to the run, so it is the first occurrence.

**Why each attempt is an occurrence.** Whether another attempt is made is a decision, and a decision that each runner made for itself would be made three ways. In the machine it is made once, a rehearsal shows it, and the record says how many attempts a firing took.

**Why a command carries the instant before which work must not start.** The wait before another attempt could be a timer that the machine sets and waits for. That would be two more steps for each attempt, to say what one field says.

**Why a key is made of parts.** A key that is made at random differs from one runner to the next and from a run to its replay. One that is made of the run, the node and the tag is the same wherever the same occurrences are applied, and a person who reads it knows what it is the key of.

**Why an emit does not wait to learn whether it was taken.** The run knows who called it and which emits that caller reads, and it is told when one of those is at its cap. What it cannot know in the step is whether the caller's run took the payload. The command carries a key, so a runner hands it over until it is taken, and the caller's own record says what became of it.

**Why the record is no command.** A record is what a reader is shown of a state. A runner that wrote it only when told would have a second thing to keep in step with the state, and one that writes it from the state has none.

**Why a process takes one turn at a time.** A turn reads the state that the turn before it left. Two turns at once would each read the same state and one would overwrite the other, and the process's author would have to think about an order that the machine can simply give.

**Why a question is an asked approval, and no wait of its own.** It is asked, kept, timed, listed and withdrawn as an asked approval is. A second kind of wait would state each of those rules twice, and give a run a seventh kind of thing that may be open (law 9). What differs is what a person may answer, so the difference is stated of the answer alone.

**Why an answer's value is validated in the step that takes it.** Whoever gave it is still there to give another, so a value that does not pass costs one more answer and no turn. And a turn then never takes a value that its own question's schema refuses. The answer that did not pass takes no id (§2): an answer's id holds the approval's key and nothing else, so the next answer would otherwise be its duplicate.

**Why the work of a mounted process is a job.** It is work that a runner asks someone to do, under a key, and that ends once, which is what a job is. So the machine starts it with `run`, ends it with `cancel` and learns of its end by `attempt_settled`, and has no command and no occurrence that is for it alone. What differs is said in three places: it is tried once, all that it gives it emits outside a turn, and a message for it is sent on at once where a process that takes turns would keep it for its next one.
