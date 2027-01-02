# A scenario

The file with which a workflow is rehearsed: what a scenario states, what a rehearsal answers in place of a node's work, how its clock moves, what a scenario may expect, and what a rehearsal gives back. The words are those of [rehearsals](rehearsals.md). The machine that a rehearsal drives is the [machine](machine.md) page's, unchanged, and what it writes is a [record](record.md).

## 1. The file

A scenario is one file. Like a document, it is JSON in UTF-8, and no object in it names a key twice (document §1). It is an object with these fields:

| Field | What it holds | |
|---|---|---|
| `scenario` | the version of this format, which is `1` | required |
| `name` | the scenario's name, by which a result names it | required |
| `description` | what the scenario shows, for whoever reads it | |
| `document` | the path of the document that is rehearsed, from the scenario's own folder | required |
| `space` | the name that the source `space` reads (document §4). It is `rehearsal` where left out | |
| `at` | the instant at which the run starts (types §2.6). It is `2000-01-01T00:00:00Z` where left out | |
| `trigger` | the id of the trigger that the run starts from. A document with one trigger needs none | |
| `event` | the trigger's event. It is an empty object where left out | |
| `stand_ins` | what is answered for a node's work, by the node's id (§2) | |
| `arrivals` | what reaches the run from outside while it runs (§3) | |
| `expect` | what must have happened (§5) | |

Every field is one that something reads, as in a document: a field that this page does not name is refused.

For a document whose node `pick` is a `shop.pick@1` and whose node `refund` is a `shop.refund@1` (manifest §1, §3):

```json
{
  "scenario": 1,
  "name": "an order that nobody picks is refunded",
  "document": "../returns.json",
  "event": {"order_id": "o1", "cents": 500},
  "stand_ins": {
    "pick": {"emits": [{"after_seconds": 259200, "port": "expired"}]},
    "refund": {"attempts": [
      {"error": {"type": "shop.busy", "message": "The desk is closed.", "retryable": true}},
      {"output": {"refund_id": "r1"}}
    ]}
  },
  "expect": {
    "status": "completed",
    "tokens": [
      {"node": "pick", "port": "expired"},
      {"node": "refund", "port": "main", "holds": {"/refund_id": "r1"}}
    ]
  }
}
```

**The document is checked first, beside the lock file of its own folder** (manifest §5), and a rehearsal runs the checked graph with the manifests of the kinds that it names. A rehearsal needs nothing else: no code, no worker and no server.

**The run that is rehearsed** has the id `rehearsal`, the revision that its document and those manifests make (deployments §1), the depth 0 and no caller. Where a record names who acted, by starting the run, by sending a message or by answering, a rehearsal's names `rehearsal`. So what an expression reads of `run`, of `space` and of `now` is the same each time the scenario is rehearsed.

**The start is judged as any start is,** by the steps `event`, `key` and `input` (starts §2). The step before them finds a live workflow, and a rehearsal has its document already. The trigger may be of any kind: for one at the door the event is the request's body, with no sender to prove, and for a provider's it is the event that the provider would hand in (providers §7). A start that is refused makes no run, and the rehearsal says so (§6).

## 2. Stand-ins

A rehearsal does none of a kind's work. Where the machine asks for work, the rehearsal answers from the node's stand-in, and each firing of the node is answered from that one stand-in.

| The node is | Its stand-in says | Where the scenario gives none |
|---|---|---|
| an effect | how each attempt at its work ends | the first example of the kind's manifest is the output of every attempt (manifest §4) |
| a placeholder | as an effect's | its `example_output` is (kinds §8) |
| a process | what the firing emits, and when | the first example of the kind's manifest is its one emission, as the firing starts |
| a call | what the called run emits, and how it ends | the rehearsal stops there (§6) |

An approval node's approval is answered by an arrival (§3). The machine does every other node's work itself, and such a node takes no stand-in.

**An effect's stand-in** is one answer, or the field `attempts` with a list of at least one. An answer is an object with exactly one of two fields:

| Field | What it holds |
|---|---|
| `output` | the payload that the attempt gives for `main` |
| `error` | the failure that the attempt ends in, written as a worker writes one (worker §3) |

