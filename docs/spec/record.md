# A run's record

What a reader is shown of a run: what its record holds, who writes it and when, what is never in it, how long it is kept, how runs are found, and how a reader keeps up with a run that is going on. This page is one of [runs](runs.md)' contracts. It builds on [the machine](machine.md), which says that a runner writes a run's record from the state after each step (§3); on the [foundations](foundations.md), which say that a record names who wrote the run's status (§2.3) and keeps each message's verdict (§2.5); and on [starting a run](starts.md), which says that a key names a run for as long as its record is kept (§3). Who may read a record, and who may delete one, is [access](principals.md)'s to say (§3).

## 1. A record

A run's *record* is what a reader is shown of the run. It is a reading of the run's state (machine §7), with what its runner saw beside it, such as the workflow's name and the start's key at the start, each step's instant, and the worker that an attempt was handed out to. It keeps what the state held and holds no longer, such as the configuration of a firing that has settled, and what an occurrence or a command carried that the state never kept: an earlier attempt's failure, a refused message's payload, what an approval asked.

A record is not what a run goes on from. A run goes on from the occurrences that its runner kept and from its snapshots (foundations, statement 3). No reader is shown those, and nothing that decides what a run does reads a record. So a record may be behind its run for a moment, and it is never ahead of it.

**The runner writes it,** first as the start is written, with the status `pending` ([local runner](local.md) §3, [Temporal runner](temporal.md) §2), and then after each step of the machine. The local runner writes it also as it hands an attempt out ([local runner](local.md) §4), which no step does. A runner's writes take effect in the order in which it made them: one that arrives after a later one changes nothing. A write that is lost is made good by a later one, and when a run has ended its record holds what its state held (R2).

**A record has a number.** It starts at 1, and goes up by one at every write that changes the record: a runner's, and a label that is put on the run (starts §1). Each part of a record says the number of the write that last changed it (§7).

## 2. What a record holds

### 2.1 Of the run

| Field | What it is |
|---|---|
| `run` | the run's id |
| `workflow` | the workflow's name |
| `revision` | the digest of the revision that the run started from (deployments §1) |
| `edition` | the edition that the run keeps, from its first step on ([versions](versions.md) §2) |
| `status` | `pending`, `running`, or how the run ended (§3). A reader that does not know a status and has to know whether the run has ended reads the run's record: the run has ended where the record holds `ended_at`, and is live otherwise |
| `written_by` | who wrote the status: `machine` or `runner` (§3) |
| `error` | where the run ended as `failed`: its error ([errors](errors.md) §3.3) |
| `trigger` | the id of the trigger that the run started from. Its firing's emission is the run's event of a trigger |
| `started_by` | the name of the principal that started the run, for a start by name. A run that a request at the door, a provider's event or a call started has none |
| `caller` | where the run was called: the caller's run, node, tag and depth |
| `key` | the start's key, where it had one |
| `labels` | the run's labels |
| `input` | the run's input |
| `output` | the run's output, where it ended as `completed` |
| `started_at`, `ended_at` | the instants at which the run started and ended |
| `stop` | where the run was asked to stop: who asked, and the instant |
| `open` | what the run waits for (§2.6) |
| `changed` | the record's number at the write that last changed these fields |
| `expires_at` | the instant at which the record's time is up (§5), once the run has ended |

The record's number (§1) is not one of the run's own fields: it is written beside the record's parts (API §7.1).

### 2.2 Of a firing

A record holds every firing of the run, each by its node and its tag:

| Field | What it is |
|---|---|
| `node`, `tag` | the firing's key (machine §4) |
| `phase` | the firing's phase (foundations §2.3) |
| `ports` | the ports that it made active |
| `config`, `secrets` | for a firing whose work is done outside the machine: its configuration as it was resolved when the firing started, and every read of a secret in it, as the state keeps both (machine §7). Each read is written as an item of a job's `secrets` is (worker §2) |
| `asked` | for an approval node: its title and its context as they were resolved (kinds §6) |
| `error` | where the firing failed: its error ([errors](errors.md) §1) |
| `attempts` | the attempts at its work (§2.3) |
| `turns` | for a process that takes turns: how many it has taken |
| `turn_totals` | for a process that takes turns: `settled`, how many of its turns have settled; and over those turns, `attempts`, how many attempts were made at them, `jobs` and `approvals`, how many of each their steps asked for, counted as a summary counts them (§2.8), and a model's tokens, `input_tokens` and `output_tokens`, each summed over those of them whose result held `model` (§2.8) |
| `called_run` | for a call: the id of the run that it started |
| `started_at`, `ended_at` | the instants at which the firing started and settled |
| `changed` | the record's number at the write that last changed the firing |

