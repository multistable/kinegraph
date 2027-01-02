# Foundations

What kinegraph's engine is, said once: the model in nine statements, the rules that the statements leave open, what two runs must agree on to count as the same, the laws that must always be true, the words, and where the ideas come from. Every other page of the specification builds on this one, and is held to a word's meaning as §5 says.

## 1. The model

**1. A run is a state machine driven by what arrives.** An *occurrence* is something that happened to a run: it started, an attempt settled, a timer fired, a message came. The machine is one function, `apply`, of the checked graph, the run's state, one occurrence and the instant at which the occurrence was recorded ([machine](machine.md) §1). It gives the next state and the *commands*, which are what the machine asks a runner to do, and of a message or an answer, what it made of it. It reads nothing else: even the time is passed to it.

**2. The state is a fold.** A run's state is what applying its occurrences in order, from the start, gives. It is one value: what admits an emission and what makes a node ready read the same thing. A *snapshot* is a saved point on the way. It belongs to the *edition*, the version of the engine's rules, that made it.

**3. What is recorded is what arrived.** A runner keeps the occurrences in the order in which they arrived, and `apply` works everything else out again. So `apply` gives the same answer every time, and a run keeps one edition from its start.

**4. A workflow is an acyclic graph of nodes with ports, and data moves as tagged tokens.** A *node* is a step written in the graph, and a *port* is a named output of a node. A *firing* is one piece of work at a node. An *emission* is one output of a firing on one port. A *token* is what the machine took in on a port: an emission that it accepted, or a message that a receive admitted. Every token is kept in one log. Every firing and every token has a *tag*, which tells one item's work from another's, and a node fires at most once for each tag. The *root tag* marks what happens once.

**5. Every edge settles to one of three states:** taken, not taken, or failed. A branch that is not taken tells its successors so. A *join* is the rule by which a node decides, from its in-edges, whether to fire: it waits until each in-edge has a state, and then its answer is a lookup in a table.

**6. What may fire is worked out from the state.** There is no queue of work. A run halts when it is quiet: nothing can fire, nothing is in flight, and nothing can still emit.

**7. That a firing failed is a fact about the firing.** A firing's *phase* says where it is in its life. A run's status is worked out from its state, and is never a latch kept beside it.

**8. A workflow's interface is worked out from its graph:** what it takes in, what it emits, the messages it receives and what it returns. Whether two workflows fit each other is a rule about who writes and who reads.

**9. Messages are a second relation, outside the graph's edges.** No join reads a message. A receive is a mailbox that a run offers: every message that arrives gets one verdict, and a refusal is recorded, never raised.

## 2. The rules that the statements leave open

### 2.1 Tags and regions

A node's work settles once or stays open. A firing that *settles once* does its work and is over, with what it emitted. A firing that *stays open* emits when something happens to it, and is over after its *closing* emission. A process, a call to another workflow and an approval node stay open. Every other node settles once.

A token carries its firing's tag, except where a tag is made. Three things make a tag, a new one for each token:

- a map, for each item;
- a node that stays open and fires under the root tag, for each of its emissions but its closing one;
- a receive, for each message that it admits.

A closing emission makes no tag, wherever its node stands: it comes once for each firing, so it carries its firing's tag and opens no region. So a node that follows a process, a call or an approval node of the root region on a port that closes is in the root region too, unless a port that makes tags also reaches it. Such a node is in that port's region. Under each of its tags it reads the in-edge from the port that closes by that node's one firing, as the rules below say of the root region, so it waits until that firing has closed (§2.3) and never fires for the closing emission alone.

A port whose tokens make tags opens a *region*: the nodes that those tokens reach, each of which fires at most once for each of them. A map's region ends at its collect, which fires once, under the root tag, when the region's work has settled or the collect stops waiting for it (§2.4). No other region ends: it runs to the end of the graph. Every node that is in no region is in the *root region*, and fires at most once, under the root tag. A map, a collect and a receive are always in the root region. Where its map did not succeed, a collect is skipped. Every in-edge of a collect leaves one map's port or a node of that map's region. The check refuses a collect that is fed from anywhere else, since it would have no one list of items to gather.

A node that stays open may stand inside a region if none of its ports emits more than once. Its firing keeps the tag that it started under, and what follows its closing emission stays in the region. So no region opens inside another, and the check refuses what would open one: inside a region, a map, and a node with a port that emits more than once.

