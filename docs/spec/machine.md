# The machine

What a run does with each thing that arrives: the one function that every runner drives, the occurrences that it takes, the commands that it asks for, and the keys by which a piece of work is known. This page builds on the [foundations](foundations.md) and uses their words, with those of [types](types.md), of [the document](document.md), of [the manifest](manifest.md) and of [the kinds](kinds.md). The foundations say what must be true of every run. This page says what goes in and what comes out, closely enough for a runner to be written against it.

## 1. The function

```
apply(graph, state, occurrence, now) → state, commands
```

- `graph` is a checked graph with the manifests that it names: a revision (manifest §5).
- `state` is the run's state, and nothing where the run has not started.
- `occurrence` is one thing that happened to the run (§2).
- `now` is the instant at which the runner recorded the occurrence. The runner keeps it with the occurrence, so that applying the record again gives the same answer.

The function reads nothing else (law 1). One call of it is a *step*. In a step the machine takes the occurrence in, and then fires every node that has become ready, and every node that those firings make ready, until no node is ready without another occurrence (foundations, statement 6). A node whose work the machine does itself settles inside the step: a trigger, a transform, a choice, a map, a collect.

A run keeps one *edition* from its start, and its state names it. This page states edition `1`.

## 2. Occurrences

Every occurrence carries an id, and an occurrence whose id was already taken changes nothing (law 4). There are ten kinds:

| Occurrence | What happened | What it carries |
|---|---|---|
| `started` | the run started | the trigger's id, the event, the input, and the run's caller where it was called: the caller's run, node, tag and depth, and the names of the emits that the caller has a port for |
| `attempt_settled` | an attempt at a firing's work, or at one turn of a process, ended | the job's key, the attempt's number, and its result or its failure |
| `timer_fired` | a timer's time came | the timer's key |
| `emitted` | a firing that stays open emitted, outside a turn | the firing, the port, the payload and the emission's id |
| `called_run_ended` | the run that a call started ended, or could not be started | the call's firing, how it ended, and the output or the error |
| `emitting_stopped` | the run's caller said that its port for one of the run's emits is at its cap | the emit's name |
| `message` | a message arrived for the run | the message's id, the receive's name or the process's firing and the message's name, the payload, and who sent it |
| `answered` | a person answered an approval | the approval's firing, the answer, who gave it and their comment |
| `hold_answered` | a person answered a held step | the firing, whether to run it again or to fail it, and who answered |
| `stop_requested` | the run was asked to stop | who asked |

**A start is judged before the run exists.** The same pure code that the machine is made of judges it: the event against the trigger's schema, the trigger's mapping, and the input against the workflow's input schema (types §2.5). A start that does not pass is refused, and no run exists. One that passes becomes the run's first occurrence.

**A result** of an attempt at an effect's work is the payload for `main`. A result of a turn is three things: the state that the process keeps, the emissions that the turn made, in order, and the timers that it set and cancelled. **A failure** is an error, with whether another attempt may be made and how long to wait first, where the worker says so.

**An `emitted`** comes from a called run, for each of its emits that the call has a port for, and from a process whose work runs outside the engine's own turns.

## 3. Commands

A command asks the runner for one thing, and carries a key (§4), so that carrying it out twice counts once.

| Command | What it asks for | What it carries beside its key |
|---|---|---|
| `run` | one attempt at a firing's work, or at a turn | the kind and its version, the attempt's number, what the work is given, the names of the secrets that it reads, how long it may take, and the instant before which it must not start |
| `cancel` | that a job still at work be told to stop | |
| `set_timer`, `cancel_timer` | a timer, and its end | the instant |
| `start_run` | a run of another workflow | the workflow's name, the arguments, and the caller: this run, the call's node and tag, and the depth |
| `stop_run` | that a called run be asked to stop | |
| `send` | a message to a called run | the receive's name and the payload |
| `emit_to_caller` | that an emit's payload be handed to the run's caller | the emit's name and the payload |
| `stop_emitting` | that the emitter of a port at its cap be told so | the port |
| `ask`, `withdraw` | an approval's request, and its end | the title, the context, and the instant at which the window ends |
| `finish` | the end of the run | the final status, and the output or the error |

What an attempt at an effect's work is given is the node's configuration with its reads resolved. What a turn is given is the state that the process keeps and one event: its start, with the configuration; a message of its own; or one of its timers.

**The record is no command.** A runner writes a run's record from the state after each step. What a record holds is not this page's to say.

## 4. Keys