A firing that was skipped, or that failed because of what came before it, is there with its phase and nothing more. What a firing emitted is not in its own entry: each token is an entry of its own (§2.4).

### 2.3 Of an attempt

A firing's `attempts` are those at its job, in the order of their numbers, and for a process that takes turns those at its newest turn alone. So a process that takes turns for months keeps no more of them than an effect does. A job that a process asked for keeps all of its own (§2.7), and what each turn that settled did, its summary says (§2.8).

| Field | What it is |
|---|---|
| `attempt` | the attempt's number, from 1 |
| `worker` | the name and the build of the worker that it was handed out to (worker §3), where it was handed out to one |
| `ready_at` | the instant from which the attempt could be handed out: for a first attempt, the instant of the step that asked for it; for another, the instant before which it must not start, which its command carried (machine §3, §5.3) |
| `handed_out_at`, `ended_at` | the instants at which it was handed out and at which it ended. The Temporal runner writes neither a `worker` nor a `handed_out_at`, of an effect's attempt or of a mounted process's: Temporal hands an effect's attempt out, and does not tell the run's program so. An open job's `handed_out` is therefore always `false` in its records (§2.6) |
| `failure` | where it failed: the failure as the worker, the runner of a mounted process or the engine settled it ([errors](errors.md) §1) |

### 2.4 Of a token

A record holds every token of the run (machine §7), in the order in which the machine took them:

| Field | What it is |
|---|---|
| `id` | the token's id |
| `node`, `tag` | the firing that emitted it. A receive has no firing: a token that it emitted has the receive's node, and the tag that the token itself makes (foundations §2.1, §2.5) |
| `port` | the port that it was emitted on |
| `payload` | its payload |
| `at` | the instant at which the machine took it |
| `changed` | the record's number at the write that added it |

A token never changes (law 3).

### 2.5 Of a message, and of what a message edge sent

A record holds each message that arrived for the run while it was live (foundations §2.5):

| Field | What it is |
|---|---|
| `id` | the message's id, which its sender gave |
| `for` | the receive's name, or the process's firing and the message's name |
| `sender` | who sent it: a principal's name, or the run and the message edge that sent it |
| `verdict` | its verdict, by the name that the foundations give it |
| `at` | the instant at which the machine took it |
| `payload` | its payload. A message that a receive admitted has none here: its payload is that of the token that the receive emitted (§2.4) |
| `changed` | the record's number at the write that added it |

A message that arrives after the run has ended adds nothing (foundations §2.5).

A record holds each receipt too:

| Field | What it is |
|---|---|
| `edge`, `tag` | the message edge's id, and the tag that it sent under |
| `receipt` | whether the message was sent or why it was not, by the name that the foundations give |
| `at` | the instant |
| `changed` | the record's number at the write that added it |

### 2.6 Of what a run waits for

`open` lists what is open (law 9). Each entry says what it is in its own `open`, names its firing by `node` and `tag`, and gives its key in `key` (machine §4):

| `open` | What else it says |
|---|---|
| `job` | `kind`: the kind and version of the node, or of an asked job its own (§2.7). `handed_out`: whether an attempt is handed out, which a record that the Temporal runner writes never says (§2.3) |
| `timer` | `name`: the timer's name. `at`: the instant at which it is due |
| `called_run` | the called run's id |
| `approval` | the instant at which its window ends. Its firing says what is asked (§2.2), and an asked approval says it itself (§2.7) |
| `held_firing` | the instant at which its window ends. The firing's last attempt says why it is held |
| `process` | nothing more. It is a process that takes turns and has none at work: it waits for its next event |

A run that is live and whose `open` is empty is between two steps.