A tag's region is the one that the port which made the tag opens. Under a tag, a node reads each in-edge by the port that the edge leaves:

- a port that makes tags: the port's token with that tag. Under every other tag the edge is not taken;
- any other port of a node in the root region: that node's one firing, which is read under every tag;
- a port of a node in the tag's region: that node's firing under the same tag;
- a port of any other node: nothing. The edge is not taken, and no join waits for it.

So a node that two regions reach fires once for each token of each. The check refuses a join that needs its in-edges to agree, `all_success` or `all_failed`, on a node whose in-edges cannot all read something under any one tag, and on a node whose in-edges come from two triggers: an in-edge that reads nothing under a tag is not taken under it, and one run starts from one trigger. A node's in-edges can all read something under the root tag where each leaves a port that makes no tags of a node in the root region. They can under the tags of a region other than the root region where each leaves such a port, the port that opens the region, or a node in the region.

### 2.2 Edges and joins

Under a tag, an edge has a state once what it reads has settled.

It is *taken* when it reads a token and its guard holds, or when it reads a firing that succeeded, the firing made the edge's port active, and its guard holds. It is *failed* when it reads a firing that failed and no edge leaves that node's `error` port, or a firing that is `upstream_failed`. In every other case it is *not taken*: it reads nothing, its port was not active, its guard was false, or its firing was skipped or cancelled. Where an edge does leave the `error` port of a node whose firing failed, that edge is taken if its guard holds, and the node's other edges are not taken.

A node's join is one of six:

| Join | Satisfied when |
|---|---|
| `all_success` | every in-edge is taken |
| `none_failed_min_one_success` | no in-edge failed, and at least one is taken |
| `all_done` | always |
| `any_success` | at least one in-edge is taken |
| `any_failed` | at least one in-edge failed |
| `all_failed` | every in-edge failed, and there is at least one |

Each waits until every in-edge that it reads has settled, and then answers. A join that is not satisfied settles its node as `upstream_failed` if any in-edge failed, and as `skipped` otherwise (§2.3 lists the phases).

A collect and a receive take no join and no guard of their own: §2.1 says when a collect fires, and a receive has no firing (§2.5). Of every other node, one with more than one in-edge names its join, and the check refuses one that leaves it out. Where one of several in-edges is not taken, `all_success` is not satisfied, and whether that is meant is its author's to say. One with one in-edge or none may leave its join out, and its join is then `all_success`. One with no in-edge may name `all_success` or `all_done` alone.

A *guard* is a condition that is true or false. A node's own guard is read after its join is satisfied, and where it is false the node is skipped. A guard that cannot be evaluated is neither true nor false: it fails what it guards. A node's own guard fails that node, an edge's guard fails the edge's target, and a choice's guard fails the choice. A message's guard guards no node, so there the message is not sent, and its receipt says why (§2.5).

### 2.3 Phases and statuses

A firing's phase is one of seven: `pending`, `running`, and the five settled ones, `succeeded`, `failed`, `skipped`, `upstream_failed` and `cancelled`. A settled firing never changes. A firing is *closed* once it has settled or has made its closing emission, and what arrives for a closed firing is refused (law 5).

A node that settles once fails as a firing: the firing emits nothing, and its error is the firing's ([document](document.md) §4). Every such node has a port `error`, on which nothing is ever emitted, so that it is never active: an edge that leaves it reads the firing that failed (§2.2). A node that stays open says through a port that its work failed: it closes on its `failed` port, emitting its error there, and its firing has succeeded.

A run's status is `pending`, `running`, or one of three final ones that the machine works out: `completed`, `failed` and `cancelled`. A run ends when it is asked to stop, or when it is quiet, and its final status is the first of these that applies:

1. `cancelled`, where the run was asked to stop;
2. `failed`, where a firing is not settled: the run has stalled (law 9);
3. `failed`, where a firing failed, or a node that stays open closed on its `failed` port, and nothing answered for it. A node that says `on_error: continue` answers for its own, and only such a node may have an edge on its `error` port. Of a node that does not say so, these fail the run: a firing that failed; and, where the node stays open, a closing on its `failed` port that no edge leaves and that no collect counts;
4. `failed`, where the run would complete and its output cannot be worked out;
5. `completed` otherwise.