Attempt 1 takes the list's first answer, attempt 2 its second, and an attempt past the list's end takes its last. An attempt's number never repeats for a job (machine §4), so a held firing that is run again goes on down the list. Each attempt is answered at the instant from which it may start, so a wait before another attempt passes on the held clock, and the work itself takes no time.

A stand-in may give, by its `type`, one of the errors that the engine, the worker's library and a provider make ([errors](errors.md) §3.1). A rehearsal has no worker to lose and no deadline to pass, so it shows such a failure only where the scenario says it. An `error` of a type with which the engine or a runner fails an attempt (machine §2) settles the attempt as a failure that the engine made, which the machine takes as it stands. Any other settles it as a failure that a worker gave, which the machine validates (errors §4).

A scenario is refused where a stand-in's `error` names an error type that an attempt of its node cannot fail with, or holds details that do not pass (errors §5). It is refused also where an `error` that settles as one that the engine made does not say of another attempt what its type's row says (errors §3.1): `retryable` as the row has it, and no `retry_after_seconds`. The row of `failure.violated` alone leaves both to the failure, and a stand-in of that type may say either and name a wait.

**A process's stand-in and a call's** is the field `emits`, a list. Each of its entries is an object:

| Field | What it holds | |
|---|---|---|
| `port` | the port that the firing emits on | required |
| `payload` | what it emits there. Left out, it is an empty object | |
| `after_seconds` | how long after the firing started, 0 or more. Left out, it is 0 | |

For a process, `port` is one of the node's ports, `failed` among them, where the payload is an error (errors §1). For a call it is `completed`, where the payload is the called run's output; `failed`, where the payload is the called run's error, and that run is taken to have ended as `failed`; or the name of an emit that the call has a port for. An emission on a port that closes ends the firing (machine §5.4, §5.7), and a stand-in that has none leaves its firing open.

A rehearsal starts no run for a call, so it shows none of the four ways in which a call fails before its run exists (kinds §5).

**A stand-in's payload is held to its port.** A scenario is refused where an `output`, or a `payload`, does not pass the schema of the port that it is for, as the check works that schema out for the node (types §2.2), or a value's bound ([bounds](bounds.md) §1). A call's ports are the exception, for the schema alone. What `completed` and an emit's port give is stated by the callee (types §2.7), and a rehearsal has the caller's document alone: a payload there is held to no schema, and one on `failed` to the form of an error (errors §1). Of an entry whose `port` its node does not have, the refusal names the port, and the payload is held to a value's bound alone, since nothing states a schema for it (§6).

## 3. Arrivals

`arrivals` is a list. Each entry is an object with `after_seconds`, counted from the run's start, 0 or more, and 0 where left out, and exactly one of three fields. Each of the three is named after a call of the API, and holds what that call takes (api §7.1), without `run`. It holds nothing of an approval that a process asked for either, since a rehearsal takes no turn (§4): no `id` that names one, and neither a question's two answers nor its `value`:

| Field | What reaches the run | It holds |
|---|---|---|
| `message` | a message, for a receive or for a process | `receive`, or `node`, `tag` and `name`; `payload`; and `id`, which is the entry's number in the list, from 1 and as text, where left out |
| `answer` | a person's answer, to an approval or to a held firing | `node`, `tag`, `answer`, and `comment` |
| `stop` | a request to stop the run | an empty object |

A `tag` is written as a record writes one (record §2.2), and is the root tag where left out.

The rehearsal gives the machine the occurrence that the call would record: `message`, `answered` or `hold_answered`, or `stop_requested`. The run judges it as it judges any, and what the rehearsal gives says what the call would have been answered (§6). So an arrival may be one that the run refuses: a message that does not pass its receive's schema, a second message with one id, an answer to an approval that is not open.

An approval that no arrival answers waits until its window ends, and its node closes on `timed_out`. A message for a process gets its verdict as any does (machine §5.8), and one that is admitted is taken by no turn (§4).

## 4. The clock, and the order

The held clock starts at `at`. No clock moves it: it goes to the next instant at which something is *due*, and to no other.