### 2.7 Of what a process asked for

A record holds each job and each approval that a turn of a process asked for (machine §5.11), each by its firing and the id that the turn gave it. An asked job:

| Field | What it is |
|---|---|
| `node`, `tag`, `id` | the firing that asked for it, and the id that its turn gave it |
| `kind` | its kind and version |
| `config`, `secrets` | its configuration and the secrets that it reads, as a job carries both (worker §2) |
| `attempts` | every attempt at it (§2.3) |
| `result`, `error` | how it ended: its result, or its error ([errors](errors.md) §1). One that ended because its firing closed has neither |
| `asked_at`, `ended_at` | the instants at which it was asked for and at which it ended |
| `changed` | the record's number at the write that last changed it |

An asked approval:

| Field | What it is |
|---|---|
| `node`, `tag`, `id` | the firing that asked for it, and the id that its turn gave it |
| `asked` | its title and its context, as the turn gave them, and a question's `answer_schema` |
| `ended` | how it ended: `approved`, `rejected` or `timed_out`, as an approval node's ports are named (kinds §6), or `withdrawn`, where its firing closed first. A question ends `provided` or `declined` where an approval that is none ends `approved` or `rejected` (machine §5.6) |
| `resolved_by`, `comment` | where a person answered: who, and their comment |
| `value` | where a question ended `provided`: the value that the person gave |
| `asked_at`, `ended_at` | the instants at which it was asked for and at which it ended |
| `changed` | the record's number at the write that last changed it |

### 2.8 Of a turn

A turn of a process leaves a *summary* when it settles. The runner writes it after the step that takes the turn's result (machine §5.4), and it never changes. A turn that is at work has none: its firing's `attempts`, which are those of its newest turn (§2.3), show it. A turn that never settles leaves none either, as where its attempts run out and its firing fails, or where its firing closes while it is at work: its attempts stay in its firing's `attempts`, since no later turn takes their place. So no summary is of a turn at work, an ending that a runner writes settles no turn (§3), and a rehearsal's record holds none, since a rehearsal takes no turn of a process ([scenario](scenario.md) §4).

**Each summary is a part of its own** (§7), as a token that the machine took is (§2.4). A firing has 500 indexes for its turns' summaries, and a turn's summary stands at the index of its number, counted round from 1 to 500: the summary of turn 501 takes the index of turn 1's. So a record holds the summaries of the newest 500 of each firing's turns that settled.

| Field | What it is |
|---|---|
| `node`, `tag` | the firing whose turn it is |
| `index` | where it stands among the firing's 500: its turn's number, counted round |
| `turn` | the turn's number, from 1 (machine §4) |
| `event` | the kind of event that the turn took, by the one key that its `event` held: `started`, `message`, `timer`, `job` or `approval` (worker §2) |
| `asked_at`, `ended_at` | the instants of the step that asked for its first attempt and of the step that took its result |
| `attempt` | the number of the attempt that settled it |
| `error_type` | where an attempt at it failed: the error type of the last that did ([errors](errors.md) §1) |
| `jobs`, `approvals` | how many jobs and how many approvals the turn's step asked for (machine §5.11): none where the turn closed its firing, since nothing that such a turn asked for is asked for (machine §5.4) |
| `model` | where the turn's result held `model`, what it said of the turn's asking of a model (worker §3). `name`: the model's name, as the reply gave it, left out where the reply named none. `input_tokens`, `output_tokens`: the tokens of the reply. `reply`: the word that the turn's kind states for how the reply ended, such as one of `agent@1`'s four ([agent](agent.md) §3) |
| `changed` | the record's number at the write that added it |

## 3. Who wrote the status

`written_by` is `machine` where the machine worked the status out: `pending`, `running`, `completed`, `failed` and `cancelled` (foundations §2.3).

It is `runner` for the three endings that are written from outside the machine (foundations §2.3): `terminated` and `timed_out`, where the run was ended from outside it, and `failed`, with the error `engine.failed`, where the engine itself could not go on, or with the error `engine.lost`, where Temporal no longer had the run ([Temporal runner](temporal.md) §8). The runner observes such an ending and writes it. No step is made for it, so the state says nothing of it, and the runner settles the record as the machine settles a run that ends as `failed`: each firing that was pending is shown as skipped, each that was running as failed, with the error `run.ended` ([errors](errors.md) §3.1), each asked job that was at work as ended, with neither result nor error, and each asked approval that was open as `withdrawn`, each of the two with the instant at which the run ended as its `ended_at` (§2.7), and `open` is empty.