The machine writes those. A run that it ends as `failed` has the error `run.stalled`, `run.unanswered_failure` or `run.no_output`, by which of the three applied ([errors](errors.md) §3.3). Three endings are written from outside it, by whoever observes them, and a run's record says who wrote its status: `terminated` and `timed_out`, where a run was ended from outside it; and `failed`, which the run's runner writes: with the error `engine.failed` where the engine itself could not go on, and with `engine.lost` where the Temporal runner finds that Temporal no longer has the run ([Temporal runner](temporal.md) §8).

When a run ends as `failed` or `cancelled`, each firing that is still pending is settled as skipped, and each that is still running as failed, with the error `run.ended` (errors §3.1). A run that ends as `completed` has none left (law 10).

### 2.4 Order

The machine takes one occurrence at a time, in the order in which the runner recorded them. Most pairs of occurrences can be swapped without a change to the run (law 7). Two occurrences *contend* when both bear on one thing in this table, and then the order in which they were recorded decides:

| What they contend for | The two occurrences | What the order decides |
|---|---|---|
| A port's count in one firing | Two emissions at a port that emits once, or at a port that is one short of its cap | The first is taken. The second is refused, and at the cap it also stops its emitter |
| A firing's closing | A firing's closing emission and another emission of that firing | The closing one first: the other is refused. The other first: both are taken |
| A receive's count | Two messages at a receive that takes one, or that is one short of its cap | The first is admitted, and the second is refused |
| A collect's closing | The end of an item's work, and either the deadline after which the collect waits no longer or an item that fails and breaks its tolerance | The item first: it counts as it ended. The other first: the item's firings that have not settled are cancelled, whether they had started or not, and what arrives for the item later is refused |
| A run's stopping | A request to stop the run, and an emission or a message | The request first: the other is refused. The other first: it is taken |
| A run's stopping | Two requests to stop the run | The first is kept, and the second changes nothing |
| A run's ending | A message, and the occurrence that leaves the run quiet | The message first: it is judged as any other, and the run goes on if it is admitted. The other first: the run has ended, and the message is refused |
| A called run's ending | A message to a called run, and that run's end | The message first: it is sent. The end first: it is not, and its receipt says so |
| A wait for a person | A person's answer that would count if it came alone, to an approval or to a held firing, and the timer that ends its window | The answer first: it counts, and the timer changes nothing. The timer first: the window has ended, and the answer changes nothing |
| A process's closing | A message of a process's own, and the emission that closes the process | The message first: it is admitted, and no turn takes it. The closing first: the message gets the verdict that the run has no such receive |

Two occurrences that contend for nothing are *independent*.

The commands that one step asks for come in a stated order. First are the messages that the step sends. Then come the firings that it starts under the root tag, in the order of the document's nodes. Then come the firings that it starts under other tags, tag by tag, and under one tag in the order of the document's nodes. Last are the collects that it fires, in the order of the document's nodes.

The tags are taken in this order: by the node whose port made them, nodes in the order in which each first made a tag; then by port, in the order in which each port of that node first made one; then in the order in which the port's tokens were taken.

That order is part of the contract, and all three runners keep it. A step may ask for other commands too, such as cancelling a timer or stopping an emitter. Where those fall is for the contract of the machine to say, and it may not change the order above.

### 2.5 Messages

A message reaches a run from outside it, or along a *message edge* of the workflow that called it. A message edge goes from a port to a call node, and names a receive of the workflow that the node calls. Each time its port is active under a tag, and its guard holds, the edge sends one message to the run that the call node started, at most once for each tag. Each message of an edge gets a *receipt*, which is `sent`, or says why the message was not sent: `guard_false`, where its guard was false; `guard_failed`, where its guard could not be evaluated; `payload_failed`, where its payload could not be worked out; `not_live`, where the called run was no longer live; or `send_failed`, where the sending failed.

A call node in the root region starts one run, which takes messages from any sender. A call node inside a region starts one run for each tag, so a message edge into it must leave a node of the same region, and its message goes to the run that was started under the sender's tag.

A run gives each message that arrives the first verdict that applies, and each has a name:

1. `run_ended`: the run has ended, or was asked to stop;
2. `no_receive`: the run has no such receive;
3. `violated`: the payload does not pass the receive's schema;
4. `duplicate`: an arrival with its id was taken before;
5. `taken`: the receive takes one message, and has taken it;
6. `full`: the receive is at its cap;
7. `admitted`.

One set of ids serves every arrival of a run, so a message that carries the id of an emission that was taken is a duplicate too.

A run keeps each verdict in its record, with one exception. A run that has ended keeps nothing more: the sender is told that it has ended, and the run's record stays as it ended.

A receive has no in-edge and no firing. Each message that it admits is a token with a tag of its own (§2.1), and the nodes that follow the receive fire once for each. So a receive holds no run open: a run does not wait for a message that may never come.

### 2.6 Bounds

The graph has no cycle. A firing emits on a port up to the port's cap. The cap is the number that the kind's manifest states for the port, and a port for which it states none emits once. Where a node's own configuration declares the port, the cap is 500 unless the node says another number, and a call's port for an emit of its callee has that emit's cap. A receive admits messages up to its cap, which is 500 unless it says another number. A map takes at most its `max_items` items, which is 500 unless it says another number. Calls nest at most 5 deep. The occurrences that a runner keeps of a run are cut at a fixed size, where the run goes on from a snapshot.

So the firings and tokens of a run are bounded by numbers that its documents state or leave at these defaults, and no run makes firings without end. Two things have no bound: the events that one firing which stays open takes in, and the time that a run lasts. A run waits for as long as something that it names is still open.

## 3. What two runs must agree on

Two engines, or two runners, give *the same* run when these observations are equal:

- the run's final status, its error type and its output;
- each firing's node, tag, phase with the error type of one that failed, active ports and payload, which is what the firing was given (its `config`, [record](record.md) §2.2), after secrets are withheld;
- each token's node, port, tag and payload, after secrets are withheld;
- the commands with their keys, in order;
- each message's verdict, and each receipt.

An id that is made at random is replaced by the order in which it was first seen. Times and the wording of an error are not compared.

## 4. Laws

A law is a sentence that must be true of every run. The last column says what holds each law, and the cells of every page's table of laws are written as this one's are. A cell says first what kind of thing holds its law. In a cell with no "so far", a type or a test that the cell names is the holder, built whole. In a cell with "so far", what is named after it is what is built, and it holds as much of the law as the cell says of it; the rest of the holder is to come. A cell that names no type and no test has its holder to come. The change that builds a holder, or more of one, names it in the law's cell.