An arrival is due at the run's start and its `after_seconds`. Every `after_seconds` is added to its instant as seconds are added to any ([types](types.md) §2.6). Everything else is due because a command of the machine called for it:

| The command | What the rehearsal owes for it | Due |
|---|---|---|
| `run`, for an attempt at an effect's work | `attempt_settled`, with that attempt's answer | at the instant from which the attempt may start |
| `run`, for a process's first turn, or for the work of a mounted process | an `emitted` for each entry of the stand-in, which the machine takes as an emission that the process's work made outside a turn (machine §5.4). The job itself is handed to no one: it stays open until the firing closes, when the machine asks `cancel` for it, and a process that takes turns takes none | at the instant of the command and the entry's `after_seconds` |
| `start_run` | no run is started. For each entry of the stand-in: on the port of an emit, an `emitted`; on `completed` or on `failed`, a `called_run_ended` | at the instant of the command and the entry's `after_seconds` |
| `set_timer` | `timer_fired`, unless `cancel_timer` names the timer first | at the timer's instant |
| any other | nothing | |

An `emitted` of a stand-in carries, as the id that its emitter gave, the canonical form of the list of its firing's key and the entry's number in the stand-in's list, from 1, which is 1 where the kind's example is the firing's one emission (§2). Like any emission's, its id is written with the word `arrival` first (machine §2). A rehearsed run has no caller, so its emits are handed to no one (kinds §5).

The rehearsal takes what is due soonest, sets the clock to its instant, and gives the machine the occurrence with that instant as `now`. Of two things that are due at one instant, the one that was owed first goes first. Every arrival is owed before anything that a step calls for, the start's own step too, and arrivals among themselves in the list's order. What a command calls for is owed from the step that asked for it, in the order of that step's commands (machine §6), and for one command in the order of the stand-in's list.

So a wait of thirty days, the window of an approval and the pause before another attempt each pass in one move of the clock.

## 5. Expectations

`expect` is an object with up to three fields:

| Field | What it holds |
|---|---|
| `status` | the run's status when the rehearsal stops: `completed`, `failed`, `cancelled`, or `running` |
| `tokens` | a list of tokens that the run must have emitted, in this order |
| `receipts` | a list of receipts that the run's message edges must have written, in this order |

**An entry of `tokens`** is an object with `node`, required, and with `port` and `holds` where the scenario cares for them. `holds` is an object whose keys are JSON Pointers (RFC 6901) and whose values are what the token's payload must hold there. A token fits the entry where its node is the entry's, its port is the entry's where the entry names one, and at each pointer its payload holds a value equal to the entry's (types §2.6). A pointer that leads nowhere in the payload equals nothing.

**An entry of `receipts`** is an object with `edge`, the message edge's id, and `receipt`, the name that the foundations give it (§2.5). A receipt fits where both are its own.

**A list is read against the record in order.** The record keeps tokens in the order in which the machine took them, and receipts in the order in which it wrote them (record §2.4, §2.5). The first entry is matched by the first token that fits it. Each later entry is matched by the first token that fits it after the match of the entry before. An entry that no token fits is a difference, and the entry after it is tried from where that one was. Other tokens may stand between two matches: a scenario says what it cares for, and no more. `receipts` is read the same way.

A scenario with no `expect` has no difference to find. It is rehearsed to see what happens.

## 6. What a rehearsal gives

**A scenario that does not fit its document is refused, and nothing is rehearsed.** The refusal says what the first of the items below that the scenario does not meet finds, items 3 to 5 being read as one: each thing by its reason, which is named below beside its cause, with a JSON Pointer into the scenario, and of item 1 with the place that the check's finding or the violation gives. A scenario does not fit where:

1. no value can be read from its file, as the check reads one (§1, [bounds](bounds.md) §1), and then the refusal carries the check's findings of the file (`file_refused`); or it is not the object that §1 states, or a field holds what this page does not allow there, and then the refusal carries the one violation that describes the scenario as a value ([types](types.md) §2.5) (`malformed`);
2. its document cannot be read (`document_unreadable`), or the check refuses it, and then the refusal carries the check's findings (`document_refused`);
3. it names no trigger where the document has several (`trigger_not_named`), or one that the document does not have (`unknown_trigger`);
4. a stand-in is for a node that the document does not have (`unknown_node`), or for one that takes none (`stand_in_not_taken`); is an effect's where its node stays open, or the other way round (`stand_in_of_another_shape`); names a port that the node does not have (`unknown_port`); or holds a payload that does not pass its port's schema or a value's bound ([bounds](bounds.md) §1) (`payload_refused`), or an `error` that names an error type that an attempt of its node cannot fail with, that holds details that do not pass, or that says of another attempt what the row of its error type does not (`error_refused`; §2, errors §5);
5. an expectation names a node (`unknown_node`), a port (`unknown_port`) or a message edge (`unknown_edge`) that the document does not have.

An arrival is held to its form, and a message's payload to a value's bound ([bounds](bounds.md) §1), and neither to anything else, since the run judges it (§3).

Of items 3 to 5 the refusal says each thing: in the order of the scenario's fields (§1), and within an object that this page states in the order of its fields; the entries of a list in the list's order; and stand-ins in the order of their nodes' ids, compared byte by byte. Where the scenario names no trigger and the document has several, that is said where `trigger` would stand.

**A rehearsal stops in one of four ways,** and its result is an object that says which:

| Field | What it holds |
|---|---|
| `scenario` | the scenario's name |
| `stopped` | `ended`, where the run ended. `waiting`, where the run is live and nothing more is due: its record says what it waits for (record §2.6). `unanswered`, where the machine asked for the work of a node that has neither a stand-in nor an example. `refused`, where the start was refused |
| `node` | beside `unanswered`, the node's id |
| `refusal` | beside `refused`, the step at which the start was refused and its violation, as a start's refusal says both (starts §2) |
| `arrivals` | for each arrival that was made, in the list's order, what its call would have been answered (api §7.1): the reply's fields, or the reason of its refusal. Where every arrival was made, each answer is of the scenario's entry at the same place. Beside `unanswered` some may not have been made: the list is then the shorter one, and answers as many arrivals as it holds, those that were due soonest, and of two due at one instant the earlier in the scenario's list (§4). Beside `refused` none was made, and the list is empty |
| `record` | the run's record as it stands when the rehearsal stops (record §2), with the held clock's instants. No job of it is handed out, since a rehearsal has no worker (§2): an attempt names none and has no `handed_out_at`, and where an attempt at an effect's work has ended, its `ended_at` is its `ready_at`. It is not kept as a run's record is (record §5), so it has no `expires_at`. A start that was refused has none |
| `differences` | each way in which what happened is not what was expected |

**What a rehearsal gives, and a scenario's refusal, change by adding alone.** A later release may add a field to either, and a reader ignores a field that it does not know, as the reader of a line does ([command line](cli.md) §3). A later release may add a rule of a finding too, and a reader takes a finding whose rule it does not know by its `at` and its `message` ([types](types.md) §3). A scenario is read exactly: a field that this page does not name is refused (§1).

Where the run ends while arrivals are still due, the rehearsal makes each of them at its instant, and each is answered as the API answers it of a run that has ended. Then it stops.

Expectations are read where the rehearsal stopped as `ended` or as `waiting`. Where it stopped as `unanswered` or as `refused`, it met what it could not go past: it compares nothing, and `differences` is empty.

**A difference** is an object with three fields: `at`, a JSON Pointer to the expectation in the scenario; `expected`, what the scenario holds there; and `found`:

| The expectation | `found` |
|---|---|
| `status` | the run's status |
| an entry of `tokens` | where a token of the entry's node, on the entry's port where it names one, came after the point from which the entry was tried: the first such token's port, and what its payload holds at each of the entry's pointers. Nothing where there was none |
| an entry of `receipts` | where the edge wrote a receipt after that point: the first such receipt's name. Nothing where there was none |

**A scenario passes** where its rehearsal stopped as `ended` or as `waiting` and found no difference.