**A run that has ended holds `ended_at`,** whoever wrote its status, and a live run holds none. A runner that writes an ending writes as the run's `ended_at` the instant at which the run ended, the same that it gives each asked job and approval that it ends (above).

## 4. What is whole, and what is never there

**Every payload is whole.** A record cuts no payload short, and replaces no value because of its key's name. What a firing was given, what it emitted and what a message carried are read as they were.

**No secret's value is there** (law 17). A configuration that reads a secret is kept with that position empty and the secret's name beside it (machine §7), and a worker's library withholds a secret's value from what the worker gives back, as the library of a mounted process does from what its work emits (worker §2, §5). A record needs no rule of its own for either.

## 5. How long a record is kept

The record of a live run is kept. The record of a run that has ended is kept for 90 days from the instant at which it ended. A server's settings may give another time, of one day or more, for the server, and for a space ([settings](settings.md) §2). The time that counts for a run is the one in force when it ends, and `expires_at` says when it is up.

When its time is up, a record is removed whole, and the store then keeps none of the run's content ([security](security.md) §3): the start goes with the record, and a delivery that started or found the run keeps its key no longer (starts §4.3). What the run's runner kept in the store to go on from went when the run ended ([local runner](local.md) §5, [Temporal runner](temporal.md) §8). The run is then not found, by its id, its key or its labels, and its key names no run (starts §3): a start with that key makes a new one. Each run's record is kept and removed on its own: the record of a called run does not go with its caller's, nor stay for it.

**Deleting.** A principal with the permission `delete` may delete the record of a run that has ended. It is removed at once and whole, exactly as when its time is up. Deleting the record of a live run is refused: the run is stopped first.

An act (principals §5) is kept for the time that its space's records are kept, as that time is in force at the act's instant and counted from it. So who deleted a record can be read after the record has gone.

## 6. How runs are found

Within a space, runs are found by any of these, and by several together:

- the workflow's name, and the revision;
- the status, one or several;
- a label's name and its value;
- the key;
- the run that called them;
- the instants between which they started;
- what they wait for, by one or several of the words of an entry's `open` (§2.6).

They come newest first, by the instant at which they started. How many come at once, the [API](api.md) page says (§5).

So the approvals that wait for an answer in a space are the open `approval`s of its runs, each with what it asks, and its held firings are their open `held_firing`s. Neither is kept anywhere else.

## 7. Keeping up with a run

The *parts* of a record are the run's own fields (§2.1), taken together as one part; each firing; each token; each message; each receipt; each asked job and each asked approval (§2.7); and each turn's summary (§2.8), as the part at its firing and its index. No part is removed while the record is kept, and each says, as `changed`, the record's number at the write that last changed it.

A reader that holds a record as of a number asks for what changed after it. It is answered with an *update*: the record's number, and each part whose `changed` is greater than the number that the reader gave, as that part now stands. A reader that puts each part of an update where the one that it holds was has the record as it stands (R3).

An update says what is true now, and not each change on the way: a firing that started and settled between two asks comes once, settled. Every part carries its own instants, so the order in which things happened is read from the record itself. A token, a message and a receipt come in one update and in no later one, since none of them changes. A turn's summary never changes either, so it comes in one update, and its index comes in a later one only where a later turn's summary takes it.

How a reader waits for a change without asking again and again, the [API](api.md) page says (§6): by a request that the server holds, or by a stream, in which the server sends each update as it is made.

## 8. Laws

Each law names what holds it, as [foundations](foundations.md) §4 says a cell does.