| | Law | Its holder |
|---|---|---|
| L1 | **Same in, same out.** `apply` reads no clock, no random source and no network: the same graph, state, occurrence and instant always give the same state and commands, and make the same of a message or an answer | the types, and a suite of properties; so far `the_same_arguments_give_the_same_step`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and receives with the messages that arrive for them |
| L2 | **Replay equals live.** Applying a run's occurrences from the start gives its state, and so does a snapshot with the occurrences that came after it | a suite of properties, and a stop at every step of each runner that keeps state; so far `applying_the_occurrences_again_gives_the_state`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and receives with the messages that arrive for them; and, of the stop, `a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice` and `a_server_ended_at_any_write_loses_nothing_and_takes_nothing_twice_over_postgres`, over the local runner on SQLite in memory and on a `postgres` store, whose server is ended by force at each write that the runner makes of a run, before the store keeps it and after, save after a hand-out that the store kept, the ending that `a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else` and `a_server_ended_after_a_kept_hand_out_loses_that_attempt_once_and_nothing_else_over_postgres` hold; each run goes on from its start alone there, since this build of the runner writes no snapshot |
| L3 | **Forward only.** The log of tokens only grows. A firing's phase never moves back: from pending, through running or not, to one settled phase | a suite of properties; so far `the_log_only_grows_and_no_phase_moves_back`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and receives with the messages that arrive for them |
| L4 | **A duplicate changes nothing.** An arrival whose id was already taken leaves every firing and token as it was, and asks for no command. A duplicate message adds its verdict to the record, and nothing else | a suite of properties; so far `a_duplicate_changes_nothing`, and of a message `a_duplicate_message_adds_its_verdict_alone`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and receives with the messages that arrive for them |
| L5 | **At most once.** A node fires at most once for each tag. A port that emits once takes one emission of a firing, a closed firing takes none, and a port at its cap takes none and stops its emitter. An emission is given the first refusal that applies, in this order: the run has ended or was asked to stop; its firing is closed; the run has no such firing or port; it is a duplicate; its payload does not pass its port's schema; its port has emitted its once; its port is at its cap. Only the last asks for a command | a suite of properties; so far `an_emission_closes_its_firing_or_changes_nothing`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and receives with the messages that arrive for them, and `each_refusal_of_an_emission_is_asked_before_its_payload_is_judged`, over runs of one mounted process or two, of each refusal that an emission on ports that close can meet |
| L6 | **A payload passes its schema.** Every token's payload passes the schema that the checked graph gives its port | one check when running, and a suite of properties; so far the check, over the result of an attempt, by `a_settlement_that_does_not_pass_is_the_failure_that_the_engine_makes_of_it` |
| L7 | **Independence.** Two independent occurrences (§2.4) give the same run in either order: the same firings and tokens, with the same phases and payloads, the same verdicts and receipts, and the same commands, whose order may differ | a suite of properties |
| L8 | **A join is local and total.** Its answer depends only on one state for each in-edge, and every combination of states has an answer | the types of `judge`, `EdgeState` and `Judgment`, and `every_join_judges_every_combination_of_up_to_four_in_edges` |
| L9 | **No silent stall.** A run that is not final has something open that its state names: a job, a timer, a process, a called run, an approval or a held firing. These six kinds are all there are. A run that is quiet while a firing is not settled has stalled, in whichever region, and fails, saying so | a suite of properties over generated graphs; so far `a_run_that_is_not_final_has_a_timer_or_a_job_open`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and receives with the messages that arrive for them |
| L10 | **Nothing left open.** In a final run every firing is settled, and in a run that completed none was settled by the run's end | a suite of properties; so far `a_completed_run_has_every_firing_settled`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and receives with the messages that arrive for them, `an_end_that_does_not_complete_settles_what_is_left`, and `the_end_of_a_run_that_completes_settles_no_firing`, over a run that completes in its start and one that completes when its wait's timer fires |
| L11 | **Status is worked out.** Working a run's status out again from its state gives the status that is stored, wherever the machine wrote it. Of a run that has ended, that is its state as the run ended, before the end settled what was left (§2.3): once they are settled, the firings of a run that stalled no longer say that it did | one function, and a suite of properties; so far `the_status_worked_out_again_is_the_one_stored`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and receives with the messages that arrive for them |
| L12 | **Regions agree.** A node that the check puts in a region fires only under tags that the region's port made, and one that it puts in the root region only under the root tag. A token carries a tag that its port made, or else its firing's tag | a suite of properties over generated graphs; so far `a_node_fires_under_the_tags_of_its_region_and_no_other`, over runs of triggers, transforms whose values are literals or expressions, switches under either mode, with a default port or none, waits of literal durations, effects of one to three attempts, mounted processes whose every port closes, and one or two receives, whose regions share nodes, with the messages that arrive for them |
| L13 | **One behaviour on every runner.** The rehearsal, the local runner and the Temporal runner give the same observations for the same graph, input and occurrences | the runners' shared suite, `suite` of `kinegraph-runner`, on the cases of the thin workflow and of two waits; so far `the_machine_s_own_steps_pass_the_suite`, over the machine's steps with no runner around them, `the_rehearsal_passes_the_runners_suite`, over the rehearsal, `the_local_runner_passes_the_runners_suite` and `the_local_runner_passes_the_runners_suite_over_postgres`, over the local runner on SQLite in memory and on a `postgres` store, and `the_temporal_runner_passes_the_runners_suite`, over the Temporal runner on Temporal's development server, each case on a server of its own; and of messages, on the cases of a run that is handed one, `message_suite` of `kinegraph-runner`, by `the_machine_s_own_steps_pass_the_suite_of_messages`, `the_local_runner_passes_the_runners_suite_of_messages`, `the_local_runner_passes_the_runners_suite_of_messages_over_postgres` and `the_temporal_runner_passes_the_runners_suite_of_messages`, which the rehearsal does not run |
| L14 | **Replacement.** On the recorded answers of the engine that kinegraph replaces, this engine gives the same observations, apart from the differences that are listed with their reasons | the recorded answers that this repository holds; so far the referee, the check `replay`, over the recorded answers of the two calls of JSONata, `validate_jsonata` and `evaluate_jsonata` |
| L15 | **Round trip.** A document that is written and read back is itself. The canonical form of a canonical form is itself. Converting a converted document changes nothing | a suite of properties; so far `a_value_that_serde_json_writes_is_parsed_back_into_itself`, `a_canonical_form_read_back_is_written_the_same` and `a_canonical_form_read_back_by_the_check_is_written_the_same`; and, of converting, `a_document_of_this_format_is_converted_no_further` |
| L16 | **References.** A reference is legal exactly when it names an ancestor of the node that holds it, and a graph has no cycle | a suite of properties; so far `a_reference_is_legal_exactly_where_it_names_an_ancestor`, over graphs with no cycle, of a start and two transforms to six, in which one transform's value reads one node, itself or any other; no property draws a graph with a cycle |
| L17 | **No secret value.** The machine never has a secret's value: it holds names alone and resolves none, so no state or command of its making holds one. What a worker gives back, and what the work of a mounted process emits, is withheld before it leaves the worker or the program, as the worker page says ([worker](worker.md) §2, §5): withholding finds a value as it was given, of four characters or more | the types, and a suite of properties over the machine, over the worker's library, and over the library that the work of a mounted process is written with; so far, over the worker's library in Python, `test_withholding_is_the_pages_rule_over_any_body`, over generated values that overlap, touch and repeat in the texts and keys of generated bodies, `test_no_value_of_four_characters_or_more_leaves_an_attempt`, over generated values in each place that a kind's code gives back, and `test_no_value_leaves_the_worker_in_a_body_a_line_or_an_error`, over what a whole worker settles, logs and ends with; and, over the worker's library in Rust, `withholding_is_the_pages_rule_over_any_body_of_settle`, over generated values that overlap, touch and repeat in the texts and keys of generated bodies, and `no_value_of_four_characters_or_more_leaves_an_attempt`, over generated values in each place that a kind's code gives back |
| L18 | **Fit follows direction.** Where the check says that one type fits another, every value of the first is a value of the second. What a schema says beyond its type is no part of fit, and is held where a value enters | a suite of properties over generated pairs of schemas |