No key is made at random. Each is made of parts, in this order, and two runners that take the same occurrences make the same keys:

| Key of | Its parts |
|---|---|
| a firing | the node's id and the tag |
| a tag | nothing, for the root tag; or the node, the port and the id of what was taken on it: an item's index, an emission's id, a message's id |
| a job | the run's id, the firing, and for a process the turn's number, from 1 |
| a timer | the run's id, the firing, and the timer's name |
| a called run | the run's id and the call's firing |
| a message that a message edge sends | the run's id, the message edge's id and the tag |
| an emission that an emit hands over | the run's id and the emit's firing |
| a stop of an emitter | the called run's key, or the job's, and the port |

Every attempt of one job carries the job's key. So work that a worker makes safe to repeat by that key is done once, however many attempts are made (law 5 holds the machine to one firing; the key holds the world to one effect).

A timer's name says what it is for: `wait` for a wait node, `window` for an approval, `straggler` for a collect, `hold` for a held step, and for a process the name that its turn gave.

## 5. What a step does

### 5.1 The start

On `started` the trigger that the occurrence names fires, succeeds, and emits its event on `main` with `now` as the instant at which it was taken. The workflow's other triggers settle as skipped (document §5). Then the step goes on as any other.

### 5.2 A firing that starts

A node fires under a tag once its join is satisfied there and its own guard holds (foundations §2.2). What the step then asks for depends on the node:

| The node is | The step |
|---|---|
| a trigger, a transform, a choice, a map, a collect | does the work itself, and settles the firing |
| an effect | asks `run` for attempt 1 |
| a process | asks `run` for turn 1, with its start as the event |
| a wait | asks `set_timer` |
| a call | asks `start_run` |
| an approval | asks `ask`, and `set_timer` for its window |
| an emit | asks `emit_to_caller` where the run has a caller with a port of that name whose emitting has not been stopped, and settles the firing either way |

A node's configuration is resolved as its firing starts. One that cannot be resolved, or that does not pass its kind's schema, fails the firing, and nothing is asked for (types §2.5).

### 5.3 An attempt that settles

A result is validated against the schema of its port (types §2.5), and a result that does not pass is a failed attempt. On a result that passes, an effect's firing succeeds and emits on `main`.

On a failed attempt the node's `retry` decides (document §2). Another attempt is made where the failure allows one, its error's type is not among `non_retryable_error_types`, and fewer than `attempts` have been made. The step then asks `run` again, with the next number and with the instant before which it must not start: `now` and the wait, which is `first_seconds` before the second attempt and `factor` times longer before each one after. A longer wait that the failure itself names is taken instead.

Where no other attempt is made, the firing fails, or, where the node says `exhausted: hold`, it becomes a held step: the step asks `set_timer` for the hold's window, and the run waits for a person. `hold_answered` with "run it again" asks `run` for attempt 1 once more, under the same key. With "fail it", and when the window ends, the firing fails with its last error.

### 5.4 A turn that settles

The machine keeps the state that the turn gave, and then takes the turn's emissions in the order in which the turn made them, each by the rules of law 5. An emission on a port that closes ends the firing: the emissions after it are refused, and the firing's timers are cancelled. Then the timers that the turn cancelled are cancelled, and those that it set are set.

A process takes one turn at a time. A message of its own or a timer that arrives while a turn is at work waits in the state, in the order of arrival, and the next turn starts when the one before it has settled.

### 5.5 A timer that fires

| The timer is | The step |
|---|---|
| a wait's | settles the firing as succeeded, and emits on `main` |
| an approval's window | closes the approval on `timed_out`, and asks `withdraw` |
| a collect's `straggler` | fires the collect with what has settled, and asks `cancel` for each item's job still at work |
| a held step's | fails the firing with its last error |
| a process's own | is an event for the process's next turn |

A timer that fires for a firing that is closed changes nothing.

### 5.6 A call and its run

An `emitted` for a call's port is judged by law 5 like any emission. One that is taken is a token on that port, with a tag of its own at the root (foundations §2.1). One that is refused because the port is at its cap asks `stop_emitting`, and the called run then takes `emitting_stopped`: its later emits of that name are handed to no one.

`called_run_ended` closes the call: on `completed`, with the called run's output, where that run ended as `completed`; and on `failed` in every other case, with an error whose type says which (kinds §5). When a call's firing is cancelled, or the run ends while the called run is live, the step asks `stop_run`.

### 5.7 Messages