| | Law | Held by |
|---|---|---|
| R1 | **Never ahead, never back.** Of what a run did, a record shows nothing that the run's occurrences, its state and the commands of its steps did not hold. Beside those it holds only what its runner saw (§1), the run's labels, and an ending that its runner wrote (§3). Its number never goes down, and a write that arrives after a later one changes nothing | a suite of properties over each store, with a runner's writes delayed, repeated and out of order; so far, of its number, of what a record wrote and of what changes nothing: `the_parts_at_a_new_number_are_exactly_those_that_changed`, of the number alone, over generated runs' records with no store; `what_a_record_wrote_of_a_token_a_start_or_an_ended_attempt_never_changes`, of what a record wrote of a token, of a firing's start and settling and of an attempt, over the same records; and the suite of the port that keeps runs, by its clauses `Ordered`, by which a write that arrives after a later one, or twice, changes nothing and the number never goes down, and `Again`, by which a start of a run that the space keeps already keeps nothing and the record is as it was, its number too. That suite runs over an adapter of the port's own tests that keeps in memory, by `an_adapter_that_keeps_to_the_port_passes`; over the adapter of the port that keeps what a live run goes on from, by `an_adapter_that_keeps_to_the_port_passes_both_suites`; and over SQLite in memory and in a file, by `in_memory_it_keeps_to_the_port_of_the_runs` and `over_a_file_it_keeps_to_the_port_of_the_runs`. The fault test of the port that keeps runs, its `an_adapter_with_a_fault_breaks_its_clause`, holds to each clause of that suite that R1 to R4 name: `Ordered`, `Again`, `Lost`, `Update` and `Ended`. So far too, the suite of the port that keeps what a live run goes on from, by its clauses `OtherRecord` and `HandOut`, by which a step, or the handing out of an attempt, made from a record other than the store's is refused and keeps nothing: that suite runs over an adapter of the port's own tests that keeps in memory, by `an_adapter_that_keeps_to_the_port_passes_both_suites`, and over SQLite in memory and in a file, by `in_memory_it_keeps_to_the_port_of_the_live_runs` and `over_a_file_it_keeps_to_the_port_of_the_live_runs`; and that port's own `an_adapter_with_a_fault_breaks_its_clause` holds to each of its clauses. And `two_writes_of_one_run_at_once_end_as_the_ordered_rule_says`, one race of two writes over SQLite. None of these is over generated writes to a store |
| R2 | **Whole at the end.** Once a run has ended and its runner has written, its record holds what the state held: every firing settled, every token, every verdict and receipt, the output or the error. Where the runner wrote the ending, it holds what the state last held, or, for `engine.lost`, what its last write before that ending held, settled as §3 says | the runners' shared suite (foundations §4), with a write lost at each step; for `engine.lost`, the Temporal runner's suite ([Temporal runner](temporal.md) E4); so far `a_record_holds_what_the_state_holds_after_each_step`, over generated runs' records worked out by the machine after each step, with no runner and no store; the runners' suite over the rehearsal, over the local runner on SQLite in memory and on a `postgres` store, and over the Temporal runner, by `the_rehearsal_passes_the_runners_suite`, `the_local_runner_passes_the_runners_suite`, `the_local_runner_passes_the_runners_suite_over_postgres` and `the_temporal_runner_passes_the_runners_suite`, of the final status, the output or the error's type, the firings and the tokens of an ended run's record; of the verdicts, those runners' tests of the suite of messages, which L13 names, over the two runners alone; and the clause `Lost` of the suite of the port that keeps runs, by the tests that R1 names of the suite of the port that keeps runs, by which a write after one that was lost keeps each part that it carries, those that the lost write changed among them; and for a runner whose writes can be lost, of the Temporal runner, `each_write_whose_first_try_is_lost_is_made_again`, with the first try of each of a run's writes lost |
| R3 | **Nothing missed.** A record as of any number, with the update for that number, is the record as it stands | a suite of properties over generated runs, with a reader that asks at every number, and with one that follows the run, whose stream is broken after each event; so far, of what a number's update holds, `the_parts_at_a_new_number_are_exactly_those_that_changed`, of the parts at a new number, over generated runs' records with no store, and the clause `Update` of the suite of the port that keeps runs, by the tests that R1 names of the suite of the port that keeps runs, by which what changed after a number is each part whose `changed` is greater than it; with no reader that asks at every number, and none that follows a run |
| R4 | **An ended run's record stays.** After a run has ended and its runner has written, its record changes in its labels alone, until its time is up or it is deleted | a suite of properties over each store; so far the clause `Ended` of the suite of the port that keeps runs, by the tests that R1 names of that suite: after the write that ends a run, a write numbered past it is refused and keeps nothing, and one that is not changes nothing; and the clause `Ended` of the suite of the port that keeps what a live run goes on from, by the tests that R1 names of that suite: after a run has ended, every later write of that port is refused and keeps nothing: as ended, but for a worker's settlement of an attempt that was never handed out, which is refused as unknown; and the record's parts read back as the run left them; with no generated runs, and none of a label, a time that is up or a deletion |