## 5. Words

Inside a context, a word that the context owns has one meaning; a word that it reads from another context, and a plain word, are not bound by this. An owned word keeps a second sense inside its context only where its rows in §3 of the [contexts](contexts.md) page say so, as the rows for port and for process do. Where contexts share a word, each keeps its own meaning, and that table gathers what the contexts' pages name under "Translates at", with other shared words met so far. The page that owns a word says more about it, and never something else.

The model's words:

| Word | Meaning |
|---|---|
| **document** | the file that states a workflow |
| **check** | what turns a document into a checked graph, or refuses it, and what refuses a manifest or a lock file, each with findings, and gives the findings of a scenario's file that it cannot parse, whose refusal is rehearsals' ([scenario](scenario.md) §6). The machine takes a checked graph alone |
| **graph** | a workflow's nodes and edges, as its document states them |
| **node** | a step written in a graph. Always the written thing: the work at a node is a firing |
| **edge** | a dependency from one node's port to another node |
| **port** | a named output of a node. A firing makes a port *active* by emitting on it. On `error`, which a node that settles once has, nothing is emitted (§2.3) |
| **cap** | the most tokens that a port takes from one firing, or that a receive admits |
| **join** | the rule by which a node decides from its in-edges whether to fire |
| **guard** | a condition, true or false, on a node, an edge, a choice or a message |
| **reference** | where a node's configuration reads what another node emitted |
| **region** | the root region, or the nodes that the tokens of one tag-making port reach |
| **run** | one real execution of a workflow |
| **firing** | one piece of work at a node, in a run, under one tag |
| **emission** | one output of a firing on one port. A firing that stays open ends with its *closing* emission |
| **token** | what the machine took in on a port: an accepted emission or an admitted message, with its id, port, tag and payload |
| **payload** | the data that a token carries |
| **tag** | what tells one item's firings and tokens from another's. The *root tag* marks what happens once |
| **phase** | where a firing is in its life |
| **occurrence** | something that happened to a run, which the machine takes in |
| **command** | something the machine asks a runner to do |
| **key** | the name that a command or a start carries, so that carrying it out twice counts once |
| **snapshot** | a run's state, saved |
| **runner** | what carries out the machine's commands and keeps its occurrences. There are three: the *rehearsal*, which pretends, with a clock that it holds; the *local runner*, on one server; and the *Temporal runner* |
| **rehearsal** | the runner that pretends: it runs a checked graph as a scenario states, on a clock that it holds, and does none of a kind's work. Where the machine asks for work, it answers as [scenario](scenario.md) §2 says |
| **edition** | the version of the engine's rules that a run keeps |
| **law** | a sentence that must be true of every run, with what holds it |