A message for one of the run's receives gets its verdict as the foundations say (§2.5). A message for a process gets one of the same verdicts, judged for the process's firing as for a receive: one that is admitted is an event for the process's next turn.

A message edge sends at most once for each tag, in the step in which its port becomes active under that tag (foundations §2.5). The step asks `send` where the edge's guard holds, its payload can be worked out, and the called run is live. In every case it writes the edge's receipt.

### 5.8 The end

After each step the machine asks whether the run is quiet: nothing is ready, and nothing is open, which is to say no job, no timer, no process, no called run, no approval and no held step (law 9). A quiet run ends. Its final status is the first that applies of the foundations' list (§2.3), and where it is `completed` the machine works the output out (document §6). An output that cannot be worked out makes the status `failed`. The step asks `finish`.

On `stop_requested` the run ends in that step, as `cancelled`. The step asks `cancel` for each job at work, `cancel_timer` for each timer, `stop_run` for each called run and `withdraw` for each approval, settles each firing as the foundations say (§2.3), and asks `finish`. A second request changes nothing.

## 6. The order of a step's commands

The foundations fix the order of what a step sends and fires (§2.4). The whole order of one step's commands is:

1. what answers the occurrence itself: the next attempt's `run`; a turn's timers, those cancelled and then those set, each in the turn's order; a process's next turn; a `stop_emitting`;
2. what the step ends: each `cancel`, `cancel_timer`, `stop_run` and `withdraw`, in the order of the document's nodes, and for one node in the order of its tags (foundations §2.4);
3. the messages that the step sends, in the order of the document's message edges;
4. the firings that it starts under the root tag, in the order of the document's nodes, each with the commands of §5.2;
5. the firings that it starts under other tags, tag by tag;
6. the collects that it fires;
7. `finish`, where the run ends.

## 7. The state

A run's state is one value. It holds:

- the edition, and the revision that the run started from;
- the input, the trigger, and the caller where the run was called;
- every firing, by its key, with its phase, the ports that it made active, its error, and how many attempts were made;
- the log of tokens, each with its id, node, port, tag and payload;
- every id that was taken, so that a duplicate is known;
- what is open: each job, timer, called run, approval and held step, by its key;
- for each process, the state that it keeps, and the events that wait for its next turn;
- for each receive, how many messages it has admitted, and each message's verdict;
- each receipt of a message edge;
- the request to stop, where there is one, and the run's status.

A *snapshot* is that value, saved. A snapshot and the occurrences recorded after it give the state that the whole record gives (law 2), which is how a long run goes on from a snapshot where its record is cut (foundations §2.6). The state holds no secret's value (law 17): a configuration that reads a secret is kept and handed over with the secret's name where its value would be, and the worker reads the value where the work is done.

## 8. Words

These add to the words of the pages that this one builds on.

| Word | Meaning |
|---|---|
| **step** | one call of the machine: one occurrence taken in, and everything that it makes ready fired |
| **turn** | one piece of a process's work: the state and one event go in, and the state, emissions and timers come out |
| **event**, of a process | what one turn takes: the process's start, a message of its own, or one of its timers |
| **result**, **failure** | what an attempt gave, or the error that it ended with |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| signal, activity, child workflow | an occurrence, a job, a called run: the words of one runner are that runner's |
| queue, of work | what is ready, which the machine works out from the state |
| idempotency key | key |

## Why

**Why one function, and the start an occurrence.** A run's state is what applying its occurrences gives. With a second function for the start, there would be two ways into a state and two things to keep the same on every runner. The start is the first thing that happened to the run, so it is the first occurrence.

**Why each attempt is an occurrence.** Whether another attempt is made is a decision, and a decision that each runner made for itself would be made three ways. In the machine it is made once, a rehearsal shows it, and the record says how many attempts a firing took.

**Why a command carries the instant before which work must not start.** The wait before another attempt could be a timer that the machine sets and waits for. That would be two more steps for each attempt, to say what one field says.

**Why a key is made of parts.** A key that is made at random differs from one runner to the next and from a run to its replay. One that is made of the run, the node and the tag is the same wherever the same occurrences are applied, and a person who reads it knows what it is the key of.

**Why the record is no command.** A record is what a reader is shown of a state. A runner that wrote it only when told would have a second thing to keep in step with the state, and one that writes it from the state has none.

**Why a process takes one turn at a time.** A turn reads the state that the turn before it left. Two turns at once would each read the same state and one would overwrite the other, and the process's author would have to think about an order that the machine can simply give.