The four are runs' to keep. Law 17 of the foundations, no secret value, covers a record as it covers a state.

## 9. Words

These add to runs' words.

| Word | Meaning | Whose |
|---|---|---|
| **record** | what a reader is shown of a run | runs |
| **number**, of a record | how many writes have changed it | runs |
| **part**, of a record | the run's own fields, a firing, a token, a message, a receipt, an asked job, an asked approval or a turn's summary | runs |
| **summary**, of a turn | what a record keeps of a turn of a process once it has settled | runs |
| **update** | the parts of a record that changed after a number, as they now stand | runs |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| history, of a run | its record. What a runner keeps to go on from are the run's occurrences |
| timeline | the record, read by its instants |
| redact, mask | withhold, which a worker's library, or the library of a mounted process, does to a secret's value (worker §2, §5). A record changes no payload |
| purge | delete, of a record |

## Why

**Why a record is a reading, and the run goes on from something else.** What a run goes on from must be exact and in order, and nothing may read it but the machine. What a reader wants is the run as it stands, found by a label or a status, in a store that can be asked. One thing made to serve both would hold a run up whenever a reader's store was slow.

**Why a write that is lost is not sent again as it was.** A runner that kept every write until it was taken would have a second list to keep in step with the run. A write made from the state needs none: the next one carries what the last one would have.

**Why an update says what is true now.** A reader that was away for an hour wants the run as it is, and not ten thousand changes to replay. The parts carry their own instants, so nothing about the order is lost.

**Why every payload is whole.** A reader who asks what a firing was given, or what it emitted, is debugging, and a payload that was cut short tells them something else. A rule that reads the names of keys replaces a model's count of its tokens as readily as a credential, and it keeps nothing out that is not kept out already: a secret is a name from the document to where the work is done (law 17).

**Why an attempt says when it was ready.** Handed out minus ready is how long the work waited for a worker, and a bottleneck is read from that wait. The machine works the instant out for every attempt and puts it in the command; without the field the record dropped it.

**Why the attempts of the newest turn alone.** A process may take turns for months. Its tokens are bounded by its ports' caps, and its attempts would be bounded by nothing.

**Why a turn leaves a summary, and as a part of its own.** A firing keeps the attempts of its newest turn alone, so what a turn before it did would go with its attempts: when it was asked for and when it settled, how often it was tried, the error type with which it last failed, what it asked for, and what it used of a model. Its summary keeps that much, and the firing's `turn_totals` sums what of it can be summed over every turn that settled. Each summary is a part of its own, as a token that the machine took is, so that the write after a turn's step carries the one summary that the step made. Inside the firing, each change to a long process's firing would carry all 500 again, and a step that changed several such firings would be past what the Temporal runner hands over in one piece, though every value in it was small ([bounds](bounds.md) §5). With a fixed number of indexes, no part is removed, a reader that puts each part where the one that it holds was keeps the newest 500, and an update stays small.

**Why a token is a part of its own.** A firing that stays open may emit hundreds of times. Were its tokens inside its entry, each update would carry all of them again.

**Why 90 days from the end, and not from the start.** A run may wait for a person for weeks. A record whose time ran from the start could go while its run was live.

**Why a deleted record's key is free.** A key says that a start counts once for as long as there is a run to answer with (starts §3). With the record gone there is none, and a start that could neither find its run nor make one would be refused for a reason that nobody could read.

**Why approvals are found among records.** A second list of what waits for an answer would have to be kept in step with the runs that wait, at every answer, window and stop. What a run waits for is already in its record.