The kinds of node that the rules name:

| Word | Meaning |
|---|---|
| **trigger** | the node that a run starts from |
| **choice** | a node that makes some of its ports active, by its guards |
| **map** | a node that emits one token for each item of a list |
| **collect** | the node that ends a map's region: it fires once, gathers what each item's work gave, and counts the items that failed against what it tolerates |
| **receive** | a mailbox for messages, which a workflow offers by name |
| **process** | a node that stays open while its work waits for events, such as a message of its own or a timer. Its work takes each in one turn, or is mounted ([manifest](manifest.md) §1) |
| **call** | a node that runs another workflow, and emits what that run emits and how it ended |
| **approval node** | a node that opens an approval, and closes on the answer or on the end of its window |

Other words used here:

| Word | Meaning |
|---|---|
| **attempt** | one try at a job |
| **job** | a firing's work, one turn of a process, work of a kind that a process asked for ([machine](machine.md) §5.11), or a provider's upkeep ([providers](providers.md) §5), as a worker is asked to do it; or the work of a mounted process, as its runner starts it. A job is tried in attempts |
| **timer** | a time that the run waits for |
| **held firing** | a firing whose job ran out of attempts, and which waits for a person to run it again or fail it |
| **approval** | a wait for a person's answer. It ends with the first answer that counts, at the end of its window, or when it is withdrawn. An approval node opens one, and a process may ask for one (machine §5.11) |
| **question** | an approval that a process asks for with a schema for its answer (machine §5.11). A person answers it with a value that passes the schema, or declines it, and no one approves or rejects it |
| **message** | a payload sent to one of a run's receives |
| **message edge** | what sends a message from a port to the run that a call node started |
| **verdict** | what was decided about something that arrived: a message, a start, or a worker's `beat` or `settle` |
| **receipt** | what became of a message that a message edge was to send |
| **schema** | what a payload must be like |
| **type**, **fit** | what a value may be, and that one type may stand where another is expected. The [types](types.md) page states both |
| **canonical form** | the one written form of a JSON value, and so of a document: two files that hold the same value have the same one |

Never said, with what is said instead:

| Not said | Said |
|---|---|
| marking | the state |
| place, transition | port, node |
| wave | region, or a step of the machine |
| token game, coloured Petri net | tagged-token dataflow |
| soundness, proper completion | the stall of law 9 |
| liveness | what can fire does fire, or the run says that it stalled (law 9) |
| confluence | independent occurrences give the same run (law 7) |
| substitution transition, socket | a call node, a port that a caller reads |
| accordance | fit |

**A name's letters and digits are ASCII's.** Wherever a page gives the form of a name, a letter is one of `a` to `z` and `A` to `Z`, a lower-case letter is one of `a` to `z`, and a digit is one of `0` to `9`.

## 6. Where the ideas come from

The engine is modelled on none of these as a whole. Each row says what was taken and what was not.