## 7. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Held by |
|---|---|---|
| N1 | **The same scenario, the same rehearsal.** One scenario, with one document and one lock file, gives the same whenever and wherever it is rehearsed | the rehearsals' suite, which rehearses each of its scenarios twice and compares what the two give, in their canonical form; `the_same_scenario_gives_the_same_each_time_it_is_rehearsed` |
| N2 | **A rehearsal stops.** Every rehearsal stops in one of §6's four ways, after no more occurrences than its document's bounds, its stand-ins and its arrivals allow (foundations §2.6) | a suite over generated graphs and scenarios; so far `a_rehearsal_stops_after_no_more_occurrences_than_its_document_allows`, over generated documents of transforms, switches, waits, and effects and mounted processes with their stand-ins, counting each occurrence that the rehearsal gave the machine, one that asks for nothing among them (`a_step_that_asks_for_nothing_is_given_too`) |

L13 of the [foundations](foundations.md) holds a rehearsal to the two other runners: given the occurrences that a rehearsal gave its machine, each of them gives the same observations.

## 8. Words

The words of a rehearsal are rehearsals' own: scenario, stand-in, held clock, expectation, difference. This page adds three.

| Word | Meaning |
|---|---|
| **arrival** | here, something that a scenario has reach the run at a stated time: a message, a person's answer or a request to stop. The foundations say it of whatever reaches a run with an id of its sender's making, a message or an emission. So a stand-in's emission is an arrival in their sense and none in this one, and a person's answer the other way round |
| **due** | of an occurrence that a rehearsal owes its machine: the instant at which it is given |
| **pass**, of a scenario | its rehearsal stopped as `ended` or as `waiting`, and found no difference. A value passes a schema, which is the types page's sense |

"Answer" is said here in the plain sense too, of what a stand-in gives in place of a node's work, as the rehearsals page says it. The answer to an approval or a held firing is runs' word, and the arrival `answer` gives one.

Never said, with what is said instead:

| Not said | Said |
|---|---|
| stub, mock, fixture | stand-in |
| simulate, simulation | rehearse, rehearsal |
| virtual time, fake clock | the held clock |
| delivery, of what a scenario sends | arrival. A delivery is intake's word |
| assertion | expectation |
| failure, of a scenario | a difference; or that the scenario was refused, or that its rehearsal stopped as `unanswered` or as `refused` |

## Why

**Why a scenario names its document.** A scenario is of one document, and a file that says which can be read alone, moved with its document, and found by any tool without a rule about folders.

**Why a stand-in is by node.** Most scenarios say one thing of a node: what it gives. A stand-in for each firing would make every scenario name tags, which its author does not know before the run.

**Why an effect's answer takes no time.** What a scenario shows is which way a run goes, and an attempt that took a minute goes the same way as one that took none. Where time decides, it is a timer's or an arrival's, and both have their instants.

**Why a rehearsal takes no turn of a process.** A turn gives the state that its process keeps, which only the kind's code can make, and a rehearsal runs no code. What a graph sees of a process is its emissions, and a stand-in gives exactly those.

**Why a rehearsal starts no run for a call.** A caller's scenario is about the caller. Whether a caller and its callee fit is checked when both are deployed together (types §2.7), with both documents at hand, and a scenario of the callee rehearses the callee.

**Why arrivals are the API's calls.** They are what a person or a program does to a live run, so a scenario says them in the form in which they will be done, and the run judges them by the rules that it has for the real ones.

**Why the clock starts at a fixed instant.** A rehearsal that read the time would give a different record each day, and a payload that holds `now` could be expected by no scenario.

**Why a node without an answer stops the rehearsal.** An answer that the rehearsal made up would teach its reader something false, and a failure that it made up would send the run down a path that the scenario's author never chose. Stopping names the node, and the mend is one stand-in.

**Why expectations are of tokens, and in order.** What a run did is the tokens that it emitted, in the order in which the machine took them: which branch was taken, what a node gave, how often. A list that must be found in that order, with other tokens between, says the path that matters and survives a node added beside it.

**Why there is no expectation of a whole path as one hash.** A hash that differs says that something changed and not what. A scenario that cares for every token can list every token, and its difference then names the first that is missing.