| Idea here | From | Taken, and not taken |
|---|---|---|
| Tokens carry tags, and a node fires once for each tag | Tagged-token dataflow: Arvind and Nikhil, "Executing a Program on the MIT Tagged-Token Dataflow Architecture", IEEE Transactions on Computers, 1990 | The tag, which keeps one item's work apart from another's. Not a tag inside a tag, not the hardware, and not streams without end |
| A branch that is not taken tells its successors | Dead-path elimination, the name it has in workflow languages: van Breugel and Koshkina, "Dead-Path-Elimination in BPEL4WS", 2005, describes it there | The three states of an edge |
| The joins | Apache Airflow's trigger rules | Four names: `all_success`, `all_failed`, `all_done` and `none_failed_min_one_success`. Airflow's `one_success` and `one_failed` answer as soon as one input does. Ours wait for every input, and are named `any_success` and `any_failed` to say so |
| One function decides, and the state is a fold | Jérémie Chassaing, "Functional Event Sourcing Decider", 2021 | `decide`, `evolve` and a first state, joined here into `apply` |
| Who is told when a called run ends, and who ends with it | Erlang and OTP: links and monitors | The two ways in which one run attaches to another |
| Regions are worked out before a run | Forward dataflow analysis, of the family of Kildall's and of Kam and Ullman's frameworks | One analysis over the graph, of what may reach a node |
| Messages stand outside the graph | BPMN, where a message flow is no sequence flow | The second relation. Nothing else of BPMN |
| The words token and firing | Petri nets | The words alone. Here a firing consumes nothing, and what is ready is read from states, not from a count of tokens |
| The name | Ross Ashby's "kinematic graph", in *An Introduction to Cybernetics*, 1956 | The name alone |

## Why

**Why one state.** The engine that kinegraph replaces kept what admits an emission in one store, what makes a node ready in another, and a few facts that change both in its host. Each was right, and no text could say what "the state" was. One value can be saved, compared and replayed, and laws 2 and 11 can be stated at all.

**Why what is recorded is what arrived.** What was decided, once kept, would have to be kept true to the rules that decided it, across editions. What arrived needs only that the rules give the same answer twice, which law 1 holds.

**Why a firing and a token are two things.** A node that stays open works once and emits many times. The engine that kinegraph replaces recorded each emission as one more firing of its node, so one name covered the work and what the work gave. Here the work is the firing, what it gave is the token, and a receive, which does no work, has tokens and no firing.

**Why an emission of a node that stays open makes a tag in the root region, and its closing emission none.** What follows an emission happens once for that emission. A closing emission comes once for each firing, so what follows it happens once, as what follows a node that settles once does, and stays where the graph's output and the nodes after it can read it. A tag for it would put the rest of the graph in a region of its own, which nothing outside could read. There are two costs. A node that one of the node's other emissions also reaches fires once for each of those, once the node's firing has closed, and never for the closing emission alone: an author who wants both gives each its own node. And the other emissions of two such nodes cannot be joined by a join that needs both: each of them is a tag of its own. A collect is the one node where tags meet again.

**Why a node with more than one in-edge names its join.** Under `all_success`, a node does not fire where one of its in-edges is not taken. That is right where the in-edges are branches that all run. Where they leave two ports of a choice that makes one port active, the node never fires. A check that told the two apart would have to follow every way in which an edge may be not taken (§2.2), at the node's own in-edges and at every node before them. And a check that refused `all_success` wherever an in-edge may be not taken would leave no way to write a join that is meant to need every in-edge. So the author says which join is meant, at the cost of one field on each node where edges meet. The check takes the join that is named: an `all_success` over two ports of such a choice is accepted, and its node never fires.

**Why three states for an edge, and joins that wait.** A join that answers before its in-edges settle must guess whether more can still arrive. A graph with no cycle, in which every branch that is not taken says so, never has to guess: a join becomes a table. The cost is that no join answers early. A collect is the one node that stops waiting, and §2.4 says what decides there.

**Why nothing is emitted on `error`.** A failure is a fact about the firing, which every reader after the node reads as its error, whether or not an edge leaves `error`. A token on `error` would keep the same error a second time, and the two reads of it could then be typed apart.

**Why a stall fails the run in every region.** With these rules a quiet run with a firing that is not settled cannot happen. If it does, a rule is broken, and a run that says so is worth more than one that ends as completed with the firing quietly skipped.

**Why a guard that cannot be evaluated fails.** Read as false, a mistake in a guard routes a run down the wrong branch and leaves no trace. A firing that fails names the guard.

**Why no claim to be a Petri net.** A firing here removes no token, and readiness is read from the states of in-edges. The words token and firing are kept because they are the plain ones. The theory that fits is tagged-token dataflow over a log that only grows.

**Why laws with tests, and no proof.** At this size a proof covers an abstraction of the code, and a second specification drifts from it. A law that a generated test breaks is found in the code where the fault is.
